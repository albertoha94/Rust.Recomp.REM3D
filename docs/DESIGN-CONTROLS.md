# Controls design notes (RE:M3D)

How the port plays on PC. "Decided" is the user's word, with its date. "Proposed" is the design for it, not yet confirmed.
"Waiting" needs the user's answer. The user's newest words win. Anything visual needs a mock the user approves first.
Older decisions and how they were built: `PORT_ROADMAP.md`, M7.

## Decided

| Date | Decision |
|---|---|
| 2026-12-07 | In our menus Xbox A selects and B goes back |
| 2026-12-09 | Keys: W A S D, right mouse aims (hold), left mouse shoots, R reload, E action, Left Shift, 1-4 |
| 2026-12-10 | In a mission the pointer is hidden and held in the window, aiming or not |
| 2026-12-15 | CHARACTER SELECT: Q profile, F costumes, Z weapons, C skills (Xbox Y, X, LB, RB) |
| 2026-12-16 | MISSION SELECT: Q (Xbox Y) changes SOLO / DUO, shown exactly when it works |
| 2026-12-16 | E, R and 1-4 do nothing in menus; right click is not Back |
| 2026-12-19 | "Make the pause be toggled with "ESC" like the other projects." |
| 2026-12-19 | "Add a help screen like the ones we have in other recomp projects." |
| 2026-12-19 | "I want to navigate pages with "Q" and "E" like in other projects": here and in future projects |
| 2026-12-19 | This file and the help screen's mock, approved: Esc, Q / E and help as below |
| 2026-12-19 | Q stays SOLO / DUO on MISSION SELECT and the profile on CHARACTER SELECT |
| 2026-12-19 | Help is one page with the mission's controls; the mission goes on behind it, clock included |
| 2026-12-19 | Help may cover the timer and the score; "Page Down" in two words, short forms for the longest key names |

