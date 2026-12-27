//! game\rem3d_game.dll: 3dsrecomp's C for the game with the release's overrides, compiled with the
//! bundled clang and linked. The objects stay in game\objects, so the next setup compiles only
//! what changed.
//!
//! An object is reused only for the same input. Its name is <key>-<sum>.o:
//!   key   a hash over all that decides what the compiler makes: the compiler (clang\bin, every
//!         file), its flags, and the text it reads, headers included (`unit` and `whole` below)
//!   sum   a hash over the object itself, checked before each use, so damage is found
//! Both are the first 128 bits of a SHA-256. A file gets such a name only once it is complete.
//! Times and version numbers are never looked at.
//!
//! 3dsrecomp's files all include functions.h, which declares every function of the game, and
//! number the functions from the first to the last, and hold a fixed amount of code each: one new
//! override can change every file. So they are changed before they are compiled:
//!   `regroup`  the files are cut at functions chosen by name, not by how much came before
//!   `unit`     each holds only the declarations it uses, and counts from its own first function,
//!              by names that entries.c gives their place
//! The compiler reads that same text, so a declaration missed here is a compile error, never a
//! wrong object. How this was checked: PORT_ROADMAP.md, Releases.
//!
//! Mac and Linux: the same into librem3d_game.dylib or .so (pieces.rs), with the package's or the
//! system's compiler (system/unix.rs), which its --version tells apart. There the library is linked
//! without the program: rem3d gives it its functions when it loads it.
//!
//! This file's text is part of the code's id (pieces.rs): changing it, comments too, makes the next
//! release run a (short) setup.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use recomp3ds::build::{self, Event};
use sha2::{Digest, Sha256};

use crate::pieces::{self, hex, part, LIBRARY};
use crate::system::{low_priority, HINTS_IN};
use crate::{log, say, step, Progress, Step};

/// 3dsrecomp's own flags (its compile.rs): floats must round as the console's do
const FLAGS: &[&str] = if cfg!(windows) {
    &["-O2", "-ffp-contract=off", "-fno-math-errno", "-w"]
} else {
    &["-O2", "-ffp-contract=off", "-fno-math-errno", "-w", "-fPIC", "-fvisibility=hidden"]
};
/// no time in the DLL: the same input makes the same file
const LINK: &[&str] = if cfg!(windows) {
    &["-shared", "-static", "-s", "-Wl,--no-insert-timestamp"]
} else if cfg!(target_os = "macos") {
    &["-dynamiclib", "-Wl,-x", "-Wl,-install_name,@rpath/librem3d_game.dylib"]
} else {
    &["-shared", "-s"]
};
/// what C puts before a name: names in __asm__ need it too
const UNDERSCORE: &str = if cfg!(target_os = "macos") { "_" } else { "" };
/// what clang and lld would also take their options and folders from
const CLANG_VARIABLES: [&str; 10] = [
    "CCC_OVERRIDE_OPTIONS",
    "CPATH",
    "C_INCLUDE_PATH",
    "COMPILER_PATH",
    "GCC_EXEC_PREFIX",
    "INCLUDE",
    "LIB",
    "LIBRARY_PATH",
    "SOURCE_DATE_EPOCH",
    "LLD_VERSION",
];
/// 3dsrecomp's measure of a compiler's memory, per byte of C, and what it leaves for the rest
const MEMORY_PER_BYTE: u64 = 600;
const MEMORY_LEFT: u64 = 1 << 30;

/// a file to compile, in the work folder
struct Unit {
    source: String,
    key: String,
    size: u64,
}

fn clang(program: &Path, work: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(work);
    for name in CLANG_VARIABLES {
        command.env_remove(name);
    }
    if cfg!(not(windows)) {
        // Zig's scratch (about 240 MB) goes with the work folder
        for name in ["ZIG_GLOBAL_CACHE_DIR", "ZIG_LOCAL_CACHE_DIR"] {
            command.env(name, work.join("zig-cache"));
        }
    }
    command
}

