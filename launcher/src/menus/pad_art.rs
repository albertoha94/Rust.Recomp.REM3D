//! The PS5, Switch and Steam Deck controllers (mock 20): their pictures on the help screen, their
//! icons on the control scheme notice, and the signs on their buttons. Drawings of ours, made for
//! RE4's controls picture, in this game's orange: art/*.png, from the art/*.svg beside them. The
//! Xbox controller is drawn in code (help.rs, menus.rs).

use std::cell::OnceCell;

use zakuro::egui::{self, Color32, Pos2, Shape, TextureHandle, TextureOptions};
use zakuro::PadKind;

use super::{rgba, Align, Canvas, Image, Textures, ACCENT, ACCENT_HI, INK, PT};

/// a controller's picture, its places in the drawing's own units
struct Art {
    picture: &'static [u8],
    icon: &'static [u8],
    /// the drawing's left, top, width and height
    bounds: [f32; 4],
    /// 1080p units a unit of the drawing is on the help screen
    k: f32,
    /// the middle of the face buttons at the bottom, right, left and top, and how big they are
    faces: [[f32; 2]; 4],
    face: f32,
    /// the letters printed on them, none on the PS5's, whose shapes are in the picture
    letters: Option<([&'static str; 4], f32)>,
    sticks: [[f32; 2]; 2],
    stick: f32,
    /// the left trigger's and shoulder's outlines, in the picture's pixels (2 k a unit); the right
    /// ones are their mirror images
    trigger: &'static [[f32; 2]],
    shoulder: &'static [[f32; 2]],
}

/// a picture's pixels for each 1080p unit
const DENSE: f32 = 2.0;

const PS5: Art = Art {
    picture: include_bytes!("../../art/ps5.png"),
    icon: include_bytes!("../../art/ps5_icon.png"),
    bounds: [-83.0, -45.5, 166.0, 86.0],
    k: 3.6,
    faces: [[47.35, 9.98], [57.7, -0.37], [37.0, -0.37], [47.35, -10.72]],
    face: 5.4,
    letters: None,
    sticks: [[-23.18, 17.26], [23.18, 17.26]],
    stick: 8.9,
    trigger: &[[183.0, 89.0], [250.0, 77.0], [318.0, 77.0], [315.0, 44.0], [300.0, 21.0], [275.0, 10.0], [245.0, 15.0], [218.0, 35.0], [196.0, 64.0]],
    shoulder: &[[161.0, 148.0], [232.0, 157.0], [316.0, 164.0], [321.0, 124.0], [321.0, 79.0], [250.0, 79.0], [183.0, 91.0], [168.0, 118.0]],
};

const SWITCH: Art = Art {
    picture: include_bytes!("../../art/switch.png"),
    icon: include_bytes!("../../art/switch_icon.png"),
    bounds: [-86.5, -49.5, 173.0, 96.0],
    k: 3.25,
    faces: [[43.05, 16.4], [55.76, 8.2], [30.34, 8.2], [43.05, 0.0]],
    face: 5.5,
    letters: Some((["B", "A", "Y", "X"], 2.0)),
    sticks: [[-45.1, 4.92], [19.27, 25.42]],
    stick: 9.2,
    trigger: &[[161.0, 98.0], [193.0, 107.0], [266.0, 113.0], [331.0, 122.0], [387.0, 121.0], [364.0, 53.0], [283.0, 20.0], [206.0, 38.0]],
    shoulder: &[[133.0, 155.0], [168.0, 107.0], [266.0, 115.0], [397.0, 133.0], [402.0, 158.0], [385.0, 151.0], [260.0, 150.0], [150.0, 156.0]],
};

const DECK: Art = Art {
    picture: include_bytes!("../../art/deck.png"),
    icon: include_bytes!("../../art/deck_icon.png"),
    bounds: [-100.5, -34.5, 201.0, 68.0],
    k: 4.5,
    faces: [[86.63, -4.14], [93.13, -8.18], [81.37, -7.84], [87.53, -11.54]],
    face: 3.2,
    letters: Some((["A", "B", "X", "Y"], 1.5)),
    sticks: [[-68.15, -5.04], [67.93, -5.04]],
    stick: 6.8,
    trigger: &[[48.0, 97.0], [49.0, 66.0], [74.0, 30.0], [117.0, 9.0], [174.0, 14.0], [225.0, 45.0], [248.0, 75.0], [202.0, 74.0], [111.0, 76.0]],
    shoulder: &[[24.0, 128.0], [49.0, 98.0], [111.0, 78.0], [202.0, 76.0], [304.0, 84.0], [291.0, 131.0], [133.0, 136.0], [37.0, 152.0]],
};

/// the Deck's help says what its trackpads do. Off while they do nothing of their own (the user,
/// 2026-12-27); on again once docs/DESIGN-CONTROLLERS.md's trackpads are built
const TRACKPAD_LABELS: bool = false;

/// the Deck's trackpads
const TRACKPADS: [[f32; 2]; 2] = [[-68.38, 6.5], [68.49, 6.5]];

fn art(kind: PadKind) -> Option<&'static Art> {
    match kind {
        PadKind::Xbox => None,
        PadKind::Ps5 => Some(&PS5),
        PadKind::Switch => Some(&SWITCH),
        PadKind::Deck => Some(&DECK),
    }
}

/// the pictures, each read when it's first drawn
#[derive(Default)]
pub(super) struct PadTextures {
    pictures: [OnceCell<TextureHandle>; 3],
    icons: [OnceCell<TextureHandle>; 3],
    signs: OnceCell<TextureHandle>,
}

fn index(kind: PadKind) -> usize {
    match kind {
        PadKind::Xbox | PadKind::Ps5 => 0,
        PadKind::Switch => 1,
        PadKind::Deck => 2,
    }
}

/// a PNG of ours: RGBA, `dense` pixels for each unit of its places
pub(super) fn read(png: &[u8], dense: f32) -> Image {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().expect("a PNG of ours");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a small one")];
    let info = reader.next_frame(&mut pixels).expect("a whole one");
    assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
    pixels.truncate(info.buffer_size());
    let (width, height) = (info.width as usize, info.height as usize);
    let of = |side: usize| (side as f32 / dense).round() as usize;
    Image { width: of(width), height: of(height), pixels: Vec::new(), big: Some(Box::new(Image { width, height, pixels, big: None })) }
}

fn loaded<'a>(cell: &'a OnceCell<TextureHandle>, canvas: &Canvas, name: &str, png: &[u8], dense: f32) -> &'a TextureHandle {
    cell.get_or_init(|| super::upload(canvas.painter.ctx(), name, &read(png, dense), TextureOptions::LINEAR))
}

