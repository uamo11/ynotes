//! JNI entry points for `app.uamo.ynotes.core`: NoteSearchIndex, NativeMarkdown and NativeBackup.
//!
//! The Kotlin object owns a handle: a pointer to a `Mutex<SearchIndex>` created by `nativeNew`
//! and released by `nativeFree`. Panics never cross into the JVM: they become a
//! RuntimeException, and the Kotlin side falls back to its plain search.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

use jni::objects::{JClass, JObject, JObjectArray, JString};
use jni::sys::{jint, jintArray, jlong, jobjectArray};
use jni::JNIEnv;

use crate::search::SearchIndex;

type Handle = Mutex<SearchIndex>;

fn with_index<R>(handle: jlong, f: impl FnOnce(&mut SearchIndex) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    // SAFETY: a non-zero handle comes from nativeNew and Kotlin stops using it after nativeFree.
    let index = unsafe { &*(handle as *const Handle) };
    let mut guard = index.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    Some(f(&mut guard))
}

fn throw(env: &mut JNIEnv, message: &str) {
    if !env.exception_check().unwrap_or(false) {
        let _ = env.throw_new("java/lang/RuntimeException", message);
    }
}

fn read_strings(env: &mut JNIEnv, array: &JObjectArray) -> jni::errors::Result<Vec<String>> {
    let len = env.get_array_length(array)?;
    let mut out = Vec::with_capacity(len as usize);
    for i in 0..len {
        let item = JString::from(env.get_object_array_element(array, i)?);
        if item.is_null() {
            out.push(String::new());
        } else {
            out.push(env.get_string(&item)?.into());
        }
        // Thousands of notes would otherwise overflow the JNI local reference table.
        env.delete_local_ref(item)?;
    }
    Ok(out)
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NoteSearchIndex_nativeNew(
    _env: JNIEnv,
    _this: JObject,
) -> jlong {
    Box::into_raw(Box::new(Mutex::new(SearchIndex::new()))) as jlong
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NoteSearchIndex_nativeFree(
    _env: JNIEnv,
    _this: JObject,
    handle: jlong,
) {
    if handle != 0 {
        // SAFETY: see with_index; Kotlin zeroes its handle right after this call.
        drop(unsafe { Box::from_raw(handle as *mut Handle) });
    }
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NoteSearchIndex_nativeSetDocs<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: jlong,
    ids: JObjectArray<'local>,
    titles: JObjectArray<'local>,
    bodies: JObjectArray<'local>,
) {
    let result = catch_unwind(AssertUnwindSafe(|| -> jni::errors::Result<()> {
        let ids = read_strings(&mut env, &ids)?;
        let titles = read_strings(&mut env, &titles)?;
        let bodies = read_strings(&mut env, &bodies)?;
        if ids.len() != titles.len() || ids.len() != bodies.len() {
            throw(&mut env, "ids, titles and bodies must have the same length");
            return Ok(());
        }
        with_index(handle, |index| index.set_docs(&ids, &titles, &bodies));
        Ok(())
    }));
    match result {
        Ok(Ok(())) => {}
        Ok(Err(e)) => throw(&mut env, &format!("nativeSetDocs: {e}")),
        Err(_) => throw(&mut env, "nativeSetDocs panicked"),
    }
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NoteSearchIndex_nativeClear(
    _env: JNIEnv,
    _this: JObject,
    handle: jlong,
) {
    let _ = catch_unwind(|| with_index(handle, SearchIndex::clear));
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NoteSearchIndex_nativeScores<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    handle: jlong,
    query: JString<'local>,
) -> jintArray {
    let result = catch_unwind(AssertUnwindSafe(|| -> jni::errors::Result<jintArray> {
        let query: String = env.get_string(&query)?.into();
        let scores: Vec<jint> = with_index(handle, |index| index.scores(&query))
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.min(jint::MAX as u32) as jint)
            .collect();
        let array = env.new_int_array(scores.len() as jint)?;
        env.set_int_array_region(&array, 0, &scores)?;
        Ok(array.into_raw())
    }));
    match result {
        Ok(Ok(array)) => array,
        Ok(Err(e)) => {
            throw(&mut env, &format!("nativeScores: {e}"));
            std::ptr::null_mut()
        }
        Err(_) => {
            throw(&mut env, "nativeScores panicked");
            std::ptr::null_mut()
        }
    }
}

/// `NativeMarkdown.nativePreview(text)`: `[text: String, spans: int[]]`, where `spans` holds
/// `start, end, style` triples (UTF-16 offsets, `markdown::Style` values).
#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeMarkdown_nativePreview<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: JString<'local>,
) -> jobjectArray {
    let result = catch_unwind(AssertUnwindSafe(|| -> jni::errors::Result<jobjectArray> {
        let text: String = env.get_string(&text)?.into();
        let preview = crate::markdown::preview(&text);
        let flat: Vec<jint> = preview
            .spans
            .iter()
            .flat_map(|s| [s.start as jint, s.end as jint, s.style as jint])
            .collect();
        let spans = env.new_int_array(flat.len() as jint)?;
        env.set_int_array_region(&spans, 0, &flat)?;
        let out_text = env.new_string(&preview.text)?;
        let out = env.new_object_array(2, "java/lang/Object", JObject::null())?;
        env.set_object_array_element(&out, 0, &out_text)?;
        env.set_object_array_element(&out, 1, &spans)?;
        Ok(out.into_raw())
    }));
    match result {
        Ok(Ok(array)) => array,
        Ok(Err(e)) => {
            throw(&mut env, &format!("nativePreview: {e}"));
            std::ptr::null_mut()
        }
        Err(_) => {
            throw(&mut env, "nativePreview panicked");
            std::ptr::null_mut()
        }
    }
}

// ── Backups (core/src/backup.rs) ─────────────────────────────────────
// Results: 0 ok, 1 not a V2 backup, 2 wrong password or damaged file, 3 I/O error.
// The file descriptors belong to Kotlin (ParcelFileDescriptor): Rust never closes them.

const BACKUP_OK: jint = 0;
const BACKUP_NOT_V2: jint = 1;
const BACKUP_WRONG_PASSWORD: jint = 2;
const BACKUP_IO: jint = 3;

#[cfg(unix)]
fn borrowed_file(fd: jint) -> std::mem::ManuallyDrop<std::fs::File> {
    use std::os::fd::FromRawFd;
    // SAFETY: Kotlin keeps the descriptor open for the whole call; ManuallyDrop never closes it.
    std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(fd) })
}

