//! What is done to a texture before and after the upscaler (textures.rs). A picture's edges are
//! padded, since the upscaler would treat them as the end of what it sees; its alpha is upscaled as
//! a grey picture of its own, which the upscaler by itself only enlarges softly.

use std::path::Path;

/// how many times as big
pub const TIMES: i32 = 4;
/// texels put around a picture for the upscaler
pub const PAD: i32 = 16;
/// alphas under it say nothing about the colour they come with
const SEEN: u8 = 24;

/// RGBA, rows from the top
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<[u8; 4]>,
}

/// what a texture is, which decides how it's treated
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// menus, the HUD, pictures: alpha is how clear a texel is
    Flat,
    /// a font: the same, its edges made firmer
    Font,
    /// on a model, alpha cuts things out of it
    Model,
    /// the same for one part of it (a chain); the rest (planks, a wall) is clear too but the game
    /// draws it solid, so its colour counts
    Sheet,
    /// on a model, alpha is how much it shines: the colour under none of it shows too
    Shine,
}

impl Kind {
    /// the colour of clear texels shows
    pub fn shows_clear(self) -> bool {
        matches!(self, Kind::Shine | Kind::Sheet)
    }
}

impl Picture {
    pub fn opaque(&self) -> bool {
        self.pixels.iter().all(|pixel| pixel[3] == 255)
    }

    /// whether a tenth of it or more is a picture although it's clear: texels clear like all 8 around
    /// them, and of another colour than the next ones. What's meant to be clear is flat
    pub fn pictured_where_clear(&self) -> bool {
        const DIFFERENT: u32 = 24;
        let at = |x: i32, y: i32| &self.pixels[(y * self.width + x) as usize];
        let differ = |a: &[u8; 4], b: &[u8; 4]| (0..3).map(|c| a[c].abs_diff(b[c]) as u32).sum::<u32>();
        let mut count = 0;
        for y in 1..self.height - 1 {
            for x in 1..self.width - 1 {
                let clear = (0..9).all(|i| at(x + i % 3 - 1, y + i / 3 - 1)[3] < SEEN);
                count += (clear && differ(at(x, y), at(x + 1, y)) + differ(at(x, y), at(x, y + 1)) > DIFFERENT) as usize;
            }
        }
        count * 10 >= self.pixels.len()
    }

    /// is a channel, or the colour (0..3), the same everywhere
    fn same(&self, channels: std::ops::Range<usize>) -> bool {
        self.pixels.iter().all(|pixel| pixel[channels.clone()] == self.pixels[0][channels.clone()])
    }

    /// a texel by its place, the ones outside from the other side (wrap) or the nearest edge
    fn at(&self, x: i32, y: i32, wrap: bool) -> usize {
        let (w, h) = (self.width, self.height);
        let (x, y) = if wrap { (x.rem_euclid(w), y.rem_euclid(h)) } else { (x.clamp(0, w - 1), y.clamp(0, h - 1)) };
        (y * w + x) as usize
    }

    /// gives clear texels the colour of the nearest ones that show, so it doesn't mix with what
    /// was under them (black, mostly)
    fn bleed(&mut self) {
        let mut known: Vec<bool> = self.pixels.iter().map(|pixel| pixel[3] >= SEEN).collect();
        if !known.contains(&true) {
            return;
        }
        let (w, h) = (self.width, self.height);
        loop {
            let mut found = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let at = (y * w + x) as usize;
                    if known[at] {
                        continue;
                    }
                    let (mut sum, mut count) = ([0u32; 3], 0);
                    for ny in (y - 1).max(0)..=(y + 1).min(h - 1) {
                        for nx in (x - 1).max(0)..=(x + 1).min(w - 1) {
                            let near = (ny * w + nx) as usize;
                            if known[near] {
                                (0..3).for_each(|c| sum[c] += self.pixels[near][c] as u32);
                                count += 1;
                            }
                        }
                    }
                    if count > 0 {
                        found.push((at, sum.map(|sum| (sum / count) as u8)));
                    }
                }
            }
            if found.is_empty() {
                return;
            }
            for (at, colour) in found {
                self.pixels[at][..3].copy_from_slice(&colour);
                known[at] = true;
            }
        }
    }

    /// half as wide and high, each texel the average of 2 x 2
    pub fn halved(&self, kind: Kind) -> Picture {
        let (width, height) = (self.width / 2, self.height / 2);
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| self.pixels[((y * 2 + j) * self.width + x * 2 + i) as usize].map(u32::from));
                let alpha: u32 = four.iter().map(|pixel| pixel[3]).sum();
                let weigh = !kind.shows_clear() && alpha > 0;
                let colour = |c: usize| {
                    if weigh {
                        (four.iter().map(|pixel| pixel[c] * pixel[3]).sum::<u32>() + alpha / 2) / alpha
                    } else {
                        (four.iter().map(|pixel| pixel[c]).sum::<u32>() + 2) / 4
                    }
                };
                pixels.push([colour(0) as u8, colour(1) as u8, colour(2) as u8, ((alpha + 2) / 4) as u8]);
            }
        }
        Picture { width, height, pixels }
    }
}