/// a sign's cell is this many of its units wide and high
pub(super) const SIGN: f32 = 7.0;
const SIGNS: &[u8] = include_bytes!("../../art/signs.png");

/// the signs' picture, 24 wide each in its places
pub(super) fn signs() -> Image {
    read(SIGNS, 8.0)
}

impl Canvas {
    /// a button's sign (labels::Look::Sign) with its middle at cx, cy, `unit` to each of its units
    pub(super) fn sign(&self, textures: &Textures, sign: usize, cx: f32, cy: f32, unit: f32, colour: Color32) {
        let texture = loaded(&textures.pads.signs, self, "rem3d signs", SIGNS, 8.0);
        let side = SIGN * unit;
        self.part(texture, [sign as f32 * 24.0, 0.0, 24.0, 24.0], cx - side / 2.0, cy - side / 2.0, side, side, colour);
    }

    /// the notice's icon of a controller other than Xbox's, over the whole plate (132 x 87); false
    /// for Xbox's
    pub(super) fn pad_icon(&self, textures: &Textures, kind: PadKind, x: f32, y: f32, tint: Color32) -> bool {
        let Some(art) = art(kind) else { return false };
        let texture = loaded(&textures.pads.icons[index(kind)], self, &format!("rem3d {kind:?} icon"), art.icon, 3.0);
        self.part(texture, [0.0, 0.0, 132.0, 87.0], x, y, 132.0, 87.0, tint);
        true
    }

