# Resident Evil: The Mercenaries 3D Recomp

A native PC port of **Resident Evil: The Mercenaries 3D** (3DS, USA, Rev 1, title 0004000000035900). The build
recompiles the game's own ARM code on your computer, from your own copy of the game, with
[3dsrecomp](https://github.com/fearkov/3dsrecomp), and runs it natively on [zakuro](https://github.com/fearkov/zakuro)
for graphics, sound and the console's services. Written in Rust (launcher), with C patches to the game.

| System | Status |
|---|---|
| Windows | ✅ Runs |
| Linux / macOS | ❌ The build script is Windows only |

**This repository contains no part of the game.** You need your own decrypted dump: see "Installing it" below.

## Features

✅ Tested: checked in real runs, by script or by hand. ⚠️ Not tested yet: please report what you find.

### Main features

| Feature | Status |
|---|---|
| Native recompiled game, from the title through the missions | ✅ Tested |
| Full screen, top screen only: the touch screen never has to be called up; its menus pop up by themselves over a dimmed top screen | ✅ Tested |
| Widescreen 16:9: a wider view of the stage | ✅ Tested |
| HUD at the screen edges in widescreen | ✅ Tested |
| Minimap on the top screen during missions (the skills are in the inventory grid) | ✅ Tested |
| 60 fps, at the game's normal speed | ✅ Tested |
| The game's files read straight from disk (easy to mod) | ✅ Tested |
| Saves and settings in `%APPDATA%\REM3D` | ✅ Tested |

### Menus

| Feature | Status |
|---|---|
| Our own title menu, drawn from the game's art: PRESS START, NEW GAME / CONTINUE, THE MERCENARIES / OPTIONS | ✅ Tested |
| Our own options menu: CONTROL (with Details showing your keys), GAME, AUDIO, DEFAULT; from the title and the pause menu | ✅ Tested |
| Screens fade in and out, never pop | ✅ Tested |
| Mouse: point at a row and click; drag, click or wheel the volume bars | ✅ Tested |
| Actions bar (bottom left): what each key, mouse button or controller button does on the screen, for the device you last used | ✅ Tested |
| B / Esc goes back; on the title it asks before quitting | ✅ Tested |
| Help screen (F1 / View): the controls of your control type, with your own keys, for the device you last used | ✅ Tested |
| Esc opens and closes the pause in a mission | ✅ Tested |
| Inventory grid on Tab in a mission: weapons, herb, grenades and skills; equip or use with E or a click (keyboard and mouse for now) | ⚠️ Not tested yet |
| "F1 Help" shown for 8 s when a mission starts (keyboard and mouse) | ⚠️ Not tested yet |

### Controls

| Feature | Status |
|---|---|
| Xbox controller | ✅ Tested |
| Keyboard and mouse: W A S D, mouse buttons, rebindable (F2) | ✅ Tested |
| Mouse aiming: hold the right button and the mouse aims, the same at 30 and 60 fps; the game's AIM SPEED applies | ✅ Tested |
| In missions the pointer is hidden and held in the window, so a click never leaves the game; it comes back on pause, menus and Alt+Tab | ✅ Tested |
| A pointer of our own, in the game's style, on every screen outside missions while you use the mouse | ✅ Tested |

## Installing it

There is no ready-made release yet: you build the port from your own copy of the game. The build takes about
10 minutes on a fast PC, plus the downloads.

### 1. What you need

- **The game:** a decrypted `.cci` (or `.3ds`) dump of *Resident Evil: The Mercenaries 3D*, **USA, Rev 1**, made
  from your own cartridge.
- **About 5 GB of free disk space**, plus the tools.
- **Tools:**
  - [Rust](https://rustup.rs) 1.95 or newer (MSVC toolchain; `rustup update` if yours is older) and the Visual
    Studio Build Tools (C++)
  - [LLVM](https://github.com/llvm/llvm-project/releases) installed in `C:\Program Files\LLVM` (clang and llvm-ar)
  - [Python 3](https://www.python.org/downloads/) (on the PATH)
  - [Git](https://git-scm.com/downloads)

Then open a **new** PowerShell window, so it finds them, and install 3dsrecomp (the version this port is tested with):

```powershell
cargo install --git https://github.com/fearkov/3dsrecomp --rev d143f2c51834bd89f32c0ac79465f1855d7d6f8e
```

### 2. Get the code

```powershell
git clone https://github.com/albertoha94/Rust.Recomp.REM3D.git
```

```powershell
cd Rust.Recomp.REM3D
```

zakuro goes inside it, with this port's changes from `patches/` on a `rem3d` branch:

```powershell
git clone https://github.com/fearkov/zakuro.git zakuro
```

```powershell
git -C zakuro checkout -b rem3d v0.2.33
```

```powershell
git -C zakuro -c user.name=player -c user.email=player@localhost am (Get-ChildItem patches\*.patch).FullName
```

### 3. Put the game in

Make a `File` folder in the project and copy your dump into it.

### 4. Build

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1 -Recompile -Rom "File\<your dump>.cci"
```

The first build makes a Python environment in `.venv` (it installs `capstone`), pulls the code and the game's data
files out of your dump (into `build\romfs`, which the port and its menus read from disk), recompiles the code and
builds `rem3d.exe`.

### 5. Play

```powershell
.\launcher\target\release\rem3d.exe
```

It finds the dump in `File` by itself (or asks once). **F2** opens zakuro's menu; choose **Settings** there. The
port's own options come first (widescreen, 60 fps, HUD at the edges, map on the top screen) and take
effect the next time the game starts. Graphics, sound and controls are further down.

**Keep the dump and `build\romfs`** after building: the game reads both every time it runs.

**Never share what you build.** `File\`, `build\`, `port\` and `rem3d.exe` hold the game or are made from it: they
are yours only. The same goes for saves, textures and dumps.

## Controls

Keyboard and mouse defaults, all rebindable in **F2** → **Settings** → controls. In missions, the
help screen (**F1**, or **View** on an Xbox controller) shows what each one does in your control type, with your
own bindings. It opens from the title, the main menu and in a mission, which goes on behind it (not from the pause).

| 3DS button | Keyboard / mouse | Xbox controller |
|---|---|---|
| Circle pad (move) | W A S D | left stick |
| R (ready weapon, hold) | right mouse | RB |
| Y (shoot; while not aiming, Action) | left mouse | X |
| A (use herb) | Q | B |
| B (reload; quick turn with S, but S twice in TYPE A on the keyboard) | R | A |
| X (signals: hold with 1-4) | T | Y |
| L (strafe with the circle pad) | Left Shift | LB |
| D-pad up / right / down / left | 1 / 2 / 3 / 4 | D-pad |
| ZL / ZR (the game doesn't use them) | Z / C | LT / RT |
| Previous / next weapon, only in TYPE C | mouse wheel up / down | LT / RT |
| Use herb, only in TYPE C | F | right stick click |
| Action (pick up, time bonus, jump down), never a shot | E | |
| Start (pause) | P; **Esc** too, always | Menu |
| Help | F1 | View |
| Inventory grid (in a mission) | Tab | |
| Select (the game doesn't use it) | Backspace | |

The 3DS game's TYPE C changes weapons and uses the herb only on the touch screen, so the port gives it those two rows
of its own. They can't be moved, but if you bind one of them to another button, your binding wins.
**E** is the game's Action (the shoot button while not aiming: Y, or R in TYPE C) and never shoots: it does nothing
while you aim. In TYPE A, **R** alone reloads, aiming or not (on the keyboard; S + R too), **S** pressed twice is the quick turn, and
W A S D walk while the right mouse button aims, the mouse still aiming (Left Shift + W A S D is the strafe when not aiming).
Settings saved before 2026-12-20 move the herb from E to Q and the signals from Q to T by themselves, unless you had
put another button on Q or T.

In every menu, **Enter** or **Space** selects, **Esc** or **Backspace** goes back, and the arrows or W A S D move.
On an Xbox controller, **A** selects and **B** goes back.
DUO is off for now: its button on the main menu is dimmed, and MISSION SELECT stays on SOLO.
In CHARACTER SELECT, **Z** / **C** / **F** / **Q** (Xbox **LB** / **RB** / **X** / **Y**) open weapons, skills, costumes and the profile.
In MEDAL, **Q** / **E** (Xbox **LB** / **RB**) turn the pages.
In a mission, **Tab** opens the inventory: W A S D, the arrows or the mouse choose, **E** or a click puts
a weapon or a grenade in hand or uses the herb, **Tab** or **Esc** closes it. Under it the game takes no keys. The mission goes on meanwhile. Tab is
zakuro's hold-to-fast-forward everywhere else, as before. Tab also goes from the help screen to the inventory in a mission.

## Options for testing

| Environment variable | |
|---|---|
| `REM3D_WINDOWED=1` | start in a window |
| `REM3D_OWN_MENUS=0` | the game's own menus instead of ours |
| `REM3D_ROMFS=<folder>` | where the extracted data files are (default `build\romfs`, or `romfs` beside `rem3d.exe`) |

## Layout

| Path | What |
|---|---|
| `build.ps1` | builds everything, data files included; see its header for `-Recompile`, `-Overrides` and `-Symbols` |
| `launcher/` | builds `rem3d.exe`: the game with zakuro as its engine, our menus, settings and icon |
| `overrides/` | hand-written C replacing game functions (3dsrecomp overrides) |
| `patches/` | our zakuro changes, also on the `rem3d` branch of the `zakuro/` clone |
| `tools/extract.py`, `tools/romfs.py` | pull the code and the data files out of the dump |
| `tools/symbols.py` | recovers MT Framework classes and names functions (`build/symbols.csv`) |
| `tools/manual_symbols.csv` | names worked out by hand, which win over generated ones |
| `tools/ghidra_import_symbols.py` | loads `symbols.csv` into Ghidra |
| `zakuro/`, `port/`, `build/`, `File/` | zakuro's clone, and everything made from the game (not tracked) |

How the port works and what comes next: [PORT_ROADMAP.md](PORT_ROADMAP.md).

## Licences and credits

- This project's code: MIT, see `LICENSE`.
- [3dsrecomp](https://github.com/fearkov/3dsrecomp) recompiles the game's code; [zakuro](https://github.com/fearkov/zakuro)
  (MIT) runs it. Our changes to zakuro are in `patches/`, under zakuro's licence.
- Built at compile time, not stored here: the crates in `launcher/Cargo.lock`, under their own licences.
- Resident Evil: The Mercenaries 3D and everything in it belong to Capcom. This repository holds none of it, and it
  is not affiliated with or endorsed by Capcom.
