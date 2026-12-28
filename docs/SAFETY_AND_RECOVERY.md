# AppDock — Safety Engine & Recovery Architecture

> **Tài liệu số 8** trong bộ tài liệu lập kế hoạch AppDock.  
> **Nguyên tắc sống còn**: *Safety Engine phải hoạt động ngay khi tính năng thay đổi package đầu tiên được triển khai.* Không tồn tại đường vòng (bypass path) nào từ UI hoặc CLI tới ADB mutation mà không đi qua `SafetyEngine::validate_plan()`.

---

## 1. Các Bất biến An toàn (Safety Invariants)

Mọi phiên bản AppDock phải bảo toàn tuyệt đối **10 bất biến** sau (và kiểm chứng bằng automated test):

1. **Invariant S1 — Mandatory Safety Gate**: Mọi hành động biến đổi trạng thái (`Disable`, `UninstallForUser`, `UninstallSystemUpdate`, `ClearData`, `RestoreExisting`, `Enable`) chỉ được thực thi thông qua `ValidatedExecutionPlan` do `SafetyEngine` phát hành.
2. **Invariant S2 — Immutable Hard Blocklist**: Các gói trong Hard Blocklist **không bao giờ** bị Disable/Uninstall/ClearData ở bất kỳ chế độ nào (kể cả `Expert Mode`).
3. **Invariant S3 — Dynamic Live-Device Protection**: Trước khi duyệt kế hoạch, Safety Engine bắt buộc chạy Dynamic Protection Probes trên đúng `(transport_serial, user_id)` đang thao tác. Các gói đang đóng vai trò hoạt động duy nhất (Launcher duy nhất, IME đang bật duy nhất, WebView provider hiện hành, Device/Profile Owner) bị khóa cứng.
4. **Invariant S4 — Unknown ≠ Safe**: Gói không có trong database (`Unknown`) không bao giờ được gán nhãn `Recommended` hay tự chọn trong batch.
5. **Invariant S5 — Disable-Before-Uninstall cho System App**: Ở chế độ mặc định (`Safe Mode`), khi người dùng chọn dọn ứng dụng hệ thống (`System` / `UpdatedSystem`), AppDock đề xuất `Disable` làm hành động mặc định thay vì `UninstallForUser` (chỉ chuyển sang Uninstall khi thiết bị không hỗ trợ `disable-user`, OEM chặn disable, hoặc người dùng chủ động chuyển chế độ kèm hiểu rõ hệ quả).
6. **Invariant S6 — Zero Hardcoded User 0**: Mọi lệnh `pm` / `cmd package` / `am` trên SDK ≥ 21 đều gắn tường minh `--user <user_id>` lấy từ phiên đã xác thực.
7. **Invariant S7 — Strict Target Binding**: Trước mỗi bước thực thi (và mỗi chunk trong batch), kiểm tra `transport_serial` vẫn ánh xạ về đúng `physical_serial` (`ro.serialno`) ban đầu. Nếu phát hiện thiết bị bị rút ra và thiết bị khác cắm vào cùng cổng/IP → **DỪNG KHẨN CẤP (ABORT)**.
8. **Invariant S8 — Pre/Post Verification**: Mọi thao tác đều đối chiếu trạng thái trước khi chạy và xác minh lại trạng thái thực tế trên máy sau khi chạy; không tin mù quáng vào exit code `0`.
9. **Invariant S9 — Crash-Safe Durable Journal**: Mỗi bước trong batch được ghi vào SQLite WAL **trước khi gửi lệnh ADB** (`Pending` → `Executing`) và cập nhật ngay sau khi xác minh (`Committed` / `Failed` / `Drifted`). Nếu rút cáp hoặc crash app giữa chừng, lần mở lại Recovery Center biết chính xác gói nào đã xong, gói nào đang dở dang (`Interrupted`), gói nào chưa chạy.
10. **Invariant S10 — Honesty on Backup Scope**: Tuyệt đối không gọi Package State Snapshot là "App Data Backup", và không cam kết khôi phục dữ liệu ứng dụng khi Android không hỗ trợ.

---

## 2. Cơ chế Bảo vệ 2 Lớp (Hard Blocklist + Dynamic Protection)

