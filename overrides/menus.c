/* Menus on one screen (PORT_ROADMAP.md, Rules).
 *
 * The player never calls the touch screen up. When the game shows a menu on
 * it, zakuro brings it up by itself over the top screen, dimmed behind it, and
 * puts it away a few frames after the menu stops drawing
 * (zakuro_touch_popup_mark, the launcher's touch_by_game). A menu is any GUI
 * unit that drew objects on the touch screen (widescreen.c tells), except
 * while the mission's own touch-screen HUD (uGUI_CockpitSub) draws: its
 * minimap and skills are on the top screen already (single_screen.c), and the
 * parts drawn with it aren't menus. It keeps drawing under the mission's own
 * menus (mission_menus below: the pause and "Continue?", after time up or the
 * player's death), which come up all the same where they are the game's own;
 * ours (pause.c) are on the one screen. REM3D_TOUCH_LOG=<file> logs
 * which units asked, and which were kept down.
 *
 * Save notices: "Data has been loaded." and the like sit on the top screen
 * waiting for A or a touch with nothing saying so. They get the A press they
 * wait for by themselves, on the frames the game reads it: while the dialog's
 * animation (+0x184) is idle. All of the save's messages and questions, and
 * the loading screen, are ours: loading.c.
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
static uint64_t now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000;
}
#endif

/* zakuro, see crates/zakuro/src/lib.rs */
void zakuro_touch_popup_mark(void);
void zakuro_touch_popup_level(float level);
void zakuro_frontend_set(uint32_t slot, uint32_t value);
void zakuro_menu_input_mark(uint32_t flags);
void zakuro_menu_buttons(int in_menu);
void zakuro_escape_starts(int starts);
uint32_t zakuro_frontend_take(uint32_t slot);
uint32_t zakuro_frontend_get(uint32_t slot);
int zakuro_save_lost(void);
uint32_t rem3d_play_coins(Context *ctx); /* play_coins.c */

/* loading.c */
int rem3d_unit_hidden(Context *ctx, uint32_t unit);
int rem3d_save_sound(Context *ctx);
int rem3d_results_sound(Context *ctx); /* results.c */
int rem3d_save_retries(void);
int rem3d_pause_menu(void); /* pause.c */
void rem3d_pause_sound(Context *ctx);
void rem3d_save_messages(Context *ctx, uint32_t manager, uint64_t now, int busy);
void rem3d_new_game_asks(Context *ctx, uint32_t box);

static int title_hides_touch(Context *ctx, uint32_t unit);
static int option_hides_touch(Context *ctx, uint32_t unit);
static void option_drawn(Context *ctx, uint32_t unit);
static int hub_hides_touch(Context *ctx, uint32_t unit);
static int hub_sub_drawn; /* a touch screen of the game's drew since the hub's flow last changed */
#define TITLE_VTABLE 0x0087B4A4u /* uTitleMerce */
#define OPTION_VTABLE 0x0087BB38u /* uOptionSubMerce, the options */
#define MEDAL_SUB_VTABLE 0x0087C504u /* uGUI_TrophySub, the hub's MEDAL */
#define HUB_SUB_VTABLE 0x0087C6A4u /* uGUI_MainMenuSub, the hub's main menu */
#define MISSION_SUB_VTABLE 0x0087DC8Cu /* uGUI_MissionSelectSub, MISSION SELECT's touch screen */
#define HUB_MAIN_VTABLE 0x0087DB88u /* uGUI_MainMenuMain, the hub's top screen */

/* the menus the mission's HUD keeps drawing under */
#define PAUSE_SUB_VTABLE 0x0087B648u /* uPauseSubMerce, its entries on the touch screen */
#define PAUSE_MAIN_VTABLE 0x0087BC08u /* uPauseMainMerce, its band and the dark behind both */
#define STAFF_VTABLE 0x0087C434u /* uGUI_StaffRoll, the credits: on both screens, all of it on the top one */
#define CONTINUE_VTABLE 0x0087B574u /* uGUI_Continue, "Continue?" (id_merce/13_dead/continue.gui) */
static const uint32_t mission_menus[] = {PAUSE_SUB_VTABLE, CONTINUE_VTABLE};
/* the mission's touch-screen HUD: uGUI_CockpitSub, its map and map icons */
static const uint32_t cockpit[] = {0x0087B994u, 0x0087B7ECu, 0x0087B8C0u};
#define COCKPIT_QUIET_MS 250u          /* how long after it last drew menus count again */

/* play's other units: the cut-ins, uGUI_CockpitMain, its scope, item parts and mission text. None
 * was seen to draw on the touch screen; if one does it's still play, the HUD's copies stay */
static const uint32_t cockpit_main[] = {0x0087C204u, 0x0087BCDCu, 0x0087BDB0u, 0x0087BE84u, 0x0087BF58u, 0x0087C02Cu};

static uint64_t cockpit_ms;

void rem3d_hud_covered(void); /* single_screen.c */
int rem3d_hud_pieces_gone(void);

/* The game's own pause, where it isn't ours (pause.c). It fades, never pops (the user, 2026-12-15).
 * The game wipes it over the touch
 * screen's HUD and off it again, which showed the bright weapon grid over the mission both times,
 * and between it and the options the popup went away. So the popup has a level here
 * (zakuro_touch_popup_level, its dimming with it) while uPauseMainMerce draws, the options
 * included: it fades in once the HUD's copies on the top screen are gone, and out from the press
 * that closes the pause (+0x18A, set by all of them: back, RESUME, RESTART, QUIT), done before the
 * mission steps again some 14 frames later. Meanwhile the HUD isn't drawn on the touch screen,
 * nor the game's options under ours. In game frames. */
#define PAUSE_FADE 10
#define PAUSE_IDLE 2  /* not drawn for this long: gone */
#define PAUSE_BLANK 2 /* the picture without the HUD is on screen */
static uint32_t pause_unit;
static int pause_idle = PAUSE_IDLE, pause_blank; /* frames since it drew, since the HUD is left out */
static float pause_level;
static uint32_t pause_list; /* uPauseSubMerce, for help_frame, and frames since it drew */
static int pause_list_idle = PAUSE_IDLE;

static int pause_up(void) { return pause_idle < PAUSE_IDLE || pause_level > 0.0f; }

void pause_frame(Context *ctx) {
    if (!pause_up()) return;
    int open = pause_idle < PAUSE_IDLE && !mem_read8(ctx, pause_unit + 0x18A) && mem_read8(ctx, pause_unit + 0x189) < 2;
    if (pause_idle < PAUSE_IDLE) pause_idle++;
    if (!rem3d_hud_pieces_gone()) pause_blank = 0;
    else if (pause_blank < PAUSE_BLANK) pause_blank++;
    if (!open) pause_level -= 1.0f / PAUSE_FADE;
    else if (pause_blank >= PAUSE_BLANK) pause_level += 1.0f / PAUSE_FADE;
    pause_level = pause_level < 0.001f ? 0.0f : pause_level > 1.0f ? 1.0f : pause_level;
    zakuro_touch_popup_level(pause_level);
    if (pause_level > 0.0f) zakuro_touch_popup_mark();
    rem3d_hud_covered();
}

/* widescreen.c: a unit about to draw on the touch screen that shouldn't be seen there */
int rem3d_touch_skips(Context *ctx, uint32_t unit) {
    uint32_t vtable = mem_read32(ctx, unit);
    /* ours: the HUD goes on there, its map is on the top screen */
    if (rem3d_pause_menu() == 1) return vtable == OPTION_VTABLE;
    if (!pause_up()) return 0;
    if (vtable == OPTION_VTABLE) return option_hides_touch(ctx, unit);
    if (!rem3d_hud_pieces_gone()) return 0;
    for (size_t i = 0; i < sizeof cockpit / sizeof *cockpit; i++)
        if (vtable == cockpit[i]) {
            cockpit_ms = now_ms(); /* it's still the mission's */
            return 1;
        }
    return 0;
}

/* "Continue?" (the user, 2026-12-15: it was all black but a corner). When time runs out or the
 * player dies the game fades both screens to black over some 80 frames, the question over the
 * touch screen's weapon grid. So the launcher darkens the window with it (SLOT_BLACK, 0-255,
 * launcher/src/menus.rs), the touch screen comes up under the black, and the black goes once
 * the grid is dark. Answered, black comes over it again, the touch screen goes away under that and
 * the game's loading screen shows (the unit draws on thru a restart's loading, so it can't tell
 * the end). Presses before the question can be read don't answer it. The game itself only takes A and a touch there, no B. Counted in game
 * frames (60 a second), as the game's fade is, from its first draw or from the answer. */
#define SLOT_BLACK 29
#define CONTINUE_DARKENS 30 /* black from here to CONTINUE_BLACK */
#define CONTINUE_BLACK 54
#define CONTINUE_POPUP 72  /* the touch screen comes up */
#define CONTINUE_LIGHTS 90 /* the grid is dark, the question drawn */
#define CONTINUE_FADE 12
#define CONTINUE_LEFT 40 /* after the answer: the touch screen is away, the loading screen up */
#define CONTINUE_GONE 18 /* not drawn for this long: gone */
static int continue_up, continue_drawn;           /* on screen; drew since the last frame */
static int continue_age, continue_idle;           /* frames since it came up, since it drew */
static int continue_answered, continue_after;     /* answered, frames since */

/* every game frame (aim.c's aim_game_frame) */
static void hub_notice_frame(Context *ctx);
static void person_game_frame(Context *ctx);
static uint32_t title_unit;                 /* uTitleMerce, the last one drawn */
static int title_idle = 99, option_idle_for = 99; /* game frames since it drew, and the options */
static int black_shown, black_from, black_gone; /* the black set; what was left of it when the unit went, frames since */
void continue_frame(Context *ctx) {
    if (title_idle < 99) title_idle++;
    if (option_idle_for < 99) option_idle_for++;
    hub_notice_frame(ctx);
    person_game_frame(ctx);
    int black = 0;
    if (continue_drawn) {
        if (!continue_up) continue_up = 1, continue_age = continue_answered = continue_after = 0;
        continue_drawn = continue_idle = 0;
    } else if (continue_up && ++continue_idle >= CONTINUE_GONE) {
        continue_up = 0, black_from = black_shown, black_gone = 0;
    }
    if (continue_up) {
        int t = continue_age++;
        if (t < CONTINUE_LIGHTS) {
            uint32_t pad = mem_read32(ctx, 0x008BE7D8u); /* sPad */
            if (pad) mem_write32(ctx, pad + 0x94, 0);
        }
        if (continue_answered) {
            int a = ++continue_after;
            black = a < CONTINUE_FADE ? a * 255 / CONTINUE_FADE : a < CONTINUE_LEFT ? 255 : a < CONTINUE_LEFT + CONTINUE_FADE ? 255 - (a - CONTINUE_LEFT) * 255 / CONTINUE_FADE : 0;
        }
        else if (t >= CONTINUE_LIGHTS + CONTINUE_FADE) black = 0;
        else if (t >= CONTINUE_LIGHTS) black = 255 - (t - CONTINUE_LIGHTS) * 255 / CONTINUE_FADE;
        else if (t >= CONTINUE_BLACK) black = 255;
        else if (t >= CONTINUE_DARKENS) black = (t - CONTINUE_DARKENS) * 255 / (CONTINUE_BLACK - CONTINUE_DARKENS);
    } else if (black_from) {
        black = ++black_gone < CONTINUE_FADE ? black_from * (CONTINUE_FADE - black_gone) / CONTINUE_FADE : 0;
        if (!black) black_from = 0;
    }
    if (black != black_shown) zakuro_frontend_set(SLOT_BLACK, (uint32_t)black);
    black_shown = black;
}

static int mission_menu(uint32_t vtable) {
    for (size_t i = 0; i < sizeof mission_menus / sizeof *mission_menus; i++) if (vtable == mission_menus[i]) return 1;
    return 0;
}

static int log_set_up;
static FILE *touch_log;
static uint32_t logged[64];
static int logged_count;

void rem3d_touch_unit_drawn(Context *ctx, uint32_t unit) {
    uint32_t vtable = mem_read32(ctx, unit);
    uint64_t now = now_ms();
    int hud = 0;
    for (size_t i = 0; i < sizeof cockpit / sizeof *cockpit; i++) hud |= vtable == cockpit[i];
    for (size_t i = 0; i < sizeof cockpit_main / sizeof *cockpit_main; i++) hud |= vtable == cockpit_main[i];
    if (!hud) rem3d_hud_covered();
    if (rem3d_unit_hidden(ctx, unit)) return;
    if (vtable == STAFF_VTABLE) return; /* nothing to touch, and it would cover the top screen's */
    if (title_hides_touch(ctx, unit)) return; /* we draw its menus ourselves */
    if (option_hides_touch(ctx, unit)) return;
    if (hub_hides_touch(ctx, unit)) return;
    hub_sub_drawn = 1;
    for (size_t i = 0; i < sizeof cockpit / sizeof *cockpit; i++)
        if (vtable == cockpit[i]) {
            cockpit_ms = now;
            return;
        }
    int kept_down = !mission_menu(vtable) && cockpit_ms && now - cockpit_ms < COCKPIT_QUIET_MS;
    if (vtable == CONTINUE_VTABLE) {
        continue_drawn = 1;
        kept_down = !continue_up || continue_age < CONTINUE_POPUP || continue_after >= CONTINUE_FADE;
    }
    if (vtable == PAUSE_MAIN_VTABLE) pause_unit = unit, pause_idle = 0;
    if (vtable == PAUSE_SUB_VTABLE) pause_list = unit, pause_list_idle = 0;
    if (vtable == PAUSE_MAIN_VTABLE || vtable == PAUSE_SUB_VTABLE) kept_down = 1; /* pause_frame's */
    if (!kept_down) {
        zakuro_touch_popup_level(1.0f);
        zakuro_touch_popup_mark();
    }
    if (!log_set_up) {
        log_set_up = 1;
        const char *path = getenv("REM3D_TOUCH_LOG");
        if (path && *path) touch_log = fopen(path, "w");
    }
    if (touch_log) {
        /* the title once per state */
        uint32_t key = (vtable == TITLE_VTABLE ? vtable ^ (uint32_t)mem_read8(ctx, unit + 0x17C) << 24 : vtable) | (uint32_t)kept_down << 31;
        for (int i = 0; i < logged_count; i++) if (logged[i] == key) return;
        if (logged_count < 64) logged[logged_count++] = key;
        fprintf(touch_log, "touch screen menu%s: unit %08X vtable %08X", kept_down ? " kept down" : "", unit, vtable);
        if (vtable == TITLE_VTABLE) fprintf(touch_log, " state %u", mem_read8(ctx, unit + 0x17C));
        fprintf(touch_log, "\n");
        fflush(touch_log);
    }
}

