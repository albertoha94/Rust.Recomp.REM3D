//! The game's own files our menus are drawn from, read from the extracted RomFS at run time
//! (nothing of the game is built into the program):
//! - `.tex` textures as RGBA (the port of tools/tex.py)
//! - `.gfd` font tables, which glyph sits where in a font's texture
//! - `.gmd` message files, label -> text (the port of tools/gmd.py)

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// the extracted RomFS: %REM3D_ROMFS%, romfs beside the program or in the setup's game\ (places.rs), or build\romfs in the dev layout (launcher\target\release), as
/// overrides/native_files.c looks for it
pub fn romfs() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("REM3D_ROMFS").filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let made = crate::places::made().into_iter().map(|dir| dir.join("romfs"));
    std::iter::once(dir.join("romfs")).chain(made).chain([dir.join("../../../build/romfs")]).find(|dir| dir.join("id_merce").is_dir())
}

/// a decoded texture, rows top first as the GUI uses them
#[derive(Clone)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// RGBA, not premultiplied
    pub pixels: Vec<u8>,
    /// the setup's upscaled one (graphics.rs), drawn in its place; the size above is still what
    /// the menus' places in it are in
    pub big: Option<Box<Image>>,
}

/// a pixel's place in its 8x8 tile
fn morton(x: usize, y: usize) -> usize {
    let mut i = 0;
    for bit in 0..3 {
        i |= ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1);
    }
    i
}

const ETC_TABLES: [(i32, i32); 8] = [(2, 8), (5, 17), (9, 29), (13, 42), (18, 60), (24, 80), (33, 106), (47, 183)];

/// a 4x4 ETC1 block (its 64 bits as the standard's big-endian value), [y][x] of RGB
fn etc1_block(word: u64) -> [[[u8; 3]; 4]; 4] {
    let flip = word >> 32 & 1 != 0;
    let diff = word >> 33 & 1 != 0;
    let (t1, t2) = ((word >> 37 & 7) as usize, (word >> 34 & 7) as usize);
    let (c1, c2): ([i32; 3], [i32; 3]) = if diff {
        let mut a = [0; 3];
        let mut b = [0; 3];
        for (i, shift) in [59u32, 51, 43].into_iter().enumerate() {
            let c = (word >> shift & 31) as i32;
            let mut d = (word >> (shift - 3) & 7) as i32;
            if d >= 4 {
                d -= 8;
            }
            let e = c + d;
            a[i] = c << 3 | c >> 2;
            b[i] = e << 3 | e >> 2;
        }
        (a, b)
    } else {
        let f = |shift: u32| (word >> shift & 15) as i32 * 17;
        ([f(60), f(52), f(44)], [f(56), f(48), f(40)])
    };
    let mut out = [[[0u8; 3]; 4]; 4];
    for x in 0..4 {
        for y in 0..4 {
            let i = x * 4 + y;
            let second = if flip { y >= 2 } else { x >= 2 };
            let (colour, table) = if second { (c2, t2) } else { (c1, t1) };
            let (lsb, msb) = (word >> i & 1, word >> (16 + i) & 1);
            let (small, big) = ETC_TABLES[table];
            let modifier = [small, big, -small, -big][(msb << 1 | lsb) as usize];
            for c in 0..3 {
                out[y][x][c] = (colour[c] + modifier).clamp(0, 255) as u8;
            }
        }
    }
    out
}

