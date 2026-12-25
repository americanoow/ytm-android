//! Android: the entry point, and the bridge to the Java side (android/app/src/main/java):
//! the on-screen keyboard, the screen's insets, media controls and sign-in.

pub mod controls;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use jni::JNIEnv;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jint, jlong};

pub use android_activity::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
/// What the keyboard typed since the last frame.
static TYPED: Mutex<Vec<egui::Event>> = Mutex::new(Vec::new());
/// The system bars, cutout and keyboard over the window, in pixels: left, top, right, bottom.
static INSETS: Mutex<[i32; 4]> = Mutex::new([0; 4]);
static KEYBOARD: AtomicBool = AtomicBool::new(false);
/// The app left the screen since the last frame.
static LEFT: AtomicBool = AtomicBool::new(false);

/// Called by android-activity on a thread of its own, once the activity exists.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let files = app.internal_data_path().expect("an app has a files folder");
    let cache = files.with_file_name("cache");
    // SAFETY: nothing else of the app runs yet, so nothing reads the environment while it
    // changes. Android has no home folder; these put `directories` inside the app's own.
    unsafe {
        std::env::set_var("HOME", &files);
        std::env::set_var("XDG_DATA_HOME", files.join("share"));
        std::env::set_var("XDG_CONFIG_HOME", files.join("config"));
        std::env::set_var("XDG_CACHE_HOME", &cache);
        std::env::set_var("TMPDIR", &cache);
    }
    let _ = APP.set(app);
    if let Err(e) = crate::main() {
        log::error!("the app stopped: {e}");
    }
    // winit can't make a second event loop in one process, which a new activity would ask
    // for: the next launch gets a new process instead.
    std::process::exit(0);
}

pub fn app() -> AndroidApp {
    APP.get().expect("set by android_main").clone()
}

/// The UI's context, for what arrives from Java to wake it.
pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

pub fn wake() {
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

/// Run `f` with the activity. Java's exceptions are logged and cleared, as a pending one
/// would end the app at the next call.
fn with_activity(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<()>) {
    let app = app();
    // SAFETY: android-activity hands out the process's JavaVM.
    let vm = match unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) } {
        Ok(vm) => vm,
        Err(e) => return log::error!("no Java VM: {e}"),
    };
    let mut env = match vm.attach_current_thread_permanently() {
        Ok(env) => env,
        Err(e) => return log::error!("couldn't attach to Java: {e}"),
    };
    // SAFETY: a global reference android-activity keeps while the activity lives; JObject
    // doesn't delete it.
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result = env.with_local_frame(16, |env| f(env, &activity));
    if let Err(e) = result {
        log::error!("calling Java failed: {e}");
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
    }
}

/// Call a `void` method of the activity that takes only strings.
pub fn call_with_strings(method: &str, args: &[&str]) {
    with_activity(|env, activity| {
        let strings = args.iter().map(|a| env.new_string(a)).collect::<jni::errors::Result<Vec<_>>>()?;
        let values: Vec<JValue> = strings.iter().map(|s| JValue::Object(s)).collect();
        let signature = format!("({})V", "Ljava/lang/String;".repeat(args.len()));
        env.call_method(activity, method, signature, &values)?;
        Ok(())
    });
}

/// Whether what's under the system's bars is light, so their icons go dark. Told on change.
pub fn light_bars(light: bool) {
    static TOLD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);
    if TOLD.swap(light.into(), std::sync::atomic::Ordering::Relaxed) != u8::from(light) {
        call_with_strings(if light { "darkBarIcons" } else { "lightBarIcons" }, &[]);
    }
}

type Picked = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;

/// Who asked for a picture.
static PICKING: Mutex<Option<Picked>> = Mutex::new(None);

/// Asks the listener for a picture off the phone; `done` gets it as a JPEG, or `None` when
/// it couldn't be read, on a thread of its own. Nothing is called when none is picked.
pub fn pick_picture(done: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    *PICKING.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(done));
    call_with_strings("pickPicture", &[]);
}

