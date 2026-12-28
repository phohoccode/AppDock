# AppDock — Tech Stack Decision & System Architecture

> **Hợp nhất Tài liệu số 3 (`TECH_STACK_DECISION.md`) & Tài liệu số 4 (`SYSTEM_ARCHITECTURE.md`)**.

---

## Phần A: Quyết định Tech Stack

### 1. So sánh khung giao diện Desktop (GUI Framework)

| Tiêu chí | `egui` + `eframe` (**Đề xuất**) | `iced` (UAD-ng) | `Tauri v2` | `Slint` | `GPUI` (Zed) |
|---|---|---|---|---|---|
| **Thuần Rust native** | Có (100% Rust) | Có (100% Rust) | Không (HTML/JS/TS + OS WebView2) | `.slint` DSL + Rust | Có (100% Rust) |
| **Giấy phép** | `MIT OR Apache-2.0` | `MIT` | `MIT OR Apache-2.0` | `GPL-3.0` / Commercial *(xung đột permissive)* | `Apache-2.0` |
| **Virtualized List/Table** | Có sẵn `ScrollArea::show_rows` & `egui_extras::TableBuilder` (đã kiểm chứng trên `rust-adbtools`) | Không có virtual multi-column table chuẩn sẵn; tự xây dựng phức tạp | Rất mạnh (TanStack Table) | Có `ListView` | Có qua `gpui-kit` (hệ sinh thái còn mới) |
| **Độ chín trên Windows** | Rất cao (đã chạy thực tế trên `iDock` với `wgpu` + fallback `glow`) | Tốt (`wgpu`), nhưng API hay breaking change giữa các bản | Tốt (phụ thuộc WebView2 runtime) | Cao | Đang hoàn thiện ngoài Zed |
| **Hiệu năng & Bộ nhớ** | Nhẹ, reactive repaint (`request_repaint`), 1 binary độc lập | Nhẹ, kiến trúc Elm | Tốn RAM WebView2 (~80–150 MB), 2 toolchain (Rust + Node) | Rất nhẹ | Rất nhanh |
| **Độ phù hợp với AppDock** | **Cao nhất**: đáp ứng trọn vẹn yêu cầu thuần Rust, không Electron, không GPL, phát triển nhanh UI dữ liệu lớn (bảng package, inspector, diff preview, recovery center). | Trung bình (nhiều boilerplate cho modal/table phức tạp). | Không tối ưu do kéo theo WebView + JS toolchain. | Loại do GPL-3.0/Commercial. | Chưa đủ ổn định cho production Windows-first. |

> **Ràng buộc kiến trúc GUI**: Để tránh khóa chặt vào `egui`, toàn bộ logic nghiệp vụ nằm trong `appdock-core`. Crate `appdock-gui` chỉ là lớp trình diễn nhận `AppEvent` / `UiSnapshot` từ runtime nền và gửi `UserCommand` qua channel bất đồng bộ (`tokio::sync::mpsc`).

### 2. Tech Stack đề xuất đầy đủ

| Lớp | Công nghệ / Crate | Giấy phép | Lý do chọn |
|---|---|---|---|
| **Ngôn ngữ** | Rust (Edition 2024, MSRV 1.88+) | — | An toàn bộ nhớ, hiệu năng native, build single binary cross-platform. |
| **Async Runtime** | `tokio` (multi-thread), `tokio-util` (`CancellationToken`) | `MIT` | Quản lý concurrency có giới hạn (`Semaphore`), I/O bất đồng bộ cho ADB socket, hủy tác vụ dài tức thì. |
| **ADB Transport** | `appdock-adb` (Pure-Rust smart-socket trên `tokio::net::TcpStream` + `mdns-sd`) | `MIT OR Apache-2.0` | Không spawn hàng trăm process `adb.exe`, hỗ trợ `host:track-devices-l`, `shell,v2`, `sync:SEND`/`RECV`, không kill ADB server sẵn có. |
| **GUI** | `eframe` + `egui` + `egui_extras` (backend `wgpu` + fallback `glow`), `rfd` (native file dialog), `lucide-icons` | `MIT OR Apache-2.0` | Đã kiểm chứng thực tế trên Windows qua `iDock` và `rust-adbtools`; không console flash, hỗ trợ ảo hóa danh sách. |
| **APK & Icon Parsing** | `apk-info` (`Apache-2.0`), `zip` (`MIT`), `image` (`MIT OR Apache-2.0`, chỉ bật `png`, `webp`) | Permissive | Phân tích manifest/label/icon từ APK hoàn toàn bằng Rust, không cần Java/`aapt2`. |
| **Persistence & Journal** | `rusqlite` (feature `bundled` SQLite 3, WAL mode) | `MIT` / Public Domain | Giao dịch ACID cho Transaction Journal, lưu snapshot và cache metadata/phiên bản cực nhanh với `COLLATE BINARY`. |
| **Serialization & Crypto** | `serde`, `serde_json`, `sha2`, `chrono`, `uuid` | `MIT OR Apache-2.0` | Chuẩn hóa snapshot/profile JSON, kiểm tra SHA-256 cho catalog update và DEX helper. |
| **Networking (Opt-in)** | `reqwest` (`rustls-tls`, không OpenSSL) hoặc `ureq` | `MIT OR Apache-2.0` | Chỉ dùng khi người dùng chủ động cập nhật catalog hoặc tải feed cộng đồng. |
| **Logging & Errors** | `tracing`, `tracing-subscriber`, `thiserror` | `MIT OR Apache-2.0` | Structured tracing có filter theo device serial & operation ID. |
| **CLI (Phase 5)** | `clap` (derive) | `MIT OR Apache-2.0` | Companion CLI cho kỹ thuật viên dùng chung 100% `appdock-core`. |

