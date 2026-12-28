# AppDock — Master Implementation Plan & Risk Register

> **Tài liệu số 12** trong bộ tài liệu lập kế hoạch AppDock.  
> Phạm vi: Lộ trình triển khai theo từng Phase, tiêu chí nghiệm thu (Acceptance Criteria) cho từng Phase, danh sách rủi ro kỹ thuật và giới hạn thực tế của Android.

---

## 1. Tổng quan Lộ trình Triển khai (Phased Roadmap)

```mermaid
flowchart LR
    P0["Phase 0<br/>Repo, Workspace &<br/>License/CI Gate"] --> P1["Phase 1<br/>Pure-Rust ADB &<br/>Device/User Scanner"]
    P1 --> P2["Phase 2<br/>Safety Engine, Journal<br/>& Package Mutations"]
    P2 --> P3["Phase 3<br/>Classification Engine,<br/>Dry-Run & Desktop GUI MVP"]
    P3 --> P4["Phase 4<br/>APK Install/Pull, Recovery<br/>Center & Profiles"]
    P4 --> P5["Phase 5<br/>Optional Read-Only Agent,<br/>Catalog Updater & CLI"]
    P5 --> P6["Phase 6<br/>Real-Device Matrix,<br/>Perf Audit & v1.0 Release"]
```

> **Nguyên tắc thứ tự triển khai**: `Safety Engine` và `Transaction Journal` được xây dựng ở **Phase 2 — TRƯỚC KHI** gắn bất kỳ nút bấm thay đổi package nào lên GUI (Phase 3), bảo đảm bất biến *"Safety Engine phải hoạt động ngay khi tính năng thay đổi package được triển khai"*.

---

## 2. Chi tiết từng Phase & Tiêu chí Nghiệm thu (Acceptance Criteria)

### Phase 0: Repository Bootstrap, Workspace & Compliance Gates
**Mục tiêu**: Thiết lập repository GitHub mới độc lập, Cargo workspace chuẩn, lints chặt chẽ và rào chắn tuân thủ giấy phép tự động.
- **Công việc chính**:
  - Khởi tạo git repo mới cho `AppDock`, thêm `LICENSE-MIT`, `LICENSE-APACHE`, `THIRD-PARTY-NOTICES.md`, `deny.toml`, `.gitignore`, `rust-toolchain.toml`.
  - Tạo Cargo workspace với skeleton 7 crate: `appdock-adb`, `appdock-android`, `appdock-safety`, `appdock-classify`, `appdock-store`, `appdock-core`, `appdock-gui` (thêm `appdock-cli` ở Phase 5).
  - Cấu hình `clippy` lints (cấm `unwrap_used` ở non-test code, `undocumented_unsafe_blocks = "forbid"`), thiết lập GitHub Actions CI (Windows/Linux/macOS + `cargo-deny`).
- **Acceptance Criteria (AC-0)**:
  - `cargo check --workspace` và `cargo test --workspace` xanh trên Windows.
  - `cargo deny check licenses` xanh và từ chối thành công khi thử thêm một dependency GPL/LGPL giả lập.
  - Xác nhận 0 dependency trỏ tới `D:\Project\iDock` và `git status` của `iDock` hoàn toàn nguyên vẹn.

### Phase 1: Pure-Rust ADB Transport & Read-Only Device/Package Scanner
**Mục tiêu**: Giao tiếp đa thiết bị USB/Wireless ADB thuần Rust, quét multi-user và toàn bộ package ở chế độ chỉ đọc (read-only).
- **Công việc chính**:
  - Tái sử dụng chọn lọc & mở rộng `AdbClient` từ `iDock` (ghi nhận attribution MIT/Apache-2.0) vào `appdock-adb`: `host:track-devices-l`, `shell,v2` (fallback `shell:` có sentinel exit code), `sync:STAT`/`STA2`, streaming `sync:SEND`/`RECV`, mDNS Wireless Debugging (`pair`, `connect`, user-initiated `tcpip`).
  - Triển khai `appdock-android`: `DeviceFingerprint` (1 round-trip `getprop` + nhận diện ROM family), `pm list users` + `am get-current-user` + phát hiện `protected` user, 1-round-trip package scan phân loại đủ 5 trạng thái (`User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`), `dumpsys package` detail parser, batch `stat` kích thước APK.
  - Triển khai `appdock-store`: SQLite WAL schema cho `package_cache`, `operations`, `operation_items`, `snapshots`, cùng `atomic_write_file`.
