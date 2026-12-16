package com.minecraft3.game

import android.annotation.SuppressLint
import android.content.Context
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView

/** SurfaceView that owns the render thread and forwards surface/touch events to Rust. */
@SuppressLint("ViewConstructor")
class GameView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {
    private var thread: RenderThread? = null

    /** Frames per second measured on the render thread (updated about twice a second). */
    @Volatile var fps = 0
        private set

    /** Per-stage CPU timings from the engine (updated with fps). */
    @Volatile var stats = ""
        private set

    init {
        holder.addCallback(this)
    }

    override fun surfaceCreated(h: SurfaceHolder) {
        NativeBridge.surfaceCreated(h.surface)
    }

    override fun surfaceChanged(h: SurfaceHolder, format: Int, width: Int, height: Int) {
        NativeBridge.surfaceChanged(width, height)
        startThread()
    }

    override fun surfaceDestroyed(h: SurfaceHolder) {
        stopThread()
        NativeBridge.surfaceDestroyed()
    }

    /** Profiling only: renders into a smaller buffer (the system scales it up); 1f restores full size. */
    fun setRenderScale(scale: Float) {
        post {
            if (scale >= 1f) {
                holder.setSizeFromLayout()
            } else {
                holder.setFixedSize((width * scale).toInt().coerceAtLeast(1), (height * scale).toInt().coerceAtLeast(1))
            }
        }
    }

    fun onResumeView() {
        if (holder.surface.isValid) startThread()
    }

    fun onPauseView() = stopThread()

    @Synchronized private fun startThread() {
        if (thread?.isAlive == true) return
        thread = RenderThread { f, s -> fps = f; stats = s }.also { it.start() }
    }

    @Synchronized private fun stopThread() {
        thread?.let {
            it.running = false
            it.join()
        }
        thread = null
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        // Native codes: 0 = down, 1 = move, 2 = up, 3 = cancel all.
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = e.actionIndex
                NativeBridge.touch(0, e.getPointerId(i), e.getX(i), e.getY(i))
            }
            MotionEvent.ACTION_MOVE -> for (i in 0 until e.pointerCount) {
                NativeBridge.touch(1, e.getPointerId(i), e.getX(i), e.getY(i))
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val i = e.actionIndex
                NativeBridge.touch(2, e.getPointerId(i), e.getX(i), e.getY(i))
            }
            MotionEvent.ACTION_CANCEL -> NativeBridge.touch(3, 0, 0f, 0f)
        }
        return true
    }

    private class RenderThread(private val onFps: (Int, String) -> Unit) : Thread("mc3-render") {
        @Volatile var running = true
        override fun run() {
            var frames = 0
            var t0 = System.nanoTime()
            while (running) {
                NativeBridge.frame()
                frames++
                val now = System.nanoTime()
                if (now - t0 >= 500_000_000L) {
                    onFps((frames * 1_000_000_000L / (now - t0)).toInt(), NativeBridge.stats())
                    frames = 0
                    t0 = now
                }
            }
        }
    }
}
