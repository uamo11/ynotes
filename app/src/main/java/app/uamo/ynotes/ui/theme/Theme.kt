package app.uamo.ynotes.ui.theme

import android.app.Activity
import android.content.SharedPreferences
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalRippleConfiguration
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes as M3Shapes
import androidx.compose.material3.Switch
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat

/** The three app themes, as in OpenManager: white, gray and pure black (AMOLED). */
enum class AppThemeType(val isDark: Boolean) {
    WHITE(false),
    GRAY(true),
    AMOLED(true)
}

/** Reads and saves the theme. Older versions stored an index of Actual/Google/Samsung styles. */
object ThemePrefs {
    private const val KEY_THEME = "APP_THEME_V2"
    private const val KEY_LEGACY_THEME = "APP_THEME"

    fun load(prefs: SharedPreferences, systemIsDark: Boolean): AppThemeType {
        prefs.getString(KEY_THEME, null)?.let { name ->
            AppThemeType.entries.firstOrNull { it.name == name }?.let { return it }
        }
        // Migration: the old "Actual" style was the AMOLED look; Google and Samsung followed the
        // system, which maps to gray in dark mode and white in light mode.
        val legacy = prefs.getInt(KEY_LEGACY_THEME, 0)
        val migrated = when {
            legacy == 0 -> AppThemeType.AMOLED
            systemIsDark -> AppThemeType.GRAY
            else -> AppThemeType.WHITE
        }
        save(prefs, migrated)
        return migrated
    }

    fun save(prefs: SharedPreferences, theme: AppThemeType) {
        prefs.edit().putString(KEY_THEME, theme.name).apply()
    }
}

val LocalAppTheme = compositionLocalOf { AppThemeType.AMOLED }

/** True while Ultra RAM mode is on: no Material 3 effects (ripples, gradients, animations). */
val LocalUltraRam = compositionLocalOf { false }

private val WhiteColorScheme = lightColorScheme(
    primary = PrimaryAccent,
    secondary = SecondaryAccent,
    tertiary = TertiaryAccent,
    background = Color(0xFFF3F4F6),
    surface = Color.White,
    surfaceVariant = Color(0xFFE5E7EB),
    onPrimary = Color.White,
    onSecondary = Color.White,
    onTertiary = Color.White,
    onBackground = Color(0xFF1F2937),
    onSurface = Color(0xFF1F2937),
    onSurfaceVariant = Color(0xFF4B5563),
    outline = Color(0x1F000000)
)

private val GrayColorScheme = darkColorScheme(
    primary = PrimaryAccent,
    secondary = SecondaryAccent,
    tertiary = TertiaryAccent,
    background = GrayBackground,
    surface = GraySurface,
    surfaceVariant = GraySurfaceVariant,
    onPrimary = Color.White,
    onSecondary = Color.Black,
    onTertiary = Color.White,
    onBackground = GrayTextPrimary,
    onSurface = GrayTextPrimary,
    onSurfaceVariant = GrayTextSecondary,
    outline = GrayBorder
)

private val AmoledColorScheme = darkColorScheme(
    primary = PrimaryAccent,
    secondary = SecondaryAccent,
    tertiary = TertiaryAccent,
    background = AmoledBlack,
    surface = AmoledBlack,
    surfaceVariant = GlassSurface,
    onPrimary = Color.White,
    onSecondary = Color.Black,
    onTertiary = Color.White,
    onBackground = TextPrimary,
    onSurface = TextPrimary,
    onSurfaceVariant = TextSecondary,
    outline = GlassBorder
)

/** Ultra RAM uses the classic (pre-Material 3) look, as OpenManager: small square-ish corners. */
private val CLASSIC_RADIUS = 4.dp

private val ClassicShapes = M3Shapes(
    extraSmall = RoundedCornerShape(2.dp),
    small = RoundedCornerShape(CLASSIC_RADIUS),
    medium = RoundedCornerShape(CLASSIC_RADIUS),
    large = RoundedCornerShape(CLASSIC_RADIUS),
    extraLarge = RoundedCornerShape(CLASSIC_RADIUS)
)

