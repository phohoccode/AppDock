# AppDock — Tech Stack Decision & System Architecture

> **Hợp nhất Tài liệu số 3 (`TECH_STACK_DECISION.md`) & Tài liệu số 4 (`SYSTEM_ARCHITECTURE.md`)**.  
> **Cập nhật kiến trúc chính thức:** AppDock sử dụng **Rust Core + Tauri v2 (`appdock-desktop`) + React 19 + TypeScript + Tailwind CSS v4 (`ui/`)** làm giao diện desktop chính thức. Crate `appdock-gui` (`eframe` + `egui` + `glow`) là giao diện legacy đang chờ quyết định gỡ bỏ sau khi nghiệm thu.

---

## Phần A: Quyết định Tech Stack hiện tại

### 1. Stack chính thức (Desktop v2 + Shared Rust Core + CLI)

| Lớp | Công nghệ / Crate thực tế trong `Cargo.toml` & `ui/package.json` | Giấy phép | Vai trò |
|---|---|---|---|
| **Core & Backend** | Rust (Edition 2024, MSRV 1.89+) | `MIT OR Apache-2.0` | Toàn bộ logic ADB, Safety Engine, Classification, SQLite WAL, APK Install/Export, Recovery, Profiles — **0 logic nghiệp vụ trên frontend**. |
| **Desktop Host (Chính thức)** | `appdock-desktop` (`tauri v2`, `tauri-plugin-dialog`) | `MIT OR Apache-2.0` | Lớp host mỏng phơi bày 31 lệnh IPC có kiểu rõ ràng, 19 sự kiện push `appdock://...`, giao thức riêng `appdock-icon://` (chỉ đọc PNG cache 24-hex), least-privilege capability (không mở generic `fs`/`shell`/`http`). |
| **Desktop UI (Chính thức)** | `ui/` (`React 19`, `TypeScript 5.8`, `Tailwind CSS v4`, `Zustand`, `@tanstack/react-virtual`, `Motion`, `lucide-react`) | `MIT` | Apple HIG–Inspired Modern Desktop Design + Subtle Liquid Glass, Light/Dark/System, EN/VI, bảng ảo hóa, Focus Trap, Context Menu, phím tắt bàn phím. |
| **Desktop Legacy (Chờ gỡ)** | `appdock-gui` (`eframe` + `egui` + `glow`) | `MIT OR Apache-2.0` | Giữ lại tạm thời trong giai đoạn đối chiếu parity & nghiệm thu; ngừng phát triển tính năng mới. |
| **Async Runtime** | `tokio` (multi-thread), `tokio-util` (`CancellationToken`) | `MIT` | Quản lý concurrency có giới hạn (`Semaphore`), I/O bất đồng bộ cho ADB socket, hủy tác vụ dài tức thì. |
| **ADB Transport** | `appdock-adb` (Pure-Rust smart-socket trên `tokio::net::TcpStream` + `mdns-sd`) | `MIT OR Apache-2.0` | Kết nối trực tiếp `127.0.0.1:5037`, `host:track-devices-l` hotplug, `shell,v2` + fallback, streaming `sync:SEND`/`RECV`/`STA2`, mDNS LAN discovery, không kill ADB server sẵn có. |
| **APK & Icon Parsing** | `zip`, `image` (`png`, `webp`) | Permissive | Kiểm tra Zip-Slip, ZIP-bomb, `AndroidManifest.xml` nhị phân, trích xuất icon `.png`/`.webp` chuẩn hóa `64×64` PNG. |
| **Persistence & Journal** | `rusqlite` (`bundled` SQLite 3, WAL `synchronous=FULL`) | `MIT` / Public Domain | Transaction Journal chống sập nguồn/mất cáp, Package State Snapshots, LRU Icon Cache (`50 MiB / 1.000 icon`). |
| **Serialization & Crypto** | `serde`, `serde_json`, `sha2`, `ring`, `jiff`, `uuid` | `MIT OR Apache-2.0` | Chuẩn hóa DTO/snapshot/profile JSON, SHA-256, xác minh chữ ký Ed25519 cho catalog AppDock. |
| **Networking (Opt-in)** | `ureq` (`rustls` + `webpki-roots`, không OpenSSL) | `MIT OR Apache-2.0` | Chỉ dùng khi người dùng chủ động đồng ý tải external catalog (UAD-NG). |
| **CLI** | `appdock-cli` (`clap` derive) | `MIT OR Apache-2.0` | Companion CLI chia sẻ 100% `appdock-core`, `appdock-safety`, `appdock-classify`. |

