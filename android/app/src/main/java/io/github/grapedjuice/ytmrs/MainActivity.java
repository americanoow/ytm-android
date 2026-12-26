package io.github.grapedjuice.ytmrs;

import android.Manifest;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.provider.Settings;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import android.app.NativeActivity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.media.audiofx.AudioEffect;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.view.Display;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.window.OnBackInvokedDispatcher;
import java.util.ArrayList;
import java.util.List;

/** The app's window. Everything on screen is drawn by the Rust library (src/android/). */
public class MainActivity extends NativeActivity {
    static {
        // NativeActivity loads it too, but the native methods below are only found this way.
        System.loadLibrary("ytm_rs_android");
    }

    private static final String ICON = "io.github.grapedjuice.ytmrs.Icon_";

    /** Extra of an intent that asks for Now playing. */
    static final String PLAYER = "player";

    /** Extra of an intent that asks to start the music, and to stay out of the way (AutoPlay). */
    static final String AUTOPLAY = "autoplay";

    /** The activity, while there is one: the process ends with it (onDestroy). */
    static volatile MainActivity running;

    private KeyboardView keyboard;

    private final Runnable askForKeyboard = () -> {
        if (!keyboard.active) {
            return;
        }
        // Switched off and on again, the view may have no input connection, and the system
        // then ignores the request: start one.
        if (!keyboard.connected) {
            inputMethod().restartInput(keyboard);
        }
        inputMethod().showSoftInput(keyboard, 0);
    };

    static native void nativeText(String text);

    static native void nativeKey(int code);

    static native void nativeInsets(int left, int top, int right, int bottom);

    static native void nativeBack();

    static native void nativeLeft();

    static native void nativeOpenPlayer();

    static native void nativeAutoplay();

    static native void nativeOpenLink(String link);

    static native void nativePicture(byte[] jpeg);

    static native void nativeUpdateResult(int code, String message);

    private static final int PICTURE = 3;
    private static final int INSTALL_PERMISSION = 4;