/// makes game\rem3d_game.dll and its marker, code.version, with the C compiler program, jobs of it at
/// once at most
pub fn make(game: &Path, root: &Path, program: &Path, jobs: Option<usize>, pieces: &pieces::Pieces, out: &Path) -> Result<(), String> {
    let work = out.join("build");
    let _ = std::fs::remove_dir_all(&work);
    // 3dsrecomp also takes in %APPDATA%\3dsrecomp\*.hints, which Zakuro leaves on a PC that played
    // the game in it; an empty folder instead, so every PC builds the same code (as build.ps1 does).
    // system.rs has the variable that leads there on each system
    let empty = work.join("empty-appdata");
    // only this release's overrides: an unzip over an older one leaves its files there
    let overrides = work.join("overrides");
    for dir in [&empty, &overrides] {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    for name in &pieces.overrides {
        std::fs::copy(root.join("overrides").join(name), overrides.join(name)).map_err(|e| format!("could not copy overrides\\{name}: {e}"))?;
    }

    let appdata = std::env::var_os(HINTS_IN);
    std::env::set_var(HINTS_IN, &empty);
    step(Step::Code, 0.0, "Writing the game's code as C (3dsrecomp)");
    let generated = build::generate(game, |_| work.clone(), Some(&overrides), recomp3ds::Mods::default(), &|event| match event {
        Event::Note(note) => log(&format!("3dsrecomp: {note}")),
        Event::Generated { files, bytes, overrides } => log(&format!("3dsrecomp: {files} files, {} MB of C, {overrides} overrides", bytes >> 20)),
        _ => {}
    });
    match appdata {
        Some(appdata) => std::env::set_var(HINTS_IN, appdata),
        None => std::env::remove_var(HINTS_IN),
    }
    let sources = regroup(&work, generated?.sources)?;

    step(Step::Code, 0.03, "Looking for what changed");
    if !clang(program, &work).arg("--version").output().is_ok_and(|output| output.status.success()) {
        return Err(format!("the bundled compiler ({}) doesn't run. Unzip the whole release again.", program.display()));
    }
    let units = units(program, &work, &sources, jobs)?;
    let objects = out.join("objects");
    std::fs::create_dir_all(&objects).map_err(|e| format!("could not create {}: {e}", objects.display()))?;
    let mut names = kept(&objects, &units, jobs)?;
    let missing: Vec<&Unit> = units.iter().filter(|unit| !names.contains_key(&unit.key)).collect();
    say(&format!("  {} of {} files to compile", missing.len(), units.len()));
    if !missing.is_empty() {
        names.extend(compile(program, &work, &objects, &missing, jobs)?);
    }

    step(Step::Code, 0.97, "Linking rem3d_game.dll");
    // a response file of names from the work folder, however long its path (a Windows command
    // line ends at 32,767 characters)
    let list: String = units.iter().map(|unit| format!("\"../objects/{}\"\n", names[&unit.key])).collect();
    std::fs::write(work.join("objects.rsp"), list).map_err(|e| format!("could not write the object list: {e}"))?;
    let mut command = clang(program, &work);
    command.args(LINK).args(["-o", LIBRARY, "@objects.rsp"]);
    if cfg!(windows) {
        std::fs::copy(root.join("link").join("librem3d.a"), work.join("librem3d.a")).map_err(|e| format!("could not copy link\\librem3d.a: {e}"))?;
        command.arg("librem3d.a");
    } else {
        command.arg("-lm");
    }
    if cfg!(target_os = "macos") {
        // only the program's own functions may be missing: any other is an error now, not when it's loaded
        let exports = std::fs::read_to_string(root.join("link").join("exports.txt")).map_err(|e| format!("could not read link\\exports.txt: {e}"))?;
        command.args(exports.lines().map(str::trim).filter(|name| !name.is_empty()).map(|name| format!("-Wl,-U,_{name}")));
    }
    let output = command
        .output()
        .map_err(|e| format!("linking failed: {e}"))?;
    let messages = String::from_utf8_lossy(&output.stderr);
    if !messages.trim().is_empty() {
        log(&messages);
    }
    if !output.status.success() {
        return Err(format!("linking failed ({}): {}", output.status, messages.lines().take(5).collect::<Vec<_>>().join(" / ")));
    }

    let made = std::fs::read(work.join(LIBRARY)).map_err(|e| format!("could not read the linked rem3d_game.dll: {e}"))?;
    let (dll, marker) = (out.join(LIBRARY), out.join("code.version"));
    let _ = std::fs::remove_file(&marker);
    let _ = std::fs::remove_file(&dll);
    std::fs::rename(work.join(LIBRARY), &dll).map_err(|e| format!("could not replace game\\rem3d_game.dll (close the game if it's running): {e}"))?;
    std::fs::write(&marker, pieces::code_marker(&pieces.id, &made)).map_err(|e| format!("could not write game\\code.version: {e}"))?;
    say(&format!("  game\\rem3d_game.dll: {} MB", made.len() >> 20));

    // the C is no longer needed, nor the objects this DLL isn't made of
    let _ = std::fs::remove_dir_all(&work);
    let used: HashSet<&String> = names.values().collect();
    for entry in std::fs::read_dir(&objects).into_iter().flatten().flatten() {
        if !entry.file_name().to_str().is_some_and(|name| used.contains(&name.to_owned())) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// runs work for 0..count on every core, or as many as jobs says, and gives its results in order
fn each<T: Send>(count: usize, jobs: Option<usize>, work: impl Fn(usize) -> Result<T, String> + Sync) -> Result<Vec<T>, String> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..jobs.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get())) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= count {
                    break;
                }
                let result = work(index);
                done.lock().unwrap().insert(index, result);
            });
        }
    });
    done.into_inner().unwrap().into_values().collect()
}

