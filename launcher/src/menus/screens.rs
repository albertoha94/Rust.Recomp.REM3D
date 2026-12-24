//! Screens that fade in when they show and out when they go (handoff: 0.2 s, as its panels),
//! crossfading where one replaces another.
//!
//! The game's own timing leads: while the game leaves a screen (its transition states, the
//! title's 14 and 22, the options' 3, 6, 9, C, a third of a second at most) the screen holds,
//! as it was, and takes no input; when the game shows the next one the two crossfade, so there
//! is never a moment w/o a screen. Only the screen up now takes input. A screen nothing
//! replaces (the menu closing) fades out when it goes.

use std::time::{Duration, Instant};

/// the handoff's panel fade
pub(super) const SCREEN_FADE: Duration = Duration::from_millis(200);

/// a fade that follows one thing showing or not (a dialog, a panel, a whole menu): 0 to 1 over SCREEN_FADE, back the same
#[derive(Debug)]
pub(super) struct Fade {
    /// when it last turned on or off, and which
    since: Option<(Instant, bool)>,
    over: Duration,
}

impl Default for Fade {
    fn default() -> Fade {
        Fade::over(SCREEN_FADE)
    }
}

impl Fade {
    pub(super) fn over(over: Duration) -> Fade {
        Fade { since: None, over }
    }

    /// all there at once
    pub(super) fn shown(now: Instant) -> Fade {
        Fade { since: Some((now.checked_sub(SCREEN_FADE).unwrap_or(now), true)), over: SCREEN_FADE }
    }

    pub(super) fn set(&mut self, now: Instant, on: bool) {
        match self.since {
            Some((_, was)) if was == on => {}
            _ => {
                // turning back halfway starts from where it was
                let from = self.opacity(now);
                let elapsed = self.over.mul_f32(if on { from } else { 1.0 - from });
                self.since = Some((now - elapsed, on));
            }
        }
    }

