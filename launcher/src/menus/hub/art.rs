//! The pictures the hub's main menu is drawn from, made from the game's sheets (id_merce
//! 02_icon and 30_menu) once, off the game's thread: the stage pictures at 3x, the weapon and
//! skill icons and the characters at 4x (Lanczos, a light sharpening on the last three, as in
//! the approved mock), and each stage blurred and toned orange for the backdrop. With the setup's
//! upscaled sheets (graphics.rs) the pictures come from those, already 4x as wide and high.

use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;

use zakuro::egui::{self, TextureHandle, TextureOptions};

use crate::assets::{self, Image};

/// a stage's picture in stage_00, and drawn
const STAGE_PART: [usize; 2] = [150, 70];
pub(super) const STAGES: usize = 12;
/// the characters' places in plof_0 (their first outfits) and plof_1 (their second), by the
/// game's character number: x, y, w, h, the right edge they're drawn to on a 1920 screen, and
/// whether the sheet cuts the picture flat at the top
pub(super) const PEOPLE: [([usize; 4], f32, bool); 16] = [
    ([2, 3, 242, 247], 1952.0, false),
    ([246, 9, 180, 241], 1860.0, false),
    ([657, 13, 187, 237], 1840.0, false),
    ([3, 264, 202, 247], 1850.0, false),
    ([209, 255, 217, 247], 1880.0, false),
    ([427, 5, 229, 245], 1900.0, false),
    ([437, 254, 279, 248], 1922.0, false),
    ([717, 254, 246, 248], 1930.0, false),
    ([3, 5, 261, 245], 1922.0, false),
    ([266, 8, 183, 242], 1850.0, false),
    ([656, 2, 163, 248], 1830.0, false),
    ([2, 264, 244, 238], 1910.0, false),
    ([252, 254, 222, 248], 1922.0, true),
    ([451, 5, 199, 244], 1870.0, false),
    ([475, 254, 280, 248], 1930.0, true),
    ([766, 254, 253, 248], 1924.0, true),
];

/// the game's sheets, as read
struct Sheets {
    stage: Image,
    item: Image,
    skill: Image,
    /// the ninth: a set's that isn't bought, three "?"
    weapons: Vec<Image>,
    tiles: Image,
    medals: Image,
    people: [Image; 2],
    /// the cockpit's: the "no use" sign
    cockpit: Image,
}

/// a picture being made, then uploaded
struct Picture {
    name: String,
    options: TextureOptions,
    job: Option<JoinHandle<Image>>,
    texture: Option<TextureHandle>,
}

impl Picture {
    fn new(name: String, make: impl FnOnce() -> Image + Send + 'static) -> Picture {
        Picture { name, options: TextureOptions::LINEAR, job: Some(std::thread::spawn(make)), texture: None }
    }

    fn ready(&self) -> bool {
        self.texture.is_some() || self.job.as_ref().is_none_or(|job| job.is_finished())
    }

    fn get(&mut self, ctx: &egui::Context) -> &TextureHandle {
        self.texture.get_or_insert_with(|| {
            // a job that failed leaves a clear pixel
            let image = self.job.take().and_then(|job| job.join().ok()).unwrap_or(Image { width: 1, height: 1, pixels: vec![0; 4], big: None });
            super::super::upload(ctx, &self.name, &image, self.options)
        })
    }
}

pub(super) struct Art {
    sheets: Arc<Sheets>,
    wireframe: Picture,
    /// the loading screen's circuit lines, white
    lines: Picture,
    plate: Picture,
    skills: Picture,
    tiles: Picture,
    medals: Picture,
    locked: Picture,
    items: Picture,
    no_use: Picture,
    /// the results': the letters S, A, B, C, D, the lines behind them, HIGH SCORE, the gains' signs
    ranks: [Picture; 8],
    stages: Vec<Option<Picture>>,
    backs: Vec<Option<Picture>>,
    weapons: Vec<Option<Picture>>,
    people: Vec<Option<Picture>>,
}

/// the cockpit's a_wp_no_use, a red circle w/ a slash: a pick the game refused
const NO_USE: [usize; 4] = [438, 26, 72, 72];

/// the portraits in chara: the "?" and the special weapons' one
const LOCKED: [usize; 4] = [57, 190, 52, 44];
pub(super) const SPECIAL: usize = 16;
pub(super) const UNKNOWN: usize = 17;

/// what CHARACTER SELECT's lists are drawn from
pub(super) struct Lists {
    /// the portraits' sheet at 4x, see tile
    pub tiles: TextureHandle,
    /// the "?" in grey
    pub locked: TextureHandle,
    pub plate: TextureHandle,
    pub skills: TextureHandle,
}

