"""Checks that a release's program has our icon and no other, byte for byte: any other could only be
the game's, which a release must not hold.

  python exe-icon.py <the .ico> <program.exe>...
"""
import struct
import sys


def ico_pictures(ico):
    kind, count = struct.unpack_from("<HH", ico, 2)
    if kind != 1 or not count:
        sys.exit(f"{sys.argv[1]} is not an .ico")
    entries = [struct.unpack_from("<8sII", ico, 6 + 16 * i) for i in range(count)]
    return [(head, ico[at:at + size]) for head, size, at in entries]


def resources(exe):
    """every resource of a program: its kind, its name and its bytes"""
    pe = struct.unpack_from("<I", exe, 0x3C)[0]
    if exe[pe:pe + 4] != b"PE\0\0":
        raise ValueError("not a program")
    sections, optional = struct.unpack_from("<H12xH", exe, pe + 6)
    # (the third of the optional header's directories, 112 bytes into it in a 64-bit program)
    if struct.unpack_from("<H", exe, pe + 24)[0] != 0x20B:
        raise ValueError("not a 64-bit program")
    root = struct.unpack_from("<I", exe, pe + 24 + 112 + 2 * 8)[0]
    table = [struct.unpack_from("<4I", exe, pe + 24 + optional + 40 * i + 8) for i in range(sections)]

    def place(rva):
        for size, start, raw_size, raw in table:
            if start <= rva < start + max(size, raw_size):
                return raw + rva - start
        raise ValueError("a resource outside the program")

    if not root:
        return []
    base, found = place(root), []

    def walk(at, path):
        names, numbers = struct.unpack_from("<HH", exe, base + at + 12)
        for i in range(names + numbers):
            name, to = struct.unpack_from("<II", exe, base + at + 16 + 8 * i)
            if to >> 31:
                walk(to & 0x7FFFFFFF, path + [name])
            else:
                rva, size = struct.unpack_from("<II", exe, base + to)
                found.append((path[0], (path + [name])[1], exe[place(rva):place(rva) + size]))

    walk(0, [])
    return found


# the kinds of resource that are pictures: cursor, bitmap, icon, and the lists of cursors and icons
PICTURES = {1: "cursor", 2: "bitmap", 3: "icon", 12: "cursor list", 14: "icon list"}

with open(sys.argv[1], "rb") as file:
    ours = ico_pictures(file.read())
for program in sys.argv[2:]:
    with open(program, "rb") as file:
        found = [r for r in resources(file.read()) if r[0] in PICTURES]
    lists = [data for kind, _, data in found if kind == 14]
    icons = {name: data for kind, name, data in found if kind == 3}
    if not lists:
        sys.exit(f"{program} has no icon: it has to have {sys.argv[1]}")
    others = [PICTURES[kind] for kind, _, _ in found if kind not in (3, 14)]
    if others or len(lists) != 1 or len(icons) != len(ours):
        sys.exit(f"{program} has {len(lists)} icons of {len(icons)} pictures and {others or 'nothing'} else, not just {sys.argv[1]}: is the game's in it?")
    count = struct.unpack_from("<H", lists[0], 4)[0]
    theirs = [struct.unpack_from("<8s4xH", lists[0], 6 + 14 * i) for i in range(count)]
    if [(head, icons.get(name)) for head, name in theirs] != ours:
        sys.exit(f"{program} has another icon than {sys.argv[1]}: is it the game's?")
    print(f"{program}: only our icon, {count} pictures")