---

## Phần B: Cấu trúc Repository & Rust Workspace

```text
AppDock/
├── Cargo.toml                      # Workspace manifest + shared lints/dependencies
├── Cargo.lock
├── deny.toml                       # cargo-deny license & security policy
├── LICENSE-MIT
├── LICENSE-APACHE
├── THIRD-PARTY-NOTICES.md
├── README.md
├── docs/                           # Bộ tài liệu kiến trúc & lập kế hoạch
├── catalog/                        # AppDock clean-room baseline catalog (Apache-2.0)
│   ├── schema/v1.schema.json
│   ├── safety/hard_blocklist.json
│   └── rules/                      # Luật phân loại theo OEM / AOSP / Google / SDK
├── crates/
│   ├── appdock-adb/                # Pure-Rust ADB smart-socket, shell_v2, sync, wireless mDNS
│   ├── appdock-android/            # Package scanner, dumpsys parser, pm/cmd builder, APK/icon extractor
│   ├── appdock-safety/             # Hard blocklist, dynamic probes, Safety Invariants, Plan validator
│   ├── appdock-classify/           # 6-tier Classification Engine, OEM/SDK/ROM overlay, external feed adapter
│   ├── appdock-store/              # SQLite WAL store: Transaction Journal, Snapshots, Profiles, Metadata Cache
│   ├── appdock-core/               # Orchestrator: DeviceSession, BatchExecutor, DryRunPlanner, RecoveryEngine
│   ├── appdock-gui/                # Binary desktop GUI (eframe/egui), ViewModels, Virtualized Table
│   └── appdock-cli/                # Binary CLI (Phase 5, thin wrapper over appdock-core)
├── agent/                          # (Phase 4 - Tùy chọn) Nguồn Java/Kotlin siêu gọn cho read-only appdock-agent.dex
├── packaging/                      # Windows MSI/portable, Linux AppImage/.desktop, macOS bundle
└── .github/workflows/              # CI (fmt, clippy, cargo-deny, unit + mock ADB tests, cross-OS build)
```

---

## Phần C: Kiến trúc hệ thống & Luồng dữ liệu

### 1. Sơ đồ phân tầng kiến trúc

```mermaid
flowchart TD
    UI["appdock-gui (eframe/egui)<br/>Zero business logic, Virtualized List"]
    CLI["appdock-cli (clap)<br/>Automation / Headless"]

    CORE["appdock-core (Tokio Actor / Orchestrator)<br/>DeviceRegistry · DryRunPlanner · BatchExecutor · RecoveryEngine"]

    SAFE["appdock-safety<br/>Hard Blocklist · Dynamic Probes<br/>Safety Invariants"]
    CLASS["appdock-classify<br/>6-Tier Taxonomy · OEM/SDK/ROM Rules<br/>External Feed Adapter"]
    ANDR["appdock-android<br/>Package Scanner · dumpsys Parser<br/>pm/cmd Builder · APK/Icon Extractor"]
    STORE["appdock-store (SQLite WAL)<br/>Transaction Journal · Snapshots<br/>Profiles · Metadata/Icon Cache"]

    ADB["appdock-adb (Pure-Rust TCP Smart-Socket)<br/>127.0.0.1:5037 · track-devices-l · shell,v2 · sync:SEND/RECV · mDNS"]

    DAEMON["Host ADB Server (127.0.0.1:5037)<br/>(Never killed by AppDock)"]
    DEV["Android Devices (USB / Wi-Fi TLS / TCP-IP)<br/>Multi-User & Work Profiles"]

    UI <-->|"mpsc Commands / Events<br/>(Non-blocking)"| CORE
    CLI <--> CORE

    CORE --> SAFE
    CORE --> CLASS
    CORE --> ANDR
    CORE --> STORE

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
