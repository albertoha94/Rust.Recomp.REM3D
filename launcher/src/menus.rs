//! Our own menus, drawn over the game from its own art (PORT_ROADMAP.md M7). The game's code
//! still runs each menu: overrides/menus.c hands us which one shows and its cursor (zakuro's
//! frontend values), keeps the game's touch-screen version down, and has zakuro give the
//! controller's A and B to the game as its A and B while ours is up.
//!
//! Drawn per the approved mock, screenshots/mock/m7/1_title.html (m7.js has the shapes): laid out
//! in 1920x1080 units fitted to the window, the game's OpticalA font for entries and Font_eng for
//! the actions bar, the game's highlight bar caps and copyright line from 30_menu's atlas, and
//! the handoff's selection box, actions bar and scheme icon in the title's palette. The handoff's
//! pointer arrow is the mouse cursor, not on the rows (the user's call, 2026-12-09).
//!
//! The mouse: hovering a row (when the mouse moved) moves the game's cursor there, a left click
//! on a row chooses it (A; Start on PRESS START). The right button does nothing in our menus.
//! Nothing happens off the rows. The game does the moving and choosing: we leave the request in
//! a zakuro slot and overrides/menus.c presses the game's own pad bits for it. In the window the
//! OS cursor is hidden on every screen, ours or the game's (not only over our menus), and the
//! pointer drawn at the mouse instead, over everything, while the mouse was the last thing used
//! (a controller or key press hides it until the mouse moves again); see paint_pointer.
//!
//! B (and Backspace, the handoff's backtrack) on PRESS START and NEW GAME / CONTINUE asks
//! "Quit game?" (approved mock 6_quit.html qa: the options DEFAULT dialog's look, focus on No);
//! overrides/menus.c spots the B and keeps the game from seeing presses while it's open. On the
//! list B goes back. The actions bar and the scheme icon follow
//! what was used last (zakuro::input_scheme): the controller's buttons, or keycaps for the keys
//! zakuro has the console's buttons on.

use std::time::{Duration, Instant};

use zakuro::egui::{self, Color32, ColorImage, CornerRadius, CursorIcon, PointerButton, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions};
use zakuro::Scheme;

use crate::assets::{self, Font, Image};
use crate::labels::{self, Look};

mod controls_page;
mod help;
mod hub;
mod lessons;
mod options;
mod pad_art;
mod prompt_keys;
mod prompt_sign;
mod recomp;
mod scope_signs;
mod screens;
mod wheel;

use screens::Screens;

// the palette, sampled from the game's menu art (30_menu tex_000)
const ACCENT: [u8; 3] = [255, 127, 0];
const ACCENT_HI: [u8; 3] = [255, 179, 77];
const CORNER: [u8; 3] = [255, 228, 192];
const PLATE: [u8; 3] = [14, 6, 2];
const INK: [u8; 3] = [20, 8, 3];
const WHITE: [u8; 3] = [237, 237, 227];
const BLACK: [u8; 3] = [0, 0, 0];
/// the orange square button's darkest face pixel (m7.js), for keycaps
const FACE: [u8; 3] = [47, 17, 7];

/// one handoff point in 1080p units
const PT: f32 = 3.0;

fn rgba(c: [u8; 3], a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn scaled(c: [u8; 3], k: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * k).round() as u8)
}

// what overlays/menus.c hands over, by zakuro_frontend_set slot
const SLOT_TITLE_SHOWN: usize = 0;
const SLOT_TITLE_VIEW: usize = 1;
const SLOT_TITLE_CURSOR: usize = 2;
const SLOT_TITLE_ENTRIES: usize = 3;
/// how black the window is, 0-255, over one of the game's own screens as it comes and goes
/// ("Continue?", overrides/menus.c continue_frame)
const SLOT_BLACK: usize = 29;
const VIEW_PRESS_START: u32 = 1;
const VIEW_NEW_GAME: u32 = 2;
const VIEW_LIST: u32 = 3;
// and what we ask of the game, taken by overrides/menus.c: view << 16 | press << 8 | row + 1
const SLOT_MOUSE_ROW: usize = 8;
const SLOT_MOUSE_PRESS: usize = 9;
const PRESS_CHOOSE: u32 = 1;
const PRESS_START: u32 = 3;
// B asked to quit (overrides/menus.c bumps it), and our quit dialog is open (we set it)
const SLOT_QUIT_ASK: usize = 4;
const SLOT_DIALOG_OPEN: usize = 10;

/// how long the title's menu stays drawn after the game last showed it (zakuro's menu pausing
/// the game hides it then)
const STALE: Duration = Duration::from_millis(500);
/// the scheme icon stays this long after the first press
const SCHEME_ICON_AFTER_INPUT: Duration = Duration::from_millis(2500);
/// a menu change this soon after a click or move is the mouse's doing
const MOUSE_DOING: Duration = Duration::from_millis(2000);
/// a cursor change this soon after the menu changed is the game setting the new menu up (NEW GAME
/// / CONTINUE starts on CONTINUE a frame after it shows)
const MENU_SETTLING: Duration = Duration::from_millis(300);
/// handoff 5: after the scheme changes, the notice shows this long (the icon flashing for
/// NOTICE_FLASH of it) and fades out over NOTICE_FADE
const NOTICE_SHOWN: Duration = Duration::from_millis(2500);
const NOTICE_FLASH: Duration = Duration::from_millis(2000);
const NOTICE_FADE: Duration = Duration::from_millis(500);
const NOTICE_TEXT: &str = "Control scheme changed.";
const NOTICE_UNPLUGGED: &str = "Control disconnected";
/// the notice fades in over this (handoff 5, rule 3)
const NOTICE_FADE_IN: Duration = Duration::from_millis(300);

// sprites in 30_menu's tex_000 (512x512): x, y, w, h
/// every menu row is this tall, rows this far apart, on all the title's menus
const ROW_H: f32 = 80.0;
const ROW_STEP: f32 = 96.0;
/// the title's rows: one width and one first line for all its screens (the list's, clear of the
/// logo above, the copyright line below w/ 3 rows)
const ROW_W: f32 = 900.0;
const ROW_Y0: f32 = 708.0;
const OUTLINE_BAR: [f32; 4] = [208.0, 353.0, 100.0, 24.0];
const COPYRIGHT: [f32; 4] = [6.0, 383.0, 306.0, 12.0];

/// where the title's copyright line goes: bottom right, on the actions bar's line (the keyboard's
/// bar, w/ WASD and the mouse, reaches past the middle), x y w h
fn copyright_place() -> [f32; 4] {
    let (cw, ch) = (COPYRIGHT[2] * 2.8, COPYRIGHT[3] * 2.8);
    let bar_h = 18.0 * PT;
    [1920.0 - 4.0 * PT - cw, 1080.0 - 4.0 * PT - bar_h + (bar_h - PT - ch) / 2.0, cw, ch]
}
// sprites in 50_option's tex_001 (128x128): the grey and orange buttons (mock optGreyBtn / optOrangeBtn)
const GREY_BUTTON: [f32; 4] = [2.0, 64.0, 100.0, 23.0];
const ORANGE_BUTTON: [f32; 4] = [2.0, 90.0, 100.0, 24.0];
// the quit dialog (mock 6_quit qa), 1080p units
const DIALOG: [f32; 4] = [460.0, 350.0, 1000.0, 380.0];
const DIALOG_HEADER_H: f32 = 96.0;
const DIALOG_BUTTON_W: f32 = 340.0;
const DIALOG_BUTTON_H: f32 = 88.0;
const DIALOG_DIM: f32 = 0.62;
/// the dialog fades in and out this long (the handoff's panel fade, 0.2 s)
const DIALOG_FADE: Duration = Duration::from_millis(200);
// the title's sounds the dialog asks overrides/menus.c for (SLOT_DIALOG_SOUND bits)
const SLOT_DIALOG_SOUND: usize = 11;
const SOUND_MOVE: u32 = 1;
const SOUND_DECIDE: u32 = 2;
const SOUND_CANCEL: u32 = 4;

/// the game's files the title menu is drawn from, read before the game starts
pub struct Assets {
    atlas: Image,
    opt: (Image, Font),
    eng: (Image, Font),
    press_start: String,
    new_game: [String; 2],
    list: [String; 3],
    option: Image,
    /// the quit dialog's texts: QUIT, Quit game?, Yes, No
    quit: [String; 4],
    /// the game's sheet of buttons, the ones in its texts
    buttons: Image,
    options: Option<options::OptionAssets>,
    /// the hub's main menu
    hub: Option<hub::HubMenu>,
}

/// reads what the title menu needs from the extracted RomFS
pub fn load() -> Result<Assets, String> {
    let romfs = assets::romfs().ok_or("no romfs folder (build\\romfs, or set REM3D_ROMFS)")?;
    let font = |name: &str, tex: &str| -> Result<(Image, Font), String> {
        let dir = romfs.join("id_merce/00_font");
        Ok((white(assets::texture(&dir.join(tex))?), Font::read(&dir.join(format!("{name}.gfd")))?))
    };
    let messages = assets::messages(&romfs.join("msg_merce/MER_MSG_eng.gmd"))?;
    let text = |label: &str| messages.get(label).cloned().ok_or_else(|| format!("MER_MSG_eng.gmd has no {label}"));
    Ok(Assets {
        atlas: assets::texture(&romfs.join("id_merce/30_menu/tex/tex_000_ID_HQ.tex"))?,
        opt: font("OpticalA", "OpticalA_00_GSM_NOMIP.tex")?,
        eng: font("Font_eng", "Font_eng_00_GSM_NOMIP.tex")?,
        press_start: text("TITLE_03")?,
        new_game: [text("TITLE_10")?, text("TITLE_11")?],
        // TITLE_05, SPECIAL FEATURES, is never on the game's list
        list: [text("TITLE_04")?, text("TITLE_06")?, text("TITLE_07")?],
        option: assets::texture(&romfs.join("id_merce/50_option/tex/tex_001_ID_HQ.tex"))?,
        buttons: assets::texture(&romfs.join("id_merce/00_font/BTN_00_ID_HQ.tex"))?,
        // restart_txt_02 is the game's own quit question, whatever its label says
        quit: [text("quit")?, text("restart_txt_02")?, text("yes")?, text("no")?],
        options: Some(options::load(&romfs, &messages)?),
        hub: Some(hub::HubMenu::load(&romfs, messages)?),
    })
}

/// a font's texture as white with its alpha, so a tint gives the text its colour
fn white(mut image: Image) -> Image {
    for pixel in image.pixels.chunks_exact_mut(4) {
        pixel[..3].fill(255);
    }
    image.big = image.big.map(|big| Box::new(white(*big)));
    image
}

/// a font's texture and table, uploaded
struct FontTex {
    texture: TextureHandle,
    font: Font,
    size: [f32; 2],
}

struct Textures {
    atlas: TextureHandle,
    opt: FontTex,
    eng: FontTex,
    controller: TextureHandle,
    keyboard: TextureHandle,
    option: TextureHandle,
    /// the controllers but Xbox's
    pads: pad_art::PadTextures,
}

/// an upscaled picture on the graphics card
struct Upscaled {
    /// the size its places are in (Image::width and height)
    size: [usize; 2],
    /// itself at half its size, a quarter...: the GUI's textures have no smaller sizes of their own,
    /// and a big one drawn small would shimmer
    smaller: Vec<TextureHandle>,
}

static UPSCALED: std::sync::Mutex<Vec<(egui::TextureId, Upscaled)>> = std::sync::Mutex::new(Vec::new());

/// the size a texture's places are in
fn size(texture: &TextureHandle) -> [usize; 2] {
    let upscaled = UPSCALED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    upscaled.iter().find(|(id, _)| *id == texture.id()).map_or(texture.size(), |(_, upscaled)| upscaled.size)
}

/// how many texels a pixel of the screen may take before the next smaller size is drawn
const DENSEST: f32 = 1.6;

/// the texture to draw: of an upscaled one the size that suits a part `across` wide in its places,
/// drawn `points` wide
fn suited(ctx: &egui::Context, texture: &TextureHandle, across: f32, points: f32) -> egui::TextureId {
    let upscaled = UPSCALED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some((_, own)) = upscaled.iter().find(|(id, _)| *id == texture.id()) else { return texture.id() };
    let mut dense = across * texture.size()[0] as f32 / own.size[0] as f32 / (points * ctx.pixels_per_point()).max(0.01);
    let mut suited = texture.id();
    for smaller in &own.smaller {
        if dense <= DENSEST {
            break;
        }
        suited = smaller.id();
        dense /= 2.0;
    }
    suited
}

/// half as wide and high (its colours are premultiplied, so clear ones don't count)
fn halved(image: &ColorImage) -> ColorImage {
    let [width, height] = image.size.map(|side| side / 2);
    let texel = |i: usize| {
        let (x, y) = (i % width * 2, i / width * 2);
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| image.pixels[(y + dy) * image.size[0] + x + dx].to_array());
        let [r, g, b, a] = [0, 1, 2, 3].map(|c| ((four.iter().map(|p| p[c] as u32).sum::<u32>() + 2) / 4) as u8);
        Color32::from_rgba_premultiplied(r, g, b, a)
    };
    ColorImage::new([width, height], (0..width * height).map(texel).collect())
}

