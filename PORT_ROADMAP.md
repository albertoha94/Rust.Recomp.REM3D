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

### M5: The rest of the OS layer

- Input straight from SDL/XInput into `sPad`.
- Saves as plain PC files.
- Threads and timers on the PC, with no emulated kernel.
- Drop the applet and local-play stubs.

### M6: Engine-level PC features

Built on M4:
- single-screen HUD layout, menus redesigned per screen
- 60 fps, which needs the game's timing logic made framerate-independent
- mouse aiming
- rebindable controls in-game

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
