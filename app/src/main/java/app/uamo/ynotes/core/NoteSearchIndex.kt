package app.uamo.ynotes.core

import app.uamo.ynotes.data.NoteEntity

/** Loads libynotes_core.so (the Rust core) once; if it cannot load, search falls back to Kotlin. */
internal object NativeCore {
    val isAvailable: Boolean by lazy {
        try {
            System.loadLibrary("ynotes_core")
            true
        } catch (_: Throwable) {
            false
        }
    }
}

/**
 * Note search backed by the Rust core: it ignores accents and case, accepts typos and ranks the
 * results (title matches first). Equally relevant notes keep the order of the list passed in, so
 * the user's sort order still applies among them.
 *
 * The notes are indexed once per list instance, so typing only scores them. Without the native
 * library (JVM unit tests, an unsupported ABI) it uses the previous plain `contains` search.
 */
class NoteSearchIndex {
    private var handle = 0L
    private var indexed: List<NoteEntity>? = null
    private var indexedIds: Map<String, Int> = emptyMap()

    /** `sorted` are the notes in display order; `source` is the list to index (stable instance). */
    @Synchronized
    fun search(source: List<NoteEntity>, sorted: List<NoteEntity>, query: String): List<NoteEntity> {
        if (query.isBlank()) return sorted
        if (!NativeCore.isAvailable) return fallback(sorted, query)
        return try {
            if (handle == 0L) handle = nativeNew()
            if (indexed !== source) {
                nativeSetDocs(
                    handle,
                    Array(source.size) { source[it].id },
                    Array(source.size) { source[it].title },
                    Array(source.size) { source[it].body }
                )
                indexed = source
                indexedIds = source.withIndex().associate { it.value.id to it.index }
            }
            val scores = nativeScores(handle, query)
            sorted
                .filter { note -> indexedIds[note.id]?.let { scores[it] > 0 } == true }
                .sortedByDescending { note -> scores[indexedIds.getValue(note.id)] }
        } catch (_: Throwable) {
            fallback(sorted, query)
        }
    }

    /** Drops the indexed text from native memory (e.g. when the Safe Zone locks). */
    @Synchronized
    fun clear() {
        if (handle != 0L) nativeClear(handle)
        indexed = null
        indexedIds = emptyMap()
    }

    @Synchronized
    fun close() {
        if (handle != 0L) {
            nativeFree(handle)
            handle = 0L
        }
        indexed = null
        indexedIds = emptyMap()
    }

    private fun fallback(notes: List<NoteEntity>, query: String) = notes.filter {
        it.title.contains(query, ignoreCase = true) || it.body.contains(query, ignoreCase = true)
    }

    private external fun nativeNew(): Long
    private external fun nativeFree(handle: Long)
    private external fun nativeSetDocs(
        handle: Long,
        ids: Array<String>,
        titles: Array<String>,
        bodies: Array<String>
    )
    private external fun nativeClear(handle: Long)
    private external fun nativeScores(handle: Long, query: String): IntArray
}
