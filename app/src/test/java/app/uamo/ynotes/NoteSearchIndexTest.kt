package app.uamo.ynotes

import app.uamo.ynotes.core.NoteSearchIndex
import app.uamo.ynotes.data.NoteEntity
import org.junit.Assert.assertEquals
import org.junit.Test

/** On the JVM the Rust library is absent, so this checks the Kotlin fallback path. */
class NoteSearchIndexTest {
    private val notes = listOf(
        NoteEntity(id = "1", title = "Compras", body = "leche y pan"),
        NoteEntity(id = "2", title = "Trabajo", body = "reunión del lunes"),
        NoteEntity(id = "3", title = "Pan casero", body = "receta")
    )

    @Test
    fun blankQueryReturnsSortedListUnchanged() {
        val sorted = notes.reversed()
        assertEquals(sorted, NoteSearchIndex().search(notes, sorted, "  "))
    }

    @Test
    fun fallbackMatchesTitleOrBodyIgnoringCase() {
        val result = NoteSearchIndex().search(notes, notes, "PAN")
        assertEquals(listOf("1", "3"), result.map { it.id })
    }

    @Test
    fun clearAndCloseAreSafeWithoutNativeLibrary() {
        val index = NoteSearchIndex()
        index.clear()
        index.close()
        assertEquals(listOf("2"), index.search(notes, notes, "lunes").map { it.id })
    }
}
