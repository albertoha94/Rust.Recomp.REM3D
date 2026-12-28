//! TYPE A on the controller, told for Xbox's and the default buttons (RECOMP SETTINGS moves them, controls.rs): the others' buttons do the same by their place, but
//! the Switch's A and B by their letter (zakuro's PadView::held; docs/DESIGN-CONTROLLERS.md) (the user, 2026-12-21; docs/DESIGN-CONTROLS.md "Controller, TYPE A",
//! approved mock screenshots/mock/m7/16_controller_type_a.html): in a mission in play, in CONTROL
//! TYPE A, with zakuro's own pad bindings, the controller's buttons give the game other 3DS buttons
//! than zakuro's layout by position does.
//!
//! | Xbox | the game gets |
//! |---|---|
//! | LT held | R held: aiming; the left stick walks (overrides/keyboard.c adds L), the right stick aims (aim.c) |
//! | RT, while LT is held | Y: the shot. Without LT nothing, and an RT held before LT shoots only when pressed again |
//! | A, not aiming | Y: the action (pick up, open...). An A held when aiming starts gives nothing till pressed again |
//! | X | B: reload, aiming or not (keyboard.c), stick down + X the quick turn |
//! | RB | A: the herb |
//! | B + D-pad | X held, then the D-pad: the signals. While B is held the D-pad does nothing else |
//! | while a game prompt waits ("B Break Free") | A, B, X, Y pressed then give the 3DS A, B, X, Y: the letter shown (below) |
//! | right stick click | X for a moment: the taunt (the game taunts as X is let go). Not with LT, B or the D-pad held |
//! | Y | nothing: opens and closes the inventory grid (menus/hub/inventory.rs) |
//! | D-pad left | nothing: a grenade, through the grid's pick (inventory.rs, grenade_step) |
//! | LB, D-pad up / down / right | L, up / down / right, as before |
//!
//! The game's button prompts ("Follow the letter shown", the user, 2026-12-22): while one waits
//! (SLOT_PROMPT), a face button pressed gives the 3DS button of its own letter, as drawn, till let
//! go or the prompt ends (at least PROMPT_HOLD frames), then nothing till let go: so no taunt, signal,
//! grid or reload comes from it. RB and RT pressed then give nothing till let go (the A and the shot
//! would answer or fail the prompt). A button held from before the prompt keeps its meaning.
//!
//! zakuro asks `layer` each frame the game runs (zakuro::set_pad_layer). A button pressed while the
//! layout is on is its own till let go, also if the layout goes meanwhile (the pause comes, play
//! ends); one held from before keeps zakuro's meaning till let go, so no press changes meaning or
//! counts twice. The layout is off in menus, the grid and TYPE B, C, D, and for good while the
//! player keeps a layout from a version that had zakuro's menu (`bindings_ours`).
//!
//! The game's frames (overrides/keyboard.c) tell us whether a mission is in play in TYPE A
//! (SLOT_PLAY); we tell them (SLOT_LAYER) whether the layout is on, and give aim.c the right stick
//! (SLOT_STICK_X / Y) while LT aims. REM3D_PAD_LOG=<file> logs what the layout gives the game.

use std::io::Write;
use std::sync::Mutex;

use zakuro::{PadButton as B, PadKind, PadLayered, PadView, Scheme};

use crate::controls::{self, Act, On, Slot, TypeATable};

/// overrides/keyboard.c, each game frame: 1 in a mission in play in TYPE A (the grid aside)
pub const SLOT_PLAY: usize = 83;
/// to the game's frames: the right stick while LT aims, x and y as f32 bits, after the dead zone
pub const SLOT_STICK_X: usize = 84;
pub const SLOT_STICK_Y: usize = 85;
/// to the game's frames: LAYER_ON while the layout is on
pub const SLOT_LAYER: usize = 86;
pub const LAYER_ON: u32 = 1;
/// overrides/keyboard.c, each game frame: the face buttons (the game's sGamePad bits) a button
/// prompt of the game's waits for now ("X Break Free"), 0 none
pub const SLOT_PROMPT: usize = 87;
/// to the game's frames: which letter the game's prompt icon draws for each 3DS button, from the
/// player's bindings (`prompt_letters`); overrides/keyboard.c changes only the icon's letter
pub const SLOT_PROMPT_LETTERS: usize = 91;
pub const SLOT_PROMPT_DPAD: usize = 92;
/// overrides/keyboard.c, each game frame: 1 while the game lets the player aim (in play, on their feet)
pub const SLOT_MAY_AIM: usize = 119;
/// and the control type (0-3) + 1 while a mission is in play and takes the buttons, 0 else
pub const SLOT_AIM_TYPE: usize = 120;
const TYPE_C: u32 = 2;

// the console's buttons, zakuro's PadState bits
const HID_A: u32 = 1;
const HID_B: u32 = 2;
const HID_RIGHT: u32 = 0x10;
const HID_LEFT: u32 = 0x20;
const HID_UP: u32 = 0x40;
const HID_DOWN: u32 = 0x80;
const HID_R: u32 = 0x100;
const HID_L: u32 = 0x200;
const HID_X: u32 = 0x400;
const HID_Y: u32 = 0x800;

/// the buttons the layout takes while it's on
const OURS: [B; 14] = [
    B::South,
    B::East,
    B::West,
    B::North,
    B::LeftTrigger,
    B::RightTrigger,
    B::LeftTrigger2,
    B::RightTrigger2,
    B::LeftThumb,
    B::RightThumb,
    B::DPadUp,
    B::DPadDown,
    B::DPadLeft,
    B::DPadRight,
];

