//! The mission results (approved mock: screenshots/mock/m7/22_results.html, version B;
//! docs/DESIGN-RESULTS.md): the numbers count up, the rank lands, then what was gained comes in one
//! by one, and the skills in use show how far they came. One press shows everything, the next goes on.
//!
//! overrides/results.c says when, hands over what the game worked out, and does what is asked for
//! here: the sounds and the one OK the game gets. Without skills in use it is the mock's version A.
//!
//! Also from there: the medals won, told over whatever comes next, and the credits' Skip.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, Mesh, Pos2, Shape, TextureHandle};
use zakuro::Scheme;

use super::super::screens::Fade;
use super::super::{circle_keys, keys, rgba, size, Canvas, FontTex, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, MOUSE_WHEEL, WHITE};
use super::art::{self, Art, Pictures, Ranks};
use super::coin::{Earned, Strip};
use super::draw::{cut_by, Layout, Point, Scene, GAP};
use super::inventory::on_picture;
use super::person::{one_line, SOFT};
use super::{loading, low, medal, saves, smooth, Button, Skill, Texts, View};

/// what we ask for (overrides/results.c, ASK_*)
pub(super) const SLOT_ASK: usize = 95;
const ASK_SKIP_SOUND: u32 = 1;
const ASK_HIGH_SOUND: u32 = 2;
const ASK_OK: u32 = 4;
const ASK_CREDITS_SKIP: u32 = 8;
// and what is handed over
const SLOT_RESULTS: usize = 99;
const SLOT_NUMBERS: usize = 100;
const SLOT_BEFORE: usize = 104;
const SLOT_AFTER: usize = 107;
const SLOT_NEEDED: usize = 110;
const SLOT_OTHER: usize = 112;
const SLOT_GAINS: usize = 113;
const SLOTS_GAINS: usize = 15;

/// what a mission added to a skill's bar
const ADDED: [u8; 3] = [255, 226, 150];

/// when each number starts and how long it counts, in seconds from the fade in's start
const ROWS: [[f32; 2]; 4] = [[0.3, 0.4], [0.7, 0.4], [1.1, 0.8], [1.9, 0.4]];
const SCORE: usize = 2;
const RANK: f32 = 2.3;
const LANDING: f32 = 0.3;
const HIGH: f32 = 2.6;
const GAINS: f32 = 2.8;
/// from one gain to the next
const GAIN: f32 = 0.35;
/// nothing is taken this long, as it comes up and once all is shown
const GUARD: f32 = 0.5;
const FADE: f32 = 0.2;
/// everything there
const ALL: f32 = 1000.0;
/// the gains that show at once
const SHOWN: usize = 6;
const GAIN_H: f32 = 66.0;
/// a held direction moves again after, then every
const REPEAT: [f32; 2] = [0.4, 0.1];

