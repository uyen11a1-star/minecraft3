package com.minecraft3.game.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.view.MotionEvent
import android.view.View

private const val LIGHT = 0xFFC8C8C8.toInt()
private const val DARK = 0xFF555555.toInt()

/** Stone-style button. */
@SuppressLint("ViewConstructor")
class PixelButton(context: Context, text: String, private val onClick: (PixelButton) -> Unit) : View(context) {
    var label: String = text
        set(v) { field = v; invalidate() }
    private var pressed = false
    private val stone = Textures.tiledPaint(Textures.stone, Ui.s.toFloat())
    private val stonePressed = Textures.tiledPaint(Textures.darkStone, Ui.s.toFloat() * 1f)
    private val hoverTint = Paint().apply { color = 0x30FFFFFF }

    init { isClickable = true }

    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension(Ui.buttonW(), Ui.buttonH())

    override fun onDraw(c: Canvas) {
        val px = Ui.s.toFloat()
        val tex = if (pressed) stonePressed else stone
        PixelDraw.bevel(c, 0f, 0f, width.toFloat(), height.toFloat(), tex,
            if (pressed) DARK else LIGHT, if (pressed) LIGHT else DARK, px)
        if (pressed) c.drawRect(px, px, width - px, height - px, hoverTint)
        val size = 13f * Ui.s
        PixelDraw.text(c, label, width / 2f,
            PixelDraw.centeredBaseline(0f, height.toFloat(), size), size, if (pressed) 0xFFFFFFA0.toInt() else Color.WHITE)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val inside = e.x >= 0 && e.x <= width && e.y >= 0 && e.y <= height
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_MOVE -> {
                if (pressed != inside) { pressed = inside; invalidate() }
            }
            MotionEvent.ACTION_UP -> {
                val fire = pressed && inside
                pressed = false
                invalidate()
                if (fire) onClick(this)
            }
            MotionEvent.ACTION_CANCEL -> { pressed = false; invalidate() }
        }
        return true
    }
}

/** Horizontal slider with integer values. */
@SuppressLint("ViewConstructor")
class PixelSlider(
    context: Context,
    private val min: Int,
    private val max: Int,
    value: Int,
    private val format: (Int) -> String,
    private val onChange: (Int) -> Unit,
) : View(context) {
    var value: Int = value.coerceIn(min, max)
        private set
    private val track = Textures.tiledPaint(Textures.darkStone, Ui.s.toFloat())
    private val handle = Textures.tiledPaint(Textures.stone, Ui.s.toFloat())

    init { isClickable = true }

    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension(Ui.buttonW(), Ui.buttonH())

    override fun onDraw(c: Canvas) {
        val px = Ui.s.toFloat()
        PixelDraw.bevel(c, 0f, 0f, width.toFloat(), height.toFloat(), track, DARK, LIGHT, px)
        val hw = 8f * Ui.s
        val frac = (value - min).toFloat() / (max - min)
        val hx = px + frac * (width - 2 * px - hw)
        PixelDraw.bevel(c, hx, px, hx + hw, height - px, handle, LIGHT, DARK, px)
        val size = 13f * Ui.s
        PixelDraw.text(c, format(value), width / 2f,
            PixelDraw.centeredBaseline(0f, height.toFloat(), size), size, Color.WHITE)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_MOVE -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                val px = Ui.s.toFloat()
                val hw = 8f * Ui.s
                val frac = ((e.x - px - hw / 2) / (width - 2 * px - hw)).coerceIn(0f, 1f)
                val v = min + Math.round(frac * (max - min))
                if (v != value) { value = v; onChange(v); invalidate() }
            }
        }
        return true
    }
}

/** Centered heading text. */
@SuppressLint("ViewConstructor")
class LabelView(context: Context, var text: String, private val sizeLogic: Float = 14f, private val color: Int = Color.WHITE) : View(context) {
    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension(Ui.buttonW(), (sizeLogic * 1.4f * Ui.s).toInt())
    override fun onDraw(c: Canvas) {
        val size = sizeLogic * Ui.s
        PixelDraw.text(c, text, width / 2f, PixelDraw.centeredBaseline(0f, height.toFloat(), size), size, color)
    }
}

/** Original blocky logo: extruded stone-coloured lettering. */
@SuppressLint("ViewConstructor")
class LogoView(context: Context, private val text: String) : View(context) {
    private val paint = Paint().apply { isAntiAlias = false }

    override fun onMeasure(w: Int, h: Int) =
        setMeasuredDimension(minOf(Ui.screenW * 9 / 10, 320 * Ui.s), 44 * Ui.s)

    override fun onDraw(c: Canvas) {
        val s = Ui.s.toFloat()
        val size = 40f * s
        paint.typeface = Ui.font
        paint.textSize = size
        paint.textAlign = Paint.Align.CENTER
        val cx = width / 2f - 2 * s
        val base = height * 0.78f
        // outline + extrusion (dark), then lit face on top
        paint.style = Paint.Style.FILL
        paint.shader = null
        for (i in 6 downTo 1) {
            paint.color = if (i == 6) Color.BLACK else 0xFF3A3A3A.toInt()
            c.drawText(text, cx + i * s * 0.6f, base + i * s * 0.6f, paint)
        }
        paint.shader = LinearGradient(0f, base - size * 0.6f, 0f, base, 0xFFE4E4E4.toInt(), 0xFF8E8E8E.toInt(), Shader.TileMode.CLAMP)
        c.drawText(text, cx, base, paint)
        paint.shader = null
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = s * 0.9f
        paint.color = 0xFF222222.toInt()
        c.drawText(text, cx, base, paint)
        paint.style = Paint.Style.FILL
    }
}

/** Version / disclaimer text pinned to the bottom corners. Does not take touches. */
@SuppressLint("ViewConstructor")
class FooterView(context: Context, private val left: String, private val right: String) : View(context) {
    override fun onDraw(c: Canvas) {
        val size = 9f * Ui.s
        val m = 3f * Ui.s
        PixelDraw.text(c, left, m, height - m, size, 0xFFDDDDDD.toInt(), centered = false)
        // right-aligned: measure manually
        val p = Paint().apply { typeface = Ui.font; textSize = size }
        PixelDraw.text(c, right, width - m - p.measureText(right), height - m, size, 0xFFDDDDDD.toInt(), centered = false)
    }
}
