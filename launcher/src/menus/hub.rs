//! The hub's main menu (approved design: screenshots/mock/m7/9_hub_measures.html; hub/draw.rs
//! draws it, hub/art.rs makes its pictures). The game's uGUI_MainMenuSub still runs it
//! (overrides/menus.c): it hands us its phase, the focused button and what the screen shows, and
//! we ask it for a button to focus and for A and B, so the game moves, sounds and chooses.
//!
//! MISSION SELECT (hub/select.rs), CHARACTER SELECT (hub/person.rs) and MEDAL (hub/medal.rs) are
//! ours too. DUO is the game's own, the touch screen popped up over the dimmed top one. Ours stays
//! up till a sub-screen has drawn and is back as soon as it starts to leave, so the game's old main
//! menu never shows between them.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use zakuro::{egui, Scheme};

use super::screens::Fade;
use super::{rgba, Canvas, Mouse, Textures, BLACK};

mod art;
mod coin;
mod draw;
mod inventory;
mod loading;
mod medal;
mod pause;
mod person;
mod results;
mod saves;
mod select;

use art::{Art, Pictures};
pub(in crate::menus) use draw::Layout;
use draw::{Heat, Scene};
use inventory::Inventory;
use loading::Loading;
use medal::Medals;
use pause::Pause;
use person::Person;
use results::Results;
use saves::Saves;
use select::Select;

// what overrides/menus.c hands over (hub_show), by zakuro slot
const SLOT_SHOWN: usize = 20;
const SLOT_STATE: usize = 21;
const SLOT_CHARACTER: usize = 22;
const SLOT_SKILLS: usize = 23;
const SLOT_MISSION: usize = 24;
const SLOT_RECORD: usize = 25;
const SLOT_SOLO: usize = 26;
const SLOT_DUO: usize = 27;
const SLOT_MOVES: usize = 28;
/// the level + 1 a message over it says was opened, 0 none (hub_notice_frame), and our ask to close it
const SLOT_NOTICE: usize = 43;
const SLOT_NOTICE_CLOSE: usize = 44;
// and what we ask (hub_input): button + 1; PRESS_* | (button + 1) << 8
const SLOT_FOCUS: usize = 30;
const SLOT_PRESS: usize = 31;
/// what goes to the game from every screen here, void once a save state is loaded
pub(super) const ASKS: [usize; 12] = [
    SLOT_FOCUS,
    SLOT_PRESS,
    SLOT_NOTICE_CLOSE,
    select::SLOT_ASK,
    person::SLOT_ASK,
    person::SLOT_ANSWER,
    medal::SLOT_ASK,
    medal::SLOT_PAGE,
    inventory::SLOT_ASK,
    pause::SLOT_ASK,
    saves::SLOT_ASK,
    results::SLOT_ASK,
];
const PRESS_A: u32 = 1;

/// how long the game may go without updating it before the title being up counts
const STALE: Duration = Duration::from_millis(500);
/// crossing over with one of the game's screens
const CROSS: Duration = Duration::from_millis(200);
/// the halves parting (START MISSION) or coming together
const PART: Duration = Duration::from_millis(350);
/// a button lighting up or going out
const LIGHT: Duration = Duration::from_millis(100);

/// the main menu's buttons (HUB_* in menus.c)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    Start = 0,
    Mission = 1,
    Character = 2,
    Duo = 3,
    Medal = 4,
}

const BUTTONS: [Button; 5] = [Button::Start, Button::Mission, Button::Character, Button::Duo, Button::Medal];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    None,
    /// coming up: shown, no input yet
    Opening,
    /// takes input
    Ready,
    /// a choice or Back plays out: held as it is, no input
    Leaving,
    /// MISSION SELECT, ours, is up or on its way
    Select,
    /// CHARACTER SELECT, the same
    Person,
    /// MEDAL, the same
    Medals,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Skill {
    /// 0-29, in the order of the skill_name_ messages (every third label)
    pub id: u8,
    /// 1-3
    pub level: u8,
    pub owned: bool,
}

