//! Note search: ignores accents and case, accepts typos and ranks results by relevance.
//!
//! Every query word must appear in the title or in the body (AND search). Each word is scored by
//! its best match: whole word > word prefix > inside a word > typo-tolerant. Title matches weigh
//! three times more than body matches. The last query word is treated as a prefix, because the
//! user is usually still typing it.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

const TITLE_WEIGHT: u32 = 3;
const SCORE_EXACT: u32 = 10;
const SCORE_PREFIX: u32 = 6;
const SCORE_SUBSTRING: u32 = 3;
const SCORE_FUZZY: u32 = 2;

/// Lowercase and strip diacritics: "Canción" -> "cancion".
pub fn normalize(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Normalized words of a text, split on anything that is not a letter or a digit.
pub fn tokenize(text: &str) -> Vec<String> {
    normalize(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// How many typos a query word of this length may contain.
fn allowed_typos(len: usize) -> usize {
    match len {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// Levenshtein distance between `a` and `b`, or `None` once it is certain to exceed `max`.
fn bounded_distance(a: &[char], b: &[char], max: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        let mut row_min = curr[0];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(curr[j] + 1);
            row_min = row_min.min(curr[j + 1]);
        }
        if row_min > max {
            return None;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let d = prev[b.len()];
    (d <= max).then_some(d)
}

struct Field {
    words: Vec<String>,
    chars: Vec<Vec<char>>,
}

impl Field {
    fn new(text: &str) -> Self {
        let mut words = tokenize(text);
        words.sort_unstable();
        words.dedup();
        let chars = words.iter().map(|w| w.chars().collect()).collect();
        Field { words, chars }
    }

    /// Best score of one query word against this field, 0 if it does not match.
    fn score(&self, term: &str, term_chars: &[char], is_prefix: bool) -> u32 {
        // Numbers must match exactly: "2024" should never find "2023".
        let typos = if term_chars.iter().all(char::is_ascii_digit) {
            0
        } else {
            allowed_typos(term_chars.len())
        };
        let mut best = 0;
        for (word, chars) in self.words.iter().zip(&self.chars) {
            let s = if word == term {
                SCORE_EXACT
            } else if word.starts_with(term) {
                if is_prefix { SCORE_EXACT - 1 } else { SCORE_PREFIX }
            } else if term_chars.len() >= 3 && word.contains(term) {
                SCORE_SUBSTRING
            } else if typos > 0 && fuzzy_match(term_chars, chars, typos, is_prefix) {
                SCORE_FUZZY
            } else {
                0
            };
            best = best.max(s);
            if best == SCORE_EXACT {
                break;
            }
        }
        best
    }
}

/// A typo-tolerant match; for the word being typed, against the start of the note word too.
fn fuzzy_match(term: &[char], word: &[char], typos: usize, is_prefix: bool) -> bool {
    if bounded_distance(term, word, typos).is_some() {
        return true;
    }
    is_prefix
        && word.len() > term.len()
        && bounded_distance(term, &word[..term.len()], typos).is_some()
}

struct Doc {
    id: String,
    title: Field,
    body: Field,
}

/// The notes to search, normalized once so each keystroke only scores them.
#[derive(Default)]
pub struct SearchIndex {
    docs: Vec<Doc>,
}

impl SearchIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the indexed notes. `ids`, `titles` and `bodies` are parallel slices.
    pub fn set_docs(&mut self, ids: &[String], titles: &[String], bodies: &[String]) {
        assert!(ids.len() == titles.len() && ids.len() == bodies.len());
        self.docs = ids
            .iter()
            .zip(titles)
            .zip(bodies)
            .map(|((id, t), b)| Doc { id: id.clone(), title: Field::new(t), body: Field::new(b) })
            .collect();
    }

    pub fn clear(&mut self) {
        self.docs = Vec::new();
    }

    pub fn len(&self) -> usize {
        self.docs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    /// Relevance of every indexed note for `query`, in indexing order; 0 means no match.
    /// An empty query matches every note with score 1.
    pub fn scores(&self, query: &str) -> Vec<u32> {
        let terms = tokenize(query);
        if terms.is_empty() {
            return vec![1; self.docs.len()];
        }
        let term_chars: Vec<Vec<char>> = terms.iter().map(|t| t.chars().collect()).collect();
        let last = terms.len() - 1;
        self.docs
            .iter()
            .map(|doc| {
                let mut total = 0;
                for (i, (term, chars)) in terms.iter().zip(&term_chars).enumerate() {
                    let prefix = i == last;
                    let s = (doc.title.score(term, chars, prefix) * TITLE_WEIGHT)
                        .max(doc.body.score(term, chars, prefix));
                    if s == 0 {
                        return 0;
                    }
                    total += s;
                }
                total
            })
            .collect()
    }

    /// Ids of the matching notes, most relevant first. Ties keep the order the notes were given
    /// in, so the user's sort order still decides between equally good matches.
    pub fn search(&self, query: &str) -> Vec<String> {
        let mut hits: Vec<(u32, usize)> = self
            .scores(query)
            .into_iter()
            .enumerate()
            .filter(|(_, s)| *s > 0)
            .map(|(pos, s)| (s, pos))
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        hits.into_iter().map(|(_, pos)| self.docs[pos].id.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(notes: &[(&str, &str, &str)]) -> SearchIndex {
        let ids: Vec<String> = notes.iter().map(|n| n.0.to_string()).collect();
        let titles: Vec<String> = notes.iter().map(|n| n.1.to_string()).collect();
        let bodies: Vec<String> = notes.iter().map(|n| n.2.to_string()).collect();
        let mut idx = SearchIndex::new();
        idx.set_docs(&ids, &titles, &bodies);
        idx
    }

    #[test]
    fn normalize_strips_accents_and_case() {
        assert_eq!(normalize("Canción ÁRBOL Pingüino"), "cancion arbol pinguino");
    }

    #[test]
    fn ignores_accents_and_case() {
        let idx = index(&[("1", "Canción favorita", ""), ("2", "Compras", "leche")]);
        assert_eq!(idx.search("CANCION"), vec!["1"]);
        assert_eq!(idx.search("canción"), vec!["1"]);
    }

    #[test]
    fn tolerates_typos() {
        let idx = index(&[("1", "Reunión", "presupuesto del proyecto"), ("2", "Otra", "nada")]);
        assert_eq!(idx.search("presupusto"), vec!["1"]);
        assert_eq!(idx.search("proyecot"), vec!["1"]);
    }

    #[test]
    fn numbers_never_match_with_typos() {
        let idx = index(&[("a", "", "factura 2023"), ("b", "", "factura 2024")]);
        assert_eq!(idx.search("2024"), vec!["b"]);
    }

    #[test]
    fn short_words_need_exact_match() {
        let idx = index(&[("1", "", "gato"), ("2", "", "pato")]);
        assert_eq!(idx.search("gat"), vec!["1"]);
    }

    #[test]
    fn all_words_must_match() {
        let idx = index(&[("1", "Lista", "comprar leche y pan"), ("2", "Lista", "comprar huevos")]);
        assert_eq!(idx.search("comprar leche"), vec!["1"]);
        assert_eq!(idx.search("comprar"), vec!["1", "2"]);
    }

    #[test]
    fn last_word_is_prefix_while_typing() {
        let idx = index(&[("1", "", "recordatorio del dentista")]);
        assert_eq!(idx.search("dent"), vec!["1"]);
        assert_eq!(idx.search("record dent"), vec!["1"]);
    }

    #[test]
    fn title_ranks_above_body_and_ties_keep_order() {
        let idx = index(&[
            ("body", "Notas", "ideas para el viaje"),
            ("title", "Viaje a Japón", "maleta"),
            ("body2", "Otras", "otro viaje"),
        ]);
        assert_eq!(idx.search("viaje"), vec!["title", "body", "body2"]);
    }

    #[test]
    fn substring_inside_words() {
        let idx = index(&[("1", "", "contraseñas del wifi")]);
        assert_eq!(idx.search("señas"), vec!["1"]);
    }

    #[test]
    fn empty_query_returns_everything_in_order() {
        let idx = index(&[("a", "x", ""), ("b", "y", "")]);
        assert_eq!(idx.search("  "), vec!["a", "b"]);
    }

    #[test]
    fn clear_drops_notes() {
        let mut idx = index(&[("a", "secreto", "")]);
        idx.clear();
        assert!(idx.search("secreto").is_empty());
    }
}
