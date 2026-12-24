//! RECOMP SETTINGS (approved mock screenshots/mock/m7/15_recomp_settings.html): a page of
//! OPTIONS for the port's own settings, the fifth entry of its list (overrides/menus.c keeps
//! that row and gives the game no input while it or the page is up). Dressed as the game's
//! options pages: the same backdrop, header, row plates, orange value field w/ its arrows, the
//! 20-step bar, help strip and actions bar; six rows a little lower (96 instead of 110).
//!
//! The values and where they came from are crate::recomp's; zakuro keeps and applies them
//! (zakuro::change_setting). WINDOW and OVERALL VOLUME work at once, GRAPHICS, RESOLUTION and
//! FRAME RATE say "After a restart" until the game starts again w/ them. A row set from outside
//! says "Set at start" and is dimmed and skipped, but WINDOW, which F11 always switches. Nothing
//! is asked on closing.
//!
//! Input: up / down move (held, they repeat), left / right change one step a press (the volume
//! repeats while held), A / Enter / Space only press RESET TO DEFAULTS, B / Esc go back. No
//! wrapping. The mouse: hovering a row moves the box there, a click on an arrow steps the
//! value, the volume bar takes a click, a drag and the wheel, a click on RESET TO DEFAULTS
//! presses it; the right button does nothing.

use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, CornerRadius, Stroke};
use zakuro::{Change, FrontSettings, MenuPresses, Scheme};

use super::options::ARROW;
use super::{rgba, Align, Canvas, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, WHITE};
use crate::labels;
use crate::recomp::Start;

// mock 15's R: rows 96 high, 116 apart from 152, the value field 820 from the row's left;
// RESET TO DEFAULTS at 782
const ROW_X: f32 = 150.0;
const ROW_W: f32 = 1620.0;
const ROW_H: f32 = 96.0;
const ROW_Y0: f32 = 152.0;
const ROW_STEP: f32 = 116.0;
const FIELD_AT: f32 = 820.0;
const RESET_Y: f32 = 782.0;
const SEGMENTS: u32 = 20;
const SEG_PITCH: f32 = 29.0;
const SEG_W: f32 = 17.0;
const SEG_H: f32 = 50.0;
/// how dim a row that can't be changed is, and its note
const DIM: f32 = 0.38;
const DIM_NOTE: f32 = 0.7;
/// a held direction repeats after this, then this often
const REPEAT_AFTER: Duration = Duration::from_millis(300);
const REPEAT_EVERY: Duration = Duration::from_millis(80);

pub(super) const TITLE: &str = "RECOMP SETTINGS";
/// the OPTIONS list's help line for the entry
pub(super) const ENTRY_HELP: &str = "Change the PC version's settings.";

const AFTER_RESTART: &str = "After a restart";
const SET_AT_START: &str = "Set at start";
const NOT_SET_UP: &str = "Not set up yet";

// the sounds overrides/menus.c plays for us (SLOT_DIALOG_SOUND bits): the options' move (and
// change), decide and back
pub(super) const SOUND_MOVE: u32 = 64;
pub(super) const SOUND_DECIDE: u32 = 8;
pub(super) const SOUND_BACK: u32 = 16;

/// the rows, top to bottom
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Window,
    Graphics,
    Resolution,
    FrameRate,
    Volume,
    Reset,
}

const ROWS: [Row; 6] = [Row::Window, Row::Graphics, Row::Resolution, Row::FrameRate, Row::Volume, Row::Reset];

impl Row {
    fn index(self) -> usize {
        ROWS.iter().position(|&row| row == self).unwrap_or(0)
    }

    fn label(self) -> &'static str {
        match self {
            Row::Window => "WINDOW",
            Row::Graphics => "GRAPHICS",
            Row::Resolution => "RESOLUTION",
            Row::FrameRate => "FRAME RATE",
            Row::Volume => "OVERALL VOLUME",
            Row::Reset => "RESET TO DEFAULTS",
        }
    }

    /// x y w h, 1080p units
    fn area(self) -> [f32; 4] {
        match self {
            Row::Reset => [ROW_X, RESET_Y, ROW_W, ROW_H],
            row => [ROW_X, ROW_Y0 + row.index() as f32 * ROW_STEP, ROW_W, ROW_H],
        }
    }
}

/// what a row's value field shows
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Text(String),
    /// the bar's segments lit, 0-20
    Volume(u32),
    None,
}

/// a row as it shows: its value, the note left of it, dimmed (can't be changed), and whether
/// its value is the first or the last (that arrow dimmed)
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shown {
    pub value: Value,
    pub note: Option<&'static str>,
    pub dim: bool,
    pub first: bool,
    pub last: bool,
}

