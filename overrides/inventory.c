/* The inventory grid on Tab (the user, 2026-12-20; approved mock screenshots/mock/m7/12_inventory.html),
 * drawn by launcher/src/menus/hub/inventory.rs, and the mission's "F1 Help" prompt (mock 11).
 *
 * The weapons and items are the player's cBioItemPack (uPlayer +0xDDC, vtable 0x882B80): nine
 * slots, the object in slot n at +4 + 4n. 0-2 the weapons, 3 the recovery item (the herb), 4 and 5
 * the grenades, 6-8 the reserve ammo of weapons 0-2. +0x2C the slot in hand, +0x34 the one asked
 * for (9 none; 0x4FF1B4 sets it), +0x38 the one before. An object's count is its +0xD50: the
 * rounds loaded for a weapon, the reserve for slots 6-8, how many for an item. Its kind is
 * 0x6FD33C's: the +0x1C of the class's DTI (vf5) when that's 0x8xxxxxxx, else its +0xCB8. The
 * touch panel (uGUI_CockpitSub, 0x4B1E80) shows no reserve for a weapon whose +0xE5D is set or
 * whose kind is 0x80050800 (masked): ours does the same.
 *
 * A pick is the touch panel's own: uPlayer's 0x584574 asks sGamePad whether a slot was touched
 * (0x6F91E4) and which (0x6F930C), and gives it to 0x4FF1B4, which refuses what can't be used.
 * Here those two answer for the launcher's pick, so the change, the herb's use, the sounds and the
 * refusals are the game's, in every control type. 0x584574 only asks while the player may change
 * (not while reloading, hit or grabbed): a pick not asked for within PICK_FRAMES, or asked but
 * refused (+0x34 not on it), is refused, w/ the game's "no" sound (4, as for a refused D-pad
 * press, 0x584660). The player is the one 0x584574 runs for, kept from its last ask.
 *
 * REM3D_INV_LOG=<file> logs the slots on each change, and the picks. REM3D_INV_GIVE=h,a,b sets
 * the herb's and the two grenade slots' counts at each mission start and the first time a pack is there, where there's one (tests).
 * Grenades are 0x80050900 (hand), 0x80050920 (flash) and 0x80050930 (the proximity bomb, uWpMine);
 * when the one in hand runs out, 0x4FF2E4
 * says so and 0x4FF1B4 goes back to +0x38, the slot held before. Which grenade goes in slot 4 and
 * which in 5 is the mission's: a pickup (the pack's vf7, 0x4FFFA8) puts the mission's first
 * grenade kind in 4 and its second in 5, from the mission's list (*0x8D58D4 +0x58: count +0x84,
 * entries +0x90, an entry's kind +4; 0x715620 / 0x71531C). The slots' kinds handed over are those,
 * so the names and pictures follow the game's counts (the user's mission had the flash grenade
 * in slot 4). Only those kinds drop: the roll for what a dead enemy or a box leaves (0x55DCF0) rolls
 * again for a grenade that isn't one of the two (0x55E25C).
 *
 * sGamePad +0x2A9 isn't "the player acts" alone: uPl<Chris>::vf34 (0x58AC7C) sets it from the player's
 * state (+0xD48), but to 0 while the proximity bomb is in hand, which isn't aimed (the aim button
 * places it). rem3d_player_acts is the state's part, for what doesn't need the aim: the grid, D-pad
 * left and the controller's layout (keyboard.c). They were off with the bomb in hand (2026-12-27).
 *
 * Tests only: REM3D_INV_SKILLS=id.level,id.level,id.level shows those skills (id as the hub's,
 * 0-29; 30 none) instead of the character's; REM3D_INV_LOADOUT=slot:kind,... writes those kinds
 * into the character's start loadout (table 0x8ACA90, 9 a set) before each mission is made.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "overrides.h"

void zakuro_frontend_set(uint32_t slot, uint32_t value);
uint32_t zakuro_frontend_get(uint32_t slot);
uint32_t zakuro_frontend_take(uint32_t slot);
int hub_is_up(void); /* menus.c */

/* to the launcher (zakuro_frontend_set), and its asks */
enum {
    SLOT_INV_STATE = 64, /* INV_READY | INV_ACTS | in hand << 4 | character << 8 | weapon set << 12 | mission starts << 16 | INV_PLAY */
    SLOT_INV_SLOTS = 65, /* 6: present | count << 1 (12 bits) | reserve << 13 (12 bits, INV_ENDLESS) */
    SLOT_INV_KINDS = 71, /* 6: each slot's kind, the game's id */
    SLOT_INV_SKILLS = 77, /* as the hub's: a byte each, skill (31 none) | level << 5 | owned << 7 */
    SLOT_INV_ASK = 78,    /* the launcher's pick: slot + 1 | serial << 8 */
    SLOT_INV_ANSWER = 79, /* serial | INV_TAKEN or INV_REFUSED << 8 */
};
#define INV_READY 1u
#define INV_ACTS 2u
#define INV_PLAY 0x01000000u
#define INV_ENDLESS 0xFFFu
enum { INV_TAKEN = 1, INV_REFUSED = 2 };
/* the sounds of help_sound (menus.c), SLOT_DIALOG_SOUND */
#define SLOT_DIALOG_SOUND 11
#define INV_NO_SOUND 32u

