//! rem3d-setup: the setup step of a release. It makes the game on the player's PC from their own
//! copy of it; the release itself holds nothing of the game (no code, no data, no icon).
//!
//!   rem3d-setup.exe [<game file>] [--force] [--no-textures] [--out <game\'s folder>] [--jobs <n>]
//!
//! The game file is a decrypted dump of RE: The Mercenaries 3D, USA, Rev 1 (.cci or .3ds): the one
//! given, else one beside this program or kept in game\ from an earlier setup, else picked in a
//! dialog. Beside this program the release has clang\ (a trimmed llvm-mingw), overrides\ (the
//! port's C, which the code is compiled with), link\librem3d.a (what rem3d.exe exports to it) and
//! realesrgan\ (Real-ESRGAN, which upscales the textures).
//! Into game\ it writes:
//!   <the game>.cci        a copy of the player's file, which rem3d.exe runs (theirs can go)
//!   romfs\                the game's data files, read by the port's file loading and menus
//!   icon.rgba             the game's 48x48 icon, for the window
//!   rem3d_game.dll        the game's code, recompiled by 3dsrecomp and compiled with clang (code.rs)
//!   objects\              its compiled files, so the next setup compiles only what changed
//!   setup.version         which setup finished last, written once the game can be played
//!   textures\             the game's textures upscaled (textures.rs), with textures.version
//!   setup.log             what each run did, the last one at the end
//! The C goes to game\build and is deleted at the end. Exit code 0 = done.
//!
//! The textures come last and are extra: without them (--no-textures, no Vulkan, cut short) the game
//! plays with its own. A later run without --no-textures makes them. A developer's build gets them
//! from `rem3d-setup --only-textures <folder with romfs\> --upscaler <Real-ESRGAN's folder>`
//! (build.ps1 -Textures), which does this step alone.
//!
//! Each step has a mark of its own, written when it's done, and says itself what it needs, never
//! by the release's version: a new release redoes only the steps that changed, and a setup cut
//! short goes on where it was. The copy is compared with the player's file, romfs\.extracted says
//! how the data files were taken out, code.version which code the DLL is (pieces.rs). rem3d.exe
//! checks the same marks. --force redoes them all.
//!
//! Mac and Linux: the same, made into game/ in the folder with the settings and saves (the program's
//! own can't be written to), or where --out says. The compiler is the one --cc names, else the one
//! in zig/ beside this program, else the system's (system/unix.rs). It never asks: the script that
//! starts the package does (tools/release/unix/launcher.sh), which also uses
//!   --ready         ends with 0 when there is nothing to do, with 3 when the setup has to run
//!   --can-compile   ends with 0 when there is a compiler, else says what to do
//!
//! RecompLauncher runs it without a console (tools/release/recomplauncher.json): then it prints
//! `progress <0..1> <text>` lines, a wrong game file ends with `wrong-input game <reason>`, and it
//! never opens a dialog nor waits for Enter.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use recomp3ds::rom::Title;
use sha2::Digest;

use system::{free_memory, free_space, only_one, pause_if_own_window, stdout_is_console, words};

mod code;
mod pictures;
mod pieces;
mod system;
mod texture_set;
mod textures;

const NAME: &str = "RE: The Mercenaries 3D";
const TITLE_ID: u64 = 0x0004_0000_0003_5900;
const WANTED: &str = "This port needs Resident Evil: The Mercenaries 3D, USA, Rev 1, as a decrypted .cci or .3ds file.";
/// written last into game\setup.version
const SETUP: &str = concat!("rem3d-setup ", env!("CARGO_PKG_VERSION"));
/// what the game's copy is called in game\ (rem3d.exe takes the one whose name says Mercenaries)
const COPY_NAME: &str = "Resident Evil - The Mercenaries 3D";
/// room a setup needs beside the game's copy: the data files, and the C (0.4 GB), its objects
/// (0.25) and the DLL (0.2, twice while an old one is there) while it compiles
const ROOM_DATA: u64 = 620 << 20;
const ROOM_CODE: u64 = 1100 << 20;

