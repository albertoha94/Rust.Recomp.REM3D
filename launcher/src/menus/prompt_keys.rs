//! The game's prompts on the keyboard (docs/DESIGN-CONTROLS.md "The game's prompts show the button
//! to press"; mock 19, look B; the user, 2026-12-22: "Approve look B").
//!
//! The game's prompt icon is a disc, its glow and a letter, a draw each from its HUD sheet. As each is
//! drawn zakuro asks here what goes there (zakuro::texture_watch). While the keyboard and mouse were
//! used last that's nothing for the disc, and for the letter a key in the game's disc style, at the
//! disc's size: orange, a dark rim, the key's name white with a dark edge; a mouse button as the
//! game's disc-style mouse, the button lit. So it's in the game's picture in the icon's own place
//! among its draws: the instructor's text box, the pause and the fades cover it as they do the icon.
//! An icon whose disc was left out gets the key, one with its disc a letter, so there's no picture
//! of both or of neither when the device changes.
//! Which key: the action (pick up, a time bonus, jump down) is the Action key, E; a grab's letter is the key bound
//! to that 3DS button (Q, R, T, the left mouse button), TYPE C's L, R and D-pad as bound (Shift,
//! the right mouse button, 1-4). overrides/keyboard.c says which 3DS button the icon asked for.
//!
//! On the controller the letter is the one printed on the button that answers, on the controller
//! used last: the game draws it (keyboard.c gives it pad.rs's letters) as long as it's right. The
//! game asks for it once, as the icon appears, so after a change of controller the right letter
//! comes from the game's own sheet over its disc; so does the action's over the item panel's fixed
//! one. The PS5's shapes, which the game doesn't have, are drawn dark on its disc, as its letters
//! are (mock 20; the user, 2026-12-23: "Approve, dark shapes").

use zakuro::texture_watch::{inside, Picture, Put, Seen, Watched};
use zakuro::{Bind, MouseButton, PadKind, Scheme};

use super::lessons;
use super::prompt_sign::{self, Mark, Sheets, Sign};
use crate::controls::{self, Act, Own, Slot};
use crate::pad;

/// the game's HUD sheet the icon comes from, 512 x 256: its bytes, and its first ones' fingerprint (zakuro)
const SHEET: (u32, u32, usize, u64) = (512, 256, 0x8_0000, 0x8416_08CD_CF3C_5896);

/// its cells, by texture coordinates: the icon's backgrounds (the face buttons' disc, the
/// shoulders' square, the D-pad's cross, each a glow and a body), then its letters
const ROUND: [f32; 4] = [0.7275, 0.5957, 0.8506, 0.7168];
const SQUARE: [f32; 4] = [0.7275, 0.7207, 0.8506, 0.8105];
const CROSS: [f32; 4] = [0.7432, 0.4629, 0.8740, 0.5918];
const FACES: [f32; 4] = [0.8760, 0.5332, 0.9990, 0.6074];
const SHOULDERS: [f32; 4] = [0.8760, 0.4551, 0.9365, 0.5293];
const ARROWS: [f32; 4] = [0.9365, 0.4551, 0.9580, 0.5332];

/// overrides/keyboard.c: the letter prompt's icon asked last and the plain action's: the button
/// the game asked for, the one shown (>> 4, << 16), ICON_SET
const SLOT_ICON: usize = 93;
const SLOT_ACTION: usize = 94;
const ICON_SET: u32 = 0x8000_0000;

// the game's buttons (sGamePad bits), as the icon's table names them
const A: u32 = 0x2000;
const B: u32 = 0x4000;
const X: u32 = 0x1000;
const Y: u32 = 0x8000;
const L: u32 = 0x100;
const R: u32 = 0x200;
const UP: u32 = 0x10;
const RIGHT: u32 = 0x20;
const DOWN: u32 = 0x40;
const LEFT: u32 = 0x80;

/// a face button letter's place in the sheet: its left edge (they share their height)
const FACE_U: [(u32, f32); 4] = [(A, 0.8760), (B, 0.9072), (X, 0.9385), (Y, 0.9697)];
const FACE_V: [f32; 2] = [0.5332, 0.6074];
const FACE_W: f32 = 0.0293;

fn face_cell(button: u32) -> Option<[f32; 4]> {
    FACE_U.iter().find(|&&(b, _)| b == button).map(|&(_, u)| [u, FACE_V[0], u + FACE_W, FACE_V[1]])
}

/// the letter an icon showed: kept >> 4 so Y's bit isn't ICON_SET's
fn shown_of(slot: u32) -> u32 {
    ((slot >> 16) & 0x7FFF) << 4
}

