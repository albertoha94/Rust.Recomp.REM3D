"""Extract the game's RomFS (its data files) from a decrypted .cci/.3ds dump.

usage: python tools/romfs.py <rom.cci> [out dir, default build/romfs]
"""
import struct
import sys
from pathlib import Path

MEDIA = 0x200
NONE = 0xFFFFFFFF


def main() -> None:
    rom = Path(sys.argv[1])
    out = Path(sys.argv[2] if len(sys.argv) > 2 else "build/romfs")
    with rom.open("rb") as f:
        ncsd = f.read(0x200)
        if ncsd[0x100:0x104] != b"NCSD":
            sys.exit("not an NCSD (.cci/.3ds) image")
        part0 = struct.unpack_from("<I", ncsd, 0x120)[0] * MEDIA
        f.seek(part0)
        ncch = f.read(0x200)
        if not ncch[0x18F] & 4:
            sys.exit("the dump is encrypted; decrypt it first")
        romfs = part0 + struct.unpack_from("<I", ncch, 0x1B0)[0] * MEDIA
        f.seek(romfs)
        ivfc = f.read(0x60)
        if ivfc[:4] != b"IVFC":
            sys.exit("no IVFC header at the RomFS")
        master_hash = struct.unpack_from("<I", ivfc, 0x08)[0]
        l3_block = 1 << struct.unpack_from("<I", ivfc, 0x4C)[0]
        level3 = romfs + ((0x60 + master_hash + l3_block - 1) & ~(l3_block - 1))
        f.seek(level3)
        hdr = struct.unpack("<10I", f.read(0x28))
        dir_meta_off, dir_meta_len = hdr[3], hdr[4]
        file_meta_off, file_meta_len = hdr[7], hdr[8]
        data_off = hdr[9]
        f.seek(level3 + dir_meta_off)
        dirs = f.read(dir_meta_len)
        f.seek(level3 + file_meta_off)
        files = f.read(file_meta_len)

        def name(blob, at, length):
            return blob[at:at + length].decode("utf-16-le")

        count = total = 0

        def walk_files(first, path: Path):
            nonlocal count, total
            fo = first
            while fo != NONE:
                _parent, sibling, off, size, _hnext, nlen = struct.unpack_from("<IIQQII", files, fo)
                target = path / name(files, fo + 0x20, nlen)
                target.parent.mkdir(parents=True, exist_ok=True)
                f.seek(level3 + data_off + off)
                with target.open("wb") as w:
                    left = size
                    while left:
                        chunk = f.read(min(left, 1 << 20))
                        w.write(chunk)
                        left -= len(chunk)
                count += 1
                total += size
                fo = sibling

        def walk_dir(do, path: Path):
            _parent, _sibling, child, first_file, _hnext, nlen = struct.unpack_from("<6I", dirs, do)
            here = path / name(dirs, do + 0x18, nlen) if nlen else path
            here.mkdir(parents=True, exist_ok=True)
            walk_files(first_file, here)
            c = child
            while c != NONE:
                walk_dir(c, here)
                c = struct.unpack_from("<I", dirs, c + 4)[0]

        walk_dir(0, out)
    print(f"{count} files, {total / 2**20:.1f} MiB -> {out}")


if __name__ == "__main__":
    main()
