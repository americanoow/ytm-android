package io.github.grapedjuice.ytmrs;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.Process;
import android.os.SystemClock;
import android.util.Log;

import java.io.InputStream;
import java.net.URL;
import java.net.URLConnection;

/**
 * Keeps the app playing in the background, with the media notification, lock screen and
 * headphone buttons. The audio itself is the Rust library's. All static state is touched
 * on the main thread only.
 */
public class PlaybackService extends Service {
    private static final String TAG = "ytm-rs";
    private static final String CHANNEL = "playback";
    private static final int ID = 1;

    // controls.rs's event numbers.
    private static final int PLAY = 0, PAUSE = 1, TOGGLE = 2, NEXT = 3, PREVIOUS = 4, STOP = 5, SEEK = 6, LIKE = 7;
    // controls.rs's states.
    private static final int STOPPED = 0, PLAYING = 2;

    private static PlaybackService running;
    private static boolean starting;
    private static String title = "", artist = "", album = "", cover = "";
    private static long duration, position;
    /** When `position` was the position: the system counts on from there while playing. */
    private static long positionAt;
    private static int state = STOPPED;
    private static Bitmap art;
    /** The heart of the song playing: whether it can be liked at all (signed in), whether it is, and the button's name. */
    private static boolean likeAvailable, liked;
    private static String likeLabel = "";

    private MediaSession session;
    private PowerManager.WakeLock wake;
    private AudioFocusRequest focus;
    private boolean focused;
    /** Paused by a call or another app for a moment: play again after it. */
    private boolean interrupted;