### 2.1. Layer A — Hard Blocklist (Bảo vệ tĩnh bất biến)
Nhúng trực tiếp trong `appdock-safety` (biên dịch sẵn, không thể bị external catalog ghi đè), bao gồm nhóm tối thiểu:
- **Core Android Framework & Runtime**: `android`, `com.android.systemui`, `com.android.settings`, `com.android.shell`, `com.android.providers.settings`, `com.android.packageinstaller`, `com.google.android.packageinstaller`, `com.android.permissioncontroller`, `com.google.android.permissioncontroller`, `com.android.keychain`, `com.android.externalstorage`, `com.android.providers.media`, `com.android.providers.media.module`, `com.android.documentsui`, `com.google.android.documentsui`.
- **Telephony / Emergency / Network Core**: `com.android.phone`, `com.android.server.telecom`, `com.android.providers.telephony`, `com.android.networkstack`, `com.google.android.networkstack`, `com.android.cellbroadcastservice`.
- **Security & Auth**: `com.android.se`, `com.android.credentialmanager`, `com.android.biometric.*` (khi là dịch vụ khóa màn hình), `com.android.bluetooth` (cảnh báo cực mạnh hoặc chặn ở Safe Mode).
- **OEM Boot-Critical Guardrails** (theo hãng, ví dụ `com.miui.securitycenter` trên MIUI/HyperOS từng nổi tiếng gây bootloop khi gỡ — chặn cứng trên ROM MIUI/HyperOS!).

### 2.2. Layer B — Dynamic Protection Probes (Bảo vệ động theo trạng thái thực tế máy)

Chạy gộp trong **1–2 round-trip nhẹ** khi kết nối thiết bị/đổi user và chạy lại ngay trước khi duyệt `DryRunPlan`:

| Thành phần cần bảo vệ | Lệnh ADB kiểm tra thực tế | Quy tắc bảo vệ động |
|---|---|---|
| **Active & Fallback Launcher** | `cmd package resolve-activity --brief --user <U> -a android.intent.action.MAIN -c android.intent.category.HOME` + `cmd package query-activities --brief --user <U> -a android.intent.action.MAIN -c android.intent.category.HOME` | **Chặn cứng** nếu là Launcher mặc định hiện tại HOẶC nếu sau khi gỡ/tắt sẽ còn `0` launcher hợp lệ (kể cả khi người dùng chọn gỡ toàn bộ launcher trong cùng 1 batch!). |
| **Active & Enabled IME (Bàn phím)** | `settings get --user <U> secure default_input_method` + `ime list -s --user <U>` | **Chặn cứng** nếu là bàn phím đang mặc định HOẶC sau khi thực thi batch không còn ít nhất `1` bàn phím khả dụng (tránh không thể nhập PIN/mật khẩu sau khởi động lại!). |
| **Active WebView Provider** | `dumpsys webviewupdate` (parse `Current WebView package` và `Valid package ...`) | **Chặn cứng** nếu là `Current WebView package` hiện hành và không có provider hợp lệ nào khác sẵn sàng thay thế. |
| **Device Owner / Profile Owner (MDM)** | `dumpsys device_policy` (parse `Device Owner:` và `Profile Owner (User <U>):`) | **Chặn cứng** mọi gói đang giữ vai trò Device Owner / Profile Owner (và thông báo rõ gói thuộc quản trị tổ chức). |
| **Default Dialer / SMS** | `cmd role get-role-holders --user <U> android.app.role.DIALER` & `android.app.role.SMS` *(SDK ≥ 29)* | Cảnh báo mức `High` (chặn ở Safe Mode nếu không còn app thay thế cùng role). |
| **Critical Accessibility / Setup** | `settings get --user <U> secure enabled_accessibility_services` | Cảnh báo nếu người dùng đang bật dịch vụ trợ năng thuộc gói sắp gỡ. |

> **Xử lý khi Probe thất bại (Fail-Closed)**: Nếu lệnh probe động (ví dụ `dumpsys webviewupdate` hoặc `ime list`) lỗi hoặc trả kết quả không parse được do OEM tùy biến lạ, Safety Engine **fail-closed** cho nhóm nhạy cảm liên quan (bật cảnh báo `ProbeDegraded`, khóa batch gỡ các gói nghi ngờ là launcher/IME/WebView cho tới khi xác minh được).

