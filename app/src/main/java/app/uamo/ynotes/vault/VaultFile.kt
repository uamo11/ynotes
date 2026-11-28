package app.uamo.ynotes.vault

import android.media.MediaDataSource
import app.uamo.ynotes.core.NativeVault
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.io.InputStream

/** An open encrypted gallery file: random-access reads, decrypted by the Rust core. */
class VaultFile private constructor(private var handle: Long) : Closeable {
    val length: Long = NativeVault.nativeLength(handle)

    @Synchronized
    fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
        check(handle != 0L) { "closed" }
        val n = NativeVault.nativeReadAt(handle, position, buffer, offset, size)
        if (n < 0) throw IOException("Encrypted file is damaged")
        return n
    }

    fun readAll(): ByteArray {
        require(length <= Int.MAX_VALUE) { "too large" }
        val out = ByteArray(length.toInt())
        var pos = 0
        while (pos < out.size) {
            val n = readAt(pos.toLong(), out, pos, out.size - pos)
            if (n <= 0) break
            pos += n
        }
        return out
    }

    fun inputStream(): InputStream = object : InputStream() {
        private var pos = 0L
        override fun read(): Int {
            val one = ByteArray(1)
            return if (read(one, 0, 1) <= 0) -1 else one[0].toInt() and 0xFF
        }
        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (len == 0) return 0
            val n = readAt(pos, b, off, len)
            if (n <= 0) return -1
            pos += n
            return n
        }
    }

    /** For MediaMetadataRetriever (video thumbnails and duration). */
    fun mediaDataSource(): MediaDataSource = object : MediaDataSource() {
        override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
            if (position >= length) return -1
            val n = this@VaultFile.readAt(position, buffer, offset, size)
            return if (n <= 0) -1 else n
        }
        override fun getSize(): Long = length
        override fun close() {}
    }

    @Synchronized
    override fun close() {
        if (handle != 0L) {
            NativeVault.nativeClose(handle)
            handle = 0L
        }
    }

    companion object {
        /** Opens [file], unwrapping its key with the AndroidKeyStore; throws if it cannot. */
        fun open(file: File): VaultFile {
            val wrapped = NativeVault.nativeWrappedKey(file.absolutePath)
                ?: throw IOException("Not an encrypted gallery file")
            val key = VaultKeys.unwrap(wrapped)
            try {
                val handle = NativeVault.nativeOpen(file.absolutePath, key)
                if (handle == 0L) throw IOException("Encrypted file is damaged")
                return VaultFile(handle)
            } finally {
                key.fill(0)
            }
        }
    }
}