/// the D-pad's or a stick's sign in an icon's place, at most this wide in 1080p units, and its size against a lesson's
const PAD_MARK: f32 = 90.0;
const PAD_MARK_SIZE: f32 = 1.6;
/// a key by the action's words, which start at its right
const ACTION_KEY: f32 = 136.0;

/// what a letter drawn in an icon stands for
#[derive(Clone, Copy, Debug, PartialEq)]
struct Meant {
    /// the game's button that answers it
    button: u32,
    /// the plain action (pick up, a time bonus, jump down, the item panel's fixed letter)
    action: bool,
}

/// the letter a draw shows (the controller's letter for the game's button, pad.rs) against what
/// the icons asked: the letter prompt's own first, then the action's; the game's own action
/// letter the item panel always draws (Y, R in TYPE C) is the action too
fn meant(shown: u32, icon: u32, action: u32) -> Meant {
    let action_got = if action & ICON_SET != 0 { action & 0xFFFF } else { Y };
    if icon & ICON_SET != 0 && shown_of(icon) == shown {
        return Meant { button: icon & 0xFFFF, action: false };
    }
    if action & ICON_SET != 0 && shown_of(action) == shown {
        return Meant { button: action_got, action: true };
    }
    Meant { button: shown, action: shown == action_got }
}

/// the letters the controller's prompts have now, as pad.rs last gave them to keyboard.c, whose
/// rule this is (prompt_letter)
#[derive(Clone, Copy, Debug)]
struct Now {
    /// pad.rs prompt_letters' first value
    letters: u32,
    /// its second
    dpad: u32,
    /// TYPE A
    type_a: bool,
    /// a proximity bomb is in hand: the prompt for R is its Place
    bomb: bool,
}

impl Now {
    fn read() -> Now {
        // help.rs SLOT_PLACE: the control type in its second byte
        Now { letters: zakuro::frontend_value(pad::SLOT_PROMPT_LETTERS), dpad: zakuro::frontend_value(pad::SLOT_PROMPT_DPAD), type_a: zakuro::frontend_value(63) >> 8 & 0xFF == 0, bomb: pad::sets_bomb() }
    }

    /// the face letter that stands for one of the game's buttons now, none when it isn't one
    fn letter(self, meant: Meant) -> Option<u32> {
        if self.letters & pad::PROMPT_SET == 0 {
            return None;
        }
        if self.type_a && self.letters & pad::PROMPT_LAYOUT != 0 {
            return Some(if meant.action { A } else { meant.button }).filter(|&letter| face_cell(letter).is_some());
        }
        const TABLE: [u32; 6] = [A, B, X, Y, L, R];
        let at = TABLE.iter().position(|&button| button == meant.button)?;
        TABLE.get((self.letters >> (4 * at) & 0xF) as usize).copied().filter(|&letter| face_cell(letter).is_some())
    }
}

/// on the controller: the letter to draw in place of the one the game draws, when that isn't the
/// answer's now: the item panel's fixed letter, or an icon asked before the controller changed
fn swapped(shown: u32, icon: u32, action: u32, now: Now) -> Option<u32> {
    let meant = meant(shown, icon, action);
    let known = icon & ICON_SET != 0 && shown_of(icon) == shown || action & ICON_SET != 0 && meant.action;
    face_cell(shown)?;
    now.letter(meant).filter(|&letter| known && letter != shown)
}

/// the sign of the controller's button that answers, where the player's own table says it and not the letters above:
/// TYPE A's Action, its Aim for the bomb's Place, and a console button of the other types on one the game has no letter for
fn moved(meant: Meant, now: Now, of: impl Fn(Slot) -> Option<Mark>) -> Option<Mark> {
    if now.letters & pad::PROMPT_SET == 0 {
        return None;
    }
    if now.type_a && now.letters & pad::PROMPT_LAYOUT != 0 {
        // R places the bomb in hand, with the Aim button; a grab's letters, L and R too, are the pad's own
        return match (meant.action, now.bomb && meant.button == R) {
            (true, _) => of(Slot::A(Act::Action)),
            (_, true) => of(Slot::A(Act::Aim)),
            _ => None,
        };
    }
    const FACES: [u32; 6] = [A, B, X, Y, L, R];
    const DPAD: [u32; 4] = [UP, RIGHT, DOWN, LEFT];
    let place = |table: &[u32]| table.iter().position(|&button| button == meant.button);
    let shown = place(&FACES).map(|at| now.letters >> (4 * at)).or_else(|| place(&DPAD).map(|at| now.dpad >> (4 * at)))?;
    if shown & 0xF != pad::PROMPT_KEEP {
        return None;
    }
    of(Slot::Pad(console_name(meant.button)?))
}