/// the picture as it goes to the upscaler and as the result is compared with
pub fn prepared(mut picture: Picture, kind: Kind) -> Picture {
    if !kind.shows_clear() && !picture.opaque() {
        picture.bleed();
    }
    picture
}

/// which of the two pictures the upscaler gets for it: its colour, its alpha
pub fn wanted(picture: &Picture) -> [bool; 2] {
    [!picture.same(0..3), !picture.same(3..4)]
}

/// one of the two, padded, as RGB
pub fn padded(picture: &Picture, wrap: bool, alpha: bool) -> (u32, u32, Vec<u8>) {
    let mut out = Vec::new();
    for y in -PAD..picture.height + PAD {
        for x in -PAD..picture.width + PAD {
            let [r, g, b, a] = picture.pixels[picture.at(x, y, wrap)];
            out.extend_from_slice(&if alpha { [a; 3] } else { [r, g, b] });
        }
    }
    ((picture.width + 2 * PAD) as u32, (picture.height + 2 * PAD) as u32, out)
}

/// how far an upscaled picture is from what went in, on average (0 to 255): some graphics drivers
/// give black or noise and no error
pub fn off_by(small: &Picture, wrap: bool, alpha: bool, big: &Picture) -> f32 {
    let mut sum = 0u64;
    for y in 0..small.height {
        for x in 0..small.width {
            let from = small.pixels[small.at(x, y, wrap)];
            for c in 0..3 {
                let block: u32 = (0..TIMES * TIMES)
                    .map(|i| big.pixels[(((y + PAD) * TIMES + i / TIMES) * big.width + (x + PAD) * TIMES + i % TIMES) as usize][c] as u32)
                    .sum();
                sum += (from[if alpha { 3 } else { c }] as i32 - (block / (TIMES * TIMES) as u32) as i32).unsigned_abs() as u64;
            }
        }
    }
    sum as f32 / (small.width * small.height * 3) as f32
}

/// the texture from its upscaled colour and alpha (none where they were the same everywhere)
pub fn finished(small: &Picture, kind: Kind, wrap: bool, colour: Option<&Picture>, alpha: Option<&Picture>) -> Picture {
    let (width, height) = (small.width * TIMES, small.height * TIMES);
    let across = (small.width + 2 * PAD) * TIMES;
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = ((y + PAD * TIMES) * across + x + PAD * TIMES) as usize;
            let from = small.pixels[(y / TIMES * small.width + x / TIMES) as usize];
            let [r, g, b, _] = colour.map_or(from, |colour| colour.pixels[at]);
            let a = alpha.map_or(from[3], |alpha| alpha.pixels[at][1]);
            let a = match kind {
                Kind::Font => {
                    let t = ((a as f32 / 255.0 - 0.25) / 0.5).clamp(0.0, 1.0);
                    (255.0 * t * t * (3.0 - 2.0 * t)).round() as u8
                }
                Kind::Shine => a,
                // what was clear or solid stays so
                _ if a < 6 => 0,
                _ if a > 250 => 255,
                _ => a,
            };
            pixels.push([r, g, b, a]);
        }
    }
    let mut big = Picture { width, height, pixels };
    if colour.is_some() {
        (0..3).for_each(|c| level_back(small, &mut big, wrap, c));
    }
    if kind == Kind::Shine && alpha.is_some() {
        level_back(small, &mut big, wrap, 3);
    }
    big
}

