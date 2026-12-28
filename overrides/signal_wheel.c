/* The signal wheel (the user, 2026-12-22; docs/DESIGN-CONTROLS.md "Signal wheel", mock 17), the
 * game's side; the launcher draws it (launcher/src/menus/wheel.rs).
 *
 * The signals: in WaitUpperUseState (0x564F24, the upper body at rest, aiming not) the game asks
 * sGamePad for X held + a D-pad press: 0x6F9144 up -> state 0x33, 0x6F8BAC right -> 0x32,
 * 0x6F8C4C down -> 0x37, 0x6F9018 left -> 0x34 (TYPE C: D-pad down held + X, A, B, Y). Each of the
 * four gestures starts in EmotionStateBase's start (0x5664B8, r0 the state, r1 the player), called
 * by each one's vf6; the state's vtable tells which. SLOT_EMOTION counts them, so the launcher
 * lights an arm only for a gesture the game really started (a refused press starts none):
 *   bits 0-3 which (1 Go, 2 Come on, 3 Wait, 4 Yes; 0 none yet), bits 8- a count.
 *
 * SLOT_KEY_SIGNAL, each game frame, for the keyboard's wheel (T held): bit 31 the player's pad is
 * taken and the player acts in play, bit 30 the game's X held, bit 29 a D-pad press seen since X
 * went down, bit 28 the game's R held (aiming), bits 0-15 a count of X presses (a new hold). The
 * launcher's own TYPE A pad layout (pad.rs) tells it the controller's.
 *
 * REM3D_WHEEL_LOG=<file> logs each gesture started and each change of the keyboard's hold. */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#include "overrides.h"

void zakuro_frontend_set(uint32_t slot, uint32_t value);

#define SLOT_EMOTION 89
#define SLOT_KEY_SIGNAL 90

#define GAMEPAD_PTR 0x008BE7D8u
#define PAD_X 0x1000u
#define PAD_DPAD 0xF0u
#define PAD_R 0x200u

/* the four gestures' vtables (EmotionGoState... vf6 at +0x18 of each) */
static const struct { uint32_t vtable; uint32_t which; const char *name; } EMOTIONS[] = {
    {0x00890468u, 1, "Go"},
    {0x00890ECCu, 2, "Come on"},
    {0x00890918u, 3, "Wait"},
    {0x008907E0u, 4, "Yes"},
};

static FILE *wheel_log;
static int set_up;
static uint32_t emotion_count;

static void log_set_up(void) {
    if (set_up) return;
    set_up = 1;
    const char *path = getenv("REM3D_WHEEL_LOG");
    if (path && *path) wheel_log = fopen(path, "w");
}

/* EmotionStateBase: a gesture starts (r0 the state, r1 the player) */
RECOMP_OVERRIDE(0x005664B8) {
    uint32_t vtable = mem_read32(ctx, ctx->r[0]);
    for (unsigned i = 0; i < sizeof EMOTIONS / sizeof EMOTIONS[0]; i++) {
        if (EMOTIONS[i].vtable != vtable) continue;
        emotion_count++;
        zakuro_frontend_set(SLOT_EMOTION, emotion_count << 8 | EMOTIONS[i].which);
        log_set_up();
        if (wheel_log) {
            fprintf(wheel_log, "%7.2f s gesture %s\n", (double)clock() / CLOCKS_PER_SEC, EMOTIONS[i].name);
            fflush(wheel_log);
        }
        break;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x005664B8));
}

/* once a game frame (aim.c): in play w/ the pad taken, the player acting */
static uint32_t holds;
static int x_was, dpad_seen;
void signal_wheel_frame(Context *ctx, int in_play, unsigned acts) {
    static uint32_t last = 0xFFFFFFFFu;
    log_set_up();
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR);
    uint32_t held = pad ? mem_read32(ctx, pad + 0x8C) : 0, pressed = pad ? mem_read32(ctx, pad + 0x94) : 0;
    int x = (held & PAD_X) != 0;
    if (x && !x_was) holds = (holds + 1) & 0xFFFFu, dpad_seen = 0;
    if (x && (pressed & PAD_DPAD)) dpad_seen = 1;
    x_was = x;
    uint32_t value = (in_play && acts ? 1u << 31 : 0) | (uint32_t)x << 30 | (uint32_t)dpad_seen << 29 | (uint32_t)((held & PAD_R) != 0) << 28 | holds;
    zakuro_frontend_set(SLOT_KEY_SIGNAL, value);
    if (wheel_log && value != last) {
        fprintf(wheel_log, "%7.2f s keys play %u X %d D-pad %d R %u hold %u\n", (double)clock() / CLOCKS_PER_SEC, value >> 31, x, dpad_seen, value >> 28 & 1, holds);
        fflush(wheel_log);
    }
    last = value;
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
#define REMEMBER(what) zakuro_state_memory("signal_wheel." #what, &what, sizeof what)
void signal_wheel_remember(void) {
    REMEMBER(emotion_count); REMEMBER(holds); REMEMBER(x_was); REMEMBER(dpad_seen);
}
