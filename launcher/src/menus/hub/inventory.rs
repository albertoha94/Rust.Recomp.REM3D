//! The inventory grid on Tab (approved mock: screenshots/mock/m7/12_inventory.html v2) and the
//! mission's "F1 Help" prompt (mock 11), keyboard and mouse only for now.
//!
//! overrides/inventory.c hands over the player's weapons, items and skills and makes our picks
//! thru the touch panel's own path, so the game changes, uses, sounds and refuses. zakuro
//! (Frontend::grid) gives us Tab and Escape, and while the grid is up keeps all input but Start
//! (P, which pauses) from the game: the mission goes on behind it. It's MEDAL's style, plates w/
//! a thin orange line and cut corners, w/ none of the touch screen's art.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{self, epaint::Vertex, Color32, CornerRadius, Key, Mesh, Pos2, Shape, Stroke, TextureHandle};
use zakuro::{Bind, Scheme};

use crate::controls::{self, Own};
use crate::labels;

use super::super::help::{grid_key_set, inventory_prompt};
use super::super::screens::Fade;
use super::super::{circle_keys, keys, rgba, size, Align, Canvas, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, MOUSE_CLICK, WHITE};
use super::art::Art;
use super::draw::{cut_by, Layout};
use super::person::{one_line, wrap, SETS, SOFT};
use super::Skill;

// overrides/inventory.c, by zakuro slot
const SLOT_STATE: usize = 64;
const SLOT_SLOTS: usize = 65;
const SLOT_KINDS: usize = 71;
const SLOT_SKILLS: usize = 77;
pub(super) const SLOT_ASK: usize = 78;
const SLOT_ANSWER: usize = 79;
/// to overrides/keyboard.c: KEYBOARD, the keyboard and mouse used last (R alone reloads then)
const SLOT_FLAGS: usize = 80;
const KEYBOARD: u32 = 1;
/// the help screen is up or fading (overrides/keyboard.c: no quick turn under it)
const HELP_UP: u32 = 2;
const READY: u32 = 1;
const ACTS: u32 = 2;
const PLAY: u32 = 0x0100_0000;
const ENDLESS: u32 = 0xFFF;
const TAKEN: u32 = 1;
const REFUSED: u32 = 2;
/// help's sounds (overrides/menus.c help_sound): the grid opens and closes w/ them
const SOUND_OPEN: u32 = 8;
const SOUND_CLOSE: u32 = 16;
/// the game's sound for a refused weapon change (overrides/menus.c INV_NO): D-pad left w/ no grenade
const SOUND_NO: u32 = 32;

/// a held key moves again after this, then every REPEAT
const REPEAT_FIRST: Duration = Duration::from_millis(400);
const REPEAT: Duration = Duration::from_millis(150);
/// the "no use" sign on a refused pick
const REFUSED_SHOWS: Duration = Duration::from_millis(400);
/// a pick the game hasn't answered by now is dropped
const PICK_WAIT: Duration = Duration::from_millis(1000);
/// the prompt shows this long from the start of play, then fades out
const PROMPT_SHOWS: Duration = Duration::from_secs(8);
const PROMPT_FADE: Duration = Duration::from_millis(500);
/// where the prompt goes on the game's picture: where the HUD's skill slots were (single_screen.c no
/// longer copies them up, the grid has them), its left edge level w/ the score's
const PROMPT_AT: [f32; 2] = [PROMPT_X, 145.0];
const PROMPT_X: f32 = 108.0;

/// a weapon or an item
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    count: u16,
    /// a weapon's reserve ammo, None: endless
    reserve: Option<u16>,
}

/// what overrides/inventory.c hands over
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pack {
    ready: bool,
    /// the mission is in play
    play: bool,
    /// and the player acts (not under MISSION START)
    acts: bool,
    /// the slot in hand, 0-5
    hand: Option<usize>,
    character: u8,
    set: u8,
    /// mission starts so far
    starts: u8,
    /// 0-2 the weapons, 3 the herb, 4 and 5 the grenades
    slots: [Option<Slot>; 6],
    /// the grenade slots' kinds, the mission's (0 unknown)
    grenades: [u32; 2],
    skills: [Option<Skill>; 3],
}

impl Pack {
    fn read() -> Pack {
        let slots = std::array::from_fn(|i| zakuro::frontend_value(SLOT_SLOTS + i));
        let mut pack = Pack::unpack(zakuro::frontend_value(SLOT_STATE), slots, zakuro::frontend_value(SLOT_SKILLS));
        if pack.ready {
            pack.grenades = [4, 5].map(|slot| zakuro::frontend_value(SLOT_KINDS + slot));
        }
        pack
    }

    /// a grenade slot's kind: the mission's, else (a mission w/ one kind or none; 4-3 lists the
    /// proximity bomb twice, and only slot 4 ever gets it) what the touch panel shows there: a
    /// grenade the other slot doesn't have, the hand grenade beside the bomb
    fn grenade(&self, slot: usize) -> u32 {
        let (own, other) = (self.grenades[slot - 4], self.grenades[9 - slot - 4]);
        match own {
            HAND_GRENADE | FLASH_GRENADE | PROXIMITY_BOMB if slot == 4 || own != other => own,
            _ if other == HAND_GRENADE => FLASH_GRENADE,
            _ if other == FLASH_GRENADE || other == PROXIMITY_BOMB => HAND_GRENADE,
            _ if slot == 4 => HAND_GRENADE,
            _ => FLASH_GRENADE,
        }
    }