/// 3dsrecomp's code files cut again, so that a function more or less in one leaves the ones after it
/// as they were: from CUT_FROM bytes on a file ends before the first function whose name's hash
/// says so. Every function can start a file (each ends by setting the macros back), and one can
/// call any other, so where the cuts are changes nothing the game sees.
fn regroup(work: &Path, sources: Vec<String>) -> Result<Vec<String>, String> {
    const CUT_FROM: usize = 700_000;
    const CUT_AT: usize = 2_500_000;
    const ONE_IN: u32 = 32;
    const TOP: &str = "#include \"recomp.h\"\n#include \"functions.h\"\n";
    let is_code = |name: &String| name.starts_with("code") && name.ends_with(".c");
    let mut texts = Vec::new();
    for name in sources.iter().filter(|name| is_code(name)) {
        let text = std::fs::read_to_string(work.join(name)).map_err(|e| format!("could not read {name}: {e}"))?;
        // not as expected (a game with modules has more headers): 3dsrecomp's own files then
        let Some(body) = text.strip_prefix(TOP).filter(|body| !body.contains("#include")) else { return Ok(sources) };
        texts.push(format!("\n{}\n", body.trim_matches('\n')));
    }

    let mut files: Vec<(String, String)> = Vec::new();
    let mut size = 0;
    for text in &texts {
        // each function from its first line to the next one's
        let starts: Vec<usize> = text.match_indices("\nuint32_t ").map(|(at, _)| at).filter(|&at| text[at + 1..].lines().next().is_some_and(|line| line.ends_with("(Context *ctx) {"))).collect();
        if starts.first() != Some(&0) {
            return Ok(sources);
        }
        for (i, &at) in starts.iter().enumerate() {
            let function = &text[at..starts.get(i + 1).copied().unwrap_or(text.len())];
            let name = function["\nuint32_t ".len()..].split('(').next().unwrap_or("");
            let sum = Sha256::digest(name);
            let chosen = u32::from_le_bytes([sum[0], sum[1], sum[2], sum[3]]) % ONE_IN == 0;
            if files.is_empty() || (size >= CUT_FROM && chosen) || size >= CUT_AT {
                files.push((format!("part_{name}.c"), TOP.to_owned()));
                size = 0;
            }
            files.last_mut().expect("just added").1.push_str(function);
            size += function.len();
        }
    }
    for (name, text) in &files {
        std::fs::write(work.join(name), text).map_err(|e| format!("could not write {name}: {e}"))?;
    }
    for name in sources.iter().filter(|name| is_code(name)) {
        let _ = std::fs::remove_file(work.join(name));
    }
    Ok(files.into_iter().map(|(name, _)| name).chain(sources.into_iter().filter(|name| !is_code(name))).collect())
}

