//! What every control is on: the one table the game, the help screen, Details, the lessons, the prompts and RECOMP
//! SETTINGS' CONTROLLER and KEYBOARD AND MOUSE pages read (docs/DESIGN-CONTROLS.md, "The player's own buttons").
//!
//! Three sets, each a page's:
//!   * TYPE A on a controller: an action of its own on each button (pad.rs makes 3DS buttons of them). Kept by what a
//!     button means (PadKind::meaning), so it is the same on every controller, the Switch's A and B by their letter;
//!   * TYPES B, C and D on a controller: the 3DS's buttons, zakuro's own table, by place, and TYPE C's three controls the
//!     3DS has only on its touch screen (overrides/type_c.c);
//!   * the keyboard and mouse, for every type: the 3DS's buttons and four of ours.
//!
//! zakuro keeps them all in settings.toml (`keys`, `pad`, `frontend_values`) and tells us the settings as they change
//! (`changed`): NOW is made of them, never the other way round.

use std::sync::{Arc, Mutex};

use zakuro::{Bind, Change, Extra, ExtraInput, KeyCode, Keys, PadButton as B, PadButtons, Settings};

/// TYPE A's actions on a controller
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Aim,
    Shoot,
    Action,
    Reload,
    Herb,
    Strafe,
    Signals,
    Taunt,
    Inventory,
    Grenade,
    Previous,
    Next,
    Dash,
}

pub const ACTS: [Act; 13] =
    [Act::Aim, Act::Shoot, Act::Action, Act::Reload, Act::Herb, Act::Strafe, Act::Signals, Act::Taunt, Act::Inventory, Act::Grenade, Act::Previous, Act::Next, Act::Dash];

/// what settings.toml calls them, `type_a_` before
const ACT_KEYS: [&str; 13] = ["aim", "shoot", "action", "reload", "herb", "strafe", "signals", "taunt", "inventory", "grenade", "previous", "next", "dash"];

/// TYPE A's buttons
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeATable(pub [B; 13]);

impl Default for TypeATable {
    fn default() -> TypeATable {
        TypeATable([
            B::LeftTrigger2,
            B::RightTrigger2,
            B::South,
            B::West,
            B::RightTrigger,
            B::LeftTrigger,
            B::East,
            B::RightThumb,
            B::North,
            B::DPadLeft,
            B::DPadUp,
            B::DPadDown,
            B::DPadRight,
        ])
    }
}

impl TypeATable {
    pub fn on(&self, act: Act) -> B {
        self.0[act as usize]
    }
}

/// TYPE C's controls of ours on a controller
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Far {
    Previous,
    Next,
    Herb,
}

const FARS: [Far; 3] = [Far::Previous, Far::Next, Far::Herb];
const FAR_KEYS: [&str; 3] = ["type_c_previous", "type_c_next", "type_c_herb"];
const FAR_DEFAULTS: [B; 3] = [B::LeftTrigger2, B::RightTrigger2, B::RightThumb];

/// the keyboard's controls of ours
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// pick up, open...: never a shot (overrides/keyboard.c)
    Action,
    Inventory,
    /// TYPE C's herb
    Herb,
    Walk,
}

const OWNS: [Own; 4] = [Own::Action, Own::Inventory, Own::Herb, Own::Walk];
const OWN_KEYS: [&str; 4] = ["key_action", "key_inventory", "key_herb_c", "key_walk"];
const OWN_DEFAULTS: [Bind; 4] = [Bind::Key(KeyCode::KeyE), Bind::Key(KeyCode::Tab), Bind::Key(KeyCode::KeyF), Bind::Key(KeyCode::ControlLeft)];

/// the 3DS's buttons the player can move, by zakuro's names; the others (New 3DS's ZL, ZR and C-stick, and SELECT)
/// the game never reads
const PAD_READ: [&str; 10] = ["A", "B", "X", "Y", "L", "R", "D-pad up", "D-pad down", "D-pad left", "D-pad right"];
const KEYS_READ: [&str; 15] = [
    "Circle pad up", "Circle pad down", "Circle pad left", "Circle pad right", "A", "B", "X", "Y", "L", "R", "Start", "D-pad up", "D-pad down", "D-pad left", "D-pad right",
];

