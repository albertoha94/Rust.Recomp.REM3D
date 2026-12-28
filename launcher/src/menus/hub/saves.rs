//! What the save says and asks, everywhere but CHARACTER SELECT's "Saving..." and "Saved."
//! (person.rs) (approved mock: screenshots/mock/m7/21_loading.html; docs/DESIGN-LOADING.md): one
//! window in the middle, over the screen it came up on, dimmed, or over the plain dark backdrop
//! where the game is black. overrides/loading.c says what shows and gives the answers to the game,
//! which goes on running it all: a failed save is tried again as ever.
//!
//! From one message to the next the window stays and only the words change. While the game acts on
//! an answer the last words stay, without the buttons' bar, till the next message is there.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use zakuro::egui::{Pos2, TextureHandle};
use zakuro::Scheme;

use super::super::screens::Fade;
use super::super::{rgba, Canvas, Mouse, Prompt, Textures, BLACK, VIEW_LIST};
use super::draw::{self, Layout};
use super::person::one_line;
use super::{loading, low, smooth};

/// what shows, 0 none, and our answers (overrides/loading.c, SAVE_*)
const SLOT_SAVE: usize = 97;
pub(super) const SLOT_ASK: usize = 98;
const PRESSED: u32 = 1 << 8;

/// the old words go this long, then the new ones come
const WORDS: Duration = Duration::from_millis(100);
/// the window's height follows theirs
const RESIZE: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Message {
    number: u32,
    /// a question: whether Yes is focused
    yes: Option<bool>,
    /// the game works: it goes by itself
    working: bool,
    /// answered, and whether another follows
    going: bool,
    more: bool,
    /// a screen is under it, else black
    over: bool,
}

impl Message {
    fn unpack(slot: u32) -> Option<Message> {
        let bit = |n: u32| slot >> n & 1 != 0;
        let number = slot & 0xFFFF;
        (number != 0).then(|| Message { number, yes: bit(16).then_some(bit(17)), working: bit(18), going: bit(19), more: bit(20), over: bit(21) })
    }

    /// it takes an answer
    fn waits(&self) -> bool {
        !self.working && !self.going
    }

