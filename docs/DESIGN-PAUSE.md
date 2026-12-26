# Pause, its questions, and "Continue?": design notes (RE:M3D)

Written 2026-12-25; mock 25 approved ("Pause A / Continue A") and built the same day. Where the proposals below differ from "As built",
that one holds. Facts are from dev-recomp's hidden runs.

- **Decided**: the user's word or a standing rule.
- **Proposed**: the design's choice, built as written unless "As built" says otherwise.
- **Seen**: in a capture, or in the notes and code of what is built.

## Decided

| Date | Decision |
|---|---|
| standing | One full screen, the touch screen never shows; fades, no pops; the box starts on an enabled entry |
| 2026-12-15 | Xbox A selects, B goes back, on the pause and its questions too |
| 2026-12-16 | The right mouse button does nothing in our menus |
| 2026-12-19 | Esc toggles the pause; in a question it is No; in OPTIONS one step back. P / Menu close the pause too |
| 2026-12-20 | No help over the pause, no Help in its bar |
| 2026-12-22 | Focus loss, or unplugging the pad in use, pauses. Nothing resumes by itself. The scheme notice is on top |
| 2026-12-25 | No row in help for what a screen already shows by itself |
| 2026-12-25 | "Continue?": "Start on Yes" |
| 2026-12-25 | Mock 25: "Pause A / Continue A": the panel at the left; after death the question stands below "You Are Dead" |
| 2026-12-25 | B / Esc on "Continue?": asked twice, not answered, so they do nothing, as in the game |

## As built (2026-12-25)
Mock: `screenshots/mock/m7/25_pause_continue.html`. Code: `overrides/pause.c` (what the game shows, and its presses) and
`launcher/src/menus/hub/pause.rs` (the screens, the clocks, the mouse). The game still pauses, asks, plays its sounds and leaves by itself;
its three windows only aren't drawn.

- **"Continue?" after a death** stands in a row under "You Are Dead", on the game's own darkened picture, without the mission's name. The words
  come in larger and settle; the row shows only then, about 1.5 s after them, so nothing touches. **After time up** it is the black screen of section 3.
- **RESUME goes at once.** The game plays the row for a third of a second first; a click or A on RESUME now takes the way of B, with
  RESUME's own sound.
- **After Yes** the black comes over the question, which stays as it is under it: fading the question by itself would let the mission through and
  make parts lighter.
- **Coming back from OPTIONS** the game opens its list anew on RESUME; the row is put back on OPTIONS.
- **No time limit** in "Continue?" alone: the game's 20 s run only with two players.
- **B, Esc and Backspace on "Continue?"** do nothing. To let them answer No: `CONTINUE_BACK` in both files.
- **Held buttons:** `zakuro_ignore_held` (patch 0033) makes the game not see a button or key that closed the pause until it is let go.
- **The click that brings the window back** does nothing in OPTIONS from the pause either (it opened a row there before).
- **English only,** as all our menus: the game's own pause is French in a French game.
- **No boss's bar:** 3-5's boss has none on this screen, hit or not. Paused with the boss there: looked at.
- **The black after RESTART's or QUIT's Yes** lasts about 2.7 s till the loading screen. That is the game's own time; before, the mission showed during it.

## 1. The pause

**The mission stays the picture.** It is dimmed about 60 %, and the panel stands at the left, so the character, time, map and weapon
stay in view.

**It shows:**
1. PAUSED.
2. The mission: "LEVEL 2-2" and the stage's name, as in the results' strip. Nothing in play says which mission this is.
3. Four rows.
4. The game's line for the selected row.
5. The actions bar.

**Not on it:** time, score, objective, weapons, map. The mission's own HUD shows them behind the dimming, so they must stay readable
there. Skill names and levels are left out too: they can't be changed here, and the results show them.

