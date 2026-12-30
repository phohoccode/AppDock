//! Durable Smart Rollback & Binary-Search Culprit Finder (`bisect_sessions`).
//!
//! Supports:
//! - Multiple culprits (continues across deferred suspect subsets on demand)
//! - Flaky / non-deterministic errors & `Inconclusive` verdicts without discarding suspects
//! - Durable Cancel & Resume via SQLite WAL `bisect_sessions`
//! - Zero automatic mutations: every probe or cleanup only emits `Vec<PlanItemRequest>`
//!   that MUST pass through `DryRunPlanner -> SafetyEngine -> ReviewChangesModal`.

use crate::error::{CoreError, CoreResult};
use appdock_android::{PackageId, PackageInstallState, PackageOrigin, ScannedPackage};
use appdock_safety::{PackageAction, PlanItemRequest};
use appdock_store::{AppDockStore, BisectSessionRecord, JournalItemStatus};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BisectVerdict {
    /// Issue disappeared while the current probe group was restored.
    Fixed,
    /// Issue still occurred while the current probe group was restored.
    StillBroken,
    /// Test could not reproduce reliably (flaky / uncertain) — keep suspects intact.
    Inconclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BisectSessionStatus {
    Active,
    Completed,
    Cancelled,
}

impl BisectSessionStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectStepRecord {
    pub step_no: usize,
    pub probed_packages: Vec<String>,
    pub verdict: BisectVerdict,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectCandidateAction {
    pub package_id: String,
    pub restore_action: PackageAction,
    pub original_action: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectSessionState {
    pub session_id: String,
    pub physical_serial: String,
    pub user_id: u32,
    pub source_op_id: String,
    pub status: BisectSessionStatus,
    pub candidates: Vec<BisectCandidateAction>,
    /// Current suspect package IDs being narrowed.
    pub active_group: Vec<String>,
    /// Current half proposed/restored to test.
    pub current_probe: Vec<String>,
    /// Remaining suspect subsets preserved for multi-culprit or interaction checks.
    pub pending_groups: Vec<Vec<String>>,
    /// Packages tested and marked innocent for the resolved issue(s) (never auto-re-disabled).
    pub cleared_innocent: Vec<String>,
    /// Isolated culprit package IDs.
    pub confirmed_culprits: Vec<String>,
    /// Suspects whose step returned `Inconclusive`.
    pub inconclusive_suspects: Vec<String>,
    pub history: Vec<BisectStepRecord>,
    pub note_en: String,
    pub note_vi: String,
}

impl BisectSessionState {
    /// Generates `PlanItemRequest`s to restore `current_probe` (must pass `DryRunPlanner`).
    pub fn build_probe_restore_requests(
        &self,
        live_packages: &[ScannedPackage],
    ) -> Vec<PlanItemRequest> {
        let live_map: HashMap<&str, &ScannedPackage> = live_packages
            .iter()
            .map(|p| (p.package_id.as_str(), p))
            .collect();
        let cand_map: HashMap<&str, &BisectCandidateAction> = self
            .candidates
            .iter()
            .map(|c| (c.package_id.as_str(), c))
            .collect();

        let mut reqs = Vec::new();
        for pid_str in &self.current_probe {
            let Ok(pid) = PackageId::parse(pid_str) else {
                continue;
            };
            let Some(live) = live_map.get(pid_str.as_str()) else {
                continue;
            };
            if live.state == PackageInstallState::Enabled {
                continue; // Already restored
            }
            let action = match live.state {
                PackageInstallState::Disabled => PackageAction::Enable,
                PackageInstallState::UninstalledForUser if live.origin != PackageOrigin::User => {
                    PackageAction::RestoreExisting
                }
                _ => cand_map
                    .get(pid_str.as_str())
                    .map_or(PackageAction::Enable, |c| c.restore_action),
            };
            reqs.push(PlanItemRequest {
                package_id: pid,
                action,
                known_needed_by: Vec::new(),
            });
        }
        reqs
    }

    /// Generates explicit user-confirmed `Disable` requests ONLY for `cleared_innocent`
    /// packages (never touches `confirmed_culprits` or `inconclusive_suspects`).
    pub fn build_confirm_reapply_innocent_requests(
        &self,
        live_packages: &[ScannedPackage],
    ) -> Vec<PlanItemRequest> {
        let live_map: HashMap<&str, &ScannedPackage> = live_packages
            .iter()
            .map(|p| (p.package_id.as_str(), p))
            .collect();
        let culprit_set: HashSet<&str> =
            self.confirmed_culprits.iter().map(String::as_str).collect();
        let incon_set: HashSet<&str> = self
            .inconclusive_suspects
            .iter()
            .map(String::as_str)
            .collect();

        let mut reqs = Vec::new();
        for pid_str in &self.cleared_innocent {
            if culprit_set.contains(pid_str.as_str()) || incon_set.contains(pid_str.as_str()) {
                continue;
            }
            let Some(live) = live_map.get(pid_str.as_str()) else {
                continue;
            };
            if live.state != PackageInstallState::Enabled {
                continue;
            }
            if let Ok(pid) = PackageId::parse(pid_str) {
                reqs.push(PlanItemRequest {
                    package_id: pid,
                    action: PackageAction::Disable,
                    known_needed_by: Vec::new(),
                });
            }
        }
        reqs
    }
}

/// Starts and persists a new Culprit Bisect session from a journaled batch operation.
pub fn start_bisect_session(
    store: &mut AppDockStore,
    physical_serial: &str,
    user_id: u32,
    source_op_id: &str,
) -> CoreResult<BisectSessionState> {
    let op = store
        .get_operation(source_op_id)?
        .ok_or_else(|| CoreError::InvalidState(format!("Operation '{source_op_id}' not found.")))?;
    if op.physical_serial != physical_serial || op.user_id != user_id {
        return Err(CoreError::InvalidState(
            "Operation does not belong to the active device/profile.".into(),
        ));
    }

    let items = store.list_operation_items(source_op_id)?;
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();

    for it in items {
        if it.status != JournalItemStatus::Committed {
            continue;
        }
        if !seen.insert(it.package_id.clone()) {
            continue;
        }
        let restore_action = if it.action == "Disable" {
            PackageAction::Enable
        } else if it.action.starts_with("UninstallForUser") && it.before_state != "User" {
            PackageAction::RestoreExisting
        } else {
            continue;
        };
        candidates.push(BisectCandidateAction {
            package_id: it.package_id,
            restore_action,
            original_action: it.action,
        });
    }

    if candidates.is_empty() {
        return Err(CoreError::InvalidState(
            "No reversible disabled or removed system packages found in this operation.".into(),
        ));
    }

    let active_group: Vec<String> = candidates.iter().map(|c| c.package_id.clone()).collect();
    let current_probe = first_half(&active_group);
    let session = BisectSessionState {
        session_id: Uuid::new_v4().to_string(),
        physical_serial: physical_serial.to_string(),
        user_id,
        source_op_id: source_op_id.to_string(),
        status: BisectSessionStatus::Active,
        candidates,
        active_group,
        current_probe,
        pending_groups: Vec::new(),
        cleared_innocent: Vec::new(),
        confirmed_culprits: Vec::new(),
        inconclusive_suspects: Vec::new(),
        history: Vec::new(),
        note_en:
            "Step 1: Review & restore the first suspect group, then test if the issue goes away."
                .into(),
        note_vi:
            "Bước 1: Xem & khôi phục nhóm nghi ngờ đầu tiên, sau đó kiểm tra xem lỗi đã hết chưa."
                .into(),
    };
    persist_session(store, &session)?;
    Ok(session)
}

/// Advances an active bisect session based on user observation (`Fixed`, `StillBroken`, `Inconclusive`).
pub fn advance_bisect_session(
    store: &mut AppDockStore,
    session_id: &str,
    verdict: BisectVerdict,
    note: Option<String>,
) -> CoreResult<BisectSessionState> {
    let mut session = load_bisect_session(store, session_id)?;
    if session.status == BisectSessionStatus::Cancelled {
        return Err(CoreError::InvalidState(
            "Bisect session is cancelled. Resume it before advancing.".into(),
        ));
    }
    if session.status == BisectSessionStatus::Completed {
        return Ok(session);
    }

    let step_no = session.history.len() + 1;
    let probed = session.current_probe.clone();
    session.history.push(BisectStepRecord {
        step_no,
        probed_packages: probed.clone(),
        verdict,
        note,
    });

    match verdict {
        BisectVerdict::Inconclusive => {
            for p in &probed {
                if !session.inconclusive_suspects.contains(p) {
                    session.inconclusive_suspects.push(p.clone());
                }
            }
            // Swap to complement half if available so flaky tests can probe the alternative without losing suspects.
            let probe_set: HashSet<&str> = probed.iter().map(String::as_str).collect();
            let complement: Vec<String> = session
                .active_group
                .iter()
                .filter(|p| !probe_set.contains(p.as_str()))
                .cloned()
                .collect();
            if complement.is_empty() {
                session.note_en = "Result was inconclusive for this suspect. Re-test when the issue reproduces, or cancel/finish.".into();
                session.note_vi =
                    "Kết quả chưa rõ. Hãy thử lại khi lỗi tái hiện ổn định hoặc tạm dừng phiên."
                        .into();
            } else {
                session.pending_groups.push(probed);
                session.current_probe = complement;
                session.note_en = "Previous result was inconclusive. Suspects preserved; you can re-test or probe the other half.".into();
                session.note_vi = "Kết quả chưa rõ (lỗi chập chờn). Toàn bộ nghi phạm được giữ lại; bạn có thể thử nhóm còn lại.".into();
            }
        }
        BisectVerdict::Fixed => {
            let probe_set: HashSet<&str> = probed.iter().map(String::as_str).collect();
            let other_half: Vec<String> = session
                .active_group
                .iter()
                .filter(|p| !probe_set.contains(p.as_str()))
                .cloned()
                .collect();
            if !other_half.is_empty() {
                session.pending_groups.push(other_half);
            }
            if probed.len() <= 1 {
                if let Some(culprit) = probed.into_iter().next()
                    && !session.confirmed_culprits.contains(&culprit)
                {
                    session.confirmed_culprits.push(culprit);
                }
                session.active_group.clear();
                session.current_probe.clear();
                session.status = BisectSessionStatus::Completed;
                session.note_en = "Culprit isolated! Innocent apps stay safe until you choose to re-disable them. If another issue remains, check remaining suspects for a second culprit.".into();
                session.note_vi = "Đã khoanh vùng được gói gây lỗi! Các gói còn lại không tự động tắt cho đến khi bạn xác nhận. Nếu vẫn còn lỗi khác, có thể tiếp tục kiểm tra thêm thủ phạm thứ 2.".into();
            } else {
                session.active_group = probed;
                session.current_probe = first_half(&session.active_group);
                session.note_en = format!(
                    "Issue fixed! Narrowing down among {} suspect(s); next probe checks {}.",
                    session.active_group.len(),
                    session.current_probe.len()
                );
                session.note_vi = format!(
                    "Đã hết lỗi! Đang thu hẹp trong {} gói nghi ngờ; bước tiếp theo kiểm tra {} gói.",
                    session.active_group.len(),
                    session.current_probe.len()
                );
            }
        }
        BisectVerdict::StillBroken => {
            for p in &probed {
                if !session.cleared_innocent.contains(p) {
                    session.cleared_innocent.push(p.clone());
                }
            }
            let probe_set: HashSet<&str> = probed.iter().map(String::as_str).collect();
            let remaining: Vec<String> = session
                .active_group
                .iter()
                .filter(|p| !probe_set.contains(p.as_str()))
                .cloned()
                .collect();
            if !remaining.is_empty() {
                session.active_group = remaining;
                session.current_probe = first_half(&session.active_group);
                session.note_en = format!(
                    "Still broken; checking the remaining {} suspect(s).",
                    session.active_group.len()
                );
                session.note_vi = format!(
                    "Vẫn còn lỗi; chuyển sang kiểm tra {} gói nghi ngờ còn lại.",
                    session.active_group.len()
                );
            } else if let Some(next_group) = session.pending_groups.pop() {
                session.active_group = next_group;
                session.current_probe = first_half(&session.active_group);
                session.note_en =
                    "Checking deferred suspect group (possible multi-culprit interaction).".into();
                session.note_vi =
                    "Chuyển sang nhóm nghi ngờ dự phòng (có thể có nhiều thủ phạm cùng lúc)."
                        .into();
            } else {
                session.active_group.clear();
                session.current_probe.clear();
                session.status = BisectSessionStatus::Completed;
                session.note_en = "All suspect subsets tested and issue persisted. The cause may involve combined packages or an external change.".into();
                session.note_vi = "Đã kiểm tra hết các nhóm nhưng lỗi vẫn còn. Có thể do tương tác nhiều gói cùng lúc hoặc nguyên nhân ngoài đợt thao tác này.".into();
            }
        }
    }

    persist_session(store, &session)?;
    Ok(session)
}

/// Continues a completed bisect session into remaining `pending_groups` to hunt for an
/// additional culprit (multi-culprit support).
pub fn continue_bisect_multi_culprit(
    store: &mut AppDockStore,
    session_id: &str,
) -> CoreResult<BisectSessionState> {
    let mut session = load_bisect_session(store, session_id)?;
    let Some(next_group) = session.pending_groups.pop() else {
        return Err(CoreError::InvalidState(
            "No remaining untested suspect groups in this session.".into(),
        ));
    };
    session.status = BisectSessionStatus::Active;
    session.active_group = next_group;
    session.current_probe = first_half(&session.active_group);
    session.note_en = format!(
        "Multi-culprit search: testing remaining {} suspect(s).",
        session.active_group.len()
    );
    session.note_vi = format!(
        "Tìm thêm thủ phạm: đang kiểm tra {} gói nghi ngờ còn lại.",
        session.active_group.len()
    );
    persist_session(store, &session)?;
    Ok(session)
}

pub fn cancel_bisect_session(
    store: &mut AppDockStore,
    session_id: &str,
) -> CoreResult<BisectSessionState> {
    let mut session = load_bisect_session(store, session_id)?;
    session.status = BisectSessionStatus::Cancelled;
    session.note_en = "Session paused/cancelled. You can resume anytime.".into();
    session.note_vi = "Đã tạm dừng phiên tìm lỗi. Bạn có thể tiếp tục bất cứ lúc nào.".into();
    persist_session(store, &session)?;
    Ok(session)
}

pub fn resume_bisect_session(
    store: &mut AppDockStore,
    session_id: &str,
) -> CoreResult<BisectSessionState> {
    let mut session = load_bisect_session(store, session_id)?;
    if session.status == BisectSessionStatus::Cancelled {
        session.status = BisectSessionStatus::Active;
        if session.current_probe.is_empty() && !session.active_group.is_empty() {
            session.current_probe = first_half(&session.active_group);
        }
        session.note_en = "Resumed culprit search session.".into();
        session.note_vi = "Đã khôi phục phiên tìm gói gây lỗi.".into();
        persist_session(store, &session)?;
    }
    Ok(session)
}

pub fn load_bisect_session(
    store: &AppDockStore,
    session_id: &str,
) -> CoreResult<BisectSessionState> {
    let rec = store.get_bisect_session(session_id)?.ok_or_else(|| {
        CoreError::InvalidState(format!("Bisect session '{session_id}' not found."))
    })?;
    serde_json::from_str(&rec.state_json)
        .map_err(|e| CoreError::InvalidState(format!("Corrupt bisect session JSON: {e}")))
}

pub fn list_bisect_sessions_for_device(
    store: &AppDockStore,
    physical_serial: &str,
    user_id: u32,
) -> CoreResult<Vec<BisectSessionState>> {
    let recs = store.list_bisect_sessions(physical_serial, user_id, 10)?;
    let mut out = Vec::with_capacity(recs.len());
    for rec in recs {
        if let Ok(state) = serde_json::from_str::<BisectSessionState>(&rec.state_json) {
            out.push(state);
        }
    }
    Ok(out)
}

fn first_half(items: &[String]) -> Vec<String> {
    if items.len() <= 1 {
        return items.to_vec();
    }
    let mid = items.len() / 2;
    items[..mid].to_vec()
}

fn persist_session(store: &mut AppDockStore, session: &BisectSessionState) -> CoreResult<()> {
    let state_json = serde_json::to_string(session)
        .map_err(|e| CoreError::InvalidState(format!("Serialize bisect session: {e}")))?;
    store.save_bisect_session(&BisectSessionRecord {
        session_id: session.session_id.clone(),
        physical_serial: session.physical_serial.clone(),
        user_id: session.user_id,
        source_op_id: session.source_op_id.clone(),
        status: session.status.as_str().to_string(),
        state_json,
        created_at: String::new(),
        updated_at: String::new(),
    })?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_store::{JournalOperationRecord, JournalOperationStatus, NewJournalItem};

    fn seed_op(store: &mut AppDockStore, pkgs: &[&str]) -> String {
        let op_id = "op-bisect-test".to_string();
        store
            .create_operation(&JournalOperationRecord {
                op_id: op_id.clone(),
                physical_serial: "SER_B".into(),
                transport_serial: "SER_B".into(),
                user_id: 0,
                device_model: "CPH".into(),
                snapshot_id: None,
                status: JournalOperationStatus::Completed,
                created_at: "2026-12-30T10:00:00Z".into(),
                finished_at: Some("2026-12-30T10:01:00Z".into()),
            })
            .unwrap();
        let cmds = vec!["pm disable-user --user 0 pkg".to_string()];
        for (i, pkg) in pkgs.iter().enumerate() {
            let item_id = store
                .append_operation_item(&NewJournalItem {
                    op_id: &op_id,
                    seq_no: i64::try_from(i).unwrap_or(0),
                    package_id: pkg,
                    action: "Disable",
                    before_state: "Enabled",
                    wanted_state: "Disabled",
                    adb_commands: &cmds,
                })
                .unwrap();
            store
                .mark_item_committed(item_id, "Disabled", None, None)
                .unwrap();
        }
        op_id
    }

    #[test]
    fn bisect_handles_inconclusive_cancel_resume_and_multi_culprit() {
        let mut store = AppDockStore::open_in_memory().unwrap();
        let op_id = seed_op(
            &mut store,
            &["com.a.one", "com.b.two", "com.c.three", "com.d.four"],
        );

        let s0 = start_bisect_session(&mut store, "SER_B", 0, &op_id).unwrap();
        assert_eq!(s0.current_probe, vec!["com.a.one", "com.b.two"]);

        // Step 1: Inconclusive (flaky error) -> keeps suspects and allows swapping/retesting.
        let s1 = advance_bisect_session(
            &mut store,
            &s0.session_id,
            BisectVerdict::Inconclusive,
            None,
        )
        .unwrap();
        assert_eq!(s1.inconclusive_suspects, vec!["com.a.one", "com.b.two"]);
        assert_eq!(s1.current_probe, vec!["com.c.three", "com.d.four"]);

        // Cancel & Resume durably.
        let sc = cancel_bisect_session(&mut store, &s0.session_id).unwrap();
        assert_eq!(sc.status, BisectSessionStatus::Cancelled);
        let sr = resume_bisect_session(&mut store, &s0.session_id).unwrap();
        assert_eq!(sr.status, BisectSessionStatus::Active);

        // Fixed on [com.c.three, com.d.four] -> narrows to com.c.three
        let s2 =
            advance_bisect_session(&mut store, &s0.session_id, BisectVerdict::Fixed, None).unwrap();
        assert_eq!(s2.current_probe, vec!["com.c.three"]);

        // Fixed on com.c.three -> confirms first culprit!
        let s3 =
            advance_bisect_session(&mut store, &s0.session_id, BisectVerdict::Fixed, None).unwrap();
        assert_eq!(s3.status, BisectSessionStatus::Completed);
        assert_eq!(s3.confirmed_culprits, vec!["com.c.three"]);

        // Multi-culprit: continue into remaining suspects!
        let s4 = continue_bisect_multi_culprit(&mut store, &s0.session_id).unwrap();
        assert_eq!(s4.status, BisectSessionStatus::Active);
        assert_ne!(s4.current_probe, Vec::<String>::new());
    }
}
