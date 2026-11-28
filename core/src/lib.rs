//! yNotes native core. The Android app calls it through JNI (see `jni_api`).

pub mod markdown;
pub mod search;

mod jni_api;