/// the settings as they are now and as the run started
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Model {
    pub now: FrontSettings,
    pub start: Start,
}

impl Model {
    /// zakuro's settings now (its defaults before the first frame) and this run's start
    pub fn read() -> Model {
        let now = zakuro::front_settings().unwrap_or(FrontSettings { full_screen: true, volume: 1.0, ..FrontSettings::default() });
        Model { now, start: crate::recomp::start() }
    }

    fn option(&self, key: &str, default: bool) -> bool {
        self.now.options.get(key).copied().unwrap_or(default)
    }

    fn upscaled(&self) -> bool {
        self.option(crate::graphics::SETTING, crate::graphics::DEFAULT)
    }

    fn fps_60(&self) -> bool {
        self.option(crate::recomp::FPS_KEY, true)
    }

    /// the volume's segments, 0-20
    fn volume(&self) -> u32 {
        (self.now.volume.clamp(0.0, 1.0) * SEGMENTS as f32).round() as u32
    }

    /// a resolution as the game would start w/ it now
    fn effective(&self, resolution: u32) -> u32 {
        if resolution == 0 {
            self.now.auto_resolution
        } else {
            resolution
        }
    }

    fn resolution_text(&self, resolution: u32) -> String {
        match resolution {
            0 => format!("AUTO ({}x)", self.now.auto_resolution),
            n => format!("{n}x"),
        }
    }

    /// the row can't be changed here
    pub fn dim(&self, row: Row) -> bool {
        match row {
            Row::Window => false,
            Row::Graphics => !self.start.upscaled_made || self.start.graphics_outside,
            Row::Resolution => self.start.resolution_outside.is_some(),
            Row::FrameRate => self.start.fps_outside.is_some(),
            Row::Volume => self.start.volume_outside.is_some(),
            Row::Reset => self.defaults(),
        }
    }

    pub fn shown(&self, row: Row) -> Shown {
        let dim = self.dim(row);
        let two = |first: bool, text: &str, note: Option<&'static str>| Shown { value: Value::Text(text.to_owned()), note, dim, first, last: !first };
        match row {
            Row::Window => {
                let full = self.now.full_screen;
                two(full, if full { "FULL SCREEN" } else { "WINDOWED" }, self.start.window_outside.map(|_| SET_AT_START))
            }
            Row::Graphics => {
                if !self.start.upscaled_made {
                    two(false, "ORIGINAL", Some(NOT_SET_UP))
                } else if self.start.graphics_outside {
                    let used = self.start.upscaled_in_use;
                    two(used, if used { "UPSCALED" } else { "ORIGINAL" }, Some(SET_AT_START))
                } else {
                    let upscaled = self.upscaled();
                    two(upscaled, if upscaled { "UPSCALED" } else { "ORIGINAL" }, (upscaled != self.start.upscaled_in_use).then_some(AFTER_RESTART))
                }
            }
            Row::Resolution => {
                let (resolution, note) = match self.start.resolution_outside {
                    Some(outside) => (outside, Some(SET_AT_START)),
                    None => {
                        let chosen = self.now.resolution.min(8);
                        let waits = self.now.started_resolution != 0 && self.effective(chosen) != self.now.started_resolution;
                        (chosen, waits.then_some(AFTER_RESTART))
                    }
                };
                Shown { value: Value::Text(self.resolution_text(resolution)), note, dim, first: resolution == 0, last: resolution >= 8 }
            }
            Row::FrameRate => {
                let (fps_60, note) = match self.start.fps_outside {
                    Some(outside) => (outside, Some(SET_AT_START)),
                    None => (self.fps_60(), (self.fps_60() != self.start.fps_60).then_some(AFTER_RESTART)),
                };
                two(!fps_60, if fps_60 { "60 FPS" } else { "30 FPS" }, note)
            }
            Row::Volume => {
                let (volume, note) = match self.start.volume_outside {
                    Some(outside) => ((outside * SEGMENTS + 50) / 100, Some(SET_AT_START)),
                    None => (self.volume(), None),
                };
                Shown { value: Value::Volume(volume), note, dim, first: volume == 0, last: volume >= SEGMENTS }
            }
            Row::Reset => Shown { value: Value::None, note: None, dim, first: false, last: false },
        }
    }

    /// every row that can be changed is on its default (RESET TO DEFAULTS dimmed)
    pub fn defaults(&self) -> bool {
        self.reset().is_empty()
    }