fn backup_code(result: Result<(), crate::backup::BackupError>) -> jint {
    use crate::backup::BackupError::*;
    match result {
        Ok(()) => BACKUP_OK,
        Err(NotV2) => BACKUP_NOT_V2,
        Err(WrongPasswordOrCorrupt) => BACKUP_WRONG_PASSWORD,
        Err(Io(_)) => BACKUP_IO,
    }
}

#[cfg(unix)]
#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeBackup_nativeEncrypt<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    in_path: JString<'local>,
    out_fd: jint,
    password: jni::objects::JByteArray<'local>,
) -> jint {
    let result = catch_unwind(AssertUnwindSafe(|| -> jint {
        let Ok(path) = env.get_string(&in_path).map(String::from) else { return BACKUP_IO };
        let Ok(pw) = env.convert_byte_array(&password).map(zeroize::Zeroizing::new) else { return BACKUP_IO };
        let Ok(input) = std::fs::File::open(path) else { return BACKUP_IO };
        let mut out = borrowed_file(out_fd);
        let writer = std::io::BufWriter::new(&mut *out);
        backup_code(crate::backup::encrypt(
            std::io::BufReader::new(input),
            writer,
            &pw,
            crate::backup::DEFAULT_PARAMS,
        ))
    }));
    result.unwrap_or(BACKUP_IO)
}

#[cfg(unix)]
#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeBackup_nativeDecrypt<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    in_fd: jint,
    out_path: JString<'local>,
    password: jni::objects::JByteArray<'local>,
) -> jint {
    let result = catch_unwind(AssertUnwindSafe(|| -> jint {
        let Ok(path) = env.get_string(&out_path).map(String::from) else { return BACKUP_IO };
        let Ok(pw) = env.convert_byte_array(&password).map(zeroize::Zeroizing::new) else { return BACKUP_IO };
        let Ok(output) = std::fs::File::create(&path) else { return BACKUP_IO };
        let mut input = borrowed_file(in_fd);
        let code = backup_code(crate::backup::decrypt(
            std::io::BufReader::new(&mut *input),
            std::io::BufWriter::new(output),
            &pw,
        ));
        if code != BACKUP_OK {
            // Never leave half-decrypted data behind.
            let _ = std::fs::remove_file(&path);
        }
        code
    }));
    result.unwrap_or(BACKUP_IO)
}

// ── Safe Zone gallery (core/src/vault.rs) ────────────────────────────
// Encrypt results: 0 ok, 2 bad key or data, 3 I/O error. Reader handles point to a
// Mutex<vault::Reader>; Kotlin closes each one exactly once.

type VaultHandle = Mutex<crate::vault::Reader>;

fn vault_code(result: Result<(), crate::vault::VaultError>) -> jint {
    match result {
        Ok(()) => BACKUP_OK,
        Err(crate::vault::VaultError::Io(_)) => BACKUP_IO,
        Err(_) => BACKUP_WRONG_PASSWORD,
    }
}

