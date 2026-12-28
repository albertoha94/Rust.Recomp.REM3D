//! Our OPTIONS (approved mock screenshots/mock/m7/2_options.html, o1-o12): full screen over the
//! title, the game's wireframe backdrop and header, its rows and values, the DEFAULT dialog and
//! the Details panel. The game's uOptionSubMerce still runs them (overrides/menus.c): it hands
//! us its page, cursors and values, and the mouse's requests go back as the game's own presses,
//! so the game moves, changes, sounds and saves as it would w/ the buttons.
//!
//! The mouse: hovering a row moves the cursor there (when the mouse moved); on the list a click
//! chooses, on a page a click on a value's arrows steps it, on AUDIO a press on the bar drags the
//! value (set on release; a click jumps there) and the wheel over the row steps it; the Details
//! button under CONTROL TYPES opens Details; In the dialog hovering
//! moves the focus, a click chooses.

use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, CornerRadius, Pos2, Shape, Stroke, TextureHandle};
use zakuro::{Bind, Scheme};

use super::recomp::{self, RecompPage};
use super::screens::Fade;
use super::{rgba, Align, Canvas, FontTex, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, BLACK, FACE, INK, PT, WHITE};
use crate::assets::{self, Image};
use crate::controls::{self, Act, Far, On, Own, Slot};
use crate::labels;

// what overrides/menus.c hands over (option_drawn), by zakuro slot
const SLOT_SHOWN: usize = 12;
const SLOT_STATE: usize = 13;
const SLOT_CURSOR: usize = 14;
const SLOT_VALUES: usize = 15;
const SLOT_VALUES2: usize = 16;
// and what we ask (option_mouse): page << 16 | row + 1; page << 16 | press << 8 | row + 1;
// 1 << 16 | row << 8 | volume
const SLOT_ROW: usize = 17;
const SLOT_PRESS: usize = 18;
const SLOT_VOLUME: usize = 19;
// RECOMP SETTINGS (overrides/menus.c, option_recomp): the box on our row | the game's asks for the
// page << 8; and ours: the page is open
const SLOT_RECOMP: usize = 81;
const SLOT_RECOMP_OPEN: usize = 82;
/// what goes to the game, void once a save state is loaded
pub(super) const ASKS: [usize; 4] = [SLOT_ROW, SLOT_PRESS, SLOT_VOLUME, SLOT_RECOMP_OPEN];
/// the list's rows: the game's four and RECOMP SETTINGS
const LIST_ROWS: usize = 5;

/// the game's pages (option_page in menus.c)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    List = 1,
    Control = 2,
    Game = 3,
    Audio = 4,
    Dialog = 5,
}

impl Page {
    fn from(value: u32) -> Option<Page> {
        Some(match value {
            1 => Page::List,
            2 => Page::Control,
            3 => Page::Game,
            4 => Page::Audio,
            5 => Page::Dialog,
            _ => return None,
        })
    }
}

/// a press asked of the game (OPT_* in menus.c)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    A = 1,
    X = 3,
    Left = 4,
    Right = 5,
}

/// what the game shows, read from the slots
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct View {
    /// the game's state byte (+0x2B5)
    state: u8,
    page: Page,
    /// it takes input (not between pages)
    idle: bool,
    details: bool,
    list_cursor: u32,
    /// the page's row, the dialog's focus (0 Yes, 1 No)
    cursor: u32,
    /// aiming type (1 FPS), aiming controls, aiming speed, control type
    control: [u8; 4],
    /// auto save (1 ON), colour, BGM, SFX
    game: [u8; 4],
    /// the list's box is on RECOMP SETTINGS (overrides/menus.c has it); the game's asks for its
    /// page, counted
    recomp_row: bool,
    recomp_asks: u32,
    /// RECOMP SETTINGS is open (ours)
    recomp_page: bool,
}

impl View {
    /// the page (w/ Details) and its cursor, to tell when they change
    pub(super) fn key(&self) -> (u32, u32) {
        if self.recomp_page {
            return (RECOMP_PAGE, 0);
        }
        let cursor = if matches!(self.page, Page::List) { self.list_cursor() } else { self.cursor };
        (self.page as u32 | (self.details as u32) << 8, cursor)
    }

    /// the list's row the box is on, RECOMP SETTINGS (4) too
    fn list_cursor(&self) -> u32 {
        if self.recomp_row {
            4
        } else {
            self.list_cursor.min(3)
        }
    }

    /// the game is leaving its page (3, 6, 9, C) or the options (0x10): what shows fades out
    fn leaving(&self) -> bool {
        matches!(self.state, 3 | 6 | 9 | 0xC | 0x10)
    }

    fn read() -> Option<View> {
        let state = zakuro::frontend_value(SLOT_STATE);
        let page = Page::from(state >> 16)?;
        let cursor = zakuro::frontend_value(SLOT_CURSOR);
        let recomp = zakuro::frontend_value(SLOT_RECOMP);
        Some(View {
            state: (state & 0xFF) as u8,
            page,
            idle: state & 0x100 != 0,
            details: state & 0x200 != 0,
            list_cursor: cursor & 0xFF,
            cursor: cursor >> 8 & 0xFF,
            control: zakuro::frontend_value(SLOT_VALUES).to_le_bytes(),
            game: zakuro::frontend_value(SLOT_VALUES2).to_le_bytes(),
            recomp_row: recomp & 1 != 0,
            recomp_asks: recomp >> 8,
            recomp_page: false,
        })
    }
}

/// RECOMP SETTINGS' key among the pages (Page's are 1-5)
const RECOMP_PAGE: u32 = 6;

/// how long the options stay drawn after the game last showed them
const STALE: Duration = Duration::from_millis(500);
/// a gap in drawing this long is the options opened again
const OPENED_AGAIN: Duration = Duration::from_millis(100);

// layout, 1080p units (mock 2_options: R, optionsList, segments, detailsPanel, o3, o8, o11)
const LIST_Y0: f32 = 260.0;
const LIST_STEP: f32 = 132.0;
const LIST_H: f32 = 88.0;
const LIST_W: f32 = 1180.0;
const ROW_X: f32 = 150.0;
const ROW_W: f32 = 1620.0;
const ROW_H: f32 = 110.0;
const ROW_Y0: f32 = 190.0;
const ROW_STEP: f32 = 170.0;
/// where a row's value field starts, from the row's left
const FIELD_AT: f32 = 820.0;
const SEGMENTS: u32 = 20;
const SEG_PITCH: f32 = 29.0;
const SEG_W: f32 = 17.0;
const SEG_H: f32 = 50.0;
const DIALOG: [f32; 4] = [360.0, 300.0, 1200.0, 430.0];
const DIALOG_BUTTON: [f32; 2] = [400.0, 92.0];
const DETAILS_BUTTON: [f32; 2] = [330.0, 50.0];
/// the help line's strip
const HELP_Y: f32 = 920.0;
const HELP_H: f32 = 76.0;
// sprites in 50_option's tex_001: the value field's arrow (pointing left)
pub(super) const ARROW: [f32; 4] = [5.0, 35.0, 10.0, 12.0];
/// Details glyphs are this tall
const G: f32 = 60.0;

/// the game's texts the options use, by MER_MSG_eng.gmd label
pub struct OptionAssets {
    backdrop: Image,
    colours: [Image; 4],
    texts: std::collections::HashMap<String, String>,
}

pub fn load(romfs: &std::path::Path, messages: &std::collections::HashMap<String, String>) -> Result<OptionAssets, String> {
    let colour = |name: &str| assets::texture(&romfs.join(format!("id_merce/50_option/tex/color_{name}_ID_HQ.tex")));
    let mut texts = std::collections::HashMap::new();
    for label in LABELS {
        let text = messages.get(*label).ok_or_else(|| format!("MER_MSG_eng.gmd has no {label}"))?;
        // the game's icon tags (<ICON PAD_X>) are drawn as prompts here
        let text = match text.rfind('>') {
            Some(end) if text.starts_with("<ICON") => &text[end + 1..],
            _ => text.as_str(),
        };
        texts.insert(label.to_string(), text.trim().to_owned());
    }
    Ok(OptionAssets {
        backdrop: assets::texture(&romfs.join("id_merce/30_menu/tex/tex_bg_ID_HQ.tex"))?,
        colours: [colour("a")?, colour("b")?, colour("c")?, colour("d")?],
        texts,
    })
}

const LABELS: &[&str] = &[
    "options_top", "contoroller_settings", "game_setting", "audio_setting", "default",
    "contoroller_settings_txt_01", "game_setting_txt_01", "audio_setting_txt_01", "default_txt_01",
    "contoroller_settings_menu_01", "contoroller_settings_menu_02", "contoroller_settings_menu_03", "contoroller_settings_menu_04",
    "contoroller_settings_menu_01_01", "contoroller_settings_menu_01_02",
    "contoroller_settings_menu_02_01", "contoroller_settings_menu_02_02", "contoroller_settings_menu_02_03", "contoroller_settings_menu_02_04",
    "contoroller_settings_menu_03_01", "contoroller_settings_menu_03_02", "contoroller_settings_menu_03_03", "contoroller_settings_menu_03_04", "contoroller_settings_menu_03_05",
    "contoroller_settings_menu_04_01", "contoroller_settings_menu_04_02", "contoroller_settings_menu_04_03", "contoroller_settings_menu_04_14",
    "contoroller_settings_menu_01_txt_01", "contoroller_settings_menu_02_txt_01", "contoroller_settings_menu_03_txt_01", "contoroller_settings_menu_04_txt_01",
    "contoroller_settings_menu_04_type_a", "contoroller_settings_menu_04_type_b", "contoroller_settings_menu_04_type_c", "contoroller_settings_menu_04_type_d",
    "contoroller_settings_menu_04_04", "contoroller_settings_menu_04_05", "contoroller_settings_menu_04_06", "contoroller_settings_menu_04_07",
    "contoroller_settings_menu_04_08", "contoroller_settings_menu_04_09", "contoroller_settings_menu_04_11", "contoroller_settings_menu_04_12",
    "contoroller_settings_menu_04_13",
    "game_setting_menu_01", "game_setting_menu_01_01", "game_setting_menu_01_02", "game_setting_menu_01_txt_01",
    "game_setting_menu_02", "game_setting_menu_02_01", "game_setting_menu_02_02", "game_setting_menu_02_03", "game_setting_menu_02_04", "game_setting_menu_02_txt_01",
    "audio_setting_menu_01", "audio_setting_menu_02", "audio_setting_menu_01_txt_01", "audio_setting_menu_02_txt_01",
    "default_menu_01", "yes", "no",
];

