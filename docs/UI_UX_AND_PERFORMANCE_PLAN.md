# AppDock — UI/UX Design Plan & Performance Plan

> **Hợp nhất Tài liệu số 9 (`UI_UX_DESIGN_PLAN.md`) & Tài liệu số 10 (`PERFORMANCE_PLAN.md`)**.

---

## Phần A: Kế hoạch Thiết kế UI/UX

### 1. Triết lý UX: "Safe by Default, Transparent for Technicians"

AppDock phục vụ đồng thời **người dùng phổ thông** và **kỹ thuật viên**, giải quyết xung đột UX bằng mô hình **2 chế độ tường minh (Safe Mode / Expert Mode)** và **Progressive Disclosure**:

- **Safe Mode (Mặc định)**:
  - Mặc định hành động với System App là **Disable** (có thể đảo ngược ngay lập tức, không mất dữ liệu app).
  - Bộ lọc Debloat mặc định hiển thị `Recommended` và `Optional`; gói `Expert` và `Unsafe` bị khóa chọn.
  - Tự động bật tùy chọn tạo **Package State Snapshot** trước mỗi thao tác hàng loạt.
  - Giải thích rõ ràng bằng tiếng Việt/Anh dễ hiểu, tránh thuật ngữ ADB thô trên màn hình chính.
- **Expert Mode (Bật qua công tắc có xác nhận rõ ràng)**:
  - Mở khóa chọn nhóm `Advanced` / `Expert` và chuyển hành động sang `Uninstall for User` / `Uninstall System Update`.
  - Hiển thị đầy đủ lệnh ADB dự kiến chạy trong **Dry-Run Preview**, mã `pkgFlags`, `apk_paths`, `uid`, `installerPackageName`, và nút xuất script cứu hộ.
  - **Lưu ý**: Ngay cả trong `Expert Mode`, **Hard Blocklist** và **Dynamic Protection (Launcher/IME/WebView/Device Owner)** vẫn khóa cứng không thể vượt qua.

### 2. Bố cục ứng dụng (Desktop Layout)

```text
+---------------------------------------------------------------------------------------------------+
| [AppDock]  [Device Selector: Pixel 9 (USB · R58M...)]  [User: User 0 (Owner)]  [Safe Mode v] [?] |
+------------------+-------------------------------------------------------+------------------------+
|  Navigation      |  Toolbar: [Search...] [Filter Chips] [Batch Bar]      |  Package Inspector     |
|                  |  [All | User | System | Updated | Disabled | Removed] |  (Collapsible Right)   |
|  * Applications  |  [Tier: Rec | Opt | Adv | Exp | Unsafe | Unknown]     |                        |
|  * Debloat       +-------------------------------------------------------+  [Icon 48px] App Name  |
|  * Install APK   |  [x] | App / Package ID    | Origin  | State | Tier   |  com.example.pkg       |
|  * Recovery      |  ----+---------------------+---------+-------+------- |  v12.4 (48.2 MB APK)   |
|  * History       |  [ ] | [i] Bixby Voice     | System  | Enab  | [Rec]  |                        |
|  * Devices/Wi-Fi |  [ ] | [i] SystemUI [LOCK] | System  | Enab  | [SAFE] |  [Safety Card]         |
|  * Settings      |  ... (Virtualized ScrollArea::show_rows) ...          |  Classification + Why  |
|                  |                                                       |  Dependencies/NeededBy |
|  --------------- |                                                       |                        |
|  [Active Tasks]  |                                                       |  [Quick Actions]       |
|  Progress / Stop |                                                       |  Launch | Stop | Pull  |
+------------------+-------------------------------------------------------+------------------------+
| Status Bar: ADB 127.0.0.1:5037 (Connected · External Server) | 342 pkgs | Catalog v1 (Offline)    |
+---------------------------------------------------------------------------------------------------+
```

### 3. Các luồng tương tác trọng yếu

1. **Device & Multi-User Onboarding**:
   - Hiển thị trạng thái rõ cho từng máy: `Ready`, `Unauthorized` (kèm hướng dẫn bấm *Allow USB debugging* trên điện thoại), `Offline`, `USB + Wi-Fi` (gom thành **1 thẻ thiết bị duy nhất** nhờ `physical_serial`, cho phép chuyển transport mượt mà).
   - Bộ chọn **Android User/Profile** đặt ngay trên thanh tiêu đề toàn cục; đổi user sẽ đổi ngữ cảnh toàn bộ bảng package, cảnh báo màu nổi bật khi đang ở Work Profile / Secondary User.