/// the game takes the D-pad of a signal this many frames after X: it sees X pressed on a frame of
/// its own first, which ends its check for that frame (WaitUpperUseState 0x564FC0), and at 30 fps
/// it reads every other frame
const SIGNAL_AFTER: u32 = 3;
/// a signal's D-pad is held at least this long, so a quick tap still reaches the game
const SIGNAL_HOLD: u32 = 4;
/// the taunt's X: the game taunts when X is let go after it saw it pressed (0x564FF8, the arm at
/// uPlayer +0xF4B), so a few of its frames at 30 fps
const TAUNT_FRAMES: u32 = 6;
/// below this the left stick, while LT aims, is the circle pad centred: it never aims; above it
/// keyboard.c's L makes it the game's walk while aiming (zakuro_move_adds' 0.25)
const WALK_FROM: f32 = 0.25;
/// a prompt's letter is held at least this long, so the game, at 30 fps, sees it even when the
/// press ends the prompt that frame
const PROMPT_HOLD: u32 = 4;
/// the face buttons, by what they mean (PadView::held), and the 3DS button of the letter printed on
/// them, for the game's prompts; the PS5's shapes as Xbox's letters
const LETTERS: [(B, u32); 4] = [(B::South, HID_A), (B::East, HID_B), (B::West, HID_X), (B::North, HID_Y)];
/// the Switch's: its left button is Y, its top one X (its A and B already mean A and B)
const LETTERS_SWITCH: [(B, u32); 4] = [(B::South, HID_A), (B::East, HID_B), (B::West, HID_Y), (B::North, HID_X)];

fn letters(kind: PadKind) -> [(B, u32); 4] {
    if kind == PadKind::Switch { LETTERS_SWITCH } else { LETTERS }
}
/// the right stick's dead zone
const AIM_DEAD: f32 = 0.2;
/// the grid's stick: a way counts past this, and again once back under GRID_STICK_BACK
const GRID_STICK: f32 = 0.5;
const GRID_STICK_BACK: f32 = 0.3;

/// D-pad arms, in the grid's way order: up, left, down, right
const ARMS: [B; 4] = [B::DPadUp, B::DPadLeft, B::DPadDown, B::DPadRight];

/// what the grid takes from the controller while it's up (menus/hub/inventory.rs, take_grid)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridPad {
    /// a way pressed (up, left, down, right) since the last take, and the way held now
    pub fresh: Option<usize>,
    pub held: Option<usize>,
    pub choose: bool,
    pub close: bool,
}

/// asks of the layout's for the front end, taken by it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Asks {
    grid_toggle: bool,
    grenade: bool,
    grid: GridPad,
}

#[derive(Debug, Default)]
struct Signal {
    arm: u32,
    /// frames since the press, and the one the game gets the arm from
    age: u32,
    from: u32,
    /// the arm is still held
    held: bool,
}

/// a face button pressed for a prompt
#[derive(Debug)]
struct Letter {
    button: B,
    bit: u32,
    age: u32,
    giving: bool,
}

#[derive(Debug, Default)]
pub struct TypeA {
    /// buttons pressed while the layout was on: its own till let go
    ours: Vec<B>,
    /// held at the last frame
    before: Vec<B>,
    /// A held when aiming started: nothing till pressed again
    a_ended: bool,
    /// RT pressed while LT was held
    rt_armed: bool,
    /// B + D-pad: X held while B is, the D-pad arms on their way
    signal_x: bool,
    /// frames X has been held for them
    x_age: u32,
    signals: Vec<Signal>,
    taunt: u32,
    /// face buttons pressed while a prompt waited: their own letter, nothing else till let go
    letters: Vec<Letter>,
    /// RB and RT pressed while a prompt waited: nothing till let go
    muted: Vec<B>,
    /// the grid's stick way, counted till back under GRID_STICK_BACK
    stick_way: Option<usize>,
    /// B held for the signals, for the signal wheel (menus/wheel.rs)
    hold: PadHold,
    aim: AimLatch,
}

/// an aim button that's pressed once to aim and once more to stop
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AimLatch {
    pub on: bool,
}

impl AimLatch {
    /// a frame: whether the button was pressed, and whether aiming can go on. Once it can't (the game stopped it, a
    /// pause, a prompt, another device), it's over till the button is pressed again
    pub fn step(&mut self, pressed: bool, can: bool) {
        self.on = can && self.on != pressed;
    }
}

/// B held for the signals, for the signal wheel (menus/wheel.rs)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadHold {
    /// a count of B presses: a new hold
    pub serial: u32,
    /// B is held now, giving signals
    pub held: bool,
    /// a D-pad arm was pressed under this hold
    pub dpad: bool,
    /// a prompt waited or the layout went off under this hold: no wheel for it
    pub spoiled: bool,
    /// LT aims now
    pub aiming: bool,
}

/// what the frame of the layout needs from the front end
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// a mission in play in TYPE A, w/ our bindings
    pub on: bool,
    /// the grid is up
    pub grid: bool,
    /// the face buttons a prompt waits for (SLOT_PROMPT)
    pub prompt: u32,
    /// the aim button is pressed once to aim and once more to stop (CAMERA AND AIM)
    pub toggle: bool,
    /// the game lets the player aim now (SLOT_MAY_AIM)
    pub may_aim: bool,
}

