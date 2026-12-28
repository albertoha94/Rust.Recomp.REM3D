/* The instructor's lessons with the port's own words and signs (approved mock 26, screenshots/mock/m7/26_lessons_medal.html;
 * docs/DESIGN-CONTROLS.md "The instructor's lessons").
 *
 * A mission's script gives uGUI_CockpitTutorial, the box at the bottom, its texts through 0x4BA890, by their numbers in
 * MER_MSG; the voice is asked for on its own. The lines of LESSONS name the 3DS's buttons or its touch screen. While
 * one of them is in the box SLOT_HINT tells the launcher which (menus/lessons.rs), and
 *
 * - in an English game the box gets a single sign, "<ICON PAD_A>", in place of the line. The launcher puts the whole line
 *   there as one picture, in the sign's place among the game's draws, so what comes over the box covers it, and
 *   the box, its fades, time and voice stay the game's. The text is only read while it's set (cGUIObjMessage::vf17), with
 *   its length, so a piece of the game's own text will do.
 * - in the others the game's words stay, and the launcher swaps each of the line's signs.
 *
 * The line about the rifle's scope, "Use (A) and (X) with the rifle at the ready position." (mission 3-1), keeps its words in every
 * language: HINT_SCOPE, menus/scope_signs.rs.
 *
 * REM3D_OWN_MENUS=0: the game's own lines, but the scope's.
 * Tests: REM3D_TEST_LINE=<file>, while it has a number (hex) the box, once up, has that line and stays.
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

void zakuro_frontend_set(uint32_t slot, uint32_t value);
int rem3d_own_menus(void); /* menus.c */

#define SLOT_HINT 5        /* to the launcher: the line in the box, HINT_SCOPE or its number | HINT_ENGLISH */
#define HINT_SCOPE 1u
#define HINT_ENGLISH 0x10000u
#define HINT_AFTER_MS 250

#define TUTORIAL_VTABLE 0x0087C100u /* uGUI_CockpitTutorial, the instructor's box and the task at the right */
#define MESSAGES_PTR 0x008B5CA8u    /* +0x9C the archive MER_MSG: +0x78 how many, +0x88 the texts */
#define SCOPE_LINE 0x26Du           /* tutorial_mes_31_06, with A and X; the next has the D-pad's */
#define SURROUNDINGS 0x239u         /* English in the English file only */
#define SIGN_LINE 0x23Au            /* one with SIGN in it */
#define SIGN "<ICON PAD_A>"

static const uint16_t LESSONS[] = {
    0x234, 0x237, 0x238, 0x23A, 0x23C, 0x23D, 0x240, 0x241, 0x242, 0x243, 0x247, 0x248, 0x249, 0x24A, 0x24B, 0x24C, 0x254, 0x294, 0x298,
    0x24D, /* its words are right; in French it has a sign */
};

static uint32_t box, line; /* the instructor's box while it has a line of ours, and SLOT_HINT's value; else 0 */
static uint32_t sign_at;   /* the sign to set in place of the text being set */

static int begins(Context *ctx, uint32_t text, const char *with) {
    for (; *with; with++, text++) {
        if (mem_read8(ctx, text) != (uint8_t)*with) return 0;
    }
    return 1;
}

/* a text of MER_MSG by its number, 0 none */
static uint32_t text_of(Context *ctx, uint32_t number) {
    uint32_t messages = mem_read32(ctx, MESSAGES_PTR), archive = messages ? mem_read32(ctx, messages + 0x9C) : 0;
    return archive && number < mem_read32(ctx, archive + 0x78) ? mem_read32(ctx, mem_read32(ctx, archive + 0x88) + 4 * number) : 0;
}

