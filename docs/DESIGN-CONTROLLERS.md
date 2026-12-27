# PS5, Switch and Steam Deck controllers (RE:M3D)

Started 2026-12-23, for the next release (Windows, Mac and Steam Deck). It adds to `DESIGN-CONTROLS.md`, which stays the
reference for what each button does; where this file says nothing, that one holds.

How sure each thing is:
- **Decided**: the user's word, with its date.
- **From RE4**: the user decided or tested it in RE4 (`Recomp.RE4/docs/DESIGN-CONTROLS.md`). It comes here because he asked
  for controllers "like in the re4 project", but it is not tested in this port.
- **Proposed**: the design's choice, not confirmed.
- **Unverified**: nobody has seen it work or fail here. dev-recomp or a tester checks it.

Built 2026-12-23, checked with scripts only: SDL3, labels, TYPE A, menus, help, notices and prompts. Not built: the Deck's
trackpads, the filter for Steam's keys, the packages. The pictures are mock 20, approved with dark PS5 shapes.
The Deck's help leaves its two trackpad labels out till the trackpads are built (the user, 2026-12-27).

## Decided

| Date | Decision |
|---|---|
| 2026-12-23 | "Also. next build will come with Mac and Steam deck build. Do we handle the other controllers like in the re4 project?" |
| 2026-12-23 | "Add it, you dont need assets, the designer has assets for controllers for ps5, switch and steam deck. Start using those." |
| 2026-12-23 | Mock 20: "Approve, dark shapes" (the PS5 shapes on the prompt disc are dark, not white) |
| 2026-12-21 | "Lets go one controller type at a time." TYPE A first; TYPE B, C, D keep their layout |
| 2026-12-22 | The game's prompts show "The button that answers it"; TYPE C's shoulders use the "Game's own "L" / "R"" |
| 2026-12-22 | Grab prompts: "Follow the letter shown" |
| 2026-12-22 | Notice: always on top in the top corners; a pad not in use unplugged "Show it, no pause"; plugging in "Nothing" |

From RE4: Switch goes by the printed letter, A selects and B goes back; reload is the left face button and the inventory the
top one on every pad (Switch Y and X); the Deck has its own picture, icon and L1 / R1 / L2 / R2; Steam's fake keys don't
flip the prompts; the right trackpad aims while L2 is held; a tap on the left trackpad is the D-pad; a screen tap works in
menus and never changes the prompts.

## Which controller it is (proposed, RE4's rule)

First match wins:

| Test | Kind |
|---|---|
| `REM3D_DEVICE=xbox\|ps5\|switch\|deck` | that one, for every pad and scripted press |
| USB vendor 054c (Sony) | PS5; a PS4 pad too, as in RE4 |
| 057e (Nintendo) | Switch |
| 28de:1205 (the Deck's own controls) | Deck |
| 28de, any other product (Steam's virtual pad is 11ff), **on a Deck** | Deck |
| the name has "steam deck" | Deck |
| the name has "dualsense", "ps5", "ps4" or "playstation" | PS5 |
| the name has "nintendo" or "switch", or is exactly "Pro Controller" | Switch |
| anything else, Steam's virtual pad off a Deck included | Xbox |

- **On a Deck:** Linux, and `/sys/devices/virtual/dmi/id/product_name` is `Jupiter` or `Galileo`, or `SteamDeck=1`.
- "Pro Controller" is this port's addition: zakuro already uses that name on the Mac. A pad zakuro reads from its reports
  there (`pro_controller.rs`) is always Switch.
- **Steam Input off a Deck** hands a PS5 or Switch pad over as Steam's own. If the reader gives the real ids (SDL3 can, see
  below), its own labels show; if not, Xbox labels, and the buttons go by place. Accepted.
- A pad that copies another one's ids (8BitDo and such in Switch mode) is treated as that one.
- The kind is found once, when the pad connects, and logged: name, vendor, product, kind. `REM3D_DEVICE` changes labels
  **and** mapping, so a test without the pad covers both.

## Labels

The console buttons keep their names in the code and in F2's settings; only what is shown changes.

| Place (gilrs) | Xbox | PS5 | Switch | Deck |
|---|---|---|---|---|
| bottom (South) | A | Cross | **B** | A |
| right (East) | B | Circle | **A** | B |
| left (West) | X | Square | **Y** | X |
| top (North) | Y | Triangle | **X** | Y |
| shoulders | LB / RB | L1 / R1 | L / R | L1 / R1 |
| triggers | LT / RT | L2 / R2 | ZL / ZR | L2 / R2 |
| Select | View | Create | Minus | View |
| Start | Menu | Options | Plus | Menu |
| stick clicks, where written | LS / RS | L3 / R3 | LS / RS | L3 / R3 |

- PS5's four face buttons are drawn shapes, never words or Xbox letters.
- **One source for all of it.** Today `pad_letter` (menus.rs), the help and Details rows (`Key("LT")`, `Key("RB")`...), the
  menu bars (`menu_prompt`), the wheel, the scheme icon and pad.rs `prompt_letters` each name Xbox buttons. All must ask the
  same table, so no screen can show another device's label.
- Applies in **every control type**: TYPE B, C and D keep their layout and get the right labels.
- F2's own list says "Bottom face", "LB / L1": right for any pad. Proposed: "LB / L1 / L" and "LT / L2 / ZL" (and the right
  ones), so Switch is there too.