#define GAMEPAD_PTR 0x008BE7D8u
#define SAVE_PTR 0x008D588Cu
#define SKILL_PTR 0x008D58A4u
#define PICK_FRAMES 8 /* game frames */
#define MISSION_PTR 0x008D58D4u
#define LOADOUT 0x008ACA90u
#define PROXIMITY_BOMB 0x80050930u
#define ACTS_BY_STATE 0x008157D8u /* 4 bytes, by the player's +0xD48 */

static int own = -1;
static FILE *inv_log;
static uint32_t player, player_vtable;
static uint32_t pick_slot = 9, pick_serial; /* 9: none */
static unsigned pick_age;
static int pick_asked; /* 0x584574 took it */
static uint32_t starts, last_state = 0xFFFFFFFFu;
static int give_due, was_pages;
static unsigned inv_frame; /* game frames, for the log */

static int inventory_on(void) {
    if (own < 0) {
        const char *v = getenv("REM3D_OWN_MENUS");
        own = !(v && strcmp(v, "0") == 0);
        const char *p = getenv("REM3D_INV_LOG");
        if (p && *p) inv_log = fopen(p, "w");
    }
    return own;
}

/* 0x6FD33C: the kind of the object in a slot */
static uint32_t kind_of(Context *ctx, uint32_t object) {
    uint32_t vtable = mem_read32(ctx, object), dti_get = vtable ? mem_read32(ctx, vtable + 0x14) : 0;
    /* vf5 is "ldr r0, [pc, #n]; bx lr" in every weapon and item class */
    uint32_t op = dti_get ? mem_read32(ctx, dti_get) : 0;
    if ((op & 0xFFFFF000u) == 0xE59F0000u) {
        uint32_t dti = mem_read32(ctx, dti_get + 8 + (op & 0xFFF));
        uint32_t id = dti ? mem_read32(ctx, dti + 0x1C) : 0;
        if ((id & 0xF0000000u) == 0x80000000u) return id;
    }
    return mem_read32(ctx, object + 0xCB8);
}

static uint32_t pack_of(Context *ctx) {
    if (!player || mem_read32(ctx, player) != player_vtable) return 0;
    return mem_read32(ctx, player + 0xDDC);
}

static uint32_t in_slot(Context *ctx, uint32_t pack, uint32_t slot) {
    return mem_read32(ctx, pack + 4 + slot * 4);
}

/* whether the player acts: sGamePad +0x2A9, or what 0x58AC7C sets it to for any weapon but the bomb */
int rem3d_player_acts(Context *ctx) {
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR), pack = pack_of(ctx), hand = pack ? mem_read32(ctx, pack + 0x2C) : 9;
    if (!pad) return 0;
    if (mem_read8(ctx, pad + 0x2A9)) return 1;
    uint32_t object = hand < 9 ? in_slot(ctx, pack, hand) : 0, state = object ? mem_read8(ctx, player + 0xD48) : 4;
    return state < 4 && kind_of(ctx, object) == PROXIMITY_BOMB && mem_read8(ctx, player + 0xCC0) == 1 && mem_read8(ctx, ACTS_BY_STATE + state) != 0;
}

/* whether a proximity bomb is in the player's hand */
int rem3d_bomb_in_hand(Context *ctx) {
    uint32_t pack = pack_of(ctx), hand = pack ? mem_read32(ctx, pack + 0x2C) : 9, object = hand < 9 ? in_slot(ctx, pack, hand) : 0;
    return object && kind_of(ctx, object) == PROXIMITY_BOMB;
}

static void answer(uint32_t outcome) {
    zakuro_frontend_set(SLOT_INV_ANSWER, pick_serial | outcome << 8);
    if (outcome == INV_REFUSED) zakuro_frontend_set(SLOT_DIALOG_SOUND, zakuro_frontend_get(SLOT_DIALOG_SOUND) | INV_NO_SOUND);
    if (inv_log) {
        fprintf(inv_log, "%6u pick %u %s\n", inv_frame, pick_slot, outcome == INV_TAKEN ? "taken" : "refused");
        fflush(inv_log);
    }
    pick_slot = 9;
    pick_asked = 0;
}

