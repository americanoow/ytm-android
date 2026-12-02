package io.github.grapedjuice.ytmrs;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.accounts.AccountManagerFuture;
import android.accounts.OperationCanceledException;
import android.app.Activity;
import android.app.AlertDialog;
import android.app.Dialog;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.util.Log;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;

import java.util.concurrent.TimeUnit;

/**
 * Asks how to sign in: cookies pasted from a browser, or a Google account the phone's
 * account service (microG) holds, asked for a web session. The app asks under its own
 * name, so the service and Google decide whether it may have one.
 */
final class SignIn {
    private static final int CHOOSE = 41;
    // Long enough to read and accept the account service's question about access.
    private static final long ANSWER_SECONDS = 90;
    // A signed-in web session, as a browser asks for one: the answer is an address that
    // starts it, and ends up at YouTube Music.
    private static final String SCOPE = "weblogin:service=youtube&continue="
            + "https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";
    private static final String[] ACCOUNT_TYPES = {"com.google", "app.revanced"};

    // login.rs's answers.
    private static final int CANCELED = 0, COOKIES = 1, FAILED = 3;

    private SignIn() {}

    static native void nativeSignIn(int kind, String value);

    static void ask(Activity activity, String title, String microg, String paste, String hint, String confirm, String cancel) {
        EditText cookies = new EditText(activity);
        cookies.setHint(hint);
        cookies.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        cookies.setMaxLines(6);
        AlertDialog.Builder dialog = new AlertDialog.Builder(activity)
                .setTitle(title + " · " + paste)
                .setView(cookies)
                .setPositiveButton(confirm, (d, w) -> nativeSignIn(COOKIES, cookies.getText().toString()))
                .setNegativeButton(cancel, (d, w) -> nativeSignIn(CANCELED, ""))
                .setOnCancelListener(d -> nativeSignIn(CANCELED, ""));
        if (!microg.isEmpty()) {
            dialog.setNeutralButton(microg, (d, w) -> choose(activity));
        }
        dialog.show();
    }

    private static void choose(Activity activity) {
        try {
            activity.startActivityForResult(
                    AccountManager.newChooseAccountIntent(null, null, ACCOUNT_TYPES, null, null, null, null), CHOOSE);
        } catch (ActivityNotFoundException e) {
            nativeSignIn(FAILED, String.valueOf(e.getMessage()));
        }
    }

    static void result(Activity activity, int request, int result, Intent data) {
        if (request != CHOOSE) {
            return;
        }
        if (result != Activity.RESULT_OK || data == null) {
            nativeSignIn(CANCELED, "");
            return;
        }
        Account account = new Account(
                data.getStringExtra(AccountManager.KEY_ACCOUNT_NAME), data.getStringExtra(AccountManager.KEY_ACCOUNT_TYPE));
        AccountManagerFuture<Bundle> asked = AccountManager.get(activity).getAuthToken(account, SCOPE, null, activity, null, null);
        // microG gives no answer at all when Google refuses an app, so the wait has an end.
        // An empty failure is login.rs's "no access".
        new Thread(() -> {
            try {
                String address = asked.getResult(ANSWER_SECONDS, TimeUnit.SECONDS).getString(AccountManager.KEY_AUTHTOKEN);
                if (address == null) {
                    nativeSignIn(FAILED, "");
                } else {
                    activity.runOnUiThread(() -> browse(activity, address));
                }
            } catch (OperationCanceledException e) {
                nativeSignIn(FAILED, "");
            } catch (Exception e) {
                nativeSignIn(FAILED, e.getMessage() == null ? "" : e.getMessage());
            }
        }).start();
    }

    /**
     * Follows the account service's address in a web view, as a browser would, until
     * YouTube has signed it in; that session's cookies are the sign-in. The view stays
     * what it is: it doesn't pass for another browser.
     */
    private static void browse(Activity activity, String address) {
        Uri start = Uri.parse(address);
        if (!"https".equals(start.getScheme()) || !within(start.getHost(), "google.com")) {
            nativeSignIn(FAILED, "");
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
                // Without the query, which carries the session's key.
                Log.i("ytm-rs", "sign-in page: " + at.getHost() + at.getPath());
                String header = jar.getCookie("https://music.youtube.com");
                if (!signedIn[0] && within(at.getHost(), "youtube.com") && header != null && header.contains("SAPISID=")) {
                    signedIn[0] = true;
                    nativeSignIn(COOKIES, header);
                    dialog.dismiss();
                }
            }
        });
        dialog.setContentView(view);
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
        view.loadUrl(address);
    }

    private static boolean within(String host, String domain) {
        return host != null && (host.equals(domain) || host.endsWith("." + domain));
    }
}