/// what the results are drawn from
pub(super) struct Ranks {
    /// S, A, B, C, D
    letters: [TextureHandle; 5],
    /// the game's lines behind the rank, white
    pub lines: TextureHandle,
    pub high_score: TextureHandle,
    /// the gains' signs, 72 wide each: level up, a new skill, character, weapon set
    pub signs: TextureHandle,
}

impl Ranks {
    pub(super) fn letter(&self, letter: char) -> &TextureHandle {
        &self.letters["SABCD".find(letter).unwrap_or(4)]
    }
}

/// the ranks S, A and B in the results' sheet; C and D are small there, so those are drawings of ours
const LETTERS: [[usize; 4]; 3] = [[0, 57, 24, 35], [27, 57, 25, 35], [0, 92, 24, 35]];
const RANK_C: &[u8] = include_bytes!("../../../art/rank_C.png");
const RANK_D: &[u8] = include_bytes!("../../../art/rank_D.png");
const RANK_LINES: [usize; 4] = [119, 58, 99, 23];
/// the badge, in English
const HIGH_SCORE: [usize; 4] = [69, 96, 50, 10];
/// the gains' signs in the buttons' sheet, 18 wide each
const GAIN_SIGNS: [usize; 4] = [18, 54, 72, 18];

/// a portrait's place in Lists::tiles: 0-15 the characters, the second outfits from 8 on,
/// SPECIAL, UNKNOWN
pub(super) fn tile(i: usize) -> [f32; 4] {
    [2.0 + (i % 4) as f32 * 55.0, 2.0 + (i / 4) as f32 * 47.0, 52.0, 44.0].map(|v| v * 4.0)
}

/// what a view is drawn from
#[derive(Clone)]
pub(super) struct Pictures {
    pub wireframe: TextureHandle,
    /// the dark glossy plate under a weapon
    pub plate: TextureHandle,
    /// the skill sheet at 4x
    pub skills: TextureHandle,
    pub stage: TextureHandle,
    pub back: TextureHandle,
    /// the weapon set's sheet at 4x, 64 x 64 a weapon before that
    pub weapons: TextureHandle,
    pub person: TextureHandle,
}

impl Art {
    pub(super) fn load(romfs: &Path) -> Result<Art, String> {
        let read = |name: &str| assets::texture(&romfs.join("id_merce").join(name));
        let wireframe = read("30_menu/tex/tex_bg_ID_HQ.tex")?;
        let lines = read("04_loading/tex/loading_ID_GSM.tex")?;
        let result = Arc::new(read("60_result/tex/result_ID_HQ.tex")?);
        let signs = Arc::new(read("00_font/BTN_00_ID_HQ.tex")?);
        let made = |i: usize| {
            let (result, signs) = (result.clone(), signs.clone());
            Picture::new(format!("rem3d rank {i}"), move || match i {
                0..=2 => rank_letter(&crop(&result, LETTERS[i])),
                3 => super::super::pad_art::read(RANK_C, 1.0),
                4 => super::super::pad_art::read(RANK_D, 1.0),
                5 => super::super::white(enlarge(&crop(&result, RANK_LINES), 4, false)),
                6 => enlarge(&crop(&result, HIGH_SCORE), 4, true),
                _ => enlarge(&crop(&signs, GAIN_SIGNS), 4, true),
            })
        };
        let sheets = Arc::new(Sheets {
            stage: read("02_icon/tex/stage_00_ID_HQ.tex")?,
            item: read("02_icon/tex/item_00_ID_HQ.tex")?,
            skill: read("02_icon/tex/skill_ID_HQ.tex")?,
            weapons: (0..10).map(|set| read(&format!("02_icon/tex/wpset_{set:02}_ID_HQ.tex"))).collect::<Result<_, _>>()?,
            tiles: read("02_icon/tex/chara_ID_HQ.tex")?,
            medals: read("02_icon/tex/trofy_ID_HQ.tex")?,
            people: [read("30_menu/tex/plof_0_ID_HQ.tex")?, read("30_menu/tex/plof_1_ID_HQ.tex")?],
            cockpit: read("10_cockpit/tex/cockpit_00_ID_HQ.tex")?,
        });
        let [item, skill, tiles, locked, medals, items, no_use] = [0; 7].map(|_| sheets.clone());
        Ok(Art {
            wireframe: Picture::new("rem3d hub wireframe".into(), move || wireframe),
            lines: Picture::new("rem3d loading lines".into(), move || super::super::white(lines)),
            plate: Picture::new("rem3d hub plate".into(), move || enlarge(&crop(&item.item, [192, 192, 64, 64]), 4, true)),
            skills: Picture::new("rem3d hub skills".into(), move || enlarge(&skill.skill, 4, true)),
            tiles: Picture::new("rem3d hub tiles".into(), move || enlarge(&tiles.tiles, 4, true)),
            medals: Picture::new("rem3d hub medals".into(), move || enlarge(&medals.medals, 4, true)),
            locked: Picture::new("rem3d hub locked".into(), move || enlarge(&grey(crop(&locked.tiles, LOCKED)), 4, true)),
            items: Picture::new("rem3d hub items".into(), move || enlarge(&items.item, 4, true)),
            no_use: Picture::new("rem3d hub no use".into(), move || enlarge(&crop(&no_use.cockpit, NO_USE), 4, true)),
            ranks: std::array::from_fn(made),
            stages: none(STAGES),
            backs: none(STAGES),
            weapons: none(10),
            people: none(PEOPLE.len()),
            sheets,
        })
    }

