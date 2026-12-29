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
   2026-12-06 and taken to fill the 16:9 width. Some didn't, see the next note.
   **Full-width pieces 2026-12-24.** The band behind MISSION START / MISSION OVER, the dark behind
   the death screen and "Continue?" and the bar behind the pause are 400 pixels wide on the 3DS,
   so narrowed they ended 3 % before the edges (14 % at 21:9). A piece, or a row of pieces side by
   side, that is 400 wide now gets the layer's transform without the narrowing. Full-screen
   textures (title, safety text) are pictures and keep their shape. The sniper scope's dark is a
   texture set round the rings: only its outer edges move out. The arrowheads at the pause bar's
   ends move with them, so they are off the screen again but for the slide.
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
   **Shots at half range, fixed 2026-12-19 (the user's report).** Not everything goes by the step:
   the weapons' move (0x58F3D8) took the whole velocity off a shot's range left but moved it by
   velocity x step, so at 60 fps bullets and launcher grenades stopped halfway, short of what the
   laser dot was on. Proved in the original code: one saved moment, one shot, only mMaxFps changed.
   `overrides/framerate.c` corrects the range left; 30 fps is as before. `REM3D_SHOT_LOG=<file>`
   logs every step of every shot. Look for such counters first when something is off at 60 only.
   Three more of them, fixed the same day (the user: "Fix all three"), each twice as fast at 60 before:
   the spin of thrown weapons (25 degrees a step, +0xE50), the Gatling man's gun (its pitch while raising
   it, following the player and bringing it back, 0x54FC8C) and the wait in Bui Kichwa's entrance (10 steps,
   0x544730). Their timing, shots and sounds already went by the step. The same log has all three,
   with the time: compare degrees and seconds at 60 and with `REM3D_FPS_MAX=30`.

A native renderer stays possible later (M4b), and these patches don't block it.