static void give(Context *ctx, uint32_t pack) {
    const char *v = getenv("REM3D_INV_GIVE");
    if (!v || !*v) return;
    int counts[3] = {-1, -1, -1};
    sscanf(v, "%d,%d,%d", &counts[0], &counts[1], &counts[2]);
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t object = in_slot(ctx, pack, 3 + i);
        if (object && counts[i] >= 0) mem_write32(ctx, object + 0xD50, (uint32_t)counts[i]);
    }
}

/* the mission's i-th grenade kind, 0 none (0x71531C) */
static uint32_t mission_grenade(Context *ctx, uint32_t i) {
    uint32_t mission = mem_read32(ctx, MISSION_PTR), list = mission ? mem_read32(ctx, mission + 0x58) : 0;
    if (!list || i >= mem_read32(ctx, list + 0x84)) return 0;
    uint32_t entries = mem_read32(ctx, list + 0x90), entry = entries ? mem_read32(ctx, entries + i * 4) : 0;
    uint32_t kind = entry ? mem_read32(ctx, entry + 4) : 0;
    return (kind & 0xF0000000u) == 0x80000000u && kind != 0x80000000u ? kind : 0;
}

/* tests: REM3D_INV_LOADOUT, before a mission makes the player's pack */
static void loadout(Context *ctx) {
    const char *v = getenv("REM3D_INV_LOADOUT");
    uint32_t save = mem_read32(ctx, SAVE_PTR);
    if (!v || !*v || !save) return;
    uint32_t who = mem_read8(ctx, save + 0x1C) & 15, set = mem_read8(ctx, save + 0x20 + who) & 15;
    for (const char *p = v; p && *p;) {
        unsigned slot = 0, kind = 0;
        if (sscanf(p, "%u:%x", &slot, &kind) == 2 && slot < 9) mem_write32(ctx, LOADOUT + (set * 9 + slot) * 4, kind);
        p = strchr(p, ',');
        if (p) p++;
    }
}

/* tests: REM3D_INV_SKILLS, the packed skills shown instead */
static int test_skills(uint32_t *packed) {
    const char *v = getenv("REM3D_INV_SKILLS");
    if (!v || !*v) return 0;
    unsigned id[3] = {30, 30, 30}, level[3] = {1, 1, 1};
    sscanf(v, "%u.%u,%u.%u,%u.%u", &id[0], &level[0], &id[1], &level[1], &id[2], &level[2]);
    *packed = 0;
    for (int i = 0; i < 3; i++) *packed |= (id[i] < 30 ? id[i] | (level[i] & 3) << 5 | 0x80u : 31u) << i * 8;
    return 1;
}

/* once a game frame (aim.c): play is a mission in play w/ the pad taken, pages its start pages
 * (in play, the pad not taken yet: each start and restart, not a pause) */
