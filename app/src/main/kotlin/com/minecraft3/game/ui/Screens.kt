package com.minecraft3.game.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout

private fun column(context: Context): LinearLayout = LinearLayout(context).apply {
    orientation = LinearLayout.VERTICAL
    gravity = Gravity.CENTER_HORIZONTAL
}

private fun LinearLayout.addGap(logic: Int, view: View, last: Boolean = false) {
    val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT)
    lp.bottomMargin = if (last) 0 else logic * Ui.s
    addView(view, lp)
}

private fun centerParams() = FrameLayout.LayoutParams(
    FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.CENTER)

/** Title screen. Background is a [PanoramaView] — replace its `provider` to install your own design. */
@SuppressLint("ViewConstructor")
class TitleScreen(
    context: Context,
    val panorama: View,
    version: String,
    onPlay: () -> Unit,
    onSettings: () -> Unit,
    onQuit: () -> Unit,
) : FrameLayout(context) {
    init {
        addView(panorama, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        val col = column(context)
        col.addGap(10, LogoView(context, "MINECRAFT 3"))
        col.addGap(4, PixelButton(context, "Chơi") { onPlay() })
        col.addGap(4, PixelButton(context, "Cài đặt") { onSettings() })
        col.addGap(0, PixelButton(context, "Thoát") { onQuit() }, last = true)
        addView(col, centerParams())
        addView(
            FooterView(context, version, "Dự án độc lập, không liên kết Mojang/Microsoft"),
            LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT),
        )
    }
}

/** Pause overlay shown on top of the running game. Swallows all touches. */
@SuppressLint("ViewConstructor")
class PauseMenu(
    context: Context,
    onResume: () -> Unit,
    onSettings: () -> Unit,
    onQuitToTitle: () -> Unit,
) : FrameLayout(context) {
    init {
        setBackgroundColor(Color.argb(150, 0, 0, 0))
        isClickable = true
        val col = column(context)
        col.addGap(10, LabelView(context, "Tạm dừng", 18f))
        col.addGap(4, PixelButton(context, "Tiếp tục") { onResume() })
        col.addGap(4, PixelButton(context, "Cài đặt") { onSettings() })
        col.addGap(0, PixelButton(context, "Về màn hình chính") { onQuitToTitle() }, last = true)
        addView(col, centerParams())
    }
}

/** Settings screen with an opaque dirt background. */
@SuppressLint("ViewConstructor")
class SettingsScreen(
    context: Context,
    private val settings: Settings,
    private val onSensitivity: (Int) -> Unit,
    private val onShowFps: (Boolean) -> Unit,
    private val onQuality: (Int) -> Unit,
    onDone: () -> Unit,
) : FrameLayout(context) {
    init {
        isClickable = true
        addView(PanoramaView(context, StaticDirtPanorama(0.55f)), LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        val col = column(context)
        col.addGap(8, LabelView(context, "Cài đặt", 18f))
        col.addGap(4, PixelSlider(context, 0, 100, settings.sensitivity, { "Độ nhạy xoay: $it%" }) {
            settings.sensitivity = it
            onSensitivity(it)
        })
        col.addGap(4, PixelButton(context, "Chất lượng: ${Settings.QUALITY_NAMES[settings.quality]}") { b ->
            settings.quality = (settings.quality + 1) % 3
            b.label = "Chất lượng: ${Settings.QUALITY_NAMES[settings.quality]}"
            onQuality(settings.quality)
        })
        col.addGap(4, PixelSlider(context, 4, 16, settings.renderDistance, { "Tầm nhìn: $it chunk" }) {
            settings.renderDistance = it
        })
        col.addGap(4, PixelButton(context, "Hiện FPS: ${if (settings.showFps) "BẬT" else "TẮT"}") { b ->
            settings.showFps = !settings.showFps
            b.label = "Hiện FPS: ${if (settings.showFps) "BẬT" else "TẮT"}"
            onShowFps(settings.showFps)
        })
        col.addGap(0, PixelButton(context, "Xong") { onDone() }, last = true)
        addView(col, centerParams())
        addView(
            FooterView(context, "", "Chất lượng và tầm nhìn sẽ có tác dụng ở các bản sau"),
            LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT),
        )
    }
}