/// quick, then slow
fn out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn part(t: f32, from: f32, over: f32) -> f32 {
    ((t - from) / over).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gain {
    Up(u8),
    Skill(u8),
    Person(u8),
    Set(u8),
}

impl Gain {
    fn unpack(byte: u8) -> Gain {
        let number = byte & 63;
        match byte >> 6 {
            0 => Gain::Up(number),
            1 => Gain::Skill(number),
            2 => Gain::Person(number),
            _ => Gain::Set(number),
        }
    }

    /// its place among art's signs
    fn sign(self) -> usize {
        match self {
            Gain::Up(_) => 0,
            Gain::Skill(_) => 1,
            Gain::Person(_) => 2,
            Gain::Set(_) => 3,
        }
    }

    fn name(self, messages: &HashMap<String, String>) -> String {
        match self {
            Gain::Up(skill) | Gain::Skill(skill) => skill_name(messages, skill),
            Gain::Person(who) => one_line(messages, &format!("chr_name_{}{}", who / 8, who % 8)),
            // by its character
            Gain::Set(set @ 0..=7) => one_line(messages, &format!("chr_name_0{set}")),
            Gain::Set(_) => one_line(messages, "chr_name_08"),
        }
    }
}

fn skill_name(messages: &HashMap<String, String>, skill: u8) -> String {
    one_line(messages, &format!("skill_name_{:02}", skill as u32 * 3))
}

/// a skill in use, before the mission's points and after. A level's points count from 0
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Progress {
    id: u8,
    /// 0-2
    level: u8,
    points: u32,
    /// what the next level needs, 0 at the last
    need: u32,
    up: bool,
    after: u32,
    after_need: u32,
}

impl Progress {
    fn unpack(before: u32, after: u32, need: u32) -> Option<Progress> {
        let id = (before & 31) as u8;
        (id < 30).then_some(Progress { id, level: (before >> 5 & 3) as u8, points: before >> 8, need, up: before >> 7 & 1 != 0, after: after & 0xFFFF, after_need: after >> 16 })
    }

    /// its level, points and what the next needs, `share` of the way
    fn at(&self, share: f32) -> (u8, u32, u32) {
        if share >= 1.0 {
            return (self.level + self.up as u8, self.after, self.after_need);
        }
        let gained = if self.up { self.need.saturating_sub(self.points) + self.after } else { self.after.saturating_sub(self.points) };
        let now = self.points + (gained as f32 * share).round() as u32;
        if self.up && now >= self.need { (self.level + 1, now - self.need, self.after_need) } else { (self.level, now, self.need) }
    }
}

/// one mission's results
#[derive(Clone, Debug, PartialEq)]
struct Data {
    view: View,
    rank: usize,
    high: bool,
    /// enemies, combo, score, skill points
    numbers: [u32; 4],
    skills: [Option<Progress>; 3],
    gains: Vec<Gain>,
    /// Play Coins
    earned: Option<Earned>,
}

impl Data {
    fn read(state: u32) -> Data {
        let slot = zakuro::frontend_value;
        let needed = [slot(SLOT_NEEDED) & 0xFFFF, slot(SLOT_NEEDED) >> 16, slot(SLOT_NEEDED + 1) & 0xFFFF];
        let gains: Vec<u8> = (0..SLOTS_GAINS).flat_map(|i| slot(SLOT_GAINS + i).to_le_bytes()).collect();
        Data {
            view: View::read(),
            rank: (state >> 5 & 7).min(5) as usize,
            high: state >> 4 & 1 != 0,
            numbers: [0, 1, 2, 3].map(|i| slot(SLOT_NUMBERS + i)),
            skills: [0, 1, 2].map(|i| Progress::unpack(slot(SLOT_BEFORE + i), slot(SLOT_AFTER + i), needed[i])),
            gains: gains.into_iter().take((state >> 8 & 0xFF) as usize).map(Gain::unpack).collect(),
            earned: Earned::unpack(slot(SLOT_NEEDED + 1)),
        }
    }
}

/// where it is, by the clock and the presses. One press does one thing, in the state it was made in
#[derive(Clone, Copy, Debug)]
struct Steps {
    high: bool,
    /// when all is shown by itself
    end: f32,
    skipped: Option<f32>,
    left: Option<f32>,
    /// the badge's sound was asked for
    told: bool,
}

impl Steps {
    fn new(high: bool, gains: usize) -> Steps {
        let end = match gains {
            0 if high => HIGH + 0.2,
            0 => RANK + LANDING,
            n => GAINS + n as f32 * GAIN,
        };
        Steps { high, end, skipped: None, left: None, told: false }
    }

    /// the time to draw
    fn shown(&self, t: f32) -> f32 {
        if self.skipped.is_some() { ALL } else { t }
    }

    /// how long all has been shown
    fn done(&self, t: f32) -> Option<f32> {
        let since = t - self.skipped.unwrap_or(self.end);
        (since >= 0.0).then_some(since)
    }

    /// what to ask for as time passes: the badge's sound as it lands
    fn tick(&mut self, t: f32) -> u32 {
        if self.high && !self.told && self.shown(t) >= HIGH {
            self.told = true;
            return ASK_HIGH_SOUND;
        }
        0
    }

    fn press(&mut self, t: f32) -> u32 {
        if t < GUARD || self.left.is_some() {
            return 0;
        }
        match self.done(t) {
            None => {
                self.skipped = Some(t);
                ASK_SKIP_SOUND | self.tick(t)
            }
            Some(since) if since >= GUARD => {
                self.left = Some(t);
                ASK_OK
            }
            Some(_) => 0,
        }
    }
}

/// the first gain shown: the last ones as they come in, then where the player moved it
#[derive(Clone, Copy, Debug, Default)]
struct List {
    count: usize,
    top: usize,
    /// what's drawn, on its way there
    at: f32,
}

impl List {
    fn last(&self) -> usize {
        self.count.saturating_sub(SHOWN)
    }

    /// those that have begun to come in
    fn begun(&self, t: f32) -> usize {
        if t < GAINS { 0 } else { (((t - GAINS) / GAIN) as usize + 1).min(self.count) }
    }

    fn step(&mut self, by: i32) {
        self.top = (self.top as i32 + by).clamp(0, self.last() as i32) as usize;
    }

    fn follow(&mut self, passed: f32) {
        let to = self.top as f32;
        self.at += (to - self.at) * (1.0 - (-passed * 18.0).exp());
        if (to - self.at).abs() < 0.004 {
            self.at = to;
        }
    }
}

/// one mission's results, up
struct Shown {
    data: Data,
    texts: Texts,
    hot: bool,
    skills: [String; 3],
    gains: Vec<String>,
    /// from when its pictures were there
    since: Option<Instant>,
    steps: Steps,
    list: List,
    pictures: Option<Drawn>,
    last: Instant,
    /// the mouse button was down as it came up: not a press till it was let go
    mouse_held: bool,
    /// the direction held, since when, and when it last moved the list
    way: Option<(i32, Instant, Instant)>,
}

/// what it's drawn from
struct Drawn {
    hub: Pictures,
    ranks: Ranks,
    tiles: TextureHandle,
    /// each new weapon set's
    sets: Vec<Option<TextureHandle>>,
}

/// the texts that are always the same
struct Labels {
    title: String,
    rows: [String; 4],
    units: [String; 4],
    rank: String,
    medal: String,
}

pub(super) struct Results {
    labels: Labels,
    last: u32,
    shown: Option<Shown>,
    /// asked for, till the game took the last
    asks: u32,
    medal: Fade,
    medal_shows: Option<(usize, String, Instant)>,
    /// a mission's in play
    play: InPlay,
    credits: Fade,
}

impl Results {
    pub(super) fn new(messages: &HashMap<String, String>) -> Results {
        let text = |label: &str| one_line(messages, label);
        let labels = Labels {
            title: text("result_top"),
            rows: ["kill_1", "combo_1", "score", "skill_1"].map(text),
            units: [String::new(), text("combo_2"), String::new(), text("skill_2")],
            rank: text("rank"),
            medal: text("trophy"),
        };
        Results { labels, last: 0, shown: None, asks: 0, medal: Fade::default(), medal_shows: None, play: InPlay::default(), credits: Fade::default() }
    }

    /// whether the results are up
    pub(super) fn update(&mut self, now: Instant, messages: &HashMap<String, String>, art: &mut Art, mouse: Mouse) -> bool {
        self.others(now, messages, mouse);
        let state = zakuro::frontend_value(SLOT_RESULTS);
        if state != self.last {
            self.last = state;
            self.shown = (state != 0).then(|| {
                // what was pressed before is not for it
                zakuro::take_menu_presses();
                Shown::new(Data::read(state), messages, now, mouse.down)
            });
        }
        if let Some(shown) = &mut self.shown {
            self.asks |= shown.update(now, art, mouse);
        }
        // the game takes them all at once; till then they wait here
        if self.asks != 0 && zakuro::frontend_value(SLOT_ASK) == 0 {
            zakuro::set_frontend_value(SLOT_ASK, std::mem::take(&mut self.asks));
        }
        self.shown.is_some()
    }

    /// the medal told now, and the credits
    fn others(&mut self, now: Instant, messages: &HashMap<String, String>, mouse: Mouse) {
        let other = zakuro::frontend_value(SLOT_OTHER);
        let number = (other & 0xFF) as usize;
        let name = |number: usize| one_line(messages, &format!("trophy_name_{number:02}"));
        let in_play = other >> 9 & 1 != 0;
        self.play.update(now, if in_play { number } else { 0 }, name);
        self.play.black = if in_play { (other >> 16 & 0xFF) as f32 / 255.0 } else { 0.0 };
        // one still told as the mission ends isn't told again at the results
        if in_play || number != self.play.over {
            self.play.over = if in_play { number } else { 0 };
        }
        let number = if in_play || number == self.play.over { 0 } else { number };
        if number != 0 && (self.medal.opacity(now) == 0.0 || self.medal_shows.as_ref().is_none_or(|(shown, ..)| *shown != number)) {
            self.medal_shows = Some((number, name(number), now));
            self.medal = Fade::default();
        }
        self.medal.set(now, number != 0);
        let credits = other >> 8 & 1 != 0;
        self.credits.set(now, credits);
        if credits && mouse.click {
            self.asks |= ASK_CREDITS_SKIP;
        }
    }

    pub(super) fn paint(&mut self, canvas: &Canvas, textures: &Textures, art: &mut Art, now: Instant, scheme: Scheme) {
        let Some(shown) = &mut self.shown else { return };
        let (layout, own) = Layout::new(canvas);
        let screen = own.painter.ctx().content_rect();
        let t = shown.time(now);
        let fade = part(t, 0.0, FADE) * shown.steps.left.map_or(1.0, |left| 1.0 - part(t, left, FADE));
        if fade > 0.0 && shown.pictures.is_some() {
            let (wireframe, _) = art.loading(own.painter.ctx());
            behind(&own, wireframe.as_ref());
            shown.paint(&own, layout, textures, &self.labels, t);
        }
        // from black and to it: it stays till the game has gone on
        own.painter.rect_filled(screen, 0.0, rgba(BLACK, 1.0 - smooth(fade)));
        if t >= GUARD && shown.steps.left.is_none() {
            let (label, opacity) = shown.steps.done(t).map_or(("Skip", 1.0), |since| ("OK", smooth(part(since, 0.0, GUARD))));
            let mut bar = press_bar(scheme, label);
            if label == "OK" && shown.list.last() > 0 {
                bar.push((move_prompt(scheme), "Move"));
            }
            low(&own.faded(opacity), &layout).actions(textures, &bar);
        }
    }

    /// a medal won in a mission: the same plate at the left, under the score (mock 26)
    pub(super) fn paint_medal_in_play(&self, canvas: &Canvas, textures: &Textures, art: &mut Art, now: Instant) {
        let Some((plate, (medal, opacity))) = self.play.opacities(now) else { return };
        let (layout, own) = Layout::new(canvas);
        let own = on_picture(&layout, &own).faded(smooth(plate) * (1.0 - self.play.black));
        let sheet = art.medals(own.painter.ctx());
        let place = Notice { x: PLAY_AT[0] + LEAN * NOTICE_H, y: PLAY_AT[1], most: PLAY_WIDE - LEAN * NOTICE_H };
        let shine = now.saturating_duration_since(medal.since).as_secs_f32();
        place.plate(&own, textures, &medal.name);
        place.contents(&own.faded(smooth(opacity)), textures, &sheet, medal::picture(medal.number - 1), [&self.labels.medal, &medal.name], shine);
    }

    /// what goes over every screen
    pub(super) fn paint_over(&self, canvas: &Canvas, textures: &Textures, art: &mut Art, now: Instant, scheme: Scheme) {
        let (layout, own) = Layout::new(canvas);
        let opacity = self.credits.opacity(now);
        if opacity > 0.0 {
            low(&own.faded(smooth(opacity)), &layout).actions(textures, &press_bar(scheme, "Skip"));
        }
        let opacity = self.medal.opacity(now);
        if let (true, Some((number, name, since))) = (opacity > 0.0, &self.medal_shows) {
            let sheet = art.medals(own.painter.ctx());
            let shine = now.saturating_duration_since(*since).as_secs_f32();
            let x = layout.line(24.0) + 48.0;
            let (place, own) = (Notice { x, y: 24.0, most: layout.w - 40.0 - x }, own.faded(smooth(opacity)));
            place.plate(&own, textures, name);
            place.contents(&own, textures, &sheet, medal::picture(*number - 1), [&self.labels.medal, name], shine);
        }
    }
}

fn press_bar(scheme: Scheme, label: &'static str) -> Vec<(Prompt, &'static str)> {
    saves::ok(scheme).into_iter().map(|(prompt, _)| (prompt, label)).collect()
}

fn move_prompt(scheme: Scheme) -> Prompt {
    if scheme == Scheme::Controller {
        return Prompt::DPadUpDown;
    }
    // up and down of up, left, down, right
    let names = match circle_keys() {
        Prompt::Key(four) => four.chars().map(String::from).collect(),
        Prompt::Keys(names) => names,
        _ => Vec::new(),
    };
    match &names[..] {
        [up, _, down, _] => keys(&[up, down, MOUSE_WHEEL]),
        _ => keys(&[MOUSE_WHEEL]),
    }
}

impl Shown {
    fn new(data: Data, messages: &HashMap<String, String>, now: Instant, mouse_held: bool) -> Shown {
        Shown {
            texts: Texts::new(messages, &data.view),
            hot: loading::hot(messages, &data.view),
            skills: data.skills.map(|skill| skill.map_or_else(String::new, |skill| skill_name(messages, skill.id))),
            gains: data.gains.iter().map(|gain| gain.name(messages)).collect(),
            since: None,
            steps: Steps::new(data.high, data.gains.len()),
            list: List { count: data.gains.len(), ..List::default() },
            pictures: None,
            last: now,
            mouse_held,
            way: None,
            data,
        }
    }

    fn time(&self, now: Instant) -> f32 {
        self.since.map_or(0.0, |since| now.saturating_duration_since(since).as_secs_f32())
    }

    /// what to ask the game for
    fn update(&mut self, now: Instant, art: &mut Art, mouse: Mouse) -> u32 {
        let passed = now.saturating_duration_since(std::mem::replace(&mut self.last, now)).as_secs_f32();
        let presses = zakuro::take_menu_presses();
        let click = mouse.click && !self.mouse_held;
        self.mouse_held &= mouse.down;
        if self.since.is_none() {
            // black till its pictures are made (the hub or the mission's loading had them made)
            let view = &self.data.view;
            let mut ready = art.prepare(view.stage(), view.weapons as usize, view.person()) && art.results_ready();
            for gain in &self.data.gains {
                if let Gain::Set(set) = gain {
                    ready &= art.weapons_ready(*set as usize);
                }
            }
            if !ready {
                return 0;
            }
            self.since = Some(now);
        }
        let t = self.time(now);
        let mut asks = self.steps.tick(t);
        if presses.a || click {
            asks |= self.steps.press(t);
        }
        let shown = self.steps.shown(t);
        if self.steps.done(t).is_none() || self.steps.skipped == Some(t) {
            self.list.top = self.list.begun(shown).saturating_sub(SHOWN);
        } else if self.steps.left.is_none() {
            self.move_list(now, presses.down as i32 - presses.up as i32, mouse.wheel);
        }
        if self.steps.skipped == Some(t) {
            self.list.at = self.list.top as f32;
        }
        self.list.follow(passed);
        asks
    }

    fn move_list(&mut self, now: Instant, pressed: i32, wheel: i32) {
        let held = zakuro::menu_held();
        let held = held.down as i32 - held.up as i32;
        let mut by = pressed - wheel;
        self.way = match self.way {
            _ if pressed != 0 => Some((pressed, now, now)),
            Some((way, since, last)) if way == held => {
                let due = now - since >= Duration::from_secs_f32(REPEAT[0]) && now - last >= Duration::from_secs_f32(REPEAT[1]);
                by += if due { way } else { 0 };
                Some((way, since, if due { now } else { last }))
            }
            _ => None,
        };
        self.list.step(by);
    }

    /// makes what it's drawn from into textures; called while it's black
    fn upload(&mut self, ctx: &egui::Context, art: &mut Art) {
        if self.pictures.is_some() || self.since.is_none() {
            return;
        }
        let view = &self.data.view;
        let sets = self.data.gains.iter().map(|gain| match gain {
            Gain::Set(set) => Some(art.weapons(ctx, *set as usize)),
            _ => None,
        });
        let sets = sets.collect();
        let hub = art.pictures(ctx, view.stage(), view.weapons as usize, view.person());
        self.pictures = Some(Drawn { hub, ranks: art.ranks(ctx), tiles: art.lists(ctx).tiles, sets });
    }

    fn paint(&self, canvas: &Canvas, layout: Layout, textures: &Textures, labels: &Labels, t: f32) {
        let Some(pictures) = &self.pictures else { return };
        let t = self.steps.shown(t);
        let view = &self.data.view;
        let scene = Scene { layout, textures, pictures: &pictures.hub, view, texts: &self.texts, focus: Button::Start, heat: [0.0; 5] };
        scene.side(canvas, 0.0);
        scene.person(canvas, &pictures.hub.person, view.person(), Color32::WHITE);
        scene.foot(canvas);
        self.mission(canvas, &layout, textures, pictures, labels);
        let skills = self.data.skills.iter().any(Option::is_some);
        let places = Places::new(&layout, skills);
        self.numbers(canvas, &places, textures, pictures, labels, t);
        self.rank(canvas, &places, textures, pictures, labels, t);
        // it comes w/ the Skill Points
        let come = out((t - ROWS[3][0] + 0.15) / 0.3);
        if let (Some(earned), true) = (self.data.earned, come > 0.0) {
            places.coins().paint(&canvas.moved((come - 1.0) * 60.0).faded(come), textures, earned);
        }
        if skills {
            self.progress(canvas, &places, textures, pictures, t);
        }
        self.gained(canvas, &layout, textures, pictures, t);
    }

    fn mission(&self, canvas: &Canvas, layout: &Layout, textures: &Textures, pictures: &Drawn, labels: &Labels) {
        let (y, h) = (48.0, 170.0);
        let right = |y: f32| layout.line(y) + GAP;
        let points = cut_by([[LEFT, y], [right(y), y], [right(y + h), y + h], [LEFT, y + h]], CUT);
        panel(canvas, &points, [y, h]);
        let end = LEFT + 364.0;
        let picture = [[LEFT + CUT, y], [end, y], [end - LEAN * h, y + h], [LEFT, y + h], [LEFT, y + CUT]];
        let k = (364.0f32 / 150.0).max(h / 70.0);
        let place = [LEFT + (364.0 - 150.0 * k) / 2.0, y + (h - 70.0 * k) * 0.45, 150.0 * k, 70.0 * k];
        canvas.shade(&picture, &[(y, Color32::WHITE), (y + h, Color32::WHITE)], Some((&pictures.hub.stage, place)));
        canvas.shape(&[[end + 4.0, y], [end + 10.0, y], [end + 10.0 - LEAN * h, y + h], [end + 4.0 - LEAN * h, y + h]], rgba(ACCENT, 0.6));
        canvas.outline(&points, 3.0, rgba(ACCENT, 0.5));
        let x = LEFT + 392.0;
        canvas.say(&textures.opt, &labels.title, x, y + 10.0, 4.0, rgba(ACCENT_HI, 1.0));
        let w = canvas.say(&textures.opt, &format!("MISSION {} ", self.texts.level), x - 8.0, y + 84.0, 2.0, rgba(WHITE, 1.0));
        canvas.say(&textures.opt, &self.texts.mission, x - 8.0 + w, y + 79.0, 2.5, rgba(if self.hot { ACCENT } else { ACCENT_HI }, 1.0));
        let scale = fit(&textures.eng, &self.texts.stage, 2.5, right(y + 160.0) - 14.0 - (x - 14.0));
        canvas.say(&textures.eng, &self.texts.stage, x - 14.0, y + 118.0, scale, rgba(SOFT, 1.0));
    }

    /// the game's bars, in from the left, each over its empty bed
    fn numbers(&self, canvas: &Canvas, places: &Places, textures: &Textures, pictures: &Drawn, labels: &Labels, t: f32) {
        let beside = places.beside;
        for (i, [y, h]) in places.rows.into_iter().enumerate() {
            let ([start, counts], score) = (ROWS[i], i == SCORE);
            let edge = |y: f32| places.edge(y);
            let bar = [[-40.0, y], [edge(y), y], [edge(y + h), y + h], [-40.0, y + h]];
            canvas.shape(&bar, rgba([10, 4, 2], 0.45));
            let come = out((t - start + 0.15) / 0.3);
            if come <= 0.0 {
                continue;
            }
            let own = canvas.moved((come - 1.0) * 760.0).faded(come);
            let [top, bottom] = if score { [rgba([98, 42, 10], 0.95), rgba([38, 15, 5], 0.95)] } else { [rgba([52, 24, 11], 0.93), rgba([20, 9, 4], 0.94)] };
            own.shade(&bar, &[(y, top), (y + h, bottom)], None);
            let wide = if score { 14.0 } else { 10.0 };
            own.shape(&[[edge(y), y], [edge(y) + wide, y], [edge(y + h) + wide, y + h], [edge(y + h), y + h]], rgba(ACCENT, 1.0));
            own.fill(-40.0, y + h - 3.0, edge(y + h) + 40.0, 3.0, rgba(ACCENT, if score { 0.9 } else { 0.45 }));
            // beside the skills the label and the number share a line; else the number is under it, larger
            let label = match (score, beside) {
                (true, true) => 3.2,
                (true, false) => 4.0,
                (false, true) => 2.4,
                (false, false) => 2.8,
            };
            let number = match (score, beside) {
                (true, true) => 4.5,
                (true, false) => 5.6,
                (false, true) => 3.0,
                (false, false) => 4.0,
            };
            let middle = if beside { y + h / 2.0 } else { y + h - 8.0 * number - if score { 26.0 } else { 14.0 } };
            let top = if beside { y + h / 2.0 - 8.0 * label } else { y + if score { 16.0 } else { 8.0 } };
            own.say(&textures.eng, &labels.rows[i], places.x + 16.0, top, label, rgba(WHITE, 1.0));
            let right = edge(middle) - 24.0 - if score { 0.0 } else { 66.0 };
            let value = (self.data.numbers[i] as f64 * out((t - start) / counts) as f64).round() as u32;
            let down = if score && beside && self.data.high { 16.0 } else { 0.0 };
            say_to(&own, &textures.opt, &value.to_string(), right, middle - 8.0 * number + down, number, rgba(if score { ACCENT_HI } else { WHITE }, 1.0));
            own.say(&textures.eng, &labels.units[i], right + 12.0, middle + 8.0 * number - 37.0, 2.0, rgba(SOFT, 1.0));
            if score && self.data.high {
                let shown = smooth(part(t, HIGH, 0.2));
                let high = if beside { 30.5 } else { 42.0 };
                let w = high * 5.0;
                whole(&own.faded(shown), &pictures.ranks.high_score, [right - w + 4.0, y + if beside { 12.0 } else { 30.0 }, w, high], Color32::WHITE);
            }
        }
    }

    fn rank(&self, canvas: &Canvas, places: &Places, textures: &Textures, pictures: &Drawn, labels: &Labels, t: f32) {
        let letters = super::RANKS[self.data.rank];
        let [x, y, h] = places.rank(letters.len());
        let w = textures.eng.font.width(&labels.rank) * 3.0;
        canvas.say(&textures.eng, &labels.rank, x - 6.0 + LEAN * h * 0.5 + 14.0 - w / 2.0, y - h / 2.0 - 68.0, 3.0, rgba(ACCENT_HI, 1.0));
        let t = part(t, RANK, LANDING);
        if t == 0.0 {
            return;
        }
        let own = canvas.faded((t * 2.5).min(1.0));
        let (n, w) = (letters.len() as f32, h * 0.636);
        let step = w * 1.03;
        let (pw, ph) = ((step * (n - 1.0) + w + 24.0).max(300.0), h * 0.62);
        let slanted = |x: f32, w: f32| {
            let s = LEAN * ph;
            let (top, bottom) = (y - ph / 2.0, y + ph / 2.0);
            [[x + s, top], [x + w + s, top], [x + w - s, bottom], [x - s, bottom]]
        };
        own.shape(&slanted(x - pw / 2.0, pw), rgba([22, 8, 3], 0.82));
        for side in [-1.0, 1.0] {
            own.shape(&slanted(x + side * pw / 2.0 - 5.0, 10.0), rgba(ACCENT, 0.9));
        }
        whole(&own, &pictures.ranks.lines, [x - pw / 2.0 - 6.0, y - pw * 0.105, pw + 12.0, pw * 0.23], rgba(ACCENT, 0.8));
        // down onto its place
        let zoom = 1.0 + (1.0 - out(t)) * 0.9;
        let shine = (t - 0.55) / 0.45;
        for (i, letter) in letters.chars().enumerate() {
            let texture = pictures.ranks.letter(letter);
            let (w, h) = (w * zoom, h * zoom);
            let pad = h * 0.06;
            let place = [x + (i as f32 - (n - 1.0) / 2.0) * step * zoom - w / 2.0 - pad, y - h / 2.0 - pad, w + 2.0 * pad, h + 2.0 * pad];
            whole(&own, texture, place, Color32::WHITE);
            if shine > 0.0 && shine < 0.98 {
                sweep(&own, texture, place, shine);
            }
        }
    }

    /// the skills in use: their level, and the points before and after
    fn progress(&self, canvas: &Canvas, places: &Places, textures: &Textures, pictures: &Drawn, t: f32) {
        let layout = &places.layout;
        let [y, h] = places.skills();
        let right = |y: f32| layout.line(y) + GAP;
        let points = cut_by([[LEFT, y], [right(y), y], [right(y + h), y + h], [LEFT, y + h]], CUT);
        panel(canvas, &points, [y, h]);
        canvas.outline(&points, 3.0, rgba(ACCENT, 0.42));
        let step = (h - 20.0) / 3.0;
        let (side, x) = ((step - 10.0).min(84.0), LEFT + 24.0);
        let share = out((t - ROWS[3][0]) / ROWS[3][1]);
        for i in 0..3 {
            let top = y + 10.0 + i as f32 * step;
            let end = right(top + step) - 30.0;
            if i > 0 {
                canvas.fill(x, top - 1.0, end - x, 2.0, rgba(ACCENT, 0.22));
            }
            let at = [x, top + (step - side) / 2.0];
            let Some(skill) = self.data.skills[i] else {
                canvas.faded(0.6).skill(&pictures.hub.skills, None, at, side);
                continue;
            };
            let (level, now, need) = skill.at(share);
            canvas.skill(&pictures.hub.skills, Some(Skill { id: skill.id, level: level + 1, owned: true }), at, side);
            let up = level > skill.level;
            let tail = if need == 0 { format!("LV.{}", level + 1) } else { format!("LV.{}  {now} / {need}", level + 1) };
            let from = x + side + 22.0;
            let tail_w = textures.eng.font.width(&tail) * 2.0;
            say_to(canvas, &textures.eng, &tail, end, top + step / 2.0 - 27.0, 2.0, rgba(if up { ACCENT_HI } else { SOFT }, 1.0));
            let scale = fit(&textures.eng, &self.skills[i], if layout.y > 0.0 { 2.15 } else { 2.4 }, end - tail_w - 12.0 - from);
            canvas.say(&textures.eng, &self.skills[i], from, top + step / 2.0 - 32.0, scale, rgba(WHITE, 1.0));
            let (bar, wide) = (top + step / 2.0 + 16.0, end - from);
            canvas.fill(from - 2.0, bar - 2.0, wide + 4.0, 17.0, rgba(ACCENT, 0.4));
            canvas.fill(from, bar, wide, 13.0, rgba([7, 3, 1], 1.0));
            if need == 0 {
                canvas.fill(from, bar, wide, 13.0, rgba(ACCENT, 1.0));
                continue;
            }
            let filled = |points: u32| (points as f32 / need as f32).clamp(0.0, 1.0) * wide;
            let (before, now) = (if up { 0.0 } else { filled(skill.points) }, filled(now));
            canvas.fill(from, bar, before, 13.0, rgba(ACCENT, 1.0));
            if now > before {
                // seen, however little it is
                let added = (now - before).max(4.0).min(wide - before);
                canvas.fill(from + before, bar, added, 13.0, rgba(ADDED, 1.0));
            }
        }
    }

    /// the name, and under it what was gained, over the character's foot
    fn gained(&self, canvas: &Canvas, layout: &Layout, textures: &Textures, pictures: &Drawn, t: f32) {
        let count = self.data.gains.len();
        let rows = count.min(SHOWN) as f32;
        let h = if count > 0 { rows * GAIN_H + 28.0 } else { 0.0 };
        let y = layout.h - 24.0 - h;
        let name_y = if count > 0 { y - 78.0 } else { layout.h - 104.0 };
        let x = layout.line(name_y) + 50.0;
        canvas.say(&textures.eng, &self.texts.character, x, name_y, fit(&textures.eng, &self.texts.character, 4.0, layout.w - 30.0 - x), rgba(WHITE, 1.0));
        let shown = smooth(part(t, GAINS - 0.1, 0.2));
        if count == 0 || shown == 0.0 {
            return;
        }
        let canvas = canvas.faded(shown);
        let left = |y: f32| layout.line(y) + 44.0;
        let end = layout.w - 30.0;
        let points = cut_by([[left(y), y], [end, y], [end, y + h], [left(y + h), y + h]], 24.0);
        canvas.shade(&points, &[(y, rgba([34, 17, 9], 0.93)), (y + h, rgba([12, 6, 3], 0.95))], None);
        canvas.outline(&points, 3.0, rgba(ACCENT, 0.55));
        let scrolls = count > SHOWN;
        let word_x = layout.w - if scrolls { 92.0 } else { 60.0 };
        let mut inner = canvas.clone();
        inner.painter = canvas.painter.with_clip_rect(canvas.rect(0.0, y + 12.0, layout.w, rows * GAIN_H + 4.0).intersect(canvas.painter.clip_rect()));
        for (i, gain) in self.data.gains.iter().enumerate() {
            let row = i as f32 - self.list.at;
            let come = out((t - GAINS - i as f32 * GAIN) / 0.3);
            if come <= 0.0 || row <= -1.0 || row >= SHOWN as f32 {
                continue;
            }
            let top = y + 14.0 + row * GAIN_H;
            let own = inner.faded(come);
            if i > 0 {
                own.fill(left(top) + 22.0, top - 1.0, layout.w - 60.0 - left(top) - 22.0, 2.0, rgba(ACCENT, 0.22));
            }
            let x = left(top) + 22.0 - (1.0 - come) * 60.0;
            own.part(&pictures.ranks.signs, [gain.sign() as f32 * 72.0, 0.0, 72.0, 72.0], x, top + 5.0, 56.0, 56.0, Color32::WHITE);
            let x = x + 70.0;
            match *gain {
                Gain::Up(id) | Gain::Skill(id) => {
                    let level = self.data.skills.iter().flatten().find(|skill| skill.id == id).map_or(1, |skill| skill.at(1.0).0 + 1);
                    own.skill(&pictures.hub.skills, Some(Skill { id, level, owned: true }), [x + 4.0, top + 5.0], 56.0);
                }
                Gain::Person(who) => own.part(&pictures.tiles, art::tile(who as usize), x, top + 6.0, 65.0, 54.0, Color32::WHITE),
                Gain::Set(_) => own.weapon(&pictures.hub.plate, pictures.sets[i].as_ref(), 0, [x + 2.0, top + 3.0], 60.0),
            }
            let word = if matches!(gain, Gain::Up(_)) { "LEVEL UP" } else { "NEW" };
            let w = say_to(&own, &textures.opt, word, word_x, top + 21.0, 1.7, rgba(ACCENT_HI, 1.0));
            let scale = fit(&textures.eng, &self.gains[i], 2.5, word_x - w - 12.0 - (x + 84.0));
            own.say(&textures.eng, &self.gains[i], x + 84.0, top + 13.0, scale, rgba(WHITE, 1.0));
        }
        if scrolls && t >= self.steps.end {
            let x = layout.w - 60.0;
            let colour = |on: bool| if on { rgba(ACCENT_HI, 1.0) } else { rgba([125, 98, 74], 0.3) };
            let (up, down) = (y + 26.0, y + h - 46.0);
            canvas.shape(&[[x, up], [x + 14.0, up + 20.0], [x - 14.0, up + 20.0]], colour(self.list.top > 0));
            canvas.shape(&[[x - 14.0, down], [x + 14.0, down], [x, down + 20.0]], colour(self.list.top < self.list.last()));
        }
    }
}

impl Results {
    /// the pictures become textures while it's still black
    pub(super) fn upload(&mut self, ctx: &egui::Context, art: &mut Art) {
        if let Some(shown) = &mut self.shown {
            shown.upload(ctx, art);
        }
    }
}

/// the panels' left edge, their cut corners, the split line's lean
const LEFT: f32 = 54.0;
const CUT: f32 = 26.0;
const LEAN: f32 = 0.1564;

/// where the numbers and the rank go in a window's shape
struct Places {
    layout: Layout,
    /// w/ the skills under them
    beside: bool,
    x: f32,
    rows: [[f32; 2]; 4],
}

impl Places {
    fn new(layout: &Layout, beside: bool) -> Places {
        let (heights, gap) = if beside {
            ([88.0, 88.0, 140.0, 88.0].map(|h| h + layout.y * 0.06), 12.0 + layout.y * 0.07)
        } else {
            ([140.0, 140.0, 238.0, 140.0].map(|h| h + layout.y * 0.16), 26.0 + layout.y * 0.08)
        };
        let mut y = 240.0;
        let rows = heights.map(|h| {
            let row = [y, h];
            y += h + gap;
            row
        });
        Places { layout: *layout, beside, x: LEFT + layout.x * 0.25, rows }
    }

    /// the numbers' slanted right edge
    fn edge(&self, y: f32) -> f32 {
        self.layout.line(y) - 398.0
    }

    fn bottom(&self) -> f32 {
        self.rows[3][0] + self.rows[3][1]
    }

    /// the rank's middle and height
    fn rank(&self, letters: usize) -> [f32; 3] {
        let y = (240.0 + self.bottom()) / 2.0 + if self.beside { 8.0 } else { 0.0 };
        let (from, to) = (self.edge(y) + 20.0, self.layout.line(y) - 14.0);
        let h = match (letters > 1, self.beside) {
            (true, true) => 246.0,
            (true, false) => 250.0,
            (false, true) => 300.0,
            (false, false) => 360.0,
        };
        [(from + to) / 2.0 + 6.0, y, h + self.layout.y * 0.1]
    }

    /// what the mission brought in Play Coins, beside the Skill Points: under the rank's foot, over the skills
    fn coins(&self) -> Strip {
        let [y, h] = self.rows[3];
        let (y, h, scale) = if self.beside { (y + 35.0, 68.0, 1.75) } else { (y + h / 2.0 - 48.0, 96.0, 2.3) };
        let (left, right) = (|y: f32| self.edge(y) + 24.0, |y: f32| self.layout.line(y) - 20.0);
        Strip { corners: [[left(y), y], [right(y), y], [right(y + h), y + h], [left(y + h), y + h]], scale }
    }

    /// the skills' panel: its top and height
    fn skills(&self) -> [f32; 2] {
        let y = self.bottom() + 24.0;
        [y, self.layout.h - 90.0 - y]
    }
}

/// over the game's own moving picture of the stage: the wireframe, and dark
fn behind(canvas: &Canvas, wireframe: Option<&TextureHandle>) {
    let screen = canvas.painter.ctx().content_rect();
    let (min, max) = (canvas.unit(screen.min), canvas.unit(screen.max));
    let (x, y, w, h) = (min.x, min.y, max.x - min.x, max.y - min.y);
    if let Some(wireframe) = wireframe {
        // additive
        whole(canvas, wireframe, [x, y, w, h], Color32::from_rgba_premultiplied(76, 76, 76, 0));
    }
    let dark = |a: f32| rgba([8, 3, 1], a);
    canvas.shade(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], &[(y, dark(0.35)), (y + h * 0.45, dark(0.2)), (y + h, dark(0.6))], None);
}