    fn unpack(state: u32, slots: [u32; 6], skills: u32) -> Pack {
        let hand = (state >> 4 & 15) as usize;
        let ready = state & READY != 0;
        Pack {
            ready,
            play: state & PLAY != 0,
            acts: state & ACTS != 0,
            hand: (ready && hand < 6).then_some(hand),
            character: (state >> 8 & 15) as u8,
            set: (state >> 12 & 15) as u8,
            starts: (state >> 16 & 0xFF) as u8,
            slots: std::array::from_fn(|i| {
                let value = slots[i];
                (ready && value & 1 != 0).then(|| {
                    let reserve = value >> 13 & 0xFFF;
                    Slot { count: (value >> 1 & 0xFFF) as u16, reserve: (reserve != ENDLESS).then_some(reserve as u16) }
                })
            }),
            skills: if ready { Skill::unpack(skills) } else { [None; 3] },
            grenades: [0; 2],
        }
    }

    /// whether a cell can be chosen: a weapon there, an item w/ some left, a skill
    fn live(&self, cell: usize) -> bool {
        match cell {
            0..=2 => self.slots[cell].is_some(),
            3..=5 => self.slots[cell].is_some_and(|slot| slot.count > 0),
            6..=8 => self.skills[cell - 6].is_some(),
            _ => false,
        }
    }

    /// where the box opens: the weapon (or grenade) in hand, else the first it can be on
    fn opening(&self) -> usize {
        match self.hand {
            Some(hand) if self.live(hand) => hand,
            _ => (0..CELLS).find(|&cell| self.live(cell)).unwrap_or(0),
        }
    }
}

const CELLS: usize = 9;

/// what E or a click does on a cell
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Equip,
    Use,
    Nothing,
}

/// the mission's start prompt (mock 11 a6): the inventory while Tab opens it
fn prompt_actions(inventory: bool) -> Vec<(Prompt, &'static str)> {
    let mut actions = vec![(Prompt::Key("F1".into()), "Help")];
    if inventory {
        actions.push((inventory_prompt(true), "Inventory"));
    }
    actions
}

/// the canvas moved onto the game's picture, which has the top screen's shape (16:9, 21:9 or the
/// console's), fitted to the window and centred: the HUD's left edge, which the grid and the
/// prompt line up with, is the picture's
pub(super) fn on_picture(layout: &Layout, canvas: &Canvas) -> Canvas {
    let shape = zakuro::top_screen_width() / 240.0;
    let height = layout.h.min(layout.w / shape);
    canvas.shifted((layout.w - height * shape).max(0.0) / 2.0, (layout.h - height) / 2.0)
}

fn does(cell: usize) -> Does {
    match cell {
        3 => Does::Use,
        0..=5 => Does::Equip,
        _ => Does::Nothing,
    }
}

// the layout, in 1080p units on the game's picture (mock 12 v2)
const GRID: [f32; 4] = [56.0, 132.0, 540.0, 860.0];
const DETAIL: [f32; 4] = [616.0, 132.0, 600.0, 560.0];
const TILE: f32 = 176.0;
const COLUMNS: [f32; 2] = [92.0, 336.0];
const ROWS: [f32; 3] = [204.0, 400.0, 596.0];
const SKILLS_Y: f32 = 868.0;
const SKILL: f32 = 100.0;
const SKILL_STEP: f32 = 124.0;

/// a cell's place: x, y, size
fn place(cell: usize) -> [f32; 3] {
    match cell {
        0..=5 => [COLUMNS[cell / 3], ROWS[cell % 3], TILE],
        _ => [COLUMNS[0] + SKILL_STEP * (cell - 6) as f32, SKILLS_Y, SKILL],
    }
}

fn centre(cell: usize) -> [f32; 2] {
    let [x, y, s] = place(cell);
    [x + s / 2.0, y + s / 2.0]
}

/// the cell a direction goes to: the nearest one it can be on that way, more that way than
/// aside, none past the edge
fn beside(pack: &Pack, from: usize, [dx, dy]: [f32; 2]) -> Option<usize> {
    let [fx, fy] = centre(from);
    (0..CELLS)
        .filter(|&cell| cell != from && pack.live(cell))
        .filter_map(|cell| {
            let [x, y] = centre(cell);
            let (along, across) = ((x - fx) * dx + (y - fy) * dy, ((x - fx) * dy - (y - fy) * dx).abs());
            (along > 8.0 && across <= along).then_some((along + 2.0 * across, cell))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, cell)| cell)
}

const WAYS: [[f32; 2]; 4] = [[0.0, -1.0], [-1.0, 0.0], [0.0, 1.0], [1.0, 0.0]];

/// the keys that move it each way: the circle pad's (WASD) and the arrows
fn way_keys() -> [Vec<Key>; 4] {
    let arrows = [Key::ArrowUp, Key::ArrowLeft, Key::ArrowDown, Key::ArrowRight];
    let circle = ["Circle pad up", "Circle pad left", "Circle pad down", "Circle pad right"];
    std::array::from_fn(|i| {
        let mut keys = vec![arrows[i]];
        if let Some(Bind::Key(code)) = zakuro::console_bind(circle[i]) {
            let name = format!("{code:?}");
            if let Some(key) = Key::from_name(name.trim_start_matches("Key").trim_start_matches("Digit")) {
                keys.push(key);
            }
        }
        keys
    })
}

/// the game's grenade kinds (overrides/inventory.c)
const HAND_GRENADE: u32 = 0x8005_0900;
const FLASH_GRENADE: u32 = 0x8005_0920;
/// uWpMine, the first or second kind of 15 missions
const PROXIMITY_BOMB: u32 = 0x8005_0930;

/// an item slot's name and the middle of its picture in the item sheet (256 x 256, icons ~56
/// across that don't keep to the 64 x 64 cells: the grenades sit 4 above theirs, the bomb 10 left
/// of its, the herb 6), a grenade slot w/ none in it too. Which grenade a slot holds is the mission's
fn item_of(pack: &Pack, slot: usize) -> (&'static str, [f32; 2]) {
    match slot {
        3 => ("item_04", [90.0, 29.5]),
        _ => match pack.grenade(slot) {
            HAND_GRENADE => ("item_02", [31.0, 210.0]),
            PROXIMITY_BOMB => ("item_01", [150.5, 211.0]),
            _ => ("item_03", [91.0, 210.0]),
        },
    }
}

