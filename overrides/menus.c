/* Menus on one screen (PORT_ROADMAP.md, Rules).
 *
 * The player never calls the touch screen up. When the game shows a menu on
 * it, zakuro brings it up by itself over the top screen, dimmed behind it, and
 * puts it away a few frames after the menu stops drawing
 * (zakuro_touch_popup_mark, the launcher's touch_by_game). A menu is any GUI
 * unit that drew objects on the touch screen (widescreen.c tells), except
 * while the mission's own touch-screen HUD (uGUI_CockpitSub) draws: its
 * minimap and skills are on the top screen already (single_screen.c), and the
 * parts drawn with it aren't menus. It keeps drawing under the pause menu
 * (uPauseSubMerce), which comes up all the same. REM3D_TOUCH_LOG=<file> logs
 * which units asked.
 *
 * Save notices: "Data has been loaded." and the like sit on the top screen
 * waiting for A or a touch with nothing saying so. uSaveDataManager::vf8
 * (0x4E88E8) runs them: state +0x13E is 2 while a notice waits (errors and
 * questions have states of their own), the dialog is at +0x144. After
 * NOTICE_MS the notice gets the A press it waits for, on the frames the game
 * reads it: while the dialog's animation (+0x184) is idle. Its closing
 * animation then plays and the manager moves on.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "overrides.h"

#ifdef _WIN32
#include <windows.h>
static uint64_t now_ms(void) { return GetTickCount64(); }
#else
#include <time.h>
static uint64_t now_ms(void) { return (uint64_t)time(NULL) * 1000; }
#endif

/* zakuro, see crates/zakuro/src/lib.rs */
void zakuro_touch_popup_mark(void);
void zakuro_frontend_set(uint32_t slot, uint32_t value);
void zakuro_menu_input_mark(uint32_t flags);
uint32_t zakuro_frontend_take(uint32_t slot);
uint32_t zakuro_frontend_get(uint32_t slot);

static int title_hides_touch(Context *ctx, uint32_t unit);
static int option_hides_touch(Context *ctx, uint32_t unit);
static void option_drawn(Context *ctx, uint32_t unit);
#define TITLE_VTABLE 0x0087B4A4u /* uTitleMerce */
#define OPTION_VTABLE 0x0087BB38u /* uOptionSubMerce, the options */

#define PAUSE_SUB_VTABLE 0x0087B648u   /* uPauseSubMerce, the pause menu's touch screen */
/* the mission's touch-screen HUD: uGUI_CockpitSub, its map and map icons */
static const uint32_t cockpit[] = {0x0087B994u, 0x0087B7ECu, 0x0087B8C0u};
#define COCKPIT_QUIET_MS 250u          /* how long after it last drew menus count again */

static uint64_t cockpit_ms;

static int log_set_up;
static FILE *touch_log;
static uint32_t logged[64];
static int logged_count;

void rem3d_touch_unit_drawn(Context *ctx, uint32_t unit) {
    uint32_t vtable = mem_read32(ctx, unit);
    uint64_t now = now_ms();
    if (title_hides_touch(ctx, unit)) return; /* we draw its menus ourselves */
    if (option_hides_touch(ctx, unit)) return;
    for (size_t i = 0; i < sizeof cockpit / sizeof *cockpit; i++)
        if (vtable == cockpit[i]) {
            cockpit_ms = now;
            return;
        }
    if (vtable != PAUSE_SUB_VTABLE && cockpit_ms && now - cockpit_ms < COCKPIT_QUIET_MS) return;
    zakuro_touch_popup_mark();
    if (!log_set_up) {
        log_set_up = 1;
        const char *path = getenv("REM3D_TOUCH_LOG");
        if (path && *path) touch_log = fopen(path, "w");
    }
    if (touch_log) {
        /* the title once per state */
        uint32_t key = vtable == TITLE_VTABLE ? vtable ^ (uint32_t)mem_read8(ctx, unit + 0x17C) << 24 : vtable;
        for (int i = 0; i < logged_count; i++) if (logged[i] == key) return;
        if (logged_count < 64) logged[logged_count++] = key;
        fprintf(touch_log, "touch screen menu: unit %08X vtable %08X", unit, vtable);
        if (vtable == TITLE_VTABLE) fprintf(touch_log, " state %u", mem_read8(ctx, unit + 0x17C));
        fprintf(touch_log, "\n");
        fflush(touch_log);
    }
}

#define PAD_PTR 0x008BE7D8u      /* -> sPad; +0x94 buttons pressed this frame */
#define PAD_A 0x2000u            /* the game's A, its "decide" (sPad +0xBC) */
#define NOTICE_MS 2000u

static uint64_t notice_since;

