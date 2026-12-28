//! CHARACTER SELECT on screen (approved design: screenshots/mock/m7/8_hub_flows.html, flows 3
//! and 4): the characters, the weapon sets or the skills on the left, the character where the main
//! menu had it, its weapons and skills moving from its foot into panels of their own. The game's
//! uGUI_CharacterSelectSub still runs it (overrides/menus.c, its notes): it hands us where it is
//! and what's unlocked, and we ask it for what the mouse wants.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{Color32, CornerRadius, Pos2, Stroke, StrokeKind};
use zakuro::Scheme;

use super::super::screens::{Fade, Screens};
use super::super::{rgba, size, Align, Canvas, FontTex, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, GREY_BUTTON, PT, WHITE};
use super::art::{self, Art, Lists};
use super::draw::{self, inside, Layout, Point, Scene};
use super::{Skill, LIGHT};

// what overrides/menus.c hands over (person_data), by zakuro slot
const SLOT_STATE: usize = 45;
const SLOT_OPEN: usize = 46;
const SLOT_SETS: usize = 47;
const SLOT_SKILLS: usize = 48;
const SLOT_OWNED: usize = 49;
const SLOT_NEW: usize = 50;
const SLOT_LEVELS: usize = 51;
const SLOT_POINTS: usize = 53;
const SLOT_MESSAGE: usize = 55;
// and what we ask (person_input): index + 1 | (Page + 1) << 8 | PRESS_* << 16
pub(super) const SLOT_ASK: usize = 56;
// person_answer: 1 to No, 2 to Yes | PRESS_A << 8
pub(super) const SLOT_ANSWER: usize = 57;
const PRESS_PROFILE: u32 = 6;
const PRESS_WEAPON: u32 = 7;
const PRESS_SKILL: u32 = 8;
const PRESS_COSTUME: u32 = 9;

/// opening and closing
const GLIDE: Duration = Duration::from_millis(250);
const IN_USE: [u8; 3] = [230, 190, 60];
/// a weapon's kind, over its model
pub(super) const SOFT: [u8; 3] = [224, 200, 172];
/// "Use Play Coins?"
const ASK_COINS: u32 = 0xF4;
/// "You do not have enough Play Coins."
const NO_COINS: u32 = 0xF5;
const CANT_ACCESS: u32 = 0xF7;
/// each set's weapons, as the game's own screen names them: their weapon_ messages
pub(super) const SETS: [[Option<u8>; 3]; 9] = [
    [Some(0), Some(18), Some(23)],
    [Some(15), Some(38), Some(20)],
    [Some(13), Some(28), None],
    [Some(2), Some(30), Some(25)],
    [Some(1), Some(29), Some(14)],
    [Some(3), Some(9), Some(24)],
    [Some(35), Some(39), Some(33)],
    [Some(4), Some(10), Some(19)],
    [Some(5), Some(31), None],
];
/// the art's set for one that isn't bought
const UNBOUGHT: usize = 9;

/// what the focus is in
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    People = 0,
    Sets = 1,
    Slots = 2,
    Skills = 3,
}

/// a message over it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Message {
    /// the game's number for it
    number: u32,
    /// Yes or No, on Yes; None: there's nothing to choose
    yes: Option<bool>,
    /// it goes by itself
    waits: bool,
    coins: u8,
}

/// what the game's screen shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct View {
    /// 0-15, the second outfits from 8 on: the one focused and the one in use
    who: u8,
    used: u8,
    page: Page,
    /// focused, and in use
    set: u8,
    set_used: u8,
    slot: u8,
    /// whose details show
    skill: Option<u8>,
    profile: bool,
    /// the characters unlocked and the new ones, a bit each
    open: u16,
    new: u16,
    /// the sets to take, to buy and new
    sets: u16,
    buy: u16,
    new_sets: u16,
    slots: [Option<Skill>; 3],
    owned: u32,
    new_skills: u32,
    levels: [u32; 2],
    /// the details' points, and how many the next level takes
    points: [u32; 2],
    /// Play Coins
    coins: u32,
    message: Option<Message>,
    /// a message is up or coming
    busy: bool,
}

impl View {
    fn read() -> View {
        let value = zakuro::frontend_value;
        View::unpack(
            [SLOT_STATE, SLOT_OPEN, SLOT_SETS, SLOT_SKILLS, SLOT_OWNED, SLOT_NEW].map(value),
            [0, 1].map(|i| value(SLOT_LEVELS + i)),
            [0, 1].map(|i| value(SLOT_POINTS + i)),
            value(SLOT_MESSAGE),
        )
    }

    fn unpack([state, open, sets, skills, owned, new]: [u32; 6], levels: [u32; 2], points: [u32; 2], message: u32) -> View {
        let (nibble, bits) = (|at: u32| (state >> at & 15) as u8, |at: u32| (sets >> at & 0x1FF) as u16);
        let number = message & 0xFFFF;
        View {
            who: nibble(0),
            used: nibble(4),
            page: [Page::People, Page::Sets, Page::Slots, Page::Skills][(state >> 8 & 3) as usize],
            set: nibble(12).min(8),
            set_used: (sets >> 27 & 15).min(8) as u8,
            slot: nibble(16).min(2),
            skill: Some((state >> 20 & 31) as u8).filter(|&skill| skill < 30),
            profile: state >> 25 & 1 != 0,
            open: open as u16,
            new: (open >> 16) as u16,
            sets: bits(0),
            buy: bits(9),
            new_sets: bits(18),
            slots: Skill::unpack(skills),
            owned,
            new_skills: new,
            levels,
            points: [points[0], points[1] & 0xFFFF],
            coins: points[1] >> 16,
            message: (number != 0).then_some(Message {
                number,
                yes: (message >> 16 & 1 != 0).then_some(message >> 17 & 1 != 0),
                waits: message >> 18 & 1 != 0,
                coins: (message >> 20 & 0xFF) as u8,
            }),
            busy: number != 0 || message >> 19 & 1 != 0,
        }
    }

    fn unlocked(&self, who: usize) -> bool {
        self.open >> who & 1 != 0
    }

    /// 8 while the second outfits show
    fn side(&self) -> usize {
        self.who as usize & 8
    }

    /// nothing of them is unlocked
    fn all_locked(&self) -> bool {
        self.open >> self.side() & 0xFF == 0
    }

    fn set_open(&self, set: usize) -> bool {
        self.sets >> set & 1 != 0
    }

    /// the box can be on it
    fn set_stands(&self, set: usize) -> bool {
        (self.sets | self.buy) >> set & 1 != 0
    }

    fn skill_owned(&self, skill: usize) -> bool {
        self.owned >> skill & 1 != 0
    }

    /// 1-3
    fn level(&self, skill: usize) -> u8 {
        (self.levels[skill / 15] >> (skill % 15 * 2) & 3) as u8 + 1
    }

    fn equipped(&self, skill: usize) -> bool {
        self.slots.iter().flatten().any(|slot| slot.id as usize == skill)
    }

