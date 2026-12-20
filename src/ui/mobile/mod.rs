//! The phone's layout: a top bar, the page, the mini player and the bottom bar, its menus
//! as sheets, and what the system's back does there. The pages are the desktop's own; see `form` for when
//! this is drawn.

mod miniplayer;
mod nav;
pub(super) mod player;
pub(super) mod sheet;
mod topbar;

use egui::{Color32, Rect, Response, Sense, Ui, Vec2};

use super::form::{self, FormFactor};
use super::{App, NpTab, Page, pages, shell};
use crate::theme;

/// What the phone's layout remembers from frame to frame.
#[derive(Default)]
pub(super) struct Mobile {
    pub form: FormFactor,
    /// A tablet's sidebar has been opened from its rail.
    pub rail_open: bool,
    /// The page the search field was opened over, while it's open there.
    search_over: Option<Page>,
    /// The on-screen keyboard is up.
    keyboard: bool,
    /// The app's own volume has been brought up to full.
    full_volume: bool,
    /// Now playing was up last frame.
    np_was_open: bool,
    /// Now playing's sheet has been dragged up to nearly the whole screen.
    sheet_tall: bool,
    /// The sheet was open last frame.
    sheet_open: bool,
    /// The panel the sheet showed last, still on it while it slides away.
    last_panel: NpTab,
}

/// The keyboard takes at least this share of the screen's height; the system's own bar
/// along the bottom takes far less.
const KEYBOARD_SHARE: f32 = 0.2;

impl Mobile {
    pub fn update(&mut self, ctx: &egui::Context, form: FormFactor) {
        self.form = form;
        let (screen, content) = (ctx.viewport_rect(), ctx.content_rect());
        self.keyboard = screen.bottom() - content.bottom() > KEYBOARD_SHARE * screen.height();
    }

    pub fn phone(&self) -> bool {
        self.form == FormFactor::Phone
    }
}

/// How tall the bars along the bottom are: the mini player while there's a song, and the
/// bottom bar; neither under now playing, which has the whole screen, and no bottom bar
/// over the keyboard.
pub(super) fn bars_height(app: &App) -> f32 {
    let Some(m) = form::metrics_of(FormFactor::Phone) else { return 0.0 };
    let mini = if app.current().is_some() && !app.np_open { m.mini_player } else { 0.0 };
    let nav = if nav_shown(app) { m.bottom_bar } else { 0.0 };
    mini + nav
}

fn nav_shown(app: &App) -> bool {
    !app.np_open && !app.mobile.keyboard
}

/// Whether the top bar is the search field: opened from the bar, or over a search's results.
fn searching(app: &App) -> bool {
    matches!(app.page, Page::Search(_)) || app.mobile.search_over.as_ref() == Some(&app.page)
}

fn open_search(app: &mut App) {
    app.np_open = false;
    app.settings_open = false;
    if !matches!(app.page, Page::Search(_)) {
        app.mobile.search_over = Some(app.page.clone());
    }
    // Both the top bar's icon and the bottom bar's button have the keyboard up at once. The
    // box holds the focus a moment: lost in the first frames, the keyboard went away again.
    app.search_hold = Some(std::time::Instant::now() + std::time::Duration::from_millis(500));
}

fn close_search(app: &mut App) {
    app.mobile.search_over = None;
    app.search_focused = false;
}

