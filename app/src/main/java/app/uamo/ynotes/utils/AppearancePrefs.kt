package app.uamo.ynotes.utils

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Small look options shared by Settings and the home screen. */
object AppearancePrefs {
    private const val PREFS = "yNotesPrefs"
    private const val KEY_FAB_WITH_TEXT = "FAB_WITH_TEXT"

    private val _fabWithText = MutableStateFlow(false)
    /** New note button: "＋ Agregar nota" (wide, easier to long-press) instead of only "＋". */
    val fabWithText: StateFlow<Boolean> = _fabWithText.asStateFlow()

    fun init(context: Context) {
        _fabWithText.value = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getBoolean(KEY_FAB_WITH_TEXT, false)
    }

    fun setFabWithText(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putBoolean(KEY_FAB_WITH_TEXT, enabled).apply()
        _fabWithText.value = enabled
    }
}
