/* The loading screen and the save's messages are ours (approved mock 21 B; docs/DESIGN-LOADING.md),
 * drawn by launcher/src/menus/hub/loading.rs and hub/saves.rs from what is handed over here. The
 * game loads, saves, asks and tries again as it always did: this only looks, leaves its two
 * windows undrawn (rem3d_unit_hidden), and presses its own buttons for the player.
 *
 * Loading: one uGUI_NowLoading (vtable 0x87BA68, at +0x18 of *0x8D582C) for the whole game, on both
 * screens. 0x4B374C turns it on and 0x4B3674 off: bit 0x800 of its +4, which is read each game frame.
 * What turns it on tells what is loaded: the hub (aMerceMain::vf6, 0x4D7140) or a mission (a stage's
 * start 0x4D92FC, sMission's starts and restarts 0x5DDBD8 and 0x5DE4C4). sMission +0x18 and the
 * character are set in both, so they can't tell. The end is counted in game frames, so a hitch
 * doesn't end it; the game isn't told of any of it, so it loads no longer.
 *
 * Save messages: uSaveDataManager (vf8 0x4E88E8, menus.c) with its window, uGUI_Save (vtable
 * 0x87DE2C), at +0x144. Its +0x13E: 1 working, 2 a notice, 3 "Overwrite save data?", 4 "Are you
 * sure you want to continue without saving?", 5 failed, 6 corrupted and its question, 7 done. The
 * window: +0x175 1 a message, 2 a question, +0x178 the message (0x162 + the number of save_txt_),
 * +0x17C 1 on Yes, 0 on No, where questions start; its animation +0x188 -> +0xC is 2 or 0xC while
 * it closes. NEW GAME over a save asks with uGUI_CutIn instead (title state 0x10, message 0x2A5).
 *
 * - A notice goes by itself 1 s after it can be read (NOTICE_READ), or on A. Failures only on A,
 *   and then the game tries again as before (AUTO SAVE on) or asks (off).
 * - An auto save that fails is tried again by itself first, for RETRY_MS, still "Saving...": a virus
 *   scanner, a backup or another program held the file (the user: "auto save should not fail").
 *   Only then does it say so.
 * - A press made while a message still opens waits till the game takes it; it is only for that
 *   message, so none answers the next one too.
 * - B on a question is No. No never overwrites or deletes: "Overwrite?" goes to "Are you sure?",
 *   that one back to "Overwrite?", the delete question back to "corrupted", NEW GAME's to the title.
 * - A message or a kind of window that isn't known here stays the game's own, in the touch popup,
 *   and is told once on stderr.
 *
 * REM3D_LOAD_LOG=<file> logs each change of both, with the game frame. */
#include <stdio.h>
#include <stdlib.h>

#include "overrides.h"

void zakuro_frontend_set(uint32_t slot, uint32_t value);
uint32_t zakuro_frontend_take(uint32_t slot);
void zakuro_menu_input_mark(uint32_t flags);

/* menus.c */
int rem3d_own_menus(void);
void rem3d_hub_data(Context *ctx);
int rem3d_save_over(Context *ctx);                          /* a screen is under the messages, not black */
int rem3d_person_saves(Context *ctx, uint32_t manager);     /* CHARACTER SELECT's own save */
uint32_t rem3d_title_asks(Context *ctx);                    /* NEW GAME's question, its box */
void rem3d_hud_covered(void);                               /* single_screen.c */
int rem3d_results_hidden(Context *ctx, uint32_t unit, uint32_t vtable); /* results.c */
int rem3d_pause_hidden(Context *ctx, uint32_t unit, uint32_t vtable);   /* pause.c */

#define PAD_PTR 0x008BE7D8u
#define PAD_A 0x2000u
#define PAD_B 0x4000u
#define PAD_LEFT_REPEAT 0x80000000u
#define PAD_WAYS 0xA0000000u /* left and right */

enum {
    SLOT_LOAD = 96,     /* LOAD_* | how many there were << 8 */
    SLOT_SAVE = 97,     /* the message | SAVE_*, 0 none */
    SLOT_SAVE_ASK = 98, /* the launcher's: 1 to No, 2 to Yes (0 where nothing is asked) | 1 << 8 it's pressed */
};
#define SLOT_HUB_NOTICE_CLOSE 44 /* menus.c */
enum { LOAD_NONE, LOAD_HUB, LOAD_MISSION };
enum {
    SAVE_ASKS = 1 << 16, SAVE_YES = 1 << 17,
    SAVE_WORKING = 1 << 18, /* it goes by itself, no press does anything */
    SAVE_GOING = 1 << 19,   /* answered: it takes nothing more */
    SAVE_MORE = 1 << 20,    /* another message follows it */
    SAVE_OVER = 1 << 21,
};

