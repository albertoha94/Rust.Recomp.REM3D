//! MISSION SELECT on screen (approved design: screenshots/mock/m7/8_hub_flows.html, flow 2): the
//! levels down the left, the level's missions as cards along the top, the mission's details under
//! them. The main menu's mission panel grows into the details as it opens and back as it closes.
//! The game's uGUI_MissionSelectSub still runs it (overrides/menus.c, its notes): it hands us
//! where it is and the records, and we ask it for what the mouse wants.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{Color32, Pos2, TextureHandle};
use zakuro::Scheme;

use super::super::screens::{Fade, Screens};
use super::super::{rgba, size, Align, Canvas, FontTex, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, GREY_BUTTON, PT, WHITE};
use super::draw::{cut_by, mix, star, Layout, Point};
use super::{stage_of, LIGHT, RANKS};

// what overrides/menus.c hands over (select_data), by zakuro slot
const SLOT_STATE: usize = 32;
const SLOT_LEVELS: usize = 33;
const SLOT_STARS: usize = 34;
const SLOT_OPEN: usize = 35;
const SLOT_RANKS: usize = 36;
const SLOT_BEST: usize = 40;
// and what we ask (select_input): index + 1 | AT_* << 8 | PRESS_* << 16
pub(super) const SLOT_ASK: usize = 42;
const AT_LEVEL: u32 = 1;
const AT_MISSION: u32 = 2;
/// a mission, from the levels too
const AT_ENTER: u32 = 3;

/// opening and closing
const GLIDE: Duration = Duration::from_millis(250);
/// wheel notches this close together add up, before the game has moved
const WHEEL: Duration = Duration::from_millis(400);

const DIM: [u8; 3] = [150, 118, 92];
const CLOSED: [u8; 3] = [92, 76, 64];
const IN_USE: [u8; 3] = [230, 190, 60];

/// what the game's screen shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct View {
    /// 0-5 (5: EX) and the mission in it, from 0: the ones shown, focused or not
    pub level: u8,
    pub number: u8,
    /// the mission in use
    pub used: (u8, u8),
    /// the focus is on the missions, not the levels
    pub cards: bool,
    /// the DUO record shows; it has one: X switches, on the levels too. The other missions can't
    /// be played in DUO
    pub duo: bool,
    pub has_duo: bool,
    /// the levels open and all cleared, a bit each, and how many there are: 6 once EX is open
    pub open: u8,
    pub level_stars: u8,
    pub levels: u8,
    /// the missions shown in the level, and cleared, a bit each
    pub missions: u8,
    pub stars: u16,
    /// the characters unlocked, a bit each, the second outfits from 8 on
    pub outfits: u16,
    /// [SOLO, DUO][character][outfit]: 0 SS - 5 D
    pub ranks: [[[Option<u8>; 2]; 8]; 2],
    /// the best scores, SOLO and DUO
    pub best: [u32; 2],
}

impl View {
    fn read() -> Option<View> {
        let value = zakuro::frontend_value;
        View::unpack(value(SLOT_STATE), value(SLOT_LEVELS), value(SLOT_STARS), value(SLOT_OPEN), [0, 1, 2, 3].map(|i| value(SLOT_RANKS + i)), [value(SLOT_BEST), value(SLOT_BEST + 1)])
    }

    /// None before the game has set it
    fn unpack(state: u32, levels: u32, stars: u32, outfits: u32, ranks: [u32; 4], best: [u32; 2]) -> Option<View> {
        let [open, level_stars, count, missions] = levels.to_le_bytes();
        let nibble = |at: u32| (state >> at & 15) as u8;
        (count > 0 && missions > 0).then(|| View {
            level: nibble(0).min(5),
            number: nibble(4).min(missions - 1),
            used: (nibble(8), nibble(12)),
            cards: state >> 16 & 1 != 0,
            duo: state >> 17 & 3 == 3,
            has_duo: state >> 18 & 1 != 0,
            open,
            level_stars,
            levels: count.min(6),
            missions: missions.min(9),
            stars: stars as u16,
            outfits: outfits as u16,
            ranks: [0, 1].map(|mode| {
                [0, 1, 2, 3, 4, 5, 6, 7].map(|who| {
                    let both = ranks[mode * 2 + who / 4].to_le_bytes()[who % 4];
                    [both & 15, both >> 4].map(|rank| (rank < 6).then_some(rank))
                })
            }),
            best,
        })
    }