    private volatile String pendingUpdateApk;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        running = this;
        fastestScreen();
        musicPlayer(getIntent());
        asked(getIntent());
        stayBack(getIntent());
        keyboard = new KeyboardView(this);
        addContentView(keyboard, new ViewGroup.LayoutParams(1, 1));
        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            nativeInsets(i.left, i.top, i.right, i.bottom);
            return view.onApplyWindowInsets(insets);
        });
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
            if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
            }
        }
    }

    @Override
    protected void onPause() {
        // Leaving the screen: drop keyboard focus immediately so Android won't restore the IME on return.
        showKeyboard(false);
        nativeLeft();
        super.onPause();
    }

    @Override
    protected void onStop() {
        showKeyboard(false);
        nativeLeft();
        super.onStop();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        musicPlayer(intent);
        asked(intent);
        stayBack(intent);
    }

    /**
     * The phone's "play music" button (the Samsung media panel's, when it has no session to
     * resume) opens the default music player, asking for this action: it plays the song the
     * app left off on, and goes back. Not when reopened from the recent apps, which would
     * play it all over again.
     */
    private static void musicPlayer(Intent intent) {
        if (intent != null && "android.intent.action.MUSIC_PLAYER".equals(intent.getAction())
                && (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) {
            intent.setAction(Intent.ACTION_MAIN);
            intent.putExtra(AUTOPLAY, true);
        }
    }

    /** Started to play with nobody looking: back to where the listener was. */
    private void stayBack(Intent intent) {
        if (intent != null && intent.getBooleanExtra(AUTOPLAY, false)) {
            intent.removeExtra(AUTOPLAY);
            getWindow().getDecorView().post(() -> moveTaskToBack(true));
        }
    }

    private static void asked(Intent intent) {
        if (intent == null) {
            return;
        }
        if (intent.getBooleanExtra(PLAYER, false)) {
            intent.removeExtra(PLAYER);
            nativeOpenPlayer();
        }
        if (intent.getBooleanExtra(AUTOPLAY, false)) {
            nativeAutoplay();
        }
        // Not one reopened from the recent apps, which would play its song all over again.
        Uri link = intent.getData();
        if (Intent.ACTION_VIEW.equals(intent.getAction()) && link != null && "music.youtube.com".equalsIgnoreCase(link.getHost())
                && (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) {
            intent.setData(null);
            nativeOpenLink(link.toString());
        }
    }

    /** Asks for the screen's fastest rate: lists scroll as smoothly as the phone can show. */
    private void fastestScreen() {
        Display display = getWindowManager().getDefaultDisplay();
        Display.Mode now = display.getMode();
        Display.Mode best = now;
        for (Display.Mode mode : display.getSupportedModes()) {
            if (mode.getPhysicalWidth() == now.getPhysicalWidth() && mode.getPhysicalHeight() == now.getPhysicalHeight()
                    && mode.getRefreshRate() > best.getRefreshRate()) {
                best = mode;
            }
        }
        WindowManager.LayoutParams wanted = getWindow().getAttributes();
        wanted.preferredDisplayModeId = best.getModeId();
        getWindow().setAttributes(wanted);
    }

    /** For a light page under the system's bars (src/android/mod.rs). */
    public void darkBarIcons() {
        barIcons(true);
    }

    public void lightBarIcons() {
        barIcons(false);
    }

    private void barIcons(boolean dark) {
        runOnUiThread(() -> {
            WindowInsetsController bars = getWindow().getInsetsController();
            if (bars != null) {
                int both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                bars.setSystemBarsAppearance(dark ? both : 0, both);
            }
        });
    }

    public float fontScale() {
        return getResources().getConfiguration().fontScale;
    }

    /** Whether the microphone may be used; asks for it when it may not. */
    public boolean microphone() {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            return true;
        }
        runOnUiThread(() -> requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, 2));
        return false;
    }

    private LyricsCheck lyricsCheck;

    /** The lyrics service's browser check (src/android/turnstile.rs). */
    public void verifyLyrics(String address, String script) {
        runOnUiThread(() -> {
            closeCheck();
            lyricsCheck = new LyricsCheck(this, address, script);
        });
    }

    public void showLyricsCheck() {
        runOnUiThread(() -> {
            if (lyricsCheck != null) {
                lyricsCheck.show();
            }
        });
    }

    public void resetLyricsCheck() {
        runOnUiThread(() -> {
            if (lyricsCheck != null) {
                lyricsCheck.reset();
            }
        });
    }

    public void closeLyricsCheck() {
        runOnUiThread(this::closeCheck);
    }

    private void closeCheck() {
        if (lyricsCheck != null) {
            lyricsCheck.close();
            lyricsCheck = null;
        }
    }

    /** The home screen icons: the manifest's aliases of this activity, {@code .Icon_<id>}. */
    private List<ActivityInfo> icons() {
        List<ActivityInfo> icons = new ArrayList<>();
        try {
            int flags = PackageManager.GET_ACTIVITIES | PackageManager.MATCH_DISABLED_COMPONENTS;
            for (ActivityInfo a : getPackageManager().getPackageInfo(getPackageName(), flags).activities) {
                if (a.name.startsWith(ICON)) {
                    icons.add(a);
                }
            }
        } catch (PackageManager.NameNotFoundException e) {
            throw new IllegalStateException(e);
        }
        return icons;
    }

    /** The id of the icon on the home screen, or null. */
    public String appIcon() {
        for (ActivityInfo a : icons()) {
            int set = getPackageManager().getComponentEnabledSetting(new ComponentName(this, a.name));
            if (set == PackageManager.COMPONENT_ENABLED_STATE_ENABLED || set == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT && a.enabled) {
                return a.name.substring(ICON.length());
            }
        }
        return null;
    }

    public void setAppIcon(String id) {
        String wanted = ICON + id;
        List<ActivityInfo> icons = icons();
        if (icons.stream().noneMatch(a -> a.name.equals(wanted))) {
            return;
        }
        // The new one first: with none enabled the app would leave the home screen.
        enable(wanted, PackageManager.COMPONENT_ENABLED_STATE_ENABLED);
        for (ActivityInfo a : icons) {
            if (!a.name.equals(wanted)) {
                enable(a.name, PackageManager.COMPONENT_ENABLED_STATE_DISABLED);
            }
        }
    }

    private void enable(String component, int state) {
        getPackageManager().setComponentEnabledSetting(new ComponentName(this, component), state, PackageManager.DONT_KILL_APP);
    }

    /** The app decides what back closes, and calls {@link #leave} when nothing's left. */
    private void back() {
        nativeBack();
    }

    /** Called by the app: out of it, with the music going on. */
    public void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    @Override
    protected void onDestroy() {
        running = null;
        stopService(new Intent(this, PlaybackService.class));
        closeEffects(0);
        // The process can't take a second activity (one event loop each), which would come
        // up black: the next launch gets a new one. The app saved when it left the screen.
        Process.killProcess(Process.myPid());
        super.onDestroy();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PICTURE && result == RESULT_OK && data != null && data.getData() != null) {
            read(data.getData());
        } else if (request == INSTALL_PERMISSION) {
            String apk = pendingUpdateApk;
            pendingUpdateApk = null;
            if (apk != null) {
                if (getPackageManager().canRequestPackageInstalls()) {
                    commitUpdate(apk);
                } else {
                    reportUpdateCanceled();
                }
            }
        }
    }

    /** The picked picture as a JPEG, turned upright and no larger than a cover needs. */
    private void read(Uri from) {
        new Thread(() -> {
            byte[] jpeg = null;
            try {
                Bitmap picture = ImageDecoder.decodeBitmap(ImageDecoder.createSource(getContentResolver(), from), (decoder, info, source) -> {
                    decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                    int longest = Math.max(info.getSize().getWidth(), info.getSize().getHeight());
                    if (longest > 2400) {
                        decoder.setTargetSize(info.getSize().getWidth() * 2400 / longest, info.getSize().getHeight() * 2400 / longest);
                    }
                });
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                picture.compress(Bitmap.CompressFormat.JPEG, 92, out);
                jpeg = out.toByteArray();
            } catch (IOException | RuntimeException e) {
                Log.w("ytm-rs", "couldn't read the picture", e);
            }
            nativePicture(jpeg);
        }).start();
    }

    // Called from Rust, on its own threads.

    /** The system's sheet to send a link on, or copy it. */
    public void share(String link) {
        runOnUiThread(() -> {
            Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link);
            startActivity(Intent.createChooser(send, null));
        });
    }

    /** A song as a picture for a story, with its link copied (StoryShare). */
    public void shareStory(String title, String artist, String cover, String link) {
        StoryShare.share(this, title, artist, cover, link);
    }

    /** The system's picker, for a picture (src/android/mod.rs). */
    public void pickPicture() {
        runOnUiThread(() -> {
            Intent pick = new Intent(Intent.ACTION_GET_CONTENT).setType("image/*").addCategory(Intent.CATEGORY_OPENABLE);
            try {
                startActivityForResult(pick, PICTURE);
            } catch (ActivityNotFoundException e) {
                Log.w("ytm-rs", "no picture picker", e);
                nativePicture(null);
            }
        });
    }

    public void showKeyboard(boolean show) {
        runOnUiThread(() -> {
            keyboard.removeCallbacks(askForKeyboard);
            if (show) {
                keyboard.setActive(true);
                keyboard.requestFocus();
                // Once the focus has settled: asked at once, the system may not know the view
                // yet and leave the keyboard away.
                keyboard.post(askForKeyboard);
            } else {
                inputMethod().hideSoftInputFromWindow(keyboard.getWindowToken(), 0);
                keyboard.setActive(false);
            }
        });
    }

    private InputMethodManager inputMethod() {
        return (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
    }

    public void mediaMetadata(String title, String artist, String album, String cover, long durationMs) {
        runOnUiThread(() -> PlaybackService.metadata(title, artist, album, cover, durationMs));
    }

    /** Songs downloading: {@code done} of {@code total} (src/android/mod.rs). */
    public void downloads(String title, int done, int total) {
        runOnUiThread(() -> DownloadService.update(this, title, done, total));
    }

    /** The heart of the song playing, for the notification (src/android/mod.rs). */
    public void mediaLiked(boolean available, boolean liked, String label) {
        runOnUiThread(() -> PlaybackService.liked(available, liked, label));
    }

    /**
     * Tells the system's equalizers (Wavelet and the like) that the player has an audio
     * session they can attach their effects to, or that it's gone (src/android/mod.rs).
     */
    public void audioEffects(int session, boolean open) {
        SharedPreferences kept = getSharedPreferences("effects", MODE_PRIVATE);
        if (open) {
            // One from a run the system ended, which had no time to say so: the equalizer still
            // holds its effects, and enough of them use up the memory Android has for all.
            closeEffects(session);
            tellEffects(session, true);
            kept.edit().putInt("session", session).putInt("boot", boots()).commit();
        } else {
            tellEffects(session, false);
            if (kept.getInt("session", 0) == session) {
                kept.edit().clear().commit();
            }
        }
    }

    /** Tells the equalizers that the session last announced is gone, unless it's {@code current}. */
    private void closeEffects(int current) {
        SharedPreferences kept = getSharedPreferences("effects", MODE_PRIVATE);
        int session = kept.getInt("session", 0);
        // Session numbers start over with the phone, where this one may be another app's.
        if (session > 0 && session != current && kept.getInt("boot", -1) == boots()) {
            tellEffects(session, false);
        }
        kept.edit().clear().commit();
    }

    private int boots() {
        return Settings.Global.getInt(getContentResolver(), Settings.Global.BOOT_COUNT, 0);
    }

    private void tellEffects(int session, boolean open) {
        Intent intent = new Intent(open ? AudioEffect.ACTION_OPEN_AUDIO_EFFECT_CONTROL_SESSION : AudioEffect.ACTION_CLOSE_AUDIO_EFFECT_CONTROL_SESSION);
        intent.putExtra(AudioEffect.EXTRA_AUDIO_SESSION, session);
        intent.putExtra(AudioEffect.EXTRA_PACKAGE_NAME, getPackageName());
        if (open) {
            intent.putExtra(AudioEffect.EXTRA_CONTENT_TYPE, AudioEffect.CONTENT_TYPE_MUSIC);
        }
        sendBroadcast(intent);
    }

    public void mediaState(int state, long positionMs) {
        runOnUiThread(() -> PlaybackService.state(this, state, positionMs));
    }

    public void signInGoogle() {
        runOnUiThread(() -> SignIn.google(this));
    }

    public void signInSpotify() {
        runOnUiThread(() -> SignIn.spotify(this));
    }

    public void signInLastfm(String address) {
        runOnUiThread(() -> SignIn.lastfm(this, address));
    }

    public void closeSignIn() {
        runOnUiThread(SignIn::close);
    }

    static void reportUpdateCanceled() {
        nativeUpdateResult(0, "");
    }

    static void reportUpdateError(String message) {
        nativeUpdateResult(1, message != null ? message : "");
    }

    /** Installs a downloaded APK over this app through Android's PackageInstaller. */
    public void installUpdate(String apkPath) {
        runOnUiThread(() -> {
            if (apkPath == null || apkPath.isEmpty()) {
                reportUpdateError("missing APK path");
                return;
            }
            if (!getPackageManager().canRequestPackageInstalls()) {
                pendingUpdateApk = apkPath;
                Intent allow = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + getPackageName()));
                try {
                    startActivityForResult(allow, INSTALL_PERMISSION);
                } catch (ActivityNotFoundException e) {
                    pendingUpdateApk = null;
                    Log.w("ytm-rs", "no unknown-sources settings screen", e);
                    reportUpdateError("allow installing unknown apps in Settings");
                }
                return;
            }
            commitUpdate(apkPath);
        });
    }

    private void commitUpdate(String apkPath) {
        new Thread(() -> {
            File apk = new File(apkPath);
            if (!apk.isFile()) {
                reportUpdateError("APK file not found");
                return;
            }
            PackageInstaller installer = getPackageManager().getPackageInstaller();
            for (PackageInstaller.SessionInfo info : installer.getMySessions()) {
                try {
                    installer.abandonSession(info.getSessionId());
                } catch (SecurityException ignored) {
                }
            }
            PackageInstaller.Session session = null;
            try {
                PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
                params.setAppPackageName(getPackageName());
                params.setSize(apk.length());
                if (Build.VERSION.SDK_INT >= 31) {
                    params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
                }
                if (Build.VERSION.SDK_INT >= 34) {
                    params.setRequestUpdateOwnership(true);
                }
                int sessionId = installer.createSession(params);
                session = installer.openSession(sessionId);
                try (InputStream in = new FileInputStream(apk);
                     OutputStream out = session.openWrite("base.apk", 0, apk.length())) {
                    byte[] buf = new byte[64 * 1024];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        out.write(buf, 0, n);
                    }
                    session.fsync(out);
                }
                UpdateReceiver.setRelaunch(this, true);
                Intent callback = new Intent(this, UpdateReceiver.class);
                int flags = PendingIntent.FLAG_UPDATE_CURRENT;
                if (Build.VERSION.SDK_INT >= 31) {
                    flags |= PendingIntent.FLAG_MUTABLE;
                }
                PendingIntent pending = PendingIntent.getBroadcast(this, sessionId, callback, flags);
                session.commit(pending.getIntentSender());
                session.close();
                session = null;
            } catch (IOException | SecurityException | IllegalStateException e) {
                UpdateReceiver.setRelaunch(this, false);
                Log.w("ytm-rs", "couldn't stage update APK", e);
                if (session != null) {
                    session.abandon();
                    session.close();
                }
                reportUpdateError(e.getMessage());
            }
        }, "ytm-update-install").start();
    }

    /**
     * An invisible view for the keyboard to type into: NativeActivity's own window takes
     * no text, only key presses, which loses accents and most keyboards' input.
     */
    private static final class KeyboardView extends View {
        /** True only while a text field in the app is actively being edited. */
        boolean active;

        /** The system has an input connection to it. */
        boolean connected;

        KeyboardView(Context context) {
            super(context);
            setActive(false);
        }

        void setActive(boolean active) {
            this.active = active;
            setFocusable(active);
            setFocusableInTouchMode(active);
            if (!active) {
                connected = false;
                clearFocus();
            }
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return active;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            if (!active) {
                return null;
            }
            connected = true;
            info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            info.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN;
            return new Typing(this);
        }
    }

    /** Passes what the keyboard writes on to the app's text field. */
    private static final class Typing extends BaseInputConnection {
        /** The word still being composed, as the app has it. */
        private String composing = "";

        Typing(View view) {
            super(view, false);
        }

        private void replace(CharSequence text) {
            String next = text.toString();
            int same = 0;
            while (same < composing.length() && same < next.length() && composing.charAt(same) == next.charAt(same)) {
                same++;
            }
            if (same > 0 && Character.isHighSurrogate(composing.charAt(same - 1))) {
                same--;
            }
            erase(composing.codePointCount(same, composing.length()));
            if (same < next.length()) {
                nativeText(next.substring(same));
            }
        }

        private static void erase(int count) {
            for (int i = 0; i < count; i++) {
                nativeKey(0);
            }
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            replace(text);
            composing = text.toString();
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            replace(text);
            composing = "";
            return true;
        }

        @Override
        public boolean finishComposingText() {
            composing = "";
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            erase(before);
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            nativeKey(1);
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                if (event.getKeyCode() == KeyEvent.KEYCODE_DEL) {
                    nativeKey(0);
                } else if (event.getKeyCode() == KeyEvent.KEYCODE_ENTER) {
                    nativeKey(1);
                } else if (event.getUnicodeChar() != 0) {
                    nativeText(new String(Character.toChars(event.getUnicodeChar())));
                }
            }
            return true;
        }
    }
}
