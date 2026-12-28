# AppDock — Debloat Classification Engine

> **Tài liệu số 7** trong bộ tài liệu lập kế hoạch AppDock.  
> Phạm vi: Hệ phân loại 6 cấp độ, kiến trúc đa tầng theo OEM/SDK/ROM, đồ thị phụ thuộc, quy trình cập nhật database an toàn (offline-first) và quản lý cấu hình debloat (Profiles).

---

## 1. Hệ phân loại 6 cấp độ (6-Tier Taxonomy)

Khác với `UAD-ng` chỉ có 4 nhãn (`Recommended`, `Advanced`, `Expert`, `Unsafe`) cộng `Unlisted`, AppDock định nghĩa **6 cấp độ tường minh** để tách bạch ranh giới giữa "bloatware rõ ràng" và "ứng dụng tiện ích có thể cần giữ lại":

| Cấp độ | Mã màu UX | Ý nghĩa | Hành động mặc định (Safe Mode) |
|---|---|---|---|
| **1. `Recommended`** | Xanh lá | Bloatware, quảng cáo, telemetry, stub mạng xã hội/đối tác, app dư thừa không ảnh hưởng tính năng cốt lõi hệ thống. | Cho phép chọn nhanh; ưu tiên **Disable** trước cho system app (hoặc Uninstall-for-User nếu người dùng chọn). |
| **2. `Optional`** | Xanh dương | Ứng dụng tính năng thật sự hữu ích với nhiều người nhưng có thể thay thế được (ví dụ: trình duyệt OEM, thư viện ảnh, lịch, trình phát nhạc, Google Maps/Photos/YouTube, Smart Switch). | Không tự chọn sẵn trong preset "Quick Clean"; yêu cầu người dùng tự tích và xem mô tả thay thế. |
| **3. `Advanced`** | Vàng hổ phách | Dịch vụ tích hợp sâu với hệ sinh thái OEM/Google (đồng bộ đám mây, thanh toán, trợ lý ảo, tìm thiết bị, một số tính năng camera/AI). Gỡ có thể làm mất tính năng phụ. | Ẩn khỏi danh sách chọn nhanh; hiển thị hộp cảnh báo rủi ro chức năng trước khi thêm vào kế hoạch. |
| **4. `Expert`** | Cam đậm | Thành phần nhạy cảm cấp hệ thống phụ trợ; chỉ kỹ thuật viên am hiểu ROM cụ thể mới nên đụng vào; có nguy cơ lỗi cập nhật OTA, Wi-Fi Calling, VoLTE, thông báo hoặc tiêu hao pin do vòng lặp crash. | Bị khóa trong `Safe Mode`; chỉ mở khóa khi bật `Expert Mode` + xác nhận rủi ro tường minh trong Dry-Run Preview. |
| **5. `Unsafe`** | Đỏ | Thành phần hệ thống thiết yếu (SystemUI, Framework, Telephony, Keystore, Permission Controller, GMS Core ở máy phụ thuộc, v.v.). Gỡ có nguy cơ cao gây **bootloop** hoặc mất chức năng cơ bản (nghe gọi, mở khóa, nhập liệu). | **Bị chặn ở `Safe Mode`**; với gói thuộc Hard Blocklist hoặc Dynamic Protection thì **chặn cứng ở mọi chế độ** (không cho phép gỡ dù bật Expert Mode). |
| **6. `Unknown`** | Xám trung tính | Gói chưa có hồ sơ trong bất kỳ catalog nào đang kích hoạt. | **KHÔNG BAO GIỜ mặc định là an toàn!** Phải xem là "Chưa được kiểm chứng"; trong `Safe Mode` chỉ cho phép Disable từng gói kèm cảnh báo rõ ràng, không nằm trong batch tự động. |

---

## 2. Tại sao cần mô hình Luật theo Hãng (OEM) + Android SDK + ROM?

Kết quả kiểm tra trực tiếp `uad_lists.json` (5.417 mục) cho thấy điểm yếu lớn nhất của danh mục phẳng truyền thống:
- Một gói cùng tên (ví dụ dịch vụ Xiaomi Account, Samsung Knox, hoặc `com.google.android.gms` / `com.android.chrome`) có thể an toàn trên ROM này nhưng lại là **WebView provider duy nhất** hoặc gây **bootloop** trên bản MIUI/HyperOS hoặc Android SDK khác.
- Trong `uad_lists.json`, `4.267 / 5.417` gói chỉ được gắn nhãn chung `list: "Oem"` mà không có điều kiện lọc theo hãng, phiên bản ROM hay khoảng Android SDK.