/// the upscaler shifts colours a little (orange buttons came out redder): gives a channel its broad
/// levels back, the difference of each 4 x 4 block's average, smoothed over 5 x 5 texels
fn level_back(small: &Picture, big: &mut Picture, wrap: bool, c: usize) {
    let (w, h) = (small.width, small.height);
    let mut off = vec![0f32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let block: u32 = (0..TIMES * TIMES).map(|i| big.pixels[((y * TIMES + i / TIMES) * big.width + x * TIMES + i % TIMES) as usize][c] as u32).sum();
            off[(y * w + x) as usize] = small.pixels[(y * w + x) as usize][c] as f32 - block as f32 / (TIMES * TIMES) as f32;
        }
    }
    let mut soft = vec![0f32; off.len()];
    for y in 0..h {
        for x in 0..w {
            soft[(y * w + x) as usize] = (0..25).map(|i| off[small.at(x + i % 5 - 2, y + i / 5 - 2, wrap)]).sum::<f32>() / 25.0;
        }
    }
    for y in 0..big.height {
        for x in 0..big.width {
            let (fx, fy) = ((x as f32 + 0.5) / TIMES as f32 - 0.5, (y as f32 + 0.5) / TIMES as f32 - 0.5);
            let (left, top) = (fx.floor() as i32, fy.floor() as i32);
            let (tx, ty) = (fx - left as f32, fy - top as f32);
            let off = |i: i32, j: i32| soft[small.at(left + i, top + j, wrap)];
            let more = (off(0, 0) * (1.0 - tx) + off(1, 0) * tx) * (1.0 - ty) + (off(0, 1) * (1.0 - tx) + off(1, 1) * tx) * ty;
            let value = &mut big.pixels[(y * big.width + x) as usize][c];
            *value = (*value as f32 + more).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// enlarged without the upscaler, which makes letters up in small ones: bicubic, then sharpened
pub fn plain(small: &Picture, wrap: bool) -> Picture {
    const SHARPER: f32 = 0.8;
    let cubic = |t: f32| {
        let (t, a) = (t.abs(), -0.5f32);
        if t < 1.0 {
            (a + 2.0) * t * t * t - (a + 3.0) * t * t + 1.0
        } else if t < 2.0 {
            a * t * t * t - 5.0 * a * t * t + 8.0 * a * t - 4.0 * a
        } else {
            0.0
        }
    };
    let (width, height) = (small.width * TIMES, small.height * TIMES);
    let mut soft = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = ((x as f32 + 0.5) / TIMES as f32 - 0.5, (y as f32 + 0.5) / TIMES as f32 - 0.5);
            let (left, top) = (fx.floor() as i32, fy.floor() as i32);
            let mut sum = [0f32; 4];
            for j in top - 1..top + 3 {
                for i in left - 1..left + 3 {
                    let weight = cubic(fx - i as f32) * cubic(fy - j as f32);
                    let from = small.pixels[small.at(i, j, wrap)];
                    (0..4).for_each(|c| sum[c] += from[c] as f32 * weight);
                }
            }
            soft.push(sum);
        }
    }
    let mut pixels = Vec::with_capacity(soft.len());
    for y in 0..height {
        for x in 0..width {
            let own = soft[(y * width + x) as usize];
            let mut around = [0f32; 3];
            for j in y - 2..y + 3 {
                for i in x - 2..x + 3 {
                    let near = soft[(j.clamp(0, height - 1) * width + i.clamp(0, width - 1)) as usize];
                    (0..3).for_each(|c| around[c] += near[c] / 25.0);
                }
            }
            let level = |value: f32| value.round().clamp(0.0, 255.0) as u8;
            let colour = |c: usize| level(own[c] + SHARPER * (own[c] - around[c]));
            pixels.push([colour(0), colour(1), colour(2), level(own[3])]);
        }
    }
    Picture { width, height, pixels }
}

/// puts a round part of another picture of the same size over this one, its edge soft; the centre
/// and radius in the texture's own texels
pub fn round_part(big: &mut Picture, from: &Picture, [cx, cy, radius]: [f32; 3]) {
    const EDGE: f32 = 1.0;
    let times = TIMES as f32;
    for y in 0..big.height {
        for x in 0..big.width {
            let (dx, dy) = ((x as f32 + 0.5) / times - cx, (y as f32 + 0.5) / times - cy);
            let much = ((radius + EDGE - (dx * dx + dy * dy).sqrt()) / EDGE).clamp(0.0, 1.0);
            if much > 0.0 {
                let at = (y * big.width + x) as usize;
                let (to, from) = (&mut big.pixels[at], from.pixels[at]);
                (0..4).for_each(|c| to[c] = (to[c] as f32 + (from[c] as f32 - to[c] as f32) * much).round() as u8);
            }
        }
    }
}

pub fn read_png(bytes: &[u8]) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too big")?];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    let pixels = data[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .map(|p| match *p {
            [i] => [i, i, i, 255],
            [i, a] => [i, i, i, a],
            [r, g, b] => [r, g, b, 255],
            _ => [p[0], p[1], p[2], p[3]],
        })
        .collect();
    Ok(Picture { width: info.width as i32, height: info.height as i32, pixels })
}

