package io.github.grapedjuice.ytmrs;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.util.Log;
import android.view.KeyEvent;

/**
 * A play or pause button (a car's, headphones') pressed while no media session of the app is
 * live: the system hands the press to the app that played last, which starts the music. A
 * session that's live gets the press itself (PlaybackService).
 */
public class MediaButtonReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        if (!Intent.ACTION_MEDIA_BUTTON.equals(intent.getAction())) {
            return;
        }
        @SuppressWarnings("deprecation")
        KeyEvent key = Build.VERSION.SDK_INT >= 33
                ? intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent.class)
                : intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT);
        if (key == null || key.getAction() != KeyEvent.ACTION_DOWN) {
            return;
        }
        switch (key.getKeyCode()) {
            // Pause too: nothing is playing, so a head unit's button that says "pause"
            // is the one that means "play".
            case KeyEvent.KEYCODE_MEDIA_PLAY:
            case KeyEvent.KEYCODE_MEDIA_PAUSE:
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
            case KeyEvent.KEYCODE_HEADSETHOOK:
                Log.i("ytm-rs", "media button with nothing playing: playing");
                AutoPlay.play(context);
                break;
            default:
                break;
        }
    }
}
