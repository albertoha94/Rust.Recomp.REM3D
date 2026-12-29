# Resident Evil: The Mercenaries 3D Recomp

A native PC port of **Resident Evil: The Mercenaries 3D** (3DS, USA, Rev 1, title 0004000000035900). The build
recompiles the game's own ARM code on your computer, from your own copy of the game, with
[3dsrecomp](https://github.com/fearkov/3dsrecomp), and runs it natively on [zakuro](https://github.com/fearkov/zakuro)
for graphics, sound and the console's services. Written in Rust (launcher), with C patches to the game.

| System | Status |
|---|---|
| Windows | ✅ Runs: release `.zip` (0.5.0), or built from source |
| Steam Deck | ✅ Runs: release `.AppImage` (0.5.0) |
| Linux, other than a Steam Deck | ⚠️ The same `.AppImage` (x86-64, glibc 2.39 or newer); not tested yet |
| Mac with Apple Silicon (M1 or later) | ✅ Runs: release `.dmg` (0.5.0), macOS 12 or later; tested on one M1 MacBook Air with macOS 15 |
| Mac with an Intel processor | ❌ Not supported |

**This repository contains no part of the game.** You need your own decrypted dump: see "Download and play" below.

| | |
|---|---|
| ![Title screen](docs/images/01_title.jpg) | ![Main menu](docs/images/02_hub.jpg) |
| ![A mission](docs/images/05_gameplay_muzzle_flash.jpg) | ![Inventory on Tab](docs/images/06_inventory_skills.jpg) |
| ![Mission select](docs/images/03_mission_select.jpg) | ![Controls on F1](docs/images/07_help_type_a_keyboard.jpg) |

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
| Saves and settings in `%APPDATA%\REM3D` (Steam Deck: `~/.local/share/REM3D`, Mac: `~/Library/Application Support/REM3D`) | ✅ Tested |
| Upscaled textures: the setup makes the game's textures and menu pictures 4 times as wide and high, on your PC, from your copy; `--graphics original` turns them off | ✅ Tested |
| RECOMP SETTINGS (OPTIONS, from the title and the pause): window, upscaled or original graphics, resolution (Auto fits your screen), 30 or 60 fps, overall volume | ✅ Tested |
| Its other pages: MORE (language, mute, frame rate display, renderer, widescreen, info for a bug report), CAMERA AND AIM, CONTROLLER, KEYBOARD AND MOUSE | ✅ Tested |
| No dots over the 3D picture: the 3DS's dot pattern is off, and dark scenes keep all their colours | ✅ Tested in automated runs |
| A failed save keeps the old one, and the game says so instead of hanging | ✅ Tested |

### Menus

| Feature | Status |
|---|---|
| Our own loading screen: the mission, its stage and who goes with which weapons and skills; loads take no longer | ✅ Tested |
| Our own save messages, in one window with PC wording; a notice such as "Saved." goes by itself after 1 s | ✅ Tested |
| The intro plays full screen, without the touch screen's popup | ✅ Tested |
| Our own title menu, drawn from the game's art: PRESS START, NEW GAME / CONTINUE, THE MERCENARIES / OPTIONS | ✅ Tested |
| Our own options menu: CONTROL (with Details showing your keys), GAME, AUDIO, DEFAULT; from the title and the pause menu | ✅ Tested |
| Screens fade in and out, never pop | ✅ Tested |
| Mouse: point at a row and click; drag, click or wheel the volume bars | ✅ Tested |
| Actions bar (bottom left): what each key, mouse button or controller button does on the screen, for the device you last used | ✅ Tested |
| B / Esc goes back; on the title it asks before quitting | ✅ Tested |
| Help screen (F1 / View): the controls of your control type, with your own keys, for the device you last used | ✅ Tested |
| Esc opens and closes the pause in a mission | ✅ Tested |
| A mission pauses by itself when the window loses focus (Alt+Tab, minimise, another window) or the controller in use is unplugged; the controller does nothing while the window is in the background | ✅ Tested |
| The game's prompts show the controller button that answers them, with your bindings: A for the action in TYPE A, the swapped Xbox letter in TYPE B and D, L / R and the D-pad in TYPE C | ✅ Tested in TYPE A; ⚠️ TYPE B, C and D not tested yet |
| On the keyboard the game's prompts show the key instead, drawn in the game's disc style in the disc's place: E for the action (pick up, time bonus, jump down, the item panel) and for a grab's Y, the bound key or mouse button for other grab letters (Q, R, T), Shift and 1-4 in TYPE C; on the controller the item panel's fixed Y shows the button that picks up (A in TYPE A) | ✅ Tested in TYPE A; ⚠️ TYPE B, C and D not tested yet |
| Signal wheel in TYPE A: hold B (keyboard: T) a moment in a mission to see which D-pad direction (1 2 3 4) sends which signal | ✅ Tested |
| "Control scheme changed." and "Control disconnected" in the top corners in missions too, over everything, with the icon of the controller you use; one of another kind counts as a change; any controller unplugged shows it (only the one in use pauses), and with none left the prompts switch to the keyboard | ✅ Tested in 0.2.0; ⚠️ other controllers' icons only with simulated ones |
| Inventory grid on Tab in a mission: weapons, herb, grenades and skills; equip or use with E or a click; on the controller Y in TYPE A, A selects | ✅ Tested, proximity bombs too |
| Our own pause menu, with the mission and its stage: RESUME, RESTART, OPTIONS, QUIT and their questions; the mission stays in view, dimmed, and the screen only gets darker on the way out | ✅ Tested |
| Our own "Continue?": it starts on Yes, and buttons still being hammered don't answer it | ✅ Tested |
| Our own mission results: score, rank, gains and the skills in use with their progress on one screen; one press shows everything, the next goes on | ✅ Tested |
| Play Coins are earned by playing: 5 for every mission cleared, any mission, any number of times, up to 300 (a new player has 42). The results say so, the weapon sets show how many you have. A set costs 10, the special one 15, and is then there for every character | ✅ Tested |
| The instructor's lessons name your keys or your controller's buttons instead of the 3DS's | ✅ Tested in TYPE A; ⚠️ TYPE B, C and D only in automated runs |
| A medal won in a mission shows its name under the score | ✅ Tested |
| "F1 Help" and "Tab Inventory" shown for 8 s when a mission starts (keyboard and mouse) | ✅ Tested |

### Controls

| Feature | Status |
|---|---|
| Xbox controller | ✅ Tested; on a Mac by USB cable (PowerA's wireless USB adapter does nothing there) |
| Steam Deck's own controls, with their names in Help, menus and prompts | ✅ Tested in Gaming Mode; the trackpads have no use of their own yet |
| PS5 and Switch Pro controllers: each shows its own buttons in every bar, on the help screen and in the game's prompts; on a Switch controller A (right) selects and B (bottom) goes back | ⚠️ Only tested with simulated ones |
| Switch 2 Pro controller, by USB cable only, with Steam closed | ⚠️ Not tested yet |
| Keyboard and mouse: W A S D, mouse buttons; every key and mouse button can be moved in RECOMP SETTINGS | ✅ Tested |
| Controller buttons can be moved in RECOMP SETTINGS: TYPE A has buttons of its own, TYPE B, C and D share a set; help, prompts, lessons and hints show the new ones | ✅ Tested in TYPE A; ⚠️ TYPE B, C and D only in automated runs |
| Aim speed sideways and up / down, for the mouse and for the controller; aim button and walk key held or pressed once | ✅ Aim button pressed once; ⚠️ the rest only in automated runs |
| Mouse wheel: changes weapon in every control type, zooms with a sniper scope up | ✅ Tested |
| Mouse aiming: hold the right button and the mouse aims, the same at 30 and 60 fps; the game's AIM SPEED applies | ✅ Tested |
| In missions the pointer is hidden and held in the window, so a click never leaves the game; it comes back on pause, menus and Alt+Tab | ✅ Tested |
| A pointer of our own, in the game's style, on every screen outside missions while you use the mouse | ✅ Tested |

## Download and play

For Windows 10 and 11, 64-bit, the Steam Deck and Macs with Apple Silicon (their steps are below). **0.4.0 was tested by hand
with CONTROL TYPE A, on keyboard and mouse, on an Xbox controller and on a Steam Deck.** What is new in 0.5.0 was tried by hand
on a Windows 11 PC, with keyboard, mouse and a controller. On the Steam Deck and the Mac it was only tested in automated runs. PS5 and Switch controllers were only tested with simulated ones, and TYPE B, C and D on a controller not by hand yet.
Please report what you find.

1. **Download** `Rust.Recomp.REM3D-v0.5.0-windows-x64.zip` from
   [Releases](https://github.com/albertoha94/Rust.Recomp.REM3D/releases) and unzip it into a folder of its own (in
   Downloads, for example). It holds no part of the game.
2. **Set it up, once:** double-click `rem3d-setup.exe` and pick your game file when it asks, or put the file beside
   it first, or give it the path in PowerShell:

   ```powershell
   .\rem3d-setup.exe "D:\Games\<your dump>.cci"
   ```

   The game file has to be a decrypted `.cci` (or `.3ds`) dump of *Resident Evil: The Mercenaries 3D*, **USA,
   Rev 1**, made from your own cartridge; the setup says so if it is another one. It copies the file into the
   `game` folder, takes the game's data files out of it, and recompiles the game's code on your PC with the
   bundled 3dsrecomp and clang. Last, it upscales the game's textures on your graphics card with the bundled
   Real-ESRGAN. In all about 15 minutes and 4.5 GB of free disk space, nothing downloaded; a slow graphics chip
   can take much longer for the textures, and the game can already be played meanwhile. If it is closed
   halfway, run it again: it goes on with what is left.

   `rem3d-setup.exe --no-textures` leaves the textures as they are (10 minutes, 3 GB); a later run without it
   adds them. Without Vulkan the game simply keeps its original textures.
3. **Play:** start `rem3d.exe`. Without a set-up game it offers to run the setup.

**On a Steam Deck**, in Desktop Mode:

1. **Download** `Rust.Recomp.REM3D-v0.5.0-linux-x86_64.AppImage` from the same page and allow it to run: right click >
   Properties > Permissions > Is executable.
2. **Start it** and choose your game file. It sets the game up as above, which takes **about an hour and a half** on a Deck and
   about 4 GB; keep it plugged in. If it is closed halfway, start it again: it goes on with what is left. Then the game starts by itself.
3. **For Gaming Mode:** right click the file > Add to Steam.

The game and your saves are in `~/.local/share/REM3D`; an update is a new `.AppImage` in the old one's place. Other Linux PCs
need glibc 2.39 or newer (Ubuntu 24.04, for example) and haven't been tested.

**On a Mac** with Apple Silicon (M1 or later) and macOS 12 or later, with about 5 GB of free disk space:

1. **Get Apple's Command Line Tools**, if you don't have them; the setup compiles the game with them. In Terminal:

   ```sh
   xcode-select --install
   ```
2. **Download** `Rust.Recomp.REM3D-v0.5.0-macos-arm64.dmg` from the same page, open it and drag "RE The Mercenaries 3D" into
   Applications. (The Mac `.zip` is for RecompLauncher.)
3. **Open it.** It isn't signed with an Apple developer certificate, so macOS refuses the first time. Click Done, go to **System
   Settings > Privacy & Security**, scroll down, click **Open Anyway** and confirm. You only do this once.
4. **Choose your game file.** The first setup takes **about an hour and a quarter** on an M1; keep the Mac plugged in. If it is
   closed halfway, start it again: it goes on with what is left. Then the game starts by itself.

The game and your saves are in `~/Library/Application Support/REM3D`. On a MacBook hold **fn** for F1, F5, F8 and F11.

**Known issue on a Mac:** with PowerA's wireless USB adapter the controller does nothing. Connect the controller by its USB cable.

The Mac version has been tested on one M1 MacBook Air (8 GB, macOS 15.4.1) only. Its first setup was run
automatically there, not yet by hand. macOS 12 to 14 and 26 and other Macs haven't been tested.

**Updating (Windows):** unzip the new version over the old folder, replacing its files, and keep the `game` folder. Start
`rem3d.exe`: if the new version needs it, it offers to run the setup, which makes only what changed, usually in a minute or two.
Updating from 0.1.0 takes the 10 minutes one last time, because 0.1.0 didn't keep what the setup needs for this.
The upscaled textures come with the setup too: if the game starts without them, run `rem3d-setup.exe` once.
`rem3d-setup.exe --force` makes everything again.

**Updating (Steam Deck and Mac):** put the new `.AppImage`, or the new app, in the old one's place and start it. It makes what changed by itself, then the
game starts. Your saves, settings and textures stay. macOS may refuse the new app once more: **Open Anyway** again.

**Upscaled or original textures:** the game uses the upscaled ones when the setup has made them. To see the game's
own, choose **OPTIONS > RECOMP SETTINGS > GRAPHICS: ORIGINAL** (or start it with `rem3d.exe --graphics original`).
The other start options, `--window fullscreen|windowed`, `--resolution auto|1-8`, `--frame-rate 30|60` and
`--volume 0-100`, win over that page for one run (it shows them as "Set at start"). A texture pack of your own (zakuro's `mods` folder) works with
both, and wins where it has a texture.

Your saves and settings go to `%APPDATA%\REM3D`, so they stay when you delete or replace the release folder. The
`game` folder holds your game and everything made from it: keep it to yourself.

**[RecompLauncher](https://recomplauncher.com):** each package carries the launcher's file (`recomplauncher.json`; on a Mac only the `.zip`).
Its Easy Setup asks for your game file, runs the setup and starts the game; saves and settings then go to the
launcher's data folder for the game (`rem3d.exe --data <folder>`). Its game page has Graphics, Window and Resolution; each
starts on **As set in the game**, which leaves them to RECOMP SETTINGS. Another choice wins over that page for the
run ("Set at start" there).

## Building it yourself

To build the port from source instead, from your own copy of the game. The build takes about 10 minutes on a
fast PC, plus the downloads.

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
  - [CMake](https://cmake.org/download/) (on the PATH), which builds SDL3, the controllers' library. With another Visual
    Studio than 2022, set `CMAKE_GENERATOR` to it first (`.cargo/config.toml` names 2022)
  - Optional, for a Switch 2 Pro controller over USB (not tested here yet): the Windows release of
    [libusb](https://github.com/libusb/libusb/releases) (1.0.30) unpacked into `build\libusb` before building, and its
    `VS2022\MS64\dll\libusb-1.0.dll` copied beside `rem3d.exe`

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

For the upscaled textures (optional, some minutes on a graphics card with Vulkan), unzip the portable
[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN/releases) for Windows (v0.2.5.0) and give its folder:

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1 -Textures -RealEsrgan "<its folder>"
```

### 5. Play

```powershell
.\launcher\target\release\rem3d.exe
```

It finds the dump in `File` by itself (or asks once). Window, graphics, resolution, frame rate and volume are in the game's
**OPTIONS > RECOMP SETTINGS**, on its first page. **Q** / **E** (Xbox **LB** / **RB**) turn to the others: MORE (language, mute,
frame rate display, renderer, widescreen, and **COPY INFO FOR A REPORT** for a bug report, without your name or
folders), CAMERA AND AIM, CONTROLLER, and KEYBOARD AND MOUSE.

If the game doesn't start or show properly, delete `settings.toml` (in the folder with your saves; `%APPDATA%\REM3D` on Windows).

**Keep the dump and `build\romfs`** after building: the game reads both every time it runs.

**Never share what you build.** `File\`, `build\`, `port\` and `rem3d.exe` hold the game or are made from it: they
are yours only. The same goes for saves, textures and dumps.

## Controls

These are the defaults. Every key and button but the fixed ones below can be moved in **OPTIONS > RECOMP SETTINGS**, on the pages
CONTROLLER and KEYBOARD AND MOUSE: select a control and press the new one within 5 seconds; if something else was on
it, the two change places. In missions, the
help screen (**F1**; **View** on an Xbox controller or the Steam Deck, **Create** on PS5, **Minus** on Switch) shows what each one does in your control type, with your
own bindings. It opens from the title, the main menu and in a mission, which goes on behind it (not from the pause).

| 3DS button | Keyboard / mouse | Xbox | PS5 | Switch | Steam Deck |
|---|---|---|---|---|---|
| Circle pad (move) | W A S D | left stick | left stick | left stick | left stick |
| R (ready weapon, hold) | right mouse | RB | R1 | R | R1 |
| Y (shoot; while not aiming, Action) | left mouse | X | Square | Y | X |
| A (use herb) | Q | B | Circle | A | B |
| B (reload; quick turn with S, but S twice in TYPE A on the keyboard) | R | A | Cross | B | A |
| X (signals: hold with 1-4) | T | Y | Triangle | X | Y |
| L (strafe with the circle pad) | Left Shift | LB | L1 | L | L1 |
| Walk (hold, with W A S D; TYPE A, B and C; RECOMP SETTINGS can make it one press) | Left Ctrl | push the stick lightly | push the stick lightly | push the stick lightly | push the stick lightly |
| D-pad up / right / down / left | 1 / 2 / 3 / 4 | D-pad | D-pad | D-pad | D-pad |
| ZL / ZR (the game doesn't use them) | Z / C | LT / RT | L2 / R2 | ZL / ZR | L2 / R2 |
| Previous / next weapon (controllers: only in TYPE C) | mouse wheel up / down; 1 / 3 too, but in TYPE C | LT / RT | L2 / R2 | ZL / ZR | L2 / R2 |
| Sniper scope: zoom in / out, TYPE A, B, D (controllers: B, D; TYPE A below) | mouse wheel up / down, or 1 / 3 | Y / B | Triangle / Circle | X / A | Y / B |
| Sniper scope: zoom in / out, TYPE C | mouse wheel up / down, or 1 / 3 | D-pad up / down | D-pad up / down | D-pad up / down | D-pad up / down |
| Use herb, only in TYPE C | F | right stick click | right stick click | right stick click | right stick click |
| Action (pick up, time bonus, jump down), never a shot | E | | | | |
| Start (pause) | P; **Esc** too, always | Menu | Options | Plus | Menu |
| Help | F1 | View | Create | Minus | View |
| Inventory grid (in a mission) | Tab | | | | |
| Save the moment / go back to it (one place) | F5 / F8 | | | | |

The mouse wheel changes weapon in every control type; with a sniper rifle's scope up it zooms instead, and never puts the
rifle away. The 3DS game's TYPE C changes weapons and uses the herb only on the touch screen, so the port gives it its weapon
and herb rows. Fixed: the wheel, Esc, F1, F5, F8, F11, and a controller's Start and Select. Enter, Space, Esc, Backspace and the arrows
always work in menus, whatever they do in a mission.
**E** is the game's Action (the shoot button while not aiming: Y, or R in TYPE C) and never shoots: it does nothing
while you aim. In TYPE A, **R** alone reloads, aiming or not (on the keyboard; S + R too), and never slows you down, **S** pressed twice is the quick turn, and
W A S D walk while the right mouse button aims, the mouse still aiming (Left Shift + W A S D is the strafe when not aiming).
Settings saved before 2026-12-20 move the herb from E to Q and the signals from Q to T by themselves, unless you had
put another button on Q or T.

**TYPE A on a controller** has a layout of its own in missions (the table's controller columns are TYPE B, C and D,
and TYPE A when you had moved one of these buttons before RECOMP SETTINGS had its CONTROLLER page, until you reset it there):

| TYPE A in a mission | Xbox | PS5 | Switch | Steam Deck |
|---|---|---|---|---|
| walk, rotate, run; while aiming, walk and strafe (it never aims then) | left stick | left stick | left stick | left stick |
| aim (hold); the right stick aims as well | LT | L2 | ZL | L2 |
| shoot, while aiming (alone it does nothing) | RT | R2 | ZR | R2 |
| Action (pick up, open, jump down), never a shot | A | Cross | A | A |
| reload, aiming or not; with the left stick held down, the quick turn | X | Square | Y | X |
| use the herb | RB | R1 | R | R1 |
| strafe, with the left stick | LB | L1 | L | L1 |
| signals: hold, with the D-pad (alone it does nothing; held a moment, it shows which direction sends which) | B | Circle | B | B |
| a grab's prompt ("Break Free") | press the button you see | press the button you see | press the button you see | press the button you see |
| taunt | right stick click | right stick click | right stick click | right stick click |
| grenade: from a weapon the first kind, again for the other kind | D-pad left | D-pad left | D-pad left | D-pad left |
| change weapon; Wesker's dash | D-pad up / down; right | D-pad up / down; right | D-pad up / down; right | D-pad up / down; right |
| sniper scope: zoom in / out | D-pad up / down | D-pad up / down | D-pad up / down | D-pad up / down |
| inventory grid: D-pad or left stick move, **A** (Cross) selects, **B** (Circle) or the same button closes | Y | Triangle | X | Y |
| pause, help | Menu, View | Options, Create | Plus, Minus | Menu, View |

In every menu, **Enter** or **Space** selects, **Esc** or **Backspace** goes back, and the arrows or W A S D move.
On a controller, **A** (PS5 **Cross**) selects and **B** (PS5 **Circle**) goes back: the buttons with those letters, so on a
Switch controller the right one selects.
DUO is off for now: its button on the main menu is dimmed, and MISSION SELECT stays on SOLO.
In CHARACTER SELECT, **Z** / **C** / **F** / **Q** (Xbox **LB** / **RB** / **X** / **Y**, PS5 **L1** / **R1** / **Square** / **Triangle**,
Switch **L** / **R** / **Y** / **X**, Steam Deck **L1** / **R1** / **X** / **Y**) open weapons, skills, costumes and the profile.
In MEDAL, **Q** / **E** (Xbox **LB** / **RB**, PS5 and Steam Deck **L1** / **R1**, Switch **L** / **R**) turn the pages.
In a mission, **Tab** opens the inventory: W A S D, the arrows or the mouse choose, **E** or a click puts
a weapon or a grenade in hand or uses the herb, **Tab** or **Esc** closes it. Under it the game takes no keys. The mission goes on meanwhile. Tab does
nothing elsewhere. Tab also goes from the help screen to the inventory in a mission.

## Options for testing

| Environment variable | |
|---|---|
| `REM3D_WINDOWED=1` | start in a window |
| `REM3D_DEVICE=xbox` (`ps5`, `switch`, `deck`) | takes every controller as that one: its labels and its A and B |
| `ZAKURO_PADS=gilrs` | reads the controllers as 0.2.0 did, not through SDL3 |
| `ZAKURO_INPUT_LOG=<file>` | logs what the game gets from the keys and the controllers |
| `REM3D_FOCUS_PAUSE=0` | a mission doesn't pause when the window loses focus |
| `REM3D_DITHER=1` | the 3DS's dot pattern over the picture, and its 16-bit colours; `REM3D_DITHER = true` under `[frontend]` in `settings.toml` keeps it on |
| `REM3D_WEAPON_LOG=<file>` | logs the weapon in hand, the wheel and TYPE C's own controls, and the scope's zoom |
| `REM3D_COINS_LOG=<file>` | logs every change of the Play Coins |
| `REM3D_WHEEL_LOG=<file>` | logs the signal wheel: the gestures the game starts, and (`<file>.launcher.log`) when the wheel shows and goes |
| `REM3D_OWN_MENUS=0` | the game's own menus instead of ours |
| `REM3D_TEXTURES=<folder>` | where the setup's `textures.version` and `textures` are (default `build`, or `game` beside `rem3d.exe`) |
| `REM3D_ROMFS=<folder>` | where the extracted data files are (default `build\romfs`, or `romfs` or `game\romfs` beside `rem3d.exe`) |

## Layout

| Path | What |
|---|---|
| `build.ps1` | builds everything, data files included; see its header for `-Recompile`, `-Overrides`, `-Textures` and `-Symbols` |
| `package.ps1`, `tools/release/package-unix.sh` | make the Windows zip, and the Steam Deck `.AppImage` or the Mac `.dmg` and `.zip` (`build/release`), with `setup/` and a compiler for it |
| `setup/` | builds `rem3d-setup.exe`, the release's setup: it recompiles the game and upscales its textures on the player's PC |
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
- Built at compile time, not stored here: the crates in `launcher/Cargo.lock` and `setup/Cargo.lock`, under their own
  licences.
- [SDL3](https://github.com/libsdl-org/SDL) (zlib licence) reads the controllers; it's built from source into `rem3d.exe`.
  [libusb](https://github.com/libusb/libusb) (LGPL-2.1) is a DLL of its own beside it in the Windows zip, for a
  Switch 2 Pro controller over USB; another build of it can take its place, and the game runs without it.
- The PS5, Switch and Steam Deck pictures (`launcher/art/`) are drawings of ours. PlayStation, Nintendo Switch, Xbox and
  Steam Deck belong to their owners, who have nothing to do with this project.
- The Steam Deck package holds [Zig](https://ziglang.org) (MIT), as the setup's compiler, and Real-ESRGAN.
- The Mac app holds [MoltenVK](https://github.com/KhronosGroup/MoltenVK) (Apache-2.0), libusb as a library of its own, and Real-ESRGAN.
- The Windows zip also holds clang and lld from [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) (Apache-2.0 with
  LLVM exceptions, and MinGW-w64's licences), and [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN)
  (BSD-3-Clause), for the setup; its `THIRD-PARTY.txt` lists everything.
- Resident Evil: The Mercenaries 3D and everything in it belong to Capcom. This repository holds none of it, and it
  is not affiliated with or endorsed by Capcom.
