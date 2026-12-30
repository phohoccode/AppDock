//! Pure-Rust ADB smart-socket client (`127.0.0.1:5037`) for AppDock.
//!
//! Selected framing and discovery patterns were adapted from iDock
//! (`MIT OR Apache-2.0`, Copyright (c) 2026 iDock Contributors) and extended
//! for package-management workloads with `host:track-devices-l`, `host:features`,
//! `shell,v2` framing with exit codes, streaming `sync:SEND`/`RECV`/`STA2`,
//! bounded payloads, timeouts, and cooperative cancellation.
//!
//! Server lifecycle policy:
//! - AppDock connects to an already-running host ADB server when reachable.
//! - AppDock NEVER runs `adb kill-server` or restarts a server owned by another tool.
//! - AppDock only invokes `adb start-server` if no server is listening and an ADB
//!   binary is installed locally.

pub mod client;
pub mod error;
pub mod limits;
pub mod protocol;
pub mod server;
pub mod sync;
pub mod wireless;

pub use client::{AdbClient, AdbTransport};
pub use error::{AdbError, AdbResult};
pub use limits::AdbLimits;
pub use protocol::{
    AdbConnectionKind, AdbDeviceEntry, AdbDeviceState, DeviceFeatures, ShellBytesOutput,
    ShellOutput, parse_devices_l, parse_features,
};
pub use server::{
    AdbServerInfo, AdbServerOwnership, DEFAULT_ADB_HOST, DEFAULT_ADB_PORT,
    MIN_SUPPORTED_ADB_PROTOCOL_VERSION, discover_adb_binary, resolve_adb_addr,
};
pub use sync::{RemoteStat, TransferProgress};
pub use wireless::{
    ADB_TLS_CONNECT_SERVICE, ADB_TLS_PAIRING_SERVICE, DEFAULT_ADB_TCPIP_PORT, QrPairingSession,
    QrPairingStage, WirelessAdbService, WirelessServiceKind, discover_wireless_services,
    wait_for_qr_pairing_and_connect,
};
