//! The mission pauses when the window loses focus or the controller in use is unplugged (the user,
//! 2026-12-22; docs/DESIGN-CONTROLS.md, "Pause when the window loses focus"): always on, the game's
//! own pause (the 3DS Start, as Esc gives it), so its PAUSED list, sounds and our bar come as ever.
//!
//! The ask never gets lost nor doubled (RE4's lesson): Start is pressed while the game is in play
//! (overrides/focus_pause.c, SLOT_PAUSE_STATE 2), then the ask waits RETRY frames for the pause to
//! come; the game may refuse it a moment (a grab, a hit) and is asked again. It waits thru start
//! pages, fades and scenes (1), ends once the pause is up (3) and is dropped when there is no
//! mission to pause any more (0: results, time up, death, the hub). An ask made while away still
//! pauses after the window is back. The window coming back leaves the game paused; zakuro makes
//! the click that brings it and what was held meanwhile count only once let go.
//!
//! zakuro tells whether the window is away (window_away: a background test run's only from its
//! script's "unfocus") and the controller in use unplugged (take_pad_lost: the script's "unplug").
//! REM3D_FOCUS_PAUSE=0 turns it off (tests); REM3D_PAUSE_LOG=<file> logs the asks.

use std::io::Write;
use std::sync::Mutex;

/// overrides/focus_pause.c, each game frame: where the game is
pub const SLOT_PAUSE_STATE: usize = 88;
const NONE: u32 = 0;
const IN_PLAY: u32 = 2;
const PAUSED: u32 = 3;

/// the console's Start, zakuro's PadState bit
const HID_START: u32 = 8;
/// emulated frames Start is held (3 of the game's at 30 fps), and how long the ask then waits for
/// the pause before pressing again (the pause shows within a few frames; a second press before it
/// would close it)
const PRESS: u32 = 6;
const RETRY: u32 = 45;

#[derive(Debug, Default)]
struct Focus {
    ask: bool,
    away: bool,
    press: u32,
    wait: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Away,
    Unplugged,
}

impl Focus {
    /// one emulated frame: the buttons to add, and what started or ended an ask (for the log)
    fn frame(&mut self, away: bool, unplugged: bool, state: u32) -> (u32, Option<&'static str>) {
        let gone = away && !self.away;
        self.away = away;
        let mut note = None;
        let why = if gone { Some(Why::Away) } else if unplugged { Some(Why::Unplugged) } else { None };
        if let Some(why) = why {
            if !self.ask && state != NONE && state != PAUSED {
                self.ask = true;
                note = Some(if why == Why::Away { "ask: the window lost focus" } else { "ask: the controller in use was unplugged" });
            }
        }
        if self.ask && (state == NONE || state == PAUSED) {
            note = Some(if state == PAUSED { "done: the pause is up" } else { "dropped: no mission to pause" });
            *self = Focus { away: self.away, ..Focus::default() };
        }
        if self.ask && state == IN_PLAY && self.press == 0 && self.wait == 0 {
            self.press = PRESS;
            note = note.or(Some("Start"));
        }
        if self.press > 0 {
            self.press -= 1;
            if self.press == 0 {
                self.wait = RETRY;
            }
            return (HID_START, note);
        }
        self.wait = self.wait.saturating_sub(1);
        (0, note)
    }
}

static FOCUS: Mutex<Option<Focus>> = Mutex::new(None);

/// each emulated frame (pad.rs, zakuro's layer): Start for the game while an ask presses it
pub fn buttons() -> u32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let lost = zakuro::take_pad_lost();
    if !*ON.get_or_init(|| std::env::var("REM3D_FOCUS_PAUSE").map_or(true, |value| value != "0")) {
        return 0;
    }
    let state = zakuro::frontend_value(SLOT_PAUSE_STATE);
    let mut focus = FOCUS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (buttons, note) = focus.get_or_insert_with(Focus::default).frame(zakuro::window_away(), lost, state);
    if let Some(note) = note {
        log(note, state);
    }
    buttons
}

fn log(note: &str, state: u32) {
    static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);
    static OPENED: std::sync::Once = std::sync::Once::new();
    OPENED.call_once(|| {
        if let Some(path) = std::env::var_os("REM3D_PAUSE_LOG").filter(|path| !path.is_empty()) {
            // overrides/focus_pause.c writes the same file's game side: ours goes beside it
            let mut path = std::path::PathBuf::from(path);
            path.set_extension("launcher.log");
            *FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = std::fs::File::create(path).ok();
        }
    });
    if let Some(file) = FILE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_mut() {
        let _ = writeln!(file, "{:.3} {note} (state {state})", since_start());
    }
}

fn since_start() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(focus: &mut Focus, away: bool, state: u32, frames: u32) -> Vec<u32> {
        (0..frames).map(|_| focus.frame(away, false, state).0).collect()
    }

    fn starts(frames: &[u32]) -> usize {
        frames.windows(2).filter(|pair| pair[0] == 0 && pair[1] == HID_START).count() + (frames.first() == Some(&HID_START)) as usize
    }

    #[test]
    fn in_play_one_start_then_done() {
        let mut f = Focus::default();
        let out = run(&mut f, true, IN_PLAY, 20);
        assert_eq!(starts(&out), 1);
        assert_eq!(out.iter().filter(|&&b| b == HID_START).count(), PRESS as usize);
        assert_eq!(run(&mut f, true, PAUSED, 3), [0; 3]);
        assert!(!f.ask);
        // back in play still away: no new ask (it's one loss)
        assert_eq!(starts(&run(&mut f, true, IN_PLAY, 100)), 0);
    }

    #[test]
    fn refused_is_asked_again_after_retry() {
        let mut f = Focus::default();
        let out = run(&mut f, true, IN_PLAY, PRESS + RETRY + 2);
        assert_eq!(starts(&out), 2, "pressed again after waiting");
    }

    #[test]
    fn start_pages_wait_and_nothing_where_no_mission() {
        let mut f = Focus::default();
        assert_eq!(run(&mut f, true, 1, 30), vec![0; 30], "pages: waits");
        assert_eq!(starts(&run(&mut f, false, IN_PLAY, 10)), 1, "pauses at play, the window back or not");
        let mut f = Focus::default();
        assert_eq!(run(&mut f, true, NONE, 30), vec![0; 30]);
        assert_eq!(run(&mut f, true, IN_PLAY, 30), vec![0; 30], "lost in the hub: no ask later");
        let mut f = Focus::default();
        assert_eq!(run(&mut f, true, PAUSED, 5), vec![0; 5], "already paused: nothing");
        assert_eq!(run(&mut f, true, IN_PLAY, 30), vec![0; 30]);
        // an ask waiting thru pages, then the mission ends: dropped
        let mut f = Focus::default();
        run(&mut f, true, 1, 5);
        run(&mut f, true, NONE, 1);
        assert_eq!(run(&mut f, true, IN_PLAY, 30), vec![0; 30]);
    }

    #[test]
    fn unplugged_asks_too() {
        let mut f = Focus::default();
        assert_eq!(f.frame(false, true, IN_PLAY).0, HID_START);
    }
}
