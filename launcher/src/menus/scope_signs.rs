//! The sniper scope's zoom signs, for the device used last (docs/DESIGN-CONTROLS.md "The mouse wheel
//! and the sniper scope"; mock 23; the user, 2026-12-25: "Approve the single mouse sign and the D-pad
//! zoom").
//!
//! The game draws them at the scope's left between two arrows, from its sheet of buttons: X and A, or
//! in TYPE C the D-pad's cross. overrides/scope.c tells it which of the two goes with the device: the
//! cross where the D-pad zooms on the controller, X and A for the rest. As each is drawn zakuro asks here
//! what goes there (zakuro::texture_watch, as prompt_keys.rs): with the keyboard and mouse one mouse, its
//! wheel lit, over both discs' places; on the controller the letters printed on the buttons that zoom, from
//! the game's own sheet, and the PS5's shapes drawn on its disc. So the pause and the fades cover
//! them as they do the game's, and there's no picture of the game's X and A but where they are right.
//!
//! The same for the two signs in the instructor's line about it, mission 3-1's "Use (A) and (X) with the rifle at the ready
//! position." (mock 24, version A; the user, 2026-12-25: "Approve mouse sign A"): a small mouse with an arrow for the
//! wheel's way, the D-pad, or the letters. A zooms out and X in, in TYPE C's line the D-pad up in and down out.
//! overrides/lessons.c says while that line is up (SLOT_HINT); the lessons, the other lines with signs, are lessons.rs's.

use std::sync::Mutex;

use zakuro::texture_watch::{inside, Put, Seen, Watched};
use zakuro::{PadKind, Scheme};

use super::lessons::{self, Games};
use super::prompt_keys::{picture, Place};
use super::prompt_sign::{Mark, Sign};
use crate::controls::{Act, Slot};
use crate::pad;

/// the game's sheet of buttons, 128 x 128: its bytes, and its first ones' fingerprint (zakuro)
const SHEET: (u32, u32, usize, u64) = (128, 128, 0x1_0000, 0x53AE_55CF_2B07_DABA);
/// its cells are this wide and high; the first row is A B X Y L R, the second the D-pad: none, up,
/// down, left, right
const CELL: f32 = 18.0 / 128.0;
const A: u32 = 0;
const X: u32 = 2;
/// the D-pad's, columns of the second row
const UP: u32 = 1;
const DOWN: u32 = 2;

/// overrides/lessons.c: the line in the instructor's box: SCOPE_LINE, or a lesson (lessons.rs), 0 any other
const SLOT_HINT: usize = 5;
const SCOPE_LINE: u32 = 1;

/// the signs in the lessons, by their column and row
const LESSONS: [((u32, u32), Games); 9] = [
    ((A, 0), Games::Face(0)),
    ((1, 0), Games::Face(1)),
    ((X, 0), Games::Face(2)),
    ((3, 0), Games::Face(3)),
    ((4, 0), Games::L),
    ((5, 0), Games::R),
    ((3, 1), Games::DpadLeft),
    ((6, 1), Games::DpadUpDown),
    ((0, 2), Games::Pad),
];

/// a cell's texture coordinates, by its column and row from the top
const fn cell(column: u32, row: u32) -> [f32; 4] {
    let (u, v) = (column as f32 * CELL, 1.0 - row as f32 * CELL);
    [u, v - CELL, u + CELL, v]
}

/// where the discs' middles are: across from the screen's middle (the same in each shape, 166 to its left), and
/// down it (180 and 200), in the game's units
const DISC_ACROSS: [f32; 2] = [-180.0, -152.0];
const DISC_DOWN: [f32; 2] = [165.0, 215.0];
/// a disc's height there
const DISC: f32 = 18.0;

/// where the line's signs can be, in any language: from the screen's middle, and down it; and their height there
const HINT_ACROSS: f32 = 150.0;
const HINT_DOWN: [f32; 2] = [185.0, 235.0];
const HINT: f32 = 14.0;
/// what a sign of the player's own button may be wide, in 1080p units
const MARK: f32 = 64.0;
/// half the box
const BOX_ACROSS: f32 = 195.0;

