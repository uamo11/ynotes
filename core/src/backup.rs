//! Encrypted backups, format V2.
//!
//! ```text
//! "YNOTE_BACKUP_V2"                    15 bytes, magic
//! m_cost_kib, t_cost, lanes            3 x u32 big endian, Argon2id parameters
//! salt                                 16 bytes
//! nonce prefix                         7 bytes
//! chunks                               AES-256-GCM STREAM (BE32): 64 KiB of plaintext each
//!                                      + 16-byte tag; the last chunk is flagged as last
//! ```
//!
//! Compared with V1 (PBKDF2 + one AES-GCM stream): Argon2id makes password guessing far more
//! expensive, memory stays constant whatever the backup size (V1 buffered the whole file to
//! decrypt it), and a cut or reordered file is detected chunk by chunk.

use std::io::{self, Read, Write};

use aead::stream::{DecryptorBE32, EncryptorBE32};
use aes_gcm::{Aes256Gcm, KeyInit};
use argon2::{Algorithm, Argon2, Params, Version};
use zeroize::Zeroizing;

pub const MAGIC: &[u8; 15] = b"YNOTE_BACKUP_V2";
const SALT_LEN: usize = 16;
const NONCE_PREFIX_LEN: usize = 7;
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;

/// Argon2id cost: 64 MiB, 3 passes, 1 lane (about a second on a phone, once per backup).
pub const DEFAULT_PARAMS: KdfParams = KdfParams { m_cost_kib: 64 * 1024, t_cost: 3, lanes: 1 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub lanes: u32,
}

#[derive(Debug)]
pub enum BackupError {
    /// Not a V2 backup (maybe V1, handled by the Kotlin code).
    NotV2,
    /// Wrong password, or the file was modified or cut.
    WrongPasswordOrCorrupt,
    Io(io::Error),
}

impl From<io::Error> for BackupError {
    fn from(e: io::Error) -> Self {
        BackupError::Io(e)
    }
}

fn derive_key(password: &[u8], salt: &[u8], p: KdfParams) -> Result<Zeroizing<[u8; 32]>, BackupError> {
    // Absurd parameters can only come from a damaged or hostile file: refuse them.
    if p.m_cost_kib > 1024 * 1024 || p.t_cost == 0 || p.t_cost > 64 || p.lanes == 0 || p.lanes > 16 {
        return Err(BackupError::WrongPasswordOrCorrupt);
    }
    let params = Params::new(p.m_cost_kib, p.t_cost, p.lanes, Some(32))
        .map_err(|_| BackupError::WrongPasswordOrCorrupt)?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password, salt, key.as_mut())
        .map_err(|_| BackupError::WrongPasswordOrCorrupt)?;
    Ok(key)
}

/// Reads up to `buf.len()` bytes, stopping early only at end of input.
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

pub fn encrypt(
    mut input: impl Read,
    mut output: impl Write,
    password: &[u8],
    params: KdfParams,
) -> Result<(), BackupError> {
    let mut salt = [0u8; SALT_LEN];
    let mut prefix = [0u8; NONCE_PREFIX_LEN];
    getrandom::getrandom(&mut salt).map_err(|e| BackupError::Io(io::Error::other(e.to_string())))?;
    getrandom::getrandom(&mut prefix).map_err(|e| BackupError::Io(io::Error::other(e.to_string())))?;
    let key = derive_key(password, &salt, params)?;

    output.write_all(MAGIC)?;
    for v in [params.m_cost_kib, params.t_cost, params.lanes] {
        output.write_all(&v.to_be_bytes())?;
    }
    output.write_all(&salt)?;
    output.write_all(&prefix)?;

    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).expect("32-byte key");
    let mut stream = EncryptorBE32::from_aead(cipher, prefix.as_ref().into());
    // One chunk of look-ahead tells whether the current chunk is the last one.
    let mut current = Zeroizing::new(vec![0u8; CHUNK]);
    let mut next = Zeroizing::new(vec![0u8; CHUNK]);
    let mut len = read_full(&mut input, &mut current)?;
    loop {
        let next_len = if len == CHUNK { read_full(&mut input, &mut next)? } else { 0 };
        if next_len == 0 {
            let last = stream
                .encrypt_last(&current[..len])
                .map_err(|_| BackupError::Io(io::Error::other("encrypt")))?;
            output.write_all(&last)?;
            break;
        }
        let sealed = stream
            .encrypt_next(&current[..len])
            .map_err(|_| BackupError::Io(io::Error::other("encrypt")))?;
        output.write_all(&sealed)?;
        std::mem::swap(&mut current, &mut next);
        len = next_len;
    }
    output.flush()?;
    Ok(())
}