/// the textures the options add
/// the help line
#[derive(Clone)]
enum Help {
    /// a text of the game's (its label) or ours
    Label(&'static str),
    Line(recomp::Line),
}

struct OptionTextures {
    backdrop: TextureHandle,
    colours: [TextureHandle; 4],
}

/// a glyph in a Details row: the console's controls, drawn as the PC's bindings
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Glyph {
    /// the circle pad, w/ the directions the game's glyph marks ("" all, "lr", "u")
    Circle(&'static str),
    /// a console button by its settings name ("A", "R", "D-pad left")
    Button(&'static str),
    Plus,
    /// the port's "Aim": moving the mouse
    MouseMove,
    /// either of two
    Slash,
    /// a fixed key or controller button, not one of the console's ("F1", "View")
    Key(&'static str),
    /// the D-pad, any way
    DPad,
    /// the mouse's wheel, both ways
    Wheel,
    /// the controller's right stick, moved (TYPE A's aim, pad.rs)
    RightStick,
    /// one of the controls the port has of its own, wherever the player has it (controls.rs)
    On(Slot),
}

/// TYPE C's controls of the port's own (controls.rs)
fn type_c_rows(keyboard: bool) -> [(&'static str, Vec<Glyph>); 2] {
    use Glyph::*;
    let pad = |far| On(Slot::Far(far));
    let (weapon, herb) = if keyboard { (vec![Wheel], On(Slot::Own(Own::Herb))) } else { (vec![pad(Far::Previous), Slash, pad(Far::Next)], pad(Far::Herb)) };
    [("Change Weapon", weapon), ("Use Herb", vec![herb])]
}

/// the game's Details rows for a control type (its glyphs, contoroller_settings_menu_04_04..12),
/// for the keyboard and mouse w/ the port's Aim row (mock o5, o9, o10): the right button is
/// already held while aiming, so TYPE B's R + L + circle pad shows as L + circle pad. TYPE C has the
/// port's own weapon and herb controls too
/// TYPE A on the controller w/ the port's own layout (pad.rs; mock 16): the player kept its buttons
pub(super) fn type_a_pad(control_type: u8, keyboard: bool) -> bool {
    control_type == 0 && !keyboard && crate::pad::bindings_ours()
}

pub(super) fn details_rows(control_type: u8, keyboard: bool) -> Vec<(&'static str, Vec<Glyph>)> {
    use Glyph::*;
    const WALK: &str = "contoroller_settings_menu_04_04";
    const RUN: &str = "contoroller_settings_menu_04_05";
    const STRAFE: &str = "contoroller_settings_menu_04_06";
    const MOVE_AIMING: &str = "contoroller_settings_menu_04_07";
    const SHOOT: &str = "contoroller_settings_menu_04_08";
    const RELOAD: &str = "contoroller_settings_menu_04_09";
    const ROTATE: &str = "contoroller_settings_menu_04_11";
    const DIRECTION: &str = "contoroller_settings_menu_04_12";
    let a = |act| On(Slot::A(act));
    if type_a_pad(control_type, keyboard) {
        // mock 16 4b: LT aims, RT shoots, X reloads aiming or not; the right stick aims, last as on
        // the keyboard's page
        return vec![
            (WALK, vec![Circle("")]),
            (ROTATE, vec![Circle("lr")]),
            (RUN, vec![Circle("u")]),
            (SHOOT, vec![a(Act::Aim), Plus, a(Act::Shoot)]),
            (RELOAD, vec![a(Act::Reload)]),
            (STRAFE, vec![a(Act::Strafe), Plus, Circle("")]),
            ("Aim", vec![a(Act::Aim), Plus, RightStick]),
        ];
    }
    let mut rows = match control_type {
        1 => vec![
            (WALK, vec![Circle("")]),
            (ROTATE, vec![Button("B"), Plus, Circle("")]),
            (RUN, vec![Circle("u")]),
            (SHOOT, vec![Button("R"), Plus, Button("Y")]),
            (RELOAD, vec![Button("R"), Plus, Button("B")]),
            (MOVE_AIMING, if keyboard { vec![Button("L"), Plus, Circle("")] } else { vec![Button("R"), Plus, Button("L"), Plus, Circle("")] }),
        ],
        2 => vec![
            (WALK, vec![Circle("")]),
            (DIRECTION, vec![Button("A"), Button("B"), Button("X"), Button("Y")]),
            (RUN, vec![Circle("u")]),
            (SHOOT, vec![Button("L"), Plus, Button("R")]),
            // the game's glyph is the D-pad; mock o5 puts it on D-pad left
            (RELOAD, vec![Button("D-pad left")]),
            (MOVE_AIMING, vec![Button("L"), Plus, Circle("")]),
        ],
        3 => vec![
            (WALK, vec![Circle("")]),
            (ROTATE, vec![Circle("lr")]),
            (RUN, vec![Circle("u"), Plus, Button("B")]),
            (SHOOT, vec![Button("R"), Plus, Button("Y")]),
            (RELOAD, vec![Button("R"), Plus, Button("B")]),
            (STRAFE, vec![Button("L"), Plus, Circle("")]),
        ],
        _ => vec![
            (WALK, vec![Circle("")]),
            (ROTATE, vec![Circle("lr")]),
            (RUN, vec![Circle("u")]),
            (SHOOT, vec![Button("R"), Plus, Button("Y")]),
            // on the keyboard B alone reloads too, aiming or not (overrides/keyboard.c)
            (RELOAD, if keyboard { vec![Button("B")] } else { vec![Button("R"), Plus, Button("B")] }),
            (STRAFE, vec![Button("L"), Plus, Circle("")]),
        ]
        .into_iter()
        // on the keyboard the keys walk while the right button aims, the mouse aiming (overrides/keyboard.c)
        .chain(keyboard.then(|| (MOVE_AIMING, vec![Button("R"), Plus, Circle("")])))
        .collect(),
    };
    if control_type == 2 {
        rows.extend(type_c_rows(keyboard));
    }
    if keyboard {
        // the move keys run, and walk under the walk key (mock 30); TYPE D's run only under B
        if control_type != 3 {
            rows[0].1 = vec![On(Slot::Own(Own::Walk)), Plus, Circle("")];
        }
        rows.push(("Aim", vec![MouseMove]));
    }
    rows
}

/// a page's rows, x y w h
pub(super) fn page_rows(page: Page) -> Vec<[f32; 4]> {
    let count = match page {
        Page::List | Page::Dialog => {
            return (0..LIST_ROWS).map(|i| [960.0 - LIST_W / 2.0, LIST_Y0 + i as f32 * LIST_STEP, LIST_W, LIST_H]).collect();
        }
        Page::Control => 4,
        Page::Game | Page::Audio => 2,
    };
    (0..count).map(|i| [ROW_X, ROW_Y0 + i as f32 * ROW_STEP, ROW_W, ROW_H]).collect()
}

/// a row's value field, x y w h
fn field([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x + FIELD_AT, y, w - FIELD_AT, h]
}

/// a field's arrows' hit areas (generous: the whole height, a bit wider than drawn)
fn arrow_areas(field: [f32; 4]) -> [[f32; 4]; 2] {
    let [fx, y, fw, h] = field;
    [[fx, y, 110.0, h], [fx + fw - 110.0, y, 110.0, h]]
}

/// the volume bar in a field: its first segment's left and its top
fn segments_at([fx, y, fw, h]: [f32; 4]) -> (f32, f32) {
    let width = SEGMENTS as f32 * SEG_PITCH - (SEG_PITCH - SEG_W);
    (fx + fw / 2.0 - width / 2.0, y + (h - SEG_H) / 2.0)
}

/// the volume a point on a bar means: the segment under it and all before it, 0 left of them,
/// full right of them; segments' gaps go to the one before
pub(super) fn volume_at(field: [f32; 4], x: f32) -> u32 {
    let (x0, _) = segments_at(field);
    if x < x0 {
        return 0;
    }
    (((x - x0) / SEG_PITCH).floor() as u32 + 1).min(SEGMENTS)
}

/// the press-and-drag on a volume bar's row: it covers the whole value field
fn bar_area(field: [f32; 4]) -> [f32; 4] {
    let [_, y, _, h] = field;
    let (x0, _) = segments_at(field);
    let width = SEGMENTS as f32 * SEG_PITCH - (SEG_PITCH - SEG_W);
    // between the arrows: from a little left of the first segment to a little past the last
    [x0 - 30.0, y, width + 60.0, h]
}

fn inside([x, y, w, h]: [f32; 4], at: Pos2) -> bool {
    at.x >= x && at.x < x + w && at.y >= y && at.y < y + h
}

/// the Details button under CONTROL TYPES (mock o11)
fn details_button() -> [f32; 4] {
    let [bw, bh] = DETAILS_BUTTON;
    [ROW_X + ROW_W - bw, ROW_Y0 + ROW_H + 6.0, bw, bh]
}

/// the DEFAULT dialog's buttons, Yes then No
fn dialog_buttons() -> [[f32; 4]; 2] {
    let [_, dy, _, _] = DIALOG;
    let [bw, bh] = DIALOG_BUTTON;
    [[960.0 - 60.0 - bw, dy + 270.0, bw, bh], [960.0 + 60.0, dy + 270.0, bw, bh]]
}

/// a volume being dragged: its row, the value under the mouse and the last one asked of the game
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Drag {
    row: u32,
    value: u32,
    sent: u32,
}

/// what the mouse asks of the game this frame
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Asks {
    /// a row to move to
    pub row: Option<u32>,
    /// a press, w/ the row it's for
    pub press: Option<(Press, Option<u32>)>,
    /// a volume to set: row, value
    pub volume: Option<(u32, u32)>,
}

/// what the mouse does on the options this frame; drag is the volume being dragged, kept between
/// frames
pub(super) fn mouse_asks(view: &View, mouse: Mouse, drag: &mut Option<Drag>) -> Asks {
    let mut asks = Asks::default();
    let Some(at) = mouse.at else {
        *drag = None;
        return asks;
    };
    let rows = page_rows(view.page);
    let row_at = rows.iter().position(|&row| inside(row, at)).map(|row| row as u32);
    match view.page {
        Page::List => {
            if let Some(row) = row_at {
                if mouse.moved && row != view.list_cursor() {
                    asks.row = Some(row);
                }
                if mouse.click {
                    asks.press = Some((Press::A, Some(row)));
                }
            }
        }
        Page::Dialog => {
            let over = dialog_buttons().iter().position(|&button| inside(button, at)).map(|b| b as u32);
            if let Some(button) = over {
                if mouse.moved && button != view.cursor {
                    asks.row = Some(button);
                }
                if mouse.click {
                    asks.press = Some((Press::A, Some(button)));
                }
            }
        }
        Page::Control | Page::Game | Page::Audio => {
            // the volume dragged: it follows the mouse and the game is asked for each new value, so
            // it steps and plays its step sound once a change (not on every move)
            if let Some(dragging) = drag.as_mut() {
                let row = rows[dragging.row as usize];
                dragging.value = volume_at(field(row), at.x);
                if dragging.value != dragging.sent {
                    asks.volume = Some((dragging.row, dragging.value));
                    dragging.sent = dragging.value;
                }
                if !mouse.down || mouse.released {
                    *drag = None;
                }
                return asks;
            }
            if view.details {
                // only the type's arrows; the rest is under the panel
                if mouse.click {
                    asks.press = arrow_press(field(rows[0]), at).map(|press| (press, Some(0)));
                }
                return asks;
            }
            if view.page == Page::Control && view.cursor == 0 && mouse.click && inside(details_button(), at) {
                asks.press = Some((Press::X, Some(0)));
                return asks;
            }
            let Some(row) = row_at else { return asks };
            if mouse.moved && row != view.cursor {
                asks.row = Some(row);
            }
            let field = field(rows[row as usize]);
            if view.page == Page::Audio {
                if mouse.pressed && inside(bar_area(field), at) {
                    // the press jumps there at once (w/ the game's sound), the drag goes on from it
                    let value = volume_at(field, at.x);
                    asks.volume = Some((row, value));
                    *drag = (!mouse.released).then_some(Drag { row, value, sent: value });
                    return asks;
                }
                if mouse.wheel != 0 {
                    let press = if mouse.wheel > 0 { Press::Right } else { Press::Left };
                    asks.press = Some((press, Some(row)));
                    return asks;
                }
            }
            if mouse.click {
                if let Some(press) = arrow_press(field, at) {
                    asks.press = Some((press, Some(row)));
                }
            }
        }
    }
    asks
}

fn arrow_press(field: [f32; 4], at: Pos2) -> Option<Press> {
    let [left, right] = arrow_areas(field);
    if inside(left, at) {
        Some(Press::Left)
    } else if inside(right, at) {
        Some(Press::Right)
    } else {
        None
    }
}

/// hands the mouse's asks to overrides/menus.c
fn send(page: Page, asks: Asks) {
    let page = (page as u32) << 16;
    if let Some(row) = asks.row {
        zakuro::set_frontend_value(SLOT_ROW, page | (row + 1));
    }
    if let Some((press, row)) = asks.press {
        zakuro::set_frontend_value(SLOT_PRESS, page | (press as u32) << 8 | row.map_or(0, |row| row + 1));
    }
    if let Some((row, value)) = asks.volume {
        zakuro::set_frontend_value(SLOT_VOLUME, 1 << 16 | row << 8 | value);
    }
}

/// the options, drawn while the game shows them
pub struct OptionsMenu {
    assets: OptionAssets,
    textures: Option<OptionTextures>,
    shown_mark: u32,
    shown_at: Option<Instant>,
    drag: Option<Drag>,
    dialog: Fade,
    /// the dialog's focus as it closed, to fade it out as it was
    dialog_focus: u32,
    details: Fade,
    /// the control type Details last showed, to fade it out as it was
    details_type: u8,
    last: Option<View>,
    /// the pages, fading in and out
    screens: super::Screens<(View, Option<recomp::At>)>,
    /// the help line's text, by its label, or RECOMP SETTINGS' own
    help: super::Screens<Help>,
    /// all of it (the backdrop, the header, the help strip): in as the options open, out as
    /// the game leaves them (0x10), not between pages
    whole: Fade,
    /// when it last drew, to tell a new opening
    painted: Option<Instant>,
    /// RESET's question of RECOMP SETTINGS, and the page and the box it showed last
    question: Fade,
    question_was: (recomp::Tab, bool),
    /// RECOMP SETTINGS while it's open, the game's asks for it last seen, and what it showed last
    recomp: Option<RecompPage>,
    recomp_asks: Option<u32>,
    recomp_model: Option<recomp::Model>,
}

impl OptionsMenu {
    pub fn new(assets: OptionAssets) -> OptionsMenu {
        OptionsMenu {
            assets,
            textures: None,
            shown_mark: 0,
            shown_at: None,
            drag: None,
            dialog: Fade::default(),
            dialog_focus: 1,
            details: Fade::default(),
            details_type: 0,
            last: None,
            screens: super::Screens::default(),
            help: super::Screens::default(),
            whole: Fade::default(),
            painted: None,
            question: Fade::default(),
            question_was: (recomp::Tab::Pad, false),
            recomp: None,
            recomp_asks: None,
            recomp_model: None,
        }
    }

    /// a save state was loaded: all of it but the pictures as at the start
    pub(super) fn start_over(&mut self) {
        self.shown_mark = zakuro::frontend_value(SLOT_SHOWN);
        (self.shown_at, self.painted, self.last, self.drag) = (None, None, None, None);
        (self.dialog, self.details, self.whole, self.question) = Default::default();
        self.screens = super::Screens::default();
        self.help = super::Screens::default();
        (self.recomp, self.recomp_model) = (None, None);
        self.recomp_asks = Some(zakuro::frontend_value(SLOT_RECOMP) >> 8);
    }

    /// one of the game's texts the options use, by its label; another text as it is
    pub(super) fn text(&self, label: &'static str) -> String {
        tr(&self.assets.texts, label).to_owned()
    }

    /// whether the game shows its options now
    pub(super) fn showing(&mut self, now: Instant) -> bool {
        let mark = zakuro::frontend_value(SLOT_SHOWN);
        if mark != self.shown_mark {
            self.shown_mark = mark;
            self.shown_at = Some(now);
        }
        mark != 0 && self.shown_at.is_some_and(|at| now - at < STALE) && View::read().is_some()
    }

    /// takes the mouse and draws; the view, for the caller's pointer and scheme bookkeeping
    pub(super) fn paint(&mut self, ctx: &egui::Context, canvas: &Canvas, textures: &Textures, now: Instant, mouse: Mouse, scheme: Scheme) -> Option<View> {
        let mut view = View::read()?;
        if self.painted.is_none_or(|at| now - at > OPENED_AGAIN) {
            // opened again: in from nothing
            self.whole = Fade::default();
            self.screens = super::Screens::default();
            self.help = super::Screens::default();
            // (RECOMP SETTINGS stays through a hitch: the game says when it's gone)
        }
        self.painted = Some(now);
        self.recomp_update(ctx, &view, now, mouse);
        let at = self.recomp.as_ref().map(|page| page.at().clone());
        view.recomp_page = at.is_some();
        self.whole.set(now, view.state != 0x10);
        // the page on screen (the list stays under the dialog), faded in and out w/ the game's
        // leaving states (screens.rs); leaving the options fades all of it out
        let page = if view.page == Page::Dialog { Page::List } else { view.page };
        let key = |other: u32| at.as_ref().map_or(other, |at| RECOMP_PAGE | at.key() << 8);
        self.screens.show(now, key(page as u32), (view, at.clone()), view.leaving());
        let model = self.recomp_model.get_or_insert_with(|| recomp::Model::read(view.control[3]));
        let help = match &at {
            Some(at) => Help::Line(recomp::help(model, at, scheme)),
            None => Help::Label(help_label(&view)),
        };
        self.help.show(now, key(help_key(&view)), help, view.leaving());
        if view.idle && self.screens.active().is_some() && self.recomp.is_none() {
            let asks = mouse_asks(&view, mouse, &mut self.drag);
            send(view.page, asks);
        } else {
            self.drag = None;
        }
        self.dialog.set(now, view.page == Page::Dialog);
        if view.page == Page::Dialog {
            self.dialog_focus = view.cursor;
        }
        self.details.set(now, view.page == Page::Control && view.details);
        if view.details {
            self.details_type = view.control[3];
        }
        let assets = &self.assets;
        let own = self.textures.get_or_insert_with(|| OptionTextures {
            backdrop: super::upload(ctx, "rem3d options backdrop", &assets.backdrop, egui::TextureOptions::LINEAR),
            colours: [0, 1, 2, 3].map(|i| super::upload(ctx, &format!("rem3d colour {i}"), &assets.colours[i], egui::TextureOptions::LINEAR)),
        });
        let texts = &assets.texts;
        let layers = self.screens.layers(now);
        let total = self.whole.opacity(now);
        let under = canvas.faded(total);

        // the backdrop: the title dimmed, the game's wireframe over it, its header and help strip
        under.fill(0.0, 0.0, 1920.0, 1080.0, rgba(BLACK, 0.72));
        let [bw, bh] = super::size(&own.backdrop).map(|v| v as f32);
        under.part(&own.backdrop, [0.0, 0.0, bw, bh], 0.0, 0.0, 1920.0, 1080.0, Color32::WHITE);
        under.part3(&textures.option, super::GREY_BUTTON, 8.0, -6.0, -8.0, 1932.0, 128.0);
        under.fill(0.0, 118.0, 1920.0, PT, rgba(ACCENT, 0.55));
        under.fill(0.0, HELP_Y, 1920.0, HELP_H, rgba(BLACK, 0.82));
        // the pages, the one going under the one coming
        let model = self.recomp_model.clone().unwrap_or_else(|| recomp::Model::read(view.control[3]));
        for ((shown, at), opacity) in &layers {
            let faded = canvas.faded(opacity * total);
            if let Some(at) = at {
                recomp::draw(&faded, textures, &model, at);
                continue;
            }
            let drag = if *shown == view { self.drag } else { None };
            draw_page(&faded, textures, own, texts, shown, drag, mouse, scheme);
        }
        // the help line, crossfading w/ its page and w/ Details
        for (help, opacity) in self.help.layers(now) {
            let faded = canvas.faded(opacity * total);
            match help {
                Help::Label(label) => drop(faded.text(&textures.eng, tr(texts, label), 960.0, HELP_Y + (HELP_H - 48.0) / 2.0 + 2.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false)),
                Help::Line(line) => recomp::draw_line(&faded, textures, &line),
            }
        }
        // Details, fading in and out over the rows
        let details = self.details.opacity(now) * total;
        if details > 0.0 {
            let control_type = if view.details { view.control[3] } else { self.details_type };
            draw_details(&canvas.faded(details), textures, &details_rows(control_type, scheme == Scheme::Keyboard), texts, scheme);
        }
        // the DEFAULT dialog over the dimmed list, fading
        let dialog = self.dialog.opacity(now) * total;
        if dialog > 0.0 {
            let faded = canvas.faded(dialog);
            faded.fill(0.0, 0.0, 1920.0, 1080.0, rgba(BLACK, 0.62));
            let focus = if view.page == Page::Dialog { view.cursor } else { self.dialog_focus };
            let text = |label: &'static str| tr(texts, label);
            draw_dialog(&faded, textures, [text("default"), text("default_menu_01"), text("yes"), text("no")], focus);
        }
        // the question of the controls' RESET, fading
        let asked = at.as_ref().and_then(|at| at.question.map(|yes| (at.tab, yes)));
        self.question.set(now, asked.is_some());
        self.question_was = asked.unwrap_or(self.question_was);
        let question = self.question.opacity(now) * total;
        if question > 0.0 {
            recomp::draw_question(&canvas.faded(question), textures, self.question_was.0, self.question_was.1);
        }
        // the actions bar, over the dialog's dim
        for (shown, opacity) in &layers {
            let bar = match shown {
                (_, Some(at)) => recomp::actions(at, scheme),
                (view, None) => actions(view, scheme),
            };
            canvas.faded(opacity * total).actions(textures, &bar);
        }
        self.last = Some(view);
        Some(view)
    }

    /// RECOMP SETTINGS: opened by the game's ask (A on its row, a click), run while open, closed
    /// by Back, or by the options moving on (never w/o the box on its row)
    fn recomp_update(&mut self, ctx: &egui::Context, view: &View, now: Instant, mouse: Mouse) {
        let asked = self.recomp_asks.is_some_and(|seen| seen != view.recomp_asks);
        self.recomp_asks = Some(view.recomp_asks);
        let list = view.page == Page::List && view.recomp_row && !view.leaving();
        if !list {
            self.recomp = None;
        } else if asked && self.recomp.is_none() {
            // the press that opened it isn't for the page
            zakuro::take_menu_presses();
            self.recomp = Some(RecompPage::new());
        }
        let mut model = recomp::Model::read(view.control[3]);
        if let Some(page) = self.recomp.as_mut().filter(|_| view.idle) {
            let input = recomp::Input { presses: zakuro::take_menu_presses(), held: zakuro::menu_held(), mouse, captured: zakuro::take_captured() };
            let out = page.step(now, &model, input);
            match out.capture {
                Some(Some(device)) => zakuro::start_capture(device),
                Some(None) => zakuro::stop_capture(),
                None => {}
            }
            if out.report {
                zakuro::ask_report();
            }
            if let Some((text, saved)) = zakuro::take_report() {
                // a hidden test run leaves the clipboard alone
                if std::env::var_os("REM3D_BACKGROUND").is_none_or(|value| value == "0") {
                    ctx.copy_text(text);
                }
                page.reported(saved);
            }
            for change in &out.changes {
                zakuro::change_setting(change.clone());
            }
            super::play(out.sounds);
            // drawn as it will be, zakuro makes the changes at the next frame
            model = model.with(&out.changes);
            if out.close {
                self.recomp = None;
            }
        }
        self.recomp_model = Some(model);
        zakuro::set_frontend_value(SLOT_RECOMP_OPEN, self.recomp.is_some() as u32);
    }
}

/// a page: its title, its rows (w/ the colour preview and the Details button) and its help
#[allow(clippy::too_many_arguments)]
fn draw_page(canvas: &Canvas, textures: &Textures, own: &OptionTextures, texts: &std::collections::HashMap<String, String>, view: &View, drag: Option<Drag>, mouse: Mouse, scheme: Scheme) {
    let text = |label: &'static str| tr(texts, label);
    let page = if view.page == Page::Dialog { Page::List } else { view.page };
    let title = match page {
        Page::Control => "contoroller_settings",
        Page::Game => "game_setting",
        Page::Audio => "audio_setting",
        _ => "options_top",
    };
    canvas.text(&textures.opt, text(title), 960.0, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    let rows = page_rows(page);
    match page {
        Page::List => {
            // the dialog is over DEFAULT
            let cursor = if view.page == Page::List { view.list_cursor() as usize } else { (view.list_cursor as usize).min(3) };
            let [x, y, w, h] = rows[cursor];
            canvas.hilite(&textures.atlas, x, y, w, h);
            for (label, &[_, y, _, h]) in ["contoroller_settings", "game_setting", "audio_setting", "default", recomp::TITLE].iter().zip(&rows) {
                canvas.entry(&textures.opt, text(label), y, h);
            }
            if view.page == Page::List {
                canvas.selbox(x, y, w, h);
            }
        }
        Page::Control | Page::Game | Page::Audio => {
            let cursor = (view.cursor as usize).min(rows.len() - 1);
            for (i, &row) in rows.iter().enumerate() {
                let (label, value) = row_text(view, page, i, texts);
                let volume = (page == Page::Audio).then(|| {
                    let value = view.game[2 + i] as u32;
                    drag.filter(|drag| drag.row == i as u32).map_or(value, |drag| drag.value)
                });
                draw_row(canvas, textures, row, text(label), value.as_deref(), volume, i == cursor);
            }
            let [x, y, w, h] = rows[cursor];
            canvas.selbox(x, y, w, h);
            // COLOR SETTING shows the game's preview of the colour under the rows (mock o8)
            if page == Page::Game && cursor == 1 {
                let colour = &own.colours[(view.game[1] as usize).min(3)];
                let k = 1.6;
                let (pw, ph) = (400.0 * k, 240.0 * k);
                let (px, py) = (ROW_X + ROW_W - pw, rows[1][1] + ROW_H + 40.0);
                canvas.fill(px - 9.0, py - 9.0, pw + 18.0, ph + 18.0, rgba(INK, 0.5));
                canvas.fill(px - 9.0, py + ph + 9.0 - PT, pw + 18.0, PT, rgba(ACCENT_HI, 1.0));
                let [tw, th] = super::size(colour).map(|v| v as f32);
                canvas.part(colour, [0.0, 0.0, 400.0f32.min(tw), 240.0f32.min(th)], px, py, pw, ph, Color32::WHITE);
            }
            // the Details button under CONTROL TYPES (mock o11)
            if page == Page::Control && cursor == 0 {
                let over = mouse.at.is_some_and(|at| inside(details_button(), at)) && !view.details;
                draw_details_button(canvas, textures, text("contoroller_settings_menu_04_13"), over, scheme);
            }
        }
        Page::Dialog => {}
    }
}

/// the help line's text (its label) for what shows: the row's, Details' the type's
fn help_label(view: &View) -> &'static str {
    let page = if view.page == Page::Dialog { Page::List } else { view.page };
    let cursor = view.cursor.min(3);
    match page {
        Page::List if view.recomp_row && view.page == Page::List => recomp::ENTRY_HELP,
        Page::List => ["contoroller_settings_txt_01", "game_setting_txt_01", "audio_setting_txt_01", "default_txt_01"][view.list_cursor.min(3) as usize],
        Page::Control if view.details => ["contoroller_settings_menu_04_type_a", "contoroller_settings_menu_04_type_b", "contoroller_settings_menu_04_type_c", "contoroller_settings_menu_04_type_d"][view.control[3].min(3) as usize],
        Page::Control => ["contoroller_settings_menu_04_txt_01", "contoroller_settings_menu_01_txt_01", "contoroller_settings_menu_02_txt_01", "contoroller_settings_menu_03_txt_01"][cursor as usize],
        Page::Game if cursor == 0 => "game_setting_menu_01_txt_01",
        Page::Game => "game_setting_menu_02_txt_01",
        _ if cursor == 0 => "audio_setting_menu_01_txt_01",
        _ => "audio_setting_menu_02_txt_01",
    }
}

/// what the help line crossfades on: a page change or Details opening / closing (a row's help
/// just changes, as the row does)
fn help_key(view: &View) -> u32 {
    let page = if view.page == Page::Dialog { Page::List } else { view.page };
    page as u32 | ((page == Page::Control && view.details) as u32) << 8
}

/// a text by its label (the port's own, "Aim", as it is)
fn tr<'a>(texts: &'a std::collections::HashMap<String, String>, label: &'a str) -> &'a str {
    texts.get(label).map(String::as_str).unwrap_or(label)
}

/// a row's label and its value's text (None for a volume)
fn row_text(view: &View, page: Page, row: usize, texts: &std::collections::HashMap<String, String>) -> (&'static str, Option<String>) {
    let text = |label: &'static str| tr(texts, label);
    let pick = |labels: &[&'static str], index: u8| text(labels[(index as usize).min(labels.len() - 1)]).to_owned();
    match (page, row) {
        (Page::Control, 0) => ("contoroller_settings_menu_04", Some(pick(&["contoroller_settings_menu_04_01", "contoroller_settings_menu_04_02", "contoroller_settings_menu_04_03", "contoroller_settings_menu_04_14"], view.control[3]))),
        // 1 is FPS VIEW, the first of the game's texts
        (Page::Control, 1) => ("contoroller_settings_menu_01", Some(pick(&["contoroller_settings_menu_01_02", "contoroller_settings_menu_01_01"], view.control[0]))),
        (Page::Control, 2) => ("contoroller_settings_menu_02", Some(pick(&["contoroller_settings_menu_02_01", "contoroller_settings_menu_02_02", "contoroller_settings_menu_02_03", "contoroller_settings_menu_02_04"], view.control[1]))),
        (Page::Control, _) => ("contoroller_settings_menu_03", Some(pick(&["contoroller_settings_menu_03_01", "contoroller_settings_menu_03_02", "contoroller_settings_menu_03_03", "contoroller_settings_menu_03_04", "contoroller_settings_menu_03_05"], view.control[2]))),
        // 1 is ON
        (Page::Game, 0) => ("game_setting_menu_01", Some(pick(&["game_setting_menu_01_02", "game_setting_menu_01_01"], view.game[0]))),
        (Page::Game, _) => ("game_setting_menu_02", Some(pick(&["game_setting_menu_02_01", "game_setting_menu_02_02", "game_setting_menu_02_03", "game_setting_menu_02_04"], view.game[1]))),
        (_, 0) => ("audio_setting_menu_01", None),
        _ => ("audio_setting_menu_02", None),
    }
}

/// a page's row (mock optRow): a dark plate, the label, the value or the volume bar; focused, the
/// game's orange value field w/ its arrows and the line under the row
fn draw_row(canvas: &Canvas, textures: &Textures, row: [f32; 4], label: &str, value: Option<&str>, volume: Option<u32>, focus: bool) {
    let [x, y, w, h] = row;
    let [fx, _, fw, _] = field(row);
    canvas.fill(x, y, w, h, rgba(BLACK, 0.62));
    canvas.text(&textures.eng, label, x + 40.0, y + (h - 64.0) / 2.0 + 4.0, 4.0, rgba(WHITE, 1.0), Align::Left, true, false);
    if focus {
        let r = (26.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
        let radius = CornerRadius { nw: r, ne: 0, sw: 0, se: 0 };
        canvas.painter.rect(canvas.rect(fx + 2.0, y + 2.0, fw - 4.0, h - 4.0), radius, rgba(ACCENT, 0.34), Stroke::new(4.0 * canvas.k, rgba(ACCENT, 1.0)), egui::StrokeKind::Middle);
        canvas.fill(x, y + h - 4.0, w, 4.0, rgba(ACCENT, 1.0));
        canvas.part(&textures.option, ARROW, fx + 34.0, y + h / 2.0 - 22.0, 37.0, 44.0, Color32::WHITE);
        canvas.part_flipped(&textures.option, ARROW, fx + fw - 34.0 - 37.0, y + h / 2.0 - 22.0, 37.0, 44.0);
    }
    if let Some(volume) = volume {
        let (x0, top) = segments_at(field(row));
        for i in 0..SEGMENTS {
            let sx = x0 + i as f32 * SEG_PITCH;
            let r = (8.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
            let rect = canvas.rect(sx, top, SEG_W, SEG_H);
            if i < volume {
                canvas.painter.rect_filled(rect, r, Color32::from_rgb(255, 150, 0));
            } else {
                canvas.painter.rect(rect.shrink(1.5 * canvas.k), r, Color32::BLACK, Stroke::new(3.0 * canvas.k, Color32::from_rgb(120, 75, 0)), egui::StrokeKind::Middle);
            }
        }
    } else if let Some(value) = value {
        canvas.text(&textures.eng, value, fx + fw / 2.0, y + (h - 64.0) / 2.0 + 4.0, 4.0, rgba(WHITE, 1.0), Align::Center, true, false);
    }
}

/// the Details button (mock o11): the game's grey button, orange under the mouse, the Details
/// key's prompt and the game's "Details"
fn draw_details_button(canvas: &Canvas, textures: &Textures, label: &str, over: bool, scheme: Scheme) {
    let [bx, by, bw, bh] = details_button();
    canvas.part3(&textures.option, if over { super::ORANGE_BUTTON } else { super::GREY_BUTTON }, 8.0, bx, by, bw, bh);
    let disc = 13.0 * PT;
    let pw = canvas.prompt_any(textures, &details_prompt(scheme), bx + 18.0, by + (bh - disc) / 2.0);
    canvas.text(&textures.eng, label, bx + 18.0 + pw + 14.0, by + (bh - 40.0) / 2.0 + 1.0, 2.5, rgba(WHITE, 1.0), Align::Left, true, false);
}

/// the prompt for the game's X (Details): its key, or its controller button
fn details_prompt(scheme: Scheme) -> Prompt {
    match scheme {
        Scheme::Keyboard => Prompt::Key(super::key_name("X")),
        Scheme::Controller => Prompt::Button(super::menu_letter("X")),
    }
}

/// the actions bar for what shows (handoff 2; mock o1-o11): menus' fixed keys on the keyboard,
/// w/ what else works on the page: the circle pad's keys (WASD, the D-pad in menus), the mouse's
/// clicks, on AUDIO its wheel and the bars' drag. Always in the same order: Move, Change / Adjust,
/// Select, Details, Back
pub(super) fn actions(view: &View, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    use super::{circle_keys, keys, MOUSE_CLICK, MOUSE_DRAG, MOUSE_WHEEL};
    if scheme == Scheme::Controller {
        let (select, back, change) = (Prompt::Button(labels::doing("A")), Prompt::Button(labels::doing("B")), Prompt::DPadLeftRight);
        return match view.page {
            Page::List | Page::Dialog => vec![(select, "Select"), (back, "Back")],
            Page::Control if view.cursor == 0 && !view.details => vec![(change, "Change"), (details_prompt(scheme), "Details"), (back, "Back")],
            _ => vec![(change, "Change"), (back, "Back")],
        };
    }
    let back = keys(&["Esc"]);
    match view.page {
        Page::List | Page::Dialog => vec![(circle_keys(), "Move"), (keys(&["Enter", MOUSE_CLICK]), "Select"), (back, "Back")],
        // Details open: only the type changes
        Page::Control if view.details => vec![(keys(&["Left", "Right", MOUSE_CLICK]), "Change"), (back, "Back")],
        Page::Control if view.cursor == 0 => vec![(circle_keys(), "Move/Change"), (keys(&["Left", "Right", MOUSE_CLICK]), "Change"), (details_prompt(scheme), "Details"), (back, "Back")],
        Page::Audio => vec![(circle_keys(), "Move/Adjust"), (keys(&["Left", "Right", MOUSE_WHEEL, MOUSE_DRAG]), "Adjust"), (back, "Back")],
        _ => vec![(circle_keys(), "Move/Change"), (keys(&["Left", "Right", MOUSE_CLICK]), "Change"), (back, "Back")],
    }
}

/// the DEFAULT dialog (mock o3): the quit dialog's look, a bit wider
fn draw_dialog(canvas: &Canvas, textures: &Textures, [title, question, yes, no]: [&str; 4], focus: u32) {
    let [dx, dy, dw, dh] = DIALOG;
    canvas.fill(dx, dy, dw, dh, Color32::from_rgba_unmultiplied(6, 3, 1, 250));
    canvas.fill(dx, dy + dh - PT, dw, PT, rgba(ACCENT_HI, 1.0));
    canvas.part3(&textures.option, super::GREY_BUTTON, 8.0, dx, dy, dw, 96.0);
    canvas.text(&textures.opt, title, 960.0, dy + 16.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    canvas.text(&textures.eng, question, 960.0, dy + 150.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
    for (i, ([x, y, w, h], label)) in dialog_buttons().into_iter().zip([yes, no]).enumerate() {
        let focused = i as u32 == focus.min(1);
        canvas.part3(&textures.option, if focused { super::ORANGE_BUTTON } else { super::GREY_BUTTON }, 8.0, x, y, w, h);
        canvas.text(&textures.eng, label, x + w / 2.0, y + (h - 48.0) / 2.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
        if focused {
            canvas.selbox(x, y, w, h);
        }
    }
}

/// the Details panel (mock detailsPanel): dropped from under CONTROL TYPES, a row per action, its
/// label in orange right-aligned, then its glyphs
fn draw_details(canvas: &Canvas, textures: &Textures, rows: &[(&'static str, Vec<Glyph>)], texts: &std::collections::HashMap<String, String>, scheme: Scheme) {
    let text = |label: &'static str| tr(texts, label);
    let (x, w) = (ROW_X, ROW_W);
    let top = ROW_Y0 + ROW_H + 10.0;
    let h = 900.0 - top;
    let r = (26.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
    let rect = canvas.rect(x, top, w, h);
    canvas.painter.rect_filled(rect, CornerRadius { nw: 0, ne: 0, sw: r, se: r }, Color32::from_rgba_unmultiplied(8, 4, 1, 240));
    // the rim on the sides and the bottom (the top joins the row)
    let stroke = Stroke::new(4.0 * canvas.k, rgba(ACCENT, 1.0));
    let inset = rect.shrink(2.0 * canvas.k);
    let rr = (r as f32 - 2.0 * canvas.k).max(0.0);
    let mut points = vec![inset.left_top(), inset.left_bottom() - egui::vec2(0.0, rr)];
    for i in 0..=8 {
        let a = std::f32::consts::PI - i as f32 * std::f32::consts::FRAC_PI_2 / 8.0;
        points.push(Pos2::new(inset.left() + rr + rr * a.cos(), inset.bottom() - rr + rr * a.sin()));
    }
    for i in 0..=8 {
        let a = std::f32::consts::FRAC_PI_2 - i as f32 * std::f32::consts::FRAC_PI_2 / 8.0;
        points.push(Pos2::new(inset.right() - rr + rr * a.cos(), inset.bottom() - rr + rr * a.sin()));
    }
    points.push(inset.right_top());
    canvas.painter.add(Shape::line(points, stroke));
    // TYPE C's, two rows more, as close as the help screen's, the key clusters and round buttons smaller
    let many = rows.len() > 7;
    let margin = if many { 7.0 } else { 15.0 };
    let (cluster_key, round) = if many { (29.0, 54.0) } else { (CLUSTER_KEY, G) };
    let pitch = (h - 2.0 * margin) / rows.len() as f32;
    let cx = 930.0;
    for (i, (label, glyphs)) in rows.iter().enumerate() {
        let yc = top + margin + pitch * (i as f32 + 0.5);
        canvas.text_right(&textures.eng, text(label), cx, yc - 30.0, 4.0, rgba(ACCENT, 1.0));
        let mut gx = cx + 28.0;
        for glyph in glyphs {
            gx += draw_glyph_low(canvas, textures, *glyph, gx, yc, scheme, cluster_key, round) + 12.0;
        }
    }
}

/// the height of a key in a cluster
const CLUSTER_KEY: f32 = 34.0;

/// a Details glyph at x, centred on yc, as the PC's binding for the scheme; its width. The clusters'
/// keys and the controller's buttons can be of another height than CLUSTER_KEY and G, their letters as large
pub(super) fn draw_glyph_low(canvas: &Canvas, textures: &Textures, glyph: Glyph, x: f32, yc: f32, scheme: Scheme, cluster_key: f32, round: f32) -> f32 {
    let top = yc - G / 2.0;
    // the controller's buttons, this large, in the room of a glyph
    let button = |letter: &str| canvas.prompt_sized(textures, letter, x + (G - round) / 2.0, yc - round / 2.0, round) + G - round;
    match (glyph, scheme) {
        (Glyph::Plus, _) => {
            canvas.text(&textures.eng, "+", x + 6.0, yc - 24.0, 3.0, rgba(WHITE, 1.0), Align::Left, true, false);
            36.0
        }
        (Glyph::Slash, _) => {
            canvas.text(&textures.eng, "/", x + 2.0, yc - 24.0, 3.0, rgba(ACCENT, 1.0), Align::Left, true, false);
            28.0
        }
        (Glyph::Key(name), Scheme::Keyboard) => canvas.keycap_sized(&textures.eng, name, x, top, G, 3.0),
        (Glyph::Key(name), Scheme::Controller) => button(labels::doing(name)),
        (Glyph::DPad, Scheme::Controller) => canvas.dpad(x, top, G, ""),
        (Glyph::DPad, Scheme::Keyboard) => {
            let names = ["D-pad up", "D-pad left", "D-pad down", "D-pad right"].map(super::key_name);
            canvas.key_cluster(textures, x, yc, &names, [true; 4], cluster_key)
        }
        (Glyph::Circle(lit), Scheme::Controller) => canvas.stick(textures, x, top, "L", lit),
        (Glyph::RightStick, _) => canvas.stick(textures, x, top, "R", ""),
        (Glyph::Circle(lit), Scheme::Keyboard) => {
            let names = ["Circle pad up", "Circle pad left", "Circle pad down", "Circle pad right"].map(|button| super::key_name(button));
            let on = |dir: char| lit.is_empty() || match dir {
                'u' => lit.contains('u'),
                'l' | 'r' => lit.contains('l') || lit.contains('r'),
                'd' => lit.contains('d'),
                _ => false,
            };
            canvas.key_cluster(textures, x, yc, &names, [on('u'), on('l'), on('d'), on('r')], cluster_key)
        }
        (Glyph::MouseMove, _) => canvas.mouse(x, top, None, true),
        (Glyph::Wheel, _) => canvas.mouse_wheel(x, top),
        (Glyph::Button(name), Scheme::Keyboard) => draw_on(canvas, textures, Slot::Key(name), x, yc, round),
        (Glyph::Button("Start"), Scheme::Controller) => button(labels::at(zakuro::pad_kind(), "Menu")),
        (Glyph::Button(name), Scheme::Controller) => draw_on(canvas, textures, Slot::Pad(name), x, yc, round),
        (Glyph::On(slot), _) => draw_on(canvas, textures, slot, x, yc, round),
    }
}

/// the sign of what a control is on, at x, centred on yc, the round buttons this large in the room of a glyph; its width
pub(super) fn draw_on(canvas: &Canvas, textures: &Textures, slot: Slot, x: f32, yc: f32, round: f32) -> f32 {
    draw_sign(canvas, textures, controls::now().get(slot), matches!(slot, Slot::A(_)), x, yc, round)
}

/// by_meaning: a controller's button is by what it does (TYPE A's table), so the Switch's A and B by their letter
pub(super) fn draw_sign(canvas: &Canvas, textures: &Textures, on: On, by_meaning: bool, x: f32, yc: f32, round: f32) -> f32 {
    let top = yc - G / 2.0;
    match on {
        On::Nothing => {
            canvas.text(&textures.eng, super::NOT_SET, x, yc - 24.0, 3.0, rgba(ACCENT, 1.0), Align::Left, true, false);
            textures.eng.font.width(super::NOT_SET) * 3.0
        }
        On::Bind(Bind::Mouse(mouse @ (zakuro::MouseButton::Left | zakuro::MouseButton::Right))) => canvas.mouse(x, top, Some(mouse), false),
        On::Bind(bind) => canvas.keycap_sized(&textures.eng, &super::bind_name(bind), x, top, G, 3.0),
        On::Pad(button) => {
            let place = controls::place(button);
            match place {
                "LS" => canvas.stick_click(textures, x, top, "L"),
                "RS" => canvas.stick_click(textures, x, top, "R"),
                _ if place.starts_with("D-pad ") => canvas.dpad(x, top, G, &place[6..]),
                _ => {
                    let label = if by_meaning { labels::doing(place) } else { labels::at(zakuro::pad_kind(), place) };
                    canvas.prompt_sized(textures, label, x + (G - round) / 2.0, yc - round / 2.0, round) + G - round
                }
            }
        }
    }
}

impl Canvas {
    /// a sprite drawn mirrored left to right
    pub(super) fn part_flipped(&self, texture: &TextureHandle, [sx, sy, sw, sh]: [f32; 4], x: f32, y: f32, w: f32, h: f32) {
        let [tw, th] = super::size(texture).map(|v| v as f32);
        let uv = egui::Rect::from_min_max(Pos2::new((sx + sw) / tw, sy / th), Pos2::new(sx / tw, (sy + sh) / th));
        let mut mesh = egui::Mesh::with_texture(self.suited(texture, sw, w));
        mesh.add_rect_with_uv(self.rect(x, y, w, h), uv, Color32::from_white_alpha((self.painter.opacity() * 255.0) as u8));
        self.painter.add(Shape::mesh(mesh));
    }

    /// text right-aligned on x
    fn text_right(&self, font: &FontTex, text: &str, x: f32, y: f32, scale: f32, colour: Color32) -> f32 {
        let width = font.font.width(text) * scale;
        self.text(font, text, x - width, y, scale, colour, Align::Left, true, false)
    }

    /// a stick (mock glyph LS, mock 16's RS): a well, a raised cap w/ its letter, the directions
    /// used lit
    fn stick(&self, textures: &Textures, x: f32, top: f32, letter: &str, lit: &str) -> f32 {
        let k = G / 60.0;
        let c = self.pos(x + 30.0 * k, top + 30.0 * k);
        self.painter.circle(c, 19.0 * k * self.k, rgba(INK, 1.0), Stroke::new(3.0 * k * self.k, rgba(ACCENT_HI, 1.0)));
        self.painter.circle(self.pos(x + 30.0 * k, top + 29.0 * k), 12.0 * k * self.k, rgba(FACE, 1.0), Stroke::new(2.5 * k * self.k, rgba(ACCENT, 1.0)));
        let arrow = |points: [(f32, f32); 3]| {
            let points = points.iter().map(|&(px, py)| self.pos(x + px * k, top + py * k)).collect();
            self.painter.add(Shape::convex_polygon(points, rgba(ACCENT_HI, 1.0), Stroke::NONE));
        };
        if lit.contains('u') {
            arrow([(30.0, 0.0), (20.0, 9.0), (40.0, 9.0)]);
        }
        if lit.contains('l') {
            arrow([(0.0, 30.0), (9.0, 20.0), (9.0, 40.0)]);
        }
        if lit.contains('d') {
            arrow([(30.0, 60.0), (20.0, 51.0), (40.0, 51.0)]);
        }
        if lit.contains('r') {
            arrow([(60.0, 30.0), (51.0, 20.0), (51.0, 40.0)]);
        }
        self.text(&textures.opt, letter, x + 31.0 * k, top + 17.0 * k, 1.5, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
        G
    }

    /// a stick pressed in (mock 16 RS-c): the same well, the cap filled ACCENT_HI to ACCENT and 2
    /// lower, its letter dark, four ticks on the diagonals; no arrows
    fn stick_click(&self, textures: &Textures, x: f32, top: f32, letter: &str) -> f32 {
        let k = G / 60.0;
        self.painter.circle(self.pos(x + 30.0 * k, top + 30.0 * k), 19.0 * k * self.k, rgba(INK, 1.0), Stroke::new(3.0 * k * self.k, rgba(ACCENT_HI, 1.0)));
        let (cx, cy, r) = (x + 30.0 * k, top + 31.0 * k, 12.5 * k);
        let mut mesh = egui::Mesh::default();
        let shade = |py: f32| {
            let t = ((py - (cy - r)) / (2.0 * r)).clamp(0.0, 1.0);
            rgba([0, 1, 2].map(|i| (ACCENT_HI[i] as f32 + (ACCENT[i] as f32 - ACCENT_HI[i] as f32) * t).round() as u8), 1.0)
        };
        mesh.colored_vertex(self.pos(cx, cy), shade(cy));
        let n = 32u32;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let (px, py) = (cx + r * a.cos(), cy + r * a.sin());
            mesh.colored_vertex(self.pos(px, py), shade(py));
        }
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.painter.add(Shape::mesh(mesh));
        self.painter.circle_stroke(self.pos(cx, cy), r * self.k, Stroke::new(1.5 * k * self.k, rgba(ACCENT_HI, 1.0)));
        for degrees in [45.0f32, 135.0, 225.0, 315.0] {
            let (c, s) = (degrees.to_radians().cos(), degrees.to_radians().sin());
            let from = self.pos(x + (30.0 + 24.0 * c) * k, top + (30.0 + 24.0 * s) * k);
            let to = self.pos(x + (30.0 + 29.0 * c) * k, top + (30.0 + 29.0 * s) * k);
            self.painter.line_segment([from, to], Stroke::new(3.5 * k * self.k, rgba(ACCENT_HI, 1.0)));
        }
        self.text(&textures.opt, letter, x + 31.0 * k, top + 19.0 * k, 1.5, rgba(INK, 1.0), Align::Center, false, false);
        G
    }

    /// the D-pad (mock dpad), the arms named lit ("up", "leftright"...; "" all)
    pub(super) fn dpad(&self, x: f32, top: f32, size: f32, lit: &str) -> f32 {
        let k = size / 39.0;
        let colour = |arm: &str| if lit.is_empty() || lit.contains(arm) { rgba(ACCENT_HI, 1.0) } else { rgba(ACCENT, 0.35) };
        let arm = |ax: f32, ay: f32, aw: f32, ah: f32, c: Color32| {
            let r = (2.0 * k * self.k).round() as u8;
            self.painter.rect_filled(self.rect(x + ax * k, top + ay * k, aw * k, ah * k), r, c);
        };
        arm(14.0, 2.0, 11.0, 14.0, colour("up"));
        arm(14.0, 23.0, 11.0, 14.0, colour("down"));
        arm(2.0, 14.0, 14.0, 11.0, colour("left"));
        arm(23.0, 14.0, 14.0, 11.0, colour("right"));
        arm(14.0, 14.0, 11.0, 11.0, rgba(ACCENT, 0.6));
        self.painter.circle_filled(self.pos(x + 19.5 * k, top + 19.5 * k), 3.0 * k * self.k, rgba(INK, 1.0));
        size
    }

    /// the circle pad's keys as an inverted T (mock kc), the ones a glyph marks lit; up, left,
    /// down, right
    fn key_cluster(&self, textures: &Textures, x: f32, yc: f32, names: &[String; 4], lit: [bool; 4], high: f32) -> f32 {
        let (k, gap) = (CLUSTER_KEY, 3.0);
        let t0 = yc - high - gap / 2.0;
        // as wide as the longest name: letters fit a square, "Left" doesn't
        let w = names.iter().map(|name| if name.chars().count() > 1 { textures.eng.font.width(name) * 2.0 + 12.0 } else { k }).fold(k, f32::max);
        let places = [(x + w + gap, t0), (x, t0 + high + gap), (x + w + gap, t0 + high + gap), (x + 2.0 * (w + gap), t0 + high + gap)];
        for ((name, (kx, ky)), on) in names.iter().zip(places).zip(lit) {
            self.faded(if on { 1.0 } else { 0.35 }).keycap_wide(&textures.eng, name, kx, ky, w, high, 2.0);
        }
        3.0 * w + 2.0 * gap
    }

    /// the mouse (mock M-): a body in the palette, the button used lit, or arrows around it for
    /// moving it
    fn mouse(&self, x: f32, top: f32, button: Option<zakuro::MouseButton>, moving: bool) -> f32 {
        let (w, ox, oy, bh, bw) = if moving { (76.0, 16.0, 6.0, 48.0, 44.0) } else { (44.0, 0.0, 4.0, 52.0, 44.0) };
        let hi = rgba(ACCENT_HI, 1.0);
        let body = self.rect(x + ox + 3.0, top + oy, bw - 6.0, bh);
        self.painter.rect(body, (17.0 * self.k) as u8, rgba(FACE, 1.0), Stroke::new(3.0 * self.k, hi), egui::StrokeKind::Middle);
        let lit = |which: zakuro::MouseButton| if button == Some(which) { hi } else { rgba(INK, 1.0) };
        let r = (12.0 * self.k) as u8;
        self.painter.rect_filled(self.rect(x + ox + 4.5, top + oy + 1.5, 16.0, 16.5), CornerRadius { nw: r, ne: 0, sw: 0, se: 0 }, lit(zakuro::MouseButton::Left));
        self.painter.rect_filled(self.rect(x + ox + 23.5, top + oy + 1.5, 16.0, 16.5), CornerRadius { nw: 0, ne: r, sw: 0, se: 0 }, lit(zakuro::MouseButton::Right));
        let line = Stroke::new(2.5 * self.k, hi);
        self.painter.line_segment([self.pos(x + ox + 3.0, top + oy + 18.0), self.pos(x + ox + bw - 3.0, top + oy + 18.0)], line);
        self.painter.line_segment([self.pos(x + ox + 22.0, top + oy), self.pos(x + ox + 22.0, top + oy + 18.0)], line);
        if moving {
            let mid = top + oy + bh / 2.0;
            for points in [[(0.0, mid), (9.0, mid - 8.0), (9.0, mid + 8.0)], [(w, mid), (w - 9.0, mid - 8.0), (w - 9.0, mid + 8.0)], [(w / 2.0, top + 60.0), (w / 2.0 - 8.0, top + 54.0), (w / 2.0 + 8.0, top + 54.0)]] {
                let points = points.iter().map(|&(px, py)| self.pos(x + px, py)).collect();
                self.painter.add(Shape::convex_polygon(points, hi, Stroke::NONE));
            }
        }
        w
    }

    /// the mouse w/ its wheel lit, and arrows for turning it either way
    fn mouse_wheel(&self, x: f32, top: f32) -> f32 {
        let hi = rgba(ACCENT_HI, 1.0);
        let body = self.mouse(x, top, None, false);
        self.painter.rect(self.rect(x + 16.5, top + 8.0, 11.0, 20.0), (5.5 * self.k) as u8, hi, Stroke::new(2.5 * self.k, rgba(INK, 1.0)), egui::StrokeKind::Outside);
        let ax = x + body + 6.0;
        for (tip, base) in [(top + 10.0, top + 24.0), (top + 50.0, top + 36.0)] {
            let points = [(ax + 9.0, tip), (ax, base), (ax + 18.0, base)].map(|(px, py)| self.pos(px, py)).to_vec();
            self.painter.add(Shape::convex_polygon(points, hi, Stroke::NONE));
        }
        body + 24.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(page: Page) -> View {
        View { state: 2, page, idle: true, details: false, list_cursor: 0, cursor: 0, control: [1, 0, 2, 0], game: [1, 0, 20, 20], recomp_row: false, recomp_asks: 0, recomp_page: false }
    }

    fn at(x: f32, y: f32) -> Mouse {
        Mouse { at: Some(Pos2::new(x, y)), moved: true, ..Mouse::default() }
    }

    #[test]
    fn volume_follows_the_segments() {
        let row = page_rows(Page::Audio)[0];
        let f = field(row);
        let (x0, _) = segments_at(f);
        assert_eq!(volume_at(f, x0 - 5.0), 0);
        assert_eq!(volume_at(f, x0 + 1.0), 1);
        // the gap after segment 1 still counts as 1, segment 12 is 12
        assert_eq!(volume_at(f, x0 + SEG_W + 2.0), 1);
        assert_eq!(volume_at(f, x0 + 11.0 * SEG_PITCH + 5.0), 12);
        assert_eq!(volume_at(f, x0 + 19.0 * SEG_PITCH + 5.0), 20);
        assert_eq!(volume_at(f, x0 + 40.0 * SEG_PITCH), 20);
    }

    #[test]
    fn dragging_a_volume_asks_for_each_new_value() {
        let v = view(Page::Audio);
        let f = field(page_rows(Page::Audio)[1]);
        let (x0, top) = segments_at(f);
        let mut drag = None;
        // press on SFX's 12th segment: it jumps there at once, dragging (and the row's hovered)
        let press = Mouse { pressed: true, down: true, ..at(x0 + 11.0 * SEG_PITCH + 5.0, top + 10.0) };
        let asks = mouse_asks(&v, press, &mut drag);
        assert_eq!(drag, Some(Drag { row: 1, value: 12, sent: 12 }));
        assert_eq!(asks.volume, Some((1, 12)));
        assert_eq!(asks.row, Some(1));
        // moving within the segment asks nothing; into the next one asks for it, once
        let held = |x: f32| Mouse { down: true, moved: true, ..at(x, top + 400.0) };
        assert_eq!(mouse_asks(&v, held(x0 + 11.0 * SEG_PITCH + 9.0), &mut drag), Asks::default());
        assert_eq!(mouse_asks(&v, held(x0 + 12.0 * SEG_PITCH + 2.0), &mut drag).volume, Some((1, 13)));
        assert_eq!(mouse_asks(&v, held(x0 + 12.0 * SEG_PITCH + 6.0), &mut drag), Asks::default());
        // dragged left of the bar: 0 is asked for and shows; letting go there asks nothing more
        assert_eq!(mouse_asks(&v, held(x0 - 20.0), &mut drag).volume, Some((1, 0)));
        assert_eq!(drag, Some(Drag { row: 1, value: 0, sent: 0 }));
        let release = Mouse { released: true, ..at(x0 - 20.0, top + 400.0) };
        assert_eq!(mouse_asks(&v, release, &mut drag), Asks::default());
        assert_eq!(drag, None);
        // a click (pressed and released the same frame) jumps there
        let click = Mouse { pressed: true, released: true, click: true, ..at(x0 + 4.0 * SEG_PITCH + 2.0, top + 10.0) };
        assert_eq!(mouse_asks(&v, click, &mut drag).volume, Some((1, 5)));
        // the wheel steps the row under it
        let wheel = Mouse { wheel: -1, ..at(300.0, page_rows(Page::Audio)[0][1] + 20.0) };
        assert_eq!(mouse_asks(&v, wheel, &mut drag).press, Some((Press::Left, Some(0))));
    }

    #[test]
    fn rows_arrows_and_buttons() {
        let mut v = view(Page::Control);
        let rows = page_rows(Page::Control);
        let mut drag = None;
        // hovering another row moves there; between rows nothing
        assert_eq!(mouse_asks(&v, at(300.0, rows[2][1] + 10.0), &mut drag).row, Some(2));
        assert_eq!(mouse_asks(&v, at(300.0, rows[0][1] + ROW_H + 30.0), &mut drag), Asks::default());
        // a click on a value's right arrow steps it right, on its middle nothing
        let [fx, fy, fw, _] = field(rows[3]);
        let click = |x: f32, y: f32| Mouse { click: true, moved: false, ..at(x, y) };
        assert_eq!(mouse_asks(&v, click(fx + fw - 40.0, fy + 50.0), &mut drag).press, Some((Press::Right, Some(3))));
        assert_eq!(mouse_asks(&v, click(fx + 30.0, fy + 50.0), &mut drag).press, Some((Press::Left, Some(3))));
        assert_eq!(mouse_asks(&v, click(fx + fw / 2.0, fy + 50.0), &mut drag).press, None);
        // the Details button, on CONTROL TYPES only
        let [bx, by, bw, bh] = details_button();
        assert_eq!(mouse_asks(&v, click(bx + bw / 2.0, by + bh / 2.0), &mut drag).press, Some((Press::X, Some(0))));
        v.cursor = 1;
        assert_eq!(mouse_asks(&v, click(bx + bw / 2.0, by + bh / 2.0), &mut drag).press, None);
        // with Details open only the type's arrows
        v.cursor = 0;
        v.details = true;
        assert_eq!(mouse_asks(&v, at(300.0, rows[2][1] + 10.0), &mut drag), Asks::default());
        let [fx, fy, fw, _] = field(rows[0]);
        assert_eq!(mouse_asks(&v, click(fx + fw - 40.0, fy + 50.0), &mut drag).press, Some((Press::Right, Some(0))));
        // the list: hover, click chooses
        let l = view(Page::List);
        let list = page_rows(Page::List);
        assert_eq!(mouse_asks(&l, at(960.0, list[3][1] + 10.0), &mut drag).row, Some(3));
        assert_eq!(mouse_asks(&l, click(960.0, list[1][1] + 10.0), &mut drag).press, Some((Press::A, Some(1))));
        // the dialog: hover Yes focuses it, a click on No chooses it
        let mut d = view(Page::Dialog);
        d.cursor = 1;
        let [yes, no] = dialog_buttons();
        assert_eq!(mouse_asks(&d, at(yes[0] + 10.0, yes[1] + 10.0), &mut drag).row, Some(0));
        assert_eq!(mouse_asks(&d, click(no[0] + 10.0, no[1] + 10.0), &mut drag).press, Some((Press::A, Some(1))));
    }

    #[test]
    fn details_rows_follow_the_type_and_the_device() {
        // TYPE A on the controller: the port's layout (mock 16 4b), Aim last
        let a = details_rows(0, false);
        assert_eq!(a.len(), 7);
        assert_eq!(a[3], ("contoroller_settings_menu_04_08", vec![Glyph::On(Slot::A(Act::Aim)), Glyph::Plus, Glyph::On(Slot::A(Act::Shoot))]));
        assert_eq!(a[4].1, vec![Glyph::On(Slot::A(Act::Reload))]);
        assert_eq!(a[6], ("Aim", vec![Glyph::On(Slot::A(Act::Aim)), Glyph::Plus, Glyph::RightStick]));
        // TYPE D keeps the game's
        assert_eq!(details_rows(3, false)[3], ("contoroller_settings_menu_04_08", vec![Glyph::Button("R"), Glyph::Plus, Glyph::Button("Y")]));
        let b = details_rows(1, true);
        // the keyboard adds Aim, and TYPE B's Move While Aiming leaves out the held right button
        assert_eq!(b.last().unwrap().0, "Aim");
        assert_eq!(b[5].1, vec![Glyph::Button("L"), Glyph::Plus, Glyph::Circle("")]);
        assert_eq!(details_rows(1, false)[5].1.len(), 5);
        assert_eq!(details_rows(2, false)[1].0, "contoroller_settings_menu_04_12");
        assert_eq!(details_rows(3, false)[2].1, vec![Glyph::Circle("u"), Glyph::Plus, Glyph::Button("B")]);
        // TYPE A on the keyboard: the keys walk while the right button aims, the controller as the game has it
        let a_keys = details_rows(0, true);
        assert_eq!(a_keys[6], ("contoroller_settings_menu_04_07", vec![Glyph::Button("R"), Glyph::Plus, Glyph::Circle("")]));
        assert_eq!(a_keys.len(), 8);
        assert!(!details_rows(0, false).iter().any(|row| row.0 == "contoroller_settings_menu_04_07"));
        // TYPE C's own weapon and herb controls, and only TYPE C's
        for keyboard in [false, true] {
            let own = |control_type| details_rows(control_type, keyboard).into_iter().filter(|(label, _)| ["Change Weapon", "Use Herb"].contains(label)).count();
            assert_eq!([0, 1, 2, 3].map(own), [0, 0, 2, 0]);
            assert!(details_rows(2, keyboard).len() <= 9, "the most that fit");
        }
    }

    /// mock 30: the walk key and the move keys, where the move keys run
    #[test]
    fn walk_has_its_key_but_in_type_d() {
        for control_type in 0..4 {
            let walk = |keyboard| details_rows(control_type, keyboard)[0].clone();
            assert_eq!(walk(true).0, "contoroller_settings_menu_04_04");
            assert_eq!(walk(true).1.contains(&Glyph::On(Slot::Own(Own::Walk))), control_type != 3);
            assert_eq!(walk(false).1, [Glyph::Circle("")]);
        }
    }

    #[test]
    fn the_bar_follows_the_page() {
        let mut v = view(Page::Control);
        let labels = |bar: Vec<(Prompt, &'static str)>| bar.into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        let bar = actions(&v, Scheme::Keyboard);
        assert_eq!(labels(bar.clone()), ["Move/Change", "Change", "Details", "Back"]);
        assert_eq!(bar[3].0, super::super::Prompt::Key("Esc".into()));
        // the controller's bar stays as it was
        assert_eq!(labels(actions(&v, Scheme::Controller)), ["Change", "Details", "Back"]);
        v.cursor = 1;
        assert_eq!(labels(actions(&v, Scheme::Keyboard)), ["Move/Change", "Change", "Back"]);
        v.cursor = 0;
        v.details = true;
        assert_eq!(labels(actions(&v, Scheme::Controller)), ["Change", "Back"]);
        assert_eq!(labels(actions(&v, Scheme::Keyboard)), ["Change", "Back"]);
        assert_eq!(actions(&view(Page::List), Scheme::Controller)[0].0, Prompt::Button("A"));
        assert_eq!(labels(actions(&view(Page::List), Scheme::Keyboard)), ["Move", "Select", "Back"]);
        // AUDIO: the wheel and the bars' drag adjust
        let audio = actions(&view(Page::Audio), Scheme::Keyboard);
        assert_eq!(labels(audio.clone()), ["Move/Adjust", "Adjust", "Back"]);
        assert_eq!(audio[1].0, super::super::keys(&["Left", "Right", "Wheel", "Drag"]));
        assert_eq!(labels(actions(&view(Page::Audio), Scheme::Controller)), ["Change", "Back"]);
    }

}
