/* The pause, its RESTART and QUIT questions, and "Continue?" are ours (approved mock 25, "Pause A /
 * Continue A"; docs/DESIGN-PAUSE.md), drawn by launcher/src/menus/hub/pause.rs from what is handed
 * over here. The game pauses, asks, sounds and leaves as it always did: this only looks, leaves its
 * three windows undrawn (rem3d_unit_hidden), and presses its own buttons for the mouse.
 *
 * The HUD manager (*0x8D586C) has the units: +0x34 "You Are Dead", +0x38 uGUI_Continue, +0x3C
 * uPauseMainMerce (the band, +0x18A 1 once the pause is left for good), +0x40 uPauseSubMerce.
 *
 * uPauseSubMerce, update 0x4AFEB4, its step at +0x1CD: 0 opens, 1, 2 the list comes up, 3 the list
 * (takes a press while +0x16C is 0x15 or 0x1D), 4 a row plays, 5 resumes, 6 and 7 RESTART's question
 * (0xD), 8 it's answered, 9 OPTIONS, 0xA and 0xB QUIT's question (0xC, 0x17), 0xC answered, 0xD
 * left. +0x1D0 the row (4 back), +0x1D4 the answer (0 Yes, 1 No, 2 back), +0x1D9 what it was left
 * with (1 resume, 2 RESTART, 3 OPTIONS, 4 QUIT), +0x1E0 the options it opened. Shown: +0x158 bit 0.
 * Coming back from the options it opens anew, with its sound and on RESUME: the row is put back.
 *
 * uGUI_Continue, update 0x4AF5EC: its buttons are the objects at +0x1A8 (Yes) and +0x1AC (No), whose
 * +0xC is 1 focused, 0 not, 2 taken, 3 while No still opens; +0x17C 1 Yes, 2 No. It starts on No:
 * ours starts on Yes (the user, 2026-12-25), so that is written once No has opened.
 *
 * The pad is read after aim_game_frame, so presses are taken and given right before these updates.
 *
 * "Continue?" comes while the player hammers buttons. No press counts till it could be read for
 * GUARD_READ, and none was made for GUARD_QUIET, waited for till GUARD_LAST. Real time.
 *
 * Two players (*0x8D58DC +0x1A), a step not known here, and REM3D_OWN_MENUS=0: the game's own, as
 * menus.c shows it. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "overrides.h"

#ifdef _WIN32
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

void zakuro_frontend_set(uint32_t slot, uint32_t value);
uint32_t zakuro_frontend_take(uint32_t slot);
void zakuro_menu_input_mark(uint32_t flags);
void zakuro_ignore_held(uint32_t buttons); /* the console's, till they're let go */

/* menus.c */
int rem3d_own_menus(void);
void rem3d_hub_data(Context *ctx);
void rem3d_hud_covered(void); /* single_screen.c */

/* B, Esc and Backspace answer "Continue?" with No. The user was asked and didn't say: off, as in the
 * game. On, the launcher's bar needs its Back too (pause.rs CONTINUE_BACK) */
#define CONTINUE_BACK 0

enum {
    /* SHOWS_* | focus << 4 | TAKES | GOING_* << 8 | DUE | level << 12 | which opening << 20 */
    SLOT_PAUSE = 6,
    /* the launcher's: the row or the answer + 1 | ASK_PRESS | SHOWS_* << 12 | ASK_ANY */
    SLOT_PAUSE_ASK = 7,
};
enum { SHOWS_NONE, SHOWS_LIST, SHOWS_OPTIONS, SHOWS_RESTART, SHOWS_QUIT, SHOWS_DEAD, SHOWS_TIME_UP };
enum { GOING_RESUME = 1, GOING_MISSION, GOING_HUB };
#define TAKES 0x80u  /* it takes a press */
#define DUE 0x400u   /* "Continue?" may be read now */
#define ASK_PRESS 0x100u
#define ASK_ANY 0x10000u /* the mouse clicked, wherever: "Continue?" waits for that to stop too */

