//! The hub's main menu on screen, per the approved measures (screenshots/mock/m7/
//! 9_hub_measures.html): a slanted line splits it into the mission, START, DUO and MEDAL
//! panels on the left and the character, which is CHARACTER SELECT, on the right.

use zakuro::egui::{self, Color32, Pos2, Shape, Stroke, TextureHandle};

use super::super::{rgba, size, Align, Canvas, FontTex, Textures, ACCENT, ACCENT_HI, BLACK, CORNER, GREY_BUTTON, INK, ORANGE_BUTTON, PLATE, PT, WHITE};
use super::art::{Pictures, PEOPLE};
use super::select::Panel;
use super::{Button, Skill, Texts, View, RANKS};

pub(super) type Point = [f32; 2];

/// how far the split line leans: x a y
const LEAN: f32 = 0.1564;
/// the panels end this far before it
pub(super) const GAP: f32 = -36.0;
const MARGIN: f32 = 54.0;

// 30_menu's tex_000: the buttons' round icons
const ARROW_GREY: [f32; 4] = [2.0, 238.0, 112.0, 112.0];
const ARROW_ORANGE: [f32; 4] = [117.0, 238.0, 112.0, 112.0];
const RING: [f32; 4] = [232.0, 238.0, 112.0, 112.0];
/// how strong a button that can't be chosen is drawn
const DIMMED: f32 = 0.35;
const DUO_ICON: [[f32; 4]; 2] = [[2.0, 104.0, 64.0, 64.0], [69.0, 104.0, 64.0, 64.0]];
const MEDAL_ICON: [[f32; 4]; 2] = [[136.0, 171.0, 64.0, 64.0], [203.0, 171.0, 64.0, 64.0]];

/// the layout for a window's shape, in units of 1/1080 of its height, or 1/1920 of its width
/// when it's narrower than 16:9
#[derive(Clone, Copy, Debug)]
pub(in crate::menus) struct Layout {
    /// the screen: 1920 wide for 16:9 and 16:10, more when wider; 1080 tall, up to 1200 (16:10)
    pub w: f32,
    pub h: f32,
    /// the spare width and height
    pub x: f32,
    pub y: f32,
}

impl Layout {
    /// the layout for a window, and the canvas it's drawn on
    pub(in crate::menus) fn new(canvas: &Canvas) -> (Layout, Canvas) {
        let screen = canvas.painter.ctx().content_rect();
        let (w, h) = (screen.width().max(1.0), screen.height().max(1.0));
        let k = if w * 9.0 >= h * 16.0 { h / 1080.0 } else { w / 1920.0 };
        let layout = Layout::sized(w / k, h / k);
        // taller than 16:10: centred, the backdrop fills the rest
        let origin = Pos2::new(screen.min.x, screen.center().y - layout.h * k / 2.0);
        (layout, Canvas { painter: canvas.painter.clone(), origin, k })
    }

    pub(super) fn sized(w: f32, h: f32) -> Layout {
        let h = h.min(1200.0);
        Layout { w, h, x: w - 1920.0, y: h - 1080.0 }
    }

    /// the split line's x at a height
    pub(super) fn line(&self, y: f32) -> f32 {
        1080.0 - LEAN * (y - 121.0) + self.x / 2.0
    }

    /// the panels' tops and heights: MISSION SELECT, START MISSION, DUO and MEDAL
    fn rows(&self) -> [[f32; 2]; 3] {
        let (a, b, c) = (452.0 + self.y / 2.0, 226.0 + self.y / 4.0, 200.0 + self.y / 4.0);
        [[48.0, a], [48.0 + a + 28.0, b], [48.0 + a + 28.0 + b + 28.0, c]]
    }

    /// a button's outline, clockwise from its top left
    pub(super) fn panel(&self, button: Button) -> Vec<Point> {
        let [mission, start, low] = self.rows();
        let right = |y: f32| self.line(y) + GAP;
        let whole = |[y, h]: [f32; 2]| cut([[MARGIN, y], [right(y), y], [right(y + h), y + h], [MARGIN, y + h]]);
        let [y, h] = low;
        match button {
            Button::Mission => whole(mission),
            Button::Start => whole(start),
            Button::Duo => {
                let w = 410.0 + self.x / 4.0;
                cut([[MARGIN, y], [MARGIN + w, y], [MARGIN + w - LEAN * h, y + h], [MARGIN, y + h]])
            }
            Button::Medal => {
                let w = 440.0 + self.x / 4.0;
                cut([[right(y) - w, y], [right(y), y], [right(y + h), y + h], [right(y + h) - w, y + h]])
            }
            // the selection box's: it has no plate
            Button::Character => {
                let bottom = self.h - 18.0;
                vec![[self.line(20.0) + 22.0, 20.0], [self.w - 18.0, 20.0], [self.w - 18.0, bottom], [self.line(bottom) + 22.0, bottom]]
            }
        }
    }

