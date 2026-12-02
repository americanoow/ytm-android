//! The mini player over the bottom bar: the song, play and next, and a line of its progress.
//! A tap or a swipe up opens now playing; while that's up it's the transport under it.

use egui::{Rect, Sense, Ui, pos2, vec2};

use super::super::widgets::{self, galley, named};
use super::super::{Action, App};
use crate::theme::{self, icon};

pub(super) fn bar(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    let Some(track) = app.current().cloned() else { return };
    // Registered first, so the buttons keep their own taps.
    let open = named(ui.interact(full, ui.scope_id().with("mini-open"), Sense::click()), crate::tr!("ui-now-playing"));
    if open.clicked() {
        app.actions.push(Action::OpenNowPlaying(!app.np_open));
    }
    super::super::bar_swipe::swipe(app, ui.ctx(), full, "mini", None);

    let status = &app.audio.status;
    let total = status.duration().map(|d| d.as_secs_f32()).or(track.duration.map(|d| d as f32)).unwrap_or(0.0);
    let pos = status.position_smooth().as_secs_f32();
    let line = Rect::from_min_size(full.min, vec2(full.width(), 2.0));
    ui.painter().rect_filled(line, 0.0, theme::glass(0.12));
    if total > 0.0 {
        ui.painter().rect_filled(line.with_max_x(line.left() + line.width() * (pos / total).clamp(0.0, 1.0)), 0.0, app.accent_color());
    }

    let size = super::target();
    let cy = full.center().y + 1.0;
    let art = Rect::from_min_size(pos2(full.left() + 12.0, cy - size.y / 2.0), size);
    widgets::paint_cover(ui, art, &track.thumbs, 6.0, 1.0);

    let playing = app.playing();
    let mut right = full.right() - 4.0 - size.x;
    let slot = |x: f32| Rect::from_min_size(pos2(x, cy - size.y / 2.0), size);
    if super::button(ui, slot(right), icon::SKIP_FORWARD, 22.0, crate::tr!("ui-next"), theme::text()).clicked() {
        app.next();
    }
    right -= size.x;
    let play = slot(right);
    let label = if playing { crate::tr!("ui-pause") } else { crate::tr!("ui-play") };
    let resp = named(ui.interact(play, ui.scope_id().with("mini-play"), Sense::click()), label);
    if resp.is_pointer_button_down_on() {
        ui.painter().circle_filled(play.center(), size.x / 2.0, theme::glass(0.12));
    }
    widgets::play_pause_glyph(ui, play.center(), 9.0, theme::text(), playing || app.buffering);
    if resp.clicked() {
        app.toggle();
    }
    // Under now playing, which has no transport of its own on a phone yet.
    if app.np_open {
        right -= size.x;
        if super::button(ui, slot(right), icon::SKIP_BACK, 22.0, crate::tr!("ui-previous"), theme::text()).clicked() {
            app.prev();
        }
    }

    let x = art.right() + 12.0;
    let room = right - 8.0 - x;
    let title = galley(ui, &track.title, theme::semibold(15.0), theme::text(), room);
    ui.painter().galley(pos2(x, cy - 19.0), title, theme::text());
    let artists = galley(ui, &track.artist_line(), theme::regular(13.0), theme::text_dim(), room);
    ui.painter().galley(pos2(x, cy + 2.0), artists, theme::text_dim());
}
