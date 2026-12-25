//! Times, dates and counts as the Recap page writes them.

use crate::recap::{self, Period, Source, Stats};

/// "4 h 12 m", "38 m".
pub fn hm(ms: u64) -> String {
    let minutes = ms / 60_000;
    let (h, m) = (minutes / 60, minutes % 60);
    if h == 0 { tr!("recap-minutes-short", m = m) } else { tr!("recap-hours-minutes-short", h = h, m = m) }
}

/// "2,596 plays".
pub fn plays(n: u32) -> String {
    tr!("recap-plays", n = n, shown = crate::i18n::grouped(n.into()))
}

/// Whole hours, rounded down, as a number: "142".
pub fn hours(ms: u64) -> u64 {
    ms / 3_600_000
}

/// "1,204 hours".
pub fn hours_long(ms: u64) -> String {
    let h = hours(ms);
    tr!("recap-card-hours", hours = h, shown = crate::i18n::grouped(h))
}

pub fn pct(share: f32) -> String {
    tr!("recap-percent", n = (share.clamp(0.0, 1.0) * 100.0).round() as u32)
}

pub fn month(m: u32) -> &'static str {
    match m {
        1 => tr!("recap-month-1"),
        2 => tr!("recap-month-2"),
        3 => tr!("recap-month-3"),
        4 => tr!("recap-month-4"),
        5 => tr!("recap-month-5"),
        6 => tr!("recap-month-6"),
        7 => tr!("recap-month-7"),
        8 => tr!("recap-month-8"),
        9 => tr!("recap-month-9"),
        10 => tr!("recap-month-10"),
        11 => tr!("recap-month-11"),
        _ => tr!("recap-month-12"),
    }
}

/// "Dec 15".
pub fn date(day: i64) -> String {
    let (_, m, d) = recap::civil_from_days(day);
    tr!("recap-date", month = month(m), day = d)
}

/// "Dec 15, 2026".
pub fn date_year(day: i64) -> String {
    let (y, m, d) = recap::civil_from_days(day);
    tr!("recap-date-year", month = month(m), day = d, year = y)
}

/// "Sep 1 – Nov 30, 2026", the year once when both are in it.
pub fn date_range(first: i64, last: i64) -> String {
    if first == last {
        return date_year(last);
    }
    let same_year = recap::civil_from_days(first).0 == recap::civil_from_days(last).0;
    let from = if same_year { date(first) } else { date_year(first) };
    tr!("recap-date-range", from = from, to = date_year(last))
}

/// "11 PM".
pub fn hour(h: usize) -> String {
    let h = h % 24;
    let twelve = if h.is_multiple_of(12) { 12 } else { h % 12 };
    if h < 12 { tr!("recap-hour-am", h = twelve) } else { tr!("recap-hour-pm", h = twelve) }
}

/// For messages that change with the period: "week", "month", "year", "all".
pub fn period_word(p: Period) -> &'static str {
    match p {
        Period::Week => "week",
        Period::Month => "month",
        Period::Year => "year",
        Period::All => "all",
    }
}

pub fn source_name(s: Source) -> &'static str {
    match s {
        Source::Album => tr!("recap-source-album"),
        Source::Playlist => tr!("recap-source-playlist"),
        Source::Artist => tr!("recap-source-artist"),
        Source::Queue => tr!("recap-source-queue"),
        Source::History => tr!("recap-source-history"),
        Source::Downloads => tr!("recap-source-downloads"),
        Source::Uploads => tr!("recap-source-uploads"),
        Source::Other => tr!("recap-source-other"),
    }
}

/// The lead picture: the top album's, else the top artist's, else the top song's.
pub fn lead_art(s: &Stats) -> Option<&str> {
    s.top_albums.first().and_then(|a| a.art.as_deref()).or_else(|| s.top_artists.first().and_then(|a| a.art.as_deref())).or_else(|| s.top_songs.first().and_then(|t| t.song.art.as_deref()))
}
