package app.uamo.ynotes.vault

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec
import java.io.File
import kotlin.math.min

/**
 * Media3 reads encrypted gallery videos through this: each read decrypts only the 256 KiB chunks
 * it touches (Rust core), so seeking in a 4K video is instant and nothing is written in clear.
 */
@UnstableApi
class VaultDataSource(private val file: File) : BaseDataSource(false) {
    private var vault: VaultFile? = null
    private var uri: Uri? = null
    private var position = 0L
    private var remaining = 0L
    private var opened = false

    override fun open(dataSpec: DataSpec): Long {
        uri = dataSpec.uri
        transferInitializing(dataSpec)
        val f = VaultFile.open(file).also { vault = it }
        if (dataSpec.position > f.length) {
            throw DataSourceException(PlaybackException.ERROR_CODE_IO_READ_POSITION_OUT_OF_RANGE)
        }
        position = dataSpec.position
        remaining = if (dataSpec.length != C.LENGTH_UNSET.toLong()) dataSpec.length else f.length - position
        opened = true
        transferStarted(dataSpec)
        return remaining
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (remaining == 0L) return C.RESULT_END_OF_INPUT
        val n = vault!!.readAt(position, buffer, offset, min(length.toLong(), remaining).toInt())
        if (n <= 0) return C.RESULT_END_OF_INPUT
        position += n
        remaining -= n
        bytesTransferred(n)
        return n
    }

    override fun getUri(): Uri? = uri

    override fun close() {
        vault?.close()
        vault = null
        uri = null
        if (opened) {
            opened = false
            transferEnded()
        }
    }
}