    pub(super) fn opacity(&self, now: Instant) -> f32 {
        match self.since {
            None => 0.0,
            Some((at, on)) => {
                let t = ((now - at).as_secs_f32() / self.over.as_secs_f32()).clamp(0.0, 1.0);
                if on { t } else { 1.0 - t }
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Layer<S> {
    key: u32,
    shows: S,
    /// when it came (its fade in runs from here)
    came: Instant,
    /// when it started going (its fade out runs from here)
    left: Option<Instant>,
    /// the game is leaving it: it holds as it was, w/o input
    held: bool,
}

impl<S> Layer<S> {
    fn opacity(&self, now: Instant) -> f32 {
        let part = |since: Instant| (now.saturating_duration_since(since).as_secs_f32() / SCREEN_FADE.as_secs_f32()).clamp(0.0, 1.0);
        part(self.came) * self.left.map_or(1.0, |left| 1.0 - part(left))
    }

    /// starts going, from where it is (one still fading in fades out from there)
    fn go(&mut self, now: Instant) {
        if self.left.is_none() {
            let from = self.opacity(now);
            self.came = now - SCREEN_FADE;
            self.left = Some(now - SCREEN_FADE.mul_f32(1.0 - from));
        }
    }
}

/// the screen up now and the ones still fading out; `S` is what a screen draws from
#[derive(Debug)]
pub(super) struct Screens<S> {
    current: Option<Layer<S>>,
    going: Vec<Layer<S>>,
}

impl<S: Clone> Default for Screens<S> {
    fn default() -> Self {
        Screens { current: None, going: Vec::new() }
    }
}

impl<S: Clone> Screens<S> {
    /// the game shows screen `key` (what for in `shows`), and whether it's leaving it already
    pub(super) fn show(&mut self, now: Instant, key: u32, shows: S, leaving: bool) {
        match &mut self.current {
            Some(layer) if layer.key == key => {
                // held as it was while the game leaves it; it stays up till the next one shows
                layer.held = leaving;
                if !leaving {
                    layer.shows = shows;
                }
            }
            _ => {
                self.hide(now);
                // back to one still fading out: in from where it is
                let from = self.going.iter().position(|layer| layer.key == key).map(|i| self.going.remove(i).opacity(now)).unwrap_or(0.0);
                self.current = Some(Layer { key, shows, came: now - SCREEN_FADE.mul_f32(from), left: None, held: leaving });
            }
        }
    }

    /// this one alone, all there at once
    pub(super) fn put(&mut self, now: Instant, key: u32, shows: S) {
        self.going.clear();
        self.current = Some(Layer { key, shows, came: now.checked_sub(SCREEN_FADE).unwrap_or(now), left: None, held: false });
    }

    /// none of them shows: the one up fades out
    pub(super) fn hide(&mut self, now: Instant) {
        if let Some(mut layer) = self.current.take() {
            layer.go(now);
            self.going.push(layer);
        }
        self.going.retain(|layer| layer.opacity(now) > 0.0);
    }

    /// what to draw, bottom first: the ones going, then the one up; w/ their opacities
    pub(super) fn layers(&mut self, now: Instant) -> Vec<(S, f32)> {
        self.going.retain(|layer| layer.opacity(now) > 0.0);
        let mut layers: Vec<(S, f32)> = self.going.iter().map(|layer| (layer.shows.clone(), layer.opacity(now))).collect();
        if let Some(layer) = &self.current {
            layers.push((layer.shows.clone(), layer.opacity(now)));
        }
        layers.retain(|&(_, opacity)| opacity > 0.0);
        layers
    }

    /// the screen that takes input: up, and the game not leaving it
    pub(super) fn active(&self) -> Option<&S> {
        self.current.as_ref().filter(|layer| !layer.held).map(|layer| &layer.shows)
    }

    /// anything still to draw
    pub(super) fn any(&mut self, now: Instant) -> bool {
        !self.layers(now).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.02
    }

    #[test]
    fn a_screen_fades_in_and_out() {
        let t = Instant::now();
        let mut screens = Screens::default();
        screens.show(t, 1, 'a', false);
        assert!(screens.layers(t).is_empty(), "nothing on its first frame");
        screens.show(t + ms(100), 1, 'a', false);
        assert!(near(screens.layers(t + ms(100))[0].1, 0.5));
        assert!(near(screens.layers(t + ms(300))[0].1, 1.0));
        screens.hide(t + ms(300));
        assert!(near(screens.layers(t + ms(350))[0].1, 0.75));
        assert_eq!(screens.active(), None, "a screen going takes no input");
        assert!(!screens.any(t + ms(500)));
    }

    #[test]
    fn one_replacing_another_crossfades() {
        let t = Instant::now();
        let mut screens = Screens::default();
        screens.show(t, 1, 'a', false);
        screens.show(t + ms(400), 2, 'b', false);
        let layers = screens.layers(t + ms(500));
        assert_eq!(layers.iter().map(|&(s, _)| s).collect::<String>(), "ab", "the old one under the new");
        assert!(near(layers[0].1, 0.5) && near(layers[1].1, 0.5));
        assert!(near(layers[0].1 + layers[1].1, 1.0), "one in as the other goes out");
        assert_eq!(screens.active(), Some(&'b'), "input is the new one's");
        assert_eq!(screens.layers(t + ms(700)).len(), 1);
    }

    #[test]
    fn the_game_leaving_holds_the_screen_till_the_next_shows() {
        let t = Instant::now();
        let mut screens = Screens::default();
        screens.show(t, 1, 'a', false);
        // the game's pick (title state 14, a third of a second): held as it was, no input
        screens.show(t + ms(400), 1, 'x', true);
        assert_eq!(screens.active(), None, "no input while the game leaves it");
        assert_eq!(screens.layers(t + ms(600)), vec![('a', 1.0)]);
        // the next one: a crossfade from there
        screens.show(t + ms(733), 2, 'b', false);
        assert_eq!(screens.active(), Some(&'b'));
        let layers = screens.layers(t + ms(833));
        assert!(near(layers[0].1, 0.5) && near(layers[1].1, 0.5));
    }

    #[test]
    fn there_is_never_a_moment_without_a_screen() {
        // every page change of the options, w/ the game's leaving times (3: 0.33 s, 6: 0.03 s)
        let t = Instant::now();
        let mut screens = Screens::default();
        let mut steps = vec![(0, 1, false)];
        steps.extend((1..=20).map(|i| (1000 + i * 16, 1, true)));
        steps.extend((0..=40).map(|i| (1336 + i * 16, 2, false)));
        steps.extend((1..=2).map(|i| (2000 + i * 16, 2, true)));
        steps.extend((0..=30).map(|i| (2040 + i * 16, 1, false)));
        for (at, key, leaving) in steps {
            screens.show(t + ms(at), key, key, leaving);
            if at >= SCREEN_FADE.as_millis() as u64 {
                let sum: f32 = screens.layers(t + ms(at)).iter().map(|&(_, o)| o).sum();
                assert!(sum > 0.98, "at {at} ms only {sum}");
            }
        }
    }

    #[test]
    fn going_back_halfway_turns_round_from_where_it_was() {
        let t = Instant::now();
        let mut screens = Screens::default();
        screens.show(t, 1, 'a', false);
        screens.show(t + ms(400), 2, 'b', false);
        // back to 1 while it's half out: in from a half, w/o a jump
        screens.show(t + ms(500), 1, 'a', false);
        let layers = screens.layers(t + ms(500));
        let a = layers.iter().find(|&&(s, _)| s == 'a').unwrap().1;
        assert!(near(a, 0.5));
        assert!(near(screens.layers(t + ms(600)).iter().find(|&&(s, _)| s == 'a').unwrap().1, 1.0));
    }

    #[test]
    fn fades_turn_back_from_where_they_were() {
        let now = Instant::now();
        let mut fade = Fade::default();
        assert_eq!(fade.opacity(now), 0.0);
        fade.set(now, true);
        assert!(near(fade.opacity(now + SCREEN_FADE / 2), 0.5));
        // off halfway in: out from a half, no jump
        fade.set(now + SCREEN_FADE / 2, false);
        assert!(near(fade.opacity(now + SCREEN_FADE / 2), 0.5));
        assert_eq!(fade.opacity(now + SCREEN_FADE * 2), 0.0);
    }
}
