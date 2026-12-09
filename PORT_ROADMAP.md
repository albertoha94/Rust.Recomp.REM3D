# RE: The Mercenaries 3D — PC port roadmap

Goal: move the game off the emulated 3DS, one subsystem at a time, keeping it
playable after every step.

## Where it stands (2026-12-05)

- `port/target/release/rem3d.exe`: the game's ARM code recompiled to x86-64
  by 3dsrecomp, linked with a patched zakuro.
- zakuro still pretends to be a 3DS underneath:
  - graphics: PICA200 GPU commands translated to Vulkan
  - sound: the DSP reimplemented in software
  - OS: services such as fs, hid, apt and gsp answered by zakuro
  - memory: the game sees the 3DS memory map
- Local zakuro patches, on the `rem3d` branch of `zakuro/` and in `patches/`:
  - `patches/0001-…`: the black-screen fix
  - `patches/0002-…`: top screen, with the touch screen shown on command

## Rules

- **The player never calls the touch screen up.** The port shows the top screen; the stick
  click / ` key toggle of zakuro's "on demand" layout is not part of it. When the game puts
  a menu on the touch screen, the port brings it up by itself over the top screen, which is
  dimmed behind it, and puts it away when the menu closes. Everything works with the
  controller. (Set 2026-12-06.)

## The method

3dsrecomp **overrides** replace any game function with hand-written C
(`RECOMP_OVERRIDE(addr)`; see 3dsrecomp's `docs/overrides.md`). That C is
linked into the same exe, so it can call PC code directly, such as a Rust or C
renderer, audio mixer or file loader.

- The rest of the game keeps running as recompiled code.
- Each replaced function can be checked against the original.
- Nothing has to be rewritten in one go.

The game is built on Capcom's **MT Framework Mobile**. It has engine layers
that sit right above the 3DS hardware, and those are where the cuts go:

| 3DS layer (zakuro emulates) | Engine layer above it (what we replace) |
|---|---|
| PICA200 GPU + gsp | `nDraw::*`: Buffer, IndexBuffer, InputLayout, Material*, BlendState, DepthStencilState, CommandCache; plus `sLtRender`, `sLtShader` |
| DSP audio | `sLtSound`, `sSoundManager`, `rSoundEngine`, `rLtSoundSourceADPCM`, `rLtSoundStreamRequest` |
| fs:USER / RomFS | `sResource`, `rArchive`, `sSaveData*` |
| hid, touch | `sPad`, `sGamePad`, `sLtHID`, `sKeyboard`, `sMouse` |
| apt, applets, cec, nwm (local play) | `sApplet`, `nApplet::*`, `sCec`, `sNetwork*` |

The binary still holds over 1,000 engine class names. Each sits next to a
pointer to a table of function addresses, apparently the class's vtable,
which lets us name functions automatically.

## Milestones

Every milestone ends with the game playable, compared against the previous build.

### M1: Project base and symbol map (do first, everything depends on it)

- Put the port project, overrides and tools under version control.
- Keep the zakuro patches on a branch.
- One script that rebuilds the whole port: regenerate, compile, cargo build.
- Symbol tool: read the class records to produce `symbols.csv`
  (address → `Class::method#slot`), and import it into Ghidra.
- Tag each function with its subsystem (draw, sound, resource, game logic).

### M2: Native file loading

**Done 2026-12-05.** `overrides/native_files.c` replaces nn::fs open/read/size/close. Files found in
`build/romfs` (from `tools/romfs.py`) are read on the PC; anything else, including saves, still goes
through the emulator. In testing, every `rom:` file loaded natively. Set `REM3D_FILES_LOG=1` to log
opens; `REM3D_ROMFS` points elsewhere.

- Extract the RomFS to a folder.
- Override the engine's file and archive layer to read `.arc` files from disk.
- Payoff: smallest step, proves overrides end to end, and makes modding easy
  (textures, models, text) by editing files.

### M3: Native audio

