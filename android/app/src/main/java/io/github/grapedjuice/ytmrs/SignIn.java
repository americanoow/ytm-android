package io.github.grapedjuice.ytmrs;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Insets;
import android.net.Uri;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.ProgressBar;

/**
 * Signs in, to Google or to Spotify, on the service's own page in a web view. The answer
 * goes to Rust (src/android/login.rs).
 */
final class SignIn {
    // Google's sign-in for YouTube, which ends up at YouTube Music.
    private static final String ADDRESS = "https://accounts.google.com/ServiceLogin?service=youtube&continue="
            + "https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";

    // login.rs's answers.
    private static final int CANCELED = 0, COOKIES = 1;

    /** Google's or Spotify's page, the last opened. */
    private static Dialog cookiePage;

    private SignIn() {}

    static native void nativeSignIn(int kind, String value);

    /**
     * Google's sign-in page, until YouTube has signed the web view in; that session's
     * cookies are the sign-in. The view stays what it is: it doesn't pass for another
     * browser.
     */
    static void google(Activity activity) {
        // Tapped again before it showed.
        if (cookiePage != null && cookiePage.isShowing()) {
            return;
        }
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
        room.addView(loading(view), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        dialog.setContentView(room);
        dialog.setOnDismissListener(d -> {
            if (!signedIn[0]) {
                nativeSignIn(CANCELED, "");
            }
            cookiePage = null;
            // The app keeps the session itself; the view needn't.
            jar.removeAllCookies(null);
            view.destroy();
        });
        cookiePage = dialog;
        dialog.show();
        dialog.getWindow().setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        view.loadUrl(ADDRESS);
    }

    // Spotify's, which ends up at its web player.
    private static final String SPOTIFY = "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F";

    /** Spotify's sign-in page, until it has given the web view its session cookie. */
    static void spotify(Activity activity) {
        // Tapped again before it showed.
        if (cookiePage != null && cookiePage.isShowing()) {
            return;
        }
        CookieManager jar = CookieManager.getInstance();
        jar.setAcceptCookie(true);
        WebView view = new WebView(activity);
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        Dialog dialog = new Dialog(activity, android.R.style.Theme_DeviceDefault_NoActionBar);
        boolean[] signedIn = {false};
        view.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView page, WebResourceRequest request) {
                // A link into another app (spotify:, intent:) would leave an error page.
                String scheme = request.getUrl().getScheme();
                return !"https".equals(scheme) && !"http".equals(scheme);
            }

            // Also told of the pages the site moves between by itself, which don't "finish".
            @Override
            public void doUpdateVisitedHistory(WebView page, String url, boolean reload) {
                check(url);
            }

            @Override
            public void onPageFinished(WebView page, String url) {
                check(url);
            }

            private void check(String url) {
                String header = jar.getCookie("https://open.spotify.com");
                if (!signedIn[0] && within(Uri.parse(url).getHost(), "spotify.com") && header != null && header.contains("sp_dc=")) {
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
        room.addView(loading(view), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        dialog.setContentView(room);
        dialog.setOnDismissListener(d -> {
            if (!signedIn[0]) {
                nativeSignIn(CANCELED, "");
            }
            cookiePage = null;
            // The app keeps the session itself; the view needn't.
            jar.removeAllCookies(null);
            view.destroy();
        });
        cookiePage = dialog;
        dialog.show();
        dialog.getWindow().setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        view.loadUrl(SPOTIFY);
    }

    /** The Last.fm window now open, if any. */
    private static Dialog lastfmDialog;
    /** Set when Rust closes it, which is no cancel. */
    private static boolean lastfmClosedByApp;

    /**
     * Last.fm's page where you sign in and allow ytm-rs. Rust keeps asking Last.fm whether it
     * was allowed and closes this when it was, so nothing is read from the page.
     */
    static void lastfm(Activity activity, String address) {
        close();
        WebView view = new WebView(activity);
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        Dialog dialog = new Dialog(activity, android.R.style.Theme_DeviceDefault_NoActionBar);
        view.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView page, WebResourceRequest request) {
                // A link into another app (intent:, market:) would leave an error page.
                String scheme = request.getUrl().getScheme();
                return !"https".equals(scheme) && !"http".equals(scheme);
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
        room.addView(loading(view), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        dialog.setContentView(room);
        lastfmClosedByApp = false;
        dialog.setOnDismissListener(d -> {
            if (lastfmDialog == dialog) {
                lastfmDialog = null;
            }
            if (!lastfmClosedByApp) {
                nativeSignIn(CANCELED, "");
            }
            view.destroy();
        });
        lastfmDialog = dialog;
        dialog.show();
        dialog.getWindow().setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        view.loadUrl(address);
    }

    /** Shuts the Last.fm window, as Rust does once Last.fm has said it was allowed. */
    static void close() {
        Dialog dialog = lastfmDialog;
        if (dialog != null) {
            lastfmClosedByApp = true;
            dialog.dismiss();
        }
    }

    /** A line over `view` for as long as its page loads, as an empty one looks stuck. */
    private static ProgressBar loading(WebView view) {
        ProgressBar bar = new ProgressBar(view.getContext(), null, android.R.attr.progressBarStyleHorizontal);
        bar.setProgress(5);
        view.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onProgressChanged(WebView page, int progress) {
                bar.setProgress(Math.max(progress, 5));
                bar.setVisibility(progress < 100 ? View.VISIBLE : View.GONE);
            }
        });
        return bar;
    }

    private static boolean within(String host, String domain) {
        return host != null && (host.equals(domain) || host.endsWith("." + domain));
    }
}
