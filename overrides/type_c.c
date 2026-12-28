/* The mouse wheel's weapon change, in every control type (the user, 2026-12-25), and CONTROL TYPE
 * C's weapon and herb controls (2026-12-19).
 *
 * In TYPE C the game changes weapons and uses the herb only by touching its
 * weapon panel, which this port never brings up in a mission. uPlayer's
 * 0x584574, which its states call wherever they let either happen, asks
 * sGamePad for a press of each first: next weapon 0x6F8B38 (D-pad down),
 * previous 0x6F9218 (D-pad up), herb 0x6F9C40 (A). All three say no in TYPE C.
 * Here they say yes there for a press of the port's own controls (zakuro's
 * extras, launcher/src/main.rs), so the weapons' order, the animations, the
 * sounds and what the game refuses are its own, the same as TYPE A's.
 *
 * In TYPE A, B and D the wheel is answered the same way, beside the D-pad (1 / 3); LT / RT, F and the
 * right stick's click are TYPE C's only. While the scope is up the wheel is its zoom and never a change
 * (scope.c), nor for a moment after it closes, and while the signals' X (T) is held, not aiming, it's nothing.
 *
 * The herb's press counts for one of the game's frames, as one in sGamePad
 * +0x94 does. So does a weapon's, but while one of our changes is under way the
 * game doesn't ask, and a wheel's second notch often comes then: the newest
 * waits for that change's end. Not for a reload's or a hit's, as in TYPE A.
 * Only in play, with the game taking the pad.
 *
 * REM3D_WEAPON_LOG=<file> logs, in any type, each change of the weapon held,
 * the health and the type, each press of these controls, and the scope and its zoom.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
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

uint32_t zakuro_extras(int on); /* zakuro, see crates/zakuro/src/lib.rs */
/* scope.c */
int scope_frame(Context *ctx, int on);
int scope_is_up(void);
int scope_takes_dpad(void);
int scope_drops_notch(void);
void scope_notch(Context *ctx, int way);

#define GAMEPAD_PTR 0x008BE7D8u /* -> sGamePad */
#define TYPE_C 2
#define CHANGE_MS 400 /* a change takes 250 to 320 */

/* the launcher's bits */
enum { WEAPON_PREVIOUS = 1, WEAPON_NEXT = 2, USE_HERB = 4, WHEEL_UP = 8, WHEEL_DOWN = 16 };
#define PAD_X 0x1000u
#define PAD_R 0x200u

static uint32_t pressed;
static uint32_t weapon;   /* WEAPON_PREVIOUS or WEAPON_NEXT, waiting */
static uint64_t change_ms; /* when the last change began */
static FILE *weapon_log;
static unsigned game_frame;
static uint32_t log_player; /* uPlayer, as 0x584574 asks */

static void log_weapon(Context *ctx, uint8_t type) {
    static int set_up;
    static uint32_t last[6];
    if (!set_up) {
        const char *path = getenv("REM3D_WEAPON_LOG");
        if (path && *path) weapon_log = fopen(path, "w");
        set_up = 1;
    }
    if (!weapon_log || !log_player) return;
    /* +0xDDC its weapons, the one held +0x2C of those; +0xCC4 its health, a float */
    uint32_t weapons = mem_read32(ctx, log_player + 0xDDC);
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR), scope = (uint32_t)scope_is_up();
    uint32_t now[6] = { weapons ? mem_read32(ctx, weapons + 0x2C) : 0xFF, mem_read32(ctx, log_player + 0xCC4), type, pressed, scope, scope ? mem_read32(ctx, pad + 0x170) : 0 };
    if (!memcmp(now, last, sizeof now)) return;
    memcpy(last, now, sizeof now);
    float health, zoom;
    memcpy(&health, &now[1], 4);
    memcpy(&zoom, &now[5], 4);
    fprintf(weapon_log, "%6u type %c weapon %u health %.1f%s%s%s%s%s", game_frame, 'A' + type, now[0], health, pressed & WEAPON_PREVIOUS ? " previous" : "",
            pressed & WEAPON_NEXT ? " next" : "", pressed & USE_HERB ? " herb" : "", pressed & WHEEL_UP ? " wheel up" : "", pressed & WHEEL_DOWN ? " wheel down" : "");
    if (scope) fprintf(weapon_log, " scope %.4f", zoom);
    fprintf(weapon_log, "\n");
    fflush(weapon_log);
}

/* once a game frame, see aim_game_frame */
void type_c_frame(Context *ctx, int in_play) {
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR);
    uint8_t type = pad ? mem_read8(ctx, pad + 0x145) : 0;
    int on = in_play && pad;
    pressed = zakuro_extras(on);
    if (type != TYPE_C) pressed &= WHEEL_UP | WHEEL_DOWN;
    if (scope_frame(ctx, on)) weapon = 0;
    uint32_t change = pressed & (WEAPON_PREVIOUS | WEAPON_NEXT), notch = pressed & (WHEEL_UP | WHEEL_DOWN);
    if (notch && scope_is_up()) {
        scope_notch(ctx, notch & WHEEL_UP ? 1 : -1);
    } else if (notch && !scope_drops_notch()) {
        uint32_t held = mem_read32(ctx, pad + 0x8C);
        int signals = type != TYPE_C && (held & PAD_X) && !(held & PAD_R);
        if (!signals) change |= notch & WHEEL_DOWN ? WEAPON_NEXT : WEAPON_PREVIOUS;
    }
    if (change) weapon = change & WEAPON_NEXT ? WEAPON_NEXT : WEAPON_PREVIOUS;
    else if (!on || now_ms() - change_ms > CHANGE_MS) weapon = 0;
    game_frame++;
    if (!in_play) log_player = 0; /* it may go */
    log_weapon(ctx, type);
}

/* a press of which for the game's question, after the getters' own tests: r0 sGamePad, r1 the player */
static int asks(Context *ctx, uint32_t which) {
    uint32_t pad = ctx->r[0];
    if (!((weapon | (pressed & USE_HERB)) & which) || ctx->r[1] || !mem_read8(ctx, pad + 0x2A8)) return 0;
    if (which != USE_HERB) {
        weapon = 0;
        change_ms = now_ms();
    }
    return 1;
}

RECOMP_OVERRIDE(0x006F8B38) {
    if (weapon_log && ctx->r[14] == 0x005845D8u) log_player = ctx->r[4];
    if (asks(ctx, WEAPON_NEXT)) { ctx->r[0] = 1; RETURN_TO(ctx->r[14]); }
    if (scope_takes_dpad()) { ctx->r[0] = 0; RETURN_TO(ctx->r[14]); }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F8B38));
}

RECOMP_OVERRIDE(0x006F9218) {
    if (asks(ctx, WEAPON_PREVIOUS)) { ctx->r[0] = 1; RETURN_TO(ctx->r[14]); }
    if (scope_takes_dpad()) { ctx->r[0] = 0; RETURN_TO(ctx->r[14]); }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F9218));
}

RECOMP_OVERRIDE(0x006F9C40) {
    if (asks(ctx, USE_HERB)) { ctx->r[0] = 1; RETURN_TO(ctx->r[14]); }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F9C40));
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
void zakuro_state_time(const char *name, uint64_t *at, uint64_t (*now)(void));
#define REMEMBER(what) zakuro_state_memory("type_c." #what, &what, sizeof what)
#define REMEMBER_TIME(what) zakuro_state_time("type_c." #what, &what, now_ms)
void type_c_remember(void) {
    REMEMBER(pressed); REMEMBER(weapon); REMEMBER_TIME(change_ms);
}