    fn bar(&self) -> Bar {
        match self.yes {
            _ if !self.waits() => Bar::None,
            Some(_) => Bar::Question,
            None => Bar::Ok,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bar {
    None,
    Ok,
    Question,
}

/// a message's lines. The game's, but where they speak of the 3DS
pub(super) fn words(messages: &HashMap<String, String>, number: u32) -> Vec<String> {
    let game = |label: &str| messages.get(label).map_or_else(|| vec![label.to_owned()], |text| text.lines().map(|line| line.trim().to_owned()).collect());
    match number {
        0x166 | 0x16D | 0x174 => vec!["Saving...".to_owned()],
        0x167 => vec!["Failed to save game.".to_owned(), "Check that the disk isn't full.".to_owned()],
        // NEW GAME over a save
        0x2A5 => game("TITLE_12"),
        _ => game(&format!("save_txt_{:02}", number.saturating_sub(0x162))),
    }
}

/// the strengths of the last words and of the new ones this long after they changed
fn change(since: Duration) -> [f32; 2] {
    let part = |from: Duration| (since.saturating_sub(from).as_secs_f32() / WORDS.as_secs_f32()).min(1.0);
    [1.0 - smooth(part(Duration::ZERO)), smooth(part(WORDS))]
}

/// what the mouse asks for: the slot's value
fn request(message: &Message, over: Option<bool>, mouse: &Mouse) -> Option<u32> {
    if !message.waits() {
        return None;
    }
    let Some(yes) = message.yes else { return mouse.click.then_some(PRESSED) };
    let to = over?;
    if mouse.click {
        Some(1 + to as u32 | PRESSED)
    } else {
        (mouse.moved && to != yes).then_some(1 + to as u32)
    }
}

pub(super) struct Saves {
    answers: [String; 2],
    fade: Fade,
    /// what shows, held while it goes, w/ its lines, and since when
    shows: Option<(Message, Vec<String>, Instant)>,
    /// what showed before it in the same window
    last: Option<(Message, Vec<String>)>,
    /// over a screen, as when it came up
    over: bool,
    bar: Fade,
    bar_of: Bar,
}

impl Saves {
    pub(super) fn new(messages: &HashMap<String, String>) -> Saves {
        let answers = ["yes", "no"].map(|label| one_line(messages, label));
        Saves { answers, fade: Fade::default(), shows: None, last: None, over: false, bar: Fade::default(), bar_of: Bar::None }
    }

    /// whether there is anything to draw
    pub(super) fn update(&mut self, now: Instant, messages: &HashMap<String, String>, canvas: &Canvas, mouse: Mouse) -> bool {
        self.follow(now, Message::unpack(zakuro::frontend_value(SLOT_SAVE)), messages);
        let up = self.fade.opacity(now) > 0.0;
        if let (true, Some((message, lines, _))) = (up, &self.shows) {
            let (layout, own) = Layout::new(canvas);
            let at = mouse.at.map(|at| own.unit(canvas.pos(at.x, at.y)));
            let over = at.and_then(|at| answer_at(&layout, lines.len(), at));
            if let Some(ask) = request(message, over, &mouse) {
                zakuro::set_frontend_value(SLOT_ASK, ask);
            }
        }
        up
    }

    fn follow(&mut self, now: Instant, message: Option<Message>, messages: &HashMap<String, String>) {
        // one that goes w/o another after it goes as soon as it's answered
        let on = message.is_some_and(|message| !message.going || message.more);
        if let Some(message) = message {
            let gone = self.fade.opacity(now) == 0.0;
            match &mut self.shows {
                Some((shown, ..)) if shown.number == message.number && !(gone && on) => *shown = message,
                _ if on => {
                    if gone {
                        self.over = message.over;
                    }
                    self.last = self.shows.take().filter(|_| !gone).map(|(message, lines, _)| (message, lines));
                    self.shows = Some((message, words(messages, message.number), now));
                }
                _ => {}
            }
        }
        self.fade.set(now, on);
        let bar = message.map_or(Bar::None, |message| message.bar());
        self.bar.set(now, bar != Bar::None);
        if bar != Bar::None {
            self.bar_of = bar;
        }
    }

    pub(super) fn paint(&self, canvas: &Canvas, textures: &Textures, wireframe: Option<&TextureHandle>, now: Instant, scheme: Scheme) {
        let Some((message, lines, since)) = self.shows.as_ref().filter(|_| self.fade.opacity(now) > 0.0) else { return };
        let (layout, own) = Layout::new(canvas);
        let own = own.faded(smooth(self.fade.opacity(now)));
        if self.over {
            own.painter.rect_filled(own.painter.ctx().content_rect(), 0.0, rgba(BLACK, 0.62));
        } else {
            loading::ground(&own, wireframe, None, [0.75, 0.55, 0.5]);
        }
        let passed = now.saturating_duration_since(*since);
        let height = |message: &Message, lines: &[String]| draw::message_place(&layout, lines.len(), message.yes.is_some())[3];
        let (to, [old, new]) = (height(message, lines), if self.last.is_some() { change(passed) } else { [0.0, 1.0] });
        let from = self.last.as_ref().map_or(to, |(message, lines)| height(message, lines));
        let t = smooth((passed.as_secs_f32() / RESIZE.as_secs_f32()).min(1.0));
        draw::window(&own, &layout, from + (to - from) * t);
        let layers = self.last.iter().map(|(message, lines)| (message, lines, old)).chain([(message, lines, new)]);
        for (message, lines, opacity) in layers.filter(|&(.., opacity)| opacity > 0.0) {
            let own = own.faded(opacity);
            draw::message_text(&own, &layout, textures, lines, message.yes.is_some());
            if let Some(yes) = message.yes {
                draw::answers(&own, &layout, textures, lines.len(), [0, 1].map(|i| self.answers[i].as_str()), yes);
            }
        }
        let bar = own.faded(self.bar.opacity(now) * new);
        low(&bar, &layout).actions(textures, &actions(self.bar_of, scheme));
    }
}

fn actions(bar: Bar, scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    match bar {
        Bar::Question => super::super::actions(VIEW_LIST, scheme),
        _ => ok(scheme),
    }
}

/// a notice's bar
pub(super) fn ok(scheme: Scheme) -> Vec<(Prompt, &'static str)> {
    // Move (the keyboard's), Select, Back
    let mut actions = super::super::actions(VIEW_LIST, scheme);
    vec![(actions.swap_remove(actions.len() - 2).0, "OK")]
}

/// Yes or No under the mouse
fn answer_at(layout: &Layout, lines: usize, at: Pos2) -> Option<bool> {
    let inside = |[x, y, w, h]: [f32; 4]| at.x >= x && at.x < x + w && at.y >= y && at.y < y + h;
    // Yes is the first
    draw::question_buttons(layout, lines).into_iter().position(inside).map(|i| i == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASKS: u32 = 1 << 16;
    const YES: u32 = 1 << 17;
    const WORKING: u32 = 1 << 18;
    const GOING: u32 = 1 << 19;
    const MORE: u32 = 1 << 20;

    fn saves() -> (Saves, HashMap<String, String>) {
        let messages = [("save_txt_06", "Overwrite save data?"), ("save_txt_02", "Are you sure you want to\r\ncontinue without saving?"), ("save_txt_14", "Saved."), ("yes", "Yes"), ("no", "No")];
        let messages = messages.map(|(label, text)| (label.to_owned(), text.to_owned())).into();
        (Saves::new(&messages), messages)
    }

    #[test]
    fn saving_then_saved_keeps_the_window() {
        let (mut saves, messages) = saves();
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        saves.follow(t, Message::unpack(0x166 | WORKING), &messages);
        assert_eq!(saves.bar_of, Bar::None, "no bar while it works");
        saves.follow(ms(300), Message::unpack(0x170), &messages);
        assert_eq!((saves.fade.opacity(ms(400)), saves.bar_of), (1.0, Bar::Ok));
        assert_eq!(saves.last.as_ref().map(|(_, lines)| lines[0].as_str()), Some("Saving..."));
        assert_eq!(saves.shows.as_ref().map(|(_, lines, _)| lines[0].as_str()), Some("Saved."));
        // the game closes it: gone 0.2 s later, whatever the slot still says
        saves.follow(ms(1500), Message::unpack(0x170 | GOING), &messages);
        saves.follow(ms(1700), Message::unpack(0x170 | GOING), &messages);
        assert_eq!(saves.fade.opacity(ms(1700)), 0.0);
        // and the next save's comes as new, without the last one's words
        saves.follow(ms(3000), Message::unpack(0x166 | WORKING), &messages);
        assert!(saves.last.is_none());
    }

    #[test]
    fn a_question_answered_stays_till_the_next_message() {
        let (mut saves, messages) = saves();
        let t = Instant::now();
        let ms = |n: u64| t + Duration::from_millis(n);
        saves.follow(t, Message::unpack(0x168 | ASKS), &messages);
        assert_eq!(saves.shows.as_ref().map(|(message, ..)| message.yes), Some(Some(false)), "on No");
        saves.follow(ms(500), Message::unpack(0x168 | ASKS | GOING | MORE), &messages);
        assert_eq!(saves.fade.opacity(ms(900)), 1.0);
        saves.follow(ms(1000), Message::unpack(0x164 | ASKS), &messages);
        assert_eq!(saves.shows.as_ref().map(|(_, lines, _)| lines.len()), Some(2));
        assert_eq!(saves.fade.opacity(ms(1001)), 1.0);
    }

    #[test]
    fn the_mouse_answers_only_what_waits() {
        let click = Mouse { click: true, ..Mouse::default() };
        let moved = Mouse { moved: true, ..Mouse::default() };
        let message = |slot: u32| Message::unpack(slot).expect("a message");
        assert_eq!(request(&message(0x170), None, &click), Some(PRESSED), "anywhere");
        assert_eq!(request(&message(0x166 | WORKING), None, &click), None);
        assert_eq!(request(&message(0x170 | GOING), None, &click), None);
        assert_eq!(request(&message(0x168 | ASKS), None, &click), None, "beside the buttons");
        assert_eq!(request(&message(0x168 | ASKS), Some(true), &click), Some(2 | PRESSED));
        assert_eq!(request(&message(0x168 | ASKS), Some(true), &moved), Some(2));
        assert_eq!(request(&message(0x168 | ASKS | YES), Some(true), &moved), None, "it's there");
    }

    #[test]
    fn the_words_change_one_after_the_other() {
        assert_eq!(change(Duration::ZERO), [1.0, 0.0]);
        assert_eq!(change(WORDS), [0.0, 0.0]);
        assert_eq!(change(WORDS * 2), [0.0, 1.0]);
    }

    /// every text the C side lets thru is in the game's file, and fits the window
    #[test]
    fn the_games_texts() {
        let Some(romfs) = crate::assets::romfs() else { return };
        let Ok(messages) = crate::assets::messages(&romfs.join("msg_merce/MER_MSG_eng.gmd")) else { return };
        let Ok(font) = crate::assets::Font::read(&romfs.join("id_merce/00_font/Font_eng.gfd")) else { return };
        for number in [0x163, 0x164, 0x165, 0x166, 0x167, 0x168, 0x169, 0x16D, 0x16E, 0x16F, 0x170, 0x171, 0x172, 0x173, 0x174, 0x2A5] {
            for line in words(&messages, number) {
                assert!(!line.contains("save_txt") && !line.contains("TITLE") && !line.contains("Card") && !line.contains("Invalid"), "{number:X}: {line}");
                assert!(font.width(&line) * 3.0 <= 1060.0, "{number:X}: {line}");
            }
        }
        assert_eq!(words(&messages, 0x2A5)[0], "Do you want to delete save data and");
    }
}
