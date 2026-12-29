<div align="center">

# AppDock

**Trình quản lý ứng dụng & dọn bloatware Android chạy cục bộ, an toàn bắt buộc cho Desktop và CLI.**

Quản lý ứng dụng người dùng và hệ thống trên điện thoại Android không cần root qua USB và Wi-Fi ADB — viết hoàn toàn bằng Rust thuần với lớp Safety Engine bắt buộc, nhật ký giao dịch bền vững và không thu thập dữ liệu.

[![CI](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml/badge.svg)](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust 1.89+](https://img.shields.io/badge/Rust-1.89%2B-orange.svg)](rust-toolchain.toml)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg)](#tương-thích-nền-tảng--thiết-bị)

[English](README.md) | **Tiếng Việt**

[Tính năng](#tính-năng-chính) • [Bắt đầu nhanh](#bắt-đầu-nhanh) • [Kiến trúc](#tổng-quan-kiến-trúc) • [Hướng dẫn CLI](docs/CLI_REFERENCE.md) • [Hướng dẫn sử dụng](docs/USER_GUIDE.md) • [Bảo mật](SECURITY.md)

</div>

---

## Tổng quan

**AppDock** là ứng dụng desktop mã nguồn mở hoạt động **local-first & offline-first** (`appdock-desktop`, xây dựng trên **Rust + Tauri v2 + React + TypeScript + Tailwind CSS**) kèm công cụ dòng lệnh (`appdock-cli`), giúp kiểm tra, cài đặt, trích xuất, tắt, gỡ và khôi phục ứng dụng Android **không cần root**.

AppDock giao tiếp trực tiếp với ADB smart socket bằng Rust thuần, **không bao giờ tắt hay khởi động lại ADB server** đang được công cụ khác sử dụng, và bắt buộc mọi thao tác thay đổi gói đều phải đi qua **Safety Engine** trong Rust. Lớp giao diện React được coi là không đáng tin cậy; kế hoạch thực thi đã niêm phong (`ValidatedExecutionPlan`) không bao giờ rời khỏi tiến trình Rust.

> **Lưu ý quan trọng về Phạm vi & An toàn**
> - **Không cần Root:** AppDock chỉ dùng Android Debug Bridge (`adb`) tiêu chuẩn; không root máy, không mở khóa bootloader, không sửa phân vùng hệ thống.
> - **Snapshot & Xuất APK KHÔNG phải sao lưu dữ liệu ứng dụng:** Ảnh chụp trạng thái gói (`Package State Snapshot`) chỉ lưu trạng thái bật/tắt/gỡ. Xuất APK chỉ trích xuất tệp cài đặt `.apk`/`.apks`. Cả hai **không** sao lưu dữ liệu cá nhân trong `/data/data`.
> - **Lưu ý an toàn:** AppDock áp đặt Hard Blocklist và Dynamic Protection nghiêm ngặt, tuy nhiên hành vi ROM OEM thay đổi theo từng hãng và phiên bản Android. Luôn kiểm tra kỹ hộp thoại Xem lại thay đổi trước khi áp dụng.
> - **Trạng thái phát hành:** Workspace đang mang phiên bản `1.0.0` trong `Cargo.toml` và chưa tạo GitHub Release tag chính thức. Crate `appdock-gui` (`eframe`/`egui`) cũ vẫn giữ tạm cho tới khi được xác nhận gỡ bỏ. Xem chi tiết tại [Tương thích Nền tảng & Thiết bị](#tương-thích-nền-tảng--thiết-bị) và [Giới hạn đã biết](#giới-hạn-đã-biết).

---

## Điểm nổi bật

- **An toàn ép buộc ở tầng mã Rust:** Mọi thao tác thay đổi (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`, `UninstallSystemUpdate`) đều phải tạo `ValidatedExecutionPlan` niêm phong, dùng một lần qua `SafetyEngine`. Cả GUI lẫn CLI đều không thể vượt qua Danh sách chặn cứng (`Hard Blocklist`) hay Bảo vệ động trực tiếp (`Dynamic Protection` fail-closed cho Launcher, bàn phím IME, WebView, Device/Profile Owner MDM).
- **Không can thiệp ADB Server sẵn có:** Kết nối trực tiếp tới `127.0.0.1:5037` (hoặc `ANDROID_ADB_SERVER_PORT`). Không bao giờ gọi `adb kill-server` làm gián đoạn Android Studio hay `scrcpy`.
- **Nhật ký chống sập nguồn & mất cáp:** Ghi trạng thái trước vào SQLite WAL (`synchronous = FULL`), không tự thử lại mù khi mất kết nối giữa chừng và luôn đối chiếu lại trạng thái thực tế trên điện thoại.
- **Riêng tư 100% offline & dữ liệu sạch:** Không telemetry, không gọi cloud/AI, bộ luật clean-room `Apache-2.0` tích hợp sẵn và cách ly hoàn toàn nguồn cộng đồng UAD-NG (`GPL-3.0`) sau bước đồng ý tường minh.

---

## Tính năng chính

| Nhóm tính năng | Trạng thái | Chi tiết |
| :--- | :---: | :--- |
| **Pure-Rust ADB Client (`USB` & `Wi-Fi`)** | **Sẵn sàng** | `host:devices-l`, tự phát hiện cắm/rút máy `host:track-devices-l`, `shell,v2` + fallback, streaming `sync:SEND`/`RECV`/`STA2`, quét mDNS LAN, ghép đôi/kết nối TLS Android 11+, và bật USB TCP/IP có xác nhận rõ ràng. |
| **Quét đa thiết bị & đa Android User** | **Sẵn sàng** | Khử trùng USB + Wi-Fi theo `ro.serialno`; hỗ trợ nhiều hồ sơ (`User 0`, Work Profile, Clone/Dual App) và phân loại đủ 5 trạng thái (`User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`). |
| **Safety Engine & Hộp thoại Xem lại thay đổi** | **Sẵn sàng** | Hard Blocklist bất biến + Dynamic Protection fail-closed; Dry Run không sửa máy; kiểm tra TOCTOU; Chế độ An toàn & Chuyên gia (không bao giờ bỏ qua chặn cứng); tùy chọn rõ ràng giữ dữ liệu (`-k`) và `Gỡ cập nhật` (`UninstallSystemUpdate`). |
| **Giao diện Desktop v2 (Tauri v2 + React)** | **Sẵn sàng** | Chủ đề Hệ thống/Sáng/Tối, English & Tiếng Việt, bảng ảo hóa, menu chuột phải, phím tắt (`Ctrl+1..4`, `Ctrl+K`, `Ctrl+I`, `Ctrl+R`), Focus Trap, icon APK thật qua giao thức `appdock-icon://` kèm SQLite LRU cache (`50 MiB / 1.000 icon`). |
| **Cài đặt & Xuất APK / Split APK** | **Sẵn sàng** | Cài `.apk`, nhiều split `.apk`, `.apks`/`.xapk`/`.apkm` kèm kiểm tra Zip-Slip, ZIP-bomb, trùng split & `AndroidManifest.xml`, tùy chọn `-d`/`-g` mặc định tắt và nút Hủy khi đang cài. Xuất `.apk`, `.apks` hoặc thư mục split kèm SHA-256. |
| **Trung tâm Khôi phục & Cấu hình Debloat** | **Sẵn sàng** | Snapshot & so sánh khôi phục chọn lọc, Hoàn tác 1 chạm, duyệt toàn bộ app hệ thống đã gỡ, xuất script khôi phục `.bat`/`.sh` có kiểm tra `ro.serialno`, user & đường dẫn Android SDK, và cấu hình di động `.appdock-profile.json`. |
| **Phân loại 6 cấp độ Offline & Nguồn cộng đồng** | **Sẵn sàng** | Dữ liệu clean-room `Apache-2.0` (52 luật nền) + gợi ý onboarding & nhập/tải riêng nguồn cộng đồng **UAD-NG** (`GPL-3.0`) cách ly hoàn toàn, hỗ trợ tắt/bật, rollback và hiển thị xung đột. `Chưa rõ` không bao giờ bị coi là an toàn. |
| **CLI độc lập (`appdock-cli`)** | **Sẵn sàng** | Dùng chung 100% lõi `appdock-core` và `SafetyEngine`. |
| **DEX Agent chỉ đọc trên thiết bị** | **Dự kiến (`v1.1+`)** | Hỗ trợ tùy chọn lấy icon VectorDrawable/Adaptive và tên bản địa hóa cho mọi app hệ thống (Pure-Shell vẫn là mặc định). |

---

## Tương thích Nền tảng & Thiết bị

### Hệ điều hành máy tính

| Hệ điều hành | Desktop v2 (`appdock-desktop`) | CLI (`appdock-cli`) | Mức kiểm chứng |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Hỗ trợ (Microsoft Edge WebView2) | Hỗ trợ | **Đã xác minh** — build release, 85 Rust tests + 18 UI Vitest tests, chạy gói ZIP portable và kiểm tra chỉ đọc trên OPPO Reno6 5G |
| **Linux (`x86_64`)** | Mục tiêu mã nguồn (cần WebKitGTK) | Hỗ trợ (biên dịch từ mã nguồn) | **Chỉ kiểm chứng CI lõi Rust** (`clippy` & `test` trên `ubuntu-latest`); chưa kiểm thử trực tiếp desktop Tauri v2 trên Linux |
| **macOS (`aarch64` / `x86_64`)** | Mục tiêu mã nguồn (WKWebView) | Hỗ trợ (biên dịch từ mã nguồn) | **Chỉ kiểm chứng CI lõi Rust** (`clippy` & `test` trên `macos-latest`); chưa kiểm thử trực tiếp desktop Tauri v2 trên macOS |

### Mức kiểm chứng Android / OEM (Minh bạch)

- **Đã kiểm chứng trên thiết bị thật:** OPPO Reno6 5G (`CPH2251`, ColorOS, Android 13 / SDK 33) qua USB và Wi-Fi ADB — quét chỉ đọc `373` ứng dụng trong `178 ms / 1 RT` qua Wi-Fi, Dynamic Protection trực tiếp (`20 HardBlock + 3 Dynamic`), Dry-Run `disable` & `reset-updates`.
- **Đã kiểm chứng qua Mock ADB TCP Integration Tests:** Đầy đủ vòng đời mutation (`Disable`, `Enable`, `UninstallForUser` có/không `-k`, `RestoreExisting`, `UninstallSystemUpdate`), đồng bộ trạng thái `last_packages` cho Snapshot Diff / Recovery Script / Profile / Reclassify, hotplug `track-devices-l`, USB TCP/IP confirmation gate, cài/xuất Split APK, mất kết nối giữa chừng, TOCTOU, đổi thiết bị và rule chặn cứng MIUI/One UI/ColorOS.
- **Đang chờ kiểm thử đa OEM trên máy thật:** Pixel (AOSP), Samsung One UI, Xiaomi MIUI/HyperOS và thiết bị quản lý Work Profile (MDM) được theo dõi tại [docs/REAL_DEVICE_MUTATION_TEST_PLAN.md](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md).

---

## Bắt đầu nhanh

### Yêu cầu
- [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools) (trên `PATH`, cài qua Android Studio, hoặc đặt trong `<app_data>/tools/platform-tools/`).
- Windows: Microsoft Edge WebView2 Runtime (có sẵn trên Windows 11 và Windows 10 mới).
- Điện thoại Android đã bật **Gỡ lỗi USB** (hoặc **Gỡ lỗi không dây** trên Android 11+).
- Để build từ mã nguồn: Rust `1.89+` (Edition 2024) và Node.js `20+`.

### Biên dịch & Chạy

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
npm --prefix ui ci
npm --prefix ui run build
cargo build --release --locked -p appdock-desktop -p appdock-cli
```

Chạy giao diện Desktop:
```bash
# Windows
.\target\release\appdock-desktop.exe

# Chạy phát triển nhanh với Vite HMR
npm --prefix ui run dev
cargo dev-desktop-hmr
```

Một số lệnh CLI nhanh:
```bash
appdock-cli devices
appdock-cli scan --user 0
appdock-cli classify --user 0
appdock-cli plan --user 0 --action disable com.facebook.system
```

Xem đầy đủ hướng dẫn cài đặt, chuẩn bị điện thoại, xử lý lỗi OPPO/Xiaomi tại [docs/USER_GUIDE.md](docs/USER_GUIDE.md) và tra cứu toàn bộ lệnh CLI tại [docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md).

---

## Tổng quan Kiến trúc

```mermaid
flowchart TB
    UI["ui/<br/>(React 19 + TS + Tailwind v4 + Zustand)"]
    DESK["appdock-desktop<br/>(Tauri v2 Host · 31 IPC · 19 Events · appdock-icon://)"]
    CLI["appdock-cli<br/>(CLI độc lập)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Snapshot,<br/>Recovery, APK Install/Export, Profiles)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Dynamic Probes,<br/>ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(Phân loại 6 cấp, Clean-Room Catalog,<br/>External UAD-NG Updater)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL,<br/>Journal, Snapshots, LRU Icon Cache)"]
    ANDROID["appdock-android<br/>(Device Probe, Multi-User,<br/>Package Scanner, dumpsys Parser)"]
    ADB["appdock-adb<br/>(Pure-Rust Smart Socket Client,<br/>track-devices-l, shell_v2, sync, mDNS)"]

    UI <--> DESK
    DESK --> CORE
    DESK --> CLASSIFY
    CLI --> CORE
    CLI --> CLASSIFY
    CORE --> SAFETY
    CORE --> STORE
    CORE --> ANDROID
    CLASSIFY --> SAFETY
    SAFETY --> ANDROID
    ANDROID --> ADB
```

---

## Hiệu năng đo thực tế

Đo trên **Windows 11 `x86_64`** (12 nhân logic, bản release `--locked`) kết nối **OPPO Reno6 5G** (`373` ứng dụng) qua Wi-Fi ADB:

| Chỉ số | Desktop v2 (`appdock-desktop`) | Legacy `appdock-gui` (`eframe+glow`) | Phương pháp |
| :--- | :--- | :--- | :--- |
| **Kích thước file thực thi** | `14.25 MB` (+ `0.15 MB` `WebView2Loader.dll`); CLI `7.66 MB` | `14.54 MB` (CLI `7.29 MB`) | Bản release (`lto = "thin"`, `strip = "symbols"`) |
| **Gói Portable ZIP** | `9.96 MB` (Desktop + DLL + CLI + Notices) | — | Chạy kiểm thử từ thư mục tạm cô lập |
| **Khởi động tới cửa sổ sẵn sàng** | `2.481 ms` | — | Đo từ thư mục portable tới `MainWindowHandle != 0` |
| **RAM toàn cây tiến trình (Idle Soak)** | `454.05 MB` WS / `249.16 MB` Private (7 tiến trình; riêng host `appdock-desktop.exe`: `47.9 MB` WS / `13.0 MB` Private; biến thiên `-18.33 MB` sau 10s) | `115.9 MB` WS / `59.8 MB` Private (1 tiến trình, `0.00 MB` sau 30s) | Quét đầy đủ cây `Win32_Process` gồm mọi tiến trình `msedgewebview2.exe` |
| **CPU khi nghỉ (Idle)** | `0.013%` (soak 10s, 12 nhân) | `~0.03%` (soak 30s) | Chênh lệch `TotalProcessorTime` toàn cây tiến trình |
| **Quét danh sách qua Wi-Fi** | `178 ms` (`373` gói, `1` lượt ADB) | — | `appdock-cli scan --user 0` |
| **Benchmark quy mô lớn** | `~8 ms` đọc 10.000 luật; `~1 ms` phân loại 2.000 gói; `839 ms` JSDOM lọc/tìm 2.000 dòng | `8.33 ms` đọc, `1.15 ms` phân loại | `updater_and_scale_tests.rs` & Vitest (`app.test.tsx`) |

*Lưu ý: Tiến trình GPU/renderer của Edge WebView2 tiêu thụ tổng RAM lớn hơn bản `egui` đơn tiến trình cũ; thời gian khung hình (P95/P99 FPS) bên trong WebView2 chưa được đo bằng DevTools trace trực tiếp.*

---

## Giới hạn đã biết

- **Không sao lưu `/data/data`:** ADB không root không thể sao lưu tin cậy dữ liệu nội bộ của ứng dụng trên Android hiện đại.
- **Icon chỉ có XML vector:** Ứng dụng chỉ có vector XML mà không kèm ảnh `.png`/`.webp` trong `base.apk` sẽ dùng icon squircle thông minh của AppDock cho tới khi bổ sung DEX Agent tùy chọn ở `v1.1+`.
- **Kiểm tra chữ ký APK trước cài đặt:** Host kiểm tra tính nhất quán ZIP, Zip-Slip, ZIP-bomb, trùng split và `AndroidManifest.xml`; xác thực chứng chỉ APK Signature Scheme v2/v3 do Android `PackageManager` đảm nhiệm khi commit.
- **Nguồn ngoài UAD-NG:** Upstream `uad_lists.json` không phát hành chữ ký Ed25519; AppDock kiểm tra HTTPS TLS, giới hạn 8 MiB, kiểm tra schema và dùng SHA-256 cục bộ chỉ để chống sửa đổi file cache.
- **Binary Windows chưa ký Authenticode:** Bản đóng gói cục bộ hiện chưa ký chứng chỉ số Windows.

---

## Đóng góp, Bảo mật & Giấy phép

- **Đóng góp:** Xem [CONTRIBUTING.md](CONTRIBUTING.md) và [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Mọi đóng góp bắt buộc tuân thủ chính sách clean-room (không sao chép mã hay dữ liệu GPL/LGPL) và vượt qua `cargo deny check`.
- **Bảo mật:** Báo cáo lỗ hổng riêng tư qua GitHub Security Advisories — xem [SECURITY.md](SECURITY.md).
- **Giấy phép:**
  - **Mã nguồn AppDock:** Giấy phép kép **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
  - **Clean-Room Catalog (`catalog/`):** **`Apache-2.0`** ([catalog/LICENSE](catalog/LICENSE)).
  - **Nguồn cộng đồng tùy chọn (không nhúng sẵn):** `uad_lists.json` từ [Universal-Debloater-Alliance/universal-android-debloater-next-generation](https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation) (**`GPL-3.0`**), lưu cách ly tại thư mục cache người dùng.
  - **Ghi nhận bên thứ ba:** Xem [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
