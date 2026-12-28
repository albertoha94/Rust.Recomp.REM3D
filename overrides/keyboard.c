/* The keyboard's Action key and R's reload without aiming (the user, 2026-12-20).
 *
 * E is the game's Action (pick up, time bonus, jump down, the prompts' "Y"), never a shot. Action
 * is the shoot button pressed while not aiming: Y in TYPE A, B and D, R in TYPE C, where the aim
 * button is R (A, B, D) or L (C). zakuro holds the button named here (zakuro_action_button) on
 * the console while E is held, and lets it go for good (till E is pressed again) the moment the
 * aim button is held, so E can't shoot even when aiming starts under it. Named only in play with
 * the pad taken and the player acting; zakuro adds nothing while the inventory grid is up.
 *
 * R alone reloads in TYPE A (keyboard only; the controller stays as it was for now). R is the
 * 3DS B. The upper body's states ask sGamePad 0x6F9B68 "reload pressed?" also when not aiming:
 * Upper::WaitState::vf7 (0x56E7B8, after 0x70E004 says the weapon can be reloaded, then state 2,
 * the reload) and Upper::FullMoveWaitState::vf7 (0x56C64C, the same while running, state 5);
 * TYPE C's D-pad left reloads that way. In TYPE A the getter says yes only w/ R held. Here it says
 * yes for those two for a fresh B w/o the circle pad held down (circle pad down + B is the quick
 * turn, 0x6F8934), so the reload, its sound and what refuses it are the game's. Not in TYPE B (B
 * turns the player) nor D (B runs), where a B press is part of moving.
 *
 * Walking while aiming in TYPE A (keyboard only, the user, 2026-12-20). In TYPE A the circle pad
 * aims while R is held, and R + L + circle pad walks while aiming, with the aim held still. With
 * the mouse aiming, WASD walks while the right button aims: zakuro adds L while R is held and the
 * circle pad is moved (zakuro_move_adds), so it's the game's own walk while aiming, and aim.c
 * lets the mouse's motion thru while L is held in TYPE A on the keyboard. L (Shift) keeps its own
 * job, the strafe w/o aiming.
 *
 * Quick turn on S pressed twice in TYPE A (keyboard only, the user, 2026-12-20). The game turns
 * when sGamePad 0x6F8934 says "circle pad down held + B pressed" (its one caller is
 * WaitUpperUseState::vf7, 0x564F24). Here, in TYPE A on the keyboard, it says yes once after a
 * double tap of the circle pad's down (S): a first press of at most QT_TAP s, then a press again
 * within QT_GAP s of letting go, not while aiming (R held); and never for S + R, which now reloads
 * like R alone. A long hold then a tap is no turn, nor is a third tap right after a turn. Not under
 * help (the launcher's INV_HELP_UP), the grid (the game gets no keys) or menus.
 *
 * TYPE A on the controller (the user, 2026-12-21; launcher/src/pad.rs). Each game frame this tells
 * the launcher whether a mission is in play in TYPE A (SLOT_PAD_PLAY), and the launcher says whether
 * its controller layout is on (SLOT_PAD_LAYER, off w/ the player's own bindings or the grid up).
 * While it is, LT is R, so the walk while aiming above is named for the pad too (the left stick
 * walks, the right stick aims, aim.c), and X (the 3DS B) reloads w/o aiming as R does on the
 * keyboard, but not w/ the circle pad held down: stick down + X is the game's own quick turn
 * (0x6F8934, not overridden for the pad), which must never reload too.
 *
 * The walk key (the user, 2026-12-27; Left Ctrl, the launcher's WALK). A key is the circle pad at
 * full tilt, so W always ran, and the only way to walk was TYPE A's own: B held, which is R and
 * reloads too. The player's pad read asks sGamePad 0x6F94C4 "running?" every step (its one caller,
 * 0x587664): the circle pad past 0.9 of its way and, in TYPE A, B not held; in TYPE D, B held.
 * Here, for the player: the walk key held says no in TYPE A, B and C, on the keyboard. B no longer
 * does in TYPE A, on the controller neither (a light push walks there), so a reload doesn't slow the
 * run down. TYPE D keeps its own rule, B runs, and there the walk key does nothing.
 * WALK KEY on TOGGLE (CAMERA AND AIM, SLOT_WALK_TOGGLE; it changes at once): a press walks and the next
 * one runs; in TYPE D a press of B runs and the next walks, on the keyboard alone, whose page it is. It
 * ends with the mission, and with the setting (walk_frame).
 *
 * REM3D_KEYS_LOG=<file> logs each reload this makes, each quick turn, each change of the
 * action button and of running.
 */