/// one pixel of a plain format: its bytes, and how they become RGBA
fn plain(format: u8) -> Option<(usize, fn(&[u8]) -> [u8; 4])> {
    fn rgba8(b: &[u8]) -> [u8; 4] {
        [b[3], b[2], b[1], b[0]]
    }
    fn rgb8(b: &[u8]) -> [u8; 4] {
        [b[2], b[1], b[0], 255]
    }
    // the fonts: grey in the high nibble, alpha in the low one
    fn la4(b: &[u8]) -> [u8; 4] {
        let l = (b[0] >> 4) * 17;
        [l, l, l, (b[0] & 15) * 17]
    }
    fn rgba5551(b: &[u8]) -> [u8; 4] {
        let v = u16::from_le_bytes([b[0], b[1]]) as u32;
        let c = |x: u32| (x * 255 / 31) as u8;
        [c(v >> 11), c(v >> 6 & 31), c(v >> 1 & 31), if v & 1 != 0 { 255 } else { 0 }]
    }
    fn rgba4444(b: &[u8]) -> [u8; 4] {
        let v = u16::from_le_bytes([b[0], b[1]]);
        [(v >> 12) as u8 * 17, (v >> 8 & 15) as u8 * 17, (v >> 4 & 15) as u8 * 17, (v & 15) as u8 * 17]
    }
    fn rgb565(b: &[u8]) -> [u8; 4] {
        let v = u16::from_le_bytes([b[0], b[1]]) as u32;
        [(((v >> 11) * 255) / 31) as u8, (((v >> 5 & 63) * 255) / 63) as u8, (((v & 31) * 255) / 31) as u8, 255]
    }
    Some(match format {
        3 => (4, rgba8),
        17 => (3, rgb8),
        // (the game's own table, 0x84008C in its code)
        1 => (2, rgba4444),
        2 => (2, rgba5551),
        4 => (2, rgb565),
        16 => (1, la4),
        _ => return None,
    })
}

/// a .tex file's first image, its biggest mip. Header: "TEX\0", then three words: version | ...,
/// mip count (bits 0-5) | width (6-18) | height (19-31), image count (0-7) | format (8-15).
/// The pixels follow at 0x10 in the 3DS GPU's layout: 8x8 tiles in rows, Morton order inside.
pub fn texture(path: &Path) -> Result<Image, String> {
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if data.len() < 0x10 || &data[..4] != b"TEX\0" {
        return Err(format!("{}: not a TEX file", path.display()));
    }
    let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    let (w2, w3) = (word(8), word(12));
    let (width, height, format) = ((w2 >> 6 & 0x1FFF) as usize, (w2 >> 19 & 0x1FFF) as usize, (w3 >> 8 & 0xFF) as u8);
    let mut pixels = vec![0u8; width * height * 4];
    let tiles_x = width / 8;
    let pixel_at = |pixels: &mut Vec<u8>, x: usize, y: usize, rgba: [u8; 4]| {
        let i = (y * width + x) * 4;
        pixels[i..i + 4].copy_from_slice(&rgba);
    };
    if let Some((size, decode)) = plain(format) {
        if data.len() < 0x10 + width * height * size {
            return Err(format!("{}: cut short", path.display()));
        }
        for ty in 0..height / 8 {
            for tx in 0..tiles_x {
                let base = 0x10 + (ty * tiles_x + tx) * 64 * size;
                for y in 0..8 {
                    for x in 0..8 {
                        let at = base + morton(x, y) * size;
                        pixel_at(&mut pixels, tx * 8 + x, ty * 8 + y, decode(&data[at..at + size]));
                    }
                }
            }
        }
    } else if format == 11 || format == 12 {
        let block = if format == 12 { 16 } else { 8 };
        if data.len() < 0x10 + width * height / 16 * block {
            return Err(format!("{}: cut short", path.display()));
        }
        let mut at = 0x10;
        let q = |at: usize| u64::from_le_bytes(data[at..at + 8].try_into().unwrap());
        for ty in 0..height / 8 {
            for tx in 0..tiles_x {
                for (bx, by) in [(0, 0), (4, 0), (0, 4), (4, 4)] {
                    let alpha = (format == 12).then(|| q(at));
                    let colour = etc1_block(q(at + if format == 12 { 8 } else { 0 }));
                    at += block;
                    for y in 0..4 {
                        for x in 0..4 {
                            let a = alpha.map_or(255, |alpha| ((alpha >> (4 * (x * 4 + y)) & 15) * 17) as u8);
                            let [r, g, b] = colour[y][x];
                            pixel_at(&mut pixels, tx * 8 + bx + x, ty * 8 + by + y, [r, g, b, a]);
                        }
                    }
                }
            }
        }
    } else {
        return Err(format!("{}: format {format}", path.display()));
    }
    let big = romfs().and_then(|romfs| {
        let name = path.strip_prefix(romfs).ok()?.with_extension("").to_string_lossy().replace('\\', "/");
        crate::graphics::upscaled(&name).map(Box::new)
    });
    Ok(Image { width, height, pixels, big })
}