impl Skill {
    /// three slots, a byte each (SLOT_HUB_SKILLS)
    fn unpack(skills: u32) -> [Option<Skill>; 3] {
        let [a, b, c, _] = skills.to_le_bytes();
        [a, b, c].map(|skill| (skill & 31 < 30).then_some(Skill { id: skill & 31, level: (skill >> 5 & 3) + 1, owned: skill >> 7 != 0 }))
    }
}

/// what the game's main menu shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct View {
    pub phase: Phase,
    /// None: Back was chosen
    pub focus: Option<Button>,
    /// it opens from a black screen (the title, a mission), not from a sub-screen
    pub from_black: bool,
    /// 0-7 Chris, Jill, Rebecca, Claire, HUNK, Barry, Krauser, Wesker
    pub character: u8,
    /// in the second outfit, which has a name of its own
    pub outfit: bool,
    /// 0-8, see WEAPON_SETS
    pub weapons: u8,
    pub skills: [Option<Skill>; 3],
    /// 0-5 (5: EX) and the number in it, from 0
    pub level: u8,
    pub number: u8,
    /// cleared with rank B or better, by anyone, SOLO or DUO
    pub star: bool,
    /// this character's, SOLO and DUO: 0 SS - 5 D
    pub ranks: [Option<u8>; 2],
    /// the best of all characters, SOLO and DUO, as MISSION SELECT shows
    pub scores: [u32; 2],
    pub medals: u8,
    pub medals_all: u8,
}

impl View {
    fn read() -> View {
        let [state, character, skills, mission, record] = [SLOT_STATE, SLOT_CHARACTER, SLOT_SKILLS, SLOT_MISSION, SLOT_RECORD].map(zakuro::frontend_value);
        View::unpack(state, character, skills, mission, record, [SLOT_SOLO, SLOT_DUO].map(zakuro::frontend_value))
    }

    fn unpack(state: u32, character: u32, skills: u32, mission: u32, record: u32, scores: [u32; 2]) -> View {
        let [rank_solo, rank_duo, medals, medals_all] = record.to_le_bytes();
        let [level, number, star, _] = mission.to_le_bytes();
        View {
            phase: match state & 0xFF {
                1 => Phase::Opening,
                2 => Phase::Ready,
                3 => Phase::Leaving,
                4 => Phase::Select,
                5 => Phase::Person,
                6 => Phase::Medals,
                _ => Phase::None,
            },
            focus: BUTTONS.get((state >> 8 & 0xFF) as usize).copied(),
            from_black: state >> 16 & 1 != 0,
            character: (character & 7) as u8,
            outfit: character >> 3 & 1 != 0,
            weapons: (character >> 8 & 0xFF) as u8,
            skills: Skill::unpack(skills),
            level,
            number,
            star: star != 0,
            ranks: [rank_solo, rank_duo].map(|rank| (rank < 6).then_some(rank)),
            scores,
            medals,
            medals_all,
        }
    }

    /// the mission's stage: its picture and its name
    fn stage(&self) -> usize {
        stage_of(self.level, self.number)
    }

    /// 0-15, the second outfits from 8 on
    fn person(&self) -> usize {
        self.character as usize + if self.outfit { 8 } else { 0 }
    }
}

/// each mission's stage (0x4BBC08): its stage_name_ message, and its picture
const STAGES: [&[u8]; 6] = [&[0, 1, 0], &[1, 0, 4], &[3, 2, 2, 1, 11], &[6, 3, 10, 0, 4], &[8, 2, 4, 5, 11], &[7, 2, 4, 9, 1, 11, 3, 5, 10]];
fn stage_of(level: u8, number: u8) -> usize {
    STAGES.get(level as usize).and_then(|stages| stages.get(number as usize)).map_or(0, |&stage| stage as usize)
}
const RANKS: [&str; 6] = ["SS", "S", "A", "B", "C", "D"];

/// the game's texts for a view
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Texts {
    character: String,
    /// LEVEL, and 2-2
    level: String,
    mission: String,
    stage: String,
    // the rest is always the same
    mission_select: String,
    character_select: String,
    start: String,
    duo: String,
    medal: String,
    unlocked: String,
    high_score: String,
    record_rank: String,
}

