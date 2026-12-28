# AppDock — Android Package Management Specification

> **Tài liệu số 6** trong bộ tài liệu lập kế hoạch AppDock.  
> Phạm vi: Giao thức Pure-Rust ADB smart-socket mở rộng, ma trận lệnh Android theo SDK & User, phân loại 5 trạng thái package, cài đặt/trích xuất APK & split APK, chiến lược lấy tên/icon/dung lượng tối ưu và các giới hạn thực tế của Android.

---

## 1. Lớp vận chuyển Pure-Rust ADB (`appdock-adb`)

Kế thừa thiết kế sạch từ `iDock` (`crates/idock-android/src/adb.rs`, MIT/Apache-2.0) và mở rộng hoàn chỉnh cho tác vụ quản lý gói:

### 1.1. Nguyên tắc kết nối ADB Server
1. Đọc cổng ADB từ `ANDROID_ADB_SERVER_PORT` (mặc định `127.0.0.1:5037`).
2. **Không bao giờ** gọi `adb kill-server` (tránh làm đứt kết nối `scrcpy`, Android Studio, `iDock` hay công cụ khác của người dùng).
3. Nếu cổng 5037 chưa mở: dò `adb(.exe)` theo thứ tự (đường dẫn tùy chỉnh → thư mục cạnh binary → `%LOCALAPPDATA%\AppDock\tools\platform-tools` → `PATH` → SDK mặc định) và chỉ chạy `adb start-server` với `CREATE_NO_WINDOW` trên Windows.
4. Theo dõi thiết bị bằng **`host:track-devices-l`** (streaming push từ `adbd` host): mỗi khi cắm/rút cáp USB hoặc thiết bị đổi trạng thái (`unauthorized` → `device` → `offline`), host gửi ngay gói độ dài 4-hex-char mới mà **không cần polling liên tục**. Chỉ fallback về polling giãn cách nếu `track-devices-l` bị ngắt.

### 1.2. Các giao thức mở rộng bắt buộc trong `appdock-adb`

| Giao thức ADB | Mục đích | Chi tiết kỹ thuật |
|---|---|---|
| `host:transport:<serial>` + `host:features` | Kiểm tra khả năng thiết bị | Kiểm tra xem thiết bị có hỗ trợ `shell_v2`, `abb_exec`, `stat_v2`, `sendrecv_v2` để chọn đường chạy tối ưu. |
| `shell,v2,raw:<cmd>` | Thực thi lệnh chuẩn xác (SDK ≥ 24) | Khung gói `[id: u8][len: u32 LE][payload]`: `ID_STDOUT=1`, `ID_STDERR=2`, `ID_EXIT=3`. Trả về `stdout`, `stderr` và **`exit_code: i32` thật** (khắc phục lỗi lớn nhất của `shell:` cổ điển là gộp stdout/stderr và không trả exit code). Fallback về `shell:` kèm sentinel `; echo "\n__APPDOCK_RC__$?"` cho thiết bị cũ không có `shell_v2`. |
| `sync:STAT` / `sync:STA2` | Kiểm tra file từ xa | Hỗ trợ `STA2` (64-bit size cho APK > 4GB hoặc file lớn, fallback `STAT` 32-bit). |
| `sync:SEND` (streaming) | Đẩy APK / helper lên `/data/local/tmp/` | Đọc từng chunk 64 KiB từ `tokio::fs::File`, không nạp cả file APK hàng trăm MB vào RAM; hỗ trợ `ProgressTx` và `CancellationToken`; luôn đặt Unix mode có bit `S_IFREG` (`0o100644`). |
| `sync:RECV` (streaming) | Trích xuất APK (Pull) | Gửi `RECV` + độ dài + đường dẫn, nhận các khung `DATA` cho tới `DONE` hoặc `FAIL`, ghi thẳng ra file tạm rồi `atomic rename` sang đích. |
| Wireless ADB (`pair`, `connect`, `tcpip`) | Kết nối không dây | mDNS `_adb-tls-connect._tcp.local.` & `_adb-tls-pairing._tcp.local.` (Android 11+); `host:pair:<code>:<ip:port>`; `tcpip:5555` **chỉ chạy khi người dùng bấm xác nhận tường minh**. |