/// the face button a sign is, the PS5's as Xbox's
fn face_of(mark: &Mark) -> Option<u32> {
    match mark {
        Mark::Letter(letter) => "ABXY".find(*letter).map(|at| [A, B, X, Y][at]),
        Mark::Shape(shape) => [A, B, X, Y].get(*shape).copied(),
        _ => None,
    }
}

/// what goes in the icon's place for one the game's disc has no letter for
fn pad_sign(mark: Mark) -> Sign {
    match mark {
        // in the prompts' colours, as a key
        Mark::Shoulder(name) => Sign::Key(name.to_owned()),
        mark => Sign::Mark(mark, PAD_MARK),
    }
}

/// the place in labels::Look::Sign of the PS5's shape for a letter
fn shape(letter: u32) -> Option<usize> {
    [A, B, X, Y].iter().position(|&other| other == letter)
}

/// which background a draw is, and the height of its body on the upright screen at the size
/// the face buttons' disc is 90 px (its whole draw, glow and all, 32 units high: the disc is 20)
fn background(seen: &Seen) -> Option<f32> {
    let holds = |cell: [f32; 4]| inside(seen.uv, cell);
    if holds(ROUND) {
        Some(32.0)
    } else if holds(SQUARE) {
        Some(24.0)
    } else if holds(CROSS) {
        Some(34.0)
    } else {
        None
    }
}

/// the game's button a letter draw shows, by its cell (and for the D-pad's arrows, where on the
/// cross it sits)
fn letter(seen: &Seen, under: &Seen) -> Option<u32> {
    let near = |a: f32, b: f32| (a - b).abs() < 0.004;
    let holds = |cell: [f32; 4]| inside(seen.uv, cell);
    let [u, v, ..] = seen.uv;
    if holds(FACES) && near(v, 0.5332) {
        return [(0.8760, A), (0.9072, B), (0.9385, X), (0.9697, Y)].iter().find(|&&(at, _)| near(u, at)).map(|&(_, button)| button);
    }
    if holds(SHOULDERS) && seen.uv[2] - u > 0.025 {
        return [(0.8760, L), (0.9072, R)].iter().find(|&&(at, _)| near(u, at)).map(|&(_, button)| button);
    }
    if holds(ARROWS) {
        let centre = |rect: [f32; 4]| [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0];
        let ([x, y], [cx, cy]) = (centre(seen.rect), centre(under.rect));
        let (dx, dy) = (x - cx, y - cy);
        return Some(match dx.abs() > dy.abs() {
            true if dx > 0.0 => RIGHT,
            true => LEFT,
            false if dy < 0.0 => UP,
            false => DOWN,
        });
    }
    None
}

/// the console's button, as zakuro's bindings name it
fn console_name(button: u32) -> Option<&'static str> {
    Some(match button {
        A => "A",
        B => "B",
        X => "X",
        Y => "Y",
        L => "L",
        R => "R",
        UP => "D-pad up",
        RIGHT => "D-pad right",
        DOWN => "D-pad down",
        LEFT => "D-pad left",
        _ => return None,
    })
}

/// what goes in the icon's place: the Action key (E) for the button it holds (the action, and a grab asking for
/// it: it answers both), otherwise, or w/ that one on nothing, the key bound to the game's button
fn sign(meant: Meant, action_got: u32, action: Bind, bound: impl Fn(&str) -> Option<Bind>) -> Option<Sign> {
    let of = |bind| match bind {
        Bind::Mouse(mouse @ (MouseButton::Left | MouseButton::Right)) => Sign::Mouse(mouse),
        _ => Sign::Key(super::bind_name(bind)),
    };
    let does = meant.action || meant.button == action_got;
    if does && action != Bind::None {
        return Some(of(action));
    }
    let button = console_name(if meant.action { action_got } else { meant.button })?;
    Some(match bound(button) {
        Some(bind) => of(bind),
        // nothing on it: the game's own letter
        None => Sign::Key(button.trim_start_matches("D-pad ").chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default()),
    })
}

/// once, with the menus' fonts and the game's sheet of buttons: from now on zakuro asks what goes in place of the game's prompt icons and
/// the scope's signs
pub(super) fn start(sheets: impl FnOnce() -> Sheets) {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        prompt_sign::set_sheets(sheets);
        let prompts = Watched {
            width: SHEET.0,
            height: SHEET.1,
            bytes: SHEET.2,
            fingerprint: SHEET.3,
            cells: vec![ROUND, SQUARE, CROSS, FACES, SHOULDERS, ARROWS],
            decide,
        };
        zakuro::texture_watch::watch(vec![prompts, super::scope_signs::watched()]);
    });
}