#include <stdio.h>
#include <stdlib.h>
#ifdef _WIN32
#include <windows.h>
static double now_s(void) {
    static LARGE_INTEGER freq;
    LARGE_INTEGER t;
    if (!freq.QuadPart) QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&t);
    return (double)t.QuadPart / (double)freq.QuadPart;
}
#else
#include <time.h>
static double now_s(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}
#endif

#include "overrides.h"

void zakuro_action_button(uint32_t buttons, uint32_t blocked_by); /* zakuro, see crates/zakuro/src/lib.rs */
void zakuro_move_adds(uint32_t adds, uint32_t when);
uint32_t zakuro_extras_held(void);
uint32_t zakuro_frontend_get(uint32_t slot);
int hub_is_up(void); /* menus.c */
int rem3d_player_acts(Context *ctx); /* inventory.c */
int rem3d_bomb_in_hand(Context *ctx);

#define GAMEPAD_PTR 0x008BE7D8u
#define SLOT_INV_FLAGS 80 /* the launcher's: INV_KEYBOARD, the keyboard and mouse used last */
#define INV_KEYBOARD 1u
#define INV_HELP_UP 2u /* the help screen is up */
#define SLOT_PAD_PLAY 83  /* to the launcher: 1 a mission in play in TYPE A */
#define SLOT_PAD_LAYER 86 /* the launcher's: PAD_LAYER_ON, its TYPE A controller layout is on */
#define PAD_LAYER_ON 1u
#define SLOT_WALK_TOGGLE 118 /* the launcher's (controls.rs): the walk key is pressed, not held */
/* to the launcher (pad.rs), for an aim button that's pressed once: the game lets the player aim now, and the
 * control type + 1 while a mission is in play and takes the buttons */
#define SLOT_MAY_AIM 119
#define SLOT_AIM_TYPE 120
void zakuro_frontend_set(uint32_t slot, uint32_t value);

/* the console's buttons (zakuro's PadState) */
#define HID_R (1u << 8)
#define HID_L (1u << 9)
#define HID_Y (1u << 11)
/* the game's (sGamePad, a player's +0x8C held, +0x94 pressed) */
#define PAD_B 0x4000u
#define PAD_CIRCLE_DOWN 0x40000u
#define PAD_R 0x200u


#define TYPE_A 0
#define TYPE_C 2
#define TYPE_D 3

static FILE *keys_log;
static int set_up;

static double log_since; /* when the log began: its times count from it */
static void log_set_up(void) {
    if (set_up) return;
    set_up = 1;
    log_since = now_s();
    const char *path = getenv("REM3D_KEYS_LOG");
    if (path && *path) keys_log = fopen(path, "w");
}

/* the double tap: the first press at most this long, the second this soon after letting go (s);
 * the turn waits this long for the game to ask */
#define QT_TAP 0.25
#define QT_GAP 0.30
#define QT_WAIT 0.20
static struct { int down, tap, turned; double down_at, up_at, until; } qt;

static int keyboard_type_a(Context *ctx, uint32_t pad) {
    return mem_read8(ctx, pad + 0x145) == TYPE_A && (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD);
}

