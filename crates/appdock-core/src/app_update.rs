//! User-initiated GitHub Releases update checker (ZERO telemetry, NO auto-download/execute).
//!
//! Strictly compares semantic versions and returns release metadata + release URL for the user
//! to inspect and download manually.

use serde::{Deserialize, Serialize};

pub const APPDOCK_RELEASES_API_URL: &str =
    "https://api.github.com/repos/phohoccode/AppDock/releases/latest";
pub const APPDOCK_RELEASES_PAGE_URL: &str = "https://github.com/phohoccode/AppDock/releases";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub changelog_excerpt: String,
    pub published_at: Option<String>,
    pub source_note: String,
}

#[derive(Debug, Deserialize)]
struct GithubReleasePayload {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    published_at: Option<String>,
}

/// Parses a semantic version string (`v1.2.3` or `1.2.3-preview`) into `(major, minor, patch)`.
pub fn parse_semver_triplet(raw: &str) -> Option<(u64, u64, u64)> {
    let stripped = raw.trim().trim_start_matches(['v', 'V']);
    let core = stripped.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Compares `current` and `latest` versions safely without executing anything.
pub fn evaluate_release_json(
    current_version: &str,
    json: &str,
) -> Result<UpdateCheckResult, String> {
    let payload: GithubReleasePayload =
        serde_json::from_str(json).map_err(|e| format!("Invalid GitHub release JSON: {e}"))?;
    let cur = parse_semver_triplet(current_version).unwrap_or((0, 0, 0));
    let lat = parse_semver_triplet(&payload.tag_name)
        .ok_or_else(|| format!("Unrecognized release tag '{}'", payload.tag_name))?;
    let update_available = lat > cur;
    let changelog_excerpt: String = payload.body.chars().take(1200).collect();

    Ok(UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: payload.tag_name,
        update_available,
        release_url: if payload
            .html_url
            .starts_with("https://github.com/phohoccode/AppDock")
        {
            payload.html_url
        } else {
            APPDOCK_RELEASES_PAGE_URL.to_string()
        },
        changelog_excerpt,
        published_at: payload.published_at,
        source_note: "GitHub Releases API (manual download only; never auto-executes binaries)."
            .into(),
    })
}

/// Parses a GitHub Releases API JSON response (fetched over TLS via `appdock_classify::fetch_bounded_https`).
pub fn parse_release_response_bytes(
    current_version: &str,
    bytes: &[u8],
) -> Result<UpdateCheckResult, String> {
    if bytes.len() > 256 * 1024 {
        return Err("GitHub Releases response exceeded 256 KiB safety limit.".into());
    }
    let body = std::str::from_utf8(bytes)
        .map_err(|e| format!("GitHub Releases response was not valid UTF-8: {e}"))?;
    evaluate_release_json(current_version, body)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_and_guards_release_url() {
        let json = r#"{
            "tag_name": "v2.1.0",
            "html_url": "https://github.com/phohoccode/AppDock/releases/tag/v2.1.0",
            "body": "- Added Privacy Inspector\n- Added Curated Profiles",
            "published_at": "2026-12-29T00:00:00Z"
        }"#;
        let res = evaluate_release_json("2.0.0", json).unwrap();
        assert!(res.update_available);
        assert_eq!(res.latest_version, "v2.1.0");

        let same = evaluate_release_json("2.1.0", json).unwrap();
        assert!(!same.update_available);

        let spoof = r#"{
            "tag_name": "v9.9.9",
            "html_url": "https://evil.example/malware.exe",
            "body": "spoof"
        }"#;
        let guarded = evaluate_release_json("2.0.0", spoof).unwrap();
        assert_eq!(guarded.release_url, APPDOCK_RELEASES_PAGE_URL);
    }
}