    fn details(&self) -> Option<Details> {
        self.skill.map(|id| Details { id, level: self.level(id as usize), points: self.points })
    }
}

/// a skill's, under the list
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Details {
    id: u8,
    level: u8,
    points: [u32; 2],
}

/// the game's texts
struct Texts {
    messages: HashMap<String, String>,
    title: String,
    weapon: String,
    skill: String,
    costume: String,
    profile: String,
    /// yes, no
    answers: [String; 2],
}

impl Texts {
    fn new(messages: &HashMap<String, String>) -> Texts {
        let text = |label: &str| one_line(messages, label);
        Texts {
            title: text("character_select_top"),
            weapon: text("cha_wep"),
            skill: text("cha_ski"),
            costume: text("cha_cos_change"),
            profile: text("profile"),
            answers: ["yes", "no"].map(text),
            messages: messages.clone(),
        }
    }

    fn one(&self, label: &str) -> String {
        one_line(&self.messages, label)
    }

    fn name(&self, who: usize) -> String {
        self.one(&format!("chr_name_{}{}", who / 8, who % 8))
    }

    /// "Blood Type: O" and the like
    fn facts(&self, who: usize) -> Vec<String> {
        let label = format!("cha_profile_s_{}{}", who / 8, who % 8);
        self.messages.get(&label).map_or_else(Vec::new, |text| text.lines().map(|line| line.trim().to_owned()).collect())
    }

    fn weapons(&self, set: usize) -> [Option<String>; 3] {
        SETS[set].map(|weapon| weapon.map(|weapon| self.one(&format!("weapon_{weapon:02}"))))
    }

    fn skill_name(&self, skill: u8) -> String {
        self.one(&format!("skill_name_{:02}", skill as u32 * 3))
    }

    /// what it does, and what more at LV.3
    fn effects(&self, details: &Details) -> Vec<String> {
        let effect = |i: u32| self.one(&format!("skill_pro_{:02}", details.id as u32 * 3 + i));
        let mut effects = vec![effect(0)];
        if details.level == 3 {
            effects.push(effect(2));
        }
        effects.retain(|effect| !effect.is_empty());
        effects
    }

    fn level(&self, details: &Details) -> String {
        let level = self.one(&format!("skill_level_{:02}", details.level));
        match details {
            Details { level: 3, .. } => format!("{level} [ - / - ]"),
            Details { points: [points, next], .. } => format!("{level} [ {points} / {next} ]"),
        }
    }

    /// what a message says
    fn message(&self, message: &Message) -> Vec<String> {
        match message.number {
            ASK_COINS => {
                let price = if message.coins == 15 { "game_coin_02" } else { "game_coin_01" };
                vec![self.one(price), self.one("game_coin_04")]
            }
            NO_COINS => vec![self.one("game_coin_05"), super::coin::HOW.to_owned()],
            number @ 0xF1..=0xF7 => vec![self.one(&format!("game_coin_{:02}", number - 0xF0))],
            number @ SAVES_FIRST..=SAVES_LAST => super::saves::words(&self.messages, number),
            _ => vec![self.one("level_warning")],
        }
    }
}

/// the save's messages
const SAVES_FIRST: u32 = 0x163;
const SAVES_LAST: u32 = 0x175;

