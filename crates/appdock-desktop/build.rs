//! Tauri v2 build script + portable `ld.lld.exe` dev linker hook + automatic
//! `WebView2Loader.dll` placement for `x86_64-pc-windows-gnu`.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=capabilities/default.json");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    println!("cargo:rerun-if-env-changed=USE_GNU_LD");
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-env-changed=TARGET");

    tauri_build::build();

    let target = env::var("TARGET").unwrap_or_default();
    if target == "x86_64-pc-windows-gnu" {
        configure_lld_dev_linker(&target);
        ensure_webview2_loader_dll_for_gnu();
    }
}

fn configure_lld_dev_linker(target: &str) {
    if env::var("USE_GNU_LD").as_deref() == Ok("1") {
        return;
    }
    if env::var("PROFILE").as_deref() == Ok("release") {
        return;
    }
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let Ok(output) = Command::new(rustc).args(["--print", "sysroot"]).output() else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let sysroot = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if sysroot.is_empty() {
        return;
    }
    let gcc_ld_dir = PathBuf::from(sysroot)
        .join("lib")
        .join("rustlib")
        .join(target)
        .join("bin")
        .join("gcc-ld");
    if gcc_ld_dir.join("ld.lld.exe").is_file() {
        println!("cargo:rustc-link-arg=-B{}", gcc_ld_dir.display());
        println!("cargo:rustc-link-arg=-fuse-ld=lld");
    }
}

/// On `x86_64-pc-windows-gnu`, `webview2-com-sys` links dynamically against `WebView2Loader.dll`.
/// Copy the exact `x64/WebView2Loader.dll` next to the target binary (`target/<profile>/`)
/// so `cargo run` and portable builds launch cleanly without missing-DLL errors.
fn ensure_webview2_loader_dll_for_gnu() {
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let out_path = PathBuf::from(&out_dir);
    // OUT_DIR is `<target>/<profile>/build/appdock-desktop-<hash>/out`
    let Some(profile_dir) = out_path.ancestors().nth(3) else {
        return;
    };
    let dest_dll = profile_dir.join("WebView2Loader.dll");

    // 1. Search `<target>/<profile>/build/webview2-com-sys-*/out/**/WebView2Loader.dll`
    let build_dir = profile_dir.join("build");
    let src_dll =
        find_webview2_dll_in_build(&build_dir).or_else(find_webview2_dll_in_cargo_registry);

    let Some(src) = src_dll else {
        return;
    };

    let needs_copy = match (std::fs::metadata(&src), std::fs::metadata(&dest_dll)) {
        (Ok(sm), Ok(dm)) => sm.len() != dm.len(),
        (Ok(_), Err(_)) => true,
        _ => false,
    };
    if needs_copy {
        let _ = std::fs::copy(&src, &dest_dll);
    }
}

fn find_webview2_dll_in_build(build_dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(build_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.starts_with("webview2-com-sys-") {
            continue;
        }
        let out = entry.path().join("out");
        for candidate in [
            out.join("x64").join("WebView2Loader.dll"),
            out.join("WebView2Loader.dll"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_webview2_dll_in_cargo_registry() -> Option<PathBuf> {
    let cargo_home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join(".cargo")))?;
    let registry_src = cargo_home.join("registry").join("src");
    let indexes = std::fs::read_dir(&registry_src).ok()?;
    for idx in indexes.flatten() {
        let Ok(crates) = std::fs::read_dir(idx.path()) else {
            continue;
        };
        for c in crates.flatten() {
            let name = c.file_name();
            if !name.to_string_lossy().starts_with("webview2-com-sys-") {
                continue;
            }
            for rel in ["x64/WebView2Loader.dll", "WebView2/x64/WebView2Loader.dll"] {
                let candidate = c.path().join(rel);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}