impl TypeA {
    /// one frame, w/ the player's buttons for the actions: what the layout gives the game, and what it asks of the front
    /// end. The rules go w/ the action, whatever button it's on
    fn frame(&mut self, view: &PadView, state: State, table: &TypeATable) -> (PadLayered, Asks) {
        let on_act = |act: Act| table.on(act);
        let held = |button: B| view.holding(button);
        let pressed = |button: B, before: &[B]| held(button) && !before.contains(&button);
        let before = std::mem::take(&mut self.before);
        self.ours.retain(|&button| held(button));
        let on = state.on && !state.grid;
        if on {
            for button in OURS {
                if pressed(button, &before) && !self.ours.contains(&button) {
                    self.ours.push(button);
                }
            }
        }
        let mut asks = Asks::default();
        if state.grid {
            asks.grid = self.grid(view, &before, table.on(Act::Inventory));
        } else {
            self.stick_way = None;
        }
        // the game's prompts: the letter shown
        let fresh_ours = |button: B| self.ours.contains(&button) && !before.contains(&button);
        let (mut started, mut muted) = (Vec::new(), Vec::new());
        if on && state.prompt != 0 {
            for (button, _) in LETTERS.into_iter().filter(|&(button, _)| fresh_ours(button)) {
                // the letter printed on the controller it's pressed on
                let kind = view.by.iter().find(|&&(other, _)| other == button).map_or(PadKind::Xbox, |&(_, kind)| kind);
                started.extend(letters(kind).into_iter().find(|&(other, _)| other == button).map(|(button, bit)| Letter { button, bit, age: 0, giving: true }));
            }
            muted.extend([Act::Herb, Act::Shoot, Act::Action, Act::Reload, Act::Signals, Act::Taunt, Act::Inventory].map(on_act).into_iter().filter(|&button| fresh_ours(button)));
        }
        self.letters.retain(|letter| held(letter.button));
        self.letters.extend(started);
        self.muted.retain(|&button| held(button));
        self.muted.extend(muted);
        let mut buttons = 0;
        for letter in &mut self.letters {
            letter.giving &= state.prompt != 0 || letter.age < PROMPT_HOLD;
            if letter.giving {
                buttons |= letter.bit;
            }
            letter.age += 1;
        }
        let ours = |button: B| self.ours.contains(&button) && !self.letters.iter().any(|letter| letter.button == button) && !self.muted.contains(&button);
        let fresh = |button: B| ours(button) && !before.contains(&button);
        let aim = on_act(Act::Aim);
        self.aim.step(fresh(aim), state.toggle && on && state.may_aim && state.prompt == 0);
        let lt = if state.toggle { self.aim.on } else { ours(aim) };
        if lt {
            buttons |= HID_R;
        } else {
            self.rt_armed = false;
        }
        if ours(on_act(Act::Strafe)) {
            buttons |= HID_L;
        }
        // the action, never a shot
        if !ours(on_act(Act::Action)) {
            self.a_ended = false;
        } else if lt {
            self.a_ended = true;
        }
        if ours(on_act(Act::Action)) && !self.a_ended {
            buttons |= HID_Y;
        }
        // the shot
        if fresh(on_act(Act::Shoot)) {
            self.rt_armed = lt;
        }
        if !ours(on_act(Act::Shoot)) {
            self.rt_armed = false;
        }
        if lt && self.rt_armed {
            buttons |= HID_Y;
        }
        if ours(on_act(Act::Reload)) {
            buttons |= HID_B;
        }
        if ours(on_act(Act::Herb)) {
            buttons |= HID_A;
        }
        // B + D-pad: the signals; B alone nothing
        let signals = on_act(Act::Signals);
        let b = ours(signals);
        if b && fresh(signals) {
            self.hold = PadHold { serial: self.hold.serial.wrapping_add(1), ..PadHold::default() };
        }
        self.hold.held = b && on;
        self.hold.aiming = lt;
        self.hold.spoiled |= state.prompt != 0 || !on;
        self.hold.dpad |= b && ARMS.iter().any(|&arm| arm != signals && fresh(arm));
        let arm_bits = [(B::DPadUp, HID_UP), (B::DPadDown, HID_DOWN), (B::DPadLeft, HID_LEFT), (B::DPadRight, HID_RIGHT)];
        if b {
            for (arm, bit) in arm_bits {
                if arm != signals && fresh(arm) {
                    if !self.signal_x {
                        (self.signal_x, self.x_age) = (true, 0);
                    }
                    // the game has to see X first; a later one finds it held already
                    self.signals.push(Signal { arm: bit, age: 0, from: SIGNAL_AFTER.saturating_sub(self.x_age), held: true });
                }
            }
        } else {
            self.signal_x = false;
            self.signals.clear();
        }
        for signal in &mut self.signals {
            signal.held &= arm_bits.iter().any(|&(arm, bit)| bit == signal.arm && ours(arm));
            if signal.age >= signal.from && (signal.held || signal.age < signal.from + SIGNAL_HOLD) {
                buttons |= signal.arm;
            }
            signal.age += 1;
        }
        self.signals.retain(|signal| signal.held || signal.age < signal.from + SIGNAL_HOLD);
        if self.signal_x {
            buttons |= HID_X;
            self.x_age += 1;
        }
        // the weapons, the dash, a grenade: the D-pad's by default, which is the signals' alone while their button is
        // held (a prompt's press of it too), and so are these wherever they are: the game would take them for a signal
        if !self.ours.contains(&signals) {
            for (act, bit) in [(Act::Previous, HID_UP), (Act::Next, HID_DOWN), (Act::Dash, HID_RIGHT)] {
                if ours(on_act(act)) {
                    buttons |= bit;
                }
            }
            asks.grenade = fresh(on_act(Act::Grenade));
        }
        // the taunt
        let taunt = on_act(Act::Taunt);
        let dpad = ARMS.iter().any(|&arm| arm != taunt && held(arm));
        if fresh(taunt) && !lt && !held(signals) && !dpad && self.taunt == 0 {
            self.taunt = TAUNT_FRAMES;
        }
        if self.taunt > 0 {
            buttons |= HID_X;
            self.taunt -= 1;
        }
        asks.grid_toggle = fresh(on_act(Act::Inventory));
        // while LT aims, the left stick walks or is still, never aims
        let circle = (lt && on).then(|| if view.left[0].hypot(view.left[1]) < WALK_FROM { [0.0; 2] } else { view.left });
        self.before = view.held.clone();
        (PadLayered { taken: self.ours.clone(), buttons, circle }, asks)
    }

    /// the grid's presses: the D-pad and the left stick move, A chooses, B closes, and the button that opened it
    fn grid(&mut self, view: &PadView, before: &[B], opens: B) -> GridPad {
        let fresh = |button: B| view.holding(button) && !before.contains(&button);
        let [x, y] = view.left;
        let lean = x.abs().max(y.abs());
        let stick = (lean > GRID_STICK).then(|| if x.abs() > y.abs() { if x < 0.0 { 1 } else { 3 } } else if y > 0.0 { 0 } else { 2 });
        let stick_fresh = match (stick, self.stick_way) {
            (Some(way), None) => {
                self.stick_way = Some(way);
                Some(way)
            }
            _ => None,
        };
        if lean < GRID_STICK_BACK {
            self.stick_way = None;
        }
        let arm_fresh = ARMS.iter().position(|&arm| arm != opens && fresh(arm));
        let arm_held = ARMS.iter().position(|&arm| arm != opens && view.holding(arm));
        GridPad {
            fresh: arm_fresh.or(stick_fresh),
            held: arm_held.or(self.stick_way),
            choose: fresh(B::South) && opens != B::South,
            close: fresh(B::East) || fresh(opens),
        }
    }
}

