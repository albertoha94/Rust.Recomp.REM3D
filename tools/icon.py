"""The game's 3DS icon (build/icon.smdh, from tools/extract.py) as a Windows icon.

Writes build/icon.ico (16 to 256 pixels, for rem3d.exe) and build/icon.rgba
(the 48x48 icon as raw RGBA, for the window).

usage: python tools/icon.py [build dir]
"""
import struct
import sys
import zlib
from pathlib import Path

SMALL, LARGE = 0x2040, 0x24C0  # 24x24 and 48x48 RGB565 in the SMDH


def morton(x: int, y: int) -> int:
    """a pixel's place in its 8x8 tile"""
    i = 0
    for bit in range(3):
        i |= ((x >> bit) & 1) << (2 * bit) | ((y >> bit) & 1) << (2 * bit + 1)
    return i


def decode(smdh: bytes, at: int, size: int) -> list:
    """rows of (r, g, b, a)"""
    rows = [[None] * size for _ in range(size)]
    tiles = size // 8
    for y in range(size):
        for x in range(size):
            tile = (y // 8) * tiles + x // 8
            v = struct.unpack_from("<H", smdh, at + (tile * 64 + morton(x % 8, y % 8)) * 2)[0]
            r, g, b = v >> 11, (v >> 5) & 63, v & 31
            rows[y][x] = (r * 255 // 31, g * 255 // 63, b * 255 // 31, 255)
    return rows


def resize(rows: list, size: int) -> list:
    """area average down, nearest up"""
    n = len(rows)
    if size >= n:
        return [[rows[y * n // size][x * n // size] for x in range(size)] for y in range(size)]
    out = []
    for y in range(size):
        y0, y1 = y * n / size, (y + 1) * n / size
        row = []
        for x in range(size):
            x0, x1 = x * n / size, (x + 1) * n / size
            acc, total = [0.0] * 4, 0.0
            for sy in range(int(y0), min(n, int(-(-y1 // 1)))):
                wy = min(y1, sy + 1) - max(y0, sy)
                for sx in range(int(x0), min(n, int(-(-x1 // 1)))):
                    w = wy * (min(x1, sx + 1) - max(x0, sx))
                    if w > 0:
                        total += w
                        for c in range(4):
                            acc[c] += rows[sy][sx][c] * w
            row.append(tuple(round(a / total) for a in acc))
        out.append(row)
    return out


def pad(rows: list, size: int) -> list:
    """centred on a clear square"""
    n, off = len(rows), (size - len(rows)) // 2
    out = [[(0, 0, 0, 0)] * size for _ in range(size)]
    for y in range(n):
        out[y + off][off : off + n] = rows[y]
    return out


def png(rows: list) -> bytes:
    size = len(rows)
    raw = b"".join(b"\0" + bytes(c for px in row for c in px) for row in rows)

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def main() -> None:
    build = Path(sys.argv[1] if len(sys.argv) > 1 else "build")
    smdh = (build / "icon.smdh").read_bytes()
    if smdh[:4] != b"SMDH":
        sys.exit("build/icon.smdh is not an SMDH")
    large, small = decode(smdh, LARGE, 48), decode(smdh, SMALL, 24)
    images = [resize(small, 16), small, resize(large, 32), large, resize(large, 64),
              pad(resize(large, 240), 256)]  # 5x the pixels, kept sharp
    pngs = [png(rows) for rows in images]
    ico = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    for rows, data in zip(images, pngs):
        n = len(rows)
        ico += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    (build / "icon.ico").write_bytes(ico + b"".join(pngs))
    (build / "icon.rgba").write_bytes(bytes(c for row in large for px in row for c in px))
    (build / "icon.png").write_bytes(pngs[-1])
    print(f"icon -> {build / 'icon.ico'}")


if __name__ == "__main__":
    main()