/* 0x4D14C8: the dialog's animation is playing */
static int dialog_busy(Context *ctx, uint32_t dialog) {
    uint32_t anim = mem_read32(ctx, dialog + 0x184);
    return anim && mem_read32(ctx, anim + 0xF4) && (mem_read32(ctx, anim + 0x58) & 1);
}

RECOMP_OVERRIDE(0x004E88E8) { /* uSaveDataManager::vf8 */
    uint32_t self = ctx->r[0];
    uint32_t dialog = mem_read32(ctx, self + 0x144);
    if (mem_read8(ctx, self + 0x13E) == 2 && dialog) {
        uint64_t now = now_ms();
        if (!notice_since) notice_since = now;
        uint32_t pad = mem_read32(ctx, PAD_PTR);
        if (now - notice_since >= NOTICE_MS && pad && !dialog_busy(ctx, dialog))
            mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | PAD_A);
    } else {
        notice_since = 0;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004E88E8));
}

/* Our own menus (PORT_ROADMAP.md M7). Every GUI unit drawn passes here.
 * REM3D_MENU_DUMP=<file> logs a menu unit's fields whenever they change, for
 * finding where it keeps its state and cursor.
 *
 * The title, uTitleMerce (vtable 0x87B4A4, 0x1A8 bytes). Its update, vf8
 * 0x4AD8A4, steps through states in the byte at +0x17C:
 *   0-8    logo, warning and the fade in (8 waits for +0x194 bit 3)
 *   10, 11 PRESS START; 11 takes Start or a touch (sPad +0x94 & 0x1000008)
 *   12-14  NEW GAME / CONTINUE: +0x18C entries (1 without a save, else 2,
 *          starting on CONTINUE), +0x184 the cursor; B (0x4000) goes back
 *          to 10, A (0x2008 with Start) to 14, which plays the pick and
 *          moves on: NEW GAME to 15-17 (save data), CONTINUE to 18
 *   18, 19 THE MERCENARIES / OPTIONS / CREDITS: +0x18C is 3 with +0x194
 *          bit 0, else 2 (no CREDITS); +0x188 the entry to come back to; B
 *          goes back to 10; A to 20, 21 (fade into the game, cursor 0) or
 *          22, then 23, 24 (options, another unit, back to 19) or 25, 26
 *          (credits); +0x190 the scene picked
 * Up and down are sPad +0xA0 bits 0x10000000 and 0x40000000 (repeating).
 * The texts are MER_MSG_eng.gmd strings 0x29C-0x2A4 (TITLE_03 PRESS START,
 * TITLE_04/06/07 the list, TITLE_10/11 NEW GAME, CONTINUE); SPECIAL FEATURES
 * (TITLE_05) is never used.
 *
 * While it shows one of those menus, the launcher draws ours in its place
 * (launcher/src/menus.rs) from what we hand it below, the touch screen
 * stays down, and zakuro gives the controller's A and B to the game as its A
 * and B. The game's own logic still runs the menu. REM3D_OWN_MENUS=0 brings
 * the game's back.
 *
 * The mouse: the launcher hit-tests our rows and leaves requests in two
 * slots (zakuro_frontend_take empties them): a row to move to (hover) and a
 * press (left click on a row, A or on PRESS START Start; right click, B).
 * title_mouse turns them into the game's own pad bits in sPad just before
 * vf8 reads them: up / down (+0xA0, one a frame, the shorter way round) until
 * +0x184 is the row, then the press (+0x94). So the game moves its cursor
 * itself, w/ its move sound (0xD) and its wrap, the same as the controller;
 * +0x188 isn't involved (only set entering 19). Writing +0x184 directly
 * would work too (the game's own touch handling does that) but skips the
 * sound. A press stays asked for until the state changes (the game ignores
 * input while its animations play), at most MOUSE_GIVE_UP frames.
 *
 * B on PRESS START and NEW GAME / CONTINUE asks "Quit game?" (the user,
 * 2026-12-09, mock 6_quit qa): title_quit takes the B out of sPad +0x94
 * before the game sees it (on NEW GAME it would go back to PRESS START) and
 * has the launcher open its dialog (SLOT_QUIT_ASK). While the launcher says
 * the dialog is open (SLOT_DIALOG_OPEN) the title sees no presses at all
 * (+0x94 and +0xA0 cleared before vf8 reads them), so it stays where it was;
 * the launcher reads the presses from zakuro and quits on Yes. On the list B
 * still goes back.
 *
 * The attract movie: 600 frames (+0x180, counted up in state 11) on PRESS
 * START set +0x194 bit 1 and the title movie plays, back to PRESS START after
 * it (about 20 s and 40 s at the title, seen in a run). While the dialog is
 * open the count is held at ATTRACT_HOLD so the movie can't start under it;
 * a B while the movie plays (bit 1) doesn't ask.
 *
 * The dialog's sounds are the title's own: vf8 plays them w/ 0x5AC1D8
 * (*0x8D58AC, id, the title), 0xD moving the cursor, 0xE choosing, 0xC
 * going back. The launcher leaves which in SLOT_DIALOG_SOUND (bits) and
 * title_sounds plays them, calling the game's function before vf8 runs. */

