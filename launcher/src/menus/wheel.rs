//! The signal wheel (the user, 2026-12-22; docs/DESIGN-CONTROLS.md "Signal wheel", approved mock
//! screenshots/mock/m7/17_signal_wheel.html): while the signal button is held in a mission in play,
//! TYPE A, the four signals and the D-pad arm that sends each, in a ring around the middle of the
//! game's picture. It only shows; the D-pad sends the signal as before (pad.rs, the game's own on
//! the keyboard).
//!
//! - The controller: B held WHEEL_AFTER with no D-pad press (pad.rs signal_hold). The keyboard: the
//!   console's X held (T) the same, the arms the keys on the D-pad (1 2 3 4), from the game's own
//!   pad (overrides/signal_wheel.c, SLOT_KEY_SIGNAL). Each only while it was used last.
//! - Fades in over FADE_IN, out over FADE_OUT when the button is let go. Goes at once, and not
//!   again for that hold, when a grab prompt waits, the grid, help, the pause or "Continue?" come,
//!   play ends, the window goes to the background or the scheme changes. Not under MISSION START's
//!   banner, in the middle for BANNER after play begins.
//! - An arm lights for LIT when the game started that gesture (overrides/signal_wheel.c,
//!   SLOT_EMOTION); a refused press lights nothing.
//! - Not while aiming: the game takes signals only with the upper body at rest
//!   (WaitUpperUseState), never while R aims.
//!
//! REM3D_WHEEL_LOG=<file>.launcher.log logs when it shows and goes.

use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, Pos2, Shape};
use zakuro::Scheme;

use super::{key_name, rgba, Align, Canvas, Textures, ACCENT, ACCENT_HI, CORNER, INK, PT, WHITE};
use crate::pad;

/// overrides/signal_wheel.c: the gesture the game last started, bits 8- a count
const SLOT_EMOTION: usize = 89;
/// overrides/signal_wheel.c, each game frame: the game's X (the keyboard's T) held for the signals
const SLOT_KEY_SIGNAL: usize = 90;
const KEY_PLAY: u32 = 1 << 31;
const KEY_X: u32 = 1 << 30;
const KEY_DPAD: u32 = 1 << 29;
const KEY_AIMING: u32 = 1 << 28;
/// overrides/inventory.c: mission starts << 16
const SLOT_INV_STATE: usize = 64;
/// MISSION START's banner stays this long in the middle after play begins (the pad taken, the
/// player acting)
const BANNER: Duration = Duration::from_millis(2500);

/// the user's "After 0.25 s held"
const WHEEL_AFTER: Duration = Duration::from_millis(250);
const FADE_IN: Duration = Duration::from_millis(120);
const FADE_OUT: Duration = Duration::from_millis(150);
/// an arm lit for a signal sent, then back to plain over LIT_BACK
const LIT: Duration = Duration::from_millis(300);
const LIT_BACK: Duration = Duration::from_millis(100);

// the mock's measures, in 1080p units of the game's picture
/// the hollow middle's half width: 240 across, 22 % of the picture's height
const R: f32 = 120.0;
const PH: f32 = 58.0;
/// the D-pad glyph and the key caps
const GL: f32 = 44.0;
const LABEL: f32 = 2.5;
const PAD: f32 = 10.0;
const CUT: f32 = 10.0;
const NOTCH: f32 = 9.0;
/// the plates' fill
const ALPHA: f32 = 0.70;

/// the arms in D-pad order: up, right, down, left; the signal each sends (overrides/signal_wheel.c:
/// up state 0x33, right 0x32, down 0x37, left 0x34), the game's gesture number for it, and the
/// console's D-pad button the keyboard's cap shows
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Arm {
    Up,
    Right,
    Down,
    Left,
}

const ARMS: [(Arm, &str, u32, &str); 4] = [
    (Arm::Up, "Go", 1, "D-pad up"),
    (Arm::Right, "Come on", 2, "D-pad right"),
    (Arm::Down, "Wait", 3, "D-pad down"),
    (Arm::Left, "Yes", 4, "D-pad left"),
];

/// which button holds the wheel, and its hold
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Holder {
    Pad(u32),
    Keys(u32),
}

/// what a frame of the wheel sees
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    /// the hold: whose, held now, a D-pad press under it, a reason it can't show
    hold: Option<(Holder, bool, bool, bool)>,
    /// something that takes the wheel away at once (help, the grid, the background...)
    gone: bool,
    /// the game's last gesture
    emotion: u32,
}