---

## 3. Dry-Run & Execution Preview

Trước khi chạy bất kỳ thay đổi nào (đơn lẻ nguy hiểm hoặc mọi thao tác hàng loạt), `DryRunPlanner` sinh ra một `DryRunReport` bất biến gồm:
1. **Target Header**: Tên thiết bị, `physical_serial`, `transport_serial`, `User <id> (<name>)`, ROM & SDK.
2. **Pre-Operation Snapshot Offer**: Mặc định **TÍCH SẴN** *"Tự động tạo Package State Snapshot trước khi thực thi"*.
3. **Bảng đối chiếu từng gói (Diff Table)**:
   - Package ID + Tên ứng dụng + Phân loại (`Recommended`..`Unknown`) + Nguồn gốc (`User`/`System`/`UpdatedSystem`).
   - Trạng thái hiện tại → Trạng thái đích (ví dụ: `Enabled` → `DisabledByUser`).
   - Danh sách **lệnh ADB chính xác** sẽ được gửi (giúp kỹ thuật viên kiểm toán 100%).
   - Khả năng khôi phục (`Reversible via Enable`, `Reversible via install-existing`, hoặc `IRREVERSIBLE — User App, cần giữ file APK`).
4. **Danh sách gói bị Safety Engine chặn (Blocked Items)** kèm lý do cụ thể (ví dụ: *"Bị chặn động: Đang là bàn phím mặc định duy nhất trên User 0"*).
5. **Cảnh báo phụ thuộc & rủi ro**: Liệt kê `needed_by` đang bật, gói `UpdatedSystem` (cần hạ update hay gỡ hẳn), gói `User` mất dữ liệu vĩnh viễn.

---

## 4. Transaction Journal Bền vững & Xử lý Mất Kết Nối

### 4.1. Lược đồ SQLite WAL (`appdock-store`)

```sql
-- Phiên thao tác hàng loạt hoặc đơn lẻ
CREATE TABLE operations (
    op_id            TEXT PRIMARY KEY,
    physical_serial  TEXT NOT NULL,
    transport_serial TEXT NOT NULL,
    user_id          INTEGER NOT NULL,
    device_model     TEXT NOT NULL,
    snapshot_id      TEXT,                     -- Snapshot tự động chụp trước khi chạy
    status           TEXT NOT NULL,            -- Planned | Running | Completed | PartialFailure | Interrupted | Cancelled
    created_at       TEXT NOT NULL,
    finished_at      TEXT
);

-- Từng bước thực thi cho từng gói (ghi WAL trước & sau mỗi lệnh)
CREATE TABLE operation_items (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    op_id            TEXT NOT NULL REFERENCES operations(op_id),
    seq_no           INTEGER NOT NULL,
    package_id       TEXT NOT NULL COLLATE BINARY,
    action           TEXT NOT NULL,
    before_state     TEXT NOT NULL,            -- Trạng thái thực tế đo trước khi chạy
    wanted_state     TEXT NOT NULL,
    after_state      TEXT,                     -- Trạng thái thực tế đo sau khi chạy
    status           TEXT NOT NULL,            -- Pending | Executing | Committed | Failed | Interrupted | Skipped | RolledBack
    adb_commands     TEXT NOT NULL,            -- JSON array lệnh đã gửi
    stdout_excerpt   TEXT,
    error_message    TEXT,
    cross_user_note  TEXT,                     -- Ghi nhận nếu OEM làm thay đổi user khác
    started_at       TEXT,
    finished_at      TEXT
);
```

### 4.2. Quy trình xử lý mất kết nối giữa Batch (Mid-Batch Disconnect Recovery)
Giả sử đang chạy batch 25 gói và cáp USB bị tuột ở gói thứ 9:
1. Gói 1–8 đã ở trạng thái `Committed` trong SQLite WAL.
2. Gói 9 đang ở `Executing` gặp lỗi transport (`AdbError::TransportDisconnected` / `DeviceOffline`):
   - `BatchExecutor` **lập tức dừng vòng lặp**, KHÔNG thử mù quáng gói 10–25.
   - Đánh dấu gói 9 là `Interrupted` (trạng thái trên máy chưa chắc chắn!), giữ gói 10–25 ở `Pending`, đánh dấu `operations.status = Interrupted`.
