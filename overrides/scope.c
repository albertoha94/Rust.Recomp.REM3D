/* The sniper scope's zoom on the port's own controls (the user, 2026-12-25; docs/DESIGN-CONTROLS.md
 * "The mouse wheel and the sniper scope").
 *
 * The game's zoom is smooth: while the scope is up its camera (cScopeCamera::vf11, 0x5BB618) asks
 * sGamePad 0x6F8A20 each frame for an axis (+1 in, -1 out), and moves the zoom by axis x rate x
 * the frame's time, from 0 to 1 in half a second, the view's angle going evenly from 30 to 3
 * degrees. The axis is 3DS X / A held in TYPE A, B and D and the D-pad up / down in TYPE C. That getter
 * is answered here (the pad's own word, +0x28 of the PadData, is written too late to change):
 *
 * - The wheel: a notch makes the picture larger or smaller by the same factor, NOTCHES of them end to
 *   end, over NOTCH_TIME. So a notch is a step of the view's width, not of the game's 0 to 1.
 * - The D-pad's up / down with the keyboard in use (1 / 3), in every type: the game's own speed while
 *   held. One held since before the scope came up, or a pause, waits for a new press.
 *   The same on the controller while TYPE A's layout is on (pad.rs), its D-pad up / down.
 * - Then the game's own buttons (Q and T on the keyboard, RB and B with the D-pad in that layout) don't
 *   zoom. In TYPE B, C and D, and TYPE A with the player's own bindings, the controller has the game's own.
 * - The D-pad never changes weapon while it zooms: type_c.c asks scope_takes_dpad.
 *
 * dpad_zooms is the one place that says when the D-pad is the zoom.
 *
 * "The scope is up": PadData +0x40 (sGamePad +0x180), which the scope's camera sets and clears; the
 * zoom it has is at +0x30 (+0x170). A notch does nothing for AFTER_MS once it is gone, so the last one
 * of a zoom can't put the rifle away (scope_drops_notch).
 *
 * The signs at the scope's left (mock 23): the game has two sets, X and A between arrows, and in TYPE C the D-pad's
 * cross. uGUI_CockpitScope (vf8, 0x4B6D50) asks for the control type each frame to pick one: here it's
 * told which one goes with the device in use. The launcher puts the mouse, or the controller's own letters,
 * where X and A are drawn (menus/scope_signs.rs).
 *
 * The instructor's line about it, in mission 3-1 only: "Use (A) and (X) with the rifle at the ready position.", in TYPE C
 * with the D-pad's signs. The mission's script gives uGUI_CockpitTutorial its texts through 0x4BA890; while one of the
 * two is up, SLOT_HINT tells the launcher, which swaps the signs of that line only (mock 24).
 */
#include <math.h>
#include <stdint.h>
#include <string.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
static uint64_t now_ms(void) { return GetTickCount64(); }
#else
#include <time.h>
static uint64_t now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000;
}
#endif

#include "overrides.h"

uint32_t zakuro_frontend_get(uint32_t slot);
void zakuro_frontend_set(uint32_t slot, uint32_t value);
#define SLOT_INV_FLAGS 80 /* the launcher's: INV_KEYBOARD, the keyboard and mouse used last */
#define INV_KEYBOARD 1u
#define SLOT_PAD_LAYER 86 /* the launcher's: PAD_LAYER_ON, its TYPE A controller layout is on */
#define PAD_LAYER_ON 1u
#define SLOT_PROMPT_LETTERS 91 /* the launcher's: PROMPT_LAYOUT, that layout has its bindings (on or not now) */
#define PROMPT_LAYOUT 0x40000000u

#define SLOT_HINT 5 /* to the launcher: 1 the rifle's line is in the instructor's box */

#define TUTORIAL_VTABLE 0x0087C100u /* uGUI_CockpitTutorial, the instructor's box and the task at the right */
#define MESSAGES_PTR 0x008B5CA8u    /* +0x9C the archive MER_MSG: +0x78 how many, +0x88 the texts */
#define HINT_BUTTONS 0x26Du         /* tutorial_mes_31_06, with A and X; the next has the D-pad's */
#define HINT_AFTER_MS 250

#define GAMEPAD_PTR 0x008BE7D8u /* -> sGamePad */
#define PAD_UP 0x10u
#define PAD_DOWN 0x40u

#define NOTCHES 6.0f
#define NOTCH_TIME 0.1f  /* s */
#define END_TO_END 0.5f  /* s, the game's own zoom from one end to the other */
#define AFTER_MS 200
/* half the view's angle at zoom 0 and 1, in radians (rScopeCamera's params, the same for each scope) */
#define WIDE_HALF 0.26179939f
#define NEAR_HALF 0.02617994f

static int up;
static uint64_t closed_ms;
static int held;     /* the D-pad's: 1 in, -1 out */
static int moving;   /* a notch's move under way: to this notch, in this long */
static float target, left;

static float as_float(uint32_t bits) { float f; memcpy(&f, &bits, 4); return f; }
static uint32_t as_bits(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }

/* the game's zoom, 0 to 1, as notches from the widest view, 0 to NOTCHES, and back */
static float notches_of(float zoom) {
    if (zoom <= 0.0f) return 0.0f;
    if (zoom >= 1.0f) return NOTCHES;
    float half = WIDE_HALF + (NEAR_HALF - WIDE_HALF) * zoom;
    return NOTCHES * logf(tanf(WIDE_HALF) / tanf(half)) / logf(tanf(WIDE_HALF) / tanf(NEAR_HALF));
}
static float zoom_of(float notches) {
    if (notches <= 0.0f) return 0.0f;
    if (notches >= NOTCHES) return 1.0f;
    float half = atanf(tanf(WIDE_HALF) * powf(tanf(NEAR_HALF) / tanf(WIDE_HALF), notches / NOTCHES));
    return (WIDE_HALF - half) / (WIDE_HALF - NEAR_HALF);
}

