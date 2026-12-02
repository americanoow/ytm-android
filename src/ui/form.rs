//! The kind of screen the interface is laid out for, and the sizes that go with it.
//!
//! Only Android gets anything but the desktop layout: a narrow desktop window stays as it
//! has always been. Dev hooks: `YTM_FORM=phone|tablet|auto` tries the other layouts in a
//! desktop window (`auto` goes by its size), and `YTM_LAYOUT_CHECK=1` warns, once each,
//! about content wider than its room and touch targets that are too small.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use egui::{Rect, Vec2, vec2};

use super::dev::dev_var;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormFactor {
    Phone,
    Tablet,
    #[default]
    Desktop,
}

/// Narrower than this is a phone.
const TABLET_WIDTH: f32 = 768.0;
/// Wider than this is a desktop.
const DESKTOP_WIDTH: f32 = 1024.0;
/// Shorter than this is a phone on its side, however wide.
const PHONE_HEIGHT: f32 = 480.0;
/// How far past a line a size goes before the layout changes back, so a window resized
/// along it doesn't flip every frame.
const SLACK: f32 = 8.0;

/// The layout for a screen `width` wide inside the system's bars and `height` tall. The
/// height is the whole screen's: the keyboard taking half of it doesn't turn a tablet
/// into a phone while someone types.
pub fn classify(width: f32, height: f32, was: Option<FormFactor>) -> FormFactor {
    use FormFactor::*;
    // A line is crossed upwards only once it's passed by `SLACK`.
    let line = |at: f32, below: bool| if below { at + SLACK } else { at };
    let phone = was == Some(Phone);
    if width < line(TABLET_WIDTH, phone) || height < line(PHONE_HEIGHT, phone) {
        Phone
    } else if width <= line(DESKTOP_WIDTH, matches!(was, Some(Phone | Tablet))) {
        Tablet
    } else {
        Desktop
    }
}

/// The sizes of a touch layout, in points (Android's dp). The desktop's come from the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code, reason = "each is taken up by the phase that lays out its part")]
pub struct Metrics {
    /// The room left and right of a page.
    pub margin: f32,
    /// The least a touch target measures each way.
    pub target: f32,
    pub body_px: f32,
    pub secondary_px: f32,
    pub section_px: f32,
    pub title_px: f32,
    pub row_height: f32,
    pub row_thumb: f32,
    /// The narrowest a cover in a grid gets, and how many go side by side at least and most.
    pub cell_min: f32,
    pub columns: [usize; 2],
    pub top_bar: f32,
    pub mini_player: f32,
    /// The bottom bar's height; 0 where there's none.
    pub bottom_bar: f32,
}

const PHONE: Metrics = Metrics {
    margin: 16.0,
    target: 48.0,
    body_px: 15.0,
    secondary_px: 13.0,
    section_px: 20.0,
    title_px: 24.0,
    row_height: 64.0,
    row_thumb: 48.0,
    cell_min: 140.0,
    columns: [2, 2],
    top_bar: 56.0,
    mini_player: 64.0,
    bottom_bar: 64.0,
};

const TABLET: Metrics = Metrics { margin: 24.0, section_px: 22.0, cell_min: 160.0, columns: [3, 4], mini_player: 72.0, bottom_bar: 0.0, ..PHONE };

/// `None` on a desktop, which keeps the sizes it has.
pub fn metrics_of(form: FormFactor) -> Option<Metrics> {
    match form {
        FormFactor::Phone => Some(PHONE),
        FormFactor::Tablet => Some(TABLET),
        FormFactor::Desktop => None,
    }
}

/// The sizes of the layout this frame is drawn in; `None` on a desktop.
pub fn metrics(ctx: &egui::Context) -> Option<Metrics> {
    metrics_of(current(ctx))
}

/// What `YTM_FORM` asks for: a layout, `auto` (by size), or nothing.
fn chosen(asked: Option<&str>, android: bool, by_size: impl FnOnce() -> FormFactor) -> FormFactor {
    match asked {
        Some("phone") => FormFactor::Phone,
        Some("tablet") => FormFactor::Tablet,
        Some("auto") => by_size(),
        _ if android => by_size(),
        _ => FormFactor::Desktop,
    }
}

fn id() -> egui::Id {
    egui::Id::unique("form-factor")
}

/// The layout this frame is drawn in, as [`update`] last found it.
pub fn current(ctx: &egui::Context) -> FormFactor {
    ctx.data(|d| d.get_temp(id())).unwrap_or_default()
}

/// Before a frame is laid out: which layout the screen gets now.
pub fn update(ctx: &egui::Context) -> FormFactor {
    let (content, screen) = (ctx.content_rect(), ctx.viewport_rect());
    let was = ctx.data(|d| d.get_temp::<FormFactor>(id()));
    let form = chosen(dev_var("YTM_FORM"), cfg!(target_os = "android"), || classify(content.width(), screen.height(), was));
    ctx.data_mut(|d| d.insert_temp(id(), form));
    if cfg!(target_os = "android") || checking() {
        report_screen(ctx, form, content, screen);
    }
    form
}

