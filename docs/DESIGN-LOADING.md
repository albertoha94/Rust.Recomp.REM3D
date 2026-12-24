# Loading screen and save messages: design notes (RE:M3D)

"Decided" is the user's word, with its date where one is recorded. "Proposed" is the design for it, not confirmed yet.
"Unverified" was not seen in a run or read in the code for this spec. "Verified" was seen in a hidden run on 2026-12-23.
Built on 2026-12-23 from mock 21, version B: `overrides/loading.c`, `launcher/src/menus/hub/loading.rs` and `saves.rs`; see
"As built" at the end.

Out of scope, later steps of their own: mission results, the pause menu, "Continue?", DUO. What they touch is in
"Dependencies".

## Decided

| Date | Decision |
|---|---|
| 2026-12-23 | The loading screen and the "Saved." message are the next menus of our own |
| 2026-12-23 | Mock 21 (`21_loading.html`): version **B** ("b"), with the 1 s notices and the PC wording that were offered in the same question |
| 2026-12-23 | "auto save should not fail": no way to go on without saving is added after a failed auto save; the game tries again, as it does today |
| 2026-12-06 | The player never calls up the touch screen; everything works with the controller |
| 2026-12-07 | Our menus are made from the game's own textures and fonts, for one full screen |
| 2026-12-15 | Menus fade, never pop |
| 2026-12-22 | The control scheme notice is always on top, on every screen |
| standing | Works at 16:9, 16:10 and 21:9, with controller, keyboard and mouse |
| standing | No "Press ..." prompt that doesn't work |
| standing | It must look integrated with the game: an earlier hub mock was rejected as "too basic" |
| standing | The user approves the mock before anything is built |

**Already drawn, in mock 8 (`8_hub_flows.html`):**
- `png/8_flow_1_start_mission.png`, frames 2 and 3: the hub's halves part to black (built), then the stage's blurred orange
  backdrop, "MISSION LEVEL 2-2", the stage's name, the game's circuit lines in orange, NOW LOADING... bottom right.
  Fades 0.2 s, no input.
- `png/8_flow_7_back_to_title.png`, frame 2: "Saved." in a small window on black.

The roadmap records mock 8 as approved, but names only its MISSION SELECT, CHARACTER SELECT and MEDAL flows. So these two
frames are the **starting point**, not a final approval.

## Where they appear

### Loading
The game's own is `id_merce/04_loading/loading.gui`: texture `loading_ID_GSM`, font OpticalA, text `now_loading`.