/// MainActivity's picture, `null` when it couldn't be read.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativePicture<'a>(env: JNIEnv<'a>, _: JClass<'a>, jpeg: jni::objects::JByteArray<'a>) {
    let bytes = (!jpeg.is_null()).then(|| env.convert_byte_array(&jpeg).ok()).flatten();
    if let Some(done) = PICKING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        std::thread::spawn(move || done(bytes));
    }
}

/// Single songs downloading, and the lists' songs done and in all.
static DOWNLOADS: Mutex<(usize, usize, usize)> = Mutex::new((0, 0, 0));

/// The lists being downloaded stand at `done` songs of `total`.
pub fn download_runs(done: usize, total: usize) {
    downloads(|d| (d.1, d.2) = (done, total));
}

/// A song downloading on its own, until this is dropped.
pub struct DownloadingSong;

pub fn downloading_song() -> DownloadingSong {
    downloads(|d| d.0 += 1);
    DownloadingSong
}

impl Drop for DownloadingSong {
    fn drop(&mut self) {
        downloads(|d| d.0 -= 1);
    }
}

/// Tells DownloadService.java, whose notification keeps the app at it in the background.
fn downloads(change: impl FnOnce(&mut (usize, usize, usize))) {
    // Held through the call, so Java hears the changes in the order they were made.
    let mut d = DOWNLOADS.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut d);
    let (singles, done, total) = *d;
    with_activity(|env, activity| {
        let title = env.new_string(crate::tr!("android-downloading"))?;
        env.call_method(activity, "downloads", "(Ljava/lang/String;II)V", &[JValue::Object(&title), JValue::Int(done as i32), JValue::Int((total + singles) as i32)])?;
        Ok(())
    });
}

/// Whether the system's theme is the light one, when it says.
pub fn light_theme() -> Option<bool> {
    use android_activity::ndk::configuration::UiModeNight;
    match app().config().ui_mode_night() {
        UiModeNight::Yes => Some(false),
        UiModeNight::No => Some(true),
        _ => None,
    }
}

/// How large the system's settings have text, 1 as it comes.
pub fn font_scale() -> f32 {
    let mut scale = 1.0;
    with_activity(|env, activity| {
        scale = env.call_method(activity, "fontScale", "()F", &[])?.f()?;
        Ok(())
    });
    scale
}

/// Whether the app may use the microphone; asks the listener when it may not.
pub fn microphone() -> bool {
    let mut allowed = false;
    with_activity(|env, activity| {
        allowed = env.call_method(activity, "microphone", "()Z", &[])?.z()?;
        Ok(())
    });
    allowed
}

/// The id of the app's icon on the home screen (src/appicon.rs).
pub fn app_icon() -> Option<String> {
    let mut id = None;
    with_activity(|env, activity| {
        let value = env.call_method(activity, "appIcon", "()Ljava/lang/String;", &[])?.l()?;
        if !value.is_null() {
            id = Some(env.get_string(&JString::from(value))?.into());
        }
        Ok(())
    });
    id
}

/// How far a finger may move and still be tapping, points: about what Android allows.
const TOUCH_SLOP: f32 = 8.0;

/// Before each frame: what was typed, the room the system takes from the window, and the
/// keyboard shown while a text field has the focus.
pub fn input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    // A finger rolls as it taps: egui's room for a click is a mouse's, and a tap that went
    // past it was taken for a drag and opened nothing.
    ctx.options_mut(|o| o.input_options.max_click_dist = TOUCH_SLOP);
    raw.events.append(&mut TYPED.lock().unwrap_or_else(|e| e.into_inner()));
    let scale = raw.viewport().native_pixels_per_point.unwrap_or_else(|| ctx.pixels_per_point()) * ctx.zoom_factor();
    let [left, top, right, bottom] = INSETS.lock().unwrap_or_else(|e| e.into_inner()).map(|v| v as f32 / scale.max(0.1));
    raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left, top, right, bottom }));
    // A field left focused would bring the keyboard up again on the way back.
    if LEFT.swap(false, Ordering::Relaxed) {
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
            m.stop_text_input();
        });
        KEYBOARD.store(false, Ordering::Relaxed);
    }
    let wanted = ctx.text_edit_focused();
    // A tap in a focused field also brings back a keyboard the system's back put away.
    let tapped = wanted && tapped_field(ctx, &raw.events);
    if KEYBOARD.swap(wanted, Ordering::Relaxed) != wanted || tapped {
        with_activity(|env, activity| {
            env.call_method(activity, "showKeyboard", "(Z)V", &[JValue::Bool(wanted.into())])?;
            Ok(())
        });
    }
}