#[derive(Debug, Default)]
pub(super) struct Wheel {
    /// the hold watched, when it was first seen, and whether it can't show the wheel any more
    hold: Option<(Holder, Instant, bool)>,
    /// showing: since when it came or went, and which
    since: Option<(Instant, bool)>,
    /// drawn w/ the keyboard's caps
    keys: bool,
    lit: Option<(Arm, Instant)>,
    emotion: u32,
    /// the mission starts seen (overrides/inventory.c), and when play first came since
    starts: u32,
    acted: Option<Instant>,
}

impl Wheel {
    /// a save state was loaded: its mission's start and its last gesture are over
    pub(super) fn start_over(now: Instant) -> Wheel {
        Wheel {
            starts: zakuro::frontend_value(SLOT_INV_STATE) >> 16 & 0xFF,
            acted: now.checked_sub(BANNER).or(Some(now)),
            emotion: zakuro::frontend_value(SLOT_EMOTION),
            ..Wheel::default()
        }
    }

    /// one frame of the front end: help or the grid up, the scheme used last
    pub(super) fn update(&mut self, now: Instant, help: bool, grid: bool, scheme: Scheme) {
        let play = zakuro::frontend_value(pad::SLOT_PLAY) == 1;
        let keys = zakuro::frontend_value(SLOT_KEY_SIGNAL);
        let hold = match scheme {
            Scheme::Controller => {
                let h = pad::signal_hold();
                (h.serial != 0).then_some((Holder::Pad(h.serial), h.held, h.dpad, h.spoiled || h.aiming))
            }
            _ => (keys & 0xFFFF != 0).then_some((Holder::Keys(keys & 0xFFFF), keys & KEY_X != 0, keys & KEY_DPAD != 0, keys & KEY_AIMING != 0 || keys & KEY_PLAY == 0)),
        };
        // MISSION START's banner: from the first frame of play in a mission (not a saved moment
        // loaded in play, where no start was seen)
        let inv = zakuro::frontend_value(SLOT_INV_STATE);
        if inv >> 16 & 0xFF != self.starts {
            (self.starts, self.acted) = (inv >> 16 & 0xFF, None);
        }
        if play && self.acted.is_none() {
            self.acted = Some(now);
        }
        let banner = self.starts != 0 && self.acted.is_none_or(|at| now - at < BANNER);
        let gone = !play || banner || help || grid || zakuro::window_away() || zakuro::frontend_value(pad::SLOT_PROMPT) != 0;
        self.step(now, Seen { hold, gone, emotion: zakuro::frontend_value(SLOT_EMOTION) });
    }

    fn step(&mut self, now: Instant, seen: Seen) {
        let shown = self.shown();
        match seen.hold {
            Some((holder, held, dpad, cant)) => {
                if self.hold.is_none_or(|(was, _, _)| was != holder) {
                    // a new hold (or the other scheme's): from now, and only if the button is still
                    // down; one showing goes at once
                    if shown {
                        self.since = None;
                        log("gone at once: another hold");
                    }
                    self.hold = Some((holder, now, !held));
                    self.lit = None;
                }
                let shown = self.shown();
                let (_, at, spoiled) = self.hold.as_mut().expect("set above");
                // a D-pad press before the wheel came: the player knows them, no wheel this hold
                *spoiled |= cant || seen.gone || (dpad && !shown);
                let wanted = held && !*spoiled && now - *at >= WHEEL_AFTER;
                if *spoiled && shown {
                    // at once, no fade
                    self.since = None;
                    log("gone at once");
                } else if wanted && !shown {
                    self.set(now, true);
                    self.keys = matches!(holder, Holder::Keys(_));
                    log("shown");
                } else if !held && shown {
                    self.set(now, false);
                    log("fading out");
                }
            }
            None => {
                if shown {
                    self.set(now, false);
                }
                self.hold = None;
            }
        }
        // an arm lights for a gesture the game started while the wheel shows
        if seen.emotion != self.emotion {
            if self.shown() {
                if let Some(&(arm, ..)) = ARMS.iter().find(|&&(_, _, which, _)| which == seen.emotion & 0xF) {
                    self.lit = Some((arm, now));
                    log(&format!("lit {arm:?}"));
                }
            }
            self.emotion = seen.emotion;
        }
    }

    fn set(&mut self, now: Instant, on: bool) {
        let from = self.opacity(now);
        let elapsed = if on { FADE_IN.mul_f32(from) } else { FADE_OUT.mul_f32(1.0 - from) };
        self.since = Some((now - elapsed, on));
    }

