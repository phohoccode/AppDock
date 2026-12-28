//! Read-only Android multi-user & profile discovery (never hardcodes user 0).

use crate::error::AndroidResult;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

// Standard AOSP UserInfo bit flags (frameworks/base/core/java/android/content/pm/UserInfo.java).
const FLAG_PRIMARY: u32 = 0x0000_0001;
const FLAG_GUEST: u32 = 0x0000_0004;
const FLAG_MANAGED_PROFILE: u32 = 0x0000_0020;
const FLAG_MAIN: u32 = 0x0000_4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UserProfileKind {
    Owner,
    WorkProfile,
    Guest,
    CloneOrDualApp,
    SecondaryUser,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AndroidUser {
    pub id: u32,
    pub name: String,
    pub flags: u32,
    pub running: bool,
    pub accessible: bool,
    pub inaccessible_reason: Option<String>,
    pub profile_kind: UserProfileKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserDiscoveryReport {
    pub current_foreground_user_id: Option<u32>,
    pub users: Vec<AndroidUser>,
    pub round_trips: u32,
}

impl UserDiscoveryReport {
    /// Picks the best default user to display: prefers the foreground user if accessible,
    /// otherwise the first accessible user.
    pub fn preferred_user(&self) -> Option<&AndroidUser> {
        if let Some(fg) = self.current_foreground_user_id
            && let Some(u) = self.users.iter().find(|u| u.id == fg && u.accessible)
        {
            return Some(u);
        }
        self.users.iter().find(|u| u.accessible)
    }
}

/// Discovers all Android users/profiles, determines the active foreground user, and
/// checks whether `shell` (UID 2000) can query packages for each user.
pub async fn discover_users<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    sdk_int: u32,
    cancel: CancellationToken,
) -> AndroidResult<UserDiscoveryReport> {
    // 1 round-trip to list users + active foreground user.
    let probe_cmd =
        "echo ===FG===; am get-current-user 2>/dev/null; echo ===USERS===; pm list users";
    let out = transport
        .shell(serial, probe_cmd, None, cancel.clone())
        .await?;
    let mut round_trips = 1u32;

    let (fg_user, mut users) = parse_user_probe(&out.stdout);

    // Fallback for very old SDKs (< 21) where `pm list users` may not exist.
    if users.is_empty() && sdk_int > 0 && sdk_int < 21 {
        let id = fg_user.unwrap_or(0);
        users.push(AndroidUser {
            id,
            name: "Owner".to_string(),
            flags: FLAG_PRIMARY,
            running: true,
            accessible: true,
            inaccessible_reason: None,
            profile_kind: UserProfileKind::Owner,
        });
        return Ok(UserDiscoveryReport {
            current_foreground_user_id: Some(id),
            users,
            round_trips,
        });
    }

    // Single extra batched round-trip to test package-listing accessibility for every user
    // (detecting protected profiles like DualApp / Secure Folder / locked Work Profile).
    if sdk_int >= 21 && !users.is_empty() {
        let mut check_script = String::new();
        for u in &users {
            use std::fmt::Write as _;
            let _ = write!(
                check_script,
                "pm list packages --user {} >/dev/null 2>&1 && echo ACCESS:{}:OK || echo ACCESS:{}:DENIED;",
                u.id, u.id, u.id
            );
        }
        if let Ok(access_out) = transport.shell(serial, &check_script, None, cancel).await {
            round_trips += 1;
            apply_accessibility_probe(&mut users, &access_out.stdout);
        }
    }

    Ok(UserDiscoveryReport {
        current_foreground_user_id: fg_user,
        users,
        round_trips,
    })
}

fn parse_user_probe(raw: &str) -> (Option<u32>, Vec<AndroidUser>) {
    let mut fg_user = None;
    let mut users_section = String::new();
    let mut in_fg = false;
    let mut in_users = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "===FG===" {
            in_fg = true;
            in_users = false;
            continue;
        }
        if trimmed == "===USERS===" {
            in_fg = false;
            in_users = true;
            continue;
        }
        if in_fg && fg_user.is_none() {
            fg_user = trimmed.parse::<u32>().ok();
        } else if in_users {
            users_section.push_str(line);
            users_section.push('\n');
        }
    }

    (fg_user, parse_users(&users_section))
}