3. Khi thiết bị kết nối lại (khớp đúng `physical_serial`!):
   - Recovery Center hiển thị banner **"Phát hiện tác vụ bị gián đoạn trên thiết bị này"**.
   - AppDock chạy xác minh lại trạng thái thực tế của gói 9 (`Reconcile`) để biết máy đã thực hiện xong gói 9 hay chưa.
   - Người dùng có 3 lựa chọn rõ ràng: **(a) Tiếp tục các gói `Pending` còn lại**, **(b) Hoàn tác (Rollback) các gói đã `Committed` về trạng thái trước batch**, hoặc **(c) Đóng phiên và giữ nguyên trạng thái hiện tại**.

---

## 5. Package State Snapshot vs Application Data Backup & Recovery Center

### 5.1. Phân biệt rạch ròi (Bắt buộc hiển thị nhất quán trên UI & Tài liệu)

| Khía cạnh | Package State Snapshot (AppDock hỗ trợ đầy đủ) | Application Data Backup (Ngoài cam kết không root) |
|---|---|---|
| **Nội dung lưu** | Danh sách toàn bộ package của `(physical_serial, user_id)` + `origin` + `install_state` (`Enabled`/`Disabled`/`UninstalledForUser`) + `versionCode` + `build_fingerprint`. | Dữ liệu riêng tư bên trong `/data/data/<pkg>` (tài khoản đăng nhập, tin nhắn, ảnh nội bộ, file save game). |
| **Khôi phục được gì?** | Bật lại (`pm enable`) app bị tắt; cài lại từ phân vùng hệ thống (`cmd package install-existing`) app hệ thống đã gỡ cho user. | **KHÔNG khôi phục được dữ liệu đã xóa** nếu đã gỡ app người dùng hoặc chạy `pm clear`, trừ khi người dùng tự sao lưu bằng công cụ hãng/cloud hoặc xuất file trước đó. |
| **Gói User App đã gỡ** | Snapshot ghi nhận gói từng tồn tại (kèm version), nhưng Android không giữ file APK sau `pm uninstall`. AppDock gợi ý **trích xuất APK (Pull APK)** trước khi gỡ User App để có thể cài lại. | Không khôi phục dữ liệu cũ sau khi gỡ (trừ cờ `-k` vốn vẫn bị hạn chế trên nhiều ROM/Android mới). |

### 5.2. Chức năng của Recovery Center
1. **Operation History**: Danh sách mọi phiên thao tác lọc theo thiết bị và user; xem chi tiết từng lệnh ADB, trạng thái trước/sau, lỗi OEM, cảnh báo cross-user; nút **"Undo Operation"** đảo ngược chính xác các gói hệ thống đã disable/uninstall trong phiên đó.
2. **Snapshot Manager**:
   - Tạo snapshot thủ công hoặc tự động trước mọi batch debloat.
   - So sánh **Snapshot vs Live Device (State Diff)**: hiển thị chính xác những gói nào đã thay đổi từ lúc chụp snapshot (bị tắt, bị gỡ, hoặc mới cài).
   - **One-Click Restore (Selective hoặc Full)**: chỉ khôi phục những gói người dùng tích chọn hoặc toàn bộ gói hệ thống bị đổi trạng thái, đi qua **Dry-Run Preview** trước khi chạy.
3. **Uninstalled System Apps Browser**: Lọc nhanh mọi gói hệ thống ở trạng thái `UninstalledForUser` trên máy (kể cả những gói từng bị gỡ bằng công cụ khác trước khi dùng AppDock!) và khôi phục bằng `cmd package install-existing --user <U>`.
4. **Export Emergency Recovery Script**: Cho phép xuất file script `.bat` / `.sh` chứa danh sách lệnh `adb shell pm enable` / `cmd package install-existing` đảo ngược của một snapshot/operation để kỹ thuật viên vẫn có thể cứu máy từ dòng lệnh thuần nếu cần.
