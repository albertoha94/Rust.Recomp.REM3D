//! The help screen (approved mock: screenshots/mock/m7/10_help.html; docs/DESIGN-CONTROLS.md): the
//! mission's controls on F1 or the controller's View, for the device used last, the control type in
//! use and the player's bindings. A drawing of the device over two columns of actions, their rows
//! made from the same table as OPTIONS > CONTROL > Details (options.rs).
//!
//! It opens over the title, the hub's main menu and a mission in play, which goes on behind it.
//! zakuro gives us the presses (take_help_presses) and, told that it's up (set_help_up), keeps the ones that close it from the game, and from a menu under it all of them.
//! overrides/menus.c says where the game is and plays its sounds. It shows the actions bar of the
//! game's own pause too, which has none; ours (hub/pause.rs) draws its own.

use std::time::Instant;

use zakuro::egui::{self, epaint::Vertex, Color32, CornerRadius, Mesh, Pos2, Rect, Shape, Stroke};
use zakuro::{Bind, Help, MouseButton, PadKind, Scheme};

use crate::controls::{self, Act, On, Own, Slot};
use crate::labels;

use super::hub::Layout;
use super::options::{details_rows, draw_glyph_low, type_a_pad, Glyph};
use super::screens::{Fade, Screens};
use super::{keys, menu_prompt, rgba, Align, Canvas, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, FACE, GREY_BUTTON, INK, PT, WHITE};

/// overrides/menus.c help_frame: where the game is | control type << 8
const SLOT_PLACE: usize = 63;
/// its sounds, beside the title's in SLOT_DIALOG_SOUND
const SOUND_OPEN: u32 = 8;
const SOUND_CLOSE: u32 = 16;

/// where it can open
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Title,
    Hub,
    Paused,
    Play,
}

impl Place {
    /// what the game's patches know; the title and the hub are the launcher's to tell
    fn of_the_game(value: u32) -> Option<Place> {
        match value & 0xFF {
            1 => Some(Place::Play),
            2 => Some(Place::Paused),
            _ => None,
        }
    }
}

/// what it shows: the device and the control type
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shows {
    keyboard: bool,
    control_type: u8,
}

