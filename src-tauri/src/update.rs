//! The update check (owner, 6 Dec 2026): reads `download/latest.json` on GitHub about a minute after start and once a
//! day, and says when a newer EsyType is out. It never downloads or installs anything. The links it opens are built
//! here from the version number, never taken from the file.
use serde::Deserialize;
use std::time::Duration;

pub const LATEST_URL: &str = "https://raw.githubusercontent.com/JoswinLynel/EsyType/main/download/latest.json";
const REPO: &str = "https://github.com/JoswinLynel/EsyType";
pub const CHANGES_URL: &str = "https://github.com/JoswinLynel/EsyType/blob/main/CHANGELOG.md";

#[derive(Deserialize)]
struct Latest {
    version: String,
}

/// "1.2.3" as numbers; None for anything else (no letters, no extra parts, at most 5 digits a part).
pub fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.split('.').map(|p| (!p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok()).flatten());
    let r = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(r)
}

/// What the file says: Some(version) when it is newer than `current`, None when not; Err when it cannot be read.
pub fn read(body: &str, current: &str) -> Result<Option<String>, String> {
    let bad = || "The update information could not be read.".to_string();
    let latest: Latest = serde_json::from_str(body).map_err(|_| bad())?;
    let new = parse(&latest.version).ok_or_else(bad)?;
    Ok((Some(new) > parse(current)).then_some(latest.version))
}

/// The installer's address for a version that `parse` accepted.
pub fn download_url(version: &str) -> String {
    format!("{REPO}/raw/main/download/EsyType_{version}_x64-setup.exe")
}

/// Asks GitHub. Ok(Some(v)): v is newer; Ok(None): up to date; Err: offline or a bad answer.
pub fn check(url: &str, current: &str) -> Result<Option<String>, String> {
    let offline = |_| "Couldn't check: no connection.".to_string();
    let client = reqwest::blocking::Client::builder().user_agent("EsyType").timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    let body = client.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.text()).map_err(offline)?;
    if body.len() > 4096 {
        return Err("The update information could not be read.".into());
    }
    read(&body, current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse("0.8.0"), Some((0, 8, 0)));
        assert_eq!(parse("10.20.300"), Some((10, 20, 300)));
        for bad in ["", "0.8", "0.8.0.1", "0.8.x", "v0.8.0", "0..8", "0.8.0-beta", " 0.8.0", "0.8.999999", "0.8.0/../x"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn newer_only() {
        assert_eq!(read(r#"{"version":"0.10.0"}"#, "0.9.0"), Ok(Some("0.10.0".into())));
        assert_eq!(read(r#"{"version":"0.8.1"}"#, "0.8.0"), Ok(Some("0.8.1".into())));
        assert_eq!(read(r#"{"version":"1.0.0","notes":"x"}"#, "0.8.0"), Ok(Some("1.0.0".into())));
        assert_eq!(read(r#"{"version":"0.8.0"}"#, "0.8.0"), Ok(None));
        assert_eq!(read(r#"{"version":"0.7.3"}"#, "0.8.0"), Ok(None));
    }

    #[test]
    fn bad_files() {
        for body in ["", "<html>", "{}", r#"{"version":8}"#, r#"{"version":"0.9.0\"; calc"}"#, r#"{"version":"https://x/0.9.0"}"#] {
            assert!(read(body, "0.8.0").is_err(), "{body}");
        }
    }

    #[test]
    fn links() {
        assert_eq!(download_url("0.9.0"), "https://github.com/JoswinLynel/EsyType/raw/main/download/EsyType_0.9.0_x64-setup.exe");
    }
}
