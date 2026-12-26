//! The loading screen (approved mock: screenshots/mock/m7/21_loading.html, version B;
//! docs/DESIGN-LOADING.md), over the game's while it loads: for a mission the stage, its number and
//! name on the left, who is going with what on the right, as the hub has them; for the hub only the
//! plain backdrop. Over both the game's circuit lines in orange, and NOW LOADING.
//!
//! overrides/loading.c says when, and hands over the mission and the character in the hub's slots.
//! It fades in and out, takes no input, and the game never waits for it: a load over before the
//! fade in is goes out from there. What moves goes by the clock.

use std::collections::HashMap;
use std::time::Instant;

use zakuro::egui::{self, Color32, Pos2, Shape, TextureHandle};

use super::super::screens::Fade;
use super::super::{rgba, size, Canvas, Textures, ACCENT, ACCENT_HI, BLACK, WHITE};
use super::art::{Art, Pictures};
use super::draw::{cut_by, mix, Layout, Point, Scene, GAP};
use super::person::one_line;
use super::{smooth, Button, Texts, View};

/// LOAD_* | how many there were << 8 (overrides/loading.c)
const SLOT_LOAD: usize = 96;
const LOAD_MISSION: u32 = 2;

/// the band the lines run in: its height, how far its top is from the screen's bottom
const BAND: f32 = 108.0;
const BAND_UP: f32 = 150.0;
/// a texel of loading_ID_GSM on screen
const TEXEL: f32 = 4.5;
/// the squares along the lines: y in the band, size, strength, speed a second, where they start
const SQUARES: [[f32; 5]; 4] = [[-13.0, 22.0, 0.55, -260.0, 1254.0], [63.0, 18.0, 0.4, 330.0, 306.0], [14.0, 32.0, 1.0, 470.0, 1790.0], [99.0, 27.0, 0.8, -560.0, 1890.0]];
/// the band dims under NOW LOADING: from, to, to how much; from the right edge
const DIMS: [f32; 2] = [960.0, 660.0];
const DIMMED: f32 = 0.14;

/// a mission's load
struct Mission {
    view: View,
    texts: Texts,
    /// the last mission of a level: the game writes its number in orange
    hot: bool,
    pictures: Option<Pictures>,
    /// the pictures', which come in later when they weren't made yet
    fade: Fade,
}

pub(super) struct Loading {
    fade: Fade,
    now_loading: String,
    last: u32,
    since: Option<Instant>,
    mission: Option<Mission>,
}

impl Loading {
    pub(super) fn new(messages: &HashMap<String, String>) -> Loading {
        Loading { fade: Fade::default(), now_loading: one_line(messages, "now_loading"), last: 0, since: None, mission: None }
    }

    /// whether there is anything to draw
    pub(super) fn update(&mut self, now: Instant, messages: &HashMap<String, String>, art: &mut Art, ctx: &egui::Context) -> bool {
        let slot = zakuro::frontend_value(SLOT_LOAD);
        let on = slot != 0;
        if on && slot != self.last {
            // what loads now, also when the last one's still going out
            self.mission = None;
            self.since.get_or_insert(now);
        }
        self.last = slot;
        self.fade.set(now, on);
        if on && slot & 0xFF == LOAD_MISSION {
            let view = View::read();
            if self.mission.as_ref().is_none_or(|mission| mission.view != view) {
                self.mission = Some(Mission { view, texts: Texts::new(messages, &view), hot: hot(messages, &view), pictures: None, fade: Fade::default() });
            }
        }
        if let Some(mission) = &mut self.mission {
            // never waited for
            let (stage, weapons, person) = (mission.view.stage(), mission.view.weapons as usize, mission.view.person());
            if mission.pictures.is_none() && art.prepare(stage, weapons, person) {
                mission.pictures = Some(art.pictures(ctx, stage, weapons, person));
                if self.fade.opacity(now) == 0.0 {
                    mission.fade = Fade::shown(now);
                }
            }
            mission.fade.set(now, mission.pictures.is_some());
        }
        let up = on || self.fade.opacity(now) > 0.0;
        if !up {
            (self.mission, self.since) = (None, None);
        }
        up
    }

    pub(super) fn opacity(&self, now: Instant) -> f32 {
        self.fade.opacity(now)
    }

