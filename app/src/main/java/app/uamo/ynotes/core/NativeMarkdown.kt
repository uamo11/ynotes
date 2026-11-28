package app.uamo.ynotes.core

/** Card preview Markdown parser in the Rust core (core/src/markdown.rs). */
object NativeMarkdown {
    const val BOLD = 1
    const val ITALIC = 2
    const val STRIKE = 3
    const val CODE = 4
    const val HEADER_1 = 5
    const val HEADER_2 = 6
    const val HEADER_3 = 7
    const val QUOTE = 8

    /**
     * The clean text and its spans as `start, end, style` triples (UTF-16 offsets), or null if
     * the native library is not available or fails, so the caller can use the Kotlin parser.
     */
    fun preview(text: String): Pair<String, IntArray>? {
        if (!NativeCore.isAvailable) return null
        return try {
            val result = nativePreview(text)
            (result[0] as String) to (result[1] as IntArray)
        } catch (_: Throwable) {
            null
        }
    }

    @JvmStatic
    private external fun nativePreview(text: String): Array<Any>
}