/// a message as one line, w/o its tags (the 3DS' buttons)
pub(super) fn one_line(messages: &HashMap<String, String>, label: &str) -> String {
    let text = messages.get(label).map_or(label, |text| text);
    super::select::coloured(text).0.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// a weapon's name in two: its kind and its model ("Handgun / M92F", "G. Launcher (EXP)"), or whole
fn in_two(name: &str) -> (Option<&str>, &str) {
    if let Some((kind, model)) = name.split_once(" / ") {
        return (Some(kind), model);
    }
    match name.find(" (") {
        Some(at) => (Some(&name[..at]), &name[at + 1..]),
        None => (None, name),
    }
}

/// a text's lines, none wider than `wide` unless a word is, w/ its widths by `width`
pub(super) fn wrap(text: &str, wide: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if width(&format!("{line} {word}")) <= wide => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// the details' width
const DETAILS_W: f32 = 808.0;

/// the details' effects: their lines (and whether each is the LV.3 one's), their scale and step; 168
/// units high at most
fn effect_lines(effects: &[String], width: impl Fn(&str) -> f32) -> (Vec<(String, bool)>, f32, f32) {
    let lines = |scale: f32| {
        let mut lines = Vec::new();
        for (i, effect) in effects.iter().enumerate() {
            lines.extend(wrap(effect, DETAILS_W, |text| width(text) * scale).into_iter().map(|line| (line, i > 0)));
        }
        lines
    };
    let large = lines(3.0);
    if large.len() <= 3 {
        return (large, 3.0, 52.0);
    }
    (lines(2.5), 2.5, 41.0)
}

/// the scales of a skill's name and its level, side by side
fn heading_fit(name: f32, level: f32) -> [f32; 2] {
    [[4.0, 2.0], [3.0, 2.0], [3.0, 1.5], [2.5, 1.5]].into_iter().find(|[a, b]| name * a + level * b + 24.0 <= DETAILS_W).unwrap_or([2.0, 1.5])
}

/// the facts' scale and the room between them, so they fit a line
fn facts_fit(facts: &[String], wide: f32, width: impl Fn(&str) -> f32) -> (f32, f32) {
    let all: f32 = facts.iter().map(|fact| width(fact)).sum();
    let gaps = facts.len().saturating_sub(1).max(1) as f32;
    let scale = [2.5, 2.0, 1.5].into_iter().find(|scale| all * scale + gaps * 24.0 <= wide).unwrap_or(1.5);
    (scale, ((wide - all * scale) / gaps).clamp(8.0, 70.0))
}

/// x, y, w, h
pub(super) type Place = [f32; 4];

/// where everything goes in a window's shape
#[derive(Clone, Copy)]
struct Places {
    layout: Layout,
}

impl Places {
    /// a share of the spare height
    fn low(&self, share: f32) -> f32 {
        self.layout.y * share
    }

    /// the left side's spare width
    fn apart(&self) -> f32 {
        self.layout.x / 2.0
    }

    /// 0-7
    fn person(&self, i: usize) -> Place {
        let (across, down) = (212.0 + self.apart() / 3.0, 171.0 + self.low(0.2));
        [60.0 + (i % 4) as f32 * across, 160.0 + (i / 4) as f32 * down, 190.0, 157.0]
    }

    /// 0-8, the ninth under the middle
    fn set(&self, i: usize) -> Place {
        let (across, down) = (166.0, 138.0 + self.low(0.1));
        let column = if i == 8 { 1.5 } else { (i % 4) as f32 };
        [60.0 + column * across, 160.0 + (i / 4) as f32 * down, 148.0, 124.0]
    }

    fn slot(&self, i: usize) -> Place {
        [60.0, 236.0 + i as f32 * (134.0 + self.low(0.1)), 112.0, 112.0]
    }

    fn skill(&self, i: usize) -> Place {
        [244.0 + (i % 6) as f32 * 112.0, 166.0 + (i / 6) as f32 * (100.0 + self.low(0.1)), 88.0, 88.0]
    }

    /// the labels' top under the characters, and the panels' tops and heights
    fn labels(&self) -> f32 {
        500.0 + self.low(0.35)
    }

    fn weapon_panel(&self) -> [f32; 2] {
        [550.0 + self.low(0.4), 250.0 + self.low(0.25)]
    }

    fn skill_panel(&self) -> [f32; 2] {
        [814.0 + self.low(0.75), 176.0 + self.low(0.25)]
    }

    /// over both
    fn profile_panel(&self) -> [f32; 2] {
        let ([y, _], [low, h]) = (self.weapon_panel(), self.skill_panel());
        [y, low + h - y]
    }

    fn locked_panel(&self) -> [f32; 2] {
        [556.0 + self.low(0.4), 150.0]
    }

    fn set_panel(&self) -> [f32; 2] {
        [590.0 + self.low(0.4), 400.0 + self.low(0.6)]
    }

    fn details_panel(&self) -> [f32; 2] {
        [690.0 + self.low(0.7), 300.0 + self.low(0.3)]
    }

    /// a weapon and a skill in their panels: x, y, size
    fn weapon(&self, i: usize) -> [f32; 3] {
        [92.0 + i as f32 * (280.0 + self.apart() / 3.0), self.weapon_panel()[0] + 64.0, 100.0]
    }

    fn slotted(&self, i: usize) -> [f32; 3] {
        [92.0 + i as f32 * (280.0 + self.apart() / 3.0), self.skill_panel()[0] + 66.0 + self.low(0.1), 92.0]
    }
}

pub(super) fn corners([x, y, w, h]: Place) -> Vec<Point> {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

pub(super) fn within([x, y, w, h]: Place, at: Pos2) -> bool {
    at.x >= x && at.x < x + w && at.y >= y && at.y < y + h
}

/// what the mouse can be over
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Person(usize),
    Costume,
    Profile,
    Weapons,
    Skills,
    Set(usize),
    Slot(usize),
    Skill(usize),
}

/// labels: COSTUME CHANGE's and PROFILE's places, as drawn
fn spot(view: &View, places: &Places, labels: &[Place; 2], at: Pos2) -> Option<Spot> {
    let panel = |[y, h]: [f32; 2]| inside(&places.layout.beside_line(y, h, 22.0), at);
    match view.page {
        Page::People => {
            if let Some(who) = (0..8).find(|&i| within(places.person(i), at)) {
                return Some(Spot::Person(who));
            }
            if view.all_locked() {
                return panel(places.locked_panel()).then_some(Spot::Costume);
            }
            [
                (within(labels[0], at), Spot::Costume),
                (within(labels[1], at), Spot::Profile),
                (panel(places.weapon_panel()), Spot::Weapons),
                (panel(places.skill_panel()), Spot::Skills),
            ]
            .into_iter()
            .find(|&(over, _)| over)
            .map(|(_, spot)| spot)
        }
        Page::Sets => (0..9).find(|&i| within(places.set(i), at)).map(Spot::Set),
        Page::Slots | Page::Skills => {
            let slot = (0..3).find(|&i| within(places.slot(i), at)).map(Spot::Slot);
            slot.or_else(|| (0..30).find(|&i| within(places.skill(i), at)).map(Spot::Skill))
        }
    }
}

/// what the mouse asks of the game: an index, the page it's in and a press
fn request(view: &View, over: Option<Spot>, mouse: Mouse) -> Option<u32> {
    let ask = |i: usize, page: Page, press: u32| Some((i as u32 + 1) | (page as u32 + 1) << 8 | press << 16);
    let press = |press: u32| mouse.click.then_some(press << 16);
    let over = over?;
    let (i, page, stands, focused) = match over {
        // the profile covers the rest
        Spot::Profile => return press(PRESS_PROFILE),
        Spot::Costume => return press(PRESS_COSTUME),
        _ if view.profile => return None,
        Spot::Weapons => return press(PRESS_WEAPON),
        Spot::Skills => return press(PRESS_SKILL),
        Spot::Person(i) => (i, Page::People, view.unlocked(view.side() + i), view.who as usize & 7 == i),
        Spot::Set(i) => (i, Page::Sets, view.set_stands(i), view.set as usize == i),
        Spot::Slot(i) => (i, Page::Slots, true, view.slot as usize == i),
        Spot::Skill(i) => (i, Page::Skills, view.skill_owned(i), view.skill == Some(i as u8)),
    };
    if !stands {
        return None;
    }
    match (page == view.page, mouse.click) {
        (true, true) => ask(i, page, super::PRESS_A),
        (true, false) if mouse.moved && !focused => ask(i, page, 0),
        // from the skills another slot, and from a slot to a skill in the list, for it
        (false, true) if page == Page::Slots => ask(i, page, super::PRESS_A),
        (false, true) => ask(i, page, 0),
        _ => None,
    }
}

/// what's under the characters
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foot {
    /// the labels and the weapons' and skills' panels
    Panels,
    /// the costumes while none is unlocked
    Locked,
}

/// the actions bar's
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bar {
    List,
    Profile,
    Locked,
    /// a message's, which only goes
    Back,
    /// the save's, which A closes
    Ok,
    None,
}

/// how lit each tile is, 0-1, changing over LIGHT
#[derive(Clone, Copy)]
struct Lit {
    people: [f32; 16],
    sets: [f32; 9],
    bought: [f32; 9],
    /// the skills not in a slot
    free: [f32; 30],
}

impl Lit {
    fn of(view: &View) -> Lit {
        let on = |on: bool| if on { 1.0 } else { 0.0 };
        Lit {
            people: std::array::from_fn(|i| on(i == view.who as usize)),
            sets: std::array::from_fn(|i| on(i == view.set as usize)),
            bought: std::array::from_fn(|i| on(view.set_open(i))),
            free: std::array::from_fn(|i| on(!view.equipped(i))),
        }
    }

    fn follow(&mut self, to: &Lit, passed: f32) {
        let each = |from: &mut [f32], to: &[f32]| from.iter_mut().zip(to).for_each(|(from, to)| *from += (to - *from).clamp(-passed, passed));
        each(&mut self.people, &to.people);
        each(&mut self.sets, &to.sets);
        each(&mut self.bought, &to.bought);
        each(&mut self.free, &to.free);
    }
}

/// the main menu's: who, the weapon set, the skills
pub(super) type Main = (usize, usize, [Option<Skill>; 3]);

pub(super) struct Person {
    texts: Texts,
    glide: Fade,
    /// the last one while it's up, held as it was while it closes
    view: Option<View>,
    lit: Lit,
    painted: Option<Instant>,
    pages: Screens<Page>,
    /// who stands on the right; locked: only an outline
    people: Screens<(usize, bool)>,
    weapons: Screens<usize>,
    skills: Screens<[Option<Skill>; 3]>,
    /// the portraits, 0 or 8 the first
    sides: Screens<usize>,
    feet: Screens<Foot>,
    /// the set focused in the list
    sets: Screens<usize>,
    details: Screens<Option<Details>>,
    profile: Fade,
    messages: Screens<Message>,
    dim: Fade,
    bars: Screens<Bar>,
    labels: [Place; 2],
    log: bool,
}

impl Person {
    pub(super) fn new(messages: &HashMap<String, String>) -> Person {
        Person {
            texts: Texts::new(messages),
            glide: Fade::over(GLIDE),
            view: None,
            lit: Lit { people: [0.0; 16], sets: [0.0; 9], bought: [0.0; 9], free: [0.0; 30] },
            painted: None,
            pages: Screens::default(),
            people: Screens::default(),
            weapons: Screens::default(),
            skills: Screens::default(),
            sides: Screens::default(),
            feet: Screens::default(),
            sets: Screens::default(),
            details: Screens::default(),
            profile: Fade::default(),
            messages: Screens::default(),
            dim: Fade::default(),
            bars: Screens::default(),
            labels: [[0.0; 4]; 2],
            log: std::env::var_os("REM3D_MENU_DUMP").is_some_and(|path| !path.is_empty()),
        }
    }

    /// on: the game is in it, or on its way there; main: what the main menu shows
    pub(super) fn update(&mut self, now: Instant, on: bool, main: Main, art: &mut Art, canvas: &Canvas, mouse: Mouse) {
        let was = self.open(now);
        self.glide.set(now, on);
        if !on {
            if self.open(now) == 0.0 {
                self.view = None;
            } else {
                // back to what the main menu shows as it closes
                self.stands(now, main, false, art, false);
                self.profile.set(now, false);
                self.dim.set(now, false);
                self.messages.hide(now);
                self.bars.show(now, Bar::List as u32, Bar::List, false);
            }
            return;
        }
        let view = View::read();
        if self.log && self.view != Some(view) {
            eprintln!("[rem3d person] {view:?}");
        }
        let fresh = self.view.is_none() || was == 0.0;
        self.follow(now, view, fresh, art);
        // while it still opens the mouse is over the main menu's buttons
        if self.open(now) < 1.0 {
            return;
        }
        let (layout, own) = Layout::new(canvas);
        let at = mouse.at.map(|at| own.unit(canvas.pos(at.x, at.y)));
        if view.busy {
            self.answer(&view, &layout, at, mouse);
            return;
        }
        let over = at.and_then(|at| spot(&view, &Places { layout }, &self.labels, at));
        if let Some(ask) = request(&view, over, mouse) {
            zakuro::set_frontend_value(SLOT_ASK, ask);
        }
    }

    /// the mouse on a message: its Yes and No, or a click anywhere where there's nothing to choose
    fn answer(&self, view: &View, layout: &Layout, at: Option<Pos2>, mouse: Mouse) {
        let Some(message) = view.message else { return };
        let Some(yes) = message.yes else {
            if mouse.click && !message.waits {
                zakuro::set_frontend_value(super::SLOT_NOTICE_CLOSE, 1);
            }
            return;
        };
        let buttons = draw::question_buttons(layout, self.texts.message(&message).len());
        // Yes is the first
        let Some(to) = at.and_then(|at| buttons.iter().position(|&button| within(button, at))).map(|i| i == 0) else { return };
        if mouse.click {
            zakuro::set_frontend_value(SLOT_ANSWER, 1 + to as u32 | super::PRESS_A << 8);
        } else if mouse.moved && to != yes {
            zakuro::set_frontend_value(SLOT_ANSWER, 1 + to as u32);
        }
    }

    /// who stands there, w/ what: once its pictures are made
    fn stands(&mut self, now: Instant, (who, set, skills): Main, locked: bool, art: &mut Art, fresh: bool) {
        let key = skills.iter().fold(0, |key, skill| key << 8 | skill.map_or(0xFF, |skill| skill.id as u32 | (skill.level as u32) << 5));
        put(&mut self.skills, now, key, skills, fresh);
        if art.person_ready(who) || fresh {
            put(&mut self.people, now, who as u32 | (locked as u32) << 4, (who, locked), fresh);
        }
        if art.weapons_ready(set) || fresh {
            put(&mut self.weapons, now, set as u32, set, fresh);
        }
    }

    /// what's drawn follows what the game shows; fresh: all of it there at once, under the glide
    fn follow(&mut self, now: Instant, view: View, fresh: bool, art: &mut Art) {
        let passed = self.painted.replace(now).map_or(0.0, |at| (now - at).as_secs_f32() / LIGHT.as_secs_f32());
        let lit = Lit::of(&view);
        if fresh {
            self.lit = lit;
            (self.profile, self.dim) = (Fade::default(), Fade::default());
            self.messages = Screens::default();
        }
        self.lit.follow(&lit, passed);
        let who = view.who as usize;
        self.stands(now, (who, view.set_used as usize, view.slots), !view.unlocked(who), art, fresh);
        let page = if view.page == Page::Skills { Page::Slots } else { view.page };
        put(&mut self.pages, now, page as u32, page, fresh);
        put(&mut self.sides, now, view.side() as u32, view.side(), fresh);
        let foot = if view.all_locked() { Foot::Locked } else { Foot::Panels };
        put(&mut self.feet, now, foot as u32, foot, fresh);
        let set = if view.set_open(view.set as usize) { view.set as usize } else { UNBOUGHT };
        if art.weapons_ready(set) || fresh {
            put(&mut self.sets, now, set as u32, set, fresh);
        }
        let details = view.details();
        put(&mut self.details, now, details.map_or(99, |details| details.id as u32), details, fresh);
        self.profile.set(now, view.profile);
        self.dim.set(now, view.busy);
        match view.message {
            Some(message) => self.messages.show(now, message.number, message, false),
            None => self.messages.hide(now),
        }
        let bar = match view.message {
            Some(Message { yes: Some(_), .. }) => Bar::List,
            Some(Message { waits: false, number: NO_COINS | CANT_ACCESS | SAVES_FIRST..=SAVES_LAST, .. }) => Bar::Ok,
            Some(Message { waits: false, .. }) => Bar::Back,
            _ if view.busy => Bar::None,
            _ if view.profile => Bar::Profile,
            _ if view.page == Page::People && view.all_locked() => Bar::Locked,
            _ => Bar::List,
        };
        put(&mut self.bars, now, bar as u32, bar, fresh);
        self.view = Some(view);
    }

    /// how far open it is, 0 the main menu alone, 1 this alone
    pub(super) fn open(&self, now: Instant) -> f32 {
        let t = self.glide.opacity(now);
        t * t * (3.0 - 2.0 * t)
    }

    pub(super) fn actions(&mut self, now: Instant, scheme: Scheme) -> Vec<(Vec<(Prompt, &str)>, f32)> {
        let layers = self.bars.layers(now);
        layers
            .into_iter()
            .filter(|&(bar, _)| bar != Bar::None)
            .map(|(bar, opacity)| {
                let mut actions: Vec<(Prompt, &str)> = super::super::actions(super::super::VIEW_LIST, scheme);
                if bar == Bar::Ok {
                    return (super::saves::ok(scheme), opacity);
                }
                if bar != Bar::List {
                    actions.drain(..actions.len() - 1);
                }
                match bar {
                    Bar::Profile => actions.insert(0, (prompt("X", scheme), &self.texts.profile)),
                    Bar::Locked => actions.insert(0, (prompt("Y", scheme), &self.texts.costume)),
                    _ => {}
                }
                (actions, opacity)
            })
            .collect()
    }

    /// all of it but the backdrop and the actions bar; scene: the main menu's
    pub(super) fn paint(&mut self, canvas: &Canvas, scene: &Scene, art: &mut Art, now: Instant, scheme: Scheme) {
        let Some(view) = self.view else { return };
        let ctx = canvas.painter.ctx().clone();
        let (open, layout, textures) = (self.open(now), scene.layout, scene.textures);
        let (places, lists) = (Places { layout }, art.lists(&ctx));

        // the character doesn't move
        scene.side(canvas, scene.heat[super::Button::Character as usize] * (1.0 - open));
        let people = self.people.layers(now);
        for &((who, locked), opacity) in &people {
            let tint = if locked { Color32::BLACK } else { Color32::WHITE };
            scene.person(&canvas.faded(opacity), &art.person(&ctx, who), who, tint);
        }
        scene.foot(canvas);
        for &((who, locked), opacity) in &people {
            if !locked {
                let y = 800.0 + layout.y + 146.0 * open;
                canvas.faded(opacity).say(&textures.eng, &self.texts.name(who), 1010.0 + layout.x, y, 4.0, rgba(WHITE, 1.0));
            }
        }
        if open < 1.0 {
            scene.character_title(&canvas.faded(1.0 - open));
            scene.foot_line(&canvas.faded(1.0 - open));
        }
        if open < 0.5 {
            canvas.faded(1.0 - 2.0 * open).selection(&layout.panel(super::Button::Character));
        }

        for (page, opacity) in self.pages.layers(now) {
            let canvas = canvas.faded(opacity);
            match page {
                Page::People => self.people_page(&canvas, scene, &lists, art, &view, now, scheme),
                Page::Sets => self.sets_page(&canvas, textures, &places, &lists, art, &view, now),
                Page::Slots | Page::Skills => self.skills_page(&canvas, textures, &places, &lists, &view, now),
            }
        }

        // the top bar, the options screen's, slides in
        let mut bar = canvas.clone();
        bar.origin.y -= 140.0 * (1.0 - open) * bar.k;
        bar.part3(&textures.option, GREY_BUTTON, 8.0, -6.0, -8.0, layout.w + 12.0, 128.0);
        bar.fill(0.0, 118.0, layout.w, PT, rgba(ACCENT, 0.55));
        bar.text(&textures.opt, &self.texts.title, layout.w / 2.0, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);

        let dim = self.dim.opacity(now);
        if dim > 0.0 {
            canvas.painter.rect_filled(ctx.content_rect(), 0.0, rgba(BLACK, 0.62 * dim));
        }
        for (message, opacity) in self.messages.layers(now) {
            let (canvas, lines) = (canvas.faded(opacity), self.texts.message(&message));
            match message.yes {
                Some(yes) => draw::question(&canvas, &layout, textures, &lines, [0, 1].map(|i| self.texts.answers[i].as_str()), yes),
                None => draw::message(&canvas, &layout, textures, &lines),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn people_page(&mut self, canvas: &Canvas, scene: &Scene, lists: &Lists, art: &mut Art, view: &View, now: Instant, scheme: Scheme) {
        let (open, textures, places) = (self.open(now), scene.textures, Places { layout: scene.layout });
        // the portraits slide in
        let tiles = canvas.faded(open).moved(-340.0 * (1.0 - open));
        for (side, opacity) in self.sides.layers(now) {
            let tiles = tiles.faded(opacity);
            for i in 0..8 {
                let (who, place) = (side + i, places.person(i));
                let (unlocked, lit) = (view.unlocked(who), self.lit.people[who]);
                portrait(&tiles, lists, unlocked.then_some(who), place, if unlocked { lit } else { 0.0 });
                if who == view.used as usize {
                    in_use(&tiles, place, 1.0 - lit);
                }
                if unlocked && view.new >> who & 1 != 0 {
                    new_mark(&tiles, &textures.opt, place);
                }
            }
            if side == view.side() && view.unlocked(view.who as usize) {
                tiles.selection(&corners(places.person(view.who as usize & 7)));
            }
        }
        for (foot, opacity) in self.feet.layers(now) {
            let canvas = canvas.faded(opacity);
            // what comes w/ the panels does late, clear of the main menu's
            let late = canvas.faded((open * 2.0 - 1.0).max(0.0));
            match foot {
                Foot::Panels => self.panels(&canvas, &late, scene, &places, lists, art, now, scheme),
                Foot::Locked => {
                    let [y, h] = places.locked_panel();
                    panel(&canvas.faded(open), &places.layout.beside_line(y, h, 22.0));
                    late.say(&textures.opt, &self.texts.costume, 92.0, y + 50.0, 3.0, rgba(ACCENT_HI, 1.0));
                }
            }
        }
        let profile = self.profile.opacity(now);
        if profile > 0.0 {
            self.draw_profile(&canvas.faded(profile * open), textures, &places, view.who as usize);
        }
    }

    /// the labels, the weapons and the skills
    #[allow(clippy::too_many_arguments)]
    fn panels(&mut self, canvas: &Canvas, late: &Canvas, scene: &Scene, places: &Places, lists: &Lists, art: &mut Art, now: Instant, scheme: Scheme) {
        let (open, textures) = (self.open(now), scene.textures);
        let ctx = canvas.painter.ctx().clone();
        let white = rgba(WHITE, 1.0);
        let (mut x, y) = (60.0, places.labels());
        for (i, (button, label)) in [("Y", &self.texts.costume), ("X", &self.texts.profile)].into_iter().enumerate() {
            let from = x;
            x += late.prompt_any(textures, &prompt(button, scheme), x, y) + 10.0;
            x += late.say(&textures.eng, label, x, y + 1.0, 2.5, white);
            self.labels[i] = [from, y, x - from, 42.0];
            x += 44.0;
        }
        for ([y, h], label, button) in [(places.weapon_panel(), &self.texts.weapon, "L"), (places.skill_panel(), &self.texts.skill, "R")] {
            panel(&canvas.faded(open), &places.layout.beside_line(y, h, 22.0));
            let w = late.say(&textures.opt, label, 92.0, y + 18.0, 2.5, rgba(ACCENT_HI, 1.0));
            late.prompt_any(textures, &prompt(button, scheme), 92.0 + w + 18.0, y + 18.0);
        }
        // from the character's foot
        let between = |from: [f32; 3], to: [f32; 3]| [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * open);
        let weapon = |i: usize| between(scene.foot_weapon(i), places.weapon(i));
        for i in 0..3 {
            let [x, y, size] = weapon(i);
            canvas.weapon(&lists.plate, None, i, [x, y], size);
        }
        for (set, opacity) in self.weapons.layers(now) {
            let (sheet, names) = (art.weapons(&ctx, set), self.texts.weapons(set));
            let (canvas, late) = (canvas.faded(opacity), late.faded(opacity));
            for (i, name) in names.iter().enumerate() {
                let [x, y, size] = weapon(i);
                canvas.icon_only(&sheet, i, [x, y], size);
                let Some(name) = name else { continue };
                let ((kind, model), mut y) = (in_two(name), y + size + 4.0);
                if let Some(kind) = kind {
                    late.say(&textures.eng, kind, x, y, 2.0, rgba(SOFT, 1.0));
                    y += 35.0;
                }
                late.say(&textures.eng, model, x, y, 2.0, white);
            }
        }
        for (skills, opacity) in self.skills.layers(now) {
            let (canvas, late) = (canvas.faded(opacity), late.faded(opacity));
            for (i, skill) in skills.iter().enumerate() {
                let [x, y, size] = between(scene.foot_skill(i), places.slotted(i));
                canvas.skill(&lists.skills, *skill, [x, y], size);
                let Some(skill) = skill else { continue };
                let (lines, scale) = skill_lines(&self.texts.skill_name(skill.id), |text| textures.eng.font.width(text));
                let step = 17.5 * scale;
                let top = y + (size - lines.len() as f32 * step) / 2.0;
                for (j, line) in lines.iter().enumerate() {
                    late.say(&textures.eng, line, x + size + 12.0, top + j as f32 * step, scale, white);
                }
            }
        }
    }

    fn draw_profile(&self, canvas: &Canvas, textures: &Textures, places: &Places, who: usize) {
        let [y, h] = places.profile_panel();
        let (points, font) = (places.layout.beside_line(y, h, 22.0), &textures.eng);
        let fill = rgba([8, 4, 1], 0.96);
        canvas.shade(&points, &[(y, fill), (y + h, fill)], None);
        canvas.outline(&points, 4.0, rgba(ACCENT, 0.9));
        let (facts, wide) = (self.texts.facts(who), PROFILE_W + places.apart());
        let (scale, gap) = facts_fit(&facts, wide, |text| font.font.width(text));
        let mut x = 92.0;
        for fact in &facts {
            x += canvas.say(font, fact, x, y + 30.0 + (2.5 - scale) * 8.0, scale, rgba(ACCENT_HI, 1.0)) + gap;
        }
        canvas.fill(92.0, y + 84.0, wide, 3.0, rgba(ACCENT, 0.5));
        let text = self.texts.one(&format!("cha_profile_{}{}", who / 8, who % 8));
        for (i, line) in wrap(&text, wide, |text| font.font.width(text) * 2.5).iter().enumerate() {
            canvas.say(font, line, 92.0, y + 114.0 + i as f32 * 62.0, 2.5, rgba(WHITE, 1.0));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sets_page(&mut self, canvas: &Canvas, textures: &Textures, places: &Places, lists: &Lists, art: &mut Art, view: &View, now: Instant) {
        let ctx = canvas.painter.ctx().clone();
        for i in 0..9 {
            let (place, lit, bought) = (places.set(i), self.lit.sets[i], self.lit.bought[i]);
            // one to buy is a bright "?", which its owner replaces
            if bought < 1.0 {
                portrait(&canvas.faded(1.0 - bought), lists, view.set_stands(i).then_some(art::UNKNOWN), place, lit);
            }
            if bought > 0.0 {
                portrait(&canvas.faded(bought), lists, Some(if i == 8 { art::SPECIAL } else { i }), place, lit);
            }
            if i == view.set_used as usize {
                in_use(canvas, place, 1.0 - lit);
            }
            if view.set_stands(i) && view.new_sets >> i & 1 != 0 {
                new_mark(canvas, &textures.opt, place);
            }
        }
        canvas.say(&textures.opt, &self.texts.weapon, 730.0, 180.0, 3.0, rgba(ACCENT_HI, 1.0));
        super::coin::counter(canvas, textures, view.coins, [730.0, 239.0]);
        let [y, h] = places.set_panel();
        panel(canvas, &places.layout.beside_line(y, h, 26.0));
        let row = |i: usize| y + 16.0 + places.low(0.2) + i as f32 * (124.0 + places.low(0.1));
        for i in 0..3 {
            canvas.weapon(&lists.plate, None, i, [84.0, row(i)], 118.0);
            canvas.weapon(&lists.plate, None, i, [290.0, row(i)], 118.0);
        }
        for (set, opacity) in self.weapons.layers(now) {
            let sheet = art.weapons(&ctx, set);
            (0..3).for_each(|i| canvas.faded(opacity).icon_only(&sheet, i, [84.0, row(i)], 118.0));
        }
        for (set, opacity) in self.sets.layers(now) {
            let (sheet, canvas) = (art.weapons(&ctx, set), canvas.faded(opacity));
            let names = if set == UNBOUGHT { [0; 3].map(|_| Some("?".to_owned())) } else { self.texts.weapons(set) };
            for (i, name) in names.iter().enumerate() {
                canvas.icon_only(&sheet, i, [290.0, row(i)], 118.0);
                if let Some(name) = name {
                    canvas.say(&textures.eng, name, 430.0, row(i) + 32.0, 2.5, rgba(WHITE, 1.0));
                }
            }
        }
        // the arrow, its halves by themselves: they're convex
        let middle = row(1) + 59.0;
        for side in [-1.0, 1.0] {
            let half = [[222.0, 80.0], [270.0, 0.0], [250.0, 0.0], [222.0, 50.0]].map(|[x, y]| [x, middle + y * side]);
            canvas.shape(&half, rgba(ACCENT, 1.0));
        }
        if view.page == Page::Sets && view.set_stands(view.set as usize) {
            canvas.selection(&corners(places.set(view.set as usize)));
        }
    }

    fn skills_page(&mut self, canvas: &Canvas, textures: &Textures, places: &Places, lists: &Lists, view: &View, now: Instant) {
        canvas.say(&textures.opt, &self.texts.skill, 60.0, 176.0, 2.5, rgba(ACCENT_HI, 1.0));
        for (skills, opacity) in self.skills.layers(now) {
            for (i, skill) in skills.iter().enumerate() {
                let [x, y, size, _] = places.slot(i);
                canvas.faded(opacity).skill(&lists.skills, *skill, [x, y], size);
            }
        }
        let [_, top, _, h] = places.slot(1);
        let middle = top + h / 2.0;
        canvas.shape(&[[188.0, middle - 22.0], [212.0, middle], [188.0, middle + 22.0]], rgba(ACCENT, 1.0));
        for i in 0..30 {
            let place @ [x, y, size, _] = places.skill(i);
            if !view.skill_owned(i) {
                canvas.faded(0.7).skill_unknown(&lists.skills, [x, y], size);
                continue;
            }
            let skill = Skill { id: i as u8, level: view.level(i), owned: true };
            canvas.faded(0.45 + 0.55 * self.lit.free[i]).skill(&lists.skills, Some(skill), [x, y], size);
            if view.new_skills >> i & 1 != 0 {
                new_mark(canvas, &textures.opt, place);
            }
        }
        let [y, h] = places.details_panel();
        panel(canvas, &places.layout.beside_line(y, h, 26.0));
        for (details, opacity) in self.details.layers(now) {
            let canvas = canvas.faded(opacity);
            let Some(details) = details else {
                canvas.say(&textures.eng, "-", 92.0, y + 22.0, 4.0, rgba(WHITE, 1.0));
                continue;
            };
            let (name, level) = (self.texts.skill_name(details.id), self.texts.level(&details));
            let width = textures.opt.font.width(&level);
            let [large, small] = heading_fit(textures.eng.font.width(&name), width);
            canvas.say(&textures.eng, &name, 92.0, y + 54.0 - large * 8.0, large, rgba(WHITE, 1.0));
            let right = 92.0 + DETAILS_W + places.apart();
            canvas.say(&textures.opt, &level, right - width * small, y + 54.0 - small * 8.0, small, rgba(ACCENT_HI, 1.0));
            canvas.fill(92.0, y + 100.0, DETAILS_W + places.apart(), 3.0, rgba(ACCENT, 0.5));
            let (lines, scale, step) = effect_lines(&self.texts.effects(&details), |text| textures.eng.font.width(text));
            for (i, (line, third)) in lines.iter().enumerate() {
                canvas.say(&textures.eng, line, 92.0, y + 122.0 + i as f32 * step, scale, rgba(if *third { SOFT } else { WHITE }, 1.0));
            }
        }
        let [x, y, w, h] = places.slot(view.slot as usize);
        match view.page {
            Page::Slots => canvas.selection(&corners([x, y, w, h])),
            Page::Skills => {
                canvas.painter.rect_stroke(canvas.rect(x - 5.0, y - 5.0, w + 10.0, h + 10.0), 14.0 * canvas.k, Stroke::new(4.0 * canvas.k, rgba(IN_USE, 1.0)), StrokeKind::Inside);
                if let Some(skill) = view.skill {
                    canvas.selection(&corners(places.skill(skill as usize)));
                }
            }
            _ => {}
        }
    }
}

/// the room for a skill's name beside it, and for the profile
const SKILL_NAME_W: f32 = 174.0;

/// a skill's name beside its picture: its lines, and their scale, smaller when one of its words is
/// wider than the room ("Thunderbolt")
fn skill_lines(name: &str, width: impl Fn(&str) -> f32) -> (Vec<String>, f32) {
    let widest = name.split_whitespace().map(&width).fold(0.0, f32::max);
    let scale = if widest * 2.0 > SKILL_NAME_W { SKILL_NAME_W / widest } else { 2.0 };
    (wrap(name, SKILL_NAME_W, |text| width(text) * scale), scale)
}
const PROFILE_W: f32 = 820.0;

/// the next of a kind of layer, or the only one at once
pub(super) fn put<S: Clone>(screens: &mut Screens<S>, now: Instant, key: u32, shows: S, fresh: bool) {
    if fresh {
        screens.put(now, key, shows);
    } else {
        screens.show(now, key, shows, false);
    }
}

/// the prompt of one of the console's X, Y, L and R: the controller's button it's on, or the key it
/// always has in this menu (zakuro's MENU_LETTERS)
pub(super) fn prompt(button: &'static str, scheme: Scheme) -> Prompt {
    if scheme == Scheme::Controller {
        return Prompt::Button(super::super::menu_letter(button));
    }
    let key = match button {
        "X" => "Q",
        "Y" => "F",
        "L" => "Z",
        _ => "C",
    };
    Prompt::Key(key.into())
}

fn panel(canvas: &Canvas, points: &[Point]) {
    let (top, bottom) = (points[0][1], points[4][1]);
    canvas.shade(points, &[(top, rgba([34, 17, 9], 0.88)), (bottom, rgba([12, 6, 3], 0.92))], None);
    canvas.outline(points, 3.0, rgba(ACCENT, 0.38));
}

/// the tiles' rounded corners, top left and bottom right
fn rounded(canvas: &Canvas) -> CornerRadius {
    let r = (18.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
    CornerRadius { nw: r, ne: 0, sw: 0, se: r }
}

/// a portrait, lit; none: the "?" in grey, faint
fn portrait(canvas: &Canvas, lists: &Lists, who: Option<usize>, [x, y, w, h]: Place, lit: f32) {
    if let Some(who) = who {
        if lit > 0.0 {
            canvas.painter.rect_filled(canvas.rect(x, y, w, h), rounded(canvas), rgba(ACCENT, 0.55 * lit));
        }
        canvas.part(&lists.tiles, art::tile(who), x, y, w, h, Color32::WHITE);
        return;
    }
    let [tw, th] = size(&lists.locked).map(|v| v as f32);
    canvas.faded(0.34).part(&lists.locked, [0.0, 0.0, tw, th], x, y, w, h, Color32::WHITE);
}

/// the yellow edge of the one in use
fn in_use(canvas: &Canvas, [x, y, w, h]: Place, opacity: f32) {
    if opacity > 0.0 {
        let stroke = Stroke::new(4.0 * canvas.k, rgba(IN_USE, opacity));
        canvas.painter.rect_stroke(canvas.rect(x, y, w, h), rounded(canvas), stroke, StrokeKind::Inside);
    }
}

/// the game's mark on what wasn't there the last time
fn new_mark(canvas: &Canvas, font: &FontTex, [x, y, w, _]: Place) {
    let wide = font.font.width("NEW") * 1.5 + 10.0;
    let (x, y) = (x + w - wide - 4.0, y + 4.0);
    canvas.fill(x, y, wide, 28.0, rgba(BLACK, 0.72));
    canvas.say(font, "NEW", x + 5.0, y + 2.0, 1.5, rgba(ACCENT_HI, 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jill in use and focused, 4 characters, set 1 hers, 4 to buy, Medic LV.3 in a slot
    fn view() -> View {
        let state = 1 | 1 << 4 | 1 << 12 | 31 << 20;
        View::unpack([state, 0x021B, 1 << 1 | 1 << (9 + 4) | 1 << 27, 0x1F1FC0, 0b111, 1 << 2], [0b01_00_10, 0], [0, 0], 0)
    }

    fn mouse(click: bool) -> Mouse {
        Mouse { click, moved: !click, ..Mouse::default() }
    }

    #[test]
    fn unpacks_what_the_game_hands_over() {
        let view = view();
        assert_eq!((view.who, view.used, view.page, view.skill), (1, 1, Page::People, None));
        assert!(view.unlocked(0) && !view.unlocked(2) && view.unlocked(9) && !view.all_locked());
        assert!(view.set_open(1) && !view.set_open(4) && view.set_stands(4) && !view.set_stands(0));
        assert_eq!((view.set, view.set_used), (1, 1));
        assert_eq!([0, 1, 2].map(|skill| view.level(skill)), [3, 1, 2]);
        assert!(view.equipped(0) && !view.equipped(1));
        assert_eq!((view.message, view.busy), (None, false));
        let asks = View::unpack([0; 6], [0; 2], [0; 2], 0xF4 | 0x10000 | 10 << 20).message.expect("a question");
        assert_eq!(asks, Message { number: 0xF4, yes: Some(false), waits: false, coins: 10 });
        assert!(View::unpack([0; 6], [0; 2], [0; 2], 0x80000).busy, "the next one is coming");
    }

    #[test]
    fn the_mouse_skips_locked_ones() {
        let mut view = view();
        let at = |page: Page, i: u32, press: u32| Some((i + 1) | (page as u32 + 1) << 8 | press << 16);
        assert_eq!(request(&view, Some(Spot::Person(0)), mouse(false)), at(Page::People, 0, 0));
        assert_eq!(request(&view, Some(Spot::Person(0)), mouse(true)), at(Page::People, 0, 1));
        assert_eq!(request(&view, Some(Spot::Person(2)), mouse(true)), None, "locked");
        assert_eq!(request(&view, Some(Spot::Person(1)), mouse(false)), None, "there already");
        assert_eq!(request(&view, Some(Spot::Weapons), mouse(true)), Some(PRESS_WEAPON << 16));
        view.profile = true;
        assert_eq!(request(&view, Some(Spot::Weapons), mouse(true)), None, "the profile is over it");
        assert_eq!(request(&view, Some(Spot::Person(0)), mouse(true)), None);
        assert_eq!(request(&view, Some(Spot::Profile), mouse(true)), Some(PRESS_PROFILE << 16));
        (view.profile, view.page) = (false, Page::Skills);
        assert_eq!(request(&view, Some(Spot::Slot(2)), mouse(true)), at(Page::Slots, 2, 1));
        assert_eq!(request(&view, Some(Spot::Slot(2)), mouse(false)), None);
        assert_eq!(request(&view, Some(Spot::Skill(9)), mouse(true)), None, "not found yet");
    }

    #[test]
    fn it_all_stays_left_of_the_line_and_apart() {
        for (w, h) in [(1920.0, 1080.0), (1920.0, 1200.0), (2520.0, 1080.0)] {
            let layout = Layout::sized(w, h);
            let places = Places { layout };
            let left = |[x, y, w, h]: Place| {
                let edge = layout.beside_line(y, h, 22.0);
                assert!(x + w <= edge[1][0].min(edge[2][0]), "{:?} is over the line", [x, y, w, h]);
            };
            (0..8).for_each(|i| left(places.person(i)));
            (0..9).for_each(|i| left(places.set(i)));
            (0..30).for_each(|i| left(places.skill(i)));
            let foot = |[_, y, _, h]: Place| y + h;
            assert!(foot(places.person(7)) + 8.0 < places.labels());
            assert!(places.labels() + 42.0 < places.weapon_panel()[0]);
            assert!(places.weapon_panel().iter().sum::<f32>() < places.skill_panel()[0]);
            assert!(foot(places.set(8)) < places.set_panel()[0]);
            assert!(foot(places.skill(29)) < places.details_panel()[0] && foot(places.slot(2)) < places.details_panel()[0]);
            for [y, height] in [places.skill_panel(), places.set_panel(), places.details_panel(), places.profile_panel()] {
                assert!(y + height <= layout.h - 70.0, "clear of the actions bar");
            }
        }
    }

    #[test]
    fn weapon_names_part() {
        assert_eq!(in_two("Handgun / M92F"), (Some("Handgun"), "M92F"));
        assert_eq!(in_two("G. Launcher (2-Way)"), (Some("G. Launcher"), "(2-Way)"));
        assert_eq!(in_two("Bow & Arrow"), (None, "Bow & Arrow"));
    }

    #[test]
    fn lines_wrap_at_words() {
        let width = |text: &str| text.chars().count() as f32;
        assert_eq!(wrap("one two  three four", 9.0, width), ["one two", "three", "four"]);
        let (lines, scale, _) = effect_lines(&["Reduce damage.".into()], |text| width(text) * 8.0);
        assert_eq!((lines, scale), (vec![("Reduce damage.".to_owned(), false)], 3.0));
        assert_eq!(facts_fit(&["Blood Type: O".into(), "Height: 6'1".into()], 820.0, |text| width(text) * 8.0).0, 2.5);
    }

    /// every one of the game's texts has room, when its files are here
    #[test]
    fn the_games_texts_fit() {
        let Some(romfs) = crate::assets::romfs() else { return };
        let Ok(messages) = crate::assets::messages(&romfs.join("msg_merce/MER_MSG_eng.gmd")) else { return };
        let font = |name: &str| crate::assets::Font::read(&romfs.join(format!("id_merce/00_font/{name}.gfd"))).expect("a font");
        let (texts, eng, opt) = (Texts::new(&messages), font("Font_eng"), font("OpticalA"));
        let (eng, opt) = (|text: &str| eng.width(text), |text: &str| opt.width(text));
        for who in 0..16 {
            let facts = texts.facts(who);
            let (scale, gap) = facts_fit(&facts, PROFILE_W, eng);
            assert!(facts.iter().map(|fact| eng(fact) * scale).sum::<f32>() + gap * 2.0 <= PROFILE_W, "{facts:?}");
            let profile = texts.one(&format!("cha_profile_{}{}", who / 8, who % 8));
            assert!(wrap(&profile, PROFILE_W, |text| eng(text) * 2.5).len() <= 5, "{profile}");
        }
        for set in 0..9 {
            for name in texts.weapons(set).iter().flatten() {
                let (kind, model) = in_two(name);
                assert!(kind.into_iter().chain([model]).all(|part| eng(part) * 2.0 <= 270.0), "{name}");
                assert!(eng(name) * 2.5 <= 460.0, "{name}");
            }
        }
        for number in (0xF1..=0xF7).chain([0x166, 0x170, 0x173, 0x2AC]) {
            let lines = texts.message(&Message { number, yes: None, waits: false, coins: 15 });
            assert!(lines.iter().all(|line| eng(line) * 3.0 <= 1060.0), "{lines:?}");
        }
        for id in 0..30 {
            for level in 1..=3 {
                let details = Details { id, level, points: [31999, 32000] };
                let (lines, scale, step) = effect_lines(&texts.effects(&details), eng);
                assert!(lines.len() as f32 * step <= 168.0, "{lines:?}");
                assert!(lines.iter().all(|(line, _)| eng(line) * scale <= DETAILS_W), "{lines:?}");
                let (name, says) = (eng(&texts.skill_name(id)), opt(&texts.level(&details)));
                let [large, small] = heading_fit(name, says);
                assert!(name * large + says * small + 24.0 <= DETAILS_W, "{}", texts.skill_name(id));
            }
            let (lines, scale) = skill_lines(&texts.skill_name(id), eng);
            assert!(lines.len() <= 3 && lines.iter().all(|line| eng(line) * scale <= SKILL_NAME_W), "{lines:?}");
            assert!((1.5..=2.0).contains(&scale), "{lines:?} at {scale}");
        }
    }
}
