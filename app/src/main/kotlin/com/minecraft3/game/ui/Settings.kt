package com.minecraft3.game.ui

import android.content.Context

/** Persistent user settings (SharedPreferences). */
class Settings(context: Context) {
    private val prefs = context.getSharedPreferences("mc3_settings", Context.MODE_PRIVATE)

    /** 0..100, 50 = default. */
    var sensitivity: Int
        get() = prefs.getInt("sens", 50)
        set(v) = prefs.edit().putInt("sens", v.coerceIn(0, 100)).apply()

    /** 0 = LOW, 1 = BALANCED, 2 = HIGH. Stored now; applied when the renderer has quality tiers (Milestone 03). */
    var quality: Int
        get() = prefs.getInt("quality", 1)
        set(v) = prefs.edit().putInt("quality", v.coerceIn(0, 2)).apply()

    /** In chunks. Stored now; applied when chunks exist (Milestone 02). */
    var renderDistance: Int
        get() = prefs.getInt("dist", 8)
        set(v) = prefs.edit().putInt("dist", v.coerceIn(4, 16)).apply()

    var showFps: Boolean
        get() = prefs.getBoolean("fps", false)
        set(v) = prefs.edit().putBoolean("fps", v).apply()

    /** Multiplier applied to look-drag distance in the engine: 0.2 .. 1.8, 1.0 at 50. */
    fun sensitivityFactor(): Float = 0.2f + 1.6f * (sensitivity / 100f)

    companion object {
        val QUALITY_NAMES = listOf("THẤP", "CÂN BẰNG", "CAO")
    }
}
