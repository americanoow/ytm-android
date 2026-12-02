package io.github.grapedjuice.ytmrs;

import android.accounts.Account;
import android.accounts.AccountManager;
import android.accounts.AccountManagerFuture;
import android.accounts.OperationCanceledException;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.os.Bundle;
import android.text.InputType;
import android.widget.EditText;

import java.util.concurrent.TimeUnit;

/**
 * Asks how to sign in: cookies pasted from a browser, or a Google account the phone's
 * account service (microG) holds. The app asks under its own name, so the service and
 * Google decide whether it may have a token.
 */
final class SignIn {
    private static final int CHOOSE = 41;
    // Long enough to read and accept Google's question about access.
    private static final long ANSWER_SECONDS = 60;
    private static final String SCOPE = "oauth2:https://www.google.com/accounts/OAuthLogin";
    private static final String[] ACCOUNT_TYPES = {"com.google", "app.revanced"};

    // login.rs's answers.
    private static final int CANCELED = 0, PASTED = 1, TOKEN = 2, FAILED = 3;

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
                .setPositiveButton(confirm, (d, w) -> nativeSignIn(PASTED, cookies.getText().toString()))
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
                String token = asked.getResult(ANSWER_SECONDS, TimeUnit.SECONDS).getString(AccountManager.KEY_AUTHTOKEN);
                nativeSignIn(token == null ? FAILED : TOKEN, token == null ? "" : token);
            } catch (OperationCanceledException e) {
                nativeSignIn(FAILED, "");
            } catch (Exception e) {
                nativeSignIn(FAILED, String.valueOf(e.getMessage()));
            }
        }).start();
    }
}