#define PAD_PTR 0x008BE7D8u      /* -> sPad; +0x94 buttons pressed this frame */
#define PAD_A 0x2000u            /* the game's A, its "decide" (sPad +0xBC) */

/* 0x4D14C8: the dialog's animation is playing */
static int dialog_busy(Context *ctx, uint32_t dialog) {
    uint32_t anim = mem_read32(ctx, dialog + 0x184);
    return anim && mem_read32(ctx, anim + 0xF4) && (mem_read32(ctx, anim + 0x58) & 1);
}

/* The save worker (0x6A982C) checks opening, sizing and writing the save, but neither closing nor committing
 * it, and zakuro puts the new save in the old one's place when it's closed. If that last step fails, the
 * worker's result (sSaveData +0x14C, read once its busy byte +0x148 isn't 1) becomes -13, which the manager
 * shows as "Failed to save game" and not "Saved." */
#define SAVE_DATA_PTR 0x008B6418u /* -> sSaveData */

static void save_lost_frame(Context *ctx, uint32_t manager) {
    uint32_t save = mem_read32(ctx, SAVE_DATA_PTR);
    if (!save || mem_read8(ctx, manager + 0x13E) != 1 || mem_read8(ctx, save + 0x148) == 1) return;
    if (zakuro_save_lost() && !mem_read32(ctx, save + 0x14C)) mem_write32(ctx, save + 0x14C, (uint32_t)-13);
}

RECOMP_OVERRIDE(0x004E88E8) { /* uSaveDataManager::vf8 */
    uint32_t dialog = mem_read32(ctx, ctx->r[0] + 0x144);
    save_lost_frame(ctx, ctx->r[0]);
    rem3d_save_messages(ctx, ctx->r[0], now_ms(), dialog && dialog_busy(ctx, dialog));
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
 * press (left click on a row, A or on PRESS START Start).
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
enum { DIALOG_MOVE = 1, DIALOG_DECIDE = 2, DIALOG_CANCEL = 4, HELP_OPENS = 8, HELP_CLOSES = 16, INV_NO = 32, OPT_MOVE = 64 }; /* the last four: help_sound */
#define SOUND_PTR 0x008D58ACu  /* -> what the title plays its menu sounds through */
#define PLAY_SOUND 0x005AC1D8u /* (that, sound id, owner) */
#define ATTRACT_HOLD 300.0f /* frames of PRESS START's 600 before the attract movie */
enum { MOUSE_NONE, MOUSE_CHOOSE, MOUSE_START = 3 };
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

/* the title's touch screen stays down. In the intro (states 0-7) it only has the MT Framework
 * logo, then nothing, while the top screen plays CAPCOM's and shows the safety text, which the
 * popup covered: the logo isn't shown (the user, 2026-12-23). From the fade in (state 8) on its
 * menus are ours, the rest is backdrop. Other units' popups (save data, options) still come up */
static int title_hides_touch(Context *ctx, uint32_t unit) {
    if (mem_read32(ctx, unit) != TITLE_VTABLE) return 0;
    return title_menu(ctx, unit) || own_menus || mem_read8(ctx, unit + 0x17C) < 8;
}

/* the title's states that play a pick before the next screen (14 after NEW GAME /
 * CONTINUE, 22 into the options or the credits, a third of a second each): the
 * launcher fades the menu out over them, so its fades follow the game's */
static int title_leaving(uint8_t state) { return state == 14 || state == 22; }

static void title_drawn(Context *ctx, uint32_t unit) {
    if (mem_read32(ctx, unit) != TITLE_VTABLE) return;
    uint8_t state = mem_read8(ctx, unit + 0x17C);
    title_unit = unit, title_idle = 0;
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
    {HUB_SUB_VTABLE, 0x170u, 0x190u},
    {HUB_MAIN_VTABLE, 0x170u, 0x18Cu},
    {PAUSE_SUB_VTABLE, 0x158u, 0x1E4u},
    {CONTINUE_VTABLE, 0x158u, 0x1C0u},
    {0x0087E2ACu, 0x158u, 0x190u}, /* "You Are Dead" */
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
    uint32_t bit = mouse.press == MOUSE_CHOOSE ? PAD_A : mouse.press == MOUSE_START ? PAD_START : 0;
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
static uint32_t quit_asks;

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
    zakuro_frontend_set(SLOT_QUIT_ASK, ++quit_asks);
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

/* A call into the game from here comes back at its link, the start of the
 * function overridden (a unit's vf8: the title's, MISSION SELECT's), so when
 * the host stops the game mid-call (its budget ran out, an svc) and later
 * carries on, the sound function's return lands in that override again:
 * sound_call keeps vf8's registers for that. */
static struct {
    uint32_t at; /* that function, 0 none going */
    uint32_t r[4], r12, lr, thumb;
} sound_call;

static void sound_call_back(Context *ctx) {
    for (int i = 0; i < 4; i++) ctx->r[i] = sound_call.r[i];
    ctx->r[12] = sound_call.r12;
    ctx->r[14] = sound_call.lr;
    ctx->r[15] = sound_call.at;
    ctx->thumb = sound_call.thumb;
    sound_call.at = 0;
}

/* plays a sound in the unit's vf8 (at), as it does, w/ its registers as they
 * were after; RECOMP_STOPPED when the host took over meanwhile */
static uint32_t unit_sound(Context *ctx, uint32_t at, uint32_t unit, uint32_t id) {
    for (int i = 0; i < 4; i++) sound_call.r[i] = ctx->r[i];
    sound_call.r12 = ctx->r[12];
    sound_call.lr = ctx->r[14];
    sound_call.thumb = ctx->thumb;
    sound_call.at = at;
    ctx->r[0] = mem_read32(ctx, SOUND_PTR);
    ctx->r[1] = id;
    ctx->r[2] = unit;
    ctx->r[14] = at;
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

/* results.c */
uint32_t rem3d_unit_sound(Context *ctx, uint32_t at, uint32_t unit, uint32_t id) {
    return sound_call.at || !mem_read32(ctx, SOUND_PTR) ? 0 : unit_sound(ctx, at, unit, id);
}

/* one of the sounds the launcher's dialog asked for, the rest next time */
static uint32_t title_sounds(Context *ctx, uint32_t unit) {
    uint32_t asked = zakuro_frontend_get(SLOT_DIALOG_SOUND), title = DIALOG_MOVE | DIALOG_DECIDE | DIALOG_CANCEL;
    zakuro_frontend_set(SLOT_DIALOG_SOUND, asked & ~title);
    asked &= title;
    if (!asked) return 0;
    if (!mem_read32(ctx, SOUND_PTR)) return 0;
    static const uint32_t ids[][2] = {{DIALOG_MOVE, 0xD}, {DIALOG_DECIDE, 0xE}, {DIALOG_CANCEL, 0xC}};
    for (size_t i = 0; i < sizeof ids / sizeof *ids; i++) {
        if (!(asked & ids[i][0])) continue;
        uint32_t rest = asked & ~ids[i][0];
        if (rest) zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | rest);
        return unit_sound(ctx, 0x004AD8A4u, unit, ids[i][1]);
    }
    return 0;
}

/* the help screen's sounds, from sMain::vf7 (framerate.c) w/ its registers (see sound_call);
 * help_sound_back: the host had taken over, and this is the sound coming back */
int help_sound_back(Context *ctx, uint32_t at) {
    if (sound_call.at != at) return 0;
    sound_call_back(ctx);
    return 1;
}

uint32_t help_sound(Context *ctx, uint32_t at) {
    uint32_t asked = zakuro_frontend_get(SLOT_DIALOG_SOUND), ours = asked & (HELP_OPENS | HELP_CLOSES | INV_NO | OPT_MOVE);
    if (!ours || sound_call.at || !mem_read32(ctx, SOUND_PTR)) return 0;
    /* one a frame: the rest the next */
    uint32_t one = ours & INV_NO ? INV_NO : ours & OPT_MOVE ? OPT_MOVE : ours & HELP_OPENS ? HELP_OPENS : HELP_CLOSES;
    zakuro_frontend_set(SLOT_DIALOG_SOUND, asked & ~one);
    if (one == INV_NO) {
        /* the inventory's refused pick (inventory.c): the game's sound for a refused weapon change,
         * w/ the owner it gives (0x584660) */
        uint32_t owner = mem_read32(ctx, 0x008D586Cu);
        return unit_sound(ctx, at, owner ? mem_read32(ctx, owner + 0x28) : ctx->r[0], 4);
    }
    /* the options' (and RECOMP SETTINGS') move and change, the help's (and their) decide and back */
    return unit_sound(ctx, at, ctx->r[0], one == OPT_MOVE ? 5 : one == HELP_OPENS ? 8 : 3);
}

/* OPTIONS picked while the title still fades in after the hub. The flow above it (aMerceTitle::vf8
 * 0x4DC098, its state +0x4C: 8 waits for the fade, 9 for a pick) opens the options on seeing the
 * title play one animation, 0x24, at the end of its way out, for a single frame. But the title takes
 * presses in 8 already (its +0x194 has 0x10 until 9), for about 1.5 s: played then, nobody saw it,
 * and the title waited in state 24 for good, no press doing anything. The game's own fault, w/ its
 * own menus too. So the press waits here for the flow; moving off OPTIONS or going back drops it. */
#define TITLE_FADES_IN 0x10u /* title +0x194 */
#define TITLE_LIST 19        /* title +0x17C: the list takes presses */
#define TITLE_OPTIONS 1      /* title +0x184: the box on OPTIONS */
static int options_wait;
static void title_options_wait(Context *ctx, uint32_t unit) {
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (!pad || mem_read8(ctx, unit + 0x17C) != TITLE_LIST || mem_read32(ctx, unit + 0x184) != TITLE_OPTIONS) {
        options_wait = 0;
        return;
    }
    uint32_t pressed = mem_read32(ctx, pad + 0x94);
    if (mem_read32(ctx, unit + 0x194) & TITLE_FADES_IN) {
        if (pressed & PAD_A) options_wait = 1;
        mem_write32(ctx, pad + 0x94, pressed & ~PAD_A);
    } else if (options_wait) {
        options_wait = 0;
        mem_write32(ctx, pad + 0x94, pressed | PAD_A);
    }
}

RECOMP_OVERRIDE(0x004AD8A4) { /* uTitleMerce::vf8, its update */
    if (sound_call.at == 0x004AD8A4u) {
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
    title_options_wait(ctx, ctx->r[0]);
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
/* RECOMP SETTINGS (approved mock 15), a fifth row of ours under DEFAULT, its page drawn and run by
 * the launcher (launcher/src/menus/recomp.rs). The game's list has four rows and wraps (+0x2B8
 * stepped (c +- 1) & 3, sound 5), so here a down on DEFAULT or an up on CONTROL SETTINGS goes to
 * our row instead, and from it up to DEFAULT, down to CONTROL SETTINGS, w/ the game's move sound.
 * While the box is on it the game takes no press but B (which leaves the options as from any
 * row); A asks the launcher for the page (SLOT_OPT_RECOMP counts the asks up), and while the
 * page is open (SLOT_OPT_RECOMP_OPEN, the launcher's) the game takes nothing at all.
 * SLOT_OPT_RECOMP: the box on our row | asks << 8. A mouse's row 5 (SLOT_OPT_ROW) is our row. */
enum { SLOT_OPT_RECOMP = 81, SLOT_OPT_RECOMP_OPEN = 82 };
static int recomp_row;
static uint32_t recomp_asks, recomp_unit;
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

/* The controller's A and B on the game's own screens (the user, 2026-12-15): Xbox A selects and B
 * goes back there too, as in our menus. Called every game frame by aim.c's aim_game_frame, which
 * knows when a mission is in play: everything else is a menu (the hub's sub-screens, the pause,
 * results, save notices). Zakuro keeps a button held while this changes
 * what it was. In the hub it's always a menu: after a mission the player's step runs a few frames
 * more there. REM3D_OWN_MENUS=0 leaves the bindings alone everywhere. */
static uint32_t hub_flow; /* the hub's flow of states while it's up, see the hub's notes */
int hub_is_up(void) { return hub_flow != 0; }

/* focus_pause.c: the mission's own menu up, 1 the pause (its options and questions too), 2 "Continue?" */
int rem3d_mission_menu(void) {
    int ours = rem3d_pause_menu();
    return ours ? ours : pause_up() ? 1 : continue_up ? 2 : 0;
}
void menu_buttons_frame(int in_menu) {
    if (!own_menus_on()) return;
    in_menu = in_menu || hub_flow;
    zakuro_menu_buttons(in_menu);
    /* Esc pauses in play (the user, 2026-12-19), whatever Start is on. Never in the hub, where the
     * game's Start begins the mission */
    zakuro_escape_starts(!in_menu);
}

/* The help screen on F1 (approved mock: 10_help), drawn by launcher/src/menus/help.rs: it opens in
 * play and on the pause's list here, on the title and the hub's main menu by what the launcher knows
 * of them. SLOT_HELP: where the game is, and the control type in use << 8. Its sounds are the ones
 * the options and the pause play, 8 and 3; they come from here, as it opens over all of them.
 * uPauseSubMerce +0x16C is 0x15 or 0x1D while its list takes a press (0x4B022C: B and Start
 * resume there), 0xC and 0xD on its questions. */
#define SLOT_HELP 63
enum { HELP_NOWHERE, HELP_PLAY, HELP_PAUSED };
#define PAD_DATA_TYPE 0x145u /* sGamePad's PadData for player 0, +5: the control type */
void help_frame(Context *ctx, int playing, int takes) {
    if (!own_menus_on()) return;
    uint32_t place = HELP_NOWHERE, pad = mem_read32(ctx, PAD_PTR);
    if (playing && takes && !hub_flow) place = HELP_PLAY;
    else if (pause_list_idle < PAUSE_IDLE) {
        uint32_t state = mem_read32(ctx, pause_list + 0x16C);
        if ((state == 0x15 || state == 0x1D) && pause_level >= 1.0f) place = HELP_PAUSED;
    }
    if (pause_list_idle < PAUSE_IDLE) pause_list_idle++;
    zakuro_frontend_set(SLOT_HELP, place | (pad ? (uint32_t)mem_read8(ctx, pad + PAD_DATA_TYPE) << 8 : 0));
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
    option_idle_for = 0;
    zakuro_frontend_set(SLOT_OPT_RECOMP, (uint32_t)recomp_row | (recomp_asks & 0xFFFFFFu) << 8);
    zakuro_frontend_set(SLOT_OPT_STATE, option_state(ctx, unit));
    zakuro_frontend_set(SLOT_OPT_CURSOR, option_cursor(ctx, unit));
    zakuro_frontend_set(SLOT_OPT_VALUES, mem_read32(ctx, unit + 0x2C4));
    zakuro_frontend_set(SLOT_OPT_VALUES2, option_values2(ctx, unit));
    zakuro_frontend_set(SLOT_OPT_SHOWN, ++option_frames);
    options_seen = 1;
    zakuro_menu_input_mark(zakuro_frontend_get(SLOT_OPT_RECOMP_OPEN) ? 4u : 0); /* its pages: Q and E are L and R (zakuro's MENU_PAGES) */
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
    /* our row: the box goes there, a click opens the page */
    if (page == PAGE_LIST && option_ask.page == PAGE_LIST && option_ask.row == 5) {
        if (!recomp_row) zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | OPT_MOVE);
        recomp_row = 1;
        if (option_ask.press == OPT_A) {
            recomp_asks++;
            zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | HELP_OPENS);
        }
        option_ask.page = 0;
        return;
    }
    if (page == PAGE_LIST && option_ask.page == PAGE_LIST && option_ask.row && recomp_row) {
        /* off it: to a row the game's box is on already, w/ the sound the game would make */
        recomp_row = 0;
        if (cursor == option_ask.row - 1) zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | OPT_MOVE);
    }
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

/* the player's presses on the list w/ our row (see SLOT_OPT_RECOMP); 1 while our page is open */
static int option_recomp(Context *ctx, uint32_t unit) {
    uint8_t state = mem_read8(ctx, unit + 0x2B5);
    if (unit != recomp_unit || (state != 1 && state != 2 && state != 0x10)) {
        /* a new options, or a page of the game's: the box is the game's */
        recomp_unit = unit;
        recomp_row = 0;
    }
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (state != 2 || !pad) return 0;
    uint32_t pressed = mem_read32(ctx, pad + 0x94), repeat = mem_read32(ctx, pad + 0xA0);
    uint32_t cursor = mem_read32(ctx, unit + 0x2B8);
    int open = recomp_row && zakuro_frontend_get(SLOT_OPT_RECOMP_OPEN);
    if (!recomp_row) {
        int down = (repeat & PAD_DOWN_REPEAT) && cursor == 3, up = (repeat & PAD_UP_REPEAT) && cursor == 0;
        if (!down && !up) return 0;
        mem_write32(ctx, pad + 0xA0, repeat & ~(PAD_DOWN_REPEAT | PAD_UP_REPEAT));
        mem_write32(ctx, pad + 0x94, pressed & ~(PAD_A | PAD_B));
        recomp_row = 1;
        zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | OPT_MOVE);
        return 0;
    }
    if (!open) {
        /* B leaves the options as from any row */
        if (pressed & PAD_B) {
            mem_write32(ctx, pad + 0x94, PAD_B);
            mem_write32(ctx, pad + 0xA0, 0);
            return 0;
        }
        if (repeat & PAD_UP_REPEAT) {
            recomp_row = 0; /* the game's box is on DEFAULT still */
            zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | OPT_MOVE);
        } else if (repeat & PAD_DOWN_REPEAT) {
            recomp_row = 0;
            mem_write32(ctx, unit + 0x2B8, 0);
            zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | OPT_MOVE);
        } else if (pressed & PAD_A) {
            recomp_asks++;
            zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | HELP_OPENS);
        }
    }
    /* (held, +0x8C, stays: the pad finds its presses from it, cleared they'd come again) */
    mem_write32(ctx, pad + 0x94, 0);
    mem_write32(ctx, pad + 0xA0, 0);
    return open;
}