/// the overrides' numbers (aim.c, keyboard.c): the aim's speeds in percent, sideways and up / down, the mouse's then the
/// controller's; whether the walk key is pressed once
const SLOT_AIM_SPEED: usize = 114;
const SLOT_WALK_TOGGLE: usize = 118;

const OLD_TYPE_A: &str = "type_a_old_layout";
const SPEED_KEYS: [[&str; 2]; 2] = [["aim_speed_mouse_x", "aim_speed_mouse_y"], ["aim_speed_pad_x", "aim_speed_pad_y"]];
const TOGGLE_KEYS: [&str; 2] = ["aim_toggle_mouse", "aim_toggle_pad"];
const WALK_TOGGLE: &str = "walk_toggle";

pub const SPEED_LEAST: u32 = 25;
pub const SPEED_MOST: u32 = 300;
pub const SPEED_STEP: u32 = 5;

/// one control that can be moved
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// TYPE A's action, on a controller
    A(Act),
    /// a 3DS button on a controller (TYPES B, C, D)
    Pad(&'static str),
    Far(Far),
    /// a 3DS button on the keyboard and mouse
    Key(&'static str),
    Own(Own),
}

/// what it's on
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Nothing,
    Bind(Bind),
    Pad(B),
}

/// a control moved: the one that was on the new key or button, which now has the old one
pub type Swapped = Option<(Slot, On)>;

#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    pub type_a: TypeATable,
    far: [B; 3],
    own: [Bind; 4],
    keys: Keys,
    pad: PadButtons,
    /// the player moved zakuro's own buttons before TYPE A had a table: TYPE A is by those too, till RESET
    pub old_layout: bool,
    /// percent: the mouse's and the controller's, sideways and up / down
    pub aim_speed: [[u32; 2]; 2],
    pub aim_toggle: [bool; 2],
    pub walk_toggle: bool,
}

impl Default for Controls {
    fn default() -> Controls {
        Controls {
            type_a: TypeATable::default(),
            far: FAR_DEFAULTS,
            own: OWN_DEFAULTS,
            keys: Settings::from_text(crate::DEFAULTS).map(|settings| settings.keys).unwrap_or_default(),
            pad: PadButtons::default(),
            old_layout: false,
            aim_speed: [[100; 2]; 2],
            aim_toggle: [false; 2],
            walk_toggle: false,
        }
    }
}

const BUTTONS: [B; 17] = [
    B::South,
    B::East,
    B::West,
    B::North,
    B::LeftTrigger,
    B::RightTrigger,
    B::LeftTrigger2,
    B::RightTrigger2,
    B::Select,
    B::Start,
    B::Mode,
    B::LeftThumb,
    B::RightThumb,
    B::DPadUp,
    B::DPadDown,
    B::DPadLeft,
    B::DPadRight,
];

fn button_named(name: &str) -> Option<B> {
    if name == "None" {
        return Some(B::Unknown);
    }
    BUTTONS.into_iter().find(|button| format!("{button:?}") == name)
}

fn button_text(button: B) -> String {
    if button == B::Unknown { "None".to_owned() } else { format!("{button:?}") }
}

/// a button's name as labels.rs has it: the Xbox controller's at that place
pub fn place(button: B) -> &'static str {
    match button {
        B::South => "A",
        B::East => "B",
        B::West => "X",
        B::North => "Y",
        B::LeftTrigger => "LB",
        B::RightTrigger => "RB",
        B::LeftTrigger2 => "LT",
        B::RightTrigger2 => "RT",
        B::Select => "View",
        B::Start => "Menu",
        B::LeftThumb => "LS",
        B::RightThumb => "RS",
        B::DPadUp => "D-pad up",
        B::DPadDown => "D-pad down",
        B::DPadLeft => "D-pad left",
        B::DPadRight => "D-pad right",
        _ => "?",
    }
}

