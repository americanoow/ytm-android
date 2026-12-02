//! Signing in without a webview (Android): the cookies a browser exported or showed, or
//! the web cookies Google gives for a microG account's token.

/// The `Cookie` header for youtube.com out of `text`: a `cookies.txt` file's lines, or a
/// request's `Cookie` header. `None` without the signed-in session's `SAPISID`.
pub fn youtube(text: &str) -> Option<String> {
    let pairs = pairs(text, "youtube.com");
    pairs.iter().any(|(name, _)| name == "SAPISID").then(|| header(&pairs))
}

/// Spotify's `sp_dc` cookie out of `text`, which can also be its value alone.
pub fn spotify(text: &str) -> Option<String> {
    if let Some((_, value)) = pairs(text, "spotify.com").into_iter().find(|(name, _)| name == "sp_dc") {
        return Some(value);
    }
    let text = text.trim();
    (!text.is_empty() && !text.contains(['=', ';', ' ', '\t', '\n'])).then(|| text.to_owned())
}

/// Name and value of each cookie in `text` that goes to `domain`.
fn pairs(text: &str, domain: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if text.lines().any(|l| l.split('\t').count() == 7) {
        for line in text.lines() {
            let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
            let fields: Vec<&str> = line.split('\t').collect();
            if line.starts_with('#') || fields.len() != 7 || !belongs(fields[0], domain) {
                continue;
            }
            set(&mut out, fields[5], fields[6].trim_end_matches('\r'));
        }
    } else {
        let text = text.trim();
        let text = text.strip_prefix("Cookie:").or_else(|| text.strip_prefix("cookie:")).unwrap_or(text);
        for pair in text.split([';', '\n']) {
            if let Some((name, value)) = pair.trim().split_once('=') {
                set(&mut out, name.trim(), value.trim());
            }
        }
    }
    out
}

fn belongs(host: &str, domain: &str) -> bool {
    let host = host.trim_start_matches('.').to_ascii_lowercase();
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// A later value of a name replaces the earlier one.
fn set(cookies: &mut Vec<(String, String)>, name: &str, value: &str) {
    if name.is_empty() {
        return;
    }
    match cookies.iter_mut().find(|(n, _)| n == name) {
        Some(c) => c.1 = value.to_owned(),
        None => cookies.push((name.to_owned(), value.to_owned())),
    }
}

fn header(cookies: &[(String, String)]) -> String {
    cookies.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; ")
}

/// The youtube.com cookies for an `OAuthLogin` token: the token buys a one-time
/// "uberauth" code, and `MergeSession` turns that into a web session, handing the cookies
/// out along a chain of redirects.
#[cfg(target_os = "android")]
pub fn from_oauth(token: &str) -> anyhow::Result<String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    rt.block_on(exchange(token))
}

#[cfg(target_os = "android")]
async fn exchange(token: &str) -> anyhow::Result<String> {
    use anyhow::Context;
    use reqwest::header;

    let http = crate::proxy::apply(reqwest::Client::builder()).redirect(reqwest::redirect::Policy::none()).build()?;
    let uber = http
        .get("https://accounts.google.com/OAuthLogin?source=ChromiumBrowser&issueuberauth=1")
        .bearer_auth(token)
        .send()
        .await?
        .error_for_status()
        .context("Google refused the account's token")?
        .text()
        .await?;
    let mut url = url::Url::parse_with_params(
        "https://accounts.google.com/MergeSession",
        &[("source", "ChromiumBrowser"), ("continue", "https://music.youtube.com/"), ("uberauth", uber.trim())],
    )?;
    // (domain, name, value): each request gets only its own site's cookies.
    let mut jar: Vec<(String, String, String)> = Vec::new();
    for _ in 0..12 {
        let host = url.host_str().unwrap_or_default().to_owned();
        let sent: Vec<(String, String)> = jar.iter().filter(|(d, _, _)| belongs(&host, d)).map(|(_, n, v)| (n.clone(), v.clone())).collect();
        let mut request = http.get(url.clone());
        if !sent.is_empty() {
            request = request.header(header::COOKIE, header(&sent));
        }
        let response = request.send().await?;
        for line in response.headers().get_all(header::SET_COOKIE).iter().filter_map(|v| v.to_str().ok()) {
            let mut parts = line.split(';');
            let Some((name, value)) = parts.next().and_then(|p| p.split_once('=')) else { continue };
            let domain = parts
                .filter_map(|p| p.trim().split_once('='))
                .find(|(k, _)| k.eq_ignore_ascii_case("domain"))
                .map_or_else(|| host.clone(), |(_, d)| d.trim_start_matches('.').to_ascii_lowercase());
            jar.retain(|(d, n, _)| *d != domain || n != name.trim());
            jar.push((domain, name.trim().to_owned(), value.trim().to_owned()));
        }
        let Some(next) = response.headers().get(header::LOCATION).and_then(|v| v.to_str().ok()) else { break };
        url = url.join(next)?;
        anyhow::ensure!(url.scheme() == "https", "Google redirected away from https");
    }
    let youtube: Vec<(String, String)> = jar.into_iter().filter(|(d, _, _)| belongs("music.youtube.com", d)).map(|(_, n, v)| (n, v)).collect();
    anyhow::ensure!(youtube.iter().any(|(n, _)| n == "SAPISID"), "Google gave no youtube.com session for this account");
    Ok(header(&youtube))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cookie_header_needs_sapisid() {
        assert_eq!(youtube("Cookie: SID=a; SAPISID=k/x=y").as_deref(), Some("SID=a; SAPISID=k/x=y"));
        assert_eq!(youtube("SID=a; HSID=b"), None);
    }

    #[test]
    fn a_cookies_file_keeps_only_youtubes() {
        let file = "# Netscape HTTP Cookie File\r\n\
            .youtube.com\tTRUE\t/\tTRUE\t0\tSAPISID\tmine\r\n\
            #HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tSID\thidden\r\n\
            .google.com\tTRUE\t/\tTRUE\t0\tSAPISID\tother\r\n\
            evilyoutube.com\tTRUE\t/\tTRUE\t0\tEVIL\tx\r\n";
        assert_eq!(youtube(file).as_deref(), Some("SAPISID=mine; SID=hidden"));
    }

    #[test]
    fn spotify_takes_the_cookie_or_its_value() {
        assert_eq!(spotify("sp_t=1; sp_dc=abc").as_deref(), Some("abc"));
        assert_eq!(spotify("  AQBx-y_z  ").as_deref(), Some("AQBx-y_z"));
        assert_eq!(spotify("sp_t=1"), None);
    }
}