RECOMP_OVERRIDE(0x004B3A1C) { /* uOptionSubMerce::vf8, its update */
    if (option_hides_touch(ctx, ctx->r[0]) && !option_recomp(ctx, ctx->r[0])) option_mouse(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004B3A1C));
}

/* The hub's MAIN MENU (approved design: mock 9_hub_measures), drawn by launcher/src/menus/hub.rs.
 *
 * aMerceMain runs the hub as a flow of states (0x4E4994 changes it: the flow
 * has the states at +0x18, the one up at +0x20, the one before at +0x24):
 *   0 set up, 1 the main menu, 2 leaving (the mission, or the title when the
 *   state parameter's +0x18 is set), 3 auto save (after a mission, and on the
 *   way back to the title), 4 MISSION SELECT, 5 CHARACTER SELECT, 6 DUO,
 *   7 MEDAL. 4, 5 and 7 go back to 1; 3 to 2 when it came from 1, else to 1.
 * The main menu's state (cMerceMainMainState) makes a uGUI_MainMenuSub (the
 * touch screen's buttons) at its +8 each time it's entered, and keeps the last
 * button at +0x10. Its step is at +0xC: 0 waits for the fade in, 1 for a
 * choice played out, 2 acts on it, 3 START MISSION and 4 Back wait for the
 * fade out. The top screen is one uGUI_MainMenuMain (*0x8B5C68) for the whole
 * hub, sub-screens too.
 *
 * uGUI_MainMenuSub: its update, vf8 0x4C1C20, reads the pad in state (+0x178) 4
 * while no choice plays (+0x188 is 0). The states come from its animation's
 * events (vf31 0x4C18E0): 0 and 1 opening, 2, 3, 4 up, 5 closing, 6 gone, and
 * the flow moves on. +0x17C is the button: 0x12 START MISSION, 0xE CHARACTER
 * SELECT, 0xF DUO, 0xD MEDAL, 0x10 MISSION SELECT, -1 Back. The four small
 * ones are a ring (right: E, F, D, 10), up from them is START MISSION, left
 * from it E, right 10. A (sPad +0x94 & its +0xBC) chooses, B (& +0xC0) goes
 * back, which saves and then shows the title; L, R and Start choose 0xE, 0x10
 * and 0x12 at once.
 *
 * What it shows:
 * - sSaveDataMerce (*0x8D588C): +0x1C the character, 0-7 (chr_name_00-07) and
 *   8-15 the same in their second outfits (chr_name_10-17); +0x20 + character
 *   its weapon set, 0-8; +0x30 + 3 * character its skills, -1 none; +0x60 the
 *   ranks, a byte each, [SOLO / DUO][16 characters][30 missions], 0 SS - 5 D,
 *   -1 none; +0x420 the high scores, the same but words.
 * - sSkill (*0x8D58A4), 12 bytes a skill: +0x1C owned, +0x24 its level, 0-2.
 * - sMission (*0x8D58D4) +0x18, a half: the mission, level << 8 | number.
 *   Missions count on over the levels (3, 3, 5, 5, 5, 9 of them).
 * - sAchievement (*0x8D5834) +0x26, 50 bytes: the medals won.
 * MISSION SELECT shows the best score of all characters (0x4E80E0) and the
 * star when any character has rank B or better, SOLO or DUO (0x4E7F44).
 *
 * The launcher gets all that in the slots below and draws ours; the touch
 * screen stays down. It also decides where the focus goes, since ours isn't
 * laid out as the game's: the pad's directions are kept from the game and
 * handed over, and the button the launcher asks for is reached by one real
 * press from the one beside it, so the game moves, highlights and sounds as it
 * would. A choice and Back are the game's own A and B.
 *
 * MISSION SELECT, CHARACTER SELECT and MEDAL are ours too (HUB_SELECT, HUB_PERSON, HUB_MEDALS, see
 * their notes below). DUO is the game's own. So that its old main menu never shows
 * between it and ours, ours stays up (HUB_LEAVING) until the sub-screen's
 * touch menu has drawn, and is back (HUB_OPENING) as soon as the sub-screen
 * starts to leave, 0.2-0.8 s before the flow is back on 1. They start to leave:
 * - MISSION SELECT: Back on the levels, its sound (3) played from 0x4CAD38, or
 *   a mission picked, its sound (9) from 0x4CB684; sMission has the new one
 *   only a few frames later, so the launcher is told it from here
 * - CHARACTER SELECT, the game's (from DUO): the top screen's +0x17C goes from 2 to 0, Back or a pick,
 *   w/ 0 in its +0x188 (its weapon and skill panels put 3 and 2 there)
 * - DUO: its Back's sound, from 0x4C4FA4 */
enum {
    SLOT_HUB_SHOWN = 20, /* bumped each update */
    SLOT_HUB_STATE,      /* HUB_* | button << 8 (HUB_BACK: B) | HUB_FROM_BLACK */
    SLOT_HUB_CHARACTER,  /* character | weapon set << 8 */
    SLOT_HUB_SKILLS,     /* a byte each: skill (31 none) | level << 5 | owned << 7 */
    SLOT_HUB_MISSION,    /* level | number << 8 | star << 16 */
    SLOT_HUB_RECORD,     /* this character's ranks SOLO, DUO (0xFF none), medals won, all medals */
    SLOT_HUB_SOLO, SLOT_HUB_DUO, /* the best scores */
    SLOT_HUB_MOVES,      /* count << 4 | up 1, right 2, down 4, left 8 */
    /* the launcher's requests */
    SLOT_HUB_FOCUS = 30, /* button + 1 */
    SLOT_HUB_PRESS = 31, /* OPT_A or OPT_B | (button + 1) << 8, 0 the one focused */
};
enum { HUB_NONE, HUB_OPENING, HUB_READY, HUB_LEAVING, HUB_SELECT, HUB_PERSON, HUB_MEDALS };
enum { HUB_START, HUB_MISSION, HUB_CHARACTER, HUB_DUO, HUB_MEDAL, HUB_BACK };
#define HUB_FROM_BLACK 0x10000u /* it opens from a black screen, not from a sub-screen */
#define HUB_WAIT_MS 2000u        /* for a sub-screen to draw, or to leave after it started */
#define HUB_MAIN_PTR 0x008B5C68u
#define HUB_STATE_VTABLE 0x0087E9ECu /* cMerceMainMainState */
#define SAVE_PTR 0x008D588Cu
#define SKILL_PTR 0x008D58A4u
#define MISSION_PTR 0x008D58D4u
#define ACHIEVEMENT_PTR 0x008D5834u
#define MEDALS 50u

static const uint32_t hub_buttons[] = {0x12, 0x10, 0x0E, 0x0F, 0x0D};
static int hub_left;         /* a choice was made since the main menu came up */
static uint64_t hub_flow_ms; /* when the flow last changed state */
static uint64_t hub_back_ms; /* when the sub-screen up started to leave, 0 */
static int hub_picked;       /* a mission was picked in MISSION SELECT: it + 1 */
static int select_cards;     /* MISSION SELECT's focus is on the missions, not the levels */
static uint32_t hub_frames, hub_moves;

/* the flow's state `n`, 0 while the hub isn't up */
static uint32_t hub_state(Context *ctx, uint32_t n) {
    uint32_t states = hub_flow ? mem_read32(ctx, hub_flow + 0x18) : 0;
    return states ? mem_read32(ctx, states + n * 4) : 0;
}

static uint32_t hub_focus(Context *ctx, uint32_t sub) {
    uint32_t id = mem_read32(ctx, sub + 0x17C);
    for (uint32_t i = 0; i < sizeof hub_buttons / sizeof *hub_buttons; i++) if (hub_buttons[i] == id) return i;
    return HUB_BACK;
}

/* MISSION SELECT is up from the main menu; from DUO (the host picking for both) it's the game's */
static int select_ours(Context *ctx) {
    return own_menus_on() && hub_flow && mem_read32(ctx, hub_flow + 0x20) == 4 && mem_read32(ctx, hub_flow + 0x24) != 6;
}

static int person_hides_touch(Context *ctx, uint32_t unit, uint32_t vtable);
static int medal_ours(Context *ctx);
static int hub_hides_touch(Context *ctx, uint32_t unit) {
    uint32_t vtable = mem_read32(ctx, unit);
    if (person_hides_touch(ctx, unit, vtable)) return 1;
    return own_menus_on() && (vtable == HUB_SUB_VTABLE || (vtable == MISSION_SUB_VTABLE && select_ours(ctx))
        || (vtable == MEDAL_SUB_VTABLE && medal_ours(ctx)));
}

static void hub_log(Context *ctx, const char *what, uint32_t a, uint32_t b) {
    if (!dump_log) return;
    uint32_t main = mem_read32(ctx, HUB_MAIN_PTR);
    fprintf(dump_log, "%7.2f hub %s %X %X main %X\n", (now_ms() - dump_start) / 1000.0, what, a, b, main ? mem_read32(ctx, main + 0x17C) : 0);
    fflush(dump_log);
}