/* the launcher's TYPE A controller layout is on (pad.rs) */
static int pad_layer_on(void) {
    return (zakuro_frontend_get(SLOT_PAD_LAYER) & PAD_LAYER_ON) != 0;
}

/* once a game frame: S's presses and lets go, for the quick turn; on: TYPE A, keyboard, in play */
static void quick_turn_frame(Context *ctx, int on) {
    uint32_t own = mem_read32(ctx, GAMEPAD_PTR);
    uint32_t held = on && own ? mem_read32(ctx, own + 0x8C) : 0;
    int down = (held & PAD_CIRCLE_DOWN) != 0;
    double now = now_s();
    if (!on) {
        qt.down = qt.tap = qt.turned = 0;
        qt.until = 0;
        return;
    }
    if (down && !qt.down) {
        if (qt.tap && now - qt.up_at <= QT_GAP && !(held & PAD_R)) {
            qt.until = now + QT_WAIT;
            qt.turned = 1;
            if (keys_log) fprintf(keys_log, "quick turn: S twice, %.0f ms apart\n", (now - qt.up_at) * 1000), fflush(keys_log);
        }
        qt.tap = 0;
        qt.down_at = now;
    } else if (!down && qt.down) {
        qt.tap = !qt.turned && now - qt.down_at <= QT_TAP;
        qt.turned = 0;
        qt.up_at = now;
    }
    qt.down = down;
}

/* The game's button prompts ("B Break Free" when grabbed, measured 2026-12-22), for the launcher's
 * TYPE A controller layout (pad.rs). A prompt is a cActionCommand param; while it waits for its
 * button, its update asks the button mask getter (0x49CC10, its twin 0x3BDF34 in the game's other
 * code copy; r0 the param, +0x18 mButton) every frame, and stops the frame the prompt is answered
 * (+5 becomes 2), failed (3: another face button pressed, after a short grace) or out of time.
 * One press of the asked button answers it. The icon that draws the letter (uActionIcon vf4 /
 * vf16) asks the same getter only when it appears, before presses count: not counted here.
 * mButton has the high bit and a face button plus a D-pad arm or L / R: the face button in TYPE A,
 * B and D, the other in TYPE C; 0x80008200 is the plain action button (Y, R in TYPE C). Each game
 * frame SLOT_PAD_PROMPT gets the face buttons (sGamePad bits) the prompts asked for that frame, the
 * plain action left out; while it is set the launcher's layout gives each face button pressed its
 * own letter, as drawn ("Follow the letter shown", the user, 2026-12-22).
 * Tests: REM3D_PROMPT_BUTTON=<hex> makes every prompt but the action ask that mButton (80001010 X). */
#define SLOT_PAD_PROMPT 87 /* to the launcher: the face buttons a prompt waits for now, 0 none */
static uint32_t prompt_asks;
/* The action asked for by a prompt's update, not its icon (measured 2026-12-23, mission 3-4): "Jump
 * Down" and the dying player's "Resuscitate" (param type 3: presses of the action, Y in TYPE A, B
 * and D, R in TYPE C, revive) ask it every frame from 0x49CDB8 / 0x49CDC4. While dying the player
 * doesn't act (sGamePad +0x2A9 is 0), so without this the controller's layout was off (Xbox A gave
 * B, X the Y) and E named no button, while the icon showed A / E. */