/* zakuro_frontend_set slots, read by the launcher */
enum { SLOT_TITLE_SHOWN, SLOT_TITLE_VIEW, SLOT_TITLE_CURSOR, SLOT_TITLE_ENTRIES };
/* the launcher's requests: view << 16 | press << 8 | row + 1 (0 none) */
enum { SLOT_MOUSE_ROW = 8, SLOT_MOUSE_PRESS = 9 };
/* B asked to quit (bumped), and the launcher's quit dialog is open (nonzero) */
enum { SLOT_QUIT_ASK = 4, SLOT_DIALOG_OPEN = 10 };
enum { SLOT_DIALOG_SOUND = 11 };
enum { DIALOG_MOVE = 1, DIALOG_DECIDE = 2, DIALOG_CANCEL = 4 };
#define SOUND_PTR 0x008D58ACu  /* -> what the title plays its menu sounds through */
#define PLAY_SOUND 0x005AC1D8u /* (that, sound id, owner) */
#define ATTRACT_HOLD 300.0f /* frames of PRESS START's 600 before the attract movie */
enum { MOUSE_NONE, MOUSE_CHOOSE, MOUSE_BACK, MOUSE_START };
enum { VIEW_NONE, VIEW_PRESS_START, VIEW_NEW_GAME, VIEW_LIST };
#define MENU_A_STARTS 1u /* zakuro_menu_input_mark: A also presses Start */

static int own_menus = -1;
static uint32_t title_frames;
/* the options unit drew since the title asked for it (title states 23, 24) */
static int options_seen;

/* which of the title's menus shows, VIEW_NONE in between */
static uint32_t title_view(Context *ctx, uint32_t unit) {
    switch (mem_read8(ctx, unit + 0x17C)) {
    case 10: case 11: return VIEW_PRESS_START;
    case 12: case 13: case 14: return VIEW_NEW_GAME;
    case 18: case 19: return VIEW_LIST;
    case 22: return mem_read32(ctx, unit + 0x184) ? VIEW_LIST : VIEW_NONE; /* options, credits */
    default: return VIEW_NONE;
    }
}

/* the unit is the title, showing a menu we draw ourselves */
static int title_menu(Context *ctx, uint32_t unit) {
    if (own_menus < 0) {
        const char *v = getenv("REM3D_OWN_MENUS");
        own_menus = !(v && strcmp(v, "0") == 0);
    }
    return own_menus && mem_read32(ctx, unit) == TITLE_VTABLE && title_view(ctx, unit) != VIEW_NONE;
}

/* the title's touch screen stays down from its fade in (state 8) on: its menus
 * are ours, the rest is backdrop; other units' popups (save data, options)
 * still come up */
static int title_hides_touch(Context *ctx, uint32_t unit) {
    return title_menu(ctx, unit) || (own_menus && mem_read32(ctx, unit) == TITLE_VTABLE && mem_read8(ctx, unit + 0x17C) >= 8);
}

/* the title's states that play a pick before the next screen (14 after NEW GAME /
 * CONTINUE, 22 into the options or the credits, a third of a second each): the
 * launcher fades the menu out over them, so its fades follow the game's */
static int title_leaving(uint8_t state) { return state == 14 || state == 22; }

static void title_drawn(Context *ctx, uint32_t unit) {
    if (mem_read32(ctx, unit) != TITLE_VTABLE) return;
    uint8_t state = mem_read8(ctx, unit + 0x17C);
    if (state != 23 && state != 24) options_seen = 0;
    if ((state == 23 || state == 24) && !options_seen && own_menus > 0 && mem_read32(ctx, unit + 0x184) == 1) {
        /* on its way to the options (about a third of a second before they draw): the list
         * holds, still leaving, so the launcher crossfades it w/ the options, w/o a gap */
        zakuro_frontend_set(SLOT_TITLE_VIEW, VIEW_LIST | 1u << 8);
        zakuro_frontend_set(SLOT_TITLE_SHOWN, ++title_frames);
        return;
    }
    if (!title_menu(ctx, unit)) {
        /* none of its menus (the game, the save data, the options): said at once, so the
         * launcher fades the last one out now, not once the slots went stale */
        if (own_menus) {
            zakuro_frontend_set(SLOT_TITLE_VIEW, VIEW_NONE);
            zakuro_frontend_set(SLOT_TITLE_SHOWN, ++title_frames);
        }
        return;
    }
    uint32_t view = title_view(ctx, unit);
    /* the view, and bit 8 while the game leaves it */
    zakuro_frontend_set(SLOT_TITLE_VIEW, view | (uint32_t)title_leaving(mem_read8(ctx, unit + 0x17C)) << 8);
    zakuro_frontend_set(SLOT_TITLE_CURSOR, mem_read32(ctx, unit + 0x184));
    zakuro_frontend_set(SLOT_TITLE_ENTRIES, view == VIEW_PRESS_START ? 1 : mem_read32(ctx, unit + 0x18C));
    zakuro_frontend_set(SLOT_TITLE_SHOWN, ++title_frames);
    zakuro_menu_input_mark(view == VIEW_PRESS_START ? MENU_A_STARTS : 0);
}
/* REM3D_MENU_DUMP=<file>: the fields of the menus we mirror, each time they change */
static const struct { uint32_t vtable, from, to; } dumps[] = {
    {TITLE_VTABLE, 0x150u, 0x1F0u},
    {OPTION_VTABLE, 0x100u, 0x2D8u},
};
#define DUMP_MAX 0x2D8u

