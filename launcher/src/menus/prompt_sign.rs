//! The prompts' signs of our own (prompt_keys.rs) as pictures for the game's own picture: a key and
//! a mouse in the game's disc style (mock 19, look B) and the PS5's shapes (mock 20), drawn here on
//! the CPU, since zakuro puts them among the game's draws. Each is made once per size. Also the sniper
//! scope's (scope_signs.rs, mocks 23 and 24): the mouse with its wheel lit, the same small with an arrow, and the PS5's
//! shapes on a disc. And the instructor's lessons, whole lines (line.rs, mock 26).

use std::sync::{Arc, Mutex, OnceLock};

use zakuro::MouseButton;

use super::{pad_art, WHITE};
use crate::assets::{Font, Image};

mod line;

pub(super) use line::{Line, Lit, Mark, Piece, Sheets, Way};

// look B (mock 19), in 1080p units for the face buttons' disc
const HEIGHT: f32 = 90.0;
const ORANGE: [u8; 3] = [222, 89, 0];
const RIM: [u8; 3] = [10, 5, 0];
/// the game's letter on its disc
const LETTER: [u8; 3] = [20, 12, 6];
/// a PS5 shape's unit on the disc (mock 20)
const SHAPE: f32 = 8.6;
const TEXT_SCALE: f32 = 4.5;
const MOUSE: [f32; 2] = [66.0, 90.0];
// the scope's signs (mock 23), in the colours of the game's sheet of buttons
const SCOPE_BODY: [u8; 3] = [237, 128, 92];
const SCOPE_LINE: [u8; 3] = [56, 28, 20];
const SCOPE_LIT: [u8; 3] = [255, 236, 205];
const SCOPE_MOUSE: [f32; 2] = [94.0, 160.0];
const SCOPE_DISC: f32 = 90.0;
/// the small one of the instructor's line (mock 24, version A): the picture, the mouse in it, its arrow's colour
const TURN: [f32; 2] = [74.0, 68.0];
const TURN_MOUSE: [f32; 4] = [2.0, 2.0, 41.0, 64.0];
const TURN_ARROW: [u8; 3] = [214, 73, 24];
/// a PS5 shape's unit on that disc
const SCOPE_SHAPE: f32 = 9.0;
/// room round it for its edge
const SCOPE_ROOM: f32 = 3.0;

/// room round a key or the mouse for its dark soft edge
const ROOM: f32 = 9.0;

/// texels for each pixel it's drawn on, across and down, and at most to a 1080p unit: a sign is made
/// on the thread that draws, as the first prompt with it shows (a few ms)
const DENSE: f32 = 2.0;
const DENSEST: f32 = 2.4;
/// a lesson is as wide as the screen: fewer, or it takes a frame
const LINE_DENSEST: f32 = 1.6;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Sign {
    Key(String),
    Mouse(MouseButton),
    /// one of the PS5's, its place in labels::Look::Sign
    Shape(usize),
    /// the scope's: the mouse, its wheel lit
    Wheel,
    /// the mouse, small, an arrow at its right the way the wheel turns
    Turn { up: bool },
    /// the scope's: one of the PS5's shapes on its disc
    Disc(usize),
    /// an instructor's lesson, all of it
    Line(Line),
    /// one of a lesson's signs, at most this wide
    Mark(Mark, f32),
}

/// the game's fonts for the keys' names and its sheet of buttons, from the menus' textures
static SHEETS: OnceLock<Sheets> = OnceLock::new();

/// before any sign is asked
pub(super) fn set_sheets(sheets: impl FnOnce() -> Sheets) {
    SHEETS.get_or_init(sheets);
}

/// how wide a lesson's longest row is, in 1080p units at the game's size
pub(super) fn line_width(line: &Line) -> f32 {
    SHEETS.get().map_or(0.0, |sheets| line::width(line, sheets))
}

/// a sign as RGBA rows from the top, not premultiplied, and its size in 1080p units, its middle the sign's
#[derive(Clone)]
pub(super) struct Drawn {
    pub width: u32,
    pub height: u32,
    pub texels: Arc<[[u8; 4]]>,
    pub size: [f32; 2],
}

/// signs kept, more than a mission shows on one device
const KEPT: usize = 24;