---

## 2. Phát hiện User / Profile & Ràng buộc đa người dùng

AppDock **tuyệt đối không hardcode `--user 0`**:

1. **Liệt kê user**: Chạy `pm list users` (hoặc `cmd user list`).
   - Dòng mẫu: `UserInfo{0:Owner:c13} running`, `UserInfo{10:Work profile:1030} running`, `UserInfo{999:DualApp:2000010} running`.
   - Parser phải chịu được tên user chứa dấu hai chấm (`:`): lấy `id` trước `:` đầu tiên, lấy hex `flags` sau `:` cuối cùng, phần giữa là `name` (học bài học thực tế từ parser chuẩn của `Canta` và `UAD-ng`).
2. **Xác định user đang hoạt động**: Chạy `am get-current-user` để chọn mặc định user foreground thay vì mặc định 0.
3. **Phát hiện user bị bảo vệ / khóa (Protected / Quiet Mode)**:
   - Một số profile (Samsung Dual Messenger, Work Profile đang tắt, Private Space Android 15+) sẽ trả `SecurityException` khi truy vấn `pm list packages --user <id>` dưới quyền `shell`.
   - Đánh dấu `AndroidUser.accessible = false`, hiển thị rõ lý do trên UI và vô hiệu hóa thao tác trên user đó.
4. **Hỗ trợ SDK cũ**: Nếu `sdk_int < 21`, Android không hỗ trợ cờ `--user` đầy đủ → bỏ qua `--user` theo quy tắc SDK.

---

## 3. Quét Package & Phân loại 5 trạng thái với số round-trip tối thiểu

Thay vì gọi 4–5 lệnh `pm list packages` riêng lẻ như `rust-adbtools` hay gọi 3 lệnh cho từng package như `UAD-ng`, AppDock gộp bước quét ban đầu thành **1 round-trip shell duy nhất** (hoặc 2 nếu thiết bị giới hạn output):

```sh
# 1 round-trip thu thập toàn bộ danh mục gói cho --user <UID>:
echo "===ALL_U===";  pm list packages -f -u --user <UID>
echo "===USER3===";  pm list packages -3 -u --user <UID>
echo "===INST===";   pm list packages --user <UID>
echo "===DIS_U===";  pm list packages -d --user <UID>
echo "===SYS===";    pm list packages -s -u --user <UID>
```

### Quy tắc phân loại 5 trạng thái (`PackageOrigin` × `PackageInstallState`)

| Phân loại hiển thị | Cách xác định chính xác | Ghi chú thực tế Android |
|---|---|---|
| **User** | Có trong `-3` và KHÔNG nằm trong `-s` | Ứng dụng cài ở `/data/app/...`. Khi gỡ bỏ (không `-k`), gói biến mất hoàn toàn khỏi máy (không thể `install-existing` trừ khi có file APK sao lưu). |
| **System** | Có trong `-s` và đường dẫn APK nằm trên `/system`, `/system_ext`, `/product`, `/vendor`, `/apex`, `/oem` | Gói cài sẵn trong ROM, chưa cập nhật qua Play Store. |
| **Updated-System** | Có trong `-s` **VÀ** đường dẫn `base.apk` trong `-f` bắt đầu bằng `/data/app/` (hoặc có `FLAG_UPDATED_SYSTEM_APP` / `UPDATED_SYSTEM_APP` trong `dumpsys package`) | Gói hệ thống đã nhận bản cập nhật ở `/data/app`. **Quan trọng**: Gỡ 1 lần chỉ hạ về bản factory trên phân vùng hệ thống; gỡ lần 2 mới gỡ cho user hiện tại! AppDock tách rõ hành động `UninstallSystemUpdate` vs `UninstallForUser`. |
| **Disabled** | Có trong danh sách `-d` (và tồn tại trong `INST` cho user hiện tại) | Phân biệt thêm `DisabledByUser` (`enabled=3`) và `DisabledBySystem` (`enabled=2` hoặc `4`) khi đọc `dumpsys package <pkg>`. |
| **Uninstalled-for-User** | Có trong `ALL_U` (`-u`) nhưng **KHÔNG** có trong `INST` | Gói hệ thống đã bị gỡ cho user hiện tại (`pm uninstall --user <UID>`), vẫn còn APK trên phân vùng hệ thống và có thể phục hồi bằng `cmd package install-existing --user <UID>`. |

