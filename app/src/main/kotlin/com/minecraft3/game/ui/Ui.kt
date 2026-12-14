package com.minecraft3.game.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.Typeface
import java.util.Random

/**
 * Shared UI constants. One "logic pixel" = [s] screen pixels, so the blocky look scales with the screen.
 * All art in this package is original (generated in code); the font is VT323 (SIL OFL, see assets/fonts).
 */
object Ui {
    /** Scale for menus. */
    var s = 3
        private set

    /** Scale for the in-game HUD (a bit larger so slots are easy to tap). */
    var hud = 4
        private set

    var font: Typeface = Typeface.MONOSPACE
        private set

    var screenW = 0
        private set
    var screenH = 0
        private set

    fun init(ctx: Context) {
        val dm = ctx.resources.displayMetrics
        screenW = maxOf(dm.widthPixels, dm.heightPixels)
        screenH = minOf(dm.widthPixels, dm.heightPixels)
        s = maxOf(2, Math.round(screenH / 270f))
        hud = maxOf(s, Math.round(screenH / 210f))
        font = try {
            Typeface.createFromAsset(ctx.assets, "fonts/VT323-Regular.ttf")
        } catch (e: Exception) {
            Typeface.MONOSPACE
        }
    }

    /** Button width: 200 logic px like classic menus, but never wider than 80% of the screen. */
    fun buttonW(): Int = minOf(200 * s, (screenW * 0.8f).toInt())

    fun buttonH(): Int = 20 * s
}

/** Small noise tiles used as textures (original, generated). */
object Textures {
    val stone: Bitmap by lazy { noiseTile(0x8B8B8B, 14, 1) }
    val darkStone: Bitmap by lazy { noiseTile(0x3C3C3C, 8, 3) }
    val dirt: Bitmap by lazy { noiseTile(0x6B4A2E, 18, 2) }

    private fun noiseTile(base: Int, amp: Int, seed: Long): Bitmap {
        val n = 16
        val rnd = Random(seed)
        val px = IntArray(n * n)
        for (i in px.indices) {
            val d = rnd.nextInt(amp * 2 + 1) - amp
            val r = (Color.red(base) + d).coerceIn(0, 255)
            val g = (Color.green(base) + d).coerceIn(0, 255)
            val b = (Color.blue(base) + d).coerceIn(0, 255)
            px[i] = Color.rgb(r, g, b)
        }
        return Bitmap.createBitmap(px, n, n, Bitmap.Config.ARGB_8888)
    }

    /** Paint that tiles [bmp] with nearest-neighbour scaling (crisp pixels). */
    fun tiledPaint(bmp: Bitmap, scale: Float): Paint {
        val shader = BitmapShader(bmp, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT)
        val m = Matrix()
        m.setScale(scale, scale)
        shader.setLocalMatrix(m)
        return Paint().apply {
            this.shader = shader
            isFilterBitmap = false
            isAntiAlias = false
        }
    }
}

/** Drawing helpers shared by all widgets. UI thread only. */
object PixelDraw {
    private val fill = Paint().apply { isAntiAlias = false }
    private val textPaint = Paint().apply {
        isAntiAlias = false
        isSubpixelText = false
    }

    fun rect(c: Canvas, l: Float, t: Float, r: Float, b: Float, color: Int) {
        fill.shader = null
        fill.color = color
        c.drawRect(l, t, r, b, fill)
    }

    /** Beveled box: black outline, textured fill, light top/left edge, dark bottom/right edge. */
    fun bevel(
        c: Canvas, l: Float, t: Float, r: Float, b: Float, texture: Paint,
        light: Int, dark: Int, px: Float,
    ) {
        rect(c, l, t, r, b, Color.BLACK)
        val il = l + px
        val it = t + px
        val ir = r - px
        val ib = b - px
        c.drawRect(il, it, ir, ib, texture)
        rect(c, il, it, ir, it + px, light)
        rect(c, il, it, il + px, ib, light)
        rect(c, il, ib - 2 * px, ir, ib, dark)
        rect(c, ir - px, it, ir, ib, dark)
    }

    /** Text with a classic drop shadow. [size] is the font size in px; [cx] is the centre when centered. */
    fun text(
        c: Canvas, str: String, x: Float, baseline: Float, size: Float, color: Int,
        centered: Boolean = true, shadow: Boolean = true, shadowOffset: Float = size / 14f,
    ) {
        textPaint.typeface = Ui.font
        textPaint.textSize = size
        textPaint.textAlign = if (centered) Paint.Align.CENTER else Paint.Align.LEFT
        if (shadow) {
            textPaint.color = Color.argb(255, (Color.red(color) * 0.25f).toInt(),
                (Color.green(color) * 0.25f).toInt(), (Color.blue(color) * 0.25f).toInt())
            c.drawText(str, x + shadowOffset, baseline + shadowOffset, textPaint)
        }
        textPaint.color = color
        c.drawText(str, x, baseline, textPaint)
    }

    /** Baseline that vertically centres text of [size] px inside a box of height [h] starting at [top]. */
    fun centeredBaseline(top: Float, h: Float, size: Float): Float {
        // VT323 cap height is 0.56 em.
        return top + h / 2f + size * 0.56f / 2f
    }
}
