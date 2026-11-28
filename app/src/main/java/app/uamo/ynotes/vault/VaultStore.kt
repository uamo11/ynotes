package app.uamo.ynotes.vault

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.util.LruCache
import android.util.Size
import app.uamo.ynotes.core.NativeVault
import app.uamo.ynotes.utils.PerformanceMode
import org.json.JSONArray
import org.json.JSONObject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import java.util.UUID

data class VaultItem(
    val id: String,
    val isVideo: Boolean,
    val mime: String,
    val addedAt: Long,
    val durationMs: Long = 0L,
    val sizeBytes: Long = 0L
)

/**
 * The Safe Zone gallery: photos and videos encrypted with the Rust core in filesDir/vault.
 * Each item has `<id>.yv` (the file) and `<id>.thumb.yv` (a small JPEG); the list itself is
 * `index.yv`, also encrypted. Nothing is ever written in clear.
 */
object VaultStore {
    private const val DIR = "vault"
    private const val INDEX = "index.yv"
    private const val THUMB_PX = 360

    private val _items = MutableStateFlow<List<VaultItem>>(emptyList())

    /** Why the last import of a file failed, to show it to the user. */
    @Volatile
    var lastError: String? = null
        private set
    val items: StateFlow<List<VaultItem>> = _items.asStateFlow()

    private val thumbCache = object : LruCache<String, Bitmap>(16 * 1024) {
        override fun sizeOf(key: String, value: Bitmap) = value.byteCount / 1024
    }

    val isAvailable: Boolean get() = NativeVault.isAvailable

    private fun dir(context: Context) = File(context.filesDir, DIR).apply { mkdirs() }
    fun dataFile(context: Context, id: String) = File(dir(context), "$id.yv")
    private fun thumbFile(context: Context, id: String) = File(dir(context), "$id.thumb.yv")

    suspend fun load(context: Context) = withContext(Dispatchers.IO) {
        val index = File(dir(context), INDEX)
        _items.value = if (!index.exists()) emptyList() else try {
            VaultFile.open(index).use { f ->
                decodeIndex(String(f.readAll(), Charsets.UTF_8))
            }
        } catch (e: Exception) {
            e.printStackTrace()
            emptyList()
        }
    }

    private fun encryptBytes(data: ByteArray, out: File) {
        val (key, wrapped) = VaultKeys.newFileKey()
        try {
            val code = NativeVault.nativeEncryptBytes(data, out.absolutePath, key, wrapped)
            if (code != NativeVault.OK) throw IOException("Could not encrypt ($code)")
        } finally {
            key.fill(0)
        }
    }

    private fun saveIndex(context: Context, list: List<VaultItem>) {
        val tmp = File(dir(context), "$INDEX.tmp")
        encryptBytes(encodeIndex(list).toByteArray(Charsets.UTF_8), tmp)
        if (!tmp.renameTo(File(dir(context), INDEX))) throw IOException("Could not save the gallery index")
        _items.value = list
    }

