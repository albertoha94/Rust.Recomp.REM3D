//! rem3d-setup: the setup step of a release. It makes the game on the player's PC from their own
//! copy of it; the release itself holds nothing of the game (no code, no data, no icon).
//!
//!   rem3d-setup.exe [<game file>] [--force]
//!
//! The game file is a decrypted dump of RE: The Mercenaries 3D, USA, Rev 1 (.cci or .3ds): the one
//! given, else one beside this program or kept in game\ from an earlier setup, else picked in a
//! dialog. Beside this program the release has clang\ (a trimmed llvm-mingw), overrides\ (the
//! port's C, which the code is compiled with) and link\librem3d.a (what rem3d.exe exports to it).
//! Into game\ it writes:
//!   <the game>.cci        a copy of the player's file, which rem3d.exe runs (theirs can go)
//!   romfs\                the game's data files, read by the port's file loading and menus
//!   icon.rgba             the game's 48x48 icon, for the window
//!   rem3d_game.dll        the game's code, recompiled by 3dsrecomp and compiled with clang
//!   setup.version         which setup made it, written last: rem3d.exe starts only with it, and
//!                         a second run with the same version has nothing to do (--force redoes it)
//!   setup.log             what each run did, the last one at the end
//! The C and object files go to game\build and are deleted at the end. Exit code 0 = done.
//!
//! RecompLauncher runs it without a console (tools/release/recomplauncher.json): then it prints
//! `progress <0..1> <text>` lines, a wrong game file ends with `wrong-input game <reason>`, and it
//! never opens a dialog nor waits for Enter.

use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use recomp3ds::build::{self, Event};
use recomp3ds::compile::{self, Compiler};
use recomp3ds::rom::Title;
use sha2::Digest;

const NAME: &str = "RE: The Mercenaries 3D";
const TITLE_ID: u64 = 0x0004_0000_0003_5900;
/// the decompressed .code of USA Rev 1, which the overrides' addresses are for (tools/extract.py)
const CODE_SHA256: &str = "374f6878d5c032c9a40be8cd9d138aab4c47a5a70f5202c0e7afea8457fcea2b";
const WANTED: &str = "This port needs Resident Evil: The Mercenaries 3D, USA, Rev 1, as a decrypted .cci or .3ds file.";
/// written last into game\setup.version, and what rem3d.exe of the same release looks for
const SETUP: &str = concat!("rem3d-setup ", env!("CARGO_PKG_VERSION"));
/// what the game's copy is called in game\ (rem3d.exe takes the one whose name says Mercenaries)
const COPY_NAME: &str = "Resident Evil - The Mercenaries 3D";
/// room a setup needs: the copy (1 GiB), the data files (0.6), the C and objects while it compiles (0.9)
const ROOM: u64 = 3 << 30;

/// marks an error about the game file the player gave (RecompLauncher asks for it again)
const WRONG: &str = "\u{1}wrong-input ";

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn log(text: &str) {
    if let Some(file) = LOG.lock().unwrap().as_mut() {
        let _ = writeln!(file, "{text}");
    }
}

fn say(text: &str) {
    println!("{text}");
    let _ = std::io::stdout().flush();
    log(text);
}

fn main() {
    let started = Instant::now();
    let result = run(started);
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
}