pub(super) fn watched() -> Watched {
    let (width, height, bytes, fingerprint) = SHEET;
    Watched { width, height, bytes, fingerprint, cells: LESSONS.iter().map(|&(at, _)| at).chain([(UP, 1), (DOWN, 1)]).map(|(column, row)| cell(column, row)).collect(), decide }
}

/// what the signs are to show
#[derive(Clone, Debug)]
struct Shows {
    /// the keyboard and mouse were used last
    keyboard: bool,
    /// the controller's D-pad zooms, up and down, in TYPE A: the game is told to draw its cross
    cross: bool,
    /// what zooms in and out on the controller where neither the cross nor a letter of the sheet is right: the player's
    /// own buttons; an outer none where one is
    marks: Option<[Option<Mark>; 2]>,
    type_c: bool,
    /// the PS5's shapes
    shapes: bool,
    /// pad.rs prompt_letters' first value
    letters: u32,
}

impl Shows {
    fn read() -> Shows {
        let letters = zakuro::frontend_value(pad::SLOT_PROMPT_LETTERS);
        // help.rs SLOT_PLACE: the control type in its second byte
        let control = zakuro::frontend_value(63) >> 8 & 0xFF;
        let set = |bits: u32| letters & pad::PROMPT_SET != 0 && letters & bits == bits;
        let layout = control == 0 && set(pad::PROMPT_LAYOUT);
        let (cross, type_c) = (layout && set(pad::PROMPT_CROSS), control == 2);
        // the sheet has no trigger and no stick
        let missing = |at: u32| letters >> (4 * at) & 0xF == pad::PROMPT_KEEP;
        let slots = match control {
            0 if layout => (!cross).then_some([Slot::A(Act::Previous), Slot::A(Act::Next)]),
            2 => (!set(pad::PROMPT_CROSS_C)).then_some([Slot::Pad("D-pad up"), Slot::Pad("D-pad down")]),
            _ => (missing(X) || missing(A)).then_some([Slot::Pad("X"), Slot::Pad("A")]),
        };
        let marks = slots.map(|slots| slots.map(lessons::sign_of));
        Shows { keyboard: zakuro::input_scheme() == Scheme::Keyboard, cross, marks, type_c, shapes: zakuro::pad_kind() == PadKind::Ps5, letters }
    }
}