    private final BroadcastReceiver noisy = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            // Headphones unplugged: don't carry on out loud.
            nativeMedia(PAUSE, 0);
        }
    };

    static native void nativeMedia(int code, long millis);

    static void metadata(String newTitle, String newArtist, String newAlbum, String newCover, long millis) {
        boolean changed = !newCover.equals(cover);
        title = newTitle;
        artist = newArtist;
        album = newAlbum;
        duration = millis;
        if (changed) {
            cover = newCover;
            art = null;
            load(newCover);
        }
        if (running != null) {
            running.show();
        }
    }

    static void liked(boolean available, boolean isLiked, String label) {
        if (likeAvailable == available && liked == isLiked && likeLabel.equals(label)) {
            return;
        }
        likeAvailable = available;
        liked = isLiked;
        likeLabel = label;
        if (running != null) {
            running.show();
        }
    }

    static void state(Context context, int newState, long millis) {
        state = newState;
        position = millis;
        positionAt = SystemClock.elapsedRealtime();
        if (running != null) {
            running.show();
        } else if (newState == PLAYING && !starting) {
            // A service can only be started with the app on screen, which it is when a
            // song first plays.
            try {
                context.startForegroundService(new Intent(context, PlaybackService.class));
                starting = true;
            } catch (IllegalStateException e) {
                Log.w(TAG, "couldn't start the playback service", e);
            }
        }
    }

    private static void load(String from) {
        if (from.isEmpty()) {
            return;
        }
        Handler main = new Handler(Looper.getMainLooper());
        new Thread(() -> {
            try {
                URLConnection connection = new URL(from.contains("://") ? from : "file://" + from).openConnection();
                connection.setConnectTimeout(10_000);
                connection.setReadTimeout(10_000);
                try (InputStream in = connection.getInputStream()) {
                    Bitmap loaded = BitmapFactory.decodeStream(in);
                    main.post(() -> {
                        if (from.equals(cover)) {
                            art = loaded;
                            if (running != null) {
                                running.show();
                            }
                        }
                    });
                }
            } catch (Exception e) {
                Log.w(TAG, "couldn't load the cover", e);
            }
        }).start();
    }

    @Override
    public void onCreate() {
        super.onCreate();
        NotificationChannel channel = new NotificationChannel(CHANNEL, getString(R.string.app_name), NotificationManager.IMPORTANCE_LOW);
        getSystemService(NotificationManager.class).createNotificationChannel(channel);
        session = new MediaSession(this, TAG);
        session.setSessionActivity(player());
        // The system remembers it after the app is gone: a play button pressed then reaches
        // MediaButtonReceiver, which starts the music.
        ComponentName button = new ComponentName(this, MediaButtonReceiver.class);
        if (Build.VERSION.SDK_INT >= 31) {
            session.setMediaButtonBroadcastReceiver(button);
        } else {
            // Mutable, as the system adds the key pressed to it.
            session.setMediaButtonReceiver(PendingIntent.getBroadcast(this, 0, new Intent(Intent.ACTION_MEDIA_BUTTON).setComponent(button), PendingIntent.FLAG_UPDATE_CURRENT));
        }
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                control(PLAY);
            }

            @Override
            public void onPause() {
                nativeMedia(PAUSE, 0);
            }

            @Override
            public void onSkipToNext() {
                nativeMedia(NEXT, 0);
            }

            @Override
            public void onSkipToPrevious() {
                nativeMedia(PREVIOUS, 0);
            }

            @Override
            public void onStop() {
                nativeMedia(STOP, 0);
            }

            @Override
            public void onSeekTo(long millis) {
                nativeMedia(SEEK, millis);
            }

            @Override
            public void onCustomAction(String action, Bundle extras) {
                if ("like".equals(action)) {
                    nativeMedia(LIKE, 0);
                }
            }
        });
        session.setActive(true);
        wake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "ytm-rs:playback");
        wake.setReferenceCounted(false);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(new AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build())
                .setOnAudioFocusChangeListener(this::focusChanged)
                .build();
        registerReceiver(noisy, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
        running = this;
        starting = false;
    }

    /**
     * A button of the notification, the media panel or the lock screen. The audio is the
     * activity's: if the app was closed and left only this card behind, there is no one to
     * tell, so play starts the app (to the back) and it plays what it left off on.
     */
    private void control(int button) {
        if ((button == PLAY || button == TOGGLE) && MainActivity.running == null) {
            Log.i(TAG, "play with the app closed: starting it");
            AutoPlay.play(this);
            return;
        }
        nativeMedia(button, 0);
    }

    private void focusChanged(int change) {
        if (change == AudioManager.AUDIOFOCUS_GAIN) {
            if (interrupted) {
                interrupted = false;
                nativeMedia(PLAY, 0);
            }
        } else if (change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
            interrupted = state == PLAYING;
            nativeMedia(PAUSE, 0);
        } else if (change == AudioManager.AUDIOFOCUS_LOSS) {
            interrupted = false;
            focused = false;
            nativeMedia(PAUSE, 0);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        int button = intent == null ? -1 : intent.getIntExtra("button", -1);
        if (button >= 0) {
            control(button);
        }
        show();
        return START_NOT_STICKY;
    }

    private void show() {
        if (state == STOPPED) {
            stopSelf();
            return;
        }
        boolean playing = state == PLAYING;
        MediaMetadata.Builder metadata = new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
                .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, duration > 0 ? duration : -1);
        if (art != null) {
            metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, art);
        }
        session.setMetadata(metadata.build());
        PlaybackState.Builder playback = new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                        | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS
                        | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_STOP)
                // Stamped with when it was read: this is also redrawn for a new cover or a
                // button, long after, which mustn't wind the progress bar back.
                .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, position, playing ? 1f : 0f, positionAt);
        if (likeAvailable) {
            // The media panel and the lock screen draw it from the session, beside the others.
            playback.addCustomAction(new PlaybackState.CustomAction.Builder("like", likeLabel, liked ? R.drawable.ic_liked : R.drawable.ic_like).build());
        }
        session.setPlaybackState(playback.build());
        if (playing) {
            wake.acquire();
            if (!focused) {
                focused = getSystemService(AudioManager.class).requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            }
        } else if (wake.isHeld()) {
            wake.release();
        }
        getSystemService(NotificationManager.class).notify(ID, notification());
    }

    private Notification notification() {
        boolean playing = state == PLAYING;
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setContentTitle(title)
                .setContentText(artist)
                .setContentIntent(player())
                .setOngoing(playing)
                .setOnlyAlertOnce(true)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .addAction(action(android.R.drawable.ic_media_previous, PREVIOUS))
                .addAction(action(playing ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play, TOGGLE))
                .addAction(action(android.R.drawable.ic_media_next, NEXT));
        if (likeAvailable) {
            builder.addAction(action(liked ? R.drawable.ic_liked : R.drawable.ic_like, LIKE, likeLabel));
        }
        builder.setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2));
        if (art != null) {
            builder.setLargeIcon(art);
        }
        return builder.build();
    }

    /** What a tap on the notification or media panel opens: the app, on Now playing. */
    private PendingIntent player() {
        Intent intent = new Intent(this, MainActivity.class).putExtra(MainActivity.PLAYER, true).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private Notification.Action action(int icon, int button) {
        return action(icon, button, "");
    }

    private Notification.Action action(int icon, int button, String label) {
        Intent intent = new Intent(this, PlaybackService.class).putExtra("button", button);
        PendingIntent send = PendingIntent.getService(this, button + 1, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), label, send).build();
    }

    @Override
    public void onTaskRemoved(Intent root) {
        // Swiped away from the recent apps: the music goes with it. The audio and the one
        // event loop belong to the process, so the whole of it ends.
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
        Process.killProcess(Process.myPid());
    }

    @Override
    public void onDestroy() {
        running = null;
        starting = false;
        unregisterReceiver(noisy);
        getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        if (wake.isHeld()) {
            wake.release();
        }
        session.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