**Launcher (2026-12-05).** `launcher/` builds `rem3d.exe`: the recompiled game linked with zakuro,
shown as the game itself (`patches/0004`). It has the game's 3DS icon (`tools/icon.py`), its
own settings and saves in `%APPDATA%\REM3D` (zakuro's saves are copied on the first run), and
first-run defaults (top screen only at 16:9, fullscreen). It finds the .cci by itself. Its
widescreen, HUD-edge and single-screen options are at the top of the settings (Esc).
`REM3D_BACKGROUND=1` runs it out of sight for tests: window off the screens, never in front or
on the taskbar, muted, and the controller left alone.

**Effects (2026-12-19).** No particle was ever drawn: muzzle flash, blood, fire, explosions. The
game's particle geometry programs get a setup point first in each draw and keep the camera's matrix
in the temporary registers for the points after it; zakuro cleared them for every primitive, so each
particle came out as one point. zakuro now keeps them through a draw (`shader/mod.rs`,
`run_geometry_many`), as the console's one geometry unit does.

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
- mouse aiming (done in M7, 2026-12-10)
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
menu full screen, mission on the left and character on the right (mock 9, approved 2026-12-15,
replaces the first layout); pause entries in a band under PAUSED;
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
  row chooses it (A; on PRESS START, Start), the right button does nothing (2026-12-16, the user:
  it was B on the list). Off the rows the mouse does nothing. The launcher hit-tests the rows as drawn and leaves a request in zakuro
  slots 8 (row) and 9 (press), `view << 16 | press << 8 | row + 1`; `zakuro_frontend_take` empties
  them. `overrides/menus.c` (an override of the title's update, vf8) turns them into the game's
  own pad bits just before it reads them: up / down in sPad +0xA0, one a frame the shorter way
  round, until +0x184 is the row, then A / B / Start in +0x94, again each frame until the state
  byte changes (input is ignored while animations play), for at most 90 frames. So the game
  plays its move sound and keeps its cursor; +0x188 isn't touched (it's only set entering
  state 19). While our menu is up zakuro keeps mouse clicks off the touch screen and the right
  button from tilting.
- No pointer arrow on the rows (the user, 2026-12-09: with the mouse it only confused); this
  overrides the handoff's "pointer always shown" for this port. Selection box and band stay.
  The handoff's pointer is the mouse cursor instead (the user, 2026-12-09): over our menu the OS
  cursor is hidden (egui `CursorIcon::None`) and the pointer drawn with its tip at the mouse,
  while the mouse was the last thing used. A key press, or a cursor / menu change the mouse
  didn't ask for (the controller), hides it until the mouse moves again; a cursor change within
  300 ms of a menu change is the game setting the menu up and doesn't count. Since 2026-12-13
  the drawn pointer is the mouse cursor on every screen, not only our menus (see "The pointer
  everywhere" below).
- Backtrack (the user, 2026-12-09; the handoff's top-menu rule): B on PRESS START and NEW GAME /
  CONTINUE is Quit (the bar says so), on the list B still goes back to PRESS START as the game
  does. `overrides/menus.c` `title_quit` takes the B out of sPad +0x94 in states 10-13 before the
  game reads it (only when the title was in those states the call before as well, so the B that
  takes the list back to PRESS START can't also count; not while the attract movie plays,
  +0x194 bit 1) and bumps slot 4. Esc is B (see Keyboard below); Backspace also backs out in
  our menus (the launcher asks for a B press).
- Quit dialog (approved mock `6_quit.html` qa, 2026-12-09): the options DEFAULT dialog's look
  over the title dimmed 62 %: the 50_option tex_001 grey bar as header with QUIT (gmd `quit`)
  in orange OpticalA, "Quit game?" (`restart_txt_02`) in Font_eng, the game's Yes / No buttons
  (orange = focused, with the selection box), opening on No; actions bar Select / Back per
  device. The launcher runs it: presses come from `zakuro::take_menu_presses()` (presses only,
  any device by its bindings, the circle pad as the D-pad, so nothing repeats and the B that
  opened it is dropped), plus Space (confirm) and Backspace (cancel) from egui. Left / right
  move the focus; A / Start (X, Enter) / Space choose the focus; B / Esc / Backspace are
  No; mouse hover moves the focus only once the mouse moved with it open; a left click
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
  (the B the title would make), a focus change the move sound, Yes decide, No / B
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
- Options (2026-12-09, mock `screenshots/mock/m7/2_options.html` approved in full):
  `launcher/src/menus/options.rs` draws the list, CONTROL, GAME (colour preview under the rows
  while COLOR SETTING is focused), AUDIO (the game's 20-segment bars) and the DEFAULT dialog over
  the game's own; the game still runs them, so it applies and saves. `overrides/menus.c` reads
  uOptionSubMerce (vtable 0x87BB38, update vf8 0x4B3A1C, overridden): state +0x2B5 (1/2 list,
  4-6 CONTROL, 7-9 GAME, A-C AUDIO, D-F dialog, 0x10 leaving; the middle one is idle), list
  cursor +0x2B8, page row / dialog focus +0x2BC (2 after a cancel), and the cOptionMerceParameter
  at +0x2C0: +0x2C4 aim type (1 FPS), +0x2C5 aim controls 0-3, +0x2C6 aim speed 0-4 (2 default),
  +0x2C7 control type 0-3 = A-D, +0x2C8 auto save (1 ON), +0x2C9 colour 0-3, +0x2CC BGM and
  +0x2D0 SFX words 0-20 (step 1, no wrap), +0x2D4 Details open. Pad: pressed +0x94 (A 0x2000,
  B 0x4000, X 0x1000), repeat +0xA0 (up 0x10000000, right 0x20000000, down 0x40000000, left
  0x80000000), the volumes step on held +0x8C. The game plays its own sounds (5 move, 3 cancel,
  0x2E SFX step); X opens Details, B closes it. It hides the game's drawing and touch popup;
  `REM3D_OWN_MENUS=0` keeps the game's (checked). Slots 12-19 carry view and the mouse's asks;
  the mouse drives the game's input (`option_mouse`): a row is reached with up/down, a press is
  injected until the game's state changes, a volume is set by writing target-1 and stepping once.
  Details glyphs come from the live bindings (keyboard: keycaps and mouse; controller: Xbox
  letters from zakuro's pad bindings). Entry points: the title's OPTIONS and the in-mission
  pause menu's OPTIONS (RESUME / RESTART / OPTIONS / QUIT, checked 2026-12-10: the same unit
  comes up, and ours already draws over it, since the launcher keys on the class). The class is
  made by lookup (its class object 0x8E04A4, named "uOptionSubMerce", newInstance 0x6F6490 in
  the table at 0x87BB24), so no code calls it directly; the mission select was not checked.
  Closing the options back to the pause menu was not checked either.
- Key map (2026-12-09, approved): circle pad WASD, R right mouse (hold), Y left mouse, B R,
  A E, X Q, L Left Shift, D-pad 1/2/3/4, Start P, Select Backspace, ZL/ZR Z/C, C-stick TFGH.
  zakuro binds can be mouse buttons (`Bind::Mouse`, "MouseLeft" in settings.toml); a bound mouse
  button presses its console button only in gameplay (not over a menu or the touch popup), so in
  gameplay the mouse no longer drives the touch screen or tilt when bound. Menus have fixed keys
  apart from the bindings (zakuro `MENU_KEYS`): Enter/Space A, Esc/Backspace B, arrows the D-pad,
  also for the game's own menus; our prompts say Enter / Esc. The user's settings move with the
  key update "rem3d wasd and mouse (2026-12-09)" (only keys still on the previous defaults).
  Mouse aiming: see the next entry.
- Mouse aiming (2026-12-10, last part of the approved key map). While the game aims, the mouse's
  motion moves the aim on top of the circle pad's, in proportion; otherwise the motion is dropped.
  - How the game aims: sGamePad's PadData (+0x140 + player x 0x78; +5 mControlType TYPE A-D, +6
    mAimSpeedType, +4 mAimStickType inversion bits, +0x18 mAimAnalog) is filled each frame by
    0x3D1A54 / 0x4D40F8: TYPE A, B, D from the circle pad (dead zone, AIM SPEED table 0x8BF1A8
    {0.6 0.8 1 1.2 1.4}, ramp, hand jiggle), TYPE C from the face buttons held. The player asks
    getAimVector (0x6E012C, twin 0x6F8804; in missions the second copy runs, via the pad read
    0x5875A4) which gives mAimAnalog only while it aims: TYPE A, B, D while R is held and L is
    not (L + pad strafes); TYPE C always (aims while L is held).
  - `overrides/aim.c` is getAimVector again for both copies: for player 0, while aiming (A/B/D:
    R held and L not; C: L held) it adds the mouse's counts x `MOUSE_AIM` (0.012) x AIM SPEED /
    mDeltaTime, with AIM CONTROLS' inversion, no ramp or dead zone. zakuro collects raw motion
    (`DeviceEvent::MouseMotion`, only while focused and in play: not over a menu, our menus or the
    touch popup), multiplies it by settings.toml's `mouse_aim_sensitivity` (default 1, no menu
    option) and hands each frame's motion out once (`zakuro_mouse_aim_take`); motion the game
    doesn't take waits up to 3 frames (`MOUSE_AIM_KEEP`: at 30 fps the game reads its pad every
    other frame, and a hitch skips some; dropping at once lost half the motion at 30 fps and a
    hitch frame's at 60), then goes, so nothing piles up for the next aim and a still mouse
    never turns.
  - Measured in a mission (TYPE A, default 0.012, the facing at +0x50): 60 fps 200 / 400 / 800
    counts turned 10.0 / 19.9 / 40.7 degrees, 30 fps (REM3D_60FPS=0) 9.7 / 20.3 / 41.1: linear,
    the same at either frame rate and however fast the move (0.02 gave 33.8 for 400 counts in
    half a second, 34.1 in a whole one). About 0.05 degrees a count, 40 an inch at 800 DPI; the
    circle pad turns about 70 degrees in its first second. When a move turns back, the facing held
    still for about 26 frames before it turned (likely the aim crossing its own range first; the
    stick wasn't compared). Mouse up/down moves the laser (pitch), not the
    facing. TYPE B, C (REM3D_AIM_TYPE=2: L held aims, R fires, D-pad left reloads: 20 -> 17 -> 20
    in shots), D checked by log and shots; L held with R in TYPE B gives no aim, as the game does;
    motion with the aim button up never turned the player; the touch bit (0x1000000) was never set
    in any run.
  - TYPE C's reload is D-pad left (0x6E0D88: pressed 0x80, no aim needed), key 4 in the defaults,
    so the options' Details row "4" is right.
  - Test switches: REM3D_AIM_LOG=<file> (each aiming / moving frame: type, R, L, touch, counts, the
    game's aim, ours, the facing from +0x50), REM3D_AIM_SCALE=<x>, REM3D_AIM_TYPE=<0-3>. zakuro's
    script: `mouse_left`, `mouse_right`, `mmove=DXxDY` (raw counts, spread over the hold) and
    `token~ms` holds (`r~3000`). `ZAKURO_SHOTS="<prefix>|ms,ms"` saves the swapchain as PNGs
    (works hidden and with the display asleep, when PrintWindow gives white).
  - The pointer in play (2026-12-10). First approved as "hide and lock the pointer while
    aiming"; the user tested it (their zakuro.log: 36 holds, each let go when the aim ended) and
    could still click out of the game between aims, so: "keep it centered and hidden always
    while in gameplay". Now all through a mission in play the OS pointer is hidden and held at
    the window's middle (winit `CursorGrabMode::Locked`, on Windows a 1x1 `ClipCursor`;
    `Confined` where Locked isn't there), aiming or not. Mouse aiming still needs the aim button
    held; motion while not aiming is still dropped.
  - "In play" comes from the game, once a game frame (sMain::vf7, `framerate.c` calls aim.c's
    `aim_game_frame`): the player's step runs (it reads its aim, getAimVector for player 0, every
    step whether it aims or not; never on the title, mission select or loading), and sGamePad
    +0x2A8 says the game takes the pad (0 in the pause menu, time up and its CONTINUE? / results
    screens, but also the message pages a mission starts with). So from the step's first run
    until the pad is first taken (the start pages) counts as play too; after that +0x2A8
    decides. +0x2A9 (0 under MISSION START) is ignored: MISSION START is play.
    Measured with `REM3D_PLAY_LOG=<file>` (logs each change): loading no step; start pages
    46.5-58.7 s pad 0 (held); play; MISSION START 60.0-61.9 acts 0 (held); pause pad 0 then no
    step; resume; time up (2:00 idle) pad 0 with the step still running; QUIT -> YES no step.
    aim.c reports it to zakuro (`zakuro_pointer_hold`).
  - Fix 2026-12-13 (the user: "at the start of the gameplay the pointer does not lock in ...
    after the first aim the issue is fixed"). Their log (fullscreen 1920x1080) showed every hold
    really took (clip 960,540-961,541 = the middle), but the first version counted neither the
    start pages (~10 s, never held) nor MISSION START (let go 55.1-57.0 s) as play, so the pointer
    was free and shown over the game's first seconds; by their first aim play had settled. Now
    both are held. A game frame can stall a few emulated frames at the pages, which let go and
    held again in the same moment, so "in play" now lasts 10 frames w/o being said (was 3).
    Every frame it's held zakuro also checks the hold (`pointer::verify`): the clip must still be
    its own 1x1 one and the pointer not showing (GetCursorInfo); if not, it logs "check ... NOT
    held" and holds again every 10 frames until it takes ("held again (n times)"). No loss
    was seen in any run.
  - zakuro (`crates/zakuro/src/pointer.rs`, `App::update_pointer`) checks every frame: held only
    while the game said "in play" within 3 frames and the window has focus, the game runs (not
    Zakuro's menu), Zakuro's menu or windows don't have the pointer, our menus and the touch
    popup aren't up, and the window isn't closing. Focus loss and closing let go in the event
    itself. Letting go shows it where it is, the window's middle (where it was held, so it never
    jumps; menus then start their drawn pointer in the middle, as RE4 does); the pointer is moved
    to the middle when play begins. Hidden goes thru egui (`Gui::hide_cursor`), so after letting
    go the pointer is what our menus want. If the window lost focus, winit can't let go of the
    clip, so zakuro clears it itself when it's still its own. The move to the middle doesn't
    switch the control scheme to the keyboard. Aim motion is raw device motion, unchanged by
    the hold (300 counts still taken in full).
  - Checked 2026-12-13, one visible windowed muted run with an outside monitor polling
    GetClipCursor / GetCursorInfo every 100 ms, nothing pressed in play: from 46.66 s (the start
    pages) the clip was the 1x1 at the window's middle and the pointer hidden, unchanged through
    MISSION START, 6 s of idle play and the first aim (68 s), until the pause (72.19 s: desktop
    clip, shown); zakuro's own check agreed. Hidden run: held from the pages through MISSION
    START, let go at pause, held at resume, let go at time up (122 s).
  - Checked before: hidden runs (zakuro only logs "would hold / would let go" there) at play start,
    MISSION START (let go, held after), script `unfocus` (let go, held again), pause (let go),
    resume (held), the second pause with the touch screen up (let go), QUIT -> YES (let go, never
    held on the main menu); at 30 fps no flapping. One short visible, muted, windowed run (854x480,
    client at 60,83): held (locked) with clip 487,323-488,324 = the client's middle, let go at
    MISSION START and the pause with the clip back to the whole desktop, and the desktop clip
    after the process was stopped.
  - Needs the user's hands: clicking during play (not aiming) must stay in the game; Alt+Tab
    and the pause free the pointer at the window's middle; our options from the pause, the F2
    menu and the touch popup show it; a mission's results screens show it. The controller's
    play also hides the mouse pointer (harmless). Not felt by hand yet: the default sensitivity
    is from measurements only.
  - The pointer everywhere (2026-12-13, the user: "Why i only see the custom pointer that we have
    on the title screen only? It should be everywhere"). Our drawn orange pointer (same art, size
    and tip as before) is now the mouse cursor on every screen in the window: our title, options
    and quit dialog, the game's main menu, mission select, loading, pause and its other menus,
    the touch popup, and Zakuro's F2 menu and windows. The OS cursor is hidden in the window;
    outside it the OS's is untouched. Still not in play: there the pointer is held and hidden
    (pointer.rs, unchanged). It shows while the mouse was used last (a move in the window or a
    mouse button) and hides after a key press or the controller (and, over our menus, a cursor
    change the mouse didn't ask for, as before), until the mouse moves again.
    Over Zakuro's windows, where egui asks for a cursor of its own (a text field's I-beam, a
    window's resize arrows, `CursorIcon` other than Default), that OS cursor shows instead of
    ours, so fields and edges still say what they do; everywhere else ours.
    How: zakuro has a second front-end hook, `set_frontend_top_painter`, called at the end of the
    egui frame (after Zakuro's menus, so it sees the cursor their widgets asked for) with whether
    the pointer is held; zakuro keeps `mouse_used_last()` (set by real mouse moves / buttons,
    cleared by key presses and the controller; `set_mouse_used_last` for the launcher's scripted
    mouse and its menus). `launcher/src/menus.rs` `paint_pointer` draws on egui's topmost layer
    (`Order::Debug`), the rule itself is `top_pointer` (unit test `pointer_everywhere_but_play`).
    Test scripts: zakuro's script key `key_f2` opens / closes Zakuro's menu (also while it
    pauses the game).
    Checked in one hidden, muted run (scratch data copy, ZAKURO_SHOTS, scripted `move=`): title,
    main menu, mission select, Zakuro's menu over mission select, main menu again, loading, the
    start pages and play (none: held), the pause on the touch popup, `pad_down` there (gone),
    a mouse move (back). Needs the user's hands: that the Windows pointer really is hidden in
    the window on those screens and normal outside it (a hidden run can't show the OS cursor),
    and the F2 windows' text fields / resize edges showing the OS cursor.
- Fades and row alignment (2026-12-10, the user: "add fade effects when displaying screens";
  the title's rows jumped between NEW GAME / CONTINUE and the list). Every title screen now has
  the same rows: 900 wide from y 708 (PRESS START on that line too), so rows and the selection
  box stay put from one screen to the next. `launcher/src/menus/screens.rs` fades screens in and
  out in 0.2 s (the handoff's panel fade). While the game leaves a screen (the title's states
  14 and 22, its pick, a third of a second, and 23/24 until the options draw; the options' 3,
  6, 9, C; `title_drawn` says bit 8 "leaving" and VIEW_NONE at once) the screen holds as it was,
  w/o input, and crossfades w/ the next one when the game shows it, so there is never a moment
  w/o a page; a menu closing (the options' 0x10, the title into the game) fades out. The help
  line crossfades on its own w/ page changes and Details. Only the screen up takes input, none while the game leaves it. What is under the
  screens (the options' backdrop, header and help strip, the title's copyright line) fades only
  as the menu opens and closes, not between pages. Mid-fade screenshots checked for every pair.
- Sounds, WASD and the keyboard's bar (2026-12-10, the user's test of the options):
  - Dragging a volume bar now asks the game for each new value as the mouse crosses a segment
    (the press jumps there at once), so the game steps it and plays its step sound once a change,
    not on every move and not just on release. Run log: segments 10, 11, 12, 13, back to 11 gave
    one 0x2E each, a move within segment 12 none.
  - WASD already reaches the game's menus: the circle pad sets the same direction bits in
    sPad (+0x8C/+0x94/+0xA0 0x10000000 up ... 0x80000000 left, plus 0x00010000-0x00080000 of
    its own; the D-pad's own are 0x10-0x80), and the title and options play the same sound for
    WASD as for the arrows on every screen and page (logged: title 0xD, options 5, SFX 0x2E, the
    quit dialog's move through slot 11). Nothing changed there. The one silent case is BGM
    VOLUME: the game plays no sound for a BGM step from any input (its code at 0x4B53A8 /
    0x4B54F4 has no sound call; SFX's at 0x4B5468 / 0x4B55D8 plays 0x2E), so drag, wheel,
    arrows and WASD are all silent there.
  - Actions bar, keyboard and mouse only (the controller's is as it was): the circle pad's keys
    as one keycap ("WASD", from the bindings) and the mouse as text keycaps (the game's art has
    no mouse glyph): Click, Drag, Wheel. Order: Move, Change / Adjust, Select / Start,
    Details, Back / Quit. PRESS START: Enter Click Start, Esc Quit; NEW GAME / CONTINUE: WASD
    Move, Enter Click Select, Esc Quit; title list, options list,
    DEFAULT and quit dialogs: WASD Move, Enter Click Select, Esc Back; CONTROL / GAME:
    WASD Move/Change, Left Right Click Change, (Details), Esc Back; Details open: Left
    Right Click Change, Esc Back; AUDIO: WASD Move/Adjust, Left Right Wheel Drag Adjust,
    Esc Back.
  - The title's copyright line moved to the bottom right, on the bar's line, at 2.8x (was
    centred at 3.2x): the keyboard's bar now reaches past the middle and ran into it. Waiting for
    the user's OK.
  - Tests: zakuro's script takes keyboard keys (`key_w`, `key_enter`, `key_esc`, `key_up`...),
    pressed and let go through zakuro's keyboard as real ones (so the menu keys and bindings
    apply). An override of 0x5AC1D8 (the game's sound call) logs every sound with its id and
    caller into REM3D_MENU_DUMP's file.
- Tests: `cargo test` in `launcher` (hit-testing, volume drag math, Details rows, the bar) and
  zakuro (key updates, menu keys and mouse buttons). Script tokens for the mouse also take
  `mdown`, `mup` (a drag; `down` / `up` are zakuro's D-pad in the same script), `wheel=1`/`-1`; a click on a volume needs `mdown+mup+click` like a real one.
- The hub's main menu (2026-12-15, mock `screenshots/mock/m7/9_hub_measures.html` approved):
  MISSION SELECT, START MISSION, DUO, MEDAL and CHARACTER SELECT on one full-screen layout, with
  the chosen mission, its records, the character, weapons, skills and medals. MISSION SELECT, CHARACTER
  SELECT and MEDAL are ours too (below); DUO is still the game's own, as a popup. `REM3D_OWN_MENUS=0` keeps the game's main menu.
  - Game side (`overrides/menus.c`, "The hub's MAIN MENU": the whole map of states, addresses and
    save data is in that comment). The hub is a flow of states, changed by 0x4E4994: 1 main menu,
    2 leaving, 3 auto save, 4 MISSION SELECT, 5 CHARACTER SELECT, 6 DUO, 7 MEDAL. uGUI_MainMenuSub
    (update 0x4C1C20) has the buttons, uGUI_MainMenuMain (0x4CA6B0) the top screen. Slots 20-28
    carry what it shows, 30 and 31 the launcher's asks. The game's buttons are a ring, ours
    aren't: the launcher picks the focus, and the game gets there with one real press from a
    neighbour, so it highlights and sounds as always.
  - No frame of the game's old main menu: ours stays until the sub-screen's touch menu has drawn,
    and is back as soon as the sub-screen starts to leave, before the flow changes. Pitfall: the
    top screen's +0x17C also goes 2 to 0 when CHARACTER SELECT opens its weapon or skill panel;
    +0x188 is not 0 then. A picked mission is only in sMission once +0x17C goes 5 to 0.
  - Launcher: `launcher/src/menus/hub.rs` (bridge, focus, fades), `hub/art.rs` (pictures, enlarged
    once on threads), `hub/draw.rs` (layout for 16:9, 16:10, 21:9, panels, slanted hit areas).
  - HIGH SCORE is the best of all characters, as in the game's MISSION SELECT; RECORD RANK is the
    chosen character's.
  - Next: our own Multiplayer (DUO). The loading screen is done (2026-12-23, below).
- The hub's MISSION SELECT (2026-12-16, mock `screenshots/mock/m7/8_hub_flows.html` approved):
  levels on the left, the level's missions as cards, the mission's details and all 8 characters'
  ranks. It opens out of the main menu's mission panel. The game's own logic still runs, keeps
  the choice, sounds and saves.
  - Game side: `overrides/menus.c`, "select_data" and "select_input", with its state map; slots
    32-42. Launcher: `launcher/src/menus/hub/select.rs`.
  - What's open (0x5CF0A0, sProgress +0x18): LV.1-3 at 0/1/2; LV.4 at 3, 4-5 at 4; LV.5 at 5, 5-5
    at 6; LV.EX at 7, EX-9 at 8. LV.EX isn't listed while closed, nor a closed mission of an open
    level, so a level can have 3, 4, 5, 8 or 9 cards.
  - DUO records (0x5DA66C): 1-3, 2-3, 3-5 and all of LV.4, LV.5 and LV.EX. Not the orange numbers'
    rule (0x4BBB68, the last mission of LV.1-5).
  - The game's "B/-" is a rank for the first and the second outfit in the mode shown, not SOLO and
    DUO. Ours has a SOLO and a DUO column, and the pair once the second outfit is unlocked.
  - The DUO host's mission choice opens this same game screen; the game's own stays there.
  - The message "Access to Mission Level X has been granted" (uGUI_CutIn) was covered by our main
    menu, which then seemed stuck until A or B. The launcher draws it now; slots 43 and 44. Every
    level's breaks as LV.EX's: "Access to Mission Level 3" / "has been granted.".
  - SOLO / DUO (X, the keyboard's Q, Xbox Y) works wherever the mission shown has DUO records, on
    the levels and on the missions: DUO column, prompt and key go together (2026-12-16, the user).
    The game takes X on the missions only, so on the levels "select_input" does what its code at
    0x4CB2F8 does. On the other missions the column is gone (it fades with the details) and the
    mode is SOLO, as the game itself sets it.
  - Those other missions can't be played in DUO at all: the host's MISSION START is greyed out
    (0x4C4270, 0x4C8100, 0x4C8178, 0x4C852C, all from 0x5DA66C) and the host's mission choice
    refuses them (0x4CB5E4, "You cannot play this mission in Duo.").
- The hub's CHARACTER SELECT (2026-12-16, mocks `8_flow_3` and `8_flow_4` approved): portraits,
  profile, costumes, weapon sets and skills, opening out of the main menu's character panel. The
  game's own logic still runs, keeps the choice, sounds and saves.
  - Game side: `overrides/menus.c`, "CHARACTER SELECT", with its state map; slots 45-57. Launcher:
    `launcher/src/menus/hub/person.rs`.
  - Keys: Z / LB weapons, C / RB skills, F / X costumes, Q / Y profile. They are fixed on this
    screen, whatever Z, C, F and Q are bound to, and go back to their bindings on leaving it
    (zakuro's `Keyboard::set_menu`, the front end's `zakuro_menu_input_mark(2)`).
  - Sets: the character's own one, and the others once bought with Play Coins (10, the ninth 15),
    which needs the set's character unlocked. Skills: one can be in one slot only, no swapping.
  - Locked characters, sets that can't be had and skills not owned are passed over. The game let
    the box onto them and refused (ACCESS DENIED).
  - ACCESS DENIED and the price were two messages before the question; ours is one question, which
    opens on No. The coins, the set and the save are still the game's.
  - The game's screen takes input 1.3 s after the hub's press (ours shows after 0.25 s): what's
    pressed meanwhile waits for it ("person_game_frame"). A question's box stays 0.5 s after its
    answer: after a No ours is gone at once, and presses wait for that too ("person_answered").
  - From the DUO lobby the game's own screen stays (not seen in a test: it needs a second 3DS).
- The hub's MEDAL (2026-12-16, mock `screenshots/mock/m7/8_hub_flows.html`, flow 6, approved): the
  50 medals, 25 a page, and the focused one large with its name and how it's won. The list grows
  out of the main menu's medal panel. uGUI_TrophySub still runs it, moves and sounds.
  - Game side: `overrides/menus.c`, "The hub's MEDAL" (update 0x4C0514, its fields and tables are
    in that comment); slots 58-62. Launcher: `launcher/src/menus/hub/medal.rs`.
  - Six kinds of star (0x81211C); 14 secret medals (0x8121E4) show "?" and "Not acquired." till
    they're won. The game has no NEW mark here. Its rayed gold stars shine every 3.4 s; ours too.
  - As in the game: the directions go round the page's edges and never change the page, and a page
    change keeps the box's place. The wheel and the arrow ask for a page by number, so a fast spin
    can't turn back; LB / RB with no page that way give the game's "no" sound.
  - The medals won are 50 bytes at 0x1E74 of MER_SAVE.dat (sAchievement +0x26 in memory).
  - The presses queue as in CHARACTER SELECT, from the main menu's press on: the game's screen
    takes none for over a second after it opens.
  - Q / E are its pages on the keyboard (2026-12-19, the user), with their own letter set (zakuro's
    MENU_PAGES), from the main menu's press on; Z and C do nothing there.
- Esc and the pause (2026-12-19, `docs/DESIGN-CONTROLS.md`): Esc is the 3DS's Start while a mission is
  in play, and only then (`zakuro_escape_starts`, `menus.c`), so it can't start a mission from the
  hub. One press is one step; P still works. Its bar: Select, Help, Resume.
- Help (2026-12-19, mock `screenshots/mock/m7/10_help.html`): F1 / View, on the title, the main menu,
  the PAUSED list and in a mission, which runs on behind it. `launcher/src/menus/help.rs`; slot 63
  of `menus.c` says where it may open and plays its sounds. The player steps aside (input) while it's up.
  - The drawing and the rows follow the bindings. The rows start from Details' own table
    (`details_rows`), so the two can't disagree; the rest were each checked in the game.
  - What the buttons do (pad getters by control type, sPad +0x145): Action is Y, R in TYPE C: the
    shoot button, not aiming. A uses the herb and D-pad up / down change weapons, not in TYPE C,
    which has only the touch panel for both (next entry). Quick turn is circle pad down + B; D-pad up in TYPE C.
    D-pad right is Wesker's dash. No code reads Select, ZL or ZR.
  - F1 was zakuro's freeze; it still is with `REM3D_OWN_MENUS=0`.
- TYPE C's weapons and herb (2026-12-19, the user): the wheel or LT / RT, and F or the right stick
  click, in play in TYPE C only. `overrides/type_c.c`: 0x584574 asks three getters for a press of each
  (0x6F8B38 next, 0x6F9218 previous, 0x6F9C40 herb), which say no in TYPE C; there they now say yes
  for ours, so the rest is the game's. The inputs are zakuro's `extras.rs` (Frontend::extras, listed
  in the launcher's `main.rs`), taken once a game frame. `REM3D_WEAPON_LOG=<file>` logs the weapon,
  the health, the type and these presses.
  - The right stick click was also zakuro's fast forward; fast forward is gone (2026-12-21, patch
    0020). In TYPE A in play the click is the taunt (pad.rs), in TYPE C the herb.
- Keys in menus (2026-12-16, the user: E must not select): in every menu, ours and the game's, the
  keys bound to the 3DS A, B and D-pad (E, R, 1-4) do nothing. Enter / Space, Esc / Backspace and
  the arrows are A, B and the D-pad there, the circle pad's keys move, and the keys bound to X, Y,
  L, R, ZL, ZR and Start stay.
  - The switch is the one for the controller's A and B (zakuro_menu_buttons, next entry). In
    zakuro's `input.rs`, Keyboard::set_menu: a key held as a menu comes or goes does nothing until
    it's pressed again (W A S D too when a menu comes); Windows' key repeat isn't a press.
  - A key let go before a frame saw it (a tap during a hitch) was lost; it now counts for a frame.
  - On the way from CONTINUE? / results to the hub the player's step runs 4 frames more, which made
    the switch say "in a mission" for up to 300 frames, over the save notices. `aim.c` PLAY_BRIEF.
  - With REM3D_OWN_MENUS=0 the bindings stay as they were.
- The right mouse button does nothing in our menus any more (2026-12-16, the user); it was Back, and
  "R-Click" is off the bars. On the game's own sub-screens it does nothing either: while the touch
  screen shows, a mouse button bound to a 3DS button isn't that button (mouse_in_play).
- The controller's A and B on the game's own screens (2026-12-15, the user's decision): Xbox A
  selects and B goes back there too (the hub's sub-screens, pause, its quit question, time up,
  notices), as in our menus. Missions keep the bindings, start pages and MISSION START included.
  - `overrides/aim.c` (`aim_game_frame`) knows when a mission is in play; it ends only when the
    game stops taking the pad (sGamePad +0x2A8 is 0), not when the player's step stops, so a scene
    in a mission can't change the buttons. In the hub it's always a menu (`hub_flow`): the step
    runs a few frames more after a mission. `REM3D_OWN_MENUS=0` keeps the bindings everywhere.
  - zakuro: `zakuro_menu_buttons(in_menu)`. Not `zakuro_menu_input_mark`, which also takes the
    touch screen from the mouse and lasts 8 frames more. A button held while the mapping changes
    stays what it was until let go (`Gamepads::follow_menu`), so no second press.
  - X and Y stay by position: the game's "Y COSTUME CHANGE" is Xbox X, "X PROFILE" is Xbox Y.
  - `REM3D_PLAY_LOG` also logs the game's A and B presses and which mapping is on.
- "Continue?" after time up or the player's death (2026-12-15, the user's report): it was all black
  but a corner. Cause, older than the hub: uGUI_Continue (vtable 0x87B574, `continue.gui`) is on
  the touch screen while the mission's touch HUD still draws, so the popup stayed down as for the
  HUD, and the minimap's copy on the top screen (`single_screen.c`) showed that bit of it. Now it
  pops up as the pause does, under a black of ours (slot 29) so the HUD's
  weapon grid doesn't flash while the game fades (`overrides/menus.c`, `continue_frame`; counted
  in game frames). A, Enter or a click answers, after the question can be read; the game has no
  Back there. Yes keeps the unit drawing thru the whole restart, so its end isn't the answer's.
  Time up tested; dying is the same unit and state by the code, not seen in a run yet, DUO neither.
- The minimap and skill copies on the top screen showed a piece of whatever covered the mission's
  HUD on the touch screen: the pause, "Quit game?", loading (2026-12-15, the user's report). Now
  one rule (`single_screen.c`, `hud_pieces_frame`): any unit outside the HUD that draws objects
  on the touch screen hides them, since in play none does. They fade, 8 game frames out and 12 in;
  the pause's wipe takes some 10 to reach their part of the touch screen.
- The pause fades, never pops (2026-12-15, the user's rule). Two flashes, both older than the hub:
  the game wipes the pause over the touch screen's HUD and off it again, so the popup showed the
  bright weapon grid; and while our options were up nothing kept the popup up, so the mission
  showed undimmed between them and the pause. Now (`overrides/menus.c`, `pause_frame`):
  - While uPauseMainMerce (0x87BC08) draws, options included, the popup has a level of its own,
    its dimming with it: in over 10 game frames once the minimap and skill copies are gone, out
    over 10 from the press that closes the pause. That press sets uPauseMainMerce +0x18A: back,
    RESUME, and Yes to RESTART or QUIT. The game takes longer than that to start again, so
    nothing waits for the fade.
  - The mission's HUD, and the game's options under ours, aren't drawn on the touch screen then
    (`rem3d_touch_skips`, asked by `widescreen.c`): the panel behind the pause is plain black.
  - zakuro: `zakuro_touch_popup_level(0 to 1)`; the touch screen takes no touches under a front
    end's own menu, since the popup is now up behind our options.
- The intro plays full screen, no touch screen popup (2026-12-23, the user's choice). The MT Framework
  logo is only on the touch screen, and its popup covered CAPCOM's animation and then, black, the safety
  text ("For user safety, please take a break..."). `title_hides_touch` (`overrides/menus.c`) now keeps the
  title's touch screen down in every state, so the MT Framework logo isn't shown. The save dialogs before
  the intro are another unit (uGUI_Save, 0x87DE2C) and still come up.
- A failed save keeps the old one (2026-12-23; 0.2.0 has the bug). The game empties MER_SAVE.dat (SetSize 0),
  writes 8400 bytes, closes and commits, and zakuro did each step on the real file: a write that failed left 0
  bytes ("corrupted" at the next start), and a read-only file hung the game on "Saving data".
  - zakuro (`save_file.rs`, `fs.rs`; to be patch 0025, not made yet): a save is written to `.zakuro-new-<name>`
    beside it, synced, and renamed over the old one when the game closes it. One left by a crash is hidden from
    the game and replaced by the next save. Only save data; other files are written in place as before.
  - The error code matters: the game gets past fs codes 200-219 (no space) on a save, but stopped dead on 220
    (write protected) and 44, and on a failed commit. So every failure but a missing path is "no space", and a
    commit always goes well.
  - The game ignores what close and commit return: `save_lost_frame` (`overrides/menus.c`) makes the worker's
    result a failure if the rename didn't work (`zakuro_save_lost`), so it doesn't say "Saved." then.
  - Checked in game on copies: read-only, no space (made up) at each step, the program killed mid-save, the save
    folder gone (the game makes it again) or a file in its place, a first start that can't save, AUTO SAVE on and
    off, a mission's result saved and loaded again. zakuro's tests pass on Linux too (WSL), and there the write
    path on a really full disk. Not run on a Mac or a Deck.
  - With AUTO SAVE on, answering "Failed to save game" tries again, without end while it can't be written: the
    user wants it so ("auto save should not fail", 2026-12-23), no way on without saving was added.
- The loading screen and the save's messages are ours (2026-12-23, mock 21 B; docs/DESIGN-LOADING.md). Game side:
  `overrides/loading.c`, with its map of units, states and addresses; slots 96-98. Launcher: `hub/loading.rs`, `hub/saves.rs`.
  - Loading: one uGUI_NowLoading (0x87BA68) for the whole game. 0x4B374C turns it on, and who calls it tells a mission's load
    from the hub's. For a mission: stage, number, character, weapons, skills; for the hub the plain backdrop. The game never
    waits for it. START MISSION, five runs each: ours 158-161 game frames, the game's own screen 160-162.
  - Messages: ours stand for uGUI_Save (0x87DE2C) and NEW GAME's question; the game still saves, asks and tries again. A notice
    goes after 1 s or on A; B on a question is No. A message without words of ours keeps the game's window and is logged once.
  - Auto save: a failure is tried again by itself for 5 s, still "Saving...", before it is told (`RETRY_MS`). Tried with the
    save held by another program for some seconds, and read-only.
  - Reading (zakuro `host_archive.rs`, to be patch 0027): a save held by another program at the start read as empty, so the game
    called it corrupted and offered to delete it. It is waited for now, up to 5 s.
  - Focus lost while a mission loads: the pause's ask was dropped, now it waits and pauses once in play
    (`rem3d_mission_loads`, `focus_pause.c`).
  - FRAME RATE 30 did nothing on Windows (0.2.0 has the bug): fixed, see "Options the game's C code reads" below.
  - `REM3D_LOAD_LOG=<file>` logs loads and messages with the game frame.
  - Test states keep the absolute folder of the shared extra data (Play Coins) they were made with: a purchase from an old
    state is written there, not into the run's copy. Make states from a cold start in the test's own folder.
- Options the game's C code reads (2026-12-23; 0.2.0 has the bug). On Windows Rust's `set_var` changes the system's environment
  only; the C runtime keeps the copy it made at the start, which is what `getenv` reads. So an option from settings.toml or the command
  line never reached the overrides; only one set outside did.
  - zakuro `set_env` now sets both (`_putenv_s`). The dev build and the release's DLL use the same runtime (ucrtbase).
  - It hit FRAME RATE, Widescreen 16:9, HUD at the screen edges and Map on the top screen when they were off (their defaults are on),
    and REM3D_OWN_MENUS=0 when our menus can't load, which left the title with no menu at all.
  - Checked by the frames counted (REM3D_FPS_LOG): 30 and 60 from the saved setting, `--frame-rate` and REM3D_60FPS, dev build
    and DLL, from a cold start (a saved state holds the rate). The other three off, each in a mission.
  - A new option for an override has to go through a FrontendOption or `zakuro::set_env`, never `std::env::set_var`.
- Mission results, facts for our own screen (2026-12-24, looked at only, nothing built): docs/DESIGN-RESULTS.md. Time up gives results on 2-1, 3-4,
  4-1 to 4-5, 5-1 to 5-4 and LV.EX, "Continue?" on the others; medal notices are what holds OK back; the first clear of 5-5 runs the
  credits and saves only at their end.
- The skill name "Thunderbolt" was a little wider than its room in CHARACTER SELECT: a word too long is drawn smaller (`skill_lines`, `person.rs`).
- The prompts' signs are in the game's picture (2026-12-24, the user's video: "The E key goes through all the boxes and i think even
  the pause dialog."; in 0.2.0 too). The key, the controller's swapped letter and the PS5's shapes were painted over the finished
  picture, so the instructor's text box, the pause and the fades covered the prompt's text but never our sign.
  - zakuro's texture_watch now asks the front end at each draw of the icon what goes there (`Decide` -> `Put`: the game's own, nothing,
    another cell of the sheet, a picture). A picture is drawn right there, in that draw's place in the order, with its blending, depth
    and scissor (`raster.rs` watched_draw, picture_quad, picture_registers), on the graphics card and in software. hide, hide_also,
    shown and pixels are gone.
  - `prompt_keys.rs` chooses (`chosen`): nothing for the disc and a key at the letter, another letter's cell, or a shape. An icon keeps
    what its first draw got, so a device change can't show both or neither. The game draws disc, glow, letter, disc again.
    `prompt_sign.rs` draws the key, the mouse and the shapes on the CPU at the picture's resolution, once per size (4 ms for "E" at 5x).
  - The signs are now as sharp as the game's picture: at 1x as coarse as its letters. The swapped letter uses the upscaled sheet.
  - The other things of ours over the picture are meant to be on top (grid, help, wheel, loading, the notice); the wheel goes on pause.
  - Checked hidden, old build against new, at a "Pick Up" with the box over it and with the pause: keyboard, Xbox, PS5, Switch, Deck,
    TYPE A and C, 1x to 8x, 16:9, 16:10, 21:9, original and upscaled, both renderers, 60 and 30; grabs, Jump Down, Resuscitate, about 50
    device changes picture by picture. Not checked: the time bonus's panel (the same panel as "Pick Up").
  - For tests: the instructor says any line through the mission script's handler 0x4A5238 (r1: +4 = 3, +0x14 the message number, 643 =
    "Use your environment..."; r0: +0xC = *0x81713C).
- OPTIONS froze the title (2026-12-24, the user; the game's own fault, in 0.2.0 too, w/ its own menus as well): pressed while the
  title still fades in after the hub, for about 1.5 s, it never opened, and the title took no press any more, its music on.
  - aMerceTitle::vf8 (0x4DC098, state +0x4C) opens the options on seeing the title's animation 0x24, one frame long, and looks only
    from state 9 on, after the fade; the title (state +0x17C 19) takes presses before (its +0x194 has 0x10 till then).
  - `title_options_wait` (`menus.c`) keeps the press till the flow looks: OPTIONS is up about 2 s after such a press.
  - Neither the frame rate nor RECOMP SETTINGS had a part in it.
- Inventory grid on Tab and the mission's "F1 Help" prompt (2026-12-20, mocks 12 v2 and 11,
  keyboard and mouse only; docs/DESIGN-CONTROLS.md has the rules). `overrides/inventory.c` hands
  the player's cBioItemPack (uPlayer +0xDDC: slots 0-2 weapons, 3 herb, 4-5 grenades, counts at
  +0xD50) to zakuro slots 64-79 (zakuro now has 128) and makes picks thru the touch panel's own
  path: it answers sGamePad's "touched?" 0x6F91E4 and "which?" 0x6F930C for uPlayer 0x584574,
  which calls 0x4FF1B4 itself, so the change, the herb, the sounds and the refusals (reloading,
  hit) are the game's; a refused pick plays sound 4 (help_sound) and shows the cockpit's
  a_wp_no_use sign. `launcher/src/menus/hub/inventory.rs` draws it in MEDAL's style; zakuro's
  Frontend::grid gives it Tab (in play only; nothing elsewhere) and Esc, and keeps every
  input but Start from the game while it's up. Mission starts are counted at the start pages
  (each start and restart); the prompt shows for 8 s from the first frame of play.
  Grenades: 0x80050900 hand, 0x80050920 flash, 0x80050930 proximity bomb; no character's starting
  set has any (table 0x8ACA90); when the one in hand runs out the game goes back to the slot held
  before (+0x38). Picked up and used in play on 2026-12-27 (below, "The proximity bomb"). Grenade names follow the item sheet's
  order (green hand, blue flash), as the touch panel draws slots 4 and 5.
  "Tab Inventory" stands beside "F1 Help" while Tab opens the grid (2026-12-26, mock 11 a6), in every
  control type. The controller: TYPE A's Y (below); the prompt isn't drawn on it.
- Small fixes (2026-12-26): the credits (uGUI_StaffRoll, 0x87C434) no longer bring the touch screen up over
  the top one, which has all of them; the notice of an opened mission level says "Enter Click OK" like the
  others; the task at the right (uGUI_CockpitTutorial, a node the game slides from 190 to 400 along the top
  screen's 400 pixels) slides out as much further as the screen is wider, so 21:9 no longer shows its first
  letters through MISSION OVER (`overrides/widescreen.c`).
  The bands as wide as the screen (6a9c202) go 2 of the 400 pixels past both edges: the picture of MISSION
  START and MISSION OVER fades out in its last one, 4 pixels of a 1920 screen's right edge. The pointer stays held
  (hidden) through MISSION OVER and a death, until the results, "Continue?" or the hub is up (`overrides/aim.c`).
- RECOMP SETTINGS (2026-12-21, mock 15): OPTIONS' fifth row, from the title and the pause.
  WINDOW (at once, remembered as REM3D_FULL_SCREEN; F11 and F2 Fullscreen move it too),
  GRAPHICS (REM3D_UPSCALED), RESOLUTION (0 = Auto = ceil(screen height / 240), 1-8; players'
  old default 3 moves to Auto once), FRAME RATE (REM3D_60FPS), OVERALL VOLUME (5 % steps), RESET.
  Restart rows note "After a restart"; values from outside (`--window`, `--fullscreen`,
  REM3D_WINDOWED, `--graphics`, `--resolution`, `--frame-rate`, REM3D_60FPS, `--volume`, also
  `--name=value`) show "Set at start" and can't change there. F2 loses those copies (60 fps,
  resolution, texture packs, Volume; Mute stays) unless REM3D_OWN_MENUS=0.
  `overrides/menus.c` (option_recomp) adds the row past DEFAULT: the game's list (+0x2B8) wraps
  `(c±1)&3`, so ours sits in that wrap (up from CONTROL and down from DEFAULT reach it); slots 81
  (row, opens) and 82 (page open), sound bit 64 = sound 5. `launcher/src/menus/recomp.rs` draws
  and runs the page; zakuro (patch 0019) gives front_settings()/change_setting(), menu_held(),
  `--name=value`, and a background run's full screen "in name only" so hidden tests cover WINDOW.
- TYPE A on the Xbox controller (2026-12-21, docs/DESIGN-CONTROLS.md "Controller, TYPE A", mock
  16): LT aims, RT shoots while LT is held, A acts, X reloads (stick down + X the quick turn, never a
  reload), RB the herb, B + D-pad signals, the right stick click taunts, Y the grid, D-pad left
  steps between grenades; while LT aims the left stick walks and the right stick aims.
  `launcher/src/pad.rs` is the layout, a pure state machine (unit tested) zakuro asks each emulated
  frame thru `zakuro::set_pad_layer` (patch 0020): it takes the buttons pressed while it's on (each
  keeps its meaning till let go) and gives the game 3DS buttons and, while LT aims, the circle pad
  (centred under 0.25, so the left stick never aims). On: overrides/keyboard.c says a mission is in
  play in TYPE A (slot 83), the grid isn't up and the player's F2 bindings of A B X Y L R ZL ZR and
  the D-pad are zakuro's defaults (nothing on the right click); the launcher says so back in slot
  86. keyboard.c then adds L for the walk while aiming and reloads on X w/o aiming (not with the
  circle pad held down); aim.c adds the right stick (slots 84/85, dead zone 0.2, no ramp) at 0.6 x
  AIM SPEED at full tilt: the game's own mAimAnalog at full tilt, measured (ramps 0.23 -> 0.6 in
  ~0.3 s; 70 deg the first second, 77 a second after; ours 76 a second at 30 and 60 fps).
  Found in the game's code (sGamePad getters): the taunt arms on X pressed (0x6F928C -> 0x586B88,
  uPlayer +0xF4B) and fires on X let go (0x6F90C4); signals read X held + a D-pad press
  (0x6F8BAC/8C4C/9018/9144), the frame X is first pressed returns early, so the layout gives X a
  few frames before the D-pad; a signal clears the arm (0x58B270), so letting B go after it
  doesn't taunt. REM3D_PAD_LOG=<file> logs what the layout gives; REM3D_PAD_AIM tunes the stick;
  scripts can lean the sticks ("pad_lstick=0x1", "pad_rstick=1x0"). Fast forward is gone from zakuro.
  D-pad up/down go back from a grenade to the slot held before (+0x38, 0x4FF1B4; played 2026-12-27).
  No start set has a grenade, and REM3D_INV_LOADOUT can't make one (2026-12-22: grenade kinds in loadout entries 1-8 leave those
  slots empty; weapons there do change): only a pickup in play fills slots 4/5. D-pad left with
  none was checked: nothing changes (the "no" sound; muted run).
  Grab prompts ("Break Free", 2026-12-22, measured): a cActionCommand press-button param; one
  press of the shown button frees the player, another face button fails it after ~0.5 s (bitten).
  Its update asks the button getter 0x49CC10 (twin 0x3BDF34; param +0x18 mButton = 0x8000 | face |
  a D-pad arm or L/R for TYPE C, 0x80008200 the plain action) every frame it waits and stops the
  frame it ends (+5: 2 answered, 3 failed); the icon (uActionIcon vf4/vf16) asks only as it
  appears. keyboard.c publishes the face buttons asked each game frame in slot 87 (the plain
  action 0x80008200 left out); A, B, X and Y prompts all exist (data). "Follow the letter shown"
  (the user, 2026-12-22): pad.rs gives a face button pressed while one waits its own 3DS letter
  till let go or the prompt ends (4 frames at least), then nothing till let go; RB / RT pressed then
  nothing. Checked: all four letters forced and answered by the Xbox button shown (freed, no taunt,
  signal or grid), a wrong one fails (bitten), a button held from before keeps its meaning.
  REM3D_PROMPT_BUTTON=<hex> (tests) makes every prompt ask that mButton (80001010 X);
  REM3D_KEYS_LOG logs "prompt waits for".
- Pause on focus loss (2026-12-22, docs/DESIGN-CONTROLS.md "Pause when the window loses focus";
  the user: always on, sound as the game's pause, the pad ignored while away, unplugging the pad
  in use pauses too). overrides/focus_pause.c says each game frame where the game is (slot 88:
  0 no mission to pause = hub, "Continue?" or the player's step stopped 90 frames; 1 a mission but
  not now = pages, fades, the frames between Start and the pause; 2 in play; 3 the pause up).
  launcher/src/focus.rs, on zakuro's window_away / take_pad_lost (patch 0021), presses the
  game's Start in state 2 (6 emulated frames, again after 45 if the pause didn't come), waits in
  1, ends at 3, drops at 0. Measured: the pause shows 66 ms after Start; the game lets go of the
  pad (+0x2A8) a frame before uPauseMainMerce draws, so that frame is state 1, not 0. Patch 0021
  also makes a window in the background ignore the controllers (Frontend::pad_needs_focus) and,
  coming back, the click that brought the focus, keys held (synthetic presses) and held pad
  buttons count only once let go. Test runs: only the script's "unfocus" / "unplug";
  REM3D_FOCUS_PAUSE=0 off; REM3D_PAUSE_LOG=<file> logs both sides.
- Signal wheel (2026-12-22, docs/DESIGN-CONTROLS.md "Signal wheel", approved mock 17). In TYPE A
  in a mission, B held 0.25 s with no D-pad press (keyboard: T held, the arms the D-pad's keys)
  shows the four signals around the middle of the game's picture (launcher/src/menus/wheel.rs,
  pad.rs signal_hold). From the code (WaitUpperUseState 0x564F24): X held + D-pad up 0x6F9144
  -> state 0x33 EmotionGo, right 0x6F8BAC -> 0x32 ComeOn, down 0x6F8C4C -> 0x37 Wait, left 0x6F9018
  -> 0x34 Yes (measured in play: up Go, right Come on, down Wait, left Yes). The game has no words
  or icons for them; the names are its state classes. overrides/signal_wheel.c overrides
  EmotionStateBase's start 0x5664B8 (r0 the state: vtables Go 0x890468, ComeOn 0x890ECC, Wait
  0x890918, Yes 0x8907E0) and counts each gesture really started in slot 89, so an arm lights
  only then; slot 90 is the game's X / D-pad / R for the keyboard's wheel. The game refuses every
  signal while aiming (LT / R held: no gesture in a test), so there's no wheel then. Under
  MISSION START's banner the player can already act for ~2 s; the wheel waits 2.5 s after play
  begins in a started mission. Goes at once (and not again for that hold) for a prompt, the grid,
  help, the pause, "Continue?", time up, focus loss, unplug, the other scheme. Measured while
  aiming: the laser dot is not fixed; it sits above the middle (1080p x 920-955, y 350-430 at 2 to
  5 m), under the Go arm, but the wheel is never up then. REM3D_WHEEL_LOG=<file> logs the game's
  side, <file>.launcher.log the launcher's.
- Control scheme notice in missions (2026-12-22, docs/DESIGN-CONTROLS.md "The control scheme
  notice in missions", mock 18; the user: "Always on top, if its necessary it should overlap.").
  menus.rs follows the scheme and the unplugs every frame (paint), whatever screen is up; the
  title's, the hub's and OPTIONS' painters draw the notice as before, and on any other screen
  (play, the pages, MISSION START, the pause, help, the grid, the wheel, grab prompts, time up,
  "Continue?") it is drawn last on a Foreground layer in the window's top corners (16:10: the
  window's top; 21:9: the icon at the right edge). Fades in over 0.3 s now on every screen
  (notice_look). zakuro patch 0022: take_pad_unplugged() for the notice, apart from the focus
  pause's take_pad_lost; the pad used last is followed by its gilrs id (a button, a stick past
  0.25), so another pad unplugged isn't "the one in use" (notice, no pause); the one in use gone
  with none left switches the scheme to the keyboard. Script "unplug_other" = a pad not in use.
  A mouse moved while the pointer is held never changed the scheme (CursorMoved checks the hold;
  raw motion only aims).
- The game's prompts show the button to press, the pad part (2026-12-22, docs/DESIGN-CONTROLS.md
  "The game's prompts show the button to press", Q1-Q3). The prompt icon (uActionIcon) asks the
  button getter (0x49CC10 / 0x3BDF34) from 0x3BC1AC, 0x3BC49C, 0x49AEA8 and 0x49B184 and draws the
  answer from its table (A 0x2000 B 0x4000 X 0x1000 Y 0x8000 L 0x100 R 0x200, D-pad 0x10 up 0x20
  right 0x40 down 0x80 left; L+R 0x300 and 0xC000 left as they are). keyboard.c changes only those
  calls' answer (the call comes back to the getter's address, also after the host took over), from
  pad.rs prompt_letters (slots 91 / 92: per 3DS button the letter of the Xbox button bound in F2,
  0xF = keep). TYPE A with its layout's bindings: the action shows A, grab letters stay. The action
  icon asks every frame, a grab's once. The disc measured at 1080p (16:9): 90 x 90, x 916-1005,
  y 729-818 for a grab. REM3D_KEYS_LOG logs "prompt icon <mButton>: the game's <bit>, shown <bit>".
- The game's prompts show the key to press, the keyboard part (2026-12-22, mock 19 look B; the
  user: "Approve look B"). The prompt icon is three draws from the game's 512 x 256 HUD sheet (its
  first 16 KB's fingerprint 841608CDCF3C5896 in every mission seen): a glow and a body (disc
  0.7275-0.8506 / 0.5957-0.7168 in texture coordinates, square for L / R, cross for the D-pad) and
  the letter (A B X Y in a row at v 0.5332, L R and the arrows above). zakuro patch 0023
  (texture_watch) shades those draws on the CPU for where they go and leaves them out while the
  keyboard was used last; menus/prompt_keys.rs draws a key in the game's disc style in their place,
  at their size (the disc is 20 of the body's 32 units: 90 px at 1080p), only over a picture whose
  icon was left out, so a device change never shows both or neither (since 2026-12-24 the key is in
  the game's own picture instead, see "The prompts' signs are in the game's picture"). keyboard.c slot 93: the letter
  prompt's icon asked last (the game's button, the one shown >> 4 << 16, bit 31 set), cleared 30
  frames after the prompt stops waiting; slot 94: the plain action's, never written over the grab's
  (one slot for both made a grab's R turn into Q when the action icon asked in between). E holds the
  action button (Y; R in TYPE C) and answers a grab asking for it too, so those show E.
- The item panel (uGUI_CockpitItemWin, bottom left: "Herb (Green) / Y Pick Up", the time bonus)
  draws a fixed Y from the same sheet and never asks the getter: on the keyboard it shows E, on the
  controller the action's letter (A in TYPE A) comes from the same sheet in its place.
  A Y claimed by a letter prompt's icon stays. Found with a temporary test hook that moved the
  player onto a herb plant (items: vtables holding uItem::vf9 0x406F4C / 0x562F24, position +0x40;
  hourglasses 0x892A8C need breaking first).
- Test runs: a scripted E skipped zakuro's action key path (zakuro patch 0024), so earlier E tests
  did nothing; E does answer a grab's Y (and R in TYPE C), and jumps down.
- Resuscitate (2026-12-23, mission 3-4): the dying player's prompt asks the plain action (Y, R in
  TYPE C) every frame (param type 3, from 0x49CDB8 / 0x49CDC4; Jump Down does too) and revives on
  presses of it, but the player "doesn't act" then (sGamePad +0x2A9 = 0), so the TYPE A layout went
  off (Xbox A gave B, X the Y) and E named no button, while the icon showed A / E. keyboard.c now
  keeps the action named and the layout on while the action is asked: E and Xbox A revive, X reloads.
- Two keys in one grab (3-4, an unarmed enemy's front grab): the game's own two-stage prompt. The
  same param asks X, then, the moment X is pressed, Y; a wrong press goes back to the first stage.
  We show T then E on the keyboard, X then Y on the controller, both right.
- Q on Jump Down / Resuscitate on the keyboard after a grab asking A (user, 2026-12-23): when a grab
  ends, the game reuses its icon for the next action icon and asks it once more with the grab's old
  letter first, so the letter prompt's icon (slot 93) kept "A" with nothing to clear it, and the
  action's A was read as that grab's A (Q). keyboard.c now drops it at once when the same icon is
  asked for the action, keeps it only while its prompt waits (2 s before, 0.5 s after), and fills
  the action's slot from Jump Down's / Resuscitate's own asks, so E shows from the first prompt.

- **Mission results** (2026-12-24, mock 22 version B; `docs/DESIGN-RESULTS.md`, "As built"): `overrides/results.c` hands the
  game's numbers over and gives it the one OK, `hub/results.rs` draws them and keeps the clock and the presses. Found on the way:
  - The skill points go in full to each skill in use, and a level's points count from 0 again (0x4C09AC, 0x5ABB4C).
  - 5-5's first clear saved only after 200 s of credits. Now it saves first; the credits follow and can be skipped. The save is byte
    for byte the one the game wrote after them (one run each way, 8,400 bytes, same start and forced score).
  - `result_ID_HQ.tex` is 256 x 128, the upscaled one 4x that: a rank's letter comes from 24 x 35 pixels, so each row is
    scaled by its own brightest pixel before it is enlarged, or slanted edges come out wavy.
  - The result window lives on under the save's messages. Its update must not touch the pad once OK went through, or those get no A.
  - Limit, also in 0.2.0: buttons are read once a frame, so a tap shorter than a stall of the picture (a load, a screenshot) is missed.
  - `REM3D_TEST_RESULTS` forces results for a test run (`test_set_up`). The gains' flags have to be set after 0x5CE044, which works
    them out anew.
  - Checks and what is untested: the end of `docs/DESIGN-RESULTS.md`'s acceptance list. OK to the hub takes 5.3 s, the game's own way 6.0 s.

- **The mouse wheel and the sniper scope** (2026-12-25, mocks 23 and 24; `docs/DESIGN-CONTROLS.md`): the wheel changes weapon in every
  control type and zooms in the scope, 1 / 3 and TYPE A's D-pad zoom there, and the scope's signs show the device in use.
  Found on the way:
  - The zoom's axis is read through 0x6F8A20 only by the scope's camera (0x5BB618); the pad's own word is written again before
    it. The scope is up while sGamePad +0x180 is set.
  - The signs' two sets are picked each frame by the control type (0x4B6DB8). They sit 166 of the game's units left of the
    screen's middle in every shape.
  - zakuro's texture watch takes several textures now (patch 0032), told apart by their size in bytes before any is read.
  - The instructor's line "Use (A) and (X) with the rifle at the ready position." (mission 3-1, mock 24) shows the same signs, small. Every
    text of that box goes through 0x4BA890 (uGUI_CockpitTutorial, the text), so only messages 0x26D and 0x26E count, not the sheet's icons elsewhere.

- **The pause, its questions and "Continue?"** (2026-12-25, mock 25 "Pause A / Continue A"; `docs/DESIGN-PAUSE.md`, "As built"):
  `overrides/pause.c` hands over what the game shows and presses its buttons, `hub/pause.rs` draws it. The game pauses, asks, sounds and leaves
  as before. The popup of `pause_frame` and `continue_frame` is only for the game's own screens now (`REM3D_OWN_MENUS=0`, DUO).
  Found on the way:
  - After Yes the mission showed undimmed for over 2 s (brightness 15 to 46 of 255, then down): the game fades it only once the pause is gone.
  - uPauseSubMerce opens anew after the options, on RESUME. The row is put back.
  - The mission reads whatever is held on its first step after the pause. `zakuro_ignore_held` (patch 0033) drops it
    until it is let go.
  - No's button opens for some 90 frames in "Continue?": the time "You Are Dead" takes to settle, so that is what the row waits for.
  - 3-5's boss has no health bar on this screen.

- **The instructor's lessons and a medal won in play** (2026-12-26, mock 26; `docs/DESIGN-CONTROLS.md`, "The instructor's lessons"):
  the lines name the keys and buttons in use, and a medal won in a mission shows on the results' plate, at the left under the score.
  Found on the way:
  - The text of a message object is read only while it's set, 0x226260 (text, length): given the 12 characters `<ICON PAD_A>` of another
    text, the box holds one sign and nothing has to be written into the game's memory. Our picture of the line goes there.
  - Which control type gets which line is in the missions' scripts: TYPE D has 0x298 "dash" in 1-1 in place of 0x237; A, B and D hear
    0x24A and 0x24B one after the other.
  - uFade's draws (0x4EA9D8, 0x3DC560) have the colour at +0x110 and its alpha at +0x113: what we draw over the picture fades with it.
  - The medal's notice stands still while the game is paused and goes on after it.
  - uGUI_Trofy counts the medals from 0 (its name is message 0x117 + it, trophy_name_01 the first). Our notice at the results took it from 1
    and told the medal before the one won, and never "Newcomer".
  - Tests: `REM3D_TEST_MEDALS=<ms>,<medal>,...` tells medals in play, `REM3D_TEST_LINE=<file>` puts a line in the box.
- The combo (2026-12-26, approved mock 27 A): "COMBO TIME" (a combo bonus item's), "n COMBO" and the points were drawn
  under the map. While the map is on the top screen they stand under the task text, 76 and 404 of the 1080 picture's
  pixels further (`overrides/widescreen.c`, `combo_along`); with "Map on the top screen" off they are where the game has
  them. They are instances of uGUI_CockpitMain (0x87BF58): +0x2CC, +0x2D0 and +0x2D4 (points), +0x2D8, run by 0x4B97D0.
  The count grows to the left; the points to the right, 11.5 of the 400 pixels a figure, so they go back by that.
  Test: `REM3D_TEST_COMBO=<ms>,<count>,<points>`.
- **The proximity bomb** (2026-12-27, GitHub issue 1: "they drop where they can't be used and don't appear in the inventory"). The
  drops were right, our grid wasn't:
  - A mission lists up to two grenade kinds (`game/mission/<stage>/<stage>.msn`), the first goes to the pack's slot 4, the second to 5.
    What an enemy or a box leaves is rolled at 0x55DCF0 (kinds 0x814D18, chances 0x814D48), and a grenade the mission doesn't list is
    rolled again (0x55E25C), so none ever drops. No object in any mission forces one (all 3,885 uItem entries).
  - Our grid knew two kinds, so the bomb showed as "Flash Grenade" (or as the hand grenade), its count and use being the bomb's.
    15 missions have it: 3-5, 4-1, 4-2, 4-3 (listed twice), 4-5, 5-2 to 5-5, EX-1 to EX-4, EX-7 and EX-8 (files 6-1 to 6-9).
  - With the bomb in hand sGamePad +0x2A9 is 0 on purpose (0x58AC7C: it isn't aimed), which we read as "the player can't act": no
    grid, no D-pad left, no TYPE A layout, no pause on lost focus. `rem3d_player_acts` (overrides/inventory.c) is what they ask now.
  - The grid now shows what the game's touch panel shows, seen side by side in 4-2, 4-3 and EX-4.
  - Grenades by kind, other missions: none in 1-1 to 1-3, 2-2 and 2-3; hand only 2-1 and EX-5; flash only 3-1 to 3-3 and EX-6; hand
    and flash 3-4, 4-4, 5-1 and EX-9.
  - Next, for the user: an "LT" on the controller's "Place" sign (it says R), a way to a grenade on a controller in TYPE B, C and D
    (there is none), and a hint on the keyboard that Tab holds the grenades (only 3-1 tells of them, not how to take one).
- **No dots over the picture, and a walk key** (2026-12-27, GitHub issues 3 and 5):
  - The dots are the game's own: sLtRender's 0x69BFB8 lays a pattern over the finished 3D picture when 0x69F4DC(screen) says so
    (mDithering, +0x6C9C). `overrides/dither.c` answers no. That alone is not enough: zakuro cut the picture to the 16 bits
    the game asks for the 3DS's screen (the display transfer), so dark walls got bands of colour and the picture was some 2.8, 1.4
    and 2.7 of 255 darker in red, green and blue. With the dots off the launcher asks for 8 bits a colour (`Frontend::full_color`,
    zakuro patch 0037); the 3DS's memory still gets its 16 bits. `REM3D_DITHER=1` gives back dots and 16 bits.
  - Walking: a key is the circle pad all the way, so W always ran and only TYPE A's held reload walked. The player's pad read
    (0x5875A4) asks 0x6F94C4 "running?" each step; `overrides/keyboard.c` answers it. Left Ctrl held walks in TYPE A, B and C
    (some 173 units a second; a run is some 405), R doesn't slow a run any more, on the controller neither, and TYPE D still runs with
    R. Pressed once instead of held (RECOMP SETTINGS): a press walks, the next runs; it ends with the mission. `zakuro_extras_held` (same patch) tells
    which of the launcher's extra keys are held.
- **RECOMP SETTINGS in five pages, and zakuro's F2 / Home menu gone** (2026-12-27, GitHub issues 3 and 5; mocks 28 and 30):
  - SCREEN AND SOUND (as it was), MORE, CAMERA AND AIM, CONTROLLER, KEYBOARD AND MOUSE; `docs/DESIGN-CONTROLS.md`, "The player's own buttons".
    `launcher/src/controls.rs` has the tables of what everything is on; the help screen, Details, the lessons, the prompts' and the scope's
    signs, the grid's bar and the game's patches all read them. TYPE A on a controller has a table of its own, so moving a button no
    longer turns the port's layout off.
  - zakuro patch 0038: `Frontend::no_menu`, the front end's own values and settings' update, `settings_changed`, waiting for a key or a button
    (`start_capture`), keys and buttons on nothing, the report without the player's name, home folder or computer, `report.txt`.
  - Slots 114-120: the aim's speeds, the walk key pressed once, whether the player may aim (sGamePad +0x2A9 in play), the control type in
    play. 121-127 are free.
  - The scope's zoom moved off the D-pad: the game draws no cross then (`overrides/scope.c`) and the launcher puts the buttons' signs there.
  - On a controller "Pick Up" shows the button Action is on, and a proximity bomb's "Place" the Aim button (LT; it said R): `menus/prompt_keys.rs`
    `moved`. The game's R there is asked long before and has a square disc, which tells it from the action. The aim button pressed once
    counts as held with a bomb in hand.
  - Not in it, from the approved list for later: LOOK AROUND, GRABS, FIELD OF VIEW; key names by the player's own keyboard layout; the 3D's filter.

- Play Coins (2026-12-27, approved mock 29): the console gave them for steps walked, so here the 42 of a new player were all there would
  ever be. **A cleared mission brings 5**, any mission, any number of times, up to 300. Cleared = the results come up with points: a
  failed, retried or quit one has no results, and 0 points bring nothing (no rank either).
  - Paid as the results open (0x4BCA30, `rem3d_play_coins_earned`), before a press can end them. The line comes in with the Skill Points.
  - The game reads the coins once, at the start (0x4AEF90, into sBioGUI, `*0x8B5CA8 + 0x90`), and compares a price with that number first
    (0x4AEF24, used by CHARACTER SELECT only). So what's earned goes there too. -2 is "You do not have enough Play Coins.", -1 "Cannot
    access Play Coins." (messages 0xF5 and 0xF7).
  - The console's library (0x470EA0, 0x470BA4) can't add coins and doesn't tell of a failed write. `overrides/play_coins.c` takes its place;
    zakuro reads and writes the file in one go (`zakuro_play_coins`), so it's never open in between. A file that can't be written: no coins,
    no line, a note on stderr, and the results go on. A set can't be bought then either: "Cannot access Play Coins."
  - The file is outside the game's states: loading one doesn't take coins back or give them again, the number in memory follows the file.
  - A bought set counts for every character (sProgress +0x2C + set).
  - Test: `REM3D_COINS_LOG=<file>`, with `REM3D_TEST_RESULTS`.

- **A save state left our menus as they were (fixed 2026-12-28, zakuro patch 0040).** F8 with the hub, CHARACTER
  SELECT or the inventory open left them over the loaded mission, which ran underneath; a state made in the hub or on the
  results brought up the game's own screens. Also in 0.4.0.
  - Cause: what our menus know is kept beside the console (the overrides' variables, the front end's slots, the launcher's
    screens), and a state had none of it. The hub goes only when its flow changes state (0x4E4994), which a load skips.
  - Now the overrides name those variables (`REMEMBER`, the notes above `remember` in overrides/aim.c), and zakuro puts them and
    the slots the game's side set after the console's data in the file, w/ a checksum and a mark at the end. Times go in as
    ages, since the clock is another after a restart. No pointers of the program: the addresses in there are the game's.
  - After a load the launcher's menus start over (`menus::state_loaded`), and their requests to the game are dropped (`ASKS`).
  - **A new variable that says what the game is at goes into its file's `_remember`; a new meaning needs a new name.**
  - A state from before, or w/ a damaged part, puts them all as at the start. The hub is found again from aMerceMain (its flow
    at +0x1C, 0x4E40A8). Results in such a state show as the game's own screen; OK goes on to our hub.
  - 0.4.0 loads a new state as it does its own: it ignores the part at the end.
  - Tested hidden: each screen -> mission and back, states of 0.4.0 and of the build before, cut and changed files, a start
    straight from a state. Not tested: the credits, an online or DUO game, a controller, the Mac and the Deck.

- **Two faults seen on the Mac (fixed 2026-12-28, zakuro patch 0041).**
  - The frame rate display covered the start of "Control scheme changed." and "Control disconnected" (any computer, where the
    message is in the window's corner). While a message is there the display goes just below it: `Canvas::notice` tells zakuro
    each frame (`zakuro::keep_clear`). Beside it there's no room: long headings (KEYBOARD AND MOUSE) begin where the message ends.
  - "Copy info for a report" said "CPU: unknown" on Apple Silicon and ARM Linux. macOS gives the name
    (`machdep.cpu.brand_string`); ARM Linux the maker and part number from `/proc/cpuinfo`, never its serial number. Seen
    on the M1: "CPU: Apple M1". The ARM Linux part has only its unit test.
- **To do later: remove F5 and F8 (save the moment / go back to it), decided 2026-12-28.** No version chosen yet; both stay until then.
  Goes with them: their line in the README's key table, the Mac's **fn** note, and the fixed keys in docs/DESIGN-CONTROLS.md. The test
  runs start from save states (`--state-load`), so that part stays for us.

## Releases

- **The Deck's package, made and run on a Steam Deck (2026-12-26, for the next release).** SteamOS 3.9.5, `package-unix.sh` in an Ubuntu 24.04
  container and the AppImage tool on SteamOS itself: 122 MB, needs glibc 2.39. Found on the way:
  - Speed: the CPU shaded every vertex on integrated chips, 48 to 55 fps in a mission at any size. An AMD one shades them on the GPU now (Linux):
    60 at 1x to 3x, 47 to 57 at 4x. **Auto stops at 3x on a Deck** (`auto_resolution`).
  - A draw whose pipeline isn't compiled yet goes to the CPU there (`puts_off`, zakuro-gpu), not through the generic or the interpreting
    shader, which took a small GPU to 12 fps. The very first mission runs at 27 to 41 fps for about 20 s; what's compiled is kept.
  - Gaming Mode's gamescope parks an idle pointer in the corner. It counted as the mouse moved, so the keyboard's signs and the drawn
    pointer came up. On X11 only the mouse's own motion counts now, and never the first place told.
  - Zig adds debug data by itself, 8 times the code's size: `zig-cc` in the package has `-g0`.
  - The camera crate's build needs libclang, which the container lacks.
  - Hidden runs next to the same ones on Windows at 1280x800 (title, hub, missions, pause, "Continue?", results, credits, medal, combo, lesson,
    scope, inventory, signals, "You are dead"): the same pictures but for the time. Missions are 16:9 with bands of 40 pixels, menus fill
    16:10. Saves, 30 fps, a window, KDE and the sound's output too.
  - The CAPCOM logo ran at 8 to 54 fps for about 10 seconds: its glow draws into 8 smaller and smaller buffers over the same memory, and
    each change of shape waited for the GPU (up to 480 times in 600 batches). zakuro now copies those tiles between the images (`take_over`,
    zakuro-gpu `raster/hardware.rs`): no waits, near 60 fps at 2x and 3x. `ZAKURO_GPU_TIMES=1` counts them ("for work done"); count them
    again after any change to `surface_rows` or `holds`, the tests don't see them. Sound in the logo, first start: it ran short 65 times
    before, once or twice now, and never at the next start. The title's film holds full speed.
    Left: a buffer drawn in part and read whole as a texture, whose other rows are newer in memory, shows those rows old. Never seen in the game.
  - Test displays nobody sees: `gamescope --backend headless`, and `dbus-run-session -- kwin_wayland --virtual`.
  - zakuro's GPU tests on the Deck: all 200 pass with `ZAKURO_GPU_SHADERS=1`; without it one fails, it tests the stand-in shader that's off there.
  - A first setup from nothing through the AppImage: 87 minutes (code 28:08 for 364 files, 35 without `-g0`; textures 58:44), 84 C at most, never
    under 5 GB of memory free, 3.1 GB on the disk. `recomplauncher.json` says about 15 minutes.
  - The user played it in Gaming Mode (2026-12-26): the first mission, the buttons, sound and sleep are fine. The logo was slow, and is fixed since
    but not seen on the screen yet.
  - Next: the trackpads and the filter for Steam's fake keys (`docs/DESIGN-CONTROLLERS.md`). Till then the Deck's help leaves
    the trackpads out (the user, 2026-12-27): `TRACKPAD_LABELS` in `launcher/src/menus/pad_art.rs` brings their labels back.
- **The Mac's package, made and run on a Mac (2026-12-26, for the next release).** M1 Air, 8 GB, macOS 15.4.1, Command Line Tools with
  Apple clang 15, `package-unix.sh` with everything in cargo's cache and `build/release-deps`: 3 to 4 minutes, the dmg 53 MB, the zip 50 MB.
  Found on the way:
  - The setup's link failed: `recomp_stale` has no value, Apple's clang leaves such a table to the linker ("common"), and a name `.set` to
    a place in one stays undefined. It gets ` = {0}` there now (`setup/src/code.rs`, `with_a_value`). LLVM's own clang
    doesn't do this, so the check with it on Windows passed.
  - By vm_stat's free and inactive pages the setup ran one compiler at a time on this Mac. It asks macOS now
    (`kern.memorystatus_level`): two to three, 350 files in 14:38. A 2 MB file takes about 500 MB, not the 1.2 GB counted.
  - The programs named the folders of the computer they were built on, and so its user. `package-unix.sh` maps them away as
    `package.ps1` does, strips a Mac's list of object files and stops if one is left.
  - Cmd+Q and the Dock's Quit end a Mac's program without coming back from winit's run_app: zakuro puts everything away in `exiting`.
  - SDL and the hidapi crate have three functions of the same name on a Mac (`sdl3-patches/hidapi-own-names.patch`).
  - MoltenVK 1.4.2 needs macOS 12, so the app says 12. `build-libusb-mac.sh` gave the
    oldest version to configure but not to make, so libusb asked for 14.4; 11.0 now. `package-unix.sh` says so if a libusb asks for more
    than the app.
  - Hidden runs next to the same ones on Windows (title, hub, a mission, pause, "Continue?", results, medal, combo, credits,
    lesson, scope, one more mission): the same pictures but for the time. Results were saved and there at the next start.
  - The setup's textures took 57 minutes on the M1 (6 on the i9-10850K with its graphics card), so a first setup is over an hour there.
    `recomplauncher.json` says about 15 minutes.
  - The user played it (2026-12-26): screen, mouse, sound and quitting right, a steady 60 in a window. Two faults:
    - It ended as it started, 3 of 3 in full screen at 60 fps: SDL's search for controllers ran the main run loop in its default mode, so winit's
      waiting events ran inside the one being handled, which winit panics over. The search has a run loop mode of its own now
      (`sdl3-patches/hidapi-own-run-loop-mode.patch`; `package-unix.sh` checks for it). It comes up whenever SDL looks again, as when a controller is lost.
      With SDL made to search at every poll, 4 of 4 full-screen starts at 60 ended without the fix and 0 of 30 with it.
      Background runs leave real controllers alone and are full screen in name only, so they can't show it: **a Mac check needs real
      starts in full screen at 60, with a controller plugged in.**
    - The same danger from zakuro's file dialogs (F2: "Show the camera a picture", Settings): they stay open beside the loop on macOS now.
    - A PowerA pad behind its wireless USB adapter (20d6:4015) is found but does nothing: the adapter starts up fine,
      then sends no input. Open.
  - Speed in 3-4 and the heaviest mission tried: 60 fps at 1x and 2x, 47 and 40 at 3x, 30 and 24 at 4x. Auto takes 2x. The CAPCOM logo ran
    at 28 to 41 fps for about 10 seconds at 2x (19 to 46 at 1x), waiting for the GPU up to 520 times in 600 batches. With zakuro patch 0036 (the Deck's
    entry): no waits, 54 to 61 fps after the first second at 2x, 52 to 63 at 1x.
  - zakuro's GPU tests with MoltenVK: 194 pass, 5 fail (4 need vertices shaded on the GPU, off on this one; 1 a texture bias
    that isn't applied). They find MoltenVK in `Frameworks` beside the test's `out` folder and pass unrun without it.
- **Mac and Linux / Steam Deck: the setup and the packages' scripts (2026-12-23, for the next release).** Not run on a Mac or a
  Deck yet, and no package made: the parts that are downloaded aren't here.
  - `setup/src/system.rs` with `system/windows.rs` and `system/unix.rs`: lock, free memory and space, priority, the upscaler ending
    with the setup, the compiler. Windows' DLL, objects and output stayed the same (before and after, on copies).
  - Options: `--out <folder>` (off Windows the default is `game/` in the folder with the saves), `--jobs <n>`, `--cc <compiler>` (not
    on Windows), and for the start script `--ready` (0: nothing to do, 3: setup needed) and `--can-compile`.
  - The compiler: Linux `zig/zig-cc` in the package (SteamOS has none), the Mac's own (Command Line Tools). The objects' keys
    take its `--version` without the `InstalledDir` line: an AppImage is in another folder each time.
  - The Mac's library may lack only the functions in `link/exports.txt` (`-U`), so a missing name is an error in the setup. C names in
    `__asm__` need a `_` there. Checked with LLVM's Mac target and linker on Windows, stand-in headers.
  - `tools/release/package-unix.sh` (`--bare`: the layout without the downloads) makes the dmg and zip, or the AppImage;
    `tools/release/unix/launcher.sh` starts both, asks for the game file, shows the setup's progress and passes on
    RecompLauncher's calls. `RECOMPLAUNCHER` with `--out=` is its setup step, with other arguments Play, which links
    `{install}/game` into the data folder. The icon (`unix/icon.svg`) is ours, a stopwatch (the user's
    choice, 2026-12-27); `tools/release/rem3d.ico` is the same for Windows' `rem3d.exe` and `rem3d-setup.exe`, and `package.ps1`
    stops at any other icon in them (`exe-icon.py`). A dev build's exe and every window keep the game's own.
  - `recomplauncher.json` names the AppImage with its version: change it with every version (package-unix.sh checks it).
  - Checked in WSL: the layout of `--bare`, a full setup from the .cci (360 files, clang, 3 jobs at low priority: 28 min; the
    library 221 MB), an update (1 file, 17 s) in a moved folder, a setup cut short, two at once, a wrong file, no compiler, the texture
    steps with a stand-in for Real-ESRGAN (its end when the setup is killed too), RecompLauncher's setup and Play, and 900 frames of
    the game without a window (0.02% interpreted). The dialogs, Zig, the real upscaler and a window were not.
  - Next: the downloads and the user's yes, then the Mac's package on the Mac and the AppImage on the Deck.
- **Mac and Linux / Steam Deck: what every system shares (2026-12-23, for the next release).** Not a package yet: the setup is
  still Windows only.
  - The Mac's graphics work (M1 Air, macOS, zakuro on MoltenVK 1.4.2; hidden runs of the dev build): title, hub and six missions look
    as on Windows. Speed: mission 1 47 fps at 3x and 29 at 4x; stage 10 60 at 2x and 40 at 3x. Auto picked 8x for the 1600 pixel
    screen, 5 to 7 fps, so **Auto stops at 2x on an Apple GPU** (`auto_resolution`, zakuro); 3x to 8x can still be chosen.
    zakuro's GPU tests there: 192 pass, 6 fail (not looked into).
  - Overrides: clocks in milliseconds everywhere (`widescreen.c` counted whole seconds off Windows), `native_files.c` with POSIX
    calls and `/` kept, `type_c.c` without windows.h. The three give the same machine code as before on Windows.
  - Folders (`launcher/src/places.rs`): settings and saves in %APPDATA%\REM3D, ~/Library/Application Support/REM3D or
    $XDG_DATA_HOME/REM3D (~/.local/share), or where `--data` says. Off Windows an app or AppImage can't be written to, so the setup's
    `game/` is looked for beside the program, then in that folder; the launcher hands the overrides its romfs (REM3D_ROMFS).
  - The game's code (`library.rs`): `rem3d_game.dll`, `librem3d_game.dylib` or `librem3d_game.so`; dlopen finds every function at once, so a
    missing one is told at the start. `launcher/build.rs` exports zakuro's functions on each system. There is no import library
    there: the code's id reads `link/exports.txt`, their list, which the packages have to bring. Without a set-up game it says why and
    ends with 1: the packages' start script is to ask and run the setup.
  - Hidden runs on a Mac take no focus and have no Dock icon (zakuro).
  - Checked in WSL: launcher with `dll` builds; it loaded a library of all the overrides (the game's functions made up) from a folder
    with a space, from `--data` and from XDG_DATA_HOME, and refused one that calls a function it lacks. The Mac's export options only
    with LLVM's linker. Not run on a Mac or a Deck since these changes.
  - Next: the setup on both systems (`setup/src/code.rs`: names in `__asm__` need a leading `_` on the Mac), then the packages.
- **Controllers: PS5, Switch and Steam Deck (2026-12-23, for the next release).** Spec `docs/DESIGN-CONTROLLERS.md`, mock 20.
  - zakuro reads the controllers with SDL3 (`sdl3-sys`, built from source by CMake, controllers only: winit keeps the window,
    the keys and the mouse). `ZAKURO_PADS=gilrs` is the old reader; one reader at a time, never both.
  - Three things kept apart: the **place** of a button (F2's bindings and the settings file, unchanged), its **meaning** (only
    A and B differ: printed A selects on Switch, where it is the right button) and its **label** (`launcher/src/labels.rs`).
    `pad_kind.rs` tells the kind by the USB ids, then by name; unknown ones count as Xbox.
  - Each controller keeps its own A and B, also with two plugged in; the prompts follow the last one used. A stick or trigger
    counts as used when it crosses its threshold, not while it is merely held.
  - The game's prompt disc gets the PS5 shapes, dark, drawn over its letter (`prompt_keys.rs`); for Switch and Deck the game's own
    letters. The pictures and signs are in `launcher/art/` (svg and the png made from it).
  - Tests: `REM3D_DEVICE=ps5` (every controller taken as that), `REM3D_TEST_PADS=xbox,switch` (virtual SDL controllers pressed by
    `REM3D_PRESS`' `pad_` and `pad2_`; `pad_out` / `pad2_out` unplugs one), `ZAKURO_INPUT_LOG=<file>`.
  - "Change" in the options bars lights the D-pad's left and right arms now (since 0.1.0 neither lit), on Xbox too.
  - Next: the Deck's trackpads and the filter for Steam's fake keys, packages with
    `libusb-1.0.dll`, the Mac. Real controllers other than a scripted one are not tested yet.
- **RecompLauncher settings (2026-12-21, for the next release).** `tools/release/recomplauncher.json` has three
  settings, all `"in": "args"`: Graphics (`--graphics=upscaled|original`), Window (`--window=fullscreen|windowed`),
  Resolution (`--resolution=auto|1..8`). Each list starts with "As set in the game", which passes nothing, as in RE4
  and RE:D: a choice passed always would pin the row as "Set at start" in RECOMP SETTINGS and keep F11 from being
  remembered. The launcher keeps picks by index: add choices at the end, never insert or reorder. Upscaled asked for
  without the setup's textures starts on Original (a log line; the page says why). A `config` setting writing
  settings.toml directly would keep both in step, but the launcher's TOML writing couldn't be tested here.
  Checked: the file against the schema; hidden runs with every choice (page shots); not with RecompLauncher itself.
- **Upscaled textures (2026-12-21, for the next release).** The setup's last step (`setup/src/textures.rs`) makes the
  game's textures 4 times as wide and high on the player's PC, with the bundled Real-ESRGAN (`realesrgan-x4plus`).
  - What: the 617 pictures among the 1087 textures in `romfs\`; 590 go through the upscaler, 27 small ones (up to
    64 x 64) are only enlarged. Normal maps, light maps, effects and flat colours stay as they are. Each picture is at
    most 2048 wide in the pack. `treatment` decides by path; an ignored test compares its list with a saved one.
  - Files: `game\textures\pack` (a Citra-style pack: `tex1_<w>x<h>_<CityHash64>_<format>.png`), `textures\menu` (the
    portraits, uncut, for our menus) and `game\textures.version`, the mark: the id (method, program, model), a state
    (`made`, `off`, `skipped`) and every file with its size and SHA-256 (`setup/src/texture_set.rs`, also built into
    `rem3d.exe`). `METHOD` in `textures.rs` goes up when the pictures should be made again. None of it is part of the
    code's id, so it never makes anyone recompile.
  - It never fails the setup. One picture goes through as a trial; no Vulkan, a wrong picture or no room gives the
    state `off`, and the next run of the setup tries again. A run cut short goes on from `textures\made.txt`.
  - `rem3d.exe` (`launcher/src/graphics.rs`): `--graphics upscaled|original`, else `REM3D_UPSCALED` under `[frontend]`
    in `settings.toml`, else upscaled. The set must be whole (every file there with its size), else it's Original for
    everything, with a line in the log. For the Recomp settings screen: `graphics::SETTING` is a hidden
    `FrontendOption`, so it's kept in `settings.toml`; it takes effect at the next start.
  - A player's own pack in zakuro's `mods` folder is laid over ours: theirs wins texture by texture, and zakuro's
    "Texture packs" switch turns only theirs off.
  - A `_BM` texture's alpha is a shine mask, not a shape. zakuro weighs colours by alpha when it makes the smaller
    copies, which changed far surfaces by 6 of 255 on average (33 at most). Our `pack.json` lists these textures in
    `data_alpha` and they get plain averages; packs without that list work as before.
  - Wrong pictures in 0.2.0, fixed 2026-12-24 (`METHOD` 2; only `setup/src` matters to players, zakuro was right):
    - The engine's formats 1 and 2 were swapped (1 is RGBA4, 2 is RGBA5551), and 14 and 15 (14 is A4, 15 is L4). The
      game's own table is at 0x84008C in its code, by engine number: 0 4 2 0 3 8 7 5 0 0 6 12 13 0 11 10 9 1. 11 of
      the 617: "You Are Dead" / "Continue?" (`dead_*_ID_MQ`) and the mission messages (`mission_*_ID_MQ`) in five
      languages, blue and purple instead of red and black, and `Gothic_AM_NOMIP`.
    - 19 textures (18 of the stages', and the hourglass) have alpha 0 over a tenth or more of a real picture (worst:
      `s0050_03/05/06/07/11_obj00`). The setup took that for cut away and painted it over, but the game draws some of it
      solid: a door frame in stage s0050 came out too dark. `Kind::Sheet` keeps the game's colours there;
      `pictured_where_clear` finds them.
    - An update from 0.2.0 makes only the wrong ones again (`still_right`) and removes the 11 with the old names: they
      have the same hash, and zakuro takes the first it finds.
  - Our menus draw the upscaled pictures too: `Image::big`, with places still in the original's units
    (`menus::size`), and copies at 1/2, 1/4 and 1/8 chosen by the size on screen, since egui has no mipmaps. The
    (R) by the title's logo comes from the plain enlargement; the upscaler garbles it.
  - Measured (i9-10850K, RTX 3060 Ti): a fresh setup from the package 12:55, of it 5:39 upscaling; a second run
    1.8 s; one damaged and one deleted picture 8.5 s; no Vulkan or no working upscaler about 5 s, ending `off`; a
    setup killed while upscaling left 209 pictures, and the next run made a set equal to the first. The set: 620
    files, 991 MB; the package grew from 58.8 to 90.8 MB. In play 59.8 fps both ways, at 1x and at 8x; 80 to 570 MB
    more graphics memory and about 250 MB more of the PC's (1.3 GB at most, against 0.8); `rem3d.exe` starts about
    0.6 s later. Original gives the same pictures as before (a frame in play and three menus compared).
  - Checked: all 12 stages with all 8 characters, both ways from the same saved moment; the title, OPTIONS and its
    pages, hub, MISSION SELECT, CHARACTER SELECT and its lists, MEDAL, help, inventory, pause, also in a 427x240
    window. Not reached: the bosses that come late in a mission (their textures were compared as pictures only).
- **Updating without the 10 minutes (2026-12-21, for the next release).** The setup no longer goes by the release's
  version: each step has its own mark in `game\` and is redone only when what it needs changed.
  - The copy: compared byte for byte with the file given. The data files: `romfs\.extracted` holds `rem3d-romfs 1`
    (0.1.0's mark counts too); a new first entry in `ROMFS_MADE` makes everyone extract again. The code:
    `code.version` holds the code's id and the DLL's size and SHA-256.
  - The code's id (`setup/src/pieces.rs`, built into both programs) is a hash over the game's code hash, the
    3dsrecomp version, `setup/src/code.rs` itself, the overrides, `link\librem3d.a` and the compiler's hash in
    `link\pieces.txt`, which `package.ps1` writes. `rem3d.exe` works it out at each start and loads the DLL only
    when it matches, so a release that changes none of these needs no setup. Keep `code.rs` to making the DLL: any
    change to its text, comments too, asks every player for a (short) setup.
  - `pieces.txt` also lists the overrides, so one left in the folder by an older release isn't compiled, and the
    version, so files of two releases mixed are refused.
  - The objects stay in `game\objects` (216 MB; `game\` is about 2.0 GB) as `<key>-<sum>.o`: the key is a hash of
    the compiler, its flags and the text it reads, the sum one of the object, checked before each use. Ones no
    longer used are deleted at the end. A setup cut short goes on with the objects it had finished.
  - 3dsrecomp's C is the same on every run, but all of it includes `functions.h`, which any new override changes,
    and an override inside a function makes a new function, which renumbers all after it and moves where the
    files are cut (11 of the 30 overrides tried did). So `code.rs` cuts the files at functions chosen by name,
    gives each only the declarations it uses, and lets it count from its own first function (`entries.c` places
    those names in the tables). Leaving out one override at a time (30 of the 36
    tried) changed up to 220 of 3dsrecomp's 335 files; now 0 to 19 of 346, and 48 for one of them (0x4AD8A4).
  - Checked: 3 of the 335 files compile to the same instructions with and without the last two changes, but for the
    table offsets (before the files were cut anew, which moves functions between files). A DLL made after an
    override edit, an added override, damaged objects and their undoing is byte-equal to a clean build's; so is
    one from a setup killed at 100 of 357 files and started again. Hidden runs reached the title and the hub.
  - Times on the i9-10850K: first setup 7:05, nothing to do 1 s, one override edited 18 s, one added 19 s (most of
    it 3dsrecomp writing the C). 0.1.0 kept no objects, so updating from it compiles everything once more.
  - RecompLauncher keeps `game\` when it updates (seen in its library: RE4's and RE:D's `game\` are older than
    their last update) and runs the setup after each one.
- **0.1.0, Windows x64 (2026-12-21).** `package.ps1` makes
  `build\release\Rust.Recomp.REM3D-v0.1.0-windows-x64.zip` (58.8 MB): `rem3d.exe` built with the launcher's
  `dll` feature, `rem3d-setup.exe` (`setup/`), `overrides\*.c`, `link\librem3d.a`, a trimmed llvm-mingw in
  `clang\`, licences. Nothing of the game: the setup makes it all on the player's PC into `game\`.
  - The setup (`setup/src/main.rs`) uses 3dsrecomp d143f2c as a library: checks the dump (title id, SHA-256 of the
    decompressed .code, as `tools/extract.py`), copies it to `game\`, extracts the RomFS (`game\romfs`, as
    `tools/romfs.py`), takes the 48x48 icon (`game\icon.rgba`), generates the C with `overrides\` and APPDATA
    pointed at an empty folder (no `.hints`, as `build.ps1`), compiles with 3dsrecomp's own flags and links
    `game\rem3d_game.dll` through a response file of names relative to the work folder, so no path length
    breaks it (the `3dsrecomp port` archive step did at 74 characters of project path). `setup.version` goes last;
    a second run says "set up already" (`--force` redoes it). Measured on the i9-10850K: 9:39 in all, 9:21 of it
    compiling 346 files; the DLL is 204 MB; `game\` holds about 1.8 GB.
  - `rem3d.exe` with `dll`: links nothing of the game and embeds no icon; it loads `game\rem3d_game.dll` beside it
    (LoadLibraryW + GetProcAddress of the `recomp_*` tables, then `zakuro::Linked`, as the static build) and offers
    to run the setup when it's missing or from another version. The overrides call `zakuro_*` in the exe, so the
    exe exports every `#[no_mangle]` function of zakuro (`/EXPORT`, `launcher/build.rs`) and the DLL links against
    an import library of them (`llvm-dlltool`, made by `package.ps1`). The game finds `game\romfs` and the
    `game\*.cci` by itself (`native_files.c`, `assets.rs`, `find_game`).
  - The compiler: llvm-mingw (UCRT) trimmed by `tools/release/trim-llvm-mingw.py` to what a probe build of
    `port\code` (entries, natives, one code file) and every override reads, then rebuilt with the trimmed copy to
    prove it is enough. The first try missed `swprintf.inl` (stdio.h includes it): every file the compiler read is
    kept now, not only `.h`. Built here from the llvm-mingw 20260616 (LLVM 22.1.8) inside the retcomm toolchain
    (`%USERPROFILE%\.local\share\retcomm\toolchains\cmake-clang-v1\1.0.14`).
  - Tested from a fresh unzip in a folder with spaces, PATH only `C:\Windows`, a copied data folder: wrong file,
    other title, altered code and a missing file give clear messages; the game ran hidden to the title, the hub
    and play in a mission, on `game\rem3d_game.dll` and `game\romfs`. Not tested: the "set it up now?" dialog of
    `rem3d.exe` (a window), non-ASCII folder names (`native_files.c` uses the ANSI path API), Windows 10.
  - RecompLauncher (`tools/release/recomplauncher.json`, copied into the zip): input `game` (.cci/.3ds), prepare
    `rem3d-setup.exe {input:game}` with `keeps_copy` (without the copy it rebuilds from `game\`), start
    `rem3d.exe --data {data}` (zakuro's own option; the launcher's `app_folder` follows it, so settings, saves and
    `zakuro.log` all go there). Without a console the setup prints `progress <0..1> <text>`, ends a bad file with
    `wrong-input game <reason>`, never opens a dialog nor waits; `rem3d.exe --data` with no set-up game exits 1
    instead of asking. No `settings` in 0.1.0 (they came with RECOMP SETTINGS, see above). Checked against the schema with a small draft-07 checker (no jsonschema here).
  - Notes to publish with it: only TYPE A on keyboard and mouse was tested by hand; controllers and TYPE B/C/D not.
- **0.2.0, Windows x64 (prepared 2026-12-23).** `package.ps1 -Out build\release-0.2.0` makes
  `Rust.Recomp.REM3D-v0.2.0-windows-x64.zip` (90.9 MB, 375 files): 0.1.0's files plus `link\pieces.txt`,
  `overrides\focus_pause.c` and `signal_wheel.c`, and Real-ESRGAN in `realesrgan\` (4 files and its licence). Nothing
  of the game.
  - Fresh unzip in a folder with spaces, PATH only Windows' folders, APPDATA and LOCALAPPDATA empty: 14:52 on the
    i9-10850K (code 8:19 for 359 files, textures 6:07 for 617), `game\` 3.2 GB; every file in RecompLauncher's
    `done` list made. Hidden runs on a copied data folder reached the title on an empty save and played mission states.
  - Update: 0.1.0 set up from its zip (8:17), 0.2.0 unzipped over it, its setup with no argument took the game from
    `game\`, kept the copy and data files and compiled everything once more (13:11 with the textures); run again it
    says "set up already". The updated folder started and loaded the texture pack.
  - Notes to publish with it: TYPE A tested by hand on keyboard and mouse and an Xbox controller; TYPE B/C/D on a
    controller, other controllers, 16:10 and RecompLauncher's own settings page not.
- **0.3.0, Windows x64 (2026-12-24).** `package.ps1 -Out build\release-0.3.0` makes
  `Rust.Recomp.REM3D-v0.3.0-windows-x64.zip` (92.1 MB, 379 files): 0.2.0's files plus `libusb-1.0.dll` (1.0.30,
  checked by SHA-256) and its licence, SDL3's licence and `overrides\loading.c`. Nothing of the game. Windows only
  (the user): the zip's `recomplauncher.json` is made without the Mac and Linux parts
  (`tools/release/windows-manifest.py`). The programs no longer name the build PC's folders, as 0.1.0's and 0.2.0's
  did; `package.ps1` stops if they do.
  - Fresh unzip, PATH only Windows' folders, APPDATA empty: 14:16 (code 7:39 for 360 files, textures 6:16 for 617).
  - Update over a set-up 0.2.0: 1:11, 16 of 360 files compiled and 30 textures upscaled again; code, textures and data
    are then the same as the fresh install's. Run again it says "set up already". Before the setup `rem3d.exe` says it
    has to run and ends with 1.
  - Hidden runs: an empty save to the first mission; 3-4 to its time up, results, auto save and on to the next try;
    "You Are Dead" and "Continue?" (Yes and No) in both graphics, and "MISSION START" / "MISSION OVER" upscaled, in the
    right colours; a write-protected save (the message, the old save unchanged); simulated Xbox, PS5 and Switch
    controllers; the menus without `libusb-1.0.dll`.
  - Not tested: real PS5 and Switch controllers, TYPE B/C/D on a controller, Windows 10, RecompLauncher itself.
- **0.4.0, Windows x64 and Steam Deck / Linux x86-64 (2026-12-27).** Both from ddac5c1 (zakuro 4df07a1). No Mac: its package still
  has faults, so `recomplauncher.json` is made without the Mac part (`tools/release/no-mac-manifest.py`), the same file in both.
  - Windows: `package.ps1 -Out build\release-0.4.0` makes `Rust.Recomp.REM3D-v0.4.0-windows-x64.zip` (92.4 MB, 383 files): 0.3.0's
    files plus `overrides\lessons.c`, `pause.c`, `results.c`, `scope.c`. Both programs have icon B.
  - Fresh unzip, PATH only Windows' folders, APPDATA empty: 13:34 (code 7:11 for 364 files, textures 6:02 for 617), 3.2 GB.
  - Update over a set-up 0.3.0: 1:14, 71 of 364 files compiled, no texture made again; the game's DLL and the textures are then
    byte for byte the fresh install's. Run again it says "set up already". A 0.3.0 save and its settings open unchanged.
  - Hidden runs of the package on Windows: the logo at 60 fps and a cold start into 3-4; an empty save into 1-1 at 16:10, 30 fps;
    OpenGL at 21:9 with the map; both graphics; pause, RESTART, QUIT; a death with "Continue?" Yes and No; results, save, 5-5's
    save before the credits; the scope with the wheel; the lessons' lines; a write-protected save; simulated Xbox, PS5, Switch and
    Deck controllers, without `libusb-1.0.dll`.
  - Steam Deck: `package-unix.sh` in an Ubuntu 24.04 container, then `--appimage` on SteamOS, makes
    `Rust.Recomp.REM3D-v0.4.0-linux-x86_64.AppImage` (122 MB, needs glibc 2.39). First start on an empty data folder, plugged in: 88
    minutes (code 29 for 364 files, textures 58 for 617), stopped once and gone on with, 84 C at most. A wrong game file is refused.
    Over the older test build's data it needs no setup; saves and settings stay.
  - Hidden runs of the AppImage on the Deck at 1280x800: cold start into 3-4, pause, results, help, lessons, a medal, a combo,
    5-4 and the mine. At Auto (3x) 60 fps once the graphics are prepared; before that 23-40 fps for about 20 seconds, the first time.
  - Not tested: real PS5 and Switch controllers, TYPE B/C/D on a controller, Windows 10, another Linux PC, a Deck on a TV,
    RecompLauncher itself.
- **The Steam Deck with what came after 0.4.0 (804f2fe, zakuro 8f12e2a), tested 2026-12-28, not published.** Hidden runs at 1280x800, plugged in.
  - Full colour costs nothing there: 0.4.0 and the new build by turns at 3x, four times each, 60 fps in 1-2, another mission and the hub, and
    in 3-4 with one short dip to about 37 in both. GPU time for 600 batches (about 300 pictures) in 1-2, walking and shooting: 4.20 and 4.17 s.
  - Fresh setup 92 minutes (code 29:00 for 366 files, textures 63 for 617), stopped once and gone on with: the processor had a peak of 97 C, so
    the rest ran on two cores, 93 C at most. Update over 0.4.0's data 1:18, 26 files, settings and moved buttons kept. Both give the same files.
  - Those peaks didn't come back (looked into 2026-12-29): the same 123 textures again stayed at 78.8 C at most, read every second, with 0.3 of a
    processor core in use; `--jobs 2` gave the same heat, time and files, and the script that watched the setup adds 1 C. The Deck's fan log has no
    warning (over 90 C) in the texture part of two earlier full setups either. What it was isn't known. The setup stays as it is.
  - Pass: all unit tests (the launcher's need `--features dll` there), the five settings pages, moved buttons and keys after a restart, 5 coins and
    after a restart, the bomb, F5 / F8. Home and F2 open nothing. While a control waits for a button, a trackpad's pointer, wheel and click
    (as mouse events) are never its answer.
  - Touching a trackpad then changes the hint to "Esc Cancel"; the Menu button still cancels.
  - Not tested: real buttons and trackpads, the Steam button, Gaming Mode, sound, TYPE B, C and D, a long fight.
- **Mac package (Apple Silicon), built and tested 2026-12-27, added to the 0.4.0 page afterwards.** From 8928adf (zakuro 4df07a1) with the
  packaging fixes below; `rem3d` and `rem3d-setup` are the same bytes with and without them.
  - `libusb-1.0.dylib` listed the folders it was built in, with the user's name: it is stripped now, and
    `package-unix.sh` stops if any file names a folder of the computer it runs on.
  - The app has our icon (`unix/rem3d.icns`); the texts give the setup time on a Mac.
  - First start on an empty data folder on an M1 Air (8 GB, macOS 15.4.1), at low priority: 71 minutes (code 12:34 for 364
    files, textures 58:13 for 617), 2.9 GB. macOS reported heat only in the last 10 minutes.
  - Hidden runs: a real save in a copy, a cold start into 3-4, pause, results, death, time up, scope, lessons, an EX stage: 60
    fps apart from loading and the moments a picture was taken. zakuro's GPU tests with MoltenVK: 194 pass, the 5
    known ones fail; `programs_translate_while_drawing_goes_on` left out (it hangs the M1's GPU).
  - macOS refuses a copy with the download mark (no Apple developer signature): "Open Anyway" is needed once.
  - Known problem: PowerA's wireless adapter (20d6:4015) sends one report and then nothing; Windows does a security handshake
    with it first. By cable (20d6:4036) the controller works in the game; pulled out during play the game pauses, and
    plugged in again the controller is found and play goes on.
  - By hand on the M1 Air: the downloaded copy opened after macOS's refusal, "Cancel" at the question for the game file, and
    play with the controller by cable, with the setup made before.
  - Not tested: a complete setup by hand from the app's windows, macOS 12 to 14 and 26, another Mac.
- **The Mac with what came after 0.4.0 (804f2fe, zakuro 8f12e2a), tested 2026-12-28, not published.** M1 Air, 8 GB, macOS 15.4.1, hidden runs.
  - Full colour costs nothing there: 0.4.0, the new build and the new one with `REM3D_DITHER=1` by turns in 3-4, 3-1 and on 4-3's map: 60 at Auto
    (2x) in all; at 3x, where the GPU is the limit, 46, 54 and 39 in all. Only off the screen, in windows of 2562x1440 and 3416x1920.
  - Fresh setup 68:27 (code 11:05 for 366 files, textures 57:09); update over 0.4.0's data 31 seconds, 26 files, settings kept.
  - Pass: the five settings pages and moved keys after a restart, F2 gone, 5 coins and after a restart, the bomb, Ctrl + W, F5 / F8.
    macOS gives Ctrl + click to a window as a left click.
  - COPY INFO FOR A REPORT said "CPU: unknown" on a Mac; fixed since (zakuro patch 0041).
- **The Mac's C parts were made for macOS 14.4 (2026-12-29), fixed before 0.5.0 went out.** 0.5.0's first package had SDL, hidapi and
  objc_exception built for the macOS of the SDK they were compiled with; 0.4.0's was built the same way. The app promises macOS 12.
  - `package-unix.sh` exports `MACOSX_DEPLOYMENT_TARGET` (12.0, MoltenVK's and Info.plist's) for every step and builds in a folder named
    after it, because cargo doesn't rebuild C for a new value. libusb is built again if it is for another version.
  - It stops if anything linked in or any program in the app needs a newer macOS than Info.plist says, or if the linker says so.
    rustc shows the linker's "was built for newer" only with `-Wlinker-info`.
  - No harm found: the program calls the same system functions before and after, none newer than macOS 12, and what is used of SDL
    checks for nothing newer than 11.3. Not run on macOS 12 to 14: there is no such Mac here.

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