    /** Encrypts the picked photos/videos into the gallery. Returns how many were added. */
    suspend fun import(context: Context, uris: List<Uri>): Int = withContext(Dispatchers.IO) {
        val resolver = context.contentResolver
        val added = mutableListOf<VaultItem>()
        lastError = null
        for (uri in uris) {
            val id = UUID.randomUUID().toString()
            val data = dataFile(context, id)
            try {
                val mime = resolver.getType(uri) ?: "application/octet-stream"
                val isVideo = mime.startsWith("video/")
                val pfd = resolver.openFileDescriptor(uri, "r") ?: throw IOException("Cannot open $uri")
                val size = pfd.use { fd ->
                    val size = fd.statSize
                    if (size < 0) {
                        // Size unknown (e.g. a cloud photo): read it into memory and encrypt that.
                        val bytes = resolver.openInputStream(uri)?.use { input ->
                            val out = ByteArrayOutputStream()
                            val buf = ByteArray(64 * 1024)
                            var total = 0L
                            while (true) {
                                val n = input.read(buf)
                                if (n < 0) break
                                total += n
                                if (total > 512L * 1024 * 1024) throw IOException("File too large")
                                out.write(buf, 0, n)
                            }
                            out.toByteArray()
                        } ?: throw IOException("Cannot read $uri")
                        encryptBytes(bytes, data)
                        bytes.fill(0)
                        return@use bytes.size.toLong()
                    }
                    val (key, wrapped) = VaultKeys.newFileKey()
                    try {
                        val code = NativeVault.nativeEncryptFd(fd.fd, size, data.absolutePath, key, wrapped)
                        if (code != NativeVault.OK) throw IOException("Could not encrypt ($code)")
                    } finally {
                        key.fill(0)
                    }
                    size
                }
                var duration = 0L
                val thumb = if (isVideo) {
                    MediaMetadataRetriever().run {
                        try {
                            setDataSource(context, uri)
                            duration = extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
                            getFrameAtTime(1_000_000, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                        } finally {
                            release()
                        }
                    }
                } else {
                    decodeSampled(context, uri, THUMB_PX)
                }
                thumb?.let { encryptBytes(jpeg(scaleDown(it, THUMB_PX)), thumbFile(context, id)) }
                added += VaultItem(id, isVideo, mime, System.currentTimeMillis(), duration, size)
            } catch (e: Exception) {
                e.printStackTrace()
                lastError = e.message ?: e.javaClass.simpleName
                data.delete()
                thumbFile(context, id).delete()
            }
        }
        if (added.isNotEmpty()) saveIndex(context, added + _items.value)
        added.size
    }

    suspend fun delete(context: Context, ids: Set<String>) = withContext(Dispatchers.IO) {
        ids.forEach { id ->
            dataFile(context, id).delete()
            thumbFile(context, id).delete()
            thumbCache.remove(id)
        }
        saveIndex(context, _items.value.filterNot { it.id in ids })
    }

    suspend fun thumbnail(context: Context, id: String): Bitmap? = withContext(Dispatchers.IO) {
        thumbCache.get(id)?.let { return@withContext it }
        val file = thumbFile(context, id)
        if (!file.exists()) return@withContext null
        try {
            VaultFile.open(file).use { f ->
                val bytes = f.readAll()
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.also {
                    if (!PerformanceMode.isUltraRam) thumbCache.put(id, it)
                }
            }
        } catch (e: Exception) {
            null
        }
    }

    /** A full photo, decoded no larger than [maxPx] on its long side (EXIF rotation applied on API 28+). */
    suspend fun photo(context: Context, id: String, maxPx: Int): Bitmap? = withContext(Dispatchers.IO) {
        try {
            VaultFile.open(dataFile(context, id)).use { f ->
                val bytes = f.readAll()
                if (Build.VERSION.SDK_INT >= 28) {
                    ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
                        val longSide = maxOf(info.size.width, info.size.height)
                        if (longSide > maxPx) {
                            val scale = maxPx.toFloat() / longSide
                            decoder.setTargetSize((info.size.width * scale).toInt(), (info.size.height * scale).toInt())
                        }
                    }
                } else {
                    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
                    val opts = BitmapFactory.Options().apply {
                        inSampleSize = sampleSize(bounds.outWidth, bounds.outHeight, maxPx)
                    }
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
                }
            }
        } catch (e: Exception) {
            e.printStackTrace()
            null
        }
    }

    // The index is written by hand with org.json: Gson reflection broke in release builds, where
    // R8 renames VaultItem's fields and strips the generic type of TypeToken.
    internal fun encodeIndex(list: List<VaultItem>): String = JSONArray().apply {
        list.forEach { item ->
            put(JSONObject().apply {
                put("id", item.id)
                put("isVideo", item.isVideo)
                put("mime", item.mime)
                put("addedAt", item.addedAt)
                put("durationMs", item.durationMs)
                put("sizeBytes", item.sizeBytes)
            })
        }
    }.toString()

    internal fun decodeIndex(json: String): List<VaultItem> {
        val array = JSONArray(json)
        return (0 until array.length()).map { i ->
            val o = array.getJSONObject(i)
            VaultItem(
                id = o.getString("id"),
                isVideo = o.optBoolean("isVideo"),
                mime = o.optString("mime"),
                addedAt = o.optLong("addedAt"),
                durationMs = o.optLong("durationMs"),
                sizeBytes = o.optLong("sizeBytes")
            )
        }
    }

    /** Drops decrypted thumbnails from memory (the Safe Zone locked). */
    fun clearMemory() {
        thumbCache.evictAll()
        _items.value = emptyList()
    }

    private fun sampleSize(w: Int, h: Int, maxPx: Int): Int {
        var sample = 1
        while (maxOf(w, h) / (sample * 2) >= maxPx) sample *= 2
        return sample
    }

    private fun decodeSampled(context: Context, uri: Uri, maxPx: Int): Bitmap? {
        if (Build.VERSION.SDK_INT >= 29) {
            return try {
                context.contentResolver.loadThumbnail(uri, Size(maxPx, maxPx), null)
            } catch (_: Exception) {
                null
            }
        }
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, bounds) }
        val opts = BitmapFactory.Options().apply { inSampleSize = sampleSize(bounds.outWidth, bounds.outHeight, maxPx) }
        return context.contentResolver.openInputStream(uri)?.use { BitmapFactory.decodeStream(it, null, opts) }
    }

    private fun scaleDown(src: Bitmap, maxPx: Int): Bitmap {
        val longSide = maxOf(src.width, src.height)
        if (longSide <= maxPx) return src
        val scale = maxPx.toFloat() / longSide
        return Bitmap.createScaledBitmap(src, (src.width * scale).toInt().coerceAtLeast(1), (src.height * scale).toInt().coerceAtLeast(1), true)
    }

    private fun jpeg(bitmap: Bitmap): ByteArray =
        ByteArrayOutputStream().use { out ->
            bitmap.compress(Bitmap.CompressFormat.JPEG, 82, out)
            out.toByteArray()
        }
}