static int person_picked; /* the character chosen in CHARACTER SELECT, + 1 */
static void hub_data(Context *ctx) {
    static const uint8_t first[] = {0, 3, 6, 11, 16, 21};
    uint32_t save = mem_read32(ctx, SAVE_PTR), skills = mem_read32(ctx, SKILL_PTR);
    uint32_t missions = mem_read32(ctx, MISSION_PTR), medals = mem_read32(ctx, ACHIEVEMENT_PTR);
    if (!save || !skills || !missions || !medals) return;
    uint32_t who = person_picked ? (uint32_t)person_picked - 1 : mem_read8(ctx, save + 0x1C) & 15;
    zakuro_frontend_set(SLOT_HUB_CHARACTER, who | (uint32_t)mem_read8(ctx, save + 0x20 + who) << 8);
    uint32_t packed = 0;
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t skill = mem_read8(ctx, save + 0x30 + who * 3 + i), b = 31;
        if (skill < 30)
            b = skill | (mem_read32(ctx, skills + 0x24 + skill * 12) & 3) << 5 | (mem_read8(ctx, skills + 0x1C + skill * 12) ? 0x80u : 0);
        packed |= b << i * 8;
    }
    zakuro_frontend_set(SLOT_HUB_SKILLS, packed);
    uint32_t mission = hub_picked ? (uint32_t)hub_picked - 1 : mem_read16(ctx, missions + 0x18), level = mission >> 8, number = mission & 0xFF;
    uint32_t won = 0, star = 0, ranks = 0xFFFFu, best[2] = {0, 0};
    for (uint32_t i = 0; i < MEDALS; i++) won += mem_read8(ctx, medals + 0x26 + i) != 0;
    if (level < sizeof first && first[level] + number < 30) {
        uint32_t n = first[level] + number;
        for (uint32_t duo = 0; duo < 2; duo++)
            for (uint32_t c = 0; c < 16; c++) {
                uint32_t rank = mem_read8(ctx, save + 0x60 + duo * 0x1E0 + c * 0x1E + n);
                uint32_t score = mem_read32(ctx, save + 0x420 + duo * 0x780 + c * 0x78 + n * 4);
                if (rank <= 3) star = 1;
                if (score > best[duo]) best[duo] = score;
                if (c == who) ranks = (ranks & ~(0xFFu << duo * 8)) | rank << duo * 8;
            }
    }
    static uint32_t last_who = 99, last_mission = 0xFFFF;
    if (who != last_who || mission != last_mission) hub_log(ctx, "data", who, mission);
    last_who = who, last_mission = mission;
    zakuro_frontend_set(SLOT_HUB_MISSION, level | number << 8 | star << 16);
    zakuro_frontend_set(SLOT_HUB_RECORD, ranks | won << 16 | MEDALS << 24);
    zakuro_frontend_set(SLOT_HUB_SOLO, best[0]);
    zakuro_frontend_set(SLOT_HUB_DUO, best[1]);
}

/* MISSION SELECT (approved design: mock 8_hub_flows), drawn by launcher/src/menus/hub/select.rs.
 *
 * The flow's state 4 (cMerceMainMissionSelectState) makes a uGUI_MissionSelectSub at its +8, whose
 * update, vf8 0x4CCCF8, calls the step in the member pointer at +0x178 (+0x17C 0): 0x4CC798 the
 * levels, 0x4CC884 the missions of one; none while its animations play. It keeps its state in a
 * cMissionSelect_Union at +0x180: +0x138 what a step came to (1 Back, 2 chosen), +0x13C the chosen
 * button's animation while it plays, +0x1A8 the level focused (-1 Back), +0x1B0 how many there are
 * (6 once LV.EX is open), +0x1B4 the mission focused, +0x1B8 how many, +0x1E0 whether the DUO
 * record shows and +0x1E1 whether X switches it, +0x1E3 the top screen's pictures are turning.
 *
 * - Open: every mission opens at a value of sProgress (*0x8D58CC) +0x18 (0x5CF0A0): LV.1-3 at 0, 1,
 *   2; LV.4 at 3 but 4-5 at 4; LV.5 at 5 but 5-5 at 6; LV.EX at 7 but EX-9 at 8. A level closed is
 *   dim and says ACCESS DENIED when chosen, LV.EX isn't there at all; a mission closed isn't shown.
 * - The missions open on the one in use in its own level (sMission), on the first in the others.
 * - Stars: a mission w/ rank B or better by anyone, SOLO or DUO (0x4E7F44); a level w/ all of its
 *   missions starred, shown or not (0x4BBA9C).
 * - X switches SOLO / DUO on the missions DUO can play (0x5DA66C): 1-3, 2-3, 3-5 and all of LV.4,
 *   LV.5 and LV.EX. The orange ones (0x4BBB68: the last of LV.1-5) are something else.
 * - The records: each of the 8 characters' rank in its first outfit / in its second, "B / -"; a row
 *   is empty while neither is unlocked (sProgress +0x1C + character, + 8 for the second outfit).
 *   The high score is the best of everyone, in the mode shown (0x4E80E0).
 * - Up and down on the missions go to the next level's, A chooses, B goes back.
 * - X switches SOLO / DUO on the missions only (0x4CB47C: +0x180 + 0x1E0, sound 0x3C). Ours does it
 *   on the levels too, the same way; the game takes it from there, and as it goes to a mission w/o
 *   DUO (0x4CAE70) it goes back to SOLO.
 * - The missions w/o DUO records (0x5DA66C) can't be played in DUO: the host's MISSION START is
 *   greyed out on them (0x4C4270, 0x4C8100, 0x4C8178, 0x4C852C) and its mission choice refuses them
 *   (0x4CB5E4, "You cannot play this mission in Duo.").
 *
 * Ours gets all that in the slots below. The focus is moved as the main menu's is: the pad's
 * directions are kept from the game, where they lead is worked out here (closed levels are passed
 * over), and one real press from the place beside it takes the game there, w/ its sound. A press
 * while the game still moves waits for it. */
enum {
    SLOT_SELECT_STATE = 32, /* level | number << 4 | in use, the same << 8 | SELECT_* */
    SLOT_SELECT_LEVELS,     /* open, a bit each | stars << 8 | levels << 16 | missions << 24 */
    SLOT_SELECT_STARS,      /* the missions' stars, a bit each */
    SLOT_SELECT_OPEN,       /* the outfits unlocked, a bit each */
    SLOT_SELECT_SOLO,       /* the ranks, 2 words: a byte a character, first outfit | second << 4, 15 none */
    SLOT_SELECT_DUO = 38,
    SLOT_SELECT_BEST = 40, /* the best scores, SOLO and DUO */
    /* the launcher's request: what to focus, index + 1 | SELECT_AT_* << 8, and a press (OPT_*) << 16 */
    SLOT_SELECT_ASK = 42,
};
enum { SELECT_CARDS = 0x10000, SELECT_SHOWS_DUO = 0x20000, SELECT_HAS_DUO = 0x40000 };
enum { SELECT_AT_LEVEL = 1, SELECT_AT_MISSION, SELECT_AT_ENTER /* a mission, from the levels too */ };
#define PROGRESS_PTR 0x008D58CCu

static struct { uint32_t level, mission, press, enter, frames; } select_ask; /* index + 1 */

static const uint8_t level_first[] = {0, 3, 6, 11, 16, 21}, level_missions[] = {3, 3, 5, 5, 5, 9};

static uint32_t progress(Context *ctx) {
    uint32_t at = mem_read32(ctx, PROGRESS_PTR);
    return at ? mem_read32(ctx, at + 0x18) : 0;
}

static int level_open(Context *ctx, uint32_t level) {
    static const uint8_t opens[] = {0, 1, 2, 3, 5, 7};
    return level < 6 && progress(ctx) >= opens[level];
}

/* the missions shown in a level: without its last while that's closed */
static uint32_t level_shows(Context *ctx, uint32_t level) {
    static const uint8_t but_one[] = {0, 0, 0, 3, 5, 7};
    return level_missions[level] - (but_one[level] && progress(ctx) == but_one[level]);
}

/* DUO is off for now (the user, 2026-12-20; the launcher's hub.rs DUO_OFF): MISSION SELECT's X
 * switches nothing and the screen stays on SOLO (+0x360 0); the hub's DUO button can't be chosen */
#define DUO_OFF 1

/* whether a mission is played in DUO, as 0x5DA66C */
static int mission_duo(uint32_t level, uint32_t number) {
    return level < 6 && (level > 2 || number == level_missions[level] - 1u);
}

static int mission_star(Context *ctx, uint32_t save, uint32_t n) {
    for (uint32_t i = 0; i < 32; i++) if (mem_read8(ctx, save + 0x60 + i * 0x1E + n) <= 3) return 1;
    return 0;
}

/* the mission whose details show, level << 8 | number: on the levels the one in use, or the
 * level's first; sub: the game's screen, 0 before it's there */
static uint32_t select_shown(Context *ctx, uint32_t sub) {
    uint32_t used = mem_read16(ctx, mem_read32(ctx, MISSION_PTR) + 0x18), level = used >> 8, number = used & 0xFF;
    uint32_t at = sub ? mem_read32(ctx, sub + 0x328) : 6;
    if (at < 6) {
        if (at != level) number = 0;
        level = at;
        uint32_t focus = mem_read32(ctx, sub + 0x334);
        if (select_cards && mem_read32(ctx, sub + 0x178) == 0x004CC884u && focus < 9) number = focus;
    }
    return level << 8 | number;
}

static void select_data(Context *ctx, uint32_t sub) {
    uint32_t save = mem_read32(ctx, SAVE_PTR), missions = mem_read32(ctx, MISSION_PTR), unlocks = mem_read32(ctx, PROGRESS_PTR);
    if (!save || !missions || !unlocks) return;
    uint32_t used = mem_read16(ctx, missions + 0x18), shows = select_shown(ctx, sub), level = shows >> 8, number = shows & 0xFF;
    uint32_t flags = sub && select_cards ? SELECT_CARDS : 0;
    if (level > 5 || number >= level_missions[level]) return;
    uint32_t n = level_first[level] + number;
    if (mission_duo(level, number)) flags |= SELECT_HAS_DUO | (sub && mem_read8(ctx, sub + 0x360) ? SELECT_SHOWS_DUO : 0);
    uint32_t open = 0, level_stars = 0, stars = 0, outfits = 0, shown = level_shows(ctx, level);
    for (uint32_t i = 0; i < 6; i++) {
        open |= (uint32_t)level_open(ctx, i) << i;
        uint32_t all = 1;
        for (uint32_t m = 0; m < level_missions[i]; m++) {
            uint32_t star = (uint32_t)mission_star(ctx, save, level_first[i] + m);
            all &= star;
            if (i == level) stars |= star << m;
        }
        level_stars |= all << i;
    }
    for (uint32_t i = 0; i < 16; i++) outfits |= (uint32_t)(mem_read8(ctx, unlocks + 0x1C + i) != 0) << i;
    for (uint32_t mode = 0; mode < 2; mode++) {
        uint32_t ranks[2] = {0, 0}, best = 0;
        for (uint32_t c = 0; c < 16; c++) {
            uint32_t rank = mem_read8(ctx, save + 0x60 + mode * 0x1E0 + c * 0x1E + n);
            uint32_t score = mem_read32(ctx, save + 0x420 + mode * 0x780 + c * 0x78 + n * 4);
            uint32_t who = c & 7;
            ranks[who >> 2] |= (rank < 6 ? rank : 15) << ((who & 3) * 8 + (c >> 3) * 4);
            if (score > best) best = score;
        }
        zakuro_frontend_set(SLOT_SELECT_SOLO + mode * 2, ranks[0]);
        zakuro_frontend_set(SLOT_SELECT_SOLO + mode * 2 + 1, ranks[1]);
        zakuro_frontend_set(SLOT_SELECT_BEST + mode, best);
    }
    zakuro_frontend_set(SLOT_SELECT_LEVELS, open | level_stars << 8 | (level_open(ctx, 5) ? 6u : 5u) << 16 | shown << 24);
    zakuro_frontend_set(SLOT_SELECT_STARS, stars);
    zakuro_frontend_set(SLOT_SELECT_OPEN, outfits);
    zakuro_frontend_set(SLOT_SELECT_STATE, level | number << 4 | (used >> 8 & 15) << 8 | (used & 15) << 12 | flags);
}

/* the next open level from one, over the closed ones and round the ends */
static uint32_t next_level(Context *ctx, uint32_t from, uint32_t step) {
    uint32_t to = from;
    do to = (to + step) % 6;
    while (to != from && !level_open(ctx, to));
    return to;
}

/* before the screen's update: the pad and the launcher's requests, made the game's presses;
 * whether SOLO / DUO was switched here, which wants its sound */
