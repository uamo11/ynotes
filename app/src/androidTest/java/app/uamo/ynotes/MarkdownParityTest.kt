package app.uamo.ynotes

import androidx.compose.ui.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import app.uamo.ynotes.core.NativeMarkdown
import app.uamo.ynotes.utils.buildPreview
import app.uamo.ynotes.utils.parseMarkdownPreviewKotlin
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.random.Random

/** The Rust preview parser must give exactly what the Kotlin one gave: same text, same styles. */
@RunWith(AndroidJUnit4::class)
class MarkdownParityTest {
    private val color = Color(0xFF1F2937)

    private fun assertSame(text: String) {
        val native = NativeMarkdown.preview(text)
        assertNotNull("native parser unavailable", native)
        val (clean, spans) = native!!
        assertEquals("input: \"$text\"", parseMarkdownPreviewKotlin(text, color), buildPreview(clean, spans, color))
    }

    @Test
    fun handWrittenCases() {
        listOf(
            "# Título\n## Sub\n### Tres\n#### cuatro\n#sin espacio",
            "> cita con **negrita**\n>sin espacio",
            "- [x] hecho\n- [ ] pendiente\n-[X] pegado\n- [y] no",
            "* punto\n+ más\n- menos\n-sin",
            "a **b** c *d* _e_ ~~f~~ `g`",
            "2 * 3 = 6 y 4*5",
            "***x***", "****", "**a**b**", "*a**b*", "_a_b_", "`a``b`", "~~~a~~~",
            "snake_case_name y **sin cerrar",
            "😀 **sí** ñandú _ü_",
            "línea 1\r\nlínea 2\rlínea 3\n",
            "\n\n# \n",
        ).forEach(::assertSame)
    }

    @Test
    fun randomMarkdownMatches() {
        val pieces = listOf(
            "*", "**", "_", "~", "~~", "`", "#", "## ", " ", "  ", "-", "- [ ] ", "- [x] ", "[", "]",
            ">", "> ", "+ ", "a", "b", "é", "😀", "\n", "\r\n", "\t", "x", "X"
        )
        val random = Random(42)
        repeat(3000) {
            val text = buildString { repeat(random.nextInt(1, 25)) { append(pieces.random(random)) } }
            if (text.isNotBlank()) assertSame(text)
        }
    }
}