#define HUD_PTR 0x008D586Cu
#define NET_PTR 0x008D58DCu
#define PAD_PTR 0x008BE7D8u /* +0x94 pressed, +0xA0 the ways, repeating */
#define SUB_VTABLE 0x0087B648u
#define MAIN_VTABLE 0x0087BC08u
#define CONTINUE_VTABLE 0x0087B574u
#define DEAD_VTABLE 0x0087E2ACu
#define PAD_A 0x2000u
#define PAD_B 0x4000u
#define PAD_START 0x8u
#define PAD_TOUCH 0x1000000u
#define PAD_DOWN 0x40000000u
#define PAD_LEFT 0x80000000u
#define PAD_RIGHT 0x20000000u
/* PadState's, for zakuro_ignore_held */
#define HID_A 1u
#define HID_B 2u
#define HID_START 8u

#define FADE 10          /* game frames, the pause's in and out */
#define IDLE 2           /* game frames without its update: gone */
#define ASK_GIVE_UP 60u  /* game frames a click waits for the game */
#define DARKENS 30       /* time up: black from here to BLACK, over the game's own fade */
#define BLACK 54
#define LATEST 600       /* game frames: "Continue?" is due, whatever the words do */
#define MARKED_AFTER 40  /* game frames after an answer */
enum { WORDS_IN = 200, GUARD_READ = 500, GUARD_QUIET = 300, GUARD_LAST = 2000 }; /* ms */

static uint32_t openings;
static struct {
    int idle, up; /* frames since its update; on screen */
    uint32_t unit, shows, takes, focus, going, row;
    int chosen;  /* RESUME was, not B */
    int options; /* the options are, or were, up: the row to come back to */
    float level;
} pause = {.idle = IDLE + 1};
static struct {
    int idle, up, age, set, after;
    uint32_t unit, shows, focus, going, takes;
} ends = {.idle = IDLE + 1};
static uint64_t ends_due, ends_pressed; /* now_ms */
static struct { uint32_t to, press, shows, frames; } ask;

static uint32_t hud_unit(Context *ctx, uint32_t at, uint32_t vtable) {
    uint32_t hud = mem_read32(ctx, HUD_PTR), unit = hud ? mem_read32(ctx, hud + at) : 0;
    return unit && mem_read32(ctx, unit) == vtable ? unit : 0;
}

/* the game's own stays: told once */
static int ours(Context *ctx, uint32_t step) {
    static int told;
    if (!rem3d_own_menus()) return 0;
    uint32_t net = mem_read32(ctx, NET_PTR);
    const char *why = net && (mem_read8(ctx, net + 0x1A) || mem_read8(ctx, net + 0x1B) == 2) ? "two players" : step > 0xD ? "a step not known" : NULL;
    if (why && !told) fprintf(stderr, "[rem3d] the game's own pause and Continue?: %s\n", why);
    told |= why != NULL;
    return !why;
}

static int unit_shown(Context *ctx, uint32_t unit) { return unit && mem_read32(ctx, unit + 0x158) & 1; }

/* loading.c: one of the windows ours stands for */
int rem3d_pause_hidden(Context *ctx, uint32_t unit, uint32_t vtable) {
    if (vtable == SUB_VTABLE) return ours(ctx, mem_read8(ctx, unit + 0x1CD));
    return (vtable == MAIN_VTABLE || vtable == CONTINUE_VTABLE) && ours(ctx, 0);
}

/* menus.c: ours is up, 1 the pause with its options and questions, 2 "Continue?" */
int rem3d_pause_menu(void) { return pause.up ? 1 : ends.up ? 2 : 0; }