### Kiến trúc phân giải đa tầng (Layered Rule Resolution)

Khi phân loại một `PackageRecord` trên một `DeviceFingerprint`, `appdock-classify` đánh giá theo thứ tự ưu tiên từ cao xuống thấp (nguyên tắc **An toàn nhất thắng thế — Most-Restrictive / Safety Wins**):

```mermaid
flowchart LR
    L1["Layer 1: Dynamic Live Device Probes<br/>(Active Launcher / IME / WebView / Device Owner)"]
    L2["Layer 2: AppDock Hard Safety Blocklist<br/>(Immutable, signed/bundled, Apache-2.0)"]
    L3["Layer 3: OEM + ROM + SDK Contextual Rules<br/>(AppDock Clean-Room Catalog)"]
    L4["Layer 4: Optional Community External Feed<br/>(Runtime user-imported e.g. UAD-ng JSON)"]
    L5["Layer 5: Local User Overrides / Notes<br/>(Cannot weaken Layer 1 or Layer 2!)"]

    L1 -->|"If Protected => HARD BLOCK (Unsafe)"| OUT["Final ClassificationResult"]
    L2 -->|"If Blocked => HARD BLOCK (Unsafe)"| OUT
    L3 -->|"Match specificity score:<br/>(OEM + ROM + SDK) > (OEM + SDK) > (OEM) > Global"| OUT
    L4 -->|"Fallback if Layer 3 has no rule<br/>(Maps UAD removal -> 6-tier)"| OUT
    L5 -->|"Annotate / tighten only"| OUT
```

### Bất biến phân giải (Classification Invariants)
1. **Layer 1 (Dynamic Protection) & Layer 2 (Hard Blocklist) luôn có quyền phủ quyết tuyệt đối**: Không một external feed hay user override nào được phép hạ mức một gói bị Layer 1/2 bảo vệ xuống `Recommended`/`Optional`.
2. **Xung đột giữa nhiều nguồn (Layer 3 vs Layer 4)**: Nếu có xung đột giữa catalog nội bộ và external feed mà không có điều kiện OEM/SDK cụ thể hơn, ưu tiên **mức rủi ro cao hơn (bảo thủ hơn)** (ví dụ `Expert` thắng `Recommended`) và hiển thị cả hai nguồn trong Inspector để kỹ thuật viên đối chiếu.
3. **Ánh xạ từ external feed UAD-ng (4 mức) sang AppDock (6 mức)**:
   - UAD `Unsafe` → AppDock `Unsafe`
   - UAD `Expert` → AppDock `Expert`
   - UAD `Advanced` → AppDock `Advanced`
   - UAD `Recommended` → AppDock `Recommended` *(hoặc `Optional` nếu khớp danh sách nhãn app người dùng thay thế được như browser/gallery/calendar/music/maps/social do AppDock gắn thêm)*.
   - Không có trong mọi nguồn → AppDock `Unknown`.
4. **Phân biệt chữ hoa/thường (Case-Sensitive)**: Tra cứu khóa gói bằng so sánh chính xác byte (`COLLATE BINARY`), tránh lỗi trùng khóa như `com.qualcomm.qti.uceShimService` vs `com.qualcomm.qti.uceshimservice`.

---

## 3. Schema chuẩn cho AppDock Catalog (`v1`)

Mỗi bản ghi luật trong `catalog/rules/*.json` có cấu trúc chặt chẽ, dễ kiểm chứng bằng JSON Schema trên CI:

```json
{
  "schema_version": 1,
  "catalog_id": "appdock-core-samsung",
  "license": "Apache-2.0",
  "rules": [
    {
      "package_id": "com.samsung.android.bixby.agent",
      "category": "oem_assistant",
      "default_tier": "Recommended",
      "recommended_action": "DisableFirst",
      "summary_en": "Samsung Bixby voice assistant.",
      "summary_vi": "Trợ lý giọng nói Samsung Bixby.",
      "impact": "Disables Bixby voice wake-up and side-key Bixby shortcut.",
      "dependencies": ["com.samsung.android.bixby.wakeup"],
      "needed_by": ["com.samsung.android.visionintelligence"],
      "conditions": [
        {
          "oem": ["samsung"],
          "rom_family": ["OneUi"],
          "min_sdk": 28,
          "max_sdk": null,
          "override_tier": "Recommended",
          "note": "Safe to disable on One UI 1.0+."
        }
      ],
      "sources": ["AppDock clean-room verification"]
    }
  ]
}
```

