/* Single-screen HUD (roadmap M4.2).
 *
 * In a mission the touch screen holds the weapon and item grid, the three
 * skill slots and the minimap. The minimap is shown on the top screen as well,
 * a live copy of that part of the touch screen that zakuro draws over the top
 * one (zakuro_screen_overlay_*, patches/0003). The skill slots were copied up
 * too, under the score, till the port's inventory grid (Tab, inventory.c) had
 * them (the user, 2026-12-20: "we don't need them in the main screen anymore").
 * The grid stays on the touch screen, which still comes up on demand.
 *
 * They show while the touch screen holds the mission's HUD (uGUI_CockpitSub
 * draws) and nothing else: in play every other unit draws no objects there, so
 * one that does (the pause and what opens from it, "Continue?", loading) covers
 * the HUD, and the copies would show a piece of it. They fade, in game frames.
 * The pause is a wipe from the left that reaches the pieces' part of the touch
 * screen some 10 frames after it first draws: they are gone by then.
 *
 * Places are in the top screen's pixels, 240 high and, at 16:9, 426.67 wide; a
 * negative left counts from the right edge.
 * REM3D_SINGLE_SCREEN=0 turns them off.
 */
#include <stdlib.h>

#include "overrides.h"

/* zakuro, see crates/zakuro/src/lib.rs */
void zakuro_screen_overlay_set(uint32_t index, float from_x, float from_y, float from_w, float from_h,
                               float to_x, float to_y, float to_w, float to_h, float opacity);
void zakuro_screen_overlay_mark(void);

#define COCKPIT_SUB_VTABLE 0x0087B994u /* uGUI_CockpitSub, the mission's touch-screen HUD */
#define OPACITY 0.85f
#define FADE_OUT 8  /* game frames, less than the pause's wipe takes to get there */
#define FADE_IN 12
#define UNCOVERED 3 /* frames after the last other unit drew: the picture without it is on screen */
#define HUD_IDLE 3  /* frames the HUD may go without drawing */

static int state;         /* 0 not set up, 1 on, -1 off */
static int hud_idle = HUD_IDLE, covered_idle; /* frames since the HUD, another unit drew */
static float level;       /* how much the pieces show, 0 to 1 */

static void set_up(void) {
    const char *env = getenv("REM3D_SINGLE_SCREEN");
    state = env && *env == '0' ? -1 : 1;
}

static void place(float opacity) {
    /* the minimap, top right, its right edge lined up with the message box under it */
    zakuro_screen_overlay_set(0, 162.1f, 41.5f, 156.2f, 155.7f, -80.0f, 2.2f, 60.0f, 59.8f, opacity);
    /* the skill slots, under the score, centred on it: no more (the grid has them) */
    zakuro_screen_overlay_set(1, 201.6f, 1.5f, 117.1f, 37.1f, 36.7f, 29.8f, 53.3f, 16.9f, 0.0f);
}

/* widescreen.c: the map is a part of the top screen */
int rem3d_map_on_top(void) {
    if (!state) set_up();
    return state > 0;
}

/* menus.c: a unit other than the mission's HUD drew objects on the touch screen */
void rem3d_hud_covered(void) {
    covered_idle = 0;
}

/* menus.c: none of the pieces shows, so the touch screen may do without the HUD */
int rem3d_hud_pieces_gone(void) {
    return state < 0 || level <= 0.0f;
}

/* every game frame (aim.c's aim_game_frame) */
void hud_pieces_frame(void) {
    static float placed;
    if (!state) set_up();
    if (state < 0) return;
    int show = hud_idle < HUD_IDLE && covered_idle >= UNCOVERED;
    level += show ? 1.0f / FADE_IN : -1.0f / FADE_OUT;
    level = level < 0.0f ? 0.0f : level > 1.0f ? 1.0f : level;
    if (hud_idle < HUD_IDLE) hud_idle++;
    if (covered_idle < UNCOVERED) covered_idle++;
    if (level != placed) place(OPACITY * level);
    placed = level;
    if (level > 0.0f) zakuro_screen_overlay_mark();
}

/* called by the GUI layer setup (widescreen.c) for every GUI unit it draws */
/* menus.c: every GUI unit drawn, for the menus we draw ourselves */
void rem3d_menu_unit_drawn(Context *ctx, uint32_t unit);
/* lessons.c: the same, for the instructor's lines */
void lessons_unit(Context *ctx, uint32_t unit);

void rem3d_gui_unit_drawn(Context *ctx, uint32_t unit) {
    rem3d_menu_unit_drawn(ctx, unit);
    lessons_unit(ctx, unit);
    if (mem_read32(ctx, unit) == COCKPIT_SUB_VTABLE) hud_idle = 0;
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
#define REMEMBER(what) zakuro_state_memory("single_screen." #what, &what, sizeof what)
void single_screen_remember(void) {
    REMEMBER(hud_idle); REMEMBER(covered_idle); REMEMBER(level);
}
