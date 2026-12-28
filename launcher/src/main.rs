//! RE: The Mercenaries 3D on the PC: the game's code recompiled by 3dsrecomp (port/code), our
//! patches to it (overrides/), and zakuro underneath for graphics, sound and the console's
//! services, shown as the game itself.
//!
//! - Settings and saves live in %APPDATA%\REM3D (places.rs has the other systems'; the first run
//!   copies zakuro's saves over), or in the folder `--data <dir>` names (zakuro's own option;
//!   RecompLauncher passes its data folder).
//! - The game is found by itself: the path given on the command line, the one remembered from
//!   last time, a .cci/.3ds beside the program or in a File folder above it, or one picked once.
//! - Its own options (widescreen, HUD) come first in the settings, Esc opens the menu.
//! - `--graphics upscaled|original`: the textures the setup upscaled, or the game's (graphics.rs).
//! - OPTIONS > RECOMP SETTINGS has the port's own settings (recomp.rs); `--window
//!   fullscreen|windowed`, `--resolution auto|1-8`, `--frame-rate 30|60` and `--volume 0-100` set
//!   them for one run.
//! - The release (feature `dll`) holds nothing of the game: it loads the code from
//!   game\rem3d_game.dll beside it (places.rs, library.rs: other systems), which rem3d-setup.exe
//!   (setup/) compiles on the player's PC.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod controls;
mod graphics;
mod menus;
mod focus;
mod labels;
#[cfg(feature = "dll")]
mod library;
mod pad;
mod places;
mod recomp;

#[cfg(not(feature = "dll"))]
use std::ffi::c_void;
use std::path::{Path, PathBuf};
#[cfg(not(feature = "dll"))]
use std::ptr::addr_of;