| Place | Seen? |
|---|---|
| START MISSION, hub to mission | verified: 193 frames (about 4.4 s in the test) |
| "Continue?", Yes: the mission again | verified: 163 frames (about 3 s), only the lines; the NOW LOADING text goes with the popup (see "What the game shows today") |
| Pause, RESTART | verified: 164 frames (about 3 s), only the lines, as "Continue?" Yes |
| Pause, QUIT, and "Continue?", No | verified: loading, 47 frames (under 1 s), then "Saved.", then the hub |
| Results to the hub | verified: OK, "Saved.", then loading, 47 frames (1 s), with NOW LOADING, then the hub (the mission's clear was forced in a test build) |
| Title, THE MERCENARIES, to the hub | verified: loading, 47 frames (about 1 s), with NOW LOADING |
| Hub, Back, to the title | verified: no loading, only "Saved." |
| Start of the program, to the title | verified: no loading; "Data has been loaded." (or "Saved." without a save), then the intro |
| DUO | unverified; DUO is off |

`MER_MSG_eng.gmd` also has "Loading..." among its save texts: reading the save, a message and not this screen.

### Save messages
All come from `uSaveDataManager` (0x4E88E8): state +0x13E is 1 saving, 2 a notice waiting for A, others ask or say it failed.
Its window is `id_merce/03_save/save.gui`.

| Place | Message | Seen? |
|---|---|---|
| Hub, Back, before the title | "Saving data...", then "Saved." | verified |
| Leaving OPTIONS | "Saved." | verified, even when nothing was changed; from the pause's OPTIONS: no save there, seen once |
| After a mission, on the way to the hub (flow state 3, auto save) | "Saving data...", then "Saved.", before the loading | verified |
| CHARACTER SELECT, a weapon set bought | "Saving...", "Saved." | **already ours**, except errors and questions |
| Start of the program, before the intro (not CONTINUE, which shows nothing) | "Data has been loaded.", or "Saved." the first time | verified |
| Title, NEW GAME (title states 15-17, save data) | without a save "Saved."; with one first "Do you want to delete save data and create new save data? (All settings will be reset.)", which is a CutIn box (0x87C204) and not the save manager's | verified; Yes to it not tried |
| AUTO SAVE OFF | "Overwrite save data?"; No: "Are you sure you want to continue without saving?" | verified leaving OPTIONS |
| Save corrupted, or can't be written | corrupted: the notice, then "Delete existing save data, and create new save data?"; not written: "Failed to save game...", see "Facts found" | verified |

## What the game shows today

- **Loading:** black; thin green circuit lines with small squares across the top screen; NOW LOADING... in white, low on the
  right of the touch screen. In the port the touch screen comes up as a popup over the dimmed lines, so its black
  covers most of them (verified: title to hub, START MISSION, QUIT). After RESTART and "Continue?" Yes the popup stays down,
  because the mission's HUD goes on drawing: the lines cross the whole window and NOW LOADING is only seen for a moment, small and faint, as the popup goes (verified).
- **Save messages:** black, with a small orange-edged window on the touch screen. A notice waits for A with nothing saying
  so; since the port's early days it gets that A by itself after 2 s (`NOTICE_MS`).
- Several texts are about the 3DS: "Please do not remove the Game Card.", "Please turn the system off and insert the Game
  Card again."

## Proposed: the loading screen

### Mission loads
The hub's START MISSION, "Continue?" Yes and RESTART. One full screen, no window, in the hub's look:

1. **Behind:** the stage's blurred orange backdrop, as in the hub, darkened so it reads as "on the way" and not as a menu.
2. **The mission, the main thing:** the stage's sharp picture in a slanted panel with the hub's cut corners and edge; next to
   it "MISSION LEVEL 2-2" (OpticalA) and the stage's name (Font_eng).
3. **Who is going:** the chosen character, with the three weapons and three skills as on the hub, so the hub and the mission
   read as one step. No scores, medals or buttons.
4. **The game's circuit lines** in orange, across the whole window edge to edge, moving slowly sideways. They are what makes
   it this game's loading screen, so they stay in every version.
5. **NOW LOADING...** bottom right, the game's text and font.

The mock shows two versions for the user to choose from:
- **A, "mock 8 refined":** 1, 2, 4 and 5. Calm, close to the frame already drawn.
- **B, "briefing" (recommended):** A plus the character, weapons and skills. Mock 8's frame alone is mostly empty and risks
  the same "too basic".

Not on it: a progress bar or percentage (the game gives no progress that we know of, and a made-up one would lie), tips
(the game has no such texts that we found), a "Press" prompt, an actions bar.

### Other loads
Wherever the table's unverified rows turn out to show the game's loading screen: the same screen without 2 and 3, with the
hub's plain backdrop. Never a mission's name on a load that isn't a mission. Where the game shows only black, it stays black:
we add no loading screen where the game has none.

### Coming and going
- **From the hub:** the halves part to black (built, 0.35 s), then ours fades in over 0.2 s.
- **From "Continue?" and RESTART:** out of the black they already fade to. The "Continue?" black (slot 29) must not cover ours
  or uncover the game's.
- **Going:** when the game's loading screen stops, ours fades out over 0.2 s, over whatever the game shows (the mission's own
  fade-in, or black). The game's lines and the touch popup never show, not for a frame.
- **Same mission again:** the same screen, no shorter version.

### Time
- **It never makes a load longer.** It is drawn over the game, which neither waits for it nor is told about it. No minimum
  time.
- **Very short loads:** if the game is done before the fade-in ends, ours fades out from where it is. No flash to full and
  back.
- **No maximum:** it stays as long as the game's loading does.
- The end is counted in **game frames** in which the loading unit isn't drawn, not in milliseconds: a hitch while loading must
  not end it early. Pitfall: `uGUI_Continue` goes on drawing through the whole reload, so it can't tell the end.