/// the files to compile with their keys, 3dsrecomp's own changed as the top of this file says
fn units(program: &Path, work: &Path, sources: &[String], jobs: Option<usize>) -> Result<Vec<Unit>, String> {
    let read = |name: &str| std::fs::read_to_string(work.join(name)).map_err(|e| format!("could not read {name}: {e}"));
    let write = |name: &str, text: &str| std::fs::write(work.join(name), text).map_err(|e| format!("could not write {name}: {e}"));

    // the compiler and its flags, in every key
    let mut base = Sha256::new();
    if cfg!(windows) {
        let bin = program.parent().ok_or("the bundled compiler's folder is unknown")?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(bin).map_err(|e| format!("could not read {}: {e}", bin.display()))?.flatten().map(|entry| entry.path()).collect();
        files.sort();
        let sums = each(files.len(), jobs, |i| std::fs::read(&files[i]).map(Sha256::digest).map_err(|e| format!("could not read {}: {e}", files[i].display())))?;
        for (file, sum) in files.iter().zip(&sums) {
            part(&mut base, file.file_name().unwrap_or_default().to_string_lossy().as_bytes());
            part(&mut base, sum);
        }
    } else {
        // the system's compiler has no folder of its own; its headers are in the text it reads
        for question in ["--version", "-dumpmachine"] {
            let output = clang(program, work).arg(question).output().map_err(|e| format!("the C compiler didn't start: {e}"))?;
            // but where it is: an AppImage is in another folder each time
            let said = String::from_utf8_lossy(&output.stdout);
            part(&mut base, said.lines().filter(|line| !line.starts_with("InstalledDir:")).collect::<Vec<_>>().join("\n").as_bytes());
        }
    }
    for flag in FLAGS {
        part(&mut base, flag.as_bytes());
    }

    // what recomp.h comes to with the compiler's own headers: every declaration and every macro
    write("recomp-only.c", "#include \"recomp.h\"\n")?;
    let header = preprocessed(program, work, "recomp-only.c", &["-dD"])?;

    let functions = read("functions.h")?;
    let declared: Vec<(&str, &str)> = functions.lines().map(|line| (declared_name(line), line)).collect();
    // its macros could use some of them too
    let recomp = read("recomp.h")?;
    let always: HashSet<&str> = identifiers(&recomp).collect();

    let changed = each(sources.len(), jobs, |i| {
        let source = &sources[i];
        if source == "entries.c" || source == "natives.c" || source.contains('/') {
            return Ok(None);
        }
        let Some((text, place)) = unit(&read(source)?, &declared, &always) else { return Ok(None) };
        write(source, &text)?;
        let mut key = base.clone();
        part(&mut key, b"unit");
        part(&mut key, &header);
        part(&mut key, text.as_bytes());
        Ok(Some((short(key), text.len() as u64, place)))
    })?;

    // entries.c has the tables the changed files count in: it gives their names a place in them
    let mut entries = read("entries.c")?;
    if cfg!(target_os = "macos") {
        // Apple's clang leaves a table without a value to the linker ("common"), and a name set to a
        // place in one stays undefined: with a value it is in the object itself
        entries = with_a_value(&entries, "uint8_t recomp_stale[").ok_or("entries.c isn't as expected: no recomp_stale")?;
    }
    entries.push_str("\n_Static_assert(sizeof recomp_stale[0] == 1 && sizeof recomp_starts[0] == 4, \"the places below\");\n");
    for (name, first) in changed.iter().flatten().filter_map(|(_, _, place)| place.as_ref()) {
        entries.push_str(&format!(
            "__asm__(\".globl {UNDERSCORE}stale_{name}\\n.set {UNDERSCORE}stale_{name}, {UNDERSCORE}recomp_stale+{first}\\n.globl {UNDERSCORE}starts_{name}\\n.set {UNDERSCORE}starts_{name}, {UNDERSCORE}recomp_starts+{}\\n\");\n",
            first * 4
        ));
    }
    write("entries.c", &entries)?;

    each(sources.len(), jobs, |i| {
        let source = sources[i].clone();
        if let Some((key, size, _)) = &changed[i] {
            return Ok(Unit { source, key: key.clone(), size: *size });
        }
        // the others whole, as the compiler sees them after every header
        let mut key = base.clone();
        part(&mut key, b"whole");
        part(&mut key, &preprocessed(program, work, &source, &[])?);
        let size = std::fs::metadata(work.join(&source)).map_or(0, |file| file.len());
        Ok(Unit { source, key: short(key), size })
    })
}

fn short(hash: Sha256) -> String {
    hex(&hash.finalize()[..16])
}

fn preprocessed(program: &Path, work: &Path, source: &str, more: &[&str]) -> Result<Vec<u8>, String> {
    let output = clang(program, work)
        .args(FLAGS)
        .args(["-I", ".", "-E", "-P"])
        .args(more)
        .arg(source)
        .output()
        .map_err(|e| format!("the bundled compiler didn't start: {e}"))?;
    if !output.status.success() {
        return Err(format!("{source} can't be compiled: {}", String::from_utf8_lossy(&output.stderr).lines().take(5).collect::<Vec<_>>().join(" / ")));
    }
    Ok(output.stdout)
}