## Mapping

**PS5 and Deck: by place, exactly as Xbox**, in missions and in menus.

**Switch: A and B change places, X and Y don't.** A selects and acts (right-hand button), B goes back and signals. By place
Y is X's button and X is Y's, as RE4.

### TYPE A in a mission

| Action | Xbox | PS5 | Switch | Deck |
|---|---|---|---|---|
| Aim (hold); right stick aims, left walks | LT | L2 | ZL | L2, or the right trackpad while it is held |
| Shoot, while aiming | RT | R2 | ZR | R2 |
| Action | A | Cross | **A** (right) | A |
| Signals: hold + D-pad | B | Circle | **B** (bottom) | B |
| Reload; stick down + it is the quick turn | X | Square | **Y** (left) | X |
| Inventory grid | Y | Triangle | **X** (top) | Y |
| Herb | RB | R1 | R | R1 |
| Strafe | LB | L1 | L | L1 |
| Taunt | right stick click | the same | the same | the same (not the trackpad's press, below) |
| Weapons, grenade, dash | D-pad | D-pad | D-pad | D-pad, or a tap on the left trackpad |
| Pause / help | Menu / View | Options / Create | Plus / Minus | Menu / View |

In the grid: A (PS5 Cross) chooses; B (Circle) and the button that opened it (Y, Triangle, Switch X) close.

### TYPE B, C, D

The layout stays by place on every pad. On a Switch pad that already puts each 3DS button under its own letter (3DS A is the
right button on both), so nothing moves there.

### Menus, every control type

| | Xbox | PS5 | Switch | Deck |
|---|---|---|---|---|
| Select / Back | A / B | Cross / Circle | A / B | A / B |
| Pages, weapon and skill panels | LB / RB | L1 / R1 | L / R | L1 / R1 |
| CHARACTER SELECT: costumes / profile | X / Y | Square / Triangle | Y / X | X / Y |

- Costumes and profile stay by place, and on Switch that gives the letters the 3DS game itself prints ("Y COSTUME CHANGE",
  "X PROFILE").
- **For dev-recomp:** `follow_menu` / `console_buttons` make South the console's A in menus. For a Switch pad East is A and
  South is B, which is its normal layout, so there the swap must **not** happen. Help's close button (`Button::East` in
  `help_frame`) becomes the pad's B: South on Switch.
- **Per pad, before the pads are merged.** `PadView` joins all controllers' buttons. With an Xbox and a Switch pad plugged in,
  each press must get its own pad's meaning first, or the Switch A would be read as Xbox B.
- A button held while a menu comes or goes keeps its meaning until let go, as today.

