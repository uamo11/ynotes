//! Markdown for note card previews: removes the syntax (`**`, `#`, `>`, `- [ ]`...) and returns
//! the clean text plus style spans.
//!
//! It reproduces exactly the Kotlin regex parser it replaces (`parseMarkdownForPreview`), so a
//! note looks the same with or without the native library. Span offsets are UTF-16 code units,
//! the unit of Kotlin/Java strings.

/// Style of a span; the numbers are the values sent to Kotlin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Style {
    Bold = 1,
    Italic = 2,
    Strike = 3,
    Code = 4,
    Header1 = 5,
    Header2 = 6,
    Header3 = 7,
    Quote = 8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub style: Style,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub text: String,
    pub spans: Vec<Span>,
}

impl Preview {
    fn push(&mut self, s: &str, utf16_len: &mut u32) {
        self.text.push_str(s);
        *utf16_len += s.encode_utf16().count() as u32;
    }
}

/// Java's `\s`: space, tab, newline, vertical tab, form feed, carriage return.
fn is_java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// Kotlin's `String.lines()`: splits on `\r\n`, `\n` and `\r`.
fn lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                out.push(&text[start..i]);
                start = i + 1;
            }
            b'\r' => {
                out.push(&text[start..i]);
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&text[start..]);
    out
}

enum LineKind {
    Plain,
    Header(u8),
    Quote,
    Checkbox(bool),
    Bullet,
}

/// Rest of `s` after a run of at least one whitespace, if `s` starts with whitespace.
fn after_spaces_1(s: &str) -> Option<&str> {
    let rest = s.trim_start_matches(is_java_space);
    (rest.len() < s.len()).then_some(rest)
}

fn classify(line: &str) -> (LineKind, &str) {
    // ^(#{1,3})\s+(.*)$
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=3).contains(&hashes) {
        if let Some(rest) = after_spaces_1(&line[hashes..]) {
            return (LineKind::Header(hashes as u8), rest);
        }
    }
    // ^>\s+(.*)$
    if let Some(rest) = line.strip_prefix('>').and_then(after_spaces_1) {
        return (LineKind::Quote, rest);
    }
    // ^-\s*\[([ xX])\]\s*(.*)$
    if let Some(rest) = line.strip_prefix('-') {
        let rest = rest.trim_start_matches(is_java_space);
        let b = rest.as_bytes();
        if b.len() >= 3 && b[0] == b'[' && matches!(b[1], b' ' | b'x' | b'X') && b[2] == b']' {
            let checked = b[1] != b' ';
            return (LineKind::Checkbox(checked), rest[3..].trim_start_matches(is_java_space));
        }
    }
    // ^[-*+]\s+(.*)$
    if let Some(first) = line.chars().next() {
        if matches!(first, '-' | '*' | '+') {
            if let Some(rest) = after_spaces_1(&line[1..]) {
                return (LineKind::Bullet, rest);
            }
        }
    }
    (LineKind::Plain, line)
}

/// First `j >= from` where `chars[j..]` starts with `pat`.
fn find(chars: &[char], from: usize, pat: &[char]) -> Option<usize> {
    if pat.len() > chars.len() {
        return None;
    }
    (from..=chars.len() - pat.len()).find(|&j| chars[j..j + pat.len()] == *pat)
}

/// Inline styles, as the regex
/// `(\*\*(.*?)\*\*)|((?<!\*)\*(?!\*)(.*?)(?<!\*)\*(?!\*)|_(.*?)_)|(~~(.*?)~~)|(`(.*?)`)`
/// scanned left to right with `findAll`.
fn inline(out: &mut Preview, utf16: &mut u32, content: &str) {
    let chars: Vec<char> = content.chars().collect();
    let at = |j: usize| chars.get(j).copied();
    let mut plain_from = 0;
    let mut i = 0;
    while i < chars.len() {
        let mut found: Option<(usize, usize, usize, Style)> = None; // inner start, inner end, next i
        let c = chars[i];
        if c == '*' && at(i + 1) == Some('*') {
            if let Some(j) = find(&chars, i + 2, &['*', '*']) {
                found = Some((i + 2, j, j + 2, Style::Bold));
            }
        }
        if found.is_none() && c == '*' && (i == 0 || chars[i - 1] != '*') && at(i + 1) != Some('*') {
            // Lazy: the first closing '*' not preceded or followed by another '*'.
            if let Some(j) = (i + 1..chars.len())
                .find(|&j| chars[j] == '*' && chars[j - 1] != '*' && at(j + 1) != Some('*'))
            {
                found = Some((i + 1, j, j + 1, Style::Italic));
            }
        }
        if found.is_none() && c == '_' {
            if let Some(j) = find(&chars, i + 1, &['_']) {
                found = Some((i + 1, j, j + 1, Style::Italic));
            }
        }
        if found.is_none() && c == '~' && at(i + 1) == Some('~') {
            if let Some(j) = find(&chars, i + 2, &['~', '~']) {
                found = Some((i + 2, j, j + 2, Style::Strike));
            }
        }
        if found.is_none() && c == '`' {
            if let Some(j) = find(&chars, i + 1, &['`']) {
                found = Some((i + 1, j, j + 1, Style::Code));
            }
        }
        match found {
            Some((inner_start, inner_end, next, style)) => {
                let plain: String = chars[plain_from..i].iter().collect();
                out.push(&plain, utf16);
                let start = *utf16;
                let inner: String = chars[inner_start..inner_end].iter().collect();
                out.push(&inner, utf16);
                out.spans.push(Span { start, end: *utf16, style });
                i = next;
                plain_from = next;
            }
            None => i += 1,
        }
    }
    let rest: String = chars[plain_from..].iter().collect();
    out.push(&rest, utf16);
}