**Deferred 2026-12-05, after M4.** zakuro's DSP support turned out to be high-level already: it reads
the sound firmware's shared-memory voice structures and does all decoding and mixing in native Rust.
The only 3DS-shaped parts left are that data format and the 4.9 ms frame signal the game's sound
thread waits on. Replacing `nn::snd` would take several sessions and sound about the same. Smaller,
useful audio work when we return: replaceable music and voice streams (hook `rLtSoundStreamRequest`)
and 48 kHz output.

- Override the sound engine at its voice/stream level.
- Decode ADPCM and streams on the PC and mix through the PC's audio API.
- Payoff: no DSP emulation, PC-quality mixing, lower latency.

### M4: Renderer features through engine patches (re-scoped 2026-12-05)

What the mapping found:
- `sLtRender`'s frame renderer (around `0x6A0F2C`, from `sLtRender::vf6`) walks each frame's render
  passes and writes raw PICA commands into a stack buffer. The `nDraw` objects are mostly
  containers; drawing happens in that one function.
- Every material's shader is a PICA shader binary plus fixed-function combiner setup, in
  `system/ltshader/LtShaderPackage.lfx`.
- zakuro already offers 16:9 and 21:9 top-screen output for games patched to draw a wider view into
  the same 400x240 image, and renders at a multiple of the 3DS resolution.

A fully native renderer means replacing the frame renderer and rewriting every shader for Vulkan.
That is months of work, and widescreen, HUD layout and frame rate still come from the game's camera,
UI and timing code. So M4 gets the visible features by patching the engine, with zakuro still
translating the GPU:

1. **Widescreen 16:9**: patch the camera's aspect ratio and view culling, keep the HUD from
   stretching, and use zakuro's 16:9 top screen.
   **3D view done 2026-12-05.** `overrides/widescreen.c` overrides the shared perspective
   function `0x66DBBC` (far, near, fovy, aspect in s0–s3) and swaps 5:3 for 16:9 (`REM3D_ASPECT`:
   `16:9`, `21:9` or `off`). Set zakuro's Top screen shape to match.
   **HUD unstretched 2026-12-05.** `uGUI::vf22` (0x475DB8), which writes each 2D layer's
   pixel-to-clip transform, is rewritten in C with that transform narrowed toward the centre.
   Fixing the transform after the function returned made the HUD jitter, because the renderer
   sometimes read it first. HUD layers whose objects all sit at one side are moved out to
   that edge, measured from the object draws (`REM3D_HUD_ANCHOR=0` turns this off,
   `REM3D_GUI_LOG=1` logs each layer to the console, `REM3D_GUI_LOG=<file>` to a file).
   Full-screen 2D (title, main menu, medals, pause, results, fades) was checked in game on
   2026-12-06 and already fills the 16:9 width: nothing to do there.
2. **Single-screen HUD**: put the touch-screen information on the top screen through the GUI code.
   **Done 2026-12-05.** `overrides/single_screen.c` has zakuro draw the touch screen's minimap
   (top right) and skill slots (under the score) over the top screen, with faded edges, while
   the game draws `uGUI_CockpitSub` (vtable 0x87B994). The weapon grid stays on the touch
   screen, shown on demand. zakuro side: `patches/0003`. `REM3D_SINGLE_SCREEN=0` turns it off.
3. **60 fps**: make the game's timing framerate-independent.
   **Done 2026-12-06.** The engine already advances by a measured step (sMain::vf7 0x609790:
   mDeltaTime in units of 1/mFps). The game sets mFps 30 and caps at mMaxFps 30;
   `overrides/framerate.c` raises the cap to 60, giving 60 updates a second with steps of 0.5.
   User-tested in missions. `REM3D_60FPS=0` (launcher option) keeps 30; `REM3D_FPS_LOG=<file>`
   logs the timer.

A native renderer stays possible later (M4b), and these patches don't block it.

