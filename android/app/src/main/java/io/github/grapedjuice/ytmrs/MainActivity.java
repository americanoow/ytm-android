package io.github.grapedjuice.ytmrs;

import android.Manifest;
import android.content.ActivityNotFoundException;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import android.app.NativeActivity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.view.Display;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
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

    private KeyboardView keyboard;

    static native void nativeText(String text);

    static native void nativeKey(int code);

    static native void nativeInsets(int left, int top, int right, int bottom);

    static native void nativeBack();

    static native void nativeOpenPlayer();

    static native void nativePicture(byte[] jpeg);

    private static final int PICTURE = 3;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        fastestScreen();
        asked(getIntent());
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
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        asked(intent);
    }

    private static void asked(Intent intent) {
        if (intent != null && intent.getBooleanExtra(PLAYER, false)) {
            intent.removeExtra(PLAYER);
            nativeOpenPlayer();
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
        stopService(new Intent(this, PlaybackService.class));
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
            InputMethodManager input = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (show) {
                keyboard.requestFocus();
                input.showSoftInput(keyboard, 0);
            } else {
                input.hideSoftInputFromWindow(keyboard.getWindowToken(), 0);
            }
        });
    }

    public void mediaMetadata(String title, String artist, String album, String cover, long durationMs) {
        runOnUiThread(() -> PlaybackService.metadata(title, artist, album, cover, durationMs));
    }

    /** Songs downloading: {@code done} of {@code total} (src/android/mod.rs). */
    public void downloads(String title, int done, int total) {
        runOnUiThread(() -> DownloadService.update(this, title, done, total));
    }

    public void mediaState(int state, long positionMs) {
        runOnUiThread(() -> PlaybackService.state(this, state, positionMs));
    }

    public void signInGoogle() {
        runOnUiThread(() -> SignIn.google(this));
    }

    public void signIn(String title, String paste, String hint, String confirm, String cancel) {
        runOnUiThread(() -> SignIn.paste(this, title, paste, hint, confirm, cancel));
    }

    /**
     * An invisible view for the keyboard to type into: NativeActivity's own window takes
     * no text, only key presses, which loses accents and most keyboards' input.
     */
    private static final class KeyboardView extends View {
        KeyboardView(Context context) {
            super(context);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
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
