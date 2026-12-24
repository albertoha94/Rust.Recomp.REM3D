//! The game's prompts on the keyboard (docs/DESIGN-CONTROLS.md "The game's prompts show the button
//! to press"; mock 19, look B; the user, 2026-12-22: "Approve look B").
//!
//! The game's prompt icon (a disc, its glow and a letter: three draws from its HUD sheet) is left
//! out of the picture by zakuro (zakuro::texture_watch) while the keyboard and mouse were used last,
//! and in its place, at its size, comes a key in the game's disc style: orange, a dark rim, the
//! key's name white with a dark edge; a mouse button as the game's disc-style mouse, the button lit.
//! zakuro says where the game drew the icon in the picture shown now and whether it was left out,
//! so the key follows it each frame, with no frame of both or of neither when the device changes.
//! Which key: the action (pick up, a time bonus, jump down) is E; a grab's letter is the key bound
//! to that 3DS button (Q, R, T, the left mouse button), TYPE C's L, R and D-pad as bound (Shift,
//! the right mouse button, 1-4). overrides/keyboard.c says which 3DS button the icon asked for.
//!
//! On the controller the letter is the one printed on the button that answers, on the controller
//! used last: the game draws it (keyboard.c gives it pad.rs's letters) as long as it's right. The
//! game asks for it once, as the icon appears, so after a change of controller the right letter
//! comes from the game's own sheet over its disc; so does the action's over the item panel's fixed
//! one. The PS5's shapes, which the game doesn't have, are drawn dark on its disc, as its letters
//! are (mock 20; the user, 2026-12-23: "Approve, dark shapes").
//! Drawn first on our menus' layer: under everything of ours, over the game's picture.

use zakuro::egui::{self, epaint::Shadow, Color32, CornerRadius, Pos2, Stroke};
use zakuro::texture_watch::{Seen, Watched};
use zakuro::{Bind, MouseButton, PadKind, Scheme};

use super::{rgba, Align, Canvas, Textures, WHITE};
use crate::pad;

/// the game's HUD sheet the icon comes from, 512 x 256: its first bytes' fingerprint (zakuro)
const SHEET: (u32, u32, u64) = (512, 256, 0x8416_08CD_CF3C_5896);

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

// look B (mock 19), in 1080p units for the face buttons' disc
const HEIGHT: f32 = 90.0;
const ORANGE: [u8; 3] = [222, 89, 0];
const RIM: [u8; 3] = [10, 5, 0];
/// the game's letter on its disc
const LETTER: [u8; 3] = [20, 12, 6];
/// a PS5 shape's unit on the disc (mock 20)
const SHAPE: f32 = 8.6;
const TEXT_SCALE: f32 = 4.5;
const PLUS_SCALE: f32 = 3.5;

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Key(String),
    Mouse(MouseButton),
}

fn cell_holds(cell: [f32; 4], uv: [f32; 4]) -> bool {
    Watched { width: 0, height: 0, fingerprint: 0, cells: vec![cell], hide: false, hide_also: Vec::new() }.holds(uv)
}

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
    /// TYPE A
    type_a: bool,
}