    /// a panel of CHARACTER SELECT's, from the left margin to the split line
    pub(super) fn beside_line(&self, y: f32, h: f32, by: f32) -> Vec<Point> {
        cut_by([[60.0, y], [self.line(y) + GAP, y], [self.line(y + h) + GAP, y + h], [60.0, y + h]], by)
    }

    /// everything right of the split line
    fn side(&self) -> Vec<Point> {
        vec![[self.line(0.0), 0.0], [self.w, 0.0], [self.w, self.h], [self.line(self.h), self.h]]
    }

    /// the button under the mouse: inside its outline, the character's all of its side
    pub(super) fn button_at(&self, at: Pos2) -> Option<Button> {
        super::BUTTONS.into_iter().find(|&button| match button {
            Button::Character => inside(&self.side(), at),
            _ => inside(&self.panel(button), at),
        })
    }
}

/// whether a point is in a clockwise convex outline
pub(super) fn inside(points: &[Point], at: Pos2) -> bool {
    (0..points.len()).all(|i| {
        let ([ax, ay], [bx, by]) = (points[i], points[(i + 1) % points.len()]);
        (bx - ax) * (at.y - ay) - (by - ay) * (at.x - ax) >= 0.0
    })
}

/// a point `by` along from one to the other
fn towards([ax, ay]: Point, [bx, by]: Point, along: f32) -> Point {
    let t = along / (bx - ax).hypot(by - ay);
    [ax + (bx - ax) * t, ay + (by - ay) * t]
}

/// the game's plate shape: the top left and bottom right corners cut 26 off
fn cut(corners: [Point; 4]) -> Vec<Point> {
    cut_by(corners, 26.0)
}

pub(super) fn cut_by([a, b, c, d]: [Point; 4], by: f32) -> Vec<Point> {
    vec![towards(a, b, by), b, towards(c, b, by), towards(c, d, by), d, towards(a, d, by)]
}

/// a convex outline pushed outwards
fn outwards(points: &[Point], by: f32) -> Vec<Point> {
    let n = points.len();
    let side = |i: usize| {
        let ([ax, ay], [bx, by]) = (points[i], points[(i + 1) % n]);
        let long = (bx - ax).hypot(by - ay);
        [(bx - ax) / long, (by - ay) / long]
    };
    (0..n)
        .map(|i| {
            let ([ex, ey], [fx, fy]) = (side((i + n - 1) % n), side(i));
            // where the two sides, moved out, meet
            let ([px, py], [qx, qy]) = ([points[i][0] + ey * by, points[i][1] - ex * by], [points[i][0] + fy * by, points[i][1] - fx * by]);
            let t = ((qx - px) * fy - (qy - py) * fx) / (ex * fy - ey * fx);
            [px + ex * t, py + ey * t]
        })
        .collect()
}

/// the part of a convex outline between two heights
fn band(points: &[Point], top: f32, bottom: f32) -> Vec<Point> {
    let clip = |points: &[Point], keep: &dyn Fn(f32) -> bool, at: f32| {
        let mut out = Vec::new();
        for (i, &a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            if keep(a[1]) {
                out.push(a);
            }
            if keep(a[1]) != keep(b[1]) {
                out.push([a[0] + (b[0] - a[0]) * (at - a[1]) / (b[1] - a[1]), at]);
            }
        }
        out
    };
    clip(&clip(points, &|y| y >= top, top), &|y| y <= bottom, bottom)
}

pub(super) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let c = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()), c(a.a(), b.a()))
}

impl Canvas {
    /// the same canvas moved sideways
    pub(super) fn moved(&self, dx: f32) -> Canvas {
        Canvas { painter: self.painter.clone(), origin: Pos2::new(self.origin.x + dx * self.k, self.origin.y), k: self.k }
    }

    pub(super) fn shifted(&self, dx: f32, dy: f32) -> Canvas {
        let mut canvas = self.moved(dx);
        canvas.origin.y += dy * canvas.k;
        canvas
    }

    /// a convex outline filled top to bottom thru the colours at `stops`, w/ a picture over its
    /// place if there is one
    pub(super) fn shade(&self, points: &[Point], stops: &[(f32, Color32)], picture: Option<(&TextureHandle, [f32; 4])>) {
        let mut mesh = picture.map_or_else(egui::Mesh::default, |(texture, [_, _, w, _])| {
            egui::Mesh::with_texture(self.suited(texture, size(texture)[0] as f32, w))
        });
        let mut add = |top: f32, bottom: f32, from: Color32, to: Color32| {
            let part = band(points, top, bottom);
            if part.len() < 3 {
                return;
            }
            let first = mesh.vertices.len() as u32;
            for &[x, y] in &part {
                let colour = if top == f32::MIN || bottom == f32::MAX { from } else { mix(from, to, (y - top) / (bottom - top)) };
                let uv = picture.map_or(egui::epaint::WHITE_UV, |(_, [px, py, pw, ph])| Pos2::new((x - px) / pw, (y - py) / ph));
                mesh.vertices.push(egui::epaint::Vertex { pos: self.pos(x, y), uv, color: colour });
            }
            for i in 1..part.len() as u32 - 1 {
                mesh.add_triangle(first, first + i, first + i + 1);
            }
        };
        let (start, end) = (stops[0], stops[stops.len() - 1]);
        add(f32::MIN, start.0, start.1, start.1);
        for pair in stops.windows(2) {
            add(pair[0].0, pair[1].0, pair[0].1, pair[1].1);
        }
        add(end.0, f32::MAX, end.1, end.1);
        if !mesh.is_empty() {
            self.painter.add(Shape::mesh(mesh));
        }
    }

