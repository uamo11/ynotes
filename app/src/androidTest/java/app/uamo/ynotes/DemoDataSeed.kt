package app.uamo.ynotes

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.uamo.ynotes.data.NoteDatabase
import app.uamo.ynotes.data.NoteEntity
import kotlinx.coroutines.runBlocking
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Not a check: fills the emulator with sample notes and skips the welcome screen, so the CI
 * screenshots taken after the tests show a realistic home screen.
 */
@RunWith(AndroidJUnit4::class)
class DemoDataSeed {
    @Test
    fun seedSampleNotes() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        context.getSharedPreferences("yNotesPrefs", Context.MODE_PRIVATE)
            .edit().putBoolean("HAS_SEEN_WELCOME", true).commit()
        val now = System.currentTimeMillis()
        val samples = listOf(
            "Lista de la compra" to "- [ ] Leche\n- [ ] Pan\n- [x] Café",
            "Ideas para el viaje" to "Japón en primavera: **Kioto**, Osaka y Tokio.",
            "Reunión del lunes" to "Revisar el presupuesto del proyecto y las fechas.",
            "Receta de pan casero" to "500 g de harina, 300 ml de agua, sal y levadura.",
            "Libros pendientes" to "1. Cien años de soledad\n2. Dune"
        )
        val notes = samples.mapIndexed { i, (title, body) ->
            NoteEntity(
                id = "demo-$i",
                title = title,
                body = body,
                createdAt = now - i * 3_600_000L,
                updatedAt = now - i * 3_600_000L,
                isPinned = i == 0
            )
        }
        runBlocking { NoteDatabase.getDatabase(context).noteDao().insertNotes(notes) }
    }
}