/// Start, Select and Home stay the pause, the help and Steam's
pub fn pad_movable(button: B) -> bool {
    BUTTONS.contains(&button) && !matches!(button, B::Start | B::Select | B::Mode)
}

/// the keys that stay: pause, help, the saved moment, the window, and the system's own
pub fn key_movable(key: KeyCode) -> bool {
    use KeyCode as K;
    !matches!(
        key,
        K::Escape
            | K::F1
            | K::F5
            | K::F8
            | K::F11
            | K::SuperLeft
            | K::SuperRight
            | K::Meta
            | K::Hyper
            | K::AltLeft
            | K::AltRight
            | K::CapsLock
            | K::PrintScreen
            | K::ContextMenu
            | K::Fn
            | K::FnLock
            | K::Power
            | K::Sleep
            | K::WakeUp
            | K::Eject
            | K::LaunchApp1
            | K::LaunchApp2
            | K::LaunchMail
            | K::MediaPlayPause
            | K::MediaSelect
            | K::MediaStop
            | K::MediaTrackNext
            | K::MediaTrackPrevious
            | K::AudioVolumeDown
            | K::AudioVolumeMute
            | K::AudioVolumeUp
            | K::BrowserBack
            | K::BrowserFavorites
            | K::BrowserForward
            | K::BrowserHome
            | K::BrowserRefresh
            | K::BrowserSearch
            | K::BrowserStop
    ) && Bind::Key(key).to_text().is_some()
}

fn console_key<'a>(keys: &'a mut Keys, name: &str) -> &'a mut Bind {
    keys.all_mut().into_iter().find(|(other, _)| *other == name).map(|(_, bind)| bind).expect("a console button's name")
}

fn console_pad<'a>(pad: &'a mut PadButtons, name: &str) -> &'a mut B {
    pad.all_mut().into_iter().find(|(other, _)| *other == name).map(|(_, button)| button).expect("a console button's name")
}

fn double<T: PartialEq + Copy>(all: &[T], nothing: T) -> bool {
    all.iter().enumerate().any(|(i, one)| *one != nothing && all[..i].contains(one))
}

impl Controls {
    /// what the settings say; a table that can't be (an unknown name, a button twice) is the default one
    pub fn from_settings(settings: &Settings) -> Controls {
        let value = |key: &str| settings.frontend_values.get(key).map(String::as_str);
        let button = |key: &str, default: B| value(key).map_or(Some(default), button_named).filter(|&button| button == B::Unknown || pad_movable(button));
        let defaults = TypeATable::default();
        let type_a: Option<Vec<B>> = ACT_KEYS.iter().zip(defaults.0).map(|(key, default)| button(&format!("type_a_{key}"), default)).collect();
        let type_a = type_a.filter(|all| !double(all, B::Unknown)).and_then(|all| all.try_into().ok()).map_or(defaults, TypeATable);
        let far = [0, 1, 2].map(|i| button(FAR_KEYS[i], FAR_DEFAULTS[i]).unwrap_or(FAR_DEFAULTS[i]));
        let own = [0, 1, 2, 3].map(|i| value(OWN_KEYS[i]).map_or(Some(OWN_DEFAULTS[i]), Bind::from_text).unwrap_or(OWN_DEFAULTS[i]));
        let on = |key: &str| value(key) == Some("1");
        let speed = |key: &str| value(key).and_then(|text| text.parse().ok()).map_or(100, step_of);
        let mut controls = Controls {
            type_a,
            far,
            own,
            keys: settings.keys.clone(),
            pad: settings.pad.clone(),
            old_layout: on(OLD_TYPE_A),
            aim_speed: SPEED_KEYS.map(|pair| pair.map(speed)),
            aim_toggle: TOGGLE_KEYS.map(on),
            walk_toggle: on(WALK_TOGGLE),
        };
        // the 3DS's buttons win over ours, in a file changed by hand
        controls.clear_taken();
        controls
    }