> **Ràng buộc bảo mật IPC (Desktop v2):** Frontend JS được coi là **không đáng tin cậy (untrusted)**. `ValidatedExecutionPlan` được niêm phong hoàn toàn trong bộ nhớ Rust (`DesktopActor::pending_plans`), chỉ cấp `plan_id` dùng một lần (single-use anti-replay). Mọi `package_id` từ frontend đều đi qua `PackageId::parse` trong Rust.

---

## Phần B: Cấu trúc Repository & Rust Workspace

```text
AppDock/
├── Cargo.toml                      # 9-crate Workspace manifest + shared lints/dependencies
├── Cargo.lock
├── deny.toml                       # cargo-deny license & advisory policy
├── catalog/                        # AppDock clean-room baseline catalog (Apache-2.0, 52 rules)
│   ├── LICENSE
│   └── rules/baseline_v1.json
├── crates/
│   ├── appdock-adb/                # Pure-Rust ADB smart-socket, track-devices-l, shell_v2, sync, mDNS
│   ├── appdock-android/            # Device fingerprint, multi-user, 5-state scanner, dumpsys parser
│   ├── appdock-store/              # SQLite WAL store, migrations, journal, snapshots, LRU icon cache
│   ├── appdock-safety/             # Hard blocklist, Dynamic Probes (fail-closed), sealed ValidatedExecutionPlan
│   ├── appdock-classify/           # 6-tier Classification Engine, Clean-Room Catalog, isolated UAD-NG updater
│   ├── appdock-core/               # DryRunPlanner, BatchExecutor, Snapshot, Recovery, APK Install/Export, Profiles
│   ├── appdock-desktop/            # [Chính thức] Tauri v2 thin Rust host (31 IPC commands, 19 events, appdock-icon://)
│   ├── appdock-cli/                # [Chính thức] Companion CLI dùng chung 100% appdock-core
│   └── appdock-gui/                # [Legacy — chờ gỡ sau nghiệm thu] eframe/egui/glow GUI
├── ui/                             # [Chính thức] React 19 + TS + Tailwind CSS v4 + Zustand + Vitest
├── docs/                           # Tài liệu hướng dẫn, kiến trúc, kiểm thử & bảo mật
└── .github/workflows/ci.yml        # CI đa nền tảng (Windows / Linux / macOS)
```

---

## Phần C: Kiến trúc hệ thống & Luồng dữ liệu

### 1. Sơ đồ phân tầng kiến trúc

```mermaid
flowchart TD
    UI["ui/ (React 19 + TS + Tailwind v4)<br/>Untrusted presentation layer"]
    DESK["appdock-desktop (Tauri v2 Rust host)<br/>31 IPC commands · 19 push events · appdock-icon://"]
    CLI["appdock-cli (clap)<br/>Automation / Headless"]
    LEGACY["appdock-gui (Legacy eframe/egui)<br/>Pending retirement"]

    CORE["appdock-core<br/>DryRunPlanner · BatchExecutor · Snapshot · Recovery · APK · Profiles"]

    SAFE["appdock-safety<br/>Hard Blocklist · Dynamic Probes (fail-closed) · Sealed Plan"]
    CLASS["appdock-classify<br/>6-Tier Engine · Clean-Room Apache-2.0 · Isolated UAD-NG (GPL-3.0)"]
    ANDR["appdock-android<br/>Fingerprint · Multi-User · 5-State Scanner · dumpsys"]
    STORE["appdock-store (SQLite WAL FULL)<br/>Journal · Snapshots · LRU Icon Cache"]

    ADB["appdock-adb (Pure-Rust Smart-Socket)<br/>127.0.0.1:5037 · track-devices-l · shell,v2 · sync · mDNS"]

    DAEMON["Host ADB Server (127.0.0.1:5037)<br/>(Never killed by AppDock)"]
    DEV["Android Devices (USB / Wi-Fi TLS / TCP-IP)<br/>Multi-User & Work Profiles"]

    UI <-->|"Typed IPC + appdock://"| DESK
    DESK --> CORE
    DESK --> CLASS
    CLI --> CORE
    CLI --> CLASS
    LEGACY --> CORE
    LEGACY --> CLASS

    CORE --> SAFE
    CORE --> STORE
    CORE --> ANDR
    CLASS --> SAFE
    SAFE --> ANDR
    ANDR --> ADB
    ADB <--> DAEMON
    DAEMON <--> DEV
```

