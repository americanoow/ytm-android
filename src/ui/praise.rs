//! Cheerful lines about whoever ported the app to touch screens: a card on the main pages
//! and a line over now playing's cover, now and then. They change by the day; a tap brings
//! the next. On a desktop there are none.

use egui::{Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};

use super::widgets::{self, named};
use super::{App, form};
use crate::theme::{self, icon};

const COUNT: usize = 12;
/// A card is up every other spell of this long.
const SPELL_SECS: u64 = 300;
/// A cover has a line on one song in this many.
const SONGS: u64 = 2;

fn text(i: usize) -> &'static str {
    match i % COUNT {
        0 => crate::tr!("praise-handsome"),
        1 => crate::tr!("praise-better-song"),
        2 => crate::tr!("praise-reminder"),
        3 => crate::tr!("praise-studies"),
        4 => crate::tr!("praise-woke-up"),
        5 => crate::tr!("praise-careful"),
        6 => crate::tr!("praise-talent"),
        7 => crate::tr!("praise-thanks"),
        8 => crate::tr!("praise-soundtrack"),
        9 => crate::tr!("praise-gorgeous"),
        10 => crate::tr!("praise-taste"),
        _ => crate::tr!("praise-legend"),
    }
}

fn turn() -> Id {
    Id::unique("praise-turn")
}

fn secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Whether the card at `place` is up at `secs`: every other spell, neighbours taking turns.
fn card_due(secs: u64, place: usize) -> bool {
    (secs / SPELL_SECS + place as u64).is_multiple_of(2)
}

/// Whether the song `id` gets a line over its cover.
pub(super) fn cover_due(id: &str) -> bool {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hash);
    hash.finish().is_multiple_of(SONGS)
}

/// The line `place` shows now. Places are apart, so two don't say the same.
fn now_at(ctx: &egui::Context, place: usize) -> &'static str {
    let day = secs() / 86_400;
    let tapped = ctx.data(|d| d.get_temp::<usize>(turn())).unwrap_or_default();
    text((day as usize).wrapping_add(tapped).wrapping_add(place * 5))
}

fn next(ctx: &egui::Context) {
    ctx.data_mut(|d| *d.get_temp_mut_or_default::<usize>(turn()) += 1);
    ctx.request_repaint();
}

/// A tinted card with a line, as wide as the page. `place`: a number of its own for each
/// spot it's shown.
pub(super) fn card(app: &App, ui: &mut Ui, place: usize) {
    if form::metrics(ui.ctx()).is_none() || !card_due(secs(), place) {
        return;
    }
    const ICON: f32 = 52.0;
    let line = now_at(ui.ctx(), place);
    let width = ui.available_width();
    let words = ui.painter().layout(line.to_owned(), theme::semibold(16.0), theme::text(), (width - ICON - 16.0).max(80.0));
    ui.add_space(8.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, (words.size().y + 28.0).max(64.0)), Sense::click());
    let accent = app.accent_color();
    let pressed = if resp.is_pointer_button_down_on() { 0.08 } else { 0.0 };
    ui.painter().rect_filled(rect, 16.0, theme::with_alpha(accent, 0.18 + pressed));
    ui.painter().rect_stroke(rect, 16.0, egui::Stroke::new(1.0, theme::with_alpha(accent, 0.55)), egui::StrokeKind::Inside);
    widgets::icon_at(ui, pos2(rect.left() + ICON / 2.0, rect.center().y), icon::SPARKLES, 24.0, accent);
    ui.painter().galley(pos2(rect.left() + ICON, rect.center().y - words.size().y / 2.0), words, theme::text());
    if named(resp, line).clicked() {
        next(ui.ctx());
    }
    ui.add_space(8.0);
}

/// A line on its own, centred in `room`, if it fits there and `song` is one that gets it.
pub(super) fn over_cover(ui: &mut Ui, room: Rect, place: usize, song: &str) {
    if room.height() < 40.0 || !cover_due(song) {
        return;
    }
    let line = now_at(ui.ctx(), place);
    let words = ui.painter().layout(line.to_owned(), theme::semibold(14.0), Color32::WHITE, (room.width() - 56.0).max(80.0));
    let size = words.size();
    if size.y > room.height() - 4.0 {
        return;
    }
    let back = Rect::from_center_size(room.center(), size + vec2(24.0, 12.0)).intersect(room);
    ui.painter().rect_filled(back, 14.0, theme::shade(0.35));
    ui.painter().galley(Align2::CENTER_CENTER.anchor_size(room.center(), size).min, words, Color32::WHITE);
    let tap = Rect::from_center_size(room.center(), vec2(room.width(), room.height().min(56.0)));
    if named(ui.interact(tap, ui.scope_id().with(("praise", place)), Sense::click()), line).clicked() {
        next(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_show_now_and_then() {
        // Every other spell, and half the places at any time.
        for spell in 0..4 {
            assert_eq!((0..4).filter(|p| card_due(spell * SPELL_SECS, *p)).count(), 2);
        }
        assert_eq!((0..6).filter(|s| card_due(s * SPELL_SECS, 2)).count(), 3);
        let songs = (0..600).filter(|i| cover_due(&format!("song-{i}"))).count();
        assert!((220..380).contains(&songs), "{songs}");
    }

    #[test]
    fn every_line_is_its_own() {
        let all: std::collections::HashSet<_> = (0..COUNT).map(text).collect();
        assert_eq!(all.len(), COUNT);
    }
}