**Launcher (2026-12-05).** `launcher/` builds `rem3d.exe`: the recompiled game linked with zakuro,
shown as the game itself (`patches/0004`). It has the game's 3DS icon (`tools/icon.py`), its
own settings and saves in `%APPDATA%\REM3D` (zakuro's saves are copied on the first run), and
first-run defaults (top screen only at 16:9, fullscreen). It finds the .cci by itself. Its
widescreen, HUD-edge and single-screen options are at the top of the settings (Esc).
`REM3D_BACKGROUND=1` runs it out of sight for tests: window off the screens, never in front or
on the taskbar, muted, and the controller left alone.

### M5: The rest of the OS layer

- Input straight from SDL/XInput into `sPad`.
- Saves as plain PC files. **Already so (checked 2026-12-06):** zakuro keeps the save as
  `%APPDATA%\REM3D\user\savedata\0004000000035900\MER_SAVE.dat`, a plain file that can be
  copied or backed up.
- Threads and timers on the PC, with no emulated kernel.
- Drop the applet and local-play stubs.

### M6: Engine-level PC features

Built on M4:
- single-screen HUD layout, menus redesigned per screen
- 60 fps, which needs the game's timing logic made framerate-independent
- mouse aiming
- rebindable controls in-game

### M7: Our own menus, from the game's art (chosen 2026-12-06)

The game's menus are replaced one by one with our own UI. It is drawn on the PC at the window's
resolution, laid out for one 16:9 screen and a controller, and built from the game's own textures
and fonts. Until a menu has its replacement, the game's touch-screen version pops up by itself
(`overrides/menus.c`, see Rules).

1. **Assets.** `tools/tex.py` decodes the game's `.tex` textures (3DS tiled RGBA8, RGB8, 16-bit,
   A8, ETC1/ETC1A4) to PNG. All 93 under `id_merce/` decode: menu atlases, icons, fonts, title
   art. Still to do: read the `.gui` layouts (where each sprite sits in its atlas) and the
   `.gfd` font tables, so pieces and text can be drawn by name.
2. **Drawing.** zakuro already draws its own settings over the game with egui. A front-end hook
   lets the launcher draw our menus the same way, with the decoded textures.
3. **Bridge to the game.** For each menu, read the game's state (which menu is open, the cursor,
   its entries, what is unlocked), act on it through the game's own input (pad presses) or
   functions, and hide the game's own drawing of that menu.
4. **Order.** Title menu, options, the hub's main menu, mission select, character select,
   results and medals, pause.