    /// the wireframe and the circuit lines, each once it's made
    pub(super) fn loading(&mut self, ctx: &egui::Context) -> (Option<TextureHandle>, Option<TextureHandle>) {
        let get = |picture: &mut Picture| picture.ready().then(|| picture.get(ctx).clone());
        (get(&mut self.wireframe), get(&mut self.lines))
    }

    /// starts making what a view needs, if it isn't made yet; whether all of it is ready
    pub(super) fn prepare(&mut self, stage: usize, weapons: usize, person: usize) -> bool {
        let (stage, weapons, person) = (stage.min(STAGES - 1), weapons.min(8), person.min(PEOPLE.len() - 1));
        let stage = self.prepare_stage(stage);
        let ready = [stage, self.weapons_ready(weapons), self.person_ready(person)];
        ready.into_iter().all(|ready| ready) && self.wireframe.ready() && self.plate.ready() && self.skills.ready()
    }

    /// makes every stage's pictures ahead, for MISSION SELECT: started at once, uploaded one a frame
    pub(super) fn warm(&mut self, ctx: &egui::Context) {
        for stage in 0..STAGES {
            self.prepare_stage(stage);
        }
        let waiting = |slot: &&mut Option<Picture>| slot.as_ref().is_some_and(|picture| picture.texture.is_none() && picture.ready());
        if let Some(Some(picture)) = self.stages.iter_mut().chain(&mut self.backs).find(waiting) {
            picture.get(ctx);
        }
    }

    /// makes every character's and weapon set's pictures ahead, for CHARACTER SELECT: two at a time,
    /// uploaded one a frame
    pub(super) fn warm_people(&mut self, ctx: &egui::Context) {
        let made = |slot: &&mut Option<Picture>| slot.as_ref().is_some_and(|picture| picture.texture.is_none() && picture.ready());
        if let Some(Some(picture)) = self.people.iter_mut().chain(&mut self.weapons).find(made) {
            picture.get(ctx);
            return;
        }
        self.tiles.ready().then(|| self.tiles.get(ctx));
        self.locked.ready().then(|| self.locked.get(ctx));
        self.medals.ready().then(|| self.medals.get(ctx));
        let making = |slots: &[Option<Picture>]| slots.iter().flatten().filter(|picture| !picture.ready()).count();
        if making(&self.people) + making(&self.weapons) < 2 {
            if let Some(person) = self.people.iter().position(Option::is_none) {
                self.person_ready(person);
            } else if let Some(set) = self.weapons.iter().position(Option::is_none) {
                self.weapons_ready(set);
            }
        }
    }

    /// the inventory's: the item sheet at 4x, 64 x 64 an item before that, and the "no use" sign;
    /// None till they're made (they're made at load)
    pub(super) fn inventory(&mut self, ctx: &egui::Context, set: usize) -> Option<(TextureHandle, TextureHandle, TextureHandle, TextureHandle)> {
        let ready = self.items.ready() && self.no_use.ready() && self.skills.ready() && self.weapons_ready(set.min(8));
        ready.then(|| (self.items.get(ctx).clone(), self.no_use.get(ctx).clone(), self.skills.get(ctx).clone(), self.weapons(ctx, set.min(8))))
    }

    /// whether the results' own pictures are made
    pub(super) fn results_ready(&self) -> bool {
        self.ranks.iter().all(Picture::ready) && self.tiles.ready()
    }