impl Texts {
    fn new(messages: &HashMap<String, String>, view: &View) -> Texts {
        let text = |label: &str| messages.get(label).map_or_else(|| label.to_owned(), |text| text.replace("\r\n", " ").replace('\n', " "));
        let name = text(&format!("mission_name_s_{}{}", view.level + 1, view.number + 1));
        let (level, mission) = name.rsplit_once(' ').unwrap_or(("", &name));
        Texts {
            character: text(&format!("chr_name_{}{}", view.outfit as u8, view.character)),
            level: level.to_owned(),
            mission: mission.to_owned(),
            stage: text(&format!("stage_name_{:02}", view.stage())),
            mission_select: text("mission_select"),
            character_select: text("character_select"),
            start: text("mission_start"),
            duo: text("duo"),
            medal: text("trophy"),
            unlocked: text("trophy_comp"),
            high_score: text("hight_score"),
            record_rank: text("r_rank"),
        }
    }
}

/// the game's presses, its repeats included, as it would have moved (SLOT_HUB_MOVES)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Up,
    Right,
    Down,
    Left,
}

/// DUO can't be chosen for now (the user, 2026-12-20): drawn dimmed, never focused by keys or the
/// mouse, never pressed; MISSION SELECT's SOLO / DUO switch is off too (select.rs, overrides/menus.c)
pub(super) const DUO_OFF: bool = true;

/// where a direction goes from a button: MISSION, START, then DUO and MEDAL on the left,
/// CHARACTER beside all of it on the right, left from it back to the one it was reached from.
/// W/ DUO off, down from START is MEDAL and left from MEDAL is nothing
fn beside(button: Button, way: Way, reached_from: Button) -> Option<Button> {
    use Button::*;
    if DUO_OFF {
        match (button, way) {
            (Start, Way::Down) => return Some(Medal),
            (Medal, Way::Left) => return None,
            _ => {}
        }
    }
    Some(match (button, way) {
        (Mission, Way::Down) => Start,
        (Start, Way::Up) => Mission,
        (Start, Way::Down) => Duo,
        (Duo | Medal, Way::Up) => Start,
        (Duo, Way::Right) => Medal,
        (Medal, Way::Left) => Duo,
        (Mission | Start | Medal, Way::Right) => Character,
        (Character, Way::Left) => reached_from,
        _ => return None,
    })
}

/// which of its ways in or out it's on, and since when
#[derive(Clone, Copy, Debug, PartialEq)]
enum Show {
    Hidden,
    /// in: the halves come together over black (from the title or a mission), or it fades in
    /// over the sub-screen it's back from
    In(Instant, bool),
    /// a choice or Back plays out: the halves part to black (START MISSION), it fades to black
    /// (Back, None), or it stays as it is till the sub-screen is up
    Leaving(Instant, Option<Button>),
    /// the game has moved on: what's left, black or all of it, fades out
    Out(Instant, bool),
}

/// a way's 0-1, slow at both ends
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// what of it to draw: opacities, and how far the halves are apart (0 together, 1 gone)
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// black under it all
    black: f32,
    menu: f32,
    apart: f32,
}

impl Show {
    fn look(self, now: Instant) -> Look {
        let part = |since: Instant, over: Duration| (now.saturating_duration_since(since).as_secs_f32() / over.as_secs_f32()).clamp(0.0, 1.0);
        match self {
            Show::Hidden => Look { black: 0.0, menu: 0.0, apart: 0.0 },
            Show::In(since, true) => Look { black: 1.0, menu: 1.0, apart: 1.0 - smooth(part(since, PART)) },
            Show::In(since, false) => Look { black: 0.0, menu: part(since, CROSS), apart: 0.0 },
            Show::Leaving(since, Some(Button::Start)) => Look { black: 1.0, menu: 1.0, apart: smooth(part(since, PART)) },
            Show::Leaving(since, None) => Look { black: 1.0, menu: 1.0 - part(since, CROSS), apart: 0.0 },
            Show::Leaving(..) => Look { black: 0.0, menu: 1.0, apart: 0.0 },
            Show::Out(since, true) => Look { black: 1.0 - part(since, CROSS), menu: 0.0, apart: 0.0 },
            Show::Out(since, false) => Look { black: 0.0, menu: 1.0 - part(since, CROSS), apart: 0.0 },
        }
    }
}