fn upload(ctx: &egui::Context, name: &str, image: &Image, options: TextureOptions) -> TextureHandle {
    if let Some(big) = &image.big {
        let mut whole = ColorImage::from_rgba_unmultiplied([big.width, big.height], &big.pixels);
        let mut smaller = Vec::new();
        let texture = ctx.load_texture(name, whole.clone(), TextureOptions::LINEAR);
        while smaller.len() < 3 && whole.size.iter().all(|side| side % 2 == 0) {
            whole = halved(&whole);
            smaller.push(ctx.load_texture(format!("{name} {}", whole.size[0]), whole.clone(), TextureOptions::LINEAR));
        }
        let own = Upscaled { size: [image.width, image.height], smaller };
        UPSCALED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push((texture.id(), own));
        return texture;
    }
    ctx.load_texture(name, ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.pixels), options)
}

/// a save state was loaded: the menus start over at the next frame (TitleMenu::start_over)
static STATE_LOADED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// what the title's menus asked of the game or told it of themselves: void once another moment is loaded, as the options'
/// and the hub's (their ASKS). A new slot of the launcher's belongs in one, unless it's told again each frame or is a setting
const ASKS: [usize; 4] = [SLOT_MOUSE_ROW, SLOT_MOUSE_PRESS, SLOT_DIALOG_OPEN, SLOT_DIALOG_SOUND];

/// zakuro's call right after a save state was loaded (Frontend::state_loaded): the slots the game sets are the loaded
/// moment's by then. The menus' own state is of the moment before, so it goes: whatever shows next is what the game says
pub fn state_loaded() {
    for slot in ASKS.into_iter().chain(options::ASKS).chain(hub::ASKS) {
        zakuro::set_frontend_value(slot, 0);
    }
    zakuro::set_help_up(zakuro::Help::Away);
    zakuro::set_grid_up(false);
    crate::pad::state_loaded();
    STATE_LOADED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// the title's menus, drawn while the game shows them
pub struct TitleMenu {
    options: options::OptionsMenu,
    hub: hub::HubMenu,
    help: help::HelpScreen,
    /// the signal wheel over a mission in play
    wheel: wheel::Wheel,
    /// our title screens, fading in and out (PRESS START, NEW GAME / CONTINUE, the list)
    screens: Screens<TitleScreen>,
    /// what's under them (the copyright line, the scheme icon): in w/ the title's menus, out
    /// when none shows, not between them
    whole: screens::Fade,
    assets: Assets,
    textures: Option<Textures>,
    shown_mark: u32,
    shown_at: Option<Instant>,
    /// when it first came up, and when the player first did something there (the scheme icon
    /// shows until a moment after that)
    appeared: Option<Instant>,
    first_input: Option<Instant>,
    last: (u32, u32),
    /// where the mouse was last frame, in 1080p units, to tell it moved
    pointer: Option<Pos2>,
    /// mouse events a test run makes (REM3D_PRESS)
    script: MouseScript,
    /// whether the mouse was used last, for the pointer
    last_used: LastUsed,
    /// the control scheme the prompts were last drawn for, and when it last changed
    scheme: Option<(Scheme, zakuro::PadKind)>,
    scheme_changed: Option<Instant>,
    /// what the notice says: the scheme changed, or a controller was unplugged
    notice_text: &'static str,
    /// the results, the loading screen or a message of the save's is over it all: the notice goes on
    /// top of that
    covered: bool,
    /// a screen of ours drew the notice this frame (the title's, the hub's, OPTIONS); else it's
    /// drawn over everything (a mission)
    notice_drawn: bool,
    /// the quit dialog while it's open, and the game's last ask for it
    dialog: Option<QuitDialog>,
    quit_ask: u32,
    /// the help screen is over one of the menus
    helped: bool,
    /// the options' page and cursor last frame, to tell who changed them
    options_last: Option<(u32, u32)>,
}

impl TitleMenu {
    pub fn new(mut assets: Assets) -> TitleMenu {
        prompt_keys::start(|| {
            let font = |(image, font): &(Image, Font)| (image.clone(), Font { line_height: font.line_height, glyphs: font.glyphs.clone() });
            prompt_sign::Sheets { eng: font(&assets.eng), opt: font(&assets.opt), buttons: assets.buttons.clone() }
        });
        let options = assets.options.take().expect("load() reads the options' files");
        TitleMenu {
            options: options::OptionsMenu::new(options),
            hub: assets.hub.take().expect("load() reads the hub's files"),
            help: help::HelpScreen::new(),
            wheel: wheel::Wheel::default(),
            screens: Screens::default(),
            whole: screens::Fade::default(),
            assets,
            textures: None,
            shown_mark: 0,
            shown_at: None,
            appeared: None,
            first_input: None,
            last: (0, 0),
            pointer: None,
            script: MouseScript::parse(&std::env::var("REM3D_PRESS").unwrap_or_default()),
            last_used: LastUsed::default(),
            scheme: None,
            scheme_changed: None,
            notice_text: NOTICE_TEXT,
            covered: false,
            notice_drawn: false,
            dialog: None,
            quit_ask: 0,
            helped: false,
            options_last: None,
        }
    }

    /// a save state was loaded: nothing of what showed before stays, the pictures and the player's device do. The
    /// counts the game goes on from are the ones now, so only what it shows from here on counts as shown
    fn start_over(&mut self, now: Instant) {
        self.options.start_over();
        self.hub.start_over();
        self.help = help::HelpScreen::new();
        self.wheel = wheel::Wheel::start_over(now);
        self.screens = Screens::default();
        self.whole = screens::Fade::default();
        self.shown_mark = zakuro::frontend_value(SLOT_TITLE_SHOWN);
        self.shown_at = None;
        self.last = (0, 0);
        self.dialog = None;
        self.quit_ask = zakuro::frontend_value(SLOT_QUIT_ASK);
        self.options_last = None;
    }

    /// draws the menu the game shows now, if it's one of ours, and the ones still fading out
    pub fn paint(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if STATE_LOADED.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.start_over(now);
        }
        // the mouse, followed even while no menu of ours is up, so one sitting still where a menu
        // comes up doesn't count as moving there
        let mouse = self.mouse(ctx);
        let place = if self.hub.waits(now) {
            Some(help::Place::Hub)
        } else {
            self.title_waits(now).then_some(help::Place::Title)
        };
        let scheme = zakuro::input_scheme();
        // the notice, on every screen: a controller unplugged (the scheme may have gone to the
        // keyboard or another controller with it: that's the same notice), else the scheme changed,
        // or the controller for one of another kind; a new one restarts it
        let used = (scheme, if scheme == Scheme::Controller { zakuro::pad_kind() } else { Default::default() });
        if zakuro::take_pad_unplugged() {
            (self.scheme_changed, self.notice_text) = (Some(now), NOTICE_UNPLUGGED);
        } else if self.scheme.is_some_and(|was| was != used) {
            (self.scheme_changed, self.notice_text) = (Some(now), NOTICE_TEXT);
        }
        self.scheme = Some(used);
        self.notice_drawn = false;
        // a menu under the help screen takes no mouse, and none's presses; F1 does nothing over
        // the inventory, nor Tab over help, except over a mission in play
        self.helped = self.help.update(now, place, scheme, self.hub.inventory_shown(now));
        // over a mission in play Tab leaves help for the grid (mock 14)
        let over_play = self.help.up_over_play();
        self.hub.inventory_update(ctx, now, &Canvas::new(ctx), mouse, scheme, self.help.shown(now), over_play);
        if over_play && self.hub.inventory_shown(now) {
            self.help.leave_for_grid(now);
        }
        if self.helped {
            self.last_used.mouse(now, mouse, None);
            zakuro::take_menu_presses();
        }
        // the results, the loading screen and the save's messages have the mouse
        self.covered = self.hub.covers(ctx, now, &Canvas::new(ctx), mouse);
        if self.covered {
            self.last_used.mouse(now, mouse, None);
            if scheme == Scheme::Controller || ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))) {
                self.last_used.key();
            }
        }
        // the pause and "Continue?", under all the others
        let paused = self.hub.pause_update(ctx, now, if self.covered { Mouse { at: None, ..Mouse::default() } } else { mouse }, self.covered);
        if paused {
            self.last_used.mouse(now, mouse, None);
            if scheme == Scheme::Controller || ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))) {
                self.last_used.key();
            }
        }
        self.hub.medal_paint(&Canvas::new(ctx), Self::textures(&mut self.textures, &self.assets, ctx), now);
        self.hub.pause_paint(&Canvas::new(ctx), Self::textures(&mut self.textures, &self.assets, ctx), now, scheme);
        let mouse = if self.hub.pause_came_back(now) { Mouse { click: false, pressed: false, ..mouse } } else { mouse };
        self.paint_menus(ctx, now, if self.helped || self.covered || paused { Mouse { at: None, ..Mouse::default() } } else { mouse });
        let textures = Self::textures(&mut self.textures, &self.assets, ctx);
        self.hub.inventory_paint(&Canvas::new(ctx), textures, now);
        self.wheel.update(now, self.help.shown(now), self.hub.inventory_shown(now), scheme);
        self.wheel.paint(ctx, textures, now);
        let options = &self.options;
        self.help.paint(&Canvas::new(ctx), textures, &|label| options.text(label), now, scheme);
        if self.helped {
            // a menu's notice is under the help screen: the frame rate display needn't make room
            zakuro::keep_clear(ctx, Rect::NOTHING);
        }
        if self.covered {
            self.hub.paint_covers(&Canvas::new(ctx), textures, now, scheme);
        }
        self.hub.paint_over(&Canvas::new(ctx), textures, now, scheme);
        // in a mission (play, its pages, the pause, help, the grid, the wheel, "Continue?"...): the
        // notice in the window's top corners over everything (the user: "Always on top, if its
        // necessary it should overlap."; mock 18), never on its own at a mission's start
        if !self.notice_drawn {
            let (left, right) = notice_on_top(ctx);
            scheme_notice(&left, &right, textures, now, scheme, self.scheme_changed, self.notice_text, false);
        }
    }

    /// one of the title's menus waits for the player, w/o a dialog over it
    fn title_waits(&self, now: Instant) -> bool {
        let slot = zakuro::frontend_value(SLOT_TITLE_VIEW);
        self.shown_at.is_some_and(|at| now - at < STALE) && self.screens.active().is_some() && slot & 0xFF != 0 && slot >> 8 & 1 == 0 && self.dialog.is_none()
    }

    fn paint_menus(&mut self, ctx: &egui::Context, now: Instant, mouse: Mouse) {
        if self.hub.update(now, &Canvas::new(ctx), mouse) {
            self.paint_hub(ctx, now, mouse);
        }
        let black = zakuro::frontend_value(SLOT_BLACK).min(255);
        if black > 0 {
            Canvas::new(ctx).painter.rect_filled(ctx.content_rect(), 0.0, rgba(BLACK, black as f32 / 255.0));
        }
        if self.options.showing(now) {
            self.screens.hide(now);
            self.whole.set(now, false);
            self.paint_options(ctx, now, mouse);
            return;
        }
        let mark = zakuro::frontend_value(SLOT_TITLE_SHOWN);
        if mark != self.shown_mark {
            self.shown_mark = mark;
            self.shown_at = Some(now);
        }
        // the view, and bit 8 while the game leaves it (overrides/menus.c title_drawn)
        let slot = zakuro::frontend_value(SLOT_TITLE_VIEW);
        let (view, leaving) = (slot & 0xFF, slot >> 8 & 1 != 0);
        let showing = mark != 0 && self.shown_at.is_some_and(|at| now - at < STALE) && view != 0;
        // a B on PRESS START or NEW GAME / CONTINUE asks to quit (overrides/menus.c): the dialog
        // opens on No, and the presses so far (the B that asked among them) are dropped; an ask
        // while our menu isn't up is let go
        let ask = zakuro::frontend_value(SLOT_QUIT_ASK);
        if ask != self.quit_ask {
            self.quit_ask = ask;
            if showing && !leaving && self.dialog.is_none() && view != VIEW_LIST {
                self.dialog = Some(QuitDialog::new(now));
                zakuro::take_menu_presses();
                // the B that opened it sounds as B does in the title
                play(SOUND_CANCEL);
            }
        }
        self.whole.set(now, showing);
        if showing {
            let screen = TitleScreen { view, cursor: zakuro::frontend_value(SLOT_TITLE_CURSOR), entries: zakuro::frontend_value(SLOT_TITLE_ENTRIES) };
            self.screens.show(now, view, screen, leaving);
        } else {
            self.screens.hide(now);
            // back later (from the options, say), it carries on: the scheme icon only comes up once
            self.last = (0, 0);
        }
        if !self.screens.any(now) && self.whole.opacity(now) == 0.0 {
            return;
        }
        // input goes to the screen up now, none while the game leaves it
        let active = self.screens.active().copied().filter(|_| showing);
        let scheme = zakuro::input_scheme();
        if let Some(TitleScreen { view, cursor, entries }) = active {
            let rows = rows(view, entries);
            if let Some(dialog) = &mut self.dialog {
                // Space and Backspace are A and B in menus too (zakuro's menu keys)
                let presses = zakuro::take_menu_presses();
                let over = mouse.at.and_then(|at| dialog_button_at(at));
                let input = DialogInput {
                    left: presses.left,
                    right: presses.right,
                    confirm: presses.a || presses.start,
                    cancel: presses.b,
                    moved: mouse.moved,
                    over,
                    click: mouse.click,
                };
                let (chosen, sounds) = dialog.step(input);
                play(sounds);
                if let Some(choice) = chosen {
                    dialog.closing = Some((now, choice));
                }
                // gone once it faded out; Yes quits then, w/ its sound started
                if let Some((at, choice)) = dialog.closing {
                    if now - at >= DIALOG_FADE {
                        if choice == Choice::Yes {
                            zakuro::quit();
                        }
                        self.dialog = None;
                    }
                }
            }
            // under the help screen too the title takes no press and its movie waits
            zakuro::set_frontend_value(SLOT_DIALOG_OPEN, (self.dialog.is_some() || self.helped) as u32);
            // the menu under the dialog takes no mouse
            let menu_mouse = if self.dialog.is_some() { Mouse { at: None, ..mouse } } else { mouse };
            let (hover, press) = requests(&rows, view, cursor, menu_mouse);
            if let Some(row) = hover {
                zakuro::set_frontend_value(SLOT_MOUSE_ROW, view << 16 | (row as u32 + 1));
            }
            if let Some((press, row)) = press {
                zakuro::set_frontend_value(SLOT_MOUSE_PRESS, view << 16 | press << 8 | row.map_or(0, |row| row as u32 + 1));
            }
            let target = hover.or(press.and_then(|(_, row)| row)).map(|row| (view, row as u32));
            self.last_used.mouse(now, mouse, target);
            if ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))) {
                self.last_used.key();
            }
            if scheme == Scheme::Controller {
                self.last_used.key();
            }
            if self.appeared.is_none() {
                self.appeared = Some(now);
            } else if self.last != (0, 0) && self.last != (view, cursor) {
                // a press moved the cursor or changed the menu
                self.first_input.get_or_insert(now);
                self.last_used.changed(now, self.last, (view, cursor));
            }
            self.last = (view, cursor);
        }
        let textures = Self::textures(&mut self.textures, &self.assets, ctx);
        let assets = &self.assets;
        let canvas = Canvas::new(ctx);
        let layers = self.screens.layers(now);
        let total = self.whole.opacity(now);
        // the copyright line, the game's sprite (it was on the touch screen), w/ the menus
        let [cx, cy, cw, ch] = copyright_place();
        canvas.faded(total).sprite_halo(&textures.atlas, COPYRIGHT, cx, cy, cw, ch, 0.9);
        // the screens, the ones going under the one coming
        for &(screen, opacity) in &layers {
            draw_title_screen(&canvas.faded(opacity), textures, assets, screen);
        }
        // the quit dialog over the dimmed title (mock 6_quit qa)
        if let Some(dialog) = &self.dialog {
            // the dim and the dialog fade in and out together; the bar switches to the dialog's
            let faded = canvas.faded(dialog.opacity(now) * total);
            faded.fill(0.0, 0.0, 1920.0, 1080.0, rgba(BLACK, DIALOG_DIM));
            faded.quit_dialog(textures, &assets.quit, dialog.focus);
            canvas.faded(total).actions(textures, &dialog_actions(scheme));
        } else {
            for &(screen, opacity) in &layers {
                canvas.faded(opacity * self.help.bar_left(now)).actions(textures, &help::with_help(actions(screen.view, scheme), scheme));
            }
        }
        // the scheme icon, from the first frame until a moment after the first press
        let steady = self.first_input.is_none_or(|at| now - at < SCHEME_ICON_AFTER_INPUT);
        let faded = canvas.faded(total);
        scheme_notice(&faded, &faded, textures, now, scheme, self.scheme_changed.filter(|_| !self.covered), self.notice_text, steady);
        self.notice_drawn = !self.covered;
    }

    /// the game's textures, uploaded the first time
    fn textures<'a>(textures: &'a mut Option<Textures>, assets: &Assets, ctx: &egui::Context) -> &'a Textures {
        textures.get_or_insert_with(|| Textures {
            atlas: upload(ctx, "rem3d menu atlas", &assets.atlas, TextureOptions::LINEAR),
            opt: FontTex {
                texture: upload(ctx, "rem3d OpticalA", &assets.opt.0, TextureOptions::NEAREST),
                font: Font { line_height: assets.opt.1.line_height, glyphs: assets.opt.1.glyphs.clone() },
                size: [assets.opt.0.width as f32, assets.opt.0.height as f32],
            },
            eng: FontTex {
                texture: upload(ctx, "rem3d Font_eng", &assets.eng.0, TextureOptions::NEAREST),
                font: Font { line_height: assets.eng.1.line_height, glyphs: assets.eng.1.glyphs.clone() },
                size: [assets.eng.0.width as f32, assets.eng.0.height as f32],
            },
            controller: upload(ctx, "rem3d controller", &controller_image(), TextureOptions::LINEAR),
            keyboard: upload(ctx, "rem3d keyboard", &keyboard_image(), TextureOptions::LINEAR),
            option: upload(ctx, "rem3d option atlas", &assets.option, TextureOptions::LINEAR),
            pads: pad_art::PadTextures::default(),
        })
    }

    /// the hub's main menu (hub.rs), w/ the scheme notice; whatever is used tells whether the
    /// pointer shows
    fn paint_hub(&mut self, ctx: &egui::Context, now: Instant, mouse: Mouse) {
        let scheme = zakuro::input_scheme();
        if self.hub.up() {
            self.last_used.mouse(now, mouse, None);
            if scheme == Scheme::Controller || ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))) {
                self.last_used.key();
            }
        }
        let textures = Self::textures(&mut self.textures, &self.assets, ctx);
        let canvas = Canvas::new(ctx);
        let bar = self.help.bar_left(now);
        self.hub.paint(&canvas, textures, now, scheme, bar);
        let (notice, icon) = self.hub.notice_canvas(&canvas, now);
        scheme_notice(&notice, &icon, textures, now, scheme, self.scheme_changed.filter(|_| !self.covered), self.notice_text, false);
        self.notice_drawn = !self.covered;
    }

    /// the options while the game shows them (options.rs), w/ the pointer and the scheme notice
    fn paint_options(&mut self, ctx: &egui::Context, now: Instant, mouse: Mouse) {
        let scheme = zakuro::input_scheme();
        let textures = Self::textures(&mut self.textures, &self.assets, ctx);
        let canvas = Canvas::new(ctx);
        // the title's menu, held through the game's pick, fades out under the options coming
        let under = self.whole.opacity(now);
        if under > 0.0 {
            let [cx, cy, cw, ch] = copyright_place();
            canvas.faded(under).sprite_halo(&textures.atlas, COPYRIGHT, cx, cy, cw, ch, 0.9);
        }
        for (screen, opacity) in self.screens.layers(now) {
            draw_title_screen(&canvas.faded(opacity), textures, &self.assets, screen);
            canvas.faded(opacity * self.help.bar_left(now)).actions(textures, &help::with_help(actions(screen.view, scheme), scheme));
        }
        let Some(view) = self.options.paint(ctx, &canvas, textures, now, mouse, scheme) else { return };
        // the pointer: the mouse's while it moved last; a change it didn't ask for (a key, the
        // controller) hides it
        self.last_used.mouse(now, mouse, None);
        if mouse.moved || mouse.click || mouse.pressed || mouse.wheel != 0 {
            self.last_used.target = Some(view.key());
        }
        if scheme == Scheme::Controller || ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))) {
            self.last_used.key();
        }
        if let Some(last) = self.options_last.replace(view.key()) {
            if last != view.key() && self.last_used.target != Some(view.key()) && !self.last_used.at.is_some_and(|at| now - at < MOUSE_DOING) {
                self.last_used.key();
            }
        }
        scheme_notice(&canvas, &canvas, textures, now, scheme, self.scheme_changed.filter(|_| !self.covered), self.notice_text, false);
        self.notice_drawn = !self.covered;
    }

    /// the pointer, over everything (zakuro's top painter, after Zakuro's own menus and windows):
    /// on every screen, wherever the mouse is in the window, except while it's held for play
    pub fn paint_pointer(&mut self, ctx: &egui::Context, held: bool) {
        let canvas = Canvas::on_top(ctx);
        // a test run's scripted mouse, else the window's (none outside it)
        let at = match self.script.at {
            Some(at) => Some(at),
            None => ctx.input(|i| i.pointer.hover_pos()).map(|p| canvas.unit(p)),
        };
        let wanted = ctx.output(|o| o.cursor_icon);
        let (hide_os, draw) = top_pointer(held, at, wanted, zakuro::mouse_used_last());
        if hide_os {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        if let Some(at) = draw {
            canvas.pointer(at.x, at.y);
        }
    }

    /// the mouse this frame, in 1080p units: the window's, or a test run's
    fn mouse(&mut self, ctx: &egui::Context) -> Mouse {
        let canvas = Canvas::new(ctx);
        // over Zakuro's own windows the mouse is theirs
        let mut mouse = if ctx.egui_wants_pointer_input() {
            Mouse::default()
        } else {
            ctx.input(|i| Mouse {
                at: i.pointer.latest_pos(),
                moved: false,
                click: i.pointer.button_clicked(PointerButton::Primary),
                pressed: i.pointer.primary_pressed(),
                down: i.pointer.primary_down(),
                released: i.pointer.primary_released(),
                wheel: i.raw.events.iter().map(|event| match event { egui::Event::MouseWheel { delta, .. } => delta.y.signum() as i32, _ => 0 }).sum(),
            })
        };
        let at = mouse.at.map(|p| canvas.unit(p));
        mouse.at = at;
        mouse.moved = at.is_some() && at != self.pointer;
        self.pointer = at;
        if let Some(scripted) = self.script.due() {
            if scripted.moved || scripted.click {
                zakuro::set_input_scheme(Scheme::Keyboard);
                zakuro::set_mouse_used_last(true);
            }
            mouse = scripted;
        }
        mouse
    }
}