/// Logs the screen as the layout sees it, whenever any of it changes.
fn report_screen(ctx: &egui::Context, form: FormFactor, content: Rect, screen: Rect) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let now = format!(
        "{form:?}, screen {:.0}x{:.0} pt, content {:.0}x{:.0} at {:.0},{:.0}, {:.3} px/pt (zoom {:.2})",
        screen.width(), screen.height(), content.width(), content.height(), content.left(), content.top(), ctx.pixels_per_point(), ctx.zoom_factor()
    );
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != now {
        log::info!("layout: {now}");
        *last = now;
    }
}

pub fn checking() -> bool {
    dev_var("YTM_LAYOUT_CHECK").is_some()
}

/// How far `needed` runs past `room`, past what rounding explains.
fn overflow(needed: f32, room: f32) -> Option<f32> {
    (needed > room + 0.5).then_some(needed - room)
}

/// Whether something to tap of `size` is under `least` either way.
fn too_small(size: Vec2, least: f32) -> bool {
    size.x < least - 0.5 || size.y < least - 0.5
}

fn warn_once(what: String) {
    static SAID: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    if SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(what.clone()) {
        log::warn!("layout: {what}");
    }
}

/// Frames in a row something has to be too wide before it counts: a page's first frames,
/// and those after a resize, are laid out by sizes from before.
const SETTLED: u32 = 30;

/// How many frames in a row `part` has been too wide, this one included.
fn run_of(part: &str, wide: bool) -> u32 {
    static RUNS: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);
    let mut runs = RUNS.lock().unwrap_or_else(|e| e.into_inner());
    let run = runs.get_or_insert_default().entry(part.to_owned()).or_default();
    *run = if wide { run.saturating_add(1) } else { 0 };
    *run
}

/// With `YTM_LAYOUT_CHECK`, in a touch layout: `part` needs `needed` points across and has `room`.
pub fn check_width(ctx: &egui::Context, part: &str, needed: f32, room: f32) {
    if !checking() || current(ctx) == FormFactor::Desktop {
        return;
    }
    let over = overflow(needed, room);
    let run = run_of(part, over.is_some());
    match over {
        Some(over) if run == SETTLED => warn_once(format!("{part} is {over:.0} pt wider than its {room:.0}")),
        // Frames only come when something asks: ask until it's settled either way.
        Some(_) if run < SETTLED => ctx.request_repaint(),
        _ => {}
    }
}

/// With `YTM_LAYOUT_CHECK`, in a touch layout: warns if the button on screen is too small.
pub fn check_target(response: &egui::Response, name: &str) {
    if !checking() || !response.interact_rect.is_positive() {
        return;
    }
    let Some(m) = metrics_of(current(&response.ctx)) else { return };
    let size = response.rect.size();
    if too_small(size, m.target) {
        let size = vec2(size.x.round(), size.y.round());
        warn_once(format!("\"{name}\" is {}x{} to tap, under {}", size.x, size.y, m.target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FormFactor::*;

    #[test]
    fn the_screens_to_lay_out_for() {
        // Phones, upright and on their side.
        for (w, h) in [(360.0, 780.0), (411.0, 891.0), (430.0, 932.0), (832.0, 384.0), (891.0, 411.0)] {
            assert_eq!(classify(w, h, None), Phone, "{w}x{h}");
        }
        assert_eq!(classify(800.0, 1280.0, None), Tablet);
        assert_eq!(classify(1024.0, 768.0, None), Tablet);
        assert_eq!(classify(1280.0, 800.0, None), Desktop);
    }

    #[test]
    fn a_size_on_a_line_keeps_the_layout_it_had() {
        assert_eq!(classify(770.0, 900.0, None), Tablet);
        assert_eq!(classify(770.0, 900.0, Some(Phone)), Phone);
        assert_eq!(classify(777.0, 900.0, Some(Phone)), Tablet);
        assert_eq!(classify(1030.0, 900.0, Some(Tablet)), Tablet);
        assert_eq!(classify(1030.0, 900.0, Some(Desktop)), Desktop);
        assert_eq!(classify(900.0, 484.0, Some(Phone)), Phone);
    }

    #[test]
    fn a_desktop_stays_a_desktop_unless_asked() {
        let phone = || Phone;
        assert_eq!(chosen(None, false, phone), Desktop);
        assert_eq!(chosen(None, true, phone), Phone);
        assert_eq!(chosen(Some("auto"), false, phone), Phone);
        assert_eq!(chosen(Some("tablet"), false, phone), Tablet);
        assert_eq!(chosen(Some("watch"), false, phone), Desktop);
    }

    #[test]
    fn touch_layouts_have_targets_big_enough() {
        assert!(metrics_of(Desktop).is_none());
        for form in [Phone, Tablet] {
            let m = metrics_of(form).unwrap();
            assert!(m.target >= 48.0 && m.row_height >= m.target && m.columns[0] <= m.columns[1]);
        }
    }

    #[test]
    fn what_the_check_complains_about() {
        assert_eq!(overflow(360.0, 360.0), None);
        assert_eq!(overflow(400.0, 360.0), Some(40.0));
        assert!(too_small(vec2(30.0, 48.0), 48.0));
        assert!(!too_small(vec2(48.0, 48.0), 48.0));
    }
}