/** A rounded corner of [radius] (Material 3), or at most 4 dp in Ultra RAM mode. */
@Composable
fun appShape(radius: Dp): Shape =
    RoundedCornerShape(if (LocalUltraRam.current) minOf(radius, CLASSIC_RADIUS) else radius)

@Composable
fun appShape(topStart: Dp = 0.dp, topEnd: Dp = 0.dp, bottomEnd: Dp = 0.dp, bottomStart: Dp = 0.dp): Shape {
    val classic = LocalUltraRam.current
    fun r(v: Dp) = if (classic) minOf(v, CLASSIC_RADIUS) else v
    return RoundedCornerShape(topStart = r(topStart), topEnd = r(topEnd), bottomEnd = r(bottomEnd), bottomStart = r(bottomStart))
}

/** Material 3 switch, or a classic checkbox in Ultra RAM mode. */
@Composable
fun AppSwitch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?, enabled: Boolean = true) {
    if (LocalUltraRam.current) {
        Checkbox(checked = checked, onCheckedChange = onCheckedChange, enabled = enabled)
    } else {
        Switch(checked = checked, onCheckedChange = onCheckedChange, enabled = enabled)
    }
}

/** Gradient accent, or a flat color in Ultra RAM mode. */
@Composable
fun accentBrush(gradient: Brush = AuroraPrimary): Brush =
    if (LocalUltraRam.current || !LocalDefaultAccent.current) SolidColor(MaterialTheme.colorScheme.primary) else gradient

/** False when the user picked an accent other than the original violet (no violet gradients then). */
val LocalDefaultAccent = compositionLocalOf { true }

/** The accent to use: the chosen ARGB, or the phone's Material You color (API 31+) for 0. */
@Composable
private fun resolveAccent(argb: Long, dark: Boolean): Color {
    if (argb != 0L) return Color(argb)
    val context = androidx.compose.ui.platform.LocalContext.current
    return if (android.os.Build.VERSION.SDK_INT >= 31) {
        if (dark) androidx.compose.material3.dynamicDarkColorScheme(context).primary
        else androidx.compose.material3.dynamicLightColorScheme(context).primary
    } else {
        PrimaryAccent
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun YNotesTheme(
    themeType: AppThemeType = AppThemeType.AMOLED,
    ultraRam: Boolean = false,
    accentArgb: Long = 0xFF8B5CF6,
    content: @Composable () -> Unit
) {
    val accent = resolveAccent(accentArgb, themeType.isDark)
    val baseScheme = when (themeType) {
        AppThemeType.WHITE -> WhiteColorScheme
        AppThemeType.GRAY -> GrayColorScheme
        // Ultra RAM: opaque cards instead of translucent glass (no blending over the background).
        AppThemeType.AMOLED -> if (ultraRam) AmoledColorScheme.copy(surfaceVariant = AmoledFlatSurface) else AmoledColorScheme
    }
    val colorScheme = baseScheme.copy(primary = accent)

    val view = LocalView.current
    if (!view.isInEditMode) {
        SideEffect {
            val window = (view.context as? Activity)?.window ?: return@SideEffect
            val bgArgb = colorScheme.background.toArgb()
            window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(bgArgb))
            view.setBackgroundColor(bgArgb)
            @Suppress("DEPRECATION")
            window.statusBarColor = bgArgb
            @Suppress("DEPRECATION")
            window.navigationBarColor = bgArgb
            val insetsController = WindowCompat.getInsetsController(window, view)
            insetsController.isAppearanceLightStatusBars = !themeType.isDark
            insetsController.isAppearanceLightNavigationBars = !themeType.isDark
        }
    }

    MaterialTheme(
        colorScheme = colorScheme,
        typography = Typography,
        shapes = if (ultraRam) ClassicShapes else Shapes
    ) {
        CompositionLocalProvider(
            LocalAppTheme provides themeType,
            LocalUltraRam provides ultraRam,
            LocalDefaultAccent provides (accentArgb == 0xFF8B5CF6),
            // Ultra RAM: no ripple animations on every touch.
            LocalRippleConfiguration provides if (ultraRam) null else LocalRippleConfiguration.current,
            content = content
        )
    }
}