type Row = (&'static str, Vec<Glyph>);

/// the two columns for a control type: Details' rows and what Details leaves out, each checked in
/// the game's code and in a mission. The action button is the one that shoots, when not aiming; A
/// uses the herb. TYPE C's weapon and herb rows are in Details, the port's own controls
fn rows(shows: Shows) -> [Vec<Row>; 2] {
    use Glyph::*;
    let Shows { keyboard, control_type } = shows;
    if type_a_pad(control_type, keyboard) {
        return type_a_pad_rows();
    }
    let c = control_type == 2;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let aim = if c { "L" } else { "R" };
    right.push(("Aim", vec![Button(aim), Plus, if keyboard { MouseMove } else { Circle("") }]));
    for (label, glyphs) in details_rows(control_type, keyboard) {
        match label {
            // these further down
            "Aim" | "Change Weapon" | "Use Herb" => {}
            "contoroller_settings_menu_04_08" | "contoroller_settings_menu_04_09" => right.push((label, glyphs)),
            _ => left.push((label, glyphs)),
        }
    }
    let own = |name: &str| details_rows(control_type, keyboard).into_iter().find(|row| row.0 == name);
    if c {
        left.push(("Quick Turn", vec![Button("D-pad up")]));
        left.extend(own("Change Weapon"));
        left.push(("Signals", vec![Button("D-pad down"), Plus, Button("A"), Button("B"), Button("X"), Button("Y")]));
    } else {
        // TYPE A on the keyboard: S pressed twice (overrides/keyboard.c), the key S is on, twice
        left.push(("Quick Turn", if keyboard && control_type == 0 { vec![Button("Circle pad down"), Button("Circle pad down")] } else { vec![Circle("d"), Plus, Button("B")] }));
        // the wheel too (overrides/type_c.c)
        let mut weapon = vec![Button("D-pad up"), Slash, Button("D-pad down")];
        if keyboard {
            weapon.extend([Slash, Wheel]);
        }
        left.push(("Change Weapon", weapon));
        left.push(("Signals", vec![Button("X"), Plus, DPad]));
    }
    // the keyboard's own Action key, never a shot (overrides/keyboard.c); on nothing, the game's: the shoot button while
    // not aiming
    right.push(("Action", if keyboard && action_key_set() { vec![On(Slot::Own(Own::Action))] } else { vec![Button(if c { "R" } else { "Y" })] }));
    if c {
        right.extend(own("Use Herb"));
    } else {
        right.push(("Use Herb", vec![Button("A")]));
    }
    right.push(("Dash (Wesker)", vec![Button("D-pad right")]));
    right.push(("Pause", if keyboard { vec![Key("Esc"), Slash, Button("Start")] } else { vec![Button("Start")] }));
    // on the keyboard the inventory grid's key takes Help's row (the user, 2026-12-20: F1 is in the
    // bar); the controller has no grid yet
    if keyboard {
        right.push(("Inventory", vec![On(Slot::Own(Own::Inventory))]));
    } else {
        right.push(("Help", vec![Key("View")]));
    }
    [left, right]
}

/// TYPE A on the controller w/ the port's layout (pad.rs; mock 16 2b): 9 rows on the left, moving
/// and fighting, 8 on the right, the items, the D-pad and the system
fn type_a_pad_rows() -> [Vec<Row>; 2] {
    use Glyph::*;
    let rows = details_rows(0, false);
    let a = |act| On(Slot::A(act));
    let row = |label: &str| rows.iter().find(|row| row.0 == label).cloned().expect("a TYPE A row");
    const WALK: &str = "contoroller_settings_menu_04_04";
    const RUN: &str = "contoroller_settings_menu_04_05";
    const STRAFE: &str = "contoroller_settings_menu_04_06";
    const SHOOT: &str = "contoroller_settings_menu_04_08";
    const RELOAD: &str = "contoroller_settings_menu_04_09";
    const ROTATE: &str = "contoroller_settings_menu_04_11";
    let left = vec![
        row(WALK),
        row(ROTATE),
        row(RUN),
        row(STRAFE),
        row("Aim"),
        row(SHOOT),
        row(RELOAD),
        ("Quick Turn", vec![Circle("d"), Plus, a(Act::Reload)]),
        ("Action", vec![a(Act::Action)]),
    ];
    let right = vec![
        ("Use Herb", vec![a(Act::Herb)]),
        ("Grenade", vec![a(Act::Grenade)]),
        ("Change Weapon", vec![a(Act::Previous), Slash, a(Act::Next)]),
        ("Signals", vec![a(Act::Signals), Plus, DPad]),
        ("Taunt", vec![a(Act::Taunt)]),
        ("Dash (Wesker)", vec![a(Act::Dash)]),
        ("Pause", vec![Button("Start")]),
        ("Inventory", vec![a(Act::Inventory)]),
    ];
    [left, right]
}

/// the keyboard's Action key is on something
fn action_key_set() -> bool {
    controls::now().own(Own::Action) != Bind::None
}

pub(super) struct HelpScreen {
    fade: Fade,
    up: Option<Place>,
    /// over what it opened last, while it fades out too
    over: Place,
    shows: Screens<Shows>,
    pause_bar: Fade,
}

impl HelpScreen {
    pub(super) fn new() -> HelpScreen {
        HelpScreen { fade: Fade::default(), up: None, over: Place::Title, shows: Screens::default(), pause_bar: Fade::default() }
    }

    /// takes its presses; place: where the launcher's own menus are, if they're where it opens.
    /// Whether it's over a menu, which takes no input meanwhile
    pub(super) fn update(&mut self, now: Instant, menu: Option<Place>, scheme: Scheme, blocked: bool) -> bool {
        let value = zakuro::frontend_value(SLOT_PLACE);
        let place = menu.or(Place::of_the_game(value));
        let (toggle, close) = zakuro::take_help_presses();
        // the inventory grid is up: F1 does nothing
        let toggle = toggle && !blocked;
        if let Some(sound) = self.step(now, place, toggle, close) {
            super::play(sound);
        }
        let shown = self.fade.opacity(now) > 0.0 || self.up.is_some();
        if self.up.is_some() {
            let shows = Shows { keyboard: scheme == Scheme::Keyboard, control_type: (value >> 8 & 0xFF) as u8 };
            self.shows.show(now, shows.keyboard as u32 | (shows.control_type as u32) << 1, shows, false);
        }
        if !shown {
            self.shows = Screens::default();
        }
        zakuro::set_help_up(match self.over {
            _ if !shown => Help::Away,
            Place::Play => Help::OverPlay,
            _ => Help::OverMenu,
        });
        self.pause_bar.set(now, place == Some(Place::Paused) && self.up.is_none());
        shown && self.over != Place::Play
    }

    /// up, or on its way out
    pub(super) fn shown(&self, now: Instant) -> bool {
        self.up.is_some() || self.fade.opacity(now) > 0.0
    }

    /// up over a mission in play, where Tab leaves it for the inventory grid
    pub(super) fn up_over_play(&self) -> bool {
        self.up == Some(Place::Play)
    }

    /// goes w/o a sound of its own: the grid opening over the mission plays its own
    pub(super) fn leave_for_grid(&mut self, now: Instant) {
        if self.up.take().is_some() {
            self.fade.set(now, false);
        }
    }

    /// what's left of the bar of the menu under it: help shows its own there
    pub(super) fn bar_left(&self, now: Instant) -> f32 {
        1.0 - self.fade.opacity(now)
    }

    /// opens and closes; the sound to play
    fn step(&mut self, now: Instant, place: Option<Place>, toggle: bool, close: bool) -> Option<u32> {
        if let Some(up) = self.up {
            // what it's over went: so does it
            let gone = place != Some(up);
            if !gone && !toggle && !close {
                return None;
            }
            self.up = None;
            self.fade.set(now, false);
            return (!gone).then_some(SOUND_CLOSE);
        }
        // not while it still fades out; not over the pause: help is for play (the user, 2026-12-20)
        let place = place.filter(|&place| toggle && place != Place::Paused && self.fade.opacity(now) == 0.0)?;
        (self.up, self.over) = (Some(place), place);
        self.fade.set(now, true);
        Some(SOUND_OPEN)
    }

    pub(super) fn paint(&mut self, canvas: &Canvas, textures: &Textures, label: &dyn Fn(&'static str) -> String, now: Instant, scheme: Scheme) {
        let (layout, own) = Layout::new(canvas);
        let bar = self.pause_bar.opacity(now);
        if bar > 0.0 {
            super::hub::low(&own.faded(bar), &layout).actions(textures, &pause_actions(scheme));
        }
        let opacity = self.fade.opacity(now);
        if opacity == 0.0 {
            return;
        }
        let over_menu = self.over != Place::Play;
        let own = own.faded(opacity);
        own.painter.rect_filled(own.painter.ctx().content_rect(), 0.0, rgba(BLACK, if over_menu { 0.62 } else { 0.5 }));
        own.part3(&textures.option, GREY_BUTTON, 8.0, -6.0, -8.0, layout.w + 12.0, 128.0);
        own.fill(0.0, 118.0, layout.w, PT, rgba(ACCENT, 0.55));
        let panel = [layout.w / 2.0 - PANEL_W / 2.0, 142.0 + layout.y / 2.0, PANEL_W, PANEL_H];
        own.plate(panel, rgba([8, 4, 1], if over_menu { 0.93 } else { 0.8 }));
        let low = super::hub::low(&own, &layout);
        for (shows, opacity) in self.shows.layers(now) {
            let part = own.faded(opacity);
            // the grid's key: Tab on the keyboard, Y w/ TYPE A's controller layout
            let inventory = self.over == Place::Play && if shows.keyboard { grid_key_set() } else { type_a_pad(shows.control_type, false) };
            draw(&part, textures, label, panel, shows, if shows.keyboard { Scheme::Keyboard } else { Scheme::Controller });
            low.faded(opacity).actions(textures, &actions(shows.keyboard, inventory));
        }
    }
}

/// closed by the same keys and Back; over a mission in play Tab on the keyboard (mock 14), Y on the
/// controller in TYPE A (mock 16 3), goes to the inventory grid: only there, so the bar shows keys
/// that work
fn actions(keyboard: bool, inventory: bool) -> Vec<(Prompt, &'static str)> {
    let prompt = if keyboard { keys(&["F1", "Esc"]) } else { Prompt::Buttons(vec![labels::doing("View"), labels::doing("B")]) };
    let mut actions = vec![(prompt, "Back")];
    if inventory {
        actions.insert(0, (inventory_prompt(keyboard), "Inventory"));
    }
    actions
}

/// the key or the button that opens and closes the inventory grid, as the bars have it
pub(super) fn inventory_prompt(keyboard: bool) -> Prompt {
    let controls = controls::now();
    if keyboard {
        return Prompt::Key(super::bind_name(controls.own(Own::Inventory)));
    }
    match controls.get(Slot::A(Act::Inventory)) {
        On::Pad(button) => Prompt::Button(labels::doing(controls::place(button))),
        _ => Prompt::Button(super::NOT_SET),
    }
}

/// the keyboard's key for the inventory grid (hub/inventory.rs) is on something
pub(super) fn grid_key_set() -> bool {
    controls::now().own(Own::Inventory) != Bind::None
}

/// the pause's list (mock 6e, 6f); w/o Help since 2026-12-20: help opens in play, not in the pause
fn pause_actions(scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    vec![(menu_prompt("A", scheme), "Select"), (menu_prompt("B", scheme), "Resume")]
}

pub(super) fn help_prompt(scheme: Scheme) -> Prompt {
    match scheme {
        Scheme::Keyboard => Prompt::Key("F1".into()),
        Scheme::Controller => Prompt::Button(labels::doing("View")),
    }
}

/// a menu's bar where help opens: Help before its last, Back or Quit
pub(super) fn with_help(mut actions: Vec<(Prompt, &'static str)>, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    let at = actions.len().saturating_sub(1);
    actions.insert(at, (help_prompt(scheme), "Help"));
    actions
}

const PANEL_W: f32 = 1740.0;
const PANEL_H: f32 = 858.0;
/// from the panel's top to the rows
const ROWS_AT: f32 = 332.0;
/// between a row's label and its glyphs, and after each glyph
const AFTER_LABEL: f32 = 28.0;
const BETWEEN: f32 = 12.0;
/// between the columns
const GAP: f32 = 170.0;
const GAP_LEAST: f32 = 36.0;
/// left and right of the rows, together
const SIDES: f32 = 72.0;
/// a row's room at full size: 8 rows' pitch
const ROOM: f32 = 64.0;

fn draw(canvas: &Canvas, textures: &Textures, label: &dyn Fn(&'static str) -> String, [px, py, pw, ph]: [f32; 4], shows: Shows, scheme: Scheme) {
    let cx = px + pw / 2.0;
    canvas.text(&textures.opt, if shows.keyboard { "KEYBOARD AND MOUSE" } else { "CONTROLLER" }, cx, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    canvas.text(&textures.eng, &label(TYPES[shows.control_type.min(3) as usize]), px + pw - 145.0, py + 12.0, 4.0, rgba(WHITE, 1.0), Align::Center, true, false);
    let columns = rows(shows);
    let mut lit = lit(&columns, shows.keyboard);
    // the bar's key is the mission's too: F1 (Back, it opens help)
    if shows.keyboard {
        lit.push("F1".to_owned());
    }
    // and View on the controller (Back), where no row has it
    if !shows.keyboard {
        lit.push("View".to_owned());
    }
    let on = |name: &str| lit.iter().any(|lit| lit == name);
    if shows.keyboard {
        let x = cx - 569.0;
        canvas.keyboard(textures, x, py + 14.0, &on);
        canvas.big_mouse(x + 878.0, py + 14.0, on(MOUSE_LEFT), on(MOUSE_RIGHT), on(MOUSE_WHEEL));
    } else {
        match zakuro::pad_kind() {
            PadKind::Xbox => canvas.xbox(textures, cx - 590.0 * PAD_K / 2.0, py + 4.0, &on),
            kind => canvas.pad_picture(textures, kind, cx, py, &on, type_a_pad(shows.control_type, false)),
        }
    }
    let top = py + ROWS_AT;
    canvas.fill(px + 40.0, top, pw - 80.0, PT, rgba(ACCENT, 0.55));

    // the labels right-aligned on each column's axis, the pair centred on the panel
    let mut unseen = canvas.clone();
    unseen.painter.set_invisible();
    let [labels, glyphs] = measured(&unseen, textures, label, &columns, scheme);
    let wide = labels[0] + labels[1] + glyphs[0] + glyphs[1];
    let pitch = ((ph - ROWS_AT - 14.0) / columns[0].len().max(columns[1].len()) as f32).min(76.0);
    // the size of OPTIONS' rows; smaller when long key names would leave the panel, or when more
    // than 8 rows a column would have a row's glyphs touch the next (mock 16: the room 8 rows have)
    let k = ((pw - SIDES - GAP_LEAST - 2.0 * AFTER_LABEL) / wide).min(pitch / ROOM).min(1.0);
    let (labels, glyphs) = (labels.map(|w| w * k), glyphs.map(|w| w * k));
    let sum = wide * k + 2.0 * AFTER_LABEL;
    let gap = (pw - SIDES - sum).clamp(GAP_LEAST, GAP);
    let mut x = cx - (sum + gap) / 2.0;
    for (i, column) in columns.iter().enumerate() {
        let axis = x + labels[i];
        for (j, (name, row)) in column.iter().enumerate() {
            let yc = top + 4.0 + pitch * (j as f32 + 0.5);
            let name = label(name);
            let width = textures.eng.font.width(&name) * 4.0;
            let mut part = canvas.clone();
            part.origin = canvas.pos(axis, yc);
            part.k *= k;
            part.text(&textures.eng, &name, -width, -31.0, 4.0, rgba(ACCENT, 1.0), Align::Left, true, false);
            row_glyphs(&part, textures, row, AFTER_LABEL / k, 0.0, scheme);
        }
        x = axis + AFTER_LABEL + glyphs[i] + gap;
    }
}

/// the widest label and the widest glyphs of each column
fn measured(unseen: &Canvas, textures: &Textures, label: &dyn Fn(&'static str) -> String, columns: &[Vec<Row>; 2], scheme: Scheme) -> [[f32; 2]; 2] {
    let widest = |widths: &mut dyn Iterator<Item = f32>| widths.fold(0.0, f32::max);
    let of = |i: usize| {
        (
            widest(&mut columns[i].iter().map(|(name, _)| textures.eng.font.width(&label(name)) * 4.0)),
            widest(&mut columns[i].iter().map(|(_, row)| row_glyphs(unseen, textures, row, 0.0, 0.0, scheme))),
        )
    };
    let (a, b) = (of(0), of(1));
    [[a.0, b.0], [a.1, b.1]]
}

/// a row's glyphs from x on; their width
fn row_glyphs(canvas: &Canvas, textures: &Textures, row: &[Glyph], x: f32, yc: f32, scheme: Scheme) -> f32 {
    let mut at = x;
    for glyph in row {
        // the key clusters and the round buttons stay off the next row's
        at += draw_glyph_low(canvas, textures, *glyph, at, yc, scheme, 29.0, 54.0) + BETWEEN;
    }
    at - BETWEEN - x
}

const TYPES: [&str; 4] = ["contoroller_settings_menu_04_01", "contoroller_settings_menu_04_02", "contoroller_settings_menu_04_03", "contoroller_settings_menu_04_14"];

const MOUSE_LEFT: &str = "mouse left";
const MOUSE_RIGHT: &str = "mouse right";
const MOUSE_WHEEL: &str = "mouse wheel";
const CIRCLE: [&str; 4] = ["Circle pad up", "Circle pad left", "Circle pad down", "Circle pad right"];

/// the keys, or the controller's parts, the rows use, as the drawings name them: the parts by
/// their places, in the Xbox controller's names
fn lit(columns: &[Vec<Row>; 2], keyboard: bool) -> Vec<String> {
    let mut lit = Vec::new();
    let controls = controls::now();
    let mut add = |button: &'static str| {
        // Start stays Menu on a controller
        let slot = if keyboard { Slot::Key(button) } else { Slot::Pad(button) };
        lit.push(if !keyboard && button == "Start" { "Menu".to_owned() } else { lit_part(controls.get(slot), false) })
    };
    for glyph in columns.iter().flatten().flat_map(|(_, row)| row) {
        match *glyph {
            Glyph::Button(button) => add(button),
            Glyph::DPad => ["D-pad up", "D-pad left", "D-pad down", "D-pad right"].into_iter().for_each(&mut add),
            Glyph::Circle(_) if keyboard => CIRCLE.into_iter().for_each(&mut add),
            _ => {}
        }
    }
    for glyph in columns.iter().flatten().flat_map(|(_, row)| row) {
        match *glyph {
            Glyph::Key(key) => lit.push(if keyboard { key } else { labels::place(zakuro::pad_kind(), key) }.to_owned()),
            Glyph::Wheel => lit.push(MOUSE_WHEEL.to_owned()),
            Glyph::Circle(_) if !keyboard => lit.push("LS".to_owned()),
            Glyph::RightStick => lit.push("RS".to_owned()),
            Glyph::On(slot) => lit.push(lit_part(controls.get(slot), matches!(slot, Slot::A(_)))),
            _ => {}
        }
    }
    lit
}

/// what the drawings call the key or the part a control is on
fn lit_part(on: On, by_meaning: bool) -> String {
    match on {
        On::Nothing => String::new(),
        On::Bind(Bind::Mouse(MouseButton::Left)) => MOUSE_LEFT.to_owned(),
        On::Bind(Bind::Mouse(MouseButton::Right)) => MOUSE_RIGHT.to_owned(),
        On::Bind(bind) => super::bind_name(bind),
        On::Pad(button) => {
            let place = controls::place(button);
            if by_meaning { labels::place(zakuro::pad_kind(), place) } else { place }.to_owned()
        }
    }
}

// the drawings
const KEY_W: f32 = 64.0;
const KEY_H: f32 = 57.0;
const KEY_GAP: f32 = 8.0;
/// between the tops of two rows of keys
const KEY_ROW: f32 = 62.0;
const PAD_K: f32 = 0.817;
/// parts the list doesn't use
const DIM: [u8; 3] = [112, 62, 20];
const SIDE: [u8; 3] = [58, 30, 12];

/// the left of a keyboard, up to P and down to Ctrl (mock 30): name, x, row, width
fn keyboard_keys() -> Vec<(String, f32, f32, f32)> {
    let mut all = vec![("Esc".to_owned(), 0.0, 0.0, 100.0), ("Tab".to_owned(), 0.0, 1.0, 100.0), ("Caps".to_owned(), 0.0, 2.0, 120.0), ("Shift".to_owned(), 0.0, 3.0, 152.0), ("Ctrl".to_owned(), 0.0, 4.0, 120.0)];
    all.extend((0..4).map(|i| (format!("F{}", i + 1), 180.0 + i as f32 * 80.0, 0.0, 72.0)));
    for (row, (letters, from)) in [("QWERTYUIOP", 108.0), ("ASDFGHJKL", 128.0), ("ZXCVBNM", 160.0)].into_iter().enumerate() {
        all.extend(letters.chars().enumerate().map(|(i, letter)| (letter.to_string(), from + i as f32 * (KEY_W + KEY_GAP), row as f32 + 1.0, KEY_W)));
    }
    all
}

// the Xbox controller from the front and a little above, half of it: the outline made for RE4's
// controls picture, in its own units (669, 326 is its top left corner, 590 x 392)
const BODY: [[f32; 2]; 16] = [
    [964.0, 424.0], [1054.0, 420.0], [1090.0, 410.0], [1130.0, 404.0], [1165.0, 418.0], [1199.0, 456.0], [1210.0, 475.0], [1243.0, 584.0],
    [1249.0, 639.0], [1244.0, 665.0], [1232.0, 686.0], [1207.0, 704.0], [1184.0, 710.0], [1155.0, 708.0], [1071.0, 684.0], [964.0, 684.0],
];
const TRIGGER: [[f32; 2]; 7] = [[1098.0, 430.0], [1102.0, 388.0], [1110.0, 352.0], [1126.0, 334.0], [1146.0, 338.0], [1158.0, 366.0], [1166.0, 430.0]];
const BUMPER: [[f32; 2]; 10] = [
    [1052.0, 421.0], [1090.0, 407.0], [1130.0, 400.0], [1170.0, 410.0], [1200.0, 440.0], [1214.0, 470.0], [1198.0, 466.0], [1168.0, 440.0], [1125.0, 428.0], [1082.0, 430.0],
];
const BODY_TOP: [[f32; 2]; 9] = [[964.0, 420.0], [1060.0, 416.0], [1150.0, 400.0], [1215.0, 440.0], [1230.0, 520.0], [1150.0, 470.0], [1075.0, 458.0], [1060.0, 478.0], [964.0, 482.0]];
const BODY_LOW: [[f32; 2]; 7] = [[1250.0, 560.0], [1260.0, 720.0], [964.0, 720.0], [964.0, 668.0], [1050.0, 664.0], [1160.0, 618.0], [1222.0, 566.0]];
const PAD_MIDDLE: f32 = 964.0;

fn mirrored(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    points.iter().map(|&[x, y]| [2.0 * PAD_MIDDLE - x, y]).collect()
}

/// a half and its mirror image as one outline
fn both(half: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut points = half.to_vec();
    points.extend(mirrored(half).into_iter().rev());
    points.dedup();
    if points.first() == points.last() {
        points.pop();
    }
    points
}

/// a closed curve thru the points (Catmull-Rom), in short lines
fn curve(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = points.len();
    let mut out = Vec::new();
    for i in 0..n {
        let [a, b, c, d] = [n - 1, 0, 1, 2].map(|off| points[(i + off) % n]);
        for step in 0..6 {
            let t = step as f32 / 6.0;
            out.push([0, 1].map(|k| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)));
        }
    }
    out
}

/// where a height crosses an outline, in pairs, inside between each
fn spans(points: &[[f32; 2]], y: f32) -> Vec<[f32; 2]> {
    let mut xs: Vec<f32> = (0..points.len())
        .filter_map(|i| {
            let ([ax, ay], [bx, by]) = (points[i], points[(i + 1) % points.len()]);
            ((ay > y) != (by > y)).then(|| ax + (bx - ax) * (y - ay) / (by - ay))
        })
        .collect();
    xs.sort_by(f32::total_cmp);
    xs.chunks_exact(2).map(|pair| [pair[0], pair[1]]).collect()
}

/// what two sets of spans share
fn shared(a: &[[f32; 2]], b: &[[f32; 2]]) -> Vec<[f32; 2]> {
    a.iter().flat_map(|a| b.iter().map(|b| [a[0].max(b[0]), a[1].min(b[1])])).filter(|[from, to]| to > from).collect()
}

fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)).round() as u8)
}

