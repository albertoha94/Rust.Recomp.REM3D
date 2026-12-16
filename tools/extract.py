"""Extract the game's executable code from a decrypted .cci/.3ds dump.

Writes build/code.bin, the decompressed .code laid out the way the 3DS maps
it (text, then ro, then data, each page aligned from 0x00100000),
build/icon.smdh, the game's icon (tools/icon.py), and
build/layout.json with the segment addresses. Any other game, or other code
than USA Rev 1's, is turned down before anything is written.

usage: python tools/extract.py <rom.cci> [build dir]
"""
import hashlib
import json
import struct
import sys
from pathlib import Path

MEDIA = 0x200
PROGRAM_ID = "0004000000035900"
# the decompressed .code of USA Rev 1, which the overrides' addresses are for. The code itself, since
# the cartridge header's version (1.1.0, card revision 1) isn't in every kind of dump
CODE_SHA256 = "374f6878d5c032c9a40be8cd9d138aab4c47a5a70f5202c0e7afea8457fcea2b"
WANTED = "this port needs Resident Evil: The Mercenaries 3D, USA, Rev 1"


def blz_decompress(c: bytes) -> bytes:
    """Nintendo's backwards LZ (BLZ), used for a compressed ExeFS .code."""
    off_size, extra = struct.unpack("<II", c[-8:])
    header = off_size >> 24
    enc_len = off_size & 0xFFFFFF
    out = bytearray(len(c) + extra)
    out[: len(c)] = c
    src, dst, end = len(c) - header, len(out), len(c) - enc_len
    while src > end:
        src -= 1
        ctl = c[src]
        for _ in range(8):
            if src <= end:
                break
            if ctl & 0x80:
                src -= 2
                v = c[src] | (c[src + 1] << 8)
                length, disp = (v >> 12) + 3, (v & 0xFFF) + 3
                for _ in range(length):
                    dst -= 1
                    out[dst] = out[dst + disp]
            else:
                src -= 1
                dst -= 1
                out[dst] = c[src]
            ctl = (ctl << 1) & 0xFF
    return bytes(out)


def main() -> None:
    rom = Path(sys.argv[1])
    build = Path(sys.argv[2] if len(sys.argv) > 2 else "build")
    with rom.open("rb") as f:
        ncsd = f.read(0x400)
        if ncsd[0x100:0x104] != b"NCSD":
            sys.exit("not an NCSD (.cci/.3ds) image")
        part0 = struct.unpack_from("<I", ncsd, 0x120)[0] * MEDIA
        f.seek(part0)
        ncch = f.read(0x200)
        if ncch[0x100:0x104] != b"NCCH":
            sys.exit("partition 0 is not an NCCH")
        program_id = ncch[0x118:0x120][::-1].hex().upper()
        if program_id != PROGRAM_ID:
            sys.exit(f"wrong game: {rom.name} is title {program_id}, not {PROGRAM_ID}; {WANTED}")
        if not ncch[0x18F] & 4:
            sys.exit("the dump is encrypted; decrypt it first")
        f.seek(part0 + 0x200)
        exheader = f.read(0x400)
        title = exheader[0:8].rstrip(b"\0").decode()
        compressed = bool(exheader[0xD] & 1)
        segs = {}
        for name, off in (("text", 0x10), ("ro", 0x20), ("data", 0x30)):
            addr, pages, size = struct.unpack_from("<III", exheader, off)
            segs[name] = {"address": addr, "pages": pages, "size": size}
        bss = struct.unpack_from("<I", exheader, 0x3C)[0]
        exefs_off = part0 + struct.unpack_from("<I", ncch, 0x1A0)[0] * MEDIA
        f.seek(exefs_off)
        exefs = f.read(0x200)
        code = icon = None
        for k in range(10):
            name = exefs[k * 16 : k * 16 + 8].rstrip(b"\0")
            off, size = struct.unpack_from("<II", exefs, k * 16 + 8)
            if name == b".code":
                f.seek(exefs_off + 0x200 + off)
                code = f.read(size)
            elif name == b"icon":
                f.seek(exefs_off + 0x200 + off)
                icon = f.read(size)
        if code is None:
            sys.exit("no .code in the ExeFS")
    if compressed:
        code = blz_decompress(code)
    if hashlib.sha256(code).hexdigest() != CODE_SHA256:
        version, revision = struct.unpack_from("<HH", ncsd, 0x310)
        sys.exit(f"wrong revision: {rom.name} is the right game, but its code isn't Rev 1's (or is modified or "
                 f"damaged); its header says version {version >> 10}.{version >> 4 & 63}.{version & 15}, "
                 f"card revision {revision}; {WANTED}")
    build.mkdir(parents=True, exist_ok=True)
    (build / "code.bin").write_bytes(code)
    if icon:
        (build / "icon.smdh").write_bytes(icon)
    layout = {"title": title, "program_id": program_id, "segments": segs, "bss": bss, "code_size": len(code)}
    (build / "layout.json").write_text(json.dumps(layout, indent=2))
    print(f"{title} {program_id}: {len(code):#x} bytes of code -> {build / 'code.bin'}")
    for name, s in segs.items():
        print(f"  {name:4} {s['address']:#010x} size {s['size']:#x}")


if __name__ == "__main__":
    main()