/// Parses `pm list users` output defensively.
///
/// Expected format per line: `\tUserInfo{<id>:<name>:<hex_flags>}[ running]`.
/// Because `<name>` may contain spaces or colons (`:`), the ID is parsed before the
/// first colon and `<hex_flags>` after the last colon.
pub fn parse_users(output: &str) -> Vec<AndroidUser> {
    let mut out = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(after_prefix) = trimmed.strip_prefix("UserInfo{") else {
            continue;
        };
        let Some(close_idx) = after_prefix.rfind('}') else {
            continue;
        };
        let inner = &after_prefix[..close_idx];
        let trailing = after_prefix[close_idx + 1..].trim();
        let running = trailing.contains("running");

        let Some((id_str, rest)) = inner.split_once(':') else {
            continue;
        };
        let Ok(id) = id_str.trim().parse::<u32>() else {
            continue;
        };
        let Some((name_raw, flags_hex)) = rest.rsplit_once(':') else {
            continue;
        };
        let Ok(flags) = u32::from_str_radix(flags_hex.trim(), 16) else {
            continue;
        };
        let name = name_raw.to_string();
        let profile_kind = classify_profile_kind(id, &name, flags);
        out.push(AndroidUser {
            id,
            name,
            flags,
            running,
            accessible: true,
            inaccessible_reason: None,
            profile_kind,
        });
    }
    out
}

fn classify_profile_kind(id: u32, name: &str, flags: u32) -> UserProfileKind {
    let lower = name.to_ascii_lowercase();
    if flags & FLAG_MANAGED_PROFILE != 0 {
        UserProfileKind::WorkProfile
    } else if flags & FLAG_GUEST != 0 {
        UserProfileKind::Guest
    } else if id == 999
        || id == 95
        || lower.contains("dual")
        || lower.contains("clone")
        || lower.contains("multiapp")
    {
        UserProfileKind::CloneOrDualApp
    } else if id == 0 || (flags & (FLAG_PRIMARY | FLAG_MAIN) != 0) {
        UserProfileKind::Owner
    } else {
        UserProfileKind::SecondaryUser
    }
}

fn apply_accessibility_probe(users: &mut [AndroidUser], output: &str) {
    for line in output.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("ACCESS:") else {
            continue;
        };
        let Some((id_str, status)) = rest.split_once(':') else {
            continue;
        };
        let Ok(id) = id_str.parse::<u32>() else {
            continue;
        };
        if let Some(u) = users.iter_mut().find(|u| u.id == id) {
            if status == "DENIED" {
                u.accessible = false;
                u.inaccessible_reason = Some(
                    "Profile is locked or restricted from ADB shell (e.g. DualApp/Work/Private)"
                        .to_string(),
                );
            } else if status == "OK" {
                u.accessible = true;
                u.inaccessible_reason = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_users_with_colons_spaces_and_profiles() {
        let raw = "\
Users:
\tUserInfo{0:Owner: User:c13} running
\tUserInfo{10:Work profile:1030} running
\tUserInfo{999:MultiApp:2000010} running
\tUserInfo{11:Guest:404}
";
        let users = parse_users(raw);
        assert_eq!(users.len(), 4);
        assert_eq!(users[0].id, 0);
        assert_eq!(users[0].name, "Owner: User");
        assert_eq!(users[0].profile_kind, UserProfileKind::Owner);
        assert!(users[0].running);

        assert_eq!(users[1].id, 10);
        assert_eq!(users[1].profile_kind, UserProfileKind::WorkProfile);

        assert_eq!(users[2].id, 999);
        assert_eq!(users[2].profile_kind, UserProfileKind::CloneOrDualApp);

        assert_eq!(users[3].id, 11);
        assert_eq!(users[3].profile_kind, UserProfileKind::Guest);
        assert!(!users[3].running);
    }

    #[test]
    fn marks_denied_users_inaccessible() {
        let mut users = parse_users(
            "\tUserInfo{0:Owner:c13} running\n\tUserInfo{999:MultiApp:2000010} running\n",
        );
        apply_accessibility_probe(&mut users, "ACCESS:0:OK\nACCESS:999:DENIED\n");
        assert!(users[0].accessible);
        assert!(!users[1].accessible);
        assert!(users[1].inaccessible_reason.is_some());
    }
}
