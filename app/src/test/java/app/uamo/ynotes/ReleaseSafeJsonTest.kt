package app.uamo.ynotes

import app.uamo.ynotes.utils.BackupManager
import app.uamo.ynotes.vault.VaultItem
import app.uamo.ynotes.vault.VaultStore
import org.junit.Assert.assertEquals
import org.junit.Test

/** JSON that must survive R8 in release builds: backup manifests and the gallery index. */
class ReleaseSafeJsonTest {
    @Test
    fun manifestWithObfuscatedKeysFromOldReleases() {
        // What a release build wrote when R8 renamed BackupManifest's fields.
        val json = """
            {"a":1,"b":1700000000000,"c":2,
             "d":[{"id":"n1","title":"Hola","body":"mundo","isSecret":false},
                  {"id":"n2","title":"Secreto","body":"x","isSecret":true}],
             "e":[{"id":"b1","name":"Cuaderno"}],
             "f":[{"packageName":"com.example","name":"Ejemplo"}]}
        """.trimIndent()
        val m = BackupManager.parseManifest(json)!!
        assertEquals(listOf("n1", "n2"), m.notes.map { it.id })
        assertEquals("Cuaderno", m.books.single().name)
        assertEquals("com.example", m.hiddenApps.single().packageName)
        assertEquals(2, m.noteCount)
    }

    @Test
    fun manifestWithRealKeys() {
        val json = """{"version":1,"notes":[{"id":"n1","title":"t","body":"b"}],"books":[],"hiddenApps":[]}"""
        assertEquals("n1", BackupManager.parseManifest(json)!!.notes.single().id)
    }

    @Test
    fun galleryIndexRoundTrip() {
        val items = listOf(
            VaultItem("a", isVideo = false, mime = "image/jpeg", addedAt = 1L, sizeBytes = 10L),
            VaultItem("b", isVideo = true, mime = "video/mp4", addedAt = 2L, durationMs = 61_000L, sizeBytes = 99L)
        )
        assertEquals(items, VaultStore.decodeIndex(VaultStore.encodeIndex(items)))
    }
}