- The lines and fades move by real time, the same at 30 and 60 fps. If the program stalls while loading they pause with it;
  that is why nothing on the screen promises steady movement.
- Pictures must be ready before the load starts (the hub already has them). If one isn't, leave it out; never wait for it.

### Input and the rest
| | |
|---|---|
| Any key, button, click, Esc | nothing, no sound, and the press isn't kept for the mission |
| F1 / View, Tab / Y | nothing |
| F2 | zakuro's menu, as today |
| Pointer | free; ours is drawn if the mouse was used last, never the Windows arrow; hidden and held when play starts |
| Focus lost, controller unplugged | as built: no pause here, the ask waits for play |
| Control scheme notice | on top, as everywhere |
| Sound | none of ours; the game's as it is |

## Proposed: the save messages

### The window
The one CHARACTER SELECT already uses (`hub/draw.rs` `message` and `question`): a wide dark window with an orange line at its
foot, text in Font_eng, the game's Yes / No buttons and our selection box. This replaces mock 8's small cut-corner window, so
the port has one message window and not two.

- **Behind it:** where the game is black, the hub's plain backdrop, very dark, instead of pure black. Over the title or
  OPTIONS, that screen dimmed 62 %, as our other dialogs.
- Fades 0.2 s. From one message to the next ("Saving..." to "Saved.") the window stays and only the text crossfades.

### Each kind
| Kind | Shows | Goes |
|---|---|---|
| Working (state 1) | "Saving...", "Loading...", "Checking save data...", "Deleting..." | when the game is done; no input, no bar; never held up to be readable |
| Notice (state 2) | "Saved.", "Data has been loaded." | by itself after **1 s** (today 2 s), or at once on A / Enter / Space / click |
| Question | the game's text with Yes / No | only when answered; opens on **No**; Back is No |
| Failure | what failed, in words for a PC | only on A / Enter / Space / click; **never by itself** |

- A notice's 1 s counts from when the text can be read. The game then plays its own window's closing, so the whole step takes
  a little more. A press during the fade-in counts once the game can take it; it never answers the next message too.
- Notice and failure: the bar shows only what works, as CHARACTER SELECT's messages do.
- Question: Select and Back (on the keyboard Move too). The pointer can hover and click Yes / No.
- Back on a question is No **only if the game's No is safe there**. If No leads somewhere harmful or in a circle, dev-recomp
  reports it before building; the choice isn't made in the code.
- Sounds: the game's own (move, decide, cancel), once each. Today's automatic A may make the game's decide sound (unverified);
  a notice that goes by itself should be silent if that can be done simply.

### Texts
The game's, from `MER_MSG_eng.gmd` (`save_txt_01` to `save_txt_39`; windows give them as message 0x162 + number), except those
about the 3DS:

| The game says | Ours |
|---|---|
| "Saving data. Please do not remove the Game Card." and the like | "Saving..." |
| "Failed to save game. Please turn the system off and insert the Game Card again." | "Failed to save game." / "Check that the disk isn't full." |
| "Save data cannot be read because it has been corrupted." | the same |
| "Delete existing save data, and create new save data?" | the same |
| "Overwrite save data?", "Proceed without saving?" | the same |

The wording is put together from separate lines of the file; dev-recomp prints all 39 in full before the mock. CHARACTER
SELECT's messages follow the same table.

### When a save fails
1. "Failed to save game." stays until answered.
2. Then whatever the game does next (it has "Proceed without saving?"), in our window.
3. The player always gets on to the hub or the title, never to a black screen or an endless question.
4. An unknown state or message number: **show the game's own window** in the popup, as today, and log it. Never hide a message
   we can't draw.

Unverified: whether a failed write on the PC reaches the game as a failure at all. If zakuro says "saved" when the file wasn't
written, "Saved." is untrue. That is a bug to report and fix on its own, before this screen promises anything.

## Rules
1 and 11 (pointer), 3 (fades, no blank between pages), 4 and 5 (keys, bar), 8 (touch screen never needed), 10 and 15 (the box
starts on No, an enabled answer), 12 (nothing changes the window; it can be recorded). 14: no new key, so F1's picture is
unchanged. `REM3D_OWN_MENUS=0` keeps the game's screens.

