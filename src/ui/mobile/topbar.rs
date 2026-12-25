//! The top bar: back and the app's name, search and the account's menu; or the search field.

use egui::{Align2, Rect, Sense, Ui, pos2, vec2};

use super::super::widgets::{self, menu_action, menu_popup, named};
use super::super::{Action, App, Page, shell};
use crate::theme::{self, icon};

/// From the screen's edge to a button's target, so its glyph lines up with the pages' margin.
const EDGE: f32 = 4.0;

/// The pages the bottom bar leads to, which have no back of their own.
fn root(page: &Page) -> bool {
    matches!(page, Page::Home | Page::Explore | Page::Library(_))
}

pub(super) fn bar(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    let size = super::target();
    let cy = full.center().y;
    let slot = |x: f32| Rect::from_min_size(pos2(x, cy - size.y / 2.0), size);
    let searching = super::searching(app);
    let back = searching || (!root(&app.page) && !app.back.is_empty());
    let mut left = full.left() + EDGE;
    if back {
        if super::button(ui, slot(left), icon::CHEVRON_LEFT, 22.0, crate::tr!("nav-back"), theme::text()).clicked() {
            if app.mobile.search_over.as_ref() == Some(&app.page) {
                super::close_search(app);
            } else {
                app.nav_back(ui.ctx());
            }
        }
        left += size.x;
    }
    if searching {
        let field = Rect::from_min_max(pos2(left + if back { 4.0 } else { 12.0 }, cy - size.y / 2.0), pos2(full.right() - 12.0, cy + size.y / 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)));
        shell::search_field(app, &mut child, field.size());
        return;
    }
    // Nothing draws the field now, so nothing would say it lost the focus.
    app.search_focused = false;
    if !back && app.page == Page::Home {
        ui.painter().text(pos2(full.left() + 16.0, cy), Align2::LEFT_CENTER, "Music", theme::bold(22.0), theme::text());
    }
    let mut right = full.right() - EDGE - size.x;
    let ready_update = app.updater.as_ref().and_then(|u| match u.state() {
        crate::update::State::Ready { version, .. } => Some(version),
        _ => None,
    });
    account(app, ui, slot(right), ready_update.as_deref());
    right -= size.x;
    if super::button(ui, slot(right), icon::SEARCH, 21.0, crate::tr!("nav-search"), theme::text()).clicked() {
        super::open_search(app);
    }
    if let Some(version) = ready_update {
        right -= size.x;
        let label = if cfg!(target_os = "android") { crate::tr!("android-install-update") } else { crate::tr!("settings-restart-to-update") };
        if super::button(ui, slot(right), icon::SPARKLES, 20.0, label, app.accent_color()).clicked() {
            app.notes_dialog = Some(super::super::notes::NotesDialog { version, ready: true });
        }
    }
    if app.loading {
        let r = Rect::from_center_size(pos2(right - 16.0, cy), vec2(20.0, 20.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        widgets::loader(&mut child);
    }
}

/// The account's picture, opening what the desktop's sidebar has and the bottom bar doesn't.
fn account(app: &mut App, ui: &mut Ui, r: Rect, ready_update: Option<&str>) {
    let resp = named(ui.interact(r, ui.scope_id().with("mobile-account"), Sense::click()), crate::tr!("settings-account"));
    shell::paint_account(app, ui, Rect::from_center_size(r.center(), vec2(32.0, 32.0)), 16.0);
    menu_popup(&resp).show(|ui| {
        widgets::menu_body(ui, 220.0);
        if let Some(version) = ready_update {
            let label = if cfg!(target_os = "android") { crate::tr!("android-install-update") } else { crate::tr!("settings-restart-to-update") };
            if menu_action(ui, Some(icon::SPARKLES), label) {
                app.notes_dialog = Some(super::super::notes::NotesDialog { version: version.to_owned(), ready: true });
            }
        }
        if menu_action(ui, Some(icon::USER), crate::tr!("settings-account")) {
            shell::open_account(app);
        }
        if menu_action(ui, Some(icon::SETTINGS), crate::tr!("settings-title")) {
            app.actions.push(Action::Go(Page::Settings));
        }
        if menu_action(ui, Some(icon::USERS), crate::tr!("nav-listen-together")) {
            app.actions.push(Action::Go(Page::Jam));
        }
        if menu_action(ui, Some(icon::CHART), crate::tr!("nav-recap")) {
            app.actions.push(Action::Go(Page::Recap));
        }
        if menu_action(ui, Some(icon::SPARKLES), crate::tr!("month-menu")) {
            app.actions.push(Action::Go(Page::Month));
        }
        if menu_action(ui, Some(icon::LIBRARY), crate::tr!("transfer-title")) {
            app.actions.push(Action::Go(Page::Transfer));
        }
    });
}
