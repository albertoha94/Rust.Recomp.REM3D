//! links the recompiled game, port/code/librecomp.a, which build.ps1 -Recompile makes; with the
//! `dll` feature (the release) it links nothing of the game and exports instead what the game's
//! DLL calls back into (the overrides' zakuro_* functions)
use std::env::var;

fn main() {
    let dir = var("CARGO_MANIFEST_DIR").unwrap();
    let family = var("CARGO_CFG_TARGET_FAMILY").unwrap_or_default();
    let env = var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let out = var("OUT_DIR").unwrap();
    let dll = var("CARGO_FEATURE_DLL").is_ok();
    if dll {
        // game\rem3d_game.dll links against rem3d.exe's exports (an import library tools\package.ps1
        // makes from them), on other systems against nothing, its calls found when it's loaded: every #[no_mangle] function of zakuro's
        let src = format!("{dir}/../zakuro/crates/zakuro/src");
        println!("cargo:rerun-if-changed={src}");
        let mut names = Vec::new();
        for entry in std::fs::read_dir(&src).expect("zakuro's source").flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            let mut after_mark = false;
            for line in text.lines().map(str::trim) {
                if line == "#[no_mangle]" || line == "#[unsafe(no_mangle)]" {
                    after_mark = true;
                } else if after_mark {
                    after_mark = false;
                    if let Some(name) = line.split("fn ").nth(1).and_then(|rest| rest.split('(').next()) {
                        names.push(name.trim().to_owned());
                    }
                }
            }
        }
        names.sort();
        assert!(!names.is_empty(), "no #[no_mangle] functions found in {src}");
        // -u takes each out of zakuro's library too, where nothing of the program itself calls it
        let os = var("CARGO_CFG_TARGET_OS").unwrap_or_default();
        for name in &names {
            match os.as_str() {
                "windows" => {
                    assert!(env == "msvc", "the release (feature dll) is built for the MSVC target on Windows");
                    println!("cargo:rustc-link-arg-bins=/EXPORT:{name}");
                }
                "macos" => println!("cargo:rustc-link-arg-bins=-Wl,-exported_symbol,_{name},-u,_{name}"),
                _ => println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic-symbol={name},-u,{name}"),
            }
        }
    } else {
        let code = format!("{dir}/../port/code");
        println!("cargo:rerun-if-changed={code}/librecomp.a");
        if env == "msvc" {
            // MSVC's linker looks for recomp.lib, the same archive by its name
            std::fs::copy(format!("{code}/librecomp.a"), format!("{out}/recomp.lib")).expect(r"port\code\librecomp.a, run .\build.ps1 -Recompile first");
            println!("cargo:rustc-link-search=native={out}");
        } else {
            println!("cargo:rustc-link-search=native={code}");
        }
        println!("cargo:rustc-link-lib=static=recomp");
        if family == "unix" {
            println!("cargo:rustc-link-lib=m");
        }
    }
    // the exe's icon for Explorer: the game's own, build/icon.ico from tools/icon.py, or in the
    // release, which holds nothing of the game, a drawing of ours. The window's is the game's raw one
    // (empty when there's none, and always in the release, which reads it from game\icon.rgba,
    // written by the setup)
    let build = format!("{dir}/../build");
    println!("cargo:rerun-if-changed={build}/icon.ico");
    println!("cargo:rerun-if-changed={build}/icon.rgba");
    let rgba = if dll { Vec::new() } else { std::fs::read(format!("{build}/icon.rgba")).unwrap_or_default() };
    std::fs::write(format!("{out}/icon.rgba"), rgba).unwrap();
    let ico = if dll { format!("{dir}/../tools/release/rem3d.ico") } else { format!("{build}/icon.ico") };
    let ico = std::path::Path::new(&ico);
    if dll {
        println!("cargo:rerun-if-changed={}", ico.display());
        assert!(family != "windows" || ico.is_file(), "no {}, the release's icon", ico.display());
    }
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
