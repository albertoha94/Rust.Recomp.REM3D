//! MEDAL on screen (approved design: screenshots/mock/m7/8_hub_flows.html, flow 6): the medals,
//! 25 a page, and the focused one large on the right with how it's won. The list grows out of the
//! main menu's medal panel. The game's uGUI_TrophySub still runs it (overrides/menus.c, its
//! notes): it hands us the page, the medal in it and which are won, and we ask it for what the
//! mouse wants.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{epaint::Vertex, Color32, Mesh, Pos2, Rect, Shape, TextureHandle};
use zakuro::Scheme;

use super::super::options::ARROW;
use super::super::screens::{Fade, Screens};
use super::super::{rgba, size, Align, Canvas, Mouse, Prompt, Textures, ACCENT, ACCENT_HI, GREY_BUTTON, PT, WHITE};
use super::draw::{cut_by, Layout, Scene};
use super::person::{corners, put, within, wrap, Place, SOFT};
use super::LIGHT;

// what overrides/menus.c hands over (medal_data), by zakuro slot
const SLOT_STATE: usize = 58;
const SLOT_WON: [usize; 2] = [59, 60];
// and what we ask (medal_input): cell + 1 | (page + 1) << 8; page + 1
pub(super) const SLOT_ASK: usize = 61;
pub(super) const SLOT_PAGE: usize = 62;

/// opening and closing
const GLIDE: Duration = Duration::from_millis(250);
/// a page
const PAGE: usize = 25;
const MEDALS: usize = 2 * PAGE;
const TILE: f32 = 128.0;

/// each medal's kind (0x81211C)
const KINDS: [u8; MEDALS] = [
    0, 1, 1, 1, 1, 2, 3, 4, 1, 3, 3, 3, 1, 2, 3, 3, 4, 3, 4, 1, 2, 2, 4, 1, 5, //
    2, 2, 4, 2, 3, 1, 1, 2, 1, 0, 2, 1, 3, 5, 2, 2, 2, 2, 2, 0, 0, 2, 2, 2, 3,
];
/// the ones the game doesn't tell about till they're won (0x8121E4)
const SECRET: [usize; 14] = [14, 18, 21, 22, 23, 26, 27, 30, 35, 36, 38, 39, 41, 47];
/// the kinds' places in the game's sheet (icon_trofy): an iron, bronze, silver, gold, rayed gold
/// and pink star; the first is the "?" of one not won
const CELLS: [[u8; 2]; 6] = [[1, 0], [2, 0], [0, 1], [1, 1], [2, 1], [0, 2]];
const NOT_WON: [u8; 2] = [0, 0];
/// the rayed gold ones shine as in the game: a light sweeps over them, then a glint
const RAYED: [u8; 2] = CELLS[4];
const SHINE: f32 = 3.4;
const SWEEP: f32 = 0.35;
const GLINT: [f32; 2] = [0.75, 1.4];

/// what the game's screen shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct View {
    /// 0 or 1
    page: usize,
    /// the medal focused in it, 0-24
    cell: usize,
    /// a bit a medal
    won: u64,
}

impl View {
    fn read() -> Option<View> {
        View::unpack(zakuro::frontend_value(SLOT_STATE), SLOT_WON.map(zakuro::frontend_value))
    }

    fn unpack(state: u32, [low, high]: [u32; 2]) -> Option<View> {
        let won = (low as u64 | (high as u64) << 32) & ((1 << MEDALS) - 1);
        (state >> 16 & 1 != 0).then_some(View { page: (state >> 8 & 1) as usize, cell: (state & 0xFF) as usize % PAGE, won })
    }

    fn won(&self, medal: usize) -> bool {
        self.won >> medal & 1 != 0
    }

