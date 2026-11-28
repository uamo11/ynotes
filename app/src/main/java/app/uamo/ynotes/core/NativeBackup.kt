package app.uamo.ynotes.core

import java.io.File

/**
 * Backup encryption in the Rust core (core/src/backup.rs), format V2: Argon2id + AES-256-GCM in
 * 64 KiB chunks. The file descriptors stay owned by the caller.
 */
object NativeBackup {
    const val OK = 0
    const val NOT_V2 = 1
    const val WRONG_PASSWORD = 2
    const val IO_ERROR = 3

    /** Header of a V2 backup; V1 backups start with "YNOTE_BACKUP_V1". */
    const val MAGIC_V2 = "YNOTE_BACKUP_V2"

    val isAvailable: Boolean get() = NativeCore.isAvailable

    fun encrypt(input: File, outFd: Int, password: String): Int =
        withPassword(password) { nativeEncrypt(input.absolutePath, outFd, it) }

    fun decrypt(inFd: Int, output: File, password: String): Int =
        withPassword(password) { nativeDecrypt(inFd, output.absolutePath, it) }

    private inline fun withPassword(password: String, block: (ByteArray) -> Int): Int {
        val bytes = password.toByteArray(Charsets.UTF_8)
        return try {
            block(bytes)
        } catch (_: Throwable) {
            IO_ERROR
        } finally {
            bytes.fill(0)
        }
    }

    @JvmStatic
    private external fun nativeEncrypt(inPath: String, outFd: Int, password: ByteArray): Int

    @JvmStatic
    private external fun nativeDecrypt(inFd: Int, outPath: String, password: ByteArray): Int
}
