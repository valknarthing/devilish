//! Gives the Windows program its icon.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=icon.ico");
    let target = |name: &str| std::env::var(format!("CARGO_CFG_TARGET_{name}")).unwrap_or_default();
    if target("OS") != "windows" || target("ENV") != "gnu" {
        return;
    }
    let out = std::env::var("OUT_DIR").expect("set by cargo");
    let object = Path::new(&out).join("icon.o");
    let done = Command::new("x86_64-w64-mingw32-windres")
        .args(["icon.rc", "-O", "coff", "-o"])
        .arg(&object)
        .status();
    if done.is_ok_and(|status| status.success()) {
        println!("cargo:rustc-link-arg-bins={}", object.display());
    } else {
        println!("cargo:warning=no windres: the program gets no icon");
    }
}