/* the number of a text of MER_MSG that is a line of ours, as SLOT_HINT has it */
static uint32_t line_of(Context *ctx, uint32_t text) {
    if (!text || !text_of(ctx, 0x298)) return 0;
    if (text == text_of(ctx, SCOPE_LINE) || text == text_of(ctx, SCOPE_LINE + 1)) return HINT_SCOPE;
    if (!rem3d_own_menus()) return 0;
    for (size_t i = 0; i < sizeof LESSONS / sizeof *LESSONS; i++) {
        if (text != text_of(ctx, LESSONS[i])) continue;
        if (!begins(ctx, text_of(ctx, SURROUNDINGS), "When you need")) return LESSONS[i];
        if (LESSONS[i] == 0x24D) return 0;
        uint32_t at = text_of(ctx, SIGN_LINE);
        for (uint32_t end = at + 100; at < end; at++) {
            if (begins(ctx, at, SIGN)) {
                sign_at = at;
                return LESSONS[i] | HINT_ENGLISH;
            }
        }
        return 0;
    }
    return 0;
}

/* REM3D_TEST_LINE's number now, 0 none */
static uint32_t test_line(void) {
    static const char *path;
    static uint64_t read;
    static unsigned number;
    if (!path) path = getenv("REM3D_TEST_LINE") ? getenv("REM3D_TEST_LINE") : "";
    if (*path && now_ms() - read > 100) {
        FILE *file = fopen(path, "r");
        read = now_ms(), number = 0;
        if (file && fscanf(file, "%x", &number) != 1) number = 0;
        if (file) fclose(file);
    }
    return number;
}

/* the instructor's box gets a text, 0 none: r0 uGUI_CockpitTutorial, r1 the text. With +0x194 set it takes none */
RECOMP_OVERRIDE(0x004BA890) {
    uint32_t test = test_line();
    if (test && !ctx->r[1]) RETURN_TO(ctx->r[14]);
    if (test && text_of(ctx, test)) ctx->r[1] = text_of(ctx, test);
    sign_at = 0;
    if (!mem_read8(ctx, ctx->r[0] + 0x194)) {
        line = line_of(ctx, ctx->r[1]);
        box = line ? ctx->r[0] : 0;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004BA890));
}

void rem3d_text_set(uint32_t from, uint32_t length); /* widescreen.c */

/* a message object gets a text: r1 the text, r2 its length */
RECOMP_OVERRIDE(0x00226260) {
    if (sign_at && ctx->r[14] == 0x004BA904u) {
        ctx->r[1] = sign_at;
        ctx->r[2] = sizeof SIGN - 1;
        sign_at = 0;
    }
    rem3d_text_set(ctx->r[14], ctx->r[2]);
    TAIL_CALL(RECOMP_ORIGINAL(0x00226260));
}

/* a GUI unit is drawn (single_screen.c). The slot is cleared a while after the line's last frame, since pictures are
 * still being drawn then; the box's next texts have no signs */
static uint64_t line_seen;
static uint32_t line_shown;
void lessons_unit(Context *ctx, uint32_t unit) {
    uint32_t test = test_line();
    if (test && box && line & HINT_ENGLISH) line = test | HINT_ENGLISH;
    if (box && unit == box && mem_read32(ctx, unit) == TUTORIAL_VTABLE) {
        line_seen = now_ms();
        if (line_shown != line) zakuro_frontend_set(SLOT_HINT, line);
        line_shown = line;
    }
    if (line_shown && now_ms() - line_seen > HINT_AFTER_MS) {
        zakuro_frontend_set(SLOT_HINT, 0);
        line_shown = 0;
    }
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
void zakuro_state_time(const char *name, uint64_t *at, uint64_t (*now)(void));
#define REMEMBER(what) zakuro_state_memory("lessons." #what, &what, sizeof what)
#define REMEMBER_TIME(what) zakuro_state_time("lessons." #what, &what, now_ms)
void lessons_remember(void) {
    REMEMBER(box); REMEMBER(line); REMEMBER(sign_at); REMEMBER_TIME(line_seen); REMEMBER(line_shown);
}
