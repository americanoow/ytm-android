package io.github.grapedjuice.ytmrs;

import android.Manifest;
import android.bluetooth.BluetoothClass;
import android.bluetooth.BluetoothDevice;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

/**
 * A Bluetooth sound device (a car, speakers, headphones) connecting: with Settings ›
 * Playback › "Play when Bluetooth connects" on, the music starts, as in Spotify and YouTube Music.
 */
public class BluetoothReceiver extends BroadcastReceiver {
    private static final String TAG = "ytm-rs";
    /** Time for the audio profile to come up after the link: the sound has nowhere to go before. */
    private static final long SETTLE_MS = 2500;

    @Override
    public void onReceive(Context context, Intent intent) {
        if (!BluetoothDevice.ACTION_ACL_CONNECTED.equals(intent.getAction()) || !AutoPlay.bluetooth(context)) {
            return;
        }
        if (Build.VERSION.SDK_INT >= 31 && context.checkSelfPermission(Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED) {
            return;
        }
        @SuppressWarnings("deprecation")
        BluetoothDevice device = Build.VERSION.SDK_INT >= 33
                ? intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE, BluetoothDevice.class)
                : intent.getParcelableExtra(BluetoothDevice.EXTRA_DEVICE);
        BluetoothClass type = device == null ? null : device.getBluetoothClass();
        if (type == null || type.getMajorDeviceClass() != BluetoothClass.Device.Major.AUDIO_VIDEO) {
            return;
        }
        PendingResult result = goAsync();
        new Handler(Looper.getMainLooper()).postDelayed(() -> {
            try {
                // Something else is playing (this app included): it's no business of ours.
                if (!context.getSystemService(AudioManager.class).isMusicActive()) {
                    Log.i(TAG, "bluetooth sound device connected: playing");
                    AutoPlay.play(context);
                }
            } finally {
                result.finish();
            }
        }, SETTLE_MS);
    }
}