fn decide(seen: &Seen, before: &[Seen], scale: u32) -> Put {
    // both of a pair in a picture show the same device's, also when it changes between them: the scope's, the line's
    static SHOWS: [Mutex<Option<Shows>>; 2] = [const { Mutex::new(None) }; 2];
    let shows = |pair: usize, first: bool| {
        let mut shows = SHOWS[pair].lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if first {
            *shows = None;
        }
        shows.get_or_insert_with(Shows::read).clone()
    };
    let width = zakuro::top_screen_width();
    let chosen = if let Some(button) = disc(seen, width) {
        let other = before.iter().rev().find(|before| disc(before, width).is_some_and(|other| other != button));
        chosen(seen, button, other, &shows(0, other.is_none()))
    } else if zakuro::frontend_value(SLOT_HINT) > SCOPE_LINE {
        let games = in_the_box(seen, width).then(|| LESSONS.iter().find(|(at, _)| inside(seen.uv, cell(at.0, at.1)))).flatten();
        return games.map_or(Put::Own, |&(_, games)| lessons::decide(seen, zakuro::frontend_value(SLOT_HINT), games, width, scale));
    } else if let Some(sign) = hint(seen, width).filter(|_| zakuro::frontend_value(SLOT_HINT) == SCOPE_LINE) {
        let drawn = |zooms_in: bool| before.iter().any(|before| hint(before, width).is_some_and(|other| other.zooms_in == zooms_in));
        if drawn(sign.zooms_in) {
            return Put::Own; // the line has one of each, this is something else's
        }
        chosen_hint(seen, sign, &shows(1, !drawn(!sign.zooms_in)))
    } else {
        return Put::Own;
    };
    match chosen {
        Chosen::Own => Put::Own,
        Chosen::Nothing => Put::Nothing,
        Chosen::Letter(cell) => Put::Cell(cell),
        Chosen::Sign(sign, place) => picture(&sign, place, width, scale),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Chosen {
    /// the game's own
    Own,
    Nothing,
    /// another button of its sheet
    Letter([f32; 4]),
    Sign(Sign, Place),
}

/// the button of a disc: A or X, at the scope's left, on a top screen `width` wide (drawn 400 wide, whatever it is)
fn disc(seen: &Seen, width: f32) -> Option<u32> {
    let [x, y] = middle(seen);
    let across = (x - 200.0) * width / 400.0;
    let here = across > DISC_ACROSS[0] && across < DISC_ACROSS[1] && y > DISC_DOWN[0] && y < DISC_DOWN[1];
    [A, X].into_iter().find(|&button| here && inside(seen.uv, cell(button, 0)))
}

fn middle(seen: &Seen) -> [f32; 2] {
    [(seen.rect[0] + seen.rect[2]) / 2.0, (seen.rect[1] + seen.rect[3]) / 2.0]
}

/// what goes where a disc is drawn, the picture's other one drawn before it or not yet
fn chosen(seen: &Seen, button: u32, other: Option<&Seen>, shows: &Shows) -> Chosen {
    let size = (seen.rect[3] - seen.rect[1]) / DISC;
    let alpha = seen.alpha.clamp(0.0, 1.0);
    let [x, y] = middle(seen);
    // where the D-pad zooms the game is told to draw its cross, from its next frame on: the mouse stays till then
    if shows.keyboard || shows.cross {
        // one for both, where the second is drawn
        return other.map_or(Chosen::Nothing, |other| Chosen::Sign(Sign::Wheel, Place { middle: [x, (y + middle(other)[1]) / 2.0], size, alpha }));
    }
    if let Some(marks) = &shows.marks {
        return marked(seen, &marks[(button == A) as usize]);
    }
    lettered(seen, (button, 0), button, shows)
}

/// the sign of the player's own button where one of the game's is drawn, at its height
fn marked(seen: &Seen, mark: &Option<Mark>) -> Chosen {
    let place = Place { middle: middle(seen), size: (seen.rect[3] - seen.rect[1]) / HINT, alpha: seen.alpha.clamp(0.0, 1.0) };
    mark.clone().map_or(Chosen::Nothing, |mark| Chosen::Sign(Sign::Mark(mark, MARK), place))
}

/// a sign of the instructor's line: its cell, and which way it zooms
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hint {
    cell: (u32, u32),
    zooms_in: bool,
}

/// a sign in the instructor's box
fn in_the_box(seen: &Seen, width: f32) -> bool {
    let [x, y] = middle(seen);
    ((x - 200.0) * width / 400.0).abs() < BOX_ACROSS && y > HINT_DOWN[0] && y < HINT_DOWN[1]
}

fn hint(seen: &Seen, width: f32) -> Option<Hint> {
    let [x, y] = middle(seen);
    let here = ((x - 200.0) * width / 400.0).abs() < HINT_ACROSS && y > HINT_DOWN[0] && y < HINT_DOWN[1];
    [((A, 0), false), ((X, 0), true), ((DOWN, 1), false), ((UP, 1), true)]
        .into_iter()
        .find(|&((column, row), _)| here && inside(seen.uv, cell(column, row)))
        .map(|(cell, zooms_in)| Hint { cell, zooms_in })
}

fn chosen_hint(seen: &Seen, sign: Hint, shows: &Shows) -> Chosen {
    if shows.keyboard {
        let size = (seen.rect[3] - seen.rect[1]) / HINT;
        return Chosen::Sign(Sign::Turn { up: sign.zooms_in }, Place { middle: middle(seen), size, alpha: seen.alpha.clamp(0.0, 1.0) });
    }
    if let Some(marks) = &shows.marks {
        return marked(seen, &marks[!sign.zooms_in as usize]);
    }
    if shows.cross || shows.type_c {
        return other_cell(seen, sign.cell, (if sign.zooms_in { UP } else { DOWN }, 1));
    }
    lettered(seen, sign.cell, if sign.zooms_in { X } else { A }, shows)
}

/// the game's own when it's the cell drawn already
fn other_cell(seen: &Seen, from: (u32, u32), to: (u32, u32)) -> Chosen {
    if from == to {
        return Chosen::Own;
    }
    let (across, down) = ((to.0 as f32 - from.0 as f32) * CELL, (to.1 as f32 - from.1 as f32) * CELL);
    let [u, v, u2, v2] = seen.uv;
    Chosen::Letter([u + across, v - down, u2 + across, v2 - down])
}

/// the controller's own letter for the game's A or X, where the sheet's `from` is drawn
fn lettered(seen: &Seen, from: (u32, u32), button: u32, shows: &Shows) -> Chosen {
    if shows.letters & pad::PROMPT_SET == 0 {
        return Chosen::Own;
    }
    let shown = shows.letters >> (4 * button) & 0xF;
    if shows.shapes && shown < 4 {
        let size = (seen.rect[3] - seen.rect[1]) / DISC;
        return Chosen::Sign(Sign::Disc(shown as usize), Place { middle: middle(seen), size, alpha: seen.alpha.clamp(0.0, 1.0) });
    }
    let to = match shown {
        0..=5 => (shown, 0),
        6 => (UP, 1),
        7 => (4, 1),
        8 => (DOWN, 1),
        9 => (3, 1),
        // a trigger or a stick, which the sheet hasn't
        _ => return Chosen::Own,
    };
    other_cell(seen, from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(button: u32, y: f32) -> Seen {
        Seen { rect: [36.0, y - 9.0, 53.0, y + 9.0], uv: cell(button, 0), alpha: 1.0, hidden: false }
    }

    fn shows(kind: PadKind, bound: impl Fn(&str) -> Option<String>) -> Shows {
        Shows { keyboard: false, cross: false, marks: None, type_c: false, shapes: kind == PadKind::Ps5, letters: pad::prompt_letters(bound, false, kind).0 }
    }

    #[test]
    fn the_mouse_takes_both_discs_places() {
        let (x, a) = (seen(X, 180.0), seen(A, 200.0));
        let shows = Shows { keyboard: true, cross: false, marks: None, type_c: false, shapes: true, letters: 0 };
        assert_eq!(chosen(&x, X, None, &shows), Chosen::Nothing);
        assert_eq!(chosen(&a, A, Some(&x), &shows), Chosen::Sign(Sign::Wheel, Place { middle: [44.5, 190.0], size: 1.0, alpha: 1.0 }));
    }

    #[test]
    fn a_controller_has_the_letters_of_its_buttons() {
        let of = |kind| [X, A].map(|button| chosen(&seen(button, 180.0), button, None, &shows(kind, |_| None)));
        for kind in [PadKind::Xbox, PadKind::Deck] {
            assert_eq!(of(kind), [Chosen::Letter(cell(3, 0)), Chosen::Letter(cell(1, 0))], "Y and B, {kind:?}");
        }
        assert_eq!(of(PadKind::Switch), [Chosen::Own, Chosen::Own], "X and A as the game's");
        let shape = |shape| Chosen::Sign(Sign::Disc(shape), Place { middle: [44.5, 180.0], size: 1.0, alpha: 1.0 });
        assert_eq!(of(PadKind::Ps5), [shape(3), shape(1)], "triangle and circle");
        // moved: to the D-pad's left, and to a trigger
        let moved = shows(PadKind::Xbox, |name| Some(if name == "X" { "DPadLeft" } else { "RightTrigger2" }.to_owned()));
        assert_eq!(chosen(&seen(X, 180.0), X, None, &moved), Chosen::Letter(cell(3, 1)));
        assert_eq!(chosen(&seen(A, 200.0), A, None, &moved), Chosen::Own);
        // which has a sign of ours then (Shows::read)
        let marked = Shows { marks: Some([None, Some(Mark::Shoulder("RT"))]), ..moved };
        assert_eq!(chosen(&seen(X, 180.0), X, None, &marked), Chosen::Nothing);
        assert!(matches!(chosen(&seen(A, 200.0), A, None, &marked), Chosen::Sign(Sign::Mark(Mark::Shoulder("RT"), _), _)));
    }

    /// a sign of the instructor's line, at a 1080p place across
    fn line(cell_at: (u32, u32), across: f32) -> Seen {
        let x = across / 4.8;
        Seen { rect: [x - 6.5625, 196.0, x + 6.5625, 210.0], uv: cell(cell_at.0, cell_at.1), alpha: 1.0, hidden: false }
    }

    #[test]
    fn the_lines_signs_follow_the_device() {
        let wide = 1280.0 / 3.0;
        let of = |cells: [(u32, u32); 2], shows: Shows| cells.map(|at| (at, line(at, 620.0))).map(|(_, seen)| chosen_hint(&seen, hint(&seen, wide).unwrap(), &shows));
        let (buttons, dpad) = ([(A, 0), (X, 0)], [(UP, 1), (DOWN, 1)]);
        let xbox = shows(PadKind::Xbox, |_| None);
        // A zooms out and X in, in TYPE C's line up in and down out
        let turn = |up| Chosen::Sign(Sign::Turn { up }, Place { middle: [620.0 / 4.8, 203.0], size: 1.0, alpha: 1.0 });
        assert_eq!(of(buttons, Shows { keyboard: true, ..xbox.clone() }), [turn(false), turn(true)]);
        assert_eq!(of(dpad, Shows { keyboard: true, type_c: true, ..xbox.clone() }), [turn(true), turn(false)]);
        let near = |chosen: &Chosen, at: (u32, u32)| matches!(chosen, Chosen::Letter(uv) if uv.iter().zip(cell(at.0, at.1)).all(|(a, b)| (a - b).abs() < 1e-5));
        let layout = of(buttons, Shows { cross: true, ..xbox.clone() });
        assert!(near(&layout[0], (DOWN, 1)) && near(&layout[1], (UP, 1)), "{layout:?}");
        assert_eq!(of(dpad, Shows { type_c: true, ..xbox.clone() }), [Chosen::Own, Chosen::Own]);
        let letters = of(buttons, xbox.clone());
        assert!(near(&letters[0], (1, 0)) && near(&letters[1], (3, 0)), "B and Y, {letters:?}");
        assert_eq!(of(buttons, shows(PadKind::Switch, |_| None)), [Chosen::Own, Chosen::Own]);
        let ps5 = of(buttons, shows(PadKind::Ps5, |_| None));
        assert!(matches!(ps5[0], Chosen::Sign(Sign::Disc(1), _)) && matches!(ps5[1], Chosen::Sign(Sign::Disc(3), _)), "circle and triangle, {ps5:?}");
    }

    #[test]
    fn the_scopes_and_the_lines_signs_are_told_apart() {
        for width in [400.0, 1280.0 / 3.0, 560.0] {
            // drawn as far from the middle in each shape
            let at = |across: f32| 200.0 + across * 400.0 / width;
            let scopes = |y: f32| Seen { rect: [at(-166.0) - 7.0, y - 9.0, at(-166.0) + 7.0, y + 9.0], ..seen(A, 200.0) };
            assert!(disc(&scopes(200.0), width).is_some() && hint(&scopes(200.0), width).is_none());
            let lines = Seen { rect: [at(-92.0) - 6.0, 205.0, at(-92.0) + 6.0, 219.0], ..seen(A, 200.0) };
            assert!(disc(&lines, width).is_none() && hint(&lines, width).is_some());
        }
    }

    #[test]
    fn only_the_discs_at_the_scopes_left_count() {
        let wide = 1280.0 / 3.0;
        assert_eq!(disc(&seen(X, 180.0), wide), Some(X));
        assert_eq!(disc(&seen(1, 180.0), wide), None);
        // 21:9 and the console's own shape
        assert_eq!(disc(&Seen { rect: [75.0, 191.0, 88.0, 209.0], ..seen(A, 200.0) }, 560.0), Some(A));
        assert_eq!(disc(&Seen { rect: [25.0, 191.0, 43.0, 209.0], ..seen(A, 200.0) }, 400.0), Some(A));
        // a message's icon
        assert_eq!(disc(&Seen { rect: [190.0, 200.0, 206.0, 216.0], ..seen(A, 200.0) }, wide), None);
    }
}