static int action_asked, action_waits;
static uint32_t prompt_mask(uint32_t b) {
    if (b == 0x80008200u) return 0x8000u;
    if (!(b & 0x80000000u)) return b;
    uint32_t face = b & 0xF000u;
    if (face && (b & 0x3F0u)) return face;
    return b & 0xFFFFu;
}
static void note_prompt(Context *ctx) {
    static int read;
    static uint32_t forced;
    if (!read) {
        read = 1;
        const char *v = getenv("REM3D_PROMPT_BUTTON"); /* tests: every prompt but the action asks this */
        if (v && *v) forced = (uint32_t)strtoul(v, NULL, 16);
    }
    uint32_t lr = ctx->r[14], button = ctx->r[0] + 0x18, b = mem_read32(ctx, button);
    if (forced && b != 0x80008200u && (b & 0x80000000u) && b != forced) mem_write32(ctx, button, b = forced);
    if (lr == 0x003BC1ACu || lr == 0x003BC49Cu || lr == 0x0049AEA8u || lr == 0x0049B184u) return; /* the icon */
    if (b == 0x80008200u) { /* the plain action (pick up...): A's Y already, not a letter prompt */
        action_asked = 1;
        return;
    }
    prompt_asks |= prompt_mask(b);
}

/* The prompt icon's letter (the user, 2026-12-22: the game's prompts show the button to press).
 * The icon asks the getter once, as it appears, and draws the button it gets from its table
 * (0x3BC1AC: A 0x2000, B 0x4000, X 0x1000, Y 0x8000, L 0x100, R 0x200, the D-pad 0x10 up 0x20
 * right 0x40 down 0x80 left; two at once, L+R, as they are). Only that answer is changed, so what
 * answers the prompt never does. The launcher's table (pad.rs prompt_letters): for each 3DS button
 * the letter of the Xbox button bound to it; with TYPE A's controller layout the plain action shows
 * Xbox A, which does it there, and grab letters stay (answered by their own letter). The icon is
 * asked once, so the pad's letter stays while the keyboard is in use. */
#define SLOT_PROMPT_LETTERS 91
#define SLOT_PROMPT_DPAD 92
#define PROMPT_SET 0x80000000u
#define PROMPT_LAYOUT 0x40000000u
/* to the launcher's keys over the icon (menus/prompt_keys.rs): the letter prompt's icon asked
 * last and the plain action's, each the button the game asked for, the one shown (>> 4, << 16) and
 * ICON_SET. The letter prompt's counts only while its prompt waits: it is cleared a moment after
 * the waiting stops, or if none starts soon after the icon appears, and at once when the same
 * icon is asked for the action: a grab's icon is reused for the next action icon (Jump Down,
 * Resuscitate) and asked once more with the grab's old letter first (measured 2026-12-23), which
 * left an A grab's icon in place, so the action's A then showed the grab's key, Q. The action never
 * overwrites it (a grab's key then changed to the action's letter's, R to Q). */
#define SLOT_PROMPT_ICON 93
#define SLOT_PROMPT_ACTION 94
#define ICON_SET 0x80000000u
#define ICON_CLEAR_FRAMES 30
#define ICON_PENDING_FRAMES 120 /* an icon appears about 0.5-0.8 s before its prompt waits */
static int icon_clear_in; /* frames till the letter prompt's icon is cleared, 0 none due */
static uint32_t icon_param; /* the param whose icon the letter prompt's is */
static const uint32_t letter_bits[10] = {0x2000u, 0x4000u, 0x1000u, 0x8000u, 0x100u, 0x200u, 0x10u, 0x20u, 0x40u, 0x80u};
static uint32_t prompt_letter(Context *ctx, uint32_t param, uint32_t button, uint32_t got) {
    uint32_t letters = zakuro_frontend_get(SLOT_PROMPT_LETTERS), dpad = zakuro_frontend_get(SLOT_PROMPT_DPAD);
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR), shows = got;
    if (letters & PROMPT_SET) {
        if (pad && mem_read8(ctx, pad + 0x145) == TYPE_A && (letters & PROMPT_LAYOUT)) {
            if (button == 0x80008200u) shows = 0x2000u;
        } else {
            for (int i = 0; i < 10; i++) {
                if (got != letter_bits[i]) continue;
                uint32_t to = i < 6 ? letters >> (4 * i) & 0xF : dpad >> (4 * (i - 6)) & 0xF;
                if (to < 10) shows = letter_bits[to];
            }
        }
    }
    if (button == 0x80008200u) {
        zakuro_frontend_set(SLOT_PROMPT_ACTION, ICON_SET | got | (shows >> 4) << 16);
        if (param && param == icon_param) {
            if (keys_log) fprintf(keys_log, "%7.2f s the letter prompt's icon is the action's now\n", now_s() - log_since), fflush(keys_log);
            zakuro_frontend_set(SLOT_PROMPT_ICON, 0);
            icon_param = 0;
            icon_clear_in = 0;
        }
    } else {
        zakuro_frontend_set(SLOT_PROMPT_ICON, ICON_SET | got | (shows >> 4) << 16);
        icon_param = param;
        icon_clear_in = ICON_PENDING_FRAMES;
    }
    static uint32_t logged[3];
    if (keys_log && (logged[0] != button || logged[1] != got || logged[2] != shows)) {
        fprintf(keys_log, "%7.2f s prompt icon %08X: the game's %04X, shown %04X\n", now_s() - log_since, button, got, shows);
        fflush(keys_log);
    }
    logged[0] = button, logged[1] = got, logged[2] = shows;
    return shows;
}
/* the icon's call of a getter: it comes back to the getter's own address, also after the host
 * took over in between (see framerate.c's gun) */
