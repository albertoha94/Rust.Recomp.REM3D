//! What the setup's upscaled textures are on disk. rem3d-setup.exe writes them (textures.rs) and
//! rem3d.exe reads them, both built with this file. In game\ (build\ for a developer's build):
//!   textures\pack\     a texture pack as Zakuro reads them: pack.json and one PNG a texture
//!   textures\menu\     the pictures our own menus take bigger than the pack has them
//!   textures.version   what was made, written last. Its lines:
//!     rem3d-textures 1
//!     id <hash>                    what they were made with (textures.rs)
//!     state made | off | skipped   off: the upscaler can't run here; skipped: --no-textures
//!     why <text>                   for off
//!     picture <size> <sum> <file>  each file in textures\, its size and SHA-256
//!     menu <file> <texture>        which of them our menus draw for a texture of theirs, by its
//!                                  path in romfs\ (without .tex)
//!     missing <file>               one that didn't work out: that texture stays as the game has it
//! The game never needs any of it: without a whole set it is drawn with its own textures.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "textures";
pub const MARKER: &str = "textures.version";
pub const FORMAT: &str = "rem3d-textures 1";

pub struct Picture {
    pub file: String,
    pub size: u64,
    pub sum: String,
}

/// textures.version, read
#[derive(Default)]
pub struct Set {
    pub id: String,
    pub state: String,
    pub pictures: Vec<Picture>,
    /// texture -> file
    pub menu: HashMap<String, String>,
    pub missing: usize,
}

pub fn parse(text: &str) -> Option<Set> {
    let mut lines = text.lines();
    if lines.next()? != FORMAT {
        return None;
    }
    let mut set = Set::default();
    for line in lines {
        let (key, value) = line.split_once(' ')?;
        match key {
            "id" => set.id = value.to_owned(),
            "state" => set.state = value.to_owned(),
            "picture" => {
                let mut parts = value.splitn(3, ' ');
                let (size, sum, file) = (parts.next()?.parse().ok()?, parts.next()?, parts.next()?);
                set.pictures.push(Picture { file: file.to_owned(), size, sum: sum.to_owned() });
            }
            "menu" => {
                let (file, texture) = value.split_once(' ')?;
                set.menu.insert(texture.to_owned(), file.to_owned());
            }
            "missing" => set.missing += 1,
            _ => {}
        }
    }
    Some(set)
}

pub fn read(out: &Path) -> Option<Set> {
    parse(&std::fs::read_to_string(out.join(MARKER)).ok()?)
}

/// the set in out, if it was finished and every file is there with its size; the reason otherwise
pub fn whole(out: &Path) -> Result<Set, String> {
    let set = read(out).ok_or("the setup hasn't made them")?;
    match set.state.as_str() {
        "made" => {}
        "off" => return Err("the setup couldn't make them on this PC (game\\setup.log says why)".to_owned()),
        _ => return Err("the setup was told to leave them out".to_owned()),
    }
    // the folders' lists have the sizes, which is much quicker than asking for each file
    let mut there: HashMap<String, u64> = HashMap::new();
    for part in ["pack", "menu"] {
        for entry in std::fs::read_dir(out.join(FOLDER).join(part)).into_iter().flatten().flatten() {
            if let Ok(data) = entry.metadata() {
                there.insert(format!("{part}/{}", entry.file_name().to_string_lossy()), data.len());
            }
        }
    }
    if let Some(gone) = set.pictures.iter().find(|picture| there.get(&picture.file) != Some(&picture.size)) {
        return Err(format!("{} is missing or damaged; the setup makes it again", gone.file));
    }
    if set.pictures.is_empty() {
        return Err("there are none".to_owned());
    }
    Ok(set)
}

/// where a file of a set is
pub fn place(out: &Path, file: &str) -> PathBuf {
    file.split('/').fold(out.join(FOLDER), |path, part| path.join(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_is_whole_only_with_every_file() {
        let out = std::env::temp_dir().join(format!("rem3d-set-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        assert!(whole(&out).is_err());
        std::fs::create_dir_all(out.join("textures/pack")).unwrap();
        std::fs::write(out.join("textures/pack/a.png"), "1234").unwrap();
        let marker = |state: &str| format!("{FORMAT}\nid x\nstate {state}\npicture 4 abc pack/a.png\nmenu pack/a.png id_merce/a b\nmissing pack/c.png\n");
        std::fs::write(out.join(MARKER), marker("made")).unwrap();
        let set = whole(&out).ok().expect("whole");
        assert_eq!((set.id.as_str(), set.menu["id_merce/a b"].as_str(), set.missing), ("x", "pack/a.png", 1));
        std::fs::write(out.join("textures/pack/a.png"), "123").unwrap();
        assert!(whole(&out).is_err());
        std::fs::write(out.join("textures/pack/a.png"), "1234").unwrap();
        std::fs::write(out.join(MARKER), marker("off")).unwrap();
        assert!(whole(&out).is_err());
        std::fs::remove_dir_all(&out).unwrap();
    }
}