#define LOADING_PTR 0x008D582Cu
#define LOADING_VTABLE 0x0087BA68u
#define LOADING_DRAWN 0x800u
#define LOADING_END 2 /* game frames without it: done */
#define SAVE_VTABLE 0x0087DE2Cu
#define CUTIN_VTABLE 0x0087C204u
#define NEW_GAME_ASKS 0x2A5u
#define SAVE_QUIET 3 /* game frames without an update: gone */
#define ASK_GIVE_UP 90u

static uint32_t frame;

static FILE *load_log(void) {
    static int set_up;
    static FILE *log;
    if (!set_up) {
        set_up = 1;
        const char *path = getenv("REM3D_LOAD_LOG");
        if (path && *path) log = fopen(path, "w");
    }
    return log;
}

static void told(const char *what, uint32_t a, uint32_t b) {
    FILE *log = load_log();
    if (!log) return;
    fprintf(log, "%7u %s %X %X\n", frame, what, a, b);
    fflush(log);
}

static int load_kind = LOAD_HUB;

RECOMP_OVERRIDE(0x004B374C) { /* the loading screen on */
    load_kind = ctx->r[14] == 0x004D7144u ? LOAD_HUB : LOAD_MISSION;
    told("load from", ctx->r[14], (uint32_t)load_kind);
    TAIL_CALL(RECOMP_ORIGINAL(0x004B374C));
}

static int up;

/* focus_pause.c */
int rem3d_mission_loads(void) { return up && load_kind == LOAD_MISSION; }

static uint32_t load_count;
static int load_idle;
static void load_frame(Context *ctx) {
    static uint32_t last;
    uint32_t loading = mem_read32(ctx, LOADING_PTR), unit = loading ? mem_read32(ctx, loading + 0x18) : 0;
    if (unit && mem_read32(ctx, unit + 4) & LOADING_DRAWN) {
        if (!up) load_count++;
        up = 1, load_idle = 0;
    } else if (up && ++load_idle >= LOADING_END) up = 0;
    int own = rem3d_own_menus();
    if (up && own) {
        rem3d_hub_data(ctx);
        rem3d_hud_covered();
    }
    uint32_t value = up ? (uint32_t)load_kind | (load_count & 0xFFFFFF) << 8 : 0;
    if (value != last) told("load", value & 0xFF, value >> 8);
    last = value;
    zakuro_frontend_set(SLOT_LOAD, own ? value : 0);
}

/* a window of the save's says something we have words for: launcher/src/menus/hub/saves.rs words */
static int save_known(uint32_t kind, uint32_t message) {
    if (kind == 1) return (message >= 0x165 && message <= 0x167) || message == 0x169 || (message >= 0x16D && message <= 0x174);
    return kind == 2 && (message == 0x163 || message == 0x164 || message == 0x168);
}

static int window_known(Context *ctx, uint32_t window) {
    return save_known(mem_read8(ctx, window + 0x175), mem_read32(ctx, window + 0x178));
}

/* widescreen.c: one of the game's windows that ours stands for: drawn on neither screen */
int rem3d_unit_hidden(Context *ctx, uint32_t unit) {
    if (!rem3d_own_menus()) return 0;
    switch (mem_read32(ctx, unit)) {
    case LOADING_VTABLE: return 1;
    case SAVE_VTABLE: return window_known(ctx, unit);
    case CUTIN_VTABLE: return unit == rem3d_title_asks(ctx);
    default: return rem3d_results_hidden(ctx, unit, mem_read32(ctx, unit)) || rem3d_pause_hidden(ctx, unit, mem_read32(ctx, unit));
    }
}

static uint32_t save_value, save_idle; /* what shows, and game frames since its owner's last update */

static void save_shows(uint32_t value) {
    if (value != save_value) told("save", value & 0xFFFF, value >> 16);
    save_value = value, save_idle = 0;
    zakuro_frontend_set(SLOT_SAVE, value);
}

/* a press waiting for the message up to take it */
static struct {
    uint32_t of;     /* the message */
    uint32_t press;  /* PAD_A or PAD_B, 0 none */
    int want;        /* the answer to go to first: 0 No, 1 Yes, -1 none */
    uint32_t frames;
} answer = {.want = -1};

/* the sounds of the presses made here: a notice going by itself has none, B has back's */
static uint32_t quiet_owner, back_owner;

