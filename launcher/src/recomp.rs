//! The port's own settings, on OPTIONS > RECOMP SETTINGS (menus/recomp.rs, approved mock
//! screenshots/mock/m7/15_recomp_settings.html): the window, the graphics, the 3D's resolution,
//! the frame rate and the overall volume. They're kept in settings.toml with zakuro's:
//!   - the window under [frontend] REM3D_FULL_SCREEN, saved by zakuro at every switch (F11, the
//!     row), so the game starts the way it was left;
//!   - the graphics under REM3D_UPSCALED (graphics.rs), the frame rate under REM3D_60FPS;
//!   - the resolution and the volume in zakuro's own `resolution` (0 Auto) and `volume`.
//!
//! Who wins: anything set from outside for this run, then what the page saved, then the defaults.
//! From outside means the command line (`--window`, `--fullscreen`, `--graphics`, `--resolution`,
//! `--frame-rate`, `--volume`, as `--name value` or `--name=value`) or the environment
//! (REM3D_WINDOWED=1, REM3D_60FPS). Such a row says "Set at start" and
//! can't be changed there, but for the window, which F11 always switches (unsaved then).

use std::path::Path;
use std::sync::OnceLock;

pub const WINDOW_KEY: &str = "REM3D_FULL_SCREEN";
pub const FPS_KEY: &str = "REM3D_60FPS";
/// WIDESCREEN: a wider view, and the HUD's parts out at its edges (overrides/widescreen.c and hud_anchor.c)
pub const WIDE_KEY: &str = "REM3D_WIDESCREEN";
pub const HUD_KEY: &str = "REM3D_HUD_ANCHOR";
pub const WINDOW_OPTION: &str = "--window";
pub const RESOLUTION_OPTION: &str = "--resolution";
pub const FRAME_RATE_OPTION: &str = "--frame-rate";
pub const VOLUME_OPTION: &str = "--volume";

/// the resolution zakuro had as its default (3x) before Auto, made Auto once for players still on it
pub const RESOLUTION_UPDATE: (&str, u32) = ("rem3d resolution auto (2026-12-21)", 3);

/// what this run started with, and what came from outside
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    /// full screen (true) or a window, set from outside
    pub window_outside: Option<bool>,
    /// --graphics was given
    pub graphics_outside: bool,
    /// the setup made a whole set of upscaled textures; they're in use
    pub upscaled_made: bool,
    pub upscaled_in_use: bool,
    /// the resolution set from outside, 0 Auto
    pub resolution_outside: Option<u32>,
    /// 60 fps (true) or 30, set from outside; what the game runs at
    pub fps_outside: Option<bool>,
    pub fps_60: bool,
    /// the volume set from outside, 0-100
    pub volume_outside: Option<u32>,
    /// the wider view, and the HUD at its edges, as this run has them
    pub wide: bool,
    pub hud_edges: bool,
}

static START: OnceLock<Start> = OnceLock::new();

pub fn set_start(start: Start) {
    let _ = START.set(start);
}

pub fn start() -> Start {
    START.get().cloned().unwrap_or_default()
}

/// what was set from outside, read from the command line (by `value`) and the environment
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outside {
    pub window: Option<bool>,
    pub resolution: Option<u32>,
    pub fps_60: Option<bool>,
    pub volume: Option<u32>,
}

