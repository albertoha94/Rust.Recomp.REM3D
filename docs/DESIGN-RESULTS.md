# Mission results: design notes (RE:M3D)

Written 2026-12-23; mock 22 (version B) approved and built 2026-12-24: where the proposals below differ from "As built", that one holds. Facts checked by dev-recomp 2026-12-24 in hidden runs, results forced in a test build
(numbers, rank, gains, stage), unless said; the frames are the game's at 60 fps, from the first results frame (0) unless said.

How sure each thing is:
- **Decided**: the user's word or a standing rule.
- **Proposed**: the design's choice, not confirmed.
- **Seen**: in a capture or a logged run.
- **From the code**: read in the recompiled game or its text file for this spec, not watched in a run.
- **Unverified**: neither.
- **Verified**: dev-recomp's check, 2026-12-24.

## Decided

| Date | Decision |
|---|---|
| 2026-12-23 | The results are the next menu of our own |
| 2026-12-06 | The player never calls up the touch screen |
| 2026-12-07 | Our menus are one full screen, made from the game's own textures and fonts |
| 2026-12-15 | Menus fade, never pop |
| 2026-12-16 | The right mouse button does nothing in our menus |
| 2026-12-22 | The control scheme notice is always on top |
| 2026-12-23 | Button signs follow the controller in use (`DESIGN-CONTROLLERS.md`) |
| 2026-12-23 | "Saved." goes by itself after 1 s; a failed auto save is tried again, with no way on without saving (`DESIGN-LOADING.md`) |
| 2026-12-24 | Mock 22, **version B**: numbers, rank, gains, and the three skills in use with level and progress before and after |
| 2026-12-24 | The numbers count up; one press shows everything |
| 2026-12-24 | No "Time bonus" line |
| 2026-12-24 | 5-5's special way out: the save comes **before** the credits, and the credits can be skipped ("Skip" in the bar) |
| standing | 16:9, 16:10, 21:9; controller, keyboard and mouse |
| standing | It must look integrated: an earlier hub mock was "too basic" |
| standing | The user approves a mock before anything is built |

DUO is off. This is the solo screen; "DUO later" keeps the way open.

## As built (2026-12-24)
Mock: `screenshots/mock/m7/22_results.html`. Code: `overrides/results.c` (what the game hands over and is asked for) and
`launcher/src/menus/hub/results.rs` (the screen, the clock, the presses).

- **The order in time** is the table under "In which order". It ends with the last gain; without gains 0.2 s after the badge starts, or
  as the rank has landed.
- **HIGH SCORE's sound** (0x42): the game plays it at 1.8 s, our badge lands at 2.6 s. The game's is left out and the same sound is asked for as
  the badge lands, or at the skip; once.
- **Skills:** without one in use the screen is the mock's version A (no panel, larger rows). A level's points count from 0 again, so a bar that
  goes up a level starts over with what was left.
- **Medals** no longer hold back OK. The notice is ours from the results on, over the save, the loading, the hub or the credits, until a
  mission is played again; in play it is still the game's.
- **5-5:** as OK is pressed "credits seen" is set and the game sent its normal way, so its own save and its questions (a failed save
  too) come first; where that goes on to the hub, the credits come instead. They start as the first time ("ALL MISSIONS CLEARED!"), without
  the second save, and end in the title. The title's CREDITS can be skipped as before and shows the same bar.
- **Rank letters:** S, A and B are made from the player's own copy when the game starts; C and D, small there, are our drawings
  (`launcher/art/rank_C.png`, `rank_D.png`).
- **Not known** (a second player, a gain or a mission without words): the game's own screen for those results, one line on stderr.
- **After OK** the results' window is still there under the save's messages: from then on it leaves the pad alone. It once took A away from
  "Overwrite save data?" (AUTO SAVE off) and from "Failed to save game.".
- **16:10** has the missions' dark bands above and below: the game's picture is only 16:9 or 21:9 here. The mock fills them.
- **Play Coins** (2026-12-27, mock 29): the 5 a cleared mission brings and the total, beside the Skill Points and coming in with them. No step,
  press or sound of its own. Not there with 0 points, at 300 coins, or when they couldn't be written.
- **For tests:** `REM3D_TEST_RESULTS` (see `test_set_up` in `results.c`).

## What the game does today