pub(super) struct HubMenu {
    messages: HashMap<String, String>,
    art: Art,
    select: Select,
    person: Person,
    medals: Medals,
    /// the inventory grid on Tab in a mission, and the mission's help prompt
    inventory: Inventory,
    /// the loading screen, and what the save says
    loading: Loading,
    saves: Saves,
    /// the mission's pause and "Continue?"
    pause: Pause,
    /// a mission's results, and the medals won
    results: Results,
    /// the message that a level was opened, and which, held while it fades out
    notice: Fade,
    notice_level: usize,
    pictures: Option<(usize, usize, usize, Pictures)>,
    shown_mark: u32,
    shown_at: Option<Instant>,
    /// the title's mark when the game last updated the hub: moving on since, the title is up
    title_mark: u32,
    moves: u32,
    show: Show,
    /// the last view it showed, held while it goes, and its texts
    view: Option<View>,
    texts: Texts,
    focus: Button,
    /// where CHARACTER SELECT was reached from
    reached_from: Button,
    heat: Heat,
    painted: Option<Instant>,
    /// REM3D_MENU_DUMP: each change goes to stderr
    log: bool,
    logged: Option<View>,
}

impl HubMenu {
    pub(super) fn load(romfs: &Path, messages: HashMap<String, String>) -> Result<HubMenu, String> {
        Ok(HubMenu {
            select: Select::new(&messages),
            person: Person::new(&messages),
            medals: Medals::new(&messages),
            inventory: Inventory::new(),
            loading: Loading::new(&messages),
            saves: Saves::new(&messages),
            pause: Pause::new(&messages),
            results: Results::new(&messages),
            notice: Fade::default(),
            notice_level: 0,
            messages,
            art: Art::load(romfs)?,
            pictures: None,
            shown_mark: 0,
            shown_at: None,
            title_mark: 0,
            moves: 0,
            show: Show::Hidden,
            view: None,
            texts: Texts::default(),
            focus: Button::Start,
            reached_from: Button::Start,
            heat: [0.0; 5],
            painted: None,
            log: std::env::var_os("REM3D_MENU_DUMP").is_some_and(|path| !path.is_empty()),
            logged: None,
        })
    }

    /// a save state was loaded: every screen as at the start, but for the pictures
    pub(super) fn start_over(&mut self) {
        let messages = &self.messages;
        self.select = Select::new(messages);
        self.person = Person::new(messages);
        self.medals = Medals::new(messages);
        self.inventory = Inventory::start_over();
        self.loading = Loading::new(messages);
        self.saves = Saves::new(messages);
        self.pause = Pause::new(messages);
        self.results = Results::new(messages);
        self.notice = Fade::default();
        self.shown_mark = zakuro::frontend_value(SLOT_SHOWN);
        self.shown_at = None;
        self.title_mark = zakuro::frontend_value(super::SLOT_TITLE_SHOWN);
        self.moves = zakuro::frontend_value(SLOT_MOVES);
        (self.show, self.view) = (Show::Hidden, None);
        (self.focus, self.reached_from) = (Button::Start, Button::Start);
        self.heat = [0.0; 5];
        self.painted = None;
    }

