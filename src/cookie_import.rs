//! Signing in without a webview (Android): the cookies a browser exported or showed.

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
