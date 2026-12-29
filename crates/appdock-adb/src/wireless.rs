//! Wireless ADB discovery and explicit user-initiated pairing/connection helpers.
//!
//! Clear separation of responsibilities:
//! 1. **mDNS Discovery** ([`discover_wireless_services`]): Strictly passive LAN browsing of
//!    `_adb-tls-connect._tcp.local.` (already-paired endpoints) and
//!    `_adb-tls-pairing._tcp.local.` (devices awaiting pairing). Performs ZERO mutations
//!    and NEVER auto-pairs or enables TCP/IP.
//! 2. **Pairing / Authentication** ([`pair_wireless_debugging`]): Explicit user-initiated
//!    Android 11+ Wireless Debugging pairing with `<ip>:<pair_port>` + 6-digit code.
//! 3. **Connection / Explicit TCP-IP** ([`connect_discovered_connect_services`],
//!    [`enable_usb_tcpip`]): Connects already-paired TLS endpoints or enables classic TCP/IP
//!    5555 only upon explicit user request.
//!
//! Portions adapted from iDock (`crates/idock-android/src/wireless.rs`, MIT OR Apache-2.0).

use crate::client::AdbClient;
use crate::error::AdbResult;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info};

pub const ADB_TLS_CONNECT_SERVICE: &str = "_adb-tls-connect._tcp.local.";
pub const ADB_TLS_PAIRING_SERVICE: &str = "_adb-tls-pairing._tcp.local.";
pub const DEFAULT_ADB_TCPIP_PORT: u16 = 5555;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WirelessServiceKind {
    /// Device advertising an active Android 11+ Wireless Debugging TLS connect port
    /// (requires prior pairing with this host's ADB RSA key).
    TlsConnect,
    /// Device currently showing the 6-digit Wireless Debugging pairing dialog.
    TlsPairing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirelessAdbService {
    pub instance_name: String,
    pub ip: IpAddr,
    pub port: u16,
    pub kind: WirelessServiceKind,
}

impl WirelessAdbService {
    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }
}

/// Passively discovers Android 11+ Wireless Debugging services advertised on the local LAN
/// via mDNS. Does NOT pair, connect, or mutate any device setting.
pub async fn discover_wireless_services(timeout: Duration) -> Vec<WirelessAdbService> {
    tokio::task::spawn_blocking(move || discover_mdns_blocking(timeout))
        .await
        .unwrap_or_default()
}

fn discover_mdns_blocking(timeout: Duration) -> Vec<WirelessAdbService> {
    let Ok(daemon) = ServiceDaemon::new() else {
        return Vec::new();
    };
    let Ok(rx_connect) = daemon.browse(ADB_TLS_CONNECT_SERVICE) else {
        let _ = daemon.shutdown();
        return Vec::new();
    };
    let rx_pair = daemon.browse(ADB_TLS_PAIRING_SERVICE).ok();

    let deadline = Instant::now() + timeout;
    let mut found: HashMap<(IpAddr, u16), WirelessAdbService> = HashMap::new();

    while Instant::now() < deadline {
        let remaining = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(60));
        if let Ok(ServiceEvent::ServiceResolved(info)) = rx_connect.recv_timeout(remaining)
            && let Some(ip) = pick_preferred_ip(info.get_addresses())
        {
            let port = info.get_port();
            found.insert(
                (ip, port),
                WirelessAdbService {
                    instance_name: info.get_fullname().to_string(),
                    ip,
                    port,
                    kind: WirelessServiceKind::TlsConnect,
                },
            );
        }
        if let Some(ref rx_p) = rx_pair {
            while let Ok(ev) = rx_p.try_recv() {
                if let ServiceEvent::ServiceResolved(info) = ev
                    && let Some(ip) = pick_preferred_ip(info.get_addresses())
                {
                    let port = info.get_port();
                    found.insert(
                        (ip, port),
                        WirelessAdbService {
                            instance_name: info.get_fullname().to_string(),
                            ip,
                            port,
                            kind: WirelessServiceKind::TlsPairing,
                        },
                    );
                }
            }
        }
    }

    let _ = daemon.shutdown();
    found.into_values().collect()
}

pub(crate) fn pick_preferred_ip(addrs: &HashSet<IpAddr>) -> Option<IpAddr> {
    addrs
        .iter()
        .copied()
        .find(|a| a.is_ipv4() && !a.is_loopback())
        .or_else(|| addrs.iter().copied().find(|a| !a.is_loopback()))
}