/// the right stick for aim.c, after its dead zone (no ramp): 0 under it, full at full tilt
pub fn aim_stick([x, y]: [f32; 2]) -> [f32; 2] {
    let lean = x.hypot(y);
    if lean < AIM_DEAD {
        return [0.0; 2];
    }
    let k = ((lean - AIM_DEAD) / (1.0 - AIM_DEAD)).min(1.0) / lean;
    [x * k, y * k]
}

/// whether TYPE A has its own table of buttons: not while the player keeps a layout from an earlier version, made in
/// zakuro's menu (controls.rs)
pub fn bindings_ours() -> bool {
    !controls::now().old_layout
}

/// the game's prompt icon (the user, 2026-12-22: "The button that answers it"): its letter table
/// is A B X Y L R and the D-pad's up right down left (0-9); for each 3DS button in that order, the
/// letter printed on the button bound to it, on the controller used last (Xbox's: South is A,
/// East B, West X, North Y, LB L, RB R; the Switch's South is B, East A, West Y, North X; the PS5's
/// shapes go as Xbox's letters, menus/prompt_keys.rs draws them), PROMPT_KEEP where the table can't draw it (a trigger, a
/// stick, nothing bound). Nibbles from the low end: A..R in the first value, the D-pad in the second.
/// PROMPT_SET marks it filled in; PROMPT_LAYOUT that TYPE A's controller layout has its bindings
/// (then the plain action is Xbox A and grab letters are answered by their own letter)
pub const PROMPT_SET: u32 = 1 << 31;
pub const PROMPT_LAYOUT: u32 = 1 << 30;
/// the scope's zoom is on the D-pad's up and down: in TYPE A's layout, and in TYPE C (overrides/scope.c: its cross)
pub const PROMPT_CROSS: u32 = 1 << 29;
pub const PROMPT_CROSS_C: u32 = 1 << 28;
pub const PROMPT_KEEP: u32 = 0xF;

pub fn prompt_letters(bound: impl Fn(&str) -> Option<String>, layout: bool, kind: PadKind) -> (u32, u32) {
    const CONSOLE: [&str; 10] = ["A", "B", "X", "Y", "L", "R", "D-pad up", "D-pad right", "D-pad down", "D-pad left"];
    const DEFAULTS: [&str; 10] = ["East", "South", "North", "West", "LeftTrigger", "RightTrigger", "DPadUp", "DPadRight", "DPadDown", "DPadLeft"];
    // w/o zakuro's bindings yet (tests, the first frames) they're its defaults
    let none_yet = bound("A").is_none();
    let letter = |i: usize| -> u32 {
        let on = if none_yet { Some(DEFAULTS[i].to_owned()) } else { bound(CONSOLE[i]) };
        let switch = kind == PadKind::Switch;
        match on.as_deref() {
            Some("South") if switch => 1,
            Some("East") if switch => 0,
            Some("West") if switch => 3,
            Some("North") if switch => 2,
            Some("South") => 0,
            Some("East") => 1,
            Some("West") => 2,
            Some("North") => 3,
            Some("LeftTrigger") => 4,
            Some("RightTrigger") => 5,
            Some("DPadUp") => 6,
            Some("DPadRight") => 7,
            Some("DPadDown") => 8,
            Some("DPadLeft") => 9,
            _ => PROMPT_KEEP,
        }
    };
    let faces = (0..6).fold(0, |all, i| all | letter(i) << (4 * i));
    let dpad = (6..10).fold(0, |all, i| all | letter(i) << (4 * (i - 6)));
    (PROMPT_SET | if layout { PROMPT_LAYOUT } else { 0 } | faces, dpad)
}

static LAYOUT: Mutex<Option<TypeA>> = Mutex::new(None);
static ASKS: Mutex<Asks> = Mutex::new(Asks { grid_toggle: false, grenade: false, grid: GridPad { fresh: None, held: None, choose: false, close: false } });
static HOLD: Mutex<PadHold> = Mutex::new(PadHold { serial: 0, held: false, dpad: false, spoiled: false, aiming: false });
static GRID_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// a save state was loaded: presses waiting for the grid and an aim button pressed once are of the moment before
pub fn state_loaded() {
    set_grid_up(false);
    let mut asks = ASKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    *asks = Asks { grid: GridPad { held: asks.grid.held, ..GridPad::default() }, ..Asks::default() };
    drop(asks);
    if let Some(layout) = LAYOUT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
        layout.aim = AimLatch::default();
    }
    AIM_ENDS.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// the latches of AimToggle, which main.rs holds, let go at the next frame
static AIM_ENDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// the grid is up or not (inventory.rs, each frame)
pub fn set_grid_up(up: bool) {
    GRID_UP.store(up, std::sync::atomic::Ordering::Relaxed);
}

/// Y pressed in play since the last call: the grid opens or closes
pub fn take_grid_toggle() -> bool {
    std::mem::take(&mut ASKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).grid_toggle)
}

/// D-pad left pressed in play since the last call: a grenade (inventory.rs)
pub fn take_grenade() -> bool {
    std::mem::take(&mut ASKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).grenade)
}

/// the grid's presses since the last call, and what's held now
pub fn take_grid() -> GridPad {
    let mut asks = ASKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let grid = asks.grid;
    asks.grid = GridPad { held: grid.held, ..GridPad::default() };
    grid
}