/// what the game's prompts are to show now
struct Shows {
    keyboard: bool,
    /// the PS5's shapes
    shapes: bool,
    icon: u32,
    action: u32,
    /// the keyboard's Action key (controls.rs)
    action_key: Bind,
    now: Now,
}

/// what's put where the game draws a part of an icon, on the thread that draws
fn decide(seen: &Seen, before: &[Seen], scale: u32) -> Put {
    let shows = Shows {
        keyboard: zakuro::input_scheme() == Scheme::Keyboard,
        shapes: zakuro::pad_kind() == PadKind::Ps5,
        icon: zakuro::frontend_value(SLOT_ICON),
        action: zakuro::frontend_value(SLOT_ACTION),
        action_key: controls::now().own(Own::Action),
        now: Now::read(),
    };
    match chosen(seen, before, &shows, zakuro::console_bind, lessons::sign_of) {
        Chosen::Own => Put::Own,
        Chosen::Nothing => Put::Nothing,
        Chosen::Letter(cell) => Put::Cell(cell),
        Chosen::Sign(sign, place) => picture(&sign, place, zakuro::top_screen_width(), scale),
    }
}

/// where a sign goes: the middle, the icon's size against 90 px at 1080p, how much it shows
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub middle: [f32; 2],
    pub size: f32,
    pub alpha: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Chosen {
    /// the game's own
    Own,
    Nothing,
    /// another letter of its sheet
    Letter([f32; 4]),
    Sign(Sign, Place),
}

fn chosen(seen: &Seen, before: &[Seen], shows: &Shows, bound: impl Fn(&str) -> Option<Bind>, of: impl Fn(Slot) -> Option<Mark>) -> Chosen {
    let action_got = if shows.action & ICON_SET != 0 { shows.action & 0xFFFF } else { Y };
    // a controller's button with no letter on the game's disc: a sign of ours, without the disc
    let other = |meant: Meant| moved(meant, shows.now, &of).filter(|mark| !shows.keyboard && face_of(mark).is_none());
    if background(seen).is_some() {
        // the body, the glow, and the body once more after the letter: all or none, also when the
        // device changes between them
        let first = before.iter().find(|first| first.rect == seen.rect && background(first).is_some());
        // the letter comes after: a letter prompt's where one with this disc is up, the bomb's R (its icon is asked
        // long before), else the action's
        let square = inside(seen.uv, SQUARE);
        let asks = if shows.icon & ICON_SET != 0 && square == matches!(shown_of(shows.icon), L | R) {
            Meant { button: shows.icon & 0xFFFF, action: false }
        } else if square && shows.now.bomb {
            Meant { button: R, action: false }
        } else {
            Meant { button: action_got, action: true }
        };
        return if first.map_or_else(|| shows.keyboard || other(asks).is_some(), |first| first.hidden) { Chosen::Nothing } else { Chosen::Own };
    }
    let [x, y] = [(seen.rect[0] + seen.rect[2]) / 2.0, (seen.rect[1] + seen.rect[3]) / 2.0];
    let holds = |under: &&Seen| background(under).is_some() && x >= under.rect[0] && x <= under.rect[2] && y >= under.rect[1] && y <= under.rect[3];
    let Some(under) = before.iter().rev().find(holds) else { return Chosen::Own };
    let place = |alpha: f32| Place {
        middle: [(under.rect[0] + under.rect[2]) / 2.0, (under.rect[1] + under.rect[3]) / 2.0],
        size: (under.rect[3] - under.rect[1]) / background(under).unwrap_or(32.0),
        alpha: alpha.clamp(0.0, 1.0),
    };
    let shown = letter(seen, under);
    if under.hidden {
        // the keyboard's key, in place of the first part of an arrow or a letter
        let sign = shown.map(|shown| meant(shown, shows.icon, shows.action)).and_then(|meant| other(meant).map(pad_sign).or_else(|| sign(meant, action_got, shows.action_key, bound)).map(|sign| (sign, meant)));
        return sign.map_or(Chosen::Nothing, |(sign, meant)| {
            let own = place(under.alpha);
            let size = match &sign {
                Sign::Mark(..) => own.size * PAD_MARK_SIZE,
                sign if meant.action => own.size * prompt_sign::key_fit(sign, ACTION_KEY),
                _ => own.size,
            };
            Chosen::Sign(sign, Place { size, ..own })
        });
    }
    // the controller's letter
    let Some(shown) = shown else { return Chosen::Own };
    let asked = meant(shown, shows.icon, shows.action);
    let face = moved(asked, shows.now, &of).filter(|_| shows.action & ICON_SET != 0 || !asked.action).and_then(|mark| face_of(&mark));
    let swapped = face.map_or_else(|| swapped(shown, shows.icon, shows.action, shows.now), |face| Some(face).filter(|&face| face != shown));
    if swapped.is_none() && face_cell(shown).is_none() {
        return Chosen::Own;
    }
    if shows.shapes {
        if let Some(shape) = shape(swapped.unwrap_or(shown)) {
            return Chosen::Sign(Sign::Shape(shape), place(seen.alpha));
        }
    }
    swapped.and_then(face_cell).map_or(Chosen::Own, Chosen::Letter)
}