    pub(super) fn outline(&self, points: &[Point], width: f32, colour: Color32) {
        let points = points.iter().map(|&[x, y]| self.pos(x, y)).collect();
        self.painter.add(Shape::closed_line(points, Stroke::new(width * self.k, colour)));
    }

    pub(super) fn stroke(&self, points: &[Point], width: f32, colour: Color32) {
        let points = points.iter().map(|&[x, y]| self.pos(x, y)).collect();
        self.painter.add(Shape::line(points, Stroke::new(width * self.k, colour)));
    }

    /// handoff 1's selection box, following an outline
    pub(super) fn selection(&self, points: &[Point]) {
        for (out, width, colour, alpha) in [
            (2.5, 1.0, PLATE, 0.55),
            (4.5, 1.0, ACCENT, 0.10),
            (3.5, 1.0, ACCENT, 0.18),
            (2.5, 1.0, ACCENT, 0.30),
            (1.5, 1.2, ACCENT_HI, 0.95),
        ] {
            self.outline(&outwards(points, out * PT), width * PT, rgba(colour, alpha));
        }
        let corners = outwards(points, 2.3 * PT + 3.0);
        let n = corners.len();
        for i in 0..n {
            let at = corners[i];
            let arm = |to: Point| towards(at, to, ((to[0] - at[0]).hypot(to[1] - at[1]) / 2.2).min(24.0));
            self.stroke(&[arm(corners[(i + n - 1) % n]), at, arm(corners[(i + 1) % n])], 2.0 * PT, rgba(CORNER, 1.0));
        }
    }

    /// text w/ its shadow; its width
    pub(super) fn say(&self, font: &FontTex, text: &str, x: f32, y: f32, scale: f32, colour: Color32) -> f32 {
        self.text(font, text, x, y, scale, colour, Align::Left, true, false)
    }

    /// a square part of a 4x sheet: its place before that
    fn cell(&self, sheet: &TextureHandle, [x, y, s]: [f32; 3], at: [f32; 2], size: f32) {
        self.part(sheet, [x * 4.0, y * 4.0, s * 4.0, s * 4.0], at[0], at[1], size, size, Color32::WHITE);
    }
}

impl Canvas {
    /// a weapon of a set on its plate; none: the plate alone
    pub(super) fn weapon(&self, plate: &TextureHandle, set: Option<&TextureHandle>, i: usize, [x, y]: Point, size: f32) {
        let [pw, ph] = super::super::size(plate).map(|v| v as f32);
        self.part(plate, [0.0, 0.0, pw, ph], x, y, size, size, Color32::WHITE);
        if let Some(set) = set {
            self.icon_only(set, i, [x, y], size);
        }
    }

    /// the weapon w/o its plate
    pub(super) fn icon_only(&self, set: &TextureHandle, i: usize, [x, y]: Point, size: f32) {
        self.cell(set, [i as f32 * 64.0, 0.0, 64.0], [x - size * 0.03, y - size * 0.03], size * 1.06);
    }

    /// a convex shape of one colour
    pub(super) fn shape(&self, points: &[Point], colour: Color32) {
        let points = points.iter().map(|&[x, y]| self.pos(x, y)).collect();
        self.painter.add(Shape::convex_polygon(points, colour, Stroke::NONE));
    }

    fn skill_cell(&self, sheet: &TextureHandle, [c, r]: [u8; 2], at: Point, size: f32) {
        self.cell(sheet, [1.0 + c as f32 * 35.0, 2.0 + r as f32 * 35.0, 32.0], at, size);
    }

    /// a skill: the game's plate for its kind, its icon, and its level's bars; none: an empty slot
    pub(super) fn skill(&self, sheet: &TextureHandle, skill: Option<Skill>, at: Point, size: f32) {
        let tile = |cell: [u8; 2]| self.skill_cell(sheet, cell, at, size);
        let Some(skill) = skill else {
            tile([3, 0]);
            self.fill(at[0] + size * 0.25, at[1] + size * 0.47, size * 0.5, (size * 0.06).max(3.0), rgba(WHITE, 0.9));
            return;
        };
        tile(match skill.id {
            0..=2 => [6, 0],
            3..=16 => [3, 0],
            17..=23 => [6, 2],
            _ => [6, 4],
        });
        tile([skill.id % 6, skill.id / 6 + 1]);
        tile([skill.level.clamp(1, 3) - 1, 0]);
    }