static int dump_set_up;
static FILE *dump_log;
static uint8_t dumped[sizeof dumps / sizeof *dumps][DUMP_MAX];
static uint64_t dump_start;

static void menu_dump(Context *ctx, uint32_t unit) {
    uint32_t vtable = mem_read32(ctx, unit);
    for (size_t d = 0; d < sizeof dumps / sizeof *dumps; d++) {
        if (dumps[d].vtable != vtable) continue;
        uint32_t from = dumps[d].from, size = dumps[d].to - from;
        uint8_t now[DUMP_MAX];
        int changed = 0;
        for (uint32_t i = 0; i < size; i++) {
            now[i] = mem_read8(ctx, unit + from + i);
            if (now[i] != dumped[d][i]) changed = 1;
        }
        if (!changed) return;
        fprintf(dump_log, "%7.2f %08X", (now_ms() - dump_start) / 1000.0, unit);
        for (uint32_t i = 0; i < size; i += 4) {
            uint32_t v = now[i] | now[i + 1] << 8 | now[i + 2] << 16 | (uint32_t)now[i + 3] << 24;
            uint8_t *o = dumped[d] + i;
            uint32_t w = o[0] | o[1] << 8 | o[2] << 16 | (uint32_t)o[3] << 24;
            if (v != w) fprintf(dump_log, " +%X=%08X", from + i, v);
        }
        fprintf(dump_log, "\n");
        fflush(dump_log);
        memcpy(dumped[d], now, size);
        return;
    }
}

void rem3d_menu_unit_drawn(Context *ctx, uint32_t unit) {
    if (!dump_set_up) {
        dump_set_up = 1;
        const char *path = getenv("REM3D_MENU_DUMP");
        if (path && *path) dump_log = fopen(path, "w");
        dump_start = now_ms();
    }
    title_drawn(ctx, unit);
    option_drawn(ctx, unit);
    if (dump_log) menu_dump(ctx, unit);
}

/* the mouse's requests on the title (see above) */
#define PAD_B 0x4000u               /* sPad +0x94 */
#define PAD_START 0x8u              /* sPad +0x94 */
#define PAD_UP_REPEAT 0x10000000u   /* sPad +0xA0 */
#define PAD_DOWN_REPEAT 0x40000000u /* sPad +0xA0 */
#define MOUSE_GIVE_UP 90u           /* frames a request waits for the game */

static struct {
    uint32_t view;     /* the menu it's for, VIEW_NONE for no request */
    int32_t row;       /* the row to move to, -1 none */
    uint32_t press;    /* MOUSE_*, once on the row */
    uint32_t press_in; /* the state the press went in, 0 not yet */
    uint32_t frames;
} mouse;

static void mouse_clear(void) {
    memset(&mouse, 0, sizeof mouse);
    mouse.row = -1;
}

/* takes a request left by the launcher, if it's for the menu up now */
static void mouse_request(uint32_t value, uint32_t view, int press) {
    if (!value || value >> 16 != view) return;
    if (!press && mouse.press) return; /* a click waiting wins over hovering */
    mouse.view = view;
    mouse.row = (int32_t)(value & 0xFF) - 1;
    mouse.press = press ? (value >> 8) & 0xFF : MOUSE_NONE;
    mouse.press_in = 0;
    mouse.frames = 0;
}