/// RGB when there's no alpha to keep
pub fn png_bytes(picture: &Picture) -> Result<Vec<u8>, String> {
    if picture.opaque() {
        let data: Vec<u8> = picture.pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        return encode(picture.width as u32, picture.height as u32, png::ColorType::Rgb, &data);
    }
    encode(picture.width as u32, picture.height as u32, png::ColorType::Rgba, picture.pixels.as_flattened())
}

fn encode(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut writer| writer.write_image_data(data)).map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn write_rgb(path: &Path, (width, height, data): (u32, u32, Vec<u8>)) -> Result<(), String> {
    let bytes = encode(width, height, png::ColorType::Rgb, &data)?;
    std::fs::write(path, bytes).map_err(|e| format!("could not write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: i32, height: i32, texel: impl Fn(i32, i32) -> [u8; 4]) -> Picture {
        Picture { width, height, pixels: (0..width * height).map(|i| texel(i % width, i / width)).collect() }
    }

    /// what a perfect upscaler would give for a padded picture: every texel 4 x 4 times
    fn repeated(small: &Picture, wrap: bool, alpha: bool) -> Picture {
        let (w, h, data) = padded(small, wrap, alpha);
        picture(w as i32 * TIMES, h as i32 * TIMES, |x, y| {
            let at = ((y / TIMES) * w as i32 + x / TIMES) as usize * 3;
            [data[at], data[at + 1], data[at + 2], 255]
        })
    }

    #[test]
    fn padding_comes_off_again_and_levels_stay() {
        let small = picture(8, 8, |x, y| [x as u8 * 20, y as u8 * 20, 90, 200]);
        for wrap in [false, true] {
            let mut big = repeated(&small, wrap, false);
            assert!(off_by(&small, wrap, false, &big) < 0.01);
            // an upscaler that makes it all redder
            big.pixels.iter_mut().for_each(|p| p[0] += 30);
            assert!(off_by(&small, wrap, false, &big) > 5.0);
            let done = finished(&small, Kind::Flat, wrap, Some(&big), None);
            assert_eq!((done.width, done.height), (32, 32));
            assert_eq!(done.pixels[(17 * 32 + 9) as usize], [40, 80, 90, 200]);
        }
    }

    #[test]
    fn clear_texels_take_their_neighbours_colour_but_not_under_a_shine() {
        let small = || picture(8, 8, |x, _| if x < 4 { [250, 0, 0, 255] } else { [0, 0, 0, 0] });
        assert!(prepared(small(), Kind::Flat).pixels.iter().all(|p| p[..3] == [250, 0, 0]));
        assert_eq!(prepared(small(), Kind::Shine).pixels[7], [0, 0, 0, 0]);
        assert_eq!(small().halved(Kind::Shine).pixels[3], [0, 0, 0, 0]);
        let edge = picture(2, 2, |x, _| if x == 0 { [200, 0, 0, 255] } else { [0, 0, 0, 0] });
        assert_eq!(edge.halved(Kind::Flat).pixels[0], [200, 0, 0, 128]);
        assert_eq!(edge.halved(Kind::Shine).pixels[0], [100, 0, 0, 128]);
    }

    #[test]
    fn a_picture_under_clear_texels_is_told_from_a_flat_colour() {
        // a chain in the first rows, planks below it
        let sheet = |planks: bool| picture(32, 32, |x, y| if y < 8 { [90, 90, 90, 255] } else { [if planks { (x * 37 % 200) as u8 } else { 140 }, 60, 30, 0] });
        assert!(sheet(true).pictured_where_clear());
        assert!(!sheet(false).pictured_where_clear());
        let kept = prepared(sheet(true), Kind::Sheet);
        assert!(kept.pixels == sheet(true).pixels);
        // cut out like any model's
        assert_eq!(finished(&picture(4, 4, |_, _| [9, 9, 9, 3]), Kind::Sheet, false, None, None).pixels[0], [9, 9, 9, 0]);
    }

    #[test]
    fn pngs_come_back_the_same() {
        for alpha in [255, 7] {
            let small = picture(5, 3, |x, y| [x as u8, y as u8, 9, alpha]);
            let back = read_png(&png_bytes(&small).unwrap()).unwrap();
            assert_eq!((back.width, back.height), (5, 3));
            assert!(back.pixels == small.pixels);
        }
        let flat = plain(&picture(4, 4, |_, _| [10, 20, 30, 40]), true);
        assert!(flat.pixels.iter().all(|p| *p == [10, 20, 30, 40]));
    }
}
