/* The game's dot pattern over the top screen, off (GitHub issue 3; the user, 2026-12-27).
 *
 * Once the 3D picture is drawn, sLtRender's 0x69BFB8 lays a small pattern of darker dots over it, repeated
 * every 8 pixels of the 3DS's screen, to hide the steps of its 16-bit colours. Drawn larger, its dots are 4 to
 * 5 pixels each on a 1080p screen. Without them the steps show as bands on dark walls and the picture is a
 * little darker and greener, so the launcher also has zakuro keep 8 bits a colour then (Frontend's full_color).
 * The game asks 0x69F4DC(sLtRender, screen) first (its one caller, 0x4896E8): the switch mDithering
 * (+0x6C9C) and a flag per screen (+0x6BB0). Here the answer is no.
 *
 * REM3D_DITHER = true in settings.toml's [frontend], or REM3D_DITHER=1, asks the game again.
 */
#include <stdlib.h>

#include "overrides.h"

RECOMP_OVERRIDE(0x0069F4DC) {
    static int as_the_game = -1;
    if (as_the_game < 0) {
        const char *value = getenv("REM3D_DITHER");
        as_the_game = value && *value && *value != '0';
    }
    if (as_the_game) TAIL_CALL(RECOMP_ORIGINAL(0x0069F4DC));
    ctx->r[0] = 0;
    RETURN_TO(ctx->r[14]);
}
