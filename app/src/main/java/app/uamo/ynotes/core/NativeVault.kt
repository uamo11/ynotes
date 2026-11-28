package app.uamo.ynotes.core

/** Safe Zone gallery files in the Rust core (core/src/vault.rs): encrypted, readable anywhere. */
object NativeVault {
    const val OK = 0

    val isAvailable: Boolean get() = NativeCore.isAvailable

    @JvmStatic external fun nativeEncryptFd(inFd: Int, plainLen: Long, outPath: String, key: ByteArray, wrapped: ByteArray): Int
    @JvmStatic external fun nativeEncryptBytes(data: ByteArray, outPath: String, key: ByteArray, wrapped: ByteArray): Int
    @JvmStatic external fun nativeWrappedKey(path: String): ByteArray?
    @JvmStatic external fun nativeOpen(path: String, key: ByteArray): Long
    @JvmStatic external fun nativeLength(handle: Long): Long
    @JvmStatic external fun nativeReadAt(handle: Long, offset: Long, buf: ByteArray, off: Int, len: Int): Int
    @JvmStatic external fun nativeClose(handle: Long)
}
