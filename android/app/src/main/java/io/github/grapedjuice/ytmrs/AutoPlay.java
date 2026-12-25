package io.github.grapedjuice.ytmrs;

import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;

/**
 * Starts the music without the listener opening the app: a Bluetooth sound device
 * connecting ({@link BluetoothReceiver}), or a play button pressed on one with the app
 * closed ({@link MediaButtonReceiver}). The audio is the Rust library's, which lives in
 * the activity, so with the app closed the activity is started (and sent to the back).
 */
final class AutoPlay {
    private static final String PREFS = "ytm-rs";
    private static final String BLUETOOTH = "bluetooth_autoplay";

    private AutoPlay() {}

    static boolean bluetooth(Context context) {
        return prefs(context).getBoolean(BLUETOOTH, false);
    }

    static void setBluetooth(Context context, boolean on) {
        prefs(context).edit().putBoolean(BLUETOOTH, on).apply();
    }

    private static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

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