## The game's own prompts

The rule stays: the prompt shows the button that answers it, on the pad used last, with the player's bindings.

| | Xbox, Deck | PS5 | Switch |
|---|---|---|---|
| Action, TYPE A | A | Cross | A |
| Action, TYPE B and D | X | Square | Y (the game's own letter) |
| Action, TYPE C | R | R | R (what the pad prints) |
| Grab A / B / X / Y, TYPE A | A / B / X / Y | Cross / Circle / Square / Triangle | A / B / X / Y |
| Grab A / B / X / Y, TYPE B, C, D | B / A / Y / X | Circle / Cross / Triangle / Square | A / B / X / Y |
| L / R / D-pad (TYPE C) | L / R / arrows | the same | the same |

- **TYPE A grabs on Switch:** the button printed with the letter answers it, so A is East. pad.rs `LETTERS` (South = A...) must
  be per kind; with the Xbox table the shown letter would fail the prompt.
- **PS5 shapes** are not in the game's letter table. They are drawn in the disc's place the way the keyboard's keys are
  (`prompt_keys.rs`, look B for keys; PS5 shapes are DARK, as the game's own letters). Visual: mock 20. The item panel's fixed letter follows the same table.
- TYPE C on PS5 and Deck keeps the game's "L" / "R" (the 2026-12-22 answer), though they print L1 / R1.
- A button the disc can't show (a trigger or stick click bound in F2): the game's letter stays, as today.
- **Changing device with a prompt up:** the next frame shows the new pad's button. A grab's icon asks for its letter only once,
  so a change from Xbox to Switch or PS5 mid-grab can't come from the game's table alone: draw it as the item panel's letter is
  (`sheet_letter`), or as the PS5 shape.
- The signal wheel's arms are D-pad arrows on every pad.

## Several controllers, and changing between them

- **The prompts follow the pad that sent the last input:** a button pressed, a stick going past 0.25, a trigger going past
  half. Only the moment it goes past counts, so a second pad with a drifting or resting stick can't keep the prompts.
- All pads play at once, as today. There is no player choice.
- **Before any input:** the controller if one is connected, else the keyboard. With several, the last one connected; on a Deck
  with another pad plugged in, that pad.
- **Same kind to same kind** (two Xbox pads): nothing changes on screen.
- **One kind to another** (Xbox to PS5): labels, help picture and icon change the next frame, and "Control scheme changed."
  shows with the new icon. Proposed: the message exists to explain why the prompts changed.
- **Only one entry per real pad.** If the system lists a pad twice (itself and Steam's copy of it), one press must act once and
  not flip the kind. Prefer Steam's copy if Steam holds the pad, else the pad itself. Unverified whether gilrs lists both.

## Notices and unplugging

As built (`DESIGN-CONTROLS.md`, "The control scheme notice in missions"), plus:

| Event | Message | Icon | Pause |
|---|---|---|---|
| First input from another kind of pad | "Control scheme changed." | that pad | no |
| Pad in use unplugged, none left | "Control disconnected" | keyboard | in a mission |
| Pad in use unplugged, another left | "Control disconnected" | the pad left (used most recently, if several) | in a mission |
| A pad not in use unplugged | "Control disconnected" | the device in use | no |
| Plugged in | nothing until its first input | | |

- **On a Deck the built-in controls are always connected**, so unplugging the pad in use goes to the Deck's icon and prompts,
  never the keyboard, and still pauses.
- A Bluetooth pad that goes to sleep or runs out of battery is an unplug. Waking it is a plug-in.
- A pad that changes its connection (cable plugged into a Bluetooth pad) may look like an unplug and a new pad. Accepted: the
  message, the pause if it was in use, and it plays on. Unverified.
- After an unplug nothing stays held: aiming, a signal, a walk.

## Steam Deck

### What each part does

| Part | In a mission | In menus |
|---|---|---|
| Right trackpad, finger | with L2 held, turns the aim as far as the finger moves, like the mouse: no roll-on, nothing on touch or lift. Without L2: nothing | moves our pointer |
| Right trackpad, press | nothing (no shot, no taunt) | a click, one per press |
| Left trackpad, tap | one D-pad press that way | nothing |
| Sticks, buttons | as Xbox | as Xbox |
| Touchscreen, tap | nothing | presses what it touches; no pointer drawn |
| L4, L5, R4, R5, "..." | nothing (Steam can bind them) | nothing |

None of the trackpad or touch rows changes the prompts.

- **Aim:** 60 degrees for the width of the pad at the middle AIM SPEED, then AIM SPEED and invert as the mouse. 60 is RE4's
  value, which the user called right there; here it needs his hands. Same at 30 and 60 fps.
- **Left tap:** down and up within 0.25 s, moved less than 0.12 of the pad, off the centre and the corners, thumb not on the
  left stick (RE4's values). **It costs more here than in RE4:** a stray tap changes the weapon, takes out a grenade or
  dashes, where in RE4 it was a dodge. With B held a tap sends a signal. Try it by hand before the release.

### Desktop Mode

- With Steam running, its desktop layout also sends keys, clicks, wheel and mouse moves for each control. They can't be told
  apart by device (RE4 measured it), so as RE4: **while the Deck's controls are in use** (a button held, a finger on a
  trackpad, a stick or trigger off rest, or any of these within 0.25 s), key presses, clicks and wheel steps are dropped,
  and so are their releases.
- **Here mouse moves need it too.** In menus zakuro's `CursorMoved` sets the keyboard scheme: Steam's moves must move the
  pointer without that. In a mission the mouse aims: Steam's moves must not add to the finger's, nor roll on after it (left
  out while a finger is down and until the mouse has been still for 0.25 s).
- The cost, accepted in RE4: a real keyboard's press is lost while a thumb rests on a stick.
- If the port can't open the Deck's controls (Steam holds them, or it is started through Steam), nothing is dropped: the
  keys and clicks may be the only input.
- Windows and Mac: no filter.

### Gaming Mode

- Steam keeps the controls and gives its virtual pad; its default layout makes the right trackpad the **right stick** and the
  left one's tap the **D-pad** (RE4, seen on the user's Deck). The left tap then needs nothing from us and must not be done
  twice.
- **Right trackpad:** a stick gives the finger's place, so aiming by it would be a speed. As RE4, read the finger from the
  controller's own reports (`/dev/hidrawN`, read only) and leave Steam's right stick out while the finger is what moves it. If the
  reports can't be read, the right stick aims as any pad's.
- **The trackpad's press comes as the right stick click, which is the taunt here** (RE4 had no such button). With the reports
  readable, a trackpad press never taunts and a real stick click does. Without them both taunt; say so in the notes.
- If the player's Steam layout makes a mouse of the trackpad, the mouse aims while L2 is held and the finger is left out.
- Ignore the finger while Steam's menu or "..." is open, until the pad does something again.
- The window fills the screen: no windowed mode, and F11 does nothing.

### Touch

- zakuro has no touch handling of its own today (no `WindowEvent::Touch` in lib.rs). How a tap arrives, as touch or as a mouse
  click, in Desktop and in Gaming Mode, is unverified. If it comes as a click it must be told from the mouse, or it changes the prompts.
- When the game brings up its touch screen (the dimmed popup), a tap on it is a touch there.

### 16:10

The Deck is 1280 x 800. The notices, help and prompts at 16:10 are still untested in this port and get checked with this.

## Switch 2 Pro, Bluetooth and Steam: what works where

What RE4 found with SDL3; "?" is unverified. gilrs is untested for all but Xbox on Windows and the Switch Pro on the Mac.

| | Windows | Mac | Deck |
|---|---|---|---|
| Xbox, cable | works here today | a wired PowerA pad needed SDL3 with libusb and a patch; Microsoft's own ? | ? |
| Xbox, Bluetooth | ? | ? | ? |
| PS5, cable or Bluetooth | tested in RE4, connection not noted | ? | ? |
| Switch Pro, cable | tested in RE4 | zakuro reads its reports itself; ? in this port | ? |
| Switch Pro, Bluetooth | ? | ? (same reader) | ? |
| **Switch 2 Pro, cable** | tested in RE4: SDL3 + `libusb-1.0.dll` beside the exe, **Steam fully closed** | ? (same way) | ? |
| **Switch 2 Pro, Bluetooth** | no: SDL3 can't | no | no |
| Joy-Cons | ? not aimed for | ? | ? |

- With Steam running, a Switch 2 Pro doesn't open; started from Steam it comes as Steam's pad. README and release notes say
  this and "cable only".
- Bluetooth must give the same labels and mapping as the cable. Check that no trigger or stick reads as pressed right after
  connecting.
- A Bluetooth pad is never named "works" in the README until it was tried.

## F2 rebinding

- Bindings are kept **by place** and are one set for all pads, as today. Settings files stay as they are, also if the
  reader changes.
- The TYPE A layout's test (`bindings_ours`) looks at places, so it is the same for every pad. With any of its buttons moved it
  is off, on every pad, and help shows the player's own bindings with the pad's labels.
- Select and Back in menus can't be rebound: A / B, Cross / Circle, printed A / B.
- With the layout off, a Switch pad has zakuro's layout by place, so A isn't Action there any more; help and the prompts say so.
- While F2 waits for a button, a trackpad touch or tap, a screen tap and Steam's fake keys are not taken as the answer.
- **Home, PS and the Switch's Home open F2's menu** (`Button::Mode`). Unverified whether Steam or the system takes that button
  first. The Deck has no F2 key: check whether F2's menu can be reached there at all (the Steam button is Steam's).

## gilrs or SDL3: for dev-recomp to check

**Preference: SDL3 for the controllers only**, behind zakuro's `Gamepads`, with winit keeping the window, keys and mouse. The
reason is that RE4 needed SDL3 for three things this release names: the Deck's trackpads in Desktop Mode, the Switch 2 Pro, and
wired Xbox-style pads on the Mac. This is a preference, not a finding: nobody has run SDL3 next to winit here.

| Need | gilrs 0.11.2 | SDL3 |
|---|---|---|
| USB ids and name | gives both on all three systems (read in its source, not run) | yes (RE4) |
| Buttons by place, PS5 and Switch | has mappings for them. On Windows, a pad Windows itself treats as a gamepad comes as Windows maps it: **check that a Switch pad's A is East** | yes; also gives the printed label (RE4) |
| Switch 2 Pro, cable | has a mapping; whether the pad sends anything without being started first is unverified | yes with libusb, Steam closed (RE4, Windows) |
| Wired Xbox-style pads on the Mac | probably not: no HID device exists for them (RE4) | yes with libusb and RE4's patch |
| Deck's own controls, Desktop Mode | unverified: does Linux list them while Steam runs? | yes (RE4) |
| Trackpads | no touchpad in its API that we found | yes (RE4) |
| Real ids behind Steam's pad | none that we found | yes (RE4, on the Deck) |
| Steam's pad and the real one both listed | unverified | unverified here |

Check, in this order, and report before building:
1. SDL3 without a window of its own: does it get input? SDL drops controller input when it has no focus, so it probably needs
   `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1`; then zakuro's own "no pad while away" rule must still hold (focus pause).
2. On the Mac: do SDL3 and winit share the main thread without trouble, and with zakuro's hidapi reader off?
3. gilrs, `pro_controller.rs` and SDL3 must never read the same pad together. One reader at a time.
4. Latency and the 30 / 60 fps feel against today's Xbox on Windows: no worse.
5. Packaging: SDL3 and libusb with their licences, in all three packages.

**If SDL3 doesn't fit this release**, gilrs may still give labels and mapping for PS5 and the Switch Pro, and the Deck in Gaming
Mode with its trackpad from the reports. The Switch 2 Pro, the Desktop Mode trackpads and wired pads on the Mac would then
wait, named in the notes. The user decides that, not this file.

## What is visual (mock 20, before building)

The help picture for each pad, the scheme icons, the glyphs (shapes, shoulders, Create / Options, Minus / Plus), the PS5
shapes in the game's disc, and the Deck's two trackpad rows in help: RE4 has "Aim (hold L2)" for the right one; the left one here
is the D-pad's rows (weapons, grenade, dash).

The controls picture is updated for every pad in the same change (rule 14). With PS5, Switch and Deck pictures the README's
controls tables get their columns.

**No real screenshot exists of these; check them in the build:** each pad's help page in TYPE A to D at 16:9, 16:10 and 21:9; a
PS5 shape in a grab, a pickup and the item panel; "Control disconnected" with a pad's icon; the grid's bar with "Back" on B
and X (Switch) and on Circle and Triangle (PS5); the wheel and a prompt under the notice.

## Acceptance checks

Hidden and muted, one game at a time, on a copy of the save folder; never commit. **[script]** needs no pad, **[hand]** needs
the user's real hardware.

### Every kind (`REM3D_DEVICE` = xbox, ps5, switch, deck), each system
1. [script] Every bar, help page, Details page, CHARACTER SELECT, MEDAL, the grid and the wheel show that pad's labels, in TYPE
   A to D. No Xbox label anywhere on ps5 and switch.
2. [script] TYPE A: each row of the mapping table does its action. On switch: East acts, South signals, West reloads, North opens
   the grid.
3. [script] Menus: select and back; on switch East selects and South goes back. A button held across the pause doesn't change
   meaning.
4. [script] Grabs forced to A, B, X, Y (`REM3D_PROMPT_BUTTON`): the button shown frees the player, another fails. TYPE A to D,
   and with one F2 rebind.
5. [script] The detection table as unit tests: ids, names, Steam's pad on and off a Deck, unknown.
6. [script] Two pads of different kinds, presses in turn and together: each keeps its own meaning, the prompts follow the last
   one, a leaning stick on the other doesn't flip them.
7. [script] xbox looks and plays exactly as 0.2.0.

### Windows
8. [hand] PS5, by cable and by Bluetooth: kind in the log, labels, all buttons, sticks at rest, triggers.
9. [hand] Switch Pro, by cable and by Bluetooth: the same, and printed A selects.
10. [hand] Switch 2 Pro by cable, Steam closed; then with Steam running: no crash, and the README is right about what happens.
11. [hand] Xbox: as before. PS5 or Switch with Steam running, and started from Steam: one press acts once.
12. [hand] Swap Xbox to PS5 in a mission, in a menu, in a grab. Unplug each while in use (pause, right icon) and while not.

### Mac
13. [hand] The wired PowerA pad: seen, both sticks move and rest.
14. [hand] PS5 and Switch Pro, by cable and by Bluetooth: as 8 and 9.
15. [hand] Unplug and Bluetooth switched off mid-mission: pause, notice, nothing held.

### Steam Deck
16. [script, over ssh] The built-in controls are seen as Deck in the log; labels and picture.
17. [hand] **Desktop Mode, Steam running:** every control pressed in a mission and in menus: the prompts never flip, nothing
    acts twice.
18. [hand] Right trackpad with L2: aims with the finger, stops with it; without L2 nothing. In menus the pointer moves and a
    press clicks once.
19. [hand] Left trackpad: taps in four directions; a resting and a sliding thumb do nothing. Is a stray tap a nuisance?
20. [hand] **Gaming Mode, started from Steam:** 18 and 19 again; pressing the trackpad doesn't taunt, clicking the stick does;
    Steam's menu open and closed, no jump of the aim.
21. [hand] Touch in both modes: menus and the game's touch popup answer, the prompts stay, nothing in a mission.
22. [hand] A pad plugged into the Deck, used, unplugged: pause, Deck icon. After sleep and wake: the controls and trackpads work.
23. [script] 1280 x 800: help, prompts and notices fit.

What has no hardware or build on the day is named "not tested" in the report and in the release notes.