static int select_input(Context *ctx, uint32_t sub) {
    uint32_t pad = mem_read32(ctx, PAD_PTR), ask = zakuro_frontend_take(SLOT_SELECT_ASK);
    if (!pad) return 0;
    uint32_t repeat = mem_read32(ctx, pad + 0xA0), pressed = mem_read32(ctx, pad + 0x94);
    mem_write32(ctx, pad + 0xA0, repeat & 0x0FFFFFFFu);
    mem_write32(ctx, pad + 0x94, pressed & ~(PAD_A | PAD_B | PAD_X));
    if (hub_picked || hub_back_ms) return 0;
    uint32_t step = mem_read32(ctx, sub + 0x17C) ? 0 : mem_read32(ctx, sub + 0x178);
    int cards = step == 0x004CC884u, levels = step == 0x004CC798u;
    uint32_t level = mem_read32(ctx, sub + 0x328), mission = mem_read32(ctx, sub + 0x334), count = mem_read32(ctx, sub + 0x338);
    uint32_t shows = select_shown(ctx, sub);
    int duo = mission_duo(shows >> 8, shows & 0xFF);
    /* on the levels nothing of the game's puts it back */
    if ((levels && !duo) || DUO_OFF) mem_write8(ctx, sub + 0x360, 0);
    uint32_t press = pressed & PAD_A ? OPT_A : pressed & PAD_B ? OPT_B : pressed & PAD_X && !DUO_OFF ? OPT_X : 0;
    /* from where the last request leads, so quick presses add up */
    uint32_t at_level = select_ask.level ? select_ask.level - 1 : level, at_mission = select_ask.mission ? select_ask.mission - 1 : mission;
    if (repeat & (PAD_UP_REPEAT | PAD_DOWN_REPEAT) && (levels || cards) && at_level < 6) {
        uint32_t to = next_level(ctx, at_level, repeat & PAD_UP_REPEAT ? 5 : 1);
        if (to != at_level) select_ask.level = to + 1, select_ask.mission = select_ask.press = select_ask.frames = 0;
    } else if (repeat & (PAD_LEFT_REPEAT | PAD_RIGHT_REPEAT) && cards && at_mission < count) {
        select_ask.mission = (at_mission + (repeat & PAD_LEFT_REPEAT ? count - 1 : 1)) % count + 1;
        select_ask.press = select_ask.frames = 0;
    }
    if (ask) {
        uint32_t index = ask & 0xFF, at = ask >> 8 & 0xFF;
        if (at == SELECT_AT_LEVEL) select_ask.level = index, select_ask.mission = 0;
        if (at >= SELECT_AT_MISSION) select_ask.mission = index, select_ask.enter = at == SELECT_AT_ENTER;
        select_ask.press = ask >> 16, select_ask.frames = 0;
        if (DUO_OFF && select_ask.press == OPT_X) select_ask.press = 0;
    }
    if (press) select_ask.press = press, select_ask.frames = 0;
    if (!select_ask.level && !select_ask.mission && !select_ask.press) return 0;
    if (++select_ask.frames > MOUSE_GIVE_UP) {
        memset(&select_ask, 0, sizeof select_ask);
        return 0;
    }
    if ((!levels && !cards) || mem_read32(ctx, sub + 0x180 + 0x13C) || (cards && mem_read8(ctx, sub + 0x180 + 0x1E3))) return 0;
    uint32_t way = 0, push = 0;
    if (select_ask.level) {
        uint32_t to = select_ask.level - 1;
        select_ask.level = 0;
        if (to != level && level_open(ctx, to)) {
            mem_write32(ctx, sub + 0x328, to ? to - 1 : 1);
            way = to ? PAD_DOWN_REPEAT : PAD_UP_REPEAT;
        }
    }
    if (!way && select_ask.mission) {
        uint32_t to = select_ask.mission - 1;
        if (levels) { /* to the missions first */
            if (select_ask.enter && to < level_shows(ctx, level)) push = PAD_A;
            else select_ask.mission = 0;
        } else {
            select_ask.mission = 0;
            if (to != mission && to < count) {
                mem_write32(ctx, sub + 0x334, to ? to - 1 : 1);
                way = to ? PAD_RIGHT_REPEAT : PAD_LEFT_REPEAT;
            }
        }
    }
    if (!way && !push && levels && select_ask.press == OPT_X) {
        select_ask.press = 0;
        if (!duo) return 0;
        mem_write8(ctx, sub + 0x360, !mem_read8(ctx, sub + 0x360));
        hub_log(ctx, "solo / duo", mem_read8(ctx, sub + 0x360), shows);
        return 1;
    }
    if (!way && !push && select_ask.press) {
        push = select_ask.press == OPT_A ? PAD_A : select_ask.press == OPT_B ? PAD_B : PAD_X;
        select_ask.press = 0;
    }
    if (way) mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | way);
    if (push) mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | push);
    hub_log(ctx, "select", way >> 28 | push >> 8, level << 8 | mission);
    return 0;
}

#define CUTIN_PTR 0x008B5C58u
static uint32_t cutin_message; /* the last message uGUI_CutIn showed */

/* CHARACTER SELECT (approved design: mock 8_hub_flows, flows 3 and 4), drawn by
 * launcher/src/menus/hub/person.rs.
 *
 * The flow's state 5 (cMerceMainCharacterSelectState) makes a uGUI_CharacterSelectSub at its +8,
 * whose update, vf8 0x4D0F00, calls the step in the member pointer at +0x178 (+0x17C 0), none
 * while its animations play: 0x4CE900 the characters, 0x4CE224 the weapon sets, 0x4CD60C the
 * skills. A step does nothing while the chosen button's animation (+0x2A4) plays, a message is up
 * or the top screen (+0x17C: 2 characters, 4 sets, 3 skills) isn't there yet.
 *
 * - Characters: +0x188 the one focused, 0-7 (-1 on the way out), +0x18C 1 for the second outfits,
 *   +0x18D the profile shows, +0x180 what was chosen (2 the sets, 4 the skills, 6 the character).
 *   A puts it on (0x4E7C2C, sound 9) and leaves, B leaves (3); Y (0x8000) goes to the other
 *   outfits (0x37), X (0x1000) the profile (0x37, 0x38), L (0x100) the sets, R (0x200) the skills.
 *   The last three need the one focused unlocked (sProgress +0x1C + character, + 8 for the second
 *   outfits). B leaves w/ the profile open too; Ours closes the profile first.
 * - Sets: +0x1B8 the one focused, +0x1C0 a byte each, whether the character may take it: its own
 *   and those bought (sProgress +0x2C). The others say ACCESS DENIED, and, while the one whose set
 *   it is is unlocked (the ninth always), the price (0x816AAC: 10, the ninth 15) and "Use Play
 *   Coins?", a message after the other: +0x1BC is how far that is, 0 not started, 2 the question
 *   next, 3 it's up, 4 and 5 the coins couldn't be used (messages 245, 247), 6 saving (the window
 *   at +0x184). Ours asks at once w/ the price above it, the rest is the game's: the answer, the
 *   coins taken, the set, the save.
 * - Skills: +0x199 1 on the slots, +0x190 which, else on the list, +0x194 which; +0x19A a byte
 *   each, owned and not in a slot of this character's. A on a slot goes to the list, on a skill
 *   puts it in the slot (0x13) and goes back; on the one in the slot already takes it out (0x14);
 *   one in another slot doesn't go (4). So no skill is in twice, and they don't swap.
 * - New ones: sSaveDataMerce +0x1E60 the characters, +0x1E64 the sets, +0x1E68 the skills, a bit
 *   each, cleared as their list opens.
 *
 * The messages are uGUI_CutIn's (+0x175 1 a message, 3 a question w/ +0x17C 1 on Yes, 0 on No,
 * where it starts; no B there, ours makes it No), but the save's: uSaveDataManager +0x13E 1
 * saving, 2 saved, waiting for A, others ask or say it failed, which the game's touch screen
 * still does.
 *
 * Ours gets all that in the slots below. Every press waits here till the game takes one; locked
 * ones are passed over, and the focus is moved as MISSION SELECT's is. From DUO it's the game's. */
enum {
    SLOT_PERSON_STATE = 45, /* focus, 0-15 | in use << 4 | screen << 8 | set << 12 | slot << 16 | skill << 20 (31 none) | PERSON_* */
    SLOT_PERSON_OPEN,       /* the characters unlocked, a bit each | new << 16 */
    SLOT_PERSON_SETS,       /* the sets to take | to buy << 9 | new << 18 | the one in use << 27 */
    SLOT_PERSON_SKILLS,     /* the skills in the slots, as SLOT_HUB_SKILLS */
    SLOT_PERSON_OWNED,      /* a bit each */
    SLOT_PERSON_NEW,
    SLOT_PERSON_LEVELS,     /* 2 words, 2 bits a skill */
    SLOT_PERSON_POINTS = 53, /* of the skill whose details show, and how many the next level takes | the Play Coins << 16 */
    SLOT_PERSON_MESSAGE = 55, /* the message, 0 none | PERSON_ASKS.. | the price << 20 */
    /* the launcher's requests: what to focus, index + 1 | PERSON_AT_* << 8, and a press (OPT_*) << 16 */
    SLOT_PERSON_ASK = 56,
    SLOT_PERSON_ANSWER = 57, /* the question's: 1 to No, 2 to Yes | OPT_A or OPT_B << 8 */
};
enum { PERSON_PROFILE = 1 << 25, PERSON_LEAVES = 1 << 26 };
enum { PERSON_ASKS = 0x10000, PERSON_ON_YES = 0x20000, PERSON_WAITS = 0x40000 /* it goes by itself */, PERSON_BUSY = 0x80000 /* more come */ };
enum { PEOPLE, SETS, SLOTS, SKILLS }; /* the screens, and PERSON_AT_* less 1 */
enum { OPT_PROFILE = 6, OPT_WEAPON, OPT_SKILL, OPT_COSTUME }; /* after OPT_* */
#define PAD_Y 0x8000u
#define PAD_L 0x100u
#define PAD_R 0x200u
#define PERSON_KEYS 2u /* zakuro_menu_input_mark: Q, F, Z and C are X, Y, L and R */
#define MEDAL_KEYS 4u  /* Q and E are L and R: the page before and the next */
#define PERSON_SUB_VTABLE 0x0087DD5Cu /* uGUI_CharacterSelectSub */
#define CUTIN_VTABLE 0x0087C204u
#define PERSON_NONE 31u

static int person_screen;            /* the one shown */
static int person_next = -1;         /* the one a press leads to, till the game is there */
static uint32_t person_next_frames;
static int sub_opens;                /* the hub is on its way to one of ours that queues presses, the flow's
                                      * state for it (5, or 7 MEDAL), and the game's screen isn't there yet */
static int person_answered;          /* the question got its answer, 1 No, 2 Yes; its box goes on for 0.5 s */
static int person_answering;         /* this frame's A in the pad is person_answer's, the player's presses: */
static uint32_t person_pressed;
static int person_left;              /* it's on its way out */
static int person_back;              /* the second outfits were reached from the first: back leads there, to it - 1 */
static int person_held;              /* a direction held since another screen came up */
static uint32_t person_focus;        /* the last one, for the way out */
static uint32_t person_new[3];       /* characters, sets, skills */
static struct { uint32_t kind, arg, frames; } person_queue[6];
static int person_queued;
enum { QUEUE_WAY = 1, QUEUE_FOCUS, QUEUE_PRESS, QUEUE_PAGE /* MEDAL's */ };

static int person_ours(Context *ctx) {
    return own_menus_on() && hub_flow && mem_read32(ctx, hub_flow + 0x20) == 5 && mem_read32(ctx, hub_flow + 0x24) != 6;
}

static uint32_t person_sub(Context *ctx) { return person_ours(ctx) ? mem_read32(ctx, hub_state(ctx, 5) + 8) : 0; }

static int person_open(Context *ctx, uint32_t who) {
    uint32_t unlocks = mem_read32(ctx, PROGRESS_PTR);
    return unlocks && who < 16 && mem_read8(ctx, unlocks + 0x1C + who) != 0;
}

/* a set: 0 neither, 1 to buy, 2 to take */
static int set_open(Context *ctx, uint32_t who, uint32_t set) {
    uint32_t unlocks = mem_read32(ctx, PROGRESS_PTR);
    if (!unlocks || set > 8) return 0;
    if ((set == (who & 7) && person_open(ctx, who)) || mem_read8(ctx, unlocks + 0x2C + set)) return 2;
    return set == 8 || person_open(ctx, set);
}

static int skill_owned(Context *ctx, uint32_t skill) {
    uint32_t skills = mem_read32(ctx, SKILL_PTR);
    return skills && skill < 30 && mem_read8(ctx, skills + 0x1C + skill * 12) != 0;
}

static uint32_t first_skill(Context *ctx) {
    for (uint32_t i = 0; i < 30; i++) if (skill_owned(ctx, i)) return i;
    return PERSON_NONE;
}

/* whether the box can be on one */
static int person_stands(Context *ctx, int screen, uint32_t who, uint32_t i) {
    switch (screen) {
    case PEOPLE: return i < 8 && person_open(ctx, (who & 8) | i);
    case SETS: return set_open(ctx, who, i) != 0;
    case SLOTS: return i < 3;
    default: return skill_owned(ctx, i);
    }
}

/* where a direction leads: along the rows as the game's, past the locked ones; up and down to the
 * next row w/ one, the nearest in it */
static uint32_t person_beside(Context *ctx, int screen, uint32_t who, uint32_t from, uint32_t way) {
    static const uint8_t counts[] = {8, 9, 3, 30}, widths[] = {4, 4, 1, 6};
    uint32_t count = counts[screen], width = widths[screen], rows = (count + width - 1) / width;
    if (from >= count) return from;
    if (way & (PAD_LEFT_REPEAT | PAD_RIGHT_REPEAT)) {
        if (screen == SLOTS) return from;
        uint32_t to = from;
        do to = (to + (way & PAD_LEFT_REPEAT ? count - 1 : 1)) % count;
        while (to != from && !person_stands(ctx, screen, who, to));
        return to;
    }
    /* the ninth set is under the middle */
    uint32_t column = screen == SETS && from == 8 ? 1 : from % width, row = from / width;
    for (uint32_t n = 1; n < rows; n++) {
        uint32_t there = (row + (way & PAD_UP_REPEAT ? rows - n : n)) % rows, best = from, off = 99;
        for (uint32_t i = there * width; i < count && i < (there + 1) * width; i++) {
            uint32_t at = screen == SETS && i == 8 ? column : i % width, away = at > column ? at - column : column - at;
            if (away < off && person_stands(ctx, screen, who, i)) best = i, off = away;
        }
        if (best != from) return best;
    }
    return from;
}

static int cutin_closed(Context *ctx) {
    uint32_t box = mem_read32(ctx, CUTIN_PTR);
    return !box || (mem_read8(ctx, box + 0x177) && !(mem_read32(ctx, box + 0x158) & 1));
}

/* the screen the game's step is for, -1 none takes input */
static int person_step(Context *ctx, uint32_t sub) {
    if (mem_read32(ctx, sub + 0x17C)) return -1;
    switch (mem_read32(ctx, sub + 0x178)) {
    case 0x004CE900: return PEOPLE;
    case 0x004CE224: return SETS;
    case 0x004CD60C: return mem_read8(ctx, sub + 0x199) ? SLOTS : SKILLS;
    default: return -1;
    }
}

static int person_ready(Context *ctx, uint32_t sub) {
    static const uint8_t tops[] = {2, 4, 3, 3};
    int step = person_step(ctx, sub);
    uint32_t top = mem_read32(ctx, HUB_MAIN_PTR);
    return step >= 0 && person_next < 0 && !person_left && !mem_read32(ctx, sub + 0x2A4) && !mem_read32(ctx, sub + 0x1BC)
        && cutin_closed(ctx) && top && mem_read32(ctx, top + 0x17C) == tops[step];
}

static uint32_t person_who(Context *ctx, uint32_t sub) {
    uint32_t save = mem_read32(ctx, SAVE_PTR), who = sub ? mem_read32(ctx, sub + 0x188) : 99;
    if (person_left) return person_focus;
    return who < 8 ? who | (mem_read8(ctx, sub + 0x18C) ? 8u : 0) : mem_read8(ctx, save + 0x1C) & 15;
}

