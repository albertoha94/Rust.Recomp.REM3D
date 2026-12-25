//! game\textures: the game's textures, 4 times as wide and high, made on the player's PC from the
//! data files by the bundled Real-ESRGAN (realesrgan\). texture_set.rs has what it leaves there.
//!
//!  1. Every texture in romfs\ (loose and in the .arc files), once each, and what to do with it by
//!     where it is (`treatment`): the ones whose texels aren't a picture (normal maps, light maps,
//!     shine masks, effects) and tiny ones stay as they are.
//!  2. Small ones are only enlarged (`plain`), since the upscaler makes things up in them.
//!  3. One picture is upscaled as a trial. When that fails (no Vulkan, say) the state is `off`: the
//!     setup still ends well and the game is drawn with its own textures.
//!  4. The rest goes through in one run of the upscaler, each picture finished as it comes out
//!     (pictures.rs) and noted in textures\made.txt, so a run cut short goes on where it was. A
//!     noted file is used again only if its SHA-256 is still the noted one.
//!
//! This has nothing to do with the game's code: it's never part of its id (pieces.rs), and
//! rem3d.exe starts without it.
//!
//! The names in the pack are those Zakuro and Citra look for: the texture's size, the CityHash64 of
//! its largest size's bytes, and its format.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use sha2::{Digest, Sha256};
use zakuro_gpu::pack::{hash, Hashing};
use zakuro_gpu::texture::{sample_texel, TextureFormat};

use crate::pictures::{self, Kind, Picture, TIMES};
use crate::pieces::{hex, part};
use crate::texture_set::{self, Set, FOLDER, FORMAT, MARKER};
use crate::system::{self, free_space, whole_file, EndsWithUs, UPSCALER as PROGRAM};
use crate::{log, say, step, Progress, Step};

/// goes up when what is made changes, here or in pictures.rs: the next setup then makes all of it
/// again, but for what `still_right` keeps
const METHOD: &str = "2";
/// 0.2.0's. It read two pairs of format numbers the wrong way round (the death screens and mission
/// messages came out blue), and painted over the part of a Kind::Sheet that is clear
const METHOD_BEFORE: &str = "1";
const MODEL: &str = "realesrgan-x4plus";
/// a picture in the pack is at most this wide or high; the few textures it halves are 1024 wide
const LARGEST: i32 = 2048;
/// up to this size on both sides they're only enlarged
const SMALL: i32 = 64;
/// the room a whole set takes (1.1 GB), with what's in work\ on the way
const ROOM: u64 = 1500 << 20;
/// the upscaler has stopped when nothing came out for this long; a slow graphics chip can take
/// minutes for a large picture
const STUCK: Duration = Duration::from_secs(1200);
/// a picture that came out further from its texture than this (of 255, on average) is wrong
const WRONG: f32 = 40.0;
/// the ® beside the logo, which the upscaler garbles: its middle and size, in the texture
const LOGOS: [&str; 2] = ["id_merce/20_title/tex/title_n_ID_HQ", "id_merce/20_title/tex/title_ID_HQ"];
const LOGO_MARK: [f32; 3] = [275.0, 95.0, 5.5];
/// the portraits, which our menus draw bigger than the pack's 2048 would do
const PORTRAITS: &str = "id_merce/30_menu/tex/plof_";
/// how the upscaler's files for a texture end: its colour's and its alpha's
const ENDS: [&str; 2] = [".c.png", ".a.png"];

/// files in textures\, with their size and SHA-256
type Files = Vec<(String, u64, String)>;
type Noted = HashMap<String, (u64, String)>;

