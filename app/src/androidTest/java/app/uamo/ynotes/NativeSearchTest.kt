package app.uamo.ynotes

import androidx.test.ext.junit.runners.AndroidJUnit4
import app.uamo.ynotes.core.NativeCore
import app.uamo.ynotes.core.NoteSearchIndex
import app.uamo.ynotes.data.NoteEntity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Runs on a device: proves libynotes_core.so loads and the Rust search answers through JNI. */
@RunWith(AndroidJUnit4::class)
class NativeSearchTest {
    private val notes = listOf(
        NoteEntity(id = "receta", title = "Receta", body = "pan de canción casera"),
        NoteEntity(id = "viaje", title = "Viaje a Japón", body = "maleta y pasaporte"),
        NoteEntity(id = "trabajo", title = "Trabajo", body = "presupuesto del proyecto")
    )

    @Test
    fun nativeLibraryLoads() {
        assertTrue("libynotes_core.so did not load", NativeCore.isAvailable)
    }

    @Test
    fun ignoresAccentsAndCase() {
        assertEquals(listOf("viaje"), NoteSearchIndex().search(notes, notes, "JAPON").map { it.id })
        assertEquals(listOf("receta"), NoteSearchIndex().search(notes, notes, "cancion").map { it.id })
    }

    @Test
    fun toleratesTypos() {
        assertEquals(listOf("trabajo"), NoteSearchIndex().search(notes, notes, "presupusto").map { it.id })
    }

    @Test
    fun searchesManyNotesAfterClear() {
        val many = (1..2000).map { NoteEntity(id = "n$it", title = "Nota $it", body = "texto número $it") }
        val index = NoteSearchIndex()
        assertEquals(2000, index.search(many, many, "nota").size)
        index.clear()
        assertEquals("n1999", index.search(many, many, "1999").first().id)
        index.close()
    }
}
