//! Play Coins (approved mock: screenshots/mock/m7/29_play_coins.html): the coin, and what a cleared
//! mission brought, a strip of its own beside the results' Skill Points. overrides/play_coins.c
//! has the coins.

use zakuro::egui::{Color32, Mesh, Shape, Stroke};

use super::super::{rgba, Canvas, Textures, ACCENT, ACCENT_HI, WHITE};
use super::draw::Point;
use super::person::SOFT;

/// under the game's "You do not have enough Play Coins."
pub(super) const HOW: &str = "Clear a mission to get 5.";

/// a coin, `size` wide and high from its top left
pub(super) fn coin(canvas: &Canvas, [x, y]: Point, size: f32) {
    // the mock's, of 60
    let k = size / 60.0;
    let at = |cx: f32, cy: f32| canvas.pos(x + cx * k, y + cy * k);
    let r = 27.0 * k * canvas.k;
    let (light, dark, rim) = ([255, 226, 150], [200, 96, 8], rgba([150, 70, 8], 1.0));
    canvas.painter.circle_filled(at(30.0, 31.5), r, rgba([70, 30, 6], 1.0));
    // light at the top left, dark at the bottom right
    const N: u32 = 48;
    let shade = |t: f32| {
        let (from, to, t) = if t < 0.5 { (light, ACCENT_HI, t * 2.0) } else { (ACCENT_HI, dark, t * 2.0 - 1.0) };
        rgba([0, 1, 2].map(|i| (from[i] as f32 + (to[i] as f32 - from[i] as f32) * t).round() as u8), 1.0)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(at(30.0, 29.0), shade(0.5));
    for i in 0..N {
        let (sin, cos) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
        mesh.colored_vertex(at(30.0 + 27.0 * cos, 29.0 + 27.0 * sin), shade(0.5 + (cos + sin) / 4.0));
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    canvas.painter.add(Shape::mesh(mesh));
    canvas.painter.circle_stroke(at(30.0, 29.0), r, Stroke::new(2.0 * k * canvas.k, rgba([20, 8, 2], 1.0)));
    canvas.painter.circle_stroke(at(30.0, 29.0), 19.5 * k * canvas.k, Stroke::new(3.0 * k * canvas.k, rim));
    canvas.painter.rect_filled(canvas.rect(x + 26.0 * k, y + 18.0 * k, 8.0 * k, 22.0 * k), 2.5 * k * canvas.k, rim);
}

/// what a cleared mission brought, and how many there are then
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Earned {
    pub(super) coins: u32,
    pub(super) total: u32,
}

impl Earned {
    /// the upper half of SLOT_NEEDED's second word; none: no coins, and no strip
    pub(super) fn unpack(word: u32) -> Option<Earned> {
        let (coins, total) = (word >> 25, word >> 16 & 0x1FF);
        (coins > 0).then_some(Earned { coins, total })
    }
}

/// where the strip goes: its corners, clockwise from the top left
#[derive(Clone, Copy, Debug)]
pub(super) struct Strip {
    pub(super) corners: [Point; 4],
    /// the texts' scale
    pub(super) scale: f32,
}

/// a capital's top under its line's, and its height, at scale 1
const CAPITAL: [f32; 2] = [2.4, 12.4];

impl Strip {
    pub(super) fn paint(&self, canvas: &Canvas, textures: &Textures, earned: Earned) {
        let [[_, y], _, [right, bottom], [left, _]] = self.corners;
        let h = bottom - y;
        canvas.shade(&self.corners, &[(y, rgba([52, 24, 11], 0.93)), (bottom, rgba([20, 9, 4], 0.94))], None);
        canvas.fill(left, bottom - 3.0, right - left, 3.0, rgba(ACCENT, 0.45));
        let size = h * 0.68;
        let x = self.corners[0][0] + 12.0;
        coin(canvas, [x, y + (h - 3.0 - size) / 2.0], size);
        let x = x + size + 16.0;
        // as much over, between and under the two lines
        let high = CAPITAL[1] * self.scale;
        let gap = (h - 3.0 - 2.0 * high) / 3.0;
        let line = |i: f32| y + gap + i * (high + gap) - CAPITAL[0] * self.scale;
        canvas.say(&textures.eng, "Play Coins", x, line(0.0), self.scale, rgba(WHITE, 1.0));
        let w = canvas.say(&textures.opt, &format!("+{}", earned.coins), x, line(1.0), self.scale, rgba(ACCENT_HI, 1.0));
        canvas.say(&textures.eng, &format!("Total {}", earned.total), x + w + 22.0, line(1.0), self.scale, rgba(SOFT, 1.0));
    }
}

/// how many there are, under the word WEAPON
pub(super) fn counter(canvas: &Canvas, textures: &Textures, coins: u32, [x, y]: Point) {
    coin(canvas, [x + 2.0, y - 5.0], 50.0);
    canvas.say(&textures.opt, &coins.to_string(), x + 66.0, y, 3.0, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_what_a_mission_brought() {
        // the lower half is the third skill's
        assert_eq!(Earned::unpack(5 << 25 | 47 << 16 | 32000), Some(Earned { coins: 5, total: 47 }));
        assert_eq!(Earned::unpack(2 << 25 | 300 << 16), Some(Earned { coins: 2, total: 300 }));
        assert_eq!(Earned::unpack(32000), None, "none earned: no strip");
    }
}
