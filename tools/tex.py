"""The game's .tex textures (MT Framework Mobile, 3DS) as PNG files.

Header: "TEX\\0", then three words: version 0xA4 | ..., mip count (bits 0-5) |
width (6-18) | height (19-31), image count (0-7) | format (8-15). The pixels
follow at 0x10, first mip first, in the 3DS GPU's layout: 8x8 tiles in rows,
pixels in Morton order inside a tile, rows top first as the GUI uses them
(textures for 3D planes, such as the title logo, come out upside down).

Formats seen: 3 RGBA8, 17 RGB8, 1/2/4 16-bit (RGBA4444, RGBA5551, RGB565),
16 LA4 (the fonts: alpha in the low nibble), 11 ETC1, 12 ETC1 with 4-bit alpha.

usage: python tools/tex.py <file.tex or folder> <out folder>
       a folder is searched for .tex files, the PNGs keep its tree
"""
import struct
import sys
import zlib
from pathlib import Path


def morton(x: int, y: int) -> int:
    """a pixel's place in its 8x8 tile"""
    i = 0
    for bit in range(3):
        i |= ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1)
    return i


MORTON = [[morton(x, y) for x in range(8)] for y in range(8)]

# bytes a pixel, and how one becomes (r, g, b, a)
def _rgba8(b, i): return (b[i + 3], b[i + 2], b[i + 1], b[i])
def _rgb8(b, i): return (b[i + 2], b[i + 1], b[i], 255)
def _la4(b, i): return ((b[i] >> 4) * 17, (b[i] >> 4) * 17, (b[i] >> 4) * 17, (b[i] & 15) * 17)


def _5551(b, i):
    v = b[i] | b[i + 1] << 8
    return ((v >> 11) * 255 // 31, ((v >> 6) & 31) * 255 // 31, ((v >> 1) & 31) * 255 // 31, 255 if v & 1 else 0)


def _4444(b, i):
    v = b[i] | b[i + 1] << 8
    return ((v >> 12) * 17, ((v >> 8) & 15) * 17, ((v >> 4) & 15) * 17, (v & 15) * 17)


def _565(b, i):
    v = b[i] | b[i + 1] << 8
    return ((v >> 11) * 255 // 31, ((v >> 5) & 63) * 255 // 63, (v & 31) * 255 // 31, 255)


PLAIN = {3: (4, _rgba8), 17: (3, _rgb8), 1: (2, _4444), 2: (2, _5551), 4: (2, _565), 16: (1, _la4)}

ETC_TABLES = [(2, 8), (5, 17), (9, 29), (13, 42), (18, 60), (24, 80), (33, 106), (47, 183)]


def _clamp(v: int) -> int:
    return 0 if v < 0 else 255 if v > 255 else v


def etc1_block(word: int) -> list:
    """a 4x4 ETC1 block (its 64 bits as the standard's big-endian value) as [y][x] of (r, g, b)"""
    flip, diff = word >> 32 & 1, word >> 33 & 1
    t1, t2 = word >> 37 & 7, word >> 34 & 7
    if diff:
        base = []
        for shift in (59, 51, 43):
            c = word >> shift & 31
            d = word >> (shift - 3) & 7
            d = d - 8 if d >= 4 else d
            base.append((c, c + d))
        c1 = [(v << 3 | v >> 2) for v in (base[0][0], base[1][0], base[2][0])]
        c2 = [(v << 3 | v >> 2) for v in (base[0][1], base[1][1], base[2][1])]
    else:
        c1 = [(word >> s & 15) * 17 for s in (60, 52, 44)]
        c2 = [(word >> s & 15) * 17 for s in (56, 48, 40)]
    out = [[None] * 4 for _ in range(4)]
    for x in range(4):
        for y in range(4):
            i = x * 4 + y
            second = (y >= 2) if flip else (x >= 2)
            colour, table = (c2, t2) if second else (c1, t1)
            lsb, msb = word >> i & 1, word >> (16 + i) & 1
            small, big = ETC_TABLES[table]
            mod = (small, big, -small, -big)[msb << 1 | lsb]
            out[y][x] = tuple(_clamp(c + mod) for c in colour)
    return out


def decode(data: bytes, at: int, fmt: int, width: int, height: int) -> list:
    """rows, top first, of (r, g, b, a)"""
    rows = [[(0, 0, 0, 0)] * width for _ in range(height)]
    tiles_x = width // 8
    if fmt in PLAIN:
        size, pixel = PLAIN[fmt]
        for ty in range(height // 8):
            for tx in range(tiles_x):
                base = at + (ty * tiles_x + tx) * 64 * size
                for y in range(8):
                    for x in range(8):
                        rows[ty * 8 + y][tx * 8 + x] = pixel(data, base + MORTON[y][x] * size)
    elif fmt in (11, 12):
        block_size = 16 if fmt == 12 else 8
        pos = at
        for ty in range(height // 8):
            for tx in range(tiles_x):
                for bx, by in ((0, 0), (4, 0), (0, 4), (4, 4)):
                    alpha = struct.unpack_from("<Q", data, pos)[0] if fmt == 12 else None
                    colour = struct.unpack_from("<Q", data, pos + (8 if fmt == 12 else 0))[0]
                    pos += block_size
                    block = etc1_block(colour)
                    for y in range(4):
                        for x in range(4):
                            a = (alpha >> (4 * (x * 4 + y)) & 15) * 17 if alpha is not None else 255
                            rows[ty * 8 + by + y][tx * 8 + bx + x] = (*block[y][x], a)
    else:
        raise ValueError(f"format {fmt}")
    return rows


def read(path: Path) -> tuple:
    """(rows, format) of a .tex file's first image, its biggest mip"""
    data = path.read_bytes()
    if data[:4] != b"TEX\0":
        raise ValueError("not a TEX file")
    _, w2, w3 = struct.unpack_from("<III", data, 4)
    width, height, fmt = (w2 >> 6) & 0x1FFF, (w2 >> 19) & 0x1FFF, (w3 >> 8) & 0xFF
    return decode(data, 0x10, fmt, width, height), fmt


def png(rows: list) -> bytes:
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\0" + bytes(c for px in row for c in px) for row in rows)

    def chunk(kind: bytes, body: bytes) -> bytes:
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def main() -> None:
    source, out = Path(sys.argv[1]), Path(sys.argv[2])
    files = sorted(source.rglob("*.tex")) if source.is_dir() else [source]
    for f in files:
        target = out / (f.relative_to(source).with_suffix(".png") if source.is_dir() else f.with_suffix(".png").name)
        try:
            rows, fmt = read(f)
        except ValueError as error:
            print(f"{f}: {error}")
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(png(rows))
        print(f"{target} ({len(rows[0])}x{len(rows)}, format {fmt})")


if __name__ == "__main__":
    main()