/* what the pause's unit is at */
static void pause_look(Context *ctx) {
    uint32_t unit = pause.unit, step = mem_read8(ctx, unit + 0x1CD), left = mem_read8(ctx, unit + 0x1D9);
    uint32_t options = mem_read32(ctx, unit + 0x1E0), state = mem_read32(ctx, unit + 0x16C), row = mem_read32(ctx, unit + 0x1D0);
    int no = mem_read32(ctx, unit + 0x1D4) != 0;
    pause.shows = SHOWS_LIST, pause.takes = 0;
    if (row < 4) pause.row = row;
    if (pause.options && left != 3) pause.row = 2; /* back from them */
    pause.focus = pause.row;
    switch (step) {
    case 3: pause.takes = state == 0x15 || state == 0x1D; break;
    case 4: case 5:
        if (row == 0 || row == 4) pause.going = GOING_RESUME;
        /* its question comes while the row still plays */
        else if (row != 2) pause.shows = row == 1 ? SHOWS_RESTART : SHOWS_QUIT, no = 1;
        break;
    case 6: case 0xA: pause.shows = step == 6 ? SHOWS_RESTART : SHOWS_QUIT, no = 1; break;
    case 7: case 8: pause.shows = SHOWS_RESTART, pause.takes = step == 7 && state == 0xD; break;
    case 0xB: case 0xC: pause.shows = SHOWS_QUIT, pause.takes = step == 0xB && (state == 0xC || state == 0x17); break;
    case 0xD:
        if (left == 1) pause.going = GOING_RESUME;
        else if (left == 2) pause.shows = SHOWS_RESTART, pause.going = GOING_MISSION;
        else if (left == 4) pause.shows = SHOWS_QUIT, pause.going = GOING_HUB;
        break;
    }
    if (step == 8 || step == 0xC) {
        if (no) pause.shows = SHOWS_LIST;
        else pause.going = step == 8 ? GOING_MISSION : GOING_HUB;
    }
    if (pause.shows != SHOWS_LIST) pause.focus = (uint32_t)no;
    if (left == 3 && (step == 9 || step == 0xD || !unit_shown(ctx, unit))) {
        pause.options = 1, pause.row = pause.focus = 2;
        /* +0x2B4 bit 0: it draws, +0x2B5 0x10: it leaves */
        if (options && mem_read8(ctx, options + 0x2B4) & 1 && mem_read8(ctx, options + 0x2B5) != 0x10) pause.shows = SHOWS_OPTIONS;
    }
}

static void ends_look(Context *ctx) {
    uint32_t yes = mem_read32(ctx, ends.unit + 0x1A8), no = mem_read32(ctx, ends.unit + 0x1AC);
    uint32_t on_yes = yes ? mem_read32(ctx, yes + 0xC) : 0, on_no = no ? mem_read32(ctx, no + 0xC) : 0;
    if (ends.set) ends.focus = on_yes == 0;
    if (on_yes == 2) ends.going = GOING_MISSION;
    if (on_no == 2) ends.going = GOING_HUB;
}

/* "You Are Dead" is up. It comes larger than it stays: at rest some 50 frames after its first, No's
 * opening ends at some 90, so the question never touches it (measured) */
static void words_look(Context *ctx) {
    uint32_t dead = hud_unit(ctx, 0x34, DEAD_VTABLE);
    if (unit_shown(ctx, dead)) ends.shows = SHOWS_DEAD;
}

static void ends_ready(uint64_t now) {
    int ready = ends.shows == SHOWS_DEAD || ends.age >= BLACK;
    if (!ends_due && ((ends.set && ready) || ends.age >= LATEST)) ends_due = now;
    uint64_t since = ends_due ? now - ends_due : 0;
    ends.takes |= ends.set && ((since >= WORDS_IN + GUARD_READ && now - ends_pressed >= GUARD_QUIET) || since >= WORDS_IN + GUARD_LAST);
    if (ends.going) ends.takes = 0;
}