/// the steps in their order, each with its share of the time a first setup takes, for the progress
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Copy,
    Data,
    Code,
    Textures,
}
const SHARES: [(Step, f64); 4] = [(Step::Copy, 1.0), (Step::Data, 1.0), (Step::Code, 48.0), (Step::Textures, 36.0)];

/// where part (0 to 1) of a step is in the whole setup
fn whole(step: Step, part: f64) -> f64 {
    let all: f64 = SHARES.iter().map(|(_, share)| share).sum();
    let before: f64 = SHARES.iter().take_while(|(other, _)| *other != step).map(|(_, share)| share).sum();
    let own = SHARES.iter().find(|(other, _)| *other == step).map_or(0.0, |(_, share)| *share);
    (before + own * part) / all
}

/// says what starts now
fn step(step: Step, part: f64, text: &str) {
    if stdout_is_console() {
        say(&format!("{text}..."));
    } else {
        say(&format!("progress {:.3} {text}", whole(step, part)));
    }
}

/// marks an end that is neither well nor an error: --ready's no
const NOT_READY: &str = "\u{1}not-ready";
/// marks an error about the game file the player gave (RecompLauncher asks for it again)
const WRONG: &str = "\u{1}wrong-input ";

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn log(text: &str) {
    let text = words(text);
    if let Some(file) = LOG.lock().unwrap().as_mut() {
        let _ = writeln!(file, "{text}");
    }
}

fn say(text: &str) {
    let text = &words(text);
    println!("{text}");
    let _ = std::io::stdout().flush();
    log(text);
}

fn main() {
    let started = Instant::now();
    let result = run(started);
    if result.as_ref().is_err_and(|error| error == NOT_READY) {
        std::process::exit(3);
    }
    if let Err(error) = &result {
        println!();
        match error.strip_prefix(WRONG) {
            Some(reason) => {
                say(&format!("Setup failed: {reason}"));
                if !stdout_is_console() {
                    say(&format!("wrong-input game {reason}"));
                }
            }
            None => say(&format!("Setup failed: {error}")),
        }
    }
    pause_if_own_window();
    std::process::exit(if result.is_ok() { 0 } else { 1 });
}

struct Args {
    game: Option<PathBuf>,
    force: bool,
    textures: bool,
    /// a developer's build: the folder to make only the textures in, and the upscaler's
    only_textures: Option<PathBuf>,
    upscaler: Option<PathBuf>,
    /// the folder to make the game in
    out: Option<PathBuf>,
    /// a C compiler (not on Windows, where the release has its own)
    compiler: Option<PathBuf>,
    /// compilers running at once, at most; none: as many as the PC takes
    jobs: Option<usize>,
    /// only the answer
    ready: bool,
    can_compile: bool,
}

fn args() -> Result<Args, String> {
    let mut args = Args { game: None, force: false, textures: true, only_textures: None, upscaler: None, out: None, compiler: None, jobs: None, ready: false, can_compile: false };
    let mut given = std::env::args_os().skip(1);
    while let Some(arg) = given.next() {
        // --name=value too
        let (name, joined) = match arg.to_str().filter(|arg| arg.starts_with("--")).and_then(|arg| arg.split_once('=')) {
            Some((name, value)) => (Some(name), Some(std::ffi::OsString::from(value))),
            None => (arg.to_str(), None),
        };
        let mut value = |what: &str| joined.clone().or_else(|| given.next()).filter(|value| !value.is_empty()).ok_or(what.to_owned());
        match name {
            Some("--out") => args.out = Some(value("--out needs a folder")?.into()),
            Some("--jobs") => {
                let count = value("--jobs needs a number")?;
                args.jobs = Some(count.to_str().and_then(|count| count.parse().ok()).filter(|count| *count > 0).ok_or("--jobs needs a number from 1 up")?);
            }
            Some("--cc") if cfg!(not(windows)) => args.compiler = Some(value("--cc needs a C compiler")?.into()),
            Some("--ready") => args.ready = true,
            Some("--can-compile") => args.can_compile = true,
            Some("--force") => args.force = true,
            Some("--no-textures") => args.textures = false,
            Some("--only-textures") => args.only_textures = Some(value("--only-textures needs a folder")?.into()),
            Some("--upscaler") => args.upscaler = Some(value("--upscaler needs a folder")?.into()),
            Some("--help" | "-h" | "/?") => {
                say(&format!("{NAME} setup\n\n  rem3d-setup.exe [<game file>] [--force] [--no-textures] [--out <folder>] [--jobs <n>]\n\n{WANTED}\nWithout a file it looks beside this program, then asks.\nAfter an update only what changed is made again. --force makes everything again.\n--no-textures leaves the textures as the game has them; run it again without to upscale them.\n--out is the folder to make the game in, --jobs how many compilers may run at once."));
                std::process::exit(0);
            }
            Some(other) if other.starts_with("--") => return Err(format!("unknown option {other} (see --help)")),
            _ if args.game.is_none() => args.game = Some(PathBuf::from(arg)),
            _ => return Err("give one game file at most (see --help)".to_owned()),
        }
    }
    Ok(args)
}