/// an item's picture: this much of the sheet around its middle
const ITEM_SPAN: f32 = 56.0;

/// what the touch screen shows for a weapon w/ endless ammo, alone
const ENDLESS_SIGN: &str = "\u{221e}";

pub(super) struct Inventory {
    fade: Fade,
    up: bool,
    /// what it shows, held while it fades out
    pack: Pack,
    focus: usize,
    /// the way held, and when it moves again
    held: Option<(usize, Instant)>,
    /// a pick waiting for the game's answer: its cell, serial, when
    pick: Option<(usize, u32, Instant)>,
    serial: u32,
    refused: Option<(usize, Instant)>,
    /// the right plate's height, set as it opens from the longest of the skills (mock 13)
    detail_h: f32,
    /// the prompt: the starts it last showed for, and since when it shows
    starts: u8,
    prompt_due: bool,
    prompt_at: Option<Instant>,
    prompt_shown: Fade,
    /// the device used last, for the bar
    scheme: Scheme,
}

/// TYPE A's D-pad left on the controller (the user, 2026-12-21): the grenade it equips, from the
/// slot in hand. From a weapon (or the herb) the first grenade slot, or the only one w/ some left;
/// from a grenade the other one. None: a grenade in hand w/ the other gone, Some(None): no grenade
/// at all, the game's "no" sound
fn grenade_step(pack: &Pack, hand: Option<usize>) -> Option<Option<usize>> {
    let (first, second) = (pack.live(4), pack.live(5));
    match hand {
        Some(4) => second.then_some(Some(5)),
        Some(5) => first.then_some(Some(4)),
        _ if first => Some(Some(4)),
        _ if second => Some(Some(5)),
        _ => Some(None),
    }
}

impl Inventory {
    pub(super) fn new() -> Inventory {
        Inventory {
            fade: Fade::default(),
            up: false,
            pack: Pack::default(),
            focus: 0,
            held: None,
            pick: None,
            serial: 0,
            refused: None,
            detail_h: DETAIL[3],
            starts: 0,
            prompt_due: false,
            prompt_at: None,
            prompt_shown: Fade::default(),
            scheme: Scheme::Keyboard,
        }
    }

    /// a save state was loaded: closed, its mission's prompt over, and the next pick isn't one the game answered before
    pub(super) fn start_over() -> Inventory {
        Inventory { starts: Pack::read().starts, serial: zakuro::frontend_value(SLOT_ANSWER) & 0xFF, ..Inventory::new() }
    }

    /// up, or on its way out
    pub(super) fn shown(&self, now: Instant) -> bool {
        self.up || self.fade.opacity(now) > 0.0
    }

    /// takes its keys and the mouse (at: in the 16:9 canvas' units), and asks the game for picks;
    /// help: the help screen is up, so Tab does nothing unless tab_opens (help over a mission in play,
    /// which Tab leaves for the grid, mock 14)
    pub(super) fn update(&mut self, ctx: &egui::Context, now: Instant, canvas: &Canvas, mouse: Mouse, scheme: Scheme, help: bool, tab_opens: bool) {
        let pack = Pack::read();
        zakuro::set_frontend_value(SLOT_FLAGS, if scheme == Scheme::Keyboard { KEYBOARD } else { 0 } | if help { HELP_UP } else { 0 });
        let (toggle, close) = zakuro::take_grid_presses();
        // TYPE A on the controller (pad.rs): Y opens and closes it, D-pad left a grenade, and while
        // it's up the pad's presses are its own
        let toggle = crate::pad::take_grid_toggle() || toggle;
        let grenade = crate::pad::take_grenade();
        let pad = crate::pad::take_grid();
        self.scheme = scheme;
        let can = pack.ready && pack.play && pack.acts;
        self.prompt(now, &pack, help, scheme);
        if grenade && can && !self.up && self.fade.opacity(now) == 0.0 {
            match grenade_step(&pack, pack.hand) {
                Some(Some(slot)) => {
                    self.serial = self.serial % 255 + 1;
                    zakuro::set_frontend_value(SLOT_ASK, (slot as u32 + 1) | self.serial << 8);
                }
                Some(None) => super::super::play(SOUND_NO),
                None => {}
            }
        }
        if self.up {
            self.pack = pack;
            if !can {
                // the mission ended, paused, "Continue?": it goes w/o a sound
                self.close(now, None);
            } else if (toggle || close || pad.close) && self.pick.is_none() {
                self.close(now, Some(SOUND_CLOSE));
            } else {
                self.input(ctx, now, canvas, mouse, pad);
            }
        } else if toggle && can && (!help || tab_opens) && self.fade.opacity(now) == 0.0 {
            self.pack = pack;
            self.up = true;
            self.fade.set(now, true);
            self.focus = pack.opening();
            self.held = None;
            self.refused = None;
            self.pick = None;
            // paint sizes it, which has the text
            self.detail_h = 0.0;
            super::super::play(SOUND_OPEN);
        }
        zakuro::set_grid_up(self.up);
        crate::pad::set_grid_up(self.up);
    }

    fn close(&mut self, now: Instant, sound: Option<u32>) {
        self.up = false;
        self.fade.set(now, false);
        self.pick = None;
        self.held = None;
        if let Some(sound) = sound {
            super::super::play(sound);
        }
    }

