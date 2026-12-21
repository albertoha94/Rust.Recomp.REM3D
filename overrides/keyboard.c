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
 * REM3D_KEYS_LOG=<file> logs each reload this makes and each change of the action button.
 */
#include <stdio.h>
#include <stdlib.h>

#include "overrides.h"

void zakuro_action_button(uint32_t buttons, uint32_t blocked_by); /* zakuro, see crates/zakuro/src/lib.rs */
uint32_t zakuro_frontend_get(uint32_t slot);
int hub_is_up(void); /* menus.c */

#define GAMEPAD_PTR 0x008BE7D8u
#define SLOT_INV_FLAGS 80 /* the launcher's: INV_KEYBOARD, the keyboard and mouse used last */
#define INV_KEYBOARD 1u

/* the console's buttons (zakuro's PadState) */
#define HID_R (1u << 8)
#define HID_L (1u << 9)
#define HID_Y (1u << 11)
/* the game's (sGamePad, a player's +0x8C held, +0x94 pressed) */
#define PAD_B 0x4000u
#define PAD_CIRCLE_DOWN 0x40000u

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

/* once a game frame (aim.c): in play, the pad taken, the player acting */
void keyboard_frame(Context *ctx, int in_play) {
    static uint32_t last = 0xFFFFFFFFu;
    log_set_up();
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR), buttons = 0, blocked = 0;
    if (in_play && pad && !hub_is_up() && mem_read8(ctx, pad + 0x2A8) && mem_read8(ctx, pad + 0x2A9)) {
        int c = mem_read8(ctx, pad + 0x145) == TYPE_C;
        buttons = c ? HID_R : HID_Y;
        blocked = c ? HID_L : HID_R;
    }
    zakuro_action_button(buttons, blocked);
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
        if ((pressed & PAD_B) && !(held & PAD_CIRCLE_DOWN)) {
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