/// C text with ` = {0}` at the end of the line that defines this table
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn with_a_value(text: &str, table: &str) -> Option<String> {
    let (at, _) = text.match_indices(table).find(|(at, _)| text[..*at].rsplit('\n').next().is_some_and(|before| !before.contains("extern")))?;
    let end = at + text[at..].find("];")? + 1;
    (!text[at..end].contains('\n')).then(|| format!("{} = {{0}}{}", &text[..end], &text[end..]))
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// every name, keyword and number in C text
fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|word| !word.is_empty())
}

/// what a line of functions.h declares: `uint32_t f_00100000(Context *ctx);`, `extern ... x[];`;
/// nothing for any other line, which then goes into every file
fn declared_name(line: &str) -> &str {
    let one = line.ends_with(';') && line.matches(';').count() == 1 && !line.starts_with('#');
    let before = if one { line.split(['(', '[']).next().unwrap_or("") } else { "" };
    let start = before.bytes().rposition(|byte| !is_word(byte)).map_or(0, |at| at + 1);
    if before.len() == line.len() { "" } else { &before[start..] }
}

/// a file of 3dsrecomp's with only the declarations it uses, counting from its first function, and
/// that function's name and number; None for a file that isn't as expected, which stays as it is
#[allow(clippy::type_complexity)]
fn unit(source: &str, declared: &[(&str, &str)], always: &HashSet<&str>) -> Option<(String, Option<(String, usize)>)> {
    let body = source.strip_prefix("#include \"recomp.h\"\n#include \"functions.h\"\n")?;
    // nothing that depends on more than this text
    if ["include", "embed", "__has_", "__FILE__", "__DATE__", "__TIME", "__BASE_FILE__", "__INCLUDE", "__COUNTER__"].iter().any(|word| body.contains(word)) {
        return None;
    }
    const COUNTED: [(&str, &str); 2] = [("recomp_stale[", "stale_"), ("recomp_starts[", "starts_")];
    let number = |text: &str| -> Option<usize> { text[..text.find(']')?].parse().ok() };
    let mut numbers = Vec::new();
    for (name, _) in COUNTED {
        for (at, _) in body.match_indices(name) {
            numbers.push(number(&body[at + name.len()..])?);
        }
    }
    let first = numbers.iter().min().copied();
    let mut text = body.to_owned();
    let mut place = None;
    let mut own = String::new();
    if let Some(first) = first {
        let name = body.split("uint32_t ").nth(1)?.split('(').next().filter(|name| name.bytes().all(is_word))?;
        for (table, prefix) in COUNTED {
            let mut parts = text.split(table);
            let mut counted = parts.next()?.to_owned();
            for rest in parts {
                counted.push_str(&format!("{prefix}{name}[{}", number(rest)? - first));
                counted.push_str(&rest[rest.find(']')?..]);
            }
            text = counted;
        }
        own = format!("extern RECOMP_HIDDEN uint8_t stale_{name}[];\nextern RECOMP_HIDDEN uint32_t starts_{name}[];\n");
        place = Some((name.to_owned(), first));
    }
    let used: HashSet<&str> = identifiers(&text).collect();
    let mut whole = String::with_capacity(text.len() + 64 * 1024);
    whole.push_str("#include \"recomp.h\"\n");
    for (name, line) in declared {
        if name.is_empty() || used.contains(name) || always.contains(name) {
            whole.push_str(line);
            whole.push('\n');
        }
    }
    whole.push_str(&own);
    whole.push_str(&text);
    Some((whole, place))
}

/// the objects there already for these files, by key; damaged ones are deleted
fn kept(objects: &Path, units: &[Unit], jobs: Option<usize>) -> Result<HashMap<String, String>, String> {
    let keys: HashSet<&str> = units.iter().map(|unit| unit.key.as_str()).collect();
    let mut names: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(objects).map_err(|e| format!("could not read {}: {e}", objects.display()))?.flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name.strip_suffix(".o").and_then(|name| name.split_once('-')).is_some_and(|(key, _)| keys.contains(key)) {
            names.push(name);
        }
    }
    let whole = each(names.len(), jobs, |i| {
        let path = objects.join(&names[i]);
        let sum = std::fs::read(&path).map(|object| hex(&Sha256::digest(object)[..16])).unwrap_or_default();
        let whole = names[i].ends_with(&format!("-{sum}.o"));
        if !whole {
            log(&format!("{} is damaged, compiling it again", names[i]));
            let _ = std::fs::remove_file(path);
        }
        Ok(whole)
    })?;
    Ok(names.into_iter().zip(whole).filter(|(_, whole)| *whole).map(|(name, _)| (name.split('-').next().unwrap_or("").to_owned(), name)).collect())
}