    fn stage(&self) -> usize {
        stage_of(self.level, self.number)
    }

    fn level_open(&self, level: usize) -> bool {
        self.open >> level & 1 != 0
    }

    /// what the details show, to tell when they change
    fn details_key(&self) -> u32 {
        self.level as u32 | (self.number as u32) << 4 | (self.duo as u32) << 8
    }

    /// a character's ranks as its row says them, SOLO or DUO: the first outfit's, w/ the second's
    /// after it once that's unlocked, as the game's "B / -"; None while neither is unlocked
    fn record(&self, mode: usize, who: usize) -> Option<String> {
        let [first, second] = [0, 8].map(|outfit| self.outfits >> (who + outfit) & 1 != 0);
        let say = |outfit: usize, open: bool| self.ranks[mode][who][outfit].filter(|_| open).map_or("-", |rank| RANKS[rank as usize]);
        match (first, second) {
            (false, false) => None,
            (true, false) => Some(say(0, true).to_owned()),
            (_, true) => Some(format!("{}/{}", say(0, first), say(1, true))),
        }
    }
}

/// the game's texts
pub(super) struct Texts {
    title: String,
    levels: [String; 6],
    /// each mission's number ("2-2"), and the words before it ("MISSION", "LEVEL"); orange ones
    missions: Vec<Vec<(String, Vec<String>, bool)>>,
    stages: Vec<String>,
    people: [String; 8],
    play_mode: String,
    modes: [String; 2],
    high_score: String,
}

impl Texts {
    pub(super) fn new(messages: &HashMap<String, String>) -> Texts {
        let text = |label: &str| messages.get(label).map_or_else(|| label.to_owned(), |text| text.replace("\r\n", " ").replace('\n', " "));
        Texts {
            title: text("mission_select_top"),
            levels: [1, 2, 3, 4, 5, 6].map(|i| text(&format!("level_select_{i:02}"))),
            missions: (0..6)
                .map(|level| {
                    let count = super::STAGES[level].len();
                    (0..count)
                        .map(|number| {
                            let (name, orange) = coloured(&text(&format!("mission_name_{}{}", level + 1, number + 1)));
                            let mut words: Vec<String> = name.split(' ').map(str::to_owned).collect();
                            (words.pop().unwrap_or_default(), words, orange)
                        })
                        .collect()
                })
                .collect(),
            stages: (0..super::art::STAGES).map(|stage| text(&format!("stage_name_{stage:02}"))).collect(),
            people: [0, 1, 2, 3, 4, 5, 6, 7].map(|who| text(&format!("chr_name_0{who}"))),
            play_mode: text("play_mode"),
            modes: [text("play_mode_solo"), text("play_mode_duo")],
            high_score: text("hight_score"),
        }
    }

    fn mission(&self, level: u8, number: u8) -> &(String, Vec<String>, bool) {
        &self.missions[level as usize][number as usize]
    }
}

/// a message without its colour tags, and whether it had one
pub(super) fn coloured(text: &str) -> (String, bool) {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('<') {
        out.push_str(before);
        rest = after.split_once('>').map_or("", |(_, rest)| rest);
    }
    out.push_str(rest);
    (out, text.contains("<COL"))
}

/// where everything goes in a window's shape
#[derive(Clone, Copy)]
struct Places {
    layout: Layout,
}

impl Places {
    fn level(&self, i: usize) -> [f32; 4] {
        [60.0, 166.0 + i as f32 * (128.0 + self.layout.y / 6.0), 250.0, 108.0]
    }

    /// the missions share the details' width
    fn card(&self, i: usize, count: usize) -> [f32; 4] {
        let w = (1500.0 + self.layout.x - 20.0 * (count as f32 - 1.0)) / count as f32;
        [360.0 + i as f32 * (w + 20.0), 166.0, w, 140.0]
    }

    fn details(&self) -> Vec<Point> {
        cut_by(corners([360.0, 334.0, 1500.0 + self.layout.x, 636.0 + self.layout.y]), 30.0)
    }

