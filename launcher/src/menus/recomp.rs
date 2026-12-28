//! RECOMP SETTINGS (approved mocks screenshots/mock/m7/15_recomp_settings.html, 28_controls_pages.html and
//! 30_camera_aim.html): five pages of OPTIONS for the port's own settings, the fifth entry of its list (overrides/menus.c
//! keeps that row and gives the game no input while it or a page is up). Dressed as the game's options pages: the
//! same backdrop, header, row plates, orange value field w/ its arrows, the 20-step bar, help strip and actions bar.
//! CONTROLLER and KEYBOARD AND MOUSE are controls_page.rs's to draw.
//!
//! The values and where they came from are crate::recomp's and crate::controls'; zakuro keeps and applies them
//! (zakuro::change_setting). Some work at once, the others say "After a restart" until the game starts again w/ them. A
//! row set from outside says "Set at start" and is dimmed and skipped, but WINDOW, which F11 always switches.
//! Nothing is asked on closing; the controls' RESET asks first.
//!
//! Input: up / down move (held, they repeat), left / right change one step a press (a bar repeats while held) or go to
//! the other column, A / Enter / Space choose or go to the next value, B / Esc go back, Q / E and LB / RB
//! change page. The mouse: hovering a row moves the box there, a click on a half of the field steps the value, a
//! bar takes a click, a drag and the wheel, a click on a tab opens it; the right button does nothing. While a control
//! waits for its new key or button, all of that is only the new one (zakuro::start_capture).

use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, CornerRadius, Stroke};
use zakuro::{Captured, Change, FrontSettings, Language, MenuPresses, Renderer, Scheme};

use super::controls_page;
use super::options::ARROW;
use super::{rgba, Align, Canvas, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, WHITE};
use crate::controls::{self, Controls, On, Slot};
use crate::labels;
use crate::recomp::{Start, HUD_KEY, WIDE_KEY};

// mock 28's R28: rows 92 high, 108 apart from 206 (CAMERA AND AIM's from 264, under whose values they are), the value
// field 820 from the row's left; RESET TO DEFAULTS at 782, MORE's two buttons 796 wide there
const ROW_X: f32 = 150.0;
const ROW_W: f32 = 1620.0;
const ROW_H: f32 = 92.0;
const ROW_Y0: f32 = 206.0;
const CAM_Y0: f32 = 264.0;
const ROW_STEP: f32 = 108.0;
const HALF_W: f32 = 796.0;
const FIELD_AT: f32 = 820.0;
const RESET_Y: f32 = 782.0;
const SEGMENTS: u32 = 20;
const SEG_PITCH: f32 = 29.0;
const SEG_W: f32 = 17.0;
const SEG_H: f32 = 50.0;
/// CAMERA AND AIM's bars (mock 30 TRK), their left and width
const TRACK_X: f32 = 1080.0;
const TRACK_W: f32 = 380.0;
const TRACK_H: f32 = 14.0;
/// the tabs (mock 28 TAB), their text and the room at its sides
const TAB_Y: f32 = 134.0;
const TAB_H: f32 = 50.0;
const TAB_PAD: f32 = 30.0;
const TAB_GAP: f32 = 8.0;
/// what's said quietly
pub(super) const QUIET: [u8; 3] = [214, 170, 124];
/// a control waits this long for its new key or button
const WAIT: Duration = Duration::from_secs(5);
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

const CANT_MOVE: &str = "That one can't be moved.";
const WHEEL_STAYS: &str = "The wheel changes weapons and zooms.";

/// the pages, left to right
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Screen,
    More,
    Camera,
    Pad,
    Keys,
}

const TABS: [Tab; 5] = [Tab::Screen, Tab::More, Tab::Camera, Tab::Pad, Tab::Keys];

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Screen => "SCREEN AND SOUND",
            Tab::More => "MORE",
            Tab::Camera => "CAMERA AND AIM",
            Tab::Pad => "CONTROLLER",
            Tab::Keys => "KEYBOARD AND MOUSE",
        }
    }

    /// a page of controls (controls_page.rs)
    fn controls(self) -> bool {
        matches!(self, Tab::Pad | Tab::Keys)
    }
}

/// what the box can stand on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row {
    Window,
    Graphics,
    Resolution,
    FrameRate,
    Volume,
    Language,
    Mute,
    ShowFps,
    Renderer,
    Widescreen,
    /// the aim's speed for the device used last, sideways and up / down
    SpeedX,
    SpeedY,
    AimButton,
    WalkKey,
    /// a control that can be moved
    Control(Slot),
    /// COPY INFO FOR A REPORT
    Copy,
    Reset,
}

const SCREEN_ROWS: [Row; 5] = [Row::Window, Row::Graphics, Row::Resolution, Row::FrameRate, Row::Volume];
const MORE_ROWS: [Row; 5] = [Row::Language, Row::Mute, Row::ShowFps, Row::Renderer, Row::Widescreen];
const CAMERA_ROWS: [Row; 4] = [Row::SpeedX, Row::SpeedY, Row::AimButton, Row::WalkKey];

impl Row {
    fn label(self, model: &Model) -> &'static str {
        match self {
            Row::Window => "WINDOW",
            Row::Graphics => "GRAPHICS",
            Row::Resolution => "RESOLUTION",
            Row::FrameRate => "FRAME RATE",
            Row::Volume => "OVERALL VOLUME",
            Row::Language => "LANGUAGE",
            Row::Mute => "MUTE",
            Row::ShowFps => "SHOW FRAME RATE",
            Row::Renderer => "RENDERER",
            Row::Widescreen => "WIDESCREEN",
            Row::SpeedX => "AIM SPEED, SIDEWAYS",
            Row::SpeedY => "AIM SPEED, UP / DOWN",
            Row::AimButton => "AIM BUTTON",
            Row::WalkKey if model.runs_held() => "RUN KEY",
            Row::WalkKey => "WALK KEY",
            Row::Control(_) => "",
            Row::Copy => "COPY INFO FOR A REPORT",
            Row::Reset => "RESET TO DEFAULTS",
        }
    }

    /// its values are along a bar, which takes the mouse's drag and wheel
    fn bar(self) -> bool {
        matches!(self, Row::Volume | Row::SpeedX | Row::SpeedY)
    }
}

/// a page's rows w/ values, top to bottom
fn value_rows(tab: Tab, model: &Model) -> &'static [Row] {
    match tab {
        Tab::Screen => &SCREEN_ROWS,
        Tab::More => &MORE_ROWS,
        // the walk key is the keyboard's
        Tab::Camera => &CAMERA_ROWS[..if model.pad { 3 } else { 4 }],
        Tab::Pad | Tab::Keys => &[],
    }
}

/// everything on a page the box could stand on and where, x y w h in 1080p units, those that can't be changed now too
fn areas(tab: Tab, model: &Model) -> Vec<(Row, [f32; 4])> {
    let y0 = if tab == Tab::Camera { CAM_Y0 } else { ROW_Y0 };
    let mut all: Vec<_> = value_rows(tab, model).iter().enumerate().map(|(i, &row)| (row, [ROW_X, y0 + i as f32 * ROW_STEP, ROW_W, ROW_H])).collect();
    match tab {
        Tab::More => {
            all.push((Row::Copy, [ROW_X, RESET_Y, HALF_W, ROW_H]));
            all.push((Row::Reset, [ROW_X + ROW_W - HALF_W, RESET_Y, HALF_W, ROW_H]));
        }
        Tab::Screen | Tab::Camera => all.push((Row::Reset, [ROW_X, RESET_Y, ROW_W, ROW_H])),
        Tab::Pad | Tab::Keys => {
            all.extend(controls_page::areas(tab, model).into_iter().map(|(slot, area)| (Row::Control(slot), area)));
            all.push((Row::Reset, controls_page::RESET));
        }
    }
    all
}

/// those the box can stand on now
fn stops(tab: Tab, model: &Model) -> Vec<(Row, [f32; 4])> {
    areas(tab, model).into_iter().filter(|&(row, _)| !model.dim(tab, row)).collect()
}

/// a line under the rows: words, and signs of keys and buttons among them
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Words(String),
    /// what a control is on; by its meaning (TYPE A's on a controller)
    Sign(On, bool),
}

pub(super) type Line = Vec<Piece>;

pub(super) fn words(text: &str) -> Line {
    vec![Piece::Words(text.to_owned())]
}

/// what a row's value field shows
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Value {
    Text(String),
    /// the bar's segments lit, 0-20
    Volume(u32),
    /// along a line, in percent
    Percent(u32),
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
    pub controls: Controls,
    /// the game's control type, 0-3 A-D
    pub control_type: u8,
    /// a controller was used last
    pub pad: bool,
}