fn panel(canvas: &Canvas, points: &[Point], [y, h]: [f32; 2]) {
    canvas.shade(points, &[(y, rgba([34, 17, 9], 0.9)), (y + h, rgba([12, 6, 3], 0.92))], None);
}

fn whole(canvas: &Canvas, texture: &TextureHandle, [x, y, w, h]: [f32; 4], tint: Color32) {
    let [tw, th] = size(texture).map(|v| v as f32);
    canvas.part(texture, [0.0, 0.0, tw, th], x, y, w, h, tint);
}

/// the scale a text fits in, no more than `scale`
fn fit(font: &FontTex, text: &str, scale: f32, wide: f32) -> f32 {
    scale.min(wide / font.font.width(text).max(1.0))
}

/// a text that ends at x; its width
fn say_to(canvas: &Canvas, font: &FontTex, text: &str, x: f32, y: f32, scale: f32, colour: Color32) -> f32 {
    canvas.say(font, text, x - font.font.width(text) * scale, y, scale, colour)
}

/// how bright a letter's shine is at a place in it (0-1 each way), h as high as it is wide: a band
/// going across, 105 degrees (CSS')
fn shine_at(u: f32, v: f32, h: f32, shine: f32) -> f32 {
    let (sin, cos) = 105.0f32.to_radians().sin_cos();
    let along = ((u - 0.5) * sin - (v - 0.5) * h * cos) / (sin.abs() + h * cos.abs()) + 0.5;
    let peak = shine * 1.3 - 0.15;
    if along < peak { 1.0 - (peak - along) / 0.25 } else { 1.0 - (along - peak) / 0.23 }.clamp(0.0, 1.0)
}

