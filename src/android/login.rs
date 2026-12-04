//! Signing in on Android, with the interface of the desktop's `login.rs`: Google's own
//! page in a web view; Spotify with a cookie pasted from a browser. Java asks
//! (SignIn.java); the answer comes back through `answered`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::cookie_import;

#[derive(Clone, Copy)]
pub enum Site {
    Google,
    Spotify,
}

pub enum Outcome {
    /// Google: the `Cookie` header value for youtube.com. Spotify: the `sp_dc` cookie's value.
    Cookie(String),
    Cancelled,
    Failed(String),
}

pub const FLAG: &str = "--login";
pub const SPOTIFY_FLAG: &str = "--login-spotify";

type Done = Box<dyn FnOnce(Outcome) + Send>;

/// The sign-in being asked about.
static WAITING: Mutex<Option<(Site, Done)>> = Mutex::new(None);

/// Ask how to sign in; `done` is called exactly once.
pub fn spawn(site: Site, _: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
    let previous = WAITING.lock().unwrap_or_else(|e| e.into_inner()).replace((site, Box::new(done)));
    if let Some((_, done)) = previous {
        done(Outcome::Cancelled);
    }
    match site {
        Site::Google => crate::android::call_with_strings("signInGoogle", &[]),
        Site::Spotify => crate::android::call_with_strings(
            "signIn",
            &[crate::tr!("transfer-sign-in-spotify"), crate::tr!("android-paste-cookies"), crate::tr!("android-paste-spotify-hint"), crate::tr!("android-confirm"), crate::tr!("android-cancel")],
        ),
    }
}

/// SignIn.java's answer. 0: canceled, 1: cookies (the web session's, or pasted).
pub(super) fn answered(kind: i32, value: String) {
    let Some((site, done)) = WAITING.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    std::thread::spawn(move || {
        let outcome = match kind {
            1 => pasted(site, &value),
            _ => Outcome::Cancelled,
        };
        done(outcome);
        crate::android::wake();
    });
}

fn pasted(site: Site, text: &str) -> Outcome {
    let cookie = match site {
        Site::Google => cookie_import::youtube(text),
        Site::Spotify => cookie_import::spotify(text),
    };
    cookie.map_or_else(|| Outcome::Failed(crate::tr!("android-cookies-missing").to_owned()), Outcome::Cookie)
}

pub fn child_main(_: Site, _: PathBuf) {}

/// There's no webview profile to delete.
pub fn forget(_: &Path) {}
