package app.unhush

import android.content.Context
import android.os.Build
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalDensity

@get:ChecksSdkIntAtLeast(api = 31)
val dynamicColors = Build.VERSION.SDK_INT >= 31

fun parseColor(hex: String) = Color(0xFF000000 or hex.removePrefix("#").toLong(16))

@RequiresApi(31)
fun phoneColors(context: Context, dark: Boolean) = if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)

/** `colors` boşsa telefonun kendi renkleri (Material You), açık/koyu görünüme uyar. Hazır paletler hep koyudur. */
@Composable
fun UnhushTheme(colors: Map<String, String>?, content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val context = LocalContext.current
    val scheme = when {
        colors != null -> remember(colors) { scheme(colors) }
        dynamicColors -> phoneColors(context, dark)
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colorScheme = scheme, content = content)
}

private fun scheme(c: Map<String, String>): ColorScheme {
    fun of(role: String) = c[role]?.let(::parseColor) ?: Color.Magenta
    return darkColorScheme(
        primary = of("primary"), onPrimary = of("on_primary"), primaryContainer = of("primary_container"), onPrimaryContainer = of("on_primary_container"),
        secondary = of("secondary"), onSecondary = of("on_secondary"), secondaryContainer = of("secondary_container"),
        onSecondaryContainer = of("on_secondary_container"), tertiary = of("tertiary"), onTertiary = of("on_tertiary"),
        tertiaryContainer = of("tertiary_container"), onTertiaryContainer = of("on_tertiary_container"),
        background = of("background"), onBackground = of("on_surface"), surface = of("surface"), onSurface = of("on_surface"),
        surfaceVariant = of("surface_container_highest"), onSurfaceVariant = of("on_surface_variant"), surfaceTint = of("primary"),
        outline = of("outline"), outlineVariant = of("outline_variant"), error = of("error"), onError = of("on_error"),
        errorContainer = of("error_container"), onErrorContainer = of("on_error_container"),
        surfaceBright = of("surface_bright"), surfaceDim = of("surface_dim"), surfaceContainer = of("surface_container"),
        surfaceContainerHigh = of("surface_container_high"), surfaceContainerHighest = of("surface_container_highest"),
        surfaceContainerLow = of("surface_container_low"), surfaceContainerLowest = of("surface_container_lowest"),
    )
}

/** Material Symbols; masaüstüyle aynı alt küme. */
enum class Icon(val code: Int) {
    Home(0xe9b2), Globe(0xe80b), Shield(0xe9e0), Tune(0xe429), Settings(0xe8b8), Code(0xe86f), Power(0xf8c7), Check(0xf0be), Cancel(0xe888), Refresh(0xe5d5),
    Warning(0xf083), Info(0xe88e), Close(0xe5cd), Add(0xe145), Copy(0xe14d), Search(0xef7a),
}

private val symbols = FontFamily(Font(R.font.icons))

/** Yalnız görüntü: anlamı yanındaki yazı ya da saran düğme taşır. */
@Composable
fun Symbol(icon: Icon, modifier: Modifier = Modifier, size: Dp = 24.dp, color: Color = Color.Unspecified) {
    val sp = with(LocalDensity.current) { size.toSp() } // simge yazı boyutu ayarıyla büyümesin
    Text(String(Character.toChars(icon.code)), modifier.clearAndSetSemantics {}, color, fontFamily = symbols, fontSize = sp, lineHeight = sp)
}
