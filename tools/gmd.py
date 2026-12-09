"""The game's .gmd message files (MT Framework Mobile) as label = text.

Header: "GMD\\0", version, language, then at 0x0C: label count, string count,
labels' size, strings' size, name length; the file's name follows at 0x20
(NUL-ended, padded to 4). Then one 8-byte entry a label: u32 string index,
u32 (a hash or pointer). The labels (NUL-separated) and then the strings
(UTF-8, NUL-separated) end the file.

usage: python tools/gmd.py <file.gmd> [label regex]
"""
import re
import struct
import sys
from pathlib import Path


def read(path: Path) -> dict:
    data = path.read_bytes()
    if data[:4] != b"GMD\0":
        raise ValueError("not a GMD file")
    labels_n, _, labels_size, strings_size, name_len = struct.unpack_from("<5I", data, 0x0C)
    entries = 0x20 + ((name_len + 1 + 3) & ~3)
    strings = data[len(data) - strings_size:].split(b"\0")
    labels = data[len(data) - strings_size - labels_size:len(data) - strings_size].split(b"\0")
    out = {}
    for i in range(labels_n):
        index = struct.unpack_from("<I", data, entries + i * 8)[0]
        if index < len(strings):
            out[labels[i].decode("utf-8", "replace")] = strings[index].decode("utf-8", "replace")
    return out


def main() -> None:
    messages = read(Path(sys.argv[1]))
    pattern = re.compile(sys.argv[2]) if len(sys.argv) > 2 else None
    for label, text in messages.items():
        if pattern is None or pattern.search(label):
            print(f"{label} = {text!r}")


if __name__ == "__main__":
    main()
