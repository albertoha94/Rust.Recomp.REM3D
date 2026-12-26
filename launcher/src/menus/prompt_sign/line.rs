//! The instructor's lessons as pictures (lessons.rs, mock 26): a whole line, words in the game's font and signs in the
//! colours of the game's sheet of buttons, or one of the signs by itself.

use zakuro::MouseButton;

use super::{arrow_at, grown, rounded, shape_on, soft, Drawn, Font, Image, Paper, SCOPE_BODY, SCOPE_LINE, SCOPE_LIT};
use crate::menus::pad_art;

/// a line: rows from the top, and how big it is drawn, 1 the game's
#[derive(Clone, Debug, PartialEq)]
pub(in crate::menus) struct Line {
    pub rows: Vec<Vec<Piece>>,
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::menus) enum Piece {
    /// orange as the game's names of things, or its grey
    Words(String, bool),
    Mark(Mark),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::menus) enum Way {
    Up,
    Down,
    Left,
    Right,
    UpDown,
}

/// what's shown on the mouse
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::menus) enum Lit {
    Button(MouseButton),
    /// its wheel, both ways
    Wheel,
    /// moved
    Move,
    /// moved one way
    Way(Way),
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::menus) enum Mark {
    Key(String),
    Mouse(Lit),
    /// a face button's letter, from the game's sheet
    Letter(char),
    /// one of the PS5's, its place in labels::Look::Sign
    Shape(usize),
    Dpad(Way),
    /// a stick, moved, and pressed in
    Stick(char),
    Click(char),
    /// a shoulder's or a trigger's name
    Shoulder(&'static str),
}

/// the two fonts and the game's sheet of buttons
pub(in crate::menus) struct Sheets {
    pub eng: (Image, Font),
    pub opt: (Image, Font),
    pub buttons: Image,
}

/// a row to the next, a letter's height with its line, both in 1080p units
const ROW: f32 = 80.0;
/// two rows are this much lower than their sign, as the game's own
const LOWER: f32 = 6.0;
const LETTERS: f32 = 4.5;
const GREY: [u8; 3] = [205, 205, 205];
const ORANGE: [u8; 3] = [214, 112, 34];
/// room round the line for a sign's edge
const ROOM: f32 = 4.0;
/// a mark's height, its own middle's distance from the top
const MARK: f32 = 72.0;
/// the letters on a key: one, and a longer name
const KEY: [f32; 2] = [3.8, 3.4];
const SHOULDER: f32 = 2.5;
/// a cell of the sheet and its step, its texels
const CELL: f32 = 18.0;

fn key_width(eng: &Font, name: &str) -> f32 {
    if name.chars().count() == 1 { 62.0 } else { (eng.width(name) * KEY[1] + 24.0).round() }
}

fn shoulder_width(opt: &Font, name: &str) -> f32 {
    if name.chars().count() == 1 { 62.0 } else { (opt.width(name) * SHOULDER + 18.0).round() }
}

impl Mark {
    /// how far it moves the pen
    fn advance(&self, sheets: &Sheets) -> f32 {
        match self {
            Mark::Key(name) => key_width(&sheets.eng.1, name) + 5.0,
            Mark::Mouse(Lit::Button(_)) => 50.0,
            Mark::Mouse(Lit::Move) => 84.0,
            Mark::Mouse(_) => 70.0,
            Mark::Shoulder(name) => shoulder_width(&sheets.opt.1, name) + 5.0,
            _ => 67.0,
        }
    }
}

fn advance(row: &[Piece], sheets: &Sheets) -> f32 {
    // keys side by side are a little nearer to each other
    let keys = |piece: &Piece| matches!(piece, Piece::Mark(Mark::Key(_)));
    let close = row.windows(2).filter(|two| two.iter().all(keys)).count() as f32 * 2.0;
    let each = |piece: &Piece| match piece {
        Piece::Words(words, _) => sheets.eng.1.width(words) * LETTERS,
        Piece::Mark(mark) => mark.advance(sheets),
    };
    row.iter().map(each).sum::<f32>() - close
}

/// the widest row of a line at the game's size
pub(super) fn width(line: &Line, sheets: &Sheets) -> f32 {
    line.rows.iter().map(|row| advance(row, sheets)).fold(0.0, f32::max)
}

pub(super) fn line(line: &Line, sheets: &Sheets, density: impl Fn(f32) -> [f32; 2]) -> Drawn {
    let lower = if line.rows.len() > 1 { LOWER } else { 0.0 };
    let size = [width(line, sheets) + 2.0 * ROOM, line.rows.len() as f32 * ROW + lower];
    let mut paper = Paper::new(size, density(line.size));
    paper.texels.fill([GREY[0] as f32, GREY[1] as f32, GREY[2] as f32, 0.0]);
    for (i, row) in line.rows.iter().enumerate() {
        let (mut x, y) = (ROOM, lower + ROW * (i as f32 + 0.5));
        let mut key_before = false;
        for piece in row {
            match piece {
                Piece::Words(words, orange) => {
                    paper.words(words, [x, y - 38.0], LETTERS, if *orange { ORANGE } else { GREY }, &sheets.eng.0, &sheets.eng.1);
                    x += sheets.eng.1.width(words) * LETTERS;
                    key_before = false;
                }
                Piece::Mark(mark) => {
                    let key = matches!(mark, Mark::Key(_));
                    x -= if key && key_before { 2.0 } else { 0.0 };
                    draw(&mut paper, mark, x, y, sheets);
                    x += mark.advance(sheets);
                    key_before = key;
                }
            }
        }
    }
    paper.done(size.map(|side| side * line.size))
}

/// one sign, at most `most` wide
pub(super) fn mark(mark: &Mark, most: f32, sheets: &Sheets, density: impl Fn(f32) -> [f32; 2]) -> Drawn {
    let size = [mark.advance(sheets) + 2.0, MARK];
    let fit = (most / size[0]).min(1.0);
    let mut paper = Paper::new(size, density(fit));
    let [r, g, b] = SCOPE_LINE.map(f32::from);
    paper.texels.fill([r, g, b, 0.0]);
    draw(&mut paper, mark, 0.0, MARK / 2.0, sheets);
    paper.done(size.map(|side| side * fit))
}

/// a mark with its left at x, its middle at y
fn draw(paper: &mut Paper, mark: &Mark, x: f32, y: f32, sheets: &Sheets) {
    match mark {
        Mark::Key(name) => {
            let width = key_width(&sheets.eng.1, name);
            let body = [x + 2.0, y - 31.0, width, 62.0];
            paper.plate(body, [13.0; 4]);
            let scale = if name.chars().count() == 1 { KEY[0] } else { KEY[1] };
            let left = x + 3.0 + (width - sheets.eng.1.width(name) * scale) / 2.0;
            paper.words(name, [left, y - 8.0 * scale + 1.0], scale, SCOPE_LINE, &sheets.eng.0, &sheets.eng.1);
        }
        Mark::Shoulder(name) => {
            let width = shoulder_width(&sheets.opt.1, name);
            let trigger = matches!(crate::labels::look(name), crate::labels::Look::Trigger);
            let radii = if trigger { [24.0, 24.0, 6.0, 6.0] } else { [13.0; 4] };
            paper.plate([x + 2.0, y - 28.0, width, 56.0], radii);
            let left = x + 4.0 + (width - sheets.opt.1.width(name) * SHOULDER) / 2.0;
            paper.words(name, [left, y - 20.0 + if trigger { 2.0 } else { 0.0 }], SHOULDER, SCOPE_LINE, &sheets.opt.0, &sheets.opt.1);
        }
        Mark::Letter(letter) => cell(paper, ["ABXY".find(*letter).unwrap_or(0) as f32, 0.0], x, y, &sheets.buttons),
        Mark::Dpad(way) => {
            let column = match way {
                Way::Up => 1.0,
                Way::Down => 2.0,
                Way::Left => 3.0,
                Way::Right => 4.0,
                Way::UpDown => 6.0,
            };
            cell(paper, [column, 1.0], x, y, &sheets.buttons);
        }
        Mark::Shape(shape) => {
            let (cx, k) = (x + 33.0, 72.0 / 90.0);
            disc(paper, [cx, y], 42.5 * k, SCOPE_LINE);
            disc(paper, [cx, y], 39.5 * k, SCOPE_BODY);
            let side = pad_art::SIGN * 9.0 * k;
            shape_on(paper, *shape, SCOPE_LINE, [cx - side / 2.0, y - side / 2.0, side, side]);
        }
        Mark::Stick(letter) => stick(paper, *letter, x + 33.0, y, [30.0, 23.5], sheets),
        Mark::Click(letter) => {
            stick(paper, *letter, x + 33.0, y, [24.0, 17.0], sheets);
            for (dx, dy) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                // from 26 to 32 along the diagonal, round at its ends
                let at = |far: f32| [x + 33.0 + dx * far * 0.707, y + dy * far * 0.707];
                let ([ax, ay], [bx, by], edge) = (at(27.5), at(31.5), paper.soft);
                paper.cover(SCOPE_BODY, 1.0, [x, y - 34.0, 66.0, 68.0], |px, py| {
                    let along = (((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / 16.0).clamp(0.0, 1.0);
                    soft((px - ax - along * (bx - ax)).hypot(py - ay - along * (by - ay)) - 2.5, edge)
                });
            }
        }
        Mark::Mouse(lit) => {
            let left = x + if *lit == Lit::Move { 21.0 } else { 4.0 };
            mouse(paper, *lit, left, y);
            let mid = y;
            match lit {
                Lit::Move => {
                    arrow_at(paper, [left - 10.0, mid], 8.0, Way::Left);
                    arrow_at(paper, [left + 51.0, mid], 8.0, Way::Right);
                }
                Lit::Wheel => {
                    arrow_at(paper, [left + 54.0, mid - 12.0], 8.5, Way::Up);
                    arrow_at(paper, [left + 54.0, mid + 12.0], 8.5, Way::Down);
                }
                Lit::Way(way) => arrow_at(paper, [left + 53.0, mid], 10.0, *way),
                Lit::Button(_) => {}
            }
        }
    }
}

/// the mouse, 41 x 64
fn mouse(paper: &mut Paper, lit: Lit, x: f32, y: f32) {
    let top = y - 32.0;
    let (edge, body) = (paper.soft, [x, top, 41.0, 64.0]);
    paper.cover(SCOPE_LINE, 1.0, grown(body, 2.0), |px, py| soft(rounded(grown(body, 1.0), [20.0; 4], px, py), edge));
    paper.cover(SCOPE_BODY, 1.0, body, |px, py| soft(rounded(grown(body, -1.0), [18.0; 4], px, py), edge));
    let button = match lit {
        Lit::Button(MouseButton::Left) => Some(([x + 2.0, top + 2.0, 18.5, 26.0], [17.0, 0.0, 0.0, 0.0])),
        Lit::Button(MouseButton::Right) => Some(([x + 20.5, top + 2.0, 18.5, 26.0], [0.0, 17.0, 0.0, 0.0])),
        _ => None,
    };
    if let Some((place, radii)) = button {
        paper.cover(SCOPE_LIT, 1.0, grown(place, 1.0), |px, py| soft(rounded(place, radii, px, py), edge));
    }
    for line in [[x + 1.0, top + 26.7, 39.0, 2.6], [x + 19.2, top + 1.0, 2.6, 27.0]] {
        paper.cover(SCOPE_LINE, 1.0, grown(line, 1.0), |px, py| soft(rounded(line, [0.0; 4], px, py), edge));
    }
    if lit == Lit::Wheel {
        for (place, radius, colour) in [([x + 12.0, top + 4.0, 17.0, 25.0], 8.5, SCOPE_LINE), ([x + 15.6, top + 7.6, 9.8, 17.8], 4.9, SCOPE_LIT)] {
            paper.cover(colour, 1.0, grown(place, 1.0), |px, py| soft(rounded(place, [radius; 4], px, py), edge));
        }
    }
}

fn disc(paper: &mut Paper, [x, y]: [f32; 2], radius: f32, colour: [u8; 3]) {
    let edge = paper.soft;
    paper.cover(colour, 1.0, grown([x, y, 0.0, 0.0], radius + 1.0), |px, py| soft((px - x).hypot(py - y) - radius, edge));
}

/// a stick from above: its cap's outer edge and the ring on it, its letter
fn stick(paper: &mut Paper, letter: char, x: f32, y: f32, [cap, ring]: [f32; 2], sheets: &Sheets) {
    for (radius, colour) in [(cap + 1.25, SCOPE_LINE), (cap - 1.25, SCOPE_BODY), (ring + 1.7, SCOPE_LINE), (ring - 1.7, SCOPE_BODY)] {
        disc(paper, [x, y], radius, colour);
    }
    let (name, scale) = (letter.to_string(), if cap > 25.0 { 2.3 } else { 2.1 });
    let left = x + 1.0 - sheets.eng.1.width(&name) * scale / 2.0;
    paper.words(&name, [left, y - 8.0 * scale + 0.5], scale, SCOPE_LINE, &sheets.eng.0, &sheets.eng.1);
}

/// one of the game's own signs: a cell of its sheet, 72 units
fn cell(paper: &mut Paper, at: [f32; 2], x: f32, y: f32, buttons: &Image) {
    let (left, top) = (x - 3.0, y - 36.0);
    let part = [at[0] * CELL, at[1] * CELL, CELL, CELL];
    paper.picture([left, top, 72.0, 72.0], |px, py| super::colour(buttons, part, (px - left) / 72.0, (py - top) / 72.0));
}