/// reads them; an option w/ a value it doesn't take is an error
pub fn outside(value: impl Fn(&str) -> Option<String>, flag: impl Fn(&str) -> bool, env: impl Fn(&str) -> Option<String>) -> Result<Outside, String> {
    let window = match value(WINDOW_OPTION).map(|v| v.to_ascii_lowercase()).as_deref() {
        Some("fullscreen" | "full-screen" | "full") => Some(true),
        Some("windowed" | "window") => Some(false),
        Some(other) => return Err(format!("{WINDOW_OPTION} takes fullscreen or windowed, not {other}")),
        // zakuro's own switch, and the test runs' (a background run, REM3D_BACKGROUND, is full
        // screen in name only, which zakuro keeps off the screens)
        None if flag("--fullscreen") => Some(true),
        None if env("REM3D_WINDOWED").is_some() => Some(false),
        None => None,
    };
    let resolution = match value(RESOLUTION_OPTION).map(|v| v.to_ascii_lowercase()) {
        None => None,
        Some(v) if v == "auto" => Some(0),
        Some(v) => match v.trim_end_matches('x').parse::<u32>() {
            Ok(n @ 1..=8) => Some(n),
            _ => return Err(format!("{RESOLUTION_OPTION} takes auto or 1 to 8, not {v}")),
        },
    };
    let fps_60 = match value(FRAME_RATE_OPTION).as_deref() {
        Some("60") => Some(true),
        Some("30") => Some(false),
        Some(other) => return Err(format!("{FRAME_RATE_OPTION} takes 30 or 60, not {other}")),
        None => env(FPS_KEY).map(|v| v != "0"),
    };
    let volume = match value(VOLUME_OPTION) {
        None => None,
        Some(v) => match v.trim_end_matches('%').parse::<u32>() {
            Ok(n @ 0..=100) => Some(n),
            _ => return Err(format!("{VOLUME_OPTION} takes 0 to 100, not {v}")),
        },
    };
    Ok(Outside { window, resolution, fps_60, volume })
}

/// full screen at the start: from outside, else as it was left, else full screen
pub fn start_full_screen(outside: &Outside, folder: Option<&Path>) -> bool {
    outside.window.or_else(|| folder.and_then(|folder| zakuro::saved_option(folder, WINDOW_KEY))).unwrap_or(true)
}

/// an option as this run has it: the environment's (tests), else as saved, else on
pub fn start_option(key: &str, folder: Option<&Path>) -> bool {
    let env = std::env::var(key).ok().filter(|value| !value.is_empty()).map(|value| value != "0");
    env.or_else(|| folder.and_then(|folder| zakuro::saved_option(folder, key))).unwrap_or(true)
}

/// the picture's shape: 16:9 for the wider view, the 3DS's own without
pub fn top_shape(folder: Option<&Path>) -> zakuro::TopShape {
    if start_option(WIDE_KEY, folder) { zakuro::TopShape::Wide16x9 } else { zakuro::TopShape::Console }
}

/// 60 fps at the start: from outside, else as saved, else 60
pub fn start_fps_60(outside: &Outside, folder: Option<&Path>) -> bool {
    outside.fps_60.or_else(|| folder.and_then(|folder| zakuro::saved_option(folder, FPS_KEY))).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[(&str, &str)], flags: &[&str], env: &[(&str, &str)]) -> Result<Outside, String> {
        outside(
            |name| args.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()),
            |name| flags.contains(&name),
            |name| env.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()),
        )
    }

    #[test]
    fn nothing_from_outside() {
        assert_eq!(read(&[], &[], &[]), Ok(Outside::default()));
    }

    #[test]
    fn each_option() {
        let all = read(&[("--window", "Windowed"), ("--resolution", "4x"), ("--frame-rate", "30"), ("--volume", "35")], &[], &[]).unwrap();
        assert_eq!(all, Outside { window: Some(false), resolution: Some(4), fps_60: Some(false), volume: Some(35) });
        assert_eq!(read(&[("--resolution", "AUTO")], &[], &[]).unwrap().resolution, Some(0));
        assert_eq!(read(&[], &["--fullscreen"], &[]).unwrap().window, Some(true));
        assert_eq!(read(&[], &[], &[("REM3D_WINDOWED", "1")]).unwrap().window, Some(false));
        assert_eq!(read(&[], &[], &[("REM3D_BACKGROUND", "1")]).unwrap().window, None);
        assert_eq!(read(&[], &[], &[("REM3D_60FPS", "0")]).unwrap().fps_60, Some(false));
        // the command line wins over the environment
        assert_eq!(read(&[("--window", "full")], &[], &[("REM3D_WINDOWED", "1")]).unwrap().window, Some(true));
        assert_eq!(read(&[("--frame-rate", "60")], &[], &[("REM3D_60FPS", "0")]).unwrap().fps_60, Some(true));
    }

    #[test]
    fn wrong_values() {
        assert!(read(&[("--window", "big")], &[], &[]).is_err());
        assert!(read(&[("--resolution", "9")], &[], &[]).is_err());
        assert!(read(&[("--resolution", "0")], &[], &[]).is_err());
        assert!(read(&[("--frame-rate", "40")], &[], &[]).is_err());
        assert!(read(&[("--volume", "101")], &[], &[]).is_err());
    }
}