    /// a controller other than Xbox's on the help screen, the middle of its place at cx and its
    /// panel's top at py, the parts not used dim (`on`: by place, in the Xbox controller's names);
    /// `trackpads`: what the Deck's do
    pub(super) fn pad_picture(&self, textures: &Textures, kind: PadKind, cx: f32, py: f32, on: &dyn Fn(&str) -> bool, trackpads: bool) {
        let Some(art) = art(kind) else { return };
        let [left, top, w, h] = art.bounds;
        let (x, y) = (cx - w * art.k / 2.0, py + 10.0 + (314.0 - h * art.k) / 2.0);
        let texture = loaded(&textures.pads.pictures[index(kind)], self, &format!("rem3d {kind:?}"), art.picture, DENSE);
        let [tw, th] = super::size(texture).map(|side| side as f32);
        self.part(texture, [0.0, 0.0, tw, th], x, y, tw, th, Color32::WHITE);
        let suited = self.suited(texture, tw, tw);
        // a part again, darker, over itself: an outline that has its middle inside
        let dim = |outline: &[[f32; 2]]| {
            let tint = Color32::from_rgb(112, 88, 66);
            let mut mesh = egui::Mesh::with_texture(suited);
            let n = outline.len() as u32;
            let middle = [0, 1].map(|i| outline.iter().map(|p| p[i]).sum::<f32>() / n as f32);
            for &[px, py] in std::iter::once(&middle).chain(outline) {
                mesh.vertices.push(egui::epaint::Vertex { pos: self.pos(x + px, y + py), uv: Pos2::new(px / tw, py / th), color: tint });
            }
            for i in 0..n {
                mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
            }
            self.painter.add(Shape::mesh(mesh));
        };
        let place = |[px, py]: [f32; 2]| [(px - left) * art.k, (py - top) * art.k];
        let round = |at: [f32; 2], r: f32| {
            let [cx, cy] = place(at);
            dim(&(0..40).map(|i| (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [cx + r * art.k * c, cy + r * art.k * s]).collect::<Vec<_>>());
        };
        for (names, outline) in [(["LT", "RT"], art.trigger), (["LB", "RB"], art.shoulder)] {
            for (right, name) in names.into_iter().enumerate() {
                if !on(name) {
                    dim(&outline.iter().map(|&[px, py]| [if right == 1 { w * art.k - px / DENSE } else { px / DENSE }, py / DENSE]).collect::<Vec<_>>());
                }
            }
        }
        for (name, at) in ["LS", "RS"].into_iter().zip(art.sticks) {
            if !on(name) {
                round(at, art.stick);
            }
        }
        for (i, (name, at)) in ["A", "B", "X", "Y"].into_iter().zip(art.faces).enumerate() {
            if !on(name) {
                round(at, art.face);
            }
            if let Some((letters, scale)) = art.letters {
                let [px, py] = place(at);
                self.text(&textures.opt, letters[i], x + px + 1.0, y + py - 8.0 * scale + 1.0, scale, rgba(INK, 1.0), Align::Center, false, false);
            }
        }
        if TRACKPAD_LABELS && trackpads && kind == PadKind::Deck {
            let [l, r] = TRACKPADS.map(|at| place(at)).map(|[px, py]| [x + px, y + py]);
            self.trackpad(textures, "L", l, x - 26.0, true, &["Tap: Weapon,", "Grenade, Dash"]);
            self.trackpad(textures, "R", r, x + w * art.k + 26.0, false, &["Aim (hold L2)"]);
        }
    }

    /// what one of the Deck's trackpads does: its sign beside the picture, ending at `edge`, the
    /// words beyond it, and a line to a dot on the trackpad
    fn trackpad(&self, textures: &Textures, letter: &str, [tx, ty]: [f32; 2], edge: f32, left: bool, lines: &[&str]) {
        const SIDE: f32 = 48.0;
        const SCALE: f32 = 2.5;
        const LINE: f32 = 40.0;
        let x = if left { edge - SIDE } else { edge };
        self.fill(tx.min(edge), ty - PT / 2.0, (tx - edge).abs(), PT, rgba(ACCENT_HI, 1.0));
        self.painter.circle(self.pos(tx, ty), 5.0 * self.k, rgba(ACCENT_HI, 1.0), egui::Stroke::new(2.0 * self.k, rgba(INK, 1.0)));
        let u = SIDE / 13.0;
        for (inset, r, colour) in [(0.0, 3.0, ACCENT_HI), (1.1, 2.1, INK), (1.8, 1.5, ACCENT), (2.4, 1.1, INK)] {
            let side = SIDE - 2.0 * inset * u;
            self.painter.rect_filled(self.rect(x + inset * u, ty - side / 2.0, side, side), (r * u * self.k).round() as u8, rgba(colour, 1.0));
        }
        self.text(&textures.opt, letter, x + SIDE / 2.0 + 1.0, ty - 14.0, 1.75, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
        for (i, line) in lines.iter().enumerate() {
            let y = ty - lines.len() as f32 * LINE / 2.0 + i as f32 * LINE;
            let width = textures.eng.font.width(line) * SCALE;
            let from = if left { x - 12.0 - width } else { x + SIDE + 12.0 };
            self.text(&textures.eng, line, from, y, SCALE, rgba(ACCENT, 1.0), Align::Left, true, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_are_as_large_as_their_places_say() {
        for art in [&PS5, &SWITCH, &DECK] {
            let picture = read(art.picture, DENSE);
            let [_, _, w, h] = art.bounds;
            // padded to whole blocks of 8 pixels, so they halve evenly
            assert!((0.0..=8.0).contains(&(picture.width as f32 - w * art.k)) && (0.0..=8.0).contains(&(picture.height as f32 - h * art.k)));
            assert!(h * art.k < 314.0, "in its place above the rows");
            for outline in [art.trigger, art.shoulder] {
                assert!(outline.iter().all(|p| p[0] < w * art.k && p[1] < h * art.k), "the left ones");
            }
            let icon = read(art.icon, 3.0);
            assert!(icon.width >= 132 && icon.height >= 87);
        }
        let signs = read(SIGNS, 8.0);
        assert_eq!((signs.width, signs.height), (8 * 24, 24));
    }
}