    /// showing or coming
    fn shown(&self) -> bool {
        self.since.is_some_and(|(_, on)| on)
    }

    fn opacity(&self, now: Instant) -> f32 {
        match self.since {
            None => 0.0,
            Some((at, true)) => ((now - at).as_secs_f32() / FADE_IN.as_secs_f32()).clamp(0.0, 1.0),
            Some((at, false)) => 1.0 - ((now - at).as_secs_f32() / FADE_OUT.as_secs_f32()).clamp(0.0, 1.0),
        }
    }

    /// how lit an arm is: 1 for LIT, then down to 0 over LIT_BACK
    fn lit(&self, arm: Arm, now: Instant) -> f32 {
        match self.lit {
            Some((lit, at)) if lit == arm => {
                let t = now.saturating_duration_since(at);
                if t < LIT { 1.0 } else { 1.0 - ((t - LIT).as_secs_f32() / LIT_BACK.as_secs_f32()).min(1.0) }
            }
            _ => 0.0,
        }
    }

    pub(super) fn paint(&self, ctx: &egui::Context, textures: &Textures, now: Instant) {
        let opacity = self.opacity(now);
        if opacity == 0.0 {
            return;
        }
        let (canvas, [cx, cy]) = picture(ctx);
        let canvas = canvas.faded(opacity);
        for (arm, name, _, button) in ARMS {
            let lit = self.lit(arm, now);
            let cap = self.keys.then(|| key_name(button));
            plate(&canvas, textures, arm, name, cap.as_deref(), cx, cy, lit);
        }
    }
}

