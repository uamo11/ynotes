//! Encrypted Safe Zone gallery files, readable at any position.
//!
//! ```text
//! "YNVAULT1"            8 bytes, magic
//! chunk_size            u32 BE (256 KiB)
//! plain_len             u64 BE, size of the original file
//! nonce_prefix          8 bytes, random
//! wrapped_key_len       u16 BE
//! wrapped_key           the file key, encrypted by the app with its AndroidKeyStore key
//! chunks                AES-256-GCM of each chunk_size slice of the file + 16-byte tag;
//!                       nonce = prefix || BE32(chunk index), AAD = the whole header
//! ```
//!
//! Every chunk decrypts on its own, so a video player can seek in a 4K file without decrypting
//! what comes before. Binding the header as AAD and the index in the nonce means a chunk cannot
//! be moved, the file cannot be cut or extended, and the header cannot be altered unnoticed.
//! Each file has its own random key; only the app (Kotlin, AndroidKeyStore) can unwrap it.

use std::fs::File;
use std::io::{self, Read, Write};

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use zeroize::Zeroizing;

pub const MAGIC: &[u8; 8] = b"YNVAULT1";
pub const CHUNK: u32 = 256 * 1024;
const TAG: u64 = 16;
const FIXED_HEADER: usize = 8 + 4 + 8 + 8 + 2;

#[derive(Debug)]
pub enum VaultError {
    NotVault,
    /// Wrong key, or the file was modified, cut or extended.
    Corrupt,
    Io(io::Error),
}

impl From<io::Error> for VaultError {
    fn from(e: io::Error) -> Self {
        VaultError::Io(e)
    }
}

fn nonce(prefix: &[u8; 8], index: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..8].copy_from_slice(prefix);
    n[8..].copy_from_slice(&(index as u32).to_be_bytes());
    n
}