pub fn decrypt(mut input: impl Read, mut output: impl Write, password: &[u8]) -> Result<(), BackupError> {
    let mut magic = [0u8; 15];
    if read_full(&mut input, &mut magic)? != magic.len() || &magic != MAGIC {
        return Err(BackupError::NotV2);
    }
    let mut header = [0u8; 12 + SALT_LEN + NONCE_PREFIX_LEN];
    if read_full(&mut input, &mut header)? != header.len() {
        return Err(BackupError::WrongPasswordOrCorrupt);
    }
    let word = |i: usize| u32::from_be_bytes(header[i * 4..i * 4 + 4].try_into().unwrap());
    let params = KdfParams { m_cost_kib: word(0), t_cost: word(1), lanes: word(2) };
    let salt = &header[12..12 + SALT_LEN];
    let prefix = &header[12 + SALT_LEN..];
    let key = derive_key(password, salt, params)?;

    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).expect("32-byte key");
    let mut stream = DecryptorBE32::from_aead(cipher, prefix.into());
    let sealed_chunk = CHUNK + TAG;
    let mut current = vec![0u8; sealed_chunk];
    let mut next = vec![0u8; sealed_chunk];
    let mut len = read_full(&mut input, &mut current)?;
    if len < TAG {
        return Err(BackupError::WrongPasswordOrCorrupt);
    }
    loop {
        let next_len = if len == sealed_chunk { read_full(&mut input, &mut next)? } else { 0 };
        if next_len == 0 {
            let plain = Zeroizing::new(
                stream
                    .decrypt_last(&current[..len])
                    .map_err(|_| BackupError::WrongPasswordOrCorrupt)?,
            );
            output.write_all(&plain)?;
            break;
        }
        let plain = Zeroizing::new(
            stream
                .decrypt_next(&current[..len])
                .map_err(|_| BackupError::WrongPasswordOrCorrupt)?,
        );
        output.write_all(&plain)?;
        std::mem::swap(&mut current, &mut next);
        len = next_len;
    }
    output.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Cheap parameters keep the tests fast; the format and the code path are the same.
    const FAST: KdfParams = KdfParams { m_cost_kib: 256, t_cost: 1, lanes: 1 };

    fn roundtrip(data: &[u8]) {
        let mut sealed = Vec::new();
        encrypt(data, &mut sealed, b"clave secreta", FAST).unwrap();
        assert!(sealed.starts_with(MAGIC));
        let mut plain = Vec::new();
        decrypt(sealed.as_slice(), &mut plain, b"clave secreta").unwrap();
        assert_eq!(plain, data);
    }

    #[test]
    fn roundtrip_sizes() {
        for size in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK, 3 * CHUNK + 777] {
            let data: Vec<u8> = (0..size).map(|i| (i * 31 % 251) as u8).collect();
            roundtrip(&data);
        }
    }

    fn sealed_sample() -> Vec<u8> {
        let data = vec![7u8; 2 * CHUNK + 100];
        let mut sealed = Vec::new();
        encrypt(data.as_slice(), &mut sealed, b"pw", FAST).unwrap();
        sealed
    }

    fn fails(sealed: &[u8], password: &[u8]) -> bool {
        matches!(decrypt(sealed, Vec::new(), password), Err(BackupError::WrongPasswordOrCorrupt))
    }

    #[test]
    fn wrong_password_fails() {
        assert!(fails(&sealed_sample(), b"otra"));
    }

    #[test]
    fn tampering_fails() {
        let mut sealed = sealed_sample();
        let i = sealed.len() / 2;
        sealed[i] ^= 1;
        assert!(fails(&sealed, b"pw"));
    }

    #[test]
    fn truncation_fails_even_at_a_chunk_boundary() {
        let sealed = sealed_sample();
        let header = MAGIC.len() + 12 + SALT_LEN + NONCE_PREFIX_LEN;
        // Drop the last chunk entirely: the previous one is not flagged as last.
        assert!(fails(&sealed[..header + 2 * (CHUNK + TAG)], b"pw"));
        assert!(fails(&sealed[..sealed.len() - 1], b"pw"));
    }

    #[test]
    fn v1_and_garbage_are_not_v2() {
        let v1 = b"YNOTE_BACKUP_V1 rest of the file";
        assert!(matches!(decrypt(&v1[..], Vec::new(), b"pw"), Err(BackupError::NotV2)));
        assert!(matches!(decrypt(&b"xy"[..], Vec::new(), b"pw"), Err(BackupError::NotV2)));
    }

    #[test]
    fn hostile_kdf_params_are_refused() {
        let mut sealed = sealed_sample();
        sealed[15..19].copy_from_slice(&u32::MAX.to_be_bytes()); // m_cost
        assert!(fails(&sealed, b"pw"));
    }
}
