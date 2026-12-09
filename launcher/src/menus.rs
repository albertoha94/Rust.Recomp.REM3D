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
//! on a row chooses it (A; Start on PRESS START), a right click on a list's row goes back (B).
//! Nothing happens off the rows. The game does the moving and choosing: we leave the request in
//! a zakuro slot and overrides/menus.c presses the game's own pad bits for it. Over our menu the
//! OS cursor is hidden and the pointer drawn at the mouse instead, while the mouse was the last
//! thing used (a controller or key press hides it until the mouse moves again).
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
const VIEW_PRESS_START: u32 = 1;
const VIEW_NEW_GAME: u32 = 2;
const VIEW_LIST: u32 = 3;
// and what we ask of the game, taken by overrides/menus.c: view << 16 | press << 8 | row + 1
const SLOT_MOUSE_ROW: usize = 8;
const SLOT_MOUSE_PRESS: usize = 9;
const PRESS_CHOOSE: u32 = 1;
const PRESS_BACK: u32 = 2;
const PRESS_START: u32 = 3;
// B asked to quit (overrides/menus.c bumps it), and our quit dialog is open (we set it)
const SLOT_QUIT_ASK: usize = 4;
const SLOT_DIALOG_OPEN: usize = 10;

/// how long the title's menu stays drawn after the game last showed it (zakuro's menu pausing
/// the game hides it then)
const STALE: Duration = Duration::from_millis(500);
/// the scheme icon stays this long after the first press
const SCHEME_ICON_AFTER_INPUT: Duration = Duration::from_millis(2500);
/// the pointer and the hidden OS cursor only while the game shows the menu this lately (not
/// while zakuro's menu pauses it)
const POINTER_FRESH: Duration = Duration::from_millis(150);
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

// sprites in 30_menu's tex_000 (512x512): x, y, w, h
/// every menu row is this tall, rows this far apart, on all the title's menus
const ROW_H: f32 = 80.0;
const ROW_STEP: f32 = 96.0;
const PRESS_START_ROW: [f32; 4] = [960.0 - 420.0, 800.0, 840.0, ROW_H];
const OUTLINE_BAR: [f32; 4] = [208.0, 353.0, 100.0, 24.0];
const COPYRIGHT: [f32; 4] = [6.0, 383.0, 306.0, 12.0];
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
        // restart_txt_02 is the game's own quit question, whatever its label says
        quit: [text("quit")?, text("restart_txt_02")?, text("yes")?, text("no")?],
    })
}

/// a font's texture as white with its alpha, so a tint gives the text its colour
fn white(mut image: Image) -> Image {
    for pixel in image.pixels.chunks_exact_mut(4) {
        pixel[..3].fill(255);
    }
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
}

fn upload(ctx: &egui::Context, name: &str, image: &Image, options: TextureOptions) -> TextureHandle {
    ctx.load_texture(name, ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.pixels), options)
}

/// the title's menus, drawn while the game shows them
pub struct TitleMenu {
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
    scheme: Option<Scheme>,
    scheme_changed: Option<Instant>,
    /// the quit dialog while it's open, and the game's last ask for it
    dialog: Option<QuitDialog>,
    quit_ask: u32,
}

impl TitleMenu {
    pub fn new(assets: Assets) -> TitleMenu {
        TitleMenu {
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
            dialog: None,
            quit_ask: 0,
        }
    }