impl Model {
    /// zakuro's settings now (its defaults before the first frame) and this run's start
    pub fn read(control_type: u8) -> Model {
        let now = zakuro::front_settings().unwrap_or(FrontSettings { full_screen: true, volume: 1.0, ..FrontSettings::default() });
        Model { now, start: crate::recomp::start(), controls: (*controls::now()).clone(), control_type: control_type.min(3), pad: zakuro::input_scheme() == Scheme::Controller }
    }

    fn option(&self, key: &str, default: bool) -> bool {
        self.now.options.get(key).copied().unwrap_or(default)
    }

    /// TYPE D walks, and runs while its key is held
    pub fn runs_held(&self) -> bool {
        self.control_type == 3
    }

    fn french(&self) -> bool {
        self.now.language == Language::French
    }

    /// WIDESCREEN's value: on, on w/ the HUD in the middle, off
    fn wide(&self) -> usize {
        wide_value(self.option(WIDE_KEY, true), self.option(HUD_KEY, true))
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
    pub fn dim(&self, tab: Tab, row: Row) -> bool {
        match row {
            Row::Graphics => !self.start.upscaled_made || self.start.graphics_outside,
            Row::Resolution => self.start.resolution_outside.is_some(),
            Row::FrameRate => self.start.fps_outside.is_some(),
            Row::Volume => self.start.volume_outside.is_some(),
            Row::Renderer => self.now.only_opengl,
            Row::Control(_) => tab == Tab::Pad && !self.now.pads,
            Row::Reset => self.reset(tab).is_empty(),
            _ => false,
        }
    }

    pub fn shown(&self, row: Row) -> Shown {
        let dim = self.dim(Tab::Screen, row);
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
            Row::Language => {
                let french = self.french();
                two(!french, if french { "FRAN\u{c7}AIS" } else { "ENGLISH" }, (french != (self.now.started_language == Language::French)).then_some(AFTER_RESTART))
            }
            Row::Mute => two(!self.now.mute, if self.now.mute { "ON" } else { "OFF" }, None),
            Row::ShowFps => two(!self.now.show_fps, if self.now.show_fps { "ON" } else { "OFF" }, None),
            Row::Renderer => {
                let chosen = if self.now.only_opengl { Renderer::OpenGl } else { self.now.renderer };
                let vulkan = chosen == Renderer::Vulkan;
                two(vulkan, if vulkan { "VULKAN" } else { "OPENGL" }, (chosen != self.now.running_renderer).then_some(AFTER_RESTART))
            }
            Row::Widescreen => {
                let value = self.wide();
                let text = ["ON", "ON, HUD IN THE MIDDLE", "OFF"][value];
                let note = (value != wide_value(self.start.wide, self.start.hud_edges)).then_some(AFTER_RESTART);
                Shown { value: Value::Text(text.to_owned()), note, dim, first: value == 0, last: value == 2 }
            }
            Row::SpeedX | Row::SpeedY => {
                let percent = self.speed(row);
                Shown { value: Value::Percent(percent), note: None, dim, first: percent <= controls::SPEED_LEAST, last: percent >= controls::SPEED_MOST }
            }
            Row::AimButton => hold(self.controls.aim_toggle[self.pad as usize]),
            Row::WalkKey => hold(self.controls.walk_toggle),
            Row::Control(_) | Row::Copy | Row::Reset => Shown { value: Value::None, note: None, dim, first: false, last: false },
        }
    }

    /// the aim's speed of the device used last, percent
    fn speed(&self, row: Row) -> u32 {
        self.controls.aim_speed[self.pad as usize][(row == Row::SpeedY) as usize]
    }

    /// the changes that put a page's rows that can be changed back on their defaults
    pub fn reset(&self, tab: Tab) -> Vec<Change> {
        let defaults = Controls::default();
        let mut controls = self.controls.clone();
        match tab {
            Tab::Screen => return self.reset_screen(),
            Tab::More => return self.reset_more(),
            Tab::Camera => (controls.aim_speed, controls.aim_toggle, controls.walk_toggle) = (defaults.aim_speed, defaults.aim_toggle, defaults.walk_toggle),
            Tab::Pad => controls.reset_pad(),
            Tab::Keys => controls.reset_keys(),
        }
        controls.changes(&self.controls)
    }

    fn reset_more(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        if self.now.language != Language::English {
            changes.push(Change::Language(Language::English));
        }
        if self.now.mute {
            changes.push(Change::Mute(false));
        }
        if self.now.show_fps {
            changes.push(Change::ShowFps(false));
        }
        if !self.now.only_opengl && self.now.renderer != Renderer::Vulkan {
            changes.push(Change::Renderer(Renderer::Vulkan));
        }
        if self.wide() != 0 {
            changes.extend(wide_changes(0));
        }
        changes
    }

    fn reset_screen(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        if !self.now.full_screen {
            changes.push(Change::FullScreen(true));
        }
        if !self.dim(Tab::Screen, Row::Graphics) && self.upscaled() != crate::graphics::DEFAULT {
            changes.push(Change::Option(crate::graphics::SETTING.to_owned(), crate::graphics::DEFAULT));
        }
        if !self.dim(Tab::Screen, Row::Resolution) && self.now.resolution != 0 {
            changes.push(Change::Resolution(0));
        }
        if !self.dim(Tab::Screen, Row::FrameRate) && !self.fps_60() {
            changes.push(Change::Option(crate::recomp::FPS_KEY.to_owned(), true));
        }
        if !self.dim(Tab::Screen, Row::Volume) && self.volume() != SEGMENTS {
            changes.push(Change::Volume(1.0));
        }
        changes
    }

    /// what one step left (-1) or right (+1) changes, nothing at the end or on a dimmed row
    pub fn step(&self, row: Row, by: i32) -> Vec<Change> {
        let shown = self.shown(row);
        if shown.dim || (by < 0 && shown.first) || (by > 0 && shown.last) {
            return Vec::new();
        }
        let up = by > 0;
        let mut controls = self.controls.clone();
        vec![match row {
            Row::Window => Change::FullScreen(!up),
            Row::Graphics => Change::Option(crate::graphics::SETTING.to_owned(), !up),
            Row::Resolution => Change::Resolution((self.now.resolution.min(8) as i32 + by).clamp(0, 8) as u32),
            Row::FrameRate => Change::Option(crate::recomp::FPS_KEY.to_owned(), up),
            Row::Volume => Change::Volume(self.volume().saturating_add_signed(by).min(SEGMENTS) as f32 / SEGMENTS as f32),
            Row::Language => Change::Language(if up { Language::French } else { Language::English }),
            Row::Mute => Change::Mute(up),
            Row::ShowFps => Change::ShowFps(up),
            Row::Renderer => Change::Renderer(if up { Renderer::OpenGl } else { Renderer::Vulkan }),
            Row::Widescreen => return wide_changes(self.wide().saturating_add_signed(by as isize)),
            Row::SpeedX | Row::SpeedY => return self.set_bar(row, (self.speed(row) as i32 + by * controls::SPEED_STEP as i32) as u32),
            Row::AimButton => {
                controls.aim_toggle[self.pad as usize] = up;
                return controls.changes(&self.controls);
            }
            Row::WalkKey => {
                controls.walk_toggle = up;
                return controls.changes(&self.controls);
            }
            Row::Control(_) | Row::Copy | Row::Reset => return Vec::new(),
        }]
    }

    /// A on a row: its next value, after the last the first
    fn cycle(&self, row: Row) -> Vec<Change> {
        if row.bar() {
            return Vec::new();
        }
        let next = self.step(row, 1);
        if !next.is_empty() || self.shown(row).dim {
            return next;
        }
        match row {
            Row::Resolution => vec![Change::Resolution(0)],
            Row::Widescreen => wide_changes(0),
            _ => self.step(row, -1),
        }
    }

    /// a bar set to a value (the volume's segments, a speed's percent), if it can be and isn't
    fn set_bar(&self, row: Row, value: u32) -> Vec<Change> {
        if self.shown(row).dim {
            return Vec::new();
        }
        if row == Row::Volume {
            return if value == self.volume() { Vec::new() } else { vec![Change::Volume(value.min(SEGMENTS) as f32 / SEGMENTS as f32)] };
        }
        let mut controls = self.controls.clone();
        controls.aim_speed[self.pad as usize][(row == Row::SpeedY) as usize] = value.clamp(controls::SPEED_LEAST, controls::SPEED_MOST);
        controls.changes(&self.controls)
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
                Change::Mute(mute) => model.now.mute = *mute,
                Change::ShowFps(show) => model.now.show_fps = *show,
                Change::Language(language) => model.now.language = *language,
                Change::Renderer(renderer) => model.now.renderer = *renderer,
                Change::Value(..) | Change::Keys(_) | Change::Pad(_) => {}
            }
        }
        model.controls = self.controls.with(changes);
        model
    }
}