    pub(super) fn ranks(&mut self, ctx: &egui::Context) -> Ranks {
        let [s, a, b, c, d, lines, high_score, signs] = self.ranks.each_mut().map(|picture| picture.get(ctx).clone());
        Ranks { letters: [s, a, b, c, d], lines, high_score, signs }
    }

    /// MEDAL's sheet at 4x
    pub(super) fn medals(&mut self, ctx: &egui::Context) -> TextureHandle {
        self.medals.get(ctx).clone()
    }

    pub(super) fn lists(&mut self, ctx: &egui::Context) -> Lists {
        Lists { tiles: self.tiles.get(ctx).clone(), locked: self.locked.get(ctx).clone(), plate: self.plate.get(ctx).clone(), skills: self.skills.get(ctx).clone() }
    }

    /// starts making a character's picture, if it isn't made yet; whether it's ready
    pub(super) fn person_ready(&mut self, person: usize) -> bool {
        let sheets = self.sheets.clone();
        let make = move || enlarge(&crop(&sheets.people[person / 8], PEOPLE[person].0), 4, true);
        self.people[person].get_or_insert_with(|| Picture::new(format!("rem3d hub person {person}"), make)).ready()
    }

    /// a weapon set's, the same; 9: the "?"s
    pub(super) fn weapons_ready(&mut self, set: usize) -> bool {
        let sheets = self.sheets.clone();
        let make = move || enlarge(&sheets.weapons[set], 4, true);
        self.weapons[set].get_or_insert_with(|| Picture::new(format!("rem3d hub weapons {set}"), make)).ready()
    }

    pub(super) fn person(&mut self, ctx: &egui::Context, person: usize) -> TextureHandle {
        self.person_ready(person);
        self.people[person].as_mut().expect("prepared").get(ctx).clone()
    }

    pub(super) fn weapons(&mut self, ctx: &egui::Context, set: usize) -> TextureHandle {
        self.weapons_ready(set);
        self.weapons[set].as_mut().expect("prepared").get(ctx).clone()
    }

    /// every stage's picture
    pub(super) fn stages(&mut self, ctx: &egui::Context) -> Vec<TextureHandle> {
        (0..STAGES)
            .map(|stage| {
                self.prepare_stage(stage);
                self.stages[stage].as_mut().expect("prepared").get(ctx).clone()
            })
            .collect()
    }

    /// a stage's picture once it's made
    pub(super) fn stage(&mut self, ctx: &egui::Context, stage: usize) -> Option<TextureHandle> {
        let stage = stage.min(STAGES - 1);
        self.prepare_stage(stage);
        self.stages[stage].as_mut().filter(|picture| picture.ready()).map(|picture| picture.get(ctx).clone())
    }

    /// a stage's backdrop
    pub(super) fn back(&mut self, ctx: &egui::Context, stage: usize) -> TextureHandle {
        let stage = stage.min(STAGES - 1);
        self.prepare_stage(stage);
        self.backs[stage].as_mut().expect("prepared").get(ctx).clone()
    }

    fn prepare_stage(&mut self, stage: usize) -> bool {
        let start = |slot: &mut Option<Picture>, name: &str, make: fn(&Image) -> Image| {
            let sheets = self.sheets.clone();
            slot.get_or_insert_with(|| Picture::new(format!("rem3d hub {name} {stage}"), move || make(&stage_part(&sheets.stage, stage)))).ready()
        };
        let picture = start(&mut self.stages[stage], "stage", |part| enlarge(part, 3, false));
        start(&mut self.backs[stage], "back", toned) && picture
    }

    /// a view's pictures, waiting for any still being made
    pub(super) fn pictures(&mut self, ctx: &egui::Context, stage: usize, weapons: usize, person: usize) -> Pictures {
        self.prepare(stage, weapons, person);
        let (stage, weapons, person) = (stage.min(STAGES - 1), weapons.min(8), person.min(PEOPLE.len() - 1));
        let get = |slot: &mut Option<Picture>| slot.as_mut().expect("prepared").get(ctx).clone();
        Pictures {
            wireframe: self.wireframe.get(ctx).clone(),
            plate: self.plate.get(ctx).clone(),
            skills: self.skills.get(ctx).clone(),
            stage: get(&mut self.stages[stage]),
            back: get(&mut self.backs[stage]),
            weapons: get(&mut self.weapons[weapons]),
            person: get(&mut self.people[person]),
        }
    }
}

fn none(n: usize) -> Vec<Option<Picture>> {
    (0..n).map(|_| None).collect()
}