    pub(super) fn paint(&self, canvas: &Canvas, textures: &Textures, art: &mut Art, now: Instant) {
        if self.fade.opacity(now) == 0.0 {
            return;
        }
        let (layout, own) = Layout::new(canvas);
        let own = own.faded(smooth(self.fade.opacity(now)));
        let (wireframe, lines) = art.loading(own.painter.ctx());
        // under a mission's own only till its pictures are there
        if self.mission.as_ref().is_none_or(|mission| mission.fade.opacity(now) < 1.0) {
            ground(&own, wireframe.as_ref(), None, [0.9, 0.55, 0.28]);
        }
        if let Some(mission) = &self.mission {
            let over = own.faded(smooth(mission.fade.opacity(now)));
            if let Some(pictures) = &mission.pictures {
                ground(&over, Some(&pictures.wireframe), Some(&pictures.back), [0.55, 0.6, 0.3]);
            }
            mission.paint(&own, &over, layout, textures);
        }
        let t = self.since.map_or(0.0, |since| now.saturating_duration_since(since).as_secs_f32());
        let y = layout.h - BAND_UP;
        if let Some(lines) = &lines {
            Band { canvas: &own, y, w: layout.w }.paint(lines, t);
        }
        let width = textures.opt.font.width(&self.now_loading) * 3.0;
        own.say(&textures.opt, &self.now_loading, layout.w - 60.0 - width, y + 30.0, 3.0, rgba(WHITE, 1.0));
    }
}

pub(super) fn hot(messages: &HashMap<String, String>, view: &View) -> bool {
    messages.get(&format!("mission_name_{}{}", view.level + 1, view.number + 1)).is_some_and(|name| super::select::coloured(name).1)
}

/// the left panels' tops and heights: the stage's picture, the mission
fn panels(layout: &Layout) -> [[f32; 2]; 2] {
    let first = 480.0 + layout.y / 2.0;
    [[48.0, first], [48.0 + first + 28.0, 338.0 + layout.y * 0.1]]
}

fn panel(layout: &Layout, [y, h]: [f32; 2]) -> Vec<Point> {
    let right = |y: f32| layout.line(y) + GAP;
    cut_by([[54.0, y], [right(y), y], [right(y + h), y + h], [54.0, y + h]], 30.0)
}

impl Mission {
    /// own: what needs no picture, over: what does, as they come in
    fn paint(&self, own: &Canvas, over: &Canvas, layout: Layout, textures: &Textures) {
        let (white, light) = (rgba(WHITE, 1.0), rgba(ACCENT_HI, 1.0));
        let [first, second] = panels(&layout);
        if let Some(pictures) = &self.pictures {
            let scene = Scene { layout, textures, pictures, view: &self.view, texts: &self.texts, focus: Button::Start, heat: [0.0; 5] };
            scene.side(over, 0.0);
            scene.person(over, &pictures.person, self.view.person(), Color32::WHITE);
            scene.foot(over);
            // the stage's picture fills its panel, dark at its foot
            let points = panel(&layout, first);
            let (left, right) = points.iter().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p[0]), r.max(p[0])));
            let (w, [y, h]) = (right - left, first);
            let k = (w / 150.0).max(h / 70.0);
            let place = [left + (w - 150.0 * k) / 2.0, y + (h - 70.0 * k) * 0.45, 150.0 * k, 70.0 * k];
            over.shade(&points, &[(y, Color32::WHITE), (y + h, Color32::WHITE)], Some((&pictures.stage, place)));
            let dark = |a: f32| rgba([10, 4, 1], a);
            over.shade(&points, &[(y + h * 0.55, dark(0.0)), (y + h, dark(0.55))], None);
            over.outline(&points, 4.0, rgba(ACCENT, 0.8));
        }

        let points = panel(&layout, second);
        let [y, h] = second;
        own.shade(&points, &[(y, rgba([34, 17, 9], 0.8)), (y + h, rgba([12, 6, 3], 0.88))], None);
        own.outline(&points, 3.0, rgba(ACCENT, 0.38));
        let c = layout.y * 0.05;
        // MISSION over LEVEL
        for (i, word) in ["MISSION", self.texts.level.as_str()].into_iter().enumerate() {
            own.say(&textures.opt, word, 92.0, y + 50.0 + 84.0 * i as f32 + c, 4.0, light);
        }
        let colour = if self.hot { rgba(ACCENT, 1.0) } else { white };
        own.say(&textures.opt, &self.texts.mission, 446.0, y + 54.0 + c, 9.0, colour);
        let end = layout.line(y + 246.0) + GAP - 24.0;
        own.fill(92.0, y + 246.0 + c, end - 92.0, 3.0, rgba(ACCENT, 0.5));
        own.say(&textures.eng, &self.texts.stage, 92.0, y + 262.0 + c, 4.0, white);

        let (x, up) = (layout.x + 1010.0, layout.y - 116.0);
        own.say(&textures.eng, &self.texts.character, x, 790.0 + up, 4.0, white);
        if let Some(pictures) = &self.pictures {
            for i in 0..3 {
                over.weapon(&pictures.plate, Some(&pictures.weapons), i, [x + 4.0 + i as f32 * 148.0, 872.0 + up], 136.0);
            }
            over.stroke(&[[x + 474.0, 880.0 + up], [x + 454.0, 1008.0 + up]], 3.0, rgba(ACCENT, 0.5));
            for (i, skill) in self.view.skills.iter().enumerate() {
                over.skill(&pictures.skills, *skill, [x + 502.0 + i as f32 * 116.0, 888.0 + up], 104.0);
            }
        }
    }
}

