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

### M4: Native renderer (the big one)

- Reimplement `nDraw` on Vulkan:
  - buffers and textures created as PC resources
  - materials written as real PC shaders instead of translated PICA shaders
  - render states
- Do it in stages: first log every `nDraw` call against what the PICA path
  draws, then switch material by material.
- Payoff: true widescreen and any resolution, a framerate not tied to the
  3DS's, a proper single-screen HUD, and no more emulation-accuracy bugs like
  the NaN black screen.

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
