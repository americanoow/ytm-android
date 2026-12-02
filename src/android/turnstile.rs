//! The lyrics service's browser check needs the desktop's webview window: not on Android
//! yet (ANDROID_PARITY.md). Lyrics from other sources still load.

use std::path::PathBuf;

pub const FLAG: &str = "--turnstile";

pub fn obtain(_: PathBuf) -> anyhow::Result<String> {
    anyhow::bail!("lyrics verification isn't available on Android")
}

pub fn child_main(_: PathBuf) {}