    /// takes what the game hands over and the mouse (at: in the 16:9 canvas' units), and asks
    /// the game for moves and presses; whether there is anything to draw
    pub(super) fn update(&mut self, now: Instant, canvas: &Canvas, mouse: Mouse) -> bool {
        let (mark, title_mark) = (zakuro::frontend_value(SLOT_SHOWN), zakuro::frontend_value(super::SLOT_TITLE_SHOWN));
        if mark != self.shown_mark {
            self.shown_mark = mark;
            self.shown_at = Some(now);
            self.title_mark = title_mark;
        }
        if mark == 0 {
            return false;
        }
        let mut view = View::read();
        // it stays while the game is paused (Zakuro's menu); were the game started over, the
        // title would be up
        if title_mark != self.title_mark && self.shown_at.is_none_or(|at| now - at > STALE) {
            view.phase = Phase::None;
        }
        if self.log && self.logged != Some(view) {
            self.logged = Some(view);
            eprintln!("[rem3d hub] {view:?} {:?}", Texts::new(&self.messages, &view));
        }
        let ready = self.art.prepare(view.stage(), view.weapons as usize, view.person());
        self.follow(now, &view, ready);
        self.select.update(now, view.phase == Phase::Select && matches!(self.show, Show::In(..)), canvas, mouse);
        let up = view.phase == Phase::Person && matches!(self.show, Show::In(..));
        self.person.update(now, up, (view.person(), view.weapons.min(8) as usize, view.skills), &mut self.art, canvas, mouse);
        self.medals.update(now, view.phase == Phase::Medals && matches!(self.show, Show::In(..)), canvas, mouse);
        let level = zakuro::frontend_value(SLOT_NOTICE) as usize;
        let notice = level > 0 && matches!(self.show, Show::In(since, _) if now - since >= PART);
        self.notice.set(now, notice);
        if notice {
            self.notice_level = level;
            if mouse.click {
                zakuro::set_frontend_value(SLOT_NOTICE_CLOSE, 1);
            }
        }
        // the game's moves since the last frame, the last one if there were more
        let moves = zakuro::frontend_value(SLOT_MOVES);
        let moved = std::mem::replace(&mut self.moves, moves) != moves;
        if view.phase == Phase::Ready && matches!(self.show, Show::In(..)) {
            // the game's focus left on DUO (it remembers the last button): START instead
            if DUO_OFF && view.focus == Some(Button::Duo) {
                zakuro::set_frontend_value(SLOT_FOCUS, Button::Start as u32 + 1);
            }
            if let (true, Some(focus)) = (moved, view.focus) {
                let way = [Way::Up, Way::Right, Way::Down, Way::Left].into_iter().enumerate().find(|(bit, _)| moves >> bit & 1 != 0);
                if let Some(to) = way.and_then(|(_, way)| beside(focus, way, self.reached_from)) {
                    zakuro::set_frontend_value(SLOT_FOCUS, to as u32 + 1);
                }
            }
            let (layout, own) = Layout::new(canvas);
            let over = mouse.at.and_then(|at| layout.button_at(own.unit(canvas.pos(at.x, at.y)))).filter(|&button| !(DUO_OFF && button == Button::Duo));
            match over {
                Some(button) if mouse.click => zakuro::set_frontend_value(SLOT_PRESS, PRESS_A | (button as u32 + 1) << 8),
                Some(button) if mouse.moved && view.focus != Some(button) => zakuro::set_frontend_value(SLOT_FOCUS, button as u32 + 1),
                _ => {}
            }
        }
        self.show != Show::Hidden
    }

    /// the inventory grid in a mission: its keys and the mouse (help: the help screen is up)
    pub(super) fn inventory_update(&mut self, ctx: &egui::Context, now: Instant, canvas: &Canvas, mouse: Mouse, scheme: Scheme, help: bool, tab_opens: bool) {
        self.inventory.update(ctx, now, canvas, mouse, scheme, help, tab_opens);
    }

    /// it's up, or on its way out: help doesn't open meanwhile
    pub(super) fn inventory_shown(&self, now: Instant) -> bool {
        self.inventory.shown(now)
    }

    pub(super) fn inventory_paint(&mut self, canvas: &Canvas, textures: &Textures, now: Instant) {
        self.inventory.paint(canvas, textures, &mut self.art, &self.messages, now);
    }

    /// the pause and "Continue?", under every other screen of ours; whether the mouse is theirs
    pub(super) fn pause_update(&mut self, ctx: &egui::Context, now: Instant, mouse: Mouse, covered: bool) -> bool {
        let look = self.show.look(now);
        let loading = self.loading.opacity(now);
        let covers = pause::Covers {
            any: covered || loading > 0.0 || self.show != Show::Hidden,
            loading: loading >= 1.0,
            hub: self.show != Show::Hidden && (look.black >= 1.0 || look.menu >= 1.0),
        };
        self.pause.update(now, ctx, &self.messages, &mut self.art, mouse, covers)
    }

    pub(super) fn pause_came_back(&self, now: Instant) -> bool {
        self.pause.came_back(now)
    }

    pub(super) fn pause_paint(&mut self, canvas: &Canvas, textures: &Textures, now: Instant, scheme: Scheme) {
        self.pause.paint(canvas, textures, now, scheme);
    }

