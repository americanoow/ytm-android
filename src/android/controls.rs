//! Android's media session and notification (PlaybackService.java), with the interface of
//! souvlaki's `MediaControls`, which `media.rs` drives. The service is also what keeps the
//! app playing with the screen off.

use std::sync::Mutex;
use std::time::Duration;

use jni::objects::JValue;
use souvlaki::{MediaControlEvent, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};

type Handler = Box<dyn Fn(MediaControlEvent) + Send>;

static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

pub struct MediaControls;

impl MediaControls {
    pub fn new(_: PlatformConfig) -> Result<Self, std::convert::Infallible> {
        Ok(Self)
    }

    pub fn attach(&mut self, handler: impl Fn(MediaControlEvent) + Send + 'static) -> Result<(), std::convert::Infallible> {
        *HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(handler));
        Ok(())
    }

    pub fn set_playback(&mut self, playback: MediaPlayback) -> Result<(), std::convert::Infallible> {
        let (state, progress) = match playback {
            MediaPlayback::Stopped => (0, None),
            MediaPlayback::Paused { progress } => (1, progress),
            MediaPlayback::Playing { progress } => (2, progress),
        };
        let millis = progress.map_or(0, |MediaPosition(at)| at.as_millis() as i64);
        super::with_activity(|env, activity| {
            env.call_method(activity, "mediaState", "(IJ)V", &[JValue::Int(state), JValue::Long(millis)])?;
            Ok(())
        });
        Ok(())
    }

    pub fn set_metadata(&mut self, m: MediaMetadata) -> Result<(), std::convert::Infallible> {
        let millis = m.duration.map_or(0, |d| d.as_millis() as i64);
        super::with_activity(|env, activity| {
            let title = env.new_string(m.title.unwrap_or_default())?;
            let artist = env.new_string(m.artist.unwrap_or_default())?;
            let album = env.new_string(m.album.unwrap_or_default())?;
            let cover = env.new_string(m.cover_url.unwrap_or_default())?;
            env.call_method(
                activity,
                "mediaMetadata",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V",
                &[JValue::Object(&title), JValue::Object(&artist), JValue::Object(&album), JValue::Object(&cover), JValue::Long(millis)],
            )?;
            Ok(())
        });
        Ok(())
    }
}

/// A button pressed on the notification, lock screen or headphones. The numbers are
/// PlaybackService's.
pub(super) fn event(code: i32, millis: i64) {
    let event = match code {
        // Not one of souvlaki's: the heart, which the app takes up with its next frame.
        7 => return super::request_like(),
        0 => MediaControlEvent::Play,
        1 => MediaControlEvent::Pause,
        2 => MediaControlEvent::Toggle,
        3 => MediaControlEvent::Next,
        4 => MediaControlEvent::Previous,
        5 => MediaControlEvent::Stop,
        6 => MediaControlEvent::SetPosition(MediaPosition(Duration::from_millis(millis.max(0) as u64))),
        _ => return,
    };
    if let Some(handler) = HANDLER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        handler(event);
    }
}
