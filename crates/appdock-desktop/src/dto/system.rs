//! System diagnostic DTOs (Smart Lag Audit & Live Ad Trap).

use appdock_android::RunningProcessRam;
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LagAuditItemDto {
    pub package_id: String,
    pub friendly_name: String,
    pub tier: &'static str,
    pub pss_kb: u64,
    pub has_background_service: bool,
    pub recommended_action: &'static str,
    pub reason_en: String,
    pub reason_vi: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLagAuditDto {
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub active_services_count: usize,
    pub total_reclaimable_kb: u64,
    pub bloat_ram_hogs: Vec<LagAuditItemDto>,
    pub adware_suspects: Vec<LagAuditItemDto>,
    pub background_drainers: Vec<LagAuditItemDto>,
    pub running_processes: Vec<RunningProcessRam>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdTrapHitDto {
    pub timestamp: String,
    pub package_id: String,
    pub friendly_name: String,
    pub kind: &'static str,
    pub detail: String,
    pub safety_locked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdTrapEventDto {
    pub running: bool,
    pub remaining_secs: u32,
    pub hit: Option<AdTrapHitDto>,
}
