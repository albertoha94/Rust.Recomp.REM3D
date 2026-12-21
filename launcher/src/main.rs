//! RE: The Mercenaries 3D on the PC: the game's code recompiled by 3dsrecomp (port/code), our
//! patches to it (overrides/), and zakuro underneath for graphics, sound and the console's
//! services, shown as the game itself.
//!
//! - Settings and saves live in %APPDATA%\REM3D (the first run copies zakuro's saves over).
//! - The game is found by itself: the path given on the command line, the one remembered from
//!   last time, a .cci/.3ds beside the program or in a File folder above it, or one picked once.
//! - Its own options (widescreen, HUD) come first in the settings, Esc opens the menu.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod menus;

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::addr_of;

extern "C" {
    static recomp_abi: u32;
    static recomp_generation: u32;
    static recomp_entry_count: u32;
    static recomp_entries: u8;
    static recomp_module_count: u32;
    static recomp_modules: u8;
    static recomp_origins: u8;
}

const NAME: &str = "RE: The Mercenaries 3D";
const TITLE_ID: u64 = 0x0004000000035900;
/// the game's own 48x48 icon, from its ExeFS (tools/icon.py, build.rs), empty when there was none
const ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba"));

/// what a first run starts from: the top screen alone at 16:9 with the touch screen on demand,
/// scaled to fill the screen; the rest are zakuro's defaults
const DEFAULTS: &str = r#"
layout = "top_touch_on_demand"
top_shape = "wide16x9"
integer_scale = false

[keys]
a = "KeyQ"
b = "KeyR"
x = "KeyT"
y = "MouseLeft"
l = "ShiftLeft"
r = "MouseRight"
start = "KeyP"
select = "Backspace"
up = "Digit1"
right = "Digit2"
down = "Digit3"
left = "Digit4"
circle_up = "KeyW"
circle_left = "KeyA"
circle_down = "KeyS"
circle_right = "KeyD"
zl = "KeyZ"
zr = "KeyC"
c_up = "KeyY"
c_left = "KeyF"
c_down = "KeyG"
c_right = "KeyH"
"#;

/// CONTROL TYPE C's weapon and herb controls (overrides/type_c.c, which has their bits), as the game
/// has them only on its touch panel there (the user, 2026-12-19). Fixed, but for a player's binding
/// to one of them, which wins; OPTIONS > CONTROL > Details and the help screen show them
/// (menus/options.rs, details_rows)
fn extras() -> Vec<zakuro::Extra> {
    use zakuro::{Extra, ExtraInput::*, KeyCode, PadButton};
    vec![
        Extra { bits: 1, on: vec![WheelUp, Pad(PadButton::LeftTrigger2)] },
        Extra { bits: 2, on: vec![WheelDown, Pad(PadButton::RightTrigger2)] },
        Extra { bits: 4, on: vec![Key(KeyCode::KeyF), Pad(PadButton::RightThumb)] },
    ]
}

