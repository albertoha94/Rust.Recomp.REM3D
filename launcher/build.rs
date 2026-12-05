//! links the recompiled game, port/code/librecomp.a, which build.ps1 -Recompile makes
use std::env::var;

fn main() {
    let dir = var("CARGO_MANIFEST_DIR").unwrap();
    let code = format!("{dir}/../port/code");
    let family = var("CARGO_CFG_TARGET_FAMILY").unwrap_or_default();
    let env = var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    println!("cargo:rerun-if-changed={code}/librecomp.a");
    if env == "msvc" {
        // MSVC's linker looks for recomp.lib, the same archive by its name
        let out = var("OUT_DIR").unwrap();
        std::fs::copy(format!("{code}/librecomp.a"), format!("{out}/recomp.lib")).expect(r"port\code\librecomp.a, run .\build.ps1 -Recompile first");
        println!("cargo:rustc-link-search=native={out}");
    } else {
        println!("cargo:rustc-link-search=native={code}");
    }
    println!("cargo:rustc-link-lib=static=recomp");
    if family == "unix" {
        println!("cargo:rustc-link-lib=m");
    }
    // the game's own icon, build/icon.* from tools/icon.py: the exe's for Explorer, the raw one
    // for the window (empty when there's none)
    let out = var("OUT_DIR").unwrap();
    let build = format!("{dir}/../build");
    println!("cargo:rerun-if-changed={build}/icon.ico");
    println!("cargo:rerun-if-changed={build}/icon.rgba");
    let rgba = std::fs::read(format!("{build}/icon.rgba")).unwrap_or_default();
    std::fs::write(format!("{out}/icon.rgba"), rgba).unwrap();
    let ico = std::path::Path::new(&build).join("icon.ico");
    if family == "windows" && ico.is_file() {
        let rc = format!("{out}/rem3d.rc");
        let ico = ico.canonicalize().unwrap().display().to_string().replace(r"\\?\", "").replace('\\', "/");
        std::fs::write(&rc, format!("1 ICON \"{ico}\"\n")).unwrap();
        embed_resource::compile(&rc, embed_resource::NONE).manifest_optional().unwrap();
    }
    // the game runs on the main thread, whose stack is 1 MiB on Windows unless it asks for more
    if family == "windows" {
        let stack = 8 << 20;
        match env.as_str() {
            "msvc" => println!("cargo:rustc-link-arg-bins=/STACK:{stack}"),
            _ => println!("cargo:rustc-link-arg-bins=-Wl,--stack,{stack}"),
        }
    }
}
