package app.uamo.ynotes.utils

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Ultra RAM mode, as in OpenManager: the lightest version of the app. It turns off the Material 3
 * effects (ripples, gradients, translucent glass, animations and shared transitions), frees the
 * sound effects and shrinks the in-memory image caches. Turning it off puts everything back.
 */
object PerformanceMode {
    const val PREF_ULTRA_RAM = "ULTRA_RAM"
    private const val PREFS = "yNotesPrefs"

    private val _ultraRam = MutableStateFlow(false)
    val ultraRam: StateFlow<Boolean> = _ultraRam.asStateFlow()
    val isUltraRam: Boolean get() = _ultraRam.value

    /** Reads the saved mode; call it before anything allocates caches or sounds. */
    fun init(context: Context) {
        val enabled = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .getBoolean(PREF_ULTRA_RAM, false)
        _ultraRam.value = enabled
        applyBudgets(enabled)
    }

    fun setUltraRam(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putBoolean(PREF_ULTRA_RAM, enabled).apply()
        _ultraRam.value = enabled
        applyBudgets(enabled)
        if (enabled) {
            SoundManager.release()
            MediaManager.clearCache()
            Runtime.getRuntime().gc()
        } else {
            SoundManager.init(context.applicationContext)
        }
    }

    private fun applyBudgets(enabled: Boolean) {
        MediaManager.setUltraRam(enabled)
        AppCacheManager.setUltraRam(enabled)
        setPreviewCacheUltraRam(enabled)
    }
}