static uint32_t skill_in(Context *ctx, uint32_t who, uint32_t slot) {
    uint32_t skill = mem_read8(ctx, mem_read32(ctx, SAVE_PTR) + 0x30 + who * 3 + slot);
    return skill < 30 ? skill : PERSON_NONE;
}

/* the skill focused in the list; the game opens it on the slot's, or on the first, locked or not */
static uint32_t person_skill(Context *ctx, uint32_t sub, uint32_t who) {
    uint32_t skill = mem_read32(ctx, sub + 0x194);
    if (skill_owned(ctx, skill)) return skill;
    skill = skill_in(ctx, who, mem_read32(ctx, sub + 0x190) % 3);
    return skill_owned(ctx, skill) ? skill : first_skill(ctx);
}

/* what message shows: PERSON_* | message */
static uint32_t person_message(Context *ctx, uint32_t sub) {
    uint32_t save = mem_read32(ctx, sub + 0x184), box = mem_read32(ctx, CUTIN_PTR);
    if (save) {
        uint32_t state = mem_read8(ctx, save + 0x13E), window = mem_read32(ctx, save + 0x144);
        uint32_t message = window ? mem_read32(ctx, window + 0x178) : 0;
        if (rem3d_save_retries()) return 0x166 | PERSON_WAITS;
        if (state == 1 && message < 0x1000) return message | PERSON_WAITS;
        if (state == 2 && message < 0x1000) return message;
        return 0;
    }
    uint32_t anim = box ? mem_read32(ctx, box + 0x188) : 0, kind = box ? mem_read8(ctx, box + 0x175) : 0;
    if (!anim || mem_read8(ctx, box + 0x177)) return 0;
    uint32_t playing = mem_read32(ctx, anim + 0xC);
    if (kind == 1 && playing != 2) return cutin_message;
    if (kind == 3 && playing != 0xC && !person_answered) return 0xF4 | PERSON_ASKS | (mem_read32(ctx, box + 0x17C) == 1 ? PERSON_ON_YES : 0);
    return 0;
}

/* ours shows its messages too, but for what the save asks or says went wrong */
static int person_hides_touch(Context *ctx, uint32_t unit, uint32_t vtable) {
    uint32_t sub = person_sub(ctx);
    if (!sub) return 0;
    uint32_t save = mem_read32(ctx, sub + 0x184), state = save ? mem_read8(ctx, save + 0x13E) : 0;
    if (save && unit == mem_read32(ctx, save + 0x144)) return state < 3 || state > 6;
    return vtable == PERSON_SUB_VTABLE || vtable == CUTIN_VTABLE;
}

/* sub: the game's screen, 0 before it's there */
static void person_data(Context *ctx, uint32_t sub) {
    uint32_t save = mem_read32(ctx, SAVE_PTR), skills = mem_read32(ctx, SKILL_PTR);
    if (!save || !skills) return;
    uint32_t who = person_who(ctx, sub), used = mem_read8(ctx, save + 0x1C) & 15;
    person_focus = who;
    if (!sub) person_screen = PEOPLE, person_next = -1;
    else {
        int step = person_step(ctx, sub);
        if (person_next >= 0 && (step == person_next || ++person_next_frames > 2 * MOUSE_GIVE_UP)) person_next = -1;
        if (person_next >= 0) step = person_next;
        if (step >= 0 && step != person_screen) person_screen = step, person_held = 1;
    }
    /* new ones are told once: kept while their list is up */
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t now = mem_read32(ctx, save + 0x1E60 + i * 4);
        int keep = i == 0 ? sub != 0 : person_screen != PEOPLE;
        person_new[i] = keep ? person_new[i] | now : now;
    }
    uint32_t open = 0, sets = 0, packed = 0, owned = 0, levels[2] = {0, 0};
    for (uint32_t i = 0; i < 16; i++) open |= (uint32_t)person_open(ctx, i) << i;
    for (uint32_t i = 0; i < 9; i++) {
        int may = set_open(ctx, who, i);
        sets |= may == 2 ? 1u << i : may ? 1u << (i + 9) : 0;
    }
    for (uint32_t i = 0; i < 30; i++) {
        owned |= (uint32_t)skill_owned(ctx, i) << i;
        levels[i / 15] |= (mem_read32(ctx, skills + 0x24 + i * 12) & 3) << i % 15 * 2;
    }
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t skill = skill_in(ctx, who, i);
        packed |= (skill == PERSON_NONE ? skill : skill | (mem_read32(ctx, skills + 0x24 + skill * 12) & 3) << 5 | (skill_owned(ctx, skill) ? 0x80u : 0)) << i * 8;
    }
    uint32_t set_used = mem_read8(ctx, save + 0x20 + who), set = sub ? mem_read32(ctx, sub + 0x1B8) : 0, slot = sub ? mem_read32(ctx, sub + 0x190) : 0;
    uint32_t arrived = sub && person_step(ctx, sub) == person_screen;
    if (set > 8 || (person_screen == SETS && !arrived)) set = set_used;
    if (slot > 2 || (person_screen == SLOTS && person_next == SLOTS && !mem_read32(ctx, sub + 0x2A4))) slot = 0;
    uint32_t skill = PERSON_NONE;
    if (sub && person_screen == SLOTS) skill = skill_in(ctx, who, slot);
    if (sub && person_screen == SKILLS) skill = person_skill(ctx, sub, who);
    uint32_t points = 0, next = 0;
    if (skill < 30) {
        uint32_t level = mem_read32(ctx, skills + 0x24 + skill * 12);
        points = mem_read32(ctx, skills + 0x20 + skill * 12);
        if (level < 2) next = mem_read32(ctx, 0x008179C8u + mem_read32(ctx, 0x008179E8u + skill * 4) * 8 + level * 4);
    }
    zakuro_frontend_set(SLOT_PERSON_OPEN, open | person_new[0] << 16);
    zakuro_frontend_set(SLOT_PERSON_SETS, sets | (person_new[1] & 0x1FF) << 18 | (set_used & 15) << 27);
    zakuro_frontend_set(SLOT_PERSON_SKILLS, packed);
    zakuro_frontend_set(SLOT_PERSON_OWNED, owned);
    zakuro_frontend_set(SLOT_PERSON_NEW, person_new[2]);
    zakuro_frontend_set(SLOT_PERSON_LEVELS, levels[0]);
    zakuro_frontend_set(SLOT_PERSON_LEVELS + 1, levels[1]);
    zakuro_frontend_set(SLOT_PERSON_POINTS, points);
    zakuro_frontend_set(SLOT_PERSON_POINTS + 1, next | rem3d_play_coins(ctx) << 16);
    uint32_t message = sub ? person_message(ctx, sub) : 0;
    if (!sub || !mem_read32(ctx, sub + 0x1BC)) person_answered = 0;
    else if (person_answered != 1) message |= PERSON_BUSY;
    if (message & PERSON_ASKS) message |= (uint32_t)mem_read8(ctx, 0x00816AACu + set) << 20;
    zakuro_frontend_set(SLOT_PERSON_MESSAGE, message);
    uint32_t state = who | used << 4 | (uint32_t)person_screen << 8 | set << 12 | slot << 16 | skill << 20
        | (sub && mem_read8(ctx, sub + 0x18D) && !person_left ? PERSON_PROFILE : 0) | (person_left ? PERSON_LEAVES : 0);
    static uint32_t last, last_message;
    if (state != last) hub_log(ctx, "person", state, sub ? mem_read32(ctx, sub + 0x178) : 0);
    if (message != last_message) hub_log(ctx, "person message", message, 0);
    last = state, last_message = message;
    zakuro_frontend_set(SLOT_PERSON_STATE, state);
}

static void person_ask(uint32_t kind, uint32_t arg) {
    if (person_queued == (int)(sizeof person_queue / sizeof *person_queue)) return;
    person_queue[person_queued].kind = kind, person_queue[person_queued].arg = arg;
    person_queue[person_queued++].frames = 0;
}

static void person_drop(int n) {
    for (int i = n; i < person_queued; i++) person_queue[i - n] = person_queue[i];
    person_queued -= n;
}

static void person_goes(int screen) { person_next = screen, person_next_frames = 0; }

/* puts the game's focus on one by one real press from the one before it */
static void person_move(Context *ctx, uint32_t sub, uint32_t pad, int screen, uint32_t to) {
    static const uint16_t fields[] = {0x188, 0x1B8, 0x190, 0x194};
    static const uint8_t counts[] = {8, 9, 3, 30};
    mem_write32(ctx, sub + fields[screen], to ? to - 1 : counts[screen] - 1u);
    mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | (screen == SLOTS ? PAD_DOWN_REPEAT : PAD_RIGHT_REPEAT));
}

/* where the box goes in the other outfits: back to the one it came from, the same character, the one
 * in use, any */
static uint32_t person_other(Context *ctx, uint32_t who) {
    uint32_t used = mem_read8(ctx, mem_read32(ctx, SAVE_PTR) + 0x1C) & 15, side = (who ^ 8) & 8;
    if (who & 8 && person_back) return (uint32_t)person_back - 1;
    if (person_open(ctx, side | (who & 7))) return who & 7;
    if ((used & 8) == side) return used & 7;
    for (uint32_t i = 0; i < 8; i++) if (person_open(ctx, side | i)) return i;
    return who & 7;
}

/* a press: the pad's bits for it, 0 none; sound: one to play here */
static uint32_t person_press(Context *ctx, uint32_t sub, int screen, uint32_t press, uint32_t *sound) {
    uint32_t who = person_who(ctx, sub);
    int open = person_open(ctx, who), profile = mem_read8(ctx, sub + 0x18D) != 0;
    switch (screen) {
    case PEOPLE:
        if (profile) { /* over the rest: its key, back and the costumes' close it */
            if (press == OPT_COSTUME) person_ask(QUEUE_PRESS, press);
            return press == OPT_B || press == OPT_PROFILE || press == OPT_COSTUME ? PAD_X : 0;
        }
        if (press == OPT_B && !(who & 8 && person_back)) {
            person_left = 1, hub_back_ms = now_ms();
            return PAD_B;
        }
        if (press == OPT_COSTUME || press == OPT_B) {
            mem_write32(ctx, sub + 0x188, person_other(ctx, who));
            person_back = who & 8 ? 0 : (int)who + 1;
            return PAD_Y;
        }
        if (!open) return 0;
        if (press == OPT_A) {
            person_picked = (int)who + 1, person_left = 1, hub_back_ms = now_ms();
            return PAD_A;
        }
        if (press == OPT_WEAPON) return person_goes(SETS), PAD_L;
        if (press == OPT_SKILL) return person_goes(SLOTS), PAD_R;
        return press == OPT_PROFILE ? PAD_X : 0;
    case SETS: {
        if (press == OPT_B) return person_goes(PEOPLE), PAD_B;
        if (press != OPT_A) return 0;
        int may = set_open(ctx, who, mem_read32(ctx, sub + 0x1B8));
        if (may == 2) return person_goes(PEOPLE), PAD_A;
        if (may == 1) mem_write32(ctx, sub + 0x1BC, 2), *sound = 9;
        return 0;
    }
    case SLOTS:
        if (press == OPT_B) return person_goes(PEOPLE), PAD_B;
        if (press != OPT_A || first_skill(ctx) == PERSON_NONE) return 0;
        return person_goes(SKILLS), PAD_A;
    default: {
        if (press == OPT_B) return person_goes(SLOTS), PAD_B;
        if (press != OPT_A) return 0;
        uint32_t skill = mem_read32(ctx, sub + 0x194), slot = mem_read32(ctx, sub + 0x190);
        /* one that's in another slot: the game says no, and stays */
        int elsewhere = 0;
        for (uint32_t i = 0; i < 3; i++) elsewhere |= i != slot && skill_in(ctx, who, i) == skill;
        if (!elsewhere) person_goes(SLOTS);
        return PAD_A;
    }
    }
}

/* the pad's presses, into the queue */
static void person_collect(Context *ctx, uint32_t pad, uint32_t repeat, uint32_t pressed) {
    /* one held since the last screen moves nothing here till it's let go */
    if (person_held && !(mem_read32(ctx, pad + 0x8C) & 0xF0000000u)) person_held = 0;
    static const uint32_t bits[][2] = {{PAD_A, OPT_A}, {PAD_B, OPT_B}, {PAD_X, OPT_PROFILE}, {PAD_Y, OPT_COSTUME}, {PAD_L, OPT_WEAPON}, {PAD_R, OPT_SKILL}};
    if (repeat >> 28 && !person_held) person_ask(QUEUE_WAY, repeat & 0xF0000000u);
    for (size_t i = 0; i < sizeof bits / sizeof *bits; i++) if (pressed & bits[i][0]) person_ask(QUEUE_PRESS, bits[i][1]);
}

/* at a game frame's start: ours shows 0.25 s after the hub's press, the game's screen comes 0.8 s
 * after it; what's pressed till then waits for it too. The pad still has the last frame's presses;
 * the same ones twice are a frame w/o a new reading */
static uint32_t person_was[2];
static void person_game_frame(Context *ctx) {
    person_answering = 0;
    uint32_t pad = sub_opens ? mem_read32(ctx, PAD_PTR) : 0;
    uint32_t now[2] = {pad ? mem_read32(ctx, pad + 0x8C) & 0xF0000000u : 0 /* the hub has its own way with +0xA0 */, pad ? mem_read32(ctx, pad + 0x94) : 0};
    if (pad) {
        person_collect(ctx, pad, now[0] & ~person_was[0], now[1] & ~person_was[1]);
        zakuro_menu_input_mark(sub_opens == 7 ? MEDAL_KEYS : PERSON_KEYS);
    }
    person_was[0] = now[0], person_was[1] = now[1];
}

/* before the screen's update: the pad's presses and the launcher's requests wait till it takes
 * one, then they're made the game's presses; returns a sound to play, 0 none */
