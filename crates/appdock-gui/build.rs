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
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=USE_GNU_LD");
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-env-changed=TARGET");

    if env::var("USE_GNU_LD").as_deref() == Ok("1") {
        return;
    }

    let target = env::var("TARGET").unwrap_or_default();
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