fn hold(toggle: bool) -> Shown {
    Shown { value: Value::Text(if toggle { "TOGGLE" } else { "HOLD" }.to_owned()), note: None, dim: false, first: !toggle, last: toggle }
}

fn wide_value(wide: bool, hud_edges: bool) -> usize {
    match (wide, hud_edges) {
        (true, true) => 0,
        (true, false) => 1,
        (false, _) => 2,
    }
}

fn wide_changes(value: usize) -> Vec<Change> {
    vec![Change::Option(WIDE_KEY.to_owned(), value < 2), Change::Option(HUD_KEY.to_owned(), value != 1)]
}

/// the help line under the rows
pub(super) fn help(model: &Model, at: &At, scheme: Scheme) -> Line {
    if let Some(wait) = &at.wait {
        return wait.refused.map(words).unwrap_or_else(|| {
            let what = if at.tab == Tab::Keys { "key or mouse button" } else { "button" };
            words(&format!("Press the new {what} for {}.", controls_page::name(at.tab, model, wait.slot)))
        });
    }
    if model.now.save_failed {
        return words("Couldn't save. These settings last until you close the game.");
    }
    if let Some(line) = &at.line {
        return line.clone();
    }
    let Some(row) = at.row else { return words("Connect a controller to change its buttons.") };
    let keyboard = scheme == Scheme::Keyboard;
    words(match row {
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
        Row::Language => "Changes the game's own texts. Our menus stay in English.",
        Row::Mute => "Silences everything. The volume keeps its value.",
        Row::ShowFps => "A small counter in a corner of the screen.",
        Row::Renderer => "Try the other one if the picture is wrong.",
        Row::Widescreen => "Off: the 3DS's own shape, with bars at the sides.",
        Row::SpeedX | Row::SpeedY => "Multiplies the AIMING SPEED of CONTROL SETTINGS.",
        Row::AimButton if model.controls.aim_toggle[model.pad as usize] => "Press once to aim, once more to stop.",
        Row::AimButton => "You aim while it is held.",
        Row::WalkKey => return walk_line(model),
        Row::Copy => "Copies what a bug report needs.",
        Row::Control(slot) => return controls_page::help(at.tab, model, slot),
        Row::Reset => match at.tab {
            Tab::Camera => "Puts this page back, for mouse and controller.",
            Tab::Pad => "Puts every controller button back, for all control types.",
            Tab::Keys => "Puts every key and mouse button back.",
            _ => "Puts every setting on this page back.",
        },
    })
}

/// the walk key's row (TYPE D's run key, which is its reload's)
fn walk_line(model: &Model) -> Line {
    let (slot, does, other) = if model.runs_held() { (Slot::Key("B"), "run", "walk") } else { (Slot::Own(controls::Own::Walk), "walk", "run") };
    let on = model.controls.get(slot);
    if on == On::Nothing {
        return words("That one has no key yet. Set it on the page KEYBOARD AND MOUSE.");
    }
    let [before, after] = if model.controls.walk_toggle { ["Press ".to_owned(), format!(" once to {does}, once more to {other}.")] } else { [format!("You {does} while "), " is held.".to_owned()] };
    vec![Piece::Words(before), Piece::Sign(on, false), Piece::Words(after)]
}