    fn at(&self, view: &View, at: Pos2) -> Option<Spot> {
        let inside = |[x, y, w, h]: [f32; 4]| at.x >= x && at.x < x + w && at.y >= y && at.y < y + h;
        (0..view.levels as usize)
            .find(|&i| inside(self.level(i)))
            .map(Spot::Level)
            .or_else(|| (0..view.missions as usize).find(|&i| inside(self.card(i, view.missions as usize))).map(Spot::Card))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Level(usize),
    Card(usize),
}

fn corners([x, y, w, h]: [f32; 4]) -> [Point; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

/// what the mouse asks of the game: an index, AT_* and a press
fn request(view: &View, over: Option<Spot>, mouse: Mouse) -> Option<u32> {
    let ask = |i: usize, at: u32, press: u32| Some((i as u32 + 1) | at << 8 | press << 16);
    match (over?, view.cards) {
        (Spot::Level(i), _) if !view.level_open(i) => None,
        (Spot::Level(i), false) if mouse.click => ask(i, AT_LEVEL, super::PRESS_A),
        (Spot::Level(i), false) if mouse.moved && i != view.level as usize => ask(i, AT_LEVEL, 0),
        // from the missions straight to another level's, as a touch did in the game
        (Spot::Level(i), true) if mouse.click && i != view.level as usize => ask(i, AT_LEVEL, 0),
        (Spot::Card(i), false) if mouse.click => ask(i, AT_ENTER, 0),
        (Spot::Card(i), true) if mouse.click => ask(i, AT_MISSION, super::PRESS_A),
        (Spot::Card(i), true) if mouse.moved && i != view.number as usize => ask(i, AT_MISSION, 0),
        _ => None,
    }
}

/// a level's cards as drawn
#[derive(Clone)]
struct Cards {
    view: View,
    /// how lit each is: the mission shown 1
    lit: [f32; 9],
}

pub(super) struct Select {
    texts: Texts,
    glide: Fade,
    /// the last one while it's up, held as it was while it closes
    view: Option<View>,
    /// how lit each level is: shown, and focused
    shown: [f32; 6],
    hot: [f32; 6],
    lit: [f32; 9],
    cards: Screens<Cards>,
    details: Screens<View>,
    stages: Screens<usize>,
    prompts: Screens<View>,
    /// what the wheel last asked for
    wheel: Option<(Instant, u8)>,
    painted: Option<Instant>,
    log: bool,
}

impl Select {
    pub(super) fn new(messages: &HashMap<String, String>) -> Select {
        Select {
            texts: Texts::new(messages),
            glide: Fade::over(GLIDE),
            view: None,
            shown: [0.0; 6],
            hot: [0.0; 6],
            lit: [0.0; 9],
            cards: Screens::default(),
            details: Screens::default(),
            stages: Screens::default(),
            prompts: Screens::default(),
            wheel: None,
            painted: None,
            log: std::env::var_os("REM3D_MENU_DUMP").is_some_and(|path| !path.is_empty()),
        }
    }

    /// on: the game is in it, or on its way there
    pub(super) fn update(&mut self, now: Instant, on: bool, canvas: &Canvas, mouse: Mouse) {
        let was = self.open(now);
        self.glide.set(now, on);
        if !on {
            if self.open(now) == 0.0 {
                self.view = None;
            }
            return;
        }
        let Some(view) = View::read() else { return };
        if self.log && self.view != Some(view) {
            eprintln!("[rem3d select] {view:?}");
        }
        let fresh = self.view.is_none() || was == 0.0;
        self.follow(now, view, fresh);
        // while it still opens the mouse is over the main menu's buttons
        if self.open(now) < 1.0 {
            return;
        }
        let (layout, own) = Layout::new(canvas);
        let over = mouse.at.and_then(|at| Places { layout }.at(&view, own.unit(canvas.pos(at.x, at.y))));
        if let Some(ask) = request(&view, over, mouse).or_else(|| self.wheel(now, &view, mouse.wheel)) {
            zakuro::set_frontend_value(SLOT_ASK, ask);
        }
    }

    /// up a mission back, down the next, no further than the ends
    fn wheel(&mut self, now: Instant, view: &View, notches: i32) -> Option<u32> {
        if notches == 0 || !view.cards {
            return None;
        }
        let from = self.wheel.filter(|&(at, _)| now - at < WHEEL).map_or(view.number, |(_, to)| to);
        let to = (from as i32 - notches).clamp(0, view.missions as i32 - 1) as u8;
        self.wheel = Some((now, to));
        (to != from).then_some((to as u32 + 1) | AT_MISSION << 8)
    }

    /// what's drawn follows what the game shows; fresh: all of it there at once, under the glide
    fn follow(&mut self, now: Instant, view: View, fresh: bool) {
        if fresh {
            (self.shown, self.hot, self.lit) = ([0.0; 6], [0.0; 6], [0.0; 9]);
            self.shown[view.level as usize] = 1.0;
            self.hot[view.level as usize] = 1.0;
            self.lit[view.number as usize] = 1.0;
            self.painted = None;
            self.cards.put(now, view.level as u32, Cards { view, lit: self.lit });
            self.details.put(now, view.details_key(), view);
            self.stages.put(now, view.stage() as u32, view.stage());
            self.prompts.put(now, prompts_key(&view), view);
        }
        let passed = self.painted.replace(now).map_or(0.0, |at| (now - at).as_secs_f32() / LIGHT.as_secs_f32());
        let light = |heat: &mut f32, on: bool| *heat = (*heat + if on { passed } else { -passed }).clamp(0.0, 1.0);
        for i in 0..6 {
            light(&mut self.shown[i], i == view.level as usize);
            light(&mut self.hot[i], i == view.level as usize && !view.cards);
        }
        if self.view.is_some_and(|last| last.level != view.level) {
            self.lit = [0.0; 9];
            self.lit[view.number as usize] = 1.0;
        }
        for i in 0..9 {
            light(&mut self.lit[i], i == view.number as usize);
        }
        self.cards.show(now, view.level as u32, Cards { view, lit: self.lit }, false);
        self.details.show(now, view.details_key(), view, false);
        self.stages.show(now, view.stage() as u32, view.stage(), false);
        self.prompts.show(now, prompts_key(&view), view, false);
        self.view = Some(view);
    }

    /// how far open it is, 0 the main menu alone, 1 this alone
    pub(super) fn open(&self, now: Instant) -> f32 {
        let t = self.glide.opacity(now);
        t * t * (3.0 - 2.0 * t)
    }

    /// the stages shown, the last one over the ones it replaces: how covering each is
    pub(super) fn stages(&mut self, now: Instant) -> Vec<(usize, f32)> {
        let mut layers = self.stages.layers(now);
        let under = layers.len().saturating_sub(1);
        layers.iter_mut().take(under).for_each(|(_, opacity)| *opacity = 1.0);
        layers
    }

    pub(super) fn actions(&mut self, now: Instant, scheme: Scheme) -> Vec<(Vec<(Prompt, &str)>, f32)> {
        self.prompts
            .layers(now)
            .into_iter()
            .map(|(view, opacity)| {
                let mut actions: Vec<(Prompt, &str)> = super::super::actions(super::super::VIEW_LIST, scheme);
                // DUO off for now (hub.rs DUO_OFF): X switches nothing, so no prompt
                if view.has_duo && !super::DUO_OFF {
                    let prompt = match scheme {
                        Scheme::Keyboard => Prompt::Key(super::super::key_name("X")),
                        Scheme::Controller => Prompt::Button(super::super::menu_letter("X")),
                    };
                    actions.insert(actions.len() - 1, (prompt, &self.texts.modes[!view.duo as usize]));
                }
                (actions, opacity)
            })
            .collect()
    }

    /// how far the main menu's picture has moved
    pub(super) fn picture_moved(&self, now: Instant, from: &Panel) -> [f32; 2] {
        let open = self.open(now);
        [(392.0 - from.picture[0]) * open, (376.0 - from.picture[1]) * open]
    }

    /// all of it but the backdrop and the actions bar; from: the main menu's panel and picture
    pub(super) fn paint(&mut self, canvas: &Canvas, layout: Layout, textures: &Textures, stages: &[TextureHandle], now: Instant, from: &Panel, main_stage: usize) {
        let Some(view) = self.view else { return };
        let open = self.open(now);
        let places = Places { layout };
        let lerp = |a: f32, b: f32| a + (b - a) * open;
        // the panel, from the main menu's
        let points: Vec<Point> = from.points.iter().zip(places.details()).map(|(a, b)| [lerp(a[0], b[0]), lerp(a[1], b[1])]).collect();
        let colours = [mix(from.colours[0], rgba([30, 14, 7], 0.9), open), mix(from.colours[1], rgba([10, 5, 2], 0.95), open)];
        canvas.shade(&points, &[(points[0][1], colours[0]), (points[4][1], colours[1])], None);
        canvas.outline(&points, 3.0, rgba(ACCENT, lerp(from.border, 0.38)));
        let [x, y, w, h] = [0, 1, 2, 3].map(|i| lerp(from.picture[i], [392.0, 376.0, 450.0, 210.0][i]));
        for (stage, opacity) in self.stages(now) {
            whole(canvas, &stages[stage], [x, y, w, h], opacity);
        }
        if open < 1.0 {
            whole(canvas, &stages[main_stage], [x, y, w, h], 1.0 - open);
        }
        canvas.outline(&corners([x, y, w, h]), 3.0, rgba(ACCENT, 0.55));

        if open < 0.5 {
            canvas.faded(1.0 - 2.0 * open).selection(&points);
        }

        // what's in it stays beside the picture as that moves
        let late = canvas.faded((open * 2.0 - 1.0).max(0.0)).shifted(x - 392.0, y - 376.0);
        self.table(&late, &places, textures);
        for (view, opacity) in self.details.layers(now) {
            self.mission(&late.faded(opacity), &places, textures, &view);
        }
        let levels = canvas.faded(open).moved(-340.0 * (1.0 - open));
        for i in 0..view.levels as usize {
            self.level(&levels, &places, textures, &view, i);
        }
        let cards = canvas.faded(open);
        for (shown, opacity) in self.cards.layers(now) {
            self.draw_cards(&cards.faded(opacity), &places, textures, stages, &shown);
        }
        // the box over all of them, its outside isn't covered by a neighbour
        let points = if view.cards { corners(places.card(view.number as usize, view.missions as usize)).to_vec() } else { cut_by(corners(places.level(view.level as usize)), 20.0) };
        (if view.cards { &cards } else { &levels }).selection(&points);

        // the top bar, the options screen's, slides in
        let mut bar = canvas.clone();
        bar.origin.y -= 140.0 * (1.0 - open) * bar.k;
        bar.part3(&textures.option, GREY_BUTTON, 8.0, -6.0, -8.0, layout.w + 12.0, 128.0);
        bar.fill(0.0, 118.0, layout.w, PT, rgba(ACCENT, 0.55));
        bar.text(&textures.opt, &self.texts.title, layout.w / 2.0, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    }

    fn level(&self, canvas: &Canvas, places: &Places, textures: &Textures, view: &View, i: usize) {
        let place @ [x, y, _, h] = places.level(i);
        let points = cut_by(corners(place), 20.0);
        let (shown, hot, open) = (self.shown[i], self.hot[i], view.level_open(i));
        let plain = if open { [rgba([34, 17, 9], 0.88), rgba([12, 6, 3], 0.92)] } else { [rgba([18, 10, 6], 0.7), rgba([10, 6, 3], 0.7)] };
        let (on, lit) = ([rgba([112, 50, 12], 0.9), rgba([58, 22, 5], 0.9)], [rgba([190, 84, 14], 0.88), rgba([96, 34, 6], 0.9)]);
        let fill = [0, 1].map(|c| mix(mix(plain[c], on[c], shown), lit[c], hot));
        canvas.shade(&points, &[(y, fill[0]), (y + h, fill[1])], None);
        let edge = if i == view.used.0 as usize { rgba(IN_USE, 1.0) } else { rgba(ACCENT, 0.38) };
        canvas.outline(&points, 3.0, mix(edge, rgba(ACCENT, 0.9), shown));
        // LV.EX a little smaller, clear of its star
        let label = &self.texts.levels[i];
        let scale = (146.0 / textures.opt.font.width(label)).min(3.0);
        canvas.say(&textures.opt, label, x + 36.0, y + 54.0 - 8.0 * scale, scale, rgba(if open { WHITE } else { CLOSED }, 1.0));
        if view.level_stars >> i & 1 != 0 {
            star(canvas, x + 186.0, y + 32.0, 42.0);
        }
    }

    fn draw_cards(&self, canvas: &Canvas, places: &Places, textures: &Textures, stages: &[TextureHandle], cards: &Cards) {
        let (view, count) = (&cards.view, cards.view.missions as usize);
        for i in 0..count {
            let place @ [x, y, w, h] = places.card(i, count);
            let (points, lit) = (corners(place), cards.lit[i]);
            let fill = [mix(rgba([30, 14, 7], 0.9), rgba([112, 50, 12], 0.9), lit), mix(rgba([10, 5, 2], 0.95), rgba([58, 22, 5], 0.9), lit)];
            canvas.shade(&points, &[(y, fill[0]), (y + h, fill[1])], None);
            let (name, _, orange) = self.texts.mission(view.level, i as u8);
            let (colour, cleared) = (rgba(if *orange { ACCENT } else { WHITE }, 1.0), view.stars >> i & 1 != 0);
            let light = ((0.6 + 0.4 * lit) * 255.0).round() as u8;
            let tint = Color32::from_rgb(light, light, light);
            let picture = &stages[stage_of(view.level, i as u8)];
            let [pw, ph] = size(picture).map(|v| v as f32);
            if w >= 470.0 {
                // the mock's: the picture at the left, the number and the star beside it
                canvas.part(picture, [0.0, 0.0, pw, ph], x, y, 300.0, h, tint);
                canvas.say(&textures.opt, name, x + 324.0, y + 18.0, 4.0, colour);
                if cleared {
                    star(canvas, x + 324.0, y + 84.0, 42.0);
                }
            } else {
                // more than three: the middle of the picture all over, the number on its foot
                let part = (ph * w / h).min(pw);
                canvas.part(picture, [(pw - part) / 2.0, 0.0, part, ph], x, y, w, h, tint);
                canvas.shade(&points, &[(y + 50.0, rgba(BLACK, 0.0)), (y + 100.0, rgba(BLACK, 0.8)), (y + h, rgba(BLACK, 0.85))], None);
                let wide = w >= 190.0;
                let scale = if wide { 3.0 } else { 2.0 };
                canvas.say(&textures.opt, name, x + 14.0, y + h - 14.0 - 16.0 * scale, scale, colour);
                if cleared {
                    // beside the number, or over it where there's no room
                    let (size, up) = if wide { (42.0, 14.0 + (16.0 * scale + 42.0) / 2.0) } else { (36.0, h - 10.0) };
                    star(canvas, x + w - size - 10.0, y + h - up, size);
                }
            }
            let used = view.used == (view.level, i as u8);
            let edge = if used { rgba(IN_USE, 1.0) } else { rgba(ACCENT, 0.4) };
            canvas.outline(&points, 3.0 + lit, mix(edge, rgba(ACCENT, 1.0), lit));
        }
    }

    /// what stays in the details from mission to mission: the rows
    fn table(&self, canvas: &Canvas, places: &Places, textures: &Textures) {
        for (y, label) in [(play_mode_y(places), &self.texts.play_mode), (score_y(places), &self.texts.high_score)] {
            let w = 700.0 + places.layout.x / 2.0;
            canvas.fill(392.0, y, w, 72.0, rgba(BLACK, 0.5));
            canvas.fill(392.0, y + 69.0, w, 3.0, rgba(ACCENT, 0.5));
            canvas.say(&textures.opt, label, 412.0, y + 18.0, 2.5, rgba(ACCENT_HI, 1.0));
        }
        for who in 0..8 {
            let [x, y, w, h] = record_row(places, who);
            canvas.fill(x, y, w, h, if who % 2 == 1 { rgba(BLACK, 0.28) } else { rgba([90, 40, 8], 0.35) });
        }
    }

    /// a mission's own in the details
    fn mission(&self, canvas: &Canvas, places: &Places, textures: &Textures, view: &View) {
        let (opt, eng, layout) = (&textures.opt, &textures.eng, &places.layout);
        let (number, words, orange) = self.texts.mission(view.level, view.number);
        let colour = rgba(if *orange { ACCENT } else { WHITE }, 1.0);
        for (i, word) in words.iter().take(2).enumerate() {
            canvas.say(opt, word, 868.0, 380.0 + i as f32 * 46.0, 2.5, colour);
        }
        let w = canvas.say(opt, number, 868.0, 476.0, 4.0, colour);
        if view.stars >> view.number & 1 != 0 {
            // clear of the records after EX-9 too
            let size = (1120.0 - 868.0 - w - 12.0).min(56.0);
            star(canvas, 868.0 + w + if size < 56.0 { 12.0 } else { 19.0 }, 508.0 - size / 2.0, size);
        }
        canvas.say(eng, &self.texts.stages[view.stage()], 394.0, 622.0 + layout.y * 0.2, 3.0, rgba(WHITE, 1.0));
        let right = 1072.0 + layout.x / 2.0;
        let put = |font: &FontTex, text: &str, y: f32| canvas.say(font, text, right - font.font.width(text) * 2.5, y, 2.5, rgba(WHITE, 1.0));
        put(opt, &self.texts.modes[view.duo as usize], play_mode_y(places) + 18.0);
        put(opt, &view.best[view.duo as usize].to_string(), score_y(places) + 18.0);
        let [_, top, _, _] = record_row(places, 0);
        // without DUO the column goes, SOLO's stays where it is
        for mode in 0..1 + view.has_duo as usize {
            let on = view.duo as usize == mode;
            let x = column(places, mode);
            canvas.text(opt, &self.texts.modes[mode], x, top - 40.0, 2.0, rgba(if on { ACCENT_HI } else { DIM }, 1.0), Align::Center, true, false);
            for who in 0..8 {
                let [_, y, _, h] = record_row(places, who);
                if let Some(record) = view.record(mode, who) {
                    canvas.text(eng, &record, x, y + (h - 45.0) / 2.0, 2.5, rgba(if on { WHITE } else { DIM }, 1.0), Align::Center, true, false);
                }
            }
        }
        for who in 0..8 {
            let [x, y, _, h] = record_row(places, who);
            let (name, colour) = if view.record(0, who).is_some() { (self.texts.people[who].as_str(), WHITE) } else { ("-", CLOSED) };
            canvas.say(eng, name, x + 20.0, y + (h - 45.0) / 2.0, 2.5, rgba(colour, 1.0));
        }
    }
}

fn play_mode_y(places: &Places) -> f32 {
    716.0 + places.layout.y * 0.6
}

fn score_y(places: &Places) -> f32 {
    816.0 + places.layout.y * 0.8
}

fn record_row(places: &Places, who: usize) -> [f32; 4] {
    let (x, y) = (places.layout.x / 2.0, places.layout.y / 8.0);
    [1136.0 + x, 404.0 + who as f32 * (67.0 + y), 692.0 + x, 61.0 + y]
}

/// the middle of the SOLO and DUO columns
fn column(places: &Places, mode: usize) -> f32 {
    1650.0 + places.layout.x + mode as f32 * 130.0
}

/// the bar changes w/ these
fn prompts_key(view: &View) -> u32 {
    if view.has_duo { 1 + view.duo as u32 } else { 0 }
}

fn whole(canvas: &Canvas, texture: &TextureHandle, [x, y, w, h]: [f32; 4], opacity: f32) {
    let [tw, th] = size(texture).map(|v| v as f32);
    canvas.part(texture, [0.0, 0.0, tw, th], x, y, w, h, Color32::from_white_alpha((opacity * 255.0).round() as u8));
}

/// the main menu's mission panel, which the details grow from
pub(super) struct Panel {
    pub points: Vec<Point>,
    pub colours: [Color32; 2],
    pub border: f32,
    pub picture: [f32; 4],
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2-2 of a save w/ 4 characters and 2 levels: rank B by Chris, A by Claire
    fn view() -> View {
        View::unpack(0x1111, 0x0305_0103, 0b011, 0b1_1011, [0xF2_FF_FF_F3, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF], [40711, 0]).expect("set")
    }

    #[test]
    fn unpacks_what_the_game_hands_over() {
        let view = view();
        assert_eq!((view.level, view.number, view.used), (1, 1, (1, 1)));
        assert_eq!((view.levels, view.missions, view.cards, view.duo, view.has_duo), (5, 3, false, false, false));
        assert_eq!([0, 1, 2].map(|i| view.level_open(i)), [true, true, false]);
        assert_eq!((view.level_stars, view.stars, view.best), (1, 3, [40711, 0]));
        assert_eq!(view.record(0, 0).as_deref(), Some("B"));
        assert_eq!(view.record(0, 1).as_deref(), Some("-"));
        assert_eq!(view.record(0, 2), None, "Rebecca is locked");
        assert_eq!(view.record(0, 3).as_deref(), Some("A"));
        assert_eq!(view.record(1, 0).as_deref(), Some("-"));
        assert!(View::unpack(0, 0, 0, 0, [0; 4], [0; 2]).is_none(), "nothing yet");
    }

    #[test]
    fn solo_and_duo_switch_only_where_there_is_duo() {
        let [cards, shows, has] = [1 << 16, 1 << 17, 1 << 18];
        let read = |state: u32| View::unpack(0x1121 | state, 0x0305_0103, 0, 1, [0; 4], [0; 2]).expect("set");
        // the bar's the same on the levels and the missions, w/ what it switches to
        assert_eq!([has, has | cards].map(|state| prompts_key(&read(state))), [1, 1]);
        assert_eq!([has | shows, has | shows | cards].map(|state| prompts_key(&read(state))), [2, 2]);
        assert_eq!([0, cards].map(|state| prompts_key(&read(state))), [0, 0]);
        // DUO left over from the mission before doesn't show on one w/o it
        assert!(!read(shows).duo && read(shows | has).duo);
    }

    #[test]
    fn both_outfits_ranks_show_once_the_second_is_unlocked() {
        let both = View { outfits: 0x0101, ..view() };
        assert_eq!(both.record(0, 0).as_deref(), Some("B/-"));
        assert_eq!(View { outfits: 0x0100, ..both }.record(0, 0).as_deref(), Some("-/-"), "the second alone");
    }

    #[test]
    fn the_orange_names_lose_their_tags() {
        assert_eq!(coloured("<COL FF821EFF>MISSION LEVEL 1-3</COL>"), ("MISSION LEVEL 1-3".into(), true));
        assert_eq!(coloured("MISSION LEVEL EX-9"), ("MISSION LEVEL EX-9".into(), false));
    }

    #[test]
    fn the_mouse_asks_for_open_places_only() {
        let (view, still) = (view(), Mouse::default());
        let (moved, click) = (Mouse { moved: true, ..still }, Mouse { click: true, ..still });
        assert_eq!(request(&view, Some(Spot::Level(0)), moved), Some(1 | AT_LEVEL << 8));
        assert_eq!(request(&view, Some(Spot::Level(1)), moved), None, "there already");
        assert_eq!(request(&view, Some(Spot::Level(1)), click), Some(2 | AT_LEVEL << 8 | super::super::PRESS_A << 16));
        assert_eq!(request(&view, Some(Spot::Level(2)), moved), None, "closed");
        assert_eq!(request(&view, Some(Spot::Level(2)), click), None);
        assert_eq!(request(&view, Some(Spot::Card(2)), moved), None, "the levels have the focus");
        assert_eq!(request(&view, Some(Spot::Card(2)), click), Some(3 | AT_ENTER << 8));
        let cards = View { cards: true, ..view };
        assert_eq!(request(&cards, Some(Spot::Card(2)), moved), Some(3 | AT_MISSION << 8));
        assert_eq!(request(&cards, Some(Spot::Card(1)), click), Some(2 | AT_MISSION << 8 | super::super::PRESS_A << 16));
        assert_eq!(request(&cards, Some(Spot::Level(0)), moved), None, "passing over the levels changes nothing");
    }

    #[test]
    fn everything_fits_in_every_shape() {
        for (w, h) in [(1920.0, 1080.0), (1920.0, 1200.0), (2560.0, 1080.0)] {
            let places = Places { layout: Layout::sized(w, h) };
            let ([_, level_y, _, level_h], details) = (places.level(5), places.details());
            let bottom = places.layout.h - 66.0;
            assert!(level_y + level_h < bottom && details[4][1] < bottom, "over the actions bar");
            for count in [3, 4, 5, 8, 9] {
                let [x, _, cw, _] = places.card(count - 1, count);
                assert!((x + cw - (w - 60.0)).abs() < 0.1 && cw > 140.0);
            }
            let ([_, y, _, rh], [x, _, rw, _]) = (record_row(&places, 7), record_row(&places, 0));
            assert!(y + rh < details[4][1] && x + rw < details[1][0]);
            assert!(score_y(&places) + 72.0 < details[4][1] && 392.0 + 700.0 + places.layout.x / 2.0 < x);
        }
    }
}