/// a texture to do
struct Job {
    /// tex1_<w>x<h>_<hash>_<format>
    name: String,
    /// where it is in romfs\, or in an .arc
    path: String,
    kind: Kind,
    /// it's laid out side by side on the stage
    wrap: bool,
    small: bool,
    format: TextureFormat,
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Job {
    /// as the game has it
    fn raw(&self) -> Picture {
        let pixels = (0..self.height).flat_map(|y| (0..self.width).map(move |x| sample_texel(&self.data, self.format, self.width, x, y))).collect();
        Picture { width: self.width as i32, height: self.height as i32, pixels }
    }

    fn picture(&self) -> Picture {
        pictures::prepared(self.raw(), self.kind)
    }

    fn area(&self) -> u64 {
        self.width as u64 * self.height as u64
    }

    /// the files it gives in textures\
    fn files(&self) -> Vec<String> {
        let mut files = vec![format!("pack/{}.png", self.name)];
        if self.path.starts_with(PORTRAITS) {
            files.push(format!("menu/{}.png", self.name));
        }
        files
    }
}

/// whether out has a whole set, made this way, nothing missing or damaged (it reads every file)
pub fn made(out: &Path, upscaler: &Path) -> bool {
    let Ok(set) = texture_set::whole(out) else { return false };
    // without the upscaler there's nothing to make better ones with
    let current = id(upscaler).map_or(true, |id| id == set.id);
    current && set.missing == 0 && set.pictures.par_iter().all(|picture| sum(&texture_set::place(out, &picture.file)).is_some_and(|sum| sum == picture.sum))
}

/// whether there's nothing to make at a start: a set of this release's upscaler, or a note that there
/// can't be one here or is to be none
pub fn settled(out: &Path, upscaler: &Path) -> bool {
    let Some(set) = texture_set::read(out) else { return false };
    set.state != "made" || id(upscaler).map_or(true, |id| id == set.id) && texture_set::whole(out).is_ok()
}

/// --no-textures: notes it, unless there's a set
pub fn skip(out: &Path) {
    if texture_set::read(out).is_none() {
        write_marker(out, "", "skipped", None, &Files::new(), &HashMap::new(), &[]);
    }
}

pub fn forget(out: &Path) {
    let _ = std::fs::remove_file(out.join(MARKER));
    let _ = std::fs::remove_dir_all(out.join(FOLDER));
}

/// makes the set in out from romfs. It never fails the setup: what went wrong is said and noted
pub fn make(romfs: &Path, upscaler: &Path, out: &Path) {
    let started = Instant::now();
    step(Step::Textures, 0.0, "Upscaling the game's textures");
    match try_make(romfs, upscaler, out) {
        Ok(text) => {
            let took = started.elapsed().as_secs();
            say(&format!("Textures: {text}, in {}:{:02}.", took / 60, took % 60));
        }
        Err(why) => {
            let _ = std::fs::remove_dir_all(out.join(FOLDER).join("work"));
            write_marker(out, &id(upscaler).unwrap_or_default(), "off", Some(&why), &Files::new(), &HashMap::new(), &[]);
            say(&format!(
                "Textures: they couldn't be upscaled ({why}).\n  The game works all the same, with its original textures. To try again later, run rem3d-setup.exe."
            ));
        }
    }
}

fn try_make(romfs: &Path, upscaler: &Path, out: &Path) -> Result<String, String> {
    let absolute = |path: &Path| std::path::absolute(path).map(|path| plain_path(&path)).map_err(|e| format!("{}: {e}", path.display()));
    let (dir, upscaler) = (absolute(&out.join(FOLDER))?, absolute(upscaler)?);
    let id = id(&upscaler).map_err(|e| format!("Real-ESRGAN isn't complete in {}: {e}", upscaler.display()))?;
    let work = dir.join("work");

    // what an earlier run finished, if it was made the same way and is still whole
    let _ = std::fs::remove_dir_all(&work);
    let (earlier, before) = match noted(out, &dir, &id) {
        None => (noted(out, &dir, &id_by(&upscaler, METHOD_BEFORE)?), true),
        now => (now, false),
    };
    if earlier.is_none() {
        forget(out);
    }
    for part in ["pack", "menu", "work/trial"] {
        std::fs::create_dir_all(dir.join(part)).map_err(|e| format!("could not create {}: {e}", dir.join(part).display()))?;
    }
    let mut noted: Noted =
        earlier.unwrap_or_default().into_par_iter().filter(|(file, (_, noted))| sum(&texture_set::place(out, file)).as_ref() == Some(noted)).collect();

    let (jobs, menus) = jobs(romfs)?;
    still_right(&mut noted, &jobs, before);
    let mut list = List::new(&dir, &id, &noted)?;
    // not sooner: made.txt now says what is there
    let _ = std::fs::remove_file(out.join(MARKER));
    let (done, todo): (Vec<&Job>, Vec<&Job>) = jobs.iter().partition(|job| job.files().iter().all(|file| noted.contains_key(file)));
    if !done.is_empty() {
        say(&format!("Textures: {} of {} there already.", done.len(), jobs.len()));
    }
    let area = |jobs: &[&Job]| jobs.iter().map(|job| job.area()).sum::<u64>();
    let room = ROOM * area(&todo) / (area(&done) + area(&todo)).max(1);
    if let Some(free) = free_space(out).filter(|free| *free < room) {
        return Err(format!("they need {:.1} GB of free disk space, there are {:.1} GB", room as f64 / 1e9, free as f64 / 1e9));
    }
    let mut progress = Progress::new("Upscaling the game's textures", Step::Textures, 0.0, 1.0);

    // the ones that don't need the upscaler
    let (alone, mut waiting): (Vec<&Job>, Vec<&Job>) = todo.into_iter().partition(|job| job.small || pictures::wanted(&job.picture()) == [false; 2]);
    let mut lost = Vec::new();
    for (job, made) in alone.par_iter().map(|job| (*job, save(&dir, job, &alone_picture(job)))).collect::<Vec<_>>() {
        match made {
            Ok(files) => list.note(&mut noted, files)?,
            Err(e) => {
                log(&format!("  {}: {e}", job.path));
                lost.push(job);
            }
        }
    }

    waiting.sort_by_key(|job| job.area());
    if let Some(job) = waiting.first() {
        trial(&upscaler, &work, job)?;
    }

    // the rest, and what the first run lost once more
    let all = area(&waiting);
    let started = Instant::now();
    let (mut worst, mut stopped) = (0f32, None);
    for turn in 0..2 {
        if waiting.is_empty() {
            break;
        }
        for folder in ["in", "out"] {
            let folder = work.join(folder);
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).map_err(|e| format!("could not create {}: {e}", folder.display()))?;
        }
        waiting.par_iter().try_for_each(|job| {
            let picture = job.picture();
            pieces_of(&picture).into_iter().try_for_each(|(end, alpha)| {
                pictures::write_rgb(&work.join("in").join(format!("{}{end}", job.name)), pictures::padded(&picture, job.wrap, alpha))
            })
        })?;
        let before = waiting.len();
        let mut run = Run::start(&upscaler, &work.join("in"), &work.join("out"), &work.join("upscaler.txt"))?;
        let mut moved = Instant::now();
        loop {
            // asked first: what's there after it ended is all there will be
            let ended = run.ended();
            let there: HashSet<String> =
                std::fs::read_dir(work.join("out")).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
            let results: Vec<(&Job, Result<Option<Made>, String>)> = waiting
                .par_iter()
                .filter(|job| ENDS.iter().any(|end| there.contains(&format!("{}{end}", job.name))))
                .map(|job| (*job, finish(&dir, &work, job)))
                .collect();
            let mut finished = HashSet::new();
            for (job, result) in results {
                match result {
                    Ok(None) => {}
                    Ok(Some(made)) => {
                        worst = worst.max(made.off);
                        list.note(&mut noted, made.files)?;
                        finished.insert(&job.name);
                    }
                    Err(e) => {
                        log(&format!("  {}: {e}", job.path));
                        // not looked at again till the next turn
                        tidy(&work, job);
                    }
                }
            }
            if !finished.is_empty() {
                moved = Instant::now();
                waiting.retain(|job| !finished.contains(&job.name));
                let done = all - area(&waiting);
                let left = (all - done) as f64 * started.elapsed().as_secs_f64() / done.max(1) as f64;
                let left = if done * 50 > all && left > 45.0 { format!(", about {:.0} min left", (left / 60.0).ceil()) } else { String::new() };
                progress.show(done, all, &format!("{} of {}{left}", jobs.len() - waiting.len() - lost.len(), jobs.len()));
            }
            if let Some(well) = ended {
                if !well {
                    stopped = Some(format!("Real-ESRGAN stopped early{}", run.said()));
                }
                break;
            }
            if moved.elapsed() > STUCK {
                run.stop();
                stopped = Some("Real-ESRGAN stopped answering".to_owned());
                break;
            }
            if finished.is_empty() {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        if !waiting.is_empty() {
            log(&format!("  {}: {} textures didn't come out", stopped.as_deref().unwrap_or("Real-ESRGAN ended"), waiting.len()));
            if waiting.len() == before {
                // nor would they in another turn
                break;
            }
            log(if turn == 0 { "  once more for these" } else { "  they stay as the game has them" });
        }
    }
    lost.append(&mut waiting);
    if lost.len() * 2 > jobs.len() {
        return Err(stopped.unwrap_or_else(|| "almost nothing came out of Real-ESRGAN".to_owned()));
    }
    log(&format!("  the furthest an upscaled picture was from its texture: {worst:.1} of 255"));

    // pack.json: how the names were made, and the textures whose colour shows where they're clear
    let shines: Vec<String> = jobs.iter().filter(|job| job.kind.shows_clear()).filter_map(|job| Some(format!("\"{}\"", job.name.split('_').nth(2)?))).collect();
    let json = format!("{{\n  \"options\": {{ \"use_new_hash\": true, \"flip_png_files\": true }},\n  \"data_alpha\": [{}]\n}}\n", shines.join(", "));
    let json = write_whole(&dir, "pack/pack.json", json.as_bytes())?;
    list.note(&mut noted, vec![json])?;

    // nothing in the folders but what the list has
    for part in ["pack", "menu"] {
        for entry in std::fs::read_dir(dir.join(part)).into_iter().flatten().flatten() {
            if !noted.contains_key(&format!("{part}/{}", entry.file_name().to_string_lossy())) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    let mut files: Files = noted.into_iter().map(|(file, (size, sum))| (file, size, sum)).collect();
    files.sort();
    let missing: Vec<String> = lost.iter().flat_map(|job| job.files()).collect();
    if !write_marker(out, &id, "made", None, &files, &menus, &missing) {
        return Err(format!("{MARKER} could not be written"));
    }
    drop(list);
    let _ = std::fs::remove_file(dir.join("made.txt"));
    progress.finish(&format!("{} files, {} MB", files.len(), files.iter().map(|(_, size, _)| size).sum::<u64>() >> 20));
    Ok(match lost.len() {
        0 => format!("all {} upscaled", jobs.len()),
        n => format!("{} upscaled, {n} stay as the game has them", jobs.len() - n),
    })
}

/// one small picture alone, to know whether the upscaler works on this PC at all
fn trial(upscaler: &Path, work: &Path, job: &Job) -> Result<(), String> {
    let started = Instant::now();
    let small = job.picture();
    let alpha = !pictures::wanted(&small)[0];
    let (from, to) = (work.join("trial").join("in.png"), work.join("trial").join("out.png"));
    pictures::write_rgb(&from, pictures::padded(&small, job.wrap, alpha))?;
    let mut run = Run::start(upscaler, &from, &to, &work.join("upscaler.txt"))?;
    let ended = run.wait(STUCK);
    let big = std::fs::read(&to).map_err(|e| e.to_string()).and_then(|bytes| pictures::read_png(&bytes));
    match (ended, big) {
        (None, _) => Err("Real-ESRGAN stopped answering".to_owned()),
        (Some(true), Ok(big)) if fits(&small, &big) => {
            let off = pictures::off_by(&small, job.wrap, alpha, &big);
            if off > WRONG {
                return Err(format!("Real-ESRGAN gave a wrong picture (off by {off:.0}); a newer graphics driver may help"));
            }
            log(&format!("  the trial worked, in {:.1} s", started.elapsed().as_secs_f32()));
            Ok(())
        }
        _ => Err(format!("Real-ESRGAN doesn't run on this PC{}", run.said())),
    }
}

/// the pictures the upscaler gets for a texture: how their files end, and whether it's the alpha
fn pieces_of(picture: &Picture) -> Vec<(&'static str, bool)> {
    let wanted = pictures::wanted(picture);
    [(ENDS[0], false), (ENDS[1], true)].into_iter().zip(wanted).filter(|(_, wanted)| *wanted).map(|(piece, _)| piece).collect()
}

fn fits(small: &Picture, big: &Picture) -> bool {
    big.width == (small.width + 2 * pictures::PAD) * TIMES && big.height == (small.height + 2 * pictures::PAD) * TIMES
}

fn alone_picture(job: &Job) -> Picture {
    let picture = job.picture();
    if job.small {
        pictures::plain(&picture, job.wrap)
    } else {
        pictures::finished(&picture, job.kind, job.wrap, None, None)
    }
}

struct Made {
    files: Files,
    off: f32,
}

/// makes a texture's files once all of its upscaled pictures are there; none: not yet
fn finish(dir: &Path, work: &Path, job: &Job) -> Result<Option<Made>, String> {
    let small = job.picture();
    let mut came = Vec::new();
    for (end, is_alpha) in pieces_of(&small) {
        let Some(bytes) = whole_file(&work.join("out").join(format!("{}{end}", job.name))) else { return Ok(None) };
        came.push((is_alpha, bytes));
    }
    let (mut colour, mut alpha, mut off) = (None, None, 0f32);
    for (is_alpha, bytes) in came {
        let Ok(big) = pictures::read_png(&bytes) else { return Ok(None) };
        if !fits(&small, &big) {
            return Err(format!("it came out {}x{}", big.width, big.height));
        }
        let by = pictures::off_by(&small, job.wrap, is_alpha, &big);
        if by > WRONG {
            return Err(format!("it came out wrong (off by {by:.0})"));
        }
        off = off.max(by);
        *(if is_alpha { &mut alpha } else { &mut colour }) = Some(big);
    }
    let mut big = pictures::finished(&small, job.kind, job.wrap, colour.as_ref(), alpha.as_ref());
    if LOGOS.contains(&job.path.as_str()) {
        pictures::round_part(&mut big, &pictures::plain(&small, job.wrap), LOGO_MARK);
    }
    let files = save(dir, job, &big)?;
    tidy(work, job);
    Ok(Some(Made { files, off }))
}

/// deletes what the upscaler got and gave for a texture
fn tidy(work: &Path, job: &Job) {
    for end in ENDS {
        for folder in ["in", "out"] {
            let _ = std::fs::remove_file(work.join(folder).join(format!("{}{end}", job.name)));
        }
    }
}

/// writes a texture's files, the pack's no larger than LARGEST
fn save(dir: &Path, job: &Job, big: &Picture) -> Result<Files, String> {
    let mut files = Files::new();
    for file in job.files() {
        let mut smaller: Option<Picture> = None;
        while file.starts_with("pack/") {
            let now = smaller.as_ref().unwrap_or(big);
            if now.width.max(now.height) <= LARGEST {
                break;
            }
            smaller = Some(now.halved(job.kind));
        }
        files.push(write_whole(dir, &file, &pictures::png_bytes(smaller.as_ref().unwrap_or(big))?)?);
    }
    Ok(files)
}

/// a file in textures\, under its name only once it's whole
fn write_whole(dir: &Path, file: &str, bytes: &[u8]) -> Result<(String, u64, String), String> {
    let path = file.split('/').fold(dir.to_path_buf(), |path, part| path.join(part));
    let partial = path.with_extension("part");
    std::fs::write(&partial, bytes).and_then(|()| std::fs::rename(&partial, &path)).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok((file.to_owned(), bytes.len() as u64, hex(&Sha256::digest(bytes))))
}

fn sum(path: &Path) -> Option<String> {
    Some(hex(&Sha256::digest(std::fs::read(path).ok()?)))
}

/// what a set is made with: this method, and the upscaler's program and model
fn id(upscaler: &Path) -> Result<String, String> {
    id_by(upscaler, METHOD)
}

fn id_by(upscaler: &Path, method: &str) -> Result<String, String> {
    let mut hash = Sha256::new();
    part(&mut hash, method.as_bytes());
    for name in [PROGRAM.to_owned(), format!("models/{MODEL}.param"), format!("models/{MODEL}.bin")] {
        part(&mut hash, name.as_bytes());
        part(&mut hash, &std::fs::read(upscaler.join(&name)).map_err(|e| format!("{name} can't be read ({e})"))?);
    }
    Ok(hex(&hash.finalize()))
}

/// made.txt, the files finished so far
struct List(std::fs::File);

impl List {
    fn new(dir: &Path, id: &str, noted: &Noted) -> Result<List, String> {
        let mut text = format!("{FORMAT}\nid {id}\n");
        noted.iter().for_each(|(file, (size, sum))| text += &format!("picture {size} {sum} {file}\n"));
        let (path, partial) = (dir.join("made.txt"), dir.join("made.part"));
        std::fs::write(&partial, text)
            .and_then(|()| std::fs::rename(&partial, &path))
            .and_then(|()| std::fs::OpenOptions::new().append(true).open(&path))
            .map(List)
            .map_err(|e| format!("could not write {}: {e}", path.display()))
    }

    fn note(&mut self, noted: &mut Noted, files: Files) -> Result<(), String> {
        for (file, size, sum) in files {
            self.0.write_all(format!("picture {size} {sum} {file}\n").as_bytes()).map_err(|e| format!("could not write textures\\made.txt: {e}"))?;
            noted.insert(file, (size, sum));
        }
        Ok(())
    }
}

/// leaves of an earlier run's files the ones to keep. Not one that is no longer made: the ones
/// METHOD_BEFORE read as another format have the same hash as their new ones, and Zakuro takes the
/// first it finds. Nor, from METHOD_BEFORE, the sheets
fn still_right(noted: &mut Noted, jobs: &[Job], before: bool) {
    let keep: HashSet<String> = jobs.iter().filter(|job| !(before && job.kind == Kind::Sheet)).flat_map(|job| job.files()).collect();
    noted.retain(|file, _| keep.contains(file));
}

/// the files an earlier run noted: from made.txt if it was cut short, from its marker otherwise;
/// none when they were made another way
fn noted(out: &Path, dir: &Path, id: &str) -> Option<Noted> {
    let cut_short = std::fs::read_to_string(dir.join("made.txt")).ok().and_then(|mut text| {
        // its last line may be half written
        text.truncate(text.rfind('\n').map_or(0, |end| end + 1));
        texture_set::parse(&text)
    });
    let set: Set = cut_short.or_else(|| texture_set::read(out))?;
    let pictures = set.pictures.into_iter().filter(|picture| picture.file != "pack/pack.json");
    (set.id == id).then(|| pictures.map(|picture| (picture.file, (picture.size, picture.sum))).collect())
}

fn write_marker(out: &Path, id: &str, state: &str, why: Option<&str>, files: &Files, menus: &HashMap<String, String>, missing: &[String]) -> bool {
    let mut text = format!("{FORMAT}\nid {id}\nstate {state}\n");
    if let Some(why) = why {
        text += &format!("why {}\n", why.replace(['\r', '\n'], " "));
    }
    files.iter().for_each(|(file, size, sum)| text += &format!("picture {size} {sum} {file}\n"));
    let there: HashSet<&String> = files.iter().map(|(file, _, _)| file).collect();
    let mut menus: Vec<_> = menus.iter().filter(|(_, file)| there.contains(file)).collect();
    menus.sort();
    menus.iter().for_each(|(texture, file)| text += &format!("menu {file} {texture}\n"));
    missing.iter().for_each(|file| text += &format!("missing {file}\n"));
    let partial = out.join(format!("{MARKER}.part"));
    std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, out.join(MARKER))).is_ok()
}

/// `\\?\D:\x` as `D:\x`: Real-ESRGAN adds `/<name>` to a folder it's given, which doesn't work
/// after `\\?\`, and it then makes nothing and says nothing (found in RE4's setup)
fn plain_path(path: &Path) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// the upscaler at work; it ends with this program, however that ends
struct Run {
    child: Child,
    said: PathBuf,
    _ends: Option<EndsWithUs>,
}

impl Run {
    /// from and to are both files or both folders
    fn start(upscaler: &Path, from: &Path, to: &Path, said: &Path) -> Result<Run, String> {
        let errors = std::fs::File::create(said).map_err(|e| format!("could not write {}: {e}", said.display()))?;
        let mut command = Command::new(upscaler.join(PROGRAM));
        command
            .arg("-i")
            .arg(from)
            .arg("-o")
            .arg(to)
            .args(["-n", MODEL, "-s", "4", "-f", "png"])
            .current_dir(upscaler)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(errors);
        let child = system::low_priority_unseen(&mut command)
            .spawn()
            .map_err(|e| format!("Real-ESRGAN couldn't start: {e}"))?;
        let ends = EndsWithUs::new(&child);
        Ok(Run { child, said: said.to_path_buf(), _ends: ends })
    }

    /// whether it ended, and well
    fn ended(&mut self) -> Option<bool> {
        match self.child.try_wait() {
            Ok(status) => status.map(|status| status.success()),
            Err(_) => Some(false),
        }
    }

    /// waits for the end; none: it took too long and was stopped
    fn wait(&mut self, longest: Duration) -> Option<bool> {
        let started = Instant::now();
        while started.elapsed() < longest {
            if let Some(well) = self.ended() {
                return Some(well);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.stop();
        None
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// the last thing it said that isn't its percentage, and how it ended
    fn said(&mut self) -> String {
        let code = self.child.try_wait().ok().flatten().and_then(|status| status.code()).map_or(String::new(), |code| format!(", exit code {code:#x}"));
        let text = std::fs::read(&self.said).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let last = text.lines().rev().map(str::trim).find(|line| !line.is_empty() && !line.ends_with('%') && !line.starts_with('['));
        format!(" ({}{code})", last.unwrap_or("it said nothing"))
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop();
    }
}

/// every texture to do, once each, and the file our menus draw for each of the menus' (Set::menu)
fn jobs(romfs: &Path) -> Result<(Vec<Job>, HashMap<String, String>), String> {
    let mut files = Vec::new();
    walk(romfs, &mut files);
    // each texture's path, whether it's a file of its own, and its bytes
    let read: Vec<Vec<(String, bool, Vec<u8>)>> = files
        .par_iter()
        .map(|file| {
            let name = file.strip_prefix(romfs).unwrap_or(file).to_string_lossy().replace('\\', "/");
            let bytes = || std::fs::read(file).map_err(|e| format!("romfs/{name} can't be read: {e}"));
            Ok(match file.extension().and_then(|ext| ext.to_str()) {
                Some("tex") => vec![(name.trim_end_matches(".tex").to_owned(), true, bytes()?)],
                Some("arc") => archive(&bytes()?).ok_or_else(|| format!("romfs/{name} is damaged"))?,
                _ => Vec::new(),
            })
        })
        .collect::<Result<_, String>>()?;
    let read: Vec<(String, bool, Vec<u8>)> = read.into_iter().flatten().collect();
    let names: HashSet<String> = read.iter().map(|(path, _, _)| path.clone()).collect();
    let textures: Vec<(bool, Job)> = read.into_par_iter().filter_map(|(path, loose, bytes)| Some((loose, texture(&path, &bytes)?))).collect();
    let (mut seen, mut jobs, mut menus) = (HashMap::new(), Vec::new(), HashMap::new());
    for (loose, mut job) in textures {
        let path = job.path.clone();
        // the first place a texture is in says what it is
        let first = !seen.contains_key(&job.name);
        let done = *seen.entry(job.name.clone()).or_insert_with(|| {
            let Some((kind, wrap)) = treatment(&path, &names, job.format, job.width.max(job.height)) else { return false };
            (job.kind, job.wrap) = (kind, wrap);
            if kind == Kind::Model && job.raw().pictured_where_clear() {
                job.kind = Kind::Sheet;
            }
            true
        });
        if !done {
            continue;
        }
        if loose && path.starts_with("id_merce/") {
            let folder = if path.starts_with(PORTRAITS) { "menu" } else { "pack" };
            menus.insert(path, format!("{folder}/{}.png", job.name));
        }
        if first {
            jobs.push(job);
        }
    }
    if jobs.is_empty() {
        return Err("there are no textures in the game's data files".to_owned());
    }
    Ok((jobs, menus))
}

/// every file under dir, by name
fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn word(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// the textures in an .arc: "ARC\0", u16 version, u16 count, u32 0, then 0x50 bytes a file: its
/// path (64), its type, its packed size, its size (the low 29 bits) and where it is, packed by zlib
fn archive(data: &[u8]) -> Option<Vec<(String, bool, Vec<u8>)>> {
    const TEXTURE: u32 = 0x241F_5DEB;
    if data.get(..4)? != b"ARC\0" {
        return None;
    }
    let count = u16::from_le_bytes([*data.get(6)?, *data.get(7)?]) as usize;
    let mut found = Vec::new();
    for i in 0..count {
        let entry = data.get(12 + i * 0x50..)?.get(..0x50)?;
        if word(entry, 64)? != TEXTURE {
            continue;
        }
        let (packed, size, at) = (word(entry, 68)? as usize, (word(entry, 72)? & 0x1FFF_FFFF) as usize, word(entry, 76)? as usize);
        let raw = data.get(at..at.checked_add(packed)?)?;
        let mut bytes = Vec::new();
        if packed == size {
            bytes.extend_from_slice(raw);
        } else {
            flate2::read::ZlibDecoder::new(raw).read_to_end(&mut bytes).ok()?;
        }
        found.push((String::from_utf8_lossy(&entry[..64]).trim_end_matches('\0').replace('\\', "/"), false, bytes));
    }
    Some(found)
}

/// a .tex file's largest picture (launcher/src/assets.rs, texture); none for the formats the
/// upscaler has no use for (normal maps) and for cubes
fn texture(path: &str, data: &[u8]) -> Option<Job> {
    if data.get(..4)? != b"TEX\0" {
        return None;
    }
    let (sizes, what) = (word(data, 8)?, word(data, 12)?);
    let (width, height, images) = (sizes >> 6 & 0x1FFF, sizes >> 19 & 0x1FFF, what & 0xFF);
    // the engine's format numbers, as the console's: the game's own table (0x84008C in its code)
    let number = match what >> 8 & 0xFF {
        3 => 0,
        17 => 1,
        2 => 2,
        4 => 3,
        1 => 4,
        16 => 9,
        15 => 10,
        14 => 11,
        11 => 12,
        12 => 13,
        _ => return None,
    };
    let format = TextureFormat::from_raw(number);
    let size = (width * height * format.bits_per_pixel() / 8) as usize;
    let bytes = data.get(16..16 + size).filter(|_| images == 1 && size > 0)?;
    let hash = hash(Hashing::Bytes, bytes, format, width, height, &mut Vec::new())?;
    Some(Job {
        name: format!("tex1_{width}x{height}_{hash:016X}_{number}"),
        path: path.to_owned(),
        kind: Kind::Flat,
        wrap: false,
        small: width.max(height) as i32 <= SMALL,
        format,
        width,
        height,
        data: bytes.to_vec(),
    })
}

/// what a texture is, by its path, and whether it repeats; none: it stays as it is
fn treatment(path: &str, names: &HashSet<String>, format: TextureFormat, side: u32) -> Option<(Kind, bool)> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let has = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    // a light map: ..._LM or ..._LM_<number>
    let light = name.ends_with("LM") || name.rsplit_once("LM_").is_some_and(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
    if has(&["+A", "_NM", "_NN", "_MM", "dummy", "Black", "wpset_99"]) || light || side <= 32 {
        return None;
    }
    // sprays of effects, the logos' glow, flat colours, and the demo's and test screens
    if path.starts_with("effect") || path.contains("LOGO_EFC") || name.starts_with("w_BM") || (path.contains("id_merce/test") && !has(&["scope", "rating"])) {
        return None;
    }
    if path.starts_with("model") {
        // characters', weapons', enemies' and items' alpha is a shine; elsewhere where the game's
        // files still have the version it was put together from (..._BM+A)
        let shines = format == TextureFormat::Etc1A4 && ["pl", "em", "wp", "it"].iter().any(|what| path.contains(&format!("model/chara/{what}")));
        let kind = if shines || names.contains(&format!("{path}+A")) { Kind::Shine } else { Kind::Model };
        return Some((kind, path.contains("/stage/")));
    }
    let font = (path.contains("00_font") && has(&["Font"])) || has(&["OpticalA"]) || path.starts_with("system/font");
    Some((if font { Kind::Font } else { Kind::Flat }, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_tell_what_a_texture_is() {
        let names = HashSet::from(["model/chara/om/om1/om1_BM+A".to_owned()]);
        let of = |path: &str| treatment(path, &names, TextureFormat::Etc1A4, 256);
        assert_eq!(of("model/chara/pl/pl0100/pl0100_BM"), Some((Kind::Shine, false)));
        assert_eq!(of("model/chara/om/om1/om1_BM"), Some((Kind::Shine, false)));
        assert_eq!(of("model/chara/om/om2/om2_BM"), Some((Kind::Model, false)));
        assert_eq!(of("model/stage/s0000/scr01/wall_BM"), Some((Kind::Model, true)));
        assert_eq!(of("model/stage/s0000/scr01/s0000_LM_12"), None);
        assert_eq!(of("model/chara/pl/pl0100/pl0100_NM_HQ"), None);
        assert_eq!(of("id_merce/00_font/Font_eng_00_GSM_NOMIP"), Some((Kind::Font, false)));
        assert_eq!(of("id_merce/30_menu/tex/tex_000_ID_HQ"), Some((Kind::Flat, false)));
        assert_eq!(of("effect/tex/0000/smoke_BM"), None);
    }

    #[test]
    fn verbatim_paths_are_made_plain() {
        assert_eq!(plain_path(Path::new(r"\\?\D:\a b\game")), PathBuf::from(r"D:\a b\game"));
        assert_eq!(plain_path(Path::new(r"\\?\UNC\s\x")), PathBuf::from(r"\\?\UNC\s\x"));
        assert_eq!(plain_path(Path::new(r"D:\x")), PathBuf::from(r"D:\x"));
    }

    #[test]
    fn a_list_cut_short_gives_its_whole_lines() {
        let out = std::env::temp_dir().join(format!("rem3d-list-{}", std::process::id()));
        let dir = out.join(FOLDER);
        std::fs::create_dir_all(&dir).unwrap();
        let mut noted_now = Noted::new();
        let mut list = List::new(&dir, "x", &noted_now).unwrap();
        list.note(&mut noted_now, vec![("pack/a.png".into(), 3, "aa".into()), ("pack/b.png".into(), 4, "bb".into())]).unwrap();
        list.0.write_all(b"picture 5 cc pack/c.p").unwrap();
        drop(list);
        assert!(noted(&out, &dir, "x") == Some(noted_now));
        assert!(noted(&out, &dir, "y").is_none());
        std::fs::remove_dir_all(&out).unwrap();
    }

    /// a .tex file of one flat 64 x 64 picture
    fn tex(number: u32, texel: &[u8]) -> Vec<u8> {
        let words = [0x20A4, 64 << 6 | 64 << 19 | 1, number << 8 | 1];
        let mut data = b"TEX\0".to_vec();
        words.iter().for_each(|word: &u32| data.extend_from_slice(&word.to_le_bytes()));
        data.extend(texel.iter().copied().cycle().take(64 * 64 * texel.len()));
        data
    }

    #[test]
    fn formats_are_read_as_the_game_reads_them() {
        let first = |number, texel: &[u8]| texture("a", &tex(number, texel)).unwrap().raw().pixels[0];
        // "You Are Dead" and the black behind "Continue?" (they came out purple and blue)
        assert_eq!(first(1, &[0x1F, 0x71]), [0x77, 0x11, 0x11, 0xFF]);
        assert_eq!(first(1, &[0x0F, 0x00]), [0, 0, 0, 0xFF]);
        assert_eq!(first(2, &[0xFE, 0xFF]), [0xFF, 0xFF, 0xFF, 0]);
        assert_eq!(first(4, &[0x00, 0xF8]), [0xFF, 0, 0, 0xFF]);
        assert_eq!(first(3, &[4, 3, 2, 1]), [1, 2, 3, 4]);
        assert!(texture("a", &tex(1, &[0x0F, 0x00])).unwrap().name.ends_with("_4"));
    }

    #[test]
    fn an_update_keeps_what_was_right() {
        let job = |path: &str, kind| {
            let mut job = texture(path, &tex(1, &[path.len() as u8, 0])).unwrap();
            job.kind = kind;
            job
        };
        let jobs = [job("a", Kind::Model), job("ab", Kind::Sheet), job("abc", Kind::Flat)];
        let mut noted: Noted = jobs.iter().flat_map(|job| job.files()).map(|file| (file, (1, String::new()))).collect();
        // read as another format then: the same hash, another name
        let wrong = jobs[2].files()[0].replace("_4.png", "_2.png");
        noted.insert(wrong.clone(), (1, String::new()));
        let mut now: Noted = noted.clone();
        still_right(&mut noted, &jobs, true);
        assert!(noted.len() == 2 && !noted.contains_key(&jobs[1].files()[0]) && !noted.contains_key(&wrong));
        still_right(&mut now, &jobs, false);
        assert!(now.len() == 3 && !now.contains_key(&wrong));
    }

    /// the 617 textures the user approved the samples of, from this PC's extracted files
    /// (REM3D_TEXTURE_LIST names the list, REM3D_ROMFS the files)
    #[test]
    #[ignore]
    fn the_list_is_the_approved_one() {
        let (jobs, menus) = jobs(Path::new(&std::env::var("REM3D_ROMFS").unwrap())).unwrap();
        let line = |job: &Job| {
            let kind = match job.kind {
                Kind::Flat => "flat",
                Kind::Font => "font",
                Kind::Model => "model",
                Kind::Sheet => "sheet",
                Kind::Shine => "mask",
            };
            format!("{} {kind}{} {} {}", job.name, if job.wrap { "+wrap" } else { "" }, if job.small { "plain" } else { "x4" }, job.path)
        };
        let mut ours: Vec<String> = jobs.iter().map(line).collect();
        ours.sort();
        let theirs = std::fs::read_to_string(std::env::var("REM3D_TEXTURE_LIST").unwrap()).unwrap();
        let mut theirs: Vec<String> = theirs.lines().map(|line| line.replace(" ui ", " flat ").replace(" photo ", " flat ")).collect();
        theirs.sort();
        for (a, b) in ours.iter().zip(&theirs) {
            assert_eq!(a, b);
        }
        assert_eq!(ours.len(), theirs.len());
        assert!(menus["id_merce/30_menu/tex/plof_0_ID_HQ"].starts_with("menu/"));
        assert!(menus["id_merce/30_menu/tex/tex_000_ID_HQ"].starts_with("pack/"));
    }
}