    /// the changes that put every row that can be changed back on its default
    pub fn reset(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        if !self.now.full_screen {
            changes.push(Change::FullScreen(true));
        }
        if !self.dim(Row::Graphics) && self.upscaled() != crate::graphics::DEFAULT {
            changes.push(Change::Option(crate::graphics::SETTING.to_owned(), crate::graphics::DEFAULT));
        }
        if !self.dim(Row::Resolution) && self.now.resolution != 0 {
            changes.push(Change::Resolution(0));
        }
        if !self.dim(Row::FrameRate) && !self.fps_60() {
            changes.push(Change::Option(crate::recomp::FPS_KEY.to_owned(), true));
        }
        if !self.dim(Row::Volume) && self.volume() != SEGMENTS {
            changes.push(Change::Volume(1.0));
        }
        changes
    }

    /// the change one step left (-1) or right (+1) makes, none at the end or on a dimmed row
    pub fn step(&self, row: Row, by: i32) -> Option<Change> {
        if self.dim(row) {
            return None;
        }
        let shown = self.shown(row);
        if (by < 0 && shown.first) || (by > 0 && shown.last) {
            return None;
        }
        Some(match row {
            Row::Window => Change::FullScreen(by < 0),
            Row::Graphics => Change::Option(crate::graphics::SETTING.to_owned(), by < 0),
            Row::Resolution => Change::Resolution((self.now.resolution.min(8) as i32 + by).clamp(0, 8) as u32),
            Row::FrameRate => Change::Option(crate::recomp::FPS_KEY.to_owned(), by > 0),
            Row::Volume => Change::Volume(self.volume().saturating_add_signed(by).min(SEGMENTS) as f32 / SEGMENTS as f32),
            Row::Reset => return None,
        })
    }

    /// the volume set to these segments, if it can be and isn't
    fn set_volume(&self, segments: u32) -> Option<Change> {
        (!self.dim(Row::Volume) && segments != self.volume()).then(|| Change::Volume(segments.min(SEGMENTS) as f32 / SEGMENTS as f32))
    }

    /// the model as it will be once the changes are made (the page draws it at once)
    pub fn with(&self, changes: &[Change]) -> Model {
        let mut model = self.clone();
        for change in changes {
            match change {
                Change::FullScreen(full) => model.now.full_screen = *full,
                Change::Resolution(resolution) => model.now.resolution = *resolution,
                Change::Volume(volume) => model.now.volume = *volume,
                Change::Option(key, on) => drop(model.now.options.insert(key.clone(), *on)),
            }
        }
        model
    }
}

/// the help line under the rows
pub(super) fn help(model: &Model, row: Row, scheme: Scheme) -> &'static str {
    if model.now.save_failed {
        return "Couldn't save. These settings last until you close the game.";
    }
    let keyboard = scheme == Scheme::Keyboard;
    match row {
        Row::Window => match (model.start.window_outside, keyboard) {
            (Some(false), true) => "Started in a window from outside the game. F11 switches too.",
            (Some(false), false) => "Started in a window from outside the game.",
            (Some(true), true) => "Started full screen from outside the game. F11 switches too.",
            (Some(true), false) => "Started full screen from outside the game.",
            (None, true) => "Fill the screen, or play in a window. F11 switches too.",
            (None, false) => "Fill the screen, or play in a window.",
        },
        Row::Graphics => "Upscaled: sharper images made by the setup. Original: as on the 3DS.",
        Row::Resolution => "Auto fits your screen. Lower it if the game is slow.",
        Row::FrameRate => "30 is the original. The game's speed stays the same.",
        Row::Volume => "Music, effects and movies together.",
        Row::Reset => "Puts every setting on this page back.",
    }
}

/// the actions bar (mock KB / PAD): Move, Change / Adjust or Select, Back
pub(super) fn actions(row: Row, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    use super::{circle_keys, keys, MOUSE_CLICK, MOUSE_DRAG, MOUSE_WHEEL};
    if scheme == Scheme::Controller {
        let back = (Prompt::Button(labels::doing("B")), "Back");
        return match row {
            Row::Reset => vec![(Prompt::Button(labels::doing("A")), "Select"), back],
            Row::Volume => vec![(Prompt::DPadLeftRight, "Adjust"), back],
            _ => vec![(Prompt::DPadLeftRight, "Change"), back],
        };
    }
    let back = (keys(&["Esc"]), "Back");
    match row {
        Row::Reset => vec![(circle_keys(), "Move"), (keys(&["Enter", MOUSE_CLICK]), "Select"), back],
        Row::Volume => vec![(circle_keys(), "Move/Adjust"), (keys(&["Left", "Right", MOUSE_WHEEL, MOUSE_DRAG]), "Adjust"), back],
        _ => vec![(circle_keys(), "Move/Change"), (keys(&["Left", "Right", MOUSE_CLICK]), "Change"), back],
    }
}