/// The top bar, the page and the bars under it. `over_np` is the mini player's own layer
/// while now playing is up, so the sheet slides up behind it.
pub(super) fn shell(app: &mut App, ui: &mut Ui, over_np: Option<egui::LayerId>, bar_light: bool, light: bool, covered: bool, now: f64) {
    let ctx = ui.ctx().clone();
    let Some(m) = form::metrics_of(FormFactor::Phone) else { return };
    // Gone somewhere else from the search field: it isn't open any more.
    if app.mobile.search_over.as_ref().is_some_and(|p| *p != app.page) {
        app.mobile.search_over = None;
    }
    // A phone's volume keys set how loud it is, and this layout has no slider of the app's
    // own: left low or muted (saved from the desktop's layout), nothing here could raise
    // it. Not in a test run that asked for silence.
    if !std::mem::replace(&mut app.mobile.full_volume, true) && std::env::var_os("YTM_MUTE").is_none() {
        app.audio.set_volume(1.0);
    }
    // It opens on the cover: the panel the desktop keeps beside it is a sheet here.
    if app.np_open && !app.mobile.np_was_open {
        app.np_tab = NpTab::Art;
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
            m.stop_text_input();
        });
    }
    app.mobile.np_was_open = app.np_open;
    let accent = app.accent_color();
    ctx.data_mut(|d| d.insert_temp(accent_id(), accent));
    let pages_mode = theme::set_mode(&ctx, bar_light);
    // See-through, so the page's own background goes on under them.
    let fill = shell::bar_fill(app.look(), 0.45);
    // The first bottom panel is the lowest.
    if nav_shown(app) {
        egui::Panel::bottom("mobile-nav").resizable(false).exact_size(m.bottom_bar).frame(egui::Frame::new().fill(fill)).show_separator_line(false).show(ui, |ui| {
            if bar_light != light {
                ui.style_mut().visuals = ctx.global_style().visuals.clone();
            }
            nav::bar(app, ui);
        });
    }
    if app.current().is_some() && !app.np_open {
        let frame = egui::Frame::new().fill(fill);
        egui::Panel::bottom("player")
            .resizable(false)
            .exact_size(m.mini_player)
            // Over now playing its fill goes on the bar's own layer, with the rest of it.
            .frame(if over_np.is_some() { egui::Frame::new() } else { frame })
            .show_separator_line(false)
            .show(ui, |ui| {
                if bar_light != light {
                    ui.style_mut().visuals = ctx.global_style().visuals.clone();
                }
                match over_np {
                    Some(layer) => {
                        let r = ui.max_rect();
                        let mut bar = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(r));
                        bar.painter().add(frame.paint(r));
                        super::bar_layer_state(&ctx, layer, r);
                        miniplayer::bar(app, &mut bar);
                    }
                    None => miniplayer::bar(app, ui),
                }
            });
    }
    theme::set_mode(&ctx, pages_mode);
    if covered {
        return;
    }
    // Ids of their own: the bars along the bottom come and go (the bottom one leaves for
    // the keyboard), and what's above them mustn't change ids with them, or the field being
    // typed in would lose the focus and put the keyboard away again.
    let above = ui.available_rect_before_wrap();
    let mut above = ui.new_child(egui::UiBuilder::new().scope_id(egui::Id::unique("mobile-above")).max_rect(above));
    let ui = &mut above;
    egui::Panel::top("mobile-top").resizable(false).exact_size(m.top_bar).frame(egui::Frame::new()).show_separator_line(false).show(ui, |ui| topbar::bar(app, ui));
    let margin = egui::Margin { left: m.margin as i8, right: 0, top: 0, bottom: 0 };
    egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::TRANSPARENT).inner_margin(margin)).show(ui, |ui| {
        app.page_insets = [0.0, 0.0];
        // The desktop's id, so a page keeps its scroll when a turned phone becomes a tablet.
        ui.scope_builder(egui::UiBuilder::new().scope_id(egui::Id::unique("main-page")), |ui| pages::page(app, ui, now));
    });
}

/// The colour a phone's menus and panels are tinted with: the theme's dark or light,
/// leaning to the accent (the playing cover's, where the theme takes it from there), and
/// see-through over what's blurred behind it. Opaque enough to read where nothing can be.
pub(super) fn tint(ctx: &egui::Context, light: bool) -> Color32 {
    let accent = ctx.data(|d| d.get_temp::<Color32>(accent_id())).unwrap_or(Color32::GRAY);
    let (base, lean) = if light { (Color32::from_rgb(250, 249, 252), 0.10) } else { (Color32::from_rgb(20, 19, 25), 0.20) };
    let alpha = if crate::shader::glass_ready() { 0.72 } else { 0.94 };
    theme::with_alpha(theme::lerp_color(base, accent, lean), alpha)
}

fn accent_id() -> egui::Id {
    egui::Id::unique("phone-accent")
}

/// What's behind `rect`, blurred, as the glass of a menu over it.
pub(super) fn blur(painter: &egui::Painter, rect: Rect, radius: f32, opacity: f32) {
    crate::shader::frost(painter, rect, crate::shader::Frost { look: [36.0, 1.5, 1.0], radius, opacity, fade: 0.0 });
}