impl Canvas {
    /// the panel and its control type tab
    fn plate(&self, [x, y, w, h]: [f32; 4], fill: Color32) {
        let round = |r: f32| (r * self.k).round().clamp(0.0, 255.0) as u8;
        let (r, rim) = (round(26.0), Stroke::new(4.0 * self.k, rgba(ACCENT, 1.0)));
        self.painter.rect(self.rect(x, y, w, h), r, fill, rim, egui::StrokeKind::Inside);
        self.painter.rect(self.rect(x + w - 290.0, y, 290.0, 84.0), CornerRadius { nw: 0, ne: r, sw: r, se: 0 }, rgba(ACCENT, 0.34), rim, egui::StrokeKind::Inside);
    }

    fn keyboard(&self, textures: &Textures, x: f32, y: f32, on: &dyn Fn(&str) -> bool) {
        for (name, kx, row, w) in keyboard_keys() {
            self.faded(if on(&name) { 1.0 } else { 0.26 }).keycap_wide(&textures.eng, &name, x + kx, y + row * KEY_ROW, w, KEY_H, 3.0);
        }
    }

    /// any outline filled, each height its own colour, only where `within` is if there's one; its
    /// slanted edges blend over a pixel
    fn filled(&self, points: &[[f32; 2]], within: Option<&[[f32; 2]]>, colour: impl Fn(f32) -> Color32) {
        let (top, bottom) = points.iter().fold((f32::MAX, f32::MIN), |(top, bottom), p| (top.min(p[1]), bottom.max(p[1])));
        let line = 1.0 / self.k;
        let mut mesh = Mesh::default();
        for i in 0..((bottom - top) / line).ceil() as usize {
            let y = top + i as f32 * line;
            let middle = y + line / 2.0;
            let mut across = spans(points, middle);
            if let Some(within) = within {
                across = shared(&across, &spans(within, middle));
            }
            let colour = colour(middle);
            for [from, to] in across {
                let first = mesh.vertices.len() as u32;
                let soft = (line / 2.0).min((to - from) / 2.0);
                for (at, colour) in [(from - soft, Color32::TRANSPARENT), (from + soft, colour), (to - soft, colour), (to + soft, Color32::TRANSPARENT)] {
                    for y in [y, y + line] {
                        mesh.vertices.push(Vertex { pos: self.pos(at, y), uv: egui::epaint::WHITE_UV, color: colour });
                    }
                }
                for part in 0..3 {
                    let a = first + 2 * part;
                    mesh.add_triangle(a, a + 1, a + 2);
                    mesh.add_triangle(a + 1, a + 2, a + 3);
                }
            }
        }
        if !mesh.is_empty() {
            self.painter.add(Shape::mesh(mesh));
        }
    }