### On the two screens
- **Top** (`uGUI_ResultMain`, `result_main.gui`), verified: a title bar "MISSION LEVEL 3-4", and five green bars over a slowly moving,
  dark picture of the stage: Enemies Routed; Max Combo, with an "x"; Score, the HIGH SCORE badge above it; Skill Points, with
  "Pts."; and, lower and apart, Rank. SS, S, A and B are drawn large, C and D small. The texture `result_ID_HQ` also holds a big P
  (what for: unverified) and the badge in several languages.
- **Touch** (`uGUI_ResultSub`, `result_sub.gui`): the title RESULTS, a list of what was gained, and "(A) OK". In the port it comes
  up as a popup and covers the numbers (`screenshots/mock/m7/loading-src/08_results_popup_over_the_numbers.png`).
- **Not there:** neither the texts nor the layout names we found have time left, accuracy, a bonus breakdown, deaths, or a button to play again.

### The list of what was gained (0x4BCA30, verified)
One at a time, in this order; **five** rows show, then the list moves up:

| | Text | At most |
|---|---|---|
| 1 | level-up sign + skill (`skill_level_up`), for the equipped skills | 3 |
| 2 | new sign + skill (`skill_get`) | 30 |
| 3 | new sign + character or outfit (`character_get`) | 16 |
| 4 | new sign + weapon set (`weapon_get`, by its character's name) | 9 |

- **Medals** (verified): never in this list. Their own notice, `uGUI_Trofy` (`trophy_get`), a star and the medal's name, comes over the top
  left of the results, one every 2 s, in the port behind the popup. It goes on over the fade, the hub and the credits.
- **Opened levels:** not here. "Access to Mission Level X has been granted" comes later, in the hub (ours already).

### Steps (`aMerceResult`, verified)
1. Fade in; the bars slide in from the left one after another, at frames 20, 41, 57, 73, 89 and 105; the last is in at 107 (1.8 s). The numbers
   don't count up. The touch screen comes up at the same time.
2. As it opens it already has the final numbers and puts score, rank and weapons used into the save data in memory. The file
   is written only by the auto save. **The skill points are added there too** (0x4C09AC).
3. The list runs: done at frame 50 with 0 or 1 gains, about 9 frames more for each further one (5: 87; 11: 141).
4. A, or a touch on OK: sound 9, and it closes. Before the list is done a press does nothing. After it, but before frame 107, a press
   only puts the bars in place, and the next one is OK. **OK is refused while medal notices wait** (0x6F3A18): that was the 14 s.
5. Then one of two ways:
   - **normal:** fade out from 40 frames after OK, auto save ("Saving...", "Saved."), loading, the hub.
   - **special** (+0x18C): mission 5-5, rank B or better, for the first time: fade out with the music, **the credits** (names on
     black, about 200 s, no button skips them), then the save, then the title, where the list is up and has CREDITS in it now.
     Closing the game during the credits loses that clear.

### Rank and high score
- Ranks: SS, S, A, B, C, D (`hub.rs` `RANKS`); B or better earns the mission's star.
- **HIGH SCORE** needs a score above this character's own record **and** above everyone's (from the code). A record for this
  character alone is saved; no badge for it was found.
- A better rank is saved; no sign for it was found.
- Verified: with everyone's record higher, the same score has no badge, and is still saved as the character's own record.
- What time is left is added to the score, 1,000 a second, before the rank and the records (0x5E025C).

### When there are results (verified; each mission run once to its time up)

The kind of mission decides, not the points.

| End of a mission | What follows |
|---|---|
| All enemies defeated | MISSION OVER, results (forced on 3-1) |
| Time up on 2-1, 3-4, 4-1 to 4-5, 5-1 to 5-4 and all of LV.EX | MISSION OVER, results with a rank, **even with 0 points** (rank D) |
| Time up on the others: 1-1 to 1-3, 2-2, 2-3, 3-1 to 3-3, 3-5, 5-5 | "Continue?", also with 95,000 points (tried on 3-1 and 5-5) |
| Death | "Continue?" |
| "Continue?", No, or QUIT | "Saved.", the hub; no results |
| Death in the same moment as the end | the end counts: once the mission is marked as ended, a death doesn't (from the code, 0x4DD370) |
| LV.EX's waves | a counter to 15 (sMission +0x114, from the code); its time up gives results as above |

The results can come with score 0, combo 0 and rank D. SS needs 90,000 points on most missions, 300,000 on 4-5, 120,000 on LV.EX.

So there is no "failed" results page known. If one turns up, it is this same screen with what the game gives, never a page we invent.

## Proposed: one screen, two moments

**The numbers**, then **what you gained**, on the same screen. No second page: nothing is hidden behind a press, and one press
fewer leads to the next mission. What the mission gives decides whether the second moment exists at all.

### What it shows
In the look of the hub and loading B: stage backdrop, slanted panels with cut corners, OpticalA for titles, Font_eng for text.

1. **Mission strip**, top left: RESULTS, the stage's picture (small), "MISSION LEVEL 2-2", the stage's name.
2. **The numbers**, left, under it: Enemies Routed, Max Combo ("x"), **Score** (the largest), Skill Points ("Pts."). The game's
   words and units.
3. **The rank**, the main thing: the letter very large, metal as in the game's texture, between the numbers and the character.
   SS is two S. C and D exist only small: designer-ui-ux checks that they hold up large.
4. **HIGH SCORE**, the game's orange badge at the score, only when the game gives it.
5. **The character** played, right, with the name, as in loading B, so hub, loading and results read as one journey.
6. **What you gained**, low on the right over the character: up to six rows, each with the game's picture of the skill, character or
   weapon set, its name, and the sign NEW or LEVEL UP. Without gains the panel isn't there and the character is seen whole.
7. **The actions bar**, bottom left.

If a medal turns out to be told here, it is a row of the same list with its star, last.

**The mock shows two versions:**
- **A:** as above.
- **B (recommended):** A, and the three equipped skills with level and progress to the next one under Skill Points, so
  the points mean something. Only if the values before and after can be read (fact 7); otherwise A.

Not on it: time, accuracy or bonuses the game doesn't give, a "new personal record" of our own, tips, a "Press" prompt outside the bar.

### In which order
Starts when the screen has faded in. Real time, the same at 30 and 60 fps.

| Start | What | Lasts |
|---|---|---|
| 0.0 s | fade in from black: backdrop, mission, character, empty rows | 0.2 s |
| 0.3 s | Enemies Routed counts up | 0.4 s |
| 0.7 s | Max Combo | 0.4 s |
| 1.1 s | Score | 0.8 s |
| 1.9 s | Skill Points | 0.4 s |
| 2.3 s | the rank comes down large to its place, a short shine | 0.3 s |
| 2.6 s | HIGH SCORE, if any | 0.2 s |
| 2.8 s | the gains, one every 0.35 s | up to 2.1 s for six |

- A row fades in with its label; its number counts from 0 to the value, quick then slow. A 0 shows at once, without counting.
- The rank isn't hinted at before it lands.
- More than six gains: the rows move up as in the game. Then up / down, the wheel or the left stick scrolls the list, with a
  small arrow at the end that has more. It never needs scrolling to go on.
- The count-up is **ours, for show**. The values are read once, whole, from the game.

### What a press does

| State | A / Enter / Space / left click | Bar |
|---|---|---|
| fading in, first 0.5 s | nothing | empty |
| running | **shows everything at once**: final numbers, rank, badge, all gains | "Skip" |
| all shown, first 0.5 s | nothing | "OK" fading in |
| all shown | **on**, once | "OK" (and "Move" if the list scrolls) |
| leaving | nothing | gone |

Guards against a double skip:
1. One press does one thing. It acts on the state it was pressed in and is never kept for the next one, except as in 4.
2. The 0.5 s after everything is shown counts whether it was skipped or ran out by itself. So a skip pressed just as the
   screen finishes doesn't leave it.
3. A button held when the results open does nothing until it is let go and pressed again. This matters: the left mouse
   button and Xbox A are busy as a mission ends. Key repeat isn't a press.
4. If the game isn't ready for its OK yet, the press is remembered, the bar goes at once, and the game gets one A as soon as it
   takes it. At most 0.5 s of that is fine; more, and the game's own list must be hurried (fact 5). Never two A.
5. That A must not answer "Saved." as well.

- **Click:** anywhere on the screen; there is one action, so no button and no selection box. The pointer is ours, shown if the
  mouse was used last.
- **B / Esc / Backspace, right click:** nothing, as in the game. There is nothing to go back to, and the bar doesn't show it.
- **Start / P, F1 / View, Tab / Y:** nothing.
- Printed A on Switch (the right button), Cross on PS5. Every control type.
- It never leaves by itself.

### Sound
- The game's own only: what it plays as the results open (0x3E, and a sound or voice that depends on the rank, unverified) and 9 for OK.
- The rank's sound must fall on the rank's landing, or the landing moves to it: the picture follows the sound, not the other
  way. On a skip the game's sound plays on.
- Skip: the game's decide sound, once. If the game has a counting sound, it is used; if not, the count is silent.
- One press is one sound. Our skip must not reach the game as an A.
- Music: the game's.

### Coming and going
- **In:** the game's MISSION OVER and its fade to black stay. Ours fades in from that black. The mission's HUD, the green
  bars and the touch popup never show, not for a frame.
- **Out, normal:** ours fades to black in 0.2 s, or with the game's fade if that is slower. Then "Saving..." and "Saved." on
  their dark backdrop, the short loading, the hub, as built. A slow save shows "Saving..."; never an empty black screen for long.
- **Out, special (5-5):** ours fades out; whatever the game shows then stays the game's. Nothing of ours covers it.
- AUTO SAVE off: "Overwrite save data?" follows, as built.
- The granted level's message comes in the hub, after the save, once.
- **Play again:** not added. In the hub the box starts on START MISSION with the same mission and character, so
  playing again is one press there. A button here would have to go round the game's save.

### Focus, unplugging, recording
- Focus lost: no pause, as built. The count goes on or waits, either is fine; the click that brings the focus back does nothing here.
- Controller unplugged: the notice on top, the bar changes signs, nothing is pressed.
- The scheme notice's corners (top left, top right) lie over RESULTS and the backdrop: allowed, never over the numbers or the
  rank. The mock shows it.
- The window isn't touched, so recording works as on the other screens.

### If something is unknown
A value or a gain we can't read or draw: the game's own screen, popup included, for that whole mission's results, and one log line.
Never half ours, never a made-up number. `REM3D_OWN_MENUS=0` keeps the game's.

### Shapes of window
- **16:9:** numbers left, rank in the middle, character right.
- **16:10:** the same, using the extra height between the rows; nothing smaller.
- **21:9:** backdrop and character to the edges, numbers and rank keep their size and stay together, as the hub does.

## DUO later
Not drawn or built now. So that it fits later:
- What goes from the game to the launcher is a list of players (now always one): character, outfit, numbers, rank.
- The numbers' panel can take a second column where the solo screen has the character; nothing in the solo layout depends on
  there being one.
- OK may have to wait for the other player: the state "pressed, the game isn't ready" already exists.
- While DUO is off, results with a second player show the game's own screen.

## Rules
1 (pointer free, never trapped), 3 (fades), 4 and 5 (keys, sounds, bar), 8 (no touch screen), 11 (our pointer), 12 (can be
recorded). 10 and 15: no choices, so no box. 14: no new gameplay key, so F1's picture stays. The guards come on top of rule 4.

## The facts, checked (dev-recomp, 2026-12-24)
Forced in a test build unless said. Everything asked is answered; what wasn't reached is at the end.

1. **When results come:** the kind of mission decides, never the points: the table above.
2. **Where the values are** (sMission = `*0x8D58D4`):
   - score +0x7C (at most 9,999,999), max combo +0x90, time left +0x68, stage +0x18 (0x203 = 3-4), solo thresholds for SS, S, A, B, C
     +0x2C..+0x3C; kills `[[*0x8D58BC+0x30]]+0xC`; skill points: worked out in 0x4C09AC, at most 10,000. No limit was found for kills and
     combo.
   - rank 0x715268: 0 SS, 1 S, 2 A, 3 B, 4 C, 5 D.
   - `uGUI_ResultMain` +0x184: 0 no HIGH SCORE, 1-6 the badge, by language. When only the character's own record is beaten: 0.
3. **The list:** skill level-ups (3 at most), new skills (30), characters and outfits (16), weapon sets (9). Each row is a picture and a
   name; the signs: a square with an arrow (level up), a square with a plus, a person with a plus, a gun with a plus. No medals.
   Captures 05b and 05c have the texts.
4. **Medals** won by the clear itself: over the results, from frame 1 on, one every 2 s (sound 0x40), and on over the fade, the
   hub or the credits. Won and saved whether the notice was seen or not. They hold back the game's OK (5).
5. **Readiness**, frames until the list is done:

   | Gains | 0-1 | 2 | 5 | 7 | 11 |
   |---|---|---|---|---|---|
   | 60 fps | 50 | 59 | 87 | 105 | 141 |
   | 30 fps | - | - | 51 (1.7 s) | - | - |

   The bars are done at 107 (30 fps: 65, 2.1 s). The 14 s were the medal notices, not the list.
   **It can be hurried safely:** `uGUI_ResultSub` +0x79C set to +0x7A0 - 1, and the medal check (the answer of 0x6F3A18 at 0x4BCFD4)
   skipped: OK worked at 147 with 11 gains; the same gains, NEW marks and medals were saved.
6. **Sound:** 0x50 with 30 s left; 0x31 at MISSION OVER, the music (group 2) stops 3 s later. Results: 0x3E and music 0x5D at 0,
   0x40 per medal, 0x42 at 107 **only with HIGH SCORE**, 9 at OK, then group 2 stops. Hub: music 0x5B, 7, 0x39; 0xA with an opened level.
   Credits: music 0x60, then the title's 0x5A. **No counting sound, no sound or voice for the rank.**
7. **Skills: can be read, so version B can be built.** sSkill `*0x8D58A4`, 12 bytes a skill: owned +0x1C, points +0x20, level +0x24; the
   equipped ones near +0x190. Points needed: table 0x8179C8 by the skill's type (0x8179E8): 9,000 / 16,000, 4,000 / 10,000,
   15,000 / 22,000, 17,000 / 32,000 for levels 2 / 3. The game adds the points in 0x4C09AC as the results open, so "before" must be read
   ahead of it. **Each of the three gets the full Skill Points** (0x4C0E40); only with Infinity 7 (skill 29) in use that one alone gets them, and
   no time bonus is added. The points are kept a level at a time, 0 at LV.3. Which of the three went up: `uGUI_ResultMain` +0x188..+0x18A.
8. **Animation:** the bars' slide is all. No count, no shine; nothing worth keeping but the moving picture behind.
9. **The special way out:** +0x18C is set for stage 5-5, rank B or better, while the flag "credits seen" (`0x92CD08`) isn't. Then: steps
   above. Seen in full once: results OK at 12 s, credits 12.8 to 213.3 s, saved as they end, the title at 218 s. No press skips them.
10. **Order from OK to the hub:** popup closes (20 frames), fade (40), "Saving...", "Saved.", loading, hub, then "Access to Mission Level 5
    has been granted." with sound 0xA; it stays until a press. It comes once per level, marked in the save. Gains are all in the results.
11. **The mission's end**, frames from its end: "Good job, soldier." at once, MISSION OVER within 0.7 s; the music stops at 180; the picture
    fades to black from about 235 to 300, **the HUD fading with it, not before**; first results frame at 306 (5.1 s; the same at 30 fps).
    Enemies go on moving, the player stands. When the pointer is let go was not logged.
12. **A held button:** stays "held" (sPad +0x8C) from play into the results and gives no press (+0x94) there until it was let go and
    pressed again. Tested with the left mouse button and Enter. A click beside the game's OK does nothing.
13. **Units:** `uGUI_ResultMain`'s class 0x87C5D4 (top, `*0x8B5C88`), `uGUI_ResultSub`'s 0x87C364 (touch). **Free slots:** 95 and 99-127.
14. **A repeatable test:** `REM3D_TEST_RESULTS` in `overrides/results.c`: ends a mission by itself and sets stage, score, kills, combo, time and gains.

**Not reached:** a medal's notice in the middle of play; real play to a rank (all results were forced, but the rank for a given score is the
game's own); DUO.

## Captures
1920x1080, original graphics, in `screenshots/mock/m7/results-src/`, all forced: 3-4, HUNK, 61,234 points, 42 kills, combo 17, rank S unless named.

| Files | What |
|---|---|
| `01_*` | the top screen alone |
| `02_build-up_01..10` | the bars coming in |
| `03_rank_*` | SS, S, A, B, C, D |
| `04a_*`, `04b_*` | the same score with and without HIGH SCORE |
| `05a_*`, `05b_*`, `05c_*` | the touch list: none, each kind, eleven |
| `06b_*` | a medal's notice at the results, behind the popup |
| `07_mission-end_1..7` | MISSION OVER to the first results frame |
| `08_ok-to-hub_1..6` | OK, saving, saved, loading, hub, a level granted |
| `09_after-5-5_credits_1..8` | the special way out |
| `10_time-up_1..2` | a time up with 61,234 points on 3-4 |
| `11_port-today_*` | the port today at 16:10 and 21:9 |

## What designer-ui-ux needs (mock 22)
**There already**, under `screenshots/mock/m7/` unless said: `png/21_load_1_2-2_B.png` (the look to continue) and its source
`21_loading.html`; `9_hub_measures.html`; `png/21_msg_2_saved.png`; signs in `png/20_*_9_bars_signs.png`; `assets/hub2/` with
`result.png`, `art_*.png`, `stage00-11_3x.png`, `bg00-11.jpg`, `skill_4x.png`, `wp0-9_4x.png`, `trofy_4x.png`, `chara_4x.png`; fonts
`assets/font_opt.png`, `assets/font_eng.png`. No earlier results drawing was found in m7.

**Frames:**
1. A and B side by side: 2-2, Chris, rank A, HIGH SCORE, two gains.
2. The usual case: rank B, no gains, no badge.
3. The worst case: most digits, SS, six gains with more below, the longest stage and skill names, a second outfit, a very dark stage.
4. Rank letters SS to D at full size.
5. The order: six frames with times, and the same moment before and after Skip.
6. The way out: results, "Saved.", loading, hub.
7. Bars: Skip and OK for keyboard, Xbox, PS5, Switch, Deck.
8. 16:10 and 21:9. Original and upscaled graphics.
9. The scheme notice over it.
10. A small sketch only: where a second player's column would go.

## Acceptance checks
Hidden and muted, one instance at a time, on a copy of the save folder; no commit.

1. Every number, rank, badge and gain equals the game's own (`REM3D_OWN_MENUS=0`, same state), for each rank and kind of gain.
2. Frame by frame from MISSION OVER to the hub: no green bar, touch popup, HUD piece, Windows arrow or blank page.
3. No press: it runs to the end, stays for 60 s, and never leaves by itself.
4. One press while running: everything final on the next drawn frame, and it is still there after 5 s. A second press, 0.5 s later: on.
5. Mashing A, Enter, Space and click at 10 a second from the last shot on: no more than one step per press, OK only after everything was shown,
   "Saved." not answered by the same press, no mission started in the hub by it.
6. The shoot button, left click and A held from play through the results: nothing until let go and pressed again.
7. A press just before and just after the count ends: it stays.
8. OK pressed early: the hub is reached with one press, the wait is 0.5 s at most, no gain or record is lost.
9. B, Esc, Backspace, right click, Start, F1, Tab: nothing, no sound.
10. After starting the program again: score, rank, skills, characters and sets are saved; NEW marks show in CHARACTER SELECT as with the
    game's own screen.
11. AUTO SAVE on and off; a save that fails: as in `DESIGN-LOADING.md`.
12. A level opened: its message once, in the hub, after the save.
13. The special way out of 5-5: as the game's, saved, and back to the hub or title.
14. More than six gains: all can be seen, by pad, keys and wheel.
15. Sounds: the list from fact 6, each once, the rank's on its landing; the skip's once.
16. All five kinds of signs, TYPE A to D, printed A on Switch; changing device and unplugging while it is up.
17. Focus lost and back by a click: no skip, no pause.
18. Same timing at 30 and 60 fps; 16:9, 16:10, 21:9; original and upscaled.
19. Time from OK to the hub: no longer than the game's own beyond the spread of five runs.
20. An unknown gain (forced): the game's own screen, one log line.
21. Repeated screen grabs differ while it counts.

**Run on 2026-12-24** (hidden, on a copy of the save, results forced; 0.3.0's code with this screen): 1-9, 11, 12, 14-16, 18-21 as asked, with
these limits: 1's save is byte for byte the game's own for one set with all kinds of gains, the ranks were checked by their thresholds;
16's TYPE B-D only as OK works there, printed A by a simulated pad. 10: score and medals after a restart, the NEW marks only by the save's bytes.
13: goes to the title as the game's, same save, also after a failed one and when closed during the credits. 17: the focus coming
back was tested by messages, not by a real click. 19: 5.3 s from OK to the hub's menu, the game's own 6.0 s (five runs each).
A real controller, real play to a rank, macOS, Linux and the Steam Deck are untested.

**No real screenshot exists, so look at these in the build:** ranks C and D large, a medal's notice, the scheme notice, a full list,
5-5's way out, a time up with points.