/// light over a letter, a band of it
fn sweep(canvas: &Canvas, texture: &TextureHandle, [x, y, w, h]: [f32; 4], shine: f32) {
    const N: usize = 24;
    let mut mesh = Mesh::with_texture(canvas.suited(texture, size(texture)[0] as f32, w));
    for i in 0..(N + 1) * (N + 1) {
        let [u, v] = [i % (N + 1), i / (N + 1)].map(|c| c as f32 / N as f32);
        let light = (shine_at(u, v, h / w, shine) * 255.0).round() as u8;
        let color = Color32::from_rgba_premultiplied(light, light, light, 0);
        mesh.vertices.push(egui::epaint::Vertex { pos: canvas.pos(x + u * w, y + v * h), uv: Pos2::new(u, v), color });
    }
    for i in (0..(N + 1) * N).filter(|i| i % (N + 1) < N) {
        let [a, b, c, d] = [i, i + 1, i + N + 1, i + N + 2].map(|i| i as u32);
        mesh.add_triangle(a, b, c);
        mesh.add_triangle(b, d, c);
    }
    // it adds the letter's own orange: more of it nears white
    for _ in 0..2 {
        canvas.painter.add(Shape::mesh(mesh.clone()));
    }
}

const NOTICE_H: f32 = 88.0;
/// what's in it but the name
const NOTICE_ROOM: f32 = 148.0;
/// in a mission: its left end and its top on the game's picture, and at most this wide from end to end
const PLAY_AT: [f32; 2] = [108.0, 210.0];
const PLAY_WIDE: f32 = 640.0;