    /// one not found yet: the plate and the game's "?"
    pub(super) fn skill_unknown(&self, sheet: &TextureHandle, at: Point, size: f32) {
        self.skill_cell(sheet, [3, 0], at, size);
        self.faded(0.45).skill_cell(sheet, [3, 6], at, size);
    }
}

/// what's under it all: the chosen stage, blurred and orange, darkened, and the game's wireframe;
/// over: stages covering it so far (MISSION SELECT)
pub(super) fn backdrop(canvas: &Canvas, pictures: &Pictures, over: &[(TextureHandle, f32)]) {
    let screen = canvas.painter.ctx().content_rect();
    let (min, max) = (canvas.unit(screen.min), canvas.unit(screen.max));
    let (x, y, w, h) = (min.x, min.y, max.x - min.x, max.y - min.y);
    let whole = |texture: &TextureHandle, tint: Color32| {
        let [tw, th] = size(texture).map(|v| v as f32);
        canvas.part(texture, [0.0, 0.0, tw, th], x, y, w, h, tint);
    };
    canvas.fill(x, y, w, h, rgba([5, 2, 1], 1.0));
    whole(&pictures.back, Color32::from_white_alpha(140));
    for (back, opacity) in over {
        // what it covers goes as it comes, the dark under both stays
        canvas.faded(*opacity).fill(x, y, w, h, rgba([5, 2, 1], 1.0));
        whole(back, Color32::from_white_alpha((140.0 * opacity).round() as u8));
    }
    let all = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    canvas.shade(&all, &[(y, rgba(BLACK, 0.25)), (y + h * 0.4, rgba(BLACK, 0.1)), (y + h, rgba(BLACK, 0.65))], None);
    // additive, 80 %
    whole(&pictures.wireframe, Color32::from_rgba_premultiplied(204, 204, 204, 0));
}

/// a message's lines: the level ones broken alike, "Access to Mission Level 3" / "has been
/// granted.", where the game's text does so for LV.EX alone
pub(super) fn message_lines(text: &str) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.split_once(" has been ") {
        Some((first, rest)) => vec![first.to_owned(), format!("has been {rest}")],
        None => vec![text],
    }
}

/// a message in the middle, the DEFAULT dialog's look w/o its title and buttons
pub(super) fn message(canvas: &Canvas, layout: &Layout, textures: &Textures, lines: &[String]) {
    let [.., h] = message_place(layout, lines.len(), false);
    window(canvas, layout, h);
    message_text(canvas, layout, textures, lines, false);
}

/// a message's window; asks: w/ room for a question's buttons
pub(super) fn message_place(layout: &Layout, lines: usize, asks: bool) -> [f32; 4] {
    let (w, h) = (1120.0, if asks { 338.0 } else { 212.0 } + lines as f32 * 54.0);
    [(layout.w - w) / 2.0, (layout.h - h) / 2.0 - 20.0, w, h]
}

/// the window alone, h high
pub(super) fn window(canvas: &Canvas, layout: &Layout, h: f32) {
    let (w, y) = (1120.0, (layout.h - h) / 2.0 - 20.0);
    let x = (layout.w - w) / 2.0;
    canvas.fill(x, y, w, h, rgba([8, 4, 1], 0.95));
    canvas.fill(x, y + h - 3.0, w, 3.0, rgba(ACCENT, 1.0));
}