    /// a control of ours whose key or button one of the 3DS's is on is on nothing
    fn clear_taken(&mut self) {
        for (i, own) in OWNS.into_iter().enumerate() {
            let bind = self.own[i];
            if bind != Bind::None && (KEYS_READ.iter().any(|name| *console_key(&mut self.keys, name) == bind) || self.own[..i].contains(&bind)) {
                self.set(Slot::Own(own), On::Nothing);
            }
        }
        for (i, far) in FARS.into_iter().enumerate() {
            let button = self.far[i];
            if button != B::Unknown && (PAD_READ.iter().any(|name| *console_pad(&mut self.pad, name) == button) || self.far[..i].contains(&button)) {
                self.set(Slot::Far(far), On::Nothing);
            }
        }
    }

    pub fn get(&self, slot: Slot) -> On {
        let pad = |button| if button == B::Unknown { On::Nothing } else { On::Pad(button) };
        let bind = |bind| if bind == Bind::None { On::Nothing } else { On::Bind(bind) };
        match slot {
            Slot::A(act) => pad(self.type_a.on(act)),
            Slot::Pad(name) => pad(*console_pad(&mut self.pad.clone(), name)),
            Slot::Far(far) => pad(self.far[far as usize]),
            Slot::Key(name) => bind(*console_key(&mut self.keys.clone(), name)),
            Slot::Own(own) => bind(self.own[own as usize]),
        }
    }

    fn set(&mut self, slot: Slot, on: On) {
        let button = if let On::Pad(button) = on { button } else { B::Unknown };
        let bind = if let On::Bind(bind) = on { bind } else { Bind::None };
        match slot {
            Slot::A(act) => self.type_a.0[act as usize] = button,
            Slot::Pad(name) => *console_pad(&mut self.pad, name) = button,
            Slot::Far(far) => self.far[far as usize] = button,
            Slot::Key(name) => *console_key(&mut self.keys, name) = bind,
            Slot::Own(own) => self.own[own as usize] = bind,
        }
    }

    /// every control of the slot's set
    pub fn set_of(slot: Slot) -> Vec<Slot> {
        match slot {
            Slot::A(_) => ACTS.into_iter().map(Slot::A).collect(),
            Slot::Pad(_) | Slot::Far(_) => PAD_READ.into_iter().map(Slot::Pad).chain(FARS.into_iter().map(Slot::Far)).collect(),
            Slot::Key(_) | Slot::Own(_) => KEYS_READ.into_iter().map(Slot::Key).chain(OWNS.into_iter().map(Slot::Own)).collect(),
        }
    }

    /// another control of its set on the same (two can share one only in a layout from an earlier version), those of
    /// `seen` first
    pub fn also(&self, slot: Slot, seen: &[Slot]) -> Option<Slot> {
        let on = self.get(slot);
        (on != On::Nothing).then(|| self.holder(slot, on, seen)).flatten()
    }

    fn holder(&self, slot: Slot, on: On, seen: &[Slot]) -> Option<Slot> {
        let set = Controls::set_of(slot);
        seen.iter().copied().filter(|other| set.contains(other)).chain(set.iter().copied()).find(|&other| other != slot && self.get(other) == on)
    }

    /// puts a control on a key or a button. The one that was on it gets the old one: nothing is lost and none doubled;
    /// `seen` are the rows on the screen, asked first
    pub fn assign(&mut self, slot: Slot, on: On, seen: &[Slot]) -> Swapped {
        let was = self.get(slot);
        if was == on {
            return None;
        }
        let other = self.holder(slot, on, seen);
        self.set(slot, on);
        if let Some(other) = other {
            self.set(other, was);
        }
        self.free_unread(on);
        other.map(|other| (other, was))
    }

