# AppDock — Automated & Real-Device Test Matrix

> **Tài liệu số 11** trong bộ tài liệu lập kế hoạch AppDock.  
> Phạm vi: Chiến lược kiểm thử tự động (CI không cần điện thoại thật) và ma trận kiểm thử trên thiết bị Android thật theo OEM, Android SDK, Multi-User và kịch bản lỗi thực tế.

---

## 1. Automated Test Suite (Chạy bắt buộc trên mọi PR trong CI)

### 1.1. Unit Tests & Property/Fuzz Tests

| Crate | Hạng mục kiểm thử bắt buộc | Ví dụ case trọng yếu |
|---|---|---|
| `appdock-adb` | Protocol framing & parser | `parse_devices_l` (USB, Wi-Fi IP:port, `_adb-tls-connect`, unauthorized, offline); `shell,v2` multi-chunk stdout/stderr/exit_code decoding; `sync:STAT`/`STA2`, `sync:SEND`/`RECV` chunk boundaries; `host:track-devices-l` stream updates; rejection of malformed hex lengths (> cap). |
| `appdock-android` | `PackageId` sanitization & Parsers | `PackageId::parse` chặn mọi chuỗi shell injection (`; rm -rf`, `$(id)`, khoảng trắng, Unicode, rỗng, `com..a`), chấp nhận `"android"` và tên gói hợp lệ; `parse_users` xử lý tên user có dấu `:` và khoảng trắng; `parse_package_scan` phân loại chính xác 5 trạng thái (`User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`); `parse_dumpsys_package` trên fixture thực tế từ Samsung/Xiaomi/Pixel/AOSP (kể cả output có `\r\r\n` và byte non-UTF8); mapping mã lỗi OEM (`DELETE_FAILED_USER_RESTRICTED`, `DELETE_FAILED_DEVICE_POLICY_MANAGER`, `Failure [-1000]`). |
| `appdock-safety` | **Safety Invariant Verification Suite** | Chứng minh bằng test mọi invariant S1–S10: (1) Hard blocklist không thể bị vượt qua kể cả ở `Expert Mode` hay khi nạp profile/feed độc hại; (2) Dynamic protection chặn gỡ khi batch chọn xóa *tất cả* launcher hoặc *tất cả* IME cùng lúc; (3) Chặn Active WebView provider duy nhất; (4) Chặn Device Owner / Profile Owner; (5) Fail-closed khi dynamic probe lỗi; (6) `Unknown` không bao giờ trả về `Recommended`; (7) `Safe Mode` luôn chuyển System App sang `Disable` trước; (8) Từ chối plan nếu `physical_serial` đổi giữa chừng. |
| `appdock-classify` | Layered Rule Engine & Case-Sensitivity | Kiểm tra thứ tự ưu tiên Layer 1 > 2 > 3 > 4 > 5; đối chiếu độ đặc hiệu `(OEM+ROM+SDK) > (OEM+SDK) > OEM > Global`; kiểm tra xung đột chọn mức rủi ro cao hơn; kiểm tra case-sensitive (`uceShimService` ≠ `uceshimservice`); kiểm tra `dependencies`/`needed_by` warning; kiểm tra cập nhật catalog hỏng không ghi đè cache tốt. |
| `appdock-store` | SQLite WAL Journal & Atomic FS | Ghi journal từng trạng thái (`Pending → Executing → Committed / Interrupted`); giả lập crash (đóng kết nối đột ngột sau `Executing`) và xác nhận Recovery Engine phát hiện đúng tác vụ `Interrupted`; kiểm tra `atomic_write_file` trên Windows khi file đích đang tồn tại; kiểm tra cache invalidation khi `version_code` thay đổi. |

### 1.2. Mock ADB TCP Server Integration Tests (`appdock-core`)
Sử dụng `tokio::net::TcpListener` giả lập hoàn chỉnh máy chủ ADB smart-socket (`127.0.0.1:<ephemeral_port>`) — kế thừa kỹ thuật đã kiểm chứng trong `iDock`:
1. **End-to-End Dry-Run & Apply Flow**: Quét thiết bị giả lập → chạy dynamic probes → tạo snapshot → build `ValidatedExecutionPlan` → thực thi batch → xác nhận **chỉ gọi delta refresh** (kiểm đếm chính xác số round-trip ADB để chống regression!).
2. **Mid-Batch Disconnect Simulation**: Mock ADB chủ động đóng TCP socket ở giữa gói thứ 3/5 → xác nhận `BatchExecutor` dừng ngay lập tức, journal ghi đúng trạng thái (`1,2=Committed`, `3=Interrupted`, `4,5=Pending`) → kết nối lại mock ADB với cùng `physical_serial` → kiểm tra cả 2 luồng **Resume** và **Rollback**.
3. **Device Swap Attack Simulation**: Mock ADB trả `ro.serialno` khác ở bước kiểm tra giữa chừng → xác nhận `BatchExecutor` **ABORT ngay lập tức** không gửi lệnh `pm` lên sai thiết bị!
4. **Cross-User Drift Detection**: Mock ADB thay đổi trạng thái gói trên User 10 khi thao tác User 0 → xác nhận journal ghi `cross_user_note` và phát cảnh báo UI.
5. **Cancellation Responsiveness**: Hủy `CancellationToken` giữa lúc tải 500 icon hoặc chạy batch dài → tác vụ kết thúc sạch trong thời gian ngắn, không leak Tokio task.
6. **APK Split Install & Abandon on Failure**: Giả lập lỗi giữa chừng `install-write` → xác nhận AppDock tự động gọi `pm install-abandon <session_id>` và dọn file tạm `/data/local/tmp/appdock_stage_*`.