/* every game frame (aim.c's aim_game_frame) */
void rem3d_pause_frame(Context *ctx) {
    static uint32_t last;
    uint32_t value = 0;
    if (pause.idle <= IDLE) pause.idle++;
    if (ends.idle <= IDLE) ends.idle++;
    int up = pause.idle <= IDLE && hud_unit(ctx, 0x40, SUB_VTABLE) == pause.unit && ours(ctx, mem_read8(ctx, pause.unit + 0x1CD))
        && (unit_shown(ctx, pause.unit) || mem_read8(ctx, pause.unit + 0x1D9) == 3);
    if (up) {
        if (!pause.up || (pause.going == GOING_RESUME && !mem_read8(ctx, pause.unit + 0x1CD))) pause.up = 1, pause.going = pause.row = 0, pause.options = 0, openings++;
        pause_look(ctx);
    } else if (pause.up && pause.going != GOING_RESUME) pause.going = pause.going ? pause.going : GOING_RESUME;
    if (pause.up) {
        int out = pause.going == GOING_RESUME;
        pause.level += out ? -1.0f / FADE : 1.0f / FADE;
        pause.level = pause.level > 1.0f ? 1.0f : pause.level < 0.001f ? 0.0f : pause.level;
        if (pause.going) pause.takes = 0;
        zakuro_menu_input_mark(0);
        rem3d_hub_data(ctx);
        /* what closed it does nothing in play till it's pressed again */
        if (pause.going) zakuro_ignore_held(HID_A | HID_B | HID_START);
        value = pause.shows | pause.focus << 4 | (pause.takes ? TAKES : 0) | pause.going << 8 | (uint32_t)(pause.level * 255.0f) << 12 | openings << 20;
        if ((!up && pause.going != GOING_RESUME) || (out && pause.level == 0.0f)) pause.up = 0;
    }
    int asks = ends.idle <= IDLE && hud_unit(ctx, 0x38, CONTINUE_VTABLE) == ends.unit && ours(ctx, 0) && unit_shown(ctx, ends.unit);
    if (asks) {
        uint64_t now = now_ms();
        if (!ends.up) {
            uint32_t unit = ends.unit;
            memset(&ends, 0, sizeof ends);
            ends.unit = unit, ends.up = 1, ends.shows = SHOWS_TIME_UP, ends_due = 0, ends_pressed = now, openings++;
        }
        ends.age++;
        ends_look(ctx);
        words_look(ctx);
        ends_ready(now);
        if (ends.going) ends.after++;
        if (ends.after <= MARKED_AFTER) {
            zakuro_menu_input_mark(0);
            zakuro_ignore_held(ends.going ? HID_A | HID_B | HID_START : 0);
        }
        if (!ends.after) rem3d_hub_data(ctx);
        rem3d_hud_covered();
        uint32_t dark = ends.age >= BLACK ? 255 : ends.age > DARKENS ? (uint32_t)(ends.age - DARKENS) * 255 / (BLACK - DARKENS) : 0;
        value = ends.shows | ends.focus << 4 | (ends.takes ? TAKES : 0) | ends.going << 8 | (ends_due ? DUE : 0) | dark << 12 | openings << 20;
    } else ends.up = 0;
    if (value != last) zakuro_frontend_set(SLOT_PAUSE, value);
    last = value;
}

/* what the mouse asks, till the game did it: to the row or the answer, then the press */
static void ask_collect(uint32_t shows, int takes, uint32_t value) {
    if (value >> 12 & 15 && (value >> 12 & 15) == shows && takes && value & 0x1FF) {
        ask.to = value & 0xFF, ask.press = value & ASK_PRESS, ask.shows = shows, ask.frames = 0;
    }
    if (ask.shows != shows || !takes || ++ask.frames > ASK_GIVE_UP) ask.to = ask.press = 0;
}

static uint32_t ask_press(void) {
    uint32_t press = ask.press ? PAD_A : 0;
    ask.to = ask.press = 0;
    return press;
}

/* a question's ways: none past its two answers. first: it's on Yes */
static uint32_t answer_ways(uint32_t ways, int first) {
    return ways & (first ? PAD_RIGHT : PAD_LEFT);
}

/* before uPauseSubMerce's update */
static void pause_input(Context *ctx, uint32_t unit) {
    uint32_t step = mem_read8(ctx, unit + 0x1CD), pad = mem_read32(ctx, PAD_PTR);
    pause.unit = unit, pause.idle = 0;
    if (!ours(ctx, step) || !pause.up) return;
    if (pause.options && step == 1) pause.options = 0, mem_write32(ctx, unit + 0x1D0, 2);
    pause_look(ctx);
    if (!pad || pause.shows == SHOWS_OPTIONS || !unit_shown(ctx, unit)) return;
    ask_collect(pause.shows, pause.takes != 0, zakuro_frontend_take(SLOT_PAUSE_ASK));
    uint32_t pressed = mem_read32(ctx, pad + 0x94) & ~PAD_TOUCH, ways = mem_read32(ctx, pad + 0xA0);
    if (pause.shows == SHOWS_LIST) {
        if (ask.to && ask.to <= 4 && ask.to - 1 != pause.focus) {
            /* from the row above it, one step down */
            mem_write32(ctx, unit + 0x1D0, (ask.to + 2) & 3);
            ways = PAD_DOWN;
            if (!ask.press) ask.to = 0;
        } else if (ask.to) ways = 0, pressed |= ask_press();
        /* RESUME goes as B does, at once, w/o its row playing for a third of a second; its own sound */
        pause.chosen = pause.takes && pressed & PAD_A && !ways && !(pressed & (PAD_B | PAD_START)) && mem_read32(ctx, unit + 0x1D0) == 0;
        if (pause.chosen) pressed = PAD_B;
    } else {
        int yes = mem_read32(ctx, unit + 0x1D4) == 0;
        pressed &= ~PAD_START;
        ways = answer_ways(ways, yes);
        if (ask.to && (ask.to == 1) != yes) {
            ways = yes ? PAD_RIGHT : PAD_LEFT;
            if (!ask.press) ask.to = 0;
        } else if (ask.to) ways = 0, pressed |= ask_press();
    }
    mem_write32(ctx, pad + 0x94, pressed);
    mem_write32(ctx, pad + 0xA0, ways);
}