/// handoff 5: the scheme icon (steady: shown w/o a change, as the title does at first) and, after
/// a change, the notice w/ the icon flashing, then fading out; `right`: where the icon goes
#[allow(clippy::too_many_arguments)]
fn scheme_notice(canvas: &Canvas, right: &Canvas, textures: &Textures, now: Instant, scheme: Scheme, changed: Option<Instant>, text: &str, steady: bool) {
    let icon = |fade: f32, flash: f32| right.scheme_icon(textures, scheme, fade, flash);
    match changed.and_then(|at| notice_look(now - at)) {
        Some((fade, flash)) => {
            icon(fade, flash);
            canvas.notice(&textures.eng, text, fade);
        }
        None if steady => icon(1.0, 1.0),
        None => {}
    }
}

/// in the window the only pointer is ours, on every screen (our menus, the game's, the touch
/// screen up, Zakuro's menu and windows): the OS cursor hides, ours shows at the mouse (1080p
/// units) while the mouse was used last. Not while the pointer is held for play (pointer.rs hides
/// it), nor outside the window (at None: the OS cursor is the OS's there). Where Zakuro's windows
/// ask egui for a cursor of their own (a text field's I-beam, a window's resize arrows), that
/// one shows instead: ours would hide what the edge or field does. Returns (hide the OS cursor,
/// where to draw ours)
/// the notice's canvases over everything, in the window's top corners as the hub's (16:10 at the
/// window's top, 21:9 the icon at its right edge): the message's, and the icon's
/// the notice's strength and the icon's flash this long after it began; none once it's gone:
/// in over NOTICE_FADE_IN, shown till NOTICE_SHOWN, out over NOTICE_FADE; the icon 25-100 %,
/// 2.5 times a second, for NOTICE_FLASH
fn notice_look(since: Duration) -> Option<(f32, f32)> {
    if since >= NOTICE_SHOWN + NOTICE_FADE {
        return None;
    }
    let fade = if since > NOTICE_SHOWN {
        1.0 - (since - NOTICE_SHOWN).as_secs_f32() / NOTICE_FADE.as_secs_f32()
    } else {
        (since.as_secs_f32() / NOTICE_FADE_IN.as_secs_f32()).min(1.0)
    };
    let flash = if since < NOTICE_FLASH { 0.625 + 0.375 * (since.as_secs_f32() * 2.5 * std::f32::consts::TAU).cos() } else { 1.0 };
    Some((fade, flash))
}