/* menus.c, a game sound: 1 not to be played */
int rem3d_save_sound(Context *ctx) {
    if (ctx->r[1] != 9) return 0;
    if (quiet_owner && ctx->r[2] == quiet_owner) return quiet_owner = 0, 1;
    if (back_owner && ctx->r[2] == back_owner) back_owner = 0, ctx->r[1] = 3;
    return 0;
}

static void add_press(Context *ctx, uint32_t pad, uint32_t bits) {
    mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | bits);
}

/* the presses of this frame, the player's and the launcher's; takes them from the pad */
static void answer_collect(Context *ctx, uint32_t pad, uint32_t of, int asks, int on_yes) {
    uint32_t pressed = mem_read32(ctx, pad + 0x94), ways = mem_read32(ctx, pad + 0xA0) & PAD_WAYS;
    uint32_t ask = zakuro_frontend_take(SLOT_SAVE_ASK);
    if (answer.of != of) answer.of = of, answer.press = 0, answer.want = -1;
    if (asks) {
        /* either way is the other button, as the game has it */
        if (ways) answer.want = !(answer.want >= 0 ? answer.want : on_yes), answer.frames = 0;
        if (ask & 0xFF) answer.want = (ask & 0xFF) == 2, answer.frames = 0;
        mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) & ~PAD_WAYS);
    }
    uint32_t press = pressed & PAD_A || ask >> 8 ? PAD_A : asks && pressed & PAD_B ? PAD_B : 0;
    if (press && !answer.press) answer.press = press, answer.frames = 0;
    mem_write32(ctx, pad + 0x94, pressed & ~(PAD_A | PAD_B));
}

/* a question's: the box where it should be, then the press; every frame till the game takes it.
 * window: +0x17C the box; owner: whose sound the press plays */
static void answer_question(Context *ctx, uint32_t pad, uint32_t window) {
    int on_yes = mem_read32(ctx, window + 0x17C) == 1;
    if (answer.want == on_yes) answer.want = -1;
    if (answer.want < 0 && !answer.press) return;
    if (++answer.frames > ASK_GIVE_UP) {
        answer.press = 0, answer.want = -1;
        return;
    }
    if (answer.press == PAD_B) {
        /* back: No, wherever the box is */
        mem_write32(ctx, window + 0x17C, 0);
        answer.want = -1;
        back_owner = window;
        add_press(ctx, pad, PAD_A);
    } else if (answer.want >= 0) {
        mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | PAD_LEFT_REPEAT);
    } else add_press(ctx, pad, PAD_A);
}

static int closing(Context *ctx, uint32_t window) {
    uint32_t anim = mem_read32(ctx, window + 0x188), playing = anim ? mem_read32(ctx, anim + 0xC) : 0;
    return playing == 2 || playing == 0xC;
}

uint64_t rem3d_now_ms(void); /* menus.c, the clock of rem3d_save_messages */
static uint64_t notice_since;

/* a failed auto save tries again by itself this long, from its first failure */
#define RETRY_MS 5000u
#define AUTO_SAVE_PTR 0x008D583Cu /* -> the options; +0x24 AUTO SAVE is on */
static uint64_t retry_since;
static int retries;

/* menus.c: the failure up now isn't told, it's still saving */
int rem3d_save_retries(void) { return retries; }

