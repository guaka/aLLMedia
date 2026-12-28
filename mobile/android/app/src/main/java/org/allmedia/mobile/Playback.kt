package org.allmedia.mobile

import android.content.ComponentName
import android.content.Context
import androidx.compose.runtime.*
import androidx.media3.common.*
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.*
import android.net.Uri
import android.os.Handler
import android.os.Looper
import java.io.File

fun MediaController.open(file: File) {
    val item = MediaItem.Builder().setUri(Uri.fromFile(file)).setMediaId(file.name).build()
    setMediaItem(item, file.resumeAt())
    prepare()
    play()
}

class Playback : MediaSessionService() {
    private lateinit var session: MediaSession
    private val storage by lazy { Storage(this) }
    private val timer = Handler(Looper.getMainLooper())
    private val tick = object : Runnable {
        override fun run() {
            savePosition()
            timer.postDelayed(this, 5000)
        }
    }

    private fun savePosition() {
        val player = session.player
        val name = player.currentMediaItem?.mediaId ?: return
        if (Core.request("kind", name).isEmpty()) return
        val file = File(storage.library, name)
        when (player.playbackState) {
            Player.STATE_ENDED -> file.checkpoint(0)
            Player.STATE_READY -> file.checkpoint(player.currentPosition)
        }
    }
    override fun onCreate() {
        super.onCreate()
        val player = ExoPlayer.Builder(this).build().apply {
            setAudioAttributes(AudioAttributes.DEFAULT, true)
            setHandleAudioBecomingNoisy(true)
        }
        session = MediaSession.Builder(this, player).build()
        player.addListener(object : Player.Listener {
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                timer.removeCallbacks(tick)
                if (isPlaying) timer.postDelayed(tick, 5000) else savePosition()
            }
            override fun onPlaybackStateChanged(state: Int) {
                if (state == Player.STATE_ENDED) savePosition()
            }
        })
    }
    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session
    override fun onDestroy() {
        timer.removeCallbacks(tick)
        savePosition()
        session.player.release()
        session.release()
        super.onDestroy()
    }
}

@Composable
fun rememberPlayer(context: Context, report: (String) -> Unit): MediaController? {
    var player by remember { mutableStateOf<MediaController?>(null) }
    DisposableEffect(Unit) {
        val token = SessionToken(context, ComponentName(context, Playback::class.java))
        val future = MediaController.Builder(context, token).buildAsync()
        future.addListener({
            runCatching { future.get() }.onSuccess {
                player = it
                it.addListener(object : Player.Listener {
                    override fun onPlayerError(error: PlaybackException) {
                        report("Cannot play this file on this device.")
                    }
                })
            }.onFailure { report("Player unavailable.") }
        }, androidx.core.content.ContextCompat.getMainExecutor(context))
        onDispose { MediaController.releaseFuture(future) }
    }
    return player
}