/// a direction held for repeats
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn held(self, held: &MenuPresses) -> bool {
        match self {
            Dir::Up => held.up,
            Dir::Down => held.down,
            Dir::Left => held.left,
            Dir::Right => held.right,
        }
    }
}

/// the page, open
#[derive(Debug)]
pub(super) struct RecompPage {
    pub row: Row,
    /// the volume being dragged: the segments under the mouse
    drag: Option<u32>,
    /// the direction last pressed and when it repeats next
    repeat: Option<(Dir, Instant)>,
}

/// what a frame's input did
#[derive(Debug, Default, PartialEq)]
pub(super) struct Outcome {
    pub close: bool,
    pub sounds: u32,
    pub changes: Vec<Change>,
}

impl RecompPage {
    /// opened, the box on the first row that can be changed (WINDOW, never dimmed)
    pub fn new() -> RecompPage {
        RecompPage { row: Row::Window, drag: None, repeat: None }
    }

    /// the volume dragged, for drawing
    pub fn dragged(&self) -> Option<u32> {
        self.drag
    }

    /// the next row up (-1) or down that can be changed, none at the end
    fn next(model: &Model, from: Row, by: i32) -> Option<Row> {
        let mut at = from.index() as i32;
        loop {
            at += by;
            let row = *ROWS.get(usize::try_from(at).ok()?)?;
            if !model.dim(row) {
                return Some(row);
            }
        }
    }

    /// a frame's input: the menu presses (edges), what's held, the mouse
    pub fn step(&mut self, now: Instant, model: &Model, presses: MenuPresses, held: MenuPresses, mouse: Mouse) -> Outcome {
        let mut out = Outcome::default();
        if presses.b {
            self.drag = None;
            out.close = true;
            out.sounds |= SOUND_BACK;
            return out;
        }
        // the box can't stay on a row that dimmed (RESET TO DEFAULTS once pressed)
        if model.dim(self.row) {
            self.row = Row::Window;
        }
        // a direction: a press, or one held since its press repeating; up / down win
        let pressed = [(presses.up, Dir::Up), (presses.down, Dir::Down), (presses.left, Dir::Left), (presses.right, Dir::Right)];
        let mut dir = pressed.iter().find(|(on, _)| *on).map(|&(_, dir)| dir);
        if let Some(dir) = dir {
            self.repeat = Some((dir, now + REPEAT_AFTER));
        } else if let Some((held_dir, at)) = self.repeat {
            if !held_dir.held(&held) {
                self.repeat = None;
            } else if now >= at {
                // left / right repeat only on the volume
                let repeats = matches!(held_dir, Dir::Up | Dir::Down) || self.row == Row::Volume;
                if repeats {
                    dir = Some(held_dir);
                }
                self.repeat = Some((held_dir, now + REPEAT_EVERY));
            }
        }
        match dir {
            Some(Dir::Up | Dir::Down) => {
                if let Some(row) = Self::next(model, self.row, if dir == Some(Dir::Up) { -1 } else { 1 }) {
                    self.row = row;
                    out.sounds |= SOUND_MOVE;
                }
            }
            Some(Dir::Left | Dir::Right) => {
                if let Some(change) = model.step(self.row, if dir == Some(Dir::Left) { -1 } else { 1 }) {
                    out.changes.push(change);
                    out.sounds |= SOUND_MOVE;
                }
            }
            None => {}
        }
        if presses.a && self.row == Row::Reset {
            self.reset(model, &mut out);
        }
        self.mouse(model, mouse, &mut out);
        out
    }

    fn reset(&mut self, model: &Model, out: &mut Outcome) {
        let changes = model.reset();
        if changes.is_empty() {
            return;
        }
        out.changes.extend(changes);
        out.sounds |= SOUND_DECIDE;
        // the button dims: the box goes to the first row
        self.row = Row::Window;
    }