### 2. Ranh giới trách nhiệm & Dependency Graph giữa các Crates

Quy tắc phụ thuộc **một chiều, không vòng tròn (acyclic)**:
1. `appdock-adb`: Không phụ thuộc crate nội bộ nào. Cung cấp trait `AdbTransport` để cho phép tiêm mock trong unit/integration test mà không cần ADB server thật.
2. `appdock-android`: Phụ thuộc `appdock-adb`. Biết mọi chi tiết của Android `pm`, `cmd package`, `dumpsys`, `ime`, `webviewupdate`, `device_policy`, APK/icon parsing.
3. `appdock-safety`: Phụ thuộc `appdock-android` (chỉ dùng kiểu dữ liệu & trait probe). **Không bao giờ** được phép bỏ qua khi thực thi thao tác biến đổi trạng thái (compile-time enforcement bằng kiểu `ValidatedExecutionPlan` chỉ tạo được từ `SafetyEngine::validate()`!).
4. `appdock-classify`: Độc lập hoàn toàn với `appdock-adb` (pure data/rules engine). Nhận `DeviceFingerprint` + `PackageRecord` và trả về `ClassificationResult`.
5. `appdock-store`: Quản lý SQLite WAL + atomic file I/O. Không phụ thuộc ADB hay GUI.
6. `appdock-core`: Ghép nối 5 crate trên, quản lý vòng đời thiết bị, bounded concurrency (`Semaphore`), `CancellationToken`, pre/post verification, và ghi journal.
7. `appdock-gui` / `appdock-cli`: Chỉ phụ thuộc `appdock-core`.

---

## Phần D: Data Model & API Contracts cốt lõi

### 1. Core Domain Models (Rust Types)

```rust
/// Ràng buộc bất biến cho mọi thao tác — không bao giờ nhận package name trần không gắn thiết bị + user.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OperationTarget {
    pub physical_serial: String,    // ro.serialno / ro.boot.serialno (khóa bền vững)
    pub transport_serial: String,   // USB serial hoặc ip:port / _adb-tls-connect
    pub user_id: u32,               // KHÔNG hardcode 0; lấy từ `pm list users`
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceFingerprint {
    pub physical_serial: String,
    pub manufacturer: String,       // ro.product.manufacturer (e.g. Samsung, Xiaomi)
    pub brand: String,              // ro.product.brand
    pub model: String,              // ro.product.model
    pub market_name: Option<String>,
    pub sdk_int: u32,               // ro.build.version.sdk
    pub android_release: String,    // ro.build.version.release
    pub build_fingerprint: String,  // ro.build.fingerprint
    pub rom_family: RomFamily,      // OneUi, HyperOs, Miui, ColorOs, OxygenOs, Pixel, Lineage, GenericAosp
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageOrigin {
    User,           // Cài đặt ở /data/app
    System,         // Chỉ nằm trên phân vùng hệ thống (/system, /product, /vendor, /system_ext)
    UpdatedSystem,  // App hệ thống đã có bản cập nhật ở /data/app (FLAG_UPDATED_SYSTEM_APP)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageInstallState {
    Enabled,
    DisabledByUser,      // pm disable-user
    DisabledBySystem,    // disabled sẵn trong ROM hoặc bởi component/MDM
    UninstalledForUser,  // Không cài cho user hiện tại nhưng còn trên phân vùng hệ thống (-u)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageRecord {
    pub package_id: PackageId,          // Validated newtype, chống shell injection
    pub origin: PackageOrigin,
    pub state: PackageInstallState,
    pub apk_paths: Vec<String>,         // base.apk + split APKs
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    pub apk_size_bytes: Option<u64>,
    pub installer_package: Option<String>,
    pub label: Option<String>,          // Lazy-loaded & cached
    pub icon_cache_key: Option<String>, // SHA-256(pkg + version_code + last_update_time)
    pub last_update_time: Option<String>,
    pub granted_permissions: Option<Vec<String>>, // Lazy-loaded khi mở Inspector
}
```

