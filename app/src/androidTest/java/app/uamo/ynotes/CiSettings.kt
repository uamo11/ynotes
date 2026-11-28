package app.uamo.ynotes

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Test
import org.junit.runner.RunWith

/** Marks CI helpers that the normal test run skips (`-e notAnnotation app.uamo.ynotes.CiOnly`). */
annotation class CiOnly

/**
 * Not a check: tools/emulator-test.sh calls it to switch the theme (`-e theme WHITE|GRAY|AMOLED`)
 * and Ultra RAM mode (`-e ultraRam true|false`) before taking screenshots and memory readings.
 */
@CiOnly
@RunWith(AndroidJUnit4::class)
class CiSettings {
    @Test
    fun apply() {
        val args = InstrumentationRegistry.getArguments()
        val prefs = InstrumentationRegistry.getInstrumentation().targetContext
            .getSharedPreferences("yNotesPrefs", Context.MODE_PRIVATE)
        prefs.edit().apply {
            args.getString("theme")?.let { putString("APP_THEME_V2", it) }
            args.getString("ultraRam")?.let { putBoolean("ULTRA_RAM", it.toBoolean()) }
        }.commit()
    }
}