static void title_mouse(Context *ctx, uint32_t unit) {
    uint32_t row = zakuro_frontend_take(SLOT_MOUSE_ROW);
    uint32_t press = zakuro_frontend_take(SLOT_MOUSE_PRESS);
    if (!title_menu(ctx, unit)) {
        mouse_clear();
        return;
    }
    uint32_t view = title_view(ctx, unit);
    uint8_t state = mem_read8(ctx, unit + 0x17C);
    mouse_request(row, view, 0);
    mouse_request(press, view, 1);
    if (mouse.view != view || ++mouse.frames > MOUSE_GIVE_UP) {
        mouse_clear();
        return;
    }
    if (mouse.press_in) {
        /* the press went in: done once the game moved on, else again */
        if (state != mouse.press_in) {
            mouse_clear();
            return;
        }
        mouse.press_in = 0;
    }
    /* the states that read the pad: 11 PRESS START, 13 NEW GAME, 19 the list */
    if (state != 11 && state != 13 && state != 19) return;
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (!pad) return;
    uint32_t cursor = mem_read32(ctx, unit + 0x184);
    uint32_t entries = mem_read32(ctx, unit + 0x18C);
    if (view != VIEW_PRESS_START && mouse.row >= 0 && (uint32_t)mouse.row < entries && cursor != (uint32_t)mouse.row) {
        uint32_t down = ((uint32_t)mouse.row + entries - cursor % entries) % entries;
        uint32_t bit = down <= entries - down ? PAD_DOWN_REPEAT : PAD_UP_REPEAT;
        mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | bit);
        return;
    }
    uint32_t bit = mouse.press == MOUSE_CHOOSE ? PAD_A : mouse.press == MOUSE_BACK ? PAD_B : mouse.press == MOUSE_START ? PAD_START : 0;
    if (!bit) {
        mouse_clear(); /* on the row, nothing to press */
        return;
    }
    mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | bit);
    mouse.press_in = state;
}

/* B on PRESS START (states 10, 11) or NEW GAME / CONTINUE (12, 13) quits;
 * only once the title was in those states the call before too, so the B that
 * took the list back to PRESS START (19 -> 10) can't also quit should the
 * update run again before sPad's next update */
static int quit_state(uint8_t state) { return state >= 10 && state <= 13; }
static uint8_t quit_last_state;

static void title_quit(Context *ctx, uint32_t unit) {
    uint8_t state = mem_read8(ctx, unit + 0x17C);
    int was = quit_state(quit_last_state);
    quit_last_state = state;
    if (!title_menu(ctx, unit) || !quit_state(state) || !was) return;
    if (mem_read32(ctx, unit + 0x194) & 2) return; /* the attract movie plays */
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (!pad) return;
    uint32_t pressed = mem_read32(ctx, pad + 0x94);
    if (!(pressed & PAD_B)) return;
    mem_write32(ctx, pad + 0x94, pressed & ~PAD_B);
    static uint32_t asks;
    zakuro_frontend_set(SLOT_QUIT_ASK, ++asks);
}

/* the launcher's dialog is open: the title sees no presses */
static int title_silenced(Context *ctx, uint32_t unit) {
    if (!zakuro_frontend_get(SLOT_DIALOG_OPEN) || !title_menu(ctx, unit)) return 0;
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (pad) {
        mem_write32(ctx, pad + 0x94, 0);
        mem_write32(ctx, pad + 0xA0, 0);
    }
    /* the attract movie waits: hold PRESS START's frame count under 600 */
    if (mem_read8(ctx, unit + 0x17C) == 11) {
        uint32_t bits = mem_read32(ctx, unit + 0x180);
        float frames;
        memcpy(&frames, &bits, sizeof frames);
        if (frames > ATTRACT_HOLD) {
            frames = ATTRACT_HOLD;
            memcpy(&bits, &frames, sizeof bits);
            mem_write32(ctx, unit + 0x180, bits);
        }
    }
    /* requests left from before it opened aren't for after it */
    zakuro_frontend_take(SLOT_MOUSE_ROW);
    zakuro_frontend_take(SLOT_MOUSE_PRESS);
    mouse_clear();
    quit_last_state = mem_read8(ctx, unit + 0x17C);
    return 1;
}

/* A call into the game from here comes back at its link, 0x4AD8A4, vf8's
 * own start, so when the host stops the game mid-call (its budget ran out,
 * an svc) and later carries on, the sound function's return lands in this
 * override again: sound_call keeps vf8's registers for that. */
static struct {
    int active;
    uint32_t r[4], r12, lr, thumb;
} sound_call;

static void sound_call_back(Context *ctx) {
    for (int i = 0; i < 4; i++) ctx->r[i] = sound_call.r[i];
    ctx->r[12] = sound_call.r12;
    ctx->r[14] = sound_call.lr;
    ctx->r[15] = 0x004AD8A4u;
    ctx->thumb = sound_call.thumb;
    sound_call.active = 0;
}

/* plays one of the title's sounds, as vf8 does, w/ vf8's registers as they
 * were after; RECOMP_STOPPED when the host took over meanwhile */
