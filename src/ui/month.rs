//! "Your month in music": the five artists and the five songs played most this month,
//! as the account the plays go to (Last.fm or ListenBrainz) counts them.

use std::time::{Duration, Instant};

use egui::{Align2, Sense, Ui, pos2, vec2};

use super::{Action, App, Page, widgets};
use crate::monthtop::{self, Entry, State};
use crate::theme;

/// How long what was fetched is kept while the page is open.
const FRESH: Duration = Duration::from_secs(600);

/// Starts asking `source` for the month.
fn start(app: &App, lastfm: bool, user: String) {
    monthtop::set(State::Loading);
    let (http, backend) = (app.backend.http(), app.backend.clone());
    app.backend.spawn(async move {
        let top = if lastfm { monthtop::lastfm(&http, &user).await } else { monthtop::listenbrainz(&http, &user).await };
        monthtop::set(match top {
            Ok(top) => State::Done(top, Instant::now()),
            Err(e) => State::Failed(format!("{e:#}")),
        });
        backend.wake();
    });
}

pub(super) fn page(app: &mut App, ui: &mut Ui) {
    super::pages::page_title(ui, crate::tr!("month-title"));
    ui.add_space(8.0);
    // Last.fm first, as it's the one that counts what was played elsewhere too.
    let account = match (&app.lastfm_user, &app.listenbrainz_user) {
        (Some(u), _) => Some((true, u.clone())),
        (None, Some(u)) => Some((false, u.clone())),
        _ => None,
    };
    let Some((lastfm, user)) = account else {
        ui.label(egui::RichText::new(crate::tr!("month-connect")).font(theme::regular(15.0)).color(theme::text_dim()));
        ui.add_space(14.0);
        if widgets::pill(ui, crate::tr!("month-open-settings"), None, true).clicked() {
            app.actions.push(Action::Go(Page::Settings));
        }
        return;
    };
    let state = monthtop::state();
    let stale = matches!(&state, State::Done(_, at) if at.elapsed() > FRESH);
    if matches!(state, State::Idle) || stale {
        start(app, lastfm, user.clone());
    }
    match state {
        State::Idle | State::Loading => {
            widgets::loader(ui);
            ui.ctx().request_repaint_after(Duration::from_millis(300));
        }
        State::Failed(e) => {
            ui.label(egui::RichText::new(crate::tr!("month-error", error = e.as_str())).font(theme::regular(15.0)).color(theme::text_dim()));
            ui.add_space(14.0);
            if widgets::pill(ui, crate::tr!("month-retry"), None, true).clicked() {
                monthtop::set(State::Idle);
            }
        }
        State::Done(top, _) => {
            ui.label(egui::RichText::new(crate::tr!("month-from", source = top.source, user = user.as_str())).font(theme::semibold(14.0)).color(theme::text_dim()));
            ui.add_space(14.0);
            if top.artists.is_empty() && top.songs.is_empty() {
                ui.label(egui::RichText::new(crate::tr!("month-empty")).font(theme::regular(15.0)).color(theme::text_dim()));
                return;
            }
            let accent = app.accent_color();
            section(ui, crate::tr!("month-top-artists"));
            for (i, a) in top.artists.iter().enumerate() {
                if ranked(ui, i, a, accent).clicked() {
                    app.actions.push(Action::Go(Page::Search(a.name.clone())));
                }
            }
            ui.add_space(22.0);
            section(ui, crate::tr!("month-top-songs"));
            for (i, s) in top.songs.iter().enumerate() {
                if ranked(ui, i, s, accent).clicked() {
                    app.actions.push(Action::Go(Page::Search(format!("{} {}", s.by, s.name))));
                }
            }
            ui.add_space(14.0);
            if widgets::pill(ui, crate::tr!("month-refresh"), None, false).clicked() {
                monthtop::set(State::Idle);
            }
        }
    }
}

fn section(ui: &mut Ui, title: &str) {
    ui.label(egui::RichText::new(title).font(theme::bold(20.0)).color(theme::text()));
    ui.add_space(8.0);
}

/// One line of a ranking: its place, the name and a line under it with the plays.
fn ranked(ui: &mut Ui, index: usize, e: &Entry, accent: egui::Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    let resp = widgets::named(resp, &e.name).on_hover_cursor(egui::CursorIcon::PointingHand);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let cy = rect.center().y;
    // The first place stands out.
    let (color, px) = if index == 0 { (accent, 30.0) } else { (theme::text_dim(), 24.0) };
    ui.painter().text(pos2(rect.left() + 22.0, cy), Align2::CENTER_CENTER, (index + 1).to_string(), theme::bold(px), color);
    let x = rect.left() + 56.0;
    let width = (rect.right() - x - 8.0).max(0.0);
    let plays = crate::tr!("month-plays", count = e.plays);
    let line = if e.by.is_empty() { plays.to_string() } else { format!("{} · {plays}", e.by) };
    widgets::text_at(ui, pos2(x, cy - 20.0), &e.name, theme::semibold(16.0), theme::text(), width);
    widgets::text_at(ui, pos2(x, cy + 3.0), &line, theme::regular(13.0), theme::text_dim(), width);
    resp
}