    fn medal(&self) -> Medal {
        let i = self.page * PAGE + self.cell;
        Medal { i, won: self.won(i) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Medal {
    i: usize,
    won: bool,
}

impl Medal {
    /// its place in the sheet
    fn picture(&self) -> [u8; 2] {
        if self.won { CELLS[KINDS[self.i] as usize] } else { NOT_WON }
    }

    /// its messages' number: the secret ones share the last
    fn message(&self) -> usize {
        if !self.won && SECRET.contains(&self.i) { MEDALS + 1 } else { self.i + 1 }
    }
}

struct Texts {
    title: String,
    unlocked: String,
    /// a medal's name and how it's won, in the game's lines, by message number - 1
    medals: Vec<(String, Vec<String>)>,
}

impl Texts {
    fn new(messages: &HashMap<String, String>) -> Texts {
        let text = |label: &str| messages.get(label).cloned().unwrap_or_else(|| label.to_owned());
        let lines = |text: String| text.lines().map(|line| line.trim().to_owned()).collect();
        Texts {
            title: text("trophy_top").trim().to_owned(),
            unlocked: text("trophy_comp").trim().to_owned(),
            medals: (1..=MEDALS + 1).map(|i| (text(&format!("trophy_name_{i:02}")).trim().to_owned(), lines(text(&format!("trophy_pro_{i:02}"))))).collect(),
        }
    }
}

/// where everything goes in a window's shape
#[derive(Clone, Copy)]
struct Places {
    layout: Layout,
}

impl Places {
    /// from one column to the next, and one row
    fn steps(&self) -> [f32; 2] {
        [146.0 + self.layout.x / 15.0, 146.0 + self.layout.y / 5.0]
    }

    fn cell(&self, i: usize) -> Place {
        let [across, down] = self.steps();
        [60.0 + (i % 5) as f32 * across, 166.0 + (i / 5) as f32 * down, TILE, TILE]
    }

    fn cell_at(&self, at: Pos2) -> Option<usize> {
        (0..PAGE).find(|&i| within(self.cell(i), at))
    }

    /// the list's right edge
    fn right(&self) -> f32 {
        let [x, _, w, _] = self.cell(4);
        x + w
    }

    /// the count's and the page prompt's top
    fn foot(&self) -> f32 {
        918.0 + self.layout.y
    }

    /// the page prompt, back on the second page and on on the first, w/ its arrow at the outer end
    fn turn(&self, page: usize) -> Place {
        let w = 118.0;
        let x = if page == 0 { self.right() + 30.0 - w } else { self.right() - 212.0 };
        [x, self.foot() - 6.0, w, 54.0]
    }

    /// the focused medal's
    fn detail(&self) -> Place {
        let x = 850.0 + self.layout.x * 0.3;
        [x, 166.0, self.layout.w - 60.0 - x, 814.0 + self.layout.y]
    }

    /// what the list is while it grows: the place of all of it
    fn list(&self) -> Place {
        [42.0, 148.0, self.right() + 18.0 - 42.0, self.foot() + 62.0 - 148.0]
    }
}

/// what the mouse asks for: a medal or the other page
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Medal(usize),
    Page(usize),
}

/// settled: no page is sliding
fn request(view: &View, places: &Places, settled: bool, at: Option<Pos2>, mouse: Mouse) -> Option<Ask> {
    if mouse.wheel != 0 {
        // down to the next one: there are two, so however far it spins it only gets there
        let to = (mouse.wheel < 0) as usize;
        return Some(Ask::Page(to));
    }
    let at = at?;
    if !settled {
        return None;
    }
    if mouse.click && within(places.turn(view.page), at) {
        return Some(Ask::Page(1 - view.page));
    }
    let over = places.cell_at(at)?;
    ((mouse.moved || mouse.click) && over != view.cell).then_some(Ask::Medal(over))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub(super) struct Medals {
    texts: Texts,
    glide: Fade,
    /// the last one while it's up, held as it was while it closes
    view: Option<View>,
    /// how lit each cell is, 0-1, changing over LIGHT
    lit: [f32; PAGE],
    painted: Option<Instant>,
    /// when it opened
    since: Option<Instant>,
    /// on the second page: 0 to 1 as it slides in
    slide: Fade,
    detail: Screens<Medal>,
    bars: Screens<usize>,
    log: bool,
}

impl Medals {
    pub(super) fn new(messages: &HashMap<String, String>) -> Medals {
        Medals {
            texts: Texts::new(messages),
            glide: Fade::over(GLIDE),
            view: None,
            lit: [0.0; PAGE],
            painted: None,
            since: None,
            slide: Fade::default(),
            detail: Screens::default(),
            bars: Screens::default(),
            log: std::env::var_os("REM3D_MENU_DUMP").is_some_and(|path| !path.is_empty()),
        }
    }

    /// on: the game is in it, or on its way there
    pub(super) fn update(&mut self, now: Instant, on: bool, canvas: &Canvas, mouse: Mouse) {
        let was = self.open(now);
        self.glide.set(now, on);
        if !on {
            if self.open(now) == 0.0 {
                self.view = None;
            }
            return;
        }
        let Some(view) = View::read() else { return };
        if self.log && self.view != Some(view) {
            let medal = view.medal();
            eprintln!("[rem3d medal] {view:?} {:?} {:?}", medal.picture(), self.texts.medals[medal.message() - 1]);
        }
        let fresh = self.view.is_none() || was == 0.0;
        self.follow(now, view, fresh);
        // while it still opens the mouse is over the main menu's buttons
        if self.open(now) < 1.0 {
            return;
        }
        let (layout, own) = Layout::new(canvas);
        let at = mouse.at.map(|at| own.unit(canvas.pos(at.x, at.y)));
        let settled = self.slide.opacity(now) == view.page as f32;
        match request(&view, &Places { layout }, settled, at, mouse) {
            Some(Ask::Medal(cell)) => zakuro::set_frontend_value(SLOT_ASK, cell as u32 + 1 | (view.page as u32 + 1) << 8),
            Some(Ask::Page(page)) => zakuro::set_frontend_value(SLOT_PAGE, page as u32 + 1),
            None => {}
        }
    }

    /// what's drawn follows what the game shows; fresh: all of it there at once, under the glide
    fn follow(&mut self, now: Instant, view: View, fresh: bool) {
        if fresh {
            self.lit = std::array::from_fn(|i| if i == view.cell { 1.0 } else { 0.0 });
            self.slide = Fade::default();
            self.painted = None;
            self.since = Some(now);
        }
        let passed = self.painted.replace(now).map_or(0.0, |at| (now - at).as_secs_f32() / LIGHT.as_secs_f32());
        for (i, lit) in self.lit.iter_mut().enumerate() {
            *lit = (*lit + if i == view.cell { passed } else { -passed }).clamp(0.0, 1.0);
        }
        if view.page == 1 || !fresh {
            self.slide.set(now, view.page == 1);
        }
        let medal = view.medal();
        put(&mut self.detail, now, medal.i as u32 | (medal.won as u32) << 8, medal, fresh);
        put(&mut self.bars, now, view.page as u32, view.page, fresh);
        self.view = Some(view);
    }

    /// how far open it is, 0 the main menu alone, 1 this alone
    pub(super) fn open(&self, now: Instant) -> f32 {
        smooth(self.glide.opacity(now))
    }

    /// where the rayed stars' shine is, 0 to SHINE
    fn shine(&self, now: Instant) -> f32 {
        self.since.map_or(0.0, |since| (now - since).as_secs_f32() % SHINE)
    }

    /// the page that's there to go to, and Back; A does nothing
    pub(super) fn actions(&mut self, now: Instant, scheme: Scheme) -> Vec<(Vec<(Prompt, &str)>, f32)> {
        let layers = self.bars.layers(now);
        layers
            .into_iter()
            .map(|(page, opacity)| {
                let mut actions: Vec<(Prompt, &str)> = super::super::actions(super::super::VIEW_LIST, scheme);
                let select = actions.len() - 2;
                actions[select] = (prompt(turn_button(page), scheme), "Page");
                (actions, opacity)
            })
            .collect()
    }

    /// all of it but the backdrop and the actions bar; scene: the main menu's
    pub(super) fn paint(&mut self, canvas: &Canvas, scene: &Scene, sheet: &TextureHandle, now: Instant, scheme: Scheme) {
        let Some(view) = self.view else { return };
        let (open, textures, places) = (self.open(now), scene.textures, Places { layout: scene.layout });
        if open < 1.0 {
            // the rest fades as the medal panel grows into the list and goes
            let gone = canvas.faded(1.0 - open);
            scene.character(&gone);
            scene.others(&gone);
            let panel = scene.medal_panel();
            let [x, y, w, h] = places.list();
            let to = cut_by([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], 26.0);
            let points: Vec<_> = panel.points.iter().zip(&to).map(|(a, b)| [lerp(a[0], b[0], open), lerp(a[1], b[1], open)]).collect();
            gone.shade(&points, &[(points[0][1], panel.colours[0]), (points[4][1], panel.colours[1])], None);
            gone.outline(&points, 3.0, rgba(ACCENT, panel.border));
            if open < 0.5 {
                let early = canvas.faded(1.0 - 2.0 * open);
                scene.medal_texts(&early);
                early.selection(&points);
            }
        }
        self.list(canvas, scene, sheet, &places, &view, now);

        let late = canvas.faded((open * 2.0 - 1.0).max(0.0));
        let foot = places.foot();
        let label = late.say(&textures.eng, &self.texts.unlocked, 60.0, foot, 3.0, rgba(ACCENT_HI, 1.0));
        late.say(&textures.eng, &format!("{} / {MEDALS}", view.won.count_ones()), (60.0 + label + 28.0).max(290.0), foot, 3.0, rgba(WHITE, 1.0));
        let slide = self.slide.opacity(now);
        for (page, opacity) in [(0, 1.0 - slide), (1, slide)] {
            if opacity > 0.0 {
                turn(&late.faded(opacity), textures, places.turn(page), page, scheme);
            }
        }

        self.focused(&canvas.faded(open), textures, sheet, &places, now);

        // the top bar, the options screen's, slides in
        let (mut bar, layout) = (canvas.clone(), scene.layout);
        bar.origin.y -= 140.0 * (1.0 - open) * bar.k;
        bar.part3(&textures.option, GREY_BUTTON, 8.0, -6.0, -8.0, layout.w + 12.0, 128.0);
        bar.fill(0.0, 118.0, layout.w, PT, rgba(ACCENT, 0.55));
        bar.text(&textures.opt, &self.texts.title, layout.w / 2.0, 28.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
    }

    /// the pages side by side, the one up in the list's place
    fn list(&self, canvas: &Canvas, scene: &Scene, sheet: &TextureHandle, places: &Places, view: &View, now: Instant) {
        let (open, slide) = (self.open(now), smooth(self.slide.opacity(now)));
        let (from, to) = (scene.medal_place(), places.list());
        // out of the panel: each where it would be in a list that small
        let place = |i: usize| -> Place {
            let [x, y, w, h] = places.cell(i);
            let (across, down) = (lerp(from[2] / to[2], 1.0, open), lerp(from[3] / to[3], 1.0, open));
            [lerp(from[0], to[0], open) + (x - to[0]) * across, lerp(from[1], to[1], open) + (y - to[1]) * down, w * across, h * down]
        };
        let mut canvas = canvas.faded(open);
        if slide > 0.0 && slide < 1.0 {
            // clear of the details
            let screen = canvas.painter.ctx().content_rect();
            let edge = canvas.pos(places.detail()[0] - 12.0, 0.0).x;
            canvas.painter = canvas.painter.with_clip_rect(Rect::from_min_max(screen.min, Pos2::new(edge, screen.max.y)));
        }
        for (i, &lit) in self.lit.iter().enumerate() {
            if lit > 0.0 {
                let [x, y, w, h] = place(i);
                canvas.fill(x, y, w, h, rgba(ACCENT, 0.4 * lit));
            }
        }
        let wide = places.detail()[0] - 12.0;
        for (page, off) in [(0, -slide * wide), (1, (1.0 - slide) * wide)] {
            if off.abs() >= wide {
                continue;
            }
            let canvas = canvas.moved(off);
            for i in 0..PAGE {
                let [x, y, w, h] = place(i);
                let medal = Medal { i: page * PAGE + i, won: view.won(page * PAGE + i) };
                let inset = 6.0 * w / TILE;
                star(&canvas, sheet, medal.picture(), [x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset], self.shine(now));
            }
        }
        if open > 0.5 {
            canvas.faded(2.0 * open - 1.0).selection(&corners(place(view.cell)));
        }
    }

    /// the focused medal, large
    fn focused(&mut self, canvas: &Canvas, textures: &Textures, sheet: &TextureHandle, places: &Places, now: Instant) {
        let [x, y, w, h] = places.detail();
        let points = cut_by([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], 34.0);
        canvas.shade(&points, &[(y, rgba([52, 24, 8], 0.9)), (y + h, rgba([12, 6, 3], 0.95))], None);
        canvas.outline(&points, 3.0, rgba(ACCENT, 0.38));
        let (middle, down) = (x + w / 2.0, places.layout.y / 3.0);
        canvas.fill(x + 50.0, 652.0 + down, w - 100.0, 3.0, rgba(ACCENT, 0.6));
        let shine = self.shine(now);
        for (medal, opacity) in self.detail.layers(now) {
            let canvas = canvas.faded(opacity);
            let (name, lines) = &self.texts.medals[medal.message() - 1];
            star(&canvas, sheet, medal.picture(), [middle - 150.0, 216.0 + down, 300.0, 300.0], shine);
            canvas.text(&textures.eng, name, middle, 560.0 + down, 4.0, rgba(WHITE, 1.0), Align::Center, true, false);
            let lines = fitted(lines, w - 60.0, |text| textures.eng.font.width(text) * 3.0);
            for (i, line) in lines.iter().enumerate() {
                canvas.text(&textures.eng, line, middle, 700.0 + down + i as f32 * 60.0, 3.0, rgba(SOFT, 1.0), Align::Center, true, false);
            }
        }
    }
}

/// the game's lines; where one is too wide, the text in lines of our own, about as long as each other
fn fitted(lines: &[String], wide: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    if lines.iter().all(|line| width(line) <= wide) {
        return lines.to_vec();
    }
    let text = lines.join(" ");
    let at = |wide: f32| wrap(&text, wide, &width);
    let count = at(wide).len();
    (5..=20).map(|part| at(wide * part as f32 / 20.0)).find(|lines| lines.len() == count).unwrap_or_else(|| at(wide))
}

/// the console's button that leaves a page for the other
fn turn_button(page: usize) -> &'static str {
    if page == 0 { "R" } else { "L" }
}

/// its prompt: LB or RB, on the keyboard always Q and E (zakuro's MENU_PAGES)
fn prompt(button: &'static str, scheme: Scheme) -> Prompt {
    match scheme {
        Scheme::Controller => Prompt::Button(super::super::menu_letter(button)),
        Scheme::Keyboard => Prompt::Key(if button == "L" { "Q" } else { "E" }.into()),
    }
}

/// the arrow to the other page and its button
fn turn(canvas: &Canvas, textures: &Textures, [x, y, w, _]: Place, page: usize, scheme: Scheme) {
    let prompt = prompt(turn_button(page), scheme);
    if page == 0 {
        canvas.prompt_any(textures, &prompt, x + w - 100.0, y + 10.0);
        canvas.part_flipped(&textures.option, ARROW, x + w - 30.0, y + 12.0, 30.0, 36.0);
    } else {
        canvas.part(&textures.option, ARROW, x, y + 12.0, 30.0, 36.0, Color32::WHITE);
        canvas.prompt_any(textures, &prompt, x + 42.0, y + 10.0);
    }
}

/// a won medal's place in the sheet, by its number from 0
pub(super) fn picture(medal: usize) -> [u8; 2] {
    CELLS[KINDS[medal.min(MEDALS - 1)] as usize]
}

/// a medal of the game's sheet, at 4x; shine: how far on the rayed ones' is
pub(super) fn star(canvas: &Canvas, sheet: &TextureHandle, cell: [u8; 2], [x, y, w, h]: Place, shine: f32) {
    let [sx, sy] = cell.map(|i| (i as f32 * 35.0 + 1.0) * 4.0);
    canvas.part(sheet, [sx, sy, 132.0, 132.0], x, y, w, h, Color32::WHITE);
    if cell != RAYED {
        return;
    }
    if shine < SWEEP {
        // the star again, added, lit along a slanted band on its way from the lower left
        const N: usize = 16;
        let (band, [tw, th]) = (lerp(0.1, 0.9, shine / SWEEP), size(sheet).map(|v| v as f32));
        let mut mesh = Mesh::with_texture(canvas.suited(sheet, 132.0, w));
        for i in 0..(N + 1) * (N + 1) {
            let [u, v] = [i % (N + 1), i / (N + 1)].map(|c| c as f32 / N as f32);
            let light = (1.0 - ((u + 1.0 - v) / 2.0 - band).abs() / 0.09).max(0.0);
            let light = (light * 255.0).round() as u8;
            let color = Color32::from_rgba_premultiplied(light, light, light, 0);
            mesh.vertices.push(Vertex { pos: canvas.pos(x + u * w, y + v * h), uv: Pos2::new((sx + u * 132.0) / tw, (sy + v * 132.0) / th), color });
        }
        for i in (0..(N + 1) * N).filter(|i| i % (N + 1) < N) {
            let [a, b, c, d] = [i, i + 1, i + N + 1, i + N + 2].map(|i| i as u32);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
        canvas.painter.add(Shape::mesh(mesh));
    }
    let glint = ((shine - GLINT[0]) / (GLINT[1] - GLINT[0])).clamp(0.0, 1.0);
    if glint > 0.0 && glint < 1.0 {
        let strength = (glint * std::f32::consts::PI).sin();
        let (cx, cy, arm) = (x + 0.81 * w, y + 0.1 * h, 0.16 * w * strength);
        let (tip, middle) = (rgba([255, 250, 215], 0.0), rgba([255, 250, 215], strength));
        let mut mesh = Mesh::default();
        for [dx, dy] in [[1.0, 0.0], [0.0, 1.0]] {
            // a needle each way, clear at its tips
            let (first, thin) = (mesh.vertices.len() as u32, 0.022 * w);
            mesh.colored_vertex(canvas.pos(cx - dx * arm, cy - dy * arm), tip);
            mesh.colored_vertex(canvas.pos(cx + dy * thin / 2.0, cy + dx * thin / 2.0), middle);
            mesh.colored_vertex(canvas.pos(cx - dy * thin / 2.0, cy - dx * thin / 2.0), middle);
            mesh.colored_vertex(canvas.pos(cx + dx * arm, cy + dy * arm), tip);
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 2, first + 3);
        }
        canvas.painter.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [[f32; 2]; 3] = [[1920.0, 1080.0], [1920.0, 1200.0], [2520.0, 1080.0]];

    fn mouse() -> Mouse {
        Mouse::default()
    }

    #[test]
    fn unpacks_what_the_game_hands_over() {
        let view = View::unpack(0x1_0109, [1, 1 << 2 | 1 << 6]).unwrap();
        assert_eq!((view.page, view.cell, view.won.count_ones()), (1, 9, 3));
        assert_eq!(view.medal(), Medal { i: 34, won: true });
        assert_eq!(View::unpack(0, [0; 2]), None);
    }

    #[test]
    fn secret_ones_say_nothing_till_won() {
        let medal = |i, won| Medal { i, won };
        assert_eq!((medal(14, false).message(), medal(14, false).picture()), (51, NOT_WON));
        assert_eq!((medal(14, true).message(), medal(14, true).picture()), (15, [1, 1]));
        assert_eq!((medal(6, false).message(), medal(6, false).picture()), (7, NOT_WON));
    }

    #[test]
    fn no_word_is_left_alone_by_a_line_too_wide() {
        let lines = ["Clear it without missing a", "shot."].map(str::to_owned);
        let width = |text: &str| text.len() as f32;
        assert_eq!(fitted(&lines, 26.0, width), lines);
        assert_eq!(fitted(&lines, 24.0, width), ["Clear it without", "missing a shot."]);
    }

    #[test]
    fn nothing_overlaps_in_any_shape() {
        for [w, h] in SHAPES {
            let places = Places { layout: Layout::sized(w, h) };
            let [x, _, dw, dh] = places.detail();
            assert!(places.right() + 30.0 < x - 12.0);
            assert_eq!(x + dw, w - 60.0);
            let [_, y, _, th] = places.cell(24);
            assert!(y + th + 12.0 < places.foot());
            assert!(166.0 + dh <= h - 100.0);
            for page in 0..2 {
                let [tx, ty, tw, th] = places.turn(page);
                assert!(tx > 290.0 + 180.0 && tx + tw <= places.right() + 30.0 && ty + th < h - 100.0);
            }
            for i in 0..PAGE {
                let [x, y, w, h] = places.cell(i);
                assert_eq!(places.cell_at(Pos2::new(x + w / 2.0, y + h / 2.0)), Some(i));
            }
        }
    }

    #[test]
    fn the_wheel_turns_one_page_and_stays() {
        let places = Places { layout: Layout::sized(1920.0, 1080.0) };
        let view = |page| View { page, cell: 3, won: 0 };
        let wheel = |wheel| Mouse { wheel, ..mouse() };
        // a page still sliding doesn't lose it, and more of the same leads to the same page
        for (notches, to) in [(-1, 1), (-5, 1), (1, 0), (3, 0)] {
            for page in 0..2 {
                assert_eq!(request(&view(page), &places, false, None, wheel(notches)), Some(Ask::Page(to)));
            }
        }
    }

    #[test]
    fn the_mouse_focuses_and_turns() {
        let places = Places { layout: Layout::sized(1920.0, 1080.0) };
        let view = View { page: 0, cell: 3, won: 0 };
        let over = Some(Pos2::new(60.0 + 146.0 + 20.0, 166.0 + 146.0 + 20.0));
        let moved = Mouse { moved: true, ..mouse() };
        assert_eq!(request(&view, &places, true, over, moved), Some(Ask::Medal(6)));
        assert_eq!(request(&view, &places, true, over, mouse()), None, "a still mouse leaves the focus alone");
        assert_eq!(request(&view, &places, false, over, moved), None, "nor does it while a page slides");
        let click = Mouse { click: true, ..mouse() };
        assert_eq!(request(&view, &places, true, Some(Pos2::new(786.0, 940.0)), click), Some(Ask::Page(1)));
        assert_eq!(request(&View { page: 1, ..view }, &places, true, Some(Pos2::new(575.0, 940.0)), click), Some(Ask::Page(0)));
        assert_eq!(request(&View { page: 1, ..view }, &places, true, Some(Pos2::new(786.0, 940.0)), click), None, "only the arrow that's there");
    }
}
