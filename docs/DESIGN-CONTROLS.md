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

## Waiting for the user

Nothing.

## TYPE C's weapons and herb

Decided and built (2026-12-19). In TYPE C the game changes weapons and uses the herb only by touching its weapon panel, which
the port doesn't bring up in a mission, so neither could be done there.

| | Keyboard and mouse | Xbox |
|---|---|---|
| Previous / next weapon | mouse wheel up / down | LT / RT |
| Use herb | F | right stick click |

- They are the game's own weapon change and herb, as D-pad up / down and A are in the other types: the same order (empty
  slots are skipped), animation, sounds and refusals.
- **Only in TYPE C and only in play:** nothing in menus, the pause, help, "Continue?" or loading. A key held since before, or
  pressed there, does nothing later.
- **One press, one step.** A held trigger or F doesn't repeat. One wheel notch is one weapon; notches closer than 0.1 s
  together count at most every 0.1 s, and nothing is left to do after the wheel stops.
  A notch made while a weapon change is still under way waits for its end (the newest only). During a reload or a hit
  the press is refused, as in TYPE A.
- **Fixed, not in F2's bindings:** those are the 3DS's buttons, and have no wheel. If the player binds F, LT, RT or the stick
  click to a button the game reads, that binding wins: the control isn't there any more, and help and Details leave it out
  (with only LT taken they show RT alone; with F taken, no Use Herb row). ZL, ZR and the C stick, which the game never
  reads, don't count.
- Help and Details show both rows in TYPE C, with the wheel, the triggers and the right stick lit in help's drawing.
- With `REM3D_OWN_MENUS=0` they work the same, as they are controls and not a menu; only the port's help and Details, which
  would list them, aren't there.
- The right stick click never brings up the touch screen.

## Esc and the pause

Decided and built (2026-12-19).
Follows RE:VS (Esc = pause, and Esc in the pause dialog = resume) and RE4 (Esc opens the menu and goes back in it).

Before, Esc did nothing in a mission: zakuro's menu moved to F2 on 2026-12-09, and Esc was only a menu key.

| State | Esc |
|---|---|
| Mission in play, aiming or not | opens the pause (the 3DS Start) |
| The message pages before MISSION START | what Start does there: skips all of them, and the mission starts (no pause) |
| While the mission fades in, before the first page | nothing, and the press isn't kept |
| MISSION START | opens the pause |
| PAUSED list | resumes |
| RESTART / QUIT question | No, back to the PAUSED list |
| OPTIONS from the pause | one step back: Details, page, OPTIONS list, PAUSED list. It never jumps to the mission |
| DEFAULT question | No |
| Help | closes help only |
| zakuro's menu (F2) | closes it only |
| Loading, fades | nothing, and the press isn't kept |
| "Continue?" | nothing, as today: the game takes only Yes or No there |
| MISSION OVER, results, save notices | nothing, as Xbox B there: only A (Enter, left click) goes on |
| In-mission scenes | what Start does there; not checked if any exist |
| Title, hub and its screens | Back / Quit, unchanged |

- **One press, one step.** The Esc that opened the pause does nothing in it until let go and pressed again. The Esc that
  resumes can't pause again while held.
- **Esc is Start only in play.** In the hub the game's Start begins the mission, so Esc must never send it there.
- **P stays** as the Start binding and can still be changed in F2. Esc is fixed, like the menu keys: it works whatever Start
  is bound to, and zakuro can't bind it (there Esc cancels).
- **P and the Xbox Menu button also close the pause**: the game does it itself (checked).
- The pause keeps its fades, sounds and pointer rules.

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
| Change Weapon | 1, 3 / D-pad up, down | the wheel / LT, RT (the port's own) |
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

- The actions bar shows "Help" before Back / Quit exactly where it works. The pause is still the game's own and has no bar, so
  a small one goes with it: Select and Resume (Help left it on 2026-12-20, when help stopped opening over the pause). In play no key is shown, as today.
- **Closing:** F1, View, Esc, Backspace or Xbox B. That press does nothing else. In a mission Xbox B is the 3DS A button, so
  closing must not also do an action.
- It fades in and out over 0.2 s, with the game's sounds, over the dimmed screen. The menu behind takes no input and keeps
  its selection.
- **In a mission:** the mission goes on, the pointer stays held, and moving, aiming and shooting still work.
  P or the Menu button closes help and pauses. Help closes by itself when play ends.
- The title's 20 s wait for its movie must not run out under help.
- **Keys it takes over:** F1 is zakuro's freeze today and gives that up in this port; F2 stays. View is the 3DS Select today:
  the game doesn't use it. Select stays on Backspace.
- Pictures for PS5, Switch and Steam Deck pads are not planned here: only keyboard, mouse and Xbox are supported now.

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
- Which grenade is in slot 4 and which in 5 is the mission's (its first and second grenade kinds): names, pictures and
  counts follow it. Item pictures are centred on the icon, not the sheet's cell.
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
- With `REM3D_OWN_MENUS=0` there is no grid and no prompt; Tab stays zakuro's fast forward.
- **Tab** is zakuro's hold-to-fast-forward when no console button is on it. In a mission in play it is the grid's now; in
  menus, the pause and loading it is still fast forward. If a player binds a 3DS button to Tab, that binding wins and the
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

## Help prompt in a mission

"F1 Help" in the help screen's bar style where the HUD's skill slots were (x 108, level with the score's left edge, y 145 on
the game's picture; the slots are no longer copied up, 2026-12-20), from the moment the
player can act after each mission start (restarts too) for 8 s, then a 0.5 s fade. Not drawn while the pause, help or the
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
2. Esc with Start bound to another key. Esc closing F2's menu in a mission doesn't pause.
3. Esc in the hub never starts a mission, also right after one ends.
4. MEDAL: Q / E at both ends, held from the main menu, and with E and Q bound to other actions. Z, C, F do nothing.
5. E, R and 1-4 do nothing in every menu. Q still does SOLO / DUO, profile and Details.
6. Help from each place that opens it, and refused in the others. Each way of closing, held: nothing else happens.
7. Help with changed keys, TYPE A-D, and the device changed while it is up; in 16:9, 16:10 and 21:9.
8. Alt+Tab with help up, in a mission and in a menu: the pointer is free, then held again only in play.
9. Help as time runs out, as the player dies, and over mission messages: it goes, and "Continue?" isn't answered.
