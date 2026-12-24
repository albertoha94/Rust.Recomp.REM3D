//! Which textures the game and our menus are drawn with: the ones the setup upscaled (Upscaled, the
//! default) or the game's own (Original). It's read once, at the start:
//!   1. `--graphics upscaled|original` on the command line, which wins;
//!   2. REM3D_UPSCALED under [frontend] in settings.toml, a zakuro::FrontendOption (hidden: it has
//!      no row in Zakuro's settings) which any screen of ours can change for the next start;
//!   3. Upscaled.
//! Upscaled needs a whole set from the setup (setup/src/texture_set.rs); without one it's Original.
//! A texture pack of the player's own (Zakuro's mods folder) is another matter: it's used with both,
//! and wins over ours where both have a picture.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::assets::Image;

#[allow(dead_code)]
#[path = "../../setup/src/texture_set.rs"]
mod texture_set;

pub const OPTION: &str = "--graphics";
pub const SETTING: &str = "REM3D_UPSCALED";
pub const DEFAULT: bool = true;

/// the set in use, with the folder it's in
static SET: OnceLock<(PathBuf, texture_set::Set)> = OnceLock::new();

/// what --graphics asks for, if it's there
pub fn asked(value: Option<&str>) -> Result<Option<bool>, String> {
    match value.map(str::to_ascii_lowercase).as_deref() {
        None => Ok(None),
        Some("upscaled") => Ok(Some(true)),
        Some("original") => Ok(Some(false)),
        Some(other) => Err(format!("{OPTION} takes upscaled or original, not {other}")),
    }
}

/// where the setup's textures can be: %REM3D_TEXTURES%, the setup's game\ (places.rs), or build\ in the
/// dev layout (launcher\target\release), as assets::romfs looks for the data files
fn place() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("REM3D_TEXTURES").filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    crate::places::made().into_iter().chain([dir.join("../../../build")]).find(|dir| dir.join(texture_set::MARKER).is_file())
}

/// the setup made a whole set (Recomp settings' GRAPHICS can't be Upscaled w/o one)
static MADE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// takes the upscaled textures into use, if they're wanted and there; the pack for the game
pub fn start(folder: Option<&Path>, asked: Option<bool>) -> Option<PathBuf> {
    let saved = || folder.and_then(|folder| zakuro::saved_option(folder, SETTING));
    let wanted = asked.or_else(saved).unwrap_or(DEFAULT);
    let found = place().ok_or("the setup hasn't made them".to_owned()).and_then(|dir| Ok((texture_set::whole(&dir)?, dir)));
    MADE.store(found.is_ok(), std::sync::atomic::Ordering::Relaxed);
    if !wanted {
        return None;
    }
    match found {
        Ok((set, dir)) => {
            let pack = dir.join(texture_set::FOLDER).join("pack");
            let _ = SET.set((dir, set));
            Some(pack)
        }
        Err(why) => {
            eprintln!("[rem3d] original textures, no upscaled ones: {why}");
            None
        }
    }
}

/// the setup made the upscaled textures (whether they're used or not)
pub fn made() -> bool {
    MADE.load(std::sync::atomic::Ordering::Relaxed)
}

/// the upscaled textures are in use in this run
pub fn in_use() -> bool {
    SET.get().is_some()
}

/// the upscaled picture of a texture, by its path in the romfs without .tex; none: only the game's
pub fn upscaled(texture: &str) -> Option<Image> {
    let (dir, set) = SET.get()?;
    let path = texture_set::place(dir, set.menu.get(texture)?);
    match read(&path) {
        Ok(image) => Some(image),
        Err(error) => {
            eprintln!("[rem3d] {}: {error}", path.display());
            None
        }
    }
}

fn read(path: &Path) -> Result<Image, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().map_err(|e| e.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("too big")?];
    let info = reader.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    pixels.truncate(info.buffer_size());
    // the setup writes these two kinds
    match (info.color_type, info.bit_depth) {
        (png::ColorType::Rgba, png::BitDepth::Eight) => {}
        (png::ColorType::Rgb, png::BitDepth::Eight) => pixels = pixels.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        other => return Err(format!("not one of the setup's ({other:?})")),
    }
    Ok(Image { width: info.width as usize, height: info.height as usize, pixels, big: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_takes_two_words() {
        assert_eq!(asked(None), Ok(None));
        assert_eq!(asked(Some("Original")), Ok(Some(false)));
        assert_eq!(asked(Some("upscaled")), Ok(Some(true)));
        assert!(asked(Some("4x")).is_err());
    }
}
