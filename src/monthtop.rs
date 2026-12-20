//! The five artists and five songs played most this month, as the account the plays are
//! sent to (Last.fm or ListenBrainz) counts them. The page that shows them is
//! `ui/month.rs`.

use std::sync::Mutex;
use std::time::Instant;

use anyhow::Context;
use serde_json::Value;

/// How many of each.
const TOP: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The artist's name, or the song's title.
    pub name: String,
    /// A song's artist; empty for an artist.
    pub by: String,
    pub plays: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Top {
    pub source: &'static str,
    pub artists: Vec<Entry>,
    pub songs: Vec<Entry>,
}

#[derive(Clone)]
pub enum State {
    Idle,
    Loading,
    Done(Top, Instant),
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::Idle);

pub fn state() -> State {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn set(state: State) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = state;
}

/// Values that are one object when there's one of them, and a list otherwise.
fn items(v: &Value) -> Vec<&Value> {
    match v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(_) => vec![v],
        _ => Vec::new(),
    }
}

fn count(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

async fn lastfm_call(http: &reqwest::Client, method: &str, user: &str) -> anyhow::Result<Value> {
    let query = [("method", method), ("user", user), ("period", "1month"), ("limit", "5"), ("api_key", crate::lastfm::API_KEY), ("format", "json")];
    let v: Value = http.get(crate::lastfm::ROOT).query(&query).timeout(std::time::Duration::from_secs(20)).send().await?.json().await?;
    if let Some(code) = v["error"].as_u64() {
        anyhow::bail!("{code}: {}", v["message"].as_str().unwrap_or_default());
    }
    Ok(v)
}

/// Last.fm's top of the last month: its "1month" is the last 30 days.
pub async fn lastfm(http: &reqwest::Client, user: &str) -> anyhow::Result<Top> {
    let artists = lastfm_call(http, "user.getTopArtists", user).await?;
    let songs = lastfm_call(http, "user.getTopTracks", user).await?;
    Ok(Top {
        source: "Last.fm",
        artists: items(&artists["topartists"]["artist"]).into_iter().take(TOP).map(|a| Entry { name: text(&a["name"]), by: String::new(), plays: count(&a["playcount"]) }).collect(),
        songs: items(&songs["toptracks"]["track"]).into_iter().take(TOP).map(|t| Entry { name: text(&t["name"]), by: text(&t["artist"]["name"]), plays: count(&t["playcount"]) }).collect(),
    })
}

async fn listenbrainz_call(http: &reqwest::Client, user: &str, what: &str) -> anyhow::Result<Value> {
    let mut url = reqwest::Url::parse("https://api.listenbrainz.org/1/stats/user/")?;
    url.path_segments_mut().map_err(|_| anyhow::anyhow!("bad url"))?.pop_if_empty().push(user).push(what);
    url.query_pairs_mut().append_pair("range", "this_month").append_pair("count", "5");
    let r = http.get(url).timeout(std::time::Duration::from_secs(20)).send().await?;
    // 204: ListenBrainz hasn't counted this account's month yet.
    if r.status() == reqwest::StatusCode::NO_CONTENT {
        return Ok(Value::Null);
    }
    r.error_for_status().context("ListenBrainz")?.json().await.context("ListenBrainz")
}

/// ListenBrainz's top of this calendar month.
pub async fn listenbrainz(http: &reqwest::Client, user: &str) -> anyhow::Result<Top> {
    let artists = listenbrainz_call(http, user, "artists").await?;
    let songs = listenbrainz_call(http, user, "recordings").await?;
    Ok(Top {
        source: "ListenBrainz",
        artists: items(&artists["payload"]["artists"]).into_iter().take(TOP).map(|a| Entry { name: text(&a["artist_name"]), by: String::new(), plays: count(&a["listen_count"]) }).collect(),
        songs: items(&songs["payload"]["recordings"]).into_iter().take(TOP).map(|t| Entry { name: text(&t["track_name"]), by: text(&t["artist_name"]), plays: count(&t["listen_count"]) }).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_item_comes_as_an_object_not_a_list() {
        let one: Value = serde_json::json!({"artist": {"name": "A", "playcount": "7"}});
        let many: Value = serde_json::json!({"artist": [{"name": "A"}, {"name": "B"}]});
        assert_eq!(items(&one["artist"]).len(), 1);
        assert_eq!(items(&many["artist"]).len(), 2);
        assert_eq!(items(&Value::Null).len(), 0);
    }

    #[test]
    fn counts_come_as_numbers_or_text() {
        assert_eq!(count(&serde_json::json!("12")), 12);
        assert_eq!(count(&serde_json::json!(12)), 12);
        assert_eq!(count(&Value::Null), 0);
    }
}