    fn mouse(&mut self, model: &Model, mouse: Mouse, out: &mut Outcome) {
        let Some(at) = mouse.at else {
            self.drag = None;
            return;
        };
        let inside = |[x, y, w, h]: [f32; 4]| at.x >= x && at.x < x + w && at.y >= y && at.y < y + h;
        if self.drag.is_some() {
            let value = volume_at(field(Row::Volume.area()), at.x);
            if self.drag != Some(value) {
                self.drag = Some(value);
                if let Some(change) = model.set_volume(value) {
                    out.changes.push(change);
                    out.sounds |= SOUND_MOVE;
                }
            }
            if !mouse.down || mouse.released {
                self.drag = None;
            }
            return;
        }
        let Some(row) = ROWS.iter().copied().find(|row| inside(row.area())) else { return };
        if model.dim(row) {
            return;
        }
        if mouse.moved && row != self.row {
            self.row = row;
            out.sounds |= SOUND_MOVE;
        }
        let field = field(row.area());
        if row == Row::Volume {
            if mouse.pressed && inside(bar_area(field)) {
                // a press jumps there at once, a drag goes on from it
                self.row = row;
                let value = volume_at(field, at.x);
                if let Some(change) = model.set_volume(value) {
                    out.changes.push(change);
                    out.sounds |= SOUND_MOVE;
                }
                self.drag = (!mouse.released).then_some(value);
                return;
            }
            if mouse.wheel != 0 {
                if let Some(change) = model.step(row, mouse.wheel.signum()) {
                    out.changes.push(change);
                    out.sounds |= SOUND_MOVE;
                }
                return;
            }
        }
        if mouse.click {
            if row == Row::Reset {
                self.reset(model, out);
                return;
            }
            let [left, right] = arrow_areas(field);
            let by = if inside(left) {
                -1
            } else if inside(right) {
                1
            } else {
                return;
            };
            self.row = row;
            if let Some(change) = model.step(row, by) {
                out.changes.push(change);
                out.sounds |= SOUND_MOVE;
            }
        }
    }
}

/// a row's value field, x y w h
fn field([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x + FIELD_AT, y, w - FIELD_AT, h]
}

/// a field's arrows' hit areas (the whole height, wider than drawn)
fn arrow_areas([fx, y, fw, h]: [f32; 4]) -> [[f32; 4]; 2] {
    [[fx, y, 110.0, h], [fx + fw - 110.0, y, 110.0, h]]
}

/// the volume bar in a field: its first segment's left and its top
fn segments_at([fx, y, fw, h]: [f32; 4]) -> (f32, f32) {
    let width = SEGMENTS as f32 * SEG_PITCH - (SEG_PITCH - SEG_W);
    (fx + fw / 2.0 - width / 2.0, y + (h - SEG_H) / 2.0)
}

/// the segments a point on the bar means: the one under it and all before it, 0 left of them
fn volume_at(field: [f32; 4], x: f32) -> u32 {
    let (x0, _) = segments_at(field);
    if x < x0 {
        return 0;
    }
    (((x - x0) / SEG_PITCH).floor() as u32 + 1).min(SEGMENTS)
}

/// the press-and-drag on the bar: between the arrows
fn bar_area(field: [f32; 4]) -> [f32; 4] {
    let [_, y, _, h] = field;
    let (x0, _) = segments_at(field);
    let width = SEGMENTS as f32 * SEG_PITCH - (SEG_PITCH - SEG_W);
    [x0 - 30.0, y, width + 60.0, h]
}