/// Attempts to attach ADB to already-paired Android 11+ Wireless Debugging `TlsConnect`
/// endpoints discovered via mDNS. Never initiates pairing or modifies USB/TCP settings.
pub async fn connect_discovered_tls_devices(
    adb: &AdbClient,
    scan_timeout: Duration,
) -> Vec<String> {
    let services = discover_wireless_services(scan_timeout).await;
    let mut connected = Vec::new();
    for svc in services
        .into_iter()
        .filter(|s| s.kind == WirelessServiceKind::TlsConnect)
    {
        let ep = svc.endpoint();
        match adb.connect_wifi(&ep).await {
            Ok(_) => {
                debug!(endpoint = %ep, "Attached already-paired Wireless Debugging device");
                connected.push(ep);
            }
            Err(e) => {
                debug!(endpoint = %ep, error = %e, "Skipped Wireless Debugging endpoint");
            }
        }
    }
    connected
}

/// Explicit user-initiated action: authenticates & pairs with an Android 11+ Wireless
/// Debugging pairing service (`<ip>:<pair_port>` + 6-digit code). Does NOT automatically
/// enable TCP/IP 5555.
pub async fn pair_wireless_debugging(
    adb: &AdbClient,
    pair_endpoint: &str,
    pairing_code: &str,
) -> AdbResult<String> {
    let reply = adb.pair_wireless(pair_endpoint, pairing_code).await?;
    info!(endpoint = %pair_endpoint, "Android Wireless Debugging paired");
    Ok(reply)
}

/// Session parameters for Android 11+ "Pair device with QR code" Wireless Debugging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPairingSession {
    pub service_name: String,
    pub password: String,
    pub qr_text: String,
}