#[cfg(not(feature = "dll"))]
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
resolution = 0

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
    let asked = match graphics::asked(cli_value(graphics::OPTION).as_deref()) {
        Ok(asked) => asked,
        Err(error) => {
            eprintln!("[rem3d] {error}");
            std::process::exit(2);
        }
    };
    let outside = match recomp::outside(cli_value, |name| std::env::args().skip(1).any(|arg| arg == name), |name| std::env::var(name).ok()) {
        Ok(outside) => outside,
        Err(error) => {
            eprintln!("[rem3d] {error}");
            std::process::exit(2);
        }
    };
    let folder = places::start(cli_value("--data"));
    if let Some(folder) = &folder {
        bring_zakuro_saves(folder);
    }
    // the release: the game's code from the setup, or the setup first
    #[cfg(feature = "dll")]
    let code = match release::load() {
        Ok(code) => code,
        Err(why) => {
            release::offer_setup(&why);
            return;
        }
    };
    let given = rom_on_command_line();
    let rom = if given { None } else { find_game(folder.as_deref()) };
    if rom.is_none() && !given {
        // nothing to play and nowhere to look; zakuro would open its library, which isn't this game
        rfd::MessageDialog::new()
            .set_title(NAME)
            .set_description("The game wasn't found. Put your RE: The Mercenaries 3D .cci beside rem3d.exe, or pick it when asked.")
            .show();
        return;
    }

    // the overrides look for the data files beside the program only (overrides/native_files.c)
    #[cfg(not(windows))]
    if let Some(romfs) = assets::romfs() {
        std::env::set_var("REM3D_ROMFS", romfs);
    }
    // before our menus read their pictures
    let textures = graphics::start(folder.as_deref(), asked);
    let own_menus = std::env::var_os("REM3D_OWN_MENUS").is_none_or(|value| value != "0");
    let full_screen = recomp::start_full_screen(&outside, folder.as_deref());
    recomp::set_start(recomp::Start {
        window_outside: outside.window,
        graphics_outside: asked.is_some(),
        upscaled_made: graphics::made(),
        upscaled_in_use: graphics::in_use(),
        resolution_outside: outside.resolution,
        fps_outside: outside.fps_60,
        fps_60: recomp::start_fps_60(&outside, folder.as_deref()),
        volume_outside: outside.volume,
        wide: recomp::start_option(recomp::WIDE_KEY, folder.as_deref()),
        hud_edges: recomp::start_option(recomp::HUD_KEY, folder.as_deref()),
    });

    let dots = std::env::var("REM3D_DITHER").ok().filter(|value| !value.is_empty()).map(|value| value != "0");
    let dots_kept = dots.or_else(|| folder.as_deref().and_then(|folder| zakuro::saved_option(folder, "REM3D_DITHER"))).unwrap_or(false);
    let top_shape = recomp::top_shape(folder.as_deref());
    let mut frontend = zakuro::Frontend {
        name: NAME.to_owned(),
        folder,
        rom,
        defaults: Some(DEFAULTS.to_owned()),
        // as it was left (recomp.rs); REM3D_WINDOWED=1 for testing beside other windows
        fullscreen: full_screen,
        status_in_title: std::env::var_os("REM3D_STATUS").is_some(),
        icon: window_icon(),
        options: vec![
            // WIDESCREEN on RECOMP SETTINGS (menus/recomp.rs) is these two; the picture's shape goes w/ the first (Frontend::top_shape)
            zakuro::FrontendOption { hidden: own_menus, ..option(recomp::WIDE_KEY, "Widescreen 16:9", "A wider view of the stage.", true) },
            // on RECOMP SETTINGS w/ our menus, so not in Zakuro's settings then
            zakuro::FrontendOption {
                hidden: own_menus,
                forced: outside.fps_60,
                ..option(recomp::FPS_KEY, "60 fps", "Runs the game twice as often as the console did, at the same speed.", true)
            },
            zakuro::FrontendOption { hidden: own_menus, ..option(recomp::HUD_KEY, "HUD at the screen edges", "In widescreen, HUD parts at the sides move out to the edges.", true) },
            // always on w/ our menus: the port has no second screen to look at
            zakuro::FrontendOption { hidden: own_menus, ..option("REM3D_SINGLE_SCREEN", "Map on the top screen", "In missions, the touch screen's minimap also shows on the top screen.", true) },
            // the game's dot pattern (overrides/dither.c): a line in settings.toml, on no screen
            zakuro::FrontendOption {
                hidden: true,
                forced: dots,
                ..option("REM3D_DITHER", "The 3DS's dot pattern", "", false)
            },
            // Upscaled / Original, for a screen of ours: kept, but not in Zakuro's settings
            zakuro::FrontendOption { hidden: true, ..option(graphics::SETTING, "Upscaled textures", "", graphics::DEFAULT) },
        ],
        // the touch screen comes up by itself for the game's menus (overrides/menus.c), never by hand
        touch_by_game: true,
        // REM3D_BACKGROUND=1: off the screens, never in front, muted, for test runs
        background: std::env::var_os("REM3D_BACKGROUND").is_some_and(|value| value != "0"),
        // the controller does nothing while the window is in the background (focus.rs)
        pad_needs_focus: true,
        // REM3D_DEVICE=xbox|ps5|switch|deck: every controller, a script's too, is taken as that one
        pad_kind: std::env::var("REM3D_DEVICE").ok().and_then(|name| zakuro::PadKind::parse(&name)),
        // REM3D_TEST_PADS=xbox,switch: controllers a test run pretends are plugged in, which REM3D_PRESS
        // then presses thru SDL (pad_a..., the second's pad2_a...)
        test_pads: std::env::var("REM3D_TEST_PADS").map(|names| names.split(',').filter_map(zakuro::PadKind::parse).collect()).unwrap_or_default(),
        // REM3D_PRESS: presses a test run makes by itself, "ms:button+button,..." (see zakuro's Frontend::script)
        script: std::env::var("REM3D_PRESS").ok().filter(|script| !script.is_empty()),
        // RECOMP SETTINGS has all of Zakuro's menu a player needs, so it's gone; w/o our menus (REM3D_OWN_MENUS=0, for
        // tests) it's on F2 and the controller's Home
        menu_key: Some(zakuro::KeyCode::F2),
        no_menu: own_menus,
        settings_update: own_menus.then(|| (controls::UPDATE.to_owned(), controls::update as fn(&mut zakuro::Settings))),
        settings_changed: Some(controls::changed),
        top_shape: own_menus.then_some(top_shape),
        key_updates: key_updates(),
        // F1 and the controller's View are our help screen's (menus/help.rs); the game's own menus
        // have none
        help: std::env::var_os("REM3D_OWN_MENUS").is_none_or(|value| value != "0"),
        // where they are is the player's: controls.rs sets them, and the action's and the grid's keys, as the settings are read
        extras: Vec::new(),
        grid: std::env::var_os("REM3D_OWN_MENUS").is_none_or(|value| value != "0"),
        // E: the game's Action (pick up, time bonus...), never a shot (overrides/keyboard.c)
        action_keys: vec![zakuro::Bind::Key(zakuro::KeyCode::KeyE)],
        // the dots hid the steps of the 3DS's 16-bit screen: off, the picture keeps all its colours
        full_color: !dots_kept,
        textures,
        arguments: [graphics::OPTION, recomp::WINDOW_OPTION, recomp::RESOLUTION_OPTION, recomp::FRAME_RATE_OPTION, recomp::VOLUME_OPTION].map(str::to_owned).to_vec(),
        // RECOMP SETTINGS has the window, the resolution, the texture packs and the volume
        own_settings: own_menus,
        // set from outside, a switch isn't kept
        window_key: outside.window.is_none().then(|| recomp::WINDOW_KEY.to_owned()),
        resolution: outside.resolution,
        volume: outside.volume.map(|volume| volume as f32 / 100.0),
        resolution_update: Some((recomp::RESOLUTION_UPDATE.0.to_owned(), recomp::RESOLUTION_UPDATE.1)),
        state_loaded: own_menus.then_some(menus::state_loaded as fn()),
    };

    // our own menus (M7), drawn from the game's files; without them the game's own stay
    // (overrides/menus.c reads REM3D_OWN_MENUS)
    if own_menus {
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
                zakuro::set_env("REM3D_OWN_MENUS", "0");
                // and zakuro's menu w/ them: nothing else has the settings
                (frontend.no_menu, frontend.settings_update, frontend.top_shape) = (false, None, None);
            }
        }
    }

    // TYPE A on the controller in a mission (pad.rs): the controller's buttons as the user laid them out
    // the controller layout, and the focus pause's Start (focus.rs)
    zakuro::set_pad_layer(|view| {
        let mut layered = pad::layer(view);
        layered.buttons |= focus::buttons();
        layered
    });

    // an aim button pressed once instead of held (CAMERA AND AIM)
    let mut toggle = pad::AimToggle::default();
    zakuro::set_buttons_filter(move |keys, pads| toggle.filter(keys, pads));

    // SAFETY: the tables 3dsrecomp wrote beside the code build.rs links in
    #[cfg(not(feature = "dll"))]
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

