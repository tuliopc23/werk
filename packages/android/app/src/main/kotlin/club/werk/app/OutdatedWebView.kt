package club.werk.app

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.webkit.WebSettings
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import club.werk.app.bridge.AppBridge

/** The web app's layouts need `lh` (Chromium 109), `dvh` (108) and `:has()` (105), none with a fallback. */
private const val MIN_CHROMIUM = 109

private fun chromium(context: Context): Int? =
    Regex("""Chrome/(\d+)""").find(WebSettings.getDefaultUserAgent(context))?.groupValues?.get(1)?.toIntOrNull()

/** False on a WebView too old for the bridge or the page, as Android 7 to 9 may still ship. */
fun webViewUsable(context: Context): Boolean =
    AppBridge.supported() && (chromium(context) ?: MIN_CHROMIUM) >= MIN_CHROMIUM

fun outdatedWebView(context: Context): View {
    val version = chromium(context)?.toString() ?: context.getString(R.string.webview_version_unknown)
    val dp = { v: Float -> TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, context.resources.displayMetrics).toInt() }
    val pad = dp(32f)
    return LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER
        setBackgroundColor(Color.parseColor("#141413"))
        setPadding(pad, pad, pad, pad)
        addView(
            TextView(context).apply {
                text = context.getString(R.string.webview_too_old, version, MIN_CHROMIUM) + "\n\n" +
                    context.getString(R.string.webview_update)
                setTextColor(Color.parseColor("#F3F2EE"))
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 18f)
            },
        )
        addView(
            Button(context).apply {
                text = context.getString(R.string.webview_open_store)
                isAllCaps = false
                setTextColor(Color.parseColor("#141413"))
                background = GradientDrawable().apply {
                    setColor(Color.parseColor("#E64415"))
                    cornerRadius = dp(999f).toFloat()
                }
                setPadding(dp(28f), dp(12f), dp(28f), dp(12f))
                isFocusable = true
                isFocusableInTouchMode = true
                setOnClickListener {
                    val market = Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=com.google.android.webview"))
                    val web = Intent(Intent.ACTION_VIEW, Uri.parse("https://play.google.com/store/apps/details?id=com.google.android.webview"))
                    try {
                        context.startActivity(market)
                    } catch (_: ActivityNotFoundException) {
                        runCatching { context.startActivity(web) }
                    }
                }
            },
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { topMargin = dp(24f) },
        )
    }
}