struct icon_call { uint32_t lr, sp, param, button; };
static uint32_t icon_back(Context *ctx, struct icon_call *call) {
    uint32_t lr = call->lr;
    call->lr = 0;
    ctx->r[0] = prompt_letter(ctx, call->param, call->button, ctx->r[0]);
    RETURN_TO(lr);
}
static uint32_t prompt_getter(Context *ctx, uint32_t self, struct icon_call *call, uint32_t (*original)(Context *)) {
    if (call->lr && ctx->r[13] == call->sp) return icon_back(ctx, call);
    note_prompt(ctx);
    uint32_t lr = ctx->r[14];
    if (!(lr == 0x003BC1ACu || lr == 0x003BC49Cu || lr == 0x0049AEA8u || lr == 0x0049B184u)) return original(ctx);
    call->lr = lr;
    call->sp = ctx->r[13];
    call->param = ctx->r[0];
    call->button = mem_read32(ctx, ctx->r[0] + 0x18);
    ctx->r[14] = self;
    uint32_t back = original(ctx);
    return back == self ? icon_back(ctx, call) : back;
}
static struct icon_call icon_calls[2];
RECOMP_OVERRIDE(0x0049CC10) {
    return prompt_getter(ctx, 0x0049CC10u, &icon_calls[0], RECOMP_ORIGINAL(0x0049CC10));
}
RECOMP_OVERRIDE(0x003BDF34) {
    return prompt_getter(ctx, 0x003BDF34u, &icon_calls[1], RECOMP_ORIGINAL(0x003BDF34));
}
static uint32_t prompt_was;
static void prompt_frame(void) {
    uint32_t asks = prompt_asks & 0xF000u;
    prompt_asks = 0;
    if (keys_log && action_asked != action_waits) {
        fprintf(keys_log, "%7.2f s the action %s\n", now_s() - log_since, action_asked ? "waits (Jump Down, Resuscitate)" : "stops waiting");
        fflush(keys_log);
    }
    action_waits = action_asked;
    action_asked = 0;
    zakuro_frontend_set(SLOT_PAD_PROMPT, asks);
    if (asks) icon_clear_in = 0;
    else if (prompt_was) icon_clear_in = ICON_CLEAR_FRAMES;
    else if (icon_clear_in && !--icon_clear_in) zakuro_frontend_set(SLOT_PROMPT_ICON, 0), icon_param = 0;
    if (keys_log && asks != prompt_was) {
        fprintf(keys_log, "%7.2f s prompt waits for %04X\n", now_s() - log_since, asks);
        fflush(keys_log);
    }
    prompt_was = asks;
}

