package io.github.grapedjuice.ytmrs;

import android.app.Activity;
import android.app.AlertDialog;
import android.text.InputType;
import android.widget.EditText;

/** Asks for the cookies of a session signed in on a browser, pasted as text. */
final class SignIn {
    // login.rs's answers.
    private static final int CANCELED = 0, PASTED = 1;

    private SignIn() {}

    static native void nativeSignIn(int kind, String value);

    static void ask(Activity activity, String title, String paste, String hint, String confirm, String cancel) {
        EditText cookies = new EditText(activity);
        cookies.setHint(hint);
        cookies.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        cookies.setMaxLines(6);
        new AlertDialog.Builder(activity)
                .setTitle(title + " · " + paste)
                .setView(cookies)
                .setPositiveButton(confirm, (d, w) -> nativeSignIn(PASTED, cookies.getText().toString()))
                .setNegativeButton(cancel, (d, w) -> nativeSignIn(CANCELED, ""))
                .setOnCancelListener(d -> nativeSignIn(CANCELED, ""))
                .show();
    }
}