    /// what the game never reads goes off a key the player took for something
    fn free_unread(&mut self, on: On) {
        let On::Bind(bind) = on else { return };
        for (name, bound) in self.keys.all_mut() {
            if *bound == bind && !KEYS_READ.contains(&name) {
                *bound = Bind::None;
            }
        }
    }

    /// whether every control of the slot's set is on its default
    #[cfg(test)]
    pub fn is_default(&self, slot: Slot) -> bool {
        let defaults = Controls::default();
        Controls::set_of(slot).into_iter().all(|slot| self.get(slot) == defaults.get(slot))
    }

    /// both controller sets on their defaults
    #[cfg(test)]
    pub fn pad_is_default(&self) -> bool {
        !self.old_layout && self.is_default(Slot::A(Act::Aim)) && self.is_default(Slot::Pad("A"))
    }

    pub fn reset_pad(&mut self) {
        let defaults = Controls::default();
        (self.type_a, self.far, self.pad, self.old_layout) = (defaults.type_a, defaults.far, defaults.pad, false);
    }

    #[cfg(test)]
    pub fn keys_are_default(&self) -> bool {
        self.is_default(Slot::Key("A"))
    }

    pub fn reset_keys(&mut self) {
        let defaults = Controls::default();
        (self.own, self.keys) = (defaults.own, defaults.keys);
    }

    /// the settings' own values of ours, by their key
    fn values(&self) -> Vec<(String, String)> {
        let flag = |on: bool| if on { "1" } else { "0" }.to_owned();
        let mut all: Vec<(String, String)> = ACT_KEYS.iter().zip(self.type_a.0).map(|(key, button)| (format!("type_a_{key}"), button_text(button))).collect();
        all.extend(FAR_KEYS.iter().zip(self.far).map(|(key, button)| ((*key).to_owned(), button_text(button))));
        all.extend(OWN_KEYS.iter().zip(self.own).map(|(key, bind)| ((*key).to_owned(), bind.to_text().unwrap_or_else(|| "None".to_owned()))));
        all.push((OLD_TYPE_A.to_owned(), flag(self.old_layout)));
        all.push((WALK_TOGGLE.to_owned(), flag(self.walk_toggle)));
        for i in 0..2 {
            all.push((TOGGLE_KEYS[i].to_owned(), flag(self.aim_toggle[i])));
            all.extend((0..2).map(|j| (SPEED_KEYS[i][j].to_owned(), self.aim_speed[i][j].to_string())));
        }
        all
    }

    /// zakuro's changes that make these of the ones before
    pub fn changes(&self, before: &Controls) -> Vec<Change> {
        let old = before.values();
        let mut changes: Vec<Change> = self.values().into_iter().filter(|value| !old.contains(value)).map(|(key, value)| Change::Value(key, value)).collect();
        if self.keys != before.keys {
            changes.push(Change::Keys(Box::new(self.keys.clone())));
        }
        if self.pad != before.pad {
            changes.push(Change::Pad(Box::new(self.pad.clone())));
        }
        changes
    }

    /// what the settings' next frame will say after these changes, for a page that draws at once
    pub fn with(&self, changes: &[Change]) -> Controls {
        let mut settings = Settings { keys: self.keys.clone(), pad: self.pad.clone(), frontend_values: self.values().into_iter().collect(), ..Settings::default() };
        for change in changes {
            match change {
                Change::Value(key, value) => drop(settings.frontend_values.insert(key.clone(), value.clone())),
                Change::Keys(keys) => settings.keys = (**keys).clone(),
                Change::Pad(pad) => settings.pad = (**pad).clone(),
                _ => {}
            }
        }
        Controls::from_settings(&settings)
    }