    /// draws the menu the game shows now, if it's one of ours
    pub fn paint(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        // the mouse, followed even while no menu of ours is up, so one sitting still where a menu
        // comes up doesn't count as moving there
        let mouse = self.mouse(ctx);
        let mark = zakuro::frontend_value(SLOT_TITLE_SHOWN);
        if mark != self.shown_mark {
            self.shown_mark = mark;
            self.shown_at = Some(now);
        }
        let view = zakuro::frontend_value(SLOT_TITLE_VIEW);
        let showing = mark != 0 && self.shown_at.is_some_and(|at| now - at < STALE) && view != 0;
        // a B on PRESS START or NEW GAME / CONTINUE asks to quit (overrides/menus.c): the dialog
        // opens on No, and the presses so far (the B that asked among them) are dropped; an ask
        // while our menu isn't up is let go
        let ask = zakuro::frontend_value(SLOT_QUIT_ASK);
        if ask != self.quit_ask {
            self.quit_ask = ask;
            if showing && self.dialog.is_none() && view != VIEW_LIST {
                self.dialog = Some(QuitDialog::new(now));
                zakuro::take_menu_presses();
                // the B that opened it sounds as B does in the title
                play(SOUND_CANCEL);
            }
        }
        if !showing {
            // back later (from the options, say), it carries on: the scheme icon only comes up once
            self.last = (0, 0);
            return;
        }
        let cursor = zakuro::frontend_value(SLOT_TITLE_CURSOR);
        let entries = zakuro::frontend_value(SLOT_TITLE_ENTRIES);
        let rows = rows(view, entries);
        if let Some(dialog) = &mut self.dialog {
            let presses = zakuro::take_menu_presses();
            let (space, backspace) = if ctx.egui_wants_keyboard_input() {
                (false, false)
            } else {
                ctx.input(|i| (i.key_pressed(egui::Key::Space), i.key_pressed(egui::Key::Backspace)))
            };
            let over = mouse.at.and_then(|at| dialog_button_at(at));
            let input = DialogInput {
                left: presses.left,
                right: presses.right,
                confirm: presses.a || presses.start || space,
                cancel: presses.b || backspace,
                moved: mouse.moved,
                over,
                click: mouse.click,
                rclick: mouse.rclick,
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
        zakuro::set_frontend_value(SLOT_DIALOG_OPEN, self.dialog.is_some() as u32);
        // the menu under the dialog takes no mouse
        let menu_mouse = if self.dialog.is_some() { Mouse { at: None, ..mouse } } else { mouse };
        let (hover, press) = requests(&rows, view, cursor, menu_mouse);
        if let Some(row) = hover {
            zakuro::set_frontend_value(SLOT_MOUSE_ROW, view << 16 | (row as u32 + 1));
        }
        if let Some((press, row)) = press {
            zakuro::set_frontend_value(SLOT_MOUSE_PRESS, view << 16 | press << 8 | row.map_or(0, |row| row as u32 + 1));
        }
        // Backspace is B here too (the handoff's backtrack): back on the list, quit on the others
        if self.dialog.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Backspace)) && !ctx.egui_wants_keyboard_input() {
            zakuro::set_frontend_value(SLOT_MOUSE_PRESS, view << 16 | PRESS_BACK << 8);
        }
        let target = hover.or(press.and_then(|(_, row)| row)).map(|row| (view, row as u32));
        self.last_used.mouse(now, mouse, target);
        if ctx.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))) {
            self.last_used.key();
        }
        let scheme = zakuro::input_scheme();
        if scheme == Scheme::Controller {
            self.last_used.key();
        }
        if self.scheme.is_some_and(|was| was != scheme) {
            self.scheme_changed = Some(now);
        }
        self.scheme = Some(scheme);
        if self.appeared.is_none() {
            self.appeared = Some(now);
        } else if self.last != (0, 0) && self.last != (view, cursor) {
            // a press moved the cursor or changed the menu
            self.first_input.get_or_insert(now);
            self.last_used.changed(now, self.last, (view, cursor));
        }
        self.last = (view, cursor);

        let assets = &self.assets;
        let textures = self.textures.get_or_insert_with(|| Textures {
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
        });

        let mut canvas = Canvas::new(ctx);
        // the copyright line, the game's sprite (it was on the touch screen)
        let (cw, ch) = (COPYRIGHT[2] * 3.2, COPYRIGHT[3] * 3.2);
        canvas.sprite_halo(&textures.atlas, COPYRIGHT, 960.0 - cw / 2.0, 1032.0, cw, ch, 0.9);
        let items: &[String] = match view {
            VIEW_PRESS_START => std::slice::from_ref(&assets.press_start),
            VIEW_NEW_GAME => &assets.new_game,
            _ => &assets.list,
        };
        if !rows.is_empty() {
            let [x, y, w, h] = rows[(cursor as usize).min(rows.len() - 1)];
            canvas.hilite(&textures.atlas, x, y, w, h);
            for (item, &[_, y, _, h]) in items.iter().zip(&rows) {
                canvas.entry(&textures.opt, item, y, h);
            }
            canvas.selbox(x, y, w, h);
        }
        // the quit dialog over the dimmed title (mock 6_quit qa)
        if let Some(dialog) = &self.dialog {
            // the dim and the dialog fade in and out together; the bar switches to the dialog's
            let opacity = dialog.opacity(now);
            canvas.painter.set_opacity(opacity);
            canvas.fill(0.0, 0.0, 1920.0, 1080.0, rgba(BLACK, DIALOG_DIM));
            canvas.quit_dialog(textures, &assets.quit, dialog.focus);
            canvas.painter.set_opacity(1.0);
            canvas.actions(textures, &dialog_actions(scheme));
        } else if !rows.is_empty() {
            canvas.actions(textures, &actions(view, scheme));
        }
        // the scheme icon, from the first frame until a moment after the first press; again w/
        // the notice when the scheme changes, flashing at first, then fading out
        let icon = if scheme == Scheme::Controller { &textures.controller } else { &textures.keyboard };
        match self.scheme_changed.map(|at| now - at).filter(|&since| since < NOTICE_SHOWN + NOTICE_FADE) {
            Some(since) => {
                let fade = if since > NOTICE_SHOWN { 1.0 - (since - NOTICE_SHOWN).as_secs_f32() / NOTICE_FADE.as_secs_f32() } else { 1.0 };
                // 25-100 %, 2.5 times a second
                let flash = if since < NOTICE_FLASH { 0.625 + 0.375 * (since.as_secs_f32() * 2.5 * std::f32::consts::TAU).cos() } else { 1.0 };
                canvas.scheme_icon(icon, fade, flash);
                canvas.notice(&textures.eng, NOTICE_TEXT, fade);
            }
            None if self.first_input.is_none_or(|at| now - at < SCHEME_ICON_AFTER_INPUT) => canvas.scheme_icon(icon, 1.0, 1.0),
            None => {}
        }
        // over our menu the only pointer is ours: the OS cursor hides, ours shows at the mouse
        // while it was used last; the OS cursor is back by itself when we stop hiding it (our
        // menu gone, the game paused under zakuro's menu, over zakuro's windows: mouse() has no
        // position there)
        if let Some(at) = mouse.at.filter(|_| self.shown_at.is_some_and(|at| now - at < POINTER_FRESH)) {
            ctx.set_cursor_icon(CursorIcon::None);
            if self.last_used.mouse {
                canvas.pointer(at.x, at.y);
            }
        }
    }

    /// the mouse this frame, in 1080p units: the window's, or a test run's
    fn mouse(&mut self, ctx: &egui::Context) -> Mouse {
        let canvas = Canvas::new(ctx);
        // over Zakuro's own windows the mouse is theirs
        let (at, click, rclick) = if ctx.egui_wants_pointer_input() {
            (None, false, false)
        } else {
            ctx.input(|i| {
                (i.pointer.latest_pos(), i.pointer.button_clicked(PointerButton::Primary), i.pointer.button_clicked(PointerButton::Secondary))
            })
        };
        let at = at.map(|p| canvas.unit(p));
        let mut mouse = Mouse { at, moved: at.is_some() && at != self.pointer, click, rclick };
        self.pointer = at;
        if let Some(scripted) = self.script.due() {
            if scripted.moved || scripted.click || scripted.rclick {
                zakuro::set_input_scheme(Scheme::Keyboard);
            }
            mouse = scripted;
        }
        mouse
    }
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
        if mouse.moved || mouse.click || mouse.rclick {
            self.at = Some(now);
        }
        if target.is_some() {
            self.target = target;
        }
    }

    fn key(&mut self) {
        self.mouse = false;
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
            self.mouse = false;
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
    rclick: bool,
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
    rclick: bool,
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

    /// takes a frame's input; the choice once one is made (B, right click: No) and the sounds to
    /// play (SOUND_*): the title's move, decide and cancel
    fn step(&mut self, input: DialogInput) -> (Option<Choice>, u32) {
        if self.closing.is_some() {
            return (None, 0);
        }
        if input.cancel || input.rclick {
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

/// the dialog's actions bar: Select and Back
fn dialog_actions(scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    [("A", "Select"), ("B", "Back")]
        .into_iter()
        .map(|(button, label)| {
            let prompt = match scheme {
                Scheme::Controller => Prompt::Button(button),
                Scheme::Keyboard => Prompt::Key(key_name(button)),
            };
            (prompt, label)
        })
        .collect()
}

/// a prompt on the actions bar: a controller button or a key
#[derive(Clone, Debug, PartialEq)]
enum Prompt {
    Button(&'static str),
    Key(String),
}

/// the actions bar of a view, for the scheme in use: B quits on PRESS START and NEW GAME /
/// CONTINUE, goes back on the list; keys are the ones zakuro has the console's buttons on
fn actions(view: u32, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    let (first, second) = match view {
        // A starts too there (zakuro_menu_input_mark flag 1), and A is on Enter
        VIEW_PRESS_START => (("A", "A", "Start"), ("B", "B", "Quit")),
        VIEW_NEW_GAME => (("A", "A", "Select"), ("B", "B", "Quit")),
        _ => (("A", "A", "Select"), ("B", "B", "Back")),
    };
    [first, second]
        .into_iter()
        .map(|(button, console, label)| {
            let prompt = match scheme {
                Scheme::Controller => Prompt::Button(button),
                Scheme::Keyboard => Prompt::Key(key_name(console)),
            };
            (prompt, label)
        })
        .collect()
}

/// the key a console button is on, as a keycap says it
fn key_name(button: &str) -> String {
    let name = zakuro::console_key_name(button).unwrap_or_else(|| button.to_owned());
    match name.as_str() {
        "Escape" => "Esc".to_owned(),
        "Backspace" => "Back".to_owned(),
        _ => name,
    }
}

/// the rows of a view, x y w h in 1080p units, as drawn
fn rows(view: u32, entries: u32) -> Vec<[f32; 4]> {
    let (count, y0, w) = match view {
        VIEW_PRESS_START => return vec![PRESS_START_ROW],
        VIEW_NEW_GAME => (2, 790.0, 760.0),
        VIEW_LIST => (3, 708.0, 900.0),
        _ => return Vec::new(),
    };
    let n = (entries as usize).clamp(1, count);
    (0..n).map(|i| [960.0 - w / 2.0, y0 + i as f32 * ROW_STEP, w, ROW_H]).collect()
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
    let press = if mouse.click {
        Some((PRESS_CHOOSE, Some(row)))
    } else if mouse.rclick && view == VIEW_LIST {
        // only on the list's rows: elsewhere B quits, and a right click shouldn't
        Some((PRESS_BACK, None))
    } else {
        None
    };
    (hover, press)
}

/// mouse events a test run makes by itself, read from REM3D_PRESS beside zakuro's presses:
/// "ms:move=XxY" (1080p units), "ms:click", "ms:rclick", joinable w/ + ("ms:move=960x840+click")
struct MouseScript {
    started: Instant,
    events: Vec<(u64, Mouse)>,
    at: Option<Pos2>,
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
                } else if part == "rclick" {
                    (event.rclick, any) = (true, true);
                }
            }
            if any {
                events.push((ms, event));
            }
        }
        events.sort_by_key(|&(ms, _)| ms);
        MouseScript { started: Instant::now(), events, at: None }
    }

    /// the scripted mouse this frame, once it has made a move; events come due once each
    fn due(&mut self) -> Option<Mouse> {
        if self.events.is_empty() && self.at.is_none() {
            return None;
        }
        let now = self.started.elapsed().as_millis() as u64;
        let mut mouse = Mouse { at: self.at, ..Mouse::default() };
        while self.events.first().is_some_and(|&(ms, _)| ms <= now) {
            let (_, event) = self.events.remove(0);
            if event.at.is_some() {
                mouse.at = event.at;
                mouse.moved = true;
            }
            mouse.click |= event.click;
            mouse.rclick |= event.rclick;
        }
        self.at = mouse.at;
        self.at.map(|_| mouse)
    }
}

