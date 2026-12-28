//! The pause, its RESTART and QUIT questions, and "Continue?" (approved mock:
//! screenshots/mock/m7/25_pause_continue.html, "Pause A / Continue A"; docs/DESIGN-PAUSE.md). The
//! game runs them: overrides/pause.c says what shows, what is chosen and whether it takes a press,
//! moves and presses for the mouse, and keeps the game's own windows undrawn.
//!
//! The mission stays the picture under the pause, dimmed. After a Yes, or an answer to
//! "Continue?", it only gets darker: black till the next screen of ours is there.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, Pos2, TextureHandle};
use zakuro::Scheme;

use super::super::screens::{Fade, Screens};
use super::super::{actions as bar_of, rgba, Align, Canvas, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, GREY_BUTTON, ORANGE_BUTTON, PT, VIEW_LIST, WHITE};
use super::art::Art;
use super::draw::{cut_by, Layout, Point};
use super::person::{one_line, SOFT};
use super::{low, Texts, View};

/// overrides/pause.c: what shows, and what the mouse asks for
const SLOT_PAUSE: usize = 6;
pub(super) const SLOT_ASK: usize = 7;
const ASK_PRESS: u32 = 0x100;
const ASK_ANY: u32 = 0x10000;

/// B and Esc answer "Continue?" with No: overrides/pause.c has the same switch
const CONTINUE_BACK: bool = false;

/// how dark the mission is behind the list, and behind a question
const DIM: [f32; 2] = [0.6, 0.62];
/// to black after an answer
const TO_BLACK: Duration = Duration::from_millis(200);
/// black no longer than this without a screen of ours
const GIVE_UP: Duration = Duration::from_secs(5);
/// a click that brought the window back does nothing
const BACK_AGAIN: Duration = Duration::from_millis(300);
/// Yes and No while "Continue?" takes no press yet
const FAINT: f32 = 0.32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    List = 1,
    Options = 2,
    Restart = 3,
    Quit = 4,
    Dead = 5,
    TimeUp = 6,
}

