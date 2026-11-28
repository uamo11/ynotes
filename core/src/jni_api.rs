//! JNI entry points for `app.uamo.ynotes.core.NoteSearchIndex`.
//!
//! The Kotlin object owns a handle: a pointer to a `Mutex<SearchIndex>` created by `nativeNew`
//! and released by `nativeFree`. Panics never cross into the JVM: they become a
//! RuntimeException, and the Kotlin side falls back to its plain search.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::{jint, jintArray, jlong};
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