impl QrPairingSession {
    /// Generates a fresh, unpredictable Android Wireless Debugging QR pairing payload:
    /// `WIFI:T:ADB;S:<service_name>;P:<password>;;`
    pub fn generate() -> Self {
        const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let now_nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = u64::from(std::process::id());

        // SplitMix64 mixing to produce clean alphanumeric tokens without extra dependencies.
        let mut s1 = now_nanos ^ pid.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seq;
        let next_u64 = |state: &mut u64| -> u64 {
            *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = *state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };

        let svc_id = next_u64(&mut s1) & 0x00FF_FFFF;
        let service_name = format!("appdock-{svc_id:06x}");

        let mut pass_seed = next_u64(&mut s1);
        let mut password = String::with_capacity(8);
        for _ in 0..8 {
            let idx = (pass_seed % (ALPHABET.len() as u64)) as usize;
            password.push(ALPHABET[idx] as char);
            pass_seed /= ALPHABET.len() as u64;
            if pass_seed < 32 {
                pass_seed = next_u64(&mut s1);
            }
        }

        let qr_text = format!("WIFI:T:ADB;S:{service_name};P:{password};;");
        Self {
            service_name,
            password,
            qr_text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QrPairingStage {
    WaitingForScan,
    Pairing { endpoint: String },
    Connecting { ip: String },
    Connected { endpoint: String },
    PairedOnly { endpoint: String },
    Cancelled,
    Failed { message: String },
}

/// Waits for an Android 11+ device that scanned `session.qr_text` to advertise
/// `_adb-tls-pairing._tcp.local.` matching `session.service_name`, pairs with it,
/// and automatically attaches to its `_adb-tls-connect._tcp.local.` endpoint.
pub async fn wait_for_qr_pairing_and_connect<F>(
    adb: Arc<AdbClient>,
    session: QrPairingSession,
    timeout: Duration,
    cancel: CancellationToken,
    on_stage: F,
) -> QrPairingStage
where
    F: Fn(QrPairingStage) + Send + Sync + 'static,
{
    on_stage(QrPairingStage::WaitingForScan);

    let service_name = session.service_name.clone();
    let cancel_browse = cancel.clone();
    let found_pair = tokio::task::spawn_blocking(move || {
        wait_mdns_service_blocking(
            ADB_TLS_PAIRING_SERVICE,
            Some(&service_name),
            None,
            timeout,
            &cancel_browse,
        )
    })
    .await
    .ok()
    .flatten();

    if cancel.is_cancelled() {
        let st = QrPairingStage::Cancelled;
        on_stage(st.clone());
        return st;
    }

    let Some(pair_svc) = found_pair else {
        let st = QrPairingStage::Failed {
            message: "Timed out waiting for phone to scan QR code. Make sure both PC and phone are on the same Wi-Fi.".into(),
        };
        on_stage(st.clone());
        return st;
    };

    let pair_ep = pair_svc.endpoint();
    let paired_ip = pair_svc.ip;
    on_stage(QrPairingStage::Pairing {
        endpoint: pair_ep.clone(),
    });

    if let Err(e) = adb.pair_wireless(&pair_ep, &session.password).await {
        let st = QrPairingStage::Failed {
            message: format!("Pairing rejected by phone: {e}"),
        };
        on_stage(st.clone());
        return st;
    }

    if cancel.is_cancelled() {
        let st = QrPairingStage::Cancelled;
        on_stage(st.clone());
        return st;
    }

    on_stage(QrPairingStage::Connecting {
        ip: paired_ip.to_string(),
    });

    let cancel_conn = cancel.clone();
    let found_conn = tokio::task::spawn_blocking(move || {
        wait_mdns_service_blocking(
            ADB_TLS_CONNECT_SERVICE,
            None,
            Some(paired_ip),
            Duration::from_secs(15),
            &cancel_conn,
        )
    })
    .await
    .ok()
    .flatten();

    if cancel.is_cancelled() {
        let st = QrPairingStage::Cancelled;
        on_stage(st.clone());
        return st;
    }

    if let Some(conn_svc) = found_conn {
        let conn_ep = conn_svc.endpoint();
        match adb.connect_wifi(&conn_ep).await {
            Ok(_) => {
                info!(endpoint = %conn_ep, "Connected Android device after QR pairing");
                let st = QrPairingStage::Connected { endpoint: conn_ep };
                on_stage(st.clone());
                return st;
            }
            Err(e) => {
                debug!(endpoint = %conn_ep, error = %e, "Auto-connect after QR pair failed");
            }
        }
    }

    let st = QrPairingStage::PairedOnly { endpoint: pair_ep };
    on_stage(st.clone());
    st
}

fn wait_mdns_service_blocking(
    service_type: &str,
    match_name: Option<&str>,
    match_ip: Option<IpAddr>,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Option<WirelessAdbService> {
    let Ok(daemon) = ServiceDaemon::new() else {
        return None;
    };
    let Ok(rx) = daemon.browse(service_type) else {
        let _ = daemon.shutdown();
        return None;
    };

    let kind = if service_type == ADB_TLS_PAIRING_SERVICE {
        WirelessServiceKind::TlsPairing
    } else {
        WirelessServiceKind::TlsConnect
    };

    let deadline = Instant::now() + timeout;
    let mut matched = None;

    while Instant::now() < deadline && !cancel.is_cancelled() {
        let slice = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(120));
        if let Ok(ServiceEvent::ServiceResolved(info)) = rx.recv_timeout(slice) {
            let fullname = info.get_fullname().to_string();
            if let Some(expected) = match_name
                && !fullname.starts_with(expected)
                && !fullname.contains(expected)
            {
                continue;
            }
            let Some(ip) = pick_preferred_ip(info.get_addresses()) else {
                continue;
            };
            if let Some(expected_ip) = match_ip
                && ip != expected_ip
            {
                continue;
            }
            matched = Some(WirelessAdbService {
                instance_name: fullname,
                ip,
                port: info.get_port(),
                kind,
            });
            break;
        }
    }

    let _ = daemon.shutdown();
    matched
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn prefers_non_loopback_ipv4_address() {
        let mut set = HashSet::new();
        set.insert(IpAddr::V4(Ipv4Addr::LOCALHOST));
        set.insert(IpAddr::V6(Ipv6Addr::LOCALHOST));
        set.insert(IpAddr::V4(Ipv4Addr::new(192, 168, 2, 194)));
        assert_eq!(
            pick_preferred_ip(&set),
            Some(IpAddr::V4(Ipv4Addr::new(192, 168, 2, 194)))
        );
    }

    #[test]
    fn generates_valid_android_qr_pairing_payload() {
        let s1 = QrPairingSession::generate();
        let s2 = QrPairingSession::generate();
        assert!(s1.service_name.starts_with("appdock-"));
        assert_eq!(s1.password.len(), 8);
        assert_eq!(
            s1.qr_text,
            format!("WIFI:T:ADB;S:{};P:{};;", s1.service_name, s1.password)
        );
        assert_ne!(s1.qr_text, s2.qr_text);
    }
}