Design (mocks in `screenshots/mock/m7/`, reviewed 2026-12-07): the title shows only its options
over the title art, no backdrop; options full screen with the game's header; the hub's main
menu spread to the width of the stage panel under it; pause entries in a band under PAUSED;
weapon quick select as the game's weapon panel, opened by holding LB or a D-pad press. In our
menus Xbox A selects and B goes back (the game's A and B), whatever the in-game mapping. The
hub's headset button is mission select.

**Title menu, step one (2026-12-09, waiting for the user's test).** PRESS START, NEW GAME /
CONTINUE and THE MERCENARIES / OPTIONS (/ CREDITS) are drawn by the launcher over the title art,
per mock 1; the game's own logic still runs them.
- Game side (`overrides/menus.c`): uTitleMerce's state is the byte at +0x17C (10-11 PRESS START,
  12-14 NEW GAME / CONTINUE, 18-19 the list, 20-26 leaving: game, options, credits), cursor
  +0x184, entries +0x18C, the list's 3rd entry (CREDITS) only with +0x194 bit 0; the full map is
  in the file. It hands view / cursor / entries to the launcher (`zakuro_frontend_set`), keeps the
  title's touch screen from popping up from state 8 on, and asks zakuro for menu input.
- zakuro: `set_frontend_painter` (egui, under zakuro's own menus, `zakuro::egui` re-exported),
  `zakuro_frontend_set` / `frontend_value`, `zakuro_menu_input_mark(flags)`: while marked, the
  controller's South/East (Xbox A/B) are the console's A/B whatever the bindings, flag 1 makes A
  also press Start (PRESS START only takes Start). The keyboard keeps its keys (X = A, Z = B).
- Launcher: `launcher/src/assets.rs` reads `.tex`, `.gfd` and `.gmd` from build\romfs at start
  (nothing bundled); `launcher/src/menus.rs` draws. Without the files the game's menus stay
  (`REM3D_OWN_MENUS=0` forces that).
- Differences from the mock, from the game: SPECIAL FEATURES (TITLE_05) is never on the game's
  list; B on the list goes back to PRESS START, as the game does.
- Mouse (2026-12-09, the user's ask after testing): hovering a row moves the game's cursor there
  (only when the mouse moved, so a still mouse never fights the controller), a left click on a
  row chooses it (A; on PRESS START, Start), a right click on a list's row is B. Off the rows the
  mouse does nothing. The launcher hit-tests the rows as drawn and leaves a request in zakuro
  slots 8 (row) and 9 (press), `view << 16 | press << 8 | row + 1`; `zakuro_frontend_take` empties
  them. `overrides/menus.c` (an override of the title's update, vf8) turns them into the game's
  own pad bits just before it reads them: up / down in sPad +0xA0, one a frame the shorter way
  round, until +0x184 is the row, then A / B / Start in +0x94, again each frame until the state
  byte changes (input is ignored while animations play), for at most 90 frames. So the game
  plays its move sound and keeps its cursor; +0x188 isn't touched (it's only set entering
  state 19). While our menu is up zakuro keeps mouse clicks off the touch screen and the right
  button from tilting. zakuro never hides the OS cursor, so it shows as before.
- No pointer arrow on the rows (the user, 2026-12-09: with the mouse it only confused); this
  overrides the handoff's "pointer always shown" for this port. Selection box and band stay.
  The handoff's pointer is the mouse cursor instead (the user, 2026-12-09): over our menu the OS
  cursor is hidden (egui `CursorIcon::None`) and the pointer drawn with its tip at the mouse,
  while the mouse was the last thing used. A key press, or a cursor / menu change the mouse
  didn't ask for (the controller), hides it until the mouse moves again; a cursor change within
  300 ms of a menu change is the game setting the menu up and doesn't count. The OS cursor
  comes back by itself when our menu goes, when the game pauses under zakuro's menu (no game
  frame for 150 ms) and over zakuro's windows.
- Backtrack (the user, 2026-12-09; the handoff's top-menu rule): B on PRESS START and NEW GAME /
  CONTINUE is Quit (the bar says so), on the list B still goes back to PRESS START as the game
  does. `overrides/menus.c` `title_quit` takes the B out of sPad +0x94 in states 10-13 before the
  game reads it (only when the title was in those states the call before as well, so the B that
  takes the list back to PRESS START can't also count; not while the attract movie plays,
  +0x194 bit 1) and bumps slot 4. Esc is B (see Keyboard below); Backspace also backs out in
  our menus (the launcher asks for a B press). A right click only goes back on a list row, so it
  never quits.
- Quit dialog (approved mock `6_quit.html` qa, 2026-12-09): the options DEFAULT dialog's look
  over the title dimmed 62 %: the 50_option tex_001 grey bar as header with QUIT (gmd `quit`)
  in orange OpticalA, "Quit game?" (`restart_txt_02`) in Font_eng, the game's Yes / No buttons
  (orange = focused, with the selection box), opening on No; actions bar Select / Back per
  device. The launcher runs it: presses come from `zakuro::take_menu_presses()` (presses only,
  any device by its bindings, the circle pad as the D-pad, so nothing repeats and the B that
  opened it is dropped), plus Space (confirm) and Backspace (cancel) from egui. Left / right
  move the focus; A / Start (X, Enter) / Space choose the focus; B / Z / Backspace / right click
  are No; mouse hover moves the focus only once the mouse moved with it open; a left click
  chooses the button under it. Yes calls `zakuro::quit()` (zakuro's own Quit: the event loop
  exits at the next frame). While it's open the launcher sets slot 10 and the vf8 override
  clears sPad +0x94 / +0xA0, so the title doesn't move; the menu stays where it was.
- Dialog fade and sounds (the user, 2026-12-09): the dim and the dialog fade in and out together
  over 0.2 s (the handoff's panel fade; it defines no dialog slide or scale), opacity only, the
  actions bar switching at once. A choice starts the fade out; it takes no input meanwhile and
  slot 10 stays set until it's gone (Yes quits then). Sounds are the title's own, played by the
  game: vf8 plays them with `0x5AC1D8(*0x8D58AC, id, title)`, 0xD moving, 0xE deciding, 0xC
  going back. The launcher ORs what it wants into slot 11 (1 move, 2 decide, 4 cancel); the vf8
  override takes it and calls the game's function (one a frame). Opening plays the cancel sound
  (the B the title would make), a focus change the move sound, Yes decide, No / B / right click
  cancel. Hover on the menu's rows already sounds: the game moves its cursor itself.
  Pitfall: a call into the game from an override can stop midway (budget out, an svc) and
  `recomp_call` returns RECOMP_STOPPED; the host later carries on and the callee returns to the
  link given, here vf8's own address, so the override runs again: `sound_call` keeps vf8's
  registers and puts them back then (the first try crashed at pc 0). Checked by forcing the
  budget to 1 before the call: every sound came back through that path and the title went on.
- Keyboard (the user, 2026-12-09: Enter Select, Esc Quit): A Enter, B Esc, Start P, X S, Y A,
  L Q, R W, Select Backspace, D-pad arrows, circle pad I/J/K/L, ZL 1, ZR 2, C-stick T/F/G/H.
  PRESS START takes Enter (A starts there, flag 1). Zakuro's menu moved to F2 (and the
  controller's Home); Esc still closes it. New zakuro `Frontend::menu_key` and
  `Frontend::key_update` (name, (button, old, new)...): at load each key moves only if still on
  its old one, once (`key_updates` in settings.toml), so the user's settings get A Enter, B Esc,
  Start P. The launcher's first-run defaults have the same. Keycaps say Enter / Esc / Back.
- The title's attract movie: 600 frames on PRESS START (+0x180, about 20 s) set +0x194 bit 1
  and the title movie plays, about 40 s, then PRESS START again. While the dialog is open the
  count is held at 300, so the movie can't start under it (it starts about 10 s after closing).
- Prompts follow the last device (handoff 5): `zakuro::input_scheme()`, keyboard for keys and
  the mouse, controller for its buttons, a stick past 0.25 or a trigger past half way; before any
  input the controller if one is plugged in. With the keyboard the actions bar shows keycaps
  (handoff 6.2) for the keys zakuro has the console's buttons on (`zakuro::console_key_name`,
  now Enter Select / Start, Esc Back / Quit), with a controller the Xbox buttons. The scheme
  icon is the keyboard or the controller (handoff 6.1 keyboard, drawn like the controller), and
  a change brings up "Control scheme changed." with the icon flashing for 2 s, gone after 2.5 s
  with a 0.5 s fade. A controller in use also hides the mouse pointer.
- Tests: `REM3D_PRESS="30000:start,33000:pad_a,..."` scripted presses (ms from start; console
  buttons a b x y l r start select up down left right, controller pad_a pad_b pad_x pad_y
  pad_start pad_up...; the mouse, read by the launcher: `move=960x840` in 1920x1080 menu units,
  `click`, `rclick`, joinable with `+`), with `REM3D_BACKGROUND=1` and `REM3D_MENU_DUMP=<file>`.
  `cargo test` in `launcher` checks the rows' hit-testing. The title's PRESS
  START is up about 22 s after launch. A window screenshot works even off screen (PrintWindow with
  PW_RENDERFULLCONTENT).
- Open: the intro's
  MT Framework logo still pops the touch screen up (title states 5-7, as before).

## What stays 3DS-shaped, and why

Game logic (AI, combat, missions) keeps running as recompiled ARM code, with
the 3DS memory layout behind it. Removing that means a full decompilation:
rewriting every function as readable C, as the SM64 and Zelda decomp projects
did. That is years of work.

The milestones above remove every part a player can notice (graphics, sound,
files, input, OS). After them, what remains is an implementation detail.
Individual functions can still be decompiled whenever it helps, such as the
timing code for 60 fps.

## Not to be shared

`port/`, the generated C, the extracted RomFS and the symbol map all come from
the game. They are for your own copy. Patches to zakuro and 3dsrecomp, and
our own code and tools, can be shared.