- **Acceptance Criteria (AC-1)**:
  - Bộ unit test + mock ADB TCP server test phủ toàn bộ `track-devices-l`, `shell,v2`, `sync:SEND/RECV`, `PackageId` validation, 5-state classification và `parse_users`.
  - Chạy kiểm thử read-only trên ít nhất 1 máy Android thật: phát hiện đúng multi-user, không làm đứt `adb logcat`/`scrcpy` đang chạy, phân biệt chính xác `System` vs `UpdatedSystem` vs `UninstalledForUser`.

### Phase 2: Safety Engine, Durable Journal & Safe Package Executor
**Mục tiêu**: Xây dựng lá chắn an toàn không thể vòng qua và bộ thực thi có xác minh trước/sau + phục hồi khi mất kết nối.
- **Công việc chính**:
  - Triển khai `appdock-safety`:
    - Hard Blocklist nhúng sẵn + OEM boot-critical guardrails.
    - Dynamic Protection Probes (Active Launcher + count check, Active IME + count check, Active WebView provider, Device/Profile Owner, Default Dialer/SMS) với cơ chế **fail-closed**.
    - Kiểu `ValidatedExecutionPlan` (private constructor) bắt buộc dùng cho mọi thao tác mutation.
  - Triển khai `appdock-core::executor`:
    - `DryRunPlanner`: tạo diff plan, lệnh ADB tường minh, kiểm tra phụ thuộc, cảnh báo irreversibility.
    - `BatchExecutor`: kiểm tra `physical_serial` binding, ghi SQLite WAL journal trước/sau từng bước, ưu tiên Disable trước Uninstall ở Safe Mode, xác minh hậu trạng thái + delta update 1 package, phát hiện OEM cross-user drift, dừng sạch và đánh dấu `Interrupted` khi đứt kết nối.
    - `SnapshotEngine`: chụp & so sánh Package State Snapshot theo `(physical_serial, user_id)`.
- **Acceptance Criteria (AC-2)**:
  - 100% Safety Invariants (S1–S10) có automated unit/integration test pass.
  - Mock ADB test chứng minh: rút cáp giữa batch → journal ghi đúng `Committed`/`Interrupted`/`Pending`; tráo `ro.serialno` giữa batch → abort lập tức; chọn xóa toàn bộ launcher/IME trong 1 batch → bị chặn hoàn toàn.
  - Không tồn tại hàm public nào trong `appdock-core` cho phép thực thi `pm disable/uninstall/clear` mà không nhận `ValidatedExecutionPlan`.

### Phase 3: Classification Engine & Desktop GUI MVP (`eframe`/`egui`)
**Mục tiêu**: Hoàn thiện giao diện desktop hiện đại, mượt mà, kết hợp hệ phân loại 6 cấp độ và quy trình Dry-Run trực quan.
- **Công việc chính**:
  - Triển khai `appdock-classify`: hệ phân loại 6 cấp độ (`Recommended`, `Optional`, `Advanced`, `Expert`, `Unsafe`, `Unknown`), bộ luật clean-room ban đầu theo OEM/SDK/ROM (`catalog/`, Apache-2.0), đồ thị `dependencies`/`needed_by`, và External Feed Adapter (cho phép người dùng chủ động import file/URL `uad_lists.json` tại runtime kèm hiển thị rõ nguồn & GPL-3.0 notice).
  - Triển khai `appdock-gui` (`eframe`/`egui` + `wgpu`/`glow`):
    - Tokio actor bridge không chặn UI thread, reactive repaint.
    - Thanh chọn đa thiết bị + User/Profile + chuyển đổi `Safe Mode` / `Expert Mode`.
    - Bảng ứng dụng ảo hóa (`show_rows`) hỗ trợ lọc tức thì, chọn hàng loạt, lazy-load tên/icon (Tầng 1 `apk-info` có bounded concurrency + viewport cancellation + disk/SQLite cache + GPU texture LRU).
    - Package Inspector (metadata, quyền đã cấp, giải thích phân loại, hành động nhanh Launch/Force-Stop/App Info).
    - Modal **Dry-Run Preview** và thanh tiến độ batch có nút **Cancel**.
    - Font tiếng Việt đầy đủ, Dark/Light theme, không nháy cửa sổ console trên Windows.