| 2026-12-19 | TYPE C, and only TYPE C, gets weapon and herb controls of the port's own: see "TYPE C's weapons and herb" |
| 2026-12-20 | Tab opens an inventory grid of our own in a mission (mock 12 v2, approved): see "Inventory grid" |
| 2026-12-20 | "F1 Help" shows under the skill slots for 8 s when a mission starts (mock 11, the designer's recommendation) |
| 2026-12-20 | Keyboard and mouse first; the controller (Y opens and closes it) once that is settled |
| 2026-12-20 | "Make it reload without aiming": R alone reloads (TYPE A, keyboard) |
| 2026-12-20 | "Make it so I can pick items or interact with E, I DON'T want to shoot with E" |
| 2026-12-20 | TYPE A, keyboard: "move with just WASD" while aiming, "and remove the lock so that I can still aim with the mouse" |
| 2026-12-20 | "Free Shift if it's not needed anymore": it is, Shift (L) strafes when not aiming, so it stays |
| 2026-12-20 | Help: Inventory leaves the columns for the bar, "[Tab] Inventory" over a mission in play only (mock 14) |
| 2026-12-20 | "Don't show F1 while in pause. Only in gameplay.": no help over the pause, no Help in its bar; title and hub not decided |
| 2026-12-20 | Help's keyboard pages: "Inventory Tab" replaces the "Help F1" row (F1 is in the bar); controller pages keep Help |
| 2026-12-20 | TYPE A, keyboard: "Press S twice instead" of S + R for the quick turn |
| 2026-12-20 | "Disable the DUO button for now": the hub's DUO is dimmed and can't be chosen (keys, mouse); MISSION SELECT's SOLO / DUO switch and its prompt are off, it stays SOLO. Front end only (hub.rs DUO_OFF, menus.c DUO_OFF) |
| 2026-12-20 | "Instead of Enter, I want to select items with E" (in the grid) |
| 2026-12-20 | "Make Q heal instead. And the taunt move it to T for now." In the grid neither heals |
| 2026-12-20 | The skills leave the HUD (the grid has them); "F1 Help" takes their place, level with the score |
| 2026-12-20 | Mock 13: the skill plate at full size, sized once as the grid opens, "LV.n" at its top right |
| 2026-12-21 | Controller: "Lets go one controller type at a time." TYPE A first; TYPE B, C, D stay as they are and unplanned |
| 2026-12-21 | ~~Controller, TYPE A: a quick tap on Y opens the grid; Y held + D-pad signals as now; Y held 0.5 s alone taunts~~ (replaced the same day, below) |
| 2026-12-21 | Controller, TYPE A: the right stick aims while aiming, as the mouse does (aiming is now LT held, below) |
| 2026-12-21 | Controller, TYPE A: "Move the X action to A then. So now A pick up, open and interact. X Reloads." |
| 2026-12-21 | Controller, TYPE A: ~~"RB + A shoots"~~ (replaced below by RT); X reloads, aiming or not |
| 2026-12-21 | Controller, TYPE A: quick turn "Stick down + X" |
| 2026-12-21 | The game's own "Y" prompts: "Later, own step" |
| 2026-12-21 | The weapon quick select (mock of 2026-12-07, never built): "Drop it" |
| 2026-12-21 | Controller, TYPE A, the user's revision (replaces Y tap / hold, RB aiming, RB + A shooting, B herb, Y taunt): "For A: * LT is for aim aiming, instead of RB. * Make RB for herb. * Make left side of dpad equip grenades. * Move signals from Y to B, Y only opens the grid now. * Move taunt from Y to Right stick click. * Remove that fast forward thing from the engine. * Move shoot from A to RT." |
| 2026-12-21 | Controller, TYPE A: RT without LT does "Nothing" |
| 2026-12-21 | Controller, TYPE A: D-pad left "Only between grenades" (chosen over weapon, grenade 1, grenade 2, weapon) |
| 2026-12-21 | Help and Details: Aim is "One row" (now "LT + right stick", next rows) |
| 2026-12-21 | Controller, TYPE A: "Yes, left stick walks": while LT is held the left stick walks (as W A S D on the keyboard) and only the right stick aims; LB no longer needed for it, still strafes when not aiming |
| 2026-12-21 | Help's drawing: "I think right stick with 4 directions is redundant, better match it with the left stick." The right stick's glyph is drawn as the left stick's, with no arrows |
| 2026-12-21 | Fast forward: "Remove all of it": keyboard Tab, the right stick click, `--fast-forward` and the badge |
| 2026-12-22 | Signal wheel (see "Signal wheel"): "The 4 signals", "After 0.25 s held", "Centre", keyboard "Yes, on T held"; no dimming, the mission goes on. Mock 17 first |
| 2026-12-22 | Pause when the window loses focus (see its section): "Always on", sound "Like the game's pause", the pad while away "Ignored", unplugging the pad in use pauses: "Yes". No mock |
| 2026-12-22 | Controller, TYPE A, the game's button prompts ("Break Free"): "Follow the letter shown". While a prompt waits, the Xbox A / B / X / Y give the 3DS A / B / X / Y, so you press what you see; outside prompts the layout is unchanged (replaces the B-only trial) |
| 2026-12-22 | The control scheme notice in missions (see its section): "Always on top, if its necessary it should overlap." (the same top corners, over the HUD); a pad not in use unplugged "Show it, no pause"; plugging in "Nothing"; icon at mission start "No". Mock 18 approved: "Approve as drawn" |
| 2026-12-22 | The game's prompts show the button to press (see its section): how "Pad now, keyboard keys after a mock"; TYPE B, C, D on the pad "The button that answers it"; TYPE C's shoulders "Game's own "L" / "R"" (no LB / RB pill); the keyboard's grab "Y" "Show what answers it" (E if E answers it, else the left mouse button). Mock 19 for the keyboard first |
| 2026-12-22 | Mock 19 approved: "Approve look B": the keyboard's key drawn in the game's own disc style (orange, the game's dark rim, a white letter), not the port's keycap. The plain white letter departs on purpose from the game's dark-outlined letters, as drawn. Built after the pad part |

## Waiting for the user

The proximity bomb's "Place" sign on a controller (see "D-pad left: grenades"): "LT", the button that places it, in place of the
game's R?

TYPE B, C, D are not planned yet.

Nothing on "Signal wheel" or "Pause when the window loses focus" (all answered 2026-12-22).

Nothing on "The control scheme notice in missions" (answered and mock 18 approved, "Approve as drawn", 2026-12-22).

Nothing on "The game's prompts show the button to press" (answered 2026-12-22; mock 19 approved, "Approve look B").

## The mouse wheel and the sniper scope

Decided by the user (2026-12-25): "I want to swap weapons with the mouse wheel." "Scoping with a sniper rifle still uses the
old buttons and does not work, update the layout to the new buttons and to be used with the mouse wheel in the case of the
keyboard." And for help: no "Scope Zoom" row, "the commands can already be seen while scoping."
The signs and the controller: "Approve the single mouse sign and the D-pad zoom" (mock 23).

| Keyboard and mouse, every type | Scope not up | Scope up |
|---|---|---|
| Wheel up, 1 | previous weapon (1: not in TYPE C) | zoom in |
| Wheel down, 3 | next weapon (3: not in TYPE C) | zoom out |

- **Weapons:** the game's own change, as D-pad up / down: its order, animation, sounds and refusals, also while aiming. One
  notch, one weapon, at most every 0.1 s; a notch during a change waits for its end (the newest only). With a grenade in hand
  it goes to the last gun, either way, as 1 / 3 do. Nothing while T is held for the signals, nor in the grid, help, the pause
  or menus, and notches made there are dropped. LT / RT, F and the right stick's click stay TYPE C's only.
- **Zoom:** the game's own, 30 to 3 degrees, about 10 times larger. 6 notches end to end, each making the picture larger by the
  same factor (about 1.5), moved over 0.1 s, the same at 30 and 60 fps. 1 / 3 held go at the game's speed (0.5 s end to
  end). It stops at both ends.
- **Up** is the game's own mark (sGamePad +0x180), from the scope camera's start to its end. The weapon never changes by the
  wheel or 1 / 3 while it is up. For 0.2 s after it closes notches do nothing, so the last one of a zoom can't put the rifle
  away. 1 or 3 held since before it came up does nothing till pressed again.
- **Q and T** (3DS A and X, the game's own zoom in TYPE A, B and D) don't zoom on the keyboard. The game takes no herb and no
  signal while the scope is up.
- **Controller, TYPE A** (the port's layout): D-pad up zooms in and down out while held, at the game's speed, and neither changes
  weapon; RB and B do nothing. One held since before the scope came up, or closed, does nothing till pressed again.
- **Controller, TYPE B, C and D, and TYPE A with bindings of the player's own:** the game's own buttons, 3DS X / A, in TYPE C the
  D-pad up / down.
- **The signs** at the scope's left, in the game's own place, for the device used last, at once: the mouse with its wheel lit
  (keyboard and mouse, every type); the D-pad's cross (controller, TYPE A and C); the zoom's two buttons with the letters
  printed on them (TYPE B and D: Xbox and Deck Y / B, Switch X / A, PS5 triangle / circle as dark shapes). They are in the
  game's picture, so the pause and the fades cover them. The wheel can't be moved. A zoom
  button the player moved shows its own sign there instead of the cross or the letters.
- As in the original, the zoom starts at its widest each time the scope comes up; a reload, a hit or a weapon change closes it.
- Help: Change Weapon is `1 / 3 / wheel` on the keyboard in TYPE A, B and D, with the wheel lit. Details is unchanged.
- Code: overrides/scope.c (the zoom), overrides/type_c.c (the wheel), launcher/src/main.rs (extras),
  launcher/src/menus/scope_signs.rs (the signs).
- **The instructor's line** in mission 3-1, "Use (A) and (X) with the rifle at the ready position." (mock 24, version A: "Approve
  mouse sign A", 2026-12-25). It comes up once the first enemies are dead, after "Use your rifle to take down enemies from a
  distance." Only its two signs change, in every language; the words and their places stay. They follow the device used last,
  at once, also while the line is up:

  | | First sign | Second sign |
  |---|---|---|
  | Keyboard and mouse, TYPE A, B, D | mouse, arrow down (out) | mouse, arrow up (in) |
  | Keyboard and mouse, TYPE C (its own line has the D-pad up first) | mouse, arrow up (in) | mouse, arrow down (out) |
  | Controller, TYPE A | D-pad down | D-pad up |
  | Controller, TYPE B, D and TYPE A with bindings of the player's own | the letter of 3DS A | the letter of 3DS X |
  | Controller, TYPE C | the game's, D-pad up | the game's, D-pad down |

  The letters are as in the scope: Xbox and Deck B / Y, Switch A / X, PS5 circle / triangle. The instructor's other lines
  are the next section's. Code: overrides/lessons.c (SLOT_HINT: which text the box has), scope_signs.rs, prompt_sign.rs (the small mouse).

## The instructor's lessons

Mock 26 (`screenshots/mock/m7/26_lessons_medal.html`, "Approve, medal left", 2026-12-26). The lines of 1-1, 1-2, 1-3 and 2-3 that name
the 3DS's buttons or its touch screen say what to press on the device in use, at once when it changes, also while a line is up. The
box, its place, times, fades and voice are the game's.

- **English:** the whole line is ours. In the table `[ ]` is a sign, `/` a new row.

  | Line | Keyboard and mouse | Controller |
  |---|---|---|
  | 0x234 | Move with [W][A][S][D] in the direction / you wanna go. | Move [L stick] in the direction / you wanna go. |
  | 0x237 (A, B, C) | Tap [W][A][S][D] for small steps. | Push [L stick] lightly to walk. |
  | 0x298 (D, in its place) | Use [R] and [W] together to dash. | Use [3DS B] and [L stick] together to dash. |
  | 0x238 | Refer to your map at the top right / if you get lost. | the same |
  | 0x23A (C) | When you need to view your surroundings, / hold [aim] and look with [mouse]. | When you need to view your surroundings, just / use [ ], [ ], [ ], or [ ]. |
  | 0x294 (A, B, D) | just hold [aim] and look with [mouse]. | the same, with the stick that aims |
  | 0x23C (A, B, D) | A: Turn around quickly by pressing / [S] twice. B, D: Turn around quickly by pressing [R] / while moving backwards. | B, D's words, with [3DS B] |
  | 0x23D (C) | Do a quick turn by pressing [1]. | the same, [D-pad up] |
  | 0x240 (A, B, D), 0x241 (C) | Ready your weapon by holding [aim]. | the same |
  | 0x242 (A, B, D) | Target with [mouse], and shoot the drum with [LMB]. | the same, with the stick that aims |
  | 0x243 (C) | 0x242's words | You can target with either [ ], [ ], [ ], or [ ], / and shoot the drum with [ ]. |
  | 0x247 (A, B, D) | You can reload while holding your / weapon in the ready position by pressing [R]! | the same |
  | 0x248 (C) | You can reload by pressing [4]! | the same, [D-pad left] |
  | 0x249 | A, C: You can also reload without readying / your weapon first. B, D: Don't wait until it's empty to reload! | the same; TYPE A with a button moved has B's |
  | 0x24A | To switch weapons, roll [wheel]. | To switch weapons, press [ ] / or [ ]. |
  | 0x24B (A, B, D, right after it) | You can also pick one in your inventory / with [Tab]. | A: the same, [3DS X's place, Y on an Xbox]. B, D: Switch weapons with [D-pad]. |
  | 0x24C (A, B, D) | A: Ready your weapon with [aim], and use [W][A][S][D] / to move at the same time. B, D: Ready your weapon with [aim], but if you press / [Shift] as well, you can move at the same time. | the same, with [L stick] or LB |
  | 0x254 | You can use a herb by pressing [ ]. | the same |

  0x24B: the number keys are the D-pad and don't pick a weapon by its number, and TYPE B and D have no inventory on a controller.
- **The player's own keys** (RECOMP SETTINGS): the sign is the key's. A button with nothing on it: "That one has no button yet. / Set it in
  RECOMP SETTINGS.", with no sign. TYPE C's herb on nothing: "Open your inventory with [Tab] to use / a herb.",
  on a controller "Use a herb before your health gets too low!". A line too wide
  is made smaller: to 95 % for 0x24C with two "Backspace".
- **Other languages:** the game's words stay and each sign in them is ours (A6 in the spec).
- `REM3D_OWN_MENUS=0`: the game's own.
- Code: overrides/lessons.c (which line), launcher/src/menus/lessons.rs (words and signs), prompt_sign/line.rs (the drawing), scope_signs.rs
  (the places). `REM3D_TEST_LINE=<file>` puts any line in the box.

## The player's own buttons

Decided and built (2026-12-27; mocks 28 and 30). RECOMP SETTINGS' pages CONTROLLER and KEYBOARD AND MOUSE, in the place of zakuro's F2 / Home
menu, which is gone.

- **Three sets**, one button for each action, rows named by what they do in the control type in use: TYPE A on a controller (its actions, by
  what a button means, so the Switch's A and B by their letter); TYPE B, C and D on a controller (the 3DS's buttons by place, and TYPE C's
  weapons and herb); the keys and mouse buttons, for every type. Each is the same on every controller.
- **Setting one:** select it, then press the new one within 5 seconds, once all that was held is let go. One in use changes places with it,
  and the line says so. Esc, Menu, 5 seconds, focus loss and unplugging cancel. It works at once, the new button once pressed again.
- **Fixed:** the menus' own keys and buttons, Esc, F1, F5, F8, F11, the wheel, the mouse's movement, the sticks, Start, Select, Home, and what the
  system uses (Alt, Win / Cmd, Caps Lock, Print Screen, media). A grab still takes the letter it shows, wherever that button was moved.
- **The rules go with the action:** only while aiming (Shoot), only while not (Action, Taunt), the D-pad only signals while Signals is
  held, and so on.
- **Players from before:** the keys stay. Buttons never moved: nothing changes. Moved ones stay in the B / C / D set, and TYPE A keeps that layout
  until RESET.
- **Aim speed** (CAMERA AND AIM): 25 to 300 %, sideways and up / down, the mouse's and the controller's apart, on top of the game's AIMING SPEED;
  the scope too. The 100 % is as before. **Aim button** and **walk key** (TYPE D: run key): held, or pressed once. A pressed aim ends
  with what ends a held one, and with a hit, a grab, the pause, focus loss, unplugging and a change of device; it never comes back by
  itself. A pressed walk ends with the mission.
- Code: launcher/src/controls.rs (the tables, what everything that shows a button reads), menus/controls_page.rs and menus/recomp.rs (the
  pages), pad.rs (TYPE A, the aim's latch), overrides/aim.c and keyboard.c; zakuro patch 0038.

## TYPE C's weapons and herb

Decided and built (2026-12-19). In TYPE C the game changes weapons and uses the herb only by touching its weapon panel, which
the port doesn't bring up in a mission, so neither could be done there.

| | Keyboard and mouse | Xbox |
|---|---|---|
| Previous / next weapon | mouse wheel up / down | LT / RT |
| Use herb | F | right stick click |

- They are the game's own weapon change and herb, as D-pad up / down and A are in the other types: the same order (empty
  slots are skipped), animation, sounds and refusals.
- **Only in TYPE C and only in play** (the wheel in every type since 2026-12-25, see above)**:** nothing in menus, the pause, help, "Continue?" or loading. A key held since before, or
  pressed there, does nothing later.
- **One press, one step.** A held trigger or F doesn't repeat. One wheel notch is one weapon; notches closer than 0.1 s
  together count at most every 0.1 s, and nothing is left to do after the wheel stops.
  A notch made while a weapon change is still under way waits for its end (the newest only). During a reload or a hit
  the press is refused, as in TYPE A.
- **Movable since 2026-12-27**, on RECOMP SETTINGS' pages, but for the wheel ("The player's own buttons" below). Two controls never share a
  button there: they change places. In an older file with F, LT, RT or the stick click on a button the game reads, that binding wins and
  the control says "Not set".
- Help and Details show both rows in TYPE C, with the wheel, the triggers and the right stick lit in help's drawing.
- With `REM3D_OWN_MENUS=0` they work the same, as they are controls and not a menu; only the port's help and Details, which
  would list them, aren't there.
- The right stick click never brings up the touch screen.
- Unchanged by TYPE A's controller layout (2026-12-21); zakuro's fast forward, which shared RT and the click outside
  TYPE C's play, is gone (patch 0020).

## Esc and the pause

Decided and built (2026-12-19).
Follows RE:VS (Esc = pause, and Esc in the pause dialog = resume) and RE4 (Esc opens the menu and goes back in it).

Before, Esc did nothing in a mission: it was only a menu key.

| State | Esc |
|---|---|
| Mission in play, aiming or not | opens the pause (the 3DS Start) |
| The message pages before MISSION START | what Start does there: skips all of them, and the mission starts (no pause) |
| While the mission fades in, before the first page | nothing, and the press isn't kept |
| MISSION START | opens the pause |
| PAUSED list | resumes |
| RESTART / QUIT question | No, back to the PAUSED list. P and Menu do nothing there |
| OPTIONS from the pause | one step back: Details, page, OPTIONS list, PAUSED list. It never jumps to the mission |
| DEFAULT question | No |
| Help | closes help only |
| a control waiting for its new button (RECOMP SETTINGS) | cancels that only |
| Loading, fades | nothing, and the press isn't kept |
| "Continue?" | nothing, as in the game: it takes only Yes or No (`DESIGN-PAUSE.md`; it starts on Yes) |
| MISSION OVER, results, save notices | nothing, as Xbox B there: only A (Enter, left click) goes on |
| In-mission scenes | what Start does there; not checked if any exist |
| Title, hub and its screens | Back / Quit, unchanged |

- **One press, one step.** The Esc that opened the pause does nothing in it until let go and pressed again. The Esc that
  resumes can't pause again while held.
- **Esc is Start only in play.** In the hub the game's Start begins the mission, so Esc must never send it there.
- **P stays** as the Start binding and can be moved in RECOMP SETTINGS. Esc is fixed, like the menu keys: it works whatever Start
  is bound to, and can't be put on anything (there Esc cancels).
- **P and the Xbox Menu button also close the pause**: the game does it itself (checked).
- **Held on:** whatever closed the pause (A, B, Menu, Esc, P, Enter, Space, a click on RESUME) does nothing in the mission until let go
  and pressed again (2026-12-25).
- The pause keeps its sounds and pointer rules; the screen is ours since 2026-12-25 (`DESIGN-PAUSE.md`).

## Pages: Q and E

Decided; built for MEDAL (2026-12-19).
Follows RE4 ("Menu pages: LB / RB, Q / E") and RE:D (phone pages, save lists, merchant).

1. Where a screen has pages or tabs side by side, **Q is the previous page and E the next** (Xbox LB / RB).
2. Only the key with a page to go to is shown and works. The pages don't wrap.
3. E still never selects. Enter, Space and left click select. On a screen without pages E does nothing.
4. These keys are fixed, whatever Q and E are bound to in missions.
5. A key held since before the screen came does nothing until let go.
6. On a screen without pages, Q can be that screen's own action.

| Screen | Pages? | Change |
|---|---|---|
| MEDAL | 2 | Z / C become Q / E; Z and C do nothing there. LB / RB, the wheel and the arrow stay |
| OPTIONS | no: a list that opens CONTROL, GAME and AUDIO | none |
| CONTROL, Details | no: left / right change the type; Details is on the key bound to X (Q) | none |
| MISSION SELECT | no: levels and missions are reached by moving | none |
| CHARACTER SELECT | no: F swaps the outfits, Z and C open panels | none |
| Help | one page | Q / E if it ever gets a second |

## Help screen

Decided and built (2026-12-19), after `screenshots/mock/m7/10_help.html`.

**What the other ports have:** a "controls picture" on F1 / View, for the device in use, closed by the same key or Esc / B. It
is one page with gameplay keys only (the user, 2026-12-15, RE:D); keys a screen shows in its own bar are not on it.

**Layout: RE:VS's**, a drawing of the device above two columns of actions with their keys. RE4 and RE:D join labels to the
drawing with lines, which needs fixed keys. Here the keys can be changed and there are four control types.

**Content:** title "Keyboard and mouse" or "Controller", the control type in use (TYPE A-D), the drawing with the used keys
lit, and the mission's actions.

As built, each row checked in the game (2026-12-19). Keyboard and mouse defaults / Xbox:

| Row | TYPE A, B, D | TYPE C |
|---|---|---|
| Walk, Rotate, Run, Strafe, Aim, Shoot, Reload | as Details says for the type | as Details says; Reload is 4 / D-pad left |
| Quick Turn | S + R / left stick down + A; TYPE A on the keyboard S twice (2026-12-20) | 1 / D-pad up |
| Change Weapon | 1, 3 and the wheel (the port's own, 2026-12-25) / D-pad up, down | the wheel / LT, RT (the port's own) |
| Signals | T + 1-4 / Y + D-pad | 3 + Q, R, T, left mouse / D-pad down + face buttons |
| Action (pick up) | E (the port's own, never a shot) / X: the shoot button, not aiming | E / RB: the same rule |
| Use Herb | Q / B | F / right stick click (the port's own) |
| Reload (TYPE A, keyboard) | R, aiming or not | as before |
| Dash (Wesker only) | 2 / D-pad right | the same |
| Pause | Esc, P / Menu | the same |
| Help | F1 / View | the same |

- The first table here had Action on E: wrong. The game's own prompt says Y (R in TYPE C), and A is the herb.
- LT / RT are the 3DS's ZL / ZR, which the game never reads; in TYPE C the port uses them.
- **It follows the player's bindings, control type and last device.** A key that isn't on the drawing shows in the list only.
- **OPTIONS > CONTROL > Details stays.** There the player compares types; help shows the one in use. Both read one table, so
  they can't disagree. Help adds what Details leaves out: the rows from Quick Turn down.

**Opening: F1, or View on the Xbox controller**

| Where | Opens? |
|---|---|
| Title: PRESS START, NEW GAME / CONTINUE, the list | yes |
| Hub main menu | yes |
| PAUSED list | no (yes until 2026-12-20: "Don't show F1 while in pause. Only in gameplay.") |
| Mission in play | yes |
| Hub sub-screens, OPTIONS, any question | no: their own bar or Details shows their keys |
| Loading, movies, "Continue?", results, notices | no |

- The actions bar shows "Help" before Back / Quit exactly where it works. The pause has a bar without it:
  Move (keyboard), Select, Resume (Help left it on 2026-12-20, when help stopped opening over the pause). In play no key is shown, as today.
- **Closing:** F1, View, Esc, Backspace or Xbox B. That press does nothing else. In a mission Xbox B is the 3DS A button, so
  closing must not also do an action.
- It fades in and out over 0.2 s, with the game's sounds, over the dimmed screen. The menu behind takes no input and keeps
  its selection.
- **In a mission:** the mission goes on, the pointer stays held, and moving, aiming and shooting still work.
  P or the Menu button closes help and pauses. Help closes by itself when play ends.
- The title's 20 s wait for its movie must not run out under help.
- **Keys it takes over:** F1 is zakuro's freeze today and gives that up in this port. View is the 3DS Select today:
  the game doesn't use it. Select stays on Backspace.
- The pictures for PS5, Switch and Steam Deck pads are in `DESIGN-CONTROLLERS.md` (2026-12-23).

## Inventory grid

Built 2026-12-20 from mock 12 v2 (`screenshots/mock/m7/12_inventory.html`), keyboard and mouse only. The 3DS reached the
grenades and the herb only on its touch screen; the grid is ours, not the touch screen's art.

- **Tab** opens and closes it in a mission in play (not under the start pages or MISSION START). **Esc** closes it and does
  not pause. P closes it and pauses. It fades in and out over 0.2 s, with help's sounds. The mission keeps running.
- Left plate: WEAPONS (the three of the set) and ITEMS (herb, then the two grenade slots, as the touch screen orders them)
  with their counts, SKILLS below. Right plate: the selected slot's picture, its name from the game's text, its counts or
  the skill's effect at its level, and IN HAND. The slot in hand is filled orange.
- The box opens on what is in hand. WASD (the circle pad's keys) and the arrows move it, held keys repeat after 0.4 s every
  0.15 s; it doesn't wrap and skips what can't be chosen (an item at 0, a slot with nothing). The mouse over a slot moves the
  box there; our pointer shows over the grid while the mouse is in use (2026-12-20, it used to hide over the plates).
- Which grenade is in slot 4 and which in 5 is the mission's (its first and second grenade kinds: hand grenade, flash
  grenade or proximity bomb, 15 missions have the bomb): names, pictures and counts follow it. A mission with one kind shows
  what the touch panel shows in the other place: the hand grenade beside a flash grenade or a bomb, the flash beside a hand
  grenade. Item pictures are centred on the icon, not the sheet's cell.
- The skill plate (mock 13): the effect at Font_eng 3.0, 62 apart from the plate's top + 400, wrapped at 530; the plate's
  height, max(560, 400 + 62 (n - 1) + 88), is set when the grid opens from the longest of the three skills at their
  levels and kept till it closes. "LV.n" (the game's skill_level_0n) at its top right.
- E or a left click: a weapon or a grenade is put in hand and the grid closes; the herb is used and it closes; a
  skill does nothing. The pick goes through the touch screen's own path in the game (sGamePad 0x6F91E4 / 0x6F930C,
  overrides/inventory.c), so the game decides: when it refuses (reloading, hit, grabbed) its "no" sound plays and its
  "no use" sign shows on the slot for 0.4 s; the grid stays.
- Inside it Q, R, T, 1-4, right click, the wheel and F1 do nothing (no herb, no reload); E only chooses; the character
  stops.
- It closes by itself when play stops: the pause, time up, "Continue?", results.
- With `REM3D_OWN_MENUS=0` there is no grid and no prompt; Tab does nothing there (fast forward removed 2026-12-21).
- **Tab** opens the grid in a mission in play and does nothing elsewhere (zakuro's hold-to-fast-forward is gone, patch 0020,
  "Remove that fast forward thing from the engine", 2026-12-21). If a player binds a 3DS button to Tab, that binding wins and the
  grid has no key (none of the defaults or the user's settings use Tab, 2026-12-20).
- Help shows "[Tab] Inventory" in its bar, before "[F1][Esc] Back", only when it is open over a mission in play on the
  keyboard (and no console button is on Tab); there Tab closes help and opens the grid, and Tab is lit on the keyboard
  drawing. Over the title and the hub there is no Tab entry and Tab does what it did (mock 14, approved
  2026-12-20; it was a row in the left column before). On the keyboard pages of every type the last row on the right
  is "Inventory Tab", where "Help F1" was (the user, 2026-12-20); F1 stays lit on the drawing, it is in the bar.
  The controller pages keep "Help View". Details does not list it: its nine rows are full in TYPE C.

## Keyboard in missions (2026-12-20)

Built after the user's hand test of the grid. Keyboard only; the controller is the next step.

| Key | Before | Now |
|---|---|---|
| E | the 3DS A: use the herb | **Action** of its own: holds the shoot button while not aiming (Y; R in TYPE C), so it picks up, takes a time bonus, jumps down, does the prompts' "Y". While the aim button is held it does nothing, and a hold ends for good when aiming starts. In the grid it chooses |
| Q | the 3DS X: signals (Q + 1-4), and the taunt alone | the 3DS A: use the herb (TYPE A, B, D; in TYPE C the A button turns the player right) |
| T | C-stick up (the game never reads it) | the 3DS X: signals (T + 1-4) and the taunt |
| Y | nothing | C-stick up (never read) |
| R | the 3DS B: reload only while aiming (R held + R key); S + R quick turn | the same, and in TYPE A R alone reloads, S + R too (overrides/keyboard.c) |
| S S | | TYPE A: quick turn (S pressed twice), instead of S + R |

- **How R reloads:** the game asks "reload pressed?" (sGamePad 0x6F9B68) also outside aiming, from the upper body's
  waiting and running states (Upper::WaitState 0x56E7B8, FullMoveWaitState 0x56C64C, after checking the weapon can be
  reloaded; that is how TYPE C's D-pad left reloads); in TYPE A it says yes only with R held.
  Here it says yes there for a fresh B without the circle pad held down. Only in TYPE A and with the keyboard and mouse
  used last: in TYPE B, B + circle pad turns, in TYPE D it runs. The reload, its sound and its refusals are the game's.
- **How E acts:** zakuro's `action_keys`: while E is held the console's Y (R in TYPE C) is held, as overrides/keyboard.c
  names it each frame, only in play with the player acting, never with the grid up. If a console button is bound to E,
  that binding wins and E is not Action.
- **Bindings move by themselves** (zakuro key update "rem3d q herb, t signals, e action (2026-12-20)"): C-stick up T to Y,
  X Q to T, A E to Q, each only while still on its old key and only if no other button is on the new one.
- Mission keys never act in menus: Q stays the menus' page key and CHARACTER SELECT's profile, E MEDAL's next page.
- Help, Details (TYPE A keyboard: Reload "R"), README and the grid's bar follow.
- **Quick turn on S twice (TYPE A, keyboard, 2026-12-20):** the game turns when sGamePad 0x6F8934 says "circle pad down
  held + B pressed" (its one caller, WaitUpperUseState 0x564F24). overrides/keyboard.c answers it instead: yes once after
  S is pressed, let go within 0.25 s, and pressed again within 0.30 s of letting go; not while aiming, under help, the
  grid or menus; never for S + R, which now reloads like R alone. A long hold then a tap is no turn, nor a third tap
  right after a turn. Help's Quick Turn row shows "S S" (the key the circle pad's down is on, twice). Details has no
  Quick Turn row (the game's rows), so it is unchanged.

## Walking while aiming, TYPE A on the keyboard (2026-12-20)

The user, after trying TYPE A: Shift + W A S D walked while aiming but the mouse didn't aim; walk with W A S D alone
and keep the mouse aiming.

- **The game's TYPE A:** while R is held the circle pad aims; R + L + circle pad walks while aiming, the aim held
  still (getAimVector gives nothing while L is held, 0x6E0748). L + circle pad without R strafes.
- **Now (keyboard and mouse used last, TYPE A only):** while the right button aims and W A S D are held, zakuro adds L
  (`zakuro_move_adds`, named by overrides/keyboard.c each frame in play), so it is the game's own walk while aiming; and
  aim.c lets the mouse's motion thru with L held in TYPE A on the keyboard. W A S D never aim any more while the
  right button is held (the mouse does). Shooting while walking is the game's, as with Shift.
- **Shift stays:** without aiming, L + circle pad is TYPE A's strafe, which nothing else does. Shift + W A S D while
  aiming does the same as W A S D alone.
- TYPE B, C, D and the controller are unchanged. Details and help, TYPE A on the keyboard: a "Move While Aiming
  R + W A S D" row after Strafe. To make room in help's left column, Inventory moved to help's bar (mock 14, the user
  chose it over smaller rows).

## Controller, TYPE A (2026-12-21)

Decided 2026-12-21 (Decided table), revised by the user the same day; not built. Mock 16 comes first, redone for the
revision. "One controller type at a time" (the user): **TYPE A only.** In TYPE B, C and D the pad stays exactly as it is
(no grid on the pad, no right stick aim, no layer). Xbox pad only, as the rest of the port. Anything visual waits for an
approved mock. "Unchecked" below means read from the code or the docs, not yet seen in the game: dev-recomp checks it first.

**Kept as it is:** zakuro's layout by position (2026-12-05): Xbox B = 3DS A, A = 3DS B, Y = 3DS X, X = 3DS Y, LB = L,
RB = R, LT = ZL, RT = ZR (neither read by the game), left stick = circle pad, Menu = Start, View = help. In our menus and on
the game's screens A selects and B goes back (2026-12-07, 2026-12-15); LB / RB turn pages (2026-12-19). Everything below
applies only in a mission in play, in TYPE A, with the pad.

### TYPE A on the pad

| Action | Before (zakuro's layout) | Now (the user, 2026-12-21) | The 3DS button the game gets |
|---|---|---|---|
| Aim | RB held + left stick | **LT held + right stick** (the left stick walks) | R held |
| Shoot | RB + X | **LT + RT** | Y, while aiming |
| Action: pick up, open, interact, the prompts' "Y" | X, not aiming | **A**, not aiming | Y, not aiming |
| Reload | RB + A | **X**, aiming or not | B (and the reload override) |
| Quick turn | stick down + A | **stick down + X** | circle pad down + B |
| Use herb | B | **RB** | A |
| Signals | Y + D-pad | **B + D-pad** | X held + D-pad |
| Taunt | Y | **right stick click** | X alone |
| Inventory grid | none | **Y**: opens and closes, no timing | nothing |
| Grenades | touch screen only | **D-pad left** | the touch panel's pick (as the grid) |
| Walk while aiming | RB + LB + left stick, aim held still | **LT + left stick**, the right stick aims; LB not needed | R + L held (L added by the port) |
| Strafe, weapons, dash, pause, help | LB + stick, D-pad up / down, D-pad right (Wesker), Menu, View | the same | L, D-pad, Start |

Unused in a TYPE A mission after this: the left stick click, and A while aiming. Fast forward is gone (below).

**The layer.** In TYPE A, in play, the port gives the game the 3DS buttons of the last column in place of zakuro's layout.
- "In play" is keyboard.c's own test (`keyboard_frame`): sGamePad +0x2A8 and +0x2A9 set, the hub not up, the grid not up.
  So the start pages, MISSION START, the pause, "Continue?", results and every menu keep A select, B back, LB / RB pages,
  and the screens' own X / Y. LT, RT and the right stick click do nothing there, as today (fast forward gone).
- A button held while the layer comes or goes stays what it was until let go (as `Gamepads::follow_menu`), so a press
  never counts twice or changes meaning mid-hold. LT held as the grid or help closes does not aim until pressed again.
- **Only with zakuro's default pad bindings** for every button in the table (A B, X Y, Y X, B A, LB L, RB R, LT ZL, RT ZR,
  nothing on the right stick click), until 2026-12-27. Now the layer has a table of its own, action to button, and stays on whatever
  the player moves ("The player's own buttons" below). Only a player who had moved one of them before keeps zakuro's layout with those bindings,
  until RESET on the CONTROLLER page.
- **LT aims:** LT held gives the game R held. RB is then the herb (the 3DS A), not R. The trigger counts as held past half
  way, let go under a third (dev-recomp may use zakuro's own trigger threshold if it has one).
- **RT shoots:** while LT is held, RT gives the game Y (pressed and held as RT is). Without LT, RT does nothing
  ("Nothing", the user, 2026-12-21: the game only shoots while aiming). RT held before LT shoots nothing until let go and pressed again.
- **A acts:** A gives the game Y only while LT is not held; while aiming A does nothing (the shot moved to RT). An A held
  when aiming starts ends there for good, as E on the keyboard.
- **X reloads, aiming or not:** the "reload pressed?" override in overrides/keyboard.c (0x6F9B68, the two upper-body
  callers) answers yes for a fresh 3DS B with the pad used last too, but **not while the stick is held down**: that is the
  game's quick turn, which keeps its own getter (0x6F8934) on the pad. The S S override stays keyboard-only.
- **RB uses the herb:** the game's own A, with its sounds and refusals.
- **B + D-pad signals; B alone does nothing.** When B goes down the port keeps the 3DS X from the game. At a fresh D-pad press
  while B is held, the game gets X held and that D-pad press (X one game frame before the D-pad if the game needs it
  first; dev-recomp checks with a log), and X stays held until B is let go. B let go with no D-pad press: nothing, no taunt.
  While B is held the D-pad never changes weapon, dashes or picks a grenade. A D-pad held before B was pressed does not
  signal until pressed again. This is the old Y rule without the grid and the timing.
- **The right stick click taunts:** a fresh click gives the game X alone, as a quick press of Y did before (same length of
  press; dev-recomp measures what the game needs, unchecked). Not while LT is held (a hard push while aiming with the
  right stick must not taunt), not while B or the D-pad is held (it would be a signal), and the click held does not repeat.
- **Y opens and closes the grid** on its press, at once. The game never gets X from Y any more, so there is no tap or hold
  timing, and Y can't signal or taunt.
- **D-pad left: grenades** (below).

**D-pad left: grenades.** In TYPE A the 3DS reached grenades only on its touch panel; D-pad left now picks them through the
same path the grid uses (overrides/inventory.c: the answers to "touched?" 0x6F91E4 and "which?" 0x6F930C for uPlayer
0x584574, which calls 0x4FF1B4), so the change, its sounds and refusals are the game's. "Only between grenades" (the user,
2026-12-21):
- From a weapon, a press equips grenade 1 (slot 4), or the only kind that has a count.
- With a grenade in hand, a press switches to the other grenade if it has a count: grenade 1, grenade 2, grenade 1...
- With one kind and it already in hand, a press does nothing (no sound: nothing was refused).
- With no grenade that has a count: the game's "no" sound (4, as a refused grid pick), nothing else.
- **Back to a weapon:** D-pad up / down, the game's own weapon change: both go back to the weapon held before the
  grenade (+0x38), the next press to the one after. The grid also goes back to a weapon.
- **Checked in play (2026-12-27, 5-3 with hand grenades and bombs picked up there):** a weapon to grenade 1, 2, 1...; D-pad up and
  down from a grenade; a last grenade thrown and a last bomb placed go back to the weapon. On the keyboard 1, 3 and the wheel do
  the same from a grenade, 2 and 4 nothing. With none, D-pad left changes nothing (muted run, so the sound was not heard).
- **The proximity bomb isn't aimed:** with it in hand the game turns its aiming flag off (sGamePad +0x2A9), and the aim button
  places it (LT; the right mouse button), with the sign "Place". Until 2026-12-27 we took that flag for "the player can't act":
  with the bomb in hand Tab, Y, D-pad left, the rest of TYPE A's layout and the pause on lost focus did nothing. Now those go
  by the player's own state (`rem3d_player_acts`, overrides/inventory.c). The sign shows the game's letter, R, on a
  controller, though LT answers it (Waiting: the user's yes for an "LT" there).
- A grenade thrown until none is left: the game goes back to the weapon held before (+0x38), as today.
- Refused by the game (reloading, hit, grabbed, or not asked within PICK_FRAMES): its "no" sound, as with the grid. No
  sign is drawn (the grid's "no use" sign is on the grid's slot only).
- One press, one step; a held D-pad left does not repeat. Not while B is held (that is a signal).
- What the game itself does with D-pad left in TYPE A in play is unchecked (the roadmap's "What the buttons do" names only
  up / down and right; TYPE C reloads on it). dev-recomp logs its readers first; the port keeps D-pad left from the game in
  TYPE A play except under B (signals).

**What the code says about the buttons involved** (keyboard.c, the roadmap's "What the buttons do"; dev-recomp confirms
by logging every reader of the 3DS A, B, X, Y, R and D-pad left bits in a TYPE A mission before building):
- **The 3DS B in TYPE A in play:** reload with R held, quick turn with the circle pad down. No menu or cancel use in play
  is known. In TYPE B it turns, in D it runs, which is why the layer is TYPE A only.
- **The 3DS Y:** the action when not aiming, the shot while aiming. Split now between A (not aiming) and RT (aiming).
- **The 3DS X:** signals with the D-pad, the taunt alone. Whether the game taunts on X's press, on its release or after a
  hold without the D-pad is unchecked; it decides how B holds X back and how long the click's X lasts.
- **The game's own prompts** draw the 3DS's "Y". They already didn't match the pad or the keyboard (E); now they mean A.
  Left as they are: "Later, own step" (the user, 2026-12-21).

### The game's button prompts ("Break Free"), TYPE A on the pad (decided 2026-12-22)

"Follow the letter shown" (the user, 2026-12-22). Measured by dev-recomp (overrides/keyboard.c, mission 1 grab states):
- **How they work.** A grab shows a letter and "Break Free" (cActionCommand, a press-button param). **One press** of that
  button frees the player; no mashing. Another face button (after a short grace, ~0.5 s) **fails** it and the enemy
  bites. Presses before the prompt starts waiting (it shows ~0.5 s before) don't count. It waits about 5 s.
- **The letter varies:** each prompt in the data has a face button plus a D-pad arm or L / R (the latter for TYPE C). In
  TYPE A it is always a face button: A, B, X or Y (all four are in the data; B, X and Y were seen in play). The ordinary
  action prompt (pick up, jump down) is the separate "Y" action: not a letter prompt, A stays the action there.
- **Built:** while a prompt waits (keyboard.c tells the launcher each game frame, slot 87), a face button **pressed then**
  gives the 3DS button of its own letter (A A, B B, X X, Y Y) until let go or the prompt ends (at least 4 frames, so a
  press that ends the prompt still reaches the game), then nothing until let go: no taunt, signal, reload or grid comes
  from it, and Y does not open the grid. RB and RT pressed during a prompt give nothing until let go (the herb's A and the
  shot's Y would answer or fail it). A button held from before the prompt keeps its layout meaning.
- **LT + RT on a "Y" prompt:** the game can't tell the shot from the action (both are the 3DS Y and the prompt reads the
  pressed Y), so on the 3DS the shot would answer it; here RT pressed during a prompt gives nothing, so only the Xbox Y does.
- Stick prompts (roll, direction) use the left stick, which the layout leaves alone. Help and the controls picture show
  nothing new: the prompt draws its own letter, which is now the button to press.
- Tests only: `REM3D_PROMPT_BUTTON=<hex>` makes every prompt but the action ask that button (80001010 X, 80002020 A,
  80004040 B, 80008080 Y); `REM3D_KEYS_LOG` logs "prompt waits for".

### Inventory grid on the pad (TYPE A)

The grid as built (mock 12 v2), with these pad controls. Everything else (what it shows, refusals, closing by itself when
play stops, `REM3D_OWN_MENUS=0`) is as with the keyboard.

| | TYPE A |
|---|---|
| Open, in a mission in play | Y (on its press) |
| Move the box | D-pad, left stick |
| Choose (weapon or grenade to hand, herb used) | A |
| Close | Y, B; Menu closes it and pauses |
| Do nothing inside it | X, RB, LB, LT, RT, the right stick and its click, View |

- **Y** opens the grid on its press, with B held too (no signal starts: B's X was never given without a D-pad press).
  A Y held as the grid closes does nothing until let go.
- **Opening while aiming** works, as Tab does: the character stops, aiming ends. Buttons held as the grid opens or closes do
  nothing until let go and pressed again (the port's rule for menus), LT included: after the grid, aiming needs a new press.
- **Closing presses do nothing else:** the B that closes never signals, the Y that closes never reopens, RB in the grid
  never uses the herb, and the A that chooses never acts after the grid closes.
- D-pad left in the grid only moves the box (no grenade change).
- **The box** opens on what is in hand, skips what can't be chosen, doesn't wrap. Held D-pad or stick repeat as in our
  menus with the pad (rule 7): 0.4 s, then every 0.15 s; the stick counts past 0.5 and again once back under 0.3.
- **The pointer:** a pad press hides our pointer over the grid until the mouse moves (the selection box wins, rule 7);
  in play the OS pointer stays held (rule 1).
- **Its actions bar** with the pad: Move (D-pad), Select (A), Back (B, Y), in that order (rule 5),
  as the keyboard's bar with Xbox glyphs. It changes with the last device while the grid is up. Mock needed.
- Hot-plug: a pad unplugged with the grid up leaves it up with the keyboard's bar; with B, LT or RT down, everything they
  gave the game is let go (no signal left held, aiming ends). Focus loss: the same. The grid itself stays up on focus
  loss, as with Tab.

### Help and Details on the pad (TYPE A)

The rows follow the live bindings and the swap (one table, `details_rows`, as today), so help and Details can't disagree.
TYPE B, C, D pages are unchanged.

| Row | Details, TYPE A, pad | Help, TYPE A, controller page |
|---|---|---|
| Walk, Rotate, Run, Strafe | unchanged | unchanged |
| Aim | LT + right stick (was RB + left stick); "One row", "left stick walks" (the user, 2026-12-21) | the same |
| Walk while aiming | (no row in Details) | none needed: Walk's left stick already says it; the keyboard's "Move While Aiming" row stays keyboard-only |
| Shoot | LT + RT (was RB + X) | the same |
| Reload | X (was RB + A) | the same |
| Quick Turn | (no row in Details) | stick down + X (was stick down + A) |
| Change Weapon, Dash, Pause | | unchanged (D-pad up / down, D-pad right, Menu) |
| Use Herb | | RB (was B) |
| Grenade (new) | | D-pad left |
| Signals | | B + D-pad (was Y + D-pad) |
| Taunt (new) | | right stick click |
| Action (pick up) | | A (was X) |
| Last row on the right | | "Inventory Y" in place of "Help View", as the keyboard pages (2026-12-20); View is in the bar |

- The right stick's glyph, in the drawing and in the rows, is drawn as the left stick's, with no arrows (the user,
  2026-12-21: "better match it with the left stick"). In every type, as it is one glyph.
- Lit on the drawing: LT, RT, LB, RB, A, B, X, Y, D-pad, both sticks, the right stick's click (as TYPE C's herb shows it),
  Menu, View. Not lit: the left stick click.
- Details TYPE A on the pad gets an Aim row, LT + right stick, last as on the keyboard page: 7 rows (mock 16 4b, approved
  2026-12-21; this line said "keeps its row count" before the mock).
- Help's controller page: 17 rows, 9 left and 8 right (mock 16 2b, approved; this line said 16 before the mock). With 9 rows
  in a column the rows are drawn at 89 % (pitch / 64 px), so the glyphs don't touch; fits at 16:9, 16:10 and 21:9.
- **Help's bar over a mission in play, pad used last, TYPE A:** "Y Inventory" before "View B Back", as "[Tab] Inventory" on
  the keyboard (mock 14). There Y closes help and opens the grid; B closes help and never signals. Over the title and the
  hub, and in TYPE B, C, D, no such entry.
- **The "F1 Help" prompt** in a mission still isn't drawn when the pad was used last; no pad version is proposed.
- Rule 14 asks for every pad type (PS5, Switch, Steam Deck). This port supports the Xbox pad only (see Help screen), so only
  Xbox pictures change; flagged for the user, not proposed.

### What the mocks must show (mock 16, redone for the 2026-12-21 revision; designer-ui-ux, from the built screens; the user approves before building)

1. **The grid with the pad's bar**, TYPE A, over a mission: Move (D-pad), Select (A), Back (B and Y), in that order, the
   Xbox glyphs of the port's bars; the selection box on the slot in hand, our pointer not drawn. Same layout as mock 12 v2.
   With a grenade slot that has a count, so the grid shows what D-pad left steps through.
2. **Help's controller page, TYPE A**, with every row of the table above in its place: Aim "LT + right stick"
   (one row), Shoot "LT + RT", Reload X, Quick Turn stick down + X, Change Weapon D-pad up / down, Grenade D-pad left,
   Use Herb RB, Signals B + D-pad, Taunt right stick click, Action A, Dash D-pad right, Pause Menu, Inventory Y in Help's
   place. Lit on the drawing: LT, RT, LB, RB, A, B, X, Y, D-pad, both sticks and the right stick's click, Menu, View; the
   left stick click not lit. The right stick's glyph drawn as the left stick's, no arrows, in the drawing and the rows.
   Show it at 16:9 and say whether 16 rows fit at 16:10 and 21:9 at the current text size.
3. **Help's bar over a mission with the pad:** "Y Inventory" then "View B Back", as mock 14's keyboard bar.
4. One frame of **OPTIONS > CONTROL > Details, TYPE A on the pad**, with the new Aim (LT + right stick),
   Shoot (LT + RT) and Reload (X) rows.
5. Not drawn any more: the "» fast forward" badge (nothing to mock; the mock set just has no frame with it).

States with no real screenshot to check in the build: the grid's pad bar, help with the pad over a mission, Details TYPE A
on the pad after the change, a refused D-pad left (no grenades: sound only, nothing drawn over the HUD), the game's "Y"
prompt over a pickup with the pad (stays as it is; checked only so it is known). Nothing new is drawn over the HUD, so
nothing can collide with the game's health bars, messages or results.

### What changes elsewhere

- The weapon quick select (LB held or a D-pad press, mock of 2026-12-07) is dropped ("Drop it", 2026-12-21).
- Fast forward is gone in every type and screen, keyboard included (above).
- README's controls table, the roadmap ("What the buttons do", the right stick click note, the grid's Tab note) and this
  file's TYPE C / grid mentions of fast forward follow in the same change.

### Tests (testers, after dev-recomp's own checks)

Each tester: run the game in the background, hidden and muted, one instance at a time, on a copy of the save folder
(`%APPDATA%\REM3D`); never commit. A platform that is off or has no build is skipped and named. With no real pad, zakuro's
scripted presses (`REM3D_PRESS`, `pad_*`, held with `~ms`) stand in and say so in the report.

1. **TYPE A on the pad, in a mission at 30 and 60 fps:** walk, run, turn, strafe, aim with LT + right stick (the left
   stick walks), shoot (LT + RT; RT alone does nothing, A while aiming does nothing), reload (X, aiming and not), action with A
   (pick up, a time bonus, jump down, a prompt), A while backing away picks up, herb (RB), weapons, dash (Wesker), quick
   turn (stick down + X: turns, doesn't also reload). Each matches the table above and help's rows. Buttons held across
   MISSION START, the pause, help and the grid don't change meaning; LT held as the grid closes doesn't aim.
   **TYPE B, C, D on the pad:** exactly as before (zakuro's layout, TYPE C's LT / RT / click), no grid on Y.
2. **B, Y and the click:** B + each D-pad direction signals (B first, and B and the D-pad in the same instant); B alone
   does nothing, quick or long; B held then D-pad never changes weapon, dashes or picks a grenade; the click taunts, not
   while LT, B or the D-pad is held, and a held click doesn't repeat; Y opens and closes the grid at once, never signals or
   taunts; LT + RB never uses the herb as R.
3. **D-pad left:** with no grenades: the "no" sound only; with one kind: a weapon to the grenade, then presses do nothing;
   with both: a weapon to grenade 1, then grenade 2, grenade 1... and never back to a weapon (REM3D_INV_GIVE=h,a,b to have
   them); D-pad up / down from a grenade go back to a weapon; while reloading or hit: refused with the "no" sound; a
   grenade thrown until none is left goes back to the weapon; held doesn't repeat.
4. **The grid on the pad:** opens on what is in hand; D-pad and stick move, held repeats, no wrap, skips the empty; A
   chooses a weapon, the herb, a grenade; a refusal (reloading, hit) keeps it up with the "no" sound; B, Y and Menu close
   (Menu pauses); the closing press does nothing else; RB and D-pad left inside do nothing else; opened while aiming,
   aiming needs a new LT. It closes by itself at the pause, time up, "Continue?" and results.
5. **The right stick:** aims only while LT is held, the same turn for the same tilt and time at 30 and 60 fps, AIM SPEED
   1-5 and invert change it; LT + left stick walks (with and without LB) while it aims, forward and sideways as W A S D
   do, the left stick never aims at any tilt while LT is held, walk speed noted for full and half tilt; TYPE C's herb on
   the click unchanged.
6. **Fast forward is gone:** Tab held on the title, in menus, the pause and loading, RT and the click held anywhere, in
   every type and with `REM3D_OWN_MENUS=0`: the game never speeds up and no "» fast forward" badge shows; `--fast-forward 4`
   on the command line is refused or ignored without breaking the start. TYPE C's LT / RT / click still work.
7. **Bindings:** any of TYPE A's actions on another button: the layer stays on, the action and its rules go with it, and help /
   Details show it.
8. **Menus and our screens with the pad:** title (starts on NEW GAME when CONTINUE is greyed), quit question, hub, MISSION
   SELECT (DUO off), CHARACTER SELECT (Y profile, X costumes, LB / RB panels), MEDAL (LB / RB), OPTIONS and Details for each
   type, RECOMP SETTINGS, the pause, "Continue?", results, help (View opens, View / B close; not over the pause).
   A selects, B backs, LB / RB page, LT / RT / the click do nothing, the game's sounds, our pointer hidden while the pad
   is in use.
9. **Help and Details** on the pad: TYPE A's rows and lit buttons above, all rows fit at 16:9, 16:10, 21:9; TYPE B, C, D
   unchanged.
10. **Hot-plug and focus loss:** plug out, and Alt+Tab, at the title, in a mission, with the grid up, with B held, with LT
   held aiming with the right stick: nothing stays held (no signal, aiming ends), prompts and the scheme notice switch;
   the pointer is free outside the window and held again in play.
11. **Switching device:** keyboard to pad and back in a mission, with help up and with the grid up: bars, help pages, the
   "F1 Help" prompt (keyboard only) and the pointer follow the last device; TYPE A keyboard changes (R, E, Q, T, S S, WASD
   while aiming) still work after the pad was used.

## Signal wheel (decided 2026-12-22)

**Decided; mock 17 approved by the user on 2026-12-22 ("Mock 17"); built 2026-12-22 (tested in hidden runs; see "Built"
at the end of this section, which wins over the design text where they differ).** Separate from "Controller, TYPE A" above, which is built and waits for its
commit; nothing here changes it. The user, 2026-12-22, after testing B + D-pad on the Xbox controller: "works, i design a
wheel that shows up when i press b so that the user can see the prompts and the commands he can do." Answers the same day:
shows "The 4 signals"; appears "After 0.25 s held"; sits in the "Centre" (chosen over the bottom left I recommended);
keyboard "Yes, on T held"; no dimming, the mission goes on (told so, no objection).

**What it shows:** while B is held (the signal button), the four signals and which D-pad direction sends each. Not a
list of every command: help on View does that.

**What the game has (from the code, `build/symbols.csv`):** the player's gesture states are EmotionGoState,
EmotionComeOnState, EmotionWaitState, EmotionYesState, EmotionProvokeState (the taunt, X alone) and EmotionHandOverState
(handing over, DUO). So the four signals are **Go, Come on, Wait, Yes**. Unchecked, dev-recomp first:
- which D-pad direction starts which state (log the state each of B + up / right / down / left starts in a TYPE A mission);
- the game's own words for them (its message archives, the manual's text if the romfs has it) and any icon for them
  (designer-ui-ux searches the textures: touch screen panels, the TYPE C help art, the partner's speech marks). Where
  the game has none: the state names above in the game's Font_eng, and no icon, only the D-pad arm.

### When it shows
- **TYPE A, pad used last, a mission in play** (the layer's own "in play": not the start pages, MISSION START, the pause,
  "Continue?", results, menus, help or the grid), and only while B gives signals (the layer is on; with the player's own
  F2 bindings, no wheel).
- **After B is held 0.25 s with no D-pad press** ("After 0.25 s held"). A quick B + D-pad sends its signal with no
  wheel, so a player who knows them never sees it flash. A D-pad press before 0.25 s cancels the wheel for that hold.
- Fades in over 0.12 s and out over 0.15 s (rule 3). No sound of its own: it is not a menu and the signal's own voice is
  the feedback.
- **Not while a grab prompt waits** (slot 87): B is a letter there. If a prompt starts with the wheel up, the wheel goes
  at once (no fade) the same frame, and does not come back for that B hold. B held from before the prompt keeps its
  layout meaning, as built; only the drawing goes.
- **Never while LT aims:** the game refuses signals while aiming (measured, see "Built"); LT pressed with the wheel up
  removes it for that B hold.

### How it works
- **The D-pad sends, as now:** a fresh D-pad press under B sends that signal at once (no release-to-send, no stick
  selection: the right stick aims, the left walks). The wheel only shows; it never changes what is sent.
- **The chosen arm lights** in the game's orange (the grid's "in hand" fill) for 0.3 s, then dims back. Only if the game
  started the gesture (the player's state is one of the four); a refused press (mid-reload, hit, grabbed) lights nothing.
  If dev-recomp can't read that, it lights on the press.
- **It stays while B is held**, so a second signal can follow; B let go: it fades out (a lit arm fades with it).
- Not interactive: the mouse doesn't point at it, our pointer isn't drawn, the OS pointer stays hidden and held (rule 1).
- **Dims nothing; the mission goes on** (timer, enemies, moving, aiming, shooting). It is a HUD hint, not a menu and not
  the touch screen, so rule 8's dimmed popup and "no stick popup" don't apply: it is ours, on the top screen, and called up
  by the signal button the player is already holding. Told to the user, no objection (2026-12-22).

### Where it sits: the centre ("Centre", the user, 2026-12-22)
- **A ring around the centre of the game's picture, hollow in the middle.** Four separate arm plates (up, right, down,
  left, in D-pad order), no plate behind the middle: the crosshair / laser dot zone at the centre stays clear and the
  game shows through between the arms. Each arm: the D-pad arm glyph, the icon if the game has one, the name. The plates are
  dark like the grid's but lighter, about 70 % opaque, as play goes on behind them.
- **Clear of the aim, as best it can:** the hollow middle is at least about a fifth of the picture's height across (the
  mock fixes it), so the laser dot and its target in the middle are never covered while aiming in the usual way. The
  laser's beam from the gun to the dot crosses the lower-left arm area and can't be avoided; the arms sit close to the
  middle, not at the edges, so the screen's sides (where enemies come in) stay open. Unchecked: where the game's
  crosshair / laser dot really sits while aiming (exactly the centre, or offset with the over-the-shoulder camera):
  dev-recomp measures it, and the hollow is centred on that point if it is not the picture's middle.
- **What it covers:** the middle of the play view, where the enemy in front usually is; the character's head and
  shoulder under the left arm (the camera keeps the character left of centre); pickups and their "Y" icons in the middle
  of the view. Nothing of the HUD (score, timer, map, messages, weapon are all at the edges). The game's grab prompt
  ("Break Free") is never under it, as the wheel goes while one waits.
- **Kept small:** it shows only while B is held, so covering the centre lasts as long as the player chooses. Size: the mock,
  with the arms no larger than needed for one name each in Font_eng.
- Anchored to the game's picture, not the window, so 16:10 and 21:9 keep it centred on the picture.
- **Collisions:** the "F1 Help" prompt is top left and keyboard-only: never together. The pause, help, the grid,
  "Continue?", results and the touch popup all remove it first (below). Unknown, to check in the build: the game's own
  middle-of-screen drawings (MISSION START's banner, a "time bonus" / combo number, a boss name, damage flashes).

### With the rest
| | The wheel |
|---|---|
| Y (grid) with B held | the grid opens (as built), the wheel goes at once; after the grid, B needs a new press |
| Menu (pause), Esc | the pause opens, the wheel goes at once; nothing is left held (as built) |
| View (help) | help opens, the wheel goes; B closes help and never signals (as built) |
| Time up, death, "Continue?", results, mission end | goes at once |
| Focus loss, pad unplugged | goes at once with everything B gave the game (as built) |
| Switching to the keyboard | goes (pad wheel); see the keyboard below |
| The right stick click (taunt) | already refused while B is held; unchanged |

### The keyboard
Signals on the keyboard are **T + 1-4** (T is the 3DS X; 1-4 are the D-pad up, right, down, left as bound) in TYPE A,
B and D. Decided ("Yes, on T held"): the same wheel on T held 0.25 s with no 1-4 press, the arms labelled with the keys bound
to the D-pad (1, 2, 3, 4 by default), on the keyboard in TYPE A only for now ("one controller type at a time"); TYPE C's
signals (3 + Q, R, T, left mouse) wait for TYPE C's turn. Not with a console button bound to T other than X.

### Rules
Follows 1 (pointer held), 3 (fades), 5 (no actions bar: not a screen), 9 (no pointer arrow), 14 (no new key: help's Signals
row is unchanged; nothing goes on F1). Rule 8: not broken (not the touch screen, not a menu); no dimming, as the user
accepted.

### What the mock must show (mock 17, `screenshots/mock/m7/17_signal_wheel.html`, designer-ui-ux; the user approves first)
1. **The wheel over a mission in play, TYPE A, pad**, from a real mission screenshot (`screenshots/pad-type-a/`), in the
   centre: four arm plates around a hollow middle, Xbox D-pad glyphs, the names (the game's words if found, else Go /
   Come on / Wait / Yes as placeholders, marked so), the game's icons if any.
2. **The same while aiming** (LT held, laser on, from a real aiming screenshot): the laser dot clear in the hollow middle;
   say what the arms cover.
3. **One arm lit** in orange (a signal just sent).
4. **The keyboard version**: arms labelled 1 2 3 4 in the port's key-cap glyphs.
5. At 16:9, plus one frame at 21:9 showing it stays centred on the game's picture.
States with no real screenshot, to check in the build: the wheel while a grab prompt starts (must vanish), over the
game's middle-of-screen texts, at 30 and 60 fps fading.

### Tests (after dev-recomp's checks)
B tapped with a D-pad press inside 0.25 s: signal, no wheel ever drawn (frame grabs). B held 0.25 s: wheel; each direction
sends its signal and lights its arm; a second direction under the same hold works; B let go: fade. A refused signal lights
nothing. A grab prompt starting with the wheel up: gone that frame; prompt answered by its letter. Y, Menu, Esc, View, death,
time up, Alt+Tab, unplug with the wheel up: it goes and nothing stays held. Not drawn in TYPE B, C, D, with a layout from before 2026-12-27, in
menus, the pause, MISSION START, results. 30 and 60 fps. 16:9, 16:10, 21:9. Keyboard: T held, 1-4, TYPE A.
While aiming at an enemy in the middle with the wheel up: the laser dot stays visible (screen grab).

### Built (2026-12-22), measured by dev-recomp in hidden runs
- **Directions, measured:** up Go, right Come on, down Wait, left Yes. The names stay the code's: the game has no words or
  icons of its own for them.
- **Not while aiming:** the game refuses every signal while aiming, so the wheel never shows while LT is held. LT pressed
  with the wheel up: it goes at once and doesn't come back for that B hold. (Replaces "While LT aims it shows too".)
- **The laser dot** moves with distance and sits under the Go arm, but the two never show together (no wheel while
  aiming), so the ring stays centred on the game's picture.
- **After MISSION START:** the player can act about 2 s before the MISSION START banner is gone, so in a mission started
  from the hub the wheel waits 2.5 s after play begins.
- Test switch: `REM3D_WHEEL_LOG`.
- **Untested so far:** real 1-4 key presses, 16:10, a 21:9 window with black bars, 30 against 60 fps, time-bonus and combo
  numbers, boss names, a real pad.

## Pause when the window loses focus (decided 2026-12-22)

**Decided; no mock; built 2026-12-22 (see "Built" below).** The user, 2026-12-22, after testing Alt+Tab with TYPE A on the pad: "works,
make it pause the game if i leave the screen." Answers the same day: "Always on" (no option); sound "Like the game's
pause"; the pad while away "Ignored"; pausing when the pad in use is unplugged "Yes". RE4 does the same (its backlog,
approved 2026-12-15).

**Today:** on focus loss zakuro lets go of the pointer (shown at the window's middle) and the pad layer lets go of what it
held, so nothing stays held (checked 2026-12-22, test 10). The mission goes on, with sound. zakuro's `focus_pad` (off,
except in background test runs) is the only focus option: when on, an unfocused window ignores the pad; off, as players
have it, **the pad still plays the game from another window**.

### When it pauses
- **Any loss of focus while a mission is in play:** Alt+Tab, Win key, a click on another window or the desktop (windowed),
  another program taking the focus, minimising. Full screen (the borderless window) and windowed alike.
- At once, with no delay: a mission's clock is the score.
- **Which pause: the game's own** (the 3DS Start, as Esc gives it), with our PAUSED list over it (`DESIGN-PAUSE.md`), its sounds and
  the free pointer. Not a plain freeze: the player comes back to a screen that says what happened and how to go on.
- **The ask must not be lost** (RE4's lesson): the port asks for Start at every game frame until the pause is up or play
  stops; if the game refuses it at that moment (a grab, a hit, a reload, a gesture), it opens as soon as it can. Exactly one
  pause, never a pause then a resume.

| State when the focus goes | What happens |
|---|---|
| Mission in play, aiming or not, grid up, help up over a mission, the signal wheel up | the game's pause (the grid, help and the wheel go as they do for the pause) |
| A grab prompt waiting | the pause as soon as the game takes Start (the prompt is not answered or failed by us) |
| Message pages before MISSION START, the mission fading in, loading | no Start there (it would skip the pages); the ask waits and pauses at MISSION START or the first frame of play, if the focus is still away |
| MISSION START | the pause (Start pauses there) |
| Already paused, OPTIONS or a question from the pause | nothing |
| In-mission scenes | the ask waits for play; if the game's Start skips them, it must not be sent there (dev-recomp checks) |
| Time up, death, "Continue?", MISSION OVER, results, save notices | nothing, and an ask still waiting is dropped |
| Title, hub, our menus, MISSION SELECT and the rest | nothing: nothing is lost there; the screen stays where it was |

### Coming back
- **Stays paused** until the player resumes (Resume, Esc, B, Menu, P). Nothing resumes by itself.
- The click that gives the window its focus back does nothing in the game (not a pause row, not a shot). Keys held while
  coming back (Alt from Alt+Tab) do nothing until let go.
- The pointer is free in the pause (rule 1) and taken again when play resumes, as now.
- If the focus came back before the ask could pause (a very short loss): it still pauses, once.

### While away
- **The pad does nothing in the game while the window has no focus** ("Ignored"): otherwise a B pressed in another
  program resumes the game behind it. This is `focus_pad` on for players too, in every screen. A button held as the
  focus comes back counts only after it is let go.
- **Sound: as the game's pause does it** ("Like the game's pause"): the mission's sound stops with the pause; the title's
  and hub's music go on as today.

### No option
"Always on": no setting, no RECOMP SETTINGS row, no mock.

### The pad in use unplugged ("Yes", 2026-12-22)
- When the pad was the device used last and the last pad is unplugged during a mission in play, the same pause is asked
  for, with the same table above (waits through the start pages, dropped at results, nothing in menus) and the same
  "never lost, never twice" rule. Unplugging a pad while the keyboard and mouse were in use: nothing. A second pad still
  plugged in: nothing.
- The pad layer already lets go of everything (as built); the pause comes on top. Plugging it back in does not resume.
- Tests: unplug in play, aiming, with B held and the wheel up, during a reload, during the start pages; with the keyboard
  in use; with two pads.

### Tests and test runs
- Hidden and background test runs never pause on real focus (their window is never in front); the script's `unfocus`
  does, so testers can check it; a test switch (`REM3D_FOCUS_PAUSE=0`) turns it off for other tests.
- Each row of the table, windowed and full screen, at 30 and 60 fps, keyboard and pad: Alt+Tab, a click outside
  (windowed), minimise, Win key. One pause only, nothing held, the clock stops (two screenshots seconds apart show the same
  time), resume by each key, the returning click does nothing. During a reload and a grab: paused right after. During the
  start pages: not skipped, paused at play. In the hub and title: nothing changes. The pad pressed while away does nothing.
  Recording (rule 12) unchanged.
- No mock: it reuses the game's pause.

### Built (2026-12-22), measured by dev-recomp in hidden runs
- The game's pause shows about 66 ms after the Start press.
- Start is sent only while the player has control, never through the message pages before play; the pause comes on the
  first frame of play.
- At "Continue?" (time up or death) a pause still waiting is dropped, and nothing pauses over it.
- The game lets go of the pad one frame before the pause draws.
- Test switches: the test script's `unfocus` and `unplug`; `REM3D_FOCUS_PAUSE=0` turns it off; `REM3D_PAUSE_LOG=<file>`
  logs it.
- **Not testable hidden, for the user's hands:** a real Alt+Tab, minimise, Win key and unplug; the pad ignored while away;
  the click that brings the window back doing nothing; keys and buttons held while coming back counting only once let go;
  the sound; a death, the results screen and a boss intro.

## The control scheme notice in missions (decided 2026-12-22)

**Decided; mock 18 approved by the user on 2026-12-22 ("Approve as drawn"); built 2026-12-22 (see "Built" at the end of
this section, which wins over the design text where they differ).** The user, 2026-12-22, after passing the
signal wheel and the focus pause: "Question, the global header on top is not shown during gameplay? It should so it
notifies the user that the controlelr was disconnected or that he changed of scheme." Answers the same day: placement
"Always on top, if its necessary it should overlap." (read as: the same top corners as every other screen, drawn above
everything, overlapping the HUD where it must); a pad not in use unplugged "Show it, no pause"; plugging a pad in
"Nothing"; the icon alone at mission start "No".

**Today (read in the code, 2026-12-22):**
- The notice (UI-HANDOFF section 5: "Control scheme changed." on a plate top left, the scheme icon on its own plate top
  right, flashing) is drawn only on the title, the hub and OPTIONS (`launcher/src/menus.rs`, `scheme_notice` called from
  `paint`, `paint_hub`, `paint_options`). Never over a mission, the pause, help or the grid.
- **"Control disconnected" does not exist in this port.** zakuro sees an unplug (`gamepad.rs` `take_disconnected`), but
  `lib.rs` ~1257 only turns it into `PAD_LOST`, and only when the pad was in use; `focus.rs` takes that (`take_pad_lost`)
  for the focus pause. Nothing draws a message, and the scheme stays "controller" with no pad left (the handoff goes back
  to the keyboard).
- The notice has no fade-in: it appears at full strength (the handoff and rule 3: 0.3 s fade-in).
- A mouse moving while the pointer is held for play does not change the scheme (zakuro `CursorMoved`), so a bumped mouse
  won't flash the notice in play; keys, mouse buttons and the wheel do.

### What it says, and when (every screen of a mission, as on the menus)
| Event | Message (top left) | Icon (flashing 2 s) |
|---|---|---|
| The device used changes (keys / mouse buttons / wheel against pad buttons, a stick past 0.25, a trigger past half) | "Control scheme changed." | the new scheme |
| Any controller is unplugged, in use or not ("Show it, no pause") | "Control disconnected" | the scheme now in use: **the keyboard when no pad is left and the pad was in use** (the scheme switches, so the pause's bar and help show keys); otherwise the scheme in use stays (the keyboard's if the keyboard was in use, the controller's if another pad is still in) |
| A controller is plugged in ("Nothing") | nothing; the first press on it gives "Control scheme changed." | |
| Mission start ("No") | nothing: no steady icon as on the title's first seconds | |

- Timing as the handoff and the menus: fade in 0.3 s, shown until 2.5 s, fade out 0.5 s; a new message restarts it and
  replaces the old one (never two at once). Wall-clock time, so the same at 30 and 60 fps, and it keeps running while the
  game is paused.
- No sound (the menus' notice has none; it is a notice, not an action).
- Only the unplug of the pad in use pauses the mission, as built; the notice is the "why" for that pause. A pad not in use
  unplugged: the notice only, no pause.

### Where (the game's HUD can't move)
Measured on the port's 1920x1080 captures (mock 11's HUD boxes; pause from `png/10_help_6f`), in 1080p pixels:

| Thing | x | y |
|---|---|---|
| Score (0000000) and its dark backing | 90-482 | 26-126 |
| Timer | 700-1214 | 28-110 |
| Minimap | 1560-1828 | 10-276 |
| Mission text ("Take down all hostiles.") | 1388-1872 | 296-388 |
| Weapon ring and ammo | 1368-1830 | 748-1070 |
| Tutorial text plate (some missions) | 88-1834 | 838-1070 |
| "F1 Help" prompt (keyboard, first 8 s) | from 108 | from 145 |
| Signal wheel (Yes arm, the leftmost) | ~703 | ~511 |
| The game's PAUSED panel | 312-1605 | 55-1025 |
| Our notice as on the menus: message plate / icon plate | 12-~510 / 1776-1908 | 12-57 / 12-102 |

**Decided: the same top corners on every screen, drawn on top of everything** ("Always on top, if its necessary it should
overlap."). The message plate top left, the icon plate top right, the same plates, sizes, colours and timing as the menus,
in play, MISSION START, the message pages, scenes, time up / death / "Continue?" / MISSION OVER, the pause and what opens
from it, help, the grid, results, the hub and the title. One place, so it never moves while shown, whatever opens or
closes under it. It is drawn above the game's HUD, the PAUSED panel, help, the grid, the signal wheel, "F1 Help" and the
grab prompts; only our pointer goes over it (in menus, where it shows).
- **What it overlaps, accepted:** in play the message plate covers the score's top 31 px (its backing and the top edge of
  the digits) and the icon plate the minimap's right 52 px and top 90 px, for 3 s, at 50 % ink. In the pause the message
  plate (to y 57) meets the PAUSED panel's top (y 55) over its first ~200 px. Help's and the grid's top bars sit under
  the plates as the title's do. Clear of it: the timer, the mission text, "F1 Help" (y 145), the wheel, the grab prompts.
- **An unplug in play:** the notice starts at once; the pause comes about 66 ms later under it.
- **Window shapes:** anchored to the window's corners as on the menus. At 21:9 the HUD keeps to the picture's edges, so the
  overlaps stay about the same; at 16:10 the message plate sits in the black band above the picture, while the icon plate
  keeps its full 90 px height and covers the minimap's top-right corner (52 x 32 px), as mock 18 draws it.

### Rules
Follows 1 (the pointer is untouched: hidden and held in play, free in the pause), 3 (fades, now with the fade-in), 5 (no
bar change: the bar of the pause follows the scheme as today), 8 (top screen only), 9, 12 (nothing changes the window).
14: no new key. The overlap of the HUD is the user's choice.

### Needs (for dev-recomp, after approval)
- zakuro: an unplug event of its own for the notice (with how many pads are left), apart from `take_pad_lost`, so the
  pause and the notice never take each other's event; with no pad left and the pad in use, the scheme goes to the keyboard.
- The fade-in (0.3 s) for every screen's notice.
- The notice drawn last, on every screen of a mission, over the help screen, the grid and the wheel too (today it is drawn
  only by the title, hub and OPTIONS painters).

### Not in a screenshot, to check in the build
The notice with: the time-bonus and combo numbers, "Continue?", MISSION OVER, a boss name, the message pages before
MISSION START, an in-mission scene, the tutorial plate up, DUO's partner HUD (DUO is off), a real 16:10 window.

### Tests (after dev-recomp's checks; testers, hidden runs plus the user's hands for real unplugs)
1. In play, pad to keyboard and back (key, mouse button, wheel; pad button, stick, trigger): the message and icon in the
   top corners over the score and minimap, fade in / out, flash 2 s; a still or bumped mouse while held: nothing.
2. Unplug the pad in use in play, aiming, with B held and the wheel up, in a grab: "Control disconnected" with the
   keyboard icon at once, the pause comes under it, the pause's bar shows keys. With two pads: message, controller icon,
   no pause. A pad unplugged while the keyboard is in use: message, keyboard icon, no pause.
3. Plug a pad in mid-mission: nothing until its first press. No icon at mission start.
4. A notice up when Esc / View / Tab / time up / the wheel comes: it stays where it is, on top, never hidden, moved or
   doubled.
5. Screen grabs: the plates on top of the score, minimap, PAUSED panel, help and grid bars, "F1 Help" and the wheel, at
   16:9, 16:10, 21:9; 30 and 60 fps (same timing).
6. The title, hub and OPTIONS look as before except the fade-in.

### Answers (2026-12-22)
- Where in play: "Always on top, if its necessary it should overlap." (the corners, on top; not a row under the score
  or under the timer).
- A pad not in use unplugged: "Show it, no pause".
- Plugging a pad in: "Nothing".
- The icon alone at each mission start: "No".

### What mock 18 must show (`screenshots/mock/m7/18_scheme_notice_mission.html`, designer-ui-ux; the user approves first)
The top corners in every frame, drawn on top of everything, with the HUD boxes dashed in the notes and the overlaps
measured. From real captures: `screenshots/pad-type-a/` (play, grab prompt), `screenshots/signal-wheel/` (wheel, 21:9 in
`5_top_shape_21x9.png`, MISSION START in `after_mission_start.png`), `screenshots/focus-pause/` and `recomp-settings/`
(the pause), `view_help_wheel_gone.png` (help).
1. In play, "Control scheme changed." + keyboard icon over the score and the minimap (the main frame).
2. The same with the mission text and the signal wheel up; with a "Break Free" prompt.
3. Keyboard, the first 8 s: the plates with "F1 Help" under them.
4. The pause after an unplug: "Control disconnected", keyboard icon, the pause's keyboard bar, the plate meeting the PAUSED
   panel's top.
5. Over help and over the grid.
6. MISSION START with the notice.
7. 21:9 (the real capture) and 16:10 (the message plate in the black band, the icon plate over the minimap's corner).
8. The icon's flash: one frame at 25 % and one at 100 %.

### Built (2026-12-22), by dev-recomp
- **"The pad in use"** is the last pad that had a button pressed or a stick moved past 0.25. Its unplug pauses the mission
  (when the pad was the device used last); any other pad unplugged shows "Control disconnected" only.
- **In missions the notice uses the window's top corners**, as on the menus; at 16:10 that is the window's top (in the
  black band), with the icon plate reaching the minimap's corner as mock 18 draws it.
- New test-script press: `unplug_other` (a pad other than the one in use unplugged), beside `unplug`.
- **Still untested:** a real 16:10 window, MISSION OVER, the results screen and the time-bonus numbers.

## The game's prompts show the button to press (decided 2026-12-22)

**Decided 2026-12-22, all four answers as recommended (see "Answers" under the questions); both parts built 2026-12-22
(see "Built" below). Q3 (b) and mock 19's LB / RB pill frame are dropped. Mock 19 approved 2026-12-22, "Approve
look B": the key in the game's own disc style (orange, the game's dark rim, a white letter), not the port's keycap; the
white letter departs on purpose from the game's dark-outlined letters, as drawn.** Set aside on 2026-12-21 ("Later,
own step"); the user, 2026-12-22: "Go for the the game's own "Y" button prompts, which you set aside as a separate step
then we start a release". A release comes next, so the scope is only the letter in the game's prompt icon: no control
changes, no new keys, nothing else drawn.

**Today.** The game's prompt icon (uActionIcon, an orange disc with a white 3DS letter, "B Break Free" in
`screenshots/pad-type-a/prompt_b_natural.png`) asks the button getter (0x49CC10, twin 0x3BDF34) **once, as it appears**,
and draws that letter from its table (A0 B1 X2 Y3 L4 R5, D-pad up6 right7 down8 left9, L+R 0x24). It always shows the
3DS button, never the one the player presses on PC.

### Which prompts there are
| Prompt | mButton | The letter the game draws |
|---|---|---|
| **Action** over a pickup, a time bonus, a jump down | 0x80008200 | Y (R in TYPE C) |
| **Grab / QTE** ("Break Free") | 0x8000 \| face \| D-pad arm or L / R | the face letter A, B, X or Y; in TYPE C the second part (a D-pad arm, L or R: dev-recomp logs which the data uses) |
| **L+R** (icon 0x24) | | unchecked whether any prompt uses it; dev-recomp searches the data and the icon's callers |
| **Stick prompts** (roll, direction) | | not in the letter table: the game draws its own arrows / circle pad. Left as they are: the left stick and W A S D both move, so they are not wrong. dev-recomp checks whether one draws a "circle pad" picture; if it does, that is noted, not changed in this step |

### What each one shows
**The rule:** the icon shows the button or key that answers it on PC, for the device used last, with the player's own
bindings, as help and Details do (`details_rows`'s source).

**Controller (Xbox), the game's own icon with a different letter:**
| | Action (pickup) | Grab letter A / B / X / Y | L / R / D-pad / L+R (TYPE C) |
|---|---|---|---|
| TYPE A, the layer on (default bindings) | **A** | the same letter (already right: "Follow the letter shown") | n/a |
| TYPE A with a layout from before 2026-12-27 (layer off), TYPE B, TYPE D | the Xbox button bound to the 3DS Y: **X** by default | the Xbox button bound to that 3DS button. By default (zakuro's layout by position) A shows **B**, B shows **A**, X shows **Y**, Y shows **X** | n/a |
| TYPE C | the button bound to the 3DS R: **RB**, drawn as the game's "R" | as the row above (if TYPE C has any) | L **LB** ("L"), R **RB** ("R"), D-pad arms as they are, L+R "L+R" |

- The table has A, B, X, Y, L, R and the D-pad, so every default can be drawn with the game's own art. LB and RB use the
  game's "L" and "R" (Xbox prints LB / RB: accepted for now, see Q3).
- A 3DS button bound to something the table can't draw (LT, RT, a stick click, a stick direction): the icon keeps
  the game's letter. Rare; flagged, not designed now.

**Keyboard and mouse, our keycap over the game's icon** (the game has no key pictures):
| | Default key |
|---|---|
| Action (pickup, time bonus, jump down) | **E** (TYPE A, B, D); TYPE C: the key bound to the 3DS R, the **right mouse button** (E acts there too, so **E**; dev-recomp confirms E answers it in TYPE C) |
| Grab A / B / X / Y | the key bound to that 3DS button: A **Q**, B **R**, X **T**, Y **E** if E answers a grab "Y" (dev-recomp checks: E gives Y only "with the player acting"), otherwise the **left mouse button** |
| L / R / D-pad / L+R (TYPE C) | **Left Shift**, **right mouse**, **1 2 3 4** (as bound), **Shift + right mouse** |

- Several keys on one 3DS button: the first in the settings' order. None bound: the game's letter, no keycap.
- The keycap replaces the game's disc in place: same centre, same height as the disc (wider for "Shift" or a mouse), follows
  its position, size and alpha each frame (it pops in and fades with the game's), and **no part of the game's letter shows
  under it** (the disc hidden, or covered fully). "Break Free" and the game's other words stay.
- Its look is mock 19's question: the port's keycap (`actions.rs` `keycap`, as help's rows) or a key in the game's own disc
  style (orange, white letter, the same outline), and the mouse buttons as help's small mouse with one button lit.

### When the device changes while a prompt is up
- **The game's icon always holds the controller's letter** (it is set once, as the icon appears, and the controller's
  mapping doesn't depend on the device in use). The keycap is drawn over it only while the keyboard is the device used
  last. So switching either way changes the prompt **the next frame**, with no fade (as the actions bar and the scheme
  notice, which announces the change), and the game's icon is never asked again.
- A binding changed from the pause during a prompt: the game's letter stays what it was until the next prompt; the keycap
  follows the new binding at once. Accepted (very rare).
- Pause, help, the grid, focus loss, an unplug: whatever the game does with its icon, the keycap does the same (hidden
  when the game hides it). The scheme notice and the signal wheel are drawn over the keycap (it goes under every port
  layer, right after the game's picture).

### How: change the game's letter on the pad, draw a keycap only for the keyboard (recommended)
1. **Pad: the game's own table.** At the icon's call of the getter (its return addresses 0x3BC1AC, 0x3BC49C, 0x49AEA8,
   0x49B184, as dev-recomp's note), answer the 3DS button whose **letter** matches the Xbox button bound to the asked one.
   The param's own calls (the press check every frame) are untouched, so what answers the prompt never changes.
   No art, no mock, the game's look and animation, small: fit for the release.
2. **Keyboard: our keycap over the icon.** Needs the icon's on-screen rectangle and alpha each frame (dev-recomp finds
   them in uActionIcon). Visual: mock 19 first.
- Rejected for now: redrawing every prompt with the port's own glyphs, pad included (consistent with help and the bars,
  but more to build and test, and loses the game's look); a keycap beside the game's letter (as RE:VS's handoff section 4):
  "Y" next to "E" reads as two buttons.
- If step 2 is not ready when the release is due: release with step 1 only and say in the notes that keyboard prompts still
  show the 3DS letters (Q1 option b).

### Rules
1 (pointer untouched), 3 (n/a: not a menu; the icon fades as the game's), 5 (no bar), 7, 9, 11 (not a menu), 12 (nothing
changes the window), 13 (no motion), **14: no key is added, moved or removed**, so the controls picture and help don't
change; the prompts are "the on-screen hints" of rule 14 and now match it. Nothing breaks a rule.

### Questions for the user
- **Q1 How.** (a) **Recommended:** the game's own letters on the pad now (no mock), our keycap over the icon on the keyboard
  (mock 19); if the keycap isn't ready by the release, the release has the pad part only. (b) Pad only for this release,
  keyboard later. (c) Our own glyphs for both, pad included (one mock, more work, after the release).
- **Q2 TYPE B, C, D on the pad.** (a) **Recommended:** show the Xbox button that answers it today (letters swapped by
  position: the game's "Y" shows X, "A" shows B...): it is only the binding look-up step 1 already does. (b) Leave them
  showing the 3DS letters until each type is laid out ("one controller type at a time").
- **Q3 LB / RB in TYPE C.** (a) **Recommended:** the game's "L" / "R" for now (its own art; TYPE C isn't laid out). (b) Our
  "LB" / "RB" pill over the icon, as the keyboard's keycap (mock 19 frame).
- **Q4 The keyboard's "Y" in a grab.** (a) **Recommended:** show E if E answers it, else the left mouse button (what works
  today, no control change). (b) Make E answer every "Y" prompt and show E (a small control change, its own test).

### Built (2026-12-22), by dev-recomp (wins over the design text where they differ)
- **Both parts built:** the pad (the game's own letters) and the keyboard in look B.
- **The action icon asks the getter every frame**; a grab's icon asks once, as it appears.
- **E does not answer a grab's "Y"** (tested), so the left mouse button shows there (Q4, "Show what answers it").
- **L+R:** no prompt using it was found, so it is left as the game draws it.
- **Keyboard:** the game's icon is hidden at the GPU and our key is drawn in its place. The icon's three pieces (glow, disc,
  letter) come from its 512x256 HUD sheet; zakuro patch 0023 is the texture watch.
  Since 2026-12-24 the key (and the pad's swapped letter and shapes) is drawn in the game's own picture, in the icon's place in
  its drawing order: text boxes, the pause and fades cover it as they do the game's icon.
- **Untested so far:** a real pickup, time-bonus or jump-down prompt (only seen in the log); TYPE C on a real grab (tested
  only with the letter forced).

### Answers (the user, 2026-12-22)
- Q1: "Pad now, keyboard keys after a mock" (a).
- Q2: "The button that answers it" (a).
- Q3: "Game's own "L" / "R"" (a): no LB / RB pill.
- Q4: "Show what answers it" (a): E if E answers a grab "Y", else the left mouse button; no control change.

### What mock 19 must show (`screenshots/mock/m7/19_prompt_keys.html`, designer-ui-ux; the user approves first)
From the real grab captures in `screenshots/pad-type-a/` (`prompt_b_natural.png`, `prompt_x_shown_forced.png`,
`prompt_letters_XABY_freed.png`) and a capture of a pickup's "Y" (to take: none exists yet).
1. **Keyboard, grab:** "Break Free" with the keycap in the game's disc place, for **Q**, **R**, **T** and **E**, in two looks
   side by side: (A) the port's keycap as help's rows, (B) a key in the game's own disc style. Same height as the disc.
2. **Keyboard, a mouse button** (left mouse, for Q4's fallback, and right mouse for TYPE C) in the same two looks.
3. **Keyboard, Action over a pickup:** E in place of the "Y".
4. **Pad, for reference (no new art):** the same pickup with the game's "A" (TYPE A), and a TYPE B grab showing "X" for
   the game's "Y", so the user sees what Q2 (a) gives.
5. TYPE C (Q3): "Left Shift", "1"-"4" and Shift + right mouse (L+R, the widest) in the chosen look; and Q3 (b)'s LB / RB
   pill over the game's disc.
6. Notes: the disc's size in 1080p pixels, how much wider "Shift" and the mouse are, and that the keycap sits under the
   scheme notice and the signal wheel.

States with no real screenshot, to check in the build: a pickup's, time bonus's and jump down's prompt with the keycap;
TYPE C's L / R / D-pad prompts and any L+R; two prompts at once (if the game ever shows two); a prompt over MISSION START,
under the scheme notice, under the signal wheel; 16:10 and 21:9.

### Tests (after dev-recomp's checks; testers, hidden and muted, on a copy of `%APPDATA%\REM3D`, never commit)
1. **TYPE A pad, layer on:** a pickup, a time bonus and a jump down show the game's "A"; Xbox A answers. Grabs forced to each
   letter (`REM3D_PROMPT_BUTTON` 80001010, 80002020, 80004040, 80008080) show that letter and are answered by it, as now.
2. **TYPE A with an older layout, TYPE B, TYPE D:** the action shows "X"; grabs show the swapped letter, and the button shown
   frees the player (the one under the 3DS letter would fail).
3. **TYPE C:** the action shows "R" (RB answers); its grab prompts' L / R / D-pad shown as bound and answered by them.
4. **Keyboard, each type:** every prompt above shows the bound key (E, Q, R, T, mouse, Shift, 1-4), the key shown answers
   it; with keys moved the new key shows; with none bound, the game's letter. No part of the game's letter peeks
   out (frame grabs, zoomed), at 16:9, 16:10, 21:9, 30 and 60 fps; it pops in and fades with the game's.
5. **Switching device with a prompt up** (key, then pad button, then key): the next frame shows the other one; no flicker,
   nothing answered or failed by the switch itself. A key moved during a prompt: keycap follows.
6. **Nothing else moved:** the press checks are unchanged (a wrong button still fails, the shown one frees), the controls
   picture and help unchanged, the scheme notice and the wheel over the keycap.
7. For the user's hands: a real pickup, time bonus, jump down and grab on the keyboard and on the pad.

## Help prompt in a mission

"F1 Help" in the help screen's bar style where the HUD's skill slots were (x 108, level with the score's left edge, y 145 on
the game's picture; the slots are no longer copied up, 2026-12-20), from the moment the
player can act after each mission start (restarts too) for 8 s, then a 0.5 s fade. "Tab Inventory" stands beside it (2026-12-26,
mock 11 a6) while Tab opens the grid; with Tab bound to a console button only "F1 Help" shows. Not drawn while the pause, help or the
grid is up, nor when the controller was used last.

## Keys per screen

Only the changes; every other key stays.

| Screen | Before | After |
|---|---|---|
| Mission | P / Menu pause; Esc nothing; F1 freezes; View = Select | Esc, P / Menu pause; F1 / View help |
| Mission (2026-12-20) | Tab fast forward | Tab inventory grid; Tab and Esc close it |
| Mission (2026-12-20) | E herb, Q signals, R reload only aiming | Q herb, T signals, E Action, R reload (TYPE A) |
| Grid (2026-12-20) | Enter, Space, click choose | E, click choose |
| PAUSED | Esc / B resume | the same (F1 / View help until 2026-12-20, now nothing) |
| MEDAL | Z / C, LB / RB page | Q / E, LB / RB page |
| Title, hub main menu | F1 freezes | F1 / View help |
| MISSION SELECT, CHARACTER SELECT, OPTIONS | | no change |
| RECOMP SETTINGS (2026-12-21, OPTIONS' fifth row) | | W/S / arrows / D-pad move, A/D / Left/Right / click / wheel change, Enter / Space / A only on RESET TO DEFAULTS, Esc / B back; no pages, no wrap; F11 still switches the window |

When built, update README's controls table and the roadmap (F1, Esc, MEDAL's keys) in the same change.

## Tests

1. Esc in every row of its table, tapped and held for 2 s, at 30 and 60 fps; also while aiming and shooting.
2. Esc with Start bound to another key.
3. Esc in the hub never starts a mission, also right after one ends.
4. MEDAL: Q / E at both ends, held from the main menu, and with E and Q bound to other actions. Z, C, F do nothing.
5. E, R and 1-4 do nothing in every menu. Q still does SOLO / DUO, profile and Details.
6. Help from each place that opens it, and refused in the others. Each way of closing, held: nothing else happens.
7. Help with changed keys, TYPE A-D, and the device changed while it is up; in 16:9, 16:10 and 21:9.
8. Alt+Tab with help up, in a mission and in a menu: the pointer is free, then held again only in play.
9. Help as time runs out, as the player dies, and over mission messages: it goes, and "Continue?" isn't answered.
