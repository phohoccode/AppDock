# AppDock — Product Requirements Document (PRD)

> **Tài liệu số 1** trong bộ tài liệu lập kế hoạch AppDock.  
> Phạm vi: Định nghĩa tầm nhìn sản phẩm, nhóm người dùng, mục tiêu chức năng (MVP vs Nâng cao), yêu cầu phi chức năng và giới hạn thực tế của Android không root.

---

## 1. Tầm nhìn & Định vị sản phẩm

**AppDock** là ứng dụng desktop mã nguồn mở, thuần Rust, hoạt động **local-first & offline**, chuyên quản lý toàn bộ ứng dụng Android (ứng dụng người dùng và ứng dụng hệ thống) và hỗ trợ debloat an toàn cho thiết bị Android **không cần root**.

### Quyết định kiến trúc bất biến
- **Repository & Workspace độc lập hoàn toàn**: Không chia sẻ source code, path dependency hay runtime dependency với `iDock`. Không chỉnh sửa repository `iDock`.
- **Không fork dự án bên thứ ba**: Chỉ tái sử dụng chọn lọc mã nguồn có giấy phép tương thích kèm tuân thủ attribution.
- **Zero-Backend / Offline-first**: Không cần backend server, Docker, cloud account hay AI API. Mạng Internet chỉ dùng tùy chọn khi người dùng chủ động cập nhật danh mục phân loại debloat (có kiểm tra toàn vẹn).
- **Ưu tiên nền tảng**: Windows trước (Windows 10/11 x64), thiết kế trừu tượng hóa OS ngay từ ngày đầu để hỗ trợ Linux và macOS.
- **Không root**: Mọi thao tác thực hiện trong phạm vi quyền `shell` (UID 2000) qua ADB.

---

## 2. Đối tượng người dùng (Personas)

| Persona | Mục tiêu chính | Nhu cầu UX & An toàn |
|---|---|---|
| **Người dùng phổ thông** | Gỡ bloatware OEM (quảng cáo, app rác), giải phóng RAM/pin, cài/sao lưu APK đơn giản mà không sợ treo logo (bootloop). | Chế độ mặc định an toàn (`Safe Mode`), giải thích dễ hiểu bằng ngôn ngữ tự nhiên, ưu tiên *Disable* trước *Uninstall*, chỉ bật sẵn nhóm `Recommended`, có *Dry-Run Preview* và *Recovery Center* 1-click. |
| **Kỹ thuật viên / Power User** | Quản lý nhiều máy Android cùng lúc (USB & Wireless ADB), xử lý multi-user/Work Profile, cài đặt split APK (`.apks`/`.xapk`), áp dụng cấu hình debloat (profile) lặp lại cho nhiều thiết bị, kiểm tra permission & audit log chi tiết. | Chế độ chuyên sâu (`Expert Mode` có khóa xác nhận rõ ràng), phím tắt bàn phím, CLI companion (giai đoạn sau), diff snapshot, xuất/nhập profile JSON, xem lệnh ADB dự kiến chạy trước khi thực thi. |

---

## 3. Phạm vi tính năng: MVP vs Nâng cao

### 3.1. Tính năng MVP (Phiên bản 0.1 – 0.3)

| Nhóm | Tính năng | Yêu cầu chi tiết |
|---|---|---|
| **Kết nối thiết bị** | Quản lý nhiều thiết bị USB & Wireless ADB | Tự động phát hiện thiết bị qua ADB smart-socket (`127.0.0.1:5037`); tách biệt `physical_serial` (`ro.serialno`) và `transport_serial`; hỗ trợ ghép đôi Wireless Debugging Android 11+ (`pair` + mDNS `_adb-tls-connect._tcp.local.`) và bật TCP/IP 5555 **chỉ khi người dùng chủ động yêu cầu**; không tự ý kill ADB server sẵn có. |
| **Multi-User / Profile** | Phát hiện & chọn Android user/profile | Dùng `pm list users` & `am get-current-user`; không hardcode `--user 0`; đánh dấu user bị bảo vệ/khóa (`protected`); ràng buộc mọi thao tác với `(physical_serial, transport_serial, user_id)`. |
| **Quản lý gói (Package Manager)** | Quét toàn bộ package & phân loại trạng thái | Hiển thị tất cả package thuộc user đang chọn với 5 phân loại chính xác: `User`, `System`, `Updated-System`, `Disabled`, `Uninstalled-for-User`. Hỗ trợ lọc, tìm kiếm tức thì và sắp xếp. |
| **Thông tin chi tiết** | Metadata, quyền & dung lượng (best-effort) | Hiển thị package name, tên hiển thị (khi trích xuất được), icon (lazy-load + cache), `versionName`/`versionCode`, đường dẫn APK, dung lượng APK (base + splits), installer package, thời gian cài/cập nhật, danh sách quyền đã cấp (`granted=true`). |
| **Thao tác ứng dụng đơn & hàng loạt** | Vòng đời ứng dụng | Khởi chạy (`launch`), mở trang App Info trên máy, buộc dừng (`force-stop`), vô hiệu hóa (`disable-user`), bật lại (`enable`), gỡ cài đặt (`uninstall --user`), khôi phục app hệ thống (`install-existing --user`), cài đặt APK đơn & split APK, trích xuất (pull) APK (bao gồm toàn bộ split APKs). |
| **Safety Engine (Bắt buộc từ MVP)** | Bảo vệ tĩnh & động | Hard blocklist các gói cốt lõi Android + Dynamic protection quét trực tiếp thiết bị (active Launcher, active IME, active WebView provider, Device Owner / Profile Owner, Telecom/Telephony). Cấm gỡ khi vi phạm invariant; ưu tiên Disable trước Uninstall cho system app; không mặc định `Unknown` là an toàn. |
| **Debloat Classification Engine** | Phân loại 6 mức độ & tra cứu offline | Phân loại `Recommended`, `Optional`, `Advanced`, `Expert`, `Unsafe`, `Unknown`. Hỗ trợ luật theo hãng (OEM), Android SDK và ROM; hiển thị mô tả, rủi ro và `dependencies`/`neededBy`. |
| **Dry-Run & Preview** | Xem trước kế hoạch thực thi | Mọi thao tác thay đổi trạng thái (đặc biệt hàng loạt) đều tạo Execution Plan hiển thị chính xác từng package, hành động dự kiến, lệnh ADB sẽ chạy, cảnh báo an toàn và tác động phụ thuộc trước khi bấm xác nhận. |
| **Snapshot, Journal & Recovery** | Phục hồi & lịch sử bền vững | Chụp **Package State Snapshot** trước khi debloat; ghi **Transaction Journal** vào SQLite WAL từng bước; kiểm tra trạng thái trước/sau thao tác; xử lý mất kết nối giữa batch; cung cấp **Operation History** và **Recovery Center** để khôi phục theo từng package hoặc theo snapshot. |