/// the actions bar (the mocks' acts28)
pub(super) fn actions(at: &At, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    use super::{circle_keys, keys, MOUSE_CLICK, MOUSE_DRAG, MOUSE_WHEEL};
    let keyboard = scheme == Scheme::Keyboard;
    let back = (if keyboard { keys(&["Esc"]) } else { Prompt::Button(labels::doing("B")) }, "Back");
    let select = |label| (if keyboard { keys(&["Enter", MOUSE_CLICK]) } else { Prompt::Button(labels::doing("A")) }, label);
    let page = (if keyboard { keys(&["Q", "E"]) } else { Prompt::Buttons(vec![labels::doing("LB"), labels::doing("RB")]) }, "Page");
    if at.wait.is_some() {
        return vec![(if keyboard { keys(&["Esc"]) } else { Prompt::Button(labels::doing("Menu")) }, "Cancel")];
    }
    let movement = if keyboard { circle_keys() } else { Prompt::DPad };
    if at.question.is_some() {
        return vec![(movement, "Move"), select("Select"), back];
    }
    match at.row {
        None => vec![page, back],
        Some(Row::Control(_)) => vec![(movement, "Move"), select("Change"), page, back],
        Some(Row::Copy | Row::Reset) => vec![(movement, "Move"), select("Select"), page, back],
        Some(row) => {
            let adjust = if row.bar() { "Adjust" } else { "Change" };
            if !keyboard {
                return vec![(Prompt::DPadLeftRight, adjust), page, back];
            }
            let (moves, changes) = if row.bar() { ("Move/Adjust", keys(&["Left", "Right", MOUSE_WHEEL, MOUSE_DRAG])) } else { ("Move/Change", keys(&["Left", "Right", MOUSE_CLICK])) };
            vec![(movement, moves), (changes, adjust), page, back]
        }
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

/// a control waiting for its new key or button
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wait {
    pub slot: Slot,
    since: Instant,
    /// the last one pressed can't be it: why
    refused: Option<&'static str>,
    /// seconds left, as drawn
    pub left: u32,
}

/// what a page shows
#[derive(Clone, Debug, PartialEq)]
pub(super) struct At {
    pub tab: Tab,
    /// the box, none w/ nothing to stand on
    pub row: Option<Row>,
    pub wait: Option<Wait>,
    /// RESET's question, the box on Yes
    pub question: Option<bool>,
    /// said instead of the row's own line, till something else is done
    pub line: Option<Line>,
    /// a controller was used last
    pub pad: bool,
    control_type: u8,
    /// a bar being dragged: the value under the mouse
    drag: Option<(Row, u32)>,
}

impl At {
    /// what a page crossfades on: another page, CAMERA AND AIM's other device, the controls' other type
    pub fn key(&self) -> u32 {
        let device = (self.tab == Tab::Camera && self.pad) as u32;
        let kind = if self.tab.controls() { self.control_type as u32 } else { 0 };
        self.tab as u32 | device << 4 | kind << 8
    }
}

/// the pages, open
#[derive(Debug)]
pub(super) struct RecompPage {
    at: At,
    /// the direction last pressed and when it repeats next
    repeat: Option<(Dir, Instant)>,
}

/// what a frame's input did
#[derive(Debug, Default, PartialEq)]
pub(super) struct Outcome {
    pub close: bool,
    pub sounds: u32,
    pub changes: Vec<Change>,
    /// starts to wait for a device's key or button, or stops
    pub capture: Option<Option<Scheme>>,
    /// COPY INFO FOR A REPORT was pressed
    pub report: bool,
}

/// a frame's input: the menu presses, what's held, the mouse, and what came for a waiting control
#[derive(Clone, Copy, Default)]
pub(super) struct Input {
    pub presses: MenuPresses,
    pub held: MenuPresses,
    pub mouse: Mouse,
    pub captured: Option<Captured>,
}

/// the options going away meanwhile (a click elsewhere, the game's own doing): the keys are the menus' again
impl Drop for RecompPage {
    fn drop(&mut self) {
        if self.at.wait.is_some() {
            zakuro::stop_capture();
        }
    }
}

fn inside(at: egui::Pos2, [x, y, w, h]: [f32; 4]) -> bool {
    at.x >= x && at.x < x + w && at.y >= y && at.y < y + h
}

impl RecompPage {
    /// opened, the box on the first row that can be changed (WINDOW, never dimmed)
    pub fn new() -> RecompPage {
        RecompPage { at: At { tab: Tab::Screen, row: Some(Row::Window), wait: None, question: None, line: None, pad: false, control_type: 0, drag: None }, repeat: None }
    }

    /// what it shows
    pub fn at(&self) -> &At {
        &self.at
    }

    /// the report was copied, and saved beside the settings or not
    pub fn reported(&mut self, saved: bool) {
        self.at.line = Some(words(if saved { "Copied. Also saved as report.txt." } else { "Copied." }));
    }

    fn open(&mut self, tab: Tab, model: &Model, out: &mut Outcome) {
        if tab != self.at.tab {
            self.at.tab = tab;
            self.at.row = stops(tab, model).first().map(|&(row, _)| row);
            (self.at.line, self.at.drag, self.repeat) = (None, None, None);
            out.sounds |= SOUND_MOVE;
        }
    }

    /// what's next from the box that way: up / down in its own column, round at the end, left / right in the other
    fn next(&self, model: &Model, dir: Dir) -> Option<Row> {
        let all = stops(self.at.tab, model);
        let [x, y, w, h] = all.iter().find(|(row, _)| Some(*row) == self.at.row)?.1;
        let others = || all.iter().filter(|(row, _)| Some(*row) != self.at.row);
        let score = |a: f32| (a * 100.0) as i64;
        let over = |r: &[f32; 4]| r[0] < x + w && x < r[0] + r[2];
        let found = match dir {
            Dir::Up | Dir::Down => {
                let way = if dir == Dir::Up { -1.0 } else { 1.0 };
                let column = || others().filter(|(_, r)| over(r));
                column().filter(|(_, r)| (r[1] - y) * way > 0.0).min_by_key(|(_, r)| score((r[1] - y).abs())).or_else(|| column().min_by_key(|(_, r)| score((r[1] - y) * way)))
            }
            Dir::Left | Dir::Right => {
                let way = if dir == Dir::Left { -1.0 } else { 1.0 };
                let middle = |r: &[f32; 4]| r[1] + r[3] / 2.0 - (y + h / 2.0);
                others().filter(|(_, r)| (r[0] - x) * way > 0.0 && !over(r) && middle(r).abs() <= 200.0).min_by_key(|(_, r)| score(middle(r).abs()))
            }
        };
        found.map(|&(row, _)| row)
    }

    /// a frame's input
    pub fn step(&mut self, now: Instant, model: &Model, input: Input) -> Outcome {
        let mut out = Outcome::default();
        let Input { presses, held, mouse, captured } = input;
        (self.at.pad, self.at.control_type) = (model.pad, model.control_type);
        if self.at.wait.is_some() {
            self.waiting(now, model, captured, &mut out);
            return out;
        }
        if self.at.question.is_some() {
            self.asking(model, presses, mouse, &mut out);
            return out;
        }
        if presses.b {
            self.at.drag = None;
            out.close = true;
            out.sounds |= SOUND_BACK;
            return out;
        }
        if presses.l || presses.r {
            let at = TABS.iter().position(|&tab| tab == self.at.tab).unwrap_or(0);
            if let Some(&tab) = TABS.get(if presses.l { at.wrapping_sub(1) } else { at + 1 }) {
                self.open(tab, model, &mut out);
                return out;
            }
        }
        // the box can't stay on a row that dimmed or went (RESET TO DEFAULTS once pressed, a controller unplugged)
        let all = stops(self.at.tab, model);
        if !all.iter().any(|(row, _)| Some(*row) == self.at.row) {
            self.at.row = all.first().map(|&(row, _)| row);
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
                // left / right repeat only on a bar
                if matches!(held_dir, Dir::Up | Dir::Down) || self.at.row.is_some_and(Row::bar) {
                    dir = Some(held_dir);
                }
                self.repeat = Some((held_dir, now + REPEAT_EVERY));
            }
        }
        if let Some(dir) = dir {
            self.at.line = None;
            let row = self.at.row.filter(|row| value_rows(self.at.tab, model).contains(row));
            if let (Dir::Left | Dir::Right, Some(row)) = (dir, row) {
                self.change(model.step(row, if dir == Dir::Left { -1 } else { 1 }), &mut out);
            } else if let Some(row) = self.next(model, dir) {
                self.at.row = Some(row);
                out.sounds |= SOUND_MOVE;
            }
        }
        if presses.a {
            if let Some(row) = self.at.row {
                self.press(now, model, row, &mut out);
            }
        }
        if self.at.wait.is_none() && self.at.question.is_none() {
            self.mouse(now, model, mouse, &mut out);
        }
        out
    }

    fn change(&self, changes: Vec<Change>, out: &mut Outcome) {
        if !changes.is_empty() {
            out.changes.extend(changes);
            out.sounds |= SOUND_MOVE;
        }
    }

    /// A on the box
    fn press(&mut self, now: Instant, model: &Model, row: Row, out: &mut Outcome) {
        self.at.line = None;
        match row {
            Row::Reset if self.at.tab.controls() => {
                self.at.question = Some(false);
                out.sounds |= SOUND_DECIDE;
            }
            Row::Reset => self.reset(model, out),
            Row::Copy => {
                out.report = true;
                out.sounds |= SOUND_DECIDE;
            }
            Row::Control(slot) => {
                self.at.wait = Some(Wait { slot, since: now, refused: None, left: WAIT.as_secs() as u32 });
                self.at.drag = None;
                self.repeat = None;
                out.capture = Some(Some(if self.at.tab == Tab::Keys { Scheme::Keyboard } else { Scheme::Controller }));
                out.sounds |= SOUND_DECIDE;
            }
            row => self.change(model.cycle(row), out),
        }
    }

    fn reset(&mut self, model: &Model, out: &mut Outcome) {
        let changes = model.reset(self.at.tab);
        if changes.is_empty() {
            return;
        }
        // the button dims: the box goes to the first row
        self.at.row = stops(self.at.tab, model).first().map(|&(row, _)| row);
        out.changes.extend(changes);
        out.sounds |= SOUND_DECIDE;
    }

    /// a control waits: what came is its new key or button, or why not
    fn waiting(&mut self, now: Instant, model: &Model, captured: Option<Captured>, out: &mut Outcome) {
        let Some(mut wait) = self.at.wait else { return };
        let mut ended = |page: &mut RecompPage, sound: u32| {
            page.at.wait = None;
            out.capture = Some(None);
            out.sounds |= sound;
        };
        let new = match captured {
            None => {
                let waited = now.saturating_duration_since(wait.since);
                if waited >= WAIT || (self.at.tab == Tab::Pad && !model.now.pads) {
                    ended(self, SOUND_BACK);
                } else {
                    wait.left = (WAIT - waited).as_secs_f32().ceil() as u32;
                    self.at.wait = Some(wait);
                }
                return;
            }
            Some(Captured::Cancelled) => return ended(self, SOUND_BACK),
            Some(Captured::Wheel) => Err(WHEEL_STAYS),
            Some(Captured::Key(key)) => controls::key_movable(key).then_some(On::Bind(zakuro::Bind::Key(key))).ok_or(CANT_MOVE),
            Some(Captured::Mouse(button)) => Some(zakuro::Bind::Mouse(button)).filter(|bind| bind.to_text().is_some()).map(On::Bind).ok_or(CANT_MOVE),
            // TYPE A's table is by what a button means: the Switch's A and B by their letter
            Some(Captured::Pad(button, kind)) => {
                let button = if matches!(wait.slot, Slot::A(_)) { kind.meaning(button) } else { button };
                controls::pad_movable(button).then_some(On::Pad(button)).ok_or(CANT_MOVE)
            }
        };
        match new {
            Err(why) => self.at.wait = Some(Wait { since: now, refused: Some(why), left: WAIT.as_secs() as u32, ..wait }),
            Ok(on) => {
                ended(self, SOUND_MOVE);
                let seen: Vec<Slot> = controls_page::areas(self.at.tab, model).into_iter().map(|(slot, _)| slot).collect();
                let mut controls = model.controls.clone();
                let swapped = controls.assign(wait.slot, on, &seen);
                out.changes.extend(controls.changes(&model.controls));
                self.at.line = swapped.map(|(other, was)| {
                    let name = controls_page::name(self.at.tab, model, other);
                    match was {
                        On::Nothing => words(&format!("{name} is not set now.")),
                        was => vec![Piece::Words(format!("{name} is now on ")), Piece::Sign(was, matches!(other, Slot::A(_))), Piece::Words(".".to_owned())],
                    }
                });
            }
        }
    }

    /// RESET's question
    fn asking(&mut self, model: &Model, presses: MenuPresses, mouse: Mouse, out: &mut Outcome) {
        let Some(mut yes) = self.at.question else { return };
        let mut pressed = presses.a;
        if presses.left || presses.right {
            if yes != presses.left {
                out.sounds |= SOUND_MOVE;
            }
            yes = presses.left;
        }
        if let Some(at) = mouse.at {
            if let Some(over) = question_buttons().iter().position(|&area| inside(at, area)) {
                if (mouse.moved || mouse.click) && yes != (over == 0) {
                    yes = over == 0;
                    out.sounds |= SOUND_MOVE;
                }
                pressed |= mouse.click;
            }
        }
        self.at.question = Some(yes);
        if presses.b || (pressed && !yes) {
            self.at.question = None;
            out.sounds |= SOUND_BACK;
        } else if pressed {
            self.at.question = None;
            self.reset(model, out);
        }
    }

    fn mouse(&mut self, now: Instant, model: &Model, mouse: Mouse, out: &mut Outcome) {
        let Some(at) = mouse.at else {
            self.at.drag = None;
            return;
        };
        if let Some((row, was)) = self.at.drag {
            let value = bar_value(row, at.x);
            if value != was {
                self.at.drag = Some((row, value));
                self.change(model.set_bar(row, value), out);
            }
            if !mouse.down || mouse.released {
                self.at.drag = None;
            }
            return;
        }
        if mouse.click {
            if let Some((tab, _)) = tab_areas().into_iter().find(|&(_, area)| inside(at, area)) {
                self.open(tab, model, out);
                return;
            }
        }
        let Some((row, area)) = stops(self.at.tab, model).into_iter().find(|&(_, area)| inside(at, area)) else { return };
        if mouse.moved && Some(row) != self.at.row {
            self.at.row = Some(row);
            self.at.line = None;
            out.sounds |= SOUND_MOVE;
        }
        if row.bar() {
            if mouse.pressed && inside(at, bar_area(row, area)) {
                // a press jumps there at once, a drag goes on from it
                self.at.row = Some(row);
                let value = bar_value(row, at.x);
                self.change(model.set_bar(row, value), out);
                self.at.drag = (!mouse.released).then_some((row, value));
                return;
            }
            if mouse.wheel != 0 {
                self.change(model.step(row, mouse.wheel.signum()), out);
                return;
            }
        }
        if !mouse.click {
            return;
        }
        self.at.row = Some(row);
        self.at.line = None;
        if !value_rows(self.at.tab, model).contains(&row) {
            self.press(now, model, row, out);
            return;
        }
        // a half of the field; on a bar only the arrows, off it
        let field = field(area);
        let [left, right] = if row.bar() { arrow_areas(field) } else { halves(field) };
        if inside(at, left) {
            self.change(model.step(row, -1), out);
        } else if inside(at, right) {
            self.change(model.step(row, 1), out);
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

fn halves([fx, y, fw, h]: [f32; 4]) -> [[f32; 4]; 2] {
    [[fx, y, fw / 2.0, h], [fx + fw / 2.0, y, fw / 2.0, h]]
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

/// what a point along a row's bar means
fn bar_value(row: Row, x: f32) -> u32 {
    if row == Row::Volume {
        return volume_at(field([ROW_X, 0.0, ROW_W, ROW_H]), x);
    }
    let steps = (controls::SPEED_MOST - controls::SPEED_LEAST) / controls::SPEED_STEP;
    let at = ((x - TRACK_X) / TRACK_W * steps as f32).round().clamp(0.0, steps as f32) as u32;
    controls::SPEED_LEAST + at * controls::SPEED_STEP
}

/// the press-and-drag on a bar: between the arrows
fn bar_area(row: Row, area: [f32; 4]) -> [f32; 4] {
    let [_, y, _, h] = area;
    if row != Row::Volume {
        return [TRACK_X - 19.0, y, TRACK_W + 38.0, h];
    }
    let (x0, _) = segments_at(field(area));
    let width = SEGMENTS as f32 * SEG_PITCH - (SEG_PITCH - SEG_W);
    [x0 - 30.0, y, width + 60.0, h]
}

/// the tabs' widths are their text's in the game's font, measured as they're first drawn
static TAB_WIDTHS: std::sync::OnceLock<[f32; 5]> = std::sync::OnceLock::new();

/// each tab and where it is
fn tab_areas() -> Vec<(Tab, [f32; 4])> {
    let widths = TAB_WIDTHS.get().copied().unwrap_or([250.0; 5]);
    let mut x = 960.0 - (widths.iter().sum::<f32>() + TAB_GAP * 4.0) / 2.0;
    TABS.into_iter()
        .zip(widths)
        .map(|(tab, w)| {
            let area = [x, TAB_Y, w, TAB_H];
            x += w + TAB_GAP;
            (tab, area)
        })
        .collect()
}

fn draw_tabs(canvas: &Canvas, textures: &Textures, at: &At) {
    TAB_WIDTHS.get_or_init(|| TABS.map(|tab| textures.eng.font.width(tab.label()) * 2.5 + 2.0 * TAB_PAD));
    let tabs = tab_areas();
    for &(tab, [x, y, w, h]) in &tabs {
        let on = tab == at.tab;
        canvas.fill(x, y, w, h, rgba(BLACK, if on { 0.7 } else { 0.68 }));
        if on {
            canvas.fill(x, y, w, h, rgba(ACCENT, 0.42));
        }
        let line = if on { 4.0 } else { 2.0 };
        canvas.fill(x, y + h - line, w, line, if on { rgba(ACCENT_HI, 1.0) } else { rgba(ACCENT, 0.45) });
        canvas.text(&textures.eng, tab.label(), x + w / 2.0, y + 5.0, 2.5, rgba(if on { WHITE } else { QUIET }, 1.0), Align::Center, true, false);
        if on && at.row.is_none() {
            canvas.selbox(x, y, w, h);
        }
    }
    // what turns the pages, at the ends
    let names = if at.pad { ["LB", "RB"].map(labels::doing) } else { ["Q", "E"] };
    let (first, last) = (tabs[0].1, tabs[4].1);
    let yc = TAB_Y + TAB_H / 2.0;
    let sign = |canvas: &Canvas, name: &str, x: f32| {
        let small = canvas.scaled(x, yc, 0.8);
        0.8 * if at.pad { small.prompt_sized(textures, name, 0.0, -27.0, 54.0) } else { small.keycap_sized(&textures.eng, name, 0.0, -26.0, 52.0, 2.7) }
    };
    let width = sign(&canvas.unseen(), names[0], 0.0);
    sign(canvas, names[0], first[0] - 18.0 - width);
    sign(canvas, names[1], last[0] + last[2] + 18.0);
}

/// the question of the controls' RESET (mock question28), over all but the bar: x y w h, and its buttons
const QUESTION: [f32; 4] = [410.0, 321.0, 1100.0, 438.0];

fn question_buttons() -> [[f32; 4]; 2] {
    let y = QUESTION[1] + QUESTION[3] - 144.0;
    [[570.0, y, 340.0, 88.0], [1010.0, y, 340.0, 88.0]]
}

pub(super) fn draw_question(canvas: &Canvas, textures: &Textures, tab: Tab, yes: bool) {
    let [x, y, w, h] = QUESTION;
    canvas.fill(0.0, 0.0, 1920.0, 1080.0, rgba(BLACK, 0.62));
    canvas.fill(x, y, w, h, Color32::from_rgba_unmultiplied(6, 3, 1, 245));
    canvas.fill(x, y + h - 3.0, w, 3.0, rgba(ACCENT_HI, 1.0));
    canvas.part3(&textures.option, super::GREY_BUTTON, 8.0, x, y, w, 96.0);
    canvas.text(&textures.opt, "RESET", 960.0, y + 16.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    let lines = if tab == Tab::Pad { ["Reset the controller's buttons?", "(TYPE A's, and those of TYPE B, C and D.)"] } else { ["Reset the keys and mouse buttons?", "(For all control types.)"] };
    for (i, line) in lines.into_iter().enumerate() {
        canvas.text(&textures.eng, line, 960.0, y + 134.0 + 62.0 * i as f32, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
    }
    for (i, ([bx, by, bw, bh], label)) in question_buttons().into_iter().zip(["Yes", "No"]).enumerate() {
        let on = yes == (i == 0);
        canvas.part3(&textures.option, if on { super::ORANGE_BUTTON } else { super::GREY_BUTTON }, 8.0, bx, by, bw, bh);
        canvas.text(&textures.eng, label, bx + bw / 2.0, by + 20.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
        if on {
            canvas.selbox(bx, by, bw, bh);
        }
    }
}

/// the line under the rows, its middle at the page's (mock lineOf)
pub(super) fn draw_line(canvas: &Canvas, textures: &Textures, line: &Line) {
    const K: f32 = 0.78;
    let draw = |canvas: &Canvas, mut x: f32| {
        for piece in line {
            x += match piece {
                Piece::Words(text) => canvas.text(&textures.eng, text, x, 936.0, 3.0, rgba(WHITE, 1.0), Align::Left, true, false).max(textures.eng.font.width(text) * 3.0),
                Piece::Sign(on, by_meaning) => controls_page::sign(canvas, textures, *on, *by_meaning, x + 4.0, 958.0, K) + 8.0,
            };
        }
        x
    };
    let width = draw(&canvas.unseen(), 0.0);
    draw(canvas, 960.0 - width / 2.0);
}

/// the title, the tabs and a page's rows (the backdrop, help strip and bar are the options')
pub(super) fn draw(canvas: &Canvas, textures: &Textures, model: &Model, at: &At) {
    canvas.text(&textures.opt, TITLE, 960.0, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    draw_tabs(canvas, textures, at);
    // the device this page is of, while another one's fades in
    let mut model = model.clone();
    (model.pad, model.control_type) = (at.pad, at.control_type);
    let model = &model;
    if at.tab == Tab::Camera {
        // whose values these are
        canvas.fill(ROW_X, 202.0, ROW_W, 48.0, rgba(BLACK, 0.62));
        canvas.fill(ROW_X, 248.0, ROW_W, 2.0, rgba(ACCENT, 0.55));
        let (whose, others) = if at.pad { ("CONTROLLER", "The mouse has its own values.") } else { ("MOUSE", "The controller has its own values.") };
        canvas.text(&textures.eng, whose, ROW_X + 40.0, 205.0, 2.5, rgba(ACCENT_HI, 1.0), Align::Left, true, false);
        let width = textures.eng.font.width(others) * 2.5;
        canvas.text(&textures.eng, others, ROW_X + ROW_W - 40.0 - width, 205.0, 2.5, rgba(QUIET, 1.0), Align::Left, true, false);
    }
    if at.tab.controls() {
        controls_page::draw(canvas, textures, model, at);
    }
    for (row, area) in areas(at.tab, model) {
        let focused = at.row == Some(row);
        match row {
            Row::Control(_) => {}
            Row::Copy | Row::Reset => draw_button(canvas, textures, row.label(model), area, model.dim(at.tab, row), focused, if at.tab.controls() { 3.0 } else { 4.0 }),
            row => {
                let mut shown = model.shown(row);
                if let Some((_, value)) = at.drag.filter(|(dragged, _)| *dragged == row) {
                    shown.value = if row == Row::Volume { Value::Volume(value) } else { Value::Percent(value) };
                }
                draw_row(canvas, textures, row.label(model), area, &shown, focused);
            }
        }
    }
    if at.tab.controls() {
        controls_page::draw_waiting(canvas, textures, model, at);
    }
}

/// a row (mock row): the plate, the label, the note, the value or the bar; focused, the game's
/// orange value field w/ its arrows (the one w/ nothing further dimmed) and the line under the row
fn draw_row(canvas: &Canvas, textures: &Textures, label: &str, area: [f32; 4], shown: &Shown, focus: bool) {
    let [x, y, w, h] = area;
    let [fx, _, fw, _] = field(area);
    let alpha = if shown.dim { DIM } else { 1.0 };
    canvas.fill(x, y, w, h, rgba(BLACK, 0.62));
    canvas.text(&textures.eng, label, x + 40.0, y + 16.0, 4.0, rgba(WHITE, alpha), Align::Left, true, false);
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
        canvas.text(&textures.eng, note, fx - 24.0 - width, y + 28.0, 2.5, colour, Align::Left, true, false);
    }
    match &shown.value {
        Value::Volume(lit) => {
            let (x0, top) = segments_at(field(area));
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
            let k = if textures.eng.font.width(value) * 4.0 > fw - 170.0 { 3.0 } else { 4.0 };
            canvas.text(&textures.eng, value, fx + fw / 2.0, y + (h - 16.0 * k) / 2.0 + 2.0, k, rgba(WHITE, alpha), Align::Center, true, false);
        }
        Value::Percent(percent) => draw_track(&canvas.faded(alpha), textures, *percent, area),
        Value::None => {}
    }
    if focus {
        canvas.selbox(x, y, w, h);
    }
}

/// a value along a line w/ a mark at 100 %, and its number (mock 30)
fn draw_track(canvas: &Canvas, textures: &Textures, percent: u32, area: [f32; 4]) {
    let [fx, y, fw, h] = field(area);
    let top = y + (h - TRACK_H) / 2.0;
    let at = |percent: u32| TRACK_X + TRACK_W * (percent - controls::SPEED_LEAST) as f32 / (controls::SPEED_MOST - controls::SPEED_LEAST) as f32;
    let round = |r: f32| (r * canvas.k).round().clamp(0.0, 255.0) as u8;
    canvas.painter.rect(canvas.rect(TRACK_X, top, TRACK_W, TRACK_H), round(7.0), Color32::BLACK, Stroke::new(2.0 * canvas.k, Color32::from_rgb(120, 75, 0)), egui::StrokeKind::Inside);
    canvas.painter.rect_filled(canvas.rect(TRACK_X, top, (at(percent) - TRACK_X).max(TRACK_H), TRACK_H), round(7.0), Color32::from_rgb(255, 150, 0));
    canvas.fill(at(100) - 2.0, top - 9.0, 4.0, TRACK_H + 18.0, rgba(ACCENT_HI, 0.8));
    let knob = canvas.rect(at(percent) - 8.0, top + TRACK_H / 2.0 - 20.0, 16.0, 40.0);
    canvas.painter.rect_filled(knob.expand(2.0 * canvas.k), round(5.0), Color32::from_rgba_unmultiplied(20, 8, 3, 230));
    canvas.painter.rect_filled(knob, round(4.0), rgba(super::CORNER, 1.0));
    let number = format!("{percent} %");
    let width = textures.eng.font.width(&number) * 4.0;
    canvas.text(&textures.eng, &number, fx + fw - 92.0 - width, y + 15.0, 4.0, rgba(WHITE, 1.0), Align::Left, true, false);
}

/// a button (mock button28): the plate, the game's highlight bar w/ the box on it
fn draw_button(canvas: &Canvas, textures: &Textures, label: &str, [x, y, w, h]: [f32; 4], dim: bool, focus: bool, scale: f32) {
    canvas.fill(x, y, w, h, rgba(BLACK, 0.62));
    if focus {
        canvas.hilite(&textures.atlas, x, y, w, h);
    }
    canvas.text(&textures.eng, label, x + w / 2.0, y + (h - 16.0 * scale) / 2.0 + scale * 0.6, scale, rgba(WHITE, if dim { DIM } else { 1.0 }), Align::Center, true, false);
    if focus {
        canvas.selbox(x, y, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zakuro::egui::Pos2;

    impl Model {
        pub fn for_test() -> Model {
            let now = FrontSettings { full_screen: true, resolution: 0, started_resolution: 5, auto_resolution: 5, volume: 1.0, pads: true, ..FrontSettings::default() };
            let start = Start { upscaled_made: true, upscaled_in_use: true, fps_60: true, wide: true, hud_edges: true, ..Start::default() };
            Model { now, start, controls: Controls::default(), control_type: 0, pad: false }
        }
    }

    fn model() -> Model {
        Model::for_test()
    }

    /// said of a page
    fn on(tab: Tab, row: Row) -> At {
        At { tab, row: Some(row), ..RecompPage::new().at.clone() }
    }

    fn line(line: Line) -> String {
        line.iter().map(|piece| if let Piece::Words(words) = piece { words.as_str() } else { "[]" }).collect()
    }

    fn area(m: &Model, tab: Tab, row: Row) -> [f32; 4] {
        areas(tab, m).into_iter().find(|&(other, _)| other == row).unwrap().1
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
        assert!(SCREEN_ROWS.iter().all(|&row| m.shown(row).note.is_none()));
        assert!(m.dim(Tab::Screen, Row::Reset), "Reset dimmed while all is default");
        // the arrow w/ nothing further dims
        assert!(m.shown(Row::Window).first && !m.shown(Row::Window).last);
        assert!(m.shown(Row::FrameRate).last);
    }

    #[test]
    fn restart_rows_wait_and_go_back() {
        let m = model();
        let original = m.with(&m.step(Row::Graphics, 1));
        assert_eq!(text(&original.shown(Row::Graphics)), "ORIGINAL");
        assert_eq!(original.shown(Row::Graphics).note, Some(AFTER_RESTART));
        assert!(!original.dim(Tab::Screen, Row::Reset));
        let back = original.with(&original.step(Row::Graphics, -1));
        assert_eq!(back.shown(Row::Graphics).note, None);
        // 5x chosen at a start of Auto (5x) changes nothing; 3x does
        let five = m.with(&[Change::Resolution(5)]);
        assert_eq!(five.shown(Row::Resolution).note, None);
        let three = m.with(&[Change::Resolution(3)]);
        assert_eq!(text(&three.shown(Row::Resolution)), "3x");
        assert_eq!(three.shown(Row::Resolution).note, Some(AFTER_RESTART));
        let thirty = m.with(&m.step(Row::FrameRate, -1));
        assert_eq!(text(&thirty.shown(Row::FrameRate)), "30 FPS");
        assert_eq!(thirty.shown(Row::FrameRate).note, Some(AFTER_RESTART));
        // no wrapping
        assert_eq!(m.step(Row::Window, -1), vec![]);
        assert_eq!(m.step(Row::Resolution, -1), vec![]);
        assert_eq!(m.with(&[Change::Resolution(8)]).step(Row::Resolution, 1), vec![]);
        assert_eq!(m.step(Row::Volume, 1), vec![]);
        assert_eq!(m.step(Row::Volume, -1), vec![Change::Volume(0.95)]);
    }

    #[test]
    fn set_from_outside() {
        let mut m = model();
        m.start = Start { window_outside: Some(false), graphics_outside: true, upscaled_made: true, upscaled_in_use: false, resolution_outside: Some(2), fps_outside: Some(false), fps_60: false, volume_outside: Some(35), ..m.start };
        m.now.full_screen = false;
        for row in [Row::Graphics, Row::Resolution, Row::FrameRate, Row::Volume] {
            assert!(m.dim(Tab::Screen, row), "{row:?}");
            assert_eq!(m.shown(row).note, Some(SET_AT_START));
            assert_eq!(m.step(row, 1), vec![]);
            assert_eq!(m.step(row, -1), vec![]);
        }
        assert_eq!(text(&m.shown(Row::Resolution)), "2x");
        assert_eq!(m.shown(Row::Volume).value, Value::Volume(7));
        // the window: noted, never dimmed
        assert!(!m.dim(Tab::Screen, Row::Window));
        assert_eq!(m.shown(Row::Window).note, Some(SET_AT_START));
        assert_eq!(m.step(Row::Window, -1), vec![Change::FullScreen(true)]);
        assert!(line(help(&m, &on(Tab::Screen, Row::Window), Scheme::Keyboard)).starts_with("Started in a window"));
        // Reset: only the window
        assert_eq!(m.reset(Tab::Screen), vec![Change::FullScreen(true)]);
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
        assert!(m.reset(Tab::Screen).is_empty());
    }

    fn step(page: &mut RecompPage, now: Instant, m: &Model, presses: MenuPresses, held: MenuPresses, mouse: Mouse) -> Outcome {
        page.step(now, m, Input { presses, held, mouse, captured: None })
    }

    fn pressed(page: &mut RecompPage, m: &Model, f: impl FnOnce(&mut MenuPresses)) -> Outcome {
        step(page, Instant::now(), m, press(f), MenuPresses::default(), Mouse::default())
    }

    #[test]
    fn keys_move_change_and_reset() {
        let now = Instant::now();
        let mut page = RecompPage::new();
        let m = model();
        let none = MenuPresses::default();
        for _ in 0..4 {
            pressed(&mut page, &m, |p| p.down = true);
        }
        assert_eq!(page.at.row, Some(Row::Volume));
        // Reset is dimmed: round to the first, and back
        assert_eq!(pressed(&mut page, &m, |p| p.down = true).sounds, SOUND_MOVE);
        assert_eq!(page.at.row, Some(Row::Window));
        pressed(&mut page, &m, |p| p.up = true);
        assert_eq!(page.at.row, Some(Row::Volume));
        // A does nothing on a bar; left lowers the volume
        assert!(pressed(&mut page, &m, |p| p.a = true).changes.is_empty());
        let out = step(&mut page, now, &m, press(|p| p.left = true), none, Mouse::default());
        assert_eq!((out.changes.clone(), out.sounds), (vec![Change::Volume(0.95)], SOUND_MOVE));
        // held left repeats on the volume after a moment
        let m = m.with(&out.changes);
        let held = press(|p| p.left = true);
        assert!(step(&mut page, now + Duration::from_millis(100), &m, none, held, Mouse::default()).changes.is_empty());
        assert_eq!(step(&mut page, now + Duration::from_millis(400), &m, none, held, Mouse::default()).changes, vec![Change::Volume(0.9)]);
        // now Reset is lit: down reaches it, A resets and the box goes to WINDOW
        pressed(&mut page, &m, |p| p.down = true);
        assert_eq!(page.at.row, Some(Row::Reset));
        let out = pressed(&mut page, &m, |p| p.a = true);
        assert_eq!((page.at.row, out.sounds, out.changes), (Some(Row::Window), SOUND_DECIDE, vec![Change::Volume(1.0)]));
        // A goes round a row's values
        assert_eq!(pressed(&mut page, &m, |p| p.a = true).changes, vec![Change::FullScreen(false)]);
        assert_eq!(pressed(&mut page, &m.with(&[Change::FullScreen(false)]), |p| p.a = true).changes, vec![Change::FullScreen(true)]);
        // B closes
        let out = pressed(&mut page, &m, |p| p.b = true);
        assert!(out.close);
        assert_eq!(out.sounds, SOUND_BACK);
    }

    #[test]
    fn up_down_win_and_change_steps_once_a_press() {
        let now = Instant::now();
        let mut page = RecompPage::new();
        let m = model();
        let out = pressed(&mut page, &m, |p| (p.down, p.right) = (true, true));
        assert_eq!((page.at.row, out.changes.len()), (Some(Row::Graphics), 0));
        // right held on a two-value row: one step only
        let held = press(|p| p.right = true);
        let out = step(&mut page, now, &m, held, held, Mouse::default());
        assert_eq!(out.changes.len(), 1);
        let m = m.with(&out.changes);
        assert!(step(&mut page, now + Duration::from_millis(500), &m, MenuPresses::default(), held, Mouse::default()).changes.is_empty());
    }

    #[test]
    fn the_pages_turn_and_start_at_their_first_row() {
        let mut page = RecompPage::new();
        let m = model();
        assert_eq!(pressed(&mut page, &m, |p| p.l = true), Outcome::default(), "nothing before the first");
        for (tab, row) in [(Tab::More, Row::Language), (Tab::Camera, Row::SpeedX), (Tab::Pad, Row::Control(Slot::A(controls::Act::Aim))), (Tab::Keys, Row::Control(Slot::Key("Circle pad up")))] {
            assert_eq!(pressed(&mut page, &m, |p| p.r = true).sounds, SOUND_MOVE);
            assert_eq!((page.at.tab, page.at.row), (tab, Some(row)));
        }
        assert_eq!(pressed(&mut page, &m, |p| p.r = true), Outcome::default());
        // MORE's two buttons side by side
        page.at.tab = Tab::More;
        page.at.row = Some(Row::Widescreen);
        let m = m.with(&[Change::Mute(true)]);
        pressed(&mut page, &m, |p| p.down = true);
        assert_eq!(page.at.row, Some(Row::Copy));
        assert!(pressed(&mut page, &m, |p| p.a = true).report);
        page.reported(true);
        assert_eq!(line(help(&m, &page.at, Scheme::Keyboard)), "Copied. Also saved as report.txt.");
        pressed(&mut page, &m, |p| p.right = true);
        assert_eq!(page.at.row, Some(Row::Reset));
        assert_eq!(pressed(&mut page, &m, |p| p.a = true).changes, vec![Change::Mute(false)]);
    }

    #[test]
    fn more_and_their_defaults() {
        let m = model();
        assert!(m.reset(Tab::More).is_empty() && m.reset(Tab::Camera).is_empty());
        let french = m.with(&m.step(Row::Language, 1));
        assert_eq!((text(&french.shown(Row::Language)), french.shown(Row::Language).note), ("FRAN\u{c7}AIS", Some(AFTER_RESTART)));
        let middle = m.with(&m.step(Row::Widescreen, 1));
        assert_eq!(text(&middle.shown(Row::Widescreen)), "ON, HUD IN THE MIDDLE");
        let off = middle.with(&middle.step(Row::Widescreen, 1));
        assert_eq!((text(&off.shown(Row::Widescreen)), off.shown(Row::Widescreen).last), ("OFF", true));
        assert_eq!(off.with(&off.cycle(Row::Widescreen)).shown(Row::Widescreen).note, None);
        let mut one = m.clone();
        (one.now.only_opengl, one.now.running_renderer) = (true, Renderer::OpenGl);
        assert_eq!((text(&one.shown(Row::Renderer)), one.shown(Row::Renderer).note), ("OPENGL", None));
        assert!(one.dim(Tab::More, Row::Renderer) && !stops(Tab::More, &one).iter().any(|(row, _)| *row == Row::Renderer));
    }

    #[test]
    fn aim_speeds_are_the_devices_own() {
        let m = model();
        let fast = m.with(&m.set_bar(Row::SpeedX, 150));
        assert_eq!(fast.shown(Row::SpeedX).value, Value::Percent(150));
        assert_eq!(fast.shown(Row::SpeedY).value, Value::Percent(100));
        let pad = Model { pad: true, ..fast.clone() };
        assert_eq!(pad.shown(Row::SpeedX).value, Value::Percent(100));
        assert_eq!(value_rows(Tab::Camera, &pad).len(), 3);
        assert_eq!((bar_value(Row::SpeedX, TRACK_X - 50.0), bar_value(Row::SpeedX, TRACK_X + TRACK_W)), (25, 300));
        // either device's puts Reset back on
        assert!(!pad.reset(Tab::Camera).is_empty());
        assert!(pad.with(&pad.reset(Tab::Camera)).reset(Tab::Camera).is_empty());
        let toggled = m.with(&m.step(Row::WalkKey, 1));
        assert_eq!(line(help(&toggled, &on(Tab::Camera, Row::WalkKey), Scheme::Keyboard)), "Press [] once to walk, once more to run.");
        let run = Model { control_type: 3, ..m };
        assert_eq!(Row::WalkKey.label(&run), "RUN KEY");
        assert_eq!(line(help(&run, &on(Tab::Camera, Row::WalkKey), Scheme::Keyboard)), "You run while [] is held.");
    }

    fn waiting(tab: Tab, slot: Slot, m: &Model) -> (RecompPage, Instant) {
        let mut page = RecompPage::new();
        (page.at.tab, page.at.row) = (tab, Some(Row::Control(slot)));
        let now = Instant::now();
        let out = step(&mut page, now, m, press(|p| p.a = true), MenuPresses::default(), Mouse::default());
        assert!(matches!(out.capture, Some(Some(_))) && page.at.wait.is_some());
        (page, now)
    }

    fn came(page: &mut RecompPage, now: Instant, m: &Model, captured: Captured) -> Outcome {
        page.step(now, m, Input { captured: Some(captured), ..Input::default() })
    }

    #[test]
    fn a_control_takes_the_next_button() {
        use controls::Act;
        use zakuro::{PadButton as B, PadKind};
        let m = model();
        let slot = Slot::A(Act::Shoot);
        let (mut page, now) = waiting(Tab::Pad, slot, &m);
        // refused: the wait starts again
        let later = now + Duration::from_secs(4);
        assert_eq!(came(&mut page, later, &m, Captured::Pad(B::Select, PadKind::Xbox)).capture, None);
        assert_eq!(line(help(&m, &page.at, Scheme::Controller)), CANT_MOVE);
        step(&mut page, later + Duration::from_millis(4500), &m, MenuPresses::default(), MenuPresses::default(), Mouse::default());
        assert_eq!(page.at.wait.unwrap().left, 1);
        // X was Reload's: they swap
        let out = came(&mut page, later, &m, Captured::Pad(B::West, PadKind::Xbox));
        assert_eq!((out.capture, page.at.wait), (Some(None), None));
        let swapped = m.with(&out.changes);
        assert_eq!((swapped.controls.get(slot), swapped.controls.get(Slot::A(Act::Reload))), (On::Pad(B::West), On::Pad(B::RightTrigger2)));
        assert_eq!(line(help(&swapped, &page.at, Scheme::Controller)), "Reload is now on [].");
        // the Switch's A by its letter in TYPE A, by its place in the others
        let (mut page, now) = waiting(Tab::Pad, slot, &m);
        assert_eq!(m.with(&came(&mut page, now, &m, Captured::Pad(B::East, PadKind::Switch)).changes).controls.get(slot), On::Pad(B::South));
        let b = Model { control_type: 1, ..m.clone() };
        let slot = Slot::Pad("Y");
        let (mut page, now) = waiting(Tab::Pad, slot, &b);
        let out = came(&mut page, now, &b, Captured::Pad(B::LeftTrigger2, PadKind::Switch));
        assert_eq!(b.with(&out.changes).controls.get(slot), On::Pad(B::LeftTrigger2));
        assert_eq!(line(help(&b, &page.at, Scheme::Controller)), "TYPE C's Previous Weapon is now on [].");
    }

    #[test]
    fn a_wait_ends() {
        let m = model();
        let slot = Slot::Key("B");
        for captured in [None, Some(Captured::Cancelled)] {
            let (mut page, now) = waiting(Tab::Keys, slot, &m);
            let out = page.step(now + WAIT, &m, Input { captured, ..Input::default() });
            assert_eq!((page.at.wait, out.capture, out.changes, out.close), (None, Some(None), vec![], false));
        }
        let (mut page, now) = waiting(Tab::Keys, slot, &m);
        came(&mut page, now, &m, Captured::Wheel);
        assert_eq!(page.at.wait.unwrap().refused, Some(WHEEL_STAYS));
        // unplugged
        let (mut page, now) = waiting(Tab::Pad, Slot::A(controls::Act::Aim), &m);
        let mut without = m.clone();
        without.now.pads = false;
        assert_eq!(page.step(now, &without, Input::default()).capture, Some(None));
        step(&mut page, now, &without, MenuPresses::default(), MenuPresses::default(), Mouse::default());
        assert_eq!(page.at.row, None, "read only");
    }

    #[test]
    fn the_controls_reset_asks() {
        let m = model();
        let mut controls = m.controls.clone();
        controls.assign(Slot::Key("B"), On::Bind(zakuro::Bind::Key(zakuro::KeyCode::KeyG)), &[]);
        let moved = m.with(&controls.changes(&m.controls));
        let mut page = RecompPage::new();
        (page.at.tab, page.at.row) = (Tab::Keys, Some(Row::Reset));
        assert!(pressed(&mut page, &moved, |p| p.a = true).changes.is_empty());
        assert_eq!(page.at.question, Some(false), "the box on No");
        pressed(&mut page, &moved, |p| p.a = true);
        assert_eq!(page.at.question, None);
        pressed(&mut page, &moved, |p| p.a = true);
        pressed(&mut page, &moved, |p| p.left = true);
        let out = pressed(&mut page, &moved, |p| p.a = true);
        assert!(moved.with(&out.changes).controls.keys_are_default());
        // back is only No
        pressed(&mut page, &moved, |p| p.a = true);
        page.at.row = Some(Row::Reset);
        assert!(!pressed(&mut page, &moved, |p| p.b = true).close);
    }

    #[test]
    fn the_mouse() {
        let now = Instant::now();
        let mut page = RecompPage::new();
        let m = model();
        let none = MenuPresses::default();
        let at = |x: f32, y: f32| Mouse { at: Some(Pos2::new(x, y)), moved: true, ..Mouse::default() };
        let y = |row| area(&m, Tab::Screen, row)[1];
        // hovering a row moves the box, not onto the dimmed Reset
        step(&mut page, now, &m, none, none, at(300.0, y(Row::FrameRate) + 10.0));
        assert_eq!(page.at.row, Some(Row::FrameRate));
        step(&mut page, now, &m, none, none, at(300.0, RESET_Y + 10.0));
        assert_eq!(page.at.row, Some(Row::FrameRate));
        // a click on the left half of RESOLUTION's field
        let [fx, fy, _, _] = field(area(&m, Tab::Screen, Row::Resolution));
        let click = Mouse { click: true, moved: false, ..at(fx + 300.0, fy + 40.0) };
        let three = m.with(&[Change::Resolution(3)]);
        let out = step(&mut page, now, &three, none, none, click);
        assert_eq!(out.changes, vec![Change::Resolution(2)]);
        assert_eq!(page.at.row, Some(Row::Resolution));
        // the bar: a press on the 10th segment, dragged to the 4th
        let f = field(area(&m, Tab::Screen, Row::Volume));
        let (x0, top) = segments_at(f);
        let down = Mouse { pressed: true, down: true, ..at(x0 + 9.0 * SEG_PITCH + 5.0, top + 10.0) };
        assert_eq!(step(&mut page, now, &m, none, none, down).changes, vec![Change::Volume(0.5)]);
        let m = m.with(&[Change::Volume(0.5)]);
        let drag = Mouse { down: true, ..at(x0 + 3.0 * SEG_PITCH + 5.0, top + 300.0) };
        assert_eq!(step(&mut page, now, &m, none, none, drag).changes, vec![Change::Volume(0.2)]);
        assert_eq!(page.at.drag, Some((Row::Volume, 4)));
        let release = Mouse { released: true, ..at(x0 + 3.0 * SEG_PITCH + 5.0, top + 300.0) };
        step(&mut page, now, &m.with(&[Change::Volume(0.2)]), none, none, release);
        assert_eq!(page.at.drag, None);
        // a click on the lit Reset resets, one on a tab opens it
        let lit = model().with(&[Change::Volume(0.2)]);
        let out = step(&mut page, now, &lit, none, none, Mouse { click: true, ..at(960.0, RESET_Y + 40.0) });
        assert_eq!(out.changes, vec![Change::Volume(1.0)]);
        let [x, y, _, _] = tab_areas()[4].1;
        step(&mut page, now, &lit, none, none, Mouse { click: true, ..at(x + 5.0, y + 5.0) });
        assert_eq!(page.at.tab, Tab::Keys);
    }

    #[test]
    fn bars() {
        let labels = |at: &At, scheme| actions(at, scheme).into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        let (pad, keys) = (Scheme::Controller, Scheme::Keyboard);
        assert_eq!(labels(&on(Tab::Screen, Row::Window), pad), ["Change", "Page", "Back"]);
        assert_eq!(labels(&on(Tab::Screen, Row::Volume), pad), ["Adjust", "Page", "Back"]);
        assert_eq!(labels(&on(Tab::Screen, Row::Reset), pad), ["Move", "Select", "Page", "Back"]);
        assert_eq!(labels(&on(Tab::Screen, Row::Window), keys), ["Move/Change", "Change", "Page", "Back"]);
        assert_eq!(labels(&on(Tab::Screen, Row::Volume), keys), ["Move/Adjust", "Adjust", "Page", "Back"]);
        assert_eq!(labels(&on(Tab::Keys, Row::Control(Slot::Key("A"))), keys), ["Move", "Change", "Page", "Back"]);
        let (page, _) = waiting(Tab::Keys, Slot::Key("A"), &model());
        assert_eq!(labels(&page.at, keys), ["Cancel"]);
    }
}