static uint32_t person_input(Context *ctx, uint32_t sub) {
    uint32_t pad = mem_read32(ctx, PAD_PTR), ask = zakuro_frontend_take(SLOT_PERSON_ASK), sound = 0;
    sub_opens = 0;
    if (!pad || !mem_read32(ctx, SAVE_PTR)) return 0;
    /* a message's presses; after a No they wait for what's under it */
    if (person_answered != 1 && (!cutin_closed(ctx) || mem_read32(ctx, sub + 0x1BC))) {
        person_queued = 0;
        return 0;
    }
    uint32_t repeat = mem_read32(ctx, pad + 0xA0), pressed = person_answering ? person_pressed : mem_read32(ctx, pad + 0x94);
    mem_write32(ctx, pad + 0xA0, repeat & 0x0FFFFFFFu);
    mem_write32(ctx, pad + 0x94, pressed & ~(PAD_A | PAD_B | PAD_X | PAD_Y | PAD_L | PAD_R));
    if (person_left) {
        person_queued = 0;
        return 0;
    }
    person_collect(ctx, pad, repeat, pressed);
    if (ask) {
        uint32_t at = ask >> 8 & 0xFF, press = ask >> 16;
        if (at == SLOTS + 1 && person_screen == SKILLS) person_ask(QUEUE_PRESS, OPT_B); /* another slot from the list */
        if (at == SKILLS + 1 && person_screen == SLOTS) person_ask(QUEUE_PRESS, OPT_A); /* a skill for the slot */
        if (at) person_ask(QUEUE_FOCUS, ask & 0xFFFF);
        if (press) person_ask(QUEUE_PRESS, press);
    }
    if (!person_ready(ctx, sub)) {
        if (person_queued && ++person_queue[0].frames > MOUSE_GIVE_UP) person_queued = 0;
        return 0;
    }
    int screen = person_step(ctx, sub);
    uint32_t who = person_who(ctx, sub);
    if (screen == SKILLS && !skill_owned(ctx, mem_read32(ctx, sub + 0x194))) mem_write32(ctx, sub + 0x194, person_skill(ctx, sub, who));
    static const uint16_t fields[] = {0x188, 0x1B8, 0x190, 0x194};
    while (person_queued) {
        uint32_t kind = person_queue[0].kind, arg = person_queue[0].arg, at = mem_read32(ctx, sub + fields[screen]), to = at, push = 0;
        person_drop(1);
        if (kind == QUEUE_WAY) {
            /* the profile covers what it would change */
            if (screen != PEOPLE || !mem_read8(ctx, sub + 0x18D)) to = person_beside(ctx, screen, who, at, arg);
        } else if (kind == QUEUE_FOCUS) {
            if (arg >> 8 != (uint32_t)screen + 1) { /* another screen came up meanwhile: its press goes too */
                person_queued = 0;
                return 0;
            }
            to = (arg & 0xFF) - 1;
        } else push = person_press(ctx, sub, screen, arg, &sound);
        if (to != at && person_stands(ctx, screen, who, to)) {
            person_move(ctx, sub, pad, screen, to);
            hub_log(ctx, "person to", (uint32_t)screen, to);
            return 0;
        }
        if (push) mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | push);
        if (push || sound) {
            hub_log(ctx, "person press", (uint32_t)screen, arg);
            return sound;
        }
    }
    return 0;
}

/* before uGUI_CutIn's update, w/ its question up: B is No, and the launcher's answers */
static uint32_t answer_press, answer_frames;
static void person_answer(Context *ctx, uint32_t box, uint32_t pad) {
    uint32_t ask = zakuro_frontend_take(SLOT_PERSON_ANSWER), pressed = mem_read32(ctx, pad + 0x94);
    uint32_t anim = mem_read32(ctx, box + 0x188);
    if (!anim || mem_read8(ctx, box + 0x175) != 3 || mem_read8(ctx, box + 0x177) || mem_read32(ctx, anim + 0xC) == 0xC) {
        answer_press = 0;
        return;
    }
    if (ask & 0xFF && mem_read32(ctx, box + 0x17C) != (ask & 0xFF) - 1) mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | PAD_LEFT_REPEAT);
    if (!answer_press && ask >> 8) answer_press = ask >> 8, answer_frames = 0;
    else if (!answer_press && pressed & (PAD_A | PAD_B)) answer_press = pressed & PAD_B ? OPT_B : OPT_A, answer_frames = 0;
    if (!answer_press) return;
    if (++answer_frames > MOUSE_GIVE_UP) {
        answer_press = 0, person_answered = 0;
        return;
    }
    /* the one the mouse asked for takes this frame */
    if (ask & 0xFF && answer_frames == 1) return;
    if (answer_press == OPT_B) {
        mem_write32(ctx, box + 0x17C, 0);
        mem_write8(ctx, box + 0x180, 3); /* its sound, back */
    }
    person_answered = mem_read32(ctx, box + 0x17C) == 1 ? 2 : 1;
    person_answering = 1, person_pressed = answer_frames == 1 ? 0 : pressed;
    mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) & 0x0FFFFFFFu);
    mem_write32(ctx, pad + 0x94, (pressed & ~PAD_B) | PAD_A);
}

/* The hub's MEDAL (approved design: mock 8_hub_flows, flow 6), drawn by launcher/src/menus/hub/
 * medal.rs. The flow's state 7 has a uGUI_TrophySub at its +8: its update, vf8 0x4C0514, reads
 * the pad once its opening animation is done (+0x180), and not while a page's arrow plays (+0x184).
 * +0x178 is the page, 0 or 25, +0x17C the cell in it, 0-24. The directions stay in the page, round
 * its edges; L and R change it and keep the cell, a "no" sound where there's no page; B leaves; A
 * does nothing. A medal's kind is in the words at 0x81211C, 0-5: an iron, bronze, silver, gold,
 * rayed gold and pink star; the bytes at 0x8121E4 say which are secret: "?" and "Not acquired."
 * (trophy_name_51, trophy_pro_51) till they're won.
 *
 * As in CHARACTER SELECT the presses queue till the game takes one, and a medal the mouse is on is
 * reached by one real press from the one before it. */
enum { SLOT_MEDAL_STATE = 58 /* MEDAL_SHOWN | page << 8 | cell */, SLOT_MEDAL_WON /* 2 words, a bit a medal */, SLOT_MEDAL_WON_2,
    SLOT_MEDAL_ASK /* the launcher's: cell + 1 | (page + 1) << 8 */, SLOT_MEDAL_PAGE /* page + 1 */ };
#define MEDAL_SHOWN 0x10000u
#define MEDALS_PAGE 25u
static int medal_left; /* it's on its way out */

static int medal_ours(Context *ctx) { return own_menus_on() && hub_flow && mem_read32(ctx, hub_flow + 0x20) == 7; }

static uint32_t medal_sub(Context *ctx) { return medal_ours(ctx) ? mem_read32(ctx, hub_state(ctx, 7) + 8) : 0; }

/* sub: the game's screen, 0 before it's there: it opens on the first medal */
static void medal_data(Context *ctx, uint32_t sub) {
    uint32_t medals = mem_read32(ctx, ACHIEVEMENT_PTR), won[2] = {0, 0};
    if (!medals) return;
    for (uint32_t i = 0; i < MEDALS; i++) won[i / 32] |= (uint32_t)(mem_read8(ctx, medals + 0x26 + i) != 0) << i % 32;
    uint32_t page = sub && mem_read32(ctx, sub + 0x178) ? 1 : 0, cell = sub ? mem_read32(ctx, sub + 0x17C) % MEDALS_PAGE : 0;
    zakuro_frontend_set(SLOT_MEDAL_WON, won[0]);
    zakuro_frontend_set(SLOT_MEDAL_WON_2, won[1]);
    zakuro_frontend_set(SLOT_MEDAL_STATE, MEDAL_SHOWN | page << 8 | cell);
}

/* before the screen's update, as person_input */
static void medal_input(Context *ctx, uint32_t sub) {
    uint32_t pad = mem_read32(ctx, PAD_PTR), ask = zakuro_frontend_take(SLOT_MEDAL_ASK), page_ask = zakuro_frontend_take(SLOT_MEDAL_PAGE);
    sub_opens = 0;
    if (!pad) return;
    uint32_t repeat = mem_read32(ctx, pad + 0xA0), pressed = mem_read32(ctx, pad + 0x94);
    mem_write32(ctx, pad + 0xA0, repeat & 0x0FFFFFFFu);
    mem_write32(ctx, pad + 0x94, pressed & ~(PAD_A | PAD_B | PAD_X | PAD_Y | PAD_L | PAD_R));
    if (medal_left) {
        person_queued = 0;
        return;
    }
    person_collect(ctx, pad, repeat, pressed);
    if (page_ask) {
        /* the wheel spins on while the game is busy: once will do */
        uint32_t i = person_queued ? person_queued - 1 : 0;
        if (!person_queued || person_queue[i].kind != QUEUE_PAGE || person_queue[i].arg != page_ask - 1) person_ask(QUEUE_PAGE, page_ask - 1);
    }
    if (ask) {
        /* the mouse went on: only the last one */
        if (person_queued && person_queue[person_queued - 1].kind == QUEUE_FOCUS) person_queued--;
        person_ask(QUEUE_FOCUS, ask);
    }
    uint32_t top = mem_read32(ctx, HUB_MAIN_PTR);
    if (!mem_read8(ctx, sub + 0x180) || mem_read32(ctx, sub + 0x184) || !top || mem_read32(ctx, top + 0x17C) != 6) {
        if (person_queued && ++person_queue[0].frames > MOUSE_GIVE_UP) person_queued = 0;
        return;
    }
    while (person_queued) {
        uint32_t kind = person_queue[0].kind, arg = person_queue[0].arg, page = mem_read32(ctx, sub + 0x178) ? 1 : 0, push = 0;
        person_drop(1);
        if (kind == QUEUE_WAY) {
            hub_log(ctx, "medal way", arg, mem_read32(ctx, sub + 0x17C));
            mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | arg);
            return;
        }
        if (kind == QUEUE_FOCUS) {
            uint32_t to = (arg & 0xFF) - 1;
            if (arg >> 8 != page + 1 || to >= MEDALS_PAGE || to == mem_read32(ctx, sub + 0x17C)) continue;
            mem_write32(ctx, sub + 0x17C, (to + MEDALS_PAGE - 1) % MEDALS_PAGE);
            mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | PAD_RIGHT_REPEAT);
            hub_log(ctx, "medal to", page, to);
            return;
        }
        if (kind == QUEUE_PAGE) push = arg == page ? 0 : arg ? PAD_R : PAD_L;
        else push = arg == OPT_B ? PAD_B : arg == OPT_WEAPON ? PAD_L : arg == OPT_SKILL ? PAD_R : 0;
        if (!push) continue;
        if (push == PAD_B) medal_left = 1, person_queued = 0;
        mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | push);
        hub_log(ctx, "medal press", push, page);
        return;
    }
}

/* As the main menu opens after a mission that opened a level, 0x4C1A80 has uGUI_CutIn (*0x8B5C58,
 * the message box of the hub) say "Access to Mission Level 3 has been granted." (0x4BAE38, message
 * 763-766 for LV.2-5, 761 for LV.EX; of several, the last one called stays), and the menu waits for
 * an A or a B to close it. Ours covers that box, so the launcher draws the message. +0x175 isn't 0
 * from then on, +0x177 is 1 once it closed, the animation +0x188 -> +0xC is 2 while it closes.
 * The launcher's clicks go into the pad right before the box reads it: from the frame's start
 * (aim_game_frame) they are lost, the pad is read after that. */
enum { SLOT_HUB_NOTICE = 43 /* the level + 1, 0 none */, SLOT_HUB_NOTICE_CLOSE = 44 };
static uint32_t notice_level;
RECOMP_OVERRIDE(0x004BAE38) { /* uGUI_CutIn: a message with one button (box, message, sound) */
    uint32_t message = cutin_message = ctx->r[1];
    notice_level = message >= 763 && message <= 766 ? message - 761 : message == 761 ? 6 : 0;
    TAIL_CALL(RECOMP_ORIGINAL(0x004BAE38));
}

/* what loading.c asks of the menus */
#define SCREEN_IDLE 3 /* game frames: it still draws */
#define TITLE_ASKS 0x10 /* the title's state while NEW GAME's question is up */
int rem3d_own_menus(void) { return own_menus_on(); }
uint64_t rem3d_now_ms(void) { return now_ms(); }
void rem3d_hub_data(Context *ctx) { hub_data(ctx); }
uint32_t rem3d_title_asks(Context *ctx) {
    return title_idle < SCREEN_IDLE && mem_read8(ctx, title_unit + 0x17C) == TITLE_ASKS ? mem_read32(ctx, CUTIN_PTR) : 0;
}
int rem3d_save_over(Context *ctx) {
    return option_idle_for < SCREEN_IDLE || person_ours(ctx) || (title_idle < SCREEN_IDLE && mem_read8(ctx, title_unit + 0x17C) >= 8);
}
int rem3d_person_saves(Context *ctx, uint32_t manager) {
    uint32_t sub = person_sub(ctx);
    return sub && mem_read32(ctx, sub + 0x184) == manager;
}

RECOMP_OVERRIDE(0x004BB25C) { /* uGUI_CutIn::vf8 */
    if (own_menus_on() && ctx->r[0] == rem3d_title_asks(ctx)) rem3d_new_game_asks(ctx, ctx->r[0]);
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (pad && person_ours(ctx)) person_answer(ctx, ctx->r[0], pad);
    if (zakuro_frontend_take(SLOT_HUB_NOTICE_CLOSE) && (notice_level || person_ours(ctx)) && pad) mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | PAD_A);
    TAIL_CALL(RECOMP_ORIGINAL(0x004BB25C));
}

static void hub_notice_frame(Context *ctx) {
    uint32_t box = own_menus_on() && hub_flow && mem_read32(ctx, hub_flow + 0x20) == 1 ? mem_read32(ctx, CUTIN_PTR) : 0;
    uint32_t anim = box ? mem_read32(ctx, box + 0x188) : 0;
    int up = anim && mem_read8(ctx, box + 0x175) == 1 && !mem_read8(ctx, box + 0x177) && mem_read32(ctx, anim + 0xC) != 2;
    zakuro_frontend_set(SLOT_HUB_NOTICE, up ? notice_level : 0);
}

