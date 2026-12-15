package com.minecraft3.game.ui

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.MotionEvent
import android.view.View

/**
 * In-game HUD drawn over the game surface: crosshair, hotbar, health, hunger, pause button, FPS.
 *
 * Touches that miss every HUD control are NOT consumed (onTouchEvent returns false), so they fall
 * through to the game view underneath.
 *
 * Health/hunger are placeholders (full) until the gameplay milestone; use [health] / [hunger].
 */
@SuppressLint("ViewConstructor")
class HudView(
    context: Context,
    private val onPause: () -> Unit,
    private val fpsProvider: () -> Int,
    private val statsProvider: () -> String = { "" },
) : View(context) {
    var showFps = false
        set(v) { field = v; invalidate() }
    var selectedSlot = 0
        set(v) { field = v.coerceIn(0, 8); invalidate() }

    /** Half-hearts, 0..20. */
    var health = 20
        set(v) { field = v.coerceIn(0, 20); invalidate() }

    /** Half-drumsticks, 0..20. */
    var hunger = 20
        set(v) { field = v.coerceIn(0, 20); invalidate() }

    private val slotTex = Textures.tiledPaint(Textures.darkStone, Ui.hud.toFloat())
    private val buttonTex = Textures.tiledPaint(Textures.stone, Ui.hud.toFloat())
    private val paint = Paint().apply { isAntiAlias = false }
    private var pausePressed = false
    private var fpsTick = 0L

    private val hs get() = Ui.hud
    private val barW get() = (9 * 20 + 2) * hs
    private val barH get() = 22 * hs
    private val barLeft get() = (width - barW) / 2
    private val barTop get() = height - barH - 3 * hs
    private val pauseSize get() = 18 * hs
    private val pauseLeft get() = width - pauseSize - 3 * hs
    private val pauseTop get() = 3 * hs

    override fun onDraw(c: Canvas) {
        val s = hs
        // crosshair
        val cx = width / 2
        val cy = height / 2
        val arm = 5 * s
        val th = maxOf(1, s / 2) * 1f
        for (pass in 0..1) {
            val col = if (pass == 0) 0x90000000.toInt() else 0xE0FFFFFF.toInt()
            val o = if (pass == 0) th else 0f
            PixelDraw.rect(c, cx - arm - o, cy - th / 2 - o, cx + arm + o, cy + th / 2 + o, col)
            PixelDraw.rect(c, cx - th / 2 - o, cy - arm - o, cx + th / 2 + o, cy + arm + o, col)
        }

        drawHotbar(c)
        drawStatus(c)
        drawPause(c)

        if (showFps) {
            val size = 12f * s
            PixelDraw.text(c, "FPS: ${fpsProvider()}", 3f * s, 12f * s, size, Color.WHITE, centered = false)
            statsProvider().split('\n').forEachIndexed { i, line ->
                PixelDraw.text(c, line, 3f * s, (24f + 11f * i) * s, 9f * s, Color.WHITE, centered = false)
            }
            val now = System.currentTimeMillis()
            if (now - fpsTick > 500) { fpsTick = now; postInvalidateDelayed(500) }
        }
    }

    private fun drawHotbar(c: Canvas) {
        val s = hs
        PixelDraw.rect(c, barLeft.toFloat(), barTop.toFloat(), (barLeft + barW).toFloat(), (barTop + barH).toFloat(), 0x80000000.toInt())
        for (i in 0 until 9) {
            val l = barLeft + (1 + i * 20) * s + 1 * s
            val t = barTop + 3 * s
            PixelDraw.bevel(c, l.toFloat(), t.toFloat(), (l + 18 * s).toFloat(), (t + 18 * s).toFloat(), slotTex,
                0xFF6A6A6A.toInt(), 0xFF202020.toInt(), s.toFloat() / 2f)
        }
        // selection frame
        val sl = barLeft + (1 + selectedSlot * 20) * s
        val st = barTop + 2 * s
        val e = s.toFloat()
        val white = 0xFFFFFFFF.toInt()
        PixelDraw.rect(c, sl.toFloat(), st.toFloat(), sl + 20f * s, st + e, white)
        PixelDraw.rect(c, sl.toFloat(), st + 20f * s - e, sl + 20f * s, st + 20f * s, white)
        PixelDraw.rect(c, sl.toFloat(), st.toFloat(), sl + e, st + 20f * s, white)
        PixelDraw.rect(c, sl + 20f * s - e, st.toFloat(), sl + 20f * s, st + 20f * s, white)
    }

    private fun drawStatus(c: Canvas) {
        val s = hs
        val y = barTop - 11 * s
        for (i in 0 until 10) {
            val x = barLeft + (1 + i * 8) * s
            val v = health - i * 2
            val sp = when { v >= 2 -> Sprites.heartFull; v == 1 -> Sprites.heartHalf; else -> Sprites.heartEmpty }
            sp.draw(c, x, y, s)
        }
        for (i in 0 until 10) {
            val x = barLeft + barW - 1 * s - 9 * s - i * 8 * s
            val v = hunger - i * 2
            val sp = when { v >= 2 -> Sprites.foodFull; v == 1 -> Sprites.foodHalf; else -> Sprites.foodEmpty }
            sp.draw(c, x, y, s)
        }
    }

    private fun drawPause(c: Canvas) {
        val s = hs
        val l = pauseLeft.toFloat()
        val t = pauseTop.toFloat()
        val r = l + pauseSize
        val b = t + pauseSize
        PixelDraw.bevel(c, l, t, r, b, buttonTex,
            if (pausePressed) 0xFF555555.toInt() else 0xFFC8C8C8.toInt(),
            if (pausePressed) 0xFFC8C8C8.toInt() else 0xFF555555.toInt(), s.toFloat() / 2f)
        // "II" icon
        val bw = 3f * s
        val bh = 10f * s
        val top = t + (pauseSize - bh) / 2
        val x1 = l + pauseSize / 2f - 4f * s
        val x2 = l + pauseSize / 2f + 1f * s
        PixelDraw.rect(c, x1 + s * 0.5f, top + s * 0.5f, x1 + bw + s * 0.5f, top + bh + s * 0.5f, 0xFF303030.toInt())
        PixelDraw.rect(c, x2 + s * 0.5f, top + s * 0.5f, x2 + bw + s * 0.5f, top + bh + s * 0.5f, 0xFF303030.toInt())
        PixelDraw.rect(c, x1, top, x1 + bw, top + bh, Color.WHITE)
        PixelDraw.rect(c, x2, top, x2 + bw, top + bh, Color.WHITE)
    }

    private fun hitPause(x: Float, y: Float) =
        x >= pauseLeft && x <= pauseLeft + pauseSize && y >= pauseTop && y <= pauseTop + pauseSize

    private fun hitSlot(x: Float, y: Float): Int {
        if (y < barTop || y > barTop + barH) return -1
        val rel = x - barLeft
        if (rel < 0 || rel > barW) return -1
        return ((rel - hs) / (20 * hs)).toInt().coerceIn(0, 8)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val i = e.actionIndex
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val x = e.getX(i)
                val y = e.getY(i)
                if (hitPause(x, y)) { pausePressed = true; invalidate(); return true }
                val slot = hitSlot(x, y)
                if (slot >= 0) { selectedSlot = slot; return true }
                return false // let the game view handle it
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                if (pausePressed) {
                    pausePressed = false
                    invalidate()
                    if (hitPause(e.getX(i), e.getY(i))) onPause()
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> { pausePressed = false; invalidate() }
        }
        return true
    }
}
