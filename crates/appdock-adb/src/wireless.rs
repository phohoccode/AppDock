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
use std::time::{Duration, Instant};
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
}
