package app.uamo.ynotes.utils

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Small look options shared by Settings and the home screen. */
object AppearancePrefs {
    private const val PREFS = "yNotesPrefs"
    private const val KEY_FAB_WITH_TEXT = "FAB_WITH_TEXT"
    private const val KEY_ACCENT = "ACCENT_COLOR"

    /** Accent choices (ARGB). [ACCENT_SYSTEM] follows the phone's Material You color. */
    const val ACCENT_SYSTEM = 0L
    const val ACCENT_DEFAULT = 0xFF8B5CF6 // violet, the original yNotes color
    val ACCENTS = listOf(
        ACCENT_DEFAULT, 0xFF3B82F6, 0xFF06B6D4, 0xFF10B981, 0xFFF59E0B, 0xFFEF4444, 0xFFEC4899, ACCENT_SYSTEM
    )

    private val _accent = MutableStateFlow(ACCENT_DEFAULT)
    /** The app's accent color, chosen in Settings. */
    val accent: StateFlow<Long> = _accent.asStateFlow()

    fun setAccent(context: Context, argb: Long) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putLong(KEY_ACCENT, argb).apply()
        _accent.value = argb
    }

    private val _fabWithText = MutableStateFlow(false)
    /** New note button: "＋ Agregar nota" (wide, easier to long-press) instead of only "＋". */
    val fabWithText: StateFlow<Boolean> = _fabWithText.asStateFlow()

    fun init(context: Context) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        _fabWithText.value = prefs.getBoolean(KEY_FAB_WITH_TEXT, false)
        _accent.value = prefs.getLong(KEY_ACCENT, ACCENT_DEFAULT)
    }

    fun setFabWithText(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putBoolean(KEY_FAB_WITH_TEXT, enabled).apply()
        _fabWithText.value = enabled
    }
}
