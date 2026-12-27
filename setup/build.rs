//! gives rem3d-setup.exe the release's icon, a drawing of ours (tools/release/rem3d.ico, as rem3d.exe's
//! in the release). link.exe takes a .res file, so none of a crate or rc.exe is needed for one icon
use std::env::var;

fn main() {
    let ico = format!("{}/../tools/release/rem3d.ico", var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed={ico}");
    println!("cargo:rerun-if-changed=build.rs");
    if var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "msvc" {
        let res = format!("{}/icon.res", var("OUT_DIR").unwrap());
        std::fs::write(&res, resources(&std::fs::read(&ico).expect("the release's icon, tools/release/rem3d.ico"))).unwrap();
        println!("cargo:rustc-link-arg-bins={res}");
    }
}

/// an .ico as compiled resources: each picture (RT_ICON, 1 up) and their list (RT_GROUP_ICON 1), which
/// is the .ico's own but for the pictures' numbers instead of their places
fn resources(ico: &[u8]) -> Vec<u8> {
    let number = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut out = Vec::new();
    add(&mut out, 0, 0, &[]);
    let mut list = ico[..6].to_vec();
    for i in 0..count {
        let entry = 6 + 16 * usize::from(i);
        let (size, place) = (number(entry + 8), number(entry + 12));
        add(&mut out, 3, i + 1, &ico[place..place + size]);
        list.extend(&ico[entry..entry + 12]);
        list.extend((i + 1).to_le_bytes());
    }
    add(&mut out, 14, 1, &list);
    out
}

fn add(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for word in [0xffff, kind, 0xffff, name] {
        out.extend(word.to_le_bytes());
    }
    // no version, flags or language
    out.extend([0; 16]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}
