package org.allmedia.mobile

import android.content.ComponentName
import android.content.Context
import androidx.compose.runtime.*
import androidx.media3.common.*
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.*

class Playback : MediaSessionService() {
    private lateinit var session: MediaSession
    override fun onCreate() {
        super.onCreate()
        val player = ExoPlayer.Builder(this).build().apply {
            setAudioAttributes(AudioAttributes.DEFAULT, true)
            setHandleAudioBecomingNoisy(true)
        }
        session = MediaSession.Builder(this, player).build()
    }
    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session
    override fun onDestroy() {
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