impl Now {
    fn read() -> Now {
        // help.rs SLOT_PLACE: the control type in its second byte
        Now { letters: zakuro::frontend_value(pad::SLOT_PROMPT_LETTERS), type_a: zakuro::frontend_value(63) >> 8 & 0xFF == 0 }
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

/// the place in labels::Look::Sign of the PS5's shape for a letter
fn shape(letter: u32) -> Option<usize> {
    [A, B, X, Y].iter().position(|&other| other == letter)
}

/// which background a draw is, and the height of its body on the upright screen at the size
/// the face buttons' disc is 90 px (its whole draw, glow and all, 32 units high: the disc is 20)
fn background(seen: &Seen) -> Option<f32> {
    let inside = |cell: [f32; 4]| cell_holds(cell, seen.uv);
    if inside(ROUND) {
        Some(32.0)
    } else if inside(SQUARE) {
        Some(24.0)
    } else if inside(CROSS) {
        Some(34.0)
    } else {
        None
    }
}

/// the game's button a letter draw shows, by its cell (and for the D-pad's arrows, where on the
/// cross it sits)
fn letter(seen: &Seen, under: &Seen) -> Option<u32> {
    let near = |a: f32, b: f32| (a - b).abs() < 0.004;
    let holds = |cell: [f32; 4]| cell_holds(cell, seen.uv);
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

/// what goes in the icon's place: E for the button E holds (the action, and a grab asking for
/// it: E answers both), otherwise the key bound to the game's button
fn parts(meant: Meant, action_got: u32, bound: impl Fn(&str) -> Option<Bind>, name: impl Fn(&str) -> String) -> Option<Vec<Part>> {
    if meant.action || meant.button == action_got {
        return Some(vec![Part::Key("E".into())]);
    }
    let button = console_name(meant.button)?;
    Some(vec![match bound(button) {
        Some(Bind::Mouse(mouse @ (MouseButton::Left | MouseButton::Right))) => Part::Mouse(mouse),
        Some(_) => Part::Key(name(button)),
        // nothing on it: the game's own letter
        None => Part::Key(button.trim_start_matches("D-pad ").chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_default()),
    }])
}

/// each frame, first thing: the keys over the game's prompt icons (keyboard), the letters swapped
/// or drawn as shapes (controller), and what zakuro leaves out of the next picture
pub(super) fn paint(ctx: &egui::Context, textures: &Textures, scheme: Scheme) {
    let keyboard = scheme == Scheme::Keyboard;
    let (icon, action) = (zakuro::frontend_value(SLOT_ICON), zakuro::frontend_value(SLOT_ACTION));
    let (kind, now) = (zakuro::pad_kind(), Now::read());
    zakuro::texture_watch::watch(Some(Watched {
        width: SHEET.0,
        height: SHEET.1,
        fingerprint: SHEET.2,
        cells: vec![ROUND, SQUARE, CROSS, FACES, SHOULDERS, ARROWS],
        hide: keyboard,
        hide_also: [A, B, X, Y].into_iter().filter(|&letter| !keyboard && (kind == PadKind::Ps5 || swapped(letter, icon, action, now).is_some())).filter_map(face_cell).collect(),
    }));
    let action_got = if action & ICON_SET != 0 { action & 0xFFFF } else { Y };
    // the picture shown now: its icons were left out, or are there
    let (seen, _) = zakuro::texture_watch::shown();
    let canvas = on_picture(ctx);
    let width = zakuro::top_screen_width();
    let backgrounds = seen.iter().filter(|seen| background(seen).is_some());
    for (i, under) in backgrounds.clone().enumerate() {
        let body = background(under).unwrap_or(32.0);
        // a background is drawn twice (glow, body): once for both
        if backgrounds.clone().take(i).any(|other| other.rect == under.rect) {
            continue;
        }
        let inside = |seen: &&Seen| {
            let [x, y] = [(seen.rect[0] + seen.rect[2]) / 2.0, (seen.rect[1] + seen.rect[3]) / 2.0];
            x >= under.rect[0] && x <= under.rect[2] && y >= under.rect[1] && y <= under.rect[3]
        };
        let Some((glyph, shown)) = seen.iter().filter(|seen| background(seen).is_none()).filter(inside).find_map(|seen| letter(seen, under).map(|shown| (seen, shown))) else { continue };
        let meant = meant(shown, icon, action);
        if under.hidden {
            // the keyboard's key
            let Some(parts) = parts(meant, action_got, zakuro::console_bind, super::key_name) else { continue };
            let scale = (under.rect[3] - under.rect[1]) / body;
            let [x, y] = [(under.rect[0] + under.rect[2]) / 2.0, (under.rect[1] + under.rect[3]) / 2.0];
            canvas.prompt_key(textures, &parts, x * width / 400.0 * 4.5, y * 4.5, scale, under.alpha.clamp(0.0, 1.0));
        } else if glyph.hidden {
            // the controller's letter, from the game's own sheet, or its shape
            let letter = swapped(shown, icon, action, now).unwrap_or(shown);
            if let Some(shape) = shape(letter).filter(|_| kind == PadKind::Ps5) {
                let scale = (under.rect[3] - under.rect[1]) / body;
                let [x, y] = [(under.rect[0] + under.rect[2]) / 2.0, (under.rect[1] + under.rect[3]) / 2.0];
                canvas.sign(textures, shape, x * width / 400.0 * 4.5, y * 4.5, SHAPE * scale, rgba(LETTER, glyph.alpha.clamp(0.0, 1.0)));
                continue;
            }
            canvas.sheet_letter(ctx, glyph, letter, width);
        }
    }
}

/// 1080p units over the game's picture: its height is 1080, its left edge 0 (the top screen's
/// shape fitted to the window and centred)
fn on_picture(ctx: &egui::Context) -> Canvas {
    let screen = ctx.content_rect();
    let width = zakuro::top_screen_width();
    let s = (screen.width() / width).min(screen.height() / 240.0);
    let origin = Pos2::new(screen.center().x - width * s / 2.0, screen.center().y - 120.0 * s);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("rem3d menus")));
    Canvas { painter, origin, k: s / 4.5 }
}

impl Canvas {
    /// a face button letter from the game's HUD sheet, where the game drew another
    fn sheet_letter(&self, ctx: &egui::Context, glyph: &Seen, letter: u32, width: f32) {
        let (Some(cell), Some(texture)) = (face_cell(letter), sheet_texture(ctx)) else { return };
        let to = |x: f32, y: f32| self.pos(x * width / 400.0 * 4.5, y * 4.5);
        let rect = egui::Rect::from_min_max(to(glyph.rect[0], glyph.rect[1]), to(glyph.rect[2], glyph.rect[3]));
        // the texture's rows run from the bottom (v 0)
        let uv = egui::Rect::from_min_max(Pos2::new(cell[0], 1.0 - cell[3]), Pos2::new(cell[2], 1.0 - cell[1]));
        // the game's letters are white in the sheet, drawn dark on the disc
        self.painter.image(texture.id(), rect, uv, rgba(LETTER, glyph.alpha.clamp(0.0, 1.0)));
    }

