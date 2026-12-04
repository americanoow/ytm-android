//! The lyrics service's browser check (Cloudflare Turnstile) on Android, with the interface
//! of the desktop's `turnstile.rs`: the API's own challenge page in a web view
//! (LyricsCheck.java), which shows itself only if Cloudflare wants a tap. Nothing here
//! solves or forges the challenge.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

pub const FLAG: &str = "--turnstile";
const CHALLENGE: &str = "https://lyrics.api.dacubeking.com/challenge";
/// Past the page having loaded, in case it never says it wants a tap.
const SHOW_AFTER: Duration = Duration::from_secs(15);
const GIVE_UP_AFTER: Duration = Duration::from_secs(60);

/// The desktop's bridge: the challenge page posts to `window.parent`, at top level itself.
/// Run more than once on a page, it listens once.
const BRIDGE: &str = r#"
if (!window.ytmBridged) {
  window.ytmBridged = true;
  window.addEventListener('message', function (e) {
    if (e.data && typeof e.data.type === 'string' && e.data.type.indexOf('turnstile-') === 0) {
      window.ipc.postMessage(JSON.stringify(e.data));
    }
  });
  window.ytmTurnstileInteractive = function () {
    window.ipc.postMessage(JSON.stringify({ type: 'turnstile-interactive' }));
  };
  document.addEventListener('DOMContentLoaded', function () {
    document.querySelectorAll('.cf-turnstile').forEach(function (el) {
      if (!el.getAttribute('data-before-interactive-callback')) {
        el.setAttribute('data-before-interactive-callback', 'ytmTurnstileInteractive');
      }
    });
  });
}
"#;

/// The check under way, for its page's messages.
static PAGE: Mutex<Option<Sender<String>>> = Mutex::new(None);

/// LyricsCheck.java: a message from the page.
pub(super) fn message(text: String) {
    if let Some(tx) = PAGE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = tx.send(text);
    }
}

/// Run the challenge; returns the Turnstile token. Blocks.
pub fn obtain(_: PathBuf) -> anyhow::Result<String> {
    let (tx, rx) = channel();
    *PAGE.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    crate::android::call_with_strings("verifyLyrics", &[CHALLENGE, BRIDGE]);
    let started = Instant::now();
    let (mut loaded, mut shown) = (None::<Instant>, false);
    let result = loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(text) => {
                let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                match v["type"].as_str() {
                    Some("turnstile-token") => break v["token"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("empty token")),
                    Some("turnstile-error") => break Err(anyhow::anyhow!("challenge error {}", v["error"])),
                    Some("turnstile-timeout") => break Err(anyhow::anyhow!("challenge timed out")),
                    Some("closed") => break Err(anyhow::anyhow!("closed before verification finished")),
                    Some("turnstile-interactive") => {
                        shown = true;
                        crate::android::call_with_strings("showLyricsCheck", &[]);
                    }
                    Some("turnstile-expired") => crate::android::call_with_strings("resetLyricsCheck", &[]),
                    Some("loaded") => {
                        loaded.get_or_insert_with(Instant::now);
                    }
                    _ => {}
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Err(anyhow::anyhow!("verification replaced by another")),
        }
        if started.elapsed() > GIVE_UP_AFTER {
            break Err(anyhow::anyhow!("timed out waiting for verification"));
        }
        if !shown && loaded.is_some_and(|t| t.elapsed() > SHOW_AFTER) {
            shown = true;
            crate::android::call_with_strings("showLyricsCheck", &[]);
        }
    };
    *PAGE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    crate::android::call_with_strings("closeLyricsCheck", &[]);
    result
}

pub fn child_main(_: PathBuf) {}
