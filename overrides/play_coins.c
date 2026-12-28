/* Play Coins, earned by playing (approved mock 29; the user, 2026-12-27): 5 for every mission cleared, up
 * to the 3DS' 300. A new player starts with 42. results.c pays them, menus.c shows how many there are.
 *
 * The coins are the console's, in user/extdata/shared/00000000F000000B/gamecoin.dat, not in the game's
 * save. The game has how many there are in memory, at +0x90 of sBioGUI (*0x8B5CA8): 0x4AEF90 reads them, once
 * as the game starts and when the console wakes, and 0x4AEF24 takes a set's price, the one place that does
 * (0x4CDF48, CHARACTER SELECT; menus.c). Both go through the console's library (0x470EA0, 0x470BA4),
 * which writes the file at each read too, has no way to add coins, and doesn't tell when a write failed (a
 * set would be free then). So zakuro does the file here (zakuro_play_coins), always in one call: it's never
 * open in between, and what couldn't be written isn't counted.
 *
 * What the file last held is kept here and put in the game's memory again before CHARACTER SELECT
 * shows it or sells for it: a loaded state brings back its own memory, but not the file.
 *
 * REM3D_COINS_LOG=<file> logs every change. */
#include <stdio.h>
#include <stdlib.h>

#include "overrides.h"

int zakuro_play_coins(int change);

#define COINS_AT_PTR 0x008B5CA8u
#define COINS 0x90u
#define COINS_A_CLEAR 5
#define COINS_MOST 300

static int coins = -1; /* the file's, -1 not known */

static void coins_log(const char *what, int change, int now) {
    static int opened;
    static FILE *file;
    if (!opened) {
        const char *path = getenv("REM3D_COINS_LOG");
        opened = 1, file = path && *path ? fopen(path, "a") : NULL;
    }
    if (file) fprintf(file, "%s %d: %d\n", what, change, now), fflush(file);
}

/* how many there are, in the game's memory too; 0 when they can't be read */
uint32_t rem3d_play_coins(Context *ctx) {
    static int tried;
    if (coins < 0 && !tried) {
        tried = 1; /* CHARACTER SELECT asks each frame */
        coins = zakuro_play_coins(0);
        coins_log("read", 0, coins);
    }
    uint32_t at = mem_read32(ctx, COINS_AT_PTR), now = coins < 0 ? 0 : (uint32_t)coins;
    if (at && mem_read32(ctx, at + COINS) != now) mem_write32(ctx, at + COINS, now);
    return now;
}

/* a mission's results open w/ this score: how many it brought, 0 none or not to be written */
uint32_t rem3d_play_coins_earned(Context *ctx, uint32_t score) {
    if (!score) return 0;
    int before = zakuro_play_coins(0), now = before < 0 || before >= COINS_MOST ? before : zakuro_play_coins(COINS_A_CLEAR);
    coins_log("cleared", (int)score, now);
    if (now < 0) {
        fprintf(stderr, "[rem3d] Play Coins: their file can't be %s, none for this mission\n", before < 0 ? "read" : "written");
        return 0;
    }
    coins = now;
    rem3d_play_coins(ctx);
    return (uint32_t)(now - before);
}

RECOMP_OVERRIDE(0x00470EA0) { /* the console's: how many there are, -1 none to be had */
    int now = zakuro_play_coins(0);
    if (now >= 0) coins = now;
    coins_log("asked", 0, now);
    ctx->r[0] = (uint32_t)(now < 0 ? -1 : now);
    RETURN_TO(ctx->r[14]);
}

RECOMP_OVERRIDE(0x004AEF24) { /* takes a price (where they're kept, price): how many are left; -2 "You do not have enough", -1 "Cannot access" */
    uint32_t at = ctx->r[0];
    int price = (int)(ctx->r[1] & 0xFF), now = zakuro_play_coins(-price);
    if (now >= 0) coins = now, mem_write32(ctx, at, (uint32_t)now);
    coins_log("price", price, now);
    ctx->r[0] = (uint32_t)now;
    RETURN_TO(ctx->r[14]);
}
