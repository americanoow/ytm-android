package io.github.grapedjuice.ytmrs;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.graphics.Insets;
import android.net.Uri;
import android.text.InputType;
import android.util.Log;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;

/**
 * Signs in: to Google on Google's own page in a web view; to Spotify with its cookie,
 * pasted from a browser. The answer goes to Rust (src/android/login.rs).
 */
final class SignIn {
    // Google's sign-in for YouTube, which ends up at YouTube Music.
    private static final String ADDRESS = "https://accounts.google.com/ServiceLogin?service=youtube&continue="
            + "https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";

    // login.rs's answers.
    private static final int CANCELED = 0, COOKIES = 1;

    private SignIn() {}

    static native void nativeSignIn(int kind, String value);

    /** Asks for the cookie of a service, pasted from a browser. */
    static void paste(Activity activity, String title, String paste, String hint, String confirm, String cancel) {
        EditText cookies = new EditText(activity);
        cookies.setHint(hint);
        cookies.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        cookies.setMaxLines(6);
        new AlertDialog.Builder(activity)
                .setTitle(title + " · " + paste)
                .setView(cookies)
                .setPositiveButton(confirm, (d, w) -> nativeSignIn(COOKIES, cookies.getText().toString()))
                .setNegativeButton(cancel, (d, w) -> nativeSignIn(CANCELED, ""))
                .setOnCancelListener(d -> nativeSignIn(CANCELED, ""))
                .show();
    }

    /**
     * Google's sign-in page, until YouTube has signed the web view in; that session's
     * cookies are the sign-in. The view stays what it is: it doesn't pass for another
     * browser.
     */
    static void google(Activity activity) {
        CookieManager jar = CookieManager.getInstance();
        jar.setAcceptCookie(true);
        WebView view = new WebView(activity);
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        Dialog dialog = new Dialog(activity, android.R.style.Theme_DeviceDefault_NoActionBar);
        boolean[] signedIn = {false};
        view.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView page, String url) {
                Uri at = Uri.parse(url);
                // Without the query, which can carry the session's key.
                Log.i("ytm-rs", "sign-in page: " + at.getHost() + at.getPath());
                String header = jar.getCookie("https://music.youtube.com");
                if (!signedIn[0] && within(at.getHost(), "youtube.com") && header != null && header.contains("SAPISID=")) {
                    signedIn[0] = true;
                    nativeSignIn(COOKIES, header);
                    dialog.dismiss();
                }
            }
        });
        // Clear of the status bar, the gesture bar and the keyboard.
        FrameLayout room = new FrameLayout(activity);
        room.setOnApplyWindowInsetsListener((v, insets) -> {
            Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            v.setPadding(i.left, i.top, i.right, i.bottom);
            return WindowInsets.CONSUMED;
        });
        room.addView(view);
        dialog.setContentView(room);
        dialog.setOnDismissListener(d -> {
            if (!signedIn[0]) {
                nativeSignIn(CANCELED, "");
            }
            // The app keeps the session itself; the view needn't.
            jar.removeAllCookies(null);
            view.destroy();
        });
        dialog.show();
        dialog.getWindow().setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        view.loadUrl(ADDRESS);
    }

    private static boolean within(String host, String domain) {
        return host != null && (host.equals(domain) || host.endsWith("." + domain));
    }
}