static int keyboard(void) { return (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD) != 0; }

/* the D-pad's up / down are the zoom while the scope is up */
static int dpad_zooms(void) { return keyboard() || (zakuro_frontend_get(SLOT_PAD_LAYER) & PAD_LAYER_ON); }

int scope_is_up(void) { return up; }

/* they aren't the weapon change then */
int scope_takes_dpad(void) { return up && dpad_zooms(); }

int scope_drops_notch(void) { return !up && closed_ms && now_ms() - closed_ms < AFTER_MS; }

/* a notch of the wheel while it is up: 1 in, -1 out */
void scope_notch(Context *ctx, int way) {
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR);
    if (!up || !pad || held) return;
    float to = (moving ? target : notches_of(as_float(mem_read32(ctx, pad + 0x170)))) + (float)way;
    target = to < 0.0f ? 0.0f : to > NOTCHES ? NOTCHES : to;
    left = NOTCH_TIME;
    moving = 1;
}

/* once a game frame (type_c_frame), before its notch: on, in play w/ the pad taken. Whether the scope came up */
int scope_frame(Context *ctx, int on) {
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR);
    int was = up;
    up = pad && mem_read8(ctx, pad + 0x180) != 0;
    if (was && !up) closed_ms = now_ms();
    if (!up) held = moving = 0;
    if (!up || !on || !dpad_zooms()) {
        held = 0;
        return up && !was;
    }
    uint32_t holds = mem_read32(ctx, pad + 0x8C), pressed = mem_read32(ctx, pad + 0x94);
    if (held && !(holds & (held > 0 ? PAD_UP : PAD_DOWN))) held = 0;
    if (was && (pressed & (PAD_UP | PAD_DOWN))) held = pressed & PAD_UP ? 1 : -1;
    if (held) moving = 0;
    return !was;
}

/* zoom axis: r0 sGamePad, r1 the player; r4 the camera and s16 the frame's time in its caller */
RECOMP_OVERRIDE(0x006F8A20) {
    if (ctx->r[14] != 0x005BB61Cu || ctx->r[1] || !mem_read8(ctx, ctx->r[0] + 0x2A8)) TAIL_CALL(RECOMP_ORIGINAL(0x006F8A20));
    float axis = 0.0f;
    if (held) {
        axis = (float)held;
    } else if (moving) {
        uint32_t camera = ctx->r[4];
        float zoom = as_float(mem_read32(ctx, camera + 0xAC));
        /* what the axis at 1 moves the zoom this frame */
        float step = as_float(mem_read32(ctx, mem_read32(ctx, camera + 0xA4) + 0x78)) * as_float(ctx->vfp[16]);
        if (step > 0.0f) {
            float now = notches_of(zoom), time = step * END_TO_END;
            if (time >= left) now = target, moving = 0;
            else now += (target - now) * time / left, left -= time;
            axis = (zoom_of(now) - zoom) / step;
        }
    } else if (!dpad_zooms()) {
        TAIL_CALL(RECOMP_ORIGINAL(0x006F8A20));
    }
    ctx->vfp[0] = as_bits(axis);
    RETURN_TO(ctx->r[14]);
}

static uint32_t hint_box; /* the instructor's box while it has the line, 0 with any other text or none */

/* the instructor's box gets a text, 0 none: r0 uGUI_CockpitTutorial, r1 the text. With +0x194 set it takes none */
RECOMP_OVERRIDE(0x004BA890) {
    uint32_t box = ctx->r[0], text = ctx->r[1];
    if (!mem_read8(ctx, box + 0x194)) {
        uint32_t messages = mem_read32(ctx, MESSAGES_PTR), archive = messages ? mem_read32(ctx, messages + 0x9C) : 0;
        hint_box = 0;
        if (text && archive && mem_read32(ctx, archive + 0x78) > HINT_BUTTONS + 1) {
            uint32_t texts = mem_read32(ctx, archive + 0x88);
            if (text == mem_read32(ctx, texts + 4 * HINT_BUTTONS) || text == mem_read32(ctx, texts + 4 * (HINT_BUTTONS + 1))) hint_box = box;
        }
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004BA890));
}

/* a GUI unit is drawn (single_screen.c). The slot is cleared a while after the line's last frame, since pictures are
 * still being drawn then; the box's next texts have no signs */
void scope_hint_unit(Context *ctx, uint32_t unit) {
    static uint64_t seen;
    static int shown;
    if (hint_box && unit == hint_box && mem_read32(ctx, unit) == TUTORIAL_VTABLE) {
        seen = now_ms();
        if (!shown) zakuro_frontend_set(SLOT_HINT, 1);
        shown = 1;
    }
    if (shown && now_ms() - seen > HINT_AFTER_MS) {
        zakuro_frontend_set(SLOT_HINT, 0);
        shown = 0;
    }
}

/* the control type (r0 sGamePad, r1 the player), as the scope's signs ask it: TYPE C's have the D-pad */
RECOMP_OVERRIDE(0x004D39A8) {
    if (ctx->r[14] != 0x004B6DBCu) TAIL_CALL(RECOMP_ORIGINAL(0x004D39A8));
    uint8_t type = mem_read8(ctx, ctx->r[0] + 0x145);
    if (keyboard()) type = 0;
    else if (type == 0 && (zakuro_frontend_get(SLOT_PROMPT_LETTERS) & PROMPT_LAYOUT)) type = 2;
    ctx->r[0] = type;
    RETURN_TO(ctx->r[14]);
}