static uint32_t title_sound(Context *ctx, uint32_t unit, uint32_t id) {
    for (int i = 0; i < 4; i++) sound_call.r[i] = ctx->r[i];
    sound_call.r12 = ctx->r[12];
    sound_call.lr = ctx->r[14];
    sound_call.thumb = ctx->thumb;
    sound_call.active = 1;
    ctx->r[0] = mem_read32(ctx, SOUND_PTR);
    ctx->r[1] = id;
    ctx->r[2] = unit;
    ctx->r[14] = 0x004AD8A4u;
    ctx->r[15] = PLAY_SOUND;
    ctx->thumb = 0;
    uint32_t back = recomp_call(ctx);
    if (dump_log) {
        fprintf(dump_log, "%7.2f sound %X, back to %08X\n", (now_ms() - dump_start) / 1000.0, id, back);
        fflush(dump_log);
    }
    if (back == RECOMP_STOPPED) return RECOMP_STOPPED;
    sound_call_back(ctx);
    return 0;
}

/* one of the sounds the launcher's dialog asked for, the rest next time */
static uint32_t title_sounds(Context *ctx, uint32_t unit) {
    uint32_t asked = zakuro_frontend_take(SLOT_DIALOG_SOUND);
    if (!asked) return 0;
    if (!mem_read32(ctx, SOUND_PTR)) return 0;
    static const uint32_t ids[][2] = {{DIALOG_MOVE, 0xD}, {DIALOG_DECIDE, 0xE}, {DIALOG_CANCEL, 0xC}};
    for (size_t i = 0; i < sizeof ids / sizeof *ids; i++) {
        if (!(asked & ids[i][0])) continue;
        uint32_t rest = asked & ~ids[i][0];
        if (rest) zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | rest);
        return title_sound(ctx, unit, ids[i][1]);
    }
    return 0;
}

RECOMP_OVERRIDE(0x004AD8A4) { /* uTitleMerce::vf8, its update */
    if (sound_call.active) {
        /* a sound's call the host carried on came back: vf8 as it was */
        if (dump_log) {
            fprintf(dump_log, "%7.2f a sound came back after the host took over\n", (now_ms() - dump_start) / 1000.0);
            fflush(dump_log);
        }
        sound_call_back(ctx);
    } else if (title_menu(ctx, ctx->r[0]) && title_sounds(ctx, ctx->r[0]) == RECOMP_STOPPED) {
        return RECOMP_STOPPED;
    }
    if (!title_silenced(ctx, ctx->r[0])) {
        title_mouse(ctx, ctx->r[0]);
        title_quit(ctx, ctx->r[0]);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004AD8A4));
}

/* The options, uOptionSubMerce (vtable 0x87BB38, 0x2D8 bytes; the title
 * makes it in states 22-24 for its OPTIONS entry). Its update, vf8 0x4B3A1C,
 * steps through states in the byte at +0x2B5 (+0x2B4 is 1 once set up):
 *   1, 2   the list: CONTROL / GAME / AUDIO SETTINGS, DEFAULT; cursor +0x2B8
 *          (B sets it 4 and leaves: 0x10, then 0, the title takes over)
 *   3      leaving the list for a page
 *   4-6    CONTROL SETTINGS (5 waits for input, 6 back to 1)
 *   7-9    GAME SETTINGS, A-C AUDIO SETTINGS
 *   D-F    the DEFAULT dialog over the list, +0x2BC its focus (0 Yes, 1 No)
 * A page's row cursor is +0x2BC. Its values are in the cOptionMerceParameter
 * at +0x2C0: +0x2C4 aiming type (1 FPS VIEW, 0 TPS VIEW), +0x2C5 aiming
 * controls (0-3), +0x2C6 aiming speed (0-4, 2 DEFAULT), +0x2C7 control type
 * (0-3, A-D), +0x2C8 auto save (1 ON, 0 OFF), +0x2C9 colour (0-3), +0x2CC BGM
 * and +0x2D0 SFX volume (words, 0-20). +0x2D4 is 1 while CONTROL's Details
 * shows (the game's X, sPad +0x94 0x1000, toggles it; B closes it).
 * Input: +0x94 pressed (A 0x2000, B 0x4000, X 0x1000), +0xA0 repeating (up
 * 0x10000000, down 0x40000000, right 0x20000000, left 0x80000000: the values
 * step and wrap); the volumes read +0x8C (held, same bits) and step while
 * the arrow's animation isn't playing, 0-20 w/o wrapping. The game plays
 * its sounds itself (5 move, 3 back, 0x2E an SFX step) and keeps the values.
 *
 * Ours (launcher/src/options.rs) draws it from what option_drawn hands over;
 * the touch screen stays down. The mouse's requests come as presses, the same
 * way as the title's: a row to move to, a press (A, B, X, left, right), a
 * volume to set. option_mouse turns them into the bits above before vf8 reads
 * them, a press until something it shows changed (at most MOUSE_GIVE_UP
 * frames). A volume more than a step away is written one step short and the
 * last step pressed, so the game applies it and plays its sound once. */