void inventory_frame(Context *ctx, int play, int pages) {
    if (!inventory_on()) return;
    inv_frame++;
    if (pages && !was_pages) starts++, give_due = 1;
    was_pages = pages;
    play = play && !hub_is_up();
    if (!play) player = 0;
    if (!play && !pages) loadout(ctx);

    uint32_t pack = play ? pack_of(ctx) : 0;
    int acts = rem3d_player_acts(ctx);
    uint32_t state = (uint32_t)(starts & 0xFF) << 16 | (play ? INV_PLAY : 0) | (acts ? INV_ACTS : 0);
    uint32_t save = mem_read32(ctx, SAVE_PTR), skills = mem_read32(ctx, SKILL_PTR);
    if (pack && save) {
        static int gave; /* the first pack too, for a saved moment loaded mid-mission */
        if (give_due || !gave) give(ctx, pack), give_due = 0, gave = 1;
        uint32_t who = mem_read8(ctx, save + 0x1C) & 15, hand = mem_read32(ctx, pack + 0x2C);
        state |= INV_READY | (hand < 9 ? hand : 15) << 4 | who << 8 | (uint32_t)(mem_read8(ctx, save + 0x20 + who) & 15) << 12;
        for (uint32_t i = 0; i < 6; i++) {
            uint32_t object = in_slot(ctx, pack, i), value = 0, kind = 0;
            if (object) {
                kind = kind_of(ctx, object);
                uint32_t count = mem_read32(ctx, object + 0xD50), reserve = 0;
                if (i < 3) {
                    uint32_t spare = in_slot(ctx, pack, i + 6);
                    if (mem_read8(ctx, object + 0xE5D) || (kind & 0xF00FFF00u) == 0x80050800u) reserve = INV_ENDLESS;
                    else if (spare) reserve = mem_read32(ctx, spare + 0xD50);
                }
                value = 1 | (count > 0xFFE ? 0xFFE : count) << 1 | (reserve > INV_ENDLESS ? INV_ENDLESS : reserve) << 13;
            }
            /* the grenade slots: the mission's kinds, also while empty */
            if (i >= 4) {
                uint32_t mission = mission_grenade(ctx, i - 4);
                if (mission) kind = mission;
            }
            zakuro_frontend_set(SLOT_INV_SLOTS + i, value);
            zakuro_frontend_set(SLOT_INV_KINDS + i, kind);
        }
        uint32_t packed = 0;
        for (uint32_t i = 0; i < 3; i++) {
            uint32_t skill = mem_read8(ctx, save + 0x30 + who * 3 + i), b = 31;
            if (skill < 30 && skills)
                b = skill | (mem_read32(ctx, skills + 0x24 + skill * 12) & 3) << 5 | (mem_read8(ctx, skills + 0x1C + skill * 12) ? 0x80u : 0);
            packed |= b << i * 8;
        }
        test_skills(&packed);
        zakuro_frontend_set(SLOT_INV_SKILLS, packed);
        if (inv_log) {
            static uint32_t last[12];
            uint32_t now_[12] = {hand, mem_read32(ctx, pack + 0x34)};
            for (uint32_t i = 0; i < 6; i++) now_[2 + i] = zakuro_frontend_get(SLOT_INV_SLOTS + i);
            if (memcmp(now_, last, sizeof now_)) {
                memcpy(last, now_, sizeof now_);
                fprintf(inv_log, "%6u hand %u asked %u |", inv_frame, hand, now_[1]);
                for (uint32_t i = 0; i < 6; i++) {
                    uint32_t v = now_[2 + i], object = in_slot(ctx, pack, i);
                    fprintf(inv_log, " %u:%08X %s%u/%u vt %08X", i, zakuro_frontend_get(SLOT_INV_KINDS + i), v & 1 ? "" : "none ", v >> 1 & 0xFFF, v >> 13 & 0xFFF,
                            object ? mem_read32(ctx, object) : 0);
                }
                fprintf(inv_log, "\n");
                fflush(inv_log);
            }
        }
    }
    zakuro_frontend_set(SLOT_INV_STATE, state);
    if (state != last_state && inv_log) {
        fprintf(inv_log, "state %08X player %08X\n", state, player);
        fflush(inv_log);
    }
    last_state = state;

    /* the launcher's pick */
    uint32_t ask = zakuro_frontend_take(SLOT_INV_ASK);
    if (ask) {
        if (pick_slot < 9) answer(INV_REFUSED);
        pick_slot = (ask & 0xFF) - 1;
        pick_serial = ask >> 8 & 0xFFFFFF;
        pick_age = 0;
        pick_asked = 0;
        if (inv_log) {
            fprintf(inv_log, "ask %u\n", pick_slot);
            fflush(inv_log);
        }
        if (pick_slot >= 6 || !pack) answer(INV_REFUSED);
    } else if (pick_slot < 9) {
        if (!pack) answer(INV_REFUSED);
        else if (pick_asked) answer(mem_read32(ctx, pack + 0x34) == pick_slot || mem_read32(ctx, pack + 0x2C) == pick_slot ? INV_TAKEN : INV_REFUSED);
        else if (++pick_age > PICK_FRAMES) answer(INV_REFUSED);
    }
}

/* sGamePad: a slot touched, for player r1; from 0x584574 only */
RECOMP_OVERRIDE(0x006F91E4) {
    if (ctx->r[14] == 0x00584738u && ctx->r[1] == 0 && inventory_on()) {
        /* r4 is the uPlayer there */
        if (player != ctx->r[4]) player = ctx->r[4], player_vtable = mem_read32(ctx, player);
        if (pick_slot < 9 && !pick_asked && mem_read8(ctx, ctx->r[0] + 0x2A8)) {
            ctx->r[0] = 1;
            RETURN_TO(ctx->r[14]);
        }
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F91E4));
}

/* and which */
RECOMP_OVERRIDE(0x006F930C) {
    if (ctx->r[14] == 0x00584750u && ctx->r[1] == 0 && pick_slot < 9 && !pick_asked && inventory_on()) {
        pick_asked = 1;
        if (inv_log) {
            fprintf(inv_log, "asked for %u\n", pick_slot);
            fflush(inv_log);
        }
        ctx->r[0] = pick_slot;
        RETURN_TO(ctx->r[14]);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F930C));
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
#define REMEMBER(what) zakuro_state_memory("inventory." #what, &what, sizeof what)
void inventory_remember(void) {
    REMEMBER(player); REMEMBER(player_vtable); REMEMBER(pick_slot); REMEMBER(pick_serial); REMEMBER(pick_age);
    REMEMBER(pick_asked); REMEMBER(starts); REMEMBER(give_due); REMEMBER(was_pages);
}
