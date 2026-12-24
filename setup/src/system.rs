//! What each system does its own way: the setup's lock, free memory and space, priorities, the
//! upscaler ending with us, and which C compiler makes the game's code. system/windows.rs and
//! system/unix.rs have the same functions; what is common to both is here.

use std::path::PathBuf;

#[cfg(unix)]
#[path = "system/unix.rs"]
mod own;
#[cfg(windows)]
#[path = "system/windows.rs"]
mod own;

pub use own::*;

/// where programs keep their data (zakuro's data_home, which rem3d goes by too)
pub fn data_home() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| home.join(".local/share")))
    }
}

/// our own messages name files as Windows does; elsewhere they lose the .exe and get / for \
pub fn words(text: &str) -> String {
    if cfg!(windows) {
        return text.to_owned();
    }
    // a package's start script passes this on (tools/release/unix/launcher.sh)
    let text = text.replace("run rem3d-setup.exe.", "start it with --setup.");
    let text = text.replace("rem3d-setup.exe", "rem3d-setup").replace("rem3d.exe", "rem3d").replace("rem3d_game.dll", crate::pieces::LIBRARY);
    ["game", "link", "overrides", "textures"].iter().fold(text, |text, folder| text.replace(&format!("{folder}\\"), &format!("{folder}/")))
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn messages_name_files_as_this_system_does() {
        assert_eq!(super::words("Start rem3d.exe to play."), "Start rem3d to play.");
        assert_eq!(super::words("To try again later, run rem3d-setup.exe."), "To try again later, start it with --setup.");
        assert_eq!(super::words("game\\rem3d_game.dll: 3 MB"), format!("game/{}: 3 MB", crate::pieces::LIBRARY));
    }
}