pub(super) fn message_text(canvas: &Canvas, layout: &Layout, textures: &Textures, lines: &[String], asks: bool) {
    let [_, y, ..] = message_place(layout, lines.len(), asks);
    for (i, line) in lines.iter().enumerate() {
        canvas.text(&textures.eng, line, layout.w / 2.0, y + 100.0 + i as f32 * 54.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
    }
}

/// its Yes and No
pub(super) fn question_buttons(layout: &Layout, lines: usize) -> [[f32; 4]; 2] {
    let [x, y, _, h] = message_place(layout, lines, true);
    [0.0, 1.0].map(|i| [x + 110.0 + i * 490.0, y + h - 130.0, 410.0, 88.0])
}

pub(super) fn question(canvas: &Canvas, layout: &Layout, textures: &Textures, lines: &[String], answers: [&str; 2], yes: bool) {
    let [.., h] = message_place(layout, lines.len(), true);
    window(canvas, layout, h);
    message_text(canvas, layout, textures, lines, true);
    self::answers(canvas, layout, textures, lines.len(), answers, yes);
}

/// a question's Yes and No, the box on one
pub(super) fn answers(canvas: &Canvas, layout: &Layout, textures: &Textures, lines: usize, answers: [&str; 2], yes: bool) {
    for (i, [x, y, w, h]) in question_buttons(layout, lines).into_iter().enumerate() {
        let on = yes == (i == 0);
        canvas.part3(&textures.option, if on { ORANGE_BUTTON } else { GREY_BUTTON }, 8.0, x, y, w, h);
        canvas.text(&textures.eng, answers[i], x + w / 2.0, y + 20.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
        if on {
            canvas.selbox(x, y, w, h);
        }
    }
}

/// the split line by itself, while the halves part (START MISSION) or come together
pub(super) fn split(canvas: &Canvas, layout: &Layout, opacity: f32) {
    canvas.stroke(&[[layout.line(-200.0), -200.0], [layout.line(layout.h + 200.0), layout.h + 200.0]], 6.0, rgba(ACCENT_HI, 0.9 * opacity));
}

/// how lit each button is: 1 focused, 0 not, between while that changes
pub(super) type Heat = [f32; 5];

pub(super) struct Scene<'a> {
    pub layout: Layout,
    pub textures: &'a Textures,
    pub pictures: &'a Pictures,
    pub view: &'a View,
    pub texts: &'a Texts,
    pub focus: Button,
    pub heat: Heat,
}

impl Scene<'_> {
    /// the right side: the character, its name, weapons and skills
    pub(super) fn character(&self, canvas: &Canvas) {
        let (layout, textures) = (&self.layout, self.textures);
        let heat = self.heat[Button::Character as usize];
        self.side(canvas, heat);
        self.person(canvas, &self.pictures.person, self.view.person(), Color32::WHITE);
        self.foot(canvas);
        self.character_title(canvas);
        let (dx, dy) = (layout.x, layout.y);
        canvas.say(&textures.eng, &self.texts.character, 1010.0 + dx, 800.0 + dy, 4.0, rgba(WHITE, 1.0));
        for i in 0..3 {
            let [x, y, size] = self.foot_weapon(i);
            canvas.weapon(&self.pictures.plate, Some(&self.pictures.weapons), i, [x, y], size);
        }
        self.foot_line(canvas);
        for (i, skill) in self.view.skills.iter().enumerate() {
            let [x, y, size] = self.foot_skill(i);
            canvas.skill(&self.pictures.skills, *skill, [x, y], size);
        }
        if self.focus == Button::Character {
            canvas.selection(&layout.panel(Button::Character));
        }
    }

    /// the right side's ground and the split line
    pub(super) fn side(&self, canvas: &Canvas, heat: f32) {
        let layout = &self.layout;
        let (side, bottom) = (layout.side(), layout.h);
        let cold = [rgba([96, 40, 8], 0.42), mix(rgba([96, 40, 8], 0.42), rgba(INK, 0.78), 0.5), rgba(INK, 0.78)];
        let hot = [rgba(ACCENT, 0.42), rgba([120, 40, 4], 0.5), rgba(INK, 0.9)];
        let stops = [0, 1, 2].map(|i| (bottom * i as f32 / 2.0, mix(cold[i], hot[i], heat)));
        canvas.shade(&side, &stops, None);
        let line = |off: f32| [[layout.line(0.0) + off, 0.0], [layout.line(bottom) + off, bottom]];
        canvas.stroke(&line(0.0), 4.0, rgba(ACCENT, 0.6 + 0.4 * heat));
        canvas.stroke(&line(16.0), 2.0, rgba(ACCENT, 0.25));
    }

    /// a character, its feet on the bottom edge, clipped by the line
    pub(super) fn person(&self, canvas: &Canvas, picture: &TextureHandle, person: usize, tint: Color32) {
        let (layout, bottom) = (&self.layout, self.layout.h);
        let ([_, _, sw, sh], right, flat) = PEOPLE[person];
        let k = 3.8 * (950.0 + layout.y) / 950.0;
        let (w, h) = (sw as f32 * k, sh as f32 * k);
        let (x, y) = (right + layout.x - w, bottom - h);
        let place: Vec<Point> = {
            // the side, no further than the picture
            let (top_left, low_left) = (layout.line(y).max(x), layout.line(bottom).max(x));
            let (r, meet) = ((x + w).min(layout.w), 121.0 - (x - 1080.0 - layout.x / 2.0) / LEAN);
            let mut points = vec![[top_left, y], [r, y], [r, bottom], [low_left, bottom]];
            if meet > y && meet < bottom {
                points.push([x, meet]);
            }
            points
        };
        let stops = if flat { vec![(y, Color32::TRANSPARENT), (y + 90.0, tint)] } else { vec![(y, tint), (bottom, tint)] };
        canvas.shade(&place, &stops, Some((picture, [x, y, w, h])));
    }

    /// the dark at its foot, under the name
    pub(super) fn foot(&self, canvas: &Canvas) {
        let (bottom, dark) = (self.layout.h, |a: f32| rgba([8, 3, 1], a));
        canvas.shade(&self.layout.side(), &[(bottom - 460.0, dark(0.0)), (bottom - 175.0, dark(0.88)), (bottom, dark(0.96))], None);
    }

    pub(super) fn character_title(&self, canvas: &Canvas) {
        let heat = self.heat[Button::Character as usize];
        let x = self.layout.line(48.0).round() + 48.0;
        canvas.say(&self.textures.opt, &self.texts.character_select, x, 48.0, 3.0, mix(rgba(ACCENT_HI, 1.0), rgba(WHITE, 1.0), heat));
    }

    /// where a weapon and a skill are at the character's foot: x, y, size
    pub(super) fn foot_weapon(&self, i: usize) -> [f32; 3] {
        [1002.0 + self.layout.x + i as f32 * 156.0, 884.0 + self.layout.y, 144.0]
    }

    pub(super) fn foot_skill(&self, i: usize) -> [f32; 3] {
        [1530.0 + self.layout.x + i as f32 * 118.0, 904.0 + self.layout.y, 104.0]
    }

    /// what parts them
    pub(super) fn foot_line(&self, canvas: &Canvas) {
        let (dx, dy) = (self.layout.x, self.layout.y);
        canvas.stroke(&[[1500.0 + dx, 896.0 + dy], [1476.0 + dx, 1030.0 + dy]], 3.0, rgba(ACCENT, 0.5));
    }

    /// the left side: the four panels
    pub(super) fn panels(&self, canvas: &Canvas) {
        self.mission(canvas);
        self.low_panels(canvas);
        if self.focus != Button::Character {
            canvas.selection(&self.layout.panel(self.focus));
        }
    }

    /// the panels under MISSION SELECT's
    pub(super) fn low_panels(&self, canvas: &Canvas) {
        self.start(canvas);
        self.low(canvas, Button::Duo);
        self.low(canvas, Button::Medal);
    }

    /// the left side but MEDAL, which grows into its screen
    pub(super) fn others(&self, canvas: &Canvas) {
        self.mission(canvas);
        self.start(canvas);
        self.low(canvas, Button::Duo);
    }

    /// a panel's plate and border
    fn plate(&self, canvas: &Canvas, button: Button) {
        let points = self.layout.panel(button);
        let (colours, border) = self.plate_colours(button);
        canvas.shade(&points, &[(points[0][1], colours[0]), (points[4][1], colours[1])], None);
        canvas.outline(&points, 3.0, rgba(ACCENT, border));
    }

    /// its top and bottom colours, and how strong its border is
    fn plate_colours(&self, button: Button) -> ([Color32; 2], f32) {
        let heat = self.heat[button as usize];
        let colours = [mix(rgba([34, 17, 9], 0.88), rgba([190, 84, 14], 0.88), heat), mix(rgba([12, 6, 3], 0.92), rgba([96, 34, 6], 0.9), heat)];
        (colours, 0.38 + 0.52 * heat)
    }

    /// MISSION SELECT's panel and picture, for its screen to grow from
    pub(super) fn mission_panel(&self) -> Panel {
        let (colours, border) = self.plate_colours(Button::Mission);
        Panel { points: self.layout.panel(Button::Mission), colours, border, picture: self.mission_picture() }
    }

    /// MEDAL's, for its list to grow from
    pub(super) fn medal_panel(&self) -> Panel {
        let (colours, border) = self.plate_colours(Button::Medal);
        Panel { points: self.layout.panel(Button::Medal), colours, border, picture: self.medal_place() }
    }

    /// the box its panel leans in
    pub(super) fn medal_place(&self) -> [f32; 4] {
        let points = self.layout.panel(Button::Medal);
        let ([left, bottom], [right, top]) = (points[4], points[1]);
        [left, top, right - left, bottom - top]
    }

    fn mission_picture(&self) -> [f32; 4] {
        [92.0, 142.0 + self.layout.y / 4.0, 450.0, 210.0]
    }

    fn mission(&self, canvas: &Canvas) {
        self.plate(canvas, Button::Mission);
        let heat = self.heat[Button::Mission as usize];
        let [x, y, w, h] = self.mission_picture();
        let [pw, ph] = size(&self.pictures.stage).map(|v| v as f32);
        canvas.part(&self.pictures.stage, [0.0, 0.0, pw, ph], x, y, w, h, Color32::WHITE);
        canvas.outline(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], 3.0, rgba(ACCENT, 0.55 + 0.4 * heat));
        self.mission_texts(canvas);
    }

    /// what's in its panel but the picture
    pub(super) fn mission_texts(&self, canvas: &Canvas) {
        let (layout, textures, texts) = (&self.layout, self.textures, self.texts);
        let heat = self.heat[Button::Mission as usize];
        let (white, orange) = (rgba(WHITE, 1.0), rgba(ACCENT_HI, 1.0));
        canvas.say(&textures.opt, &texts.mission_select, 92.0, 74.0, 3.0, mix(orange, white, heat));
        let [_, y, _, _] = self.mission_picture();
        canvas.say(&textures.opt, &texts.level, 580.0, y + 4.0, 4.0, white);
        let w = canvas.say(&textures.opt, &texts.mission, 580.0, y + 86.0, 7.0, white);
        if self.view.star {
            star(canvas, 580.0 + w + 12.0, y + 102.0, 76.0);
        }
        let y = 382.0 + layout.y * 0.375;
        canvas.fill(92.0, y - 8.0, layout.line(y) + GAP - 34.0 - 92.0, 3.0, rgba(ACCENT, 0.5));
        canvas.say(&textures.eng, &texts.stage, 92.0, y + 8.0, 3.0, white);
        let w = canvas.say(&textures.eng, &texts.high_score, 92.0, y + 60.0, 2.5, orange);
        canvas.say(&textures.eng, &self.view.scores[0].to_string(), 92.0 + w + 20.0, y + 60.0, 2.5, white);
        let right = (layout.line(y + 100.0) + GAP - 34.0).round();
        let rank = self.view.ranks[0].map_or("-", |rank| RANKS[rank as usize]);
        let w = textures.eng.font.width(rank) * 2.5;
        canvas.say(&textures.eng, rank, right - w, y + 60.0, 2.5, white);
        let label = textures.eng.font.width(&texts.record_rank) * 2.5;
        canvas.say(&textures.eng, &texts.record_rank, right - w - 20.0 - label, y + 60.0, 2.5, orange);
    }

    fn start(&self, canvas: &Canvas) {
        let points = self.layout.panel(Button::Start);
        let heat = self.heat[Button::Start as usize];
        let [_, [y, h], _] = self.layout.rows();
        let cold = [rgba([132, 56, 12], 0.95), mix(rgba([132, 56, 12], 0.95), rgba([62, 24, 6], 0.95), 0.5), rgba([62, 24, 6], 0.95)];
        let hot = [rgba([255, 150, 40], 1.0), rgba([214, 84, 8], 1.0), rgba([150, 48, 4], 1.0)];
        let stops = [0, 1, 2].map(|i| (y + h * i as f32 / 2.0, mix(cold[i], hot[i], heat)));
        canvas.shade(&points, &stops, None);
        canvas.outline(&points, 3.0, rgba(ACCENT, 0.9));
        // the light on its top half
        let light = |cold: f32, hot: f32| rgba([255, 235, 200], cold + (hot - cold) * heat);
        canvas.shade(&band(&points, y, y + h / 2.0), &[(y, light(0.14, 0.34)), (y + h / 2.0, light(0.04, 0.10))], None);
        let (middle, atlas) = (y + h / 2.0, &self.textures.atlas);
        self.icon(canvas, [ARROW_GREY, ARROW_ORANGE], [84.0, middle - 88.0], 176.0, heat);
        if heat > 0.0 {
            canvas.faded(heat).part(atlas, RING, 78.0, middle - 94.0, 188.0, 188.0, Color32::WHITE);
        }
        canvas.say(&self.textures.opt, &self.texts.start, 296.0, middle - 32.0, 4.0, mix(rgba([255, 206, 150], 1.0), rgba([255, 250, 238], 1.0), heat));
    }

    /// DUO or MEDAL
    fn low(&self, canvas: &Canvas, button: Button) {
        self.plate(canvas, button);
        if button == Button::Medal {
            return self.medal_texts(canvas);
        }
        let (x, middle) = self.low_left(button);
        // off for now (hub.rs DUO_OFF): dimmed, as a slot that can't be chosen
        let canvas = &if super::DUO_OFF { canvas.faded(DIMMED) } else { canvas.clone() };
        self.icon(canvas, DUO_ICON, [x + 24.0, middle - 68.0], 136.0, self.heat[button as usize]);
        canvas.say(&self.textures.opt, &self.texts.duo, x + 184.0, middle - 32.0, 4.0, rgba(WHITE, 1.0));
    }

    /// a low panel's left end and its middle's height
    fn low_left(&self, button: Button) -> (f32, f32) {
        let [_, _, [y, h]] = self.layout.rows();
        (self.layout.panel(button)[4][0].round(), y + h / 2.0)
    }

    /// what's in MEDAL's panel
    pub(super) fn medal_texts(&self, canvas: &Canvas) {
        let (textures, heat, white) = (self.textures, self.heat[Button::Medal as usize], rgba(WHITE, 1.0));
        let (left, middle) = self.low_left(Button::Medal);
        let x = left + 26.0;
        self.icon(canvas, MEDAL_ICON, [x, middle - 68.0], 136.0, heat);
        canvas.say(&textures.opt, &self.texts.medal, x + 152.0, middle - 54.0, 4.0, white);
        let w = canvas.say(&textures.eng, &self.texts.unlocked, x + 152.0, middle + 22.0, 2.0, mix(rgba(ACCENT_HI, 1.0), white, heat));
        canvas.say(&textures.eng, &format!("{} / {}", self.view.medals, self.view.medals_all), x + 152.0 + w + 12.0, middle + 22.0, 2.0, white);
    }

    /// a button's icon, grey and orange, the one over the other as it lights up
    fn icon(&self, canvas: &Canvas, [grey, orange]: [[f32; 4]; 2], [x, y]: Point, size: f32, heat: f32) {
        let atlas = &self.textures.atlas;
        if heat < 1.0 {
            canvas.part(atlas, grey, x, y, size, size, Color32::WHITE);
        }
        if heat > 0.0 {
            canvas.faded(heat).part(atlas, orange, x, y, size, size, Color32::WHITE);
        }
    }
}

