package com.minecraft3.game.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.view.View

/**
 * EXTENSION POINT for the title-screen background (the rotating/parallax panorama).
 *
 * Implement this interface and assign it to `PanoramaView.provider` (see MainActivity) to replace the
 * placeholder. If [animated] is true the view redraws every frame and [timeNanos] drives the motion.
 */
interface PanoramaProvider {
    val animated: Boolean
    fun draw(canvas: Canvas, width: Int, height: Int, timeNanos: Long)
}

/** Placeholder: static tiled dirt with a dark vignette. [dark] 0..1 = how much to darken. */
class StaticDirtPanorama(private val dark: Float = 0.45f) : PanoramaProvider {
    override val animated = false
    private val tile = Textures.tiledPaint(Textures.dirt, 1f)
    private val shade = Paint()
    private var lastScale = -1f

    override fun draw(canvas: Canvas, width: Int, height: Int, timeNanos: Long) {
        val scale = Ui.s.toFloat() * 2f
        if (scale != lastScale) {
            val p = Textures.tiledPaint(Textures.dirt, scale)
            tile.shader = p.shader
            lastScale = scale
        }
        canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), tile)
        val a = (dark * 255).toInt().coerceIn(0, 255)
        shade.shader = LinearGradient(0f, 0f, 0f, height.toFloat(), (a shl 24), ((a + 60).coerceAtMost(255) shl 24), Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), shade)
    }
}

class PanoramaView(context: Context, var provider: PanoramaProvider = StaticDirtPanorama()) : View(context) {
    override fun onDraw(c: Canvas) {
        provider.draw(c, width, height, System.nanoTime())
        if (provider.animated) postInvalidateOnAnimation()
    }
}