fn run(started: Instant) -> Result<(), String> {
    let args = args()?;
    let exe = std::env::current_exe().map_err(|e| format!("this program's folder is unknown: {e}"))?;
    let root = exe.parent().ok_or("this program's folder is unknown")?.to_path_buf();
    let out = match &args.out {
        Some(out) => std::path::absolute(out).map_err(|e| format!("{}: {e}", out.display()))?,
        None => made_in(&root)?,
    };
    if let Some(jobs) = args.jobs {
        // the textures' part of it (code.rs starts the compilers)
        let _ = rayon::ThreadPoolBuilder::new().num_threads(jobs).build_global();
    }
    let upscaler = args.upscaler.clone().unwrap_or_else(|| root.join("realesrgan"));
    if let Some(dir) = &args.only_textures {
        return only_textures(dir, &upscaler, args.force);
    }

    if args.can_compile {
        return system::compiler(&root, args.compiler.as_deref()).map(|_| ());
    }
    if args.ready {
        return if ready(&root, &out, &upscaler) { Ok(()) } else { Err(NOT_READY.to_owned()) };
    }

    say(&format!("{NAME} setup ({SETUP})"));
    say("It recompiles the game on this PC from your own copy of it. Nothing is downloaded.\n");

    // the release's own pieces
    let compiler = system::compiler(&root, args.compiler.as_deref())?;
    let program = if cfg!(windows) { "rem3d.exe" } else { "rem3d" };
    if !root.join(program).exists() {
        return Err(format!("{program} is missing from {}. Unzip the whole release again, into a folder of its own.", root.display()));
    }

    let pieces = pieces::read(&root)?;

    std::fs::create_dir_all(&out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
    let _only = only_one(&out)?;
    // each run adds to it, so a later "set up already" keeps what the setup itself said
    *LOG.lock().unwrap() = std::fs::OpenOptions::new().create(true).append(true).open(out.join("setup.log")).ok();
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
    log(&format!("\n== {SETUP}, in {} (Unix time {when})", root.display()));

    // the game itself, and the textures, which it can do without
    let playable = set_up(&out, &pieces);
    if playable && !args.textures {
        textures::skip(&out);
    }
    let done = playable && (!args.textures || textures::made(&out, &upscaler));
    let game = match args.game {
        Some(game) => Some(game),
        None if done && !args.force => {
            say(&format!("The game is set up already. Start rem3d.exe to play.\n(To set it up again: rem3d-setup.exe --force)"));
            return Ok(());
        }
        None => find_game(&root, &out),
    };
    let game = match game {
        Some(game) => game,
        None if cfg!(not(windows)) || !stdout_is_console() => return Err(format!("{WRONG}no game file was given. {WANTED}")),
        None => {
            say("Pick your game file in the window that opened (a decrypted .cci or .3ds).");
            system::pick_game()
                .ok_or(format!("{WRONG}no game file was picked. {WANTED}"))?
        }
    };
    let game = std::path::absolute(&game).unwrap_or(game);

    say(&format!("Game file: {}", game.display()));
    let title = check_game(&game).map_err(|e| format!("{WRONG}{e}"))?;
    say("  It is RE: The Mercenaries 3D, USA, Rev 1.");
    if done && !args.force {
        say(&format!("\nThe game is set up already. Start rem3d.exe to play.\n(To set it up again: rem3d-setup.exe --force)"));
        return Ok(());
    }

    if playable && !args.force {
        // only the textures are left to do, and the game can be played meanwhile
        say("The game itself is set up already.");
        textures::make(&out.join("romfs"), &upscaler, &out);
        finished(started);
        return Ok(());
    }

    // a setup cut short is never taken for a finished one
    let _ = std::fs::remove_file(out.join("setup.version"));
    if args.force {
        for dir in ["romfs", "objects"] {
            let _ = std::fs::remove_dir_all(out.join(dir));
        }
        let _ = std::fs::remove_file(out.join("code.version"));
        if args.textures {
            textures::forget(&out);
        }
    }
    if let Some(free) = free_space(&out) {
        let needed = needed(&game, &out);
        if free < needed {
            return Err(format!(
                "there isn't enough free space on the drive of {}: it needs about {:.1} GB, there are {:.1} GB.",
                out.parent().unwrap_or(&out).display(),
                needed as f64 / 1e9,
                free as f64 / 1e9
            ));
        }
    }

    // 1. the copy rem3d.exe plays
    let ext = game.extension().and_then(|ext| ext.to_str()).unwrap_or("cci").to_ascii_lowercase();
    let copy = out.join(format!("{COPY_NAME}.{ext}"));
    if same_file(&game, &copy) || same_content(&game, &copy) {
        say("Game file's copy: there already.");
    } else {
        // the data files come from the copy
        let _ = std::fs::remove_file(out.join("romfs").join(".extracted"));
        // only one copy in game\, whatever it's called (but never the player's file itself)
        for old in games_in(&out) {
            if old != copy && !same_file(&old, &game) {
                let _ = std::fs::remove_file(old);
            }
        }
        copy_with_progress(&game, &copy)?;
    }
    drop(title);
    let title = Title::load(&copy).map_err(|e| format!("the copy in game\\ can't be read: {e}"))?;

    // 2. the data files
    let romfs = out.join("romfs");
    if pieces::romfs_made(&out) {
        say("Data files: there already.");
    } else {
        extract_romfs(&title, &romfs)?;
    }

    // 3. the icon
    match icon(&copy) {
        Some(rgba) => {
            let _ = std::fs::write(out.join("icon.rgba"), rgba);
        }
        None => log("no icon in the game's ExeFS"),
    }

    // 4. the code
    if pieces::code_made(&out, &pieces.id, true) {
        say("The game's code: there already.");
    } else {
        code::make(&copy, &root, &compiler, args.jobs, &pieces, &out)?;
    }

    std::fs::write(out.join("setup.version"), SETUP).map_err(|e| format!("could not write game\\setup.version: {e}"))?;

    // 5. the textures: whatever comes of it, the game can be played now
    if !args.textures {
        textures::skip(&out);
        say("Textures: left as they are (--no-textures).");
    } else if textures::made(&out, &upscaler) {
        say("Textures: there already.");
    } else {
        textures::make(&romfs, &upscaler, &out);
    }
    finished(started);
    Ok(())
}

/// build.ps1 -Textures: a developer's build\ has romfs\ but nothing else of a release's game\
fn only_textures(dir: &Path, upscaler: &Path, force: bool) -> Result<(), String> {
    let _only = only_one(dir)?;
    if force {
        textures::forget(dir);
    }
    if textures::made(dir, upscaler) {
        say("Textures: there already.");
        return Ok(());
    }
    textures::make(&dir.join("romfs"), upscaler, dir);
    texture_set::whole(dir).map(|_| ())
}

fn finished(started: Instant) {
    if !stdout_is_console() {
        say("progress 1.000 Done");
    }
    let took = started.elapsed().as_secs();
    say(&format!("\nDone in {}:{:02}. Start rem3d.exe to play.", took / 60, took % 60));
    // (RecompLauncher, which runs it without a console, gives rem3d.exe a folder of its own)
    let saves = system::data_home().map(|dir| dir.join("REM3D")).filter(|_| stdout_is_console());
    if let Some(saves) = saves {
        say(&format!("Your saves and settings will be in {}.", saves.display()));
    }
}

/// where the game is made when nothing says otherwise: beside this program, or off Windows in the
/// folder with the settings and saves, as rem3d looks for it (launcher/src/places.rs)
fn made_in(root: &Path) -> Result<PathBuf, String> {
    if cfg!(windows) {
        return Ok(root.join("game"));
    }
    let home = system::data_home().ok_or("the folder for programs' data is unknown (is HOME set?); name one with --out")?;
    Ok(home.join("REM3D").join("game"))
}

/// --ready: can the game start as it is, by what rem3d checks. Textures that couldn't be made are no
/// reason to try at every start
fn ready(root: &Path, out: &Path, upscaler: &Path) -> bool {
    let Ok(pieces) = pieces::read(root) else { return false };
    out.join("setup.version").is_file()
        && pieces::romfs_made(out)
        && !games_in(out).is_empty()
        && pieces::code_made(out, &pieces.id, false)
        && textures::settled(out, upscaler)
}

/// does game\ have all this release needs, from a setup that finished
fn set_up(out: &Path, pieces: &pieces::Pieces) -> bool {
    out.join("setup.version").is_file() && pieces::romfs_made(out) && !games_in(out).is_empty() && pieces::code_made(out, &pieces.id, true)
}

fn games_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut games: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .filter(|path| {
            let ext = path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
            matches!(ext.as_deref(), Some("cci" | "3ds"))
        })
        .collect();
    games.sort();
    games
}

