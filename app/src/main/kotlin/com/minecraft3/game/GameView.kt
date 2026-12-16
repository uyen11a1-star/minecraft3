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

    /**
     * 0 = LOW (fixed 60% resolution), 1 = BALANCED (starts at full resolution and steps down while FPS stays low),
     * 2 = HIGH (always full resolution).
     */
    var quality = 1
        set(v) {
            field = v
            samples = 0
            lowSamples = 0
            stepIdx = 0
            applyScale(if (v == 0) STEPS.last() else 1f)
        }
    private var stepIdx = 0
    private var samples = 0
    private var lowSamples = 0
    private var pendingScale = 1f

    /** Called every 0.5 s from the render thread. */
    private fun adapt(fps: Int) {
        if (quality != 1) return
        if (++samples < 12) return // let the world load before judging
        if (fps < LOW_FPS && stepIdx < STEPS.lastIndex) {
            if (++lowSamples >= 4) {
                lowSamples = 0
                samples = 6 // wait about 3 s before the next step
                stepIdx++
                applyScale(STEPS[stepIdx])
            }
        } else {
            lowSamples = 0
        }
    }

    /** Renders into a smaller buffer that the system scales up; 1f restores full size. Touches stay in view pixels. */
    private fun applyScale(scale: Float) {
        post {
            if (width == 0 || height == 0) {
                pendingScale = scale // not laid out yet, applied in onSizeChanged
            } else if (scale >= 1f) {
                holder.setSizeFromLayout()
            } else {
                holder.setFixedSize((width * scale).toInt().coerceAtLeast(1), (height * scale).toInt().coerceAtLeast(1))
            }
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w > 0 && h > 0 && pendingScale < 1f) {
            val s = pendingScale
            pendingScale = 1f
            applyScale(s)
        }
    }

    private companion object {
        val STEPS = floatArrayOf(1f, 0.85f, 0.7f, 0.6f)
        const val LOW_FPS = 28
    }

    init {
        holder.addCallback(this)
    }

    override fun surfaceCreated(h: SurfaceHolder) {
        NativeBridge.surfaceCreated(h.surface)
    }

    override fun surfaceChanged(h: SurfaceHolder, format: Int, width: Int, height: Int) {
        // Touches arrive in view pixels, so tell the input code the view width even when the buffer is smaller.
        NativeBridge.surfaceChanged(this.width, this.height)
        startThread()
    }

    override fun surfaceDestroyed(h: SurfaceHolder) {
        stopThread()
        NativeBridge.surfaceDestroyed()
    }

    fun onResumeView() {
        if (holder.surface.isValid) startThread()
    }

    fun onPauseView() = stopThread()

    @Synchronized private fun startThread() {
        if (thread?.isAlive == true) return
        thread = RenderThread { f, s ->
            fps = f
            stats = s
            adapt(f)
        }.also { it.start() }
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
