package app.uamo.ynotes

import androidx.test.ext.junit.runners.AndroidJUnit4
import app.uamo.ynotes.utils.CryptoManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The Safe Zone cipher with the real AndroidKeyStore key. */
@RunWith(AndroidJUnit4::class)
class CryptoDeviceTest {
    @Test
    fun encryptsWithKeyStoreAndDecryptsBack() {
        CryptoManager.clearKeyCache()
        val plain = "contraseña del banco: 1234 🔐"
        val (title, body) = CryptoManager.encryptFields("Secreto", plain)
        assertNotEquals("Secreto", title)
        assertNotEquals(plain, body)
        CryptoManager.clearKeyCache()
        assertEquals("Secreto", CryptoManager.decrypt(title))
        assertEquals(plain, CryptoManager.decrypt(body))
    }
}