- **Acceptance Criteria (AC-3)**:
  - Có thể hoàn thành trọn vẹn luồng người dùng phổ thông trên máy thật: Cắm máy → Chọn User → Lọc `Recommended` → Xem Dry-Run Preview → Tự động Snapshot → Disable hàng loạt → Xác minh delta update không quét lại toàn bộ danh sách.
  - Cuộn danh sách giả lập 1.500 package mượt, hủy tải icon tức thì khi đổi filter/thiết bị.

### Phase 4: APK Install/Split-APK, APK Extraction, Recovery Center & Debloat Profiles
**Mục tiêu**: Hoàn thiện đầy đủ tính năng quản lý APK và trung tâm khôi phục/cấu hình cho kỹ thuật viên.
- **Công việc chính**:
  - Cài đặt APK đơn & Split APK (`.apk`, nhiều `.apk`, `.apks`/`.xapk`/`.apkm`) qua `pm install-create/write/commit` với `install-abandon` và dọn `/data/local/tmp` tự động khi lỗi/hủy.
  - Trích xuất (Pull) APK đơn và đóng gói Split APK thành thư mục hoặc `.apks` qua `sync:RECV`.
  - **Recovery Center UI**: Operation History chi tiết, Undo Operation 1-click, Snapshot Diff & Selective/Full Restore, Uninstalled System Apps Browser, xuất Emergency Recovery Script (`.bat`/`.sh`), luồng Resume/Rollback tác vụ `Interrupted`.
  - **Debloat Profiles**: Tạo, lưu, xuất/nhập `.appdock-profile.json`, cảnh báo lệch OEM/SDK, luôn chạy qua Safety Engine & Dry-Run Preview.
- **Acceptance Criteria (AC-4)**:
  - Vượt qua kịch bản RD-05, RD-06, RD-07, RD-09 trên thiết bị thật.
  - Mọi file xuất/nhập dùng `atomic_write_file`; zip-slip test cho `.apks`/`.xapk` pass 100%.

### Phase 5: Optional Read-Only On-Device Agent, Safe Catalog Updater & CLI Companion
**Mục tiêu**: Nâng tầm chất lượng icon/tên ứng dụng, tự động hóa cập nhật database an toàn và bổ sung công cụ dòng lệnh.
- **Công việc chính**:
  - Xây dựng tùy chọn Tầng 2 (`agent/` — read-only `appdock-agent.dex` viết sạch dưới MIT/Apache-2.0, kiểm tra SHA-256 trước khi chạy qua `app_process`): trả về 100% localized label, kích thước APK và icon PNG 64×64 cho mọi **Adaptive/VectorDrawable icons**. Giữ Tầng 1 Pure-Shell làm fallback vĩnh viễn và cho phép người dùng chọn "Strict Pure-Shell Mode".
  - Triển khai **Safe Catalog Updater**: tải qua HTTPS (`rustls-tls`), kiểm tra chữ ký Ed25519 + SHA-256 (cho `appdock-catalog`) hoặc schema validation (cho external feed), atomic swap + rollback bản cache cũ.
  - Triển khai `appdock-cli` (`clap`): `devices`, `scan`, `snapshot`, `plan --dry-run`, `apply`, `restore`, `install`, `pull` dùng chung 100% `appdock-core` & Safety Engine.
- **Acceptance Criteria (AC-5)**:
  - Icon Adaptive/Vector hiển thị sắc nét trên Android 10–16 khi bật Agent; tự động fallback sạch về Pure-Shell nếu tắt Agent hoặc `app_process` bị hạn chế.
  - Catalog update bị sửa đổi 1 byte (sai hash/chữ ký) hoặc JSON hỏng bị từ chối sạch và giữ nguyên cache cũ.
  - `appdock-cli` thực thi trọn vẹn kịch bản `snapshot -> plan --dry-run -> apply -> restore` với exit code rõ ràng.

### Phase 6: Real-Device Matrix QA, Performance Profiling & Cross-Platform Release (v1.0)
**Mục tiêu**: Kiểm chứng toàn diện đa OEM, đo đạc hiệu năng thực tế và đóng gói phát hành độc lập.
- **Công việc chính**:
  - Chạy trọn bộ ma trận thiết bị thật (`TEST_MATRIX.md`: Pixel/AOSP, Samsung One UI, Xiaomi MIUI/HyperOS, OPlus ColorOS/OxygenOS, Work Profile MDM).
  - Profiling & tối ưu hóa thực tế trên Windows/Linux/macOS (ghi nhận số liệu benchmark có bằng chứng vào tài liệu release).
  - Đóng gói release độc lập: Windows portable `.zip` + `.msi`/Winget manifest, Linux `.AppImage` + `.desktop`, macOS `.app` bundle, kèm `THIRD-PARTY-NOTICES.txt` và checksum SHA-256.