/// the game's picture (zakuro's top screen, its shape fitted to the window and centred) in units
/// of 1/1080 of its height, and its middle
fn picture(ctx: &egui::Context) -> (Canvas, [f32; 2]) {
    let screen = ctx.content_rect();
    let shape = zakuro::top_screen_width() / 240.0;
    let height = screen.height().min(screen.width() / shape).max(1.0);
    let k = height / 1080.0;
    let origin = Pos2::new(screen.center().x - height * shape / 2.0, screen.center().y - height / 2.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("rem3d menus")));
    (Canvas { painter, origin, k }, [540.0 * shape, 540.0])
}

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn colour([r, g, b, a]: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(r as u8, g as u8, b as u8, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn of(c: [u8; 3], a: f32) -> [f32; 4] {
    [c[0] as f32, c[1] as f32, c[2] as f32, a]
}

/// a plate w/ the mock's cut corners (top left, bottom right), filled top to bottom thru `stops`
/// (where, colour)
fn cut_plate(canvas: &Canvas, x: f32, y: f32, w: f32, h: f32, cut: f32, stops: &[(f32, [f32; 4])]) {
    // the edges at a height
    let left = |dy: f32| x + (cut - dy).max(0.0);
    let right = |dy: f32| x + w - (dy - (h - cut)).max(0.0);
    let at = |dy: f32| {
        let t = dy / h;
        let i = stops.iter().rposition(|&(s, _)| s <= t).unwrap_or(0);
        match stops.get(i + 1) {
            Some(&(s1, c1)) => mix(stops[i].1, c1, ((t - stops[i].0) / (s1 - stops[i].0)).clamp(0.0, 1.0)),
            None => stops[i].1,
        }
    };
    let mut levels = vec![0.0, cut, h - cut, h];
    levels.extend(stops.iter().map(|&(s, _)| s * h));
    levels.retain(|&l| (0.0..=h).contains(&l));
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    let mut mesh = egui::Mesh::default();
    for pair in levels.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let first = mesh.vertices.len() as u32;
        for (px, py, c) in [(left(a), a, at(a)), (right(a), a, at(a)), (right(b), b, at(b)), (left(b), b, at(b))] {
            mesh.colored_vertex(canvas.pos(px, y + py), colour(c));
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    canvas.painter.add(Shape::mesh(mesh));
}

/// the mock's D-pad glyph: the arm of this plate lit
fn dpad(canvas: &Canvas, x: f32, y: f32, size: f32, arm: Arm, lit: f32) {
    let k = size / 39.0;
    let hi = colour(mix(of(ACCENT_HI, 1.0), of(CORNER, 1.0), lit));
    let dim = colour(mix([125.0, 58.0, 16.0, 0.9], [60.0, 22.0, 0.0, 0.55], lit));
    let middle = colour(mix(of(ACCENT, 0.6), [60.0, 22.0, 0.0, 0.55], lit));
    let r = (2.0 * k * canvas.k).round() as u8;
    let part = |ax: f32, ay: f32, aw: f32, ah: f32, c: Color32, round: bool| {
        canvas.painter.rect_filled(canvas.rect(x + ax * k, y + ay * k, aw * k, ah * k), if round { r } else { 0 }, c);
    };
    let c = |a: Arm| if a == arm { hi } else { dim };
    part(14.0, 2.0, 11.0, 14.0, c(Arm::Up), true);
    part(14.0, 23.0, 11.0, 14.0, c(Arm::Down), true);
    part(2.0, 14.0, 14.0, 11.0, c(Arm::Left), true);
    part(23.0, 14.0, 14.0, 11.0, c(Arm::Right), true);
    part(14.0, 14.0, 11.0, 11.0, middle, false);
    canvas.painter.circle_filled(canvas.pos(x + 19.5 * k, y + 19.5 * k), 3.0 * k * canvas.k, rgba(INK, 1.0));
}

/// one arm's plate around the middle (cx, cy): the D-pad glyph or the key's cap, the name, a notch
/// pointing at the middle
#[allow(clippy::too_many_arguments)]
fn plate(canvas: &Canvas, textures: &Textures, arm: Arm, name: &str, cap: Option<&str>, cx: f32, cy: f32, lit: f32) {
    let font = &textures.eng;
    let glyph_w = cap.map_or(GL, |cap| (font.font.width(cap) * 2.0 + 8.0 * PT).max(GL));
    let tw = font.font.width(name) * LABEL;
    let w = PAD + glyph_w + 10.0 + tw + PAD + 4.0;
    let (x, y) = match arm {
        Arm::Up => (cx - w / 2.0, cy - R - PH),
        Arm::Down => (cx - w / 2.0, cy + R),
        Arm::Left => (cx - R - w, cy - PH / 2.0),
        Arm::Right => (cx + R, cy - PH / 2.0),
    };
    // the line, then the fill 2 in; lit: the grid's "in hand" orange
    let line = mix(of(ACCENT, 0.75 * ALPHA), of(ACCENT_HI, 0.95), lit);
    cut_plate(canvas, x, y, w, PH, CUT, &[(0.0, line), (1.0, line)]);
    let plain = [(0.0, [62.0, 30.0, 10.0, ALPHA]), (0.55, [38.0, 18.0, 6.0, ALPHA]), (1.0, [14.0, 6.0, 2.0, ALPHA])];
    let hot = [(0.0, [255.0, 150.0, 40.0, 0.95]), (0.55, [170.0, 70.0, 0.0, 0.9]), (1.0, [110.0, 40.0, 0.0, 0.9])];
    let fill: Vec<(f32, [f32; 4])> = plain.iter().zip(hot).map(|(&(s, a), (_, b))| (s, mix(a, b, lit))).collect();
    cut_plate(canvas, x + 2.0, y + 2.0, w - 4.0, PH - 4.0, CUT, &fill);
    // the glyph on the side nearest the middle for the left arm (name then glyph), else first
    let (gx, tx) = if arm == Arm::Left { (x + w - PAD - glyph_w, x + PAD + 2.0) } else { (x + PAD, x + PAD + glyph_w + 10.0) };
    let gy = y + (PH - GL) / 2.0;
    match cap {
        Some(cap) => {
            canvas.keycap_wide(font, cap, gx, gy, glyph_w, GL, 2.0);
        }
        None => dpad(canvas, gx, gy, GL, arm, lit),
    }
    canvas.text(font, name, tx, y + (PH - 16.0 * LABEL) / 2.0 + 1.0, LABEL, rgba(WHITE, 1.0), Align::Left, false, false);
    // the notch on the inner edge
    let n = NOTCH;
    let notch = colour(mix(of(ACCENT, 0.8), of(ACCENT_HI, 1.0), lit));
    let points: [[f32; 2]; 3] = match arm {
        Arm::Up => [[x + w / 2.0 - n, y + PH], [x + w / 2.0 + n, y + PH], [x + w / 2.0, y + PH + n]],
        Arm::Down => [[x + w / 2.0 - n, y], [x + w / 2.0 + n, y], [x + w / 2.0, y - n]],
        Arm::Left => [[x + w, y + PH / 2.0 - n], [x + w, y + PH / 2.0 + n], [x + w + n, y + PH / 2.0]],
        Arm::Right => [[x, y + PH / 2.0 - n], [x, y + PH / 2.0 + n], [x - n, y + PH / 2.0]],
    };
    canvas.painter.add(Shape::convex_polygon(points.iter().map(|&[px, py]| canvas.pos(px, py)).collect(), notch, egui::Stroke::NONE));
}

fn log(what: &str) {
    static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);
    static OPENED: std::sync::Once = std::sync::Once::new();
    OPENED.call_once(|| {
        if let Some(path) = std::env::var_os("REM3D_WHEEL_LOG").filter(|path| !path.is_empty()) {
            let mut path = std::path::PathBuf::from(path);
            path.set_extension("launcher.log");
            *FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = std::fs::File::create(path).ok();
        }
    });
    if let Some(file) = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
        let _ = writeln!(file, "{:.3} wheel {what}", start().elapsed().as_secs_f64());
    }
}

fn start() -> Instant {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *START.get_or_init(Instant::now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(serial: u32, held: bool, dpad: bool) -> Seen {
        Seen { hold: Some((Holder::Pad(serial), held, dpad, false)), gone: false, emotion: 0 }
    }

    #[test]
    fn shows_after_a_quarter_second_w_o_the_d_pad() {
        let mut w = Wheel::default();
        let t0 = Instant::now();
        w.step(t0, hold(1, true, false));
        assert!(!w.shown());
        w.step(t0 + Duration::from_millis(240), hold(1, true, false));
        assert!(!w.shown(), "not before 0.25 s");
        w.step(t0 + Duration::from_millis(260), hold(1, true, false));
        assert!(w.shown());
        // a signal under it keeps it
        w.step(t0 + Duration::from_millis(400), hold(1, true, true));
        assert!(w.shown(), "a D-pad press once it shows keeps it");
        w.step(t0 + Duration::from_millis(500), hold(1, false, true));
        assert!(!w.shown(), "B let go: it fades");
        assert!(w.opacity(t0 + Duration::from_millis(550)) > 0.0, "fading, not cut");
        assert_eq!(w.opacity(t0 + Duration::from_millis(660)), 0.0);
    }

    #[test]
    fn a_quick_signal_never_shows_it() {
        let mut w = Wheel::default();
        let t0 = Instant::now();
        w.step(t0, hold(1, true, false));
        w.step(t0 + Duration::from_millis(100), hold(1, true, true));
        w.step(t0 + Duration::from_millis(600), hold(1, true, true));
        assert!(!w.shown(), "a D-pad press before 0.25 s: no wheel for that hold");
        w.step(t0 + Duration::from_millis(700), hold(1, false, true));
        w.step(t0 + Duration::from_millis(800), hold(2, true, false));
        w.step(t0 + Duration::from_millis(1100), hold(2, true, false));
        assert!(w.shown(), "a new hold shows it again");
    }

    #[test]
    fn goes_at_once_and_stays_gone_for_the_hold() {
        let mut w = Wheel::default();
        let t0 = Instant::now();
        w.step(t0, hold(1, true, false));
        w.step(t0 + Duration::from_millis(300), hold(1, true, false));
        assert!(w.shown());
        w.step(t0 + Duration::from_millis(320), Seen { gone: true, ..hold(1, true, false) });
        assert_eq!(w.opacity(t0 + Duration::from_millis(320)), 0.0, "a prompt or the pause: gone that frame");
        w.step(t0 + Duration::from_millis(900), hold(1, true, false));
        assert!(!w.shown(), "not back for that hold");
    }

    #[test]
    fn lights_only_for_a_gesture_the_game_started() {
        let mut w = Wheel::default();
        let t0 = Instant::now();
        w.step(t0, hold(1, true, false));
        w.step(t0 + Duration::from_millis(300), hold(1, true, false));
        w.step(t0 + Duration::from_millis(400), hold(1, true, true));
        assert_eq!(w.lit(Arm::Up, t0 + Duration::from_millis(400)), 0.0, "a press alone lights nothing");
        w.step(t0 + Duration::from_millis(450), Seen { emotion: 1 << 8 | 2, ..hold(1, true, true) });
        assert_eq!(w.lit(Arm::Right, t0 + Duration::from_millis(500)), 1.0);
        assert_eq!(w.lit(Arm::Right, t0 + Duration::from_millis(900)), 0.0, "0.3 s, then back");
    }

    #[test]
    fn a_hold_seen_late_needs_the_button_down() {
        let mut w = Wheel::default();
        let t0 = Instant::now();
        // the first frame sees an old hold already let go
        w.step(t0, hold(4, false, false));
        w.step(t0 + Duration::from_millis(300), hold(4, false, false));
        assert!(!w.shown());
    }
}