/// a medal won: its plate's top left, and how wide the top may be
struct Notice {
    x: f32,
    y: f32,
    most: f32,
}

impl Notice {
    fn scale(&self, textures: &Textures, name: &str) -> f32 {
        fit(&textures.eng, name, 2.6, self.most - NOTICE_ROOM)
    }

    fn plate(&self, canvas: &Canvas, textures: &Textures, name: &str) {
        let (x, y, h) = (self.x, self.y, NOTICE_H);
        let w = NOTICE_ROOM + textures.eng.font.width(name) * self.scale(textures, name);
        let points = [[x, y], [x + w, y], [x + w - LEAN * h, y + h], [x - LEAN * h, y + h]];
        canvas.shade(&points, &[(y, rgba([46, 20, 8], 0.96)), (y + h, rgba([14, 6, 2], 0.96))], None);
        canvas.outline(&points, 3.0, rgba(ACCENT_HI, 0.9));
    }

    fn contents(&self, canvas: &Canvas, textures: &Textures, sheet: &TextureHandle, picture: [u8; 2], [title, name]: [&str; 2], shine: f32) {
        let (x, y) = (self.x, self.y);
        medal::star(canvas, sheet, picture, [x + 6.0, y - 6.0, 98.0, 98.0], shine);
        canvas.say(&textures.opt, title, x + 112.0, y + 8.0, 1.5, rgba(ACCENT_HI, 1.0));
        canvas.say(&textures.eng, name, x + 112.0, y + 35.0, self.scale(textures, name), rgba(WHITE, 1.0));
    }
}

