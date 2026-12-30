<div align="center">

<img src="docs/assets/logo.png" alt="Logo AppDock" width="104" height="104" />

# AppDock

**Trình quản lý, kiểm tra tốc độ & dọn dẹp ứng dụng Android an toàn, ưu tiên ngoại tuyến cho máy tính và CLI.**

Tìm nguyên nhân làm máy chậm, tắt/gỡ bloatware cài sẵn, bắt ứng dụng gây quảng cáo nổi, theo dõi tiến trình ngốn RAM và cài/xuất tệp APK trên điện thoại Android không cần root qua USB & Wi-Fi ADB — viết bằng Rust thuần, không thu thập dữ liệu.

[![CI](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml/badge.svg)](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml)
[![Release](https://github.com/phohoccode/AppDock/actions/workflows/release.yml/badge.svg)](https://github.com/phohoccode/AppDock/releases)
[![Phiên bản](https://img.shields.io/badge/Release-v1.3.0-2563eb.svg)](https://github.com/phohoccode/AppDock/releases/tag/v1.3.0)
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
    <img src="docs/assets/screenshot-apps-light.png" alt="AppDock v1.3.0 — Giao diện Desktop hiện đại" width="100%" />
  </picture>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-light.png" alt="Chế độ Sáng — Cây bộ lọc & Chi tiết ứng dụng" width="100%" /><br />
      <sub><strong>Không gian Ứng dụng (Sáng) & Chi tiết</strong> — Thanh biểu tượng 52px, cây lọc nhanh, thanh tìm kiếm & lệnh nhanh <code>Ctrl+K</code>, bảng ảo hóa và bảng chi tiết bên phải (<code>Ctrl+I</code>).</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-dark.png" alt="Chế độ Tối — Chọn tất cả 3 trạng thái & Thao tác hàng loạt" width="100%" /><br />
      <sub><strong>Chế độ Tối & Chọn hàng loạt an toàn</strong> — Checkbox chọn tất cả 3 trạng thái tự động bỏ qua ứng dụng Được bảo vệ / Không an toàn, đi kèm thanh thao tác nổi.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-review-modal.png" alt="Hộp thoại Xem lại thay đổi — Cổng kiểm duyệt an toàn Rust" width="100%" /><br />
      <sub><strong>Cổng kiểm duyệt trước khi áp dụng</strong> — Luôn hiển thị khả năng bật lại, tự động loại bỏ app lõi bị khóa cứng và cho phép xem trước đúng lệnh ADB sẽ chạy.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-system-doctor.png" alt="Công cụ Hệ thống — Kiểm tra máy chậm & Đo hiệu quả Trước/Sau" width="100%" /><br />
      <sub><strong>Kiểm tra máy chậm & Dọn nhanh</strong> — Quét app cài sẵn đang ngốn RAM, app nghi quảng cáo ẩn và app chạy nền nặng, kèm chỉ số đo thực tế RAM trống & tác vụ Trước → Sau.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-system-tweaks.png" alt="Tinh chỉnh nhanh — Private DNS chặn quảng cáo & Tốc độ hiệu ứng" width="100%" /><br />
      <sub><strong>Private DNS & Tốc độ hiệu ứng (Tối)</strong> — Bật chặn quảng cáo toàn máy không cần VPN (AdGuard DNS, Cloudflare, Quad9, tên miền riêng) và tăng tốc hiệu ứng <code>0.5×</code> kèm hướng dẫn dễ hiểu.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-settings.png" alt="Cài đặt — Kết nối Wi-Fi ADB & Ghép đôi mã QR" width="100%" /><br />
      <sub><strong>Kết nối Wi-Fi & Ghép đôi mã QR</strong> — Tự động tìm điện thoại cùng mạng Wi-Fi (mDNS), ghép đôi bằng mã 6 số hoặc quét mã QR trên Android 11+ với hướng dẫn từng bước.</sub>
    </td>
  </tr>
</table>

---

## Tại sao chọn AppDock?

- **An toàn cưỡng chế ngay trong lõi Rust:** Mọi thao tác thay đổi ứng dụng (`Tắt`, `Bật lại`, `Gỡ bỏ`, `Khôi phục`) và tinh chỉnh hệ thống đều phải đi qua `SafetyEngine` để cấp kế hoạch niêm phong dùng một lần (`ValidatedExecutionPlan`). Không giao diện hay lệnh nào có thể vượt qua Danh sách chặn cứng (Hard Blocklist) và Bảo vệ động (Màn hình chính, Bàn phím đang dùng, WebView, MDM).
- **Giao diện Desktop hiện đại, rõ ràng:** Thiết kế thanh biểu tượng gọn 52px, cột lọc ngữ cảnh 224px, thanh tìm kiếm & lệnh nhanh `Ctrl+K`, bảng chi tiết đóng/mở bên phải (`Ctrl+I`), hệ nút bo viên thuốc Material 3 đồng nhất, hỗ trợ Sáng/Tối/Theo hệ thống và song ngữ **Tiếng Việt / English** dễ hiểu.
- **Pure-Rust ADB không can thiệp:** Kết nối trực tiếp tới ADB smart socket cục bộ (`127.0.0.1:5037`). Không bao giờ gọi `adb kill-server` hay làm gián đoạn Android Studio, `scrcpy`.
- **Chống lỗi mất kết nối & Khôi phục 1 chạm:** Ghi nhật ký SQLite WAL (`synchronous = FULL`) trước khi chạy lệnh ADB, không tự thử lại mù khi tuột cáp, cho phép khôi phục app hệ thống đã gỡ hoặc hoàn tác nhanh (`Ctrl+H`).
- **Riêng tư ngoại tuyến & Sạch bản quyền:** Không telemetry, không tài khoản đám mây, tích hợp sẵn từ điển clean-room `Apache-2.0` (`412` mẫu) và hỗ trợ tùy chọn tải thêm từ điển cộng đồng **UAD-NG** (`GPL-3.0`) cách ly hoàn toàn.

---

## Tính năng chính

### Quản lý Ứng dụng (`Ứng dụng`)
- **Bảng ảo hóa & Trích xuất từng phần APK lớn** (`@tanstack/react-virtual`): tự đọc tên hiển thị thật và biểu tượng `.png`/`.webp` ngay cả với APK nặng `100–300+ MiB` qua luồng `unzip -p` an toàn mà không cần tải toàn bộ APK, hiển thị qua giao thức nội bộ `appdock-icon://` kèm bộ nhớ đệm SQLite LRU (`50 MiB / 1.000 icon`).
- **Tìm kiếm tiếng Việt không dấu (`Ctrl+K`) & Cây lọc nhanh:** Hỗ trợ đầy đủ phím tắt toàn cục (`Ctrl+1/2/3`, `Ctrl+I`, `Ctrl+H`, `Ctrl+\`, `Ctrl+R`) tương thích bộ gõ tiếng Việt, gồm 3 mục xem nhanh (`Tất cả`, `Màn hình chính`, `Nên dọn`), lọc theo Loại ứng dụng, Trạng thái, Phân loại an toàn kèm nút **Đặt lại** nhanh, và tự hiện popup **Bộ lọc** khi thu gọn cây bên trái hoặc cửa sổ nhỏ (`< 900px`).
- **Checkbox Chọn tất cả 3 trạng thái & Thanh thao tác nổi:** Chọn nhanh toàn bộ ứng dụng đang hiển thị trong khi **tự động bỏ qua** ứng dụng Được bảo vệ và Không an toàn; bấm lại một lần để bỏ chọn toàn bộ.
- **Bảng chi tiết 2 tab (`Tổng quan` & `Quyền & Dữ liệu`):** Giải thích chức năng dễ hiểu, nguồn cài đặt, dung lượng APK/dữ liệu, **nhận diện chế độ Nghỉ sâu Samsung (`enabled=4`)** kèm nút mở nhanh Cài đặt app trên máy, **Phân tích phụ thuộc & liên kết** (`Xác nhận` / `Tiềm ẩn` / `Chưa rõ` — không coi `sharedUserId` là phụ thuộc trực tiếp), **Giới hạn hoạt động (`Nhẹ` / `Vừa` / `Tối đa`)** lưu chính xác baseline trước khi áp dụng để **Khôi phục bình thường** không mất cấu hình gốc, **Xóa bộ nhớ tạm** (Android 13+, timeout 120s), **Xóa dữ liệu** (có xác nhận bắt buộc, timeout 120s), nút **Cài đặt bị hạn chế** độc lập (Android 13+ kèm cảnh báo bảo mật), **Chặn chạy ngầm**, bật/tắt **Quyền truy cập**, cùng 4 nút thao tác độc lập **Mở**, **Buộc dừng**, **Xuất APK** và **Cài đặt máy**.
- **Cài đặt APK & Kéo-thả có kiểm tra trùng trước khi đẩy file:** Chọn hoặc kéo thả tệp `.apk`, nhiều tệp `.apk`, `.apks`, `.xapk`, `.apkm` vào cửa sổ — kiểm tra chống Zip-Slip, ZIP-bomb và đọc sẵn phiên bản cục bộ trước khi gửi qua ADB; app chưa cài sẽ cài ngay, còn app đã có sẽ mở hộp thoại so sánh phiên bản (**Cập nhật** / **Cài lại** / cảnh báo **Hạ phiên bản** kèm cờ `-d`).
- **Phát hiện app bị bật lại sau cập nhật (OTA Guard) & Vòng đời Pre/Post-OTA:** Cảnh báo khi bản cập nhật hệ thống âm thầm bật lại ứng dụng bạn từng tắt, hỗ trợ chụp **Pre-OTA Checkpoint** để khôi phục tạm trước khi cập nhật và kiểm duyệt lại **Post-OTA Re-apply** qua một sealed plan hoàn toàn mới từ `SafetyEngine`.

### Khôi phục & Hoàn tác (`Ctrl+H`)
- **App hệ thống đã gỡ:** Khôi phục từng ứng dụng hoặc toàn bộ ứng dụng hệ thống đã gỡ cho hồ sơ hiện tại.
- **Smart Rollback & Tìm gói gây lỗi (Binary Search):** Khoanh vùng thủ phạm trong đợt thao tác nhiều ứng dụng bằng phiên tìm kiếm nhị phân lưu trong SQLite WAL; hỗ trợ nhiều thủ phạm, lỗi chập chờn/`Inconclusive`, tạm dừng/tiếp tục (`cancel`/`resume`), và luôn yêu cầu xác nhận trước khi tắt lại các gói vô can.
- **Hoàn tác gần đây & Thông báo rõ ràng khi hãng khóa:** Xem lại và hoàn tác các thao tác hàng loạt trước đó dựa trên nhật ký SQLite WAL, kèm hộp thoại kết quả song ngữ dễ hiểu (phân loại rõ `Hãng khóa` / `Chưa xác nhận` / `Đã thay đổi`) và mục *Xem chi tiết kỹ thuật* ẩn gọn tùy chọn.

### Công cụ Hệ thống (`Hệ thống`)
- **Kiểm tra máy chậm & Dọn nhanh (Smart Lag Doctor), Trợ lý ROM & Đa hồ sơ:** Tự động quét app cài sẵn đang ngốn RAM (kèm checkbox chọn tất cả 3 trạng thái), app nghi quảng cáo ẩn và app chạy nền nặng — hiển thị mức chênh lệch thực tế **Trước → Sau** về RAM trống và số tác vụ nền — đi kèm **Trợ lý ROM (`OEM Smart Assistant`)** và **Kiểm tra Đa hồ sơ (`Multi-Profile Audit`)** giữ nguyên ranh giới từng `user_id`.
- **Kiểm tra ổn định sau dọn dẹp (`Post-Debloat Health Check`):** Tách bạch trạng thái bật/tắt của gói với khả năng hoạt động thực tế (Launcher, Bàn phím, WebView, Trình cài APK, DownloadManager, Điện thoại/SMS, Trình duyệt, TV), gắn nhãn `Chưa rõ` / `Không áp dụng` cho các hạng mục chưa thể kiểm chứng qua ADB (như thông báo đẩy FCM).
- **Trình hướng dẫn đổi Launcher Android TV:** Quy trình 4 bước kiểm tra Launcher thay thế đang bật và đã là `Active Home` kèm xác minh bảo vệ TV trước khi cho phép tạo Dry-Run `Tắt` launcher gốc.
- **Theo dõi & Bắt ứng dụng gây quảng cáo nổi:** Chạy bộ canh quảng cáo trực tiếp hoặc chụp nhanh ứng dụng đang chiếm màn hình / lớp phủ `APPLICATION_OVERLAY`, sau đó nhảy thẳng sang chi tiết để xử lý.
- **Sức khỏe máy & Ứng dụng ngốn RAM nhất:** Xem Pin (%, nhiệt độ, điện áp), RAM, Bộ nhớ `/data`, CPU ABI, độ phân giải màn hình và danh sách tiến trình từ `dumpsys meminfo` kèm nút **Buộc dừng** / **Chặn ngầm** an toàn.
- **Tinh chỉnh nhanh có kiểm duyệt:** **Private DNS** chặn quảng cáo toàn máy (`AdGuard DNS`, `Cloudflare`, `Quad9`, máy chủ riêng), **Tốc độ hiệu ứng** (`0.5× Nhanh hơn`, `1× Mặc định`, `0× Tắt`), và nút **Khởi động lại** an toàn.

### Cài đặt & Kết nối (`Cài đặt`)
- **Hỗ trợ đa thiết bị Android:** Tự động nhận diện **Điện thoại Android**, **Máy tính bảng (Tablet)**, **Android TV**, **Google TV** và **Android TV Box** dựa trên thuộc tính hệ thống, tính năng phần cứng và launcher (fallback `Chưa xác định` khi thiếu bằng chứng); hỗ trợ quét & mở ứng dụng đồng thời `LAUNCHER` và `LEANBACK_LAUNCHER`, mở rộng TV Safety Engine (bảo vệ TV Settings, remote Bluetooth, TV Input Framework / HDMI, Setup Wizard, Google Play Services), bổ sung danh mục TV `Apache-2.0` (Sony, TCL, Xiaomi TV / Mi Box, Chromecast with Google TV, Nvidia Shield, Philips Android TV, TV Box phổ biến) và giao diện thích ứng năng lực (Nguồn điện trực tiếp vs. Pin, Private DNS).
- **Chung & An toàn:** Chủ đề `Hệ thống` / `Sáng` / `Tối`, bộ chữ **IBM Plex** ngoại tuyến kèm tùy chỉnh **Cỡ chữ** (`Chuẩn` / `Vừa lớn` / `Lớn`), ngôn ngữ **Tiếng Việt / English**, chuyển đổi **Chế độ An toàn** (ưu tiên Tắt app hệ thống để dễ bật lại) và **Chế độ Chuyên gia** (vẫn giữ khóa cứng các thành phần lõi).
- **USB, Wi-Fi & Ghép đôi mã QR:** Tự động gộp trùng thiết bị USB + Wi-Fi theo `ro.serialno`, tự nhận cắm/rút nóng (`track-devices-l`), hỗ trợ đa hồ sơ Android, kết nối TCP/IP qua cổng `5555` hoặc cổng tùy chỉnh bất kỳ, quét thiết bị Wi-Fi (mDNS), ghép đôi mã 6 số và **Ghép đôi bằng mã QR** (cho thiết bị có camera hỗ trợ Android 11+).
- **Mô tả ứng dụng:** Giải thích chức năng và gắn nhãn an toàn cho từng app (`412` mẫu nền + `43` mẫu Android TV / Google TV chuẩn `Apache-2.0` + tùy chọn tải thêm **UAD-NG** `GPL-3.0` hơn `5.400` mẫu). Chỉ dùng để tra cứu — không bao giờ tự tắt hay gỡ app.
- **Kiểm tra cập nhật theo yêu cầu:** Chỉ kiểm tra GitHub Releases khi người dùng nhấn nút, không tự tải hay tự chạy tệp cài đặt.

> **Lưu ý phạm vi & an toàn**
> - **Không cần root:** Hoạt động hoàn toàn qua Android Debug Bridge (`adb`), không mở khóa bootloader hay can thiệp phân vùng hệ thống.
> - **Không sao lưu dữ liệu trong app:** Gỡ ứng dụng người dùng sẽ xóa vĩnh viễn dữ liệu `/data/data`. Xuất APK chỉ lưu tệp cài đặt.
> - **Trạng thái kiểm chứng phần cứng:** Các luồng cơ bản trên điện thoại Android đến `v1.2.0` đã được kiểm chứng trên phần cứng thật; hỗ trợ **Android TV, Google TV, Android TV Box, Tablet** và bộ tính năng **Intelligent Android Management** (`Tamed Mode`/`Untame`, `Restricted Settings` độc lập, `Dependency Analyzer`, `OEM Smart Assistant`, `Post-Debloat Health Check`, `Smart Rollback / Culprit Bisect`, `Pre-OTA / Post-OTA Re-apply`, `Multi-Profile Audit`, `Android TV Launcher Wizard`) đã vượt qua đầy đủ bài kiểm thử tự động (Rust, Mock ADB & UI tests) nhưng **chưa được kiểm chứng trên thiết bị vật lý thật** (thiết bị OPPO đang cắm chỉ giữ ở trạng thái chưa mutation).
> - **Khác biệt giữa các hãng ROM:** Luôn kiểm tra kỹ bảng **Xem lại thay đổi** trước khi áp dụng.

---

## Cài đặt & Chạy nhanh

### Cách 1 — Bản Portable cho Windows (`v1.3.0`)
1. Tải `AppDock-v1.3.0-windows-x86_64.zip` tại [GitHub Releases](https://github.com/phohoccode/AppDock/releases/tag/v1.3.0) và đối chiếu mã băm `SHA256SUMS.txt`.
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

AppDock gồm **8 crate Rust độc lập** kết hợp giao diện React 19 + TypeScript + Tailwind CSS v4 (`ui/`). Giao diện frontend được xem là không tin cậy: mọi kế hoạch thực thi được niêm phong trong Rust và `appdock-desktop` chỉ mở đúng **54 lệnh IPC có kiểm tra kiểu dữ liệu** (không cấp quyền đọc/ghi file, shell hay HTTP tùy ý cho JS).

```mermaid
flowchart TB
    UI["ui/<br/>(React 19 + TS + Tailwind v4 + Zustand)"]
    DESK["appdock-desktop<br/>(Tauri v2 Host · 54 Lệnh IPC · appdock-icon://)"]
    CLI["appdock-cli<br/>(CLI đi kèm)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Khôi phục, Chẩn đoán, Cài/Xuất APK)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Bảo vệ động, ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(Phân loại 6 mức, Từ điển sạch, UAD-NG cách ly)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL, Nhật ký, Cache Icon LRU)"]
    ANDROID["appdock-android<br/>(Nhận diện máy, Đa hồ sơ, Quét 5 trạng thái, Pin/RAM/Lớp phủ)"]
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
| **Windows 10 / 11 (`x86_64`)** | Hỗ trợ (Edge WebView2) | Hỗ trợ | **Đã xác minh** — đóng gói ZIP portable qua GitHub Actions, bộ test Rust + UI, kiểm thử thực tế trên OPPO Reno6 5G & OPPO A3x |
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