    /// the results, over them the loading screen and the save's messages, over every other screen;
    /// whether any shows
    pub(super) fn covers(&mut self, ctx: &egui::Context, now: Instant, canvas: &Canvas, mouse: Mouse) -> bool {
        let results = self.results.update(now, &self.messages, &mut self.art, mouse);
        let loading = self.loading.update(now, &self.messages, &mut self.art, ctx);
        self.saves.update(now, &self.messages, canvas, mouse) || loading || results
    }

    pub(super) fn paint_covers(&mut self, canvas: &Canvas, textures: &Textures, now: Instant, scheme: Scheme) {
        self.results.upload(canvas.painter.ctx(), &mut self.art);
        self.results.paint(canvas, textures, &mut self.art, now, scheme);
        self.loading.paint(canvas, textures, &mut self.art, now);
        let (wireframe, _) = self.art.loading(canvas.painter.ctx());
        self.saves.paint(canvas, textures, wireframe.as_ref(), now, scheme);
    }

    /// a medal won in a mission, part of its HUD: under the pause and every other screen of ours
    pub(super) fn medal_paint(&mut self, canvas: &Canvas, textures: &Textures, now: Instant) {
        self.results.paint_medal_in_play(canvas, textures, &mut self.art, now);
    }

    /// what goes over those too: a medal won, the credits' bar
    pub(super) fn paint_over(&mut self, canvas: &Canvas, textures: &Textures, now: Instant, scheme: Scheme) {
        self.results.paint_over(canvas, textures, &mut self.art, now, scheme);
    }

    /// the main menu waits for the player, w/o a message over it: the help screen opens there
    pub(super) fn waits(&self, now: Instant) -> bool {
        self.up() && self.notice.opacity(now) == 0.0 && View::read().phase == Phase::Ready && self.view.is_some()
    }

    /// whether it's up, on its way in included
    pub(super) fn up(&self) -> bool {
        matches!(self.show, Show::In(..))
    }

    /// from one way in or out to the next
    fn follow(&mut self, now: Instant, view: &View, ready: bool) {
        match (view.phase, self.show) {
            (Phase::None, Show::Hidden | Show::Out(..)) => {}
            (Phase::None, show) => self.show = Show::Out(now, matches!(show, Show::Leaving(_, None | Some(Button::Start)))),
            (Phase::Leaving, Show::In(..)) => self.show = Show::Leaving(now, view.focus),
            (Phase::Leaving, _) => {}
            // only once its pictures are made, over black till then
            (Phase::Opening | Phase::Ready | Phase::Select | Phase::Person | Phase::Medals, Show::In(_, black)) if self.view.is_none() => {
                self.show = Show::In(now, black);
            }
            (Phase::Opening | Phase::Ready | Phase::Select | Phase::Person | Phase::Medals, Show::In(..)) => {}
            (Phase::Opening | Phase::Ready | Phase::Select | Phase::Person | Phase::Medals, _) => {
                self.view = None;
                self.show = Show::In(now, view.from_black);
                if view.from_black {
                    self.reached_from = Button::Start;
                }
            }
        }
        match self.show {
            Show::In(..) if ready || self.view.is_some() => {
                if self.view != Some(*view) {
                    self.texts = Texts::new(&self.messages, view);
                }
                if let Some(focus) = view.focus {
                    if focus == Button::Character && self.focus != focus && self.view.is_some() {
                        self.reached_from = self.focus;
                    }
                    if self.view.is_none() {
                        // the box and the lit button are there from the first frame
                        self.heat = [0.0; 5];
                        self.heat[focus as usize] = 1.0;
                    }
                    self.focus = focus;
                }
                self.view = Some(*view);
            }
            Show::Out(since, _) if now - since >= CROSS => (self.show, self.view) = (Show::Hidden, None),
            _ => {}
        }
    }

