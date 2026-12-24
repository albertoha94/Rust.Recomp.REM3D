//! Which code a release needs, and whether game\ has it. rem3d-setup.exe and rem3d.exe are both
//! built with this file, so they always agree.
//!
//! The id is a hash over everything rem3d_game.dll is made from: the game's code (its SHA-256),
//! the 3dsrecomp version, how the setup makes the DLL (code.rs, its text), the release's
//! overrides\*.c, the functions rem3d.exe exports to it (link\librem3d.a) and the compiler. The
//! release's version isn't in it: a release that changes none of these needs no new setup.

use std::path::Path;

use sha2::{Digest, Sha256};

/// the decompressed .code of USA Rev 1, which the overrides' addresses are for (tools/extract.py)
pub const CODE_SHA256: &str = "374f6878d5c032c9a40be8cd9d138aab4c47a5a70f5202c0e7afea8457fcea2b";
/// the first line of romfs\.extracted, one for each way of extracting that game\ may still hold:
/// the one the setup writes comes first (another one goes in front when what is extracted
/// changes), and 0.1.0 wrote its own name for the same files
pub const ROMFS_MADE: [&str; 2] = ["rem3d-romfs 1", "rem3d-setup 0.1.0"];
const CODE_MADE: &str = "rem3d-code 1";
/// package.ps1's list of the release: its version, its compiler's hash and its overrides
const PIECES: &str = if cfg!(windows) { r"link\pieces.txt" } else { "link/pieces.txt" };
/// the functions the program exports to the game's code: the import library made of them, or the
/// list of them where a library needs none
const EXPORTS: &str = if cfg!(windows) { r"link\librem3d.a" } else { "link/exports.txt" };
/// the game's code in game\, a library the program loads
pub const LIBRARY: &str = if cfg!(windows) {
    "rem3d_game.dll"
} else if cfg!(target_os = "macos") {
    "librem3d_game.dylib"
} else {
    "librem3d_game.so"
};

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// one part of a hash, with its length, so parts can't run into each other
pub fn part(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

/// what the release in a folder is made of
pub struct Pieces {
    /// the override files, by name; others in overrides\ are left from an older release
    pub overrides: Vec<String>,
    /// the code it needs
    pub id: String,
}

/// the release in root, which has to be the same version as this program
pub fn read(root: &Path) -> Result<Pieces, String> {
    let again = "Unzip the whole release again.";
    let list = std::fs::read_to_string(root.join(PIECES)).map_err(|_| format!("{PIECES} is missing from {}. {again}", root.display()))?;
    let values = |key: &str| -> Vec<String> { list.lines().filter_map(|line| line.trim().strip_prefix(key)?.strip_prefix(' ')).map(str::to_owned).collect() };
    let version = values("version").join(" ");
    if version != env!("CARGO_PKG_VERSION") {
        return Err(format!("the files in {} are from different releases ({version} and {}). {again}", root.display(), env!("CARGO_PKG_VERSION")));
    }
    let mut overrides = values("override");
    overrides.sort();
    let clang = values("clang");
    if clang.is_empty() || overrides.is_empty() {
        return Err(format!("{PIECES} is damaged. {again}"));
    }

    let mut hash = Sha256::new();
    part(&mut hash, CODE_SHA256.as_bytes());
    let recompiler = include_str!("../Cargo.toml").lines().find(|line| line.starts_with("recomp3ds ")).expect("the recomp3ds line of setup/Cargo.toml");
    part(&mut hash, recompiler.trim().as_bytes());
    part(&mut hash, include_str!("code.rs").replace('\r', "").as_bytes());
    part(&mut hash, clang.join(" ").as_bytes());
    for name in &overrides {
        let file = root.join("overrides").join(name);
        part(&mut hash, name.as_bytes());
        part(&mut hash, &std::fs::read(&file).map_err(|e| format!("{} can't be read ({e}). {again}", Path::new("overrides").join(name).display()))?);
    }
    part(&mut hash, &std::fs::read(root.join(EXPORTS)).map_err(|e| format!("{EXPORTS} can't be read ({e}). {again}"))?);
    Ok(Pieces { overrides, id: hex(&hash.finalize()) })
}

pub fn romfs_made(out: &Path) -> bool {
    std::fs::read_to_string(out.join("romfs").join(".extracted")).is_ok_and(|made| ROMFS_MADE.contains(&made.trim()))
}

/// game\code.version, written after the DLL it describes
pub fn code_marker(id: &str, dll: &[u8]) -> String {
    format!("{CODE_MADE}\nid {id}\nsize {}\nsha256 {}\n", dll.len(), hex(&Sha256::digest(dll)))
}

/// is game\'s LIBRARY the code the release needs; whole also reads all of it, to find damage
pub fn code_made(out: &Path, id: &str, whole: bool) -> bool {
    let Ok(marker) = std::fs::read_to_string(out.join("code.version")) else { return false };
    let dll = out.join(LIBRARY);
    if whole {
        return std::fs::read(&dll).is_ok_and(|dll| marker == code_marker(id, &dll));
    }
    let Ok(size) = std::fs::metadata(&dll).map(|dll| dll.len()) else { return false };
    marker.starts_with(&format!("{CODE_MADE}\nid {id}\nsize {size}\nsha256 "))
}