/// the sign for a picture with this many pixels to a 1080p unit, across and down
pub(super) fn drawn(sign: &Sign, pixels: [f32; 2]) -> Option<Drawn> {
    type Made = (Sign, [u32; 2], Drawn);
    static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let key = pixels.map(f32::to_bits);
    if let Some((_, _, drawn)) = made.iter().find(|(other, size, _)| other == sign && *size == key) {
        return Some(drawn.clone());
    }
    let drawn = draw(sign, pixels.map(|side| (side * DENSE).min(DENSEST)))?;
    if made.len() >= KEPT {
        made.remove(0);
    }
    made.push((sign.clone(), key, drawn.clone()));
    Some(drawn)
}

/// a key's width: a square, wider for a longer name
fn key_width(font: &Font, name: &str) -> f32 {
    if name.chars().count() == 1 { HEIGHT } else { (font.width(name) * TEXT_SCALE + 55.0).max(HEIGHT) }
}

/// how much smaller a key with a long name is to be at most this wide
pub(super) fn key_fit(sign: &Sign, most: f32) -> f32 {
    match (sign, SHEETS.get()) {
        (Sign::Key(name), Some(sheets)) => (most / key_width(&sheets.eng.1, name)).min(1.0),
        _ => 1.0,
    }
}

fn draw(sign: &Sign, density: [f32; 2]) -> Option<Drawn> {
    // a line or a sign made smaller is made w/ as many texels a pixel
    let dense = |size: f32| density.map(|side| side * size);
    match sign {
        Sign::Line(line) => return SHEETS.get().map(|sheets| line::line(line, sheets, |size| dense(size).map(|side| side.min(LINE_DENSEST)))),
        Sign::Mark(mark, most) => return SHEETS.get().map(|sheets| line::mark(mark, *most, sheets, dense)),
        _ => {}
    }
    let font = || SHEETS.get().map(|sheets| &sheets.eng);
    let size = match sign {
        Sign::Key(name) => [key_width(&font()?.1, name) + 2.0 * ROOM, HEIGHT + 2.0 * ROOM],
        Sign::Mouse(_) => MOUSE.map(|side| side + 2.0 * ROOM),
        Sign::Shape(_) => [pad_art::SIGN * SHAPE; 2],
        Sign::Wheel => SCOPE_MOUSE.map(|side| side + 2.0 * SCOPE_ROOM),
        Sign::Turn { .. } => TURN,
        Sign::Disc(_) => [SCOPE_DISC; 2],
        Sign::Line(_) | Sign::Mark(..) => return None,
    };
    let mut paper = Paper::new(size, density);
    match sign {
        Sign::Key(name) => key(&mut paper, name, font()?),
        Sign::Mouse(lit) => mouse(&mut paper, *lit),
        Sign::Shape(shape) => {
            // one colour, seen or not, so filtering its edge keeps it
            paper.texels.fill([LETTER[0] as f32, LETTER[1] as f32, LETTER[2] as f32, 0.0]);
            shape_on(&mut paper, *shape, LETTER, [0.0, 0.0, size[0], size[1]]);
        }
        Sign::Wheel => {
            let [width, height] = SCOPE_MOUSE;
            let look = Wheel { rim: 3.0, split: 0.44, line: 0.055, width: 0.19, height: 0.27, round: 0.07 };
            wheel(&mut paper, [SCOPE_ROOM, SCOPE_ROOM, width, height], look);
        }
        Sign::Turn { up } => {
            // the wheel a little wider than the scope's, to be seen this small
            wheel(&mut paper, TURN_MOUSE, Wheel { rim: 2.0, split: 0.45, line: 0.0634, width: 0.24, height: 0.26, round: 0.09 });
            arrow(&mut paper, [62.0, 36.0], [23.0, 22.0], *up);
        }
        Sign::Disc(shape) => {
            paper.texels.fill([SCOPE_LINE[0] as f32, SCOPE_LINE[1] as f32, SCOPE_LINE[2] as f32, 0.0]);
            let (half, edge) = (SCOPE_DISC / 2.0, paper.soft);
            for (radius, colour) in [(42.5, SCOPE_LINE), (39.5, SCOPE_BODY)] {
                paper.cover(colour, 1.0, [0.0, 0.0, size[0], size[1]], |x, y| soft((x - half).hypot(y - half) - radius, edge));
            }
            let side = pad_art::SIGN * SCOPE_SHAPE;
            shape_on(&mut paper, *shape, SCOPE_LINE, [half - side / 2.0, half - side / 2.0, side, side]);
        }
        Sign::Line(_) | Sign::Mark(..) => {}
    }
    Some(paper.done(size))
}