fn notice_on_top(ctx: &egui::Context) -> (Canvas, Canvas) {
    let screen = ctx.content_rect();
    let (w, h) = (screen.width().max(1.0), screen.height().max(1.0));
    let k = if w * 9.0 >= h * 16.0 { h / 1080.0 } else { w / 1920.0 };
    let tall = (h / k).min(1200.0);
    let origin = Pos2::new(screen.min.x, screen.center().y - tall * k / 2.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("rem3d notice")));
    let left = Canvas { painter, origin, k };
    let right = Canvas { origin: Pos2::new(origin.x + (w / k - 1920.0) * k, origin.y), ..left.clone() };
    (left, right)
}

fn top_pointer(held: bool, at: Option<Pos2>, wanted: CursorIcon, mouse_last: bool) -> (bool, Option<Pos2>) {
    let Some(at) = at.filter(|_| !held) else { return (false, None) };
    if !matches!(wanted, CursorIcon::Default | CursorIcon::None) {
        return (false, None);
    }
    (true, Some(at).filter(|_| mouse_last))
}

/// whether the mouse or the controller / keyboard was used last: the pointer shows for the mouse
#[derive(Debug, Default)]
struct LastUsed {
    mouse: bool,
    /// the last move or click, and the row it asked for
    at: Option<Instant>,
    target: Option<(u32, u32)>,
    /// when the menu last changed
    menu_at: Option<Instant>,
}

impl LastUsed {
    fn mouse(&mut self, now: Instant, mouse: Mouse, target: Option<(u32, u32)>) {
        if mouse.moved {
            self.mouse = true;
        }
        if mouse.moved || mouse.click {
            self.at = Some(now);
        }
        if target.is_some() {
            self.target = target;
        }
    }

    fn key(&mut self) {
        self.mouse = false;
        // the pointer everywhere follows it (paint_pointer)
        zakuro::set_mouse_used_last(false);
    }

    /// the menu or its cursor changed: the mouse's doing when it's the row the mouse asked for,
    /// or another menu right after a click; else a controller or the keyboard did it
    fn changed(&mut self, now: Instant, from: (u32, u32), to: (u32, u32)) {
        if from.0 != to.0 {
            self.menu_at = Some(now);
        } else if self.menu_at.is_some_and(|at| now - at < MENU_SETTLING) {
            return;
        }
        let recent = self.at.is_some_and(|at| now - at < MOUSE_DOING);
        let mouse = recent && if from.0 == to.0 { self.target == Some(to) } else { true };
        if !mouse {
            self.key();
        }
    }
}

/// the mouse over our menus for a frame, in 1080p units
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mouse {
    at: Option<Pos2>,
    /// it moved since the last frame (a still mouse leaves the cursor to the controller)
    moved: bool,
    click: bool,
    /// the left button went down, is down, came up this frame
    pressed: bool,
    down: bool,
    released: bool,
    /// wheel notches, up positive
    wheel: i32,
}

/// the quit dialog's buttons
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Yes,
    No,
}

/// the quit dialog, open
#[derive(Debug)]
struct QuitDialog {
    focus: Choice,
    /// the mouse moved since it opened: only then does hovering move the focus, so a mouse
    /// resting where Yes comes up doesn't pick it
    mouse_moved: bool,
    /// when it opened, and when it was closed w/ what (it fades out, taking no input, then goes)
    opened: Instant,
    closing: Option<(Instant, Choice)>,
}

/// what the player did this frame, for the quit dialog
#[derive(Clone, Copy, Debug, Default)]
struct DialogInput {
    left: bool,
    right: bool,
    confirm: bool,
    cancel: bool,
    moved: bool,
    /// the button under the mouse
    over: Option<Choice>,
    click: bool,
}

impl QuitDialog {
    fn new(now: Instant) -> QuitDialog {
        QuitDialog { focus: Choice::No, mouse_moved: false, opened: now, closing: None }
    }

    /// how far it's faded in, 0 to 1
    fn opacity(&self, now: Instant) -> f32 {
        let fade = DIALOG_FADE.as_secs_f32();
        match self.closing {
            Some((at, _)) => 1.0 - (now - at).as_secs_f32() / fade,
            None => (now - self.opened).as_secs_f32() / fade,
        }
        .clamp(0.0, 1.0)
    }

    /// takes a frame's input; the choice once one is made (B: No) and the sounds to
    /// play (SOUND_*): the title's move, decide and cancel
    fn step(&mut self, input: DialogInput) -> (Option<Choice>, u32) {
        if self.closing.is_some() {
            return (None, 0);
        }
        if input.cancel {
            return (Some(Choice::No), SOUND_CANCEL);
        }
        let was = self.focus;
        if input.moved {
            self.mouse_moved = true;
            if let Some(over) = input.over {
                self.focus = over;
            }
        }
        if input.left {
            self.focus = Choice::Yes;
        }
        if input.right {
            self.focus = Choice::No;
        }
        let moved = if self.focus != was { SOUND_MOVE } else { 0 };
        let chosen = if input.click { input.over } else { input.confirm.then_some(self.focus) };
        match chosen {
            // No backs out, w/ the cancel sound as B; Yes decides
            Some(Choice::No) => (chosen, moved | SOUND_CANCEL),
            Some(Choice::Yes) => (chosen, moved | SOUND_DECIDE),
            None => (None, moved),
        }
    }
}

/// asks overrides/menus.c to play the title's sounds (SOUND_* bits)
fn play(sounds: u32) {
    if sounds != 0 {
        zakuro::set_frontend_value(SLOT_DIALOG_SOUND, zakuro::frontend_value(SLOT_DIALOG_SOUND) | sounds);
    }
}

/// the dialog's buttons, x y w h in 1080p units
fn dialog_buttons() -> [(Choice, [f32; 4]); 2] {
    let [_, dy, _, _] = DIALOG;
    let y = dy + 236.0;
    [
        (Choice::Yes, [960.0 - 50.0 - DIALOG_BUTTON_W, y, DIALOG_BUTTON_W, DIALOG_BUTTON_H]),
        (Choice::No, [960.0 + 50.0, y, DIALOG_BUTTON_W, DIALOG_BUTTON_H]),
    ]
}

fn dialog_button_at(at: Pos2) -> Option<Choice> {
    dialog_buttons().into_iter().find(|(_, [x, y, w, h])| at.x >= *x && at.x < x + w && at.y >= *y && at.y < y + h).map(|(choice, _)| choice)
}

/// the dialog's actions bar: Select and Back; on the keyboard also the circle pad's keys (WASD)
/// moving the focus and the mouse's clicks
fn dialog_actions(scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    match scheme {
        Scheme::Controller => vec![(menu_prompt("A", scheme), "Select"), (menu_prompt("B", scheme), "Back")],
        Scheme::Keyboard => vec![(circle_keys(), "Move"), (keys(&["Enter", MOUSE_CLICK]), "Select"), (keys(&["Esc"]), "Back")],
    }
}

// the mouse on the actions bar, as keycaps (the game's art has no mouse glyphs): what each does
// in our menus
const MOUSE_CLICK: &str = "Click";
const MOUSE_DRAG: &str = "Drag";
const MOUSE_WHEEL: &str = "Wheel";

/// keycaps side by side, one alone as a key
fn keys(names: &[&str]) -> Prompt {
    match names {
        [one] => Prompt::Key((*one).to_owned()),
        _ => Prompt::Keys(names.iter().map(|name| (*name).to_owned()).collect()),
    }
}

/// the circle pad's keys (in menus they're the D-pad too): one keycap "WASD" when they're four
/// letters, else a keycap each, up left down right
fn circle_keys() -> Prompt {
    move_keys(["Circle pad up", "Circle pad left", "Circle pad down", "Circle pad right"].map(key_name))
}

fn move_keys(names: [String; 4]) -> Prompt {
    // the arrows always move in a menu; one of these keeps its own job there, whatever else it does in play
    if names.iter().any(|name| [NOT_SET, "Enter", "Space", "Backspace", "Q", "E"].contains(&name.as_str())) {
        return Prompt::Keys(["Up", "Left", "Down", "Right"].map(str::to_owned).to_vec());
    }
    if names.iter().all(|name| name.chars().count() == 1) {
        Prompt::Key(names.concat())
    } else {
        Prompt::Keys(names.into())
    }
}

/// a prompt on the actions bar: a controller button or a key
#[derive(Clone, Debug, PartialEq)]
enum Prompt {
    /// a controller button by what's printed on it (labels.rs): a disc for a face button's letter,
    /// a pill for LB / RB and the like
    Button(&'static str),
    Key(String),
    /// keys side by side (Left Right: change)
    Keys(Vec<String>),
    /// controller buttons side by side
    Buttons(Vec<&'static str>),
    /// the D-pad's left and right
    DPadLeftRight,
    /// its up and down
    DPadUpDown,
    /// the whole D-pad
    DPad,
}

/// what's printed on the controller button that presses a console button in a menu, where the buttons stay where they are by default (Frontend::no_menu)
fn menu_letter(button: &str) -> &'static str {
    labels::at(zakuro::pad_kind(), default_place(button))
}

/// what stands where a control is on nothing
const NOT_SET: &str = "Not set";

/// the place of the controller button a console button is on (zakuro's bindings), by the Xbox
/// controller's name for it
fn pad_place(button: &str) -> &'static str {
    match zakuro::console_pad_button(button).as_deref() {
        Some("South") => "A",
        Some("East") => "B",
        Some("West") => "X",
        Some("North") => "Y",
        Some("LeftTrigger") => "LB",
        Some("RightTrigger") => "RB",
        Some("LeftTrigger2") => "LT",
        Some("RightTrigger2") => "RT",
        Some("Select") => "View",
        Some("Start") => "Menu",
        Some("LeftThumb") => "LS",
        Some("RightThumb") => "RS",
        Some("DPadUp") => "D-pad up",
        Some("DPadDown") => "D-pad down",
        Some("DPadLeft") => "D-pad left",
        Some("DPadRight") => "D-pad right",
        _ if crate::controls::told() => NOT_SET,
        // w/o zakuro's bindings (tests), its defaults
        _ => default_place(button),
    }
}

fn default_place(button: &str) -> &'static str {
    match button {
        "A" => "B",
        "B" => "A",
        "X" => "Y",
        "Y" => "X",
        "L" => "LB",
        "R" => "RB",
        "Start" => "Menu",
        "Select" => "View",
        _ => "?",
    }
}

/// the actions bar of a view, for the scheme in use: B quits on PRESS START and NEW GAME /
/// CONTINUE, goes back on the list; on the keyboard the menus' own keys, Enter and Esc (zakuro's
/// menu keys, whatever the game's bindings), w/ what else works there: the circle pad's keys
/// (WASD) move on the rows, a left click chooses. Always in the same order: Move, Select / Start, Back / Quit
fn actions(view: u32, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    let (first, second) = match view {
        // A starts too there (zakuro_menu_input_mark flag 1)
        VIEW_PRESS_START => ("Start", "Quit"),
        VIEW_NEW_GAME => ("Select", "Quit"),
        _ => ("Select", "Back"),
    };
    if scheme == Scheme::Controller {
        return [(menu_prompt("A", scheme), first), (menu_prompt("B", scheme), second)].into();
    }
    let mut bar = Vec::new();
    if view != VIEW_PRESS_START {
        bar.push((circle_keys(), "Move"));
    }
    bar.push((keys(&["Enter", MOUSE_CLICK]), first));
    bar.push((keys(&["Esc"]), second));
    bar
}

/// a menu's A or B: the controller's, or the menus' fixed key (Enter, Esc)
fn menu_prompt(button: &'static str, scheme: Scheme) -> Prompt {
    match (scheme, button) {
        (Scheme::Controller, _) => Prompt::Button(labels::doing(button)),
        (Scheme::Keyboard, "A") => Prompt::Key("Enter".into()),
        (Scheme::Keyboard, _) => Prompt::Key("Esc".into()),
    }
}

/// the key a console button is on, as a keycap says it
fn key_name(button: &str) -> String {
    match zakuro::console_bind(button) {
        Some(bind) => bind_name(bind),
        None if crate::controls::told() => NOT_SET.to_owned(),
        None => button.to_owned(),
    }
}

/// a key or a mouse button, as a keycap says it
fn bind_name(bind: zakuro::Bind) -> String {
    let name = zakuro::bind_name(bind);
    match name.as_str() {
        "Escape" => "Esc".to_owned(),
        "ShiftLeft" | "ShiftRight" => "Shift".to_owned(),
        "ControlLeft" | "ControlRight" => "Ctrl".to_owned(),
        "AltLeft" | "AltRight" => "Alt".to_owned(),
        _ => short_name(&name),
    }
}

/// the rest of winit's key names, short enough for a keycap
fn short_name(name: &str) -> String {
    let short = match name {
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "Backspace" => "Bksp",
        "CapsLock" => "Caps",
        "Delete" => "Del",
        "Insert" => "Ins",
        "PrintScreen" => "Print",
        "ScrollLock" => "Scroll",
        "NumLock" => "Num Lock",
        "ContextMenu" => "Menu",
        "SuperLeft" | "SuperRight" => "Win",
        "Semicolon" => ";",
        "Quote" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Backslash" | "IntlBackslash" => "\\",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Minus" => "-",
        "Equal" => "=",
        "Backquote" => "`",
        "NumpadAdd" => "Num +",
        "NumpadSubtract" => "Num -",
        "NumpadMultiply" => "Num *",
        "NumpadDivide" => "Num /",
        "NumpadDecimal" => "Num .",
        "Mouse left" => "Left Click",
        "Mouse right" => "Right Click",
        "Mouse middle" => "Mouse 3",
        "Mouse back" => "Mouse 4",
        "Mouse forward" => "Mouse 5",
        _ => return name.strip_prefix("Numpad").map_or_else(|| name.to_owned(), |rest| format!("Num {rest}")),
    };
    short.to_owned()
}