/// the game's 48x48 icon for the window: built in, or in the release the one the setup took from
/// the player's copy (game\icon.rgba)
fn window_icon() -> Option<(Vec<u8>, u32, u32)> {
    let icon = if ICON.is_empty() {
        places::made().iter().find_map(|dir| std::fs::read(dir.join("icon.rgba")).ok())?
    } else {
        ICON.to_vec()
    };
    (icon.len() == 48 * 48 * 4).then_some((icon, 48, 48))
}

/// what the setup has to have made, the setup's own file
#[cfg(feature = "dll")]
#[allow(dead_code)]
#[path = "../../setup/src/pieces.rs"]
mod pieces;

/// the release's game code, a DLL the setup made on this PC
#[cfg(feature = "dll")]
mod release {
    use std::ffi::c_void;
    use std::path::PathBuf;

    use super::{library::Library, pieces, places, NAME, TITLE_ID};

    fn root_dir() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
    }

    /// game\rem3d_game.dll's tables, why not when the setup hasn't made it, or made it from other
    /// overrides, exports or tools than this release's (pieces.rs)
    pub fn load() -> Result<zakuro::Linked, String> {
        let root = root_dir().ok_or("this program's folder is unknown")?;
        let needs = pieces::read(&root)?;
        let made = places::made();
        // the setup writes setup.version last
        let dir = made.iter().find(|dir| dir.join("setup.version").is_file()).or(made.first()).ok_or("this program's folder is unknown")?;
        let dll = dir.join(pieces::LIBRARY);
        if !dll.is_file() || !dir.join("setup.version").is_file() {
            return Err(format!("{NAME} isn't set up yet, or its setup didn't finish."));
        }
        if !pieces::romfs_made(dir) || !pieces::code_made(dir, &needs.id, false) {
            return Err("This version of the port needs the setup to run again. It makes only what changed.".to_owned());
        }
        // SAFETY: a DLL rem3d-setup compiled from 3dsrecomp's C and overrides\, kept loaded for good
        unsafe {
            let code = Library::open(&dll).map_err(|why| format!("{} couldn't be loaded ({why}); setting the game up again may fix it.", dll.display()))?;
            let symbol = |name: &str| -> Result<*const c_void, String> {
                code.find(name).ok_or_else(|| format!("{} has no {name}; set the game up again.", dll.display()))
            };
            let number = |name: &str| symbol(name).map(|at| *(at as *const u32));
            Ok(zakuro::Linked::new(
                TITLE_ID,
                number("recomp_abi")?,
                symbol("recomp_entries")?,
                number("recomp_entry_count")?,
                symbol("recomp_modules")?,
                number("recomp_module_count")?,
            )
            .with_origins(number("recomp_generation")?, symbol("recomp_origins")?))
        }
    }

    /// says why it can't start and offers to run rem3d-setup.exe
    pub fn offer_setup(why: &str) {
        // started by RecompLauncher (which passes --data): no dialog, the launcher shows the exit
        // code's message (recomplauncher.json) and runs the setup itself
        if super::cli_value("--data").is_some() {
            eprintln!("[rem3d] {why}");
            std::process::exit(1);
        }
        // the script that starts the packages of the other systems asks, and runs the setup
        #[cfg(not(windows))]
        {
            eprintln!("[rem3d] {why}");
            std::process::exit(1);
        }
        #[cfg(windows)]
        ask(why);
    }

    #[cfg(windows)]
    fn ask(why: &str) {
        let setup = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("rem3d-setup.exe")));
        let text = format!(
            "{why}\n\nThe setup recompiles the game on this PC from your own copy of it (a decrypted .cci or .3ds of RE: The Mercenaries 3D, USA, Rev 1). The first time it takes about 15 minutes on a PC with a graphics card, after an update usually about a minute.\n\nRun the setup now?"
        );
        let answer = rfd::MessageDialog::new()
            .set_title(NAME)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer == rfd::MessageDialogResult::Yes {
            if let Some(setup) = setup {
                use std::os::windows::process::CommandExt;
                const CREATE_NEW_CONSOLE: u32 = 0x10;
                if let Err(error) = std::process::Command::new(&setup).creation_flags(CREATE_NEW_CONSOLE).spawn() {
                    rfd::MessageDialog::new().set_title(NAME).set_description(format!("{} couldn't start: {error}", setup.display())).show();
                }
            }
        }
    }
}

