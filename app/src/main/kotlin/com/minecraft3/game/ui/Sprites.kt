package com.minecraft3.game.ui

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect

/** Tiny pixel-art sprites defined as text rows (original art). */
class Sprite(rows: List<String>, palette: Map<Char, Int>) {
    val w = rows[0].length
    val h = rows.size
    val bmp: Bitmap = run {
        val px = IntArray(w * h)
        for (y in 0 until h) for (x in 0 until w) {
            px[y * w + x] = palette[rows[y][x]] ?: Color.TRANSPARENT
        }
        Bitmap.createBitmap(px, w, h, Bitmap.Config.ARGB_8888)
    }
    private val src = Rect(0, 0, w, h)
    private val dst = Rect()
    private val paint = Paint().apply { isFilterBitmap = false; isAntiAlias = false }

    fun draw(c: Canvas, x: Int, y: Int, scale: Int, flipX: Boolean = false) {
        dst.set(x, y, x + w * scale, y + h * scale)
        if (flipX) {
            c.save()
            c.scale(-1f, 1f, (x + w * scale / 2f), 0f)
            c.drawBitmap(bmp, src, dst, paint)
            c.restore()
        } else {
            c.drawBitmap(bmp, src, dst, paint)
        }
    }
}

object Sprites {
    private const val X = 0xFF2A0808.toInt()
    private val heartRows = listOf(
        ".XXX.XXX.",
        "XRRRXRRRX",
        "XRWRRRRRX",
        "XRRRRRRRX",
        "XRRRRRRRX",
        ".XRRRRRX.",
        "..XRRRX..",
        "...XRX...",
        "....X....",
    )
    private val heartPal = mapOf('X' to X, 'R' to 0xFFE02828.toInt(), 'W' to 0xFFFF9A9A.toInt())
    private val heartEmptyPal = mapOf('X' to X, 'R' to 0xFF3A2A2A.toInt(), 'W' to 0xFF3A2A2A.toInt())

    val heartFull: Sprite by lazy { Sprite(heartRows, heartPal) }
    val heartEmpty: Sprite by lazy { Sprite(heartRows, heartEmptyPal) }

    /** Half heart: left half red, right half empty. */
    val heartHalf: Sprite by lazy {
        val rows = heartRows.map { row ->
            row.mapIndexed { i, ch -> if (i > 4 && (ch == 'R' || ch == 'W')) 'E' else ch }.joinToString("")
        }
        Sprite(rows, heartPal + ('E' to 0xFF3A2A2A.toInt()))
    }

    private val foodRows = listOf(
        "...XXXX..",
        "..XBBBBX.",
        ".XBBHBBBX",
        ".XBBBBBBX",
        "..XBBBBX.",
        "..XBBBX..",
        ".XWX.X...",
        "XWWX.....",
        ".XX......",
    )
    private val foodPal = mapOf('X' to 0xFF2A1408.toInt(), 'B' to 0xFFB5651D.toInt(), 'H' to 0xFFE8A55A.toInt(), 'W' to 0xFFE8E0D0.toInt())
    private val foodEmptyPal = mapOf('X' to 0xFF2A1408.toInt(), 'B' to 0xFF3A2A22.toInt(), 'H' to 0xFF3A2A22.toInt(), 'W' to 0xFF3A322C.toInt())

    val foodFull: Sprite by lazy { Sprite(foodRows, foodPal) }
    val foodEmpty: Sprite by lazy { Sprite(foodRows, foodEmptyPal) }
    val foodHalf: Sprite by lazy {
        val rows = foodRows.map { row ->
            row.mapIndexed { i, ch -> if (i > 4 && (ch == 'B' || ch == 'H')) 'E' else ch }.joinToString("")
        }
        Sprite(rows, foodPal + ('E' to 0xFF3A2A22.toInt()))
    }
}