2. **Dry-Run Preview Modal (Bắt buộc trước mọi thay đổi batch / hành động nhạy cảm)**:
   - Hiển thị 3 khối rõ ràng: **(1) Sẽ thực thi (có nút xem từng lệnh ADB)**, **(2) Bị Safety Engine tự động loại bỏ + Lý do**, **(3) Cảnh báo phụ thuộc & Khả năng khôi phục**.
   - Nếu có gói `User` app hoặc `ClearData`: nhấn mạnh banner *"Hành động này xóa dữ liệu không thể hoàn tác bằng Snapshot"* kèm nút tắt nhanh **"Trích xuất APK trước khi gỡ"**.
   - Nút xác nhận chính ghi rõ số lượng và hành động (ví dụ: *"Disable 12 System Packages on Pixel 9 (User 0)"*), không dùng nút chung chung "OK".
3. **Recovery Center & Operation History**:
   - Nếu có phiên bị ngắt giữa chừng (`Interrupted`): hiện banner khẩn cấp ngay đầu cửa sổ với nút **"Kiểm tra & Tiếp tục / Hoàn tác"**.
   - Màn hình Snapshot hiển thị trực quan biểu đồ diff: `+ Installed`, `- Uninstalled`, `~ Disabled/Enabled` so với thiết bị hiện tại.
4. **Hỗ trợ Typography & Accessibility trên Windows**:
   - Nạp font hệ thống Windows hỗ trợ đầy đủ tiếng Việt (`Segoe UI` / `Inter` + fallback `Segoe UI Symbol` / `Lucide Icons`), không vỡ dấu tiếng Việt.
   - Hỗ trợ Dark Mode / Light Mode đồng bộ OS, tỷ lệ DPI Windows (100% / 125% / 150% / 200%), điều hướng bàn phím (`Ctrl+F` tìm kiếm, `Ctrl+A` chọn vùng lọc, `Esc` đóng modal, `Space` tích chọn).

---

## Phần B: Kế hoạch Hiệu năng (Performance Plan)

> **Lưu ý tính trung thực kỹ thuật**: Chưa có mã nguồn thực thi nên tài liệu này định nghĩa **kiến trúc hiệu năng bắt buộc** và **mục tiêu thiết kế (design targets)** sẽ được đo đạc bằng benchmark thực tế từ Phase 2 trở đi; không bịa đặt số liệu đo đạc chưa tồn tại.

### 1. Kiến trúc Không Block UI Thread (Non-Blocking Actor Model)
- **Main UI Thread (`eframe::App::update`)**: Chỉ làm 2 việc: đọc dữ liệu ViewModel sẵn có trong bộ nhớ để vẽ `egui`, và đẩy `CoreCommand` không chặn (`try_send`) sang Tokio runtime.
- **Zero I/O trên UI thread**: Tuyệt đối cấm gọi `std::process::Command`, `TcpStream`, `rusqlite`, `std::fs` hay decode ảnh PNG/WebP trên UI thread.
- **Reactive Repaint**: `egui` không chạy vòng lặp 60 FPS liên tục khi đứng yên; chỉ gọi `ctx.request_repaint()` khi có `CoreEvent` từ background hoặc tương tác chuột/phím (giảm CPU khi idle gần về 0%).

### 2. Bounded Concurrency & Kiểm soát tài nguyên

| Tác vụ nền | Giới hạn song song (Semaphore) | Cơ chế hủy (Cancellation) |
|---|---|---|
| **Device Enrichment & Dynamic Probes** | Tối đa `2` thiết bị đồng thời | Hủy ngay nếu thiết bị ngắt kết nối |
| **Lazy Metadata / `dumpsys` Inspector** | Tối đa `2` luồng ADB trên mỗi thiết bị | Hủy các yêu cầu cũ khi người dùng chọn nhanh sang package khác (debounce ~80–120 ms) |
| **Lazy Icon Extraction (Tầng 1 Pull APK)** | Tối đa `1–2` tác vụ đồng thời, **chỉ xếp hàng các package nằm trong viewport đang hiển thị**, tự bỏ qua APK vượt ngưỡng kích thước tự động (mặc định 30 MB, cho phép bấm tải thủ công) | Hủy toàn bộ hàng đợi icon ngay khi người dùng cuộn nhanh ra khỏi vùng nhìn, đổi bộ lọc, đổi user hoặc đổi thiết bị (`CancellationToken` gắn theo `ViewGeneration`) |
| **Batch Package Mutation** | **Tuần tự (`concurrency = 1`) trên cùng 1 `(physical_serial, user_id)`** để tránh race condition trong `PackageManagerService` và đảm bảo thứ tự journal chính xác; cho phép song song trên các thiết bị vật lý khác nhau | Kiểm tra `CancellationToken` giữa mỗi bước; kết thúc sạch bước đang chạy, đánh dấu các bước còn lại là `Cancelled` |