    /// the controls zakuro takes for the game's patches (overrides/type_c.c and keyboard.c have the bits): the wheel, in
    /// every control type, TYPE C's on a controller and its herb, and the walk key
    pub fn extras(&self) -> Vec<Extra> {
        let pad = |far: Far| Some(self.far[far as usize]).filter(|&button| button != B::Unknown).map(ExtraInput::Pad);
        let key = |own: Own| match self.own[own as usize] {
            Bind::None => None,
            Bind::Key(key) => Some(ExtraInput::Key(key)),
            Bind::Mouse(button) => Some(ExtraInput::Mouse(button)),
        };
        [
            (1, pad(Far::Previous).into_iter().collect()),
            (2, pad(Far::Next).into_iter().collect()),
            (4, key(Own::Herb).into_iter().chain(pad(Far::Herb)).collect()),
            (8, vec![ExtraInput::WheelUp]),
            (16, vec![ExtraInput::WheelDown]),
            (32, key(Own::Walk).into_iter().collect()),
        ]
        .into_iter()
        .map(|(bits, on)| Extra { bits, on })
        .collect()
    }

    pub fn own(&self, own: Own) -> Bind {
        self.own[own as usize]
    }
}

/// a speed on the page's steps
fn step_of(percent: u32) -> u32 {
    (percent.saturating_add(SPEED_STEP / 2) / SPEED_STEP * SPEED_STEP).clamp(SPEED_LEAST, SPEED_MOST)
}

/// zakuro has told us the settings: what's on nothing is not set, not just not known yet (tests, the first frames)
pub fn told() -> bool {
    TOLD.load(std::sync::atomic::Ordering::Relaxed)
}

static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static NOW: Mutex<Option<Arc<Controls>>> = Mutex::new(None);

/// what everything is on now
pub fn now() -> Arc<Controls> {
    NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get_or_insert_with(Default::default).clone()
}

/// zakuro's settings, as they're read and each time they change (Frontend::settings_changed)
pub fn changed(settings: &Settings) {
    let controls = Controls::from_settings(settings);
    let own = |own: Own| controls.own(own);
    zakuro::set_own_controls(controls.extras(), vec![own(Own::Action)], own(Own::Inventory));
    for (i, percent) in controls.aim_speed.iter().flatten().enumerate() {
        zakuro::set_frontend_value(SLOT_AIM_SPEED + i, *percent);
    }
    zakuro::set_frontend_value(SLOT_WALK_TOGGLE, controls.walk_toggle as u32);
    *NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(controls));
    TOLD.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// the settings of a version that had zakuro's menu, once (Frontend::settings_update): its keys and buttons stay the
/// player's, what the menu set for this game alone counts for good, and what no page has any more is as it comes
pub const UPDATE: &str = "own settings pages (2026-12-27)";