/// the hub's backdrop, darker; none: the plain one, no stage in it. how: how strong it is, the
/// game's wireframe over it, and the black over both
pub(super) fn ground(canvas: &Canvas, wireframe: Option<&TextureHandle>, stage: Option<&TextureHandle>, how: [f32; 3]) {
    let screen = canvas.painter.ctx().content_rect();
    let (min, max) = (canvas.unit(screen.min), canvas.unit(screen.max));
    let (x, y, w, h) = (min.x, min.y, max.x - min.x, max.y - min.y);
    let whole = |texture: &TextureHandle, tint: Color32| {
        let [tw, th] = size(texture).map(|v| v as f32);
        canvas.part(texture, [0.0, 0.0, tw, th], x, y, w, h, tint);
    };
    let [strong, wires, dark] = how;
    canvas.fill(x, y, w, h, rgba([5, 2, 1], 1.0));
    match stage {
        Some(stage) => whole(stage, Color32::from_white_alpha((255.0 * strong).round() as u8)),
        None => canvas.slope([x, y, w, h], strong),
    }
    let all = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    canvas.shade(&all, &[(y, rgba(BLACK, 0.25)), (y + h * 0.4, rgba(BLACK, 0.1)), (y + h, rgba(BLACK, 0.65))], None);
    if let Some(wireframe) = wireframe {
        // additive
        let light = (255.0 * wires).round() as u8;
        whole(wireframe, Color32::from_rgba_premultiplied(light, light, light, 0));
    }
    canvas.fill(x, y, w, h, rgba(BLACK, dark));
}

/// the plain backdrop's colour at a place, 0-1 each way: orange brown to near black, 115 degrees
/// (CSS'), w times as wide as high
fn slope_at(u: f32, v: f32, wide: f32) -> Color32 {
    let (sin, cos) = 115.0f32.to_radians().sin_cos();
    let long = wide * sin.abs() + cos.abs();
    let t = ((u - 0.5) * wide * sin - (v - 0.5) * cos) / long + 0.5;
    let [a, b, c] = [[52, 20, 4], [14, 6, 2], [8, 4, 2]].map(|colour| rgba(colour, 1.0));
    if t < 0.55 { mix(a, b, t / 0.55) } else { mix(b, c, (t - 0.55) / 0.45) }
}

impl Canvas {
    fn slope(&self, [x, y, w, h]: [f32; 4], opacity: f32) {
        const COLUMNS: u32 = 32;
        const ROWS: u32 = 18;
        let mut mesh = egui::Mesh::default();
        for row in 0..=ROWS {
            for column in 0..=COLUMNS {
                let (u, v) = (column as f32 / COLUMNS as f32, row as f32 / ROWS as f32);
                mesh.colored_vertex(self.pos(x + u * w, y + v * h), slope_at(u, v, w / h).gamma_multiply(opacity));
                if row < ROWS && column < COLUMNS {
                    let at = row * (COLUMNS + 1) + column;
                    mesh.add_triangle(at, at + 1, at + COLUMNS + 1);
                    mesh.add_triangle(at + 1, at + COLUMNS + 1, at + COLUMNS + 2);
                }
            }
        }
        self.painter.add(Shape::mesh(mesh));
    }
}

/// how strong the band is at a place: dimmed under NOW LOADING
fn band_at(x: f32, w: f32) -> f32 {
    let t = ((x - (w - DIMS[0])) / (DIMS[0] - DIMS[1])).clamp(0.0, 1.0);
    1.0 - (1.0 - DIMMED) * t
}

/// a square's x after t seconds, round the screen and a little more
fn square_at(from: f32, speed: f32, t: f32, w: f32) -> f32 {
    (from + speed * t + 60.0).rem_euclid(w + 120.0) - 60.0
}

/// the circuit lines across the window
struct Band<'a> {
    canvas: &'a Canvas,
    y: f32,
    w: f32,
}