### 3. Virtualized List & Tối ưu Bộ nhớ
- Danh sách ứng dụng dùng `egui::ScrollArea::vertical().show_rows(ui, row_height, visible_indices.len(), |ui, range| ...)` hoặc `egui_extras::TableBuilder` với chiều cao dòng cố định (`fixed row height`).
- Chỉ cấp phát và vẽ các widget trong `range` đang hiện trên màn hình (độ phức tạp dựng hình `O(visible_rows)` thay vì `O(total_packages)`).
- Bộ lọc tìm kiếm giữ danh sách chỉ số `Vec<usize>` đã lọc sẵn và chỉ tính lại khi chuỗi tìm kiếm, filter chip hoặc danh sách package thay đổi (không `.clone()` toàn bộ `Vec<PackageRecord>` mỗi frame như cách làm chưa tối ưu ở `rust_adbtools_main.rs:459`!).
- **Texture Atlas / Icon LRU Cache trong RAM**: Giới hạn tối đa số lượng `egui::TextureHandle` nạp vào GPU (ví dụ LRU 256 icon, resize chuẩn 64×64 RGBA trước khi upload GPU) để tránh rò rỉ VRAM khi cuộn qua hàng trăm ứng dụng.

### 4. Chiến lược Cache theo Thiết bị & Phiên bản Package
- **Khóa cache bất biến**: `(physical_serial, package_id, version_code, last_update_time)`.
- Lưu metadata (label, kích thước APK, installer, `apk_paths`, hash icon) trong SQLite (`package_cache` table) và file ảnh icon PNG 64×64 trong `%LOCALAPPDATA%\AppDock\cache\icons\<sha256>.png`.
- Khi kết nối lại thiết bị đã từng quét:
  1. Quét nhanh danh sách package + state (1 round-trip shell).
  2. Khớp cache tức thì cho các gói không đổi phiên bản → UI hiện ngay tên app + icon từ ổ cứng mà không tốn thêm 1 ADB round-trip nào.
  3. Chỉ làm mới metadata/icon cho gói mới cài hoặc có `version_code` thay đổi.
- **Chính sách dọn cache**: Giới hạn dung lượng thư mục icon cache (mặc định 128 MB) theo LRU, có nút "Clear Cache" trong Settings.

### 5. Giảm thiểu ADB Round-Trip & Delta Refresh
- **Device discovery**: Dùng `host:track-devices-l` (0 polling) + 1 round-trip gộp toàn bộ `getprop` khi thiết bị mới vào trạng thái `device`.
- **Full package scan**: Gộp thành 1–2 round-trip thay vì 5–10 lần gọi `adb.exe`.
- **Single-package mutation**: Cập nhật delta **1 gói duy nhất** sau khi thao tác xong (`PackageDeltaUpdated`), tuyệt đối **không** quét lại toàn bộ 300–600 gói trên máy.
- **Không bao giờ kill ADB server**: Kết nối trực tiếp TCP `127.0.0.1:5037`, bảo toàn toàn bộ kết nối ADB của các công cụ khác trên máy tính.

### 6. Mục tiêu Kiểm thử Hiệu năng (Sẽ đo thực tế từ Phase 2–4)
Các chỉ tiêu cần thiết lập benchmark harness (Criterion + tracing spans) để đo và xác nhận trước khi phát hành v1.0:
- UI frame time khi cuộn danh sách 1.500 package giả lập trên Windows: mục tiêu duy trì mượt không giật khung hình (không có tác vụ đồng bộ > 16 ms trên UI thread).
- Thời gian hủy batch hoặc chuyển thiết bị khi hàng đợi icon đang bận: phản hồi tức thì không treo cửa sổ.
- Số lượng ADB round-trip cho: (a) initial scan, (b) 1 lần disable/enable đơn lẻ, (c) mở lại thiết bị đã có cache — ghi nhận tự động trong mock ADB integration test để ngăn regression.