/// a PS5 shape over a place (left, top, width, height)
fn shape_on(paper: &mut Paper, shape: usize, colour: [u8; 3], place: [f32; 4]) {
    static SIGNS: OnceLock<Image> = OnceLock::new();
    let signs = SIGNS.get_or_init(pad_art::signs);
    let part = [shape as f32 * 24.0, 0.0, 24.0, 24.0];
    paper.cover(colour, 1.0, place, |x, y| alpha(signs, part, (x - place[0]) / place[2], (y - place[1]) / place[3]));
}

/// a scope's mouse: its rim in units, the rest as parts of its height (where the buttons end, the wheel's) or width
struct Wheel {
    rim: f32,
    split: f32,
    line: f32,
    width: f32,
    height: f32,
    round: f32,
}

/// the arrow beside the small mouse: its middle and size, its corners a little round
fn arrow(paper: &mut Paper, [x, y]: [f32; 2], [width, height]: [f32; 2], up: bool) {
    let (edge, tip) = (paper.soft, if up { -height / 2.0 } else { height / 2.0 });
    let corners = [[x, y + tip], [x + width / 2.0, y - tip], [x - width / 2.0, y - tip]];
    paper.cover(TURN_ARROW, 1.0, [x - width / 2.0 - 2.0, y - height / 2.0 - 2.0, width + 4.0, height + 4.0], |x, y| soft(triangle(corners, [x, y]) - 1.0, edge));
}

/// an arrowhead by itself (mock 26): from its middle to its tip `size`, 2.1 wide at its foot
fn arrow_at(paper: &mut Paper, [x, y]: [f32; 2], size: f32, way: Way) {
    let edge = paper.soft;
    let corners = [[0.0, -size], [size * 1.05, size * 0.8], [-size * 1.05, size * 0.8]].map(|[across, up]| match way {
        Way::Up | Way::UpDown => [x + across, y + up],
        Way::Down => [x - across, y - up],
        Way::Left => [x + up, y - across],
        Way::Right => [x - up, y + across],
    });
    paper.cover(TURN_ARROW, 1.0, grown([x, y, 0.0, 0.0], size * 1.3 + 2.0), |x, y| soft(triangle(corners, [x, y]) - 1.0, edge));
}

/// how far a point is from a triangle, 0 inside
fn triangle(corners: [[f32; 2]; 3], [x, y]: [f32; 2]) -> f32 {
    let mut sides = [0.0; 3];
    let mut nearest = f32::MAX;
    for i in 0..3 {
        let ([ax, ay], [bx, by]) = (corners[i], corners[(i + 1) % 3]);
        let (dx, dy, px, py) = (bx - ax, by - ay, x - ax, y - ay);
        sides[i] = dx * py - dy * px;
        let along = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        nearest = nearest.min((px - along * dx).hypot(py - along * dy));
    }
    if sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0) { 0.0 } else { nearest }
}

/// the scope's mouse (mock 23, version A), solid as the game's signs there, its wheel lit, at a place in the paper
fn wheel(paper: &mut Paper, [left, top, width, height]: [f32; 4], look: Wheel) {
    // one colour, seen or not, so filtering its edge keeps it
    paper.texels.fill([SCOPE_LINE[0] as f32, SCOPE_LINE[1] as f32, SCOPE_LINE[2] as f32, 0.0]);
    let (edge, half) = (paper.soft, look.rim / 2.0);
    let at = |x: f32, y: f32, w: f32, h: f32| [left + x, top + y, w, h];
    let body = at(0.0, 0.0, width, height);
    let radius = width * 0.47;
    for (by, colour) in [(half, SCOPE_LINE), (-half, SCOPE_BODY)] {
        paper.cover(colour, 1.0, grown(body, half + 1.0), |x, y| soft(rounded(grown(body, by), [radius + by; 4], x, y), edge));
    }
    let (split, line, round) = (height * look.split, width * look.line, width * look.round);
    let (wheel_width, wheel_height) = (width * look.width, height * look.height);
    let lit = at((width - wheel_width) / 2.0, height * 0.1, wheel_width, wheel_height);
    let lines = [(at(0.0, split - line / 2.0, width, line), 0.0), (at((width - line) / 2.0, 0.0, line, split), 0.0), (grown(lit, round), wheel_width / 2.0 + round)];
    for (place, radius) in lines {
        paper.cover(SCOPE_LINE, 1.0, grown(place, 1.0), |x, y| soft(rounded(place, [radius; 4], x, y), edge));
    }
    paper.cover(SCOPE_LIT, 1.0, grown(lit, 1.0), |x, y| soft(rounded(lit, [wheel_width / 2.0; 4], x, y), edge));
}