/// the rows of a view, x y w h in 1080p units, as drawn: every title screen has the same rows
/// from the same first line (PRESS START on it too), so they line up from one to the next
fn rows(view: u32, entries: u32) -> Vec<[f32; 4]> {
    let count = match view {
        VIEW_PRESS_START => 1,
        VIEW_NEW_GAME => 2,
        VIEW_LIST => 3,
        _ => return Vec::new(),
    };
    let n = (entries as usize).clamp(1, count);
    (0..n).map(|i| [960.0 - ROW_W / 2.0, ROW_Y0 + i as f32 * ROW_STEP, ROW_W, ROW_H]).collect()
}

/// what a title screen draws from
#[derive(Debug, Clone, Copy, PartialEq)]
struct TitleScreen {
    view: u32,
    cursor: u32,
    entries: u32,
}

/// a title screen's rows: the highlight, the entries, the selection box
fn draw_title_screen(canvas: &Canvas, textures: &Textures, assets: &Assets, screen: TitleScreen) {
    let rows = rows(screen.view, screen.entries);
    if rows.is_empty() {
        return;
    }
    let items: &[String] = match screen.view {
        VIEW_PRESS_START => std::slice::from_ref(&assets.press_start),
        VIEW_NEW_GAME => &assets.new_game,
        _ => &assets.list,
    };
    let [x, y, w, h] = rows[(screen.cursor as usize).min(rows.len() - 1)];
    canvas.hilite(&textures.atlas, x, y, w, h);
    for (item, &[_, y, _, h]) in items.iter().zip(&rows) {
        canvas.entry(&textures.opt, item, y, h);
    }
    canvas.selbox(x, y, w, h);
}

/// which row a point's on, none between or beside them
fn row_at(rows: &[[f32; 4]], at: Pos2) -> Option<usize> {
    rows.iter().position(|&[x, y, w, h]| at.x >= x && at.x < x + w && at.y >= y && at.y < y + h)
}

/// what the mouse asks of the game this frame: a row to move the cursor to, and a press w/ the
/// row it's for
fn requests(rows: &[[f32; 4]], view: u32, cursor: u32, mouse: Mouse) -> (Option<usize>, Option<(u32, Option<usize>)>) {
    let Some(row) = mouse.at.and_then(|at| row_at(rows, at)) else { return (None, None) };
    if view == VIEW_PRESS_START {
        // one row, no cursor; a click anywhere on it starts, there's no back
        return (None, mouse.click.then_some((PRESS_START, None)));
    }
    let hover = (mouse.moved && row as u32 != cursor).then_some(row);
    (hover, mouse.click.then_some((PRESS_CHOOSE, Some(row))))
}

/// mouse events a test run makes by itself, read from REM3D_PRESS beside zakuro's presses:
/// "ms:move=XxY" (1080p units), "ms:click", "ms:mdown" / "ms:mup" (the left button
/// held, for drags; not "down" / "up": zakuro reads the same script, those are its D-pad), "ms:wheel=1" (up; -1 down), joinable w/ + ("ms:move=960x840+click")
struct MouseScript {
    started: Instant,
    events: Vec<(u64, Mouse)>,
    at: Option<Pos2>,
    /// the left button held ("mdown" ... "mup")
    down: bool,
}

impl MouseScript {
    fn parse(text: &str) -> MouseScript {
        let mut events = Vec::new();
        for press in text.split(',') {
            let Some((ms, what)) = press.trim().split_once(':') else { continue };
            let Ok(ms) = ms.trim().parse::<u64>() else { continue };
            let mut event = Mouse::default();
            let mut any = false;
            for part in what.split('+').map(|part| part.trim().to_ascii_lowercase()) {
                if let Some((x, y)) = part.strip_prefix("move=").and_then(|xy| xy.split_once('x')) {
                    if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                        event.at = Some(Pos2::new(x, y));
                        event.moved = true;
                        any = true;
                    }
                } else if part == "click" {
                    (event.click, any) = (true, true);
                } else if part == "mdown" {
                    (event.pressed, event.down, any) = (true, true, true);
                } else if part == "mup" {
                    (event.released, any) = (true, true);
                } else if let Some(notches) = part.strip_prefix("wheel=").and_then(|n| n.parse::<i32>().ok()) {
                    (event.wheel, any) = (notches, true);
                }
            }
            if any {
                events.push((ms, event));
            }
        }
        events.sort_by_key(|&(ms, _)| ms);
        MouseScript { started: Instant::now(), events, at: None, down: false }
    }

    /// the scripted mouse this frame, once it has made a move; events come due once each
    fn due(&mut self) -> Option<Mouse> {
        if self.events.is_empty() && self.at.is_none() {
            return None;
        }
        let now = self.started.elapsed().as_millis() as u64;
        let mut mouse = Mouse { at: self.at, down: self.down, ..Mouse::default() };
        while self.events.first().is_some_and(|&(ms, _)| ms <= now) {
            let (_, event) = self.events.remove(0);
            if event.at.is_some() {
                mouse.at = event.at;
                mouse.moved = true;
            }
            mouse.click |= event.click;
            mouse.pressed |= event.pressed;
            mouse.down |= event.pressed;
            mouse.released |= event.released;
            if event.released {
                mouse.down = false;
            }
            mouse.wheel += event.wheel;
        }
        self.at = mouse.at;
        self.down = mouse.down;
        self.at.map(|_| mouse)
    }
}

/// 1920x1080 units fitted to the window, centred
#[derive(Clone)]
struct Canvas {
    painter: egui::Painter,
    origin: Pos2,
    k: f32,
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
}