/// bindings moved since players saved theirs, oldest first; each moves only while still on its old
/// place (zakuro::KeyUpdate). Our menus take Enter / Space, Esc / Backspace and the arrows whatever
/// these are, and so do the game's own menus on the touch screen (zakuro's menu keys)
fn key_updates() -> Vec<zakuro::KeyUpdate> {
    use zakuro::{Bind, KeyCode as K, MouseButton};
    let key = |code: K| Bind::Key(code);
    vec![
        // the user, 2026-12-09: Enter selects, Esc goes back, so Start moved to P, Zakuro's menu to F2
        zakuro::KeyUpdate::new(
            "rem3d enter select, esc back (2026-12-09)",
            &[("A", key(K::KeyX), key(K::Enter)), ("B", key(K::KeyZ), key(K::Escape)), ("Start", key(K::Enter), key(K::KeyP))],
        ),
        // the user, 2026-12-09 (mock 2_options o12): W A S D walk, the mouse buttons aim and shoot
        zakuro::KeyUpdate::new(
            "rem3d wasd and mouse (2026-12-09)",
            &[
                ("A", key(K::Enter), key(K::KeyE)),
                ("B", key(K::Escape), key(K::KeyR)),
                ("X", key(K::KeyS), key(K::KeyQ)),
                ("Y", key(K::KeyA), Bind::Mouse(MouseButton::Left)),
                ("L", key(K::KeyQ), key(K::ShiftLeft)),
                ("R", key(K::KeyW), Bind::Mouse(MouseButton::Right)),
                ("D-pad up", key(K::ArrowUp), key(K::Digit1)),
                ("D-pad right", key(K::ArrowRight), key(K::Digit2)),
                ("D-pad down", key(K::ArrowDown), key(K::Digit3)),
                ("D-pad left", key(K::ArrowLeft), key(K::Digit4)),
                ("Circle pad up", key(K::KeyI), key(K::KeyW)),
                ("Circle pad left", key(K::KeyJ), key(K::KeyA)),
                ("Circle pad down", key(K::KeyK), key(K::KeyS)),
                ("Circle pad right", key(K::KeyL), key(K::KeyD)),
                ("ZL", key(K::Digit1), key(K::KeyZ)),
                ("ZR", key(K::Digit2), key(K::KeyC)),
            ],
        ),
        // the user, 2026-12-20: "Make Q heal instead. And the taunt move it to T for now." The herb
        // (A) to Q, the signals (X) to T; E is the Action key of its own (keyboard.c, action_keys).
        // The C-stick, which the game never reads, leaves T for Y
        zakuro::KeyUpdate::new(
            "rem3d q herb, t signals, e action (2026-12-20)",
            &[("C-stick up", key(K::KeyT), key(K::KeyY)), ("X", key(K::KeyQ), key(K::KeyT)), ("A", key(K::KeyE), key(K::KeyQ))],
        ),
    ]
}

fn main() {
    let folder = app_folder();
    if let Some(folder) = &folder {
        bring_zakuro_saves(folder);
    }
    let rom = if std::env::args().nth(1).is_some() { None } else { find_game(folder.as_deref()) };
    if rom.is_none() && std::env::args().nth(1).is_none() {
        // nothing to play and nowhere to look; zakuro would open its library, which isn't this game
        rfd::MessageDialog::new()
            .set_title(NAME)
            .set_description("The game wasn't found. Put your RE: The Mercenaries 3D .cci beside rem3d.exe, or pick it when asked.")
            .show();
        return;
    }

    let frontend = zakuro::Frontend {
        name: NAME.to_owned(),
        folder,
        rom,
        defaults: Some(DEFAULTS.to_owned()),
        // REM3D_WINDOWED=1 for testing beside other windows
        fullscreen: std::env::var_os("REM3D_WINDOWED").is_none(),
        status_in_title: std::env::var_os("REM3D_STATUS").is_some(),
        icon: (ICON.len() == 48 * 48 * 4).then(|| (ICON.to_vec(), 48, 48)),
        options: vec![
            option("REM3D_WIDESCREEN", "Widescreen 16:9", "A wider view of the stage. Set Top screen shape to match: 16:9 with it on, the console's with it off.", true),
            option("REM3D_60FPS", "60 fps", "Runs the game twice as often as the console did, at the same speed.", true),
            option("REM3D_HUD_ANCHOR", "HUD at the screen edges", "In widescreen, HUD parts at the sides move out to the edges.", true),
            option("REM3D_SINGLE_SCREEN", "Map on the top screen", "In missions, the touch screen's minimap also shows on the top screen.", true),
        ],
        // the touch screen comes up by itself for the game's menus (overrides/menus.c), never by hand
        touch_by_game: true,
        // REM3D_BACKGROUND=1: off the screens, never in front, muted, for test runs
        background: std::env::var_os("REM3D_BACKGROUND").is_some_and(|value| value != "0"),
        // REM3D_PRESS: presses a test run makes by itself, "ms:button+button,..." (see zakuro's Frontend::script)
        script: std::env::var("REM3D_PRESS").ok().filter(|script| !script.is_empty()),
        // Esc is the menus' Back, so Zakuro's menu is on F2 (and the controller's Home)
        menu_key: Some(zakuro::KeyCode::F2),
        key_updates: key_updates(),
        // F1 and the controller's View are our help screen's (menus/help.rs); the game's own menus
        // have none
        help: std::env::var_os("REM3D_OWN_MENUS").is_none_or(|value| value != "0"),
        extras: extras(),
        grid: std::env::var_os("REM3D_OWN_MENUS").is_none_or(|value| value != "0"),
        // E: the game's Action (pick up, time bonus...), never a shot (overrides/keyboard.c)
        action_keys: vec![zakuro::KeyCode::KeyE],
    };

    // our own menus (M7), drawn from the game's files; without them the game's own stay
    // (overrides/menus.c reads REM3D_OWN_MENUS)
    if std::env::var_os("REM3D_OWN_MENUS").is_none_or(|value| value != "0") {
        match menus::load() {
            Ok(assets) => {
                // the menus under Zakuro's, and our pointer over everything (on every screen)
                let title = std::sync::Arc::new(std::sync::Mutex::new(menus::TitleMenu::new(assets)));
                let menus = title.clone();
                zakuro::set_frontend_painter(move |ctx| menus.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).paint(ctx));
                zakuro::set_frontend_top_painter(move |ctx, held| title.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).paint_pointer(ctx, held));
            }
            Err(error) => {
                eprintln!("[rem3d] the game's own menus stay: {error}");
                std::env::set_var("REM3D_OWN_MENUS", "0");
            }
        }
    }

    // SAFETY: the tables 3dsrecomp wrote beside the code build.rs links in
    let code = unsafe {
        zakuro::Linked::new(
            TITLE_ID,
            recomp_abi,
            addr_of!(recomp_entries) as *const c_void,
            recomp_entry_count,
            addr_of!(recomp_modules) as *const c_void,
            recomp_module_count,
        )
        .with_origins(recomp_generation, addr_of!(recomp_origins) as *const c_void)
    };
    zakuro::run_frontend(Some(code), frontend);
}

