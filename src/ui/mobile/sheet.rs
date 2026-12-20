//! On a phone, menus come up from the bottom edge, the page dimmed behind them.

use egui::{Popup, PopupAnchor, RectAlign, Sense, pos2};

use super::super::form::{self, FormFactor};
use crate::theme;

/// Room left between a sheet and the screen's edges.
pub const MARGIN: f32 = 8.0;

pub fn phone(ctx: &egui::Context) -> bool {
    form::current(ctx) == FormFactor::Phone
}

/// `popup` as a sheet along the bottom of a phone's screen; anywhere else, as it was.
pub fn place<'a>(popup: Popup<'a>, ctx: &egui::Context) -> Popup<'a> {
    if !phone(ctx) {
        return popup;
    }
    let screen = ctx.content_rect();
    let frame = theme::menu_frame(&ctx.global_style()).fill(super::tint(ctx, theme::light()));
    popup.anchor(PopupAnchor::Position(pos2(screen.center().x, screen.bottom() - MARGIN))).align(RectAlign::TOP).align_alternatives(&[]).gap(0.0).frame(frame)
}

/// The dimmed page behind an open sheet. It takes the tap that closes the sheet, which
/// would otherwise also press whatever lay under the finger.
/// `menu`: where the sheet was last frame, blurred behind it.
pub fn scrim(ctx: &egui::Context, menu: Option<egui::Rect>) {
    if !phone(ctx) {
        return;
    }
    let screen = ctx.viewport_rect();
    let area = egui::Area::new(egui::Id::unique("sheet-scrim")).order(egui::Order::Middle).fixed_pos(screen.min).constrain(false).show(ctx, |ui| {
        ui.allocate_rect(screen, Sense::click_and_drag());
        ui.painter().rect_filled(screen, 0.0, theme::shade(0.45));
        if let Some(menu) = menu {
            super::blur(ui.painter(), menu, 12.0, 1.0);
        }
    });
    ctx.move_to_top(area.response.layer_id);
}

/// A menu's contents, scrolling where a phone's screen is too short for them (on its side).
pub fn scrolling<R>(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if !phone(ui.ctx()) {
        return contents(ui);
    }
    let room = ui.ctx().content_rect().height() - 6.0 * MARGIN;
    let scroll_id = ui.make_persistent_id("mobile-sheet-scroll");
    let out = egui::ScrollArea::vertical().id_salt("mobile-sheet-scroll").max_height(room).show(ui, |ui| {
        super::super::widgets::android_fling(ui, scroll_id);
        contents(ui)
    });
    super::super::widgets::finish_fling(ui.ctx(), out.id, out.state.clamped_offset().y, out.content_size.y - out.inner_rect.height());
    out.inner
}