/// compiles units into objects, one compiler per core but one, as far as the memory goes (as
/// 3dsrecomp's compile.rs does), jobs at most if it's given, below normal priority; gives the objects' names by key
fn compile(program: &Path, work: &Path, objects: &Path, units: &[&Unit], jobs: Option<usize>) -> Result<HashMap<String, String>, String> {
    // biggest first, so none of them starts last and holds the others up
    let mut order: Vec<&Unit> = units.to_vec();
    order.sort_by_key(|unit| std::cmp::Reverse(unit.size));
    let jobs = jobs.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).max(1));
    let budget = crate::free_memory().map(|free| free.saturating_sub(MEMORY_LEFT));

    // the next to start, the memory and the number of those running
    let state = Mutex::new((0usize, 0u64, 0usize));
    let freed = Condvar::new();
    let names = Mutex::new(HashMap::new());
    let failed = Mutex::new(Vec::new());
    let started = Instant::now();
    let progress = Mutex::new((Progress::new("Compiling the game's code", Step::Code, 0.04, 0.97), 0u64));
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| loop {
                let unit = {
                    let mut state = state.lock().unwrap();
                    loop {
                        let (next, using, running) = *state;
                        // one failure is enough: what's compiled by then is kept
                        if next == order.len() || !failed.lock().unwrap().is_empty() {
                            return;
                        }
                        let need = order[next].size * MEMORY_PER_BYTE;
                        if running == 0 || budget.is_none_or(|budget| using + need <= budget) {
                            *state = (next + 1, using + need, running + 1);
                            break order[next];
                        }
                        state = freed.wait(state).unwrap();
                    }
                };
                // another name until it's complete, and this run's own: a compiler that outlived a
                // setup cut short may still be writing its file
                let partial = format!("{}.{}.tmp", unit.key, std::process::id());
                let result = low_priority(&mut clang(program, work))
                    .args(FLAGS)
                    .args(["-I", ".", "-c", &unit.source, "-o", &format!("../objects/{partial}")])
                    .output()
                    .map_err(|e| e.to_string())
                    .and_then(|output| if output.status.success() { Ok(()) } else { Err(format!("{}: {}", output.status, String::from_utf8_lossy(&output.stderr))) })
                    .and_then(|()| std::fs::read(objects.join(&partial)).map_err(|e| e.to_string()))
                    .and_then(|object| {
                        let name = format!("{}-{}.o", unit.key, hex(&Sha256::digest(object)[..16]));
                        std::fs::rename(objects.join(&partial), objects.join(&name)).map_err(|e| e.to_string())?;
                        Ok(name)
                    });
                match result {
                    Ok(name) => {
                        names.lock().unwrap().insert(unit.key.clone(), name);
                        let mut progress = progress.lock().unwrap();
                        progress.1 += 1;
                        let done = progress.1;
                        progress.0.show(done, order.len() as u64, &format!("{done} of {} files", order.len()));
                    }
                    Err(error) => {
                        let _ = std::fs::remove_file(objects.join(&partial));
                        failed.lock().unwrap().push(format!("{}: {}", unit.source, error.trim()));
                    }
                }
                let mut state = state.lock().unwrap();
                state.1 -= unit.size * MEMORY_PER_BYTE;
                state.2 -= 1;
                freed.notify_all();
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    if !failed.is_empty() {
        log(&failed.join("\n"));
        return Err(format!("compiling failed: {}", failed[0].lines().take(5).collect::<Vec<_>>().join(" / ")));
    }
    let took = started.elapsed().as_secs();
    progress.into_inner().unwrap().0.finish(&format!("{} files in {}:{:02}", order.len(), took / 60, took % 60));
    Ok(names.into_inner().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_gets_a_value_where_it_is_defined() {
        let text = "extern uint8_t stale[];\nHIDDEN uint8_t stale[12];\nint a;\n";
        assert_eq!(with_a_value(text, "uint8_t stale[").unwrap(), "extern uint8_t stale[];\nHIDDEN uint8_t stale[12] = {0};\nint a;\n");
        assert_eq!(with_a_value("extern uint8_t stale[];\n", "uint8_t stale["), None);
    }
}