## Dependencies
- **Results (later):** the auto save comes after them; the message must work from the game's results now and from ours later.
- **"Continue?" and pause (later):** they lead into the loading screen; their black and fades stay as built.
- **"Access to Mission Level X has been granted":** ours already, after the save. One, then the other, never both.
- **DUO (off):** a load may wait for the other player and show more. The game's screen stays there until DUO is done.
- **dev-recomp is changing `overrides/menus.c` now:** this starts after that work is in.

## Before the mock: facts from dev-recomp
Look only, no design. One hidden, muted run at a time, on a copy of the save folder.
1. The loading unit's class and vtable, and when it starts and stops drawing (`REM3D_MENU_DUMP`, `REM3D_TOUCH_LOG`).
2. Each unverified row of both tables: loading, black or message, and for how long.
3. The 39 save texts in full, and which state shows which. States 3 to 6 are the ones CHARACTER SELECT leaves to the game.
4. Which answer each question starts on, and what No and B do.
5. What the game gets when the save file is read-only or corrupted (on the copy).
6. Whether the mission and character are known in every mission load (sMission +0x18, sSaveDataMerce +0x1C).

### Facts found (dev-recomp, 2026-12-23)
Pictures: `screenshots/mock/m7/loading-src/`. Tests on a copy of the save folder.

1. **Loading unit:** `uGUI_NowLoading`, vtable 0x87BA68, on the top and the touch screen together. Its drawing starts and
   ends with the load. `uGUI_CockpitSub` keeps drawing through RESTART and "Continue?" Yes, `uGUI_Continue` through the
   latter.
2. **Mission known?** Not from these two: sMission +0x18 and sSaveDataMerce +0x1C were set in every load logged, also from the
   title to the hub. What started the load has to say whether it is a mission's.
3. **Texts:** only 01 to 18 are real, 19 to 39 say "Invalid Message". In the file's order: "Delete existing save data, and create new save data?",
   "Are you sure you want to continue without saving?", "Save data cannot be read because it has been corrupted.",
   "Saving data. Please do not remove the Game Card.", "Failed to save game. Please turn the system off and insert the Game
   Card again.", "Overwrite save data?", "Data has been loaded.", "Yes", "No", "Proceed without saving?" (never seen),
   "Saving...", "Loading...", "Deleting...", "Saved.", "Checking save data...", "Loading...", "Deleting...", "Saving...".
4. **States:** 1 working, 2 notice, 3 "Overwrite?", 4 "Are you sure...?", 5 failed, 6 corrupted and its delete question.
   Saving takes about 15 frames, "Saved." is up about 126 frames with its closing.
5. **Questions** all start on No. B did nothing on "Overwrite?" (the only one it was tried on).
   - "Overwrite?" No: "Are you sure?". No there: back to "Overwrite?", **a circle**. Yes there: on without saving.
   - Corrupted, A: the delete question. No: back to "corrupted", **a circle**. Yes: deleting, saving, "Saved.", the intro.
   - NEW GAME over a save: No goes back to the title.
6. **Failures, as in 0.2.0:** a read-only save hangs the game on "Saving data" for good. A write that fails shows "Failed to
   save game", but leaves the save empty (0 bytes), and the next start calls it corrupted. Both are fixed since (not released): the failures tried show "Failed to
   save game" and keep the old save.
   With AUTO SAVE on, answering the failure tries again at once, **over and over until a write works**; with it off,
   "Overwrite?" follows, and No, then Yes, gets on. So point 3 of "When a save fails" isn't what the game does today.
7. **Results:** in the port the touch popup (RESULTS, OK) covers most of the results' own numbers.
   A press while the medals are still being listed does nothing.

## What designer-ui-ux needs (mock 21)