fn option(key: &str, label: &str, hint: &str, default: bool) -> zakuro::FrontendOption {
    zakuro::FrontendOption { key: key.to_owned(), label: label.to_owned(), hint: hint.to_owned(), default }
}

/// %APPDATA%\REM3D
fn app_folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").filter(|value| !value.is_empty()).map(PathBuf::from)?;
    let folder = base.join("REM3D");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// saves made while playing through zakuro itself, copied the first time, the old ones left as they are
fn bring_zakuro_saves(folder: &Path) {
    let ours = folder.join("user");
    let Some(theirs) = std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("zakuro").join("user")) else { return };
    if ours.exists() || !theirs.is_dir() {
        return;
    }
    let partial = folder.join("user.copying");
    let _ = std::fs::remove_dir_all(&partial);
    if copy_dir(&theirs, &partial).and_then(|()| std::fs::rename(&partial, &ours)).is_err() {
        let _ = std::fs::remove_dir_all(&partial);
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// the game's .cci: remembered, beside the program, in a File folder up to three levels above
/// it (the dev layout), or picked once and remembered
fn find_game(folder: Option<&Path>) -> Option<PathBuf> {
    let remembered = folder.map(|folder| folder.join("game.txt"));
    if let Some(path) = remembered.as_ref().and_then(|file| std::fs::read_to_string(file).ok()) {
        let path = PathBuf::from(path.trim());
        if path.is_file() {
            return Some(path);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let mut places = Vec::new();
    for dir in exe.ancestors().skip(1).take(4) {
        places.push(dir.to_path_buf());
        places.push(dir.join("File"));
        places.push(dir.join("game"));
    }
    let found = places.iter().find_map(|dir| game_in(dir)).or_else(|| {
        rfd::FileDialog::new()
            .set_title("Where is RE: The Mercenaries 3D?")
            .add_filter("3DS game", &["cci", "3ds"])
            .pick_file()
    })?;
    if let Some(file) = remembered {
        let _ = std::fs::write(file, found.display().to_string());
    }
    Some(found)
}

fn game_in(dir: &Path) -> Option<PathBuf> {
    let mut games: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            let ext = path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
            matches!(ext.as_deref(), Some("cci" | "3ds"))
        })
        .collect();
    games.sort();
    // the Mercenaries' own name first, any other only when it's the one game there
    let named = games.iter().find(|path| path.file_name().map_or(false, |name| name.to_string_lossy().to_lowercase().contains("mercenaries")));
    named.cloned().or_else(|| (games.len() == 1).then(|| games[0].clone()))
}