/// a sign as zakuro puts it, on a top screen `width` wide (the game draws it 400 wide, whatever the
/// shape) with `scale` pixels to each of the console's
pub(super) fn picture(sign: &Sign, place: Place, width: f32, scale: u32) -> Put {
    // 1080p units to each of the game's, across and down
    let units = [width / 400.0 * 4.5, 4.5];
    let Some(drawn) = prompt_sign::drawn(sign, units.map(|unit| scale as f32 / unit)) else { return Put::Own };
    let half: [f32; 2] = std::array::from_fn(|i| drawn.size[i] * place.size / 2.0 / units[i]);
    let [x, y] = place.middle;
    Put::Picture(Picture { width: drawn.width, height: drawn.height, texels: drawn.texels, rect: [x - half[0], y - half[1], x + half[0], y + half[1]], alpha: place.alpha })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(rect: [f32; 4], uv: [f32; 4]) -> Seen {
        Seen { rect, uv, alpha: 1.0, hidden: false }
    }

    #[test]
    fn the_letters_and_arrows_are_told_apart() {
        let disc = seen([185.0, 156.0, 215.0, 188.0], [0.7275, 0.5957, 0.7881, 0.7168]);
        assert_eq!(background(&disc), Some(32.0));
        assert_eq!(letter(&seen([192.5, 162.0, 207.5, 182.0], [0.9072, 0.5332, 0.9365, 0.6074]), &disc), Some(B));
        assert_eq!(letter(&seen([192.5, 162.0, 207.5, 182.0], [0.9697, 0.5332, 0.9990, 0.6074]), &disc), Some(Y));
        let cross = seen([184.0, 155.0, 216.0, 189.0], [0.7432, 0.4629, 0.8076, 0.5918]);
        assert_eq!(background(&cross), Some(34.0));
        assert_eq!(letter(&seen([195.3, 157.0, 204.7, 167.0], [0.9385, 0.4941, 0.9561, 0.5293]), &cross), Some(UP));
        assert_eq!(letter(&seen([195.3, 177.0, 204.7, 187.0], [0.9385, 0.4902, 0.9561, 0.5332]), &cross), Some(DOWN));
        assert_eq!(letter(&seen([204.7, 167.0, 214.1, 177.0], [0.9385, 0.4551, 0.9561, 0.4902]), &cross), Some(RIGHT));
        assert_eq!(letter(&seen([185.9, 167.0, 195.3, 177.0], [0.9365, 0.4551, 0.9580, 0.4902]), &cross), Some(LEFT));
        assert_eq!(letter(&seen([192.5, 162.0, 207.5, 182.0], [0.8760, 0.4551, 0.9053, 0.5293]), &cross), Some(L));
    }

    const SET: u32 = ICON_SET;
    /// a slot as keyboard.c sets it
    fn slot(got: u32, shows: u32) -> u32 {
        SET | got | (shows >> 4) << 16
    }

    #[test]
    fn the_key_is_the_one_bound_to_what_the_game_asked() {
        let keys = |name: &str| -> Option<Bind> {
            Some(match name {
                "A" => Bind::Key(zakuro::KeyCode::KeyQ),
                "B" => Bind::Key(zakuro::KeyCode::KeyR),
                "X" => Bind::Key(zakuro::KeyCode::KeyT),
                "Y" => Bind::Mouse(MouseButton::Left),
                "L" => Bind::Key(zakuro::KeyCode::ShiftLeft),
                "R" => Bind::Mouse(MouseButton::Right),
                "D-pad up" => Bind::Key(zakuro::KeyCode::Digit1),
                _ => return None,
            })
        };
        let key = |name: &str| Some(Sign::Key(name.into()));
        let part = |shown, icon, action| {
            let action_got = if action & SET != 0 { action & 0xFFFF } else { Y };
            sign(meant(shown, icon, action), action_got, Bind::Key(zakuro::KeyCode::KeyE), keys)
        };
        // TYPE A's layout: the action icon shows A, a grab's B its own B
        let action_a = slot(Y, A);
        assert_eq!(part(A, 0, action_a), key("E"));
        assert_eq!(part(B, slot(B, B), action_a), key("R"));
        // a grab's A and the action both show A: the grab's
        assert_eq!(part(A, slot(A, A), action_a), key("Q"));
        // a grab's Y: E answers it as well as the left button
        assert_eq!(part(Y, slot(Y, Y), action_a), key("E"));
        // the item panel's fixed Y
        assert_eq!(part(Y, 0, action_a), key("E"));
        // TYPE B: the game's B shows A; the action shows X while a grab is up (R stays, not Q)
        let action_x = slot(Y, X);
        assert_eq!(part(A, slot(B, A), action_x), key("R"));
        assert_eq!(part(X, slot(B, A), action_x), key("E"));
        assert_eq!(part(Y, slot(B, A), action_x), key("E"));
        // TYPE C: the action is R, E holds it
        let action_r = slot(R, R);
        assert_eq!(part(L, slot(L, L), action_r), key("Shift"));
        assert_eq!(part(UP, slot(UP, UP), action_r), key("1"));
        assert_eq!(part(R, 0, action_r), key("E"));
        // a grab asking for X shows the X bound key, with nothing asked yet the game's letters
        assert_eq!(part(X, 0, 0), key("T"));
        assert_eq!(part(Y, 0, 0), key("E"));
        // nothing bound: the game's letter
        assert_eq!(part(DOWN, slot(DOWN, DOWN), action_r), key("D"));
        // the Action key moved, and on nothing: the game's own, the shoot button
        let moved = |action| sign(meant(A, 0, action_a), Y, action, keys);
        assert_eq!(moved(Bind::Key(zakuro::KeyCode::Space)), key("Space"));
        assert_eq!(moved(Bind::None), Some(Sign::Mouse(MouseButton::Left)));
    }

    #[test]
    fn a_letter_is_swapped_only_where_another_answers_now() {
        let now = |kind, layout| Now { letters: pad::prompt_letters(|_| None, layout, kind).0, dpad: 0x9876, type_a: layout, bomb: false };
        let xbox_a = now(PadKind::Xbox, true);
        // TYPE A layout: the action shows A, the panel's Y becomes A
        assert_eq!(swapped(Y, 0, slot(Y, A), xbox_a), Some(A));
        assert_eq!(swapped(A, 0, slot(Y, A), xbox_a), None);
        // a grab asking for Y is up: its Y stays
        assert_eq!(swapped(Y, slot(Y, Y), slot(Y, A), xbox_a), None);
        // never asked
        assert_eq!(swapped(Y, 0, 0, xbox_a), None);
        // TYPE A's grabs show their own letter on every controller
        for kind in [PadKind::Xbox, PadKind::Ps5, PadKind::Switch, PadKind::Deck] {
            for button in [A, B, X, Y] {
                assert_eq!(swapped(button, slot(button, button), 0, now(kind, true)), None, "{kind:?}");
            }
        }
        let (xbox, switch) = (now(PadKind::Xbox, false), now(PadKind::Switch, false));
        // TYPE B: the game's B is Xbox A, and the Switch's B; asked on one, shown on the other
        assert_eq!(swapped(A, slot(B, A), 0, xbox), None);
        assert_eq!(swapped(A, slot(B, A), 0, switch), Some(B));
        assert_eq!(swapped(B, slot(B, B), 0, switch), None);
        assert_eq!(swapped(B, slot(B, B), 0, xbox), Some(A));
        // the action, X on Xbox and Y on the Switch, whose panel letter is right as it is
        assert_eq!(swapped(X, 0, slot(Y, X), switch), Some(Y));
        assert_eq!(swapped(Y, 0, slot(Y, Y), switch), None);
        assert_eq!(swapped(Y, 0, slot(Y, X), xbox), Some(X));
        // TYPE C's L and R stay the game's own
        assert_eq!(swapped(R, 0, slot(R, R), switch), None);
        assert_eq!(swapped(L, slot(L, L), slot(R, R), xbox), None);
    }

    fn shows(keyboard: bool, shapes: bool) -> Shows {
        Shows { keyboard, shapes, icon: 0, action: slot(Y, A), action_key: Bind::Key(zakuro::KeyCode::KeyE), now: Now { letters: pad::prompt_letters(|_| None, true, PadKind::Xbox).0, dpad: 0x9876, type_a: true, bomb: false } }
    }

    /// TYPE A as it comes
    fn plain(slot: Slot) -> Option<Mark> {
        (slot == Slot::A(Act::Action)).then_some(Mark::Letter('A'))
    }

    /// an icon's draws in turn, the device as it is at each
    fn icon(devices: [&Shows; 3], letter: [f32; 4]) -> [Chosen; 3] {
        icon_of(devices, letter, plain)
    }

    fn icon_of([first, second, third]: [&Shows; 3], letter: [f32; 4], of: fn(Slot) -> Option<Mark>) -> [Chosen; 3] {
        let disc = seen([20.0, 200.0, 52.0, 232.0], [0.7275, 0.5957, 0.7881, 0.7168]);
        let glow = seen(disc.rect, [0.7900, 0.5957, 0.8506, 0.7168]);
        let draws = [(disc, first), (glow, second), (seen([28.0, 206.0, 44.0, 226.0], letter), third), (disc, third)];
        let mut before = Vec::new();
        let puts = draws.map(|(draw, shows)| {
            let put = chosen(&draw, &before, shows, |_| None, of);
            before.push(Seen { hidden: put != Chosen::Own, ..draw });
            put
        });
        let [first, second, letter, last] = puts;
        assert_eq!(first, last);
        [first, second, letter]
    }

    #[test]
    fn a_key_or_a_letter_never_both_nor_neither() {
        let (keys, pad, ps5) = (shows(true, false), shows(false, false), shows(false, true));
        let y = face_cell(Y).unwrap();
        let place = Place { middle: [36.0, 216.0], size: 1.0, alpha: 1.0 };
        let key = Chosen::Sign(Sign::Key("E".into()), place);
        let letter = Chosen::Letter(face_cell(A).unwrap());
        assert_eq!(icon([&keys, &keys, &keys], y), [Chosen::Nothing, Chosen::Nothing, key.clone()]);
        assert_eq!(icon([&pad, &pad, &pad], y), [Chosen::Own, Chosen::Own, letter.clone()]);
        assert_eq!(icon([&ps5, &ps5, &ps5], y), [Chosen::Own, Chosen::Own, Chosen::Sign(Sign::Shape(0), place)]);
        // the letter that's right already is the game's
        assert_eq!(icon([&pad, &pad, &pad], face_cell(A).unwrap())[2], Chosen::Own);
        // the device changes in the middle of an icon: as its first draw had it
        for devices in [[&keys, &pad, &pad], [&keys, &keys, &pad]] {
            assert_eq!(icon(devices, y), [Chosen::Nothing, Chosen::Nothing, key.clone()]);
        }
        for devices in [[&pad, &keys, &keys], [&pad, &pad, &keys]] {
            assert_eq!(icon(devices, y), [Chosen::Own, Chosen::Own, letter.clone()]);
        }
    }

    /// the disc and the letter of the bomb's Place
    fn place_it_draws(shows: &Shows, letter: [f32; 4], of: &dyn Fn(Slot) -> Option<Mark>) -> [Chosen; 2] {
        let shows = Shows { now: Now { bomb: true, ..shows.now }, icon: shows.icon, ..self::shows(shows.keyboard, shows.shapes) };
        let disc = seen([20.0, 204.0, 52.0, 228.0], [0.7275, 0.7207, 0.7881, 0.8105]);
        let first = chosen(&disc, &[], &shows, |_| None, of);
        let before = [Seen { hidden: first != Chosen::Own, ..disc }];
        let second = chosen(&seen([28.0, 206.0, 44.0, 226.0], letter), &before, &shows, |_| None, of);
        [first, second]
    }

    #[test]
    fn the_prompt_shows_the_button_the_action_was_moved_to() {
        let (pad, ps5, keys) = (shows(false, false), shows(false, true), shows(true, false));
        let (a, y) = (face_cell(A).unwrap(), face_cell(Y).unwrap());
        let place = Place { middle: [36.0, 216.0], size: 1.0, alpha: 1.0 };
        let all = |shows| [shows; 3];
        // another face button, also in the item panel, whose letter is always Y
        for letter in [a, y] {
            assert_eq!(icon_of(all(&pad), letter, |_| Some(Mark::Letter('B'))), [Chosen::Own, Chosen::Own, Chosen::Letter(face_cell(B).unwrap())]);
            assert_eq!(icon_of(all(&ps5), letter, |_| Some(Mark::Shape(1)))[2], Chosen::Sign(Sign::Shape(1), place));
            assert_eq!(icon_of(all(&pad), letter, |_| Some(Mark::Shoulder("RB"))), [Chosen::Nothing, Chosen::Nothing, Chosen::Sign(Sign::Key("RB".into()), place)]);
            assert_eq!(icon_of(all(&pad), letter, |_| Some(Mark::Click('R')))[2], Chosen::Sign(Sign::Mark(Mark::Click('R'), PAD_MARK), Place { size: PAD_MARK_SIZE, ..place }));
            assert_eq!(icon_of(all(&keys), letter, |_| Some(Mark::Shoulder("RB")))[2], Chosen::Sign(Sign::Key("E".into()), place));
        }
        assert_eq!(icon_of(all(&pad), y, |_| Some(Mark::Letter('Y')))[2], Chosen::Own);
        // a grab's letter is the one to press, wherever the action is
        let grab = Shows { icon: slot(A, A), ..shows(false, false) };
        assert_eq!(icon_of(all(&grab), a, |_| Some(Mark::Shoulder("RB"))), [const { Chosen::Own }; 3]);
        // the bomb's Place, R: the Aim button, on LT or moved to a letter; without a bomb R is a grab's
        let r = [0.9072, 0.4629, 0.9365, 0.5300];
        assert_eq!(letter(&seen([28.0, 206.0, 44.0, 226.0], r), &seen([20.0, 200.0, 52.0, 232.0], SQUARE)), Some(R));
        let aim = |mark: Option<Mark>| move |slot| if slot == Slot::A(Act::Aim) { mark.clone() } else { None };
        let mut place_it = Shows { icon: slot(R, R), ..shows(false, false) };
        place_it.now.bomb = true;
        assert_eq!(moved(Meant { button: R, action: false }, place_it.now, aim(Some(Mark::Shoulder("LT")))), Some(Mark::Shoulder("LT")));
        let put = |of: &dyn Fn(Slot) -> Option<Mark>, icon| {
            place_it_draws(&Shows { icon, ..shows(false, false) }, r, of)
        };
        for icon in [slot(R, R), 0] {
            assert_eq!(put(&aim(Some(Mark::Shoulder("LT"))), icon), [Chosen::Nothing, Chosen::Sign(Sign::Key("LT".into()), place)]);
            assert_eq!(put(&aim(None), icon), [const { Chosen::Own }; 2]);
        }
        place_it.now.bomb = false;
        assert_eq!(moved(Meant { button: R, action: false }, place_it.now, aim(Some(Mark::Shoulder("LT")))), None);
        // TYPE B: a console button on a trigger, which the game has no letter for
        let mut type_b = shows(false, false);
        type_b.action = slot(Y, Y);
        type_b.now = Now { letters: pad::PROMPT_SET | 0x54_F301, dpad: 0x9876, type_a: false, bomb: false };
        let on = |slot| (slot == Slot::Pad("Y")).then_some(Mark::Shoulder("LT"));
        assert_eq!(icon_of(all(&type_b), y, on)[2], Chosen::Sign(Sign::Key("LT".into()), place));
        let grab = Shows { icon: slot(B, A), ..type_b };
        assert_eq!(icon_of(all(&grab), a, on), [const { Chosen::Own }; 3]);
    }

    #[test]
    fn a_letter_with_no_disc_stays_the_games() {
        assert_eq!(chosen(&seen([0.0, 0.0, 16.0, 20.0], face_cell(Y).unwrap()), &[], &shows(true, false), |_| None, plain), Chosen::Own);
    }

    #[test]
    fn a_sign_keeps_its_shape_on_a_wide_screen() {
        let place = Place { middle: [100.0, 200.0], size: 1.0, alpha: 0.5 };
        for width in [400.0, 384.0, 1280.0 / 3.0, 560.0] {
            for scale in [1, 4, 8] {
                let Put::Picture(picture) = picture(&Sign::Shape(0), place, width, scale) else { panic!("no picture") };
                let [left, top, right, bottom] = picture.rect;
                let (across, down) = ((right - left) * width / 400.0, bottom - top);
                assert!((across - down).abs() < 0.01, "{across} x {down} on {width}");
                assert!(((left + right) / 2.0 - 100.0).abs() < 0.01 && picture.alpha == 0.5);
                assert_eq!(picture.texels.len(), (picture.width * picture.height) as usize);
                // sharp: more than a texel to each pixel
                assert!((1.3..2.1).contains(&(picture.height as f32 / (down * scale as f32))));
            }
        }
    }
}