    fn input(&mut self, ctx: &egui::Context, now: Instant, canvas: &Canvas, mouse: Mouse, pad: crate::pad::GridPad) {
        // the game's answer to a pick
        if let Some((cell, serial, at)) = self.pick {
            let answer = zakuro::frontend_value(SLOT_ANSWER);
            if answer & 0xFF == serial && answer >> 8 == TAKEN {
                self.close(now, None);
                return;
            }
            if answer & 0xFF == serial && answer >> 8 == REFUSED {
                self.pick = None;
                self.refused = Some((cell, now));
            } else if now - at > PICK_WAIT {
                self.pick = None;
            } else {
                return;
            }
        }
        if !self.pack.live(self.focus) {
            // what it was on ran out (the last grenade thrown)
            if let Some(cell) = (0..CELLS).find(|&cell| self.pack.live(cell)) {
                self.focus = cell;
            }
        }
        let ways = way_keys();
        // the Action key in play (the user, 2026-12-20: "Instead of Enter, I want to select items with E")
        let choose = zakuro::take_action_press();
        let (fresh, down) = ctx.input(|i| {
            let fresh = i.events.iter().find_map(|event| match event {
                egui::Event::Key { key, pressed: true, repeat: false, .. } => ways.iter().position(|keys| keys.contains(key)),
                _ => None,
            });
            let down = ways.iter().position(|keys| keys.iter().any(|key| i.key_down(*key)));
            (fresh, down)
        });
        // the controller's: the D-pad and the left stick move, A chooses
        let (fresh, down, choose) = (fresh.or(pad.fresh), down.or(pad.held), choose || pad.choose);
        let step = match (fresh, down, self.held) {
            (Some(way), ..) => {
                self.held = Some((way, now + REPEAT_FIRST));
                Some(way)
            }
            (None, Some(way), Some((held, at))) if way == held && now >= at => {
                self.held = Some((way, now + REPEAT));
                Some(way)
            }
            (None, Some(_), Some(_)) => None,
            (None, Some(way), None) => {
                self.held = Some((way, now + REPEAT_FIRST));
                Some(way)
            }
            (None, None, _) => {
                self.held = None;
                None
            }
        };
        if let Some(to) = step.and_then(|way| beside(&self.pack, self.focus, WAYS[way])) {
            self.focus = to;
        }
        // the mouse: over a tile it takes the box, a click there chooses
        let (layout, own) = Layout::new(canvas);
        let own = on_picture(&layout, &own);
        let at = mouse.at.map(|at| own.unit(canvas.pos(at.x, at.y)));
        let over = at.and_then(|at| (0..CELLS).find(|&cell| self.pack.live(cell) && within(place(cell), at)));
        if let Some(cell) = over {
            if mouse.moved {
                self.focus = cell;
            }
            if mouse.click {
                self.focus = cell;
                self.choose(now);
                return;
            }
        }
        if choose {
            self.choose(now);
        }
    }

    fn choose(&mut self, now: Instant) {
        let cell = self.focus;
        if does(cell) == Does::Nothing || !self.pack.live(cell) {
            return;
        }
        if self.pack.hand == Some(cell) {
            // in hand already
            self.close(now, None);
            return;
        }
        self.serial = self.serial % 255 + 1;
        zakuro::set_frontend_value(SLOT_ASK, (cell as u32 + 1) | self.serial << 8);
        self.pick = Some((cell, self.serial, now));
    }

    /// "F1 Help" and "Tab Inventory" for the first PROMPT_SHOWS of play in each mission, on the keyboard
    fn prompt(&mut self, now: Instant, pack: &Pack, help: bool, scheme: Scheme) {
        if pack.starts != self.starts {
            self.starts = pack.starts;
            self.prompt_due = true;
            self.prompt_at = None;
        }
        if self.prompt_due && pack.play && pack.acts {
            self.prompt_due = false;
            self.prompt_at = Some(now);
        }
        if !pack.play {
            self.prompt_at = self.prompt_at.filter(|_| pack.ready);
        }
        let on = pack.play && pack.acts && !help && !self.shown(now) && scheme == Scheme::Keyboard;
        self.prompt_shown.set(now, on);
    }

    fn prompt_opacity(&self, now: Instant) -> f32 {
        let Some(at) = self.prompt_at else { return 0.0 };
        let gone = (now.saturating_duration_since(at + PROMPT_SHOWS).as_secs_f32() / PROMPT_FADE.as_secs_f32()).clamp(0.0, 1.0);
        (1.0 - gone) * self.prompt_shown.opacity(now)
    }