### 3.2. Tính năng Nâng cao (Phiên bản 0.4 – 1.0)

| Nhóm | Tính năng | Giá trị bổ sung |
|---|---|---|
| **On-Device Read-Only Helper (Tùy chọn)** | Ephemeral DEX inspector (`app_process`) | Giải quyết triệt để vấn đề render **Adaptive Icons / VectorDrawables**, lấy tên ứng dụng đúng theo ngôn ngữ hệ thống và đọc kích thước APK chỉ trong 1 round-trip (~KB thay vì pull hàng trăm MB APK). Giữ chế độ Pure-Shell làm fallback vĩnh viễn. |
| **Quản lý cấu hình Debloat (Profiles)** | Preset & Profile tái sử dụng | Tạo, chỉnh sửa, xuất/nhập file JSON profile debloat; đối chiếu (diff) profile với thiết bị thực tế; cảnh báo gói không khớp hãng/SDK. |
| **Cập nhật Database an toàn** | Catalog Updater & Community Feed | Cập nhật danh mục phân loại qua HTTPS có kiểm tra SHA-256/signature, validate schema trước khi hoán đổi nguyên tử (atomic swap), giữ nguyên bản cache cũ nếu lỗi; cho phép người dùng nạp nguồn cộng đồng (như UAD-ng JSON) tại runtime. |
| **App Storage & Backup Insights** | Phân tích dung lượng & hướng dẫn sao lưu | Hiển thị tách biệt kích thước APK vs kích thước dữ liệu (khi `dumpsys diskstats`/`package` cho phép); nhắc rõ giới hạn sao lưu dữ liệu ứng dụng trên Android hiện đại (`adb backup` đã deprecated). |
| **CLI Companion (`appdock-cli`)** | Tự động hóa cho kỹ thuật viên | Thực thi `scan`, `snapshot`, `plan --dry-run`, `apply`, `restore` không cần GUI, tái sử dụng 100% `appdock-core`. |
| **Đa ngôn ngữ (i18n)** | Tiếng Việt & Tiếng Anh | Hỗ trợ đầy đủ font Unicode tiếng Việt và chuyển đổi ngôn ngữ tức thì. |

---

## 4. Non-Goals (Ngoài phạm vi phiên bản đầu)

1. **Không hỗ trợ Root, Magisk, KernelSU, mở khóa Bootloader hoặc chỉnh sửa phân vùng `/system`, `/vendor`, `/product`**.
2. **Không cam kết sao lưu/khôi phục dữ liệu ứng dụng (App Data Backup)** ở những nơi Android chặn (ví dụ app đặt `android:allowBackup="false"`, Android 12+ hạn chế `adb backup`, dữ liệu mã hóa Keystore/Scoped Storage). Tài liệu và UI luôn phân biệt rõ **Package State Snapshot** (trạng thái bật/tắt/gỡ) với **App Data Backup**.
3. **Không tích hợp Screen Mirroring (`scrcpy`), điều khiển cảm ứng từ xa hay webcam ảo** — đây là phạm vi của `iDock`, tránh phình to phạm vi và dependency như `rust-adbtools`.
4. **Không tự động kết nối Internet ngầm không có sự đồng ý** và **không thu thập telemetry/analytics**.
5. **Không sử dụng Electron, Node.js runtime hay trình duyệt nhúng nặng**.

---

## 5. Yêu cầu phi chức năng cốt lõi

- **Hiệu năng UI**: Không block UI thread; danh sách gói ảo hóa (virtualized list) xử lý mượt từ vài trăm đến trên 1.500 package; tải icon/metadata theo vùng nhìn thấy (viewport-driven lazy loading) với bounded concurrency và `CancellationToken`.
- **Hiệu năng ADB**: Giảm thiểu tối đa round-trip; cập nhật delta từng package sau thao tác thay vì quét lại toàn bộ thiết bị.
- **Tin cậy & Toàn vẹn dữ liệu**: Mọi ghi cấu hình/snapshot dùng atomic write; journal lưu trong SQLite WAL mode đảm bảo còn nguyên trạng thái khi mất điện hoặc rút cáp đột ngột.
- **Khả năng kiểm chứng**: 100% thành phần core (parser, safety engine, classification engine, journal, mock ADB protocol) chạy được automated test trên CI không cần thiết bị thật, kết hợp bộ kiểm thử thiết bị thật theo ma trận OEM/SDK.