fn crop(image: &Image, [x, y, w, h]: [usize; 4]) -> Image {
    let pixels = (y..y + h).flat_map(|row| image.pixels[(row * image.width + x) * 4..][..w * 4].iter().copied()).collect();
    // the same part of the upscaled one, k times as big
    let big = image.big.as_ref().map(|big| {
        let k = big.width / image.width;
        Box::new(crop(big, [x * k, y * k, w * k, h * k]))
    });
    Image { width: w, height: h, pixels, big }
}

/// its lightness alone
fn grey(mut image: Image) -> Image {
    for p in image.pixels.chunks_exact_mut(4) {
        let light = (p[0] as f32 * 0.213 + p[1] as f32 * 0.715 + p[2] as f32 * 0.072).round() as u8;
        p[..3].fill(light);
    }
    image.big = image.big.map(|big| Box::new(grey(*big)));
    image
}

fn stage_part(sheet: &Image, stage: usize) -> Image {
    let mut part = crop(sheet, [stage % 3 * 160 + 5, stage / 3 * 80 + 5, STAGE_PART[0], STAGE_PART[1]]);
    for pixels in std::iter::once(&mut part.pixels).chain(part.big.as_mut().map(|big| &mut big.pixels)) {
        pixels.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
    }
    part
}

/// floats, premultiplied RGBA 0-255, while a picture is worked on
struct Floats {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

/// the weights of one output pixel: the first input pixel and theirs from there
type Weights = Vec<(usize, Vec<f32>)>;

/// Lanczos, 3 lobes, from `from` pixels to `to` (more of them)
fn lanczos(from: usize, to: usize) -> Weights {
    let scale = from as f32 / to as f32;
    let sinc = |x: f32| if x.abs() < 1e-5 { 1.0 } else { (std::f32::consts::PI * x).sin() / (std::f32::consts::PI * x) };
    (0..to)
        .map(|i| {
            let centre = (i as f32 + 0.5) * scale - 0.5;
            let first = (centre - 3.0).ceil().max(0.0) as usize;
            let last = ((centre + 3.0).floor() as usize).min(from - 1);
            let weights: Vec<f32> = (first..=last).map(|j| j as f32 - centre).map(|x| sinc(x) * sinc(x / 3.0)).collect();
            let sum: f32 = weights.iter().sum();
            (first, weights.into_iter().map(|w| w / sum).collect())
        })
        .collect()
}

fn gaussian(size: usize, radius: f32) -> Weights {
    let reach = (radius * 2.6).ceil() as isize;
    (0..size as isize)
        .map(|i| {
            let (first, last) = ((i - reach).max(0), (i + reach).min(size as isize - 1));
            let weights: Vec<f32> = (first..=last).map(|j| (-((j - i) as f32 / radius).powi(2) / 2.0).exp()).collect();
            let sum: f32 = weights.iter().sum();
            (first as usize, weights.into_iter().map(|w| w / sum).collect())
        })
        .collect()
}

/// the picture's rows, then its columns, each output pixel a weighted sum
fn filter(image: &Floats, across: &Weights, down: &Weights) -> Floats {
    let width = across.len();
    let mut rows = vec![[0.0f32; 4]; width * image.height];
    for (out, row) in rows.chunks_exact_mut(width).zip(image.pixels.chunks_exact(image.width)) {
        for (to, (first, weights)) in out.iter_mut().zip(across) {
            for (from, w) in row[*first..].iter().zip(weights) {
                (0..4).for_each(|c| to[c] += from[c] * w);
            }
        }
    }
    let mut pixels = vec![[0.0f32; 4]; width * down.len()];
    for (out, (first, weights)) in pixels.chunks_exact_mut(width).zip(down) {
        for (row, w) in rows[first * width..].chunks_exact(width).zip(weights) {
            for (to, from) in out.iter_mut().zip(row) {
                (0..4).for_each(|c| to[c] += from[c] * w);
            }
        }
    }
    Floats { width, height: down.len(), pixels }
}

/// k times as big; sharp: an unsharp mask on its colours (radius 3, 70 %, from 2 up). An upscaled
/// picture is taken as it is, its places those of one k times as big
fn enlarge(image: &Image, k: usize, sharp: bool) -> Image {
    if let Some(big) = &image.big {
        return Image { width: image.width * k, height: image.height * k, pixels: Vec::new(), big: Some(big.clone()) };
    }
    let pixels = image.pixels.chunks_exact(4).map(|p| [p[0], p[1], p[2], 255].map(|c| c as f32 * p[3] as f32 / 255.0)).collect();
    let small = Floats { width: image.width, height: image.height, pixels };
    let mut big = filter(&small, &lanczos(image.width, image.width * k), &lanczos(image.height, image.height * k));
    for p in &mut big.pixels {
        let alpha = p[3].clamp(0.0, 255.0);
        let plain = |c: f32| if alpha < 0.5 { 0.0 } else { (c * 255.0 / alpha).clamp(0.0, 255.0) };
        *p = [plain(p[0]), plain(p[1]), plain(p[2]), alpha];
    }
    if sharp {
        let soft = filter(&big, &gaussian(big.width, 3.0), &gaussian(big.height, 3.0));
        for (p, soft) in big.pixels.iter_mut().zip(&soft.pixels) {
            for c in 0..3 {
                let more = p[c] - soft[c];
                if more.abs() >= 2.0 {
                    p[c] += more * 0.7;
                }
            }
        }
    }
    bytes(&big)
}

fn bytes(image: &Floats) -> Image {
    Image { width: image.width, height: image.height, pixels: image.pixels.iter().flat_map(|p| p.map(|c| c.round().clamp(0.0, 255.0) as u8)).collect(), big: None }
}

/// a stage's picture blurred, its lightness stretched to the full range and toned: dark brown,
/// the menus' orange brown, light orange
fn toned(image: &Image) -> Image {
    const TONES: [[f32; 3]; 3] = [[6.0, 3.0, 1.0], [96.0, 38.0, 8.0], [255.0, 150.0, 60.0]];
    let pixels = image.pixels.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]].map(|c| c as f32)).collect();
    let small = Floats { width: image.width, height: image.height, pixels };
    let big = filter(&small, &lanczos(image.width, 480), &lanczos(image.height, 270));
    let mut soft = filter(&big, &gaussian(480, 9.0), &gaussian(270, 9.0));
    let light = |p: &[f32; 4]| p[0] * 0.299 + p[1] * 0.587 + p[2] * 0.114;
    let (low, high) = soft.pixels.iter().map(light).fold((255.0f32, 0.0f32), |(low, high), l| (low.min(l), high.max(l)));
    for p in &mut soft.pixels {
        let t = (light(p) - low) / (high - low).max(1.0) * 2.0;
        let i = (t as usize).min(1);
        let tone = |c: usize| TONES[i][c] + (TONES[i + 1][c] - TONES[i][c]) * (t - i as f32);
        *p = [tone(0), tone(1), tone(2), 255.0];
    }
    bytes(&soft)
}

