package app.uamo.ynotes

import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.uamo.ynotes.core.NativeBackup
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import kotlin.random.Random

/** Backup format V2 through JNI with real Android file descriptors (as from the file picker). */
@RunWith(AndroidJUnit4::class)
class NativeBackupTest {
    private val dir = InstrumentationRegistry.getInstrumentation().targetContext.cacheDir

    private fun encrypt(plain: File, sealed: File, password: String) =
        ParcelFileDescriptor.open(sealed, ParcelFileDescriptor.MODE_WRITE_ONLY or
            ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE).use {
            NativeBackup.encrypt(plain, it.fd, password)
        }

    private fun decrypt(sealed: File, out: File, password: String) =
        ParcelFileDescriptor.open(sealed, ParcelFileDescriptor.MODE_READ_ONLY).use {
            NativeBackup.decrypt(it.fd, out, password)
        }

    @Test
    fun roundtripAndWrongPassword() {
        val data = Random(7).nextBytes(300_000)
        val plain = File(dir, "plain.zip").apply { writeBytes(data) }
        val sealed = File(dir, "backup.ynotes")
        val out = File(dir, "restored.zip")

        assertEquals(NativeBackup.OK, encrypt(plain, sealed, "contraseña ñ"))
        assertEquals(NativeBackup.MAGIC_V2, String(sealed.readBytes().copyOf(15), Charsets.UTF_8))

        assertEquals(NativeBackup.OK, decrypt(sealed, out, "contraseña ñ"))
        assertArrayEquals(data, out.readBytes())

        assertEquals(NativeBackup.WRONG_PASSWORD, decrypt(sealed, out, "otra"))
        assertFalse("half-decrypted output must be removed", out.exists())
    }

    @Test
    fun v1BackupIsNotV2() {
        val v1 = File(dir, "old.ynotes").apply { writeBytes("YNOTE_BACKUP_V1".toByteArray() + ByteArray(64)) }
        assertEquals(NativeBackup.NOT_V2, decrypt(v1, File(dir, "x.zip"), "pw"))
    }
}