    pub(super) fn paint(&mut self, canvas: &Canvas, textures: &Textures, art: &mut Art, messages: &HashMap<String, String>, now: Instant) {
        let (layout, own) = Layout::new(canvas);
        let picture = on_picture(&layout, &own);
        let prompt = self.prompt_opacity(now);
        if prompt > 0.0 {
            let [x, y] = PROMPT_AT;
            picture.faded(prompt).actions_at(textures, &prompt_actions(grid_key_set()), x, y);
        }
        let opacity = self.fade.opacity(now);
        if opacity == 0.0 {
            return;
        }
        let ctx = canvas.painter.ctx().clone();
        let pack = self.pack;
        if self.detail_h == 0.0 && pack.ready {
            self.detail_h = detail_height(textures, messages, &pack.skills);
        }
        let Some((items, no_use, skills, weapons)) = art.inventory(&ctx, pack.set as usize) else { return };
        // dark on the left, where it is, clear on the right
        let screen = ctx.content_rect();
        let dim = own.faded(opacity);
        let mut mesh = Mesh::default();
        let stops = [(0.0, 0.62), (0.5, 0.4), (0.72, 0.0), (1.0, 0.0)];
        for (i, &(t, a)) in stops.iter().enumerate() {
            let x = screen.min.x + screen.width() * t;
            let colour = rgba(BLACK, a);
            mesh.vertices.push(Vertex { pos: Pos2::new(x, screen.min.y), uv: egui::epaint::WHITE_UV, color: colour });
            mesh.vertices.push(Vertex { pos: Pos2::new(x, screen.max.y), uv: egui::epaint::WHITE_UV, color: colour });
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k + 1, k);
            }
        }
        dim.painter.add(Shape::mesh(mesh));

        let c = picture.faded(opacity);
        plate(&c, GRID);
        let label = |text: &str, x: f32, y: f32| c.text(&textures.eng, text, x, y, 3.0, rgba(ACCENT, 1.0), Align::Left, true, false);
        label("WEAPONS", COLUMNS[0], 152.0);
        label("ITEMS", COLUMNS[1], 152.0);
        c.fill(COLUMNS[1] - 26.0, 196.0, 3.0, 3.0 * TILE + 2.0 * 20.0 + 4.0, rgba(ACCENT, 0.45));
        c.fill(84.0, 794.0, GRID[2] - 56.0, 3.0, rgba(ACCENT, 0.55));
        label("SKILLS", COLUMNS[0], 810.0);
        for cell in 0..6 {
            let [x, y, s] = place(cell);
            let live = pack.live(cell);
            tile(&c, x, y, s, pack.hand == Some(cell), live);
            let icon = c.faded(if live { 1.0 } else { 0.3 });
            self.icon(&icon, &items, &weapons, cell, x + 8.0, y + 2.0, s - 16.0);
            // an item slot w/ nothing in it shows 0, as the touch screen does
            let slot = pack.slots[cell].or((cell >= 3).then_some(Slot { count: 0, reserve: Some(0) }));
            if let Some(slot) = slot {
                counts(&c.faded(if live { 1.0 } else { 0.4 }), textures, cell, slot, x, y, s);
            }
        }
        for (i, skill) in pack.skills.iter().enumerate() {
            let [x, y, s] = place(6 + i);
            c.skill(&skills, *skill, [x, y], s);
        }
        if let Some((cell, at)) = self.refused {
            if now - at < REFUSED_SHOWS {
                let [x, y, s] = place(cell);
                let [w, h] = size(&no_use).map(|v| v as f32);
                c.faded(0.92).part(&no_use, [0.0, 0.0, w, h], x + s * 0.14, y + s * 0.1, s * 0.72, s * 0.72, Color32::WHITE);
            } else {
                self.refused = None;
            }
        }
        let focus = self.focus;
        if pack.live(focus) {
            let [x, y, s] = place(focus);
            c.selbox(x, y, s, s);
            self.detail(&c, textures, messages, &items, &weapons, &skills, focus);
        }
        let bar = bar(self.scheme, does(focus));
        super::low(&own.faded(opacity), &layout).actions(textures, &bar);
    }

    #[allow(clippy::too_many_arguments)]
    fn icon(&self, c: &Canvas, items: &TextureHandle, weapons: &TextureHandle, cell: usize, x: f32, y: f32, s: f32) {
        match cell {
            0..=2 => c.part(weapons, [cell as f32 * 256.0, 0.0, 256.0, 256.0], x, y, s, s, Color32::WHITE),
            _ => {
                // centred on the icon itself, the sheet at 4x
                let [cx, cy] = item_of(&self.pack, cell).1;
                let half = ITEM_SPAN / 2.0;
                c.part(items, [(cx - half) * 4.0, (cy - half) * 4.0, ITEM_SPAN * 4.0, ITEM_SPAN * 4.0], x + s * 0.0625, y + s * 0.0625, s * 0.875, s * 0.875, Color32::WHITE);
            }
        }
    }

    /// the right plate: the cell's big picture, its name, its counts or its effect
    #[allow(clippy::too_many_arguments)]
    fn detail(&self, c: &Canvas, textures: &Textures, messages: &HashMap<String, String>, items: &TextureHandle, weapons: &TextureHandle, skills: &TextureHandle, cell: usize) {
        let pack = &self.pack;
        let [dx, dy, dw, _] = DETAIL;
        plate(c, [dx, dy, dw, self.detail_h.max(DETAIL[3])]);
        let cx = dx + dw / 2.0;
        let name = match cell {
            0..=2 => SETS.get(pack.set as usize).and_then(|set| set[cell]).map_or_else(String::new, |weapon| one_line(messages, &format!("weapon_{weapon:02}"))),
            3..=5 => one_line(messages, item_of(pack, cell).0),
            _ => pack.skills[cell - 6].map_or_else(String::new, |skill| one_line(messages, &format!("skill_name_{:02}", skill.id as u32 * 3))),
        };
        if cell >= 6 {
            c.skill(skills, pack.skills[cell - 6], [cx - 100.0, dy + 50.0], 200.0);
        } else {
            self.icon(c, items, weapons, cell, cx - 120.0, dy + 44.0, 240.0);
        }
        let fit = |text: &str, most: f32| most.min(((dw - 70.0) / textures.eng.font.width(text).max(1.0) * 4.0).floor() / 4.0);
        let scale = fit(&name, 4.0);
        c.text(&textures.eng, &name, cx, dy + 300.0 + (4.0 - scale) * 8.0, scale, rgba(WHITE, 1.0), Align::Center, true, false);
        c.fill(dx + 40.0, dy + 378.0, dw - 80.0, 3.0, rgba(ACCENT, 0.7));
        match (cell, pack.slots.get(cell).copied().flatten()) {
            (6.., _) => {
                if let Some(skill) = pack.skills[cell - 6] {
                    // as CHARACTER SELECT: what it does, and at level 3 what that adds, lit; always
                    // at full size, the plate taller instead (mock 13)
                    for (i, (line, lit)) in skill_lines(textures, messages, skill).iter().enumerate() {
                        c.text(&textures.eng, line, cx, dy + SKILL_TOP + i as f32 * SKILL_STEP_Y, SKILL_SCALE, rgba(if *lit { ACCENT_HI } else { SOFT }, 1.0), Align::Center, true, false);
                    }
                    // its level, where a weapon says IN HAND (the game's "LV.n")
                    let level = one_line(messages, &format!("skill_level_{:02}", skill.level.clamp(1, 3)));
                    right(c, textures, &level, dx + dw - 30.0, dy + 24.0, 2.5, ACCENT_HI);
                }
            }
            (0..=2, Some(slot)) => match slot.reserve {
                Some(reserve) => {
                    right(c, textures, &slot.count.to_string(), cx - 30.0, dy + 410.0, 4.0, WHITE);
                    c.text(&textures.opt, "/", cx, dy + 410.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
                    c.text(&textures.opt, &reserve.to_string(), cx + 30.0, dy + 410.0, 4.0, rgba(WHITE, 1.0), Align::Left, true, false);
                }
                None => {
                    c.text(&textures.opt, ENDLESS_SIGN, cx, dy + 410.0, 4.0, rgba(WHITE, 1.0), Align::Center, true, false);
                }
            },
            (_, Some(slot)) => {
                right(c, textures, "x", cx - 20.0, dy + 420.0, 3.0, ACCENT);
                c.text(&textures.opt, &slot.count.to_string(), cx, dy + 410.0, 4.0, rgba(WHITE, 1.0), Align::Left, true, false);
            }
            _ => {}
        }
        if pack.hand == Some(cell) {
            right(c, textures, "IN HAND", dx + dw - 30.0, dy + 24.0, 2.5, ACCENT_HI);
        }
    }
}

