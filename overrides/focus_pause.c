/* The mission pauses when the window loses focus or the controller in use is unplugged (the user,
 * 2026-12-22; docs/DESIGN-CONTROLS.md, "Pause when the window loses focus"). The launcher
 * (launcher/src/focus.rs) asks for it and presses the game's own Start, as Esc does, until the
 * pause is up; this says each game frame where the game is, in SLOT_PAUSE_STATE:
 *   0  no mission to pause: the hub, "Continue?" (time up, death), or the player's step stopped
 *      for QUIET frames w/o the pause (the title, results); an ask still waiting is dropped
 *   1  a mission, but not now: its start pages, fades, loading, a scene (the pad not taken or the
 *      player not acting), and the few frames between Start and the pause showing (the game lets
 *      go of the pad first); Start there would skip pages, so the ask waits
 *   2  in play: Start pauses (the game may still refuse it for a moment, a grab or a hit)
 *   3  the game's pause is up (its list, OPTIONS or a question from it): nothing more to do
 * REM3D_PAUSE_LOG=<file> logs each change. */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#include "overrides.h"

void zakuro_frontend_set(uint32_t slot, uint32_t value);
int hub_is_up(void);           /* menus.c */
int rem3d_mission_menu(void);  /* menus.c: 1 the pause, 2 "Continue?" */
int rem3d_mission_loads(void); /* loading.c */

#define SLOT_PAUSE_STATE 88

#define QUIET 90 /* game frames */

/* once a game frame (aim.c): the player's step runs, in play (aim.c's), sGamePad's pad taken and
 * player acting */
void focus_pause_frame(int stepping, int in_play, unsigned takes, unsigned acts) {
    static int quiet = QUIET;
    static int set_up;
    static FILE *log;
    static uint32_t last = 0xFFu;
    if (!set_up) {
        set_up = 1;
        const char *p = getenv("REM3D_PAUSE_LOG");
        if (p && *p) log = fopen(p, "w");
    }
    int menu = rem3d_mission_menu();
    int loads = rem3d_mission_loads(); /* the ask waits for the mission's play */
    quiet = stepping || loads ? 0 : quiet < QUIET ? quiet + 1 : QUIET;
    uint32_t state = menu == 1 ? 3u : loads ? 1u : hub_is_up() || menu == 2 || quiet >= QUIET ? 0u : in_play && takes && acts ? 2u : 1u;
    zakuro_frontend_set(SLOT_PAUSE_STATE, state);
    if (log && state != last) {
        fprintf(log, "%7.2f s pause state %u (step %d in play %d pad %u acts %u menu %d)\n", (double)clock() / CLOCKS_PER_SEC, state, stepping, in_play, takes, acts, menu);
        fflush(log);
    }
    last = state;
}
