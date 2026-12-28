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

**AppDock** là ứng dụng desktop Rust thuần (`appdock`) kèm công cụ dòng lệnh (`appdock-cli`) mã nguồn mở, hoạt động **local-first & offline-first**, giúp kiểm tra, cài đặt, trích xuất, tắt, gỡ và khôi phục ứng dụng Android **không cần root**.

Thay vì dùng script rời rạc hay Electron nặng RAM, AppDock giao tiếp trực tiếp với ADB smart socket bằng Rust thuần, **không bao giờ tắt hay khởi động lại ADB server** đang được công cụ khác sử dụng, và bắt buộc mọi thao tác thay đổi gói đều phải đi qua **Safety Engine**.

> **Lưu ý quan trọng về Phạm vi & An toàn**
> - **Không cần Root:** AppDock chỉ dùng Android Debug Bridge (`adb`) tiêu chuẩn; không root máy, không mở khóa bootloader, không sửa phân vùng hệ thống.
> - **Snapshot & Xuất APK KHÔNG phải sao lưu dữ liệu ứng dụng:** Ảnh chụp trạng thái gói (`Package State Snapshot`) chỉ lưu trạng thái bật/tắt/gỡ. Xuất APK chỉ trích xuất tệp cài đặt `.apk`/`.apks`. Cả hai **không** sao lưu dữ liệu cá nhân trong `/data/data`.
> - **Trạng thái phát hành:** Workspace đang mang phiên bản `1.0.0` trong `Cargo.toml` và chưa tạo GitHub Release tag chính thức. Xem chi tiết mức kiểm chứng tại [Tương thích Nền tảng & Thiết bị](#tương-thích-nền-tảng--thiết-bị) và [Giới hạn đã biết](#giới-hạn-đã-biết).

---

## Điểm nổi bật

- **An toàn ép buộc ở tầng mã nguồn:** Mọi thao tác thay đổi (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`) đều phải tạo `ValidatedExecutionPlan` niêm phong qua `SafetyEngine`. Cả GUI lẫn CLI đều không thể vượt qua Danh sách chặn cứng (`Hard Blocklist`) hay Bảo vệ động trực tiếp (`Dynamic Protection` fail-closed cho Launcher, bàn phím IME, WebView, Device/Profile Owner MDM).
- **Không can thiệp ADB Server sẵn có:** Kết nối trực tiếp tới `127.0.0.1:5037` (hoặc `ANDROID_ADB_SERVER_PORT`). Không bao giờ gọi `adb kill-server` làm gián đoạn Android Studio hay `scrcpy`.
- **Nhật ký chống sập nguồn & mất cáp:** Ghi trạng thái trước vào SQLite WAL (`synchronous = FULL`), không tự thử lại mù khi mất kết nối giữa chừng và luôn đối chiếu lại trạng thái thực tế trên điện thoại.
- **Nhẹ, nhanh và riêng tư 100% offline:** Giao diện native Rust (`eframe` + `egui` + `glow`) phong cách Apple macOS (Sáng/Tối, English & Tiếng Việt), không telemetry, không gọi cloud/AI.

---

## Tính năng chính

| Nhóm tính năng | Trạng thái | Chi tiết |
| :--- | :---: | :--- |
| **Pure-Rust ADB Client (`USB` & `Wi-Fi`)** | **Sẵn sàng** | `host:devices-l`, `host:track-devices-l`, `shell,v2` + fallback, streaming `sync:SEND`/`RECV`/`STA2`, tìm kiếm mDNS và ghép đôi/kết nối Wireless Debugging Android 11+. |
| **Quét đa thiết bị & đa Android User** | **Sẵn sàng** | Khử trùng USB + Wi-Fi theo `ro.serialno`; hỗ trợ nhiều hồ sơ (`User 0`, Work Profile, Clone/Dual App) và phân loại đủ 5 trạng thái (`User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`). |
| **Safety Engine & Hộp thoại Xem lại thay đổi** | **Sẵn sàng** | Hard Blocklist bất biến + Dynamic Protection fail-closed; Dry Run không sửa máy; kiểm tra TOCTOU ngay trước khi chạy; Chế độ An toàn (ưu tiên Tắt app hệ thống) & Chế độ Chuyên gia (không bao giờ bỏ qua chặn cứng). |
| **Giao diện Apple HIG & Hybrid App Icons** | **Sẵn sàng** | 4 không gian gọn gàng (`Ứng dụng`, `Khôi phục`, `Cấu hình`, `Cài đặt`), icon vector Lucide căn giữa quang học, icon squircle tức thì (`0 ms`) tự nâng cấp bằng icon `.png`/`.webp` thật từ APK có SQLite LRU cache (`50 MiB / 1.000 icon`). |
| **Cài đặt & Xuất APK / Split APK** | **Sẵn sàng** | Cài `.apk`, nhiều split `.apk`, `.apks`/`.xapk`/`.apkm` kèm kiểm tra Zip-Slip, ZIP-bomb, header consistency, trùng split & `AndroidManifest.xml`. Xuất `.apk`, `.apks` hoặc thư mục split kèm SHA-256. |
| **Trung tâm Khôi phục & Cấu hình Debloat** | **Sẵn sàng** | Snapshot & so sánh khôi phục chọn lọc, Hoàn tác 1 chạm, duyệt app hệ thống đã gỡ, xuất script khôi phục `.bat`/`.sh` có kiểm tra `ro.serialno` & user, và cấu hình di động `.appdock-profile.json`. |
| **Phân loại 6 cấp độ Offline & Nguồn cộng đồng** | **Sẵn sàng** | Dữ liệu clean-room `Apache-2.0` tích hợp sẵn + tùy chọn nhập/tải riêng nguồn cộng đồng **UAD-NG** (`GPL-3.0`) cách ly hoàn toàn, hỗ trợ tắt/bật, rollback và hiển thị xung đột. `Chưa rõ` không bao giờ bị coi là an toàn. |
| **CLI độc lập (`appdock-cli`)** | **Sẵn sàng** | Dùng chung 100% lõi `appdock-core` và `SafetyEngine`. |
| **DEX Agent chỉ đọc trên thiết bị** | **Dự kiến (`v1.1+`)** | Hỗ trợ tùy chọn lấy icon VectorDrawable/Adaptive và tên bản địa hóa cho mọi app hệ thống (Pure-Shell vẫn là mặc định). |

---

## Tương thích Nền tảng & Thiết bị

### Hệ điều hành máy tính

| Hệ điều hành | Desktop GUI (`appdock`) | CLI (`appdock-cli`) | Mức kiểm chứng |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Hỗ trợ (OpenGL 2.1+ qua `glow`) | Hỗ trợ | **Đã xác minh** — build release, 72 tests, kiểm thử thực tế trên OPPO Reno6 5G, gói ZIP portable |
| **Linux (`x86_64`)** | Hỗ trợ (biên dịch từ mã nguồn) | Hỗ trợ (biên dịch từ mã nguồn) | **CI xác minh** — `clippy` & `test` trên `ubuntu-latest`; chờ kiểm thử GUI trực tiếp |
| **macOS (`aarch64` / `x86_64`)** | Hỗ trợ (biên dịch từ mã nguồn) | Hỗ trợ (biên dịch từ mã nguồn) | **CI xác minh** — `clippy` & `test` trên `macos-latest`; chờ kiểm thử GUI trực tiếp |

### Mức kiểm chứng Android / OEM (Minh bạch)

- **Đã kiểm chứng trên thiết bị thật:** OPPO Reno6 5G (`CPH2251`, ColorOS, Android 13 / SDK 33) qua cả USB và Wi-Fi ADB — đa người dùng (`0`/`10`/`999`), quét >400 ứng dụng, Dynamic Protection trực tiếp, xuất 3-split `.apks`, trích xuất icon APK, và gỡ adware người dùng qua Safety Engine (`apply --confirm`).
- **Đã kiểm chứng qua Mock ADB TCP Integration Tests:** Đầy đủ vòng đời mutation (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`), cài/xuất Split APK, mất kết nối giữa chừng, TOCTOU, đổi thiết bị, đa user và rule chặn cứng MIUI/One UI/ColorOS.
- **Đang chờ kiểm thử đa OEM trên máy thật:** Pixel (AOSP), Samsung One UI, Xiaomi MIUI/HyperOS và thiết bị quản lý Work Profile (MDM) được theo dõi tại [docs/REAL_DEVICE_MUTATION_TEST_PLAN.md](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md).

---

## Bắt đầu nhanh

### Yêu cầu
- [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools) (cài qua Android Studio, thêm vào `PATH`, hoặc đặt trong `<app_data>/tools/platform-tools/`).
- Điện thoại Android đã bật **Gỡ lỗi USB** (hoặc **Gỡ lỗi không dây** trên Android 11+).
- Để build từ mã nguồn: Rust `1.89+` (Edition 2024).

### Biên dịch & Chạy

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
cargo build --release --locked -p appdock-gui -p appdock-cli
```

Chạy giao diện Desktop:
```bash
# Windows
.\target\release\appdock.exe --lang vi

# Linux / macOS
./target/release/appdock --lang vi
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
    GUI["appdock-gui<br/>(eframe + egui + glow, EN/VI)"]
    CLI["appdock-cli<br/>(CLI độc lập)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Snapshot,<br/>Recovery, APK Install/Export, Profiles)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Dynamic Probes,<br/>ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(Phân loại 6 cấp, Clean-Room Catalog,<br/>External UAD-NG Updater)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL,<br/>Journal, Snapshots, LRU Icon Cache)"]
    ANDROID["appdock-android<br/>(Device Probe, Multi-User,<br/>Package Scanner, dumpsys Parser)"]
    ADB["appdock-adb<br/>(Pure-Rust Smart Socket Client,<br/>shell_v2, sync, Wireless mDNS)"]

    GUI --> CORE
    GUI --> CLASSIFY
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

Đo trên **Windows 11 `x86_64`** (12 nhân logic, Intel UHD Graphics + NVIDIA RTX 3050 Laptop, bản release `--locked`, backend `eframe + glow`) kết nối **OPPO Reno6 5G** (413 gói + 5.415 luật UAD-NG ngoài):

| Chỉ số | Kết quả đo | Phương pháp |
| :--- | :--- | :--- |
| **Kích thước file thực thi** (`appdock` / `appdock-cli`) | `14.54 MB` / `7.29 MB` | Bản release (`eframe + glow` + Lucide + PNG/WebP icon) |
| **Thời gian khung hình UI (P50 / P95 / P99)** | `391 µs` / `480 µs` / `508 µs` | `--bench-perf` trên máy thật (60 khung hình) |
| **Độ trễ tìm kiếm & lọc** | `60 µs` (413 ứng dụng) | `--bench-perf` dùng chỉ mục dựng sẵn |
| **RAM & Soak test 30 giây** | `115.9 MB` WS / `59.8 MB` Private (`0.00 MB` tăng) | Idle 30 giây trực tiếp (`~0.03%` CPU hệ thống) |
| **Benchmark tổng hợp quy mô lớn** | `8.33 ms` đọc 10.000 luật; `1.15 ms` phân loại 2.000 gói | Unit benchmark (`updater_and_scale_tests.rs`) |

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
