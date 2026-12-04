package io.github.grapedjuice.ytmrs;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.IBinder;
import android.os.PowerManager;
import android.util.Log;

/**
 * Keeps downloads going with the app in the background or the screen off, with a
 * notification of how far they are. The downloading itself is the Rust library's. All
 * static state is touched on the main thread only.
 */
public class DownloadService extends Service {
    private static final String TAG = "ytm-rs";
    private static final String CHANNEL = "downloads";
    private static final int ID = 2;

    /** The service while it's in the foreground. */
    private static DownloadService running;
    private static boolean starting;
    private static String title = "";
    private static int done, total;

    private PowerManager.WakeLock wake;
    private int lastStart;

    static void update(Context context, String newTitle, int newDone, int newTotal) {
        title = newTitle;
        done = newDone;
        total = newTotal;
        if (running != null) {
            running.show();
        } else if (done < total && !starting) {
            try {
                context.startForegroundService(new Intent(context, DownloadService.class));
                starting = true;
            } catch (IllegalStateException e) {
                // Only with the app on screen; a list catching up behind it goes without.
                Log.w(TAG, "couldn't start the download service", e);
            }
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        NotificationChannel channel = new NotificationChannel(CHANNEL, getString(R.string.app_name), NotificationManager.IMPORTANCE_LOW);
        getSystemService(NotificationManager.class).createNotificationChannel(channel);
        wake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "ytm-rs:download");
        wake.setReferenceCounted(false);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        starting = false;
        lastStart = startId;
        try {
            startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } catch (RuntimeException e) {
            // The day's background time for transfers is used up.
            Log.w(TAG, "couldn't keep downloading in the background", e);
            stopSelf();
            return START_NOT_STICKY;
        }
        running = this;
        wake.acquire();
        show();
        return START_NOT_STICKY;
    }

    private void show() {
        if (done >= total) {
            end();
        } else {
            getSystemService(NotificationManager.class).notify(ID, notification());
        }
    }

    private void end() {
        running = null;
        wake.release();
        stopForeground(STOP_FOREGROUND_REMOVE);
        // Not should another start be on its way.
        stopSelfResult(lastStart);
    }

    private Notification notification() {
        PendingIntent open = PendingIntent.getActivity(this, 1, new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(title)
                .setContentText(Math.min(done, total) + " / " + total)
                .setProgress(total, done, total <= 1)
                .setContentIntent(open)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .build();
    }

    @Override
    public void onTimeout(int startId, int type) {
        // Android allows a few hours a day: past that the service has to go.
        end();
        stopSelf();
    }

    @Override
    public void onDestroy() {
        if (running == this) {
            running = null;
        }
        if (wake.isHeld()) {
            wake.release();
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
