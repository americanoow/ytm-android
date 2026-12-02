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

/// Before each frame: what was typed, the room the system takes from the window, and the
/// keyboard shown while a text field has the focus.
pub fn input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    raw.events.append(&mut TYPED.lock().unwrap_or_else(|e| e.into_inner()));
    let scale = raw.viewport().native_pixels_per_point.unwrap_or_else(|| ctx.pixels_per_point()) * ctx.zoom_factor();
    let [left, top, right, bottom] = INSETS.lock().unwrap_or_else(|e| e.into_inner()).map(|v| v as f32 / scale.max(0.1));
    raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left, top, right, bottom }));
    let wanted = ctx.text_edit_focused();
    // A tap in a focused field also brings back a keyboard the system's back put away.
    let tapped = raw.events.iter().any(|e| matches!(e, egui::Event::PointerButton { pressed: false, .. }));
    if KEYBOARD.swap(wanted, Ordering::Relaxed) != wanted || (wanted && tapped) {
        with_activity(|env, activity| {
            env.call_method(activity, "showKeyboard", "(Z)V", &[JValue::Bool(wanted.into())])?;
            Ok(())
        });
    }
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
extern "system" fn Java_io_github_grapedjuice_ytmrs_SignIn_nativeSignIn<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, kind: jint, value: JString<'a>) {
    let value = string(&mut env, &value);
    crate::login::answered(kind, value);
}
