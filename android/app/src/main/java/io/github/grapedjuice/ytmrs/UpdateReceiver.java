package io.github.grapedjuice.ytmrs;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.util.Log;

/** Receives PackageInstaller results and relaunches the app after a self-update completes. */
public class UpdateReceiver extends BroadcastReceiver {
    private static final String TAG = "ytm-rs";
    static final String PREFS = "ytm_update";
    static final String KEY_RELAUNCH = "relaunch_after_update";

    @Override
    public void onReceive(Context context, Intent intent) {
        if (intent == null) {
            return;
        }
        if (Intent.ACTION_MY_PACKAGE_REPLACED.equals(intent.getAction())) {
            SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
            boolean relaunch = prefs.getBoolean(KEY_RELAUNCH, false);
            prefs.edit().remove(KEY_RELAUNCH).apply();
            if (relaunch) {
                Intent launch = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
                if (launch != null) {
                    launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
                    try {
                        context.startActivity(launch);
                    } catch (RuntimeException e) {
                        Log.i(TAG, "couldn't relaunch automatically after update: " + e.getMessage());
                    }
                }
            }
            return;
        }
        int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        String message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE);
        switch (status) {
            case PackageInstaller.STATUS_PENDING_USER_ACTION: {
                Intent confirm = confirmation(intent);
                if (confirm != null) {
                    confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    try {
                        context.startActivity(confirm);
                    } catch (RuntimeException e) {
                        clearRelaunch(context);
                        Log.w(TAG, "couldn't open the update confirmation", e);
                        MainActivity.reportUpdateError(e.getMessage());
                    }
                } else {
                    clearRelaunch(context);
                    MainActivity.reportUpdateError("missing confirmation intent");
                }
                break;
            }
            case PackageInstaller.STATUS_SUCCESS:
                Log.i(TAG, "update installed");
                break;
            case PackageInstaller.STATUS_FAILURE_ABORTED:
                clearRelaunch(context);
                Log.i(TAG, "update canceled");
                MainActivity.reportUpdateCanceled();
                break;
            default:
                clearRelaunch(context);
                Log.w(TAG, "update install failed (" + status + "): " + message);
                MainActivity.reportUpdateError(describe(status, message));
                break;
        }
    }

    static void setRelaunch(Context context, boolean value) {
        SharedPreferences.Editor ed = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit();
        if (value) {
            ed.putBoolean(KEY_RELAUNCH, true);
        } else {
            ed.remove(KEY_RELAUNCH);
        }
        ed.apply();
    }

    private static void clearRelaunch(Context context) {
        setRelaunch(context, false);
    }

    @SuppressWarnings("deprecation")
    private static Intent confirmation(Intent intent) {
        if (Build.VERSION.SDK_INT >= 33) {
            return intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent.class);
        }
        return intent.getParcelableExtra(Intent.EXTRA_INTENT);
    }

    private static String describe(int status, String message) {
        return switch (status) {
            case PackageInstaller.STATUS_FAILURE_CONFLICT -> "incompatible signature or conflicting package";
            case PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> "incompatible APK for this device";
            case PackageInstaller.STATUS_FAILURE_INVALID -> "invalid APK file";
            case PackageInstaller.STATUS_FAILURE_STORAGE -> "not enough storage space";
            case PackageInstaller.STATUS_FAILURE_BLOCKED -> "installation blocked by the system";
            default -> (message != null && !message.isEmpty()) ? message : ("install error " + status);
        };
    }
}