| Row (the game's words and order) | Line under it (`MER_MSG_eng.gmd`) | A / Enter / Space / left click |
|---|---|---|
| RESUME | Resume game. | back to play |
| RESTART | Start the game over. | its question |
| OPTIONS | Change the game's settings. | our OPTIONS |
| QUIT | End game session. | its question |

- **First selected:** RESUME, each time the pause opens. After OPTIONS or a No, the row it came from.
- **Moving:** up / down, D-pad, left stick, W / S, one row a press, with the menus' fast repeat when held. It wraps, as OPTIONS' list does.
- **Mouse:** hover selects only once the mouse has moved; a click must be on a row. The pointer comes free at the window's middle, where
  no row is.
- **B, Esc, Backspace, Menu, P:** resume. Right click, wheel, Q / E, F1 / View, Tab / Y: nothing.
- **Bar:** Move (keyboard), Select, Resume. It follows the device used last.

### In and out
- In: the dimming and the panel fade in together over the 10 game frames used today. The HUD does not fade out and in again.
- The game's PAUSED band and its touch list are never seen, not for a frame. They go on running underneath, and get our choice.
- Out: panel and dimming fade over 10 frames, before the mission moves again (about 14 frames after the press, seen).
- **Nothing leaks into play:** a button, key or click used to resume does nothing in the mission until let go and pressed again. A click on
  RESUME never shoots; Esc held never pauses again.
- **OPTIONS:** the pause's panel fades out as OPTIONS fades in, over the same dark. Back from its list fades the pause in again. The
  mission never shows undimmed between them. OPTIONS itself does not change.
- **Sounds:** the game's own for open, move, select, back and resume, once each.

### Other things that happen
| | |
|---|---|
| Focus lost in the pause, OPTIONS or a question | Nothing changes. The click that brings the focus back chooses nothing |
| Pad in use unplugged | The notice; the bar changes to keys; nothing is pressed |
| Paused at MISSION START, a grab, a boss's bar, an instructor's text, low health | They stay in the picture, dimmed. Whatever lies under the panel is covered |
| Inventory grid, signal wheel, help, "F1 Help" | Gone first, as built |
| DUO, or anything the port doesn't know | The game's own pause, and one log line. `REM3D_OWN_MENUS=0` too |

## 2. RESTART and QUIT (proposed)
The approved look of `6_quit.html`, variant A: header, question, Yes / No. The pause's panel fades away behind it, and the mission stays dimmed.

| | Header | Text (the game's) |
|---|---|---|
| RESTART | RESTART | "Restart game?" and "(All unsaved progress will be lost.)" |
| QUIT | QUIT | "Quit game?" |

- **First selected: No,** in both. A slip costs the whole mission.
- Left / right move, no wrap. A chooses. **B, Esc, Backspace: No,** back to the list on the row it came from. Menu / P: nothing.
- The A that opened the question can't answer it: it must be let go first. The box is on nothing else on the way.
- Bar: Move (keyboard), Select, Back.
- QUIT goes to the hub, not to Windows. The title's question has the same words and does close the program. The words are the game's
  and stay; "End game session." is on screen just before.

### After Yes: only darker, never lighter
1. On the press the buttons are dead, and the dimming goes on to full black over 0.2 s, the question fading with it.
2. The black stays until the next screen of ours is there: the loading screen (RESTART), or loading, "Saving...", "Saved." and the hub (QUIT).
3. That screen fades in out of the black.

The mission is not seen again and does not move. The game is told Yes at once, so this costs no time. If no next screen has come after 5 s
the black goes and a line is logged, so a fault can't leave the player in the dark.

## 3. "Continue?" (proposed)

**Before it, the game's own stays:** the death, "You Are Dead", the time running out, the instructor's words, and the fade to black.

**The screen:** black, with "Continue?" large in the middle, the mission's level and stage name small above it, Yes and No below, and the bar. The
same after death and after time up. No score: the mission doesn't count, and a number would look like a result.

| Answer | What follows |
|---|---|
| Yes | black, our loading screen, the same mission with the same character |
| No | black, "Saved.", the hub |

- **First selected: Yes** (decided, 2026-12-25). The game starts on No (seen once).
- **B, Esc, Backspace: nothing**, as in the game. The bar shows Move and Select only.
- Left / right move, no wrap; hover and click work. Menu / P, right click, F1: nothing.
- **Time limit:** none alone. Two players have the game's 20 s, in the game's own screen.
- Focus lost: no pause; it waits. Unplugged: the notice, and nothing is chosen.
- After the answer: as "After Yes" above. The unit goes on drawing through the reload, so that can't tell the end (seen).

### The guard
The player is hammering buttons when this comes. All of these must be true before a press counts:
1. The question has been fully visible for 0.5 s.
2. No select or back press in the last 0.3 s. Someone still hammering is waited for, up to 2 s after it was fully visible.
3. The button was let go since the question came. Held from the fight, it does nothing.

- Until then Yes and No are drawn faint, without a box, and the bar is empty. They light up together when it opens.
- Presses before that are dropped, not kept. Moving counts from the same moment.
- Real time, the same at 30 and 60 fps.

## 4. What stays the game's
- The death and time-up pictures, their words, music and fade; MISSION START and MISSION OVER. Redrawing them would add nothing.
- The pausing itself: when it is allowed, the clock, the sound. Ours is only the picture and the choice.
- **Honestly:** "Continue?" works today. Ours adds a clean background, sharp text, the bar and a better guard, nothing more. It is worth
  doing because it can share the question window and the black after Yes. If time is short, the pause comes first.

## 5. Window shapes
16:9; 16:10: panel at the same height from the middle, nothing smaller; 21:9: the panel stays with the 16:9 picture's left edge, the dimming
goes to the edges.

## 6. Rules
1 (pointer free in the pause and "Continue?", taken again in play), 3, 4, 5, 8, 9, 10, 11, 12, 15. 14: no new gameplay key, so help and F1's
picture don't change.
**Exception:** rule 4's right click as Back, by the user's later word (2026-12-16).

## 7. Tests
Hidden, muted, one instance, on a copy of the save folder; never commit.

1. Every row by pad, keys and mouse, in TYPE A to D; wrap both ways; first row after each way back.
2. Frame by frame in, out, to OPTIONS and back: no band or list of the game's, no undimmed or blank frame.
3. Resume by A, B, Esc, Menu, P, Enter and click, each held for 1 s: no shot, no action, no second pause.
4. Esc 20 times quickly: never stuck, and the picture matches the state.
5. RESTART and QUIT: open on No; B and Esc are No; the A that opened them, held, answers nothing.
6. Yes to each: brightness never rises until the next screen; the time to play or hub is no longer than today.
7. The mission's clock is the same before and after a long pause with OPTIONS.
8. "Continue?" after a real death and after time up, with A, B, Enter and click at 5 and 10 a second from before the end: no answer before the
   guard opens, and at the latest 2 s after it is visible a press works.
9. The same with A held throughout: nothing until let go.
10. "Continue?" left alone for 3 minutes.
11. Yes: same mission, character, weapons and skills. No: "Saved.", the hub, records unchanged.
12. Focus lost and back by a click, and an unplug, in the pause, OPTIONS, both questions and "Continue?".
13. A change of control type in OPTIONS from the pause holds after resuming.
14. Signs for all five devices; printed A on Switch.
15. 30 and 60 fps; 16:9, 16:10, 21:9; both graphics; screen grabs differ while it fades.
16. `REM3D_OWN_MENUS=0`: the game's own, unchanged.

**Run on 2026-12-25** (hidden, on a copy of the save, from saved states), all as asked unless said here:
- 1: pad in TYPE A to D, W / S and Enter, Space, Backspace, Esc, the mouse. 3: TYPE A, B (A and B only) and C by pad; keys in TYPE C.
- 6: from the press on only darker, then black till the next screen, for RESTART, QUIT and "Continue?" (Yes and No), at 60 and
  30 fps. The loading starts no later than before: 657 game frames into the run against 698 for RESTART, 661 against 706 for QUIT.
- 8: 24 runs with A, Enter and click. Stopped 1.5 s after the question showed: no answer. Going on: answered 2.7 to 3.1 s after the game
  asks, 2 s after it could first be read. B at 5 and 10 a second never answers.
- 11: the mission, character, weapons and skills on the loading screen; records in the hub. Not compared byte for byte.
- 12: the window's focus and the unplug were pretended by the test script, not real.
- 14: simulated pads. 15: 16:10 and 21:9 at 60 fps on Vulkan; OpenGL at 16:9, 60 fps.

**Not tested:** a real controller, a real loss of focus, two players, macOS, Linux, the Steam Deck.