fn read_full(r: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

fn header_bytes(chunk: u32, plain_len: u64, prefix: &[u8; 8], wrapped_key: &[u8]) -> Vec<u8> {
    let mut h = Vec::with_capacity(FIXED_HEADER + wrapped_key.len());
    h.extend_from_slice(MAGIC);
    h.extend_from_slice(&chunk.to_be_bytes());
    h.extend_from_slice(&plain_len.to_be_bytes());
    h.extend_from_slice(prefix);
    h.extend_from_slice(&(wrapped_key.len() as u16).to_be_bytes());
    h.extend_from_slice(wrapped_key);
    h
}

/// Encrypts `plain_len` bytes from `input` with `key` (32 bytes) into `output`.
pub fn encrypt(
    mut input: impl Read,
    plain_len: u64,
    mut output: impl Write,
    key: &[u8],
    wrapped_key: &[u8],
) -> Result<(), VaultError> {
    if key.len() != 32 || wrapped_key.len() > u16::MAX as usize {
        return Err(VaultError::Corrupt);
    }
    let mut prefix = [0u8; 8];
    getrandom::getrandom(&mut prefix).map_err(|e| VaultError::Io(io::Error::other(e.to_string())))?;
    let header = header_bytes(CHUNK, plain_len, &prefix, wrapped_key);
    output.write_all(&header)?;

    let cipher = Aes256Gcm::new_from_slice(key).expect("32-byte key");
    let mut buf = Zeroizing::new(vec![0u8; CHUNK as usize]);
    let mut remaining = plain_len;
    let mut index = 0u64;
    while remaining > 0 {
        let want = remaining.min(CHUNK as u64) as usize;
        if read_full(&mut input, &mut buf[..want])? != want {
            return Err(VaultError::Io(io::Error::new(io::ErrorKind::UnexpectedEof, "input shorter than declared")));
        }
        let sealed = cipher
            .encrypt(Nonce::from_slice(&nonce(&prefix, index)), Payload { msg: &buf[..want], aad: &header })
            .map_err(|_| VaultError::Corrupt)?;
        output.write_all(&sealed)?;
        remaining -= want as u64;
        index += 1;
    }
    output.flush()?;
    Ok(())
}

/// Parsed header of a vault file.
struct Header {
    bytes: Vec<u8>,
    chunk: u32,
    plain_len: u64,
    prefix: [u8; 8],
    wrapped_key: Vec<u8>,
}

fn read_header(file: &mut File) -> Result<Header, VaultError> {
    let mut fixed = [0u8; FIXED_HEADER];
    if read_full(file, &mut fixed)? != FIXED_HEADER || &fixed[..8] != MAGIC {
        return Err(VaultError::NotVault);
    }
    let chunk = u32::from_be_bytes(fixed[8..12].try_into().unwrap());
    let plain_len = u64::from_be_bytes(fixed[12..20].try_into().unwrap());
    let prefix: [u8; 8] = fixed[20..28].try_into().unwrap();
    let key_len = u16::from_be_bytes(fixed[28..30].try_into().unwrap()) as usize;
    if chunk == 0 || chunk > 16 * 1024 * 1024 {
        return Err(VaultError::Corrupt);
    }
    let mut wrapped_key = vec![0u8; key_len];
    if read_full(file, &mut wrapped_key)? != key_len {
        return Err(VaultError::Corrupt);
    }
    let mut bytes = fixed.to_vec();
    bytes.extend_from_slice(&wrapped_key);
    Ok(Header { bytes, chunk, plain_len, prefix, wrapped_key })
}

/// The wrapped file key stored in the header, for the app to unwrap.
pub fn wrapped_key(path: &str) -> Result<Vec<u8>, VaultError> {
    Ok(read_header(&mut File::open(path)?)?.wrapped_key)
}

/// Random-access reader. Keeps the last decrypted chunk, so sequential reads (playback) decrypt
/// each chunk once.
pub struct Reader {
    file: File,
    header: Header,
    cipher: Aes256Gcm,
    cached_index: Option<u64>,
    cached: Zeroizing<Vec<u8>>,
}

impl Reader {
    pub fn open(path: &str, key: &[u8]) -> Result<Reader, VaultError> {
        if key.len() != 32 {
            return Err(VaultError::Corrupt);
        }
        let mut file = File::open(path)?;
        let header = read_header(&mut file)?;
        // The file must be exactly as long as the header says.
        let chunks = header.plain_len.div_ceil(header.chunk as u64);
        let expected = header.bytes.len() as u64 + header.plain_len + chunks * TAG;
        if file.metadata()?.len() != expected {
            return Err(VaultError::Corrupt);
        }
        let cipher = Aes256Gcm::new_from_slice(key).expect("32-byte key");
        let mut reader = Reader { file, header, cipher, cached_index: None, cached: Zeroizing::new(Vec::new()) };
        // Check the key right away on the first chunk (an empty file has nothing to check).
        if reader.header.plain_len > 0 {
            reader.load_chunk(0)?;
        }
        Ok(reader)
    }

    pub fn len(&self) -> u64 {
        self.header.plain_len
    }

    pub fn is_empty(&self) -> bool {
        self.header.plain_len == 0
    }

    fn load_chunk(&mut self, index: u64) -> Result<(), VaultError> {
        if self.cached_index == Some(index) {
            return Ok(());
        }
        use std::os::unix::fs::FileExt;
        let chunk = self.header.chunk as u64;
        let plain_start = index * chunk;
        let plain_size = (self.header.plain_len - plain_start).min(chunk);
        let offset = self.header.bytes.len() as u64 + index * (chunk + TAG);
        let mut sealed = vec![0u8; (plain_size + TAG) as usize];
        self.file.read_exact_at(&mut sealed, offset)?;
        let plain = self
            .cipher
            .decrypt(
                Nonce::from_slice(&nonce(&self.header.prefix, index)),
                Payload { msg: &sealed, aad: &self.header.bytes },
            )
            .map_err(|_| VaultError::Corrupt)?;
        self.cached = Zeroizing::new(plain);
        self.cached_index = Some(index);
        Ok(())
    }

    /// Reads up to `buf.len()` bytes at `offset`; returns 0 at the end of the file.
    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, VaultError> {
        let mut done = 0;
        while done < buf.len() {
            let pos = offset + done as u64;
            if pos >= self.header.plain_len {
                break;
            }
            let chunk = self.header.chunk as u64;
            let index = pos / chunk;
            self.load_chunk(index)?;
            let within = (pos - index * chunk) as usize;
            let n = (self.cached.len() - within).min(buf.len() - done);
            buf[done..done + n].copy_from_slice(&self.cached[within..within + n]);
            done += n;
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("ynvault-{}-{}", std::process::id(), name));
        dir.to_string_lossy().into_owned()
    }

    fn make(data: &[u8], name: &str) -> (String, [u8; 32]) {
        let key = [9u8; 32];
        let path = temp(name);
        let out = File::create(&path).unwrap();
        encrypt(data, data.len() as u64, out, &key, b"wrapped-by-keystore").unwrap();
        (path, key)
    }

    fn sample(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 7 % 256) as u8).collect()
    }

    #[test]
    fn random_access_reads_match() {
        let data = sample(3 * CHUNK as usize + 1234);
        let (path, key) = make(&data, "ra");
        let mut r = Reader::open(&path, &key).unwrap();
        assert_eq!(r.len(), data.len() as u64);
        for (off, len) in [(0, 10), (CHUNK as usize - 5, 10), (2 * CHUNK as usize + 3, 70_000), (data.len() - 3, 100)] {
            let mut buf = vec![0u8; len];
            let n = r.read_at(off as u64, &mut buf).unwrap();
            assert_eq!(&buf[..n], &data[off..(off + len).min(data.len())]);
        }
        let mut all = vec![0u8; data.len()];
        assert_eq!(r.read_at(0, &mut all).unwrap(), data.len());
        assert_eq!(all, data);
        assert_eq!(r.read_at(data.len() as u64, &mut [0u8; 4]).unwrap(), 0);
        assert_eq!(wrapped_key(&path).unwrap(), b"wrapped-by-keystore");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn empty_file() {
        let (path, key) = make(&[], "empty");
        let mut r = Reader::open(&path, &key).unwrap();
        assert!(r.is_empty());
        assert_eq!(r.read_at(0, &mut [0u8; 8]).unwrap(), 0);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn wrong_key_and_tampering_fail() {
        let data = sample(2 * CHUNK as usize);
        let (path, key) = make(&data, "tamper");
        assert!(matches!(Reader::open(&path, &[1u8; 32]), Err(VaultError::Corrupt)));

        let mut bytes = std::fs::read(&path).unwrap();
        let last = bytes.len() - 20;
        bytes[last] ^= 1; // inside the second chunk
        std::fs::write(&path, &bytes).unwrap();
        let mut r = Reader::open(&path, &key).unwrap(); // the first chunk is still fine
        let mut buf = vec![0u8; 16];
        assert!(matches!(r.read_at(CHUNK as u64 + 10, &mut buf), Err(VaultError::Corrupt)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn cut_or_extended_files_fail() {
        let data = sample(CHUNK as usize + 10);
        let (path, key) = make(&data, "cut");
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        assert!(matches!(Reader::open(&path, &key), Err(VaultError::Corrupt)));
        let mut longer = bytes.clone();
        longer.push(0);
        std::fs::write(&path, &longer).unwrap();
        assert!(matches!(Reader::open(&path, &key), Err(VaultError::Corrupt)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn altered_header_fails() {
        let data = sample(1000);
        let (path, key) = make(&data, "header");
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[FIXED_HEADER] ^= 1; // first byte of the wrapped key, part of the AAD
        std::fs::write(&path, &bytes).unwrap();
        assert!(matches!(Reader::open(&path, &key), Err(VaultError::Corrupt)));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn not_a_vault_file() {
        let path = temp("plain");
        std::fs::write(&path, b"hello, not encrypted at all").unwrap();
        assert!(matches!(Reader::open(&path, &[0u8; 32]), Err(VaultError::NotVault)));
        std::fs::remove_file(path).unwrap();
    }
}