/// a medal told in a mission
#[derive(Clone, Debug, PartialEq)]
struct Told {
    number: usize,
    name: String,
    since: Instant,
}

const PLAY_IN: f32 = 0.2;
const PLAY_OUT: f32 = 0.3;
/// from one medal's words to the next's: one goes, then the other comes
const PLAY_NEXT: f32 = 0.2;

/// the medals of a mission in play: one at a time, the plate staying from one to the next
#[derive(Debug, Default)]
struct InPlay {
    /// the one told now by the game, 0 none
    told: usize,
    shows: Option<Told>,
    /// the one before it, still on the plate as it came
    before: Option<Told>,
    /// the plate came at, and goes since
    came: Option<Instant>,
    goes: Option<Instant>,
    /// the last one told in the mission, while the game still tells it
    over: usize,
    /// how black the game's fade is over the HUD
    black: f32,
}

impl InPlay {
    fn update(&mut self, now: Instant, number: usize, name: impl Fn(usize) -> String) {
        if number == self.told {
            return;
        }
        self.told = number;
        let up = self.opacities(now).is_some();
        if number == 0 {
            self.goes = Some(now);
            return;
        }
        // one that went under the pause comes back as it was
        let again = up && self.shows.as_ref().is_some_and(|shows| shows.number == number);
        if !again {
            self.before = self.shows.take().filter(|_| up);
            self.shows = Some(Told { number, name: name(number), since: now });
        }
        let plate = self.plate(now);
        self.came = Some(now - std::time::Duration::from_secs_f32(PLAY_IN * plate));
        self.goes = None;
    }