/// a skill's effect on the right plate (mock 13): Font_eng at 3.0, lines 62 apart from the plate's
/// top + 400, wrapped at 530
const SKILL_SCALE: f32 = 3.0;
const SKILL_STEP_Y: f32 = 62.0;
const SKILL_TOP: f32 = 400.0;
const SKILL_WRAP: f32 = 530.0;

/// a skill's lines: what it does, and at level 3 what that adds (lit)
fn skill_lines(textures: &Textures, messages: &HashMap<String, String>, skill: Skill) -> Vec<(String, bool)> {
    let effect = |i: u32| one_line(messages, &format!("skill_pro_{:02}", skill.id as u32 * 3 + i));
    let wrapped = |text: &str| wrap(text, SKILL_WRAP, |line| textures.eng.font.width(line) * SKILL_SCALE);
    let mut lines: Vec<(String, bool)> = wrapped(&effect(0)).into_iter().map(|line| (line, false)).collect();
    if skill.level >= 3 {
        lines.extend(wrapped(&effect(2)).into_iter().map(|line| (line, true)));
    }
    lines
}

/// the right plate's height for the longest of these skills' texts: 40 under its last line, at
/// least the plate's own 560 (mock 13, "sized once" as the grid opens)
fn detail_height(textures: &Textures, messages: &HashMap<String, String>, skills: &[Option<Skill>; 3]) -> f32 {
    let lines = skills.iter().flatten().map(|&skill| skill_lines(textures, messages, skill).len()).max().unwrap_or(0);
    detail_height_for(lines)
}

fn detail_height_for(lines: usize) -> f32 {
    if lines == 0 {
        return DETAIL[3];
    }
    DETAIL[3].max(SKILL_TOP + SKILL_STEP_Y * (lines - 1) as f32 + 48.0 + 40.0)
}

/// the actions bar: on the keyboard Move, Equip or Use, Close (mock 13); on the controller (TYPE A,
/// mock 16 1b) Move, Select, Back. A skill does nothing: no Equip, no Select
fn bar(scheme: Scheme, does: Does) -> Vec<(Prompt, &'static str)> {
    if scheme == Scheme::Controller {
        let mut bar = vec![(Prompt::DPad, "Move")];
        if does != Does::Nothing {
            bar.push((Prompt::Button(labels::doing("A")), "Select"));
        }
        let opens = match inventory_prompt(false) {
            Prompt::Button(label) if label != labels::doing("B") => vec![label],
            _ => Vec::new(),
        };
        bar.push((Prompt::Buttons([vec![labels::doing("B")], opens].concat()), "Back"));
        return bar;
    }
    let controls = controls::now();
    let own = |own: Own, more: &str| match controls.own(own) {
        Bind::None => keys(&[more]),
        // the left mouse button is the pointer's here
        Bind::Mouse(zakuro::MouseButton::Left) => keys(&[more]),
        bind => keys(&[&super::super::bind_name(bind), more]),
    };
    let mut bar = vec![(circle_keys(), "Move")];
    match does {
        Does::Equip => bar.push((own(Own::Action, MOUSE_CLICK), "Equip")),
        Does::Use => bar.push((own(Own::Action, MOUSE_CLICK), "Use")),
        Does::Nothing => {}
    }
    bar.push((own(Own::Inventory, "Esc"), "Close"));
    bar
}

fn within([x, y, s]: [f32; 3], at: Pos2) -> bool {
    at.x >= x && at.x < x + s && at.y >= y && at.y < y + s
}

/// text ending at x (OpticalA for numbers, the game's font for words)
fn right(c: &Canvas, textures: &Textures, text: &str, x: f32, y: f32, scale: f32, colour: [u8; 3]) {
    let font = if text.chars().all(|ch| ch.is_ascii_digit() || ch == '/' || ch == '\u{221e}') { &textures.opt } else { &textures.eng };
    let width = font.font.width(text) * scale;
    c.text(font, text, x - width, y, scale, rgba(colour, 1.0), Align::Left, true, false);
}

/// MEDAL's plate: dark brown, a thin orange line, the top left and bottom right corners cut
fn plate(c: &Canvas, [x, y, w, h]: [f32; 4]) {
    let points = cut_by([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], 34.0);
    c.shade(&points, &[(y, rgba([44, 20, 6], 0.93)), (y + h, rgba([12, 5, 2], 0.93))], None);
    c.outline(&points, 3.0, rgba(ACCENT, 0.75));
}