/// Whether a finger let go on the focused field: not anywhere else, or the end of every
/// scroll would ask for the keyboard again.
fn tapped_field(ctx: &egui::Context, events: &[egui::Event]) -> bool {
    let Some(field) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) else { return false };
    // With the box around it: its icon and padding.
    let rect = field.rect.expand2(egui::vec2(44.0, 8.0));
    events.iter().any(|e| matches!(e, egui::Event::PointerButton { pos, pressed: false, .. } if rect.contains(*pos)))
}

fn typed(events: impl IntoIterator<Item = egui::Event>) {
    TYPED.lock().unwrap_or_else(|e| e.into_inner()).extend(events);
    wake();
}

fn key(key: egui::Key) -> [egui::Event; 2] {
    [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE })
}

fn string(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeText<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, text: JString<'a>) {
    let text = string(&mut env, &text);
    if !text.is_empty() {
        typed([egui::Event::Text(text)]);
    }
}

/// 0: backspace, 1: enter.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeKey<'a>(_: JNIEnv<'a>, _: JClass<'a>, code: jint) {
    typed(key(if code == 1 { egui::Key::Enter } else { egui::Key::Backspace }));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeLeft<'a>(_: JNIEnv<'a>, _: JClass<'a>) {
    LEFT.store(true, Ordering::Relaxed);
    wake();
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeInsets<'a>(_: JNIEnv<'a>, _: JClass<'a>, left: jint, top: jint, right: jint, bottom: jint) {
    *INSETS.lock().unwrap_or_else(|e| e.into_inner()) = [left, top, right, bottom];
    wake();
}

/// Out of the app, which goes on playing in the background.
pub fn leave() {
    with_activity(|env, activity| {
        env.call_method(activity, "leave", "()V", &[])?;
        Ok(())
    });
}

static OPEN_PLAYER: AtomicBool = AtomicBool::new(false);

/// A tap on the media notification or panel.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeOpenPlayer<'a>(_: JNIEnv<'a>, _: JClass<'a>) {
    OPEN_PLAYER.store(true, Ordering::Relaxed);
    wake();
}

/// Whether Now playing was asked for since the last call.
pub fn take_open_player() -> bool {
    OPEN_PLAYER.swap(false, Ordering::Relaxed)
}

static AUTOPLAY: AtomicBool = AtomicBool::new(false);

/// Asked to play, with nobody looking: a Bluetooth sound device connected, or a play button
/// was pressed with the app closed (AutoPlay.java).
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeAutoplay<'a>(_: JNIEnv<'a>, _: JClass<'a>) {
    AUTOPLAY.store(true, Ordering::Relaxed);
    wake();
}

/// Whether the music was asked for that way since the last call.
pub fn take_autoplay() -> bool {
    AUTOPLAY.swap(false, Ordering::Relaxed)
}

/// Whether the music starts when a Bluetooth sound device connects.
pub fn bluetooth_autoplay() -> bool {
    let mut on = false;
    with_activity(|env, activity| {
        on = env.call_method(activity, "bluetoothAutoplay", "()Z", &[])?.z()?;
        Ok(())
    });
    on
}

/// Turns that on or off. Switched on, Android asks for the permission to see Bluetooth devices.
pub fn set_bluetooth_autoplay(on: bool) {
    with_activity(|env, activity| {
        env.call_method(activity, "setBluetoothAutoplay", "(Z)V", &[JValue::Bool(on.into())])?;
        Ok(())
    });
}