/// B held for the signals now (the signal wheel)
pub fn signal_hold() -> PadHold {
    *HOLD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// whether aiming can go on: the game lets the player, nothing of ours is over it and the window is in front
fn may_aim() -> bool {
    zakuro::frontend_value(SLOT_MAY_AIM) == 1 && !GRID_UP.load(std::sync::atomic::Ordering::Relaxed) && !zakuro::window_away()
}

/// a proximity bomb is in hand: the aim button sets it, so it's as it's held
pub fn sets_bomb() -> bool {
    zakuro::frontend_value(SLOT_MAY_AIM) == 2
}

/// the aim button pressed once, on the keyboard and mouse and in the control types TYPE A's table isn't for: the 3DS's
/// aim button is R, TYPE C's L (zakuro::set_buttons_filter)
#[derive(Default)]
pub struct AimToggle {
    latches: [AimLatch; 2],
    held: [bool; 2],
}

impl AimToggle {
    /// the keyboard's buttons and the controllers' as the game gets them
    fn frame(&mut self, buttons: [u32; 2], aim: u32, toggles: [bool; 2], can: [bool; 2]) -> [u32; 2] {
        let mut out = buttons;
        for i in 0..2 {
            let held = buttons[i] & aim != 0;
            let was = std::mem::replace(&mut self.held[i], held);
            let pressed = held && !was;
            self.latches[i].step(pressed, toggles[i] && can[i]);
            if toggles[i] {
                out[i] = buttons[i] & !aim | if self.latches[i].on { aim } else { 0 };
            }
        }
        out
    }

    /// in a mission only: elsewhere the buttons are the menus'
    pub fn filter(&mut self, keys: u32, pads: u32) -> [u32; 2] {
        let own = controls::now();
        if AIM_ENDS.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.latches = Default::default();
        }
        let playing = zakuro::frontend_value(SLOT_AIM_TYPE);
        if playing == 0 {
            *self = AimToggle::default();
            return [keys, pads];
        }
        let aim = if playing - 1 == TYPE_C { HID_L } else { HID_R };
        let (can, scheme) = (may_aim() && zakuro::frontend_value(SLOT_PROMPT) == 0, zakuro::input_scheme());
        // TYPE A's table has the controller's own latch
        let layer = zakuro::frontend_value(SLOT_LAYER) & LAYER_ON != 0;
        let toggles = [own.aim_toggle[0], own.aim_toggle[1] && !layer].map(|toggle| toggle && !sets_bomb());
        self.frame([keys, pads], aim, toggles, [can && scheme == Scheme::Keyboard, can && scheme == Scheme::Controller])
    }
}

/// zakuro's call each frame of the game
pub fn layer(view: &PadView) -> PadLayered {
    let ours = bindings_ours();
    let (letters, dpad) = prompt_letters(|name| zakuro::console_pad_button(name), ours, zakuro::pad_kind());
    let own = controls::now();
    let cross = |up: Slot, down: Slot| own.get(up) == On::Pad(B::DPadUp) && own.get(down) == On::Pad(B::DPadDown);
    let crosses = [(PROMPT_CROSS, Slot::A(Act::Previous), Slot::A(Act::Next)), (PROMPT_CROSS_C, Slot::Pad("D-pad up"), Slot::Pad("D-pad down"))];
    let crosses = crosses.into_iter().filter(|&(_, up, down)| cross(up, down)).fold(0, |all, (bit, ..)| all | bit);
    zakuro::set_frontend_value(SLOT_PROMPT_LETTERS, letters | crosses);
    zakuro::set_frontend_value(SLOT_PROMPT_DPAD, dpad);
    let state = State {
        on: zakuro::frontend_value(SLOT_PLAY) == 1 && ours,
        grid: GRID_UP.load(std::sync::atomic::Ordering::Relaxed),
        prompt: zakuro::frontend_value(SLOT_PROMPT),
        toggle: own.aim_toggle[1] && !sets_bomb(),
        may_aim: may_aim() && zakuro::input_scheme() == Scheme::Controller,
    };
    let mut layout = LAYOUT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let layout = layout.get_or_insert_with(TypeA::default);
    let (layered, asks) = layout.frame(view, state, &own.type_a);
    *HOLD.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = layout.hold;
    {
        let mut all = ASKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        all.grid_toggle |= asks.grid_toggle;
        all.grenade |= asks.grenade;
        all.grid.fresh = asks.grid.fresh.or(all.grid.fresh);
        all.grid.held = asks.grid.held;
        all.grid.choose |= asks.grid.choose;
        all.grid.close |= asks.grid.close;
    }
    let on = state.on && !state.grid;
    zakuro::set_frontend_value(SLOT_LAYER, if on { LAYER_ON } else { 0 });
    let aim = if on && layered.buttons & HID_R != 0 { aim_stick(view.right) } else { [0.0; 2] };
    zakuro::set_frontend_value(SLOT_STICK_X, aim[0].to_bits());
    zakuro::set_frontend_value(SLOT_STICK_Y, aim[1].to_bits());
    log(&layered, on);
    layered
}

fn log(layered: &PadLayered, on: bool) {
    static FILE: Mutex<Option<(std::fs::File, String)>> = Mutex::new(None);
    static OPENED: std::sync::Once = std::sync::Once::new();
    OPENED.call_once(|| {
        if let Some(path) = std::env::var_os("REM3D_PAD_LOG").filter(|path| !path.is_empty()) {
            if let Ok(file) = std::fs::File::create(path) {
                *FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((file, String::new()));
            }
        }
    });
    let mut file = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some((file, last)) = file.as_mut() else { return };
    let line = format!("on {} gives {:03X} taken {:?} circle {:?}", on as u8, layered.buttons, layered.taken, layered.circle);
    if line != *last {
        let _ = writeln!(file, "{:.3} {line}", start().elapsed().as_secs_f64());
        *last = line;
    }
}