/// our tile: dark and glossy w/ a thin orange rim; the one in hand filled orange
fn tile(c: &Canvas, x: f32, y: f32, s: f32, hand: bool, live: bool) {
    let c = c.faded(if live { 1.0 } else { 0.45 });
    let radius = CornerRadius::same((14.0 * c.k).round().clamp(0.0, 255.0) as u8);
    let r = c.rect(x, y, s, s);
    let stops: [(f32, Color32); 3] = if hand {
        [(0.0, rgba([255, 150, 40], 0.95)), (0.55, rgba([170, 70, 0], 0.9)), (1.0, rgba([110, 40, 0], 0.9))]
    } else {
        [(0.0, rgba([58, 32, 14], 1.0)), (0.55, rgba([24, 11, 4], 1.0)), (1.0, rgba([14, 6, 2], 1.0))]
    };
    // the fill in bands, the corners rounded by the rim's shape drawn over
    let inset = 3.0;
    let inner = |t0: f32, t1: f32, from: Color32, to: Color32| {
        let (top, bottom) = (y + inset + (s - 2.0 * inset) * t0, y + inset + (s - 2.0 * inset) * t1);
        let mut mesh = Mesh::default();
        let (l, rr) = (c.pos(x + inset, top).x, c.pos(x + s - inset, top).x);
        let (t, b) = (c.pos(0.0, top).y, c.pos(0.0, bottom).y);
        for (px, py, colour) in [(l, t, from), (rr, t, from), (rr, b, to), (l, b, to)] {
            mesh.vertices.push(Vertex { pos: Pos2::new(px, py), uv: egui::epaint::WHITE_UV, color: colour });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        c.painter.add(Shape::mesh(mesh));
    };
    c.painter.rect_filled(r.shrink(inset * c.k), radius, stops[0].1);
    inner(0.06, stops[1].0, stops[0].1, stops[1].1);
    inner(stops[1].0, 0.94, stops[1].1, stops[2].1);
    // the gloss on its top
    let gloss = c.rect(x + 6.0, y + 6.0, s - 12.0, s * 0.38);
    let mut mesh = Mesh::default();
    for (p, a) in [(gloss.left_top(), 0.16), (gloss.right_top(), 0.16), (gloss.right_bottom(), 0.0), (gloss.left_bottom(), 0.0)] {
        mesh.vertices.push(Vertex { pos: p, uv: egui::epaint::WHITE_UV, color: Color32::from_white_alpha((a * 255.0) as u8) });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    c.painter.add(Shape::mesh(mesh));
    let rim = if hand { rgba(ACCENT_HI, 1.0) } else { rgba(ACCENT, 0.5) };
    c.painter.rect_stroke(r, radius, Stroke::new(3.0 * c.k, rim), egui::StrokeKind::Inside);
}

/// a tile's counts at its bottom: loaded / reserve for a weapon, how many for an item
fn counts(c: &Canvas, textures: &Textures, cell: usize, slot: Slot, x: f32, y: f32, s: f32) {
    let scale = 2.5;
    let top = y + s - 16.0 * scale - 12.0;
    match (cell, slot.reserve) {
        (0..=2, Some(reserve)) => {
            right(c, textures, &slot.count.to_string(), x + s * 0.42, top, scale, WHITE);
            c.text(&textures.opt, "/", x + s * 0.5, top, scale, rgba(ACCENT, 1.0), Align::Center, true, false);
            right(c, textures, &reserve.to_string(), x + s - 14.0, top, scale, WHITE);
        }
        (0..=2, None) => right(c, textures, ENDLESS_SIGN, x + s - 14.0, top, scale, WHITE),
        _ => right(c, textures, &slot.count.to_string(), x + s - 14.0, top, scale, WHITE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(slots: [u32; 6], hand: u32) -> Pack {
        Pack::unpack(READY | ACTS | PLAY | hand << 4 | 4 << 8 | 4 << 12 | 3 << 16, slots, 0x1F_1F_45_06)
    }

    #[test]
    fn unpacks_what_the_game_hands_over() {
        let p = pack([1 | 11 << 1 | 14 << 13, 1 | 4 << 1 | ENDLESS << 13, 0, 1 | 2 << 1, 1, 0], 1);
        assert_eq!(p.hand, Some(1));
        assert_eq!((p.character, p.set, p.starts), (4, 4, 3));
        assert_eq!(p.slots[0], Some(Slot { count: 11, reserve: Some(14) }));
        assert_eq!(p.slots[1].unwrap().reserve, None, "endless");
        assert_eq!(p.slots[2], None);
        assert_eq!(p.skills[0], Some(Skill { id: 6, level: 1, owned: false }));
        assert_eq!(p.skills[1], Some(Skill { id: 5, level: 3, owned: false }));
        assert_eq!(p.skills[2], None);
        // weapons and skills can be chosen, items w/ some left, nothing that isn't there
        let live: Vec<bool> = (0..CELLS).map(|cell| p.live(cell)).collect();
        assert_eq!(live, [true, true, false, true, false, false, true, true, false]);
        // nothing before the game says it's ready
        let none = Pack::unpack(PLAY | 1 << 4, [1; 6], 0);
        assert_eq!((none.hand, none.slots[0], none.skills[0]), (None, None, None));
    }

    #[test]
    fn opens_on_the_hand_and_moves_without_wrapping() {
        let weapon = 1 | 5 << 1 | 5 << 13;
        let p = pack([weapon, weapon, weapon, 1 | 2 << 1, 1, 1 | 3 << 1], 1);
        assert_eq!(p.opening(), 1);
        let [up, left, down, right] = WAYS;
        assert_eq!(beside(&p, 0, up), None, "no wrap");
        assert_eq!(beside(&p, 0, right), Some(3));
        assert_eq!(beside(&p, 3, down), Some(5), "the empty grenade is skipped");
        assert_eq!(beside(&p, 5, down), Some(7), "no third skill");
        assert_eq!(beside(&p, 2, down), Some(6));
        assert_eq!(beside(&p, 6, right), Some(7));
        assert_eq!(beside(&p, 7, up), Some(2));
        assert_eq!(beside(&p, 3, left), Some(0));
        assert_eq!(beside(&p, 7, right), None);
        // nothing that way but far aside: it stays
        let bare = pack([weapon, weapon, weapon, 1, 1, 1], 0);
        assert_eq!(beside(&bare, 0, right), None, "not down to the skills");
        assert_eq!(beside(&bare, 2, right), None);
        // down from the herb past the empty grenades: the nearest below, not one beside it
        let herb = pack([weapon, weapon, weapon, 1 | 1 << 1, 1, 1], 0);
        assert_eq!(beside(&herb, 3, down), Some(2));
        // a grenade in hand with none left: the first weapon
        let empty = pack([weapon, weapon, weapon, 1, 1, 1], 4);
        assert_eq!(empty.opening(), 0);
    }

    #[test]
    fn grenade_slots_follow_the_mission() {
        let mut p = pack([1, 1, 1, 1, 1, 1], 0);
        // the user's mission: the flash grenade first, in slot 4
        p.grenades = [FLASH_GRENADE, HAND_GRENADE];
        assert_eq!((item_of(&p, 4).0, item_of(&p, 5).0), ("item_03", "item_02"));
        // one kind known: the other slot has the other
        p.grenades = [0, FLASH_GRENADE];
        assert_eq!((p.grenade(4), p.grenade(5)), (HAND_GRENADE, FLASH_GRENADE));
        p.grenades = [FLASH_GRENADE, 0];
        assert_eq!(p.grenade(5), HAND_GRENADE);
        // the proximity bomb, w/ a grenade and alone
        p.grenades = [HAND_GRENADE, PROXIMITY_BOMB];
        assert_eq!((item_of(&p, 4).0, item_of(&p, 5).0), ("item_02", "item_01"));
        p.grenades = [FLASH_GRENADE, PROXIMITY_BOMB];
        assert_eq!((item_of(&p, 4).0, item_of(&p, 5).0), ("item_03", "item_01"));
        p.grenades = [PROXIMITY_BOMB, HAND_GRENADE];
        assert_eq!((item_of(&p, 4).0, item_of(&p, 5).0), ("item_01", "item_02"));
        p.grenades = [PROXIMITY_BOMB, 0];
        assert_eq!((item_of(&p, 4).0, item_of(&p, 5).0), ("item_01", "item_02"));
        // 4-3 lists it twice: its pickups all go to slot 4
        p.grenades = [PROXIMITY_BOMB, PROXIMITY_BOMB];
        assert_eq!((item_of(&p, 4).0, item_of(&p, 5).0), ("item_01", "item_02"));
        // none known: as the sheet orders them
        p.grenades = [0, 0];
        assert_eq!((p.grenade(4), p.grenade(5)), (HAND_GRENADE, FLASH_GRENADE));
    }

    #[test]
    fn the_skill_plate_grows_for_long_texts_only() {
        assert_eq!(detail_height_for(0), 560.0);
        assert_eq!(detail_height_for(2), 560.0);
        assert_eq!(detail_height_for(4), 674.0, "HUNK's Smart Reload LV.3");
        assert_eq!(detail_height_for(7), 860.0, "the longest, level w/ the grid plate");
        assert_eq!(DETAIL[1] + detail_height_for(7), GRID[1] + GRID[3]);
    }

    #[test]
    fn d_pad_left_steps_between_grenades_only() {
        let grenade = |count: u32| 1 | count << 1;
        let weapon = 1 | 5 << 1 | ENDLESS << 13;
        let both = pack([weapon, weapon, 0, 0, grenade(2), grenade(1)], 0);
        assert_eq!(grenade_step(&both, Some(0)), Some(Some(4)), "from a weapon the first");
        assert_eq!(grenade_step(&both, Some(4)), Some(Some(5)));
        assert_eq!(grenade_step(&both, Some(5)), Some(Some(4)));
        let second = pack([weapon, 0, 0, 0, grenade(0), grenade(3)], 0);
        assert_eq!(grenade_step(&second, Some(0)), Some(Some(5)), "the only kind w/ some left");
        assert_eq!(grenade_step(&second, Some(5)), None, "in hand already: nothing, no sound");
        let none = pack([weapon, 0, 0, 0, grenade(0), 0], 0);
        assert_eq!(grenade_step(&none, Some(0)), Some(None), "none: the no sound");
    }

    #[test]
    fn the_start_prompt_names_the_inventory_while_tab_opens_it() {
        let help = (Prompt::Key("F1".into()), "Help");
        assert_eq!(prompt_actions(true), [help.clone(), (Prompt::Key("Tab".into()), "Inventory")]);
        assert_eq!(prompt_actions(false), [help]);
    }

    #[test]
    fn the_bar_follows_the_device() {
        let names = |bar: Vec<(Prompt, &'static str)>| bar.into_iter().map(|(_, name)| name).collect::<Vec<_>>();
        assert_eq!(names(bar(Scheme::Controller, Does::Equip)), ["Move", "Select", "Back"]);
        assert_eq!(bar(Scheme::Controller, Does::Use)[2].0, Prompt::Buttons(vec!["B", "Y"]));
        assert_eq!(names(bar(Scheme::Controller, Does::Nothing)), ["Move", "Back"]);
        assert_eq!(names(bar(Scheme::Keyboard, Does::Use)), ["Move", "Use", "Close"]);
    }

    #[test]
    fn a_pick_equips_weapons_and_grenades_uses_the_herb() {
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8].map(does), [Does::Equip, Does::Equip, Does::Equip, Does::Use, Does::Equip, Does::Equip, Does::Nothing, Does::Nothing, Does::Nothing]);
    }
}
