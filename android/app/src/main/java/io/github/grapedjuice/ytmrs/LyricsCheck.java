package io.github.grapedjuice.ytmrs;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Bitmap;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/**
 * The lyrics service's own challenge page (Cloudflare Turnstile) in a web view, as the desktop
 * app runs it in a window. It stays unseen unless the page wants a tap. Nothing here solves the
 * challenge; the page's messages go to Rust (src/android/turnstile.rs).
 */
final class LyricsCheck {
    private static native void nativeLyricsCheck(String message);

    private final Dialog dialog;
    private final WebView view;
    private boolean closing;

    LyricsCheck(Activity activity, String address, String script) {
        view = new WebView(activity);
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        // The page's messages: window.ipc.postMessage, as on the desktop.
        view.addJavascriptInterface(new Object() {
            @JavascriptInterface
            public void postMessage(String message) {
                nativeLyricsCheck(message);
            }
        }, "ipc");
        view.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageStarted(WebView page, String url, Bitmap icon) {
                page.evaluateJavascript(script, null);
            }

            @Override
            public void onPageFinished(WebView page, String url) {
                page.evaluateJavascript(script, null);
                nativeLyricsCheck("{\"type\":\"loaded\"}");
            }
        });
        dialog = new Dialog(activity, android.R.style.Theme_DeviceDefault_Dialog_NoActionBar);
        dialog.setContentView(view);
        dialog.setCanceledOnTouchOutside(false);
        dialog.setOnDismissListener(d -> {
            if (!closing) {
                nativeLyricsCheck("{\"type\":\"closed\"}");
            }
        });
        Window window = dialog.getWindow();
        // Unseen, and the app under it keeps its touches and the keyboard.
        window.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE);
        window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        WindowManager.LayoutParams at = window.getAttributes();
        at.alpha = 0.01f;
        window.setAttributes(at);
        dialog.show();
        size();
        view.loadUrl(address);
    }

    private void size() {
        float dp = view.getResources().getDisplayMetrics().density;
        dialog.getWindow().setLayout((int) (340 * dp), ViewGroup.LayoutParams.WRAP_CONTENT);
        view.setMinimumHeight((int) (160 * dp));
    }

    /** The page wants a tap: in plain sight. */
    void show() {
        Window window = dialog.getWindow();
        window.clearFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE);
        window.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        WindowManager.LayoutParams at = window.getAttributes();
        at.alpha = 1f;
        window.setAttributes(at);
    }

    void reset() {
        view.evaluateJavascript("turnstile.reset()", null);
    }

    void close() {
        closing = true;
        dialog.dismiss();
        view.destroy();
    }
}
