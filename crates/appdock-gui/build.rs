//! Portable fast-linker hook for `x86_64-pc-windows-gnu` dev/test builds.
//!
//! Uses the `ld.lld.exe` bundled in the active Rust toolchain sysroot
//! (`<sysroot>/lib/rustlib/x86_64-pc-windows-gnu/bin/gcc-ld/ld.lld.exe`) when:
//! - target is `x86_64-pc-windows-gnu`,
//! - profile is NOT `release` (release keeps standard GNU `ld`),
//! - `USE_GNU_LD` is not set to `"1"`.
//!
//! Falls back silently to GNU `ld` if `ld.lld.exe` is unavailable.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMMON_CONTROLS_V6_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=USE_GNU_LD");
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-env-changed=TARGET");

    let target = env::var("TARGET").unwrap_or_default();
    if target.contains("windows") {
        embed_common_controls_v6_manifest(&target);
    }

    if env::var("USE_GNU_LD").as_deref() == Ok("1") {
        return;
    }

    if target != "x86_64-pc-windows-gnu" {
        return;
    }

    let profile = env::var("PROFILE").unwrap_or_default();
    if profile == "release" {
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
        .join(&target)
        .join("bin")
        .join("gcc-ld");

    if gcc_ld_dir.join("ld.lld.exe").is_file() {
        println!("cargo:rustc-link-arg=-B{}", gcc_ld_dir.display());
        println!("cargo:rustc-link-arg=-fuse-ld=lld");
    }
}

/// Embed a standard Windows Common Controls v6 application manifest so `rfd`'s
/// `common-controls-v6` feature (unified across the workspace by `tauri-plugin-dialog`)
/// resolves `comctl32.dll` v6 (`TaskDialogIndirect`) in `appdock-gui` bins and tests.
fn embed_common_controls_v6_manifest(target: &str) {
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let out_dir = PathBuf::from(out_dir);
    let manifest_path = out_dir.join("common-controls-v6.manifest");
    write_if_changed(&manifest_path, COMMON_CONTROLS_V6_MANIFEST);

    if target.contains("msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
            manifest_path.display()
        );
        return;
    }

    // GNU target: compile a minimal resource object containing RT_MANIFEST (id 1, type 24).
    let rc_path = out_dir.join("common-controls-v6.rc");
    let obj_path = out_dir.join("common-controls-v6.o");
    let rc_content = "1 24 \"common-controls-v6.manifest\"\n";
    let changed = write_if_changed(&rc_path, rc_content);
    if !changed && obj_path.is_file() {
        println!("cargo:rustc-link-arg={}", obj_path.display());
        return;
    }

    for tool in ["windres", "x86_64-w64-mingw32-windres", "llvm-windres"] {
        let ok = Command::new(tool)
            .current_dir(&out_dir)
            .args([
                "-i",
                "common-controls-v6.rc",
                "-o",
                "common-controls-v6.o",
                "-O",
                "coff",
            ])
            .status()
            .is_ok_and(|s| s.success());
        if ok && obj_path.is_file() {
            println!("cargo:rustc-link-arg={}", obj_path.display());
            return;
        }
    }
}

fn write_if_changed(path: &Path, content: &str) -> bool {
    if fs::read_to_string(path).ok().as_deref() == Some(content) {
        return false;
    }
    let _ = fs::write(path, content);
    true
}