/* The walk key, see above. The launcher's extra control (launcher/src/main.rs, extras) */
#define WALK 32u
#define RUN_TILT 0x008B629Cu /* 0.9 */
static struct { int toggles, on, key, b; } walk_key;
/* once a game frame: the presses, for the toggle; fresh: a mission begins, or none is in play */
static void walk_frame(Context *ctx, uint32_t pad, int in_play, int fresh) {
    int toggles = zakuro_frontend_get(SLOT_WALK_TOGGLE) != 0;
    if (toggles != walk_key.toggles) walk_key.toggles = toggles, walk_key.on = 0;
    int key = (zakuro_extras_held() & WALK) != 0, b = pad && (mem_read32(ctx, pad + 0x8C) & PAD_B);
    int d = pad && mem_read8(ctx, pad + 0x145) == TYPE_D;
    /* the page's row is the keyboard's: a controller's B leaves it as it is */
    if (d && !(zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD)) b = 0;
    if (fresh || !toggles) walk_key.on = 0;
    else if (in_play && (d ? b && !walk_key.b : key && !walk_key.key)) walk_key.on = !walk_key.on;
    walk_key.key = key;
    walk_key.b = b;
}

/* sGamePad: running? (r0 sGamePad, r1 the player) */
RECOMP_OVERRIDE(0x006F94C4) {
    uint32_t pad = ctx->r[0], own = mem_read32(ctx, GAMEPAD_PTR);
    if (ctx->r[1] != 0 || !own || !mem_read8(ctx, pad + 0x2A8)) TAIL_CALL(RECOMP_ORIGINAL(0x006F94C4));
    union { uint32_t u; float f; } x, y, least;
    x.u = mem_read32(ctx, pad + 0x148), y.u = mem_read32(ctx, pad + 0x14C), least.u = mem_read32(ctx, RUN_TILT);
    int tilted = x.f * x.f + y.f * y.f > least.f * least.f, runs = tilted;
    int keyboard = (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD) != 0;
    if (mem_read8(ctx, pad + 0x145) == TYPE_D)
        runs = tilted && (walk_key.toggles && keyboard ? walk_key.on : (mem_read32(ctx, own + 0x8C) & PAD_B) != 0);
    else if (keyboard)
        runs = tilted && !(walk_key.toggles ? walk_key.on : walk_key.key);
    static int last = -1;
    int now = tilted ? 1 + runs : 0;
    if (keys_log && now != last) {
        fprintf(keys_log, "%7.2f s %s\n", now_s() - log_since, now == 2 ? "runs" : now ? "walks, the circle pad all the way" : "circle pad under a run's");
        fflush(keys_log);
    }
    last = now;
    ctx->r[0] = (uint32_t)runs;
    RETURN_TO(ctx->r[14]);
}

/* once a game frame (aim.c): in play, the pad taken, the player acting; fresh: a mission's start
 * pages, or no mission */