**There already** (under `screenshots/mock/m7/` unless said):
- `png/8_flow_1_start_mission.png`, `png/8_flow_7_back_to_title.png`, `png/8_flow_9_game_captures.png` ("Loading" and "Back from
  the main menu" are the game's own screens, small). Source: `hub2_flows.js` `loading()` and `saved()`.
- The hub as built: `screenshots/textures/04_hub.png` (right half: upscaled), `screenshots/release-0.1.0/02_hub.png`.
- The hub's measures and other window shapes: `9_hub_measures.html`, `png/9_measures_6_21x9.png`, `png/9_measures_7_16x10.png`.
- Circuit lines: `assets/hub2/loading.png` (white on transparent), from `build/ui-tex/04_loading/tex/loading_ID_GSM.png`.
- The game's save window: `build/ui-tex/03_save/tex/save_ID_HQ.png`.
- Stages `assets/hub2/stage00-11_3x.png`, backdrops `bg00-11.jpg`; characters `art_*.png`; weapons `wp0-9_4x.png`; skills
  `skill_4x.png`; fonts `assets/font_opt.png` (OpticalA), `assets/font_eng.png`.
- "Continue?" before the load: `screenshots/scheme-notice/over_continue.png`.

**To capture first** (tester or dev-recomp, 1920x1080, hidden and muted):
1. Loading after START MISSION as the port shows it today: two pictures about 0.5 s apart, for the lines' movement.
2. The same after "Continue?" Yes, and after RESTART.
3. The first visible frame of the mission after loading.
4. "Saved." as the port shows it today: from the hub's Back, from OPTIONS, and after a mission.
5. "Data has been loaded." after CONTINUE.
6. CHARACTER SELECT's "Saved." as built (the window to match).
7. One save question and the failure message, if they can be reached.

**The mock's frames:**
1. Loading A and B, the same mission (2-2, Chris), side by side.
2. The chosen look's worst cases: the longest stage name, an EX mission, a second outfit, no skills, a very dark stage.
3. Hub to loading to mission: five frames, with times.
4. The load without a mission.
5. "Saving...", "Saved." on the dark backdrop, and "Saved." over OPTIONS.
6. A question on No, controller and keyboard bars; the failure.
7. 16:10 and 21:9 for loading and for one message.
8. The scheme notice over loading.

## Acceptance checks (dev-recomp, then the testers)
Hidden and muted, one instance at a time, on a copy of the save folder; no commit.

1. Every seen or confirmed place shows ours. Frame by frame, no frame of the game's lines, its window, the touch popup or the
   Windows arrow.
2. The level, stage, character, weapons and skills are the ones chosen, also just after changing them; after "Continue?" and
   RESTART too.
3. **Load times:** START MISSION to the first frame of play, five runs each with ours and with `REM3D_OWN_MENUS=0`, in game
   frames: no longer beyond the spread between runs.
4. A very short load doesn't flash; a long one (another program keeping the processor busy) keeps ours up to the end.
5. Buttons mashed through the load: no page skipped, no shot, no pause when the mission starts.
6. Focus lost while loading: no pause until play, then one. An unplug: the notice on top.
7. "Saved." goes by itself after 1 s and at once on A, Enter, Space and click; one press never answers two messages.
8. Questions open on No; Yes, No and Back work on every device; the box is on nothing else on the way.
9. Save read-only, and save corrupted: the message stays until answered, then the game goes on. The user's real save is never
   used.
10. An unknown message (forced) shows the game's own window.
11. The save file after "Saved." really has the change, checked by starting again.
12. AUTO SAVE on and off. 30 and 60 fps. 16:9, 16:10, 21:9. Original and upscaled graphics. `REM3D_OWN_MENUS=0`.
13. Recording: repeated screen grabs differ while the lines move.

## Answered by the user (2026-12-23)
Look B, notices gone after 1 s, the PC wording in "Texts". A failed auto save: the game's own retry stays (see "Decided").

## As built
- A failed auto save is tried again by itself for 5 s, still "Saving...", and only then told. Answering it tries again, as the
  game does. So point 3 of "When a save fails" holds only with AUTO SAVE off.
- Questions: B is No. The two circles stay the game's: "Overwrite?" No, "Are you sure?" No, and again; corrupted, No, and again.
  Yes to "Are you sure?" or to the delete question leads out of them.
- CHARACTER SELECT keeps drawing its own "Saving..." and "Saved.", now with these words and the bar's "OK".
- A save that another program holds when the game starts is waited for, up to 5 s; before, the game called it corrupted.