/// a key in the game's disc style
fn key(paper: &mut Paper, name: &str, (font_image, font): &(Image, Font)) {
    let (width, edge) = (key_width(font, name), paper.soft);
    let body = [ROOM, ROOM, width, HEIGHT];
    paper.shadow(body, [22.0; 4], 5.0, 2.0, 1.0);
    paper.cover(RIM, 1.0, grown(body, 1.0), |x, y| soft(rounded(body, [22.0; 4], x, y), edge));
    let inner = [ROOM + 5.0, ROOM + 5.0, width - 10.0, HEIGHT - 10.0];
    paper.cover(ORANGE, 1.0, body, |x, y| soft(rounded(inner, [17.0; 4], x, y), edge));
    let left = ROOM + width / 2.0 + 2.0 - font.width(name) * TEXT_SCALE / 2.0;
    let top = ROOM + (HEIGHT - 16.0 * TEXT_SCALE) / 2.0 + 2.0;
    for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
        paper.text(name, left + dx, top + dy, RIM, font_image, font);
    }
    paper.text(name, left, top, WHITE, font_image, font);
}

/// the mouse in the game's disc style, one button lit (mock 19 frame 2: 44 x 60 drawn 66 x 90)
fn mouse(paper: &mut Paper, lit: MouseButton) {
    const U: f32 = 1.5;
    let at = |x: f32, y: f32, w: f32, h: f32| [ROOM + x * U, ROOM + y * U, w * U, h * U];
    let body = at(3.0, 4.0, 38.0, 52.0);
    let (radius, half, edge) = (17.0 * U, 1.7 * U, paper.soft);
    paper.shadow(body, [radius; 4], 3.0, 0.0, 0.85);
    paper.cover(RIM, 1.0, grown(body, half + 1.0), |x, y| soft(rounded(grown(body, half), [radius + half; 4], x, y), edge));
    paper.cover(ORANGE, 1.0, body, |x, y| soft(rounded(grown(body, -half), [radius - half; 4], x, y), edge));
    let button = match lit {
        MouseButton::Left => Some((at(4.7, 5.7, 15.8, 16.3), [13.3 * U, 0.0, 0.0, 0.0])),
        MouseButton::Right => Some((at(23.5, 5.7, 15.8, 16.3), [0.0, 13.3 * U, 0.0, 0.0])),
        _ => None,
    };
    if let Some((place, radii)) = button {
        paper.cover(WHITE, 1.0, grown(place, 1.0), |x, y| soft(rounded(place, radii, x, y), edge));
    }
    for line in [at(3.0, 20.6, 38.0, 2.8), at(20.6, 4.0, 2.8, 18.0)] {
        paper.cover(RIM, 1.0, grown(line, 1.0), |x, y| soft(rounded(line, [0.0; 4], x, y), edge));
    }
}

fn grown([left, top, width, height]: [f32; 4], by: f32) -> [f32; 4] {
    [left - by, top - by, width + 2.0 * by, height + 2.0 * by]
}

/// how far a point is from a rounded rectangle's edge, less than 0 inside; radii: top left, top
/// right, bottom right, bottom left
fn rounded([left, top, width, height]: [f32; 4], radii: [f32; 4], x: f32, y: f32) -> f32 {
    let (dx, dy) = (x - left - width / 2.0, y - top - height / 2.0);
    let radius = radii[match (dx < 0.0, dy < 0.0) {
        (true, true) => 0,
        (false, true) => 1,
        (false, false) => 2,
        (true, false) => 3,
    }];
    let (qx, qy) = (dx.abs() - width / 2.0 + radius, dy.abs() - height / 2.0 + radius);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - radius
}