/// The preview of a note body. A blank body gives an empty preview.
pub fn preview(text: &str) -> Preview {
    let mut out = Preview::default();
    if text.chars().all(char::is_whitespace) {
        return out;
    }
    let mut utf16 = 0u32;
    let all = lines(text);
    for (index, line) in all.iter().enumerate() {
        let (kind, content) = classify(line);
        let line_start = utf16;
        match kind {
            LineKind::Checkbox(true) => out.push("☑ ", &mut utf16),
            LineKind::Checkbox(false) => out.push("☐ ", &mut utf16),
            LineKind::Bullet => out.push("• ", &mut utf16),
            _ => {}
        }
        inline(&mut out, &mut utf16, content);
        let line_end = utf16;
        let line_style = match kind {
            LineKind::Header(1) => Some(Style::Header1),
            LineKind::Header(2) => Some(Style::Header2),
            LineKind::Header(_) => Some(Style::Header3),
            LineKind::Quote => Some(Style::Quote),
            _ => None,
        };
        if let Some(style) = line_style {
            out.spans.push(Span { start: line_start, end: line_end, style });
        }
        if index < all.len() - 1 {
            out.push("\n", &mut utf16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Style::*;

    fn spans(p: &Preview) -> Vec<(u32, u32, Style)> {
        p.spans.iter().map(|s| (s.start, s.end, s.style)).collect()
    }

    #[test]
    fn blank_is_empty() {
        assert_eq!(preview("  \n\t"), Preview::default());
    }

    #[test]
    fn headers_quotes_and_lists() {
        let p = preview("# Título\n> cita\n- [x] hecho\n- [ ] pendiente\n* punto\nnormal");
        assert_eq!(p.text, "Título\ncita\n☑ hecho\n☐ pendiente\n• punto\nnormal");
        assert_eq!(spans(&p), vec![(0, 6, Header1), (7, 11, Quote)]);
    }

    #[test]
    fn header_needs_space_and_max_three_hashes() {
        assert_eq!(preview("#sin").text, "#sin");
        assert_eq!(preview("#### cuatro").text, "#### cuatro");
        let p = preview("### tres");
        assert_eq!((p.text.as_str(), spans(&p)), ("tres", vec![(0, 4, Header3)]));
    }

    #[test]
    fn inline_styles() {
        let p = preview("a **negrita** b *cursiva* _otra_ ~~tachado~~ `código`");
        assert_eq!(p.text, "a negrita b cursiva otra tachado código");
        assert_eq!(
            spans(&p),
            vec![(2, 9, Bold), (12, 19, Italic), (20, 24, Italic), (25, 32, Strike), (33, 39, Code)]
        );
    }

    #[test]
    fn unclosed_markers_stay() {
        assert_eq!(preview("2 * 3 = 6").text, "2 * 3 = 6");
        assert_eq!(preview("**abierto").text, "**abierto");
        assert_eq!(preview("snake_case").text, "snake_case");
    }

    #[test]
    fn single_star_rules() {
        // "***x***": bold "*x" then a lone "*" (as the regex finds them).
        let p = preview("***x***");
        assert_eq!(p.text, "*x*");
        assert_eq!(spans(&p), vec![(0, 2, Bold)]);
    }

    #[test]
    fn offsets_are_utf16() {
        let p = preview("😀 **sí**");
        assert_eq!(p.text, "😀 sí");
        assert_eq!(spans(&p), vec![(3, 5, Bold)]);
    }

    #[test]
    fn line_endings_like_kotlin() {
        assert_eq!(preview("a\r\nb\rc\n").text, "a\nb\nc\n");
    }
}