fn args() -> Result<Args, String> {
    let mut args = Args { game: None, force: false };
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("--force") => args.force = true,
            Some("--help" | "-h" | "/?") => {
                println!("{NAME} setup\n\n  rem3d-setup.exe [<game file>] [--force]\n\n{WANTED}\nWithout a file it looks beside this program, then asks.\n--force sets the game up again even when it is already.");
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
    let out = root.join("game");

    say(&format!("{NAME} setup ({SETUP})"));
    say("It recompiles the game on this PC from your own copy of it. Nothing is downloaded.\n");

    // the release's own pieces
    let clang = root.join("clang").join("bin").join("clang.exe");
    let overrides = root.join("overrides");
    let import = root.join("link").join("librem3d.a");
    for (piece, what) in [(&clang, "clang\\bin\\clang.exe"), (&overrides, "overrides\\"), (&import, "link\\librem3d.a"), (&root.join("rem3d.exe"), "rem3d.exe")] {
        if !piece.exists() {
            return Err(format!("{what} is missing from {}. Unzip the whole release again, into a folder of its own.", root.display()));
        }
    }

    std::fs::create_dir_all(&out).map_err(|e| format!("could not create {}: {e}", out.display()))?;
    // each run adds to it, so a later "set up already" keeps what the setup itself said
    *LOG.lock().unwrap() = std::fs::OpenOptions::new().create(true).append(true).open(out.join("setup.log")).ok();
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
    log(&format!("\n== {SETUP}, in {} (Unix time {when})", root.display()));

    let done = set_up(&out);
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
        None if !stdout_is_console() => return Err(format!("{WRONG}no game file was given. {WANTED}")),
        None => {
            say("Pick your game file in the window that opened (a decrypted .cci or .3ds).");
            rfd::FileDialog::new()
                .set_title("Where is RE: The Mercenaries 3D (USA, Rev 1)?")
                .add_filter("3DS game", &["cci", "3ds"])
                .pick_file()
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

    // a setup cut short is never taken for a finished one
    let _ = std::fs::remove_file(out.join("setup.version"));
    if let Some(free) = free_space(&out) {
        let needed = ROOM.saturating_sub(already_there(&out));
        if free < needed {
            return Err(format!(
                "there isn't enough free space on the drive of {}: it needs about {:.1} GB, there are {:.1} GB.",
                root.display(),
                needed as f64 / 1e9,
                free as f64 / 1e9
            ));
        }
    }

    // 1. the copy rem3d.exe plays
    let ext = game.extension().and_then(|ext| ext.to_str()).unwrap_or("cci").to_ascii_lowercase();
    let copy = out.join(format!("{COPY_NAME}.{ext}"));
    if !same_file(&game, &copy) {
        // only one copy in game\, whatever it's called
        for old in games_in(&out) {
            if old != copy {
                let _ = std::fs::remove_file(old);
            }
        }
        copy_with_progress(&game, &copy)?;
    }
    drop(title);
    let title = Title::load(&copy).map_err(|e| format!("the copy in game\\ can't be read: {e}"))?;

    // 2. the data files
    let romfs = out.join("romfs");
    if std::fs::read_to_string(romfs.join(".extracted")).is_ok_and(|made| made.trim() == SETUP) {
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
    recompile(&copy, &overrides, &clang, &import, &out)?;

    std::fs::write(out.join("setup.version"), SETUP).map_err(|e| format!("could not write game\\setup.version: {e}"))?;
    if !stdout_is_console() {
        say("progress 1.000 Done");
    }
    let took = started.elapsed().as_secs();
    say(&format!("\nDone in {}:{:02}. Start rem3d.exe to play.", took / 60, took % 60));
    // (RecompLauncher, which runs it without a console, gives rem3d.exe a folder of its own)
    let saves = std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("REM3D")).filter(|_| stdout_is_console());
    if let Some(saves) = saves {
        say(&format!("Your saves and settings will be in {}.", saves.display()));
    }
    Ok(())
}

/// is game\ set up by this version
fn set_up(out: &Path) -> bool {
    std::fs::read_to_string(out.join("setup.version")).is_ok_and(|made| made.trim() == SETUP)
        && out.join("rem3d_game.dll").is_file()
        && out.join("romfs").join(".extracted").is_file()
        && !games_in(out).is_empty()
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
    let hash: String = sha2::Sha256::digest(&code).iter().map(|byte| format!("{byte:02x}")).collect();
    if hash != CODE_SHA256 {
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

/// bytes already in game\ that a new setup reuses or replaces
fn already_there(out: &Path) -> u64 {
    let copy: u64 = games_in(out).iter().filter_map(|game| std::fs::metadata(game).ok()).map(|m| m.len()).sum();
    let romfs = if out.join("romfs").join(".extracted").is_file() { 600 << 20 } else { 0 };
    copy + romfs
}

/// one line that keeps changing in a console, a line every tenth otherwise
struct Progress {
    what: String,
    console: bool,
    shown: Option<usize>,
    /// the part of the whole setup it is, for RecompLauncher's progress lines
    from: f64,
    to: f64,
}

impl Progress {
    fn new(what: &str, from: f64, to: f64) -> Progress {
        log(what);
        Progress { what: what.to_owned(), console: stdout_is_console(), shown: None, from, to }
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
    let mut progress = Progress::new("Copying the game file into game\\", 0.0, 0.04);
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
    let mut progress = Progress::new("Extracting the game's data files", 0.04, 0.10);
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
    std::fs::write(dir.join(".extracted"), SETUP).map_err(|e| format!("could not write {}: {e}", dir.display()))?;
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

/// 3dsrecomp's C for the game, with overrides\, compiled and linked into game\rem3d_game.dll
fn recompile(game: &Path, overrides: &Path, clang: &Path, import: &Path, out: &Path) -> Result<(), String> {
    let work = out.join("build");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("could not create {}: {e}", work.display()))?;

    // 3dsrecomp also takes in %APPDATA%\3dsrecomp\*.hints, which Zakuro leaves on a PC that played
    // the game in it; an empty folder instead, so every PC builds the same code (as build.ps1 does)
    let empty = work.join("empty-appdata");
    std::fs::create_dir_all(&empty).map_err(|e| format!("could not create {}: {e}", empty.display()))?;
    let appdata = std::env::var_os("APPDATA");
    std::env::set_var("APPDATA", &empty);
    say(if stdout_is_console() { "Writing the game's code as C (3dsrecomp)..." } else { "progress 0.100 Writing the game's code as C (3dsrecomp)" });
    let generated = build::generate(game, |_| work.clone(), Some(overrides), recomp3ds::Mods::default(), &|event| match event {
        Event::Note(note) => log(&format!("3dsrecomp: {note}")),
        Event::Generated { files, bytes, overrides } => log(&format!("3dsrecomp: {files} files, {} MB of C, {overrides} overrides", bytes >> 20)),
        _ => {}
    });
    match appdata {
        Some(appdata) => std::env::set_var("APPDATA", appdata),
        None => std::env::remove_var("APPDATA"),
    }
    let generated = generated?;

    let compiler = Compiler::new(clang, &[]);
    if !compiler.runs() {
        return Err(format!("the bundled compiler ({}) doesn't run. Unzip the whole release again.", clang.display()));
    }
    let total = generated.sources.len();
    let progress = Mutex::new(Progress::new("Compiling the game's code", 0.13, 0.97));
    let last = AtomicUsize::new(0);
    let compiled = Instant::now();
    let objects = compile::objects(
        &compiler,
        &generated.dir,
        &generated.sources,
        &|done, total| {
            if done > last.fetch_max(done, Ordering::Relaxed) {
                progress.lock().unwrap().show(done as u64, total as u64, &format!("{done} of {total} files"));
            }
            true
        },
        true,
    )
    .map_err(|e| format!("compiling failed: {e} (the compiler's messages are above)"))?;
    let took = compiled.elapsed().as_secs();
    progress.lock().unwrap().finish(&format!("{total} files in {}:{:02}", took / 60, took % 60));

    say(if stdout_is_console() { "Linking rem3d_game.dll..." } else { "progress 0.970 Linking rem3d_game.dll" });
    // a response file of names inside the work folder, however long its path (a Windows command
    // line ends at 32,767 characters, and the objects sit in two folders: code and overrides)
    let names: Vec<String> = objects
        .iter()
        .map(|object| object.strip_prefix(&generated.dir).unwrap_or(object).to_string_lossy().replace('\\', "/"))
        .collect();
    let list: String = names.iter().map(|name| format!("\"{name}\"\n")).collect();
    std::fs::write(work.join("objects.rsp"), list).map_err(|e| format!("could not write the object list: {e}"))?;
    std::fs::copy(import, work.join("librem3d.a")).map_err(|e| format!("could not copy {}: {e}", import.display()))?;
    let output = std::process::Command::new(clang)
        .current_dir(&generated.dir)
        .args(["-shared", "-static", "-s", "-o", "rem3d_game.dll", "@objects.rsp", "librem3d.a"])
        .output()
        .map_err(|e| format!("linking failed: {e}"))?;
    log(&String::from_utf8_lossy(&output.stdout));
    log(&String::from_utf8_lossy(&output.stderr));
    if !output.status.success() {
        return Err(format!("linking failed ({}): {}", output.status, String::from_utf8_lossy(&output.stderr).lines().take(5).collect::<Vec<_>>().join(" / ")));
    }
    let dll = out.join("rem3d_game.dll");
    let _ = std::fs::remove_file(&dll);
    std::fs::rename(generated.dir.join("rem3d_game.dll"), &dll).map_err(|e| format!("could not move rem3d_game.dll into game\\: {e}"))?;
    say(&format!("  game\\rem3d_game.dll: {} MB", std::fs::metadata(&dll).map(|m| m.len() >> 20).unwrap_or(0)));
    // the C and objects (about 0.9 GB) are no longer needed
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
    fn GetConsoleMode(handle: *mut std::ffi::c_void, mode: *mut u32) -> i32;
}

fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    // SAFETY: a NUL-ended path and a u64 to fill in
    (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
}

fn stdout_is_console() -> bool {
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    let mut mode = 0;
    // SAFETY: the standard handle and a u32 to fill in
    unsafe { GetConsoleMode(GetStdHandle(STD_OUTPUT_HANDLE), &mut mode) != 0 }
}

/// started from Explorer, the console window would close before anyone read it
fn pause_if_own_window() {
    let mut list = [0u32; 2];
    // SAFETY: room for two ids
    let count = unsafe { GetConsoleProcessList(list.as_mut_ptr(), 2) };
    if count == 1 && stdout_is_console() {
        println!("\nPress Enter to close this window.");
        let _ = std::io::stdin().lock().read_line(&mut String::new());
    }
}
