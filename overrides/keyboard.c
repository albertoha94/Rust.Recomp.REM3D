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
 * REM3D_KEYS_LOG=<file> logs each reload this makes, each quick turn and each change of the
 * action button.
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
uint32_t zakuro_frontend_get(uint32_t slot);
int hub_is_up(void); /* menus.c */

#define GAMEPAD_PTR 0x008BE7D8u
#define SLOT_INV_FLAGS 80 /* the launcher's: INV_KEYBOARD, the keyboard and mouse used last */
#define INV_KEYBOARD 1u
#define INV_HELP_UP 2u /* the help screen is up */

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

static FILE *keys_log;
static int set_up;

static void log_set_up(void) {
    if (set_up) return;
    set_up = 1;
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

/* once a game frame (aim.c): in play, the pad taken, the player acting */
void keyboard_frame(Context *ctx, int in_play) {
    static uint32_t last = 0xFFFFFFFFu;
    log_set_up();
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR), buttons = 0, blocked = 0, walk = 0;
    if (in_play && pad && !hub_is_up() && mem_read8(ctx, pad + 0x2A8) && mem_read8(ctx, pad + 0x2A9)) {
        uint8_t type = mem_read8(ctx, pad + 0x145);
        int c = type == TYPE_C;
        buttons = c ? HID_R : HID_Y;
        blocked = c ? HID_L : HID_R;
        if (type == TYPE_A && (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD)) walk = HID_L;
    }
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
    if ((lr == 0x0056E7BCu || lr == 0x0056C650u) && ctx->r[1] == 0 && mem_read8(ctx, pad + 0x2A8) && mem_read8(ctx, pad + 0x145) == TYPE_A &&
        (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD)) {
        uint32_t own = mem_read32(ctx, GAMEPAD_PTR);
        uint32_t held = own ? mem_read32(ctx, own + 0x8C) : 0, pressed = own ? mem_read32(ctx, own + 0x94) : 0;
        (void)held; /* S + R reloads too: the quick turn is S twice (quick_turn_frame) */
        if (pressed & PAD_B) {
            log_set_up();
            if (keys_log) {
                fprintf(keys_log, "reload asked w/o aiming\n");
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
