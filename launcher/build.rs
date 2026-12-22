//! Windows exe icon for the launcher: compiles the shared
//! `assets/icon.ico` (one level up) into a COFF resource with MinGW's
//! `windres` and links it into the binary. No extra crate; a missing
//! `windres` only loses the icon, never the build.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let Ok(manifest) = env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let icon = PathBuf::from(&manifest).join("..").join("assets").join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Ok(out) = env::var("OUT_DIR") else {
        return;
    };
    let out = PathBuf::from(out);
    if !icon.is_file() {
        return;
    }
    // windres cannot handle the non-ASCII project path: copy the icon
    // next to the rc (OUT_DIR is ASCII).
    let local_icon = out.join("icon.ico");
    if std::fs::copy(&icon, &local_icon).is_err() {
        return;
    }
    let rc = out.join("icon.rc");
    let res = out.join("icon.res");
    let icon_path = local_icon.display().to_string().replace('\\', "/");
    if std::fs::write(&rc, format!("1 ICON \"{icon_path}\"\n")).is_err() {
        return;
    }
    let compiled = Command::new("windres")
        .arg("--input")
        .arg(&rc)
        .arg("--output")
        .arg(&res)
        .arg("--output-format=coff")
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if compiled {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    }
}
