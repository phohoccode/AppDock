# AppDock

**AppDock** là ứng dụng desktop mã nguồn mở, thuần Rust, hoạt động **local-first & offline**, chuyên quản lý toàn bộ ứng dụng Android (User & System) và hỗ trợ debloat an toàn cho thiết bị **không cần root**.

> **Trạng thái hiện tại:** Phase 0 + Phase 1 (Nền tảng workspace, Pure-Rust ADB Smart Socket Client, trình quét chỉ đọc đa thiết bị/đa user, và lớp lưu trữ SQLite WAL).  
> **Phase 1 hoàn toàn chỉ đọc (read-only)** — không thực hiện bất kỳ thao tác gỡ hay vô hiệu hóa ứng dụng nào.

## Tính năng kiến trúc cốt lõi

- **Độc lập hoàn toàn**: Repository, Cargo workspace, binary và quy trình phát hành riêng; không phụ thuộc hay can thiệp vào bất kỳ dự án ngoài nào.
- **Pure-Rust ADB Smart Socket Client (`appdock-adb`)**:
  - Kết nối trực tiếp tới ADB Server (`127.0.0.1:5037` hoặc `ANDROID_ADB_SERVER_PORT`).
  - **Không bao giờ tự ý `kill-server` hoặc restart** ADB Server đang được công cụ khác sử dụng.
  - Hỗ trợ `host:devices-l`, `host:track-devices-l`, `host:version`, `host:features`, `shell,v2` (tách `stdout`/`stderr`/`exit_code` kèm fallback `shell:`), streaming `sync:SEND`/`RECV` & `sync:STAT`/`STA2` có giới hạn dung lượng/timeout/cancellation.
  - Tách biệt rõ **Wireless mDNS Discovery** (`_adb-tls-connect._tcp.local.`, `_adb-tls-pairing._tcp.local.`) với **Wireless Debugging Pairing** và **TCP/IP thủ công** (chỉ chạy khi người dùng chủ động kích hoạt).
- **Read-Only Android Scanner (`appdock-android`)**:
  - Nhận diện thiết bị qua `DeviceFingerprint` (tách biệt `physical_serial` và `transport_serial`, nhận diện OEM & ROM family).
  - Phát hiện đa người dùng / Work Profile (`pm list users`, `am get-current-user`, kiểm tra user bị bảo vệ; không hardcode user 0).
  - Quét toàn bộ package và phân loại 5 trạng thái: `User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`.
  - Kiểm tra chặt `PackageId` chống shell injection; đọc metadata & quyền từ `dumpsys package` (best-effort) và kích thước APK.
- **SQLite WAL Store (`appdock-store`)**:
  - Schema migration có phiên bản, `package_cache` tự vô hiệu hóa theo `(physical_serial, package_id, version_code, apk_paths_hash, locale, last_update_time)`.
  - Quản lý cache icon theo giới hạn dung lượng LRU và sẵn sàng lược đồ Transaction Journal (`Pending`/`Executing`/`Uncertain`/`Interrupted`/`Committed`/`Reconciled`) + Snapshot + retention policy cho Phase 2+.

## Kiến trúc Workspace (Phase 0 + Phase 1)

```text
AppDock/
├── crates/
│   ├── appdock-adb/      # Pure-Rust ADB smart-socket client, shell_v2, sync, wireless mDNS
│   ├── appdock-android/  # Read-only device fingerprint, multi-user & package scanner, dumpsys parser
│   └── appdock-store/    # SQLite WAL storage, migrations, cache eviction, journal/snapshot schema
├── docs/                 # 9 tài liệu thiết kế & kế hoạch triển khai chi tiết (Phase 0–6)
├── deny.toml             # Rào chắn kiểm tra giấy phép & lỗ hổng tự động (cargo-deny)
└── .github/workflows/    # CI: fmt, clippy, test, cargo-deny
```

## Kiểm thử & Phát triển

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

Chạy công cụ kiểm thử **chỉ đọc (read-only)** với thiết bị Android đang kết nối:

```powershell
cargo run -p appdock-android --example device_probe
```

## Giấy phép

- Mã nguồn AppDock: **MIT OR Apache-2.0** (xem [LICENSE-MIT](LICENSE-MIT) và [LICENSE-APACHE](LICENSE-APACHE)).
- Clean-room catalog (`catalog/`, triển khai từ Phase 3): **Apache-2.0**.
- Xem ghi nhận tái sử dụng mã nguồn tại [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
