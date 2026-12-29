<div align="center">

<img src="docs/assets/logo.png" alt="Logo AppDock" width="104" height="104" />

# AppDock

**Trình quản lý & dọn dẹp ứng dụng Android an toàn, ưu tiên ngoại tuyến cho máy tính và CLI.**

Tắt/gỡ bloatware cài sẵn, bắt ứng dụng gây quảng cáo nổi, theo dõi tiến trình ngốn RAM và cài/xuất tệp APK trên điện thoại Android không cần root qua USB & Wi-Fi ADB — viết bằng Rust thuần, không thu thập dữ liệu.

[![CI](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml/badge.svg)](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml)
[![Phiên bản](https://img.shields.io/badge/Version-v2.1.0-0071e3.svg)](CHANGELOG.md)
[![Giấy phép: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust 1.89+](https://img.shields.io/badge/Rust-1.89%2B-orange.svg)](rust-toolchain.toml)
[![Stack: Tauri v2 + React 19](https://img.shields.io/badge/Desktop-Tauri%20v2%20%2B%20React%2019-24c8db.svg)](ui/package.json)

[English](README.md) · **Tiếng Việt**

[Ảnh chụp màn hình](#ảnh-chụp-màn-hình) · [Tính năng](#tính-năng-chính) · [Cài đặt nhanh](#cài-đặt--chạy-nhanh) · [Kiến trúc an toàn](#kiến-trúc--an-toàn) · [Tài liệu CLI](docs/CLI_REFERENCE.md) · [Bảo mật](SECURITY.md)

</div>

---

## Ảnh chụp màn hình

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshot-apps-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshot-apps-light.png" />
    <img src="docs/assets/screenshot-apps-light.png" alt="Giao diện Ứng dụng AppDock — Apple HIG Flat UI" width="100%" />
  </picture>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-dark.png" alt="Chế độ Tối & Chọn nhanh mục an toàn" width="100%" /><br />
      <sub><strong>Chế độ Tối & Dọn hàng loạt an toàn</strong> — Lọc mục <em>Nên dọn</em>, chặn chạy ngầm hoặc tắt hàng loạt trong khi app lõi luôn được khóa cứng.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-system.png" alt="Sức khỏe máy, Bắt quảng cáo nổi & Theo dõi RAM" width="100%" /><br />
      <sub><strong>Công cụ Hệ thống</strong> — Theo dõi Pin/RAM/Bộ nhớ, Bắt ứng dụng gây quảng cáo nổi, Quét RAM đang chạy, Private DNS chặn quảng cáo và tốc độ hiệu ứng.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-light.png" alt="Chế độ Sáng & Bảng chi tiết 2 tab" width="100%" /><br />
      <sub><strong>Chế độ Sáng & Chi tiết ứng dụng</strong> — Bảng ảo hóa 4 cột gọn phẳng đi kèm mô tả tiếng Việt/Anh, nguồn cài đặt, dung lượng và bật/tắt quyền Runtime.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-settings.png" alt="Cài đặt, Kết nối Wi-Fi & Từ điển nhận diện" width="100%" /><br />
      <sub><strong>Cài đặt & Từ điển nhận diện</strong> — Chủ đề Hệ thống/Sáng/Tối, song ngữ Anh/Việt, quét thiết bị Wi-Fi mDNS, ghép đôi Android 11+ và Từ điển cộng đồng UAD-NG.</sub>
    </td>
  </tr>
</table>

---

## Tại sao chọn AppDock?

- **An toàn cưỡng chế ngay trong lõi Rust:** Mọi thao tác thay đổi ứng dụng (`Tắt`, `Bật lại`, `Gỡ bỏ`, `Khôi phục`) và tinh chỉnh hệ thống đều phải đi qua `SafetyEngine` để cấp kế hoạch niêm phong dùng một lần (`ValidatedExecutionPlan`). Không giao diện hay lệnh nào có thể vượt qua Danh sách chặn cứng (Hard Blocklist) và Bảo vệ động (Màn hình chính, Bàn phím đang dùng, WebView, MDM).
- **Giao diện Apple HIG Flat UI tối giản:** Chỉ gồm **3 không gian cốt lõi** (`Ứng dụng`, `Hệ thống`, `Cài đặt`) cộng thêm hộp thoại **Khôi phục & Hoàn tác** (`Ctrl+H`). Không card lồng card, không nút kỹ thuật thừa thãi.
- **Pure-Rust ADB không can thiệp:** Kết nối trực tiếp tới ADB smart socket cục bộ (`127.0.0.1:5037`). Không bao giờ gọi `adb kill-server` hay làm gián đoạn Android Studio, `scrcpy`.
- **Chống lỗi mất kết nối & Khôi phục 1 chạm:** Ghi nhật ký SQLite WAL (`synchronous = FULL`) trước khi chạy lệnh ADB, không tự thử lại mù khi tuột cáp, cho phép khôi phục app hệ thống đã gỡ hoặc hoàn tác nhanh.
- **Riêng tư ngoại tuyến & Sạch bản quyền:** Không telemetry, không tài khoản đám mây, tích hợp sẵn từ điển clean-room `Apache-2.0` (`412` mẫu) và hỗ trợ tùy chọn tải thêm từ điển cộng đồng **UAD-NG** (`GPL-3.0`) cách ly hoàn toàn.

---

## Tính năng chính

### Quản lý Ứng dụng (`Ứng dụng`)
- **Bảng ảo hóa 4 cột** (`@tanstack/react-virtual`) hiển thị biểu tượng APK thật (`.png`/`.webp`) qua giao thức nội bộ `appdock-icon://` kèm bộ nhớ đệm SQLite LRU (`50 MiB / 1.000 icon`).
- **Tìm kiếm tiếng Việt không dấu** (`Ctrl+K`), 3 chế độ xem chính (`Tất cả`, `Màn hình chính`, `Nên dọn`) và Bộ lọc 3 nhóm (`Loại ứng dụng`, `Trạng thái`, `Phân loại an toàn`).
- **Bảng chi tiết 2 tab (`Tổng quan` & `Quyền & Dữ liệu`):** giải thích chức năng dễ hiểu, nguồn cài đặt, dung lượng APK/dữ liệu, **Xóa bộ nhớ tạm** (Android 13+), **Xóa dữ liệu** (có xác nhận bắt buộc), **Chặn chạy ngầm**, bật/tắt **Quyền Runtime**, **Mở**, **Buộc dừng**, **Xuất APK** và mở **Cài đặt máy**.
- **Cài đặt APK & Split APK trực tiếp:** Hỗ trợ `.apk`, nhiều tệp `.apk`, `.apks`, `.xapk`, `.apkm` với kiểm tra chống Zip-Slip, ZIP-bomb, kiểm tra `AndroidManifest.xml` và nút Dừng khi đang cài.

### Khôi phục & Hoàn tác (`Ctrl+H`)
- **App hệ thống đã gỡ:** Khôi phục từng ứng dụng hoặc toàn bộ ứng dụng hệ thống đã gỡ cho hồ sơ hiện tại.
- **Hoàn tác gần đây:** Xem lại và hoàn tác các thao tác hàng loạt trước đó dựa trên nhật ký SQLite WAL.

### Công cụ Hệ thống (`Hệ thống`)
- **Sức khỏe thiết bị:** Xem trực tiếp Pin (%, nhiệt độ, điện áp), RAM, Bộ nhớ trong `/data`, CPU ABI, phần cứng và độ phân giải màn hình.
- **Bắt ứng dụng gây quảng cáo nổi:** Bấm ngay lúc quảng cáo tự bật lên màn hình để tóm đúng ứng dụng đang chiếm tiêu điểm hoặc cửa sổ lớp phủ (`APPLICATION_OVERLAY`), sau đó mở thẳng sang bảng chi tiết để xử lý.
- **Tiến trình đang chạy & RAM:** Quét danh sách ứng dụng chiếm nhiều RAM nhất từ `dumpsys meminfo`, hỗ trợ **Buộc dừng** hoặc **Chặn chạy ngầm** an toàn.
- **Tinh chỉnh nhanh có kiểm duyệt:** **Private DNS** chặn quảng cáo toàn máy (`AdGuard DNS`, `Cloudflare`, `Quad9`, tên miền tùy chỉnh), **Tốc độ hiệu ứng** (`0.5× Nhanh mượt`, `1× Mặc định`, `0× Tắt`), và nút **Khởi động lại** an toàn.

### Cài đặt & Kết nối (`Cài đặt`)
- **Chung & An toàn:** Chủ đề `Hệ thống` / `Sáng` / `Tối`, ngôn ngữ **English / Tiếng Việt**, chuyển đổi **Chế độ An toàn** (ưu tiên Tắt app hệ thống để dễ bật lại) và **Chế độ Chuyên gia** (vẫn giữ khóa cứng các thành phần lõi).
- **USB & Wi-Fi ADB:** Tự động gộp trùng thiết bị USB + Wi-Fi theo `ro.serialno`, tự nhận cắm/rút nóng (`track-devices-l`), hỗ trợ đa hồ sơ Android, quét thiết bị Gỡ lỗi không dây trong mạng LAN (mDNS) và ghép đôi Android 11+.
- **Từ điển nhận diện ứng dụng:** Giải thích chức năng và gắn nhãn an toàn cho từng app (`412` mẫu mặc định `Apache-2.0` + tùy chọn tải thêm **UAD-NG** `GPL-3.0` hơn `5.400` mẫu). Chỉ dùng để tra cứu — không bao giờ tự tắt hay gỡ app.
- **Kiểm tra cập nhật theo yêu cầu:** Chỉ kiểm tra GitHub Releases khi người dùng nhấn nút, không tự tải hay tự chạy tệp cài đặt.

> **Lưu ý phạm vi & an toàn**
> - **Không cần root:** Hoạt động hoàn toàn qua Android Debug Bridge (`adb`), không mở khóa bootloader hay can thiệp phân vùng hệ thống.
> - **Không sao lưu dữ liệu trong app:** Gỡ ứng dụng người dùng sẽ xóa vĩnh viễn dữ liệu `/data/data`. Xuất APK chỉ lưu tệp cài đặt.
> - **Khác biệt giữa các hãng ROM:** Luôn kiểm tra kỹ bảng **Xem lại thay đổi** trước khi áp dụng.

---

## Cài đặt & Chạy nhanh

### Cách 1 — Bản Portable cho Windows
1. Tải `AppDock-v2.1.0-windows-x86_64.zip` tại [GitHub Releases](https://github.com/phohoccode/AppDock/releases) và đối chiếu mã băm `SHA256SUMS.txt`.
2. Đảm bảo máy đã có [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools).
3. Giải nén và chạy `appdock-desktop.exe` (yêu cầu Microsoft Edge WebView2 Runtime, có sẵn trên Windows 11 và Windows 10 mới).

### Cách 2 — Biên dịch từ mã nguồn

**Yêu cầu:** Rust `1.89+` (Edition 2024) và Node.js `20+`.

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
npm --prefix ui ci
npm --prefix ui run build
cargo build --release --locked -p appdock-desktop -p appdock-cli
```

Chạy ứng dụng:

```bash
# Bản release (Windows)
.\target\release\appdock-desktop.exe

# Chế độ phát triển nhanh (Vite HMR)
npm --prefix ui run dev
cargo dev-desktop-hmr
```

### Cách 3 — Dùng dòng lệnh (`appdock-cli`)

```bash
# Liệt kê thiết bị USB & Wi-Fi đang kết nối
appdock-cli devices

# Quét danh sách ứng dụng & thống kê độ phủ an toàn
appdock-cli scan --user 0
appdock-cli classify --user 0

# Xem trước kế hoạch (Dry-Run, không thay đổi máy)
appdock-cli plan --user 0 --action disable com.facebook.system

# Thực thi thao tác đã qua kiểm duyệt an toàn (bắt buộc --confirm)
appdock-cli apply --user 0 --action disable --confirm com.facebook.system
```

Xem chi tiết lệnh tại [docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md) và hướng dẫn người dùng tại [docs/USER_GUIDE.md](docs/USER_GUIDE.md).

---

## Kiến trúc & An toàn

AppDock gồm **8 crate Rust độc lập** kết hợp giao diện React 19 + TypeScript + Tailwind CSS v4 (`ui/`). Giao diện frontend được xem là không tin cậy: mọi kế hoạch thực thi được niêm phong trong Rust và `appdock-desktop` chỉ mở đúng **32 lệnh IPC có kiểm tra kiểu dữ liệu** (không cấp quyền đọc/ghi file, shell hay HTTP tùy ý cho JS).

```mermaid
flowchart TB
    UI["ui/<br/>(React 19 + TS + Tailwind v4 + Zustand)"]
    DESK["appdock-desktop<br/>(Tauri v2 Host · 32 Lệnh IPC · appdock-icon://)"]
    CLI["appdock-cli<br/>(CLI đi kèm)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Khôi phục, Cài/Xuất APK)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Bảo vệ động, ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(Phân loại 6 mức, Từ điển sạch, UAD-NG cách ly)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL, Nhật ký, Cache Icon LRU)"]
    ANDROID["appdock-android<br/>(Nhận diện máy, Đa hồ sơ, Quét 5 trạng thái, Pin/RAM)"]
    ADB["appdock-adb<br/>(Pure-Rust Smart Socket Client, track-devices-l, shell_v2, sync, mDNS)"]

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

## Tương thích & Kiểm thử

| Hệ điều hành | Desktop (`appdock-desktop`) | CLI (`appdock-cli`) | Trạng thái |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Hỗ trợ (Edge WebView2) | Hỗ trợ | **Đã xác minh** — bản release, ZIP portable, kiểm thử Rust + UI, kiểm thử thực tế trên OPPO Reno6 5G & OPPO A3x |
| **Linux (`x86_64`)** | Mã nguồn (WebKitGTK) | Biên dịch từ nguồn | **CI build & test** trên `ubuntu-latest` (chưa QA giao diện trực tiếp) |
| **macOS (`aarch64` / `x86_64`)** | Mã nguồn (WKWebView) | Biên dịch từ nguồn | **CI build & test** trên `macos-latest` (chưa QA giao diện trực tiếp) |

Chạy bộ kiểm tra đầy đủ:

```bash
cargo fmt --all -- --check
cargo verify-lint
cargo verify-test
cargo deny check
npm --prefix ui run typecheck && npm --prefix ui run test && npm --prefix ui run build
```

---

## Giấy phép & Đóng góp

- **Mã nguồn AppDock:** Giấy phép kép **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
- **Từ điển mặc định (`catalog/`):** **`Apache-2.0`** ([catalog/LICENSE](catalog/LICENSE)).
- **Từ điển cộng đồng tùy chọn (không đóng gói sẵn):** Tải theo đồng ý người dùng từ [UAD-NG](https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation) (**`GPL-3.0`**), lưu cách ly cục bộ.
- Xem thêm [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) và [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
