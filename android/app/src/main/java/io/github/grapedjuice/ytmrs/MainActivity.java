package io.github.grapedjuice.ytmrs;

import android.Manifest;
import android.app.NativeActivity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.window.OnBackInvokedDispatcher;

/** The app's window. Everything on screen is drawn by the Rust library (src/android/). */
public class MainActivity extends NativeActivity {
    static {
        // NativeActivity loads it too, but the native methods below are only found this way.
        System.loadLibrary("ytm_rs_android");
    }

    /** Two backs closer than this leave the app. */
    private static final long LEAVE_MS = 600;

    private KeyboardView keyboard;
    private long lastBack;

    static native void nativeText(String text);

    static native void nativeKey(int code);

    static native void nativeInsets(int left, int top, int right, int bottom);

    static native void nativeBack();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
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

    /** Closes what's open in the app; twice in a row, leaves it playing in the background. */
    private void back() {
        long now = SystemClock.uptimeMillis();
        if (now - lastBack < LEAVE_MS) {
            moveTaskToBack(true);
        } else {
            nativeBack();
        }
        lastBack = now;
    }

    @Override
    protected void onDestroy() {
        stopService(new Intent(this, PlaybackService.class));
        super.onDestroy();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        SignIn.result(this, request, result, data);
    }

    // Called from Rust, on its own threads.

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

    public void mediaState(int state, long positionMs) {
        runOnUiThread(() -> PlaybackService.state(this, state, positionMs));
    }

    public void signIn(String title, String microg, String paste, String hint, String confirm, String cancel) {
        runOnUiThread(() -> SignIn.ask(this, title, microg, paste, hint, confirm, cancel));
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