void keyboard_frame(Context *ctx, int in_play, int fresh) {
    static uint32_t last = 0xFFFFFFFFu;
    log_set_up();
    prompt_frame();
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR), buttons = 0, blocked = 0, walk = 0, type_a = 0;
    if (in_play && pad && !hub_is_up() && mem_read8(ctx, pad + 0x2A8) && (rem3d_player_acts(ctx) || action_waits)) {
        uint8_t type = mem_read8(ctx, pad + 0x145);
        int c = type == TYPE_C;
        buttons = c ? HID_R : HID_Y;
        blocked = c ? HID_L : HID_R;
        type_a = type == TYPE_A;
        if (type_a && mem_read8(ctx, pad + 0x2A9) && ((zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD) || pad_layer_on())) walk = HID_L;
    }
    /* the action's key for the launcher, also before any action icon was asked (a loaded state):
     * Jump Down's and Resuscitate's updates ask the action every frame */
    if (action_waits && pad && !zakuro_frontend_get(SLOT_PROMPT_ACTION))
        prompt_letter(ctx, 0, 0x80008200u, mem_read8(ctx, pad + 0x145) == TYPE_C ? 0x200u : 0x8000u);
    zakuro_frontend_set(SLOT_PAD_PLAY, type_a);
    {
        int takes = in_play && pad && !hub_is_up() && mem_read8(ctx, pad + 0x2A8);
        zakuro_frontend_set(SLOT_AIM_TYPE, takes ? mem_read8(ctx, pad + 0x145) + 1u : 0);
        static uint32_t may_last;
        /* 2: a proximity bomb is in hand, which the aim button sets, once: nothing to hold on to */
        uint32_t may = !takes ? 0 : rem3d_bomb_in_hand(ctx) ? 2 : mem_read8(ctx, pad + 0x2A9) != 0;
        zakuro_frontend_set(SLOT_MAY_AIM, may);
        if (keys_log && may != may_last) fprintf(keys_log, "%7.2f s the player %s\n", now_s() - log_since, may == 1 ? "may aim" : may ? "may set the bomb" : "may not aim"), fflush(keys_log);
        may_last = may;
    }
    walk_frame(ctx, pad, in_play && pad && !hub_is_up(), fresh);
    quick_turn_frame(ctx, walk != 0 && !(zakuro_frontend_get(SLOT_INV_FLAGS) & INV_HELP_UP));
    zakuro_action_button(buttons, blocked);
    zakuro_move_adds(walk, HID_R);
    if (keys_log && buttons != last) {
        fprintf(keys_log, "action %03X blocked by %03X\n", buttons, blocked);
        fflush(keys_log);
    }
    last = buttons;
}

/* sGamePad: reload pressed? (r0 sGamePad, r1 the player) */
RECOMP_OVERRIDE(0x006F9B68) {
    uint32_t pad = ctx->r[0];
    uint32_t lr = ctx->r[14];
    int keyboard = (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD) != 0;
    if ((lr == 0x0056E7BCu || lr == 0x0056C650u) && ctx->r[1] == 0 && mem_read8(ctx, pad + 0x2A8) && mem_read8(ctx, pad + 0x145) == TYPE_A &&
        (keyboard || pad_layer_on())) {
        uint32_t own = mem_read32(ctx, GAMEPAD_PTR);
        uint32_t held = own ? mem_read32(ctx, own + 0x8C) : 0, pressed = own ? mem_read32(ctx, own + 0x94) : 0;
        /* S + R reloads too: the quick turn is S twice (quick_turn_frame); on the pad stick down + X
         * is the game's quick turn, never a reload */
        if ((pressed & PAD_B) && (keyboard || !(held & PAD_CIRCLE_DOWN))) {
            log_set_up();
            if (keys_log) {
                fprintf(keys_log, "%7.2f s reload asked w/o aiming (%s)\n", now_s() - log_since, keyboard ? "keyboard" : "controller");
                fflush(keys_log);
            }
            ctx->r[0] = 1;
            RETURN_TO(ctx->r[14]);
        }
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F9B68));
}

/* sGamePad: quick turn? (r0 sGamePad, r1 the player): in TYPE A on the keyboard, S twice */
RECOMP_OVERRIDE(0x006F8934) {
    uint32_t pad = ctx->r[0];
    if (ctx->r[1] == 0 && mem_read8(ctx, pad + 0x2A8) && keyboard_type_a(ctx, pad)) {
        int turn = qt.until > 0 && now_s() <= qt.until;
        if (turn) qt.until = 0;
        ctx->r[0] = turn;
        RETURN_TO(ctx->r[14]);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F8934));
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
#define REMEMBER(what) zakuro_state_memory("keyboard." #what, &what, sizeof what)
void keyboard_remember(void) {
    REMEMBER(prompt_asks); REMEMBER(action_asked); REMEMBER(action_waits); REMEMBER(icon_clear_in); REMEMBER(icon_param);
    REMEMBER(icon_calls); REMEMBER(prompt_was);
}