/// one channel of a picture while a letter is worked on
struct Mask {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Mask {
    fn through(&self, across: &Weights, down: &Weights) -> Mask {
        let pixels = self.values.iter().map(|&v| [v, 0.0, 0.0, 0.0]).collect();
        let out = filter(&Floats { width: self.width, height: self.height, pixels }, across, down);
        Mask { width: out.width, height: out.height, values: out.pixels.into_iter().map(|p| p[0]).collect() }
    }

    fn soft(&self, radius: f32) -> Mask {
        self.through(&gaussian(self.width, radius), &gaussian(self.height, radius))
    }

    fn map(mut self, f: impl Fn(f32) -> f32) -> Mask {
        self.values.iter_mut().for_each(|v| *v = f(*v).clamp(0.0, 1.0));
        self
    }

    /// 0 outside
    fn at(&self, x: isize, y: isize) -> f32 {
        if x < 0 || y < 0 || x >= self.width as isize || y >= self.height as isize { 0.0 } else { self.values[y as usize * self.width + x as usize] }
    }

    /// its shape alone, w/ `pad` clear around it
    fn trimmed(&self, pad: usize) -> Mask {
        let inside = |x: usize, y: usize| self.values[y * self.width + x] > 0.5;
        let columns: Vec<usize> = (0..self.width).filter(|&x| (0..self.height).any(|y| inside(x, y))).collect();
        let rows: Vec<usize> = (0..self.height).filter(|&y| (0..self.width).any(|x| inside(x, y))).collect();
        let (Some((&left, &right)), Some((&top, &bottom))) = (columns.first().zip(columns.last()), rows.first().zip(rows.last())) else {
            return Mask { width: 1 + 2 * pad, height: 1 + 2 * pad, values: vec![0.0; (1 + 2 * pad) * (1 + 2 * pad)] };
        };
        let (width, height, pad_by) = (right - left + 1 + 2 * pad, bottom - top + 1 + 2 * pad, pad as isize);
        let place = |i: usize| ((i % width) as isize - pad_by, (i / width) as isize - pad_by);
        let values = (0..width * height)
            .map(|i| match place(i) {
                (x, y) if x < 0 || y < 0 || x > (right - left) as isize || y > (bottom - top) as isize => 0.0,
                (x, y) => self.at(x + left as isize, y + top as isize),
            })
            .collect();
        Mask { width, height, values }
    }