/// 1920x1080 units fitted to the window, centred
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

    /// a part of a texture stretched to x, y, w, h
    fn part(&self, texture: &TextureHandle, [sx, sy, sw, sh]: [f32; 4], x: f32, y: f32, w: f32, h: f32, tint: Color32) {
        let [tw, th] = texture.size().map(|v| v as f32);
        let uv = Rect::from_min_max(Pos2::new(sx / tw, sy / th), Pos2::new((sx + sw) / tw, (sy + sh) / th));
        self.painter.image(texture.id(), self.rect(x, y, w, h), uv, tint);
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
        let glyphs = |dx: f32, dy: f32, colour: Color32| {
            let mut pen = left;
            for c in text.chars() {
                let Some(g) = font.font.glyph(c) else { continue };
                let (gx, gy, gw) = (g.x as f32, g.y as f32, g.width as f32);
                let uv = Rect::from_min_max(
                    Pos2::new(gx / font.size[0], gy / font.size[1]),
                    Pos2::new((gx + gw) / font.size[0], (gy + line) / font.size[1]),
                );
                self.painter.image(font.texture.id(), self.rect(pen + dx, y + dy, gw * scale, line * scale), uv, colour);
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

    /// handoff 6.2: a button's prompt, a 13-point disc with its letter in OpticalA
    fn prompt(&self, font: &FontTex, letter: &str, x: f32, y: f32) -> f32 {
        let size = 13.0 * PT;
        let border = (size / 13.0).max(2.0);
        let r = size / 2.0;
        self.painter.circle(self.pos(x + r, y + r), (r - border / 2.0) * self.k, rgba(INK, 1.0), Stroke::new(border * self.k, rgba(ACCENT_HI, 1.0)));
        self.text(font, letter, x + r + 1.0, y + (size - 32.0) / 2.0 + 2.0, 2.0, rgba(ACCENT_HI, 1.0), Align::Center, false, false);
        size
    }

    /// handoff 6.2: a key's prompt, a rounded key w/ an ACCENT_HI to ACCENT rim, a FACE to INK face
    /// and its name in the accent, 13 points high, at least as wide; its width
    fn keycap(&self, font: &FontTex, name: &str, x: f32, y: f32) -> f32 {
        let size = 13.0 * PT;
        let scale = 2.0;
        let w = (font.font.width(name) * scale + 8.0 * PT).max(size);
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
        w
    }

    /// handoff 2: the actions bar, bottom left
    fn actions(&self, textures: &Textures, actions: &[(Prompt, &str)]) {
        let (h, pad, label_scale) = (18.0 * PT, 6.0 * PT, 2.5);
        let disc = 13.0 * PT;
        let width = |prompt: &Prompt| match prompt {
            Prompt::Button(_) => disc,
            Prompt::Key(name) => (textures.eng.font.width(name) * 2.0 + 8.0 * PT).max(disc),
        };
        let mut w = pad;
        let mut parts = Vec::new();
        for (prompt, label) in actions {
            parts.push((prompt, *label, w));
            w += width(prompt) + 3.0 * PT + textures.eng.font.width(label) * label_scale + 9.0 * PT;
        }
        let w = w - 9.0 * PT + pad;
        let (x, y) = (4.0 * PT, 1080.0 - 4.0 * PT - h);
        self.fill(x, y, w, h, rgba(INK, 0.5));
        self.fill(x, y + h - PT, w, PT, rgba(ACCENT_HI, 1.0));
        for (prompt, label, at) in parts {
            let top = y + (h - PT - disc) / 2.0;
            let pw = match prompt {
                Prompt::Button(letter) => self.prompt(&textures.opt, letter, x + at, top),
                Prompt::Key(name) => self.keycap(&textures.eng, name, x + at, top),
            };
            let top = y + (h - PT - 16.0 * label_scale) / 2.0 + 2.0;
            self.text(&textures.eng, label, x + at + pw + 3.0 * PT, top, label_scale, rgba(WHITE, 1.0), Align::Left, true, false);
        }
    }

    /// handoff 5: the scheme icon, the controller or the keyboard on a plate at the top right;
    /// fade for all of it, flash for the icon alone
    fn scheme_icon(&self, icon: &TextureHandle, fade: f32, flash: f32) {
        let (w, h) = (44.0 * PT, 30.0 * PT);
        let (x, y) = (1920.0 - 4.0 * PT - w, 4.0 * PT);
        self.fill(x, y, w, h, rgba(INK, 0.5 * fade));
        self.fill(x, y + h - PT, w, PT, rgba(ACCENT_HI, fade));
        let cw = 32.0 * PT;
        let [iw, ih] = icon.size().map(|v| v as f32);
        let tint = Color32::from_white_alpha((fade * flash * 255.0).round() as u8);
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
    Image { width, height, pixels }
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

    fn at(x: f32, y: f32, moved: bool) -> Mouse {
        Mouse { at: Some(Pos2::new(x, y)), moved, ..Mouse::default() }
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
        let rclick = |x, y| Mouse { rclick: true, ..at(x, y, false) };
        assert_eq!(requests(&list, VIEW_LIST, 0, click(960.0, 940.0)), (None, Some((PRESS_CHOOSE, Some(2)))));
        assert_eq!(requests(&list, VIEW_LIST, 0, rclick(960.0, 940.0)), (None, Some((PRESS_BACK, None))));
        // on NEW GAME / CONTINUE B quits: a right click does nothing there
        let new_game = rows(VIEW_NEW_GAME, 2);
        assert_eq!(requests(&new_game, VIEW_NEW_GAME, 0, rclick(960.0, 830.0)), (None, None));
        assert_eq!(requests(&list, VIEW_LIST, 0, click(100.0, 100.0)), (None, None));
        assert_eq!(requests(&list, VIEW_LIST, 0, rclick(100.0, 100.0)), (None, None));
        let start = rows(VIEW_PRESS_START, 1);
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, click(545.0, 810.0)), (None, Some((PRESS_START, None))));
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, Mouse { moved: true, ..click(1375.0, 870.0) }), (None, Some((PRESS_START, None))));
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, rclick(960.0, 840.0)), (None, None));
        assert_eq!(requests(&start, VIEW_PRESS_START, 0, click(960.0, 700.0)), (None, None));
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
        // w/o zakuro running there are no bindings: the console's names stand in
        let keys = actions(VIEW_PRESS_START, Scheme::Keyboard);
        assert!(matches!(&keys[0].0, Prompt::Key(_)));
        assert_eq!(keys[1].1, "Quit");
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
        // cancel and right click are No, a click picks what's under it, off the buttons nothing
        assert_eq!(new().step(DialogInput { cancel: true, left: true, ..DialogInput::default() }), (Some(Choice::No), SOUND_CANCEL));
        assert_eq!(new().step(DialogInput { rclick: true, ..DialogInput::default() }), (Some(Choice::No), SOUND_CANCEL));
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
        let mut script = MouseScript::parse("30000:start,100:move=960x850,0:rclick,200:pad_a,50:move=1x2+click, junk");
        assert_eq!(script.events.len(), 3);
        assert_eq!(script.events[0].0, 0);
        assert_eq!(script.events[2], (100, at(960.0, 850.0, true)));
        script.started -= Duration::from_millis(60);
        let first = script.due().unwrap();
        assert_eq!(first, Mouse { at: Some(Pos2::new(1.0, 2.0)), moved: true, click: true, rclick: true });
        assert_eq!(script.due().unwrap(), at(1.0, 2.0, false));
        assert!(MouseScript::parse("30000:start").due().is_none());
    }
}
