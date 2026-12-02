//! Signing in on Android, with the interface of the desktop's `login.rs`: a Google account
//! in microG, or cookies pasted from a browser. Java asks (SignIn.java); the answer comes
//! back through `answered`.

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
    let (title, hint, microg) = match site {
        Site::Google => (crate::tr!("login-youtube"), crate::tr!("android-paste-cookies-hint"), crate::tr!("android-sign-in-microg")),
        // microG has Google accounts only.
        Site::Spotify => (crate::tr!("transfer-sign-in-spotify"), crate::tr!("android-paste-spotify-hint"), ""),
    };
    crate::android::call_with_strings(
        "signIn",
        &[title, microg, crate::tr!("android-paste-cookies"), hint, crate::tr!("android-confirm"), crate::tr!("android-cancel")],
    );
}

/// SignIn.java's answer. 0: canceled, 1: pasted text, 2: a microG token, 3: an error.
pub(super) fn answered(kind: i32, value: String) {
    let Some((site, done)) = WAITING.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    std::thread::spawn(move || {
        let outcome = match kind {
            1 => pasted(site, &value),
            2 => match cookie_import::from_oauth(&value) {
                Ok(cookie) => Outcome::Cookie(cookie),
                Err(e) => Outcome::Failed(format!("{e:#}")),
            },
            3 if value.is_empty() => Outcome::Failed(crate::tr!("android-account-refused").to_owned()),
            3 => Outcome::Failed(value),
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