/* menus.c, before the save manager's update; now: ms; busy: its window's animation plays */
void rem3d_save_messages(Context *ctx, uint32_t manager, uint64_t now, int busy) {
    enum { NOTICE_GAME = 2000, NOTICE_READ = 1200 /* the 0.2 s its words come in, and 1 s */ };
    uint32_t window = mem_read32(ctx, manager + 0x144), pad = mem_read32(ctx, PAD_PTR), state = mem_read8(ctx, manager + 0x13E);
    retries = 0;
    if (state != 1 && state != 5) retry_since = 0;
    int own = rem3d_own_menus(), known = window && state >= 1 && state <= 6 && window_known(ctx, window);
    quiet_owner = back_owner = 0;
    if (state != 2 || !window) notice_since = 0;
    else if (!notice_since) notice_since = now;
    int due = notice_since && now - notice_since >= (own && known ? NOTICE_READ : NOTICE_GAME) && !busy;
    if (!own || !known) {
        if (own && window && state >= 1 && state <= 6) {
            static uint32_t last;
            uint32_t message = mem_read32(ctx, window + 0x178);
            if (message != last) fprintf(stderr, "[rem3d] save message %X (state %u) isn't known: the game's own window\n", message, state);
            last = message;
        }
        if (due && pad) add_press(ctx, pad, PAD_A);
        if (own) save_shows(0);
        return;
    }
    uint32_t message = mem_read32(ctx, window + 0x178);
    uint32_t options = mem_read32(ctx, AUTO_SAVE_PTR);
    if (state == 5 && !retry_since) retry_since = now;
    retries = state == 5 && now - retry_since < RETRY_MS && options && mem_read8(ctx, options + 0x24);
    if (retries) {
        save_shows(rem3d_person_saves(ctx, manager) ? 0 : 0x166 | SAVE_WORKING | (rem3d_save_over(ctx) ? SAVE_OVER : 0));
        zakuro_frontend_take(SLOT_SAVE_ASK);
        answer.press = 0, answer.want = -1;
        if (!pad) return;
        mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) & ~(PAD_A | PAD_B));
        if (!busy && !closing(ctx, window)) told("save tries again", (uint32_t)(now - retry_since), 0), quiet_owner = manager, add_press(ctx, pad, PAD_A);
        return;
    }
    int asks = mem_read8(ctx, window + 0x175) == 2, yes = asks && mem_read32(ctx, window + 0x17C) == 1, going = closing(ctx, window);
    /* saving, saved: CHARACTER SELECT says those itself (person.rs) */
    int others = state <= 2 && rem3d_person_saves(ctx, manager);
    int more = state != 1 && going && state != 2 && !(state == 4 && yes);
    save_shows(others ? 0 : message | (asks ? SAVE_ASKS : 0) | (yes ? SAVE_YES : 0) | (state == 1 ? SAVE_WORKING : 0)
        | (going && state != 1 ? SAVE_GOING : 0) | (more ? SAVE_MORE : 0) | (rem3d_save_over(ctx) ? SAVE_OVER : 0));
    if (!others) zakuro_menu_input_mark(0);
    if (!pad) return;
    if (others && zakuro_frontend_take(SLOT_HUB_NOTICE_CLOSE)) zakuro_frontend_set(SLOT_SAVE_ASK, 1 << 8); /* its click */
    answer_collect(ctx, pad, message, asks, yes);
    if (state == 1 || going) {
        answer.press = 0, answer.want = -1;
        return;
    }
    if (asks) answer_question(ctx, pad, window);
    else if (!busy) {
        if (answer.press) answer.press = 0, add_press(ctx, pad, PAD_A);
        else if (due) quiet_owner = manager, add_press(ctx, pad, PAD_A);
    }
}

/* menus.c, before uGUI_CutIn's update while it asks NEW GAME's question: +0x177 1 once it closed,
 * +0x180 the sound of the press */
void rem3d_new_game_asks(Context *ctx, uint32_t box) {
    uint32_t pad = mem_read32(ctx, PAD_PTR), anim = mem_read32(ctx, box + 0x188);
    quiet_owner = back_owner = 0;
    if (mem_read8(ctx, box + 0x175) != 3 || mem_read8(ctx, box + 0x177) || !anim) return save_shows(0);
    int yes = mem_read32(ctx, box + 0x17C) == 1, going = mem_read32(ctx, anim + 0xC) == 0xC;
    save_shows(NEW_GAME_ASKS | SAVE_ASKS | (yes ? SAVE_YES : 0) | (going ? SAVE_GOING | (yes ? SAVE_MORE : 0) : 0) | (rem3d_save_over(ctx) ? SAVE_OVER : 0));
    zakuro_menu_input_mark(0);
    if (!pad) return;
    answer_collect(ctx, pad, NEW_GAME_ASKS, 1, yes);
    if (going) answer.press = 0, answer.want = -1;
    else answer_question(ctx, pad, box);
}

/* every game frame (aim.c's aim_game_frame) */
void loading_frame(Context *ctx) {
    frame++;
    load_frame(ctx);
    if (save_value && ++save_idle > SAVE_QUIET) save_shows(0);
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
void zakuro_state_time(const char *name, uint64_t *at, uint64_t (*now)(void));
#define REMEMBER(what) zakuro_state_memory("loading." #what, &what, sizeof what)
#define REMEMBER_TIME(what) zakuro_state_time("loading." #what, &what, rem3d_now_ms)
void loading_remember(void) {
    REMEMBER(load_kind); REMEMBER(up); REMEMBER(load_count); REMEMBER(load_idle); REMEMBER(save_value); REMEMBER(save_idle);
    REMEMBER(answer); REMEMBER(quiet_owner); REMEMBER(back_owner); REMEMBER_TIME(notice_since); REMEMBER_TIME(retry_since);
    REMEMBER(retries);
}