enum {
    SLOT_OPT_SHOWN = 12, SLOT_OPT_STATE, SLOT_OPT_CURSOR, SLOT_OPT_VALUES, SLOT_OPT_VALUES2,
    /* the launcher's requests: page << 16 | row + 1; page << 16 | press << 8 | row + 1;
     * 1 << 16 | row << 8 | volume */
    SLOT_OPT_ROW, SLOT_OPT_PRESS, SLOT_OPT_VOLUME,
};
enum { OPT_NONE, OPT_A, OPT_B, OPT_X, OPT_LEFT, OPT_RIGHT };
enum { PAGE_NONE, PAGE_LIST, PAGE_CONTROL, PAGE_GAME, PAGE_AUDIO, PAGE_DIALOG };
#define PAD_X 0x1000u
#define PAD_RIGHT_REPEAT 0x20000000u
#define PAD_LEFT_REPEAT 0x80000000u

static uint32_t option_frames;

static int own_menus_on(void) {
    if (own_menus < 0) {
        const char *v = getenv("REM3D_OWN_MENUS");
        own_menus = !(v && strcmp(v, "0") == 0);
    }
    return own_menus;
}

static int option_hides_touch(Context *ctx, uint32_t unit) {
    return own_menus_on() && mem_read32(ctx, unit) == OPTION_VTABLE;
}

static uint32_t option_page(uint8_t state) {
    switch (state) {
    case 1: case 2: case 3: case 0x10: return PAGE_LIST;
    case 4: case 5: case 6: return PAGE_CONTROL;
    case 7: case 8: case 9: return PAGE_GAME;
    case 0xA: case 0xB: case 0xC: return PAGE_AUDIO;
    case 0xD: case 0xE: case 0xF: return PAGE_DIALOG;
    default: return PAGE_NONE;
    }
}

/* the states that take input */
static int option_idle(uint8_t state) {
    return state == 2 || state == 5 || state == 8 || state == 0xB || state == 0xE;
}

/* what the launcher draws, and what a press is waited out on */
static uint32_t option_state(Context *ctx, uint32_t unit) {
    uint8_t state = mem_read8(ctx, unit + 0x2B5);
    return state | (uint32_t)option_idle(state) << 8 | (uint32_t)(mem_read8(ctx, unit + 0x2D4) & 1) << 9
        | option_page(state) << 16;
}
static uint32_t option_cursor(Context *ctx, uint32_t unit) {
    return (mem_read32(ctx, unit + 0x2B8) & 0xFF) | (mem_read32(ctx, unit + 0x2BC) & 0xFF) << 8;
}
static uint32_t option_values2(Context *ctx, uint32_t unit) {
    return mem_read8(ctx, unit + 0x2C8) | (uint32_t)mem_read8(ctx, unit + 0x2C9) << 8
        | (mem_read32(ctx, unit + 0x2CC) & 0xFF) << 16 | (mem_read32(ctx, unit + 0x2D0) & 0xFF) << 24;
}

static void option_drawn(Context *ctx, uint32_t unit) {
    if (!option_hides_touch(ctx, unit) || !(mem_read8(ctx, unit + 0x2B4) & 1)) return;
    zakuro_frontend_set(SLOT_OPT_STATE, option_state(ctx, unit));
    zakuro_frontend_set(SLOT_OPT_CURSOR, option_cursor(ctx, unit));
    zakuro_frontend_set(SLOT_OPT_VALUES, mem_read32(ctx, unit + 0x2C4));
    zakuro_frontend_set(SLOT_OPT_VALUES2, option_values2(ctx, unit));
    zakuro_frontend_set(SLOT_OPT_SHOWN, ++option_frames);
    options_seen = 1;
    zakuro_menu_input_mark(0);
}

/* the mouse's requests on the options (see above) */
static struct {
    uint32_t page, row, press;
    int volume; /* -1 none */
    uint32_t volume_row;
    uint32_t frames;
    int pressing;     /* on the row, pressing until what it shows changes */
    uint32_t seen[4]; /* what the press is waited out on */
} option_ask = {.volume = -1};

static void option_seen(Context *ctx, uint32_t unit, uint32_t seen[4]) {
    seen[0] = option_state(ctx, unit);
    seen[1] = option_cursor(ctx, unit);
    seen[2] = mem_read32(ctx, unit + 0x2C4);
    seen[3] = option_values2(ctx, unit);
}