/* menus.c, a game sound: RESUME's, see above */
void rem3d_pause_sound(Context *ctx) {
    if (ctx->r[14] == 0x004B0284u && pause.chosen) ctx->r[1] = 8;
}

static void button_state(Context *ctx, uint32_t button, uint32_t state) { /* 0x130BBC */
    uint32_t was = mem_read32(ctx, button + 0xC);
    if (was == state) return;
    mem_write32(ctx, button + 0x10, was);
    mem_write32(ctx, button + 0xC, state);
}

/* before uGUI_Continue's update */
static void continue_input(Context *ctx, uint32_t unit) {
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    ends.unit = unit, ends.idle = 0;
    if (!pad || !unit_shown(ctx, unit) || !ours(ctx, 0)) return;
    uint32_t value = zakuro_frontend_take(SLOT_PAUSE_ASK);
    uint32_t yes = mem_read32(ctx, unit + 0x1A8), no = mem_read32(ctx, unit + 0x1AC);
    uint32_t pressed = mem_read32(ctx, pad + 0x94), ways = mem_read32(ctx, pad + 0xA0);
    if (value & ASK_ANY || pressed & (PAD_A | PAD_B | PAD_START)) ends_pressed = now_ms();
    if (ends.up && !ends.set && yes && no && mem_read32(ctx, no + 0xC) == 1) {
        ends.set = 1;
        button_state(ctx, yes, 1);
        button_state(ctx, no, 0);
        mem_write8(ctx, unit + 0x17C, 1);
    }
    int takes = ends.up && ends.takes && ends.set, on_yes = yes && mem_read32(ctx, yes + 0xC) == 1;
    ask_collect(ends.shows, takes, value);
    if (!takes) pressed = ways = 0;
    pressed &= CONTINUE_BACK ? PAD_A | PAD_B : PAD_A;
    if (pressed == PAD_B) ask.to = 2, ask.press = ASK_PRESS, ask.shows = ends.shows, ask.frames = 0;
    pressed &= PAD_A;
    ways = answer_ways(ways, on_yes);
    if (ask.to && (ask.to == 1) != on_yes) {
        ways = on_yes ? PAD_RIGHT : PAD_LEFT, pressed = 0;
        if (!ask.press) ask.to = 0;
    } else if (ask.to) ways = 0, pressed |= ask_press();
    /* the game moves and takes an answer in one frame: not the one it wasn't on */
    if (ways) pressed = 0;
    mem_write32(ctx, pad + 0x94, pressed);
    mem_write32(ctx, pad + 0xA0, ways);
}

RECOMP_OVERRIDE(0x004AFEB4) { /* uPauseSubMerce::vf8, its update */
    pause_input(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004AFEB4));
}

RECOMP_OVERRIDE(0x004AF5EC) { /* uGUI_Continue::vf8, its update */
    continue_input(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004AF5EC));
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
void zakuro_state_time(const char *name, uint64_t *at, uint64_t (*now)(void));
#define REMEMBER(what) zakuro_state_memory("pause." #what, &what, sizeof what)
#define REMEMBER_TIME(what) zakuro_state_time("pause." #what, &what, now_ms)
void pause_remember(void) {
    REMEMBER(openings); REMEMBER(pause); REMEMBER(ends); REMEMBER_TIME(ends_due); REMEMBER_TIME(ends_pressed); REMEMBER(ask);
}