- **Acceptance Criteria (AC-6)**:
  - Đạt 100% checklist RD-01 đến RD-10 không có lỗi nghiêm trọng (P0/P1).
  - Quy trình phát hành GitHub Releases tự động, reproducible và hoàn toàn độc lập với `iDock`.

---

## 3. Danh mục Rủi ro Kỹ thuật & Giới hạn Thực tế của Android

| # | Rủi ro / Giới hạn thực tế | Mức độ | Biện pháp giảm thiểu trong thiết kế AppDock |
|---|---|---|---|
| **R1** | **Rủi ro Bootloop do gỡ nhầm gói hệ thống OEM** (ví dụ `com.miui.securitycenter` trên Xiaomi, hay WebView/Launcher/IME duy nhất) | Rất cao | 2 lớp bảo vệ (Hard Blocklist + Dynamic Live Probes fail-closed), ưu tiên Disable trước Uninstall, cảnh báo đồ thị phụ thuộc, khóa `Expert`/`Unsafe` trong `Safe Mode`, xuất sẵn Recovery Script. |
| **R2** | **Rủi ro tuân thủ giấy phép GPL-3.0 của `uad_lists.json`** | Cao | **Không nhúng** `uad_lists.json` vào repo/binary MIT/Apache-2.0. Tự xây dựng `appdock-catalog` (Apache-2.0) và chỉ hỗ trợ nạp `uad_lists.json` dạng external feed do người dùng chủ động kích hoạt tại runtime; chạy `cargo-deny` trên CI. |
| **R3** | **Khác biệt & chặn cứng từ OEM** (Samsung Knox, OPlus `Failure [-1000]`, Xiaomi `INSTALL_FAILED_USER_RESTRICTED`, cross-user sync) | Cao | Bộ ánh xạ mã lỗi OEM thân thiện + gợi ý khắc phục (chuyển sang Disable, bật Install via USB); kiểm tra hậu trạng thái và cross-user drift sau mỗi lệnh. |
| **R4** | **Đứt cáp USB / rớt Wi-Fi hoặc tráo thiết bị giữa batch** | Cao | Ràng buộc `physical_serial` + `user_id` trước mỗi bước; SQLite WAL Transaction Journal ghi `Executing` trước khi gửi lệnh; phát hiện `Interrupted` để Resume hoặc Rollback an toàn. |
| **R5** | **Thiếu tên ứng dụng & Adaptive/Vector Icon ở chế độ Pure-Shell** | Trung bình | Kiến trúc 2 tầng: MVP dùng `apk-info` lazy pull có giới hạn dung lượng & cache; Phase 5 bổ sung tùy chọn read-only `appdock-agent.dex` chạy qua `app_process` giải quyết triệt để mà vẫn giữ Pure-Shell fallback. |
| **R6** | **Hiểu nhầm giữa Package State Snapshot và App Data Backup** | Trung bình | Android không root chặn truy cập `/data/data` và đã hạn chế `adb backup`. AppDock ghi rõ nhãn *"Package State Snapshot (Không bao gồm dữ liệu bên trong ứng dụng)"* trên mọi màn hình snapshot/uninstall, gợi ý Pull APK trước khi gỡ User App. |
| **R7** | **Xung đột với ADB Server đang chạy bởi Android Studio / `scrcpy` / `iDock`** | Trung bình | Kết nối thuần TCP tới `127.0.0.1:5037` (hoặc `ANDROID_ADB_SERVER_PORT`); tuyệt đối không gọi `adb kill-server`; chỉ gọi `adb start-server` nếu chưa có server nào lắng nghe. |
| **R8** | **Khác biệt đường dẫn & giao thức trên thiết bị Android cũ (SDK < 24)** | Thấp | Kiểm tra `host:features` & `ro.build.version.sdk`; tự động fallback từ `shell,v2` về `shell:` có sentinel exit code và dùng ma trận lệnh theo SDK (`pm hide`/`unhide` cho SDK 21–22). |