/// the page's title and rows (the backdrop, help strip and bar are the options')
pub(super) fn draw(canvas: &Canvas, textures: &Textures, model: &Model, focus: Option<Row>, dragged: Option<u32>) {
    canvas.text(&textures.opt, TITLE, 960.0, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    for row in ROWS {
        let mut shown = model.shown(row);
        if row == Row::Volume {
            if let Some(value) = dragged {
                shown.value = Value::Volume(value);
            }
        }
        let focused = focus == Some(row);
        if row == Row::Reset {
            draw_reset(canvas, textures, &shown, focused);
        } else {
            draw_row(canvas, textures, row, &shown, focused);
        }
    }
}

/// a row (mock row): the plate, the label, the note, the value or the bar; focused, the game's
/// orange value field w/ its arrows (the one w/ nothing further dimmed) and the line under the row
fn draw_row(canvas: &Canvas, textures: &Textures, row: Row, shown: &Shown, focus: bool) {
    let [x, y, w, h] = row.area();
    let [fx, _, fw, _] = field(row.area());
    let alpha = if shown.dim { DIM } else { 1.0 };
    canvas.fill(x, y, w, h, rgba(BLACK, 0.62));
    canvas.text(&textures.eng, row.label(), x + 40.0, y + 18.0, 4.0, rgba(WHITE, alpha), Align::Left, true, false);
    if focus {
        let r = (26.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
        let radius = CornerRadius { nw: r, ne: 0, sw: 0, se: 0 };
        canvas.painter.rect(canvas.rect(fx + 2.0, y + 2.0, fw - 4.0, h - 4.0), radius, rgba(ACCENT, 0.34), Stroke::new(4.0 * canvas.k, rgba(ACCENT, 1.0)), egui::StrokeKind::Middle);
        canvas.fill(x, y + h - 4.0, w, 4.0, rgba(ACCENT, 1.0));
        canvas.faded(if shown.first { 0.25 } else { 1.0 }).part(&textures.option, ARROW, fx + 34.0, y + h / 2.0 - 22.0, 37.0, 44.0, Color32::WHITE);
        canvas.faded(if shown.last { 0.25 } else { 1.0 }).part_flipped(&textures.option, ARROW, fx + fw - 34.0 - 37.0, y + h / 2.0 - 22.0, 37.0, 44.0);
    }
    if let Some(note) = shown.note {
        let width = textures.eng.font.width(note) * 2.5;
        let colour = rgba(ACCENT_HI, if shown.dim { DIM_NOTE } else { 1.0 });
        canvas.text(&textures.eng, note, fx - 24.0 - width, y + 30.0, 2.5, colour, Align::Left, true, false);
    }
    match &shown.value {
        Value::Volume(lit) => {
            let (x0, top) = segments_at(field(row.area()));
            let faded = canvas.faded(alpha);
            for i in 0..SEGMENTS {
                let sx = x0 + i as f32 * SEG_PITCH;
                let r = (8.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
                let rect = faded.rect(sx, top, SEG_W, SEG_H);
                if i < *lit {
                    faded.painter.rect_filled(rect, r, Color32::from_rgb(255, 150, 0));
                } else {
                    faded.painter.rect(rect.shrink(1.5 * canvas.k), r, Color32::BLACK, Stroke::new(3.0 * canvas.k, Color32::from_rgb(120, 75, 0)), egui::StrokeKind::Middle);
                }
            }
        }
        Value::Text(value) => {
            canvas.text(&textures.eng, value, fx + fw / 2.0, y + 18.0, 4.0, rgba(WHITE, alpha), Align::Center, true, false);
        }
        Value::None => {}
    }
    if focus {
        canvas.selbox(x, y, w, h);
    }
}

/// RESET TO DEFAULTS (mock resetRow): the plate, the game's highlight bar w/ the box on it
fn draw_reset(canvas: &Canvas, textures: &Textures, shown: &Shown, focus: bool) {
    let [x, y, w, h] = Row::Reset.area();
    canvas.fill(x, y, w, h, rgba(BLACK, 0.62));
    if focus {
        canvas.hilite(&textures.atlas, x, y, w, h);
    }
    canvas.text(&textures.eng, Row::Reset.label(), 960.0, y + 18.0, 4.0, rgba(WHITE, if shown.dim { DIM } else { 1.0 }), Align::Center, true, false);
    if focus {
        canvas.selbox(x, y, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zakuro::egui::Pos2;

    fn model() -> Model {
        let now = FrontSettings { full_screen: true, resolution: 0, started_resolution: 5, auto_resolution: 5, volume: 1.0, ..FrontSettings::default() };
        let start = Start { upscaled_made: true, upscaled_in_use: true, fps_60: true, ..Start::default() };
        Model { now, start }
    }

    fn text(shown: &Shown) -> &str {
        match &shown.value {
            Value::Text(text) => text,
            _ => "",
        }
    }

    fn press(f: impl FnOnce(&mut MenuPresses)) -> MenuPresses {
        let mut presses = MenuPresses::default();
        f(&mut presses);
        presses
    }

    #[test]
    fn defaults_show_as_the_mock() {
        let m = model();
        assert_eq!(text(&m.shown(Row::Window)), "FULL SCREEN");
        assert_eq!(text(&m.shown(Row::Graphics)), "UPSCALED");
        assert_eq!(text(&m.shown(Row::Resolution)), "AUTO (5x)");
        assert_eq!(text(&m.shown(Row::FrameRate)), "60 FPS");
        assert_eq!(m.shown(Row::Volume).value, Value::Volume(20));
        assert!(ROWS.iter().all(|&row| m.shown(row).note.is_none()));
        assert!(m.dim(Row::Reset), "Reset dimmed while all is default");
        // the arrow w/ nothing further dims
        assert!(m.shown(Row::Window).first && !m.shown(Row::Window).last);
        assert!(m.shown(Row::FrameRate).last);
    }

    #[test]
    fn restart_rows_wait_and_go_back() {
        let m = model();
        let original = m.with(&[m.step(Row::Graphics, 1).unwrap()]);
        assert_eq!(text(&original.shown(Row::Graphics)), "ORIGINAL");
        assert_eq!(original.shown(Row::Graphics).note, Some(AFTER_RESTART));
        assert!(!original.dim(Row::Reset));
        let back = original.with(&[original.step(Row::Graphics, -1).unwrap()]);
        assert_eq!(back.shown(Row::Graphics).note, None);
        // 5x chosen at a start of Auto (5x) changes nothing; 3x does
        let five = m.with(&[Change::Resolution(5)]);
        assert_eq!(five.shown(Row::Resolution).note, None);
        let three = m.with(&[Change::Resolution(3)]);
        assert_eq!(text(&three.shown(Row::Resolution)), "3x");
        assert_eq!(three.shown(Row::Resolution).note, Some(AFTER_RESTART));
        let thirty = m.with(&[m.step(Row::FrameRate, -1).unwrap()]);
        assert_eq!(text(&thirty.shown(Row::FrameRate)), "30 FPS");
        assert_eq!(thirty.shown(Row::FrameRate).note, Some(AFTER_RESTART));
        // no wrapping
        assert_eq!(m.step(Row::Window, -1), None);
        assert_eq!(m.step(Row::Resolution, -1), None);
        assert_eq!(m.with(&[Change::Resolution(8)]).step(Row::Resolution, 1), None);
        assert_eq!(m.step(Row::Volume, 1), None);
        assert_eq!(m.step(Row::Volume, -1), Some(Change::Volume(0.95)));
    }

    #[test]
    fn set_from_outside() {
        let mut m = model();
        m.start = Start { window_outside: Some(false), graphics_outside: true, upscaled_made: true, upscaled_in_use: false, resolution_outside: Some(2), fps_outside: Some(false), fps_60: false, volume_outside: Some(35) };
        m.now.full_screen = false;
        for row in [Row::Graphics, Row::Resolution, Row::FrameRate, Row::Volume] {
            assert!(m.dim(row), "{row:?}");
            assert_eq!(m.shown(row).note, Some(SET_AT_START));
            assert_eq!(m.step(row, 1), None);
            assert_eq!(m.step(row, -1), None);
        }
        assert_eq!(text(&m.shown(Row::Resolution)), "2x");
        assert_eq!(m.shown(Row::Volume).value, Value::Volume(7));
        // the window: noted, never dimmed
        assert!(!m.dim(Row::Window));
        assert_eq!(m.shown(Row::Window).note, Some(SET_AT_START));
        assert_eq!(m.step(Row::Window, -1), Some(Change::FullScreen(true)));
        assert!(help(&m, Row::Window, Scheme::Keyboard).starts_with("Started in a window"));
        // Reset: only the window
        assert_eq!(m.reset(), vec![Change::FullScreen(true)]);
    }

    #[test]
    fn graphics_not_set_up() {
        let mut m = model();
        m.start.upscaled_made = false;
        m.start.upscaled_in_use = false;
        let shown = m.shown(Row::Graphics);
        assert_eq!((text(&shown), shown.note, shown.dim), ("ORIGINAL", Some(NOT_SET_UP), true));
        // a saved Original doesn't light Reset when it can't be changed
        let m = m.with(&[Change::Option(crate::graphics::SETTING.to_owned(), false)]);
        assert!(m.defaults());
    }

    #[test]
    fn keys_move_change_and_reset() {
        let now = Instant::now();
        let mut page = RecompPage::new();
        let m = model();
        let none = MenuPresses::default();
        // up at the top: nothing; down skips the dimmed Reset at the end
        assert_eq!(page.step(now, &m, press(|p| p.up = true), none, Mouse::default()), Outcome::default());
        for _ in 0..4 {
            page.step(now, &m, press(|p| p.down = true), none, Mouse::default());
        }
        assert_eq!(page.row, Row::Volume);
        let out = page.step(now, &m, press(|p| p.down = true), none, Mouse::default());
        assert_eq!((page.row, out.sounds), (Row::Volume, 0));
        // A does nothing off Reset; left lowers the volume
        assert!(page.step(now, &m, press(|p| p.a = true), none, Mouse::default()).changes.is_empty());
        let out = page.step(now, &m, press(|p| p.left = true), none, Mouse::default());
        assert_eq!(out.changes, vec![Change::Volume(0.95)]);
        assert_eq!(out.sounds, SOUND_MOVE);
        // held left repeats on the volume after a moment
        let m = m.with(&out.changes);
        let held = press(|p| p.left = true);
        assert!(page.step(now + Duration::from_millis(100), &m, none, held, Mouse::default()).changes.is_empty());
        assert_eq!(page.step(now + Duration::from_millis(400), &m, none, held, Mouse::default()).changes, vec![Change::Volume(0.9)]);
        // now Reset is lit: down reaches it, A resets and the box goes to WINDOW
        page.step(now, &m, press(|p| p.down = true), none, Mouse::default());
        assert_eq!(page.row, Row::Reset);
        let out = page.step(now, &m, press(|p| p.a = true), none, Mouse::default());
        assert_eq!(out.changes, vec![Change::Volume(1.0)]);
        assert_eq!((page.row, out.sounds), (Row::Window, SOUND_DECIDE));
        // B closes
        let out = page.step(now, &m, press(|p| p.b = true), none, Mouse::default());
        assert!(out.close);
        assert_eq!(out.sounds, SOUND_BACK);
    }

    #[test]
    fn up_down_win_and_change_steps_once_a_press() {
        let now = Instant::now();
        let mut page = RecompPage::new();
        let m = model();
        let out = page.step(now, &m, press(|p| {
            p.down = true;
            p.right = true;
        }), MenuPresses::default(), Mouse::default());
        assert_eq!((page.row, out.changes.len()), (Row::Graphics, 0));
        // right held on a two-value row: one step only
        let held = press(|p| p.right = true);
        let out = page.step(now, &m, press(|p| p.right = true), held, Mouse::default());
        assert_eq!(out.changes.len(), 1);
        let m = m.with(&out.changes);
        assert!(page.step(now + Duration::from_millis(500), &m, MenuPresses::default(), held, Mouse::default()).changes.is_empty());
    }

    #[test]
    fn the_mouse() {
        let now = Instant::now();
        let mut page = RecompPage::new();
        let m = model();
        let at = |x: f32, y: f32| Mouse { at: Some(Pos2::new(x, y)), moved: true, ..Mouse::default() };
        // hovering a row moves the box, not onto the dimmed Reset
        page.step(now, &m, MenuPresses::default(), MenuPresses::default(), at(300.0, Row::FrameRate.area()[1] + 10.0));
        assert_eq!(page.row, Row::FrameRate);
        page.step(now, &m, MenuPresses::default(), MenuPresses::default(), at(300.0, RESET_Y + 10.0));
        assert_eq!(page.row, Row::FrameRate);
        // a click on the left arrow of RESOLUTION
        let [fx, fy, _, _] = field(Row::Resolution.area());
        let click = Mouse { click: true, moved: false, ..at(fx + 30.0, fy + 40.0) };
        let three = m.with(&[Change::Resolution(3)]);
        let out = page.step(now, &three, MenuPresses::default(), MenuPresses::default(), click);
        assert_eq!(out.changes, vec![Change::Resolution(2)]);
        assert_eq!(page.row, Row::Resolution);
        // the bar: a press on the 10th segment, dragged to the 4th
        let f = field(Row::Volume.area());
        let (x0, top) = segments_at(f);
        let down = Mouse { pressed: true, down: true, ..at(x0 + 9.0 * SEG_PITCH + 5.0, top + 10.0) };
        assert_eq!(page.step(now, &m, MenuPresses::default(), MenuPresses::default(), down).changes, vec![Change::Volume(0.5)]);
        let m = m.with(&[Change::Volume(0.5)]);
        let drag = Mouse { down: true, ..at(x0 + 3.0 * SEG_PITCH + 5.0, top + 300.0) };
        assert_eq!(page.step(now, &m, MenuPresses::default(), MenuPresses::default(), drag).changes, vec![Change::Volume(0.2)]);
        assert_eq!(page.dragged(), Some(4));
        let release = Mouse { released: true, ..at(x0 + 3.0 * SEG_PITCH + 5.0, top + 300.0) };
        page.step(now, &m.with(&[Change::Volume(0.2)]), MenuPresses::default(), MenuPresses::default(), release);
        assert_eq!(page.dragged(), None);
        // a click on the lit Reset resets
        let lit = model().with(&[Change::Volume(0.2)]);
        let out = page.step(now, &lit, MenuPresses::default(), MenuPresses::default(), Mouse { click: true, ..at(960.0, RESET_Y + 40.0) });
        assert_eq!(out.changes, vec![Change::Volume(1.0)]);
    }

    #[test]
    fn bars() {
        let labels = |bar: Vec<(Prompt, &'static str)>| bar.into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        assert_eq!(labels(actions(Row::Window, Scheme::Controller)), ["Change", "Back"]);
        assert_eq!(labels(actions(Row::Volume, Scheme::Controller)), ["Adjust", "Back"]);
        assert_eq!(labels(actions(Row::Reset, Scheme::Controller)), ["Select", "Back"]);
        assert_eq!(labels(actions(Row::Window, Scheme::Keyboard)), ["Move/Change", "Change", "Back"]);
        assert_eq!(labels(actions(Row::Volume, Scheme::Keyboard)), ["Move/Adjust", "Adjust", "Back"]);
        assert_eq!(labels(actions(Row::Reset, Scheme::Keyboard)), ["Move", "Select", "Back"]);
    }
}