impl Canvas {
    fn new(ctx: &egui::Context) -> Canvas {
        let screen = ctx.content_rect();
        let k = (screen.width() / 1920.0).min(screen.height() / 1080.0);
        let origin = Pos2::new(screen.center().x - 960.0 * k, screen.center().y - 540.0 * k);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("rem3d menus")));
        Canvas { painter, origin, k }
    }

    /// the same units on the topmost layer, over Zakuro's windows too (the pointer)
    fn on_top(ctx: &egui::Context) -> Canvas {
        let mut canvas = Canvas::new(ctx);
        canvas.painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("rem3d pointer")));
        canvas
    }

    /// the same canvas drawing w/ its opacity times this
    fn faded(&self, opacity: f32) -> Canvas {
        let mut canvas = self.clone();
        canvas.painter.multiply_opacity(opacity);
        canvas
    }

    /// w/ its corner at x, y, this large
    fn scaled(&self, x: f32, y: f32, scale: f32) -> Canvas {
        Canvas { painter: self.painter.clone(), origin: self.pos(x, y), k: self.k * scale }
    }

    /// draws nothing: to know how wide something is
    fn unseen(&self) -> Canvas {
        let mut canvas = self.clone();
        canvas.painter.set_invisible();
        canvas
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::new(self.origin.x + x * self.k, self.origin.y + y * self.k), egui::vec2(w * self.k, h * self.k))
    }

    fn pos(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.origin.x + x * self.k, self.origin.y + y * self.k)
    }

    /// a point of the window in 1080p units
    fn unit(&self, p: Pos2) -> Pos2 {
        Pos2::new((p.x - self.origin.x) / self.k, (p.y - self.origin.y) / self.k)
    }

    fn fill(&self, x: f32, y: f32, w: f32, h: f32, colour: Color32) {
        self.painter.rect_filled(self.rect(x, y, w, h), 0.0, colour);
    }

    /// see suited; w in 1080p units
    fn suited(&self, texture: &TextureHandle, across: f32, w: f32) -> egui::TextureId {
        suited(self.painter.ctx(), texture, across, w * self.k)
    }

    /// a part of a texture stretched to x, y, w, h
    fn part(&self, texture: &TextureHandle, [sx, sy, sw, sh]: [f32; 4], x: f32, y: f32, w: f32, h: f32, tint: Color32) {
        let [tw, th] = size(texture).map(|v| v as f32);
        let uv = Rect::from_min_max(Pos2::new(sx / tw, sy / th), Pos2::new((sx + sw) / tw, (sy + sh) / th));
        self.painter.image(self.suited(texture, sw, w), self.rect(x, y, w, h), uv, tint);
    }

    /// the mock's halo: a soft dark ring around a shape, for reading over the title art
    fn halo(&self, mut draw: impl FnMut(f32, f32, Color32)) {
        let colour = rgba(BLACK, 0.12);
        for radius in [2.0f32, 4.5, 7.0] {
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                draw(radius * angle.cos(), radius * angle.sin(), colour);
            }
        }
    }

    fn sprite_halo(&self, texture: &TextureHandle, part: [f32; 4], x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        self.halo(|dx, dy, colour| self.part(texture, part, x + dx, y + dy, w, h, colour));
        self.part(texture, part, x, y, w, h, Color32::from_white_alpha((opacity * 255.0) as u8));
    }

    /// a line in one of the game's fonts, its top at y; its width
    #[allow(clippy::too_many_arguments)]
    fn text(&self, font: &FontTex, text: &str, x: f32, y: f32, scale: f32, colour: Color32, align: Align, shadow: bool, halo: bool) -> f32 {
        let width = font.font.width(text) * scale;
        let left = match align {
            Align::Left => x,
            Align::Center => x - width / 2.0,
        };
        let line = font.font.line_height as f32;
        let texture = self.suited(&font.texture, 1.0, scale);
        let glyphs = |dx: f32, dy: f32, colour: Color32| {
            let mut pen = left;
            for c in text.chars() {
                let Some(g) = font.font.glyph(c) else { continue };
                let (gx, gy, gw) = (g.x as f32, g.y as f32, g.width as f32);
                let uv = Rect::from_min_max(
                    Pos2::new(gx / font.size[0], gy / font.size[1]),
                    Pos2::new((gx + gw) / font.size[0], (gy + line) / font.size[1]),
                );
                self.painter.image(texture, self.rect(pen + dx, y + dy, gw * scale, line * scale), uv, colour);
                pen += g.advance as f32 * scale;
            }
        };
        if halo {
            self.halo(&glyphs);
        }
        if shadow {
            glyphs(scale * 0.6, scale * 0.6, rgba(BLACK, 0.65));
        }
        glyphs(0.0, 0.0, colour);
        width
    }

    /// a menu entry, OpticalA at 4x centred in its row, with the halo
    fn entry(&self, font: &FontTex, text: &str, y: f32, h: f32) {
        self.text(font, text, 960.0, y + (h - 64.0) / 2.0 + 4.0, 4.0, rgba(WHITE, 1.0), Align::Center, true, true);
    }

    /// the game's list highlight: a translucent orange band with the outline bar's bracket caps
    fn hilite(&self, atlas: &TextureHandle, x: f32, y: f32, w: f32, h: f32) {
        let r = self.rect(x + 6.0, y + 3.0, w - 12.0, h - 6.0);
        let (top, bottom) = (rgba(ACCENT, 0.34), rgba(ACCENT, 0.22));
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(r.left_top(), top);
        mesh.colored_vertex(r.right_top(), top);
        mesh.colored_vertex(r.right_bottom(), bottom);
        mesh.colored_vertex(r.left_bottom(), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.painter.add(Shape::mesh(mesh));
        let cap = 10.0;
        let [sx, sy, sw, sh] = OUTLINE_BAR;
        let cw = (cap * h / sh).round();
        self.part(atlas, [sx, sy, cap, sh], x, y, cw, h, Color32::WHITE);
        self.part(atlas, [sx + sw - cap, sy, cap, sh], x + w - cw, y, cw, h, Color32::WHITE);
    }

    /// a rectangle's outline o outside x, y, w, h, t thick (handoff frame_quads)
    #[allow(clippy::too_many_arguments)]
    fn frame(&self, x: f32, y: f32, w: f32, h: f32, o: f32, t: f32, colour: Color32) {
        let (x0, y0, ww, hh) = (x - o - t / 2.0, y - o - t / 2.0, w + 2.0 * o + t, h + 2.0 * o + t);
        self.fill(x0, y0, ww, t, colour);
        self.fill(x0, y0 + hh - t, ww, t, colour);
        self.fill(x0, y0 + t, t, hh - 2.0 * t, colour);
        self.fill(x0 + ww - t, y0 + t, t, hh - 2.0 * t, colour);
    }

    /// handoff 1: the selection box, its layers outside in
    fn selbox(&self, x: f32, y: f32, w: f32, h: f32) {
        self.frame(x, y, w, h, 2.5 * PT, PT, rgba(PLATE, 0.55));
        for (o, a) in [(4.5, 0.10), (3.5, 0.18), (2.5, 0.30)] {
            self.frame(x, y, w, h, o * PT, PT, rgba(ACCENT, a));
        }
        self.frame(x, y, w, h, 1.5 * PT, 1.2 * PT, rgba(ACCENT_HI, 0.95));
        let (l, t, o) = ((7.0 * PT).min(w / 3.0), 2.0 * PT, 2.3 * PT);
        let (x0, y0, x1, y1) = (x - o - t / 2.0, y - o - t / 2.0, x + w + o + t / 2.0, y + h + o + t / 2.0);
        let colour = rgba(CORNER, 1.0);
        for (cx, cy, sx, sy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x0, y1, 1.0, -1.0), (x1, y1, -1.0, -1.0)] {
            self.fill(if sx > 0.0 { cx } else { cx - l }, if sy > 0.0 { cy } else { cy - t }, l, t, colour);
            self.fill(if sx > 0.0 { cx } else { cx - t }, if sy > 0.0 { cy } else { cy - l }, t, l, colour);
        }
    }

    /// handoff 1: the pointer, an 18-point triangle pointing up-left with its tip at x, y
    fn pointer(&self, x: f32, y: f32) {
        let s = 18.0 * PT;
        let corners = [(0.0, 0.0), (s * 0.3, s), (s, s * 0.3)];
        let (hi, lo) = (ACCENT_HI, scaled(ACCENT, 0.75));
        let shade = |px: f32, py: f32| {
            let t = ((px + py) / (2.0 * s)).clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|i| (hi[i] as f32 + (lo[i] as f32 - hi[i] as f32) * t).round() as u8);
            rgba(c, 1.0)
        };
        let mut mesh = egui::Mesh::default();
        for (px, py) in corners {
            mesh.colored_vertex(self.pos(x + px, y + py), shade(px, py));
        }
        mesh.add_triangle(0, 1, 2);
        self.painter.add(Shape::mesh(mesh));
        let outline: Vec<Pos2> = corners.iter().map(|&(px, py)| self.pos(x + px, y + py)).collect();
        self.painter.add(Shape::closed_line(outline, Stroke::new(3.0 * self.k, rgba(PLATE, 1.0))));
        let edge = vec![self.pos(x + s * 0.27, y + s * 0.78), self.pos(x + 4.0, y + 4.0), self.pos(x + s * 0.78, y + s * 0.27)];
        self.painter.add(Shape::line(edge, Stroke::new(2.0 * self.k, Color32::from_rgba_unmultiplied(255, 250, 235, 140))));
    }

    /// a trigger, LT or RT (mock 16, 5_new_glyphs): the LB / RB pill made taller, its top an arch
    /// and its bottom near square, so it never reads as a bumper; FACE to INK down its face
    fn trigger(&self, font: &FontTex, letter: &str, x: f32, y: f32, size: f32, scale: f32) -> f32 {
        let w = (size * 1.45).round().max(font.font.width(letter) * scale + size * 0.5);
        let (top, h) = (y + size * 0.02, size * 0.96);
        let (rt, rb) = ((size * 0.5).min(w / 2.0), size * 0.08);
        let mut outline = Vec::new();
        let arc = |outline: &mut Vec<(f32, f32)>, cx: f32, cy: f32, r: f32, from: f32, to: f32| {
            for i in 0..=8 {
                let a = (from + (to - from) * i as f32 / 8.0).to_radians();
                outline.push((cx + r * a.cos(), cy + r * a.sin()));
            }
        };
        // clockwise from the top left's arch: top left, top right, bottom right, bottom left
        arc(&mut outline, x + rt, top + rt, rt, 180.0, 270.0);
        arc(&mut outline, x + w - rt, top + rt, rt, 270.0, 360.0);
        arc(&mut outline, x + w - rb, top + h - rb, rb, 0.0, 90.0);
        arc(&mut outline, x + rb, top + h - rb, rb, 90.0, 180.0);
        let shade = |py: f32| {
            let t = ((py - top) / h).clamp(0.0, 1.0);
            rgba([0, 1, 2].map(|i| (FACE[i] as f32 + (INK[i] as f32 - FACE[i] as f32) * t).round() as u8), 1.0)
        };
        let mut mesh = egui::Mesh::default();
        let (cx, cy) = (x + w / 2.0, top + h / 2.0);
        mesh.colored_vertex(self.pos(cx, cy), shade(cy));
        for &(px, py) in &outline {
            mesh.colored_vertex(self.pos(px, py), shade(py));
        }
        let n = outline.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.painter.add(Shape::mesh(mesh));
        let points = outline.iter().map(|&(px, py)| self.pos(px, py)).collect();
        self.painter.add(Shape::closed_line(points, Stroke::new(2.0 * self.k, rgba(ACCENT_HI, 1.0))));
        self.text(font, letter, x + w / 2.0 + 1.0, y + (size - 16.0 * scale) / 2.0 + 1.0 + 2.5 * scale, scale, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
        w
    }

    /// handoff 6.2: a button's prompt, a 13-point disc with its letter in OpticalA (a pill for LB
    /// and the like), at any size at any size: a disc for a letter, a pill (LB, RB...) for longer names
    fn prompt_sized(&self, textures: &Textures, letter: &str, x: f32, y: f32, size: f32) -> f32 {
        self.prompt_font(textures, &textures.opt, letter, x, y, size)
    }

    fn prompt_font(&self, textures: &Textures, font: &FontTex, letter: &str, x: f32, y: f32, size: f32) -> f32 {
        let border = (size / 13.0).max(2.0);
        let scale = if size >= 36.0 { 2.0 } else { 1.5 };
        let look = labels::look(letter);
        if let Look::Sign(_) | Look::System = look {
            let r = size / 2.0;
            self.painter.circle(self.pos(x + r, y + r), (r - border / 2.0) * self.k, rgba(INK, 1.0), Stroke::new(border * self.k, rgba(ACCENT_HI, 1.0)));
            match look {
                // the shapes a little lighter than the other signs, as the letters look (mock 20)
                Look::Sign(sign) => self.sign(textures, sign, x + r, y + r, size / 13.0 * 1.12, rgba(if sign < 4 { [250, 184, 112] } else { ACCENT_HI }, 1.0)),
                _ => self.system_sign(letter, x + r, y + r, size / 39.0 * 1.05, rgba(ACCENT_HI, 1.0)),
            }
            return size;
        }
        if look == Look::Trigger {
            return self.trigger(font, letter, x, y, size, scale);
        }
        if look == Look::Pill {
            let w = (size * 1.45).max(font.font.width(letter) * scale + size * 0.5);
            let r = (size * 0.3 * self.k).round().clamp(0.0, 255.0) as u8;
            let rect = self.rect(x, y + size * 0.08, w, size * 0.84);
            self.painter.rect(rect, r, rgba(FACE, 1.0), Stroke::new(2.0 * self.k, rgba(ACCENT_HI, 1.0)), egui::StrokeKind::Inside);
            self.text(font, letter, x + w / 2.0 + 1.0, y + (size - 16.0 * scale) / 2.0 + 1.0, scale, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
            return w;
        }
        let r = size / 2.0;
        self.painter.circle(self.pos(x + r, y + r), (r - border / 2.0) * self.k, rgba(INK, 1.0), Stroke::new(border * self.k, rgba(ACCENT_HI, 1.0)));
        self.text(font, letter, x + r + 1.0, y + (size - 16.0 * scale) / 2.0 + scale, scale, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
        size
    }

    /// any prompt at the actions bar's size; its width
    fn prompt_any(&self, textures: &Textures, prompt: &Prompt, x: f32, y: f32) -> f32 {
        let size = 13.0 * PT;
        match prompt {
            Prompt::Button(letter) => self.prompt_sized(textures, letter, x, y, size),
            Prompt::Key(name) => self.keycap(&textures.eng, name, x, y),
            Prompt::Keys(names) => {
                let mut w = -PT;
                for name in names {
                    w += PT + self.keycap(&textures.eng, name, x + w + PT, y);
                }
                w
            }
            Prompt::Buttons(letters) => {
                let mut w = -PT;
                for letter in letters {
                    w += PT + self.prompt_sized(textures, letter, x + w + PT, y, size);
                }
                w
            }
            Prompt::DPadLeftRight => self.dpad(x, y, size, "leftright"),
            Prompt::DPadUpDown => self.dpad(x, y, size, "updown"),
            Prompt::DPad => self.dpad(x, y, size, ""),
        }
    }

    /// handoff 6.2: a key's prompt, a rounded key w/ an ACCENT_HI to ACCENT rim, a FACE to INK face
    /// and its name in the accent, 13 points high, at least as wide; its width
    fn keycap(&self, font: &FontTex, name: &str, x: f32, y: f32) -> f32 {
        self.keycap_sized(font, name, x, y, 13.0 * PT, 2.0)
    }

    /// a keycap at any size and text scale; its width
    fn keycap_sized(&self, font: &FontTex, name: &str, x: f32, y: f32, size: f32, scale: f32) -> f32 {
        let w = (font.font.width(name) * scale + 8.0 * PT).max(size);
        self.keycap_wide(font, name, x, y, w, size, scale);
        w
    }

    /// a keycap of a set width
    #[allow(clippy::too_many_arguments)]
    fn keycap_wide(&self, font: &FontTex, name: &str, x: f32, y: f32, w: f32, size: f32, scale: f32) {
        let rim = (size / 13.0).max(2.0);
        let radius = 3.0 * PT;
        // two tones for each gradient, top half and bottom half
        let half = |x: f32, y: f32, w: f32, h: f32, r: f32, top: [u8; 3], bottom: [u8; 3]| {
            let k = self.k;
            let r = (r * k).round().clamp(0.0, 255.0) as u8;
            let top_r = CornerRadius { nw: r, ne: r, sw: 0, se: 0 };
            let bottom_r = CornerRadius { nw: 0, ne: 0, sw: r, se: r };
            self.painter.rect_filled(self.rect(x, y, w, h / 2.0 + 0.5), top_r, rgba(top, 1.0));
            self.painter.rect_filled(self.rect(x, y + h / 2.0, w, h / 2.0), bottom_r, rgba(bottom, 1.0));
        };
        half(x, y, w, size, radius, ACCENT_HI, ACCENT);
        half(x + rim, y + rim, w - 2.0 * rim, size - 2.0 * rim, radius - rim, FACE, INK);
        self.text(font, name, x + w / 2.0, y + (size - 16.0 * scale) / 2.0 + 1.0, scale, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
    }

    /// handoff 2: the actions bar, bottom left
    fn actions(&self, textures: &Textures, actions: &[(Prompt, &str)]) {
        self.actions_at(textures, actions, 4.0 * PT, 1080.0 - 4.0 * PT - 18.0 * PT);
    }

    /// the actions bar w/ its top left corner at x, y
    fn actions_at(&self, textures: &Textures, actions: &[(Prompt, &str)], x: f32, y: f32) {
        let (h, pad, label_scale) = (18.0 * PT, 6.0 * PT, 2.5);
        let disc = 13.0 * PT;
        let key = |name: &str| (textures.eng.font.width(name) * 2.0 + 8.0 * PT).max(disc);
        let button = |letter: &str| match labels::look(letter) {
            Look::Trigger | Look::Pill => (disc * 1.45).max(textures.opt.font.width(letter) * 2.0 + disc * 0.5),
            _ => disc,
        };
        let width = |prompt: &Prompt| match prompt {
            Prompt::Button(letter) => button(letter),
            Prompt::Buttons(letters) => letters.iter().map(|letter| button(letter) + PT).sum::<f32>() - PT,
            Prompt::DPadLeftRight | Prompt::DPadUpDown | Prompt::DPad => disc,
            Prompt::Key(name) => key(name),
            Prompt::Keys(names) => names.iter().map(|name| key(name) + PT).sum::<f32>() - PT,
        };
        let mut w = pad;
        let mut parts = Vec::new();
        for (prompt, label) in actions {
            parts.push((prompt, *label, w));
            w += width(prompt) + 3.0 * PT + textures.eng.font.width(label) * label_scale + 9.0 * PT;
        }
        let w = w - 9.0 * PT + pad;
        self.fill(x, y, w, h, rgba(INK, 0.5));
        self.fill(x, y + h - PT, w, PT, rgba(ACCENT_HI, 1.0));
        for (prompt, label, at) in parts {
            let top = y + (h - PT - disc) / 2.0;
            let pw = self.prompt_any(textures, prompt, x + at, top);
            let top = y + (h - PT - 16.0 * label_scale) / 2.0 + 2.0;
            self.text(&textures.eng, label, x + at + pw + 3.0 * PT, top, label_scale, rgba(WHITE, 1.0), Align::Left, true, false);
        }
    }

    /// handoff 5: the scheme icon, the controller or the keyboard on a plate at the top right;
    /// fade for all of it, flash for the icon alone
    fn scheme_icon(&self, textures: &Textures, scheme: Scheme, fade: f32, flash: f32) {
        let (w, h) = (44.0 * PT, 30.0 * PT);
        let (x, y) = (1920.0 - 4.0 * PT - w, 4.0 * PT);
        self.fill(x, y, w, h, rgba(INK, 0.5 * fade));
        self.fill(x, y + h - PT, w, PT, rgba(ACCENT_HI, fade));
        let tint = Color32::from_white_alpha((fade * flash * 255.0).round() as u8);
        if scheme == Scheme::Controller && self.pad_icon(textures, zakuro::pad_kind(), x, y, tint) {
            return;
        }
        let icon = if scheme == Scheme::Controller { &textures.controller } else { &textures.keyboard };
        let cw = 32.0 * PT;
        let [iw, ih] = size(icon).map(|v| v as f32);
        self.part(icon, [0.0, 0.0, iw, ih], x + (w - cw) / 2.0, y + 3.0 * PT, cw, cw * ih / iw, tint);
    }

    /// a sprite three-sliced: its caps (cap source pixels) keep their shape, the middle stretches
    #[allow(clippy::too_many_arguments)]
    fn part3(&self, texture: &TextureHandle, [sx, sy, sw, sh]: [f32; 4], cap: f32, x: f32, y: f32, w: f32, h: f32) {
        let cw = (cap * h / sh).round();
        self.part(texture, [sx, sy, cap, sh], x, y, cw, h, Color32::WHITE);
        self.part(texture, [sx + cap, sy, sw - 2.0 * cap, sh], x + cw, y, w - 2.0 * cw, h, Color32::WHITE);
        self.part(texture, [sx + sw - cap, sy, cap, sh], x + w - cw, y, cw, h, Color32::WHITE);
    }

    /// the quit dialog (mock 6_quit qa, the options DEFAULT dialog's look): a dark panel w/ an
    /// ACCENT_HI underline, the grey header bar w/ QUIT in orange OpticalA, the question in
    /// Font_eng, the game's Yes / No buttons (orange the focused one, w/ the selection box)
    fn quit_dialog(&self, textures: &Textures, [title, question, yes, no]: &[String; 4], focus: Choice) {
        let [dx, dy, dw, dh] = DIALOG;
        self.fill(dx, dy, dw, dh, Color32::from_rgba_unmultiplied(6, 3, 1, (0.96f32 * 255.0) as u8));
        self.fill(dx, dy + dh - PT, dw, PT, rgba(ACCENT_HI, 1.0));
        self.part3(&textures.option, GREY_BUTTON, 8.0, dx, dy, dw, DIALOG_HEADER_H);
        self.text(&textures.opt, title, 960.0, dy + 16.0, 4.0, rgba(ACCENT, 1.0), Align::Center, true, false);
        self.text(&textures.eng, question, 960.0, dy + 140.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
        for (choice, [x, y, w, h]) in dialog_buttons() {
            let sprite = if choice == focus { ORANGE_BUTTON } else { GREY_BUTTON };
            self.part3(&textures.option, sprite, 8.0, x, y, w, h);
            let label = if choice == Choice::Yes { yes } else { no };
            self.text(&textures.eng, label, x + w / 2.0, y + (h - 48.0) / 2.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
            if choice == focus {
                self.selbox(x, y, w, h);
            }
        }
    }

    /// handoff 5: the scheme notice's message on a plate at the top left
    fn notice(&self, font: &FontTex, message: &str, fade: f32) {
        let scale = 2.5;
        let (w, h) = (font.font.width(message) * scale + 12.0 * PT, 15.0 * PT);
        let (x, y) = (4.0 * PT, 4.0 * PT);
        // Zakuro's frame rate display is in that corner too: it goes below meanwhile
        if self.painter.opacity() > 0.0 {
            zakuro::keep_clear(self.painter.ctx(), self.rect(x, y, w, h));
        }
        self.fill(x, y, w, h, rgba(INK, 0.5 * fade));
        self.fill(x, y + h - PT, w, PT, rgba(ACCENT_HI, fade));
        self.text(font, message, x + 6.0 * PT, y + (h - PT - 16.0 * scale) / 2.0 + 2.0, scale, rgba(WHITE, fade), Align::Left, fade > 0.5, false);
    }
}

// the scheme icon's controller (m7.js controllerSvg, a 100x72 drawing), drawn once into a texture
const CONTROLLER_W: usize = 400;
const CONTROLLER_H: usize = 288;

/// the controller drawing as an image, 4 units a pixel, 3x3 samples a pixel
fn controller_image() -> Image {
    let body = controller_outline();
    let (hi, lo, hole) = (ACCENT_HI, scaled(ACCENT, 0.7), [58u8, 24, 2]);
    let gradient = |t: f32| -> [f32; 4] {
        let t = t.clamp(0.0, 1.0);
        let c = |i: usize| hi[i] as f32 + (lo[i] as f32 - hi[i] as f32) * t;
        [c(0), c(1), c(2), 255.0]
    };
    let solid = |c: [u8; 3]| [c[0] as f32, c[1] as f32, c[2] as f32, 255.0];
    // what's at a point of the drawing, the last shape over it
    let sample = |x: f32, y: f32| -> [f32; 4] {
        let mut colour = [0.0; 4];
        let circle = |cx: f32, cy: f32, r: f32| (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
        let rect = |rx: f32, ry: f32, rw: f32, rh: f32| x >= rx && x <= rx + rw && y >= ry && y <= ry + rh;
        if inside(&body, x, y) {
            colour = gradient((y - 5.0) / 67.0);
        }
        if circle(50.0, 17.0, 4.2) {
            colour = solid(hole);
        }
        for (cx, cy) in [(26.0, 25.0), (60.0, 40.0)] {
            if circle(cx, cy, 7.0) {
                colour = solid(hole);
            }
            if circle(cx, cy, 4.0) {
                colour = gradient((y - (cy - 4.0)) / 8.0);
            }
        }
        if rect(34.0, 36.0, 12.0, 4.0) || rect(38.0, 32.0, 4.0, 12.0) {
            colour = solid(hole);
        }
        for (cx, cy) in [(74.0, 30.0), (74.0, 20.0), (69.0, 25.0), (79.0, 25.0)] {
            if circle(cx, cy, 3.2) {
                colour = solid(hole);
            }
        }
        for (cx, cy) in [(42.0, 25.0), (58.0, 25.0)] {
            if circle(cx, cy, 1.8) {
                colour = solid(hole);
            }
        }
        colour
    };
    raster(CONTROLLER_W, CONTROLLER_H, sample)
}

// the scheme icon's keyboard (handoff 6.1: a rounded body 1484 x 748 w/ 3 rows of 9 keys, then
// 2 keys, a space bar 686 wide and 2 keys, all cut out), a 100x72 drawing like the controller's
const KEYBOARD_W: usize = 400;
const KEYBOARD_H: usize = 288;

/// the keyboard drawing as an image, 4 units a pixel, 3x3 samples a pixel
fn keyboard_image() -> Image {
    let (hi, lo, hole) = (ACCENT_HI, scaled(ACCENT, 0.7), [58u8, 24, 2]);
    // the body, 100 x 50.4 centred in 72 high
    let (bw, bh) = (100.0f32, 100.0 * 748.0 / 1484.0);
    let (bx, by) = (0.0f32, (72.0 - bh) / 2.0);
    let radius = 6.0f32;
    let pad = 5.0f32;
    let pitch_x = (bw - 2.0 * pad) / 9.0;
    let pitch_y = (bh - 2.0 * pad) / 4.0;
    let gap = 2.0f32;
    let space = 100.0 * 686.0 / 1484.0;
    let sample = |x: f32, y: f32| -> [f32; 4] {
        // the rounded body
        let (cx, cy) = (x.clamp(bx + radius, bx + bw - radius), y.clamp(by + radius, by + bh - radius));
        if (x - cx).powi(2) + (y - cy).powi(2) > radius * radius || x < bx || x > bx + bw || y < by || y > by + bh {
            return [0.0; 4];
        }
        let (ix, iy) = (x - bx - pad, y - by - pad);
        let row = (iy / pitch_y).floor();
        let in_row = iy - row * pitch_y;
        let hole_here = if ix < 0.0 || iy < 0.0 || row > 3.0 || in_row > pitch_y - gap {
            false
        } else if row < 3.0 {
            let col = (ix / pitch_x).floor();
            col < 9.0 && ix - col * pitch_x < pitch_x - gap
        } else {
            // the bottom row: 2 keys, the space bar, 2 keys
            let side = (bw - 2.0 * pad - space) / 2.0;
            let key = side / 2.0;
            if ix < side {
                ix % key < key - gap
            } else if ix < side + space {
                ix - side < space - gap
            } else {
                let r = ix - side - space;
                r < side && r % key < key - gap
            }
        };
        if hole_here {
            return [hole[0] as f32, hole[1] as f32, hole[2] as f32, 255.0];
        }
        let t = ((y - by) / bh).clamp(0.0, 1.0);
        let c = |i: usize| hi[i] as f32 + (lo[i] as f32 - hi[i] as f32) * t;
        [c(0), c(1), c(2), 255.0]
    };
    raster(KEYBOARD_W, KEYBOARD_H, sample)
}

/// a 100-unit-wide drawing as a width x height image, 3x3 samples a pixel
fn raster(width: usize, height: usize, sample: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let unit = 100.0 / width as f32;
    let mut pixels = vec![0u8; width * height * 4];
    for py in 0..height {
        for px in 0..width {
            // premultiplied sums, then back
            let mut sum = [0.0f32; 4];
            for sy in 0..3 {
                for sx in 0..3 {
                    let c = sample((px as f32 + (sx as f32 + 0.5) / 3.0) * unit, (py as f32 + (sy as f32 + 0.5) / 3.0) * unit);
                    let a = c[3] / 255.0;
                    sum = [sum[0] + c[0] * a, sum[1] + c[1] * a, sum[2] + c[2] * a, sum[3] + a];
                }
            }
            let i = (py * width + px) * 4;
            if sum[3] > 0.0 {
                pixels[i..i + 4].copy_from_slice(&[
                    (sum[0] / sum[3]) as u8,
                    (sum[1] / sum[3]) as u8,
                    (sum[2] / sum[3]) as u8,
                    (sum[3] / 9.0 * 255.0).round() as u8,
                ]);
            }
        }
    }
    Image { width, height, pixels, big: None }
}

/// the controller's body, M22,8 L36,5 L64,5 L78,8 L86,12 C95,28 100,50 97,62 C94,71 84,72 78,64
/// L69,53 L31,53 L22,64 C16,72 6,71 3,62 C0,50 5,28 14,12 Z, its curves in short lines
fn controller_outline() -> Vec<(f32, f32)> {
    let mut points = vec![(22.0, 8.0), (36.0, 5.0), (64.0, 5.0), (78.0, 8.0), (86.0, 12.0)];
    let curve = |points: &mut Vec<(f32, f32)>, c1: (f32, f32), c2: (f32, f32), end: (f32, f32)| {
        let start = *points.last().unwrap();
        for i in 1..=16 {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            points.push((f(start.0, c1.0, c2.0, end.0), f(start.1, c1.1, c2.1, end.1)));
        }
    };
    curve(&mut points, (95.0, 28.0), (100.0, 50.0), (97.0, 62.0));
    curve(&mut points, (94.0, 71.0), (84.0, 72.0), (78.0, 64.0));
    points.extend([(69.0, 53.0), (31.0, 53.0), (22.0, 64.0)]);
    curve(&mut points, (16.0, 72.0), (6.0, 71.0), (3.0, 62.0));
    curve(&mut points, (0.0, 50.0), (5.0, 28.0), (14.0, 12.0));
    points
}

/// is a point inside a polygon, by the even-odd rule
fn inside(polygon: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut odd = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let ((xi, yi), (xj, yj)) = (polygon[i], polygon[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            odd = !odd;
        }
        j = i;
    }
    odd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_shows_keys_that_move_in_a_menu() {
        let bar = |keys: [&str; 4]| move_keys(keys.map(str::to_owned));
        let arrows = Prompt::Keys(["Up", "Left", "Down", "Right"].map(str::to_owned).to_vec());
        assert_eq!(bar(["W", "A", "S", "D"]), Prompt::Key("WASD".to_owned()));
        assert_eq!(bar(["Tab", "A", "S", "D"]), Prompt::Keys(["Tab", "A", "S", "D"].map(str::to_owned).to_vec()));
        for key in ["Enter", "Space", "Q", "E", NOT_SET] {
            assert_eq!(bar([key, "A", "S", "D"]), arrows, "{key}");
        }
    }

    #[test]
    fn the_notice_fades_in_shows_and_fades_out() {
        let ms = |ms: u64| notice_look(Duration::from_millis(ms));
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(ms(0).unwrap().0, 0.0), "fades in from nothing");
        assert!(near(ms(150).unwrap().0, 0.5), "half way at 0.15 s");
        assert!(near(ms(300).unwrap().0, 1.0));
        assert!(near(ms(2500).unwrap().0, 1.0), "shown till 2.5 s");
        assert!(near(ms(2750).unwrap().0, 0.5), "out over 0.5 s");
        assert_eq!(ms(3000), None, "gone at 3 s");
        assert!(near(ms(0).unwrap().1, 1.0) && near(ms(200).unwrap().1, 0.25), "the icon flashes 25-100 %, 2.5 times a second");
        assert!(near(ms(2100).unwrap().1, 1.0), "steady after 2 s");
    }

    fn at(x: f32, y: f32, moved: bool) -> Mouse {
        Mouse { at: Some(Pos2::new(x, y)), moved, ..Mouse::default() }
    }

    #[test]
    fn every_title_screen_has_the_same_rows() {
        // PRESS START, NEW GAME / CONTINUE (1 or 2 entries) and the list (2 or 3): one width,
        // one height, one first line, so switching screens moves no row and no selection box
        let screens = [(VIEW_PRESS_START, 1), (VIEW_NEW_GAME, 1), (VIEW_NEW_GAME, 2), (VIEW_LIST, 2), (VIEW_LIST, 3)];
        let all: Vec<Vec<[f32; 4]>> = screens.iter().map(|&(view, entries)| rows(view, entries)).collect();
        for (rows, &(_, entries)) in all.iter().zip(&screens) {
            assert_eq!(rows.len(), entries as usize);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(*row, all[4][i], "row {i} lines up w/ the list's");
            }
            // clear of the logo (its foot ~665) and the copyright line / actions bar (from 1014)
            assert!(rows[0][1] >= 690.0 && rows.last().map(|r| r[1] + r[3]).unwrap() <= 1000.0);
            assert!(copyright_place()[1] >= 1014.0 && copyright_place()[0] > 1000.0);
        }
        assert_eq!(rows(VIEW_PRESS_START, 1)[0], [510.0, 708.0, 900.0, ROW_H]);
        assert!(rows(0, 3).is_empty());
    }

    #[test]
    fn rows_hit_only_inside() {
        let list = rows(VIEW_LIST, 3);
        assert_eq!(list.len(), 3);
        // the list's rows: x 510..1410, y 708..788, 804..884, 900..980
        assert_eq!(row_at(&list, Pos2::new(960.0, 750.0)), Some(0));
        assert_eq!(row_at(&list, Pos2::new(515.0, 850.0)), Some(1));
        assert_eq!(row_at(&list, Pos2::new(1400.0, 979.0)), Some(2));
        // between rows, beside them, above and below
        assert_eq!(row_at(&list, Pos2::new(960.0, 795.0)), None);
        assert_eq!(row_at(&list, Pos2::new(500.0, 750.0)), None);
        assert_eq!(row_at(&list, Pos2::new(1420.0, 750.0)), None);
        assert_eq!(row_at(&list, Pos2::new(960.0, 700.0)), None);
        assert_eq!(row_at(&list, Pos2::new(960.0, 985.0)), None);
        // no CREDITS: two rows
        assert_eq!(rows(VIEW_LIST, 2).len(), 2);
        assert_eq!(rows(VIEW_NEW_GAME, 1).len(), 1);
        assert!(rows(0, 3).is_empty());
    }

    #[test]
    fn hover_moves_only_when_the_mouse_moved() {
        let list = rows(VIEW_LIST, 3);
        assert_eq!(requests(&list, VIEW_LIST, 0, at(960.0, 850.0, true)), (Some(1), None));
        // still: the controller keeps the cursor
        assert_eq!(requests(&list, VIEW_LIST, 0, at(960.0, 850.0, false)), (None, None));
        // already there
        assert_eq!(requests(&list, VIEW_LIST, 1, at(960.0, 850.0, true)), (None, None));
        // off the rows
        assert_eq!(requests(&list, VIEW_LIST, 0, at(960.0, 795.0, true)), (None, None));
        assert_eq!(requests(&list, VIEW_LIST, 0, Mouse { moved: true, ..Mouse::default() }), (None, None));
    }

    #[test]
    fn clicks() {
        let list = rows(VIEW_LIST, 3);
        let click = |x, y| Mouse { click: true, ..at(x, y, false) };
        assert_eq!(requests(&list, VIEW_LIST, 0, click(960.0, 940.0)), (None, Some((PRESS_CHOOSE, Some(2)))));
        assert_eq!(requests(&list, VIEW_LIST, 0, click(100.0, 100.0)), (None, None));
        let start = rows(VIEW_PRESS_START, 1);
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, click(515.0, 720.0)), (None, Some((PRESS_START, None))));
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, Mouse { moved: true, ..click(1405.0, 785.0) }), (None, Some((PRESS_START, None))));
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, click(960.0, 800.0)), (None, None));
    }

    #[test]
    fn pointer_everywhere_but_play() {
        let at = Some(Pos2::new(960.0, 540.0));
        // any screen, the mouse used last: the OS cursor hides, ours draws at the mouse
        assert_eq!(top_pointer(false, at, CursorIcon::Default, true), (true, at));
        // our menus already asked for none
        assert_eq!(top_pointer(false, at, CursorIcon::None, true), (true, at));
        // a key or the controller used last: neither shows
        assert_eq!(top_pointer(false, at, CursorIcon::Default, false), (true, None));
        // held for play: pointer.rs hides it, we draw none
        assert_eq!(top_pointer(true, at, CursorIcon::Default, true), (false, None));
        // outside the window: the OS's
        assert_eq!(top_pointer(false, None, CursorIcon::Default, true), (false, None));
        // a text field or a window's edge in Zakuro's windows: egui's cursor
        assert_eq!(top_pointer(false, at, CursorIcon::Text, true), (false, None));
        assert_eq!(top_pointer(false, at, CursorIcon::ResizeHorizontal, true), (false, None));
    }

    #[test]
    fn last_used() {
        let now = Instant::now();
        let mut last = LastUsed::default();
        assert!(!last.mouse);
        // hovering row 1 of the list, the cursor follows: still the mouse
        last.mouse(now, at(960.0, 850.0, true), Some((VIEW_LIST, 1)));
        assert!(last.mouse);
        last.changed(now, (VIEW_LIST, 0), (VIEW_LIST, 1));
        assert!(last.mouse);
        // the controller moves it elsewhere: hidden, a still mouse doesn't bring it back
        last.changed(now, (VIEW_LIST, 1), (VIEW_LIST, 2));
        assert!(!last.mouse);
        last.mouse(now, at(960.0, 850.0, false), None);
        assert!(!last.mouse);
        last.mouse(now, at(961.0, 850.0, true), None);
        assert!(last.mouse);
        // a click opens another menu: the mouse's; long after a click, the controller's
        last.mouse(now, Mouse { click: true, ..at(961.0, 850.0, false) }, Some((VIEW_LIST, 1)));
        last.changed(now + Duration::from_millis(500), (VIEW_LIST, 1), (VIEW_PRESS_START, 0));
        assert!(last.mouse);
        // the game putting the new menu's cursor where it starts isn't the controller
        last.changed(now + Duration::from_millis(520), (VIEW_PRESS_START, 0), (VIEW_PRESS_START, 1));
        assert!(last.mouse);
        last.changed(now + Duration::from_secs(5), (VIEW_PRESS_START, 0), (VIEW_NEW_GAME, 1));
        assert!(!last.mouse);
        last.mouse(now, at(900.0, 850.0, true), None);
        last.key();
        assert!(!last.mouse);
    }

    #[test]
    fn actions_follow_the_scheme() {
        let pad = actions(VIEW_NEW_GAME, Scheme::Controller);
        assert_eq!(pad, vec![(Prompt::Button("A"), "Select"), (Prompt::Button("B"), "Quit")]);
        assert_eq!(actions(VIEW_LIST, Scheme::Controller)[1], (Prompt::Button("B"), "Back"));
        assert_eq!(actions(VIEW_PRESS_START, Scheme::Controller), vec![(Prompt::Button("A"), "Start"), (Prompt::Button("B"), "Quit")]);
        // the keyboard: the menus' own keys, whatever the game's bindings, and the mouse's clicks
        let bar = actions(VIEW_PRESS_START, Scheme::Keyboard);
        assert_eq!(bar, vec![(keys(&["Enter", MOUSE_CLICK]), "Start"), (Prompt::Key("Esc".into()), "Quit")]);
        // the circle pad's keys move on the rows
        let labels = |bar: Vec<(Prompt, &'static str)>| bar.into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        assert_eq!(labels(actions(VIEW_NEW_GAME, Scheme::Keyboard)), ["Move", "Select", "Quit"]);
        assert_eq!(actions(VIEW_NEW_GAME, Scheme::Keyboard)[2].0, Prompt::Key("Esc".into()));
        assert_eq!(actions(VIEW_LIST, Scheme::Keyboard)[2].0, Prompt::Key("Esc".into()));
        assert_eq!(dialog_actions(Scheme::Keyboard)[2], (Prompt::Key("Esc".into()), "Back"));
        assert_eq!(labels(dialog_actions(Scheme::Controller)), ["Select", "Back"]);
    }

    #[test]
    fn keyboard_icon_has_keys_cut_out() {
        let image = keyboard_image();
        let alpha = |x: usize, y: usize| image.pixels[(y * image.width + x) * 4 + 3];
        let hole = |x: usize, y: usize| image.pixels[(y * image.width + x) * 4] == 58;
        // outside the body is clear, the body's edge solid, a key's middle a hole
        assert_eq!(alpha(200, 5), 0);
        assert_eq!(alpha(200, 280), 0);
        assert_eq!(alpha(200, 46), 255);
        assert!(hole(36, 88));
    }

    #[test]
    fn quit_dialog() {
        let now = Instant::now();
        let new = || QuitDialog::new(now);
        let mut dialog = new();
        assert_eq!(dialog.focus, Choice::No);
        // a mouse resting on Yes when it opens doesn't pick it
        assert_eq!(dialog.step(DialogInput { over: Some(Choice::Yes), ..DialogInput::default() }), (None, 0));
        assert_eq!(dialog.focus, Choice::No);
        // left / right, w/ the move sound when the focus moves
        assert_eq!(dialog.step(DialogInput { left: true, ..DialogInput::default() }), (None, SOUND_MOVE));
        assert_eq!(dialog.focus, Choice::Yes);
        assert_eq!(dialog.step(DialogInput { left: true, ..DialogInput::default() }), (None, 0));
        dialog.step(DialogInput { right: true, ..DialogInput::default() });
        assert_eq!(dialog.focus, Choice::No);
        // moving over Yes focuses it, confirm picks the focus
        dialog.step(DialogInput { moved: true, over: Some(Choice::Yes), ..DialogInput::default() });
        assert_eq!(dialog.focus, Choice::Yes);
        assert_eq!(dialog.step(DialogInput { confirm: true, ..DialogInput::default() }), (Some(Choice::Yes), SOUND_DECIDE));
        // cancel is No, a click picks what's under it, off the buttons nothing
        assert_eq!(new().step(DialogInput { cancel: true, left: true, ..DialogInput::default() }), (Some(Choice::No), SOUND_CANCEL));
        assert_eq!(new().step(DialogInput { click: true, over: Some(Choice::Yes), ..DialogInput::default() }), (Some(Choice::Yes), SOUND_DECIDE));
        assert_eq!(new().step(DialogInput { click: true, ..DialogInput::default() }), (None, 0));
        assert_eq!(new().step(DialogInput { confirm: true, ..DialogInput::default() }), (Some(Choice::No), SOUND_CANCEL));
        // it fades in, and once closing takes no input and fades out
        let mut closing = new();
        assert_eq!(closing.opacity(now), 0.0);
        assert_eq!(closing.opacity(now + Duration::from_millis(100)), 0.5);
        assert_eq!(closing.opacity(now + Duration::from_millis(300)), 1.0);
        closing.closing = Some((now + Duration::from_millis(300), Choice::No));
        assert_eq!(closing.step(DialogInput { confirm: true, ..DialogInput::default() }), (None, 0));
        assert_eq!(closing.opacity(now + Duration::from_millis(400)), 0.5);
        assert_eq!(closing.opacity(now + Duration::from_millis(600)), 0.0);
        // the buttons, as drawn
        assert_eq!(dialog_button_at(Pos2::new(740.0, 630.0)), Some(Choice::Yes));
        assert_eq!(dialog_button_at(Pos2::new(1180.0, 630.0)), Some(Choice::No));
        assert_eq!(dialog_button_at(Pos2::new(960.0, 630.0)), None);
        assert_eq!(dialog_button_at(Pos2::new(740.0, 500.0)), None);
    }

    #[test]
    fn script() {
        let mut script = MouseScript::parse("30000:start,100:move=960x850,0:click,200:pad_a,50:move=1x2, junk");
        assert_eq!(script.events.len(), 3);
        assert_eq!(script.events[0].0, 0);
        assert_eq!(script.events[2], (100, at(960.0, 850.0, true)));
        script.started -= Duration::from_millis(60);
        let first = script.due().unwrap();
        assert_eq!(first, Mouse { at: Some(Pos2::new(1.0, 2.0)), moved: true, click: true, ..Mouse::default() });
        assert_eq!(script.due().unwrap(), at(1.0, 2.0, false));
        assert!(MouseScript::parse("30000:start").due().is_none());
    }
}