    /// grown by `by` each way, square
    fn grown(&self, by: usize) -> Mask {
        let line = |values: &[f32]| -> Vec<f32> { (0..values.len()).map(|i| values[i.saturating_sub(by)..(i + by + 1).min(values.len())].iter().fold(0.0f32, |a, &b| a.max(b))).collect() };
        let rows: Vec<f32> = self.values.chunks_exact(self.width).flat_map(line).collect();
        let mut values = vec![0.0; rows.len()];
        for x in 0..self.width {
            let column: Vec<f32> = (0..self.height).map(|y| rows[y * self.width + x]).collect();
            line(&column).into_iter().enumerate().for_each(|(y, v)| values[y * self.width + x] = v);
        }
        Mask { width: self.width, height: self.height, values }
    }
}

/// how high a letter is made, and the clear edge around it (6 %)
const LETTER: usize = 500;
const LETTER_PAD: usize = 30;

/// a rank's letter from the game's sheet, its metal's shape drawn again large in the menus' orange
/// (the mock's make_rank_letters.py, at half its size)
fn rank_letter(part: &Image) -> Image {
    // the upscaled sheet's has the finer edge
    let upscaled = part.big.is_some();
    let part = part.big.as_deref().unwrap_or(part);
    // the metal is bright, its outline dark
    let light = |p: &[u8]| (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0 * p[3] as f32 / 255.0;
    let mut small = Mask { width: part.width, height: part.height, values: part.pixels.chunks_exact(4).map(light).collect() };
    if upscaled {
        small = small.map(|v| v * 1.6);
    } else {
        // the metal darkens downwards: each row by its own brightest, so what an edge's pixels say of
        // where it is stays
        let brightest: Vec<f32> = small.values.chunks_exact(small.width).map(|row| row.iter().fold(0.0f32, |a, &b| a.max(b))).collect();
        for (y, row) in small.values.chunks_exact_mut(part.width).enumerate() {
            let near = &brightest[y.saturating_sub(2)..(y + 3).min(brightest.len())];
            let most = near.iter().sum::<f32>() / near.len() as f32;
            row.iter_mut().for_each(|v| *v = (*v / most.max(0.05)).min(1.0));
        }
    }
    let k = (1100 / part.height).max(1);
    let big = small.through(&lanczos(part.width, part.width * k), &lanczos(part.height, part.height * k)).soft(if upscaled { 6.4 } else { k as f32 * 0.9 });
    let shape = big.map(|v| if v > 118.0 / 255.0 { 1.0 } else { 0.0 }).trimmed(0);
    let width = (shape.width as f32 * LETTER as f32 / shape.height as f32).round().max(1.0) as usize;
    let resized = shape.through(&shrink(shape.width, width), &shrink(shape.height, LETTER));
    let padded = Mask { width: resized.width, height: resized.height, values: resized.values }.trimmed(25);
    let smooth = padded.soft(5.5).map(|v| (v - 0.5) * 12.0 + 0.5).trimmed(LETTER_PAD);
    let outline = smooth.grown(12).soft(1.0);
    let edge = |dx: isize, dy: isize| {
        let values = (0..smooth.values.len()).map(|i| (smooth.values[i] - smooth.at((i % smooth.width) as isize - dx, (i / smooth.width) as isize - dy)).max(0.0)).collect();
        Mask { width: smooth.width, height: smooth.height, values }.soft(1.5)
    };
    // lit from the upper left
    let (lit, dark) = (edge(4, 5), edge(-4, -5));
    let tones = [(0.0, [255.0, 176.0, 60.0]), (0.45, [255.0, 128.0, 0.0]), (1.0, [150.0, 62.0, 0.0])];
    let mut pixels = Vec::with_capacity(smooth.values.len() * 4);
    for i in 0..smooth.values.len() {
        let down = (((i / smooth.width) as f32 - LETTER_PAD as f32) / LETTER as f32).clamp(0.0, 1.0);
        let [(from, a), (to, b)] = if down < 0.45 { [tones[0], tones[1]] } else { [tones[1], tones[2]] };
        let (inside, around) = (smooth.values[i].clamp(0.0, 1.0), outline.values[i].clamp(0.0, 1.0));
        for c in 0..3 {
            let mut tone = a[c] + (b[c] - a[c]) * (down - from) / (to - from);
            tone += ([255.0, 250.0, 240.0][c] - tone) * lit.values[i].clamp(0.0, 1.0) * 0.55;
            tone += ([30.0, 10.0, 0.0][c] - tone) * dark.values[i].clamp(0.0, 1.0) * 0.45;
            pixels.push((([14.0, 8.0, 5.0][c] * (1.0 - inside)) + tone * inside).round().clamp(0.0, 255.0) as u8);
        }
        pixels.push((around.max(inside) * 255.0).round() as u8);
    }
    Image { width: smooth.width, height: smooth.height, pixels, big: None }
}

/// from `from` pixels to fewer (or more), each the average of those it covers
fn shrink(from: usize, to: usize) -> Weights {
    if to >= from {
        return lanczos(from, to);
    }
    let scale = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let (start, end) = (i as f32 * scale, (i as f32 + 1.0) * scale);
            let (first, last) = (start as usize, (end.ceil() as usize).min(from));
            let weights: Vec<f32> = (first..last).map(|j| (end.min(j as f32 + 1.0) - start.max(j as f32)).max(0.0) / scale).collect();
            (first, weights)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_made_from_the_sheet_and_the_upscaled_one() {
        // a bright bar in a dark outline, as big as in the game's sheet and 4x that
        let bar = |k: usize| {
            let mut pixels = vec![0u8; 24 * k * 35 * k * 4];
            for y in 2 * k..33 * k {
                for x in 5 * k..19 * k {
                    let metal = (6 * k..18 * k).contains(&x) && (3 * k..32 * k).contains(&y);
                    pixels[(y * 24 * k + x) * 4..][..4].copy_from_slice(&if metal { [220, 220, 220, 255] } else { [10, 10, 10, 255] });
                }
            }
            Image { width: 24 * k, height: 35 * k, pixels, big: None }
        };
        let upscaled = Image { big: Some(Box::new(bar(4))), ..bar(1) };
        for (name, part) in [("the game's", bar(1)), ("upscaled", upscaled)] {
            let letter = rank_letter(&part);
            assert!(letter.height.abs_diff(LETTER + 2 * LETTER_PAD) <= 6, "{name}: {}", letter.height);
            let at = |x: usize, y: usize| &letter.pixels[(y * letter.width + x) * 4..][..4];
            let middle = at(letter.width / 2, letter.height / 2);
            assert!(middle[0] > 200 && middle[2] < 20 && middle[3] == 255, "{name}: {middle:?}");
            assert_eq!(at(0, 0)[3], 0, "{name}: clear around it");
            let outline = at(LETTER_PAD - 6, letter.height / 2);
            assert!(outline[0] < 40 && outline[3] > 200, "{name}: {outline:?}");
        }
    }

    #[test]
    fn enlarging_keeps_flat_colours_and_clear_edges() {
        let mut pixels = vec![0u8; 8 * 8 * 4];
        for y in 0..8 {
            for x in 4..8 {
                pixels[(y * 8 + x) * 4..][..4].copy_from_slice(&[200, 100, 50, 255]);
            }
        }
        let big = enlarge(&Image { width: 8, height: 8, pixels, big: None }, 4, false);
        assert_eq!((big.width, big.height), (32, 32));
        let at = |x: usize, y: usize| &big.pixels[(y * 32 + x) * 4..][..4];
        assert_eq!(at(31, 16), [200, 100, 50, 255]);
        assert_eq!(at(0, 16)[3], 0);
        // no dark rim: half clear pixels keep their colour
        let edge = (0..32).map(|x| at(x, 16)).find(|p| p[3] > 60 && p[3] < 200).expect("a soft edge");
        assert!(edge[0] > 195 && edge[0] < 205, "{edge:?}");
    }

    #[test]
    fn the_people_are_inside_their_sheets() {
        for ([x, y, w, h], _, _) in PEOPLE {
            assert!(x + w <= 1024 && y + h <= 512);
        }
    }

    #[test]
    fn toned_pictures_span_the_tones() {
        let pixels = (0..150 * 70).flat_map(|i| [if i % 150 < 75 { 0u8 } else { 255 }; 3].into_iter().chain([255])).collect();
        let toned = toned(&Image { width: 150, height: 70, pixels, big: None });
        assert_eq!((toned.width, toned.height), (480, 270));
        assert_eq!(&toned.pixels[..3], [6, 3, 1]);
        assert_eq!(&toned.pixels[479 * 4..][..3], [255, 150, 60]);
    }
}