/// how much of a texel a shape covers, by its distance, an edge being `edge` wide
fn soft(distance: f32, edge: f32) -> f32 {
    (0.5 - distance / edge).clamp(0.0, 1.0)
}

/// the alpha of a part of an image (its places as Image says) at a point from 0 to 1 in it: an
/// upscaled one smooth, the game's own with its texels as they are, as the menus draw them
fn alpha(image: &Image, [x, y, w, h]: [f32; 4], u: f32, v: f32) -> f32 {
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return 0.0;
    }
    let read = |image: &Image, x: f32, y: f32| {
        let (x, y) = (x.clamp(0.0, image.width as f32 - 1.0) as usize, y.clamp(0.0, image.height as f32 - 1.0) as usize);
        image.pixels[(y * image.width + x) * 4 + 3] as f32 / 255.0
    };
    let Some(big) = &image.big else { return read(image, x + u * w, y + v * h) };
    let (kx, ky) = (big.width as f32 / image.width as f32, big.height as f32 / image.height as f32);
    let (fx, fy) = ((x + u * w) * kx - 0.5, (y + v * h) * ky - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let row = |y: f32| read(big, x0, y) * (1.0 - tx) + read(big, x0 + 1.0, y) * tx;
    row(y0) * (1.0 - ty) + row(y0 + 1.0) * ty
}

/// a part's colour and alpha, 0-255, at a point from 0 to 1 in it: smooth, the seen texels' colour only
fn colour(image: &Image, [x, y, w, h]: [f32; 4], u: f32, v: f32) -> [f32; 4] {
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return [0.0; 4];
    }
    let from = image.big.as_deref().unwrap_or(image);
    let [kx, ky] = [from.width as f32 / image.width as f32, from.height as f32 / image.height as f32];
    let (fx, fy) = ((x + u * w) * kx - 0.5, (y + v * h) * ky - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let mut sum = [0.0f32; 4];
    for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        // not past the part: the next one is beside it
        let at = |to: f32, low: f32, side: f32, k: f32| to.clamp((low * k).ceil(), ((low + side) * k - 1.0).max(0.0)) as usize;
        let (column, row) = (at(x0 + dx, x, w, kx), at(y0 + dy, y, h, ky));
        let share = (1.0 - (fx - x0 - dx).abs()) * (1.0 - (fy - y0 - dy).abs());
        let texel = &from.pixels[(row * from.width + column) * 4..][..4];
        let seen = share * texel[3] as f32;
        for channel in 0..3 {
            sum[channel] += seen * texel[channel] as f32;
        }
        sum[3] += seen;
    }
    if sum[3] > 0.0 {
        for channel in 0..3 {
            sum[channel] /= sum[3];
        }
    }
    sum
}

/// a sign being drawn, in 1080p units from its top left
struct Paper {
    width: usize,
    height: usize,
    /// texels for each unit
    density: [f32; 2],
    /// an edge's width in units, a texel
    soft: f32,
    /// colour 0-255, alpha 0-1
    texels: Vec<[f32; 4]>,
}

impl Paper {
    fn new(size: [f32; 2], density: [f32; 2]) -> Paper {
        let side = |i: usize| (size[i] * density[i]).round().max(1.0) as usize;
        let (width, height) = (side(0), side(1));
        let density = [width as f32 / size[0], height as f32 / size[1]];
        Paper { width, height, density, soft: 1.0 / density[0].min(density[1]), texels: vec![[0.0; 4]; width * height] }
    }