    /// a prompt's key(s) centred on x, y, at scale times the disc's size, faded to opacity
    fn prompt_key(&self, textures: &Textures, parts: &[Part], x: f32, y: f32, scale: f32, opacity: f32) {
        let font = &textures.eng;
        let height = HEIGHT * scale;
        let key_width = |name: &str| if name.chars().count() == 1 { height } else { (font.font.width(name) * TEXT_SCALE + 55.0) * scale }.max(height);
        let plus = font.font.width("+") * PLUS_SCALE * scale;
        let width_of = |part: &Part| match part {
            Part::Key(name) => key_width(name),
            Part::Mouse(_) => 66.0 * scale,
        };
        let all: f32 = parts.iter().map(width_of).sum::<f32>() + (parts.len().saturating_sub(1)) as f32 * (24.0 * scale + plus);
        let (mut left, top) = (x - all / 2.0, y - height / 2.0);
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                self.text(font, "+", left + 12.0 * scale + plus / 2.0, top + (height - 16.0 * PLUS_SCALE * scale) / 2.0, PLUS_SCALE * scale, rgba(WHITE, opacity), Align::Center, true, false);
                left += 24.0 * scale + plus;
            }
            match part {
                Part::Key(name) => self.disc_key(textures, name, left, top, key_width(name), height, scale, opacity),
                Part::Mouse(mouse) => self.disc_mouse(*mouse, left, top, scale, opacity),
            }
            left += width_of(part);
        }
    }

    /// a key in the game's disc style
    #[allow(clippy::too_many_arguments)]
    fn disc_key(&self, textures: &Textures, name: &str, x: f32, y: f32, w: f32, h: f32, scale: f32, opacity: f32) {
        let rect = self.rect(x, y, w, h);
        let radius = CornerRadius::same((22.0 * scale * self.k).round().clamp(0.0, 255.0) as u8);
        self.painter.add(shadow(5.0 * scale * self.k, 2.0 * scale * self.k, opacity).as_shape(rect, radius));
        self.painter.rect(rect, radius, rgba(ORANGE, opacity), Stroke::new(5.0 * scale * self.k, rgba(RIM, opacity)), egui::StrokeKind::Inside);
        let (cx, top, size) = (x + w / 2.0 + 2.0 * scale, y + (h - 16.0 * TEXT_SCALE * scale) / 2.0 + 2.0 * scale, TEXT_SCALE * scale);
        for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
            self.text(&textures.eng, name, cx + dx * scale, top + dy * scale, size, rgba(RIM, opacity), Align::Center, false, false);
        }
        self.text(&textures.eng, name, cx, top, size, rgba(WHITE, opacity), Align::Center, false, false);
    }

    /// the mouse in the game's disc style, one button lit (mock 19 frame 2: 44 x 60 drawn 66 x 90)
    fn disc_mouse(&self, lit: MouseButton, x: f32, y: f32, scale: f32, opacity: f32) {
        let u = 1.5 * scale;
        let at = |px: f32, py: f32, pw: f32, ph: f32| self.rect(x + px * u, y + py * u, pw * u, ph * u);
        let round = |r: f32| (r * u * self.k).round().clamp(0.0, 255.0) as u8;
        let body = at(3.0, 4.0, 38.0, 52.0);
        self.painter.add(shadow(3.0 * scale * self.k, 0.0, opacity * 0.85).as_shape(body, CornerRadius::same(round(17.0))));
        self.painter.rect(body, CornerRadius::same(round(17.0)), rgba(ORANGE, opacity), Stroke::new(3.4 * u * self.k, rgba(RIM, opacity)), egui::StrokeKind::Middle);
        let white = rgba(WHITE, opacity);
        match lit {
            MouseButton::Left => {
                self.painter.rect_filled(at(4.7, 5.7, 15.8, 16.3), CornerRadius { nw: round(13.3), ..Default::default() }, white);
            }
            MouseButton::Right => {
                self.painter.rect_filled(at(23.5, 5.7, 15.8, 16.3), CornerRadius { ne: round(13.3), ..Default::default() }, white);
            }
            _ => {}
        }
        let line = Stroke::new(2.8 * u * self.k, rgba(RIM, opacity));
        self.painter.line_segment([self.pos(x + 3.0 * u, y + 22.0 * u), self.pos(x + 41.0 * u, y + 22.0 * u)], line);
        self.painter.line_segment([self.pos(x + 22.0 * u, y + 4.0 * u), self.pos(x + 22.0 * u, y + 22.0 * u)], line);
    }
}