    pub(super) fn paint(&mut self, canvas: &Canvas, textures: &Textures, now: Instant, scheme: Scheme, bar: f32) {
        let ctx = canvas.painter.ctx().clone();
        let look = self.show.look(now);
        canvas.painter.rect_filled(ctx.content_rect(), 0.0, rgba(BLACK, look.black));
        let Some(view) = &self.view else { return };
        let wanted = (view.stage(), view.weapons as usize, view.person());
        if self.pictures.as_ref().is_none_or(|&(stage, weapons, person, _)| (stage, weapons, person) != wanted) {
            self.pictures = Some((wanted.0, wanted.1, wanted.2, self.art.pictures(&ctx, wanted.0, wanted.1, wanted.2)));
        }
        let Some((.., pictures)) = &self.pictures else { return };
        // the focused button lights up as the last one goes out
        let passed = self.painted.replace(now).map_or(0.0, |at| (now - at).as_secs_f32() / LIGHT.as_secs_f32());
        for button in BUTTONS {
            let heat = &mut self.heat[button as usize];
            *heat = (*heat + if self.focus == button { passed } else { -passed }).clamp(0.0, 1.0);
        }
        if look.menu == 0.0 {
            return;
        }
        let (layout, own) = Layout::new(canvas);
        let own = own.faded(look.menu);
        self.art.warm(&ctx);
        self.art.warm_people(&ctx);
        let open = self.select.open(now);
        let over: Vec<_> = if open > 0.0 { self.select.stages(now).into_iter().map(|(stage, opacity)| (self.art.back(&ctx, stage), opacity * open)).collect() } else { Vec::new() };
        draw::backdrop(&own, pictures, &over);
        let scene = Scene { layout, textures, pictures, view, texts: &self.texts, focus: self.focus, heat: self.heat };
        let (apart, halves) = (look.apart, own.faded((1.0 - 1.1 * look.apart).max(0.0)));
        if open > 0.0 {
            // MISSION SELECT grows out of its panel, the rest slides off
            if open < 1.0 {
                let gone = own.faded(1.0 - open);
                scene.character(&gone.moved(700.0 * open));
                scene.low_panels(&gone.moved(-700.0 * open));
            }
            let stages = self.art.stages(&ctx);
            let panel = scene.mission_panel();
            self.select.paint(&own, layout, textures, &stages, now, &panel, view.stage());
            if open < 0.5 {
                let [dx, dy] = self.select.picture_moved(now, &panel);
                scene.mission_texts(&own.faded(1.0 - 2.0 * open).shifted(dx, dy));
            }
            for (actions, opacity) in self.select.actions(now, scheme) {
                low(&own.faded(opacity), &layout).actions(textures, &actions);
            }
            return;
        }
        let open = self.person.open(now);
        if open > 0.0 {
            // CHARACTER SELECT: the left side slides off, the character stays
            if open < 1.0 {
                scene.panels(&own.faded(1.0 - open).moved(-700.0 * open));
            }
            self.person.paint(&own, &scene, &mut self.art, now, scheme);
            for (actions, opacity) in self.person.actions(now, scheme) {
                low(&own.faded(opacity), &layout).actions(textures, &actions);
            }
            return;
        }
        if self.medals.open(now) > 0.0 {
            self.medals.paint(&own, &scene, &self.art.medals(&ctx), now, scheme);
            for (actions, opacity) in self.medals.actions(now, scheme) {
                low(&own.faded(opacity), &layout).actions(textures, &actions);
            }
            return;
        }
        scene.character(&halves.moved(600.0 * apart));
        scene.panels(&halves.moved(-660.0 * apart));
        let notice = self.notice.opacity(now);
        if notice < 1.0 {
            low(&halves.faded((1.0 - notice) * bar), &layout).actions(textures, &super::help::with_help(super::actions(super::VIEW_LIST, scheme), scheme));
        }
        if notice > 0.0 {
            // the approved message dialog (hub2.js dialog): no title, no buttons; its bar as the other notices'
            let label = if self.notice_level == 6 { "level_ex_open".to_owned() } else { format!("level_{}_open", self.notice_level) };
            let over = own.faded(notice);
            over.painter.rect_filled(ctx.content_rect(), 0.0, rgba(BLACK, 0.62));
            draw::message(&over, &layout, textures, &draw::message_lines(self.messages.get(&label).map_or(&label, |text| text)));
            low(&over, &layout).actions(textures, &saves::ok(scheme));
        }
        if apart > 0.0 {
            own.painter.rect_filled(ctx.content_rect(), 0.0, rgba(BLACK, apart.powf(1.5)));
            draw::split(&own, &layout, (apart / 0.2).min((1.0 - apart) / 0.3).min(1.0));
        }
    }

