# AppDock — Competitor Analysis & License Compliance

> **Hợp nhất Tài liệu số 2 (`COMPETITOR_ANALYSIS.md`) & Tài liệu số 5 (`LICENSE_COMPLIANCE.md`)**.  
> Mọi nhận định bên dưới đều dựa trên kiểm tra trực tiếp mã nguồn tại `D:\Project\iDock` và 4 repository GitHub tham chiếu (trạng thái kiểm tra ngày 2026-12-28).

---

## Phần A: Phân tích nguồn tham khảo & Đối thủ cạnh tranh

### 1. Tổng quan so sánh dựa trên mã nguồn thực tế

| Dự án | Ngôn ngữ & GUI | Giấy phép (SPDX) | Cách giao tiếp ADB | Phạm vi quản lý gói | Điểm mạnh chính | Hạn chế cốt lõi |
|---|---|---|---|---|---|---|
| **iDock** (`D:\Project\iDock`, v0.7.1) | Rust (2021) + `egui 0.31` / `wgpu` | **MIT OR Apache-2.0** | Pure-Rust ADB smart-socket (`127.0.0.1:5037`, `tokio`) | Không quản lý package (chỉ mirroring/input/wireless) | `AdbClient` thuần Rust rất sạch (`adb.rs`, 548 dòng); tách `physical_serial` vs `transport_serial` (`device.rs`); mDNS Wireless Debugging (`wireless.rs`); `atomic_write_file` (`platform_paths.rs`); không kill ADB server. | Thiếu `sync:RECV`, `shell,v2`, `host:track-devices`, streaming install, per-command timeout/cancellation (`ADB_CMD_TIMEOUT` cố định 5s). |
| **FierraCodes/rust-adbtools** (`rusty-adb`, v0.1.0) | Rust (2024) + `eframe 0.36.2` (`egui`) | **MIT** | Spawn `adb` CLI subprocess (`std::process::Command`) | User + System + Disabled + Removed | Đơn giản, single-binary; dùng `egui::ScrollArea::show_rows` ảo hóa; tích hợp `apk-info` (Apache-2.0) trích icon; không nhúng GPL `uad_lists.json` mà tải runtime + fallback MIT 113 gói. | Hardcode `--user 0` (và quên `--user` ở `pm enable`/`install-existing`); không có Safety Engine hay dynamic protection; pull nguyên `base.apk` + density splits chỉ để lấy icon (không hỗ trợ Adaptive/Vector icon); quét lại toàn bộ package sau mỗi bulk action; không validate `PackageId` trước khi format lệnh shell; không có snapshot/rollback/journal; trộn cả `scrcpy` + webcam Linux. |
| **UAD-ng** (`Universal-Debloater-Alliance/universal-android-debloater-next-generation`, v1.3.1) | Rust (2024) Workspace (`uad-core`, `uad-gui`, `uad-cli`) + `iced 0.14.0` | **GPL-3.0** | Spawn `adb` CLI subprocess (có issue #700 chuyển sang `adb_client`) | **Chỉ system packages** (`pm list packages -s`) | Workspace sạch; có `PackageId::new()` chặn shell injection; phát hiện OEM cross-user restoration/uninstall (`sync.rs`); xử lý khác biệt SDK 19–22 vs ≥23; thông báo lỗi thân thiện cho Knox/MDM (`DELETE_FAILED_USER_RESTRICTED`, `DELETE_FAILED_DEVICE_POLICY_MANAGER`); cơ sở dữ liệu cộng đồng `uad_lists.json` 5.417 mục. | Chỉ quản lý app hệ thống; không có tên hiển thị, icon, kích thước, quyền, cài/trích APK; không có hard blocklist hay dynamic protection (Launcher/IME/WebView); `get_package_state` chạy tới 3 lệnh `pm list packages` cho mỗi package; không có transaction journal; `uad_lists.json` thiếu metadata hãng/SDK/ROM (4.267 mục gộp chung `list: "Oem"`), đồ thị phụ thuộc rất thưa (`dependencies`: 43/5.417, `neededBy`: 27/5.417). |
| **UAD gốc** (`0x192/universal-android-debloater`, v0.5.1) | Rust (2021) single crate + `iced` (git pin) | **GPL-3.0** | Spawn `adb` CLI subprocess | Chỉ system packages | Khởi xướng danh mục `uad_lists.json` và luồng debloat không root. | Ngừng cập nhật từ 08/2024; gọi `env::set_var("ANDROID_SERIAL", ...)` toàn cục (không an toàn đa luồng / không hỗ trợ multi-device song song); dùng `String::from_utf8` dễ lỗi khi OEM trả output non-UTF8; không sanitize tên gói. |
| **samolego/Canta** | Kotlin Multiplatform + Compose Multiplatform (Android/Desktop/Web) | **LGPL-3.0** | Android: Shizuku; Desktop: `dadb` (JVM); Web: `@yume-chan/adb` WebUSB + on-device DEX helper (`app_process`) | User + System + Updated-System + Uninstalled | Kiến trúc `AdbHelper` đẩy DEX helper SHA-256 pinned vào `/data/local/tmp` chạy qua `app_process` giúp đọc chính xác `label`, `apkSize`, `hasSystemUpdate`, và render mọi loại icon (kể cả Adaptive/Vector) thành PNG nhỏ ngay trên máy; phân biệt reset update hệ thống (2 bước `DELETE_SYSTEM_APP`); đa ngôn ngữ phong phú. | Chạy trên JVM/Compose Desktop (không phải Rust native, dung lượng & bộ nhớ cao hơn); phụ thuộc Hidden API reflection trên Android (cần bảo trì khi Android nâng SDK); chưa phải trình quản lý APK/batch kỹ thuật viên đầy đủ với transaction journal; phụ thuộc nguồn UAD-ng cho phân loại. |

---

### 2. Phân tích chi tiết khả năng tái sử dụng từ `D:\Project\iDock`

Kiểm tra trực tiếp `D:\Project\iDock\Cargo.toml` và `crates/idock-android/src/`:
- **Giấy phép**: `MIT OR Apache-2.0` (chủ sở hữu `phohoccode`, cùng tác giả dự án).
- **Quy tắc độc lập**: AppDock **không** dùng `path = "../iDock/..."` và **không** sửa đổi bất kỳ file nào trong `D:\Project\iDock`. Nếu tái sử dụng ý tưởng hoặc đoạn mã, phải sao chép chọn lọc vào crate mới của AppDock, tái cấu trúc tách rời `IdockError`/`IdockConfig`, và giữ nguyên thông báo bản quyền MIT/Apache-2.0 trong `THIRD-PARTY-NOTICES.md`.

| File nguồn trong `iDock` | Đánh giá kỹ thuật | Quyết định cho AppDock |
|---|---|---|
| `crates/idock-android/src/adb.rs` (548 dòng) | Cài đặt giao thức ADB smart-socket (`127.0.0.1:5037`) rất rõ ràng: `discover_adb_binary`, `is_server_running`, `ensure_server_if_installed`, `send_command`, `read_adb_status`, `read_adb_length_prefixed`, `parse_devices_l`, `sync_stat_size`, `sync_send`, `enable_tcpip`, `connect_wifi`, `pair_wireless`, kèm unit test dùng mock `TcpListener`. **Điểm cần mở rộng**: thêm `host:track-devices-l`, `shell,v2` (tách stdout/stderr/exit_code), `sync:RECV`, streaming `sync:SEND` từ file (tránh đọc hết APK lớn vào RAM), timeout cấu hình theo lệnh và `CancellationToken`. | **Tái sử dụng chọn lọc & mở rộng** vào crate `appdock-adb`. |
| `crates/idock-android/src/device.rs` (307 dòng) | Mẫu thiết kế xuất sắc: tách `physical_serial` (`ro.serialno` / `ro.boot.serialno`) khỏi `transport_serial` để chống trùng thiết bị khi cắm cả USB + Wi-Fi; gộp tất cả `getprop` + `dumpsys battery` vào **1 round-trip shell duy nhất**. | **Tái sử dụng mẫu thiết kế & parser** vào `appdock-adb` (bổ sung thêm `ro.product.brand`, `ro.build.fingerprint`, `ro.build.display.id`, `ro.miui.ui.version.name`, `ro.build.version.oneui`, v.v. để nhận diện OEM/ROM). |
| `crates/idock-android/src/wireless.rs` (235 dòng) | Khám phá mDNS `_adb-tls-connect._tcp.local.` và `_adb-tls-pairing._tcp.local.` qua `mdns-sd`, chính sách an toàn không tự bật `tcpip:5555` khi chưa có thao tác người dùng. | **Tái sử dụng chọn lọc** vào `appdock-adb::wireless`. |
| `crates/idock-core/src/platform_paths.rs` (165 dòng) | Đường dẫn độc lập CWD trên Windows/Unix (`var_os` an toàn Unicode) và `atomic_write_file` xử lý đặc thù `rename` trên Windows (temp -> backup -> swap). | **Tái sử dụng chọn lọc** vào `appdock-store::fs`. |
| `crates/idock-window/src/ios_ui/*` & `scrcpy_*` / `idock-video` / `idock-ios` | Chuyên biệt cho mirroring & iOS. | **Không tái sử dụng** (chỉ tham khảo kinh nghiệm cấu hình font tiếng Việt & `egui` theme trên Windows). |

---

### 3. Bằng chứng thực nghiệm từ cơ sở dữ liệu `uad_lists.json` (UAD-ng)

Phân tích trực tiếp file `resources/assets/uad_lists.json` tải từ nhánh `main` của `UAD-ng` (kích thước `1.641.618 bytes` ≈ `1.57 MiB`):
- **Tổng số mục**: `5.417` package.
- **Phân bố theo `removal`**:
  - `Recommended`: `3.013`
  - `Advanced`: `1.180`
  - `Expert`: `925`
  - `Unsafe`: `299`
  - *(Không có mức `Optional` và không có mục `Unknown` tường minh).*
- **Phân bố theo `list`**: `Oem` (`4.267`), `Misc` (`435`), `Aosp` (`275`), `Carrier` (`254`), `Google` (`186`).
- **Độ phủ đồ thị phụ thuộc & nhãn**:
  - Có `dependencies`: chỉ `43 / 5.417` (`0.79%`)
  - Có `neededBy`: chỉ `27 / 5.417` (`0.50%`)
  - Có `labels`: chỉ `3 / 5.417` (`0.06%`)
- **Edge case thực tế phát hiện được**: File chứa hai key chỉ khác chữ hoa/thường: `com.qualcomm.qti.uceShimService` và `com.qualcomm.qti.uceshimservice`. Do đó mọi cấu trúc tra cứu (Rust `HashMap`/`BTreeMap`, SQLite `TEXT COLLATE BINARY`) của AppDock **bắt buộc phân biệt hoa/thường (case-sensitive)**.

---

## Phần B: Phân tích Tuân thủ Giấy phép (License Compliance)

### 1. Ma trận tương thích giấy phép nguồn tham khảo

| Thành phần nguồn | Giấy phép | Nếu AppDock dùng **MIT OR Apache-2.0** (Khuyến nghị) | Nếu AppDock dùng **GPL-3.0** |
|---|---|---|---|
| Mã nguồn từ `iDock` (`adb.rs`, `device.rs`, `wireless.rs`, `platform_paths.rs`) | `MIT OR Apache-2.0` | **Tương thích hoàn toàn**. Giữ nguyên copyright notice & license text. | **Tương thích** (MIT/Apache-2.0 tương thích một chiều vào GPL-3.0). |
| Mã nguồn chọn lọc từ `FierraCodes/rust-adbtools` (nếu tham khảo logic nhỏ như icon score heuristic) | `MIT` | **Tương thích hoàn toàn**. Giữ nguyên MIT notice trong `THIRD-PARTY-NOTICES.md`. *(Lưu ý: chỉ tái sử dụng phần mã thực sự thuộc MIT, không sao chép dữ liệu copyleft).* | **Tương thích**. |
| Mã nguồn từ `UAD-ng` và `0x192/UAD` | `GPL-3.0` | **CẤM SAO CHÉP MÃ NGUỒN**. Chỉ được học kiến thức kỹ thuật/giao thức Android công khai (lệnh `pm`, mã lỗi Android OEM) và tự viết mới hoàn toàn (clean-room). | Tương thích (nhưng dự án đã chốt không fork và cần tự chủ kiến trúc). |
| Mã nguồn từ `samolego/Canta` | `LGPL-3.0` | **CẤM SAO CHÉP MÃ NGUỒN** (liên kết tĩnh vào Rust binary không thỏa điều kiện relink của LGPL-3.0). Chỉ tham khảo ý tưởng kiến trúc công khai (`app_process` DEX helper qua Android SDK công khai). | Có thể chuyển đổi lên GPL-3.0 theo mục 3 LGPL-3.0, nhưng vẫn không nên copy vì khác ngôn ngữ (Kotlin vs Rust). |
| File `resources/assets/uad_lists.json` của UAD-ng | **GPL-3.0** (nằm trong repo GPL-3.0 không có giấy phép dữ liệu riêng) | **KHÔNG ĐƯỢC NHÚNG (bundle/include_str!)** vào repo hay binary AppDock. Chỉ được phép để người dùng **tùy chọn nhập/đăng ký (runtime import / external feed)** từ URL công khai hoặc file cục bộ vào thư mục cache người dùng, tách biệt hoàn toàn với phân phối nhị phân của AppDock. | Có thể phân phối kèm theo điều kiện GPL-3.0. |
| Repo `Universal-Debloater-Alliance/universal-android-preinstalled-lists` | **LGPL-3.0** (hiện mới ở giai đoạn WIP, chưa có file dữ liệu) | Theo dõi tiến độ; vẫn nên tải như external data feed độc lập thay vì nhúng cứng vào binary MIT/Apache-2.0. | Tương thích. |

### 2. Kiến nghị giấy phép cho AppDock

> [!IMPORTANT]
> **Khuyến nghị giấy phép dự án AppDock**:
> - **Mã nguồn AppDock**: Dual-license **`MIT OR Apache-2.0`** (đồng bộ chuẩn hệ sinh thái Rust và `iDock`, tối đa hóa khả năng tái sử dụng nội bộ và đóng góp cộng đồng, không dính ràng buộc copyleft lan truyền).
> - **Cơ sở dữ liệu phân loại mặc định của AppDock (`appdock-catalog`)**: Tự biên soạn sạch (clean-room) từ tài liệu AOSP/OEM công khai, phát hành dưới **`Apache-2.0`** hoặc **`CC-BY-4.0`** (chứa hard safety blocklist + các gói OEM/Google/AOSP phổ biến có cấu trúc OEM/SDK/ROM rõ ràng).
> - **Tích hợp danh mục cộng đồng (UAD-ng, v.v.)**: Thiết kế **External Catalog Adapter** cho phép người dùng chủ động bật/tải về tại runtime (ví dụ UAD-ng `uad_lists.json` hiển thị rõ nguồn, URL và giấy phép GPL-3.0 của nguồn dữ liệu). Không chứa bản sao `uad_lists.json` trong git repo hay installer của AppDock.

### 3. Quy trình kiểm soát tuân thủ tự động (CI Gate)

1. Bắt buộc chạy `cargo-deny` (`deny.toml`) trên mọi PR để kiểm tra giấy phép toàn bộ dependency tree:
   - **Cho phép**: `MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`, `CC0-1.0`, `MPL-2.0` (chỉ dạng crate thư viện độc lập, xem xét kỹ).
   - **Từ chối tự động**: `GPL-2.0`, `GPL-3.0`, `AGPL-3.0`, `LGPL-2.1`, `LGPL-3.0` (cho Rust crate link tĩnh), `BSL`, `SSPL`, giấy phép thương mại (như Slint commercial/GPL).
2. Tự động sinh file `THIRD-PARTY-NOTICES.txt` khi đóng gói release (tương tự thực hành tốt của `iDock`).
3. Quy tắc đóng góp (CONTRIBUTING): Mọi PR bổ sung luật vào `appdock-catalog` bắt buộc xác nhận tác giả tự viết mô tả, không copy-paste mô tả từ `uad_lists.json` (GPL-3.0).
