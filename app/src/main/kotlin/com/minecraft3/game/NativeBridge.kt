package com.minecraft3.game

import android.view.Surface

/** JNI bridge to the Rust engine (libminecraft3.so). */
object NativeBridge {
    init {
        System.loadLibrary("minecraft3")
        nativeInit()
    }

    @JvmStatic private external fun nativeInit()
    @JvmStatic private external fun nativeSurfaceCreated(surface: Surface)
    @JvmStatic private external fun nativeSurfaceChanged(width: Int, height: Int)
    @JvmStatic private external fun nativeSurfaceDestroyed()
    @JvmStatic private external fun nativeFrame()
    @JvmStatic private external fun nativeStats(): String
    @JvmStatic private external fun nativeSetDebug(mode: Int)
    @JvmStatic private external fun nativeSetSensitivity(value: Float)
    @JvmStatic private external fun nativeTouch(action: Int, pointerId: Int, x: Float, y: Float)

    fun surfaceCreated(surface: Surface) = nativeSurfaceCreated(surface)
    fun surfaceChanged(width: Int, height: Int) = nativeSurfaceChanged(width, height)
    fun surfaceDestroyed() = nativeSurfaceDestroyed()
    fun frame() = nativeFrame()
    fun stats(): String = nativeStats()
    fun setDebug(mode: Int) = nativeSetDebug(mode)
    fun setSensitivity(value: Float) = nativeSetSensitivity(value)
    fun touch(action: Int, pointerId: Int, x: Float, y: Float) = nativeTouch(action, pointerId, x, y)
}
