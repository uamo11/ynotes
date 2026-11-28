package app.uamo.ynotes

import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.uamo.ynotes.core.NativeVault
import app.uamo.ynotes.vault.VaultFile
import app.uamo.ynotes.vault.VaultKeys
import app.uamo.ynotes.vault.VaultStore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import kotlin.random.Random

/** Safe Zone gallery on a device: Rust encryption, AndroidKeyStore-wrapped keys, random reads. */
@RunWith(AndroidJUnit4::class)
class VaultTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun randomAccessReadsWithKeystoreWrappedKey() {
        val data = Random(3).nextBytes(1_200_000) // several 256 KiB chunks
        val out = File(context.cacheDir, "test.yv")
        val (key, wrapped) = VaultKeys.newFileKey()
        assertEquals(NativeVault.OK, NativeVault.nativeEncryptBytes(data, out.absolutePath, key, wrapped))
        // The plain bytes must not appear in the file: look for the first 32 of them.
        val sealed = out.readBytes()
        val probe = data.copyOf(32)
        assertTrue("plain data found in the encrypted file",
            (0..sealed.size - probe.size).none { i -> probe.indices.all { sealed[i + it] == probe[it] } })
        VaultFile.open(out).use { f ->
            assertEquals(data.size.toLong(), f.length)
            val buf = ByteArray(100_000)
            for (pos in listOf(0L, 262_100L, 900_000L, data.size - 50L)) {
                val n = f.readAt(pos, buf, 0, buf.size)
                assertArrayEquals(data.copyOfRange(pos.toInt(), pos.toInt() + n), buf.copyOf(n))
            }
            assertArrayEquals(data, f.readAll())
        }
    }

    @Test
    fun importPhotoAndDecodeIt() = runBlocking {
        val bitmap = Bitmap.createBitmap(640, 480, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.MAGENTA) }
        val png = File(context.cacheDir, "photo.png")
        png.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }

        VaultStore.load(context)
        val before = VaultStore.items.value.size
        assertEquals(1, VaultStore.import(context, listOf(Uri.fromFile(png))))
        val item = VaultStore.items.value.first()
        assertEquals(before + 1, VaultStore.items.value.size)

        val decoded = VaultStore.photo(context, item.id, 4096)
        assertNotNull(decoded)
        assertEquals(640, decoded!!.width)
        // ImageDecoder gives GPU (HARDWARE) bitmaps: copy one to read a pixel.
        assertEquals(Color.MAGENTA, decoded.copy(Bitmap.Config.ARGB_8888, false).getPixel(10, 10))

        // The list survives a reload (it is stored encrypted too), and delete removes the files.
        VaultStore.clearMemory()
        VaultStore.load(context)
        assertTrue(VaultStore.items.value.any { it.id == item.id })
        VaultStore.delete(context, setOf(item.id))
        assertTrue(VaultStore.items.value.none { it.id == item.id })
        assertTrue(!VaultStore.dataFile(context, item.id).exists())
    }
}