    /// a shape drawn in strips, from one colour at the top to another at the bottom
    fn graded(&self, y: f32, h: f32, from: [u8; 3], to: [u8; 3], draw: impl Fn(&Canvas, Color32)) {
        let strips = ((h * self.k / 3.0).ceil() as usize).clamp(1, 24);
        let clip = self.painter.clip_rect();
        for i in 0..strips {
            let edge = |i: usize| if i == 0 { clip.min.y } else if i == strips { clip.max.y } else { (self.origin.y + (y + h * i as f32 / strips as f32) * self.k).round() };
            let mut strip = self.clone();
            strip.painter.set_clip_rect(clip.intersect(Rect::from_min_max(Pos2::new(clip.min.x, edge(i)), Pos2::new(clip.max.x, edge(i + 1)))));
            draw(&strip, rgba(blend(from, to, (i as f32 + 0.5) / strips as f32), 1.0));
        }
    }

    fn dot(&self, x: f32, y: f32, r: f32, fill: Color32) {
        self.painter.circle_filled(self.pos(x, y), r * self.k, fill);
    }

    fn ring(&self, x: f32, y: f32, r: f32, fill: Color32, width: f32, rim: Color32) {
        self.painter.circle(self.pos(x, y), r * self.k, fill, Stroke::new(width * self.k, rim));
    }

