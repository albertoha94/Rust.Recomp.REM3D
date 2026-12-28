//! The instructor's lessons with the port's own words and signs (mock 26, screenshots/mock/m7/26_lessons_medal.html;
//! docs/DESIGN-CONTROLS.md "The instructor's lessons"). The game's name 3DS buttons and the touch screen.
//!
//! overrides/lessons.c says which line is in the instructor's box (scope_signs.rs SLOT_HINT). In an English game
//! it gives the box one sign of the game's sheet of buttons in place of the line; as that's drawn zakuro asks here
//! (zakuro::texture_watch, through scope_signs.rs) and gets the whole line as one picture, our words and signs, so it is
//! in the box's place in the game's order: the pause, the fades and what else comes over the box cover it. In another
//! language the game's words stay, and each of its signs becomes ours.
//!
//! A line names what to do, not a button: which one that is comes from the device used last, the control type and the
//! player's bindings, asked each time it's drawn, so a line follows them while it is up.

use zakuro::texture_watch::{Put, Seen};
use zakuro::{Bind, MouseButton, PadKind, Scheme};

use super::options::type_a_pad;
use super::prompt_keys::{picture, Place};
use super::prompt_sign::{Line, Lit, Mark, Piece, Sign, Way};
use crate::controls::{self, Act, Far, On, Own, Slot};
use crate::labels;

/// overrides/lessons.c: the game's text is English, on top of the line's number
pub(super) const ENGLISH: u32 = 1 << 16;

/// the longest row the game's own lines have, 46 letters; a longer one of ours is drawn smaller
const ROW: f32 = 1656.0;
/// a sign of the game's, in 1080p units: what one of ours in its place may be wide, and its height in the console's pixels
const GAMES_SIGN: f32 = 64.0;
const GAMES_HEIGHT: f32 = 14.0;

/// the device, the control type and what's bound
pub(super) struct Who<'a> {
    pub keyboard: bool,
    /// 0-3, TYPE A-D
    pub control: u8,
    /// TYPE A's controller layout of the port (pad.rs) is on
    pub layout: bool,
    /// the aim button is pressed once, not held (CAMERA AND AIM)
    pub toggle: bool,
    pub kind: PadKind,
    /// the sign of the key or mouse button a console button is on
    pub key: &'a dyn Fn(&str) -> Option<Mark>,
    /// the place of the controller button it's on ("A", "LB", "D-pad up"), by the Xbox controller's name
    pub pad: &'a dyn Fn(&str) -> Option<&'static str>,
    /// the sign of what one of the port's own controls is on (controls.rs)
    pub own: &'a dyn Fn(Slot) -> Option<Mark>,
}

/// what goes where the game draws a sign of a lesson: `line` is overrides/lessons.c's
pub(super) fn decide(seen: &Seen, line_now: u32, games: Games, width: f32, scale: u32) -> Put {
    let who = Who {
        keyboard: zakuro::input_scheme() == Scheme::Keyboard,
        // help.rs SLOT_PLACE: the control type in its second byte
        control: (zakuro::frontend_value(63) >> 8 & 0xFF) as u8,
        layout: false,
        toggle: controls::now().aim_toggle[(zakuro::input_scheme() == Scheme::Controller) as usize],
        kind: zakuro::pad_kind(),
        key: &key,
        pad: &pad,
        own: &sign_of,
    };
    let who = Who { layout: type_a_pad(who.control, who.keyboard), ..who };
    let number = line_now & !ENGLISH;
    let sign = if line_now & ENGLISH != 0 {
        line(number, &who, super::prompt_sign::line_width).map(Sign::Line)
    } else {
        sign(number, games, &who).map(|mark| Sign::Mark(mark, GAMES_SIGN))
    };
    let Some(sign) = sign else { return Put::Own };
    let place = Place {
        middle: [(seen.rect[0] + seen.rect[2]) / 2.0, (seen.rect[1] + seen.rect[3]) / 2.0],
        size: (seen.rect[3] - seen.rect[1]) / GAMES_HEIGHT,
        alpha: seen.alpha.clamp(0.0, 1.0),
    };
    picture(&sign, place, width, scale)
}

/// the sign of the key or mouse button a console button is on
fn key(button: &str) -> Option<Mark> {
    Some(bind_sign(zakuro::console_bind(button)?))
}