fn start() -> std::time::Instant {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *START.get_or_init(std::time::Instant::now)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: State = State { on: true, grid: false, prompt: 0, toggle: false, may_aim: true };
    const OFF: State = State { on: false, grid: false, prompt: 0, toggle: false, may_aim: true };

    fn view(held: &[B]) -> PadView {
        PadView { held: held.to_vec(), ..PadView::default() }
    }

    fn run(layout: &mut TypeA, state: State, held: &[B]) -> u32 {
        layout.frame(&view(held), state, &TypeATable::default()).0.buttons
    }

    #[test]
    fn lt_aims_rt_shoots_only_while_aiming() {
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::RightTrigger2]), 0, "RT alone: nothing");
        assert_eq!(run(&mut a, ON, &[B::RightTrigger2, B::LeftTrigger2]), HID_R, "RT held before LT: no shot");
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger2]), HID_R);
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger2, B::RightTrigger2]), HID_R | HID_Y);
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger2, B::RightTrigger2]), HID_R | HID_Y, "held: the game's held shot");
        assert_eq!(run(&mut a, ON, &[B::RightTrigger2]), 0, "LT let go: no shot");
        assert_eq!(run(&mut a, ON, &[B::RightTrigger2, B::LeftTrigger2]), HID_R, "and none till RT again");
    }

    #[test]
    fn a_acts_not_while_aiming_and_ends_when_aiming_starts() {
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::South]), HID_Y);
        assert_eq!(run(&mut a, ON, &[B::South, B::LeftTrigger2]), HID_R);
        assert_eq!(run(&mut a, ON, &[B::South]), 0, "ended for good");
        run(&mut a, ON, &[]);
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger2, B::South]), HID_R, "A while aiming: nothing");
    }

    #[test]
    fn x_reloads_rb_herb_lb_strafes() {
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::West]), HID_B);
        assert_eq!(run(&mut a, ON, &[B::West, B::LeftTrigger2]), HID_B | HID_R);
        assert_eq!(run(&mut a, ON, &[B::RightTrigger]), HID_A);
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger]), HID_L);
        assert_eq!(run(&mut a, ON, &[B::North]), 0, "Y: the grid, nothing for the game");
    }

    #[test]
    fn a_prompt_gets_the_letter_shown_and_nothing_leaks_after() {
        let asks = State { prompt: 0x1000, ..ON };
        for (button, bit) in LETTERS {
            let mut a = TypeA::default();
            let gave: Vec<u32> = (0..3).map(|_| run(&mut a, asks, &[button])).collect();
            assert_eq!(gave, [bit; 3], "{button:?}: its own letter while the prompt waits");
            // the press ended the prompt: the letter runs out, then nothing till let go
            let after: Vec<u32> = (0..4).map(|_| run(&mut a, ON, &[button])).collect();
            assert_eq!(after, [bit, 0, 0, 0], "{button:?}: nothing after the prompt");
            run(&mut a, ON, &[]);
        }
        // Y: no grid; B held past the end: no signal, the D-pad nothing
        let mut a = TypeA::default();
        assert!(!a.frame(&view(&[B::North]), asks, &TypeATable::default()).1.grid_toggle, "Y in a prompt: no grid");
        run(&mut a, ON, &[]);
        run(&mut a, asks, &[B::East]);
        let after: u32 = (0..8).map(|_| run(&mut a, ON, &[B::East, B::DPadUp])).fold(0, |all, b| all | b);
        assert_eq!(after, HID_B, "only the prompt's B, no X, no D-pad");
        run(&mut a, ON, &[]);
        let signal: u32 = (0..8).map(|_| run(&mut a, ON, &[B::East, B::DPadUp])).fold(0, |all, b| all | b);
        assert_eq!(signal, HID_X | HID_UP, "after letting go, B + D-pad signals again");
        // RB and RT pressed in a prompt: nothing till let go
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, asks, &[B::RightTrigger]), 0);
        assert_eq!(run(&mut a, ON, &[B::RightTrigger]), 0, "still nothing after the prompt");
        assert_eq!(run(&mut a, asks, &[B::LeftTrigger2]), HID_R);
        assert_eq!(run(&mut a, asks, &[B::LeftTrigger2, B::RightTrigger2]), HID_R, "no shot in a prompt");
        // a button held from before the prompt keeps its meaning
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::South]), HID_Y);
        assert_eq!(run(&mut a, asks, &[B::South]), HID_Y, "A held from before: still the action");
        assert_eq!(run(&mut a, asks, &[B::South, B::West]), HID_Y | HID_X, "X pressed in it: X");
        // layout off: nothing
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, State { on: false, ..asks }, &[B::East]), 0);
    }

    #[test]
    fn b_and_the_d_pad_signal_b_alone_nothing() {
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::East]), 0);
        let mut seen = Vec::new();
        for i in 0..12 {
            let held: &[B] = if i < 2 { &[B::East, B::DPadUp] } else { &[B::East] };
            seen.push(run(&mut a, ON, held));
        }
        // X at once, the D-pad a few frames later, held long enough, X till B goes
        assert_eq!(seen[0], HID_X);
        assert_eq!(seen[SIGNAL_AFTER as usize], HID_X | HID_UP);
        assert_eq!(seen[(SIGNAL_AFTER + SIGNAL_HOLD) as usize], HID_X);
        assert!(seen.iter().all(|&bits| bits & HID_X != 0));
        assert_eq!(run(&mut a, ON, &[]), 0);
        // the D-pad under B never changes weapon; a D-pad held from before B doesn't signal
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::DPadDown]), HID_DOWN);
        assert_eq!(run(&mut a, ON, &[B::DPadDown, B::East]), 0);
        // B and the D-pad at once
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::East, B::DPadLeft]), HID_X);
        let (_, asks) = a.frame(&view(&[B::East, B::DPadLeft]), ON, &TypeATable::default());
        assert!(!asks.grenade, "D-pad left under B is a signal, never a grenade");
    }

    #[test]
    fn the_click_taunts_for_a_moment_not_while_aiming_or_signalling() {
        let mut a = TypeA::default();
        let seen: Vec<_> = (0..10).map(|_| run(&mut a, ON, &[B::RightThumb])).collect();
        assert_eq!(seen.iter().filter(|&&bits| bits == HID_X).count(), TAUNT_FRAMES as usize, "held: no repeat");
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger2, B::RightThumb]), HID_R);
        let mut a = TypeA::default();
        run(&mut a, ON, &[B::East]);
        assert_eq!(run(&mut a, ON, &[B::East, B::RightThumb]), 0);
    }

    #[test]
    fn y_and_d_pad_left_ask_the_front_end() {
        let mut a = TypeA::default();
        let (_, asks) = a.frame(&view(&[B::North]), ON, &TypeATable::default());
        assert!(asks.grid_toggle);
        let (_, asks) = a.frame(&view(&[B::North]), ON, &TypeATable::default());
        assert!(!asks.grid_toggle, "held: once");
        let (_, asks) = a.frame(&view(&[B::DPadLeft]), ON, &TypeATable::default());
        assert!(asks.grenade);
        let (_, asks) = a.frame(&view(&[B::DPadLeft]), ON, &TypeATable::default());
        assert!(!asks.grenade, "held: no repeat");
    }

    #[test]
    fn a_button_keeps_its_meaning_till_let_go() {
        let mut a = TypeA::default();
        // pressed in a menu: zakuro's, not taken
        let (layered, _) = a.frame(&view(&[B::LeftTrigger2]), OFF, &TypeATable::default());
        assert!(layered.taken.is_empty());
        let (layered, _) = a.frame(&view(&[B::LeftTrigger2]), ON, &TypeATable::default());
        assert!(layered.taken.is_empty() && layered.buttons == 0);
        a.frame(&view(&[]), ON, &TypeATable::default());
        // pressed in play: ours, also once play stops
        let (layered, _) = a.frame(&view(&[B::LeftTrigger2]), ON, &TypeATable::default());
        assert_eq!((layered.taken.clone(), layered.buttons), (vec![B::LeftTrigger2], HID_R));
        let (layered, _) = a.frame(&view(&[B::LeftTrigger2]), OFF, &TypeATable::default());
        assert_eq!((layered.taken, layered.buttons), (vec![B::LeftTrigger2], HID_R));
        let (layered, _) = a.frame(&view(&[]), OFF, &TypeATable::default());
        assert!(layered.taken.is_empty());
    }

    #[test]
    fn the_left_stick_never_aims_while_lt_is_held() {
        let mut a = TypeA::default();
        let stick = |left: [f32; 2], held: &[B]| PadView { held: held.to_vec(), left, ..PadView::default() };
        a.frame(&stick([0.0; 2], &[]), ON, &TypeATable::default());
        assert_eq!(a.frame(&stick([0.2, 0.0], &[B::LeftTrigger2]), ON, &TypeATable::default()).0.circle, Some([0.0; 2]));
        assert_eq!(a.frame(&stick([0.0, 0.9], &[B::LeftTrigger2]), ON, &TypeATable::default()).0.circle, Some([0.0, 0.9]));
        assert_eq!(a.frame(&stick([0.2, 0.0], &[]), ON, &TypeATable::default()).0.circle, None, "not aiming: the stick as it is");
    }

    #[test]
    fn the_grid_takes_the_pad() {
        let mut a = TypeA::default();
        let grid = State { on: true, grid: true, prompt: 0, toggle: false, may_aim: true };
        let (layered, asks) = a.frame(&view(&[B::DPadDown]), grid, &TypeATable::default());
        assert!(layered.taken.is_empty() && layered.buttons == 0);
        assert_eq!((asks.grid.fresh, asks.grid.held), (Some(2), Some(2)));
        assert!(!asks.grenade);
        let (_, asks) = a.frame(&view(&[B::DPadDown, B::South]), grid, &TypeATable::default());
        assert_eq!((asks.grid.fresh, asks.grid.choose), (None, true));
        let (_, asks) = a.frame(&PadView { left: [-0.8, 0.1], ..view(&[]) }, grid, &TypeATable::default());
        assert_eq!(asks.grid.fresh, Some(1));
        let (_, asks) = a.frame(&PadView { left: [-0.4, 0.1], ..view(&[]) }, grid, &TypeATable::default());
        assert_eq!((asks.grid.fresh, asks.grid.held), (None, Some(1)), "till back under 0.3");
        let (_, asks) = a.frame(&view(&[B::North]), grid, &TypeATable::default());
        assert!(asks.grid.close && !asks.grid_toggle);
    }

    #[test]
    fn the_right_stick_has_a_dead_zone_and_no_ramp() {
        assert_eq!(aim_stick([0.15, 0.1]), [0.0; 2]);
        let [x, y] = aim_stick([1.0, 0.0]);
        assert!((x - 1.0).abs() < 1e-6 && y == 0.0);
        let [x, _] = aim_stick([0.6, 0.0]);
        assert!((x - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_rule_goes_with_its_action() {
        // aim on LB, the shot on X, reload on RT, signals on L3, a weapon on B, the inventory on D-pad right
        let mut table = TypeATable::default();
        for (act, button) in [
            (Act::Aim, B::LeftTrigger),
            (Act::Strafe, B::LeftTrigger2),
            (Act::Shoot, B::West),
            (Act::Reload, B::RightTrigger2),
            (Act::Signals, B::LeftThumb),
            (Act::Previous, B::East),
            (Act::Inventory, B::DPadRight),
            (Act::Dash, B::North),
        ] {
            table.0[act as usize] = button;
        }
        let run = |a: &mut TypeA, held: &[B]| a.frame(&view(held), ON, &table);
        let mut a = TypeA::default();
        assert_eq!(run(&mut a, &[B::West]).0.buttons, 0, "no shot without aiming");
        assert_eq!(run(&mut a, &[B::West, B::LeftTrigger]).0.buttons, HID_R, "held before the aim: none");
        run(&mut a, &[B::LeftTrigger]);
        assert_eq!(run(&mut a, &[B::LeftTrigger, B::West]).0.buttons, HID_R | HID_Y);
        assert_eq!(run(&mut a, &[B::RightTrigger2]).0.buttons, HID_B);
        assert_eq!(run(&mut a, &[B::LeftTrigger2]).0.buttons, HID_L);
        assert_eq!(run(&mut a, &[B::East]).0.buttons, HID_UP);
        assert_eq!(run(&mut a, &[B::North]).0.buttons, HID_RIGHT);
        let (layered, asks) = run(&mut a, &[B::DPadRight]);
        assert!(layered.buttons == 0 && asks.grid_toggle);
        // the signals: the D-pad under L3, and no weapon meanwhile
        run(&mut a, &[]);
        let seen = (0..8).fold(0, |all, _| all | run(&mut a, &[B::LeftThumb, B::DPadLeft]).0.buttons);
        assert_eq!(seen, HID_X | HID_LEFT);
        run(&mut a, &[]);
        assert_eq!((0..8).fold(0, |all, _| all | run(&mut a, &[B::LeftThumb, B::East]).0.buttons), 0, "the weapon's button is no signal");
        // a grab still follows the letter shown, and the reload's trigger is nothing in it
        run(&mut a, &[]);
        let asks = State { prompt: 0x1000, ..ON };
        assert_eq!(a.frame(&view(&[B::East]), asks, &table).0.buttons, HID_B);
        a.frame(&view(&[]), ON, &table);
        assert_eq!(a.frame(&view(&[B::RightTrigger2]), asks, &table).0.buttons, 0);
        // the grid's own: its button closes it and is no way
        let grid = State { grid: true, ..ON };
        let grid_asks = a.frame(&view(&[B::DPadRight]), grid, &table).1.grid;
        assert!(grid_asks.close && grid_asks.fresh.is_none());
    }

    #[test]
    fn a_pressed_aim_ends_when_the_game_ends_it_and_never_comes_back_alone() {
        let toggle = State { toggle: true, ..ON };
        let mut a = TypeA::default();
        for _ in 0..20 {
            assert_eq!(run(&mut a, toggle, &[B::LeftTrigger2]), HID_R);
            assert_eq!(run(&mut a, toggle, &[]), HID_R, "let go: aims on");
            assert_eq!(run(&mut a, toggle, &[B::RightTrigger2]), HID_R | HID_Y, "and shoots");
            assert_eq!(run(&mut a, toggle, &[B::LeftTrigger2]), 0, "once more: stops");
            assert_eq!(run(&mut a, toggle, &[]), 0);
        }
        // a hit or another device, a grab, the grid, a pause
        for stop in [State { may_aim: false, ..toggle }, State { prompt: 0x1000, ..toggle }, State { grid: true, ..toggle }, State { on: false, ..toggle }] {
            run(&mut a, toggle, &[B::LeftTrigger2]);
            assert_eq!(run(&mut a, toggle, &[]), HID_R);
            assert_eq!(run(&mut a, stop, &[]), 0, "{stop:?}");
            assert_eq!(run(&mut a, toggle, &[]), 0, "{stop:?}: not alone");
            // the button held thru it: pressed again first
            run(&mut a, toggle, &[B::LeftTrigger2]);
            run(&mut a, stop, &[B::LeftTrigger2]);
            assert_eq!(run(&mut a, toggle, &[B::LeftTrigger2]), 0, "{stop:?}: held");
            run(&mut a, toggle, &[]);
        }
        // held to aim: as ever
        assert_eq!(run(&mut a, ON, &[B::LeftTrigger2]), HID_R);
        assert_eq!(run(&mut a, ON, &[]), 0);
    }

    #[test]
    fn the_keyboards_aim_button_latches_the_same() {
        let mut aim = AimToggle::default();
        let mut go = |keys: u32, can: bool| aim.frame([keys, 0], HID_R, [true, false], [can, false])[0];
        assert_eq!([go(HID_R, true), go(0, true), go(HID_Y, true), go(HID_R, true), go(HID_R, true), go(0, true)], [HID_R, HID_R, HID_R | HID_Y, 0, 0, 0]);
        go(HID_R, true);
        assert_eq!([go(HID_R, false), go(HID_R, true), go(0, true), go(HID_R, true)], [0, 0, 0, HID_R]);
        // the controller's stays held-to-aim
        assert_eq!(AimToggle::default().frame([0, HID_R], HID_R, [true, false], [true; 2]), [0, HID_R]);
    }

    #[test]
    fn the_prompt_shows_the_xbox_button_bound() {
        let defaults = |name: &str| -> Option<String> {
            Some(match name {
                "A" => "East",
                "B" => "South",
                "X" => "North",
                "Y" => "West",
                "L" => "LeftTrigger",
                "R" => "RightTrigger",
                "D-pad up" => "DPadUp",
                "D-pad down" => "DPadDown",
                "D-pad left" => "DPadLeft",
                "D-pad right" => "DPadRight",
                _ => return None,
            }
            .to_owned())
        };
        // the game's A shows B, B shows A, X shows Y, Y shows X; L, R and the D-pad as they are
        let (faces, dpad) = prompt_letters(defaults, false, PadKind::Xbox);
        assert_eq!(faces, PROMPT_SET | 0x54_2301);
        assert_eq!(dpad, 0x9876);
        assert_eq!(prompt_letters(defaults, true, PadKind::Xbox).0, PROMPT_SET | PROMPT_LAYOUT | 0x54_2301);
        assert_eq!(prompt_letters(|_| None, false, PadKind::Xbox), (PROMPT_SET | 0x54_2301, 0x9876), "zakuro's defaults before its bindings");
        // the 3DS Y on LT: the table has no LT, the game's letter stays; R on Xbox A shows A
        let moved = |name: &str| match name {
            "Y" => Some("LeftTrigger2".to_owned()),
            "R" => Some("South".to_owned()),
            _ => defaults(name),
        };
        assert_eq!(prompt_letters(moved, false, PadKind::Xbox).0, PROMPT_SET | 0x04_F301);
        let unbound = |name: &str| if name == "D-pad left" { None } else { defaults(name) };
        assert_eq!(prompt_letters(unbound, false, PadKind::Xbox).1, 0xF876);
        // the PS5's and the Deck's go as Xbox's; the Switch prints the 3DS's own letters
        for kind in [PadKind::Ps5, PadKind::Deck] {
            assert_eq!(prompt_letters(defaults, false, kind), (faces, dpad));
        }
        assert_eq!(prompt_letters(defaults, false, PadKind::Switch), (PROMPT_SET | 0x54_3210, dpad));
    }

    /// the letter printed on the button answers a grab, on each kind of controller, also w/ two of
    /// different kinds plugged in
    #[test]
    fn a_grab_takes_the_letter_printed_on_the_controller() {
        let prompt = State { prompt: 0xF000, ..ON };
        let answer = |by: &[(B, PadKind)]| {
            let view = PadView { held: by.iter().map(|&(button, _)| button).collect(), by: by.to_vec(), ..PadView::default() };
            TypeA::default().frame(&view, prompt, &TypeATable::default()).0.buttons
        };
        for kind in [PadKind::Xbox, PadKind::Ps5, PadKind::Deck] {
            assert_eq!([B::South, B::East, B::West, B::North].map(|button| answer(&[(button, kind)])), [HID_A, HID_B, HID_X, HID_Y], "{kind:?}");
        }
        // by place: the right one A, the bottom one B, the left one Y, the top one X
        let switch = PadKind::Switch;
        assert_eq!([B::East, B::South, B::West, B::North].map(|place| answer(&[(switch.meaning(place), switch)])), [HID_A, HID_B, HID_Y, HID_X]);
        assert_eq!(answer(&[(B::West, PadKind::Xbox)]), HID_X);
    }
}
