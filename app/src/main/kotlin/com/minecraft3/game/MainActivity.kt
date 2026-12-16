package com.minecraft3.game

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.view.KeyEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.widget.FrameLayout
import com.minecraft3.game.ui.HudView
import com.minecraft3.game.ui.PauseMenu
import com.minecraft3.game.ui.Settings
import com.minecraft3.game.ui.SettingsScreen
import com.minecraft3.game.ui.TitleScreen
import com.minecraft3.game.ui.Ui
import com.minecraft3.game.ui.VideoPanorama

class MainActivity : Activity() {
    private enum class Screen { TITLE, PLAYING, PAUSED, SETTINGS }

    private lateinit var settings: Settings
    private lateinit var game: GameView
    private lateinit var hud: HudView
    private lateinit var title: TitleScreen
    private lateinit var panorama: VideoPanorama
    private lateinit var pause: PauseMenu
    private lateinit var settingsScreen: SettingsScreen
    private var screen = Screen.TITLE
    private var settingsReturn = Screen.TITLE
    private var debugMode = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (Build.VERSION.SDK_INT >= 28) {
            window.attributes.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        Ui.init(this)
        settings = Settings(this)
        NativeBridge.setSensitivity(settings.sensitivityFactor())

        val root = FrameLayout(this)
        val match = { FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT) }

        game = GameView(this)
        hud = HudView(this, onPause = { show(Screen.PAUSED) }, fpsProvider = { game.fps }, statsProvider = { game.stats })
        hud.showFps = settings.showFps

        panorama = VideoPanorama(this, "panorama_loop.mp4")
        title = TitleScreen(
            this, panorama, "MINECRAFT 3 v0.1.0",
            onPlay = { show(Screen.PLAYING) },
            onSettings = { settingsReturn = Screen.TITLE; show(Screen.SETTINGS) },
            onQuit = { finish() },
        )
        pause = PauseMenu(
            this,
            onResume = { show(Screen.PLAYING) },
            onSettings = { settingsReturn = Screen.PAUSED; show(Screen.SETTINGS) },
            onQuitToTitle = { show(Screen.TITLE) },
        )
        settingsScreen = SettingsScreen(
            this, settings,
            onSensitivity = { NativeBridge.setSensitivity(settings.sensitivityFactor()) },
            onShowFps = { hud.showFps = it },
            onDone = { show(settingsReturn) },
        )

        root.addView(game, match())
        root.addView(hud, match())
        root.addView(pause, match())
        root.addView(title, match())
        root.addView(settingsScreen, match())
        setContentView(root)
        show(Screen.TITLE)
    }

    private fun show(target: Screen) {
        screen = target
        val playing = target == Screen.PLAYING || target == Screen.PAUSED ||
            (target == Screen.SETTINGS && settingsReturn == Screen.PAUSED)
        game.visibility = if (playing) View.VISIBLE else View.GONE
        hud.visibility = if (target == Screen.PLAYING || target == Screen.PAUSED) View.VISIBLE else View.GONE
        pause.visibility = if (target == Screen.PAUSED) View.VISIBLE else View.GONE
        title.visibility = if (target == Screen.TITLE) View.VISIBLE else View.GONE
        settingsScreen.visibility = if (target == Screen.SETTINGS) View.VISIBLE else View.GONE
        panorama.setPlaying(target == Screen.TITLE)
    }

    /** Profiling: while the FPS overlay is on, volume up/down cycles shader switches (0 normal ... 4 all off, 5 half resolution, 6 no discard, 7 one texel, 8 constant colour, 9 no sky, 10 no water, 11 no terrain, 12 flat water). */
    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if ((keyCode == KeyEvent.KEYCODE_VOLUME_UP || keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) && settings.showFps) {
            val step = if (keyCode == KeyEvent.KEYCODE_VOLUME_UP) 1 else 12
            debugMode = (debugMode + step) % 13
            NativeBridge.setDebug(debugMode)
            game.setRenderScale(if (debugMode == 5) 0.5f else 1f)
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        when (screen) {
            Screen.PLAYING -> show(Screen.PAUSED)
            Screen.PAUSED -> show(Screen.PLAYING)
            Screen.SETTINGS -> show(settingsReturn)
            Screen.TITLE -> super.onBackPressed()
        }
    }

    override fun onResume() {
        super.onResume()
        game.onResumeView()
        panorama.setPlaying(screen == Screen.TITLE)
    }

    override fun onPause() {
        game.onPauseView()
        panorama.setPlaying(false)
        if (screen == Screen.PLAYING) show(Screen.PAUSED)
        super.onPause()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    @Suppress("DEPRECATION")
    private fun hideSystemBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            window.insetsController?.let {
                it.hide(WindowInsets.Type.systemBars())
                it.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        } else {
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_FULLSCREEN or
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        }
    }
}