### Cập nhật Delta cho 1 Package (Không quét lại toàn bộ!)
Sau khi thực thi 1 thao tác trên `pkg`, AppDock **không** chạy lại full scan. Thay vào đó chạy **1 lệnh nhẹ duy nhất** để xác minh hậu trạng thái:
```sh
dumpsys package <pkg> | grep -E "pkgFlags=|versionName=|versionCode=|codePath=|User <UID>:"
```
(kết hợp kiểm tra nhanh `pm path --user <UID> <pkg>` nếu cần) → cập nhật chính xác 1 bản ghi và đẩy sự kiện `PackageDeltaUpdated` lên UI.

---

## 4. Ma trận lệnh thao tác theo Android SDK

Mọi `package_id` bắt buộc đi qua kiểu validated `PackageId::parse()` (chỉ chấp nhận `"android"` hoặc các segment `[A-Za-z][A-Za-z0-9_]*` phân tách bằng `.`, không chứa khoảng trắng, `;`, `|`, `$`, `` ` ``, dấu nháy) **trước khi** sinh bất kỳ chuỗi lệnh nào.

| Hành động | SDK ≥ 24 (Android 7+) | SDK 23 (Android 6) | SDK 21–22 (Android 5.x) | Ghi chú an toàn |
|---|---|---|---|---|
| **Disable** *(Ưu tiên cho System)* | `pm disable-user --user <U> <pkg>` + `am force-stop --user <U> <pkg>` | `pm disable-user --user <U> <pkg>` | `pm hide --user <U> <pkg>` | Không xóa dữ liệu tự động trừ khi người dùng chọn thêm `ClearData` (khác với UAD-ng chạy `pm clear` tự động gây mất dữ liệu ngầm!). |
| **Enable** | `pm enable --user <U> <pkg>` | `pm enable --user <U> <pkg>` | `pm unhide --user <U> <pkg>` | Luôn gắn `--user <U>` rõ ràng. |
| **Uninstall for User** | `pm uninstall --user <U> [-k] <pkg>` | `pm uninstall --user <U> [-k] <pkg>` | `pm hide --user <U> <pkg>` | Nếu là `User` app: cảnh báo mất vĩnh viễn không khôi phục được qua `install-existing`. Nếu là `UpdatedSystem`: thông báo rõ cần gỡ bản cập nhật hay gỡ hẳn cho user. |
| **Restore System App** | `cmd package install-existing --user <U> <pkg>` | `pm install-existing --user <U> <pkg>` *(fallback `cmd package`)* | `pm unhide --user <U> <pkg>` | Chỉ khả dụng với gói còn trên phân vùng hệ thống (`UninstalledForUser`). |
| **Launch App** | `cmd package resolve-activity --brief --user <U> <pkg>` → `am start --user <U> -n <component>` *(fallback `monkey -p <pkg> -c android.intent.category.LAUNCHER 1`)* | Tương tự | `monkey ...` | Ưu tiên `resolve-activity` + `am start` sạch hơn `monkey` và hỗ trợ đúng `--user <U>`. |
| **Force Stop** | `am force-stop --user <U> <pkg>` | `am force-stop --user <U> <pkg>` | `am force-stop --user <U> <pkg>` | — |
| **App Info Settings** | `am start --user <U> -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:<pkg>` | Tương tự | Tương tự | Mở thẳng màn hình cài đặt ứng dụng trên điện thoại. |
| **Clear Data** | `pm clear --user <U> <pkg>` | `pm clear --user <U> <pkg>` | `pm clear --user <U> <pkg>` | Luôn yêu cầu xác nhận rõ ràng vì xóa sạch dữ liệu app không hoàn tác được. |

---

## 5. Cài đặt APK & Split APK + Trích xuất (Pull) APK

### 5.1. Cài đặt APK đơn & Split APK (`.apk`, `.apks`, `.xapk`, `.apkm`)
- **Định dạng hỗ trợ**:
  - 1 file `.apk` đơn.
  - Nhiều file `.apk` chọn cùng lúc (base + config splits).
  - Gói nén `.apks` / `.xapk` / `.apkm` (giải nén các `.apk` vào thư mục tạm có kiểm tra zip-slip path traversal).
- **Quy trình cài đặt chuẩn Android (`PackageInstaller` Session)**:
  1. Tính tổng dung lượng `total_size` của tất cả APK trong phiên.
  2. Tạo session gắn đúng user: `pm install-create --user <U> [-r] [-d] [-g] -S <total_size>` → lấy `<session_id>`.
  3. Với mỗi file APK (`idx`, `name`, `size`):
     - Đẩy file lên `/data/local/tmp/appdock_stage_<uuid>_<idx>.apk` qua `sync:SEND` (streaming có tiến độ + hủy được) → `pm install-write -S <size> <session_id> <name> /data/local/tmp/...` → xóa ngay file tạm trên máy sau khi ghi xong (hoặc pipe stream trực tiếp nếu thiết bị hỗ trợ `shell,v2` stdin reliable).
  4. Cam kết: `pm install-commit <session_id>`.
  5. Nếu lỗi hoặc người dùng bấm Hủy: bắt buộc gọi `pm install-abandon <session_id>` và dọn sạch `/data/local/tmp/appdock_stage_*`.

### 5.2. Trích xuất (Pull) APK
1. Truy vấn toàn bộ đường dẫn: `pm path --user <U> <pkg>` (trả về `base.apk` và mọi `split_config.*.apk`).
2. Nếu gói có 1 APK: lưu `<pkg>_v<versionCode>.apk` qua `sync:RECV`.
3. Nếu gói có nhiều Split APK: cho phép xuất thư mục chứa đủ bộ split APKs hoặc đóng gói thành 1 file `.apks` chuẩn (ZIP không nén hoặc deflate nhẹ) để có thể cài lại ngay bằng chính AppDock!

---

## 6. Chiến lược trích xuất Tên ứng dụng, Icon, Quyền & Dung lượng

### Thách thức thực tế của Android (đã kiểm chứng từ `rust-adbtools` & `Canta`)
- `pm list packages` và `dumpsys package` **không chứa** tên ứng dụng đã bản địa hóa (`applicationLabel`) và **không chứa** icon.
- Phương pháp của `rust-adbtools` (pull toàn bộ `base.apk` + density splits về PC rồi parse bằng `apk-info`):
  - **Hạn chế 1**: Băng thông USB/Wi-Fi cực lớn nếu quét nhiều app (một app game/mạng xã hội nặng 50–300 MB).
  - **Hạn chế 2**: Không render được **Adaptive Icon XML / VectorDrawable** (chuẩn icon của Android 8+ trở lên, chiếm đa số app hiện đại).

### Kiến trúc 2 tầng (Two-Tier Hybrid) của AppDock

| Tầng | Khi nào chạy | Cơ chế | Dữ liệu lấy được |
|---|---|---|---|
| **Tầng 1: Pure-Shell & Lazy APK Inspect** *(Mặc định MVP, luôn có sẵn)* | Luôn hoạt động (không cần đẩy code lên điện thoại) | - Batch `stat -c '%s %n'` trên danh sách `apk_paths` → lấy tổng kích thước APK nhanh trong 1 round-trip.<br>- Khi mở chi tiết (Inspector): chạy `dumpsys package <pkg>` lấy `versionName`, `versionCode`, `firstInstallTime`, `lastUpdateTime`, `installerPackageName`, danh sách `granted=true` permissions, `pkgFlags`.<br>- Lazy pull APK (chỉ cho các dòng đang hiển thị trên màn hình, giới hạn kích thước APK ≤ ngưỡng cấu hình ví dụ 30 MB ở chế độ tự động, concurrency ≤ 2) → parse bằng crate `apk-info` (Apache-2.0) lấy `label` & raster icon → lưu cache theo `(physical_serial, pkg, versionCode)`. | Đầy đủ metadata, quyền, dung lượng APK; tên app & raster icon cho phần lớn app. Adaptive icon hiển thị placeholder gọn đẹp có màu hash theo package. |
| **Tầng 2: Optional Read-Only `appdock-agent.dex`** *(Phase 4, tùy chọn bật/tắt)* | Khi người dùng bật "Rich Labels & Adaptive Icons" (Android ≥ 8 / SDK ≥ 26) | Đẩy file `appdock-agent.dex` (mã nguồn sạch MIT/Apache-2.0, kiểm tra SHA-256 chặt chẽ) vào `/data/local/tmp/appdock-agent.dex` qua `sync:SEND`, chạy chế độ **chỉ đọc (read-only)** qua `CLASSPATH=... app_process /system/bin ...`: đọc `PackageManager` trực tiếp trên máy và stream JSON metadata + icon PNG 64×64 (~4 KB/icon) qua stdout. | 100% tên ứng dụng theo ngôn ngữ máy, 100% icon kể cả Adaptive/VectorDrawable, kích thước APK chính xác, tốn vài trăm KB thay vì hàng trăm MB. |

---

## 7. Giới hạn thực tế của Android & Đặc thù OEM cần xử lý

1. **Mã lỗi đặc thù OEM** (phải ánh xạ thành thông báo dễ hiểu + hành động gợi ý):
   - `DELETE_FAILED_USER_RESTRICTED` (Samsung Knox, Xiaomi MIUI Security): gói bị OEM chặn gỡ → gợi ý chuyển sang `Disable` hoặc thông báo giới hạn chính sách OEM.
   - `DELETE_FAILED_DEVICE_POLICY_MANAGER`: gói thuộc MDM / Work Profile / Device Owner → không thể gỡ bằng ADB.
   - `DELETE_FAILED_INTERNAL_ERROR` / `Failure [-1000]` trên ColorOS/RealmeUI/OxygenOS (OPlus): một số gói OPlus chặn gỡ cứng trên Android 13–16 (như đã ghi nhận trong issue #338 của `Canta`) → báo rõ hạn chế OEM, thử `disable-user` nếu cho phép.
   - `INSTALL_FAILED_USER_RESTRICTED` (Xiaomi MIUI/HyperOS): yêu cầu bật "Install via USB" trong Developer Options.
2. **Hành vi đồng bộ chéo User của OEM**: Một số ROM khi gỡ/khôi phục trên User 0 có thể làm thay đổi trạng thái trên User 10/999 (như `UAD-ng` đã ghi nhận) → Safety Engine kiểm tra cross-user state và cảnh báo ngay.
3. **Dung lượng App Data (User Data + Cache)**: Trên Android 8+ không root, `shell` (UID 2000) không thể đọc trực tiếp `/data/data/<pkg>` vì SELinux; dung lượng dữ liệu chỉ đọc được dạng ước lượng/tổng hợp qua `dumpsys diskstats` hoặc `dumpsys storagestats` (nếu OEM không cắt bớt). AppDock luôn hiển thị nhãn rõ **"APK Size"** (chính xác 100%) và **"Data Size (Best-effort / Unavailable)"** chứ không bịa số liệu.
4. **Exit code giả**: Trên một số bản Android/OEM cũ, `pm uninstall` trả exit code `0` dù stdout in `Failure [...]` → AppDock **luôn** kiểm tra cả `exit_code == 0`, nội dung stdout/stderr (không chứa `Failure`/`Exception`/`Error:`), **và** xác minh hậu trạng thái trực tiếp trên thiết bị.