/// a game file beside this program (the Mercenaries' by name first, any other when it's the only
/// one), else the copy an earlier setup kept
fn find_game(root: &Path, out: &Path) -> Option<PathBuf> {
    for dir in [root, out] {
        let games = games_in(dir);
        let named = games.iter().find(|path| path.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().contains("mercenaries")));
        if let Some(game) = named.cloned().or_else(|| (games.len() == 1).then(|| games[0].clone())) {
            return Some(game);
        }
    }
    None
}

/// the game, if it's the one this port is for
fn check_game(game: &Path) -> Result<Title, String> {
    if !game.is_file() {
        return Err(format!("{} isn't there. {WANTED}", game.display()));
    }
    let ext = game.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
    if !matches!(ext.as_deref(), Some("cci" | "3ds")) {
        return Err(format!("{} isn't a .cci or .3ds file. {WANTED}", game.display()));
    }
    let title = Title::load(game).map_err(|e| {
        let e = e.to_string();
        if e.contains("encrypted") {
            format!("the game file is encrypted ({e}). It has to be a decrypted dump. {WANTED}")
        } else {
            format!("this isn't a 3DS game file that can be read ({e}). {WANTED}")
        }
    })?;
    if title.program_id() != TITLE_ID {
        return Err(format!("this is another game (title id {:016X}; The Mercenaries 3D, USA, is {TITLE_ID:016X}). {WANTED}", title.program_id()));
    }
    let code = title.code().map_err(|e| format!("the game's code can't be read ({e}); the file may be damaged. {WANTED}"))?;
    let hash = pieces::hex(&sha2::Sha256::digest(&code));
    if hash != pieces::CODE_SHA256 {
        return Err(format!(
            "this is The Mercenaries 3D, but not the USA Rev 1 version (or the file is modified or damaged); its code's SHA-256 is {hash}. {WANTED}"
        ));
    }
    Ok(title)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// is the copy the player's file, byte for byte
fn same_content(game: &Path, copy: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (std::fs::File::open(game), std::fs::File::open(copy)) else { return false };
    let size = |file: &std::fs::File| file.metadata().map(|m| m.len()).ok();
    if size(&a).is_none() || size(&a) != size(&b) {
        return false;
    }
    let mut left = size(&a).unwrap_or(0);
    step(Step::Copy, 0.0, "Checking the copy in game\\");
    let (mut one, mut two) = (vec![0u8; 8 << 20], vec![0u8; 8 << 20]);
    while left > 0 {
        let count = left.min(one.len() as u64) as usize;
        if a.read_exact(&mut one[..count]).is_err() || b.read_exact(&mut two[..count]).is_err() || one[..count] != two[..count] {
            return false;
        }
        left -= count as u64;
    }
    true
}

/// the room the steps still to do take
fn needed(game: &Path, out: &Path) -> u64 {
    let size = |path: &Path| std::fs::metadata(path).map_or(0, |m| m.len());
    let copies: u64 = games_in(out).iter().map(|copy| size(copy)).sum();
    let copy = size(game).saturating_sub(copies);
    let data = if pieces::romfs_made(out) { 0 } else { ROOM_DATA };
    let objects: u64 = std::fs::read_dir(out.join("objects")).into_iter().flatten().flatten().map(|entry| size(&entry.path())).sum();
    copy + data + ROOM_CODE.saturating_sub(objects)
}

/// one line that keeps changing in a console, a line every tenth otherwise
struct Progress {
    what: String,
    console: bool,
    shown: Option<usize>,
    /// where it is in the whole setup, for RecompLauncher's progress lines
    from: f64,
    to: f64,
}

impl Progress {
    /// from and to are parts (0 to 1) of the step
    fn new(what: &str, step: Step, from: f64, to: f64) -> Progress {
        log(what);
        Progress { what: words(what), console: stdout_is_console(), shown: None, from: whole(step, from), to: whole(step, to) }
    }

    fn show(&mut self, done: u64, total: u64, detail: &str) {
        let percent = (done * 100).checked_div(total).unwrap_or(100) as usize;
        if self.console {
            print!("\r{}: {percent:3}%  {detail}        ", self.what);
            let _ = std::io::stdout().flush();
        } else if self.shown.is_none_or(|shown| percent > shown) {
            let whole = self.from + (self.to - self.from) * percent as f64 / 100.0;
            println!("progress {whole:.3} {}: {detail}", self.what);
            let _ = std::io::stdout().flush();
        }
        self.shown = Some(percent);
    }

    fn finish(&mut self, detail: &str) {
        if self.console {
            println!("\r{}: done. {detail}                              ", self.what);
        } else {
            println!("{}: done. {detail}", self.what);
        }
        log(&format!("{}: done. {detail}", self.what));
    }
}

fn copy_with_progress(from: &Path, to: &Path) -> Result<(), String> {
    let partial = to.with_extension("partial");
    let mut source = std::fs::File::open(from).map_err(|e| format!("could not open {}: {e}", from.display()))?;
    let total = source.metadata().map(|m| m.len()).unwrap_or(0);
    let mut target = std::fs::File::create(&partial).map_err(|e| format!("could not write {}: {e}", partial.display()))?;
    let mut progress = Progress::new("Copying the game file into game\\", Step::Copy, 0.0, 1.0);
    let mut buffer = vec![0u8; 8 << 20];
    let mut copied = 0u64;
    loop {
        let read = source.read(&mut buffer).map_err(|e| format!("could not read {}: {e}", from.display()))?;
        if read == 0 {
            break;
        }
        target.write_all(&buffer[..read]).map_err(|e| format!("could not write {}: {e}", partial.display()))?;
        copied += read as u64;
        progress.show(copied, total, &format!("{} of {} MB", copied >> 20, total >> 20));
    }
    drop(target);
    std::fs::rename(&partial, to).map_err(|e| format!("could not write {}: {e}", to.display()))?;
    progress.finish(&format!("{} MB", total >> 20));
    Ok(())
}

/// the RomFS as files under dir (tools/romfs.py); .extracted marks it finished
fn extract_romfs(title: &Title, dir: &Path) -> Result<(), String> {
    let romfs = title.romfs.as_ref().ok_or("the game file has no data files (RomFS)")?;
    let _ = std::fs::remove_dir_all(dir);
    let root = romfs.root().map_err(|e| e.to_string())?;
    // every file first, for the progress
    let mut files = Vec::new();
    let mut pending = vec![(dir.to_path_buf(), root)];
    while let Some((path, entry)) = pending.pop() {
        for (_, file) in romfs.files(&entry) {
            files.push((path.join(&file.name), file));
        }
        for (_, child) in romfs.subdirs(&entry) {
            // a nameless folder holds the root's contents
            let at = if child.name.is_empty() { path.clone() } else { path.join(&child.name) };
            pending.push((at, child));
        }
    }
    let total: u64 = files.iter().map(|(_, file)| file.data_size).sum();
    let mut progress = Progress::new("Extracting the game's data files", Step::Data, 0.0, 1.0);
    let mut written = 0u64;
    for (path, file) in &files {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        let mut target = std::fs::File::create(path).map_err(|e| format!("could not write {}: {e}", path.display()))?;
        let mut offset = 0u64;
        while offset < file.data_size {
            let chunk = (file.data_size - offset).min(8 << 20) as usize;
            let bytes = title.read_romfs(file, offset, chunk).ok_or_else(|| format!("could not read {} from the game file", file.name))?;
            target.write_all(&bytes).map_err(|e| format!("could not write {}: {e}", path.display()))?;
            offset += chunk as u64;
            written += chunk as u64;
            progress.show(written, total, &format!("{} MB", written >> 20));
        }
    }
    std::fs::write(dir.join(".extracted"), pieces::ROMFS_MADE[0]).map_err(|e| format!("could not write {}: {e}", dir.display()))?;
    progress.finish(&format!("{} files, {} MB", files.len(), total >> 20));
    Ok(())
}

/// the 48x48 icon from the ExeFS's SMDH as RGBA (tools/icon.py)
fn icon(game: &Path) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(game).ok()?;
    let mut read = |at: u64, len: usize| -> Option<Vec<u8>> {
        let mut bytes = vec![0u8; len];
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    };
    let u32_at = |bytes: &[u8], at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let ncsd = read(0, 0x200)?;
    let part0 = if &ncsd[0x100..0x104] == b"NCSD" { u32_at(&ncsd, 0x120) as u64 * 0x200 } else { 0 };
    let ncch = read(part0, 0x200)?;
    if &ncch[0x100..0x104] != b"NCCH" {
        return None;
    }
    let exefs = part0 + u32_at(&ncch, 0x1A0) as u64 * 0x200;
    let table = read(exefs, 0x200)?;
    let (offset, size) = (0..10).map(|k| &table[k * 16..k * 16 + 16]).find(|entry| entry.starts_with(b"icon\0")).map(|entry| (u32_at(entry, 8), u32_at(entry, 12)))?;
    const LARGE: usize = 0x24C0;
    if (size as usize) < LARGE + 48 * 48 * 2 {
        return None;
    }
    let smdh = read(exefs + 0x200 + offset as u64, size as usize)?;
    let morton = |x: usize, y: usize| (0..3).fold(0, |i, bit| i | ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1));
    let mut rgba = Vec::with_capacity(48 * 48 * 4);
    for y in 0..48 {
        for x in 0..48 {
            let tile = (y / 8) * 6 + x / 8;
            let at = LARGE + (tile * 64 + morton(x % 8, y % 8)) * 2;
            let v = u16::from_le_bytes([smdh[at], smdh[at + 1]]) as u32;
            let (r, g, b) = (v >> 11, (v >> 5) & 63, v & 31);
            rgba.extend([(r * 255 / 31) as u8, (g * 255 / 63) as u8, (b * 255 / 31) as u8, 255]);
        }
    }
    Some(rgba)
}