fn option(key: &str, label: &str, hint: &str, default: bool) -> zakuro::FrontendOption {
    zakuro::FrontendOption { key: key.to_owned(), label: label.to_owned(), hint: hint.to_owned(), default, hidden: false, forced: None }
}

/// the options that take a value: zakuro's (zakuro/crates/zakuro/src/cli.rs) and ours
const VALUE_OPTIONS: [&str; 14] = [
    graphics::OPTION,
    recomp::WINDOW_OPTION,
    recomp::RESOLUTION_OPTION,
    recomp::FRAME_RATE_OPTION,
    recomp::VOLUME_OPTION,
    "--renderer",
    "--rasterizer",
    "--scale",
    "--headless",
    "--recompiled",
    "--data",
    "--state-save",
    "--state-load",
    "--at",
];

/// the value of an option on the command line, `--name value` or `--name=value`
fn cli_value(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let joined = args.iter().find_map(|arg| arg.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')).map(str::to_owned));
    joined.or_else(|| args.iter().position(|arg| arg == name).and_then(|at| args.get(at + 1).cloned()))
}

/// is a game named on the command line (an argument that is no option nor an option's value)
fn rom_on_command_line() -> bool {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if VALUE_OPTIONS.contains(&arg.as_str()) {
            args.next();
        } else if !arg.starts_with('-') {
            return true;
        }
    }
    false
}

/// saves made while playing through zakuro itself, copied the first time, the old ones left as they are
fn bring_zakuro_saves(folder: &Path) {
    let ours = folder.join("user");
    let Some(theirs) = zakuro::data_home().map(|home| home.join("zakuro").join("user")) else { return };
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
    places.extend(places::made());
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