### Xử lý Đồ thị phụ thuộc (`dependencies` & `needed_by`)
- Trước khi thực thi batch, `DryRunPlanner` duyệt đồ thị phụ thuộc trên tập gói hiện có của thiết bị:
  - Nếu người dùng chọn gỡ gói `A`, nhưng gói `B` đang **Enabled** và khai báo `A` trong `dependencies` (hoặc `A.needed_by` chứa `B`), mà `B` không nằm trong danh sách gỡ → phát sinh **`DependencyImpactWarning`**: *"Gỡ A có thể làm hỏng tính năng của B (đang bật trên máy)"*.
  - Hỗ trợ kiểm tra phụ thuộc động từ `dumpsys package` (shared libraries `usesLibraries` / `staticSharedLibraries` nếu truy xuất được) bổ trợ cho đồ thị tĩnh vốn thưa trong cộng đồng.

---

## 4. Quản lý Cấu hình Debloat (Debloat Profiles)

Kỹ thuật viên và người dùng có thể lưu/tái sử dụng bộ chọn debloat dưới dạng file `.appdock-profile.json`:

```json
{
  "schema_version": 1,
  "profile_id": "uuid-v4",
  "name": "Samsung One UI 6 — Conservative Clean",
  "created_at": "2026-12-28T06:00:00Z",
  "target_constraints": {
    "oem": "samsung",
    "rom_family": "OneUi",
    "min_sdk": 34,
    "max_sdk": 35
  },
  "default_action": "Disable",
  "entries": [
    { "package_id": "com.samsung.android.bixby.agent", "action": "Disable" },
    { "package_id": "com.facebook.system", "action": "UninstallForUser" }
  ]
}
```

### Quy tắc áp dụng Profile an toàn
1. **Không bao giờ tự động chạy ngay khi mở Profile**: Profile chỉ được nạp vào **Dry-Run Planner** để đối chiếu với thiết bị đang kết nối.
2. **Cảnh báo lệch thiết bị (Constraint Mismatch)**: Nếu nạp profile Samsung lên máy Xiaomi hoặc lệch Android SDK, hiển thị banner cảnh báo rõ ràng và lọc chỉ giữ các gói thực sự tồn tại trên máy.
3. **Đi qua toàn bộ Safety Engine**: Mọi gói trong profile (kể cả profile do bên thứ ba chia sẻ) đều bị chặn lại nếu vi phạm Hard Blocklist hoặc Dynamic Protection trên thiết bị hiện tại!

---

## 5. Quy trình Cập nhật Database Phân loại An toàn

Mặc định AppDock chạy **100% offline** với baseline catalog tích hợp sẵn. Khi người dùng chủ động nhấn **"Check for Catalog Updates"** (hoặc bật nhắc cập nhật định kỳ):

1. **HTTPS-Only (`rustls-tls`)** với giới hạn dung lượng payload tối đa (ví dụ `<= 10 MiB`) và timeout rõ ràng.
2. **Kiểm tra toàn vẹn (Integrity Verification)**:
   - Với `appdock-catalog` chính thức: tải `manifest.json` kèm chữ ký Ed25519 (khóa công khai ghim sẵn trong binary) + bảng mã băm `SHA-256` từng file rules. Nếu chữ ký hoặc SHA-256 sai → hủy bỏ ngay.
   - Với External Community Feed (như UAD-ng `uad_lists.json`): kiểm tra `ETag` / commit SHA, giới hạn kích thước, parse toàn bộ JSON và kiểm tra các bất biến schema (tối thiểu số bản ghi hợp lệ, mọi `package_id` hợp lệ, không chứa bản ghi rỗng lỗi định dạng).
3. **Không bao giờ ghi đè bản cache tốt bằng bản lỗi**:
   - Parse + validate hoàn chỉnh trong bộ nhớ → ghi ra file tạm bằng `atomic_write_file` → lưu bản ghi phiên bản vào SQLite → hoán đổi nguyên tử.
   - Luôn giữ 1 bản sao dự phòng (previous good catalog) để rollback 1-click nếu phát hiện lỗi phân loại.
4. **Hard Blocklist độc lập**: Cập nhật external feed **không bao giờ** có thể sửa đổi hay ghi đè Layer 1 & Layer 2 của Safety Engine.