    /// the mouse beside the keyboard, 260 x 304: its used buttons lit, arrows for moving it
    fn big_mouse(&self, x: f32, y: f32, left: bool, right: bool, wheel: bool) {
        let hi = rgba(ACCENT_HI, 1.0);
        let round = |r: f32| (r * self.k).round().clamp(0.0, 255.0) as u8;
        let (bx, by, bw, bh, r) = (x + 50.0, y + 22.0, 160.0, 260.0, round(76.0));
        self.graded(by, bh, FACE, INK, |canvas, colour| {
            canvas.painter.rect_filled(canvas.rect(bx, by, bw, bh), r, colour);
        });
        for (on, at) in [(left, bx), (right, bx + bw / 2.0)] {
            let (from, to) = if on { (ACCENT_HI, ACCENT) } else { (INK, INK) };
            // the body's own outline, cut to the button
            let mut button = self.clone();
            button.painter.set_clip_rect(self.painter.clip_rect().intersect(self.rect(at, by, bw / 2.0, 100.0)));
            button.graded(by, 100.0, from, to, |canvas, colour| {
                canvas.painter.rect_filled(canvas.rect(bx, by, bw, bh), r, colour);
            });
        }
        self.fill(bx, by + 97.0, bw, 6.0, rgba(INK, 1.0));
        self.fill(bx + bw / 2.0 - 3.0, by, 6.0, 100.0, rgba(INK, 1.0));
        self.fill(bx, by + 98.5, bw, 3.0, hi);
        let (fill, rim) = if wheel { (hi, Stroke::new(5.0 * self.k, rgba(INK, 1.0))) } else { (rgba(INK, 1.0), Stroke::new(3.0 * self.k, rgba(ACCENT, 0.6))) };
        self.painter.rect(self.rect(x + 117.0, y + 52.0, 26.0, 50.0), round(13.0), fill, rim, egui::StrokeKind::Middle);
        self.painter.rect_stroke(self.rect(bx, by, bw, bh), r, Stroke::new(4.0 * self.k, hi), egui::StrokeKind::Middle);
        for arrow in [[[14.0, 152.0], [34.0, 134.0], [34.0, 170.0]], [[246.0, 152.0], [226.0, 134.0], [226.0, 170.0]], [[130.0, 0.0], [112.0, 14.0], [148.0, 14.0]], [[130.0, 304.0], [112.0, 290.0], [148.0, 290.0]]] {
            let points = arrow.iter().map(|&[ax, ay]| self.pos(x + ax, y + ay)).collect();
            self.painter.add(Shape::convex_polygon(points, hi, Stroke::NONE));
        }
    }

