//! Live foreground activity & TYPE_APPLICATION_OVERLAY pop-up ad culprit probe and parser.

use crate::error::AndroidResult;
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayWindowEntry {
    pub package_id: String,
    pub window_type: String,
    pub is_visible: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundOverlayReport {
    pub focused_package: Option<String>,
    pub focused_activity: Option<String>,
    pub overlay_windows: Vec<OverlayWindowEntry>,
}

/// Identifies the currently focused foreground app/activity AND all active
/// `TYPE_APPLICATION_OVERLAY` windows (Popup Ad Culprit Finder) in 1 read-only round-trip.
pub async fn probe_live_foreground_and_overlays<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    cancel: CancellationToken,
) -> AndroidResult<ForegroundOverlayReport> {
    let cmd = "\
echo ===ACT===; dumpsys activity activities 2>/dev/null | grep -E 'topResumedActivity|mResumedActivity|ResumedActivity' | head -n 12; \
echo ===WIN===; dumpsys window windows 2>/dev/null | grep -E 'Window #|mCurrentFocus|mFocusedApp|ty=APPLICATION_OVERLAY|ty=2038|mHasSurface=|isOnScreen=' | head -n 160";

    let out = transport
        .shell(serial, cmd, Some(Duration::from_secs(12)), cancel)
        .await?;
    Ok(parse_foreground_and_overlays(&out.stdout))
}

pub fn parse_foreground_and_overlays(raw: &str) -> ForegroundOverlayReport {
    let mut report = ForegroundOverlayReport::default();
    let mut in_win = false;

    let mut cur_pkg: Option<String> = None;
    let mut cur_is_overlay = false;
    let mut cur_visible = false;
    let mut seen_overlays: HashSet<String> = HashSet::new();

    let flush_win = |pkg: &mut Option<String>,
                     is_ov: &mut bool,
                     vis: &mut bool,
                     seen: &mut HashSet<String>,
                     out: &mut Vec<OverlayWindowEntry>| {
        if *is_ov
            && let Some(p) = pkg.take()
            && seen.insert(p.clone())
        {
            out.push(OverlayWindowEntry {
                package_id: p,
                window_type: "APPLICATION_OVERLAY".to_string(),
                is_visible: *vis,
            });
        }
        *pkg = None;
        *is_ov = false;
        *vis = false;
    };

    for line in raw.lines() {
        let t = line.trim().trim_end_matches('\r');
        if t == "===WIN===" {
            in_win = true;
            continue;
        }
        if t == "===ACT===" {
            in_win = false;
            continue;
        }

        if !in_win {
            // Look for `<pkg>/<activity>` in `topResumedActivity=ActivityRecord{... com.foo/.Main ...}`
            if report.focused_package.is_none()
                && let Some((pkg, act)) = extract_component_from_line(t)
            {
                report.focused_package = Some(pkg);
                report.focused_activity = Some(act);
            }
            continue;
        }

        if t.contains("mCurrentFocus=")
            && report.focused_package.is_none()
            && let Some((pkg, act)) = extract_component_from_line(t)
        {
            report.focused_package = Some(pkg);
            report.focused_activity = Some(act);
        }

        if t.starts_with("Window #") {
            flush_win(
                &mut cur_pkg,
                &mut cur_is_overlay,
                &mut cur_visible,
                &mut seen_overlays,
                &mut report.overlay_windows,
            );
            cur_pkg = extract_package_from_window_header(t);
        } else {
            if t.contains("ty=APPLICATION_OVERLAY") || t.contains("ty=2038") {
                cur_is_overlay = true;
            }
            if t.contains("isOnScreen=true") || t.contains("mHasSurface=true") {
                cur_visible = true;
            }
        }
    }

    flush_win(
        &mut cur_pkg,
        &mut cur_is_overlay,
        &mut cur_visible,
        &mut seen_overlays,
        &mut report.overlay_windows,
    );

    report
}

pub(super) fn extract_component_from_line(line: &str) -> Option<(String, String)> {
    for tok in line.split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '(' | ')')) {
        let Some((pkg, act)) = tok.split_once('/') else {
            continue;
        };
        if pkg.contains('.') && PackageId::parse(pkg).is_ok() && !act.is_empty() {
            return Some((pkg.to_string(), format!("{pkg}/{act}")));
        }
    }
    None
}

fn extract_package_from_window_header(line: &str) -> Option<String> {
    // e.g. `Window #3 Window{abc1234 u0 com.ad.app/com.ad.app.Popup}:` or `Window{abc u0 com.ad.app}:`
    for tok in line.split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | ':')) {
        let candidate = tok.split('/').next().unwrap_or(tok);
        if candidate.contains('.') && PackageId::parse(candidate).is_ok() {
            return Some(candidate.to_string());
        }
    }
    None
}