/* what of it shows, each time the top screen updates */
static uint32_t hub_top; /* the top unit's, the update before */
static void hub_show(Context *ctx) {
    static uint32_t last;
    uint32_t main_state = hub_state(ctx, 1);
    if (!main_state) return;
    uint32_t up = mem_read32(ctx, hub_flow + 0x20), before = mem_read32(ctx, hub_flow + 0x24);
    uint32_t top_unit = mem_read32(ctx, HUB_MAIN_PTR), top = top_unit ? mem_read32(ctx, top_unit + 0x17C) : 0;
    uint32_t phase = HUB_NONE, focus = HUB_START;
    uint64_t now = now_ms();
    if (up == 1) {
        uint32_t sub = mem_read32(ctx, main_state + 8), step = mem_read32(ctx, main_state + 0xC);
        uint32_t state = sub ? mem_read32(ctx, sub + 0x178) : 0;
        if (sub) focus = hub_focus(ctx, sub);
        if (step >= 2 || (sub && mem_read32(ctx, sub + 0x188)) || state >= 5 || focus == HUB_BACK) hub_left = 1;
        phase = hub_left ? focus == HUB_MISSION ? HUB_SELECT : focus == HUB_CHARACTER ? HUB_PERSON : focus == HUB_MEDAL ? HUB_MEDALS : HUB_LEAVING : step == 1 && state == 4 ? HUB_READY : HUB_OPENING;
    } else if (select_ours(ctx)) {
        focus = HUB_MISSION;
        phase = hub_picked || hub_back_ms ? HUB_OPENING : HUB_SELECT;
    } else if (person_ours(ctx)) {
        focus = HUB_CHARACTER;
        phase = person_left ? HUB_OPENING : HUB_PERSON;
    } else if (medal_ours(ctx)) {
        focus = HUB_MEDAL;
        phase = medal_left ? HUB_OPENING : HUB_MEDALS;
    } else if (up == 5 || up == 6) {
        static const uint8_t opened_by[] = {HUB_CHARACTER, HUB_DUO};
        focus = opened_by[up - 5];
        if (up == 5 && hub_top == 2 && !top && !mem_read8(ctx, top_unit + 0x188)) hub_back_ms = now;
        if (hub_back_ms && now - hub_back_ms < HUB_WAIT_MS) phase = HUB_OPENING;
        else if (!hub_sub_drawn && now - hub_flow_ms < HUB_WAIT_MS) phase = HUB_LEAVING;
    }
    hub_top = top;
    if (up == 1 && (phase == HUB_PERSON || phase == HUB_MEDALS) && !sub_opens) sub_opens = phase == HUB_PERSON ? 5 : 7, person_held = 1, person_queued = 0;
    uint32_t value = phase | focus << 8 | (up == 1 && before < 4 ? HUB_FROM_BLACK : 0);
    if (value != last) hub_log(ctx, "shows", value, up);
    last = value;
    hub_data(ctx); /* in the sub-screens too: the launcher gets the pictures ready */
    if (up == 1 || select_ours(ctx)) {
        select_data(ctx, up == 1 ? 0 : mem_read32(ctx, hub_state(ctx, 4) + 8));
        zakuro_menu_input_mark(sub_opens == 7 ? MEDAL_KEYS : sub_opens ? PERSON_KEYS : 0);
    }
    if (up == 1 || person_ours(ctx)) person_data(ctx, up == 1 ? 0 : person_sub(ctx));
    if (up == 1 || medal_ours(ctx)) medal_data(ctx, up == 1 ? 0 : medal_sub(ctx));
    if (person_ours(ctx) || medal_ours(ctx)) zakuro_menu_input_mark(phase == HUB_PERSON ? PERSON_KEYS : phase == HUB_MEDALS ? MEDAL_KEYS : 0);
    zakuro_frontend_set(SLOT_HUB_STATE, value);
    zakuro_frontend_set(SLOT_HUB_SHOWN, ++hub_frames);
}

/* the launcher's requests */
static struct { uint32_t button, press, frames; } hub_ask; /* button + 1 */

static void hub_input(Context *ctx, uint32_t sub) {
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    uint32_t focus_ask = zakuro_frontend_take(SLOT_HUB_FOCUS), press_ask = zakuro_frontend_take(SLOT_HUB_PRESS);
    if (!pad) return;
    uint32_t repeat = mem_read32(ctx, pad + 0xA0);
    uint32_t way = repeat >> 28;
    mem_write32(ctx, pad + 0xA0, repeat & 0x0FFFFFFFu);
    if (mem_read32(ctx, sub + 0x178) != 4 || mem_read32(ctx, sub + 0x188)) {
        memset(&hub_ask, 0, sizeof hub_ask);
        return;
    }
    if (way) zakuro_frontend_set(SLOT_HUB_MOVES, ++hub_moves << 4 | way);
    if (focus_ask && !hub_ask.press) hub_ask.button = focus_ask, hub_ask.frames = 0;
    if (press_ask) hub_ask.button = press_ask >> 8, hub_ask.press = press_ask & 0xFF, hub_ask.frames = 0;
    if (!hub_ask.button && !hub_ask.press) return;
    if (hub_ask.button > HUB_BACK || ++hub_ask.frames > MOUSE_GIVE_UP) {
        memset(&hub_ask, 0, sizeof hub_ask);
        return;
    }
    if (hub_ask.button && hub_focus(ctx, sub) != hub_ask.button - 1) {
        /* from the button beside it, and which way */
        static const struct { uint32_t from, bit; } steps[] = {
            [HUB_START] = {0x0F, PAD_UP_REPEAT}, [HUB_MISSION] = {0x0D, PAD_RIGHT_REPEAT},
            [HUB_CHARACTER] = {0x0F, PAD_LEFT_REPEAT}, [HUB_DUO] = {0x0E, PAD_RIGHT_REPEAT},
            [HUB_MEDAL] = {0x0F, PAD_RIGHT_REPEAT},
        };
        mem_write32(ctx, sub + 0x17C, steps[hub_ask.button - 1].from);
        mem_write32(ctx, pad + 0xA0, mem_read32(ctx, pad + 0xA0) | steps[hub_ask.button - 1].bit);
        hub_log(ctx, "focus", hub_ask.button - 1, 0);
        return;
    }
    if (hub_ask.press) mem_write32(ctx, pad + 0x94, mem_read32(ctx, pad + 0x94) | (hub_ask.press == OPT_B ? PAD_B : PAD_A));
    hub_log(ctx, "press", hub_ask.button, hub_ask.press);
    memset(&hub_ask, 0, sizeof hub_ask);
}

RECOMP_OVERRIDE(0x004C1C20) { /* uGUI_MainMenuSub::vf8, its update */
    if (own_menus_on()) hub_input(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004C1C20));
}

RECOMP_OVERRIDE(0x004CCCF8) { /* uGUI_MissionSelectSub::vf8, its update */
    if (sound_call.at == 0x004CCCF8u) sound_call_back(ctx); /* the host had taken over, see sound_call */
    else if (select_ours(ctx) && select_input(ctx, ctx->r[0]) && mem_read32(ctx, SOUND_PTR) && unit_sound(ctx, 0x004CCCF8u, ctx->r[0], 0x3C) == RECOMP_STOPPED) return RECOMP_STOPPED;
    TAIL_CALL(RECOMP_ORIGINAL(0x004CCCF8));
}

RECOMP_OVERRIDE(0x004D0F00) { /* uGUI_CharacterSelectSub::vf8, its update */
    if (sound_call.at == 0x004D0F00u) sound_call_back(ctx); /* the host had taken over, see sound_call */
    else if (person_ours(ctx)) {
        uint32_t sound = person_input(ctx, ctx->r[0]);
        if (sound && mem_read32(ctx, SOUND_PTR) && unit_sound(ctx, 0x004D0F00u, ctx->r[0], sound) == RECOMP_STOPPED) return RECOMP_STOPPED;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004D0F00));
}

RECOMP_OVERRIDE(0x004C0514) { /* uGUI_TrophySub::vf8, its update */
    if (medal_ours(ctx)) medal_input(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004C0514));
}

RECOMP_OVERRIDE(0x004CA6B0) { /* uGUI_MainMenuMain::vf8, its update */
    if (own_menus_on()) hub_show(ctx);
    TAIL_CALL(RECOMP_ORIGINAL(0x004CA6B0));
}

/* aMerceMain::vf8, its update: the flow is at its +0x1C (+4 not 0 while it runs). A state saved before the overrides'
 * memory went into them says nothing of the hub it was made in, so it's found here (REMEMBER, aim.c) */
static int hub_looked; /* 0: nothing said yet whether the hub is up */
RECOMP_OVERRIDE(0x004E40A8) {
    uint32_t flow = ctx->r[0] + 0x1C;
    if (!hub_looked && mem_read32(ctx, flow + 4)) {
        hub_looked = 1;
        uint32_t states = mem_read32(ctx, flow + 0x18), first = states ? mem_read32(ctx, states + 4) : 0;
        if (first && mem_read32(ctx, first) == HUB_STATE_VTABLE && mem_read32(ctx, flow + 0x20) != 2) hub_flow = flow, hub_log(ctx, "found", mem_read32(ctx, flow + 0x20), 0);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004E40A8));
}

RECOMP_OVERRIDE(0x004E4994) { /* a flow changes state (the flow, the state) */
    uint32_t states = mem_read32(ctx, ctx->r[0] + 0x18), first = states ? mem_read32(ctx, states + 4) : 0;
    if (first && mem_read32(ctx, first) == HUB_STATE_VTABLE) {
        hub_log(ctx, "flow", mem_read32(ctx, ctx->r[0] + 0x20), ctx->r[1]);
        hub_left = hub_sub_drawn = hub_picked = select_cards = 0;
        person_picked = person_left = person_back = medal_left = 0;
        if (!sub_opens || ctx->r[1] != (uint32_t)sub_opens) sub_opens = person_queued = 0, person_held = 1;
        memset(&select_ask, 0, sizeof select_ask);
        hub_back_ms = 0;
        hub_flow_ms = now_ms();
        hub_looked = 1;
        hub_flow = ctx->r[1] == 2 ? 0 : ctx->r[0];
        if (!hub_flow && own_menus_on()) {
            zakuro_frontend_set(SLOT_HUB_STATE, HUB_NONE);
            zakuro_frontend_set(SLOT_HUB_SHOWN, ++hub_frames);
        }
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004E4994));
}

/* the game's sounds (that, id, owner): logged while REM3D_MENU_DUMP logs, so a
 * test run shows which played and from where (lr). Ids seen in the menus: title
 * 0xD move, 0xE decide, 0xC back; options 5 move, 8 decide, 3 back, 0x2E an
 * SFX volume step (BGM steps play none, whatever the input). A call can log
 * twice in one frame (seen once, unexplained; probably the host resuming it at
 * its first block, which comes thru here again). */
RECOMP_OVERRIDE(0x005AC1D8) {
    rem3d_pause_sound(ctx);
    if (dump_log) {
        fprintf(dump_log, "%7.2f game sound %X owner %08X from %08X\n", (now_ms() - dump_start) / 1000.0, ctx->r[1], ctx->r[2], ctx->r[14]);
        fflush(dump_log);
    }
    switch (ctx->r[14]) { /* a hub sub-screen starts to leave, see the hub's notes */
    case 0x004CB688: /* owner: the screen's cMissionSelect_Union */
        hub_picked = 1 + (int)(mem_read32(ctx, ctx->r[2] + 0x1A8) << 8 | mem_read32(ctx, ctx->r[2] + 0x1B4));
        break;
    case 0x004CAE1C: select_cards = 1; break; /* a level chosen */
    case 0x004CB544: select_cards = 0; break; /* back to the levels */
    case 0x004CAD3C: case 0x004C4FA8: hub_back_ms = now_ms(); break;
    case 0x004AF8E0: case 0x004AF9E0: continue_answered = 1; /* "Continue?", by itself or by the player */
    }
    if (rem3d_save_sound(ctx) || rem3d_results_sound(ctx)) RETURN_TO(ctx->r[14]);
    TAIL_CALL(RECOMP_ORIGINAL(0x005AC1D8));
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
void zakuro_state_time(const char *name, uint64_t *at, uint64_t (*now)(void));
#define REMEMBER(what) zakuro_state_memory("menus." #what, &what, sizeof what)
#define REMEMBER_TIME(what) zakuro_state_time("menus." #what, &what, now_ms)
void menus_remember(void) {
    REMEMBER(hub_sub_drawn); REMEMBER_TIME(cockpit_ms); REMEMBER(pause_unit); REMEMBER(pause_idle); REMEMBER(pause_blank);
    REMEMBER(pause_level); REMEMBER(pause_list); REMEMBER(pause_list_idle); REMEMBER(continue_up); REMEMBER(continue_drawn);
    REMEMBER(continue_age); REMEMBER(continue_idle); REMEMBER(continue_answered); REMEMBER(continue_after);
    REMEMBER(title_unit); REMEMBER(title_idle); REMEMBER(option_idle_for); REMEMBER(black_shown); REMEMBER(black_from);
    REMEMBER(black_gone); REMEMBER(title_frames); REMEMBER(options_seen); REMEMBER(mouse); REMEMBER(quit_last_state);
    REMEMBER(quit_asks); REMEMBER(sound_call); REMEMBER(options_wait); REMEMBER(recomp_row); REMEMBER(recomp_asks);
    REMEMBER(recomp_unit); REMEMBER(option_frames); REMEMBER(hub_flow); REMEMBER(option_ask); REMEMBER(hub_left);
    REMEMBER_TIME(hub_flow_ms); REMEMBER_TIME(hub_back_ms); REMEMBER(hub_picked); REMEMBER(select_cards); REMEMBER(hub_frames);
    REMEMBER(hub_moves); REMEMBER(person_picked); REMEMBER(select_ask); REMEMBER(cutin_message); REMEMBER(person_screen);
    REMEMBER(person_next); REMEMBER(person_next_frames); REMEMBER(sub_opens); REMEMBER(person_answered);
    REMEMBER(person_answering); REMEMBER(person_pressed); REMEMBER(person_left); REMEMBER(person_back); REMEMBER(person_held);
    REMEMBER(person_focus); REMEMBER(person_new); REMEMBER(person_queue); REMEMBER(person_queued); REMEMBER(person_was);
    REMEMBER(answer_press); REMEMBER(answer_frames); REMEMBER(medal_left); REMEMBER(notice_level); REMEMBER(hub_top);
    REMEMBER(hub_looked); REMEMBER(hub_ask);
}