    /// where the scheme notice goes and the scheme icon, at the right edge
    pub(super) fn notice_canvas(&self, canvas: &Canvas, now: Instant) -> (Canvas, Canvas) {
        let (layout, own) = Layout::new(canvas);
        let look = self.show.look(now);
        let own = own.faded(look.menu * (1.0 - look.apart));
        let right = own.moved(layout.x);
        (own, right)
    }
}

/// the canvas for what keeps to the bottom edge
pub(super) fn low(canvas: &Canvas, layout: &Layout) -> Canvas {
    let mut low = canvas.clone();
    low.origin.y += layout.y * low.k;
    low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_what_the_game_hands_over() {
        // MEDAL focused, HUNK w/ set 4, Medic LV.1, 2-2 w/ its star, rank B alone, 3 of 50 medals
        let view = View::unpack(0x1_0402, 4 | 4 << 8, 0x1F1F80, 0x1_0101, 0x3203_FF03, [40711, 0]);
        assert_eq!((view.phase, view.focus, view.from_black), (Phase::Ready, Some(Button::Medal), true));
        assert_eq!((view.character, view.outfit, view.weapons), (4, false, 4));
        assert_eq!(view.skills, [Some(Skill { id: 0, level: 1, owned: true }), None, None]);
        assert_eq!((view.level, view.number, view.star), (1, 1, true));
        assert_eq!((view.ranks, view.scores), ([Some(3), None], [40711, 0]));
        assert_eq!((view.medals, view.medals_all), (3, 50));
        assert_eq!(View::unpack(5 << 8 | 3, 8, 0, 0, 0, [0; 2]).focus, None, "Back");
    }

    #[test]
    fn every_button_can_be_reached_and_left() {
        const WAYS: [Way; 4] = [Way::Up, Way::Right, Way::Down, Way::Left];
        for from in BUTTONS.into_iter().filter(|&button| !(DUO_OFF && button == Button::Duo)) {
            let ways = WAYS.map(|way| beside(from, way, Button::Start));
            assert!(ways.iter().flatten().count() > 0, "{from:?}");
            assert!(ways.iter().flatten().all(|&to| to != from));
            assert!(BUTTONS.into_iter().any(|other| WAYS.iter().any(|&way| beside(other, way, Button::Start) == Some(from))));
        }
        assert_eq!(beside(Button::Character, Way::Left, Button::Medal), Some(Button::Medal));
        assert_eq!(beside(Button::Duo, Way::Down, Button::Start), None, "no wrapping");
        // DUO off: nothing leads to it
        if DUO_OFF {
            assert!(BUTTONS.into_iter().all(|other| [Way::Up, Way::Right, Way::Down, Way::Left].iter().all(|&way| beside(other, way, Button::Start) != Some(Button::Duo))));
            assert_eq!(beside(Button::Start, Way::Down, Button::Start), Some(Button::Medal));
        }
    }

    #[test]
    fn it_comes_and_goes_without_a_gap() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        // from black: covered from the first frame on, the halves come together
        let show = Show::In(t, true);
        assert_eq!(show.look(t), Look { black: 1.0, menu: 1.0, apart: 1.0 });
        assert_eq!(show.look(ms(350)), Look { black: 1.0, menu: 1.0, apart: 0.0 });
        // START MISSION: parted, then black till the game moves on, then black fades
        assert_eq!(Show::Leaving(t, Some(Button::Start)).look(ms(900)), Look { black: 1.0, menu: 1.0, apart: 1.0 });
        assert!((Show::Out(t, true).look(ms(100)).black - 0.5).abs() < 0.01);
        // to a sub-screen: as it is till that's up
        assert_eq!(Show::Leaving(t, Some(Button::Duo)).look(ms(900)), Look { black: 0.0, menu: 1.0, apart: 0.0 });
        // Back: to black
        assert_eq!(Show::Leaving(t, None).look(ms(200)), Look { black: 1.0, menu: 0.0, apart: 0.0 });
    }
}
