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
| Quick Turn | S + R / left stick down + A | 1 / D-pad up |
| Change Weapon | 1, 3 / D-pad up, down | the wheel / LT, RT (the port's own) |
| Signals | Q + 1-4 / Y + D-pad | 3 + E, R, Q, left mouse / D-pad down + face buttons |
| Action (pick up) | left mouse / X: the shoot button, not aiming | right mouse / RB: the same rule |
| Use Herb | E / B | F / right stick click (the port's own) |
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
| PAUSED list | yes |
| Mission in play | yes |
| Hub sub-screens, OPTIONS, any question | no: their own bar or Details shows their keys |
| Loading, movies, "Continue?", results, notices | no |

- The actions bar shows "Help" before Back / Quit exactly where it works. The pause is still the game's own and has no bar, so
  a small one with Help goes with it. In play no key is shown, as today.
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

## Keys per screen

Only the changes; every other key stays.

| Screen | Before | After |
|---|---|---|
| Mission | P / Menu pause; Esc nothing; F1 freezes; View = Select | Esc, P / Menu pause; F1 / View help |
| PAUSED | Esc / B resume | the same, and F1 / View help |
| MEDAL | Z / C, LB / RB page | Q / E, LB / RB page |
| Title, hub main menu | F1 freezes | F1 / View help |
| MISSION SELECT, CHARACTER SELECT, OPTIONS | | no change |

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
