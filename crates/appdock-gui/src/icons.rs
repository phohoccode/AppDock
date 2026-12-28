//! Re-export shared APK icon extraction & cache helpers from `appdock-core`.
//!
//! Keeps `appdock-gui` (`egui`) and `appdock-desktop` (`Tauri v2`) sharing a single
//! bounded, ZIP-bomb-safe Pure-Rust icon extractor.

pub use appdock_core::icons::{
    AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES, DecodedAppIcon,
    ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES, ICON_NORMALIZED_PX, MANUAL_ICON_MAX_APK_BYTES,
    compute_icon_cache_key, compute_icon_cache_key_scoped, extract_icon_from_apk_file,
    load_cached_icon_png, load_cached_icon_png_bytes,
};