pub fn update(settings: &mut Settings) {
    let fresh = Settings::default();
    // chosen for the game alone, over the general ones
    for own in std::mem::take(&mut settings.per_game).into_values() {
        settings.language = own.language.unwrap_or(settings.language);
        settings.resolution = own.resolution.unwrap_or(settings.resolution);
    }
    settings.hardware_rasterizer = fresh.hardware_rasterizer;
    settings.recompiled = fresh.recompiled;
    settings.frame_interpolation = fresh.frame_interpolation;
    settings.layout = zakuro::Screens::TopTouchOnDemand;
    settings.orientation = fresh.orientation;
    settings.filter = fresh.filter;
    settings.integer_scale = fresh.integer_scale;
    (settings.stereo, settings.depth_3d, settings.swap_eyes) = (fresh.stereo, fresh.depth_3d, fresh.swap_eyes);
    (settings.camera, settings.camera_picture, settings.microphone) = (fresh.camera, None, fresh.microphone);
    settings.enhancements.clear();
    settings.frontend.insert("REM3D_SINGLE_SCREEN".to_owned(), true);
    // pause, help and Home are fixed now: a button that was on one of them changes places with it
    for (name, fixed) in [("Start", B::Start), ("Select", B::Select)] {
        let was = std::mem::replace(console_pad(&mut settings.pad, name), fixed);
        if was != fixed {
            for read in PAD_READ {
                let bound = console_pad(&mut settings.pad, read);
                if *bound == fixed {
                    *bound = if was == B::Mode { B::Unknown } else { was };
                }
            }
        }
    }
    let mut controls = Controls::from_settings(settings);
    controls.old_layout = settings.pad != fresh.pad;
    let speed = settings.mouse_aim_sensitivity;
    if speed.is_finite() && speed > 0.0 {
        controls.aim_speed[0] = [step_of((speed * 100.0).round().min(1e6) as u32); 2];
    }
    settings.mouse_aim_sensitivity = 1.0;
    settings.frontend_values.extend(controls.values());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings { keys: test_keys(), ..Settings::default() }
    }

    fn test_keys() -> Keys {
        toml_keys(crate::DEFAULTS)
    }

    fn toml_keys(defaults: &str) -> Keys {
        zakuro::Settings::from_text(defaults).expect("the first run's settings").keys
    }

    fn controls() -> Controls {
        Controls::from_settings(&settings())
    }

    /// a small generator, the same numbers each run
    fn random(state: &mut u64) -> usize {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        (*state >> 11) as usize
    }

    #[test]
    fn a_thousand_moves_lose_and_double_nothing() {
        let pads: Vec<On> = BUTTONS.into_iter().filter(|&button| pad_movable(button)).map(On::Pad).collect();
        let keys: Vec<On> = "QWERTYASDFGHJKLZXCVBNM"
            .chars()
            .map(|letter| On::Bind(Bind::from_text(&format!("Key{letter}")).unwrap()))
            .chain([KeyCode::Space, KeyCode::Enter, KeyCode::Tab, KeyCode::ControlLeft, KeyCode::ShiftLeft, KeyCode::Backspace, KeyCode::ArrowUp].map(|key| On::Bind(Bind::Key(key))))
            .chain([zakuro::MouseButton::Left, zakuro::MouseButton::Right, zakuro::MouseButton::Middle, zakuro::MouseButton::Back].map(|button| On::Bind(Bind::Mouse(button))))
            .collect();
        for (first, choices) in [(Slot::A(Act::Aim), &pads), (Slot::Pad("A"), &pads), (Slot::Key("A"), &keys)] {
            let (mut controls, mut state) = (controls(), 0x1234_5678_9ABCu64);
            let set = Controls::set_of(first);
            for _ in 0..1000 {
                let slot = set[random(&mut state) % set.len()];
                let on = choices[random(&mut state) % choices.len()];
                let before = controls.clone();
                controls.assign(slot, on, &[]);
                assert_eq!(controls.get(slot), on);
                let all: Vec<On> = set.iter().map(|&slot| controls.get(slot)).collect();
                assert!(!all.contains(&On::Nothing), "{slot:?} {on:?}: nothing lost");
                assert!(!double(&all, On::Nothing), "{slot:?} {on:?}: none doubled");
                // it goes thru settings.toml and back
                assert_eq!(before.with(&controls.changes(&before)), controls);
            }
        }
    }

    #[test]
    fn a_used_button_swaps_and_a_free_one_just_moves() {
        let mut c = controls();
        assert_eq!(c.assign(Slot::A(Act::Shoot), On::Pad(B::West), &[]), Some((Slot::A(Act::Reload), On::Pad(B::RightTrigger2))));
        assert_eq!(c.type_a.on(Act::Reload), B::RightTrigger2);
        assert_eq!(c.assign(Slot::A(Act::Grenade), On::Pad(B::LeftThumb), &[]), None);
        // TYPE B's aim on LT: TYPE C's weapon row, which it doesn't show, gets RB
        let mut c = controls();
        assert_eq!(c.assign(Slot::Pad("R"), On::Pad(B::LeftTrigger2), &[Slot::Pad("Y")]), Some((Slot::Far(Far::Previous), On::Pad(B::RightTrigger))));
        // the C-stick's F and SELECT's Backspace are free to take, and theirs no more
        let mut c = controls();
        assert_eq!(c.assign(Slot::Key("B"), On::Bind(Bind::Key(KeyCode::Backspace)), &[]), None);
        assert_eq!(c.keys.select, Bind::None);
        c.reset_keys();
        assert!(c.pad_is_default());
    }

    #[test]
    fn a_table_that_cannot_be_is_the_default() {
        let mut s = settings();
        s.frontend_values.insert("type_a_aim".into(), "South".into());
        assert_eq!(Controls::from_settings(&s).type_a, TypeATable::default(), "A twice");
        s.frontend_values.insert("type_a_action".into(), "LeftTrigger2".into());
        assert_eq!(Controls::from_settings(&s).type_a.on(Act::Aim), B::South, "changed places");
        s.frontend_values.insert("type_a_taunt".into(), "Start".into());
        assert_eq!(Controls::from_settings(&s).type_a, TypeATable::default(), "Start is the pause's");
        s.frontend_values.insert("aim_speed_mouse_x".into(), "9000".into());
        assert_eq!(Controls::from_settings(&s).aim_speed[0], [300, 100]);
        // a 3DS button on E, by hand: the Action key has none
        s.keys.a = Bind::Key(KeyCode::KeyE);
        assert_eq!(Controls::from_settings(&s).get(Slot::Own(Own::Action)), On::Nothing);
    }

    #[test]
    fn players_of_an_earlier_version_keep_what_they_chose() {
        // nothing touched: the same as a first run
        let mut s = settings();
        update(&mut s);
        let c = Controls::from_settings(&s);
        assert!(c.pad_is_default() && !c.old_layout);
        assert_eq!(c.own, OWN_DEFAULTS);
        assert_eq!(c.aim_speed, [[100; 2]; 2]);
        // zakuro's menu had moved buttons and keys
        let mut s = settings();
        s.pad.r = B::LeftTrigger2;
        s.pad.start = B::LeftThumb;
        s.keys.a = Bind::Key(KeyCode::KeyE);
        s.keys.x = Bind::Key(KeyCode::ControlLeft);
        s.mouse_aim_sensitivity = 1.37;
        s.enhancements.insert("x".into(), vec!["y".into()]);
        s.per_game.insert("0004000000035900".into(), zakuro::GameSettings { language: Some(zakuro::Language::French), resolution: Some(4), ..Default::default() });
        update(&mut s);
        let c = Controls::from_settings(&s);
        assert!(c.old_layout);
        assert_eq!(c.get(Slot::Pad("R")), On::Pad(B::LeftTrigger2));
        assert_eq!(c.get(Slot::Far(Far::Previous)), On::Nothing, "LT is the player's aim");
        assert_eq!(s.pad.start, B::Start);
        assert_eq!((c.own(Own::Action), c.own(Own::Walk), c.own(Own::Inventory)), (Bind::None, Bind::None, Bind::Key(KeyCode::Tab)));
        assert_eq!(c.aim_speed, [[135; 2], [100; 2]]);
        assert_eq!((s.language, s.resolution, s.mouse_aim_sensitivity), (zakuro::Language::French, 4, 1.0));
        assert!(s.per_game.is_empty() && s.enhancements.is_empty());
    }

    #[test]
    fn some_keys_stay() {
        for key in [KeyCode::Escape, KeyCode::F1, KeyCode::F5, KeyCode::F8, KeyCode::F11, KeyCode::SuperLeft, KeyCode::AltLeft, KeyCode::CapsLock, KeyCode::PrintScreen, KeyCode::AudioVolumeUp] {
            assert!(!key_movable(key), "{key:?}");
        }
        for key in [KeyCode::Enter, KeyCode::Space, KeyCode::Backspace, KeyCode::ArrowLeft, KeyCode::F2, KeyCode::F9, KeyCode::F10, KeyCode::Backquote, KeyCode::KeyM] {
            assert!(key_movable(key), "{key:?}");
        }
        assert!(!pad_movable(B::Start) && !pad_movable(B::Select) && !pad_movable(B::Mode) && pad_movable(B::LeftThumb));
    }
}
