//! Where the port's own files are: what the setup made of the player's copy of the game (game\:
//! the code, the data files, the textures, the icon), and the settings and saves.
//!
//! - Windows: game\ beside the program, settings and saves in %APPDATA%\REM3D.
//! - Mac and Linux: the program is in an app or an AppImage, which never changes, so the setup
//!   writes game/ in the folder with the settings and saves; one beside the program comes first.
//! - `--data <dir>` names another folder for the settings and saves, on every system.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const FOLDER: &str = "REM3D";

static DATA: OnceLock<Option<PathBuf>> = OnceLock::new();

/// the folder with the settings and saves, made if it isn't there: the one given, or the system's
/// place for them. Once, at the start
pub fn start(given: Option<String>) -> Option<PathBuf> {
    let folder = match given.filter(|dir| !dir.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => zakuro::data_home().map(|home| home.join(FOLDER)),
    };
    let folder = folder.filter(|folder| std::fs::create_dir_all(folder).is_ok());
    let _ = DATA.set(folder.clone());
    folder
}

/// the folders the setup's game\ can be, the first to look in first
pub fn made() -> Vec<PathBuf> {
    let program = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf()));
    places(program.as_deref(), DATA.get().and_then(Option::as_deref), cfg!(windows))
}

fn places(program: Option<&Path>, data: Option<&Path>, windows: bool) -> Vec<PathBuf> {
    program.into_iter().chain(data.filter(|_| !windows)).map(|dir| dir.join("game")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setups_folder_is_beside_the_program_and_off_windows_with_the_saves_too() {
        let (program, data) = (Path::new("app"), Path::new("saves"));
        assert_eq!(places(Some(program), Some(data), true), [program.join("game")]);
        assert_eq!(places(Some(program), Some(data), false), [program.join("game"), data.join("game")]);
        assert_eq!(places(Some(program), None, false), [program.join("game")]);
    }
}