### 2. Compile-Time Safe Execution Contract

Để đảm bảo Safety Engine **bắt buộc chạy** trước mọi thao tác thay đổi trạng thái package (yêu cầu cốt lõi của dự án):

```rust
pub enum PackageAction {
    Disable,
    Enable,
    UninstallForUser { keep_data: bool },
    RestoreExisting,
    UninstallSystemUpdate, // Hạ về bản gốc phân vùng hệ thống cho UpdatedSystem
    ForceStop,
    ClearData,
    Launch,
}

/// Chỉ `SafetyEngine::validate_plan(...)` mới có quyền khởi tạo (private constructor).
/// `BatchExecutor::execute` CHỈ nhận `ValidatedExecutionPlan`, không nhận danh sách lệnh thô!
pub struct ValidatedExecutionPlan {
    plan_id: Uuid,
    target: OperationTarget,
    steps: Vec<ValidatedStep>,
    blocked_items: Vec<BlockedItem>,
    warnings: Vec<SafetyWarning>,
    requires_expert_ack: bool,
    created_at: DateTime<Utc>,
}

#[async_trait]
pub trait AdbTransport: Send + Sync {
    async fn list_devices(&self) -> Result<Vec<AdbDeviceEntry>, AdbError>;
    async fn shell_v2(&self, serial: &str, cmd: &str, timeout: Duration, cancel: CancellationToken) -> Result<ShellOutput, AdbError>;
    async fn sync_stat(&self, serial: &str, remote_path: &str) -> Result<Option<RemoteStat>, AdbError>;
    async fn sync_send_file(&self, serial: &str, local: &Path, remote: &str, mode: u32, progress: ProgressTx, cancel: CancellationToken) -> Result<(), AdbError>;
    async fn sync_recv_file(&self, serial: &str, remote: &str, local: &Path, progress: ProgressTx, cancel: CancellationToken) -> Result<(), AdbError>;
}
```

### 3. UI ↔ Core Message Contract

- **UI → Core (`CoreCommand`)**: `SelectDevice`, `SelectUser`, `RefreshPackages { force_full }`, `RequestMetadataBatch(Vec<PackageId>)`, `RequestPackageDetails(PackageId)`, `BuildDryRunPlan { target, items, policy }`, `ExecutePlan { plan_id, expert_ack }`, `CancelOperation(Uuid)`, `CreateSnapshot { target, label }`, `RestoreFromSnapshot { snapshot_id, filter }`, `InstallApks { target, paths }`, `ExtractApks { target, pkgs, dest_dir }`, `PairWireless { endpoint, code }`, `EnableTcpip { usb_serial, port }`, `UpdateCatalog`.
- **Core → UI (`CoreEvent`)**: `DevicesChanged(Vec<DeviceSummary>)`, `UsersLoaded(Vec<AndroidUser>)`, `PackagesSnapshot(Vec<PackageViewItem>)`, `PackageDeltaUpdated(PackageViewItem)` *(không reload cả danh sách)*, `MetadataReady(PackageMetadataPatch)`, `IconReady { cache_key, rgba_bytes, width, height }`, `DryRunReady(DryRunReport)`, `OperationProgress { op_id, done, total, current_pkg, status }`, `OperationFinished(OperationSummary)`, `SafetyAlert(SafetyWarning)`, `ErrorRaised(UserFriendlyError)`.