/// a glyph of a bitmap font, in pixels of its texture
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    /// how far the pen moves after it
    pub advance: u16,
}

/// a .gfd font table: the line height at 0x14, the glyph count at 0x1C, then from 0x40 one 16-byte
/// entry a glyph: u16 width, x, y, u8 advance, u8 height, u16 page, u16 UTF-16 code, u32 0
pub struct Font {
    pub line_height: u16,
    pub glyphs: HashMap<char, Glyph>,
}

impl Font {
    pub fn read(path: &Path) -> Result<Font, String> {
        let mut data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if data.len() < 0x40 || &data[..4] != b"GFD\0" {
            return Err(format!("{}: not a GFD file", path.display()));
        }
        // the last entry's trailing zero word is cut off in the game's files
        data.resize(data.len() + 16, 0);
        let half = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
        let line_height = half(0x14);
        let count = u32::from_le_bytes(data[0x1C..0x20].try_into().unwrap()) as usize;
        let mut glyphs = HashMap::new();
        for i in 0..count {
            let at = 0x40 + i * 16;
            if at + 16 > data.len() {
                break;
            }
            let (width, x, y, advance) = (half(at), half(at + 2), half(at + 4), data[at + 6] as u16);
            if let Some(code) = char::from_u32(half(at + 10) as u32) {
                // some entries leave the advance at 0: their width then
                glyphs.insert(code, Glyph { x, y, width, advance: if advance == 0 { width } else { advance } });
            }
        }
        Ok(Font { line_height, glyphs })
    }

    /// the glyph for a char, '?' for one the font lacks
    pub fn glyph(&self, c: char) -> Option<Glyph> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?')).copied()
    }

    /// a line's width in the font's pixels
    pub fn width(&self, text: &str) -> f32 {
        text.chars().filter_map(|c| self.glyph(c)).map(|g| g.advance as f32).sum()
    }
}

/// a .gmd message file as label -> text. Header: "GMD\0", version, language, then at 0x0C: label
/// count, string count, labels' size, strings' size, name length; the name at 0x20 (NUL-ended,
/// padded to 4), then 8 bytes a label: u32 string index, u32 a hash. The labels and then the
/// strings (UTF-8, NUL-separated) end the file.
pub fn messages(path: &Path) -> Result<HashMap<String, String>, String> {
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if data.len() < 0x20 || &data[..4] != b"GMD\0" {
        return Err(format!("{}: not a GMD file", path.display()));
    }
    let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize;
    let (labels_n, labels_size, strings_size, name_len) = (word(0x0C), word(0x14), word(0x18), word(0x1C));
    let entries = 0x20 + ((name_len + 1 + 3) & !3);
    if labels_size + strings_size > data.len() || entries + labels_n * 8 > data.len() {
        return Err(format!("{}: sizes don't add up", path.display()));
    }
    let strings: Vec<&[u8]> = data[data.len() - strings_size..].split(|&b| b == 0).collect();
    let labels: Vec<&[u8]> = data[data.len() - strings_size - labels_size..data.len() - strings_size].split(|&b| b == 0).collect();
    let mut out = HashMap::new();
    for (i, label) in labels.iter().enumerate().take(labels_n) {
        if let Some(text) = strings.get(word(entries + i * 8)) {
            out.insert(String::from_utf8_lossy(label).into_owned(), String::from_utf8_lossy(text).into_owned());
        }
    }
    Ok(out)
}