    /// lays a colour over a part (left, top, width, height), as much as `covers` says at each point
    fn cover(&mut self, colour: [u8; 3], opacity: f32, [left, top, width, height]: [f32; 4], covers: impl Fn(f32, f32) -> f32) {
        let texels = |from: f32, side: f32, density: f32, most: usize| {
            let at = |unit: f32| (unit * density).max(0.0) as usize;
            at(from).min(most)..(at(from + side) + 1).min(most)
        };
        let columns = texels(left, width, self.density[0], self.width);
        for (row, column) in texels(top, height, self.density[1], self.height).flat_map(|row| columns.clone().map(move |column| (row, column))) {
            let texel = &mut self.texels[row * self.width + column];
            let over = covers((column as f32 + 0.5) / self.density[0], (row as f32 + 0.5) / self.density[1]) * opacity;
            if over <= 0.0 {
                continue;
            }
            let whole = over + texel[3] * (1.0 - over);
            for channel in 0..3 {
                texel[channel] = (colour[channel] as f32 * over + texel[channel] * texel[3] * (1.0 - over)) / whole;
            }
            texel[3] = whole;
        }
    }

    /// the dark soft edge round the game's discs
    fn shadow(&mut self, body: [f32; 4], radii: [f32; 4], blur: f32, spread: f32, opacity: f32) {
        self.cover([0; 3], 191.0 / 255.0 * opacity, grown(body, blur + spread), |x, y| {
            let t = soft(rounded(body, radii, x, y) - spread, 2.0 * blur);
            t * t * (3.0 - 2.0 * t)
        });
    }

    /// a name in the game's font, its line's top left at x, y
    fn text(&mut self, name: &str, x: f32, y: f32, colour: [u8; 3], image: &Image, font: &Font) {
        self.written(name, [x, y], TEXT_SCALE, colour, font, |part, u, v| alpha(image, part, u, v));
    }

    /// as the game draws its texts, smooth in its own graphics too
    fn words(&mut self, words: &str, at: [f32; 2], scale: f32, ink: [u8; 3], image: &Image, font: &Font) {
        self.written(words, at, scale, ink, font, |part, u, v| self::colour(image, part, u, v)[3] / 255.0);
    }

    fn written(&mut self, words: &str, [x, y]: [f32; 2], scale: f32, colour: [u8; 3], font: &Font, alpha: impl Fn([f32; 4], f32, f32) -> f32) {
        let line = font.line_height as f32;
        let mut pen = x;
        for glyph in words.chars().filter_map(|c| font.glyph(c)) {
            let (left, width) = (pen, glyph.width as f32);
            let part = [glyph.x as f32, glyph.y as f32, width, line];
            self.cover(colour, 1.0, [left, y, width * scale, line * scale], |px, py| alpha(part, (px - left) / (width * scale), (py - y) / (line * scale)));
            pen += glyph.advance as f32 * scale;
        }
    }

    /// a key's or a shoulder button's plate in the colours of the game's sheet of buttons; its edge is inside
    fn plate(&mut self, body: [f32; 4], radii: [f32; 4]) {
        let edge = self.soft;
        let inner = grown(body, -2.5);
        self.cover(SCOPE_LINE, 1.0, grown(body, 1.0), |x, y| soft(rounded(body, radii, x, y), edge));
        self.cover(SCOPE_BODY, 1.0, body, |x, y| soft(rounded(inner, radii.map(|radius| (radius - 2.5).max(0.0)), x, y), edge));
    }

    /// a picture's part laid over a place: its colour and alpha (0-255) at a point
    fn picture(&mut self, [left, top, width, height]: [f32; 4], at: impl Fn(f32, f32) -> [f32; 4]) {
        let [across, down] = self.density;
        for row in (top * down).max(0.0) as usize..(((top + height) * down) as usize + 1).min(self.height) {
            for column in (left * across).max(0.0) as usize..(((left + width) * across) as usize + 1).min(self.width) {
                let [r, g, b, a] = at((column as f32 + 0.5) / across, (row as f32 + 0.5) / down);
                let (over, texel) = (a / 255.0, &mut self.texels[row * self.width + column]);
                let whole = over + texel[3] * (1.0 - over);
                if over <= 0.0 {
                    continue;
                }
                for (channel, colour) in [r, g, b].into_iter().enumerate() {
                    texel[channel] = (colour * over + texel[channel] * texel[3] * (1.0 - over)) / whole;
                }
                texel[3] = whole;
            }
        }
    }

    fn done(self, size: [f32; 2]) -> Drawn {
        let texels = self.texels.iter().map(|&[r, g, b, a]| [r, g, b, a * 255.0].map(|c| c.round().clamp(0.0, 255.0) as u8)).collect();
        Drawn { width: self.width as u32, height: self.height as u32, texels, size }
    }
}