    /// the Xbox controller, its used parts lit
    fn xbox(&self, textures: &Textures, x: f32, y: f32, on: &dyn Fn(&str) -> bool) {
        // in the drawing's own units
        let mut pad = self.clone();
        pad.k *= PAD_K;
        pad.origin = self.pos(x - 669.0 * PAD_K, y - 326.0 * PAD_K);
        let (hi, ink, side, dim) = (rgba(ACCENT_HI, 1.0), rgba(INK, 1.0), rgba(SIDE, 1.0), rgba(DIM, 1.0));
        let dark = [48, 24, 8];
        let rim = |name: &str| if on(name) { hi } else { dim };
        let used = |name: &str| if on(name) { (ACCENT_HI, ACCENT) } else { (DIM, dark) };
        let dpad = ["D-pad up", "D-pad left", "D-pad down", "D-pad right"].iter().any(|arm| on(arm));
        let shoulder = |points: &[[f32; 2]], name: &str| {
            let (from, to) = used(name);
            let (top, bottom) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            pad.filled(points, None, |y| rgba(blend(from, to, (y - top) / (bottom - top)), 1.0));
            let line = points.iter().map(|&[x, y]| pad.pos(x, y)).collect();
            pad.painter.add(Shape::closed_line(line, Stroke::new(4.0 * pad.k, ink)));
        };
        shoulder(&mirrored(&TRIGGER), "LT");
        shoulder(&TRIGGER, "RT");
        let body = curve(&both(&BODY));
        let outline = body.iter().map(|&[x, y]| pad.pos(x, y)).collect();
        pad.painter.add(Shape::closed_line(outline, Stroke::new(10.0 * pad.k, hi)));
        pad.filled(&body, None, |y| rgba(blend([74, 40, 16], [24, 11, 4], (y - 404.0) / 306.0), 1.0));
        pad.filled(&both(&BODY_TOP), Some(&body), |y| rgba(blend([112, 64, 28], [62, 33, 13], (y - 400.0) / 120.0), 1.0));
        pad.filled(&both(&BODY_LOW), Some(&body), |_| rgba([16, 8, 3], 0.75));
        shoulder(&mirrored(&BUMPER), "LB");
        shoulder(&BUMPER, "RB");
        pad.ring(964.0, 478.0, 23.0, ink, 4.0, dim);
        for (cx, name) in [(918.0, "View"), (1010.0, "Menu")] {
            pad.dot(cx, 550.0, 17.0, side);
            pad.ring(cx, 546.0, 16.0, ink, 3.5, rim(name));
            pad.system_sign(name, cx, 546.0, 1.0, rim(name));
        }
        for (cx, cy, name) in [(790.0, 540.0, "LS"), (1045.0, 625.0, "RS")] {
            let (from, to) = used(name);
            pad.dot(cx, cy, 43.0, rgba([8, 4, 1], 1.0));
            pad.dot(cx, cy + 8.0, 35.0, side);
            pad.ring(cx, cy, 34.0, ink, 5.0, rim(name));
            pad.graded(cy - 24.0, 46.0, from, to, |canvas, colour| canvas.dot(cx, cy - 1.0, 23.0, colour));
        }
        pad.dot(880.0, 625.0, 52.0, rgba([8, 4, 1], 1.0));
        for (down, colour) in [(7.0, side), (0.0, if dpad { hi } else { dim })] {
            pad.fill(867.0, 585.0 + down, 26.0, 80.0, colour);
            pad.fill(840.0, 612.0 + down, 80.0, 26.0, colour);
        }
        for (cx, cy, name) in [(1130.0, 500.0, "Y"), (1174.0, 542.0, "B"), (1130.0, 584.0, "A"), (1086.0, 542.0, "X")] {
            pad.dot(cx, cy + 6.0, 23.0, side);
            pad.ring(cx, cy, 22.0, ink, 4.0, rim(name));
            if on(name) {
                pad.graded(cy - 20.0, 40.0, ACCENT_HI, ACCENT, |canvas, colour| canvas.dot(cx, cy, 20.0, colour));
            }
            let colour = if on(name) { INK } else { DIM };
            self.text(&textures.opt, name, x + (cx - 669.0) * PAD_K + 1.0, y + (cy - 326.0) * PAD_K - 15.0, 2.0, rgba(colour, 1.0), Align::Center, false, false);
        }
    }