/// A square button for a finger: `rect` is the whole target, the glyph `px` in its middle.
fn button(ui: &mut Ui, rect: Rect, glyph: char, px: f32, name: &str, color: Color32) -> Response {
    let resp = super::widgets::named(ui.interact(rect, ui.scope_id().with(name), Sense::click()), name);
    if resp.is_pointer_button_down_on() {
        ui.painter().circle_filled(rect.center(), rect.size().min_elem() / 2.0, theme::glass(0.12));
    }
    super::widgets::icon_at(ui, rect.center(), glyph, px, color);
    resp
}

/// The room left and right of what's on a phone's screen.
fn margin() -> f32 {
    form::metrics_of(FormFactor::Phone).map_or(16.0, |m| m.margin)
}

/// The least a button measures each way on a phone.
fn target() -> Vec2 {
    Vec2::splat(form::metrics_of(FormFactor::Phone).map_or(48.0, |m| m.target))
}

/// What one press of the system's back does.
#[derive(Debug, PartialEq, Eq)]
enum Back {
    /// Escape, for a menu, a dialog or a selection.
    Dismiss,
    /// Now playing's sheet.
    CloseSheet,
    /// From a Settings category back to their list.
    SettingsList,
    CloseSearch,
    /// What the desktop's back does: leaves now playing or Settings, or goes a page back.
    Navigate,
    /// Nothing left: out of the app, which goes on playing.
    Leave,
}

/// What's on screen when back is pressed.
#[derive(Default)]
struct State {
    overlay: bool,
    sheet: bool,
    settings_page: bool,
    /// Full screen, now playing or Settings is over the page.
    covering: bool,
    searching: bool,
    history: bool,
}

fn back_step(s: &State) -> Back {
    if s.overlay {
        Back::Dismiss
    } else if s.sheet {
        Back::CloseSheet
    } else if s.settings_page {
        Back::SettingsList
    } else if !s.covering && s.searching {
        Back::CloseSearch
    } else if s.covering || s.history {
        Back::Navigate
    } else {
        Back::Leave
    }
}

/// Takes the system's back (`BrowserBack`, which is what Android's arrives as) out of
/// this frame's events and does what it means here. A desktop's is left alone.
pub(super) fn back_key(app: &mut App, ctx: &egui::Context, raw: &mut egui::RawInput) {
    if app.mobile.form == FormFactor::Desktop {
        return;
    }
    let before = raw.events.len();
    let mut pressed = false;
    raw.events.retain(|e| match e {
        egui::Event::Key { key: egui::Key::BrowserBack, pressed: down, .. } => {
            pressed |= *down;
            false
        }
        _ => true,
    });
    if raw.events.len() == before || !pressed {
        return;
    }
    let state = State {
        overlay: egui::Popup::is_any_open(ctx) || app.dialog.is_some() || app.notes_dialog.is_some() || app.selection.on(&app.page),
        sheet: app.mobile.form == FormFactor::Phone && app.np_open && !app.fullscreen && !app.settings_open && app.np_tab != NpTab::Art,
        settings_page: app.settings_open && app.settings_page && app.settings_query.is_empty(),
        covering: app.fullscreen || app.np_open || app.settings_open,
        searching: app.mobile.search_over.as_ref() == Some(&app.page),
        history: app.search_all_shown().is_some() || !app.back.is_empty(),
    };
    match back_step(&state) {
        Back::Dismiss => raw.events.extend([true, false].map(|pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE })),
        Back::CloseSheet => app.np_tab = NpTab::Art,
        Back::SettingsList => app.settings_page = false,
        Back::CloseSearch => close_search(app),
        Back::Navigate => app.nav_back(ctx),
        Back::Leave => {
            #[cfg(target_os = "android")]
            crate::android::leave();
        }
    }
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_closes_what_is_on_top_first() {
        let all = State { overlay: true, sheet: true, settings_page: true, covering: true, searching: true, history: true };
        assert_eq!(back_step(&all), Back::Dismiss);
        assert_eq!(back_step(&State { overlay: false, ..all }), Back::CloseSheet);
        assert_eq!(back_step(&State { overlay: false, sheet: false, ..all }), Back::SettingsList);
        assert_eq!(back_step(&State { covering: true, searching: true, ..State::default() }), Back::Navigate);
        assert_eq!(back_step(&State { searching: true, history: true, ..State::default() }), Back::CloseSearch);
        assert_eq!(back_step(&State { history: true, ..State::default() }), Back::Navigate);
        assert_eq!(back_step(&State::default()), Back::Leave);
    }
}