static LIKE_REQUEST: AtomicBool = AtomicBool::new(false);
/// What the notification's heart shows now, so it's only told when that changes.
static LIKE_SHOWN: Mutex<Option<(bool, bool)>> = Mutex::new(None);

/// The heart pressed on the notification or lock screen.
fn request_like() {
    LIKE_REQUEST.store(true, Ordering::Relaxed);
    wake();
}

/// Whether the heart was pressed since the last call.
pub fn take_like() -> bool {
    LIKE_REQUEST.swap(false, Ordering::Relaxed)
}

/// Tells the system's equalizers (Wavelet and the like) that `session`, the audio session
/// of our output stream, is there to put their effects on, or is gone.
pub fn audio_session(session: i32, open: bool) {
    with_activity(|env, activity| {
        env.call_method(activity, "audioEffects", "(IZ)V", &[JValue::Int(session), JValue::Bool(open.into())])?;
        Ok(())
    });
}

/// The notification's heart: `None` while there's nothing to like (no song, or not signed
/// in), else whether the song is liked. `label` names the button.
pub fn media_liked(liked: Option<bool>, label: &str) {
    let now = (liked.is_some(), liked.unwrap_or(false));
    if LIKE_SHOWN.lock().unwrap_or_else(|e| e.into_inner()).replace(now) == Some(now) {
        return;
    }
    with_activity(|env, activity| {
        let label = env.new_string(label)?;
        env.call_method(activity, "mediaLiked", "(ZZLjava/lang/String;)V", &[JValue::Bool(now.0.into()), JValue::Bool(now.1.into()), JValue::Object(&label)])?;
        Ok(())
    });
}

static OPEN_LINK: Mutex<Option<String>> = Mutex::new(None);

/// A YouTube Music link opened with the app.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeOpenLink<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, link: JString<'a>) {
    *OPEN_LINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(string(&mut env, &link));
    wake();
}

/// The link opened since the last call.
pub fn take_link() -> Option<String> {
    OPEN_LINK.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The system's back button or gesture, which the UI decides the meaning of.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeBack<'a>(_: JNIEnv<'a>, _: JClass<'a>) {
    typed(key(egui::Key::BrowserBack));
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_PlaybackService_nativeMedia<'a>(_: JNIEnv<'a>, _: JClass<'a>, code: jint, millis: jlong) {
    controls::event(code, millis);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_LyricsCheck_nativeLyricsCheck<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, message: JString<'a>) {
    let message = string(&mut env, &message);
    crate::turnstile::message(message);
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_SignIn_nativeSignIn<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, kind: jint, value: JString<'a>) {
    let value = string(&mut env, &value);
    crate::login::answered(kind, value);
}

static UPDATE_INSTALLING: AtomicBool = AtomicBool::new(false);
static UPDATE_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Hands a downloaded APK to Android's PackageInstaller (MainActivity.installUpdate).
pub fn install_update(apk: &std::path::Path) {
    UPDATE_INSTALLING.store(true, Ordering::Relaxed);
    wake();
    let path = apk.to_string_lossy();
    call_with_strings("installUpdate", &[path.as_ref()]);
}

/// Whether an Android APK update is currently being staged or installed.
pub fn update_installing() -> bool {
    UPDATE_INSTALLING.load(Ordering::Relaxed)
}

/// Outcome of MainActivity.installUpdate: `code == 0` canceled, `1` failed with `message`.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_grapedjuice_ytmrs_MainActivity_nativeUpdateResult<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, code: jint, message: JString<'a>) {
    UPDATE_INSTALLING.store(false, Ordering::Relaxed);
    if code != 0 {
        let msg = string(&mut env, &message);
        log::warn!("update install failed: {msg}");
        *UPDATE_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some(msg);
    }
    wake();
}

/// Takes the last update-install error reported by Android, if any.
pub fn take_update_error() -> Option<String> {
    UPDATE_ERROR.lock().unwrap_or_else(|e| e.into_inner()).take()
}