    /// what's on the View and Menu buttons: two windows, three lines; k: a unit of the drawing
    pub(super) fn system_sign(&self, name: &str, cx: f32, cy: f32, k: f32, colour: Color32) {
        if name == "Menu" {
            for dy in [-6.0, 0.0, 6.0] {
                self.fill(cx - 8.0 * k, cy + (dy - 1.3) * k, 16.0 * k, 2.6 * k, colour);
            }
            return;
        }
        for (dx, dy) in [(-9.0, -8.0), (-4.0, -3.0)] {
            self.painter.rect(self.rect(cx + dx * k, cy + dy * k, 12.0 * k, 9.0 * k), 0, rgba(INK, 1.0), Stroke::new(2.6 * k * self.k, colour), egui::StrokeKind::Middle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::screens::SCREEN_FADE;
    use super::*;

    const ALL: [Shows; 8] = {
        let mut all = [Shows { keyboard: false, control_type: 0 }; 8];
        let mut i = 0;
        while i < 8 {
            all[i] = Shows { keyboard: i >= 4, control_type: i as u8 % 4 };
            i += 1;
        }
        all
    };

    #[test]
    fn it_opens_and_closes_where_it_should() {
        let start = Instant::now();
        let mut help = HelpScreen::new();
        assert_eq!(help.step(start, None, true, false), None, "nowhere to open");
        assert_eq!(help.step(start, Some(Place::Play), false, true), None, "only its own key opens it");
        assert_eq!(help.step(start, Some(Place::Play), true, false), Some(SOUND_OPEN));
        assert_eq!(help.step(start, Some(Place::Play), false, false), None);
        let closed = start + 2 * SCREEN_FADE;
        assert_eq!(help.step(closed, Some(Place::Play), false, true), Some(SOUND_CLOSE));
        // a press while it fades out is nothing
        assert_eq!(help.step(closed + SCREEN_FADE / 2, Some(Place::Play), true, false), None);
        let later = closed + 2 * SCREEN_FADE;
        assert_eq!(help.step(later, Some(Place::Paused), true, false), None, "not over the pause");
        assert_eq!(help.step(later, Some(Place::Play), true, false), Some(SOUND_OPEN));
        assert_eq!(help.step(later, Some(Place::Play), true, false), Some(SOUND_CLOSE), "the key that opened it closes it");
        assert!(pause_actions(Scheme::Keyboard).iter().all(|(_, label)| *label != "Help"));
    }

    #[test]
    fn it_goes_with_what_it_is_over() {
        let start = Instant::now();
        let mut help = HelpScreen::new();
        help.step(start, Some(Place::Play), true, false);
        // paused under it: it goes, w/o a sound, and doesn't come up over the pause
        assert_eq!(help.step(start, None, false, false), None);
        assert_eq!(help.up, None);
        assert_eq!(help.step(start + 2 * SCREEN_FADE, Some(Place::Paused), false, false), None);
        assert_eq!(help.up, None);
    }

    /// Details and help say the same of what both show
    #[test]
    fn its_rows_are_details_and_more() {
        for shows in ALL {
            let all: Vec<_> = rows(shows).into_iter().flatten().collect();
            for row in details_rows(shows.control_type, shows.keyboard) {
                assert!(row.0 == "Aim" || all.contains(&row), "{shows:?} {row:?}");
            }
            let pad_a = !shows.keyboard && shows.control_type == 0;
            for label in ["Aim", "Quick Turn", "Action", "Pause", if shows.keyboard || pad_a { "Inventory" } else { "Help" }] {
                assert_eq!(all.iter().filter(|row| row.0 == label).count(), 1, "{shows:?} {label}");
            }
            for label in ["Change Weapon", "Use Herb"] {
                assert_eq!(all.iter().filter(|row| row.0 == label).count(), 1, "{shows:?} {label}");
            }
        }
    }

    /// mock 23 6, w/o its Scope Zoom row (the user, 2026-12-25): the wheel changes weapon in every type
    #[test]
    fn the_wheel_changes_weapon_on_the_keyboard() {
        for shows in ALL {
            let rows = rows(shows);
            let weapon = rows.iter().flatten().find(|row| row.0 == "Change Weapon").unwrap();
            assert_eq!(weapon.1.contains(&Glyph::Wheel), shows.keyboard, "{shows:?}");
            let up = if !shows.keyboard && shows.control_type == 0 { Glyph::On(Slot::A(Act::Previous)) } else { Glyph::Button("D-pad up") };
            assert_eq!(weapon.1.contains(&up), shows.control_type != 2, "{shows:?}");
            assert_eq!(lit(&rows, shows.keyboard).iter().any(|part| part == MOUSE_WHEEL), shows.keyboard, "{shows:?}");
            assert!(!rows.iter().flatten().any(|row| row.0 == "Scope Zoom"), "{shows:?}");
        }
    }

    #[test]
    fn no_column_is_too_long() {
        for shows in ALL {
            for column in rows(shows) {
                // rows of 60 high glyphs: 8 at full size, TYPE A on the controller 9 (mock 16), at 89 %
                let most = if !shows.keyboard && shows.control_type == 0 { 9 } else { 8 };
                assert!(column.len() <= most, "{shows:?}");
            }
        }
        assert!((PANEL_H - ROWS_AT - 14.0) / 8.0 >= ROOM);
        let k = (PANEL_H - ROWS_AT - 14.0) / 9.0 / ROOM;
        assert!((0.88..0.9).contains(&k), "{k}");
    }

    /// mock 16 2b: TYPE A on the controller, 9 rows left and 8 right, Inventory (Y) last
    #[test]
    fn type_a_on_the_pad_has_the_layouts_rows() {
        let [left, right] = rows(Shows { keyboard: false, control_type: 0 });
        let names = |column: &[Row]| column.iter().map(|row| row.0).collect::<Vec<_>>();
        assert_eq!(left.len(), 9);
        assert_eq!(names(&left)[3..], ["contoroller_settings_menu_04_06", "Aim", "contoroller_settings_menu_04_08", "contoroller_settings_menu_04_09", "Quick Turn", "Action"]);
        assert_eq!(names(&right), ["Use Herb", "Grenade", "Change Weapon", "Signals", "Taunt", "Dash (Wesker)", "Pause", "Inventory"]);
        assert_eq!(right[7].1, vec![Glyph::On(Slot::A(Act::Inventory))]);
        let lit = lit(&[left, right], false);
        for part in ["LT", "RT", "LB", "RB", "A", "B", "X", "Y", "LS", "RS", "Menu", "D-pad left", "D-pad up"] {
            assert!(lit.iter().any(|lit| lit == part), "{part} {lit:?}");
        }
    }

    /// mock 14: Inventory is the bar's, over a mission in play on the keyboard only, Back last
    #[test]
    fn the_bar_has_tab_only_where_it_opens_the_grid() {
        let labels = |keyboard, inventory| actions(keyboard, inventory).into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        assert_eq!(labels(true, true), ["Inventory", "Back"]);
        assert_eq!(labels(true, false), ["Back"]);
        // the controller's: Y, w/ TYPE A's layout over a mission in play (mock 16 3)
        assert_eq!(labels(false, true), ["Inventory", "Back"]);
        assert_eq!(actions(false, true)[0].0, Prompt::Button("Y"));
        assert_eq!(labels(false, false), ["Back"]);
        // the keyboard's Inventory row is where Help's was, the last on the right; no Help row there
        for shows in ALL {
            let right = &rows(shows)[1];
            let inventory = shows.keyboard || shows.control_type == 0;
            assert_eq!(right.last().unwrap().0, if inventory { "Inventory" } else { "Help" }, "{shows:?}");
            assert!(!rows(shows).iter().flatten().any(|row| row.0 == if inventory { "Help" } else { "Inventory" }), "{shows:?}");
        }
        // TYPE A on the keyboard: walk while aiming in the left column, with Strafe
        let a: Vec<_> = rows(Shows { keyboard: true, control_type: 0 })[0].iter().map(|row| row.0).collect();
        assert!(a.contains(&"contoroller_settings_menu_04_07") && a.contains(&"contoroller_settings_menu_04_06"), "{a:?}");
        let turn = |keyboard, control_type| rows(Shows { keyboard, control_type })[0].iter().find(|row| row.0 == "Quick Turn").unwrap().1.clone();
        assert_eq!(turn(true, 0), vec![Glyph::Button("Circle pad down"), Glyph::Button("Circle pad down")]);
        assert_eq!(turn(false, 0)[2], Glyph::On(Slot::A(Act::Reload)));
        assert_eq!(turn(false, 3)[2], Glyph::Button("B"));
        assert_eq!(turn(true, 1)[2], Glyph::Button("B"));
    }

    #[test]
    fn shapes_are_filled_inside_only() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert_eq!(spans(&square, 5.0), [[0.0, 10.0]]);
        assert!(spans(&square, 11.0).is_empty());
        assert_eq!(shared(&[[0.0, 10.0]], &[[-5.0, 3.0], [8.0, 20.0]]), [[0.0, 3.0], [8.0, 10.0]]);
        // the controller's grips: two spans low, one at its middle
        let body = curve(&both(&BODY));
        assert_eq!(spans(&body, 600.0).len(), 1);
        assert_eq!(spans(&body, 700.0).len(), 2);
    }
}