/// the game's star for a cleared mission, as a shape
pub(super) fn star(canvas: &Canvas, x: f32, y: f32, size: f32) {
    let centre = [x + size / 2.0, y + size / 2.0];
    let points: Vec<Point> = (0..10)
        .map(|i| {
            let (r, a) = (size * if i % 2 == 1 { 0.22 } else { 0.5 }, (i as f32 / 5.0 - 0.5) * std::f32::consts::PI);
            [centre[0] + r * a.cos(), centre[1] + r * a.sin()]
        })
        .collect();
    let colour = rgba([255, 214, 40], 1.0);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(canvas.pos(centre[0], centre[1]), colour);
    for &[x, y] in &points {
        mesh.colored_vertex(canvas.pos(x, y), colour);
    }
    for i in 0..10 {
        mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1);
    }
    canvas.painter.add(Shape::mesh(mesh));
    canvas.outline(&points, 2.0, rgba([120, 60, 0], 1.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(points: &[Point], wanted: &[Point]) {
        assert_eq!(points.len(), wanted.len());
        for (a, b) in points.iter().zip(wanted) {
            assert!((a[0] - b[0]).abs() < 0.1 && (a[1] - b[1]).abs() < 0.1, "{points:?} is not {wanted:?}");
        }
    }

    #[test]
    fn the_panels_are_where_the_measures_say() {
        let layout = Layout::sized(1920.0, 1080.0);
        near(&layout.panel(Button::Mission), &[[80.0, 48.0], [1055.4, 48.0], [988.7, 474.3], [958.7, 500.0], [54.0, 500.0], [54.0, 74.0]]);
        near(&layout.panel(Button::Start), &[[80.0, 528.0], [980.3, 528.0], [949.0, 728.3], [919.0, 754.0], [54.0, 754.0], [54.0, 554.0]]);
        near(&layout.panel(Button::Duo), &[[80.0, 782.0], [464.0, 782.0], [436.7, 956.3], [406.7, 982.0], [54.0, 982.0], [54.0, 808.0]]);
        near(&layout.panel(Button::Medal), &[[526.6, 782.0], [940.6, 782.0], [913.4, 956.3], [883.3, 982.0], [469.3, 982.0], [496.6, 807.7]]);
        near(&layout.panel(Button::Character), &[[1117.8, 20.0], [1902.0, 20.0], [1902.0, 1062.0], [954.8, 1062.0]]);
        near(&layout.side(), &[[1098.9, 0.0], [1920.0, 0.0], [1920.0, 1080.0], [930.0, 1080.0]]);
    }

    #[test]
    fn the_mouse_follows_the_slanted_edges() {
        let layout = Layout::sized(1920.0, 1080.0);
        let at = |x: f32, y: f32| layout.button_at(Pos2::new(x, y));
        assert_eq!(at(500.0, 200.0), Some(Button::Mission));
        assert_eq!(at(500.0, 640.0), Some(Button::Start));
        assert_eq!(at(200.0, 880.0), Some(Button::Duo));
        assert_eq!(at(700.0, 880.0), Some(Button::Medal));
        assert_eq!(at(1500.0, 500.0), Some(Button::Character));
        // the same x is in the panel at its top, between it and the line at its foot
        assert_eq!(at(1040.0, 60.0), Some(Button::Mission));
        assert_eq!(at(1000.0, 470.0), None);
        assert_eq!(at(1015.0, 560.0), Some(Button::Character));
        // the cut corner, the gap between panels, the actions bar
        assert_eq!(at(56.0, 50.0), None);
        assert_eq!(at(500.0, 514.0), None);
        assert_eq!(at(100.0, 1040.0), None);
    }

    #[test]
    fn other_shapes_share_the_spare_room() {
        let tall = Layout::sized(1920.0, 1200.0);
        assert_eq!(tall.rows(), [[48.0, 512.0], [588.0, 256.0], [872.0, 230.0]]);
        // taller than 16:10 stays there
        assert_eq!(Layout::sized(1920.0, 1440.0).h, 1200.0);
        let wide = Layout::sized(2560.0, 1080.0);
        assert!((wide.line(121.0) - 1400.0).abs() < 0.01);
        let (duo, medal) = (wide.panel(Button::Duo), wide.panel(Button::Medal));
        assert!((duo[1][0] - 624.0).abs() < 0.1 && medal[0][0] - duo[1][0] > 28.0);
    }

    #[test]
    fn an_outline_grows_evenly() {
        near(&outwards(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 2.0), &[[-2.0, -2.0], [12.0, -2.0], [12.0, 12.0], [-2.0, 12.0]]);
        near(&band(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], 2.0, 5.0), &[[10.0, 2.0], [10.0, 5.0], [0.0, 5.0], [0.0, 2.0]]);
    }

    #[test]
    fn the_level_messages_break_alike() {
        for text in ["Access to Mission Level 3 has \r\nbeen granted.", "Access to Mission Level EX\r\nhas been granted."] {
            let lines = message_lines(text);
            assert!(lines[0].starts_with("Access to Mission Level ") && !lines[0].contains("has"));
            assert_eq!(lines[1..], ["has been granted."]);
        }
    }
}