/// the game's HUD sheet as zakuro read it, once per copy it read
fn sheet_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    static SHEET_TEXTURE: std::sync::Mutex<Option<(usize, egui::TextureHandle)>> = std::sync::Mutex::new(None);
    let pixels = zakuro::texture_watch::pixels()?;
    let mut cached = SHEET_TEXTURE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let key = std::sync::Arc::as_ptr(&pixels) as usize;
    if cached.as_ref().is_none_or(|(at, _)| *at != key) {
        let image = egui::ColorImage::from_rgba_unmultiplied([pixels.width as usize, pixels.height as usize], &pixels.rgba);
        *cached = Some((key, ctx.load_texture("rem3d prompt sheet", image, egui::TextureOptions::LINEAR)));
    }
    cached.as_ref().map(|(_, texture)| texture.clone())
}

/// the dark soft edge round the game's discs
fn shadow(blur: f32, spread: f32, opacity: f32) -> Shadow {
    Shadow { offset: [0, 0], blur: blur.round().clamp(0.0, 255.0) as u8, spread: spread.round().clamp(0.0, 255.0) as u8, color: Color32::from_black_alpha((191.0 * opacity) as u8) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(rect: [f32; 4], uv: [f32; 4]) -> Seen {
        Seen { rect, uv, alpha: 1.0, hidden: true }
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
        let name = |button: &str| match button {
            "A" => "Q",
            "B" => "R",
            "X" => "T",
            "L" => "Shift",
            "D-pad up" => "1",
            _ => "?",
        }
        .to_owned();
        let key = |name: &str| Some(vec![Part::Key(name.into())]);
        let part = |shown, icon, action| {
            let action_got = if action & SET != 0 { action & 0xFFFF } else { Y };
            parts(meant(shown, icon, action), action_got, keys, name)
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
    }

    #[test]
    fn a_letter_is_swapped_only_where_another_answers_now() {
        let now = |kind, layout| Now { letters: pad::prompt_letters(|_| None, layout, kind).0, type_a: layout };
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
}