    fn plate(&self, now: Instant) -> f32 {
        let since = |at: Instant| now.saturating_duration_since(at).as_secs_f32();
        let came = self.came.map_or(0.0, |came| (since(came) / PLAY_IN).min(1.0));
        came * self.goes.map_or(1.0, |goes| (1.0 - since(goes) / PLAY_OUT).max(0.0))
    }

    /// how much the plate shows, and what's on it; none: nothing
    fn opacities(&self, now: Instant) -> Option<(f32, (&Told, f32))> {
        let (plate, shows) = (self.plate(now), self.shows.as_ref()?);
        if plate <= 0.0 && (self.goes.is_some() || self.came.is_none()) {
            return None;
        }
        let t = now.saturating_duration_since(shows.since).as_secs_f32() / PLAY_NEXT * 2.0;
        Some((plate, match &self.before {
            Some(before) if t < 1.0 => (before, 1.0 - t),
            Some(_) if t < 2.0 => (shows, t - 1.0),
            _ => (shows, 1.0),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [(f32, f32); 3] = [(1920.0, 1080.0), (1920.0, 1200.0), (2560.0, 1080.0)];

    #[test]
    fn unpacks_a_skill() {
        // Medic, LV.1, 3890 of 4000, + 214: LV.2 w/ 104 of 10000
        let skill = Progress::unpack(1 << 7 | 3890 << 8, 104 | 10000 << 16, 4000).expect("one");
        assert_eq!((skill.id, skill.level, skill.up), (0, 0, true));
        assert_eq!(skill.at(0.0), (0, 3890, 4000));
        assert_eq!(skill.at(1.0), (1, 104, 10000));
        assert_eq!(skill.at(0.25), (0, 3944, 4000), "still the first level");
        assert_eq!(skill.at(0.75), (1, 51, 10000), "over it");
        assert_eq!(Progress::unpack(31, 0, 0), None);
        // at the last level nothing moves
        let last = Progress::unpack(7 | 2 << 5, 0, 0).expect("one");
        assert_eq!((last.at(0.5), last.at(1.0)), ((2, 0, 0), (2, 0, 0)));
    }

    #[test]
    fn unpacks_gains() {
        assert_eq!([4, 1 << 6 | 13, 2 << 6 | 15, 3 << 6 | 8].map(Gain::unpack), [Gain::Up(4), Gain::Skill(13), Gain::Person(15), Gain::Set(8)]);
    }

    #[test]
    fn one_press_shows_all_the_next_goes_on() {
        let mut steps = Steps::new(true, 2);
        assert_eq!(steps.press(0.4), 0, "coming in");
        assert_eq!(steps.press(1.0), ASK_SKIP_SOUND | ASK_HIGH_SOUND);
        assert_eq!(steps.shown(1.0), ALL);
        assert_eq!((steps.tick(1.1), steps.press(1.4)), (0, 0), "the badge's sound once, nothing for half a second");
        assert_eq!(steps.press(1.51), ASK_OK);
        assert_eq!(steps.press(3.0), 0, "once");
    }

    #[test]
    fn a_press_as_it_ends_stays() {
        let mut steps = Steps::new(false, 0);
        let end = steps.end;
        assert_eq!(steps.press(end + 0.01), 0, "just after");
        assert_eq!(steps.press(end + 0.49), 0);
        assert_eq!(steps.press(end + 0.5), ASK_OK);
        let mut steps = Steps::new(false, 0);
        assert_eq!(steps.press(end - 0.01), ASK_SKIP_SOUND, "just before");
        assert_eq!(steps.press(end + 0.3), 0);
    }

    #[test]
    fn the_badges_sound_comes_with_it() {
        let mut steps = Steps::new(true, 0);
        assert_eq!(steps.tick(HIGH - 0.01), 0);
        assert_eq!(steps.tick(HIGH), ASK_HIGH_SOUND);
        assert_eq!(steps.tick(HIGH + 0.1), 0);
        assert_eq!(steps.press(HIGH + 0.1), ASK_SKIP_SOUND, "not again");
        assert_eq!(Steps::new(false, 0).tick(ALL), 0);
    }

    #[test]
    fn it_ends_with_the_last_thing_shown() {
        assert_eq!(Steps::new(false, 0).end, 2.6);
        assert_eq!(Steps::new(true, 0).end, 2.8);
        assert!((Steps::new(true, 6).end - 4.9).abs() < 1e-5);
    }

    #[test]
    fn the_list_moves_up_and_can_be_moved() {
        let mut list = List { count: 11, ..List::default() };
        assert_eq!([0.0, GAINS, GAINS + 5.5 * GAIN, ALL].map(|t| list.begun(t)), [0, 1, 6, 11]);
        list.top = list.last();
        assert_eq!(list.top, 5);
        list.step(1);
        assert_eq!(list.top, 5);
        list.step(-9);
        assert_eq!(list.top, 0);
        list.at = 5.0;
        for _ in 0..60 {
            list.follow(1.0 / 60.0);
        }
        assert_eq!(list.at, 0.0);
        let mut few = List { count: 6, ..List::default() };
        few.step(1);
        assert_eq!(few.top, 0);
    }

    #[test]
    fn nothing_overlaps_in_any_shape() {
        for (w, h) in SHAPES {
            let layout = Layout::sized(w, h);
            for beside in [false, true] {
                let places = Places::new(&layout, beside);
                for pair in places.rows.windows(2) {
                    assert!(pair[0][0] + pair[0][1] < pair[1][0]);
                }
                assert!(places.bottom() < layout.h - 90.0, "{w}x{h}: over the bar");
                for letters in [1, 2] {
                    let [x, y, high] = places.rank(letters);
                    let wide = high * 0.636;
                    let half = (wide * 1.03 * (letters - 1) as f32 + wide) / 2.0;
                    assert!(x - half > places.edge(y) && x + half < layout.line(y), "{w}x{h}: the rank");
                    assert!(y - high / 2.0 - 68.0 > 218.0, "{w}x{h}: the rank's word over the mission");
                }
            }
            for beside in [false, true] {
                let places = Places::new(&layout, beside);
                let strip = places.coins().corners;
                let [_, middle, high] = places.rank(1);
                assert!(strip[0][1] > middle + high / 2.0, "{w}x{h}: the coins over the rank");
                assert!(strip[2][1] < if beside { places.skills()[0] - 6.0 } else { layout.h - 90.0 }, "{w}x{h}: the coins over the skills");
                assert!(strip[3][0] > places.edge(strip[3][1]) + 10.0 && strip[1][0] < layout.line(strip[1][1]), "{w}x{h}: the coins' sides");
            }
            let [y, high] = Places::new(&layout, true).skills();
            assert!((high - 20.0) / 3.0 > 70.0 && y + high < layout.h - 66.0, "{w}x{h}: {high}");
        }
    }

    #[test]
    fn a_missions_medals_come_one_after_the_other() {
        let (start, mut play) = (Instant::now(), InPlay::default());
        let at = |ms: u64| start + std::time::Duration::from_millis(ms);
        let shows = |play: &InPlay, ms: u64| play.opacities(at(ms)).map(|(plate, (medal, opacity))| ((plate * 10.0).round(), medal.number, (opacity * 10.0).round()));
        let name = |number: usize| number.to_string();
        assert_eq!(shows(&play, 0), None);
        play.update(at(0), 7, name);
        assert_eq!(shows(&play, 0), Some((0.0, 7, 10.0)));
        assert_eq!(shows(&play, 100), Some((5.0, 7, 10.0)));
        // the next: the plate stays
        play.update(at(2000), 9, name);
        assert_eq!(shows(&play, 2050), Some((10.0, 7, 5.0)));
        assert_eq!(shows(&play, 2150), Some((10.0, 9, 5.0)));
        assert_eq!(shows(&play, 2300), Some((10.0, 9, 10.0)));
        // a pause takes it and gives it back
        play.update(at(3000), 0, name);
        assert_eq!(shows(&play, 3150), Some((5.0, 9, 10.0)));
        play.update(at(3150), 9, name);
        assert_eq!(shows(&play, 3250), Some((10.0, 9, 10.0)));
        play.update(at(4000), 0, name);
        assert_eq!(shows(&play, 4400), None);
        play.update(at(5000), 9, name);
        assert_eq!(shows(&play, 5100), Some((5.0, 9, 10.0)));
    }

    #[test]
    fn the_shine_goes_across() {
        assert!(shine_at(0.0, 0.5, 1.5, 0.15) > 0.5);
        assert!(shine_at(1.0, 0.5, 1.5, 0.15) == 0.0);
        assert!(shine_at(1.0, 0.5, 1.5, 0.85) > 0.5);
    }
}