#[cfg(unix)]
#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeEncryptFd<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    in_fd: jint,
    plain_len: jlong,
    out_path: JString<'local>,
    key: jni::objects::JByteArray<'local>,
    wrapped: jni::objects::JByteArray<'local>,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| -> jint {
        let Ok(path) = env.get_string(&out_path).map(String::from) else { return BACKUP_IO };
        let Ok(key) = env.convert_byte_array(&key).map(zeroize::Zeroizing::new) else { return BACKUP_IO };
        let Ok(wrapped) = env.convert_byte_array(&wrapped) else { return BACKUP_IO };
        let Ok(output) = std::fs::File::create(&path) else { return BACKUP_IO };
        let mut input = borrowed_file(in_fd);
        let code = vault_code(crate::vault::encrypt(
            std::io::BufReader::new(&mut *input),
            plain_len.max(0) as u64,
            std::io::BufWriter::new(output),
            &key,
            &wrapped,
        ));
        if code != BACKUP_OK {
            let _ = std::fs::remove_file(&path);
        }
        code
    }))
    .unwrap_or(BACKUP_IO)
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeEncryptBytes<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data: jni::objects::JByteArray<'local>,
    out_path: JString<'local>,
    key: jni::objects::JByteArray<'local>,
    wrapped: jni::objects::JByteArray<'local>,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| -> jint {
        let Ok(path) = env.get_string(&out_path).map(String::from) else { return BACKUP_IO };
        let Ok(data) = env.convert_byte_array(&data).map(zeroize::Zeroizing::new) else { return BACKUP_IO };
        let Ok(key) = env.convert_byte_array(&key).map(zeroize::Zeroizing::new) else { return BACKUP_IO };
        let Ok(wrapped) = env.convert_byte_array(&wrapped) else { return BACKUP_IO };
        let Ok(output) = std::fs::File::create(&path) else { return BACKUP_IO };
        let code = vault_code(crate::vault::encrypt(
            data.as_slice(),
            data.len() as u64,
            std::io::BufWriter::new(output),
            &key,
            &wrapped,
        ));
        if code != BACKUP_OK {
            let _ = std::fs::remove_file(&path);
        }
        code
    }))
    .unwrap_or(BACKUP_IO)
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeWrappedKey<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
) -> jni::sys::jbyteArray {
    catch_unwind(AssertUnwindSafe(|| {
        let Ok(path) = env.get_string(&path).map(String::from) else { return std::ptr::null_mut() };
        match crate::vault::wrapped_key(&path) {
            Ok(bytes) => env.byte_array_from_slice(&bytes).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut()),
            Err(_) => std::ptr::null_mut(),
        }
    }))
    .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeOpen<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    path: JString<'local>,
    key: jni::objects::JByteArray<'local>,
) -> jlong {
    catch_unwind(AssertUnwindSafe(|| -> jlong {
        let Ok(path) = env.get_string(&path).map(String::from) else { return 0 };
        let Ok(key) = env.convert_byte_array(&key).map(zeroize::Zeroizing::new) else { return 0 };
        match crate::vault::Reader::open(&path, &key) {
            Ok(reader) => Box::into_raw(Box::new(Mutex::new(reader))) as jlong,
            Err(_) => 0,
        }
    }))
    .unwrap_or(0)
}

fn with_vault<R>(handle: jlong, f: impl FnOnce(&mut crate::vault::Reader) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    // SAFETY: a non-zero handle comes from nativeOpen and is used until nativeClose.
    let reader = unsafe { &*(handle as *const VaultHandle) };
    let mut guard = reader.lock().unwrap_or_else(|p| p.into_inner());
    Some(f(&mut guard))
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeLength(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jlong {
    catch_unwind(|| with_vault(handle, |r| r.len() as jlong).unwrap_or(-1)).unwrap_or(-1)
}

/// Reads into `buf[off..off+len]`; returns the bytes read, 0 at the end, -1 on error.
#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeReadAt<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    handle: jlong,
    offset: jlong,
    buf: jni::objects::JByteArray<'local>,
    off: jint,
    len: jint,
) -> jint {
    catch_unwind(AssertUnwindSafe(|| -> jint {
        if offset < 0 || off < 0 || len < 0 {
            return -1;
        }
        let mut tmp = zeroize::Zeroizing::new(vec![0u8; len as usize]);
        let Some(Ok(n)) = with_vault(handle, |r| r.read_at(offset as u64, &mut tmp)) else { return -1 };
        // SAFETY: u8 and i8 have the same layout.
        let signed: &[i8] = unsafe { std::slice::from_raw_parts(tmp.as_ptr() as *const i8, n) };
        match env.set_byte_array_region(&buf, off, signed) {
            Ok(()) => n as jint,
            Err(_) => -1,
        }
    }))
    .unwrap_or(-1)
}

#[no_mangle]
pub extern "system" fn Java_app_uamo_ynotes_core_NativeVault_nativeClose(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle != 0 {
        // SAFETY: see with_vault; Kotlin forgets the handle after this call.
        drop(unsafe { Box::from_raw(handle as *mut VaultHandle) });
    }
}