impl Band<'_> {
    fn paint(&self, lines: &TextureHandle, t: f32) {
        self.piece(None, [0.0, 0.0, self.w, BAND], rgba(ACCENT, 0.085));
        let mut y = 4.0;
        while y < BAND {
            self.piece(None, [0.0, y, self.w, 1.5], rgba(BLACK, 0.35));
            y += 9.0;
        }
        // the dim lines, still, every other one mirrored
        let step = 456.0 * TEXEL;
        for i in 0..(self.w / step) as usize + 2 {
            let part = if i % 2 == 0 { [0.0, 20.0, 456.0, 16.0] } else { [456.0, 20.0, -456.0, 16.0] };
            self.piece(Some((lines, part)), [i as f32 * step - 30.0, 18.0, step, 72.0], rgba(ACCENT, 0.42));
        }
        // the bright ones, drifting
        let step = 464.0 * TEXEL;
        for i in 0..(self.w / step) as usize + 3 {
            self.piece(Some((lines, [0.0, 0.0, 464.0, 19.0])), [i as f32 * step - 30.0 - (t * 40.0) % step, 9.0, step, 85.5], rgba(ACCENT_HI, 0.9));
        }
        for [y, s, strength, speed, from] in SQUARES {
            let colour = if strength > 0.7 { ACCENT_HI } else { ACCENT };
            self.piece(None, [square_at(from, speed, t, self.w), y, s, s], rgba(colour, strength));
        }
    }

    /// a part of the sheet (w below 0: mirrored) or a plain shape, y from the band's top: cut at the
    /// window's edges and where the band's strength bends
    fn piece(&self, picture: Option<(&TextureHandle, [f32; 4])>, [x, y, w, h]: [f32; 4], colour: Color32) {
        let (left, right) = (x.max(0.0), (x + w).min(self.w));
        if left >= right {
            return;
        }
        let mut cuts = vec![left];
        cuts.extend(DIMS.map(|from| self.w - from).into_iter().filter(|&at| at > left && at < right));
        cuts.push(right);
        let mut mesh = picture.map_or_else(egui::Mesh::default, |(texture, part)| egui::Mesh::with_texture(self.canvas.suited(texture, part[2].abs(), w)));
        for (i, &at) in cuts.iter().enumerate() {
            for down in [0.0, 1.0] {
                let uv = picture.map_or(egui::epaint::WHITE_UV, |(texture, [sx, sy, sw, sh])| {
                    let [tw, th] = size(texture).map(|v| v as f32);
                    // half a texel in: the rows beside it are other lines'
                    Pos2::new((sx + (at - x) / w * sw) / tw, (sy + 0.5 + down * (sh - 1.0)) / th)
                });
                let color = colour.gamma_multiply(band_at(at, self.w));
                mesh.vertices.push(egui::epaint::Vertex { pos: self.canvas.pos(at, self.y + y + down * h), uv, color });
            }
            if i > 0 {
                let last = 2 * i as u32;
                mesh.add_triangle(last - 2, last - 1, last);
                mesh.add_triangle(last - 1, last, last + 1);
            }
        }
        self.canvas.painter.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panels_end_above_the_lines() {
        // 16:9, 16:10, 21:9: the squares reach 13 over the band
        for (w, h) in [(1920.0, 1080.0), (1920.0, 1200.0), (2560.0, 1080.0)] {
            let layout = Layout::sized(w, h);
            let [first, second] = panels(&layout);
            assert!(first[0] + first[1] < second[0]);
            assert!(second[0] + second[1] < layout.h - BAND_UP - 13.0, "{w}x{h}");
        }
    }

    #[test]
    fn the_band_is_dim_only_under_the_text() {
        assert_eq!(band_at(0.0, 1920.0), 1.0);
        assert_eq!(band_at(960.0, 1920.0), 1.0);
        assert!((band_at(1260.0, 1920.0) - DIMMED).abs() < 1e-5);
        assert!((band_at(1920.0, 1920.0) - DIMMED).abs() < 1e-5);
    }

    #[test]
    fn the_squares_go_round() {
        for [_, _, _, speed, from] in SQUARES {
            assert_eq!(square_at(from, speed, 0.0, 1920.0), from);
            for i in 0..200 {
                let x = square_at(from, speed, i as f32 * 0.1, 1920.0);
                assert!((-60.0..=1980.0).contains(&x), "{x}");
            }
        }
    }

    #[test]
    fn the_plain_backdrop_is_lightest_at_the_top_left() {
        let [a, b] = [slope_at(0.0, 0.0, 16.0 / 9.0), slope_at(1.0, 1.0, 16.0 / 9.0)];
        assert_eq!((a.r(), a.g(), a.b()), (52, 20, 4));
        assert_eq!((b.r(), b.g(), b.b()), (8, 4, 2));
    }
}
