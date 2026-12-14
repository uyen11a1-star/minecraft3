package com.minecraft3.game.ui

import android.content.Context
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.media.MediaPlayer
import android.util.Log
import android.view.Surface
import android.view.TextureView
import android.widget.FrameLayout
import java.io.File
import java.io.FileNotFoundException

/**
 * Title-screen background: a muted video from assets that loops forever, center-cropped to fill the screen.
 * A static dirt panorama sits underneath, so if the video fails to load the title still looks fine.
 */
class VideoPanorama(context: Context, private val asset: String) : FrameLayout(context) {
    private val video = TextureView(context)
    private var player: MediaPlayer? = null
    private var surface: Surface? = null
    private var prepared = false
    private var wantPlay = true
    private var vw = 0
    private var vh = 0

    init {
        addView(PanoramaView(context), LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        video.alpha = 0f
        video.surfaceTextureListener = object : TextureView.SurfaceTextureListener {
            override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) = startPlayer(st)
            override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) = fit()
            override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                release()
                return true
            }
            override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}
        }
        addView(video, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    /** Play while the title screen is visible, pause otherwise (saves battery). */
    fun setPlaying(play: Boolean) {
        wantPlay = play
        val mp = player ?: return
        if (!prepared) return
        try {
            if (play && !mp.isPlaying) mp.start() else if (!play && mp.isPlaying) mp.pause()
        } catch (_: IllegalStateException) {
        }
    }

    private fun startPlayer(st: SurfaceTexture) {
        release()
        try {
            val mp = MediaPlayer()
            player = mp
            setSource(mp)
            surface = Surface(st).also { mp.setSurface(it) }
            mp.setVolume(0f, 0f)
            mp.isLooping = true
            mp.setOnVideoSizeChangedListener { _, w, h ->
                vw = w
                vh = h
                fit()
            }
            mp.setOnInfoListener { _, what, _ ->
                if (what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) video.animate().alpha(1f).setDuration(400).start()
                false
            }
            mp.setOnErrorListener { _, what, extra ->
                Log.e(TAG, "video error $what/$extra")
                release()
                true
            }
            mp.setOnPreparedListener {
                prepared = true
                if (wantPlay) it.start()
            }
            mp.prepareAsync()
        } catch (e: Exception) {
            Log.e(TAG, "video init failed", e)
            release()
        }
    }

    /** Zero-copy from assets when the file is stored uncompressed; otherwise copy it to the cache once. */
    private fun setSource(mp: MediaPlayer) {
        try {
            context.assets.openFd(asset).use { mp.setDataSource(it.fileDescriptor, it.startOffset, it.length) }
        } catch (_: FileNotFoundException) {
            val f = File(context.cacheDir, asset)
            if (!f.exists()) context.assets.open(asset).use { src -> f.outputStream().use { src.copyTo(it) } }
            mp.setDataSource(f.absolutePath)
        }
    }

    /** TextureView stretches the video to its bounds; scale it back up so it covers the view without distortion. */
    private fun fit() {
        val w = video.width.toFloat()
        val h = video.height.toFloat()
        if (vw == 0 || vh == 0 || w == 0f || h == 0f) return
        val va = vw.toFloat() / vh
        val ra = w / h
        val m = Matrix()
        if (va > ra) m.setScale(va / ra, 1f, w / 2f, h / 2f) else m.setScale(1f, ra / va, w / 2f, h / 2f)
        video.setTransform(m)
    }

    private fun release() {
        prepared = false
        video.animate().cancel()
        video.alpha = 0f
        player?.let {
            try {
                it.release()
            } catch (_: Exception) {
            }
        }
        player = null
        surface?.release()
        surface = null
    }

    private companion object {
        const val TAG = "MC3Video"
    }
}