static void option_mouse(Context *ctx, uint32_t unit) {
    uint32_t row_ask = zakuro_frontend_take(SLOT_OPT_ROW);
    uint32_t press_ask = zakuro_frontend_take(SLOT_OPT_PRESS);
    uint32_t volume_ask = zakuro_frontend_take(SLOT_OPT_VOLUME);
    if (row_ask) {
        option_ask.page = row_ask >> 16, option_ask.row = row_ask & 0xFF, option_ask.press = OPT_NONE;
        option_ask.frames = 0;
        option_ask.pressing = 0;
    }
    if (press_ask) {
        option_ask.page = press_ask >> 16, option_ask.row = press_ask & 0xFF;
        option_ask.press = press_ask >> 8 & 0xFF;
        option_ask.frames = 0;
        option_ask.pressing = 0;
    }
    if (volume_ask) {
        option_ask.volume_row = volume_ask >> 8 & 0xFF;
        option_ask.volume = (int)(volume_ask & 0xFF);
        option_ask.frames = 0;
    }
    if (!option_ask.page && option_ask.volume < 0) return;
    if (++option_ask.frames > MOUSE_GIVE_UP) {
        option_ask.page = 0, option_ask.volume = -1;
        return;
    }
    uint8_t state = mem_read8(ctx, unit + 0x2B5);
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (!pad || !option_idle(state)) return; /* animations: the game takes no input */
    uint32_t page = option_page(state);
    uint32_t cursor_at = page == PAGE_LIST ? 0x2B8u : 0x2BCu;
    uint32_t cursor = mem_read32(ctx, unit + cursor_at);
    /* the volume: on its row first */
    if (option_ask.volume >= 0) {
        if (page != PAGE_AUDIO) { option_ask.volume = -1; return; }
        if (cursor != option_ask.volume_row) {
            uint32_t bit = option_ask.volume_row < cursor ? PAD_UP_REPEAT : PAD_DOWN_REPEAT;
            mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | bit);
            return;
        }
        uint32_t at = unit + (option_ask.volume_row ? 0x2D0u : 0x2CCu);
        int now = (int)mem_read32(ctx, at), want = option_ask.volume;
        if (now == want) { option_ask.volume = -1; return; }
        int step = want > now ? 1 : -1;
        if (want - now > 1 || now - want > 1) mem_write32(ctx, at, (uint32_t)(want - step));
        mem_write32(ctx, pad + 0x8C, mem_read32(ctx, pad + 0x8C) | (step > 0 ? PAD_RIGHT_REPEAT : PAD_LEFT_REPEAT));
        return;
    }
    if (option_ask.page != page) { /* the menu moved on */
        option_ask.page = 0;
        return;
    }
    /* the row (the dialog's buttons are its rows: left / right move between them) */
    if (option_ask.row && cursor != option_ask.row - 1) {
        uint32_t bit;
        if (page == PAGE_DIALOG) bit = PAD_RIGHT_REPEAT;
        else bit = option_ask.row - 1 < cursor ? PAD_UP_REPEAT : PAD_DOWN_REPEAT;
        mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | bit);
        return;
    }
    if (!option_ask.press) {
        option_ask.page = 0;
        return;
    }
    uint32_t seen[4];
    option_seen(ctx, unit, seen);
    if (!option_ask.pressing) {
        option_ask.pressing = 1;
        memcpy(option_ask.seen, seen, sizeof seen);
    } else if (memcmp(seen, option_ask.seen, sizeof seen) != 0) { /* it took */
        option_ask.page = 0;
        return;
    }
    switch (option_ask.press) {
    case OPT_A: mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | PAD_A); break;
    case OPT_B: mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | PAD_B); break;
    case OPT_X: mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | PAD_X); break;
    case OPT_LEFT: case OPT_RIGHT: {
        uint32_t bit = option_ask.press == OPT_LEFT ? PAD_LEFT_REPEAT : PAD_RIGHT_REPEAT;
        uint32_t field = page == PAGE_AUDIO ? 0x8Cu : 0xA0u;
        mem_write32(ctx, pad + field, mem_read32(ctx, pad + field) | bit);
        break;
    }
    default: option_ask.page = 0; break;
    }
}

RECOMP_OVERRIDE(0x004B3A1C) { /* uOptionSubMerce::vf8, its update */
    if (option_hides_touch(ctx, ctx->r[0])) option_mouse(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004B3A1C));
}

/* the game's sounds (that, id, owner): logged while REM3D_MENU_DUMP logs, so a
 * test run shows which played and from where (lr). Ids seen in the menus: title
 * 0xD move, 0xE decide, 0xC back; options 5 move, 8 decide, 3 back, 0x2E an
 * SFX volume step (BGM steps play none, whatever the input). A call can log
 * twice in one frame (seen once, unexplained; probably the host resuming it at
 * its first block, which comes thru here again). */
RECOMP_OVERRIDE(0x005AC1D8) {
    if (dump_log) {
        fprintf(dump_log, "%7.2f game sound %X owner %08X from %08X\n", (now_ms() - dump_start) / 1000.0, ctx->r[1], ctx->r[2], ctx->r[14]);
        fflush(dump_log);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x005AC1D8));
}
