package io.github.grapedjuice.ytmrs;

import android.content.Context;
import android.content.Intent;

/**
 * Starts the music when the listener asks for it with the app closed: the play button of
 * headphones or a car ({@link MediaButtonReceiver}), or the phone's own play card. The audio is
 * the Rust library's, which lives in the activity, so that is started (and sent to the back).
 */
final class AutoPlay {
    private AutoPlay() {}

    /** Plays the song the app has ready (the one it left off on). */
    static void play(Context context) {
        MainActivity running = MainActivity.running;
        if (running != null) {
            // The app is up, on screen or not: it only needs telling.
            running.runOnUiThread(MainActivity::nativeAutoplay);
            return;
        }
        Intent intent = new Intent(context, MainActivity.class)
                .putExtra(MainActivity.AUTOPLAY, true)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        context.startActivity(intent);
    }
}
