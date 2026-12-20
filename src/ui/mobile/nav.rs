//! The bottom bar: Home, Explore, Search and Library.

use egui::{Align2, Rect, Sense, Ui, pos2, vec2};

use super::super::widgets::{icon_at, named};
use super::super::{Action, App, LibTab, Page};
use crate::theme::{self, icon};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Home,
    Explore,
    Search,
    Library,
}

/// The tab lit for what's on screen; none over a page that belongs to no tab.
fn lit(app: &App) -> Option<Tab> {
    if super::searching(app) {
        return Some(Tab::Search);
    }
    match app.page {
        Page::Home => Some(Tab::Home),
        Page::Explore | Page::Mood(_) => Some(Tab::Explore),
        Page::Library(_) => Some(Tab::Library),
        _ => None,
    }
}

pub(super) fn bar(app: &mut App, ui: &mut Ui) {
    let full = ui.max_rect();
    ui.painter().hline(full.x_range(), full.top() + 0.5, egui::Stroke::new(1.0, theme::glass(0.08)));
    let lit = lit(app);
    let tabs = [
        (Tab::Home, icon::HOUSE, crate::tr!("settings-home")),
        (Tab::Explore, icon::COMPASS, crate::tr!("nav-explore")),
        (Tab::Search, icon::SEARCH, crate::tr!("nav-search")),
        (Tab::Library, icon::LIBRARY, crate::tr!("nav-library")),
    ];
    let w = full.width() / tabs.len() as f32;
    for (i, (tab, glyph, label)) in tabs.into_iter().enumerate() {
        let r = Rect::from_min_size(full.min + vec2(w * i as f32, 0.0), vec2(w, full.height()));
        let resp = named(ui.interact(r, ui.scope_id().with(("mobile-tab", i)), Sense::click()), label);
        let on = lit == Some(tab);
        let color = if on { theme::text() } else { theme::text_dim() };
        let icon_c = pos2(r.center().x, r.top() + 23.0);
        if on || resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(Rect::from_center_size(icon_c, vec2(56.0, 30.0)), 15.0, theme::glass(0.12));
        }
        icon_at(ui, icon_c, glyph, 21.0, color);
        let font = if on { theme::semibold(12.0) } else { theme::regular(12.0) };
        ui.painter().text(pos2(r.center().x, r.bottom() - 14.0), Align2::CENTER_CENTER, label, font, color);
        if resp.clicked() {
            go(app, tab);
        }
    }
}

fn go(app: &mut App, tab: Tab) {
    let page = match tab {
        // Asked for by name: ready to type, with the keyboard up (`open_search` does it).
        Tab::Search => return super::open_search(app),
        Tab::Home => Page::Home,
        Tab::Explore => Page::Explore,
        Tab::Library => Page::Library(LibTab::Playlists),
    };
    super::close_search(app);
    // As the sidebar's: the page you're on is refreshed.
    app.actions.push(Action::Go(page));
}