fn bind_sign(bind: Bind) -> Mark {
    match bind {
        Bind::Mouse(mouse @ (MouseButton::Left | MouseButton::Right)) => Mark::Mouse(Lit::Button(mouse)),
        _ => match super::bind_name(bind).as_str() {
            // there's room for it here
            "Bksp" => Mark::Key("Backspace".into()),
            name => Mark::Key(name.to_owned()),
        },
    }
}

/// the sign of what a control is on now, on the controller used last; none on nothing
pub(super) fn sign_of(slot: Slot) -> Option<Mark> {
    match controls::now().get(slot) {
        On::Nothing => None,
        On::Bind(bind) => Some(bind_sign(bind)),
        On::Pad(button) => {
            let place = controls::place(button);
            Some(printed(if matches!(slot, Slot::A(_)) { labels::doing(place) } else { labels::at(zakuro::pad_kind(), place) }))
        }
    }
}

/// the place of the controller button a console button is on
fn pad(button: &str) -> Option<&'static str> {
    zakuro::console_pad_button(button)?;
    Some(super::pad_place(button))
}

/// what a line names in braces, as signs; none: nothing is on it
fn marks(name: &str, who: &Who) -> Vec<Mark> {
    let type_c = who.control == 2;
    let all = |names: &[&str]| -> Vec<Mark> {
        let marks: Vec<Mark> = names.iter().filter_map(|name| bound(name, who)).collect();
        if marks.len() == names.len() { marks } else { Vec::new() }
    };
    let own = |slot| (who.own)(slot).into_iter().collect::<Vec<Mark>>();
    if who.keyboard {
        return match name {
            "move" => all(&["Circle pad up", "Circle pad left", "Circle pad down", "Circle pad right"]),
            "forward" => all(&["Circle pad up"]),
            "back" => all(&["Circle pad down"]),
            "aim" => all(&[if type_c { "L" } else { "R" }]),
            "target" => vec![Mark::Mouse(Lit::Move)],
            "shoot" => all(&[if type_c { "R" } else { "Y" }]),
            "reload" => all(&[if type_c { "D-pad left" } else { "B" }]),
            "turn" => all(&[if type_c { "D-pad up" } else { "B" }]),
            "also" => all(&["L"]),
            "weapon" => vec![Mark::Mouse(Lit::Wheel)],
            "herb" if type_c => own(Slot::Own(Own::Herb)),
            "herb" => all(&["A"]),
            "inventory" => own(Slot::Own(Own::Inventory)),
            "walk" => own(Slot::Own(Own::Walk)),
            _ => Vec::new(),
        };
    }
    if who.layout {
        let act = match name {
            "aim" => Some(Act::Aim),
            "shoot" => Some(Act::Shoot),
            "reload" | "turn" => Some(Act::Reload),
            "herb" => Some(Act::Herb),
            "inventory" => Some(Act::Inventory),
            "previous" => Some(Act::Previous),
            "next" => Some(Act::Next),
            _ => None,
        };
        if let Some(act) = act {
            return own(Slot::A(act));
        }
    }
    match name {
        "move" | "forward" => vec![Mark::Stick('L')],
        "target" => vec![Mark::Stick(if who.layout { 'R' } else { 'L' })],
        // moving along with the aim: TYPE A's layout has the left stick for it
        "also" if who.layout => vec![Mark::Stick('L')],
        "also" => all(&["L"]),
        "aim" => all(&[if type_c { "L" } else { "R" }]),
        "shoot" => all(&[if type_c { "R" } else { "Y" }]),
        "reload" => all(&[if type_c { "D-pad left" } else { "B" }]),
        "turn" => all(&[if type_c { "D-pad up" } else { "B" }]),
        "previous" if type_c => own(Slot::Far(Far::Previous)),
        "next" if type_c => own(Slot::Far(Far::Next)),
        "previous" => all(&["D-pad up"]),
        "next" => all(&["D-pad down"]),
        "weapon" => match [marks("previous", who), marks("next", who)].concat() {
            both if both[..] == [Mark::Dpad(Way::Up), Mark::Dpad(Way::Down)] => vec![Mark::Dpad(Way::UpDown)],
            both => both,
        },
        "herb" if type_c => own(Slot::Far(Far::Herb)),
        "herb" => all(&["A"]),
        // the face buttons by where they are, TYPE C's aim
        "0" | "1" | "2" | "3" => {
            let mut places: Vec<&str> = ["A", "B", "X", "Y"].iter().filter_map(|name| (who.pad)(name)).collect();
            places.sort_unstable();
            let at = name.parse::<usize>().unwrap_or(0);
            places.get(at).filter(|_| places.len() == 4).map(|place| printed(labels::at(who.kind, place))).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// the sign of what a console button is on
fn bound(button: &str, who: &Who) -> Option<Mark> {
    if who.keyboard {
        return (who.key)(button);
    }
    (who.pad)(button).map(|place| printed(labels::at(who.kind, place)))
}

/// the sign of a controller button by what's printed on it
fn printed(label: &'static str) -> Mark {
    match label {
        "A" | "B" | "X" | "Y" => Mark::Letter(label.chars().next().unwrap_or('A')),
        "Cross" => Mark::Shape(0),
        "Circle" => Mark::Shape(1),
        "Square" => Mark::Shape(2),
        "Triangle" => Mark::Shape(3),
        "D-pad up" => Mark::Dpad(Way::Up),
        "D-pad down" => Mark::Dpad(Way::Down),
        "D-pad left" => Mark::Dpad(Way::Left),
        "D-pad right" => Mark::Dpad(Way::Right),
        "LS" | "L3" => Mark::Click('L'),
        "RS" | "R3" => Mark::Click('R'),
        _ => Mark::Shoulder(label),
    }
}

/// the lines' words, `{}` a sign, `*` orange on and off, ` / ` a new row; a second way to break one that got too
/// long. By their numbers in the game's text file (0x234 is its tutorial_mes_11_04)
fn words(line: u32, who: &Who) -> &'static [&'static str] {
    let (keys, type_c) = (who.keyboard, who.control == 2);
    let type_a = who.control == 0 && (keys || who.layout);
    let sure = |name: &str| !marks(name, who).is_empty();
    match line {
        0x234 if keys => &["Move with {move} in the direction / you wanna go."],
        0x234 => &["Move {move} in the direction / you wanna go."],
        // the walk key (overrides/keyboard.c); TYPE D walks as it is
        0x237 if keys && who.control != 3 && sure("walk") && controls::now().walk_toggle => &["Press {walk} to walk with {move}, / and once more to run."],
        0x237 if keys && who.control != 3 && sure("walk") => &["Hold {walk} with {move} to walk."],
        0x237 if keys => &["Tap {move} for small steps."],
        0x237 => &["Push {move} lightly to walk."],
        0x238 => &["Refer to your map at the *top right* / if you get lost."],
        0x23A if type_c && !keys => &["When you need to view your surroundings, just / use {0}, {1}, {2}, or {3}."],
        0x23A if who.toggle => &["When you need to view your surroundings, / press {aim} and look with {target}."],
        0x23A => &["When you need to view your surroundings, / hold {aim} and look with {target}."],
        // each has a line for the other types; the words go by the type
        0x23C | 0x23D if type_c => &["Do a quick turn by pressing {turn}."],
        0x23C | 0x23D if keys && who.control == 0 => &["Turn around quickly by pressing / {back} twice."],
        0x23C | 0x23D => &["Turn around quickly by pressing {turn} / while moving backwards."],
        0x240 | 0x241 if who.toggle => &["Ready your weapon by pressing {aim}."],
        0x240 | 0x241 => &["Ready your weapon by holding {aim}."],
        0x242 | 0x243 if type_c && !keys => &["You can target with either {0}, {1}, {2}, or {3}, / and shoot the drum with {shoot}."],
        0x242 | 0x243 => &["Target with {target}, and shoot the drum with {shoot}.", "Target with {target}, and shoot the drum / with {shoot}."],
        0x247 | 0x248 if type_c => &["You can *reload* by pressing {reload}!"],
        0x247 | 0x248 => &[
            "You can *reload* while holding your / weapon in the ready position by pressing {reload}!",
            "You can *reload* while holding your weapon / in the ready position by pressing {reload}!",
        ],
        0x249 if type_a || type_c => &["You can also reload without readying / your weapon first."],
        0x249 => &["Don't wait until it's empty to reload!"],
        0x24A if keys => &["To switch weapons, roll {weapon}."],
        0x24A if !sure("previous") => &["To switch weapons, press {next}."],
        0x24A if !sure("next") => &["To switch weapons, press {previous}."],
        0x24A => &["To switch weapons, press {previous} / or {next}."],
        // right after 0x24A: another way, where there is one
        0x24B if (keys || who.layout) && sure("inventory") => &["You can also pick one in your inventory / with {inventory}."],
        0x24B => &["Switch weapons with {weapon}."],
        0x24C if type_a || type_c => &["Ready your weapon with {aim}, and use {move} / to *move* at the same time."],
        0x24C => &["Ready your weapon with {aim}, but if you press / {also} as well, you can *move* at the same time."],
        0x254 if type_c && !sure("herb") && keys && sure("inventory") => &["Open your inventory with {inventory} to use / a herb."],
        0x254 if type_c && !sure("herb") && !keys => &["Use a herb before your health gets too low!"],
        0x254 => &["You can *use a herb* by pressing {herb}."],
        0x294 if type_c && !keys => &["just use {0}, {1}, {2}, or {3}."],
        0x294 if who.toggle => &["just press {aim} and look with {target}."],
        0x294 => &["just hold {aim} and look with {target}."],
        0x298 if who.control == 3 => &["Use {reload} and {forward} together to *dash*."],
        0x298 => &["Move forward to run."],
        _ => &[],
    }
}

const NOTHING_BOUND: &str = "That one has no button yet. / Set it in RECOMP SETTINGS.";

/// its rows; none: a sign has nothing to show
fn rows(words: &str, who: &Who) -> Option<Vec<Vec<Piece>>> {
    let mut orange = false;
    let mut row = |row: &str| -> Option<Vec<Piece>> {
        let mut pieces = Vec::new();
        for (i, part) in row.split(['{', '}']).enumerate() {
            if i % 2 == 1 {
                let marks = marks(part, who);
                if marks.is_empty() {
                    return None;
                }
                pieces.extend(marks.into_iter().map(Piece::Mark));
                continue;
            }
            for (j, text) in part.split('*').enumerate() {
                if j > 0 {
                    orange = !orange;
                }
                if !text.is_empty() {
                    pieces.push(Piece::Words(text.to_owned(), orange));
                }
            }
        }
        Some(pieces)
    };
    words.split(" / ").map(&mut row).collect()
}

/// a line as it is now: the first way of breaking it that fits, else the last, smaller
pub(super) fn line(number: u32, who: &Who, width: impl Fn(&Line) -> f32) -> Option<Line> {
    let ways = words(number, who);
    if ways.is_empty() {
        return None;
    }
    let made: Option<Vec<Line>> = ways.iter().map(|words| rows(words, who).map(|rows| Line { rows, size: 1.0 })).collect();
    let made = made.or_else(|| rows(NOTHING_BOUND, who).map(|rows| vec![Line { rows, size: 1.0 }]))?;
    if let Some(fits) = made.iter().find(|line| width(line) <= ROW) {
        return Some(fits.clone());
    }
    let mut last = made.into_iter().next_back()?;
    last.size = ROW / width(&last);
    Some(last)
}

/// the signs of a line in another language: what each of the game's stands for, as the sign's name in `marks`
fn meaning(line: u32, sign: Games) -> Option<&'static str> {
    use Games::*;
    Some(match (line, sign) {
        (0x23A | 0x243, Face(_)) => "look",
        (0x23C, Face(1)) => "turn",
        (0x242, Pad) => "target",
        (0x242, Face(3)) => "shoot",
        (0x243, R) => "shoot",
        (0x247, Face(1)) => "reload",
        (0x248, DpadLeft) => "reload",
        (0x24B, DpadUpDown) => "weapon",
        (0x24C, L) => "also",
        (0x240 | 0x24C, R) | (0x241 | 0x24D, L) => "aim",
        (0x298, Face(1)) => "reload",
        _ => return None,
    })
}

/// the game's signs in its lines
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Games {
    /// A, B, X, Y
    Face(usize),
    L,
    R,
    DpadLeft,
    DpadUpDown,
    /// the circle pad
    Pad,
}

/// our sign in the place of one of the game's
pub(super) fn sign(number: u32, games: Games, who: &Who) -> Option<Mark> {
    let meaning = meaning(number, games)?;
    // the face buttons aim in TYPE C: 3DS A right, B down, X up, Y left
    if let ("look", Games::Face(at)) = (meaning, games) {
        if who.keyboard {
            return Some(Mark::Mouse(Lit::Way([Way::Right, Way::Down, Way::Up, Way::Left][at])));
        }
        return bound(["A", "B", "X", "Y"][at], who);
    }
    let meaning = if meaning == "turn" && who.keyboard && who.control == 0 { "back" } else { meaning };
    marks(meaning, who).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{self, Font};
    use crate::menus::prompt_sign::{line_width, set_sheets, Sheets};

    const LINES: [u32; 19] = [
        0x234, 0x237, 0x238, 0x23A, 0x23C, 0x23D, 0x240, 0x241, 0x242, 0x243, 0x247, 0x248, 0x249, 0x24A, 0x24B, 0x24C, 0x254, 0x294, 0x298,
    ];

    fn mouse(button: MouseButton) -> Option<Mark> {
        Some(Mark::Mouse(Lit::Button(button)))
    }

    /// main.rs's keys
    fn keys(button: &str) -> Option<Mark> {
        let key = |name: &str| Some(Mark::Key(name.into()));
        match button {
            "Circle pad up" => key("W"),
            "Circle pad left" => key("A"),
            "Circle pad down" => key("S"),
            "Circle pad right" => key("D"),
            "A" => key("Q"),
            "B" => key("R"),
            "X" => key("T"),
            "Y" => mouse(MouseButton::Left),
            "L" => key("Shift"),
            "R" => mouse(MouseButton::Right),
            "D-pad up" => key("1"),
            "D-pad right" => key("2"),
            "D-pad down" => key("3"),
            "D-pad left" => key("4"),
            _ => None,
        }
    }

    fn buttons(button: &str) -> Option<&'static str> {
        Some(match button {
            "A" => "B",
            "B" => "A",
            "X" => "Y",
            "Y" => "X",
            "L" => "LB",
            "R" => "RB",
            "D-pad up" => "D-pad up",
            "D-pad down" => "D-pad down",
            "D-pad left" => "D-pad left",
            _ => return None,
        })
    }

    /// controls.rs's defaults
    fn own(slot: Slot, kind: PadKind) -> Option<Mark> {
        match controls::Controls::default().get(slot) {
            On::Nothing => None,
            On::Bind(bind) => Some(bind_sign(bind)),
            On::Pad(button) => {
                let place = controls::place(button);
                Some(printed(labels::at(kind, if matches!(slot, Slot::A(_)) { labels::place(kind, place) } else { place })))
            }
        }
    }

    const OWN: [&dyn Fn(Slot) -> Option<Mark>; 4] = [&|slot| own(slot, PadKind::Xbox), &|slot| own(slot, PadKind::Ps5), &|slot| own(slot, PadKind::Switch), &|slot| own(slot, PadKind::Deck)];

    fn who(keyboard: bool, control: u8, kind: PadKind) -> Who<'static> {
        Who { keyboard, control, layout: !keyboard && control == 0, toggle: false, kind, key: &keys, pad: &buttons, own: OWN[kind as usize] }
    }

    fn say(line: &Line) -> String {
        let piece = |piece: &Piece| match piece {
            Piece::Words(words, true) => format!("*{words}*"),
            Piece::Words(words, false) => words.clone(),
            Piece::Mark(Mark::Key(name)) => format!("[{name}]"),
            Piece::Mark(Mark::Letter(letter)) => format!("[{letter}]"),
            Piece::Mark(Mark::Shoulder(name)) => format!("[{name}]"),
            Piece::Mark(mark) => format!("[{mark:?}]"),
        };
        line.rows.iter().map(|row| row.iter().map(piece).collect::<String>()).collect::<Vec<_>>().join(" / ")
    }

    fn said(number: u32, who: &Who) -> String {
        say(&line(number, who, |_| 0.0).expect("a line"))
    }

    #[test]
    fn a_line_names_the_button_that_does_it() {
        let keyboard = |control| who(true, control, PadKind::Xbox);
        let pad = |control, kind| who(false, control, kind);
        assert_eq!(said(0x23C, &keyboard(0)), "Turn around quickly by pressing / [S] twice.");
        assert_eq!(said(0x23C, &keyboard(1)), "Turn around quickly by pressing [R] / while moving backwards.");
        assert_eq!(said(0x23D, &keyboard(2)), "Do a quick turn by pressing [1].");
        assert_eq!(said(0x23C, &pad(0, PadKind::Xbox)), "Turn around quickly by pressing [X] / while moving backwards.");
        assert_eq!(said(0x23C, &pad(1, PadKind::Switch)), "Turn around quickly by pressing [B] / while moving backwards.");
        assert_eq!(said(0x240, &pad(0, PadKind::Ps5)), "Ready your weapon by holding [L2].");
        assert_eq!(said(0x240, &pad(3, PadKind::Switch)), "Ready your weapon by holding [R].");
        assert_eq!(said(0x241, &keyboard(2)), "Ready your weapon by holding [Shift].");
        assert_eq!(said(0x248, &keyboard(2)), "You can *reload* by pressing [4]!");
        assert_eq!(said(0x243, &pad(2, PadKind::Xbox)), "You can target with either [A], [B], [X], or [Y], / and shoot the drum with [RB].");
        assert_eq!(said(0x24A, &pad(2, PadKind::Deck)), "To switch weapons, press [L2] / or [R2].");
        assert_eq!(said(0x24B, &keyboard(1)), "You can also pick one in your inventory / with [Tab].");
        assert_eq!(said(0x24B, &pad(0, PadKind::Switch)), "You can also pick one in your inventory / with [X].");
        assert_eq!(said(0x24B, &pad(1, PadKind::Xbox)), "Switch weapons with [Dpad(UpDown)].");
        assert_eq!(said(0x24C, &keyboard(0)), "Ready your weapon with [Mouse(Button(Right))], and use [W][A][S][D] / to *move* at the same time.");
        assert_eq!(said(0x237, &keyboard(1)), "Hold [Ctrl] with [W][A][S][D] to walk.");
        assert_eq!(said(0x237, &keyboard(3)), "Tap [W][A][S][D] for small steps.");
        assert_eq!(said(0x298, &keyboard(3)), "Use [R] and [W] together to *dash*.");
        assert_eq!(said(0x298, &keyboard(0)), "Move forward to run.");
    }

    #[test]
    fn a_players_bindings_are_named() {
        let none = |button: &str| if button == "B" { None } else { keys(button) };
        let unbound = Who { key: &none, ..who(true, 0, PadKind::Xbox) };
        assert_eq!(said(0x247, &unbound), "That one has no button yet. / Set it in RECOMP SETTINGS.");
        let no_reload = |button: &str| if button == "B" { None } else { buttons(button) };
        let unbound = Who { pad: &no_reload, ..who(false, 1, PadKind::Ps5) };
        assert_eq!(said(0x247, &unbound), "That one has no button yet. / Set it in RECOMP SETTINGS.");
        // TYPE C's own herb controls taken
        let taken = |keyboard| Who { own: &|slot| if matches!(slot, Slot::Own(Own::Herb) | Slot::Far(Far::Herb)) { None } else { own(slot, PadKind::Xbox) }, ..who(keyboard, 2, PadKind::Xbox) };
        assert_eq!(said(0x254, &taken(true)), "Open your inventory with [Tab] to use / a herb.");
        assert_eq!(said(0x254, &taken(false)), "Use a herb before your health gets too low!");
        // TYPE A's own table changed: aim on LB, the weapons on L3 and B
        let table = |slot| match slot {
            Slot::A(Act::Aim) => Some(Mark::Shoulder("LB")),
            Slot::A(Act::Previous) => Some(Mark::Click('L')),
            Slot::A(Act::Next) => Some(Mark::Letter('B')),
            slot => own(slot, PadKind::Xbox),
        };
        let changed = Who { own: &table, ..who(false, 0, PadKind::Xbox) };
        assert_eq!(said(0x240, &changed), "Ready your weapon by holding [LB].");
        assert_eq!(said(0x240, &Who { toggle: true, ..changed }), "Ready your weapon by pressing [LB].");
        let changed = Who { own: &table, ..who(false, 0, PadKind::Xbox) };
        assert_eq!(said(0x24A, &changed), "To switch weapons, press [Click('L')] / or [B].");
        // a layout from an earlier version: the console's, which only reloads while aiming
        let moved = Who { layout: false, ..who(false, 0, PadKind::Xbox) };
        assert_eq!(said(0x242, &moved), "Target with [Stick('L')], and shoot the drum with [X].");
        assert_eq!(said(0x249, &moved), "Don't wait until it's empty to reload!");
        assert_eq!(said(0x24C, &moved), "Ready your weapon with [RB], but if you press / [LB] as well, you can *move* at the same time.");
    }

    #[test]
    fn another_languages_signs_are_ours() {
        let keyboard = |control| who(true, control, PadKind::Xbox);
        assert_eq!(sign(0x23C, Games::Face(1), &keyboard(0)), Some(Mark::Key("S".into())));
        assert_eq!(sign(0x24C, Games::L, &keyboard(0)), Some(Mark::Key("Shift".into())));
        assert_eq!(sign(0x24C, Games::L, &who(false, 0, PadKind::Xbox)), Some(Mark::Stick('L')));
        assert_eq!(sign(0x24D, Games::L, &who(false, 2, PadKind::Ps5)), Some(Mark::Shoulder("L1")));
        assert_eq!(sign(0x23A, Games::Face(2), &keyboard(2)), Some(Mark::Mouse(Lit::Way(Way::Up))));
        assert_eq!(sign(0x23A, Games::Face(2), &who(false, 2, PadKind::Ps5)), Some(Mark::Shape(3)));
        assert_eq!(sign(0x234, Games::Pad, &keyboard(0)), None);
    }

    fn sheets() -> bool {
        let Some(romfs) = assets::romfs() else { return false };
        let dir = romfs.join("id_merce/00_font");
        let font = |name: &str, tex: &str| Some((assets::texture(&dir.join(tex)).ok()?, Font::read(&dir.join(name)).ok()?));
        let (Some(eng), Some(opt), Ok(buttons)) =
            (font("Font_eng.gfd", "Font_eng_00_GSM_NOMIP.tex"), font("OpticalA.gfd", "OpticalA_00_GSM_NOMIP.tex"), assets::texture(&dir.join("BTN_00_ID_HQ.tex")))
        else {
            return false;
        };
        set_sheets(|| Sheets { eng, opt, buttons });
        true
    }

    #[test]
    fn every_line_fits_its_box() {
        if !sheets() {
            return;
        }
        let long = |button: &str| keys(button).map(|mark| if button.starts_with("Circle") { mark } else { Mark::Key("Backspace".into()) });
        for number in LINES {
            for control in 0..4 {
                let mut all = vec![who(true, control, PadKind::Xbox), Who { key: &long, ..who(true, control, PadKind::Xbox) }];
                all.extend([PadKind::Xbox, PadKind::Ps5, PadKind::Switch, PadKind::Deck].map(|kind| who(false, control, kind)));
                for who in all {
                    let line = line(number, &who, line_width).expect("a line");
                    assert!(line.rows.len() <= 2 && line.size >= 0.85 && line_width(&line) * line.size <= ROW + 1.0, "{number:#x} TYPE {control}: {} {}", line.size, say(&line));
                    for word in ["Touch", "touch", "lower", "Pad", "pad"] {
                        let words: String = line.rows.iter().flatten().filter_map(|piece| if let Piece::Words(words, _) = piece { Some(words.as_str()) } else { None }).collect();
                        assert!(!words.contains(word), "{number:#x}: {words}");
                    }
                    if let Ok(out) = std::env::var("REM3D_LINES_OUT") {
                        dump(&out, number, &who, &line);
                    }
                }
            }
        }
    }

    fn dump(out: &str, number: u32, who: &Who, line: &Line) {
        let start = std::time::Instant::now();
        let drawn = crate::menus::prompt_sign::drawn(&Sign::Line(line.clone()), [1.0, 1.0]).unwrap();
        let took = start.elapsed().as_secs_f32() * 1000.0;
        let device = if who.keyboard { if (who.key)("A") == keys("A") { "keyboard".into() } else { "long".to_owned() } } else { format!("{:?}", who.kind) };
        let mut data = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", drawn.width, drawn.height).into_bytes();
        data.extend(drawn.texels.iter().flatten());
        std::fs::write(format!("{out}/{number:x}-{}-{device}.pam", ["A", "B", "C", "D"][who.control as usize]), data).unwrap();
        println!("LINE {number:#x} {} {device} {:.0} {:.2} {:.1}ms {}", who.control, line_width(line), line.size, took, say(line));
    }
}
