/* Single-screen HUD (roadmap M4.2).
 *
 * In a mission the touch screen holds the weapon and item grid, the three
 * skill slots and the minimap. The skill slots and the minimap are shown on
 * the top screen as well, live copies of those parts of the touch screen that
 * zakuro draws over the top one (zakuro_screen_overlay_*, patches/0003). The
 * grid stays on the touch screen, which still comes up on demand.
 *
 * They show while the game draws the mission's touch-screen HUD
 * (uGUI_CockpitSub) and go away a few frames after it stops: menus, results,
 * the title screen. Places are in the top screen's pixels, 240 high and, at
 * 16:9, 426.67 wide; a negative left counts from the right edge.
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

static int state; /* 0 not set up, 1 on, -1 off */

static void set_up(void) {
    const char *env = getenv("REM3D_SINGLE_SCREEN");
    state = env && *env == '0' ? -1 : 1;
    if (state < 0) return;
    /* the minimap, top right, its right edge lined up with the message box under it */
    zakuro_screen_overlay_set(0, 162.1f, 41.5f, 156.2f, 155.7f, -80.0f, 2.2f, 60.0f, 59.8f, OPACITY);
    /* the skill slots, under the score, centred on it */
    zakuro_screen_overlay_set(1, 201.6f, 1.5f, 117.1f, 37.1f, 36.7f, 29.8f, 53.3f, 16.9f, OPACITY);
}

/* called by the GUI layer setup (widescreen.c) for every GUI unit it draws */
/* menus.c: every GUI unit drawn, for the menus we draw ourselves */
void rem3d_menu_unit_drawn(Context *ctx, uint32_t unit);

void rem3d_gui_unit_drawn(Context *ctx, uint32_t unit) {
    rem3d_menu_unit_drawn(ctx, unit);
    if (!state) set_up();
    if (state > 0 && mem_read32(ctx, unit) == COCKPIT_SUB_VTABLE) zakuro_screen_overlay_mark();
}