impl Kind {
    fn ends(self) -> bool {
        matches!(self, Kind::Dead | Kind::TimeUp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Going {
    Stays,
    Resumes,
    Mission,
    Hub,
}

/// SLOT_PAUSE
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    kind: Kind,
    /// the row, or 0 Yes, 1 No
    focus: usize,
    takes: bool,
    going: Going,
    /// "Continue?" may be read
    due: bool,
    level: f32,
    /// which opening it is
    count: u32,
}

impl Shown {
    fn unpack(slot: u32) -> Option<Shown> {
        Some(Shown {
            kind: match slot & 15 {
                1 => Kind::List,
                2 => Kind::Options,
                3 => Kind::Restart,
                4 => Kind::Quit,
                5 => Kind::Dead,
                6 => Kind::TimeUp,
                _ => return None,
            },
            focus: (slot >> 4 & 7) as usize,
            takes: slot & 0x80 != 0,
            going: [Going::Stays, Going::Resumes, Going::Mission, Going::Hub][(slot >> 8 & 3) as usize],
            due: slot & 0x400 != 0,
            level: (slot >> 12 & 255) as f32 / 255.0,
            count: slot >> 20,
        })
    }
}

/// answered: black till the next screen
#[derive(Clone, Copy, Debug)]
struct After {
    since: Instant,
    hub: bool,
    /// a screen of ours was there last
    cover: Instant,
    given_up: Option<Instant>,
}

/// which of our next screens are there: any, all of the loading screen, all of the hub
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Covers {
    pub any: bool,
    pub loading: bool,
    pub hub: bool,
}

const PANEL: [f32; 2] = [150.0, 676.0];
const STRIP: f32 = 168.0;
const ROWS_Y: f32 = PANEL[0] + STRIP + 24.0;

/// the panel's right edge at a height
fn edge(y: f32) -> f32 {
    930.0 - 0.1564 * (y - PANEL[0])
}

fn row(i: usize) -> [f32; 4] {
    [78.0, ROWS_Y + i as f32 * 94.0, 700.0, 78.0]
}

fn dialog(kind: Kind) -> [f32; 4] {
    let h = if kind == Kind::Restart { 438.0 } else { 380.0 };
    [430.0, (1080.0 - h) / 2.0, 1060.0, h]
}

/// Yes and No
fn buttons(kind: Kind) -> [[f32; 4]; 2] {
    let (middle, y, w, gap) = match kind {
        Kind::Dead => (1300.0, 902.0, 330.0, 40.0),
        Kind::TimeUp => (960.0, 640.0, 410.0, 40.0),
        _ => {
            let [_, y, _, h] = dialog(kind);
            (960.0, y + h - 144.0, 340.0, 50.0)
        }
    };
    [[middle - gap - w, y, w, 88.0], [middle + gap, y, w, 88.0]]
}

/// the row or the answer at a place
fn at(kind: Kind, at: Pos2) -> Option<usize> {
    let inside = |[x, y, w, h]: [f32; 4]| at.x >= x && at.x < x + w && at.y >= y && at.y < y + h;
    match kind {
        Kind::List => (0..4).map(row).position(inside),
        Kind::Options => None,
        _ => buttons(kind).into_iter().position(inside),
    }
}

/// the mouse's press on the way to being a click: one counts only if it began on the same screen,
/// once that took presses, and not as the window came back
#[derive(Debug, Default)]
struct Press {
    /// a press was seen (a test's click comes without one), and what it began on
    seen: bool,
    on: Option<(u32, Kind)>,
}

impl Press {
    /// what the mouse asks for: SLOT_ASK
    fn asks(&mut self, shown: &Shown, mouse: &Mouse, back: bool) -> u32 {
        let screen = (shown.count, shown.kind);
        if mouse.pressed {
            (self.seen, self.on) = (true, (shown.takes && !back).then_some(screen));
        }
        let mut click = mouse.click && !back;
        if mouse.click && std::mem::take(&mut self.seen) {
            click &= self.on.take() == Some(screen);
        }
        let any = if shown.kind.ends() && (mouse.click || mouse.pressed) { ASK_ANY } else { 0 };
        let over = mouse.at.and_then(|place| at(shown.kind, place)).filter(|_| shown.takes);
        match over {
            Some(to) if click || (mouse.moved && to != shown.focus) => to as u32 + 1 | if click { ASK_PRESS } else { 0 } | (shown.kind as u32) << 12 | any,
            _ => any,
        }
    }
}

struct Mission {
    of: (u8, u8),
    level: String,
    number: String,
    stage: String,
    /// comes in once it's made
    picture: Option<TextureHandle>,
    fade: Fade,
}

pub(super) struct Pause {
    paused: String,
    rows: [String; 4],
    help: [String; 4],
    restart: Vec<String>,
    quit: String,
    ask: String,
    answers: [String; 2],
    screens: Screens<Shown>,
    shown: Option<Shown>,
    /// how much of it is a question, for the dimming
    question: Fade,
    /// "Continue?" takes presses: Yes and No light up
    lit: Fade,
    after: Option<After>,
    /// an opening that was answered: what's still said of it doesn't count
    done: Option<u32>,
    press: Press,
    away: Option<Instant>,
    mission: Option<Mission>,
}

impl Pause {
    pub(super) fn new(messages: &HashMap<String, String>) -> Pause {
        let text = |label: &str| one_line(messages, label);
        let lines = |label: &str| messages.get(label).map_or_else(|| vec![label.to_owned()], |text| text.lines().map(|line| line.trim().to_owned()).collect());
        Pause {
            paused: text("paused"),
            rows: ["return_to_game", "restart", "options", "quit"].map(text),
            help: ["return_to_game_txt", "restart_txt", "options_txt", "quit_txt_01"].map(text),
            // the labels say the other's name: quit_txt_02 is RESTART's question, restart_txt_02 QUIT's
            restart: lines("quit_txt_02"),
            quit: text("restart_txt_02"),
            ask: text("continue"),
            answers: ["yes", "no"].map(text),
            screens: Screens::default(),
            shown: None,
            question: Fade::default(),
            lit: Fade::default(),
            after: None,
            done: None,
            press: Press::default(),
            away: None,
            mission: None,
        }
    }

    /// whether it's up; then the mouse is its own, but for the options'
    pub(super) fn update(&mut self, now: Instant, ctx: &egui::Context, messages: &HashMap<String, String>, art: &mut Art, mouse: Mouse, covers: Covers) -> bool {
        if zakuro::window_away() {
            self.away = Some(now);
        }
        let shown = Shown::unpack(zakuro::frontend_value(SLOT_PAUSE));
        self.follow(now, shown, covers);
        let Some(shown) = self.shown.filter(|_| self.after.is_none()) else {
            // held on from play, letting it go here is no click
            self.press = Press { seen: mouse.down || mouse.pressed, on: None };
            return self.after.is_some();
        };
        let back = self.came_back(now);
        let asks = self.press.asks(&shown, &mouse, back);
        if asks != 0 {
            // a click is not lost to a move later in the same game frame
            let waiting = zakuro::frontend_value(SLOT_ASK);
            zakuro::set_frontend_value(SLOT_ASK, if waiting & ASK_PRESS != 0 && asks & ASK_PRESS == 0 { waiting | asks & ASK_ANY } else { asks });
        }
        if shown.kind != Kind::Options {
            zakuro::take_menu_presses();
        }
        self.read_mission(now, ctx, messages, art);
        shown.kind != Kind::Options
    }

    /// the window just came back over it: a click now is only that, in the options too
    pub(super) fn came_back(&self, now: Instant) -> bool {
        self.shown.is_some() && self.away.is_some_and(|at| now - at < BACK_AGAIN)
    }

    fn follow(&mut self, now: Instant, shown: Option<Shown>, covers: Covers) {
        if let Some(after) = &mut self.after {
            if covers.any {
                after.cover = now;
            }
            let there = if after.hub { covers.hub } else { covers.loading };
            if after.given_up.is_none() && now - after.cover >= GIVE_UP {
                eprintln!("[rem3d] no screen came after the pause's or Continue?'s answer: the black goes");
                after.given_up = Some(now);
            }
            if there && now - after.since >= TO_BLACK || after.given_up.is_some_and(|at| now - at >= TO_BLACK) {
                self.after = None;
                self.clear();
            }
        }
        let shown = shown.filter(|shown| self.done != Some(shown.count));
        if self.after.is_some() {
            return;
        }
        let Some(shown) = shown else { return self.clear() };
        let new = self.shown.is_none_or(|last| last.count != shown.count);
        if new {
            self.clear();
        }
        self.shown = Some(shown);
        let asks = matches!(shown.kind, Kind::Restart | Kind::Quit);
        self.question.set(now, asks);
        self.lit.set(now, shown.takes);
        match shown.kind {
            Kind::Options => self.screens.hide(now),
            // in with the dimming
            Kind::List if new => self.screens.put(now, shown.kind as u32, shown),
            kind if !kind.ends() || shown.due => self.screens.show(now, kind as u32, shown, false),
            _ => {}
        }
        if matches!(shown.going, Going::Mission | Going::Hub) {
            self.after = Some(After { since: now, hub: shown.going == Going::Hub, cover: now, given_up: None });
            self.done = Some(shown.count);
        }
    }

    fn clear(&mut self) {
        if self.shown.take().is_some() {
            self.screens = Screens::default();
            (self.question, self.lit) = (Fade::default(), Fade::default());
            (self.press, self.mission) = (Press::default(), None);
        }
    }

    fn read_mission(&mut self, now: Instant, ctx: &egui::Context, messages: &HashMap<String, String>, art: &mut Art) {
        let view = View::read();
        let of = (view.level, view.number);
        let mission = match &mut self.mission {
            Some(mission) if mission.of == of => mission,
            mission => {
                let texts = Texts::new(messages, &view);
                mission.insert(Mission { of, level: format!("{} ", texts.level), number: texts.mission, stage: texts.stage, picture: None, fade: Fade::default() })
            }
        };
        if mission.picture.is_none() {
            mission.picture = art.stage(ctx, view.stage());
            if self.shown.is_some_and(|shown| shown.level < 0.2) && mission.picture.is_some() {
                mission.fade = Fade::shown(now);
            }
        }
        mission.fade.set(now, mission.picture.is_some());
    }

    pub(super) fn paint(&mut self, canvas: &Canvas, textures: &Textures, now: Instant, scheme: Scheme) {
        let Some(shown) = self.shown else { return };
        let screen = canvas.painter.ctx().content_rect();
        let dark = |canvas: &Canvas, a: f32| {
            canvas.painter.rect_filled(screen, 0.0, rgba(BLACK, a));
        };
        let whole = if shown.kind.ends() { 1.0 } else { shown.level };
        match shown.kind {
            Kind::Dead => {}
            Kind::TimeUp => dark(canvas, shown.level),
            _ => dark(canvas, whole * (DIM[0] + (DIM[1] - DIM[0]) * self.question.opacity(now))),
        }
        let (layout, own) = Layout::new(canvas);
        for (shows, opacity) in self.screens.layers(now) {
            let faded = canvas.faded(opacity * whole);
            let lit = if shows.kind.ends() { self.lit.opacity(now) } else { 1.0 };
            match shows.kind {
                Kind::List => self.list(&faded, textures, shows.focus, now),
                Kind::Restart | Kind::Quit => self.asks(&faded, textures, shows),
                Kind::Dead => self.dead(&faded, textures, shows, lit),
                _ => self.time_up(&faded, textures, shows, lit),
            }
            low(&own.faded(opacity * whole * lit), &layout).actions(textures, &actions(shows.kind, scheme));
        }
        if let Some(after) = self.after {
            let part = |since: Instant| ((now - since).as_secs_f32() / TO_BLACK.as_secs_f32()).min(1.0);
            // over the question too: nothing of the picture gets lighter as it goes
            let black = part(after.since);
            match after.given_up {
                None => dark(canvas, black),
                Some(at) => dark(canvas, 1.0 - part(at)),
            }
        }
    }

    fn list(&self, canvas: &Canvas, textures: &Textures, focus: usize, now: Instant) {
        let [y, h] = PANEL;
        let foot = y + STRIP;
        let points = cut_by([[54.0, y], [edge(y), y], [edge(y + h), y + h], [54.0, y + h]], 26.0);
        canvas.shade(&points, &[(y, rgba([34, 17, 9], 0.9)), (y + h, rgba([12, 6, 3], 0.92))], None);
        let end = 344.0;
        let lean = end - 0.1564 * STRIP;
        if let Some(mission) = &self.mission {
            if let Some(picture) = &mission.picture {
                let tint = Color32::from_white_alpha((255.0 * mission.fade.opacity(now)).round() as u8);
                let place: [Point; 5] = [[80.0, y], [end, y], [lean, foot], [54.0, foot], [54.0, y + 26.0]];
                let (w, k) = (end - 54.0, (290.0f32 / 150.0).max(STRIP / 70.0));
                canvas.shade(&place, &[(y, tint), (foot, tint)], Some((picture, [54.0 + (w - 150.0 * k) / 2.0, y + (STRIP - 70.0 * k) * 0.45, 150.0 * k, 70.0 * k])));
            }
            let number = 358.0 + canvas.say(&textures.opt, &mission.level, 358.0, y + 80.0, 2.0, rgba(WHITE, 1.0));
            canvas.say(&textures.opt, &mission.number, number, y + 76.0, 2.5, rgba(ACCENT_HI, 1.0));
            let room = edge(y + 160.0) - 14.0 - 352.0;
            let scale = (room / textures.eng.font.width(&mission.stage).max(1.0)).min(2.5);
            canvas.say(&textures.eng, &mission.stage, 352.0, y + 116.0, scale, rgba(SOFT, 1.0));
        }
        canvas.shape(&[[end, y], [end + 7.0, y], [lean + 7.0, foot], [lean, foot]], rgba(ACCENT, 1.0));
        canvas.fill(54.0, foot, edge(foot) - 54.0, 3.0, rgba(ACCENT, 0.55));
        canvas.say(&textures.opt, &self.paused, 366.0, y + 14.0, 4.0, rgba(ACCENT, 1.0));
        for (i, text) in self.rows.iter().enumerate() {
            let [x, y, w, h] = row(i);
            if i == focus {
                canvas.hilite(&textures.atlas, x, y, w, h);
            }
            canvas.say(&textures.opt, text, 122.0, y + 15.0, 3.0, rgba(WHITE, 1.0));
            if i == focus {
                canvas.selbox(x, y, w, h);
            }
        }
        let line = ROWS_Y + 4.0 * 94.0 + 6.0;
        canvas.fill(78.0, line, edge(line) - 108.0, 3.0, rgba(ACCENT, 0.4));
        canvas.say(&textures.eng, &self.help[focus.min(3)], 96.0, line + 18.0, 3.0, rgba(WHITE, 1.0));
        canvas.outline(&points, 3.0, rgba(ACCENT, 0.5));
    }

    /// RESTART's and QUIT's (mock 6_quit's look)
    fn asks(&self, canvas: &Canvas, textures: &Textures, shown: Shown) {
        let [x, y, w, h] = dialog(shown.kind);
        canvas.fill(x, y, w, h, rgba([6, 3, 1], 0.96));
        canvas.fill(x, y + h - PT, w, PT, rgba(ACCENT_HI, 1.0));
        canvas.part3(&textures.option, GREY_BUTTON, 8.0, x, y, w, 96.0);
        let restart = shown.kind == Kind::Restart;
        canvas.text(&textures.opt, &self.rows[if restart { 1 } else { 3 }], 960.0, y + 16.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
        let lines = if restart { &self.restart[..] } else { std::slice::from_ref(&self.quit) };
        for (i, line) in lines.iter().enumerate() {
            canvas.text(&textures.eng, line, 960.0, y + 134.0 + 62.0 * i as f32, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
        }
        self.yes_no(canvas, textures, shown, 1.0);
    }

    fn yes_no(&self, canvas: &Canvas, textures: &Textures, shown: Shown, lit: f32) {
        for (i, [x, y, w, h]) in buttons(shown.kind).into_iter().enumerate() {
            let plain = canvas.faded(FAINT + (1.0 - FAINT) * lit);
            plain.part3(&textures.option, GREY_BUTTON, 8.0, x, y, w, h);
            let on = canvas.faded(if i == shown.focus { lit } else { 0.0 });
            on.part3(&textures.option, ORANGE_BUTTON, 8.0, x, y, w, h);
            plain.text(&textures.eng, &self.answers[i], x + w / 2.0, y + 20.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
            on.selbox(x, y, w, h);
        }
    }

    /// "Continue?" under the game's own "You Are Dead"
    fn dead(&self, canvas: &Canvas, textures: &Textures, shown: Shown, lit: f32) {
        let screen = canvas.painter.ctx().content_rect();
        let (min, max) = (canvas.unit(screen.min), canvas.unit(screen.max));
        let all = [[min.x, 800.0], [max.x, 800.0], [max.x, max.y], [min.x, max.y]];
        canvas.shade(&all, &[(800.0, rgba(BLACK, 0.0)), (912.0, rgba(BLACK, 0.72)), (1080.0, rgba(BLACK, 0.8))], None);
        canvas.say(&textures.opt, &self.ask, 236.0, 908.0, 5.0, rgba(WHITE, 1.0));
        self.yes_no(canvas, textures, shown, lit);
    }

    fn time_up(&self, canvas: &Canvas, textures: &Textures, shown: Shown, lit: f32) {
        if let Some(mission) = &self.mission {
            let width = textures.opt.font.width(&mission.level) * 3.0;
            let x = 960.0 - (width + textures.opt.font.width(&mission.number) * 3.5) / 2.0;
            canvas.say(&textures.opt, &mission.level, x, 270.0, 3.0, rgba(SOFT, 1.0));
            canvas.say(&textures.opt, &mission.number, x + width, 264.0, 3.5, rgba(ACCENT_HI, 1.0));
            canvas.text(&textures.eng, &mission.stage, 960.0, 326.0, 2.5, rgba(SOFT, 1.0), Align::Center, true, false);
        }
        // fading out at both ends
        let mut line = egui::Mesh::default();
        for (i, (x, a)) in [(660.0, 0.0), (960.0, 0.7), (1260.0, 0.0)].into_iter().enumerate() {
            line.colored_vertex(canvas.pos(x, 392.0), rgba(ACCENT, a));
            line.colored_vertex(canvas.pos(x, 395.0), rgba(ACCENT, a));
            if i > 0 {
                let at = i as u32 * 2;
                line.add_triangle(at - 2, at - 1, at);
                line.add_triangle(at - 1, at, at + 1);
            }
        }
        canvas.painter.add(egui::Shape::mesh(line));
        canvas.text(&textures.opt, &self.ask, 960.0, 450.0, 7.0, rgba(WHITE, 1.0), Align::Center, true, false);
        self.yes_no(canvas, textures, shown, lit);
    }
}

/// Move (the keyboard's), Select, and what B does
fn actions(kind: Kind, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    let mut actions = bar_of(VIEW_LIST, scheme);
    let back = actions.len() - 1;
    match kind {
        Kind::List => actions[back].1 = "Resume",
        Kind::Dead | Kind::TimeUp if !CONTINUE_BACK => actions.truncate(back),
        Kind::Dead | Kind::TimeUp => actions[back].1 = "No",
        _ => {}
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAKES: u32 = 0x80;
    const DUE: u32 = 0x400;

    fn slot(kind: u32, focus: u32, bits: u32, going: u32, level: u32, count: u32) -> Option<Shown> {
        Shown::unpack(kind | focus << 4 | bits | going << 8 | level << 12 | count << 20)
    }

    fn shown(kind: u32, focus: u32, bits: u32) -> Shown {
        slot(kind, focus, bits, 0, 255, 1).expect("it shows")
    }

    fn pause() -> Pause {
        Pause::new(&HashMap::new())
    }

    fn middle([x, y, w, h]: [f32; 4]) -> Option<Pos2> {
        Some(Pos2::new(x + w / 2.0, y + h / 2.0))
    }

    #[test]
    fn unpacks() {
        assert_eq!(Shown::unpack(0), None);
        let all = slot(4, 1, TAKES | DUE, 3, 51, 4095).expect("it shows");
        assert_eq!(all, Shown { kind: Kind::Quit, focus: 1, takes: true, going: Going::Hub, due: true, level: 0.2, count: 4095 });
    }

    #[test]
    fn hovering_moves_and_a_click_presses() {
        let mut press = Press::default();
        let list = shown(1, 0, TAKES);
        let over = |i: usize| Mouse { at: middle(row(i)), ..Mouse::default() };
        assert_eq!(press.asks(&list, &over(2), false), 0, "a mouse at rest");
        assert_eq!(press.asks(&list, &Mouse { moved: true, ..over(2) }, false), 3 | 1 << 12);
        assert_eq!(press.asks(&list, &Mouse { moved: true, ..over(0) }, false), 0, "it's there");
        let down = |i: usize| Mouse { pressed: true, down: true, ..over(i) };
        let click = |i: usize| Mouse { click: true, ..over(i) };
        press.asks(&list, &down(1), false);
        assert_eq!(press.asks(&list, &click(1), false), 2 | ASK_PRESS | 1 << 12);
        let beside = Mouse { at: Some(Pos2::new(1400.0, 500.0)), click: true, ..Mouse::default() };
        assert_eq!(press.asks(&list, &beside, false), 0);
        // begun before it took presses, on the screen before, or as the window came back
        press.asks(&shown(1, 0, 0), &down(1), false);
        assert_eq!(press.asks(&list, &click(1), false), 0);
        press.asks(&list, &down(1), false);
        assert_eq!(press.asks(&shown(4, 1, TAKES), &Mouse { at: middle(buttons(Kind::Quit)[0]), ..click(1) }, false), 0);
        press.asks(&list, &down(1), true);
        assert_eq!(press.asks(&list, &click(1), false), 0);
        // the next one is right again
        press.asks(&list, &down(3), false);
        assert_eq!(press.asks(&list, &click(3), false), 4 | ASK_PRESS | 1 << 12);
    }

    #[test]
    fn continue_waits_for_the_clicks_to_stop() {
        let mut press = Press::default();
        let click = Mouse { at: middle(buttons(Kind::Dead)[0]), click: true, ..Mouse::default() };
        assert_eq!(press.asks(&shown(5, 0, 0), &click, false), ASK_ANY);
        assert_eq!(press.asks(&shown(5, 0, TAKES | DUE), &click, false), 1 | ASK_PRESS | ASK_ANY | 5 << 12);
    }

    #[test]
    fn one_opening_is_answered_once_and_stays_black_till_the_next_screen() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut pause = pause();
        let none = Covers::default();
        pause.follow(t, slot(3, 0, TAKES, 0, 255, 1), none);
        pause.follow(ms(10), slot(3, 0, 0, 2, 255, 1), none);
        assert!(pause.after.is_some());
        // the game's unit goes: it's still black
        pause.follow(ms(900), None, none);
        assert!(pause.after.is_some() && pause.shown.is_some());
        pause.follow(ms(1000), None, Covers { any: true, ..none });
        assert!(pause.after.is_some(), "still coming in");
        pause.follow(ms(1200), slot(3, 0, 0, 2, 255, 1), Covers { any: true, loading: true, ..none });
        assert!(pause.after.is_none() && pause.shown.is_none());
        pause.follow(ms(1300), slot(3, 0, 0, 2, 255, 1), none);
        assert!(pause.shown.is_none(), "the same opening");
        pause.follow(ms(9000), slot(1, 0, TAKES, 0, 25, 2), none);
        assert!(pause.shown.is_some());
    }

    #[test]
    fn to_the_hub_it_waits_for_the_hub() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut pause = pause();
        let saving = Covers { any: true, loading: true, hub: false };
        pause.follow(t, slot(4, 0, 0, 3, 255, 1), Covers::default());
        for at in [1000, 4000, 8000, 12000] {
            pause.follow(ms(at), None, saving);
            assert!(pause.after.is_some_and(|after| after.given_up.is_none()), "{at}");
        }
        pause.follow(ms(12500), None, Covers { hub: true, ..saving });
        assert!(pause.after.is_none());
    }

    #[test]
    fn the_black_never_stays_for_good() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut pause = pause();
        pause.follow(t, slot(4, 0, 0, 3, 255, 1), Covers::default());
        pause.follow(ms(4900), None, Covers::default());
        assert!(pause.after.is_some_and(|after| after.given_up.is_none()));
        pause.follow(ms(5000), None, Covers::default());
        pause.follow(ms(5300), None, Covers::default());
        assert!(pause.after.is_none() && pause.shown.is_none());
    }

    #[test]
    fn the_list_comes_with_the_dimming_and_crosses_over_with_the_rest() {
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        let mut pause = pause();
        let none = Covers::default();
        pause.follow(t, slot(1, 0, 0, 0, 25, 1), none);
        assert_eq!(pause.screens.layers(t).len(), 1, "its fade is the level's");
        pause.follow(ms(500), slot(2, 2, 0, 0, 255, 1), none);
        assert!(pause.screens.layers(ms(800)).is_empty(), "under the options only the dark");
        pause.follow(ms(900), slot(1, 2, 0, 0, 255, 1), none);
        assert!((pause.screens.layers(ms(1000))[0].1 - 0.5).abs() < 0.02);
        pause.follow(ms(1200), slot(4, 1, 0, 0, 255, 1), none);
        assert_eq!(pause.screens.layers(ms(1300)).len(), 2);
    }

    #[test]
    fn continue_shows_nothing_before_it_is_due() {
        let t = Instant::now();
        let mut pause = pause();
        pause.follow(t, slot(5, 1, 0, 0, 0, 1), Covers::default());
        assert!(pause.screens.layers(t + Duration::from_millis(300)).is_empty());
        pause.follow(t + Duration::from_millis(300), slot(5, 0, DUE, 0, 0, 1), Covers::default());
        assert_eq!(pause.screens.layers(t + Duration::from_millis(600)).len(), 1);
    }

    #[test]
    fn the_bars() {
        let words = |kind, scheme| actions(kind, scheme).into_iter().map(|(_, word)| word).collect::<Vec<_>>();
        assert_eq!(words(Kind::List, Scheme::Keyboard), ["Move", "Select", "Resume"]);
        assert_eq!(words(Kind::Restart, Scheme::Controller), ["Select", "Back"]);
        assert_eq!(words(Kind::Dead, Scheme::Controller), ["Select"]);
        assert_eq!(words(Kind::TimeUp, Scheme::Keyboard), ["Move", "Select"]);
    }

    /// the game's own words, and that they fit
    #[test]
    fn the_games_texts() {
        let Some(romfs) = crate::assets::romfs() else { return };
        let Ok(messages) = crate::assets::messages(&romfs.join("msg_merce/MER_MSG_eng.gmd")) else { return };
        let font = |name: &str| crate::assets::Font::read(&romfs.join(format!("id_merce/00_font/{name}.gfd")));
        let (Ok(eng), Ok(opt)) = (font("Font_eng"), font("OpticalA")) else { return };
        let pause = Pause::new(&messages);
        assert_eq!(pause.rows, ["RESUME", "RESTART", "OPTIONS", "QUIT"]);
        assert_eq!((pause.paused.as_str(), pause.ask.as_str()), ("PAUSED", "Continue?"));
        assert_eq!(pause.restart, ["Restart game?", "(All unsaved progress will be lost.)"]);
        assert_eq!(pause.quit, "Quit game?");
        assert!(pause.restart.iter().all(|line| eng.width(line) * 3.0 <= 1012.0));
        assert!(pause.help.iter().all(|line| 96.0 + eng.width(line) * 3.0 <= edge(PANEL[0] + PANEL[1]) - 30.0));
        assert!(236.0 + opt.width(&pause.ask) * 5.0 <= buttons(Kind::Dead)[0][0]);
        assert!(row(3)[0] + row(3)[2] < edge(row(3)[1] + row(3)[3]), "the rows are in the panel");
    }
}
