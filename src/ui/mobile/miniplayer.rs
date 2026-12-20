//! The mini player over the bottom bar: the song, play and next, and a line of its progress.
//! A tap or a swipe up opens now playing; a swipe to the left plays the next song, one to
//! the right the song before.

use egui::{Rect, Response, Sense, Ui, UiBuilder, Vec2, pos2, vec2};

use super::super::widgets::{self, galley, named};
use super::super::{Action, App};
use crate::theme::{self, icon};

pub(super) fn bar(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    let Some(track) = app.current().cloned() else { return };
    // Registered first, so the buttons keep their own taps.
    let open = named(ui.interact(full, ui.scope_id().with("mini-open"), Sense::click_and_drag()), crate::tr!("ui-now-playing"));
    if open.clicked() {
        app.actions.push(Action::OpenNowPlaying(true));
    }
    // Its own drag mustn't count against a swipe up.
    super::super::bar_swipe::swipe(app, ui.ctx(), full, "mini", Some(open.id));
    let moved = way(&open);
    // The cover and the title go along with a finger going sideways.
    let slide = if open.dragged() && moved.x.abs() > moved.y.abs() { moved.x * 0.6 } else { 0.0 };
    if open.drag_stopped() {
        ui.data_mut(|d| d.remove::<Vec2>(way_id(&open)));
        match skips(moved) {
            Some(true) => app.next(),
            Some(false) => app.prev_song(),
            None => {}
        }
        ui.ctx().request_repaint();
    }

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
    // Short of the buttons, which stay put.
    let mut song = ui.new_child(UiBuilder::new().max_rect(full));
    song.set_clip_rect(full.with_max_x(right - 4.0).intersect(ui.clip_rect()));
    let ui = &mut song;
    widgets::paint_cover(ui, art.translate(vec2(slide, 0.0)), &track.thumbs, 6.0, 1.0);
    let x = art.right() + 12.0;
    let room = right - 8.0 - x;
    let x = x + slide;
    let title = galley(ui, &track.title, theme::semibold(15.0), theme::text(), room);
    ui.painter().galley(pos2(x, cy - 19.0), title, theme::text());
    let artists = galley(ui, &track.artist_line(), theme::regular(13.0), theme::text_dim(), room);
    ui.painter().galley(pos2(x, cy + 2.0), artists, theme::text_dim());
}

pub(super) fn way_id(resp: &Response) -> egui::Id {
    resp.id.with("way")
}

/// The whole way a drag on `resp` has gone, added up between frames: egui doesn't tell it
/// any more on the frame the finger lifts.
pub(super) fn way(resp: &Response) -> Vec2 {
    let started = resp.drag_started();
    // Asked of egui before its memory is opened: asked from inside, it waits for itself
    // for good, and the app with it.
    let step = if started {
        resp.total_drag_delta().unwrap_or_default()
    } else if resp.dragged() {
        resp.drag_delta()
    } else {
        Vec2::ZERO
    };
    let id = way_id(resp);
    resp.ctx.data_mut(|d| {
        let way = d.get_temp_mut_or_default::<Vec2>(id);
        if started {
            *way = Vec2::ZERO;
        }
        *way += step;
        *way
    })
}

/// How far a finger goes sideways to change the song, points.
const SKIP: f32 = 60.0;

/// What a drag of `moved` on the mini player asks for: `Some(true)` the next song (to the
/// left), `Some(false)` the one before.
pub(super) fn skips(moved: Vec2) -> Option<bool> {
    (moved.x.abs() >= SKIP && moved.x.abs() >= 1.5 * moved.y.abs()).then_some(moved.x < 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};

    /// The drag as the bar reads it, frame by frame, to the finger lifting.
    #[test]
    fn a_drag_is_added_up_to_the_finger_lifting() {
        let ctx = egui::Context::default();
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        let frames = [
            vec![Event::PointerMoved(pos2(300.0, 20.0))],
            vec![button(pos2(300.0, 20.0), true)],
            vec![Event::PointerMoved(pos2(250.0, 20.0))],
            vec![Event::PointerMoved(pos2(180.0, 22.0))],
            vec![button(pos2(180.0, 22.0), false), Event::PointerGone],
        ];
        let mut let_go = None;
        for (i, events) in frames.into_iter().enumerate() {
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0))), time: Some(i as f64 / 60.0), events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let bar = ui.interact(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 64.0)), egui::Id::unique("bar"), Sense::click_and_drag());
                let moved = way(&bar);
                if bar.drag_stopped() {
                    let_go = Some(moved);
                }
            });
            out.textures_delta.clear();
        }
        let moved = let_go.expect("the drag ended");
        assert_eq!(skips(moved), Some(true), "{moved:?}");
    }

    #[test]
    fn sideways_changes_the_song_the_way_the_finger_goes() {
        assert_eq!(skips(vec2(-90.0, 10.0)), Some(true));
        assert_eq!(skips(vec2(90.0, -10.0)), Some(false));
        // Too short, or mostly up: a swipe up opens now playing.
        assert_eq!(skips(vec2(40.0, 0.0)), None);
        assert_eq!(skips(vec2(70.0, -80.0)), None);
    }
}