### 1.3. License & Static Analysis Gates (CI)
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings` (cấm `unwrap_used` ở code production, cấm `undocumented_unsafe_blocks`).
- `cargo deny check licenses bans advisories` (chặn tự động mọi crate GPL/LGPL/AGPL).
- Kiểm thử build đa nền tảng trên GitHub Actions: `windows-latest` (chính), `ubuntu-latest`, `macos-latest`.

---

## 2. Real-Device Test Matrix (Kiểm thử thiết bị thật trước Release)

Do hành vi `pm`, `dumpsys`, Knox, MIUI Security và OPlus thay đổi rất mạnh giữa các hãng điện thoại, mọi bản release lớn phải chạy qua ma trận kiểm thử thực tế tối thiểu sau:

### 2.1. Ma trận Thiết bị / OEM / Android SDK

| Nhóm thiết bị | ROM / OEM | Android SDK mục tiêu | Trọng tâm kiểm thử đặc thù |
|---|---|---|---|
| **Google Pixel / AOSP Emulator** | Stock Android / Pixel UI | SDK 28 (Android 9), SDK 31 (Android 12), SDK 34–36 (Android 14–16) | Đường chuẩn AOSP, Wireless Debugging TLS Android 11+, `shell,v2`, Private Space (Android 15+), `cmd role`. |
| **Samsung Galaxy** | One UI (5 / 6 / 7) | SDK 33–35 | Chính sách Samsung Knox (`DELETE_FAILED_USER_RESTRICTED`), Dual Messenger (User 95/999), Secure Folder (protected user), `UpdatedSystem` apps (Bixby, Samsung Internet, One UI Home). |
| **Xiaomi / Redmi / POCO** | MIUI 14 / HyperOS | SDK 31–35 | Chặn `INSTALL_FAILED_USER_RESTRICTED`, bảo vệ cứng `com.miui.securitycenter`, Second Space / Dual Apps (User 999), hành vi tự khôi phục chéo user. |
| **OPPO / OnePlus / Realme** | ColorOS / OxygenOS / RealmeUI | SDK 31–35 | Gói OPlus chặn gỡ (`Failure [-1000]`), fallback sang Disable và thông báo rõ ràng không treo app. |
| **Thiết bị có Work Profile (MDM/TestDPC)** | Bất kỳ OEM | SDK 30+ | Xác minh tách biệt User 0 vs User 10 (Work Profile), Dynamic Protection khóa cứng Profile Owner, `DELETE_FAILED_DEVICE_POLICY_MANAGER`. |

### 2.2. Danh sách Kịch bản Kiểm thử Thiết bị Thật (Manual / Semi-Automated Checklist)

| ID | Kịch bản | Kết quả mong đợi bắt buộc |
|---|---|---|
| **RD-01** | Cắm song song **2 máy Android** (1 USB + 1 Wireless ADB) và **1 máy cắm cả USB lẫn Wi-Fi cùng lúc** | Máy cắm cả USB+Wi-Fi chỉ hiện **1 thiết bị** (`physical_serial` deduplication); thao tác trên máy A không ảnh hưởng máy B. |
| **RD-02** | Đang mở `scrcpy` / `iDock` hoặc `adb logcat` ở terminal khác, mở và đóng AppDock | AppDock dùng chung `127.0.0.1:5037`, **không làm ngắt** phiên `scrcpy`/`logcat` đang chạy. |
| **RD-03** | Cố tình chọn gỡ Active Launcher, Active Keyboard (IME), Active WebView trên máy thật (cả Safe & Expert Mode) | Safety Engine **chặn cứng** ở Dry-Run Preview với lý do đúng tên gói đang hoạt động trên máy. |
| **RD-04** | Disable → Verify → Enable 1 gói `System` (ví dụ `com.android.egg` hoặc app bloat an toàn) | Chỉ cập nhật delta gói đó, trạng thái khớp 100% với `pm list packages -d`, Recovery History ghi đủ lệnh & thời gian. |
| **RD-05** | Gỡ bản cập nhật vs Gỡ hẳn cho user một gói `UpdatedSystem` → Khôi phục qua Recovery Center | Phân biệt đúng `UpdatedSystem`; sau khi gỡ cho user, hiện trong `Uninstalled-for-User`; bấm Restore khôi phục về `Enabled` thành công. |
| **RD-06** | Rút cáp USB đột ngột khi đang chạy batch 10 gói | Batch dừng sạch, UI không crash/freeze; cắm lại cáp → Recovery Center phát hiện `Interrupted`, cho phép Resume hoặc Rollback chuẩn xác. |
| **RD-07** | Trích xuất (Pull) 1 ứng dụng Split APK (nhiều file config split) → Gỡ trên máy → Cài lại từ file `.apks` vừa trích xuất | Ứng dụng cài lại thành công, khởi chạy bình thường. |
| **RD-08** | Kiểm thử Wireless Debugging Android 11+ (mDNS auto-discover + Pairing 6 số + kết nối lại sau khi bật/tắt Wi-Fi) | Không tự bật `tcpip:5555` ngầm; ghép đôi và kết nối ổn định; thông báo rõ nếu port động đổi. |
| **RD-09** | Tạo Snapshot trước debloat → thực hiện debloat 5 gói → mở Snapshot Diff → khôi phục toàn bộ | 5 gói hệ thống trở về đúng trạng thái trước snapshot; cảnh báo trung thực nếu trong đó có gói User app không tự cài lại được mà không có APK. |
| **RD-10** | Cuộn nhanh danh sách >300 gói trên Windows (kèm tìm kiếm và lọc liên tục khi đang lazy-load icon) | Không giật lag, không lỗi font tiếng Việt, không rò rỉ bộ nhớ/VRAM, không nháy cửa sổ console `cmd.exe`. |
