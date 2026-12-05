# RE: The Mercenaries 3D — PC port

Work toward a native PC version of *Resident Evil: The Mercenaries 3D* (3DS,
USA Rev 1, title 0004000000035900). It is built with
[3dsrecomp](https://github.com/fearkov/3dsrecomp) and
[zakuro](https://github.com/fearkov/zakuro). See [PORT_ROADMAP.md](PORT_ROADMAP.md).

No game code or data is in this repository. You need your own decrypted dump
in `File/`.

## Layout

| Path | What |
|---|---|
| `build.ps1` | builds everything; see the header for the options |
| `tools/extract.py` | pulls the executable code out of the dump into `build/` |
| `tools/symbols.py` | recovers MT Framework classes and names functions, writing `build/classes.json` and `build/symbols.csv` |
| `tools/manual_symbols.csv` | names worked out by hand, which win over generated ones |
| `tools/ghidra_import_symbols.py` | loads `symbols.csv` into Ghidra |
| `overrides/` | hand-written C replacing game functions (3dsrecomp overrides) |
| `launcher/` | builds rem3d.exe: the game with zakuro as its engine, its own settings and icon |
| `patches/` | our zakuro changes, also on the `rem3d` branch of the `zakuro/` clone |
| `zakuro/` | zakuro clone, branch `rem3d` (not tracked here) |
| `port/`, `build/` | generated from the game (not tracked) |

## Setup

1. Install Rust, LLVM (clang + llvm-ar), Python 3, and `cargo install --git https://github.com/fearkov/3dsrecomp`.
2. Clone zakuro into `zakuro/`, create branch `rem3d`, and `git am patches/*.patch`.
3. Put the decrypted `.cci` in `File/`.
4. Run `.\build.ps1 -Recompile`.
5. Run `port\target\release\rem3d.exe <path to the .cci>`.
