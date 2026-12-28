/* The mission results are ours (approved mock 22 B; docs/DESIGN-RESULTS.md), drawn by
 * launcher/src/menus/hub/results.rs from what is handed over here. The game works out, records,
 * plays its sounds and saves as it always did; its two windows run on, undrawn.
 *
 * aMerceResult (vf7 sets up, vf8 0x4E1DC8 its state at +0x58) makes uGUI_ResultMain
 * (*0x8B5C88, the numbers) and uGUI_ResultSub (the touch screen's list of gains and OK).
 *
 * - 0x4C09AC sets the first up: works the numbers out, puts each as a text (0x4D23B8), adds the
 *   skill points (all of them to each skill in use; w/ Infinity 7 in use only to that one) and
 *   writes the records. So the skills are read as it begins, the numbers as they are put. A
 *   skill's points count from 0 again at each level. +0x184 HIGH SCORE, +0x188 which skills went up,
 *   +0x18C the credits follow, +0x175 0 its bars come in, 1 there, 2 closed.
 * - 0x4BCA30 sets the second up: the gains from +0x198, 12 bytes each (message, number, kind),
 *   +0x7A0 how many, +0x79C how far the list has come, +0x798 1 listing, 2 takes OK, 3 closes.
 *   Ours needs no list, so it is hurried. The game's OK also puts the bars in place first (a
 *   press while +0x175 is 0) and waits for the medal notices (0x6F3A18): ours does neither, the
 *   medals go on by themselves.
 * - The presses are the launcher's: A never reaches the game, but for the one OK.
 * - HIGH SCORE's sound (0x42) plays w/ the badge, which comes later than the game's.
 *
 * 5-5 cleared w/ B or better the first time leads to the credits, and the game saved only after
 * them, 200 s nobody could skip, so closing it there lost the clear. Ours saves first (the user,
 * 2026-12-24): "credits seen" (cGameFlags<Event> 0, what the game sets as they start) is set, the
 * normal way out taken, its save and its questions included, and where that goes on to the hub,
 * the credits come. They start as the first time (ALL MISSIONS CLEARED!), but w/o the save after
 * them, and may be skipped, as from the title's CREDITS.
 *
 * Medals won show in uGUI_Trofy, one after the other, over whatever comes next. During a mission too (mock 26: the
 * same plate, at the left under the score); there the game's fades (uFade, black at the mission's end) go over it,
 * so the launcher is told how black they are. From the results
 * on, till a mission is played again, ours stands for it.
 *
 * What isn't known here (a second player, a gain or a mission we have no words for) leaves that
 * mission's results to the game, told once on stderr.
 *
 * REM3D_TEST_RESULTS makes results for a test run, see test_set_up; REM3D_TEST_MEDALS medals in a mission, see test_medals;
 * REM3D_TEST_COMBO a combo, see test_combo. */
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

void zakuro_frontend_set(uint32_t slot, uint32_t value);
uint32_t zakuro_frontend_take(uint32_t slot);
void zakuro_menu_input_mark(uint32_t flags);

/* menus.c */
int rem3d_own_menus(void);
int hub_is_up(void); /* menus.c */
void rem3d_hub_data(Context *ctx);
uint32_t rem3d_unit_sound(Context *ctx, uint32_t at, uint32_t unit, uint32_t id);
int help_sound_back(Context *ctx, uint32_t at);
void rem3d_hud_covered(void); /* single_screen.c */
/* play_coins.c */
uint32_t rem3d_play_coins(Context *ctx);
uint32_t rem3d_play_coins_earned(Context *ctx, uint32_t score);

enum {
    SLOT_ASK = 95,     /* the launcher's: ASK_* */
    SLOT_RESULTS = 99, /* 1 up, 2 it leaves, 0 none | HIGH SCORE << 4 | rank << 5 | gains << 8 | how many results there were << 16 */
    SLOT_NUMBERS = 100,/* kills, combo, score, skill points */
    SLOT_BEFORE = 104, /* the skills in use: number (31 none) | level << 5 | it goes up << 7 | points << 8 */
    SLOT_AFTER = 107,  /* points | what the next level needs << 16, 0 at the last */
    SLOT_NEEDED = 110, /* what the next level needed before: 16 bits each, two words; in the last's upper half
                        * the Play Coins the mission brought << 25 (0 none) and how many there are then << 16 */
    SLOT_OTHER = 112,  /* the medal told now | the credits can be skipped << 8 | the medal is a mission's in play << 9 | how black the game's fade is << 16 */
    SLOT_GAINS = 113,  /* a byte each: number | GAIN_* << 6 */
    SLOTS_GAINS = 15,
};
enum { ASK_SKIP_SOUND = 1, ASK_HIGH_SOUND = 2, ASK_OK = 4, ASK_CREDITS_SKIP = 8 };
enum { GAIN_UP, GAIN_SKILL, GAIN_PERSON, GAIN_SET };

#define PAD_PTR 0x008BE7D8u
#define PAD_A 0x2000u
#define PAD_B 0x4000u
#define PAD_START 8u
#define PAD_TOUCH 0x1000000u

#define MISSION_PTR 0x008D58D4u /* sMission: +0x18 the mission, +0x2C the ranks' scores, +0x68 time left, +0x7C score, +0x90 combo */
#define SKILL_PTR 0x008D58A4u   /* sSkill: 12 bytes a skill, +0x20 points, +0x24 level; +0x188 the ones in use, 8 bytes each */
#define PROGRESS_PTR 0x008D58CCu /* sProgress: what's new, +0x35 people, +0x45 skills, +0x63 weapon sets */
#define RECORD_PTR 0x008D58BCu
#define NET_PTR 0x008D58DCu     /* +0x1A a second player */
#define FLAGS_PTR 0x008D5824u   /* sGameFlags: +0x1C how many, +0x28 -> them */
#define EVENT_FLAGS_VTABLE 0x008795CCu
#define MAIN_PTR 0x008B5C88u
#define MAIN_VTABLE 0x0087C5D4u
#define SUB_VTABLE 0x0087C364u
#define MEDAL_VTABLE 0x0087B3D0u
#define SKILL_TYPES 0x008179E8u
#define SKILL_NEEDS 0x008179C8u
#define SCENE_HUB 0x008D6390u
#define SCENE_CREDITS 0x008D63D8u
#define SKILLS 30u
#define NO_SKILL 31u
#define MEDALS 50u

static uint32_t sub;  /* uGUI_ResultSub, 0 no results */
static int ours = -1; /* these results: 1 ours, 0 the game's, -1 not looked at yet */
static int answered, sent; /* OK asked, given to the game */
static uint32_t sounds;    /* ASK_*_SOUND waiting */
static struct { uint32_t seen, number[4], skill[3], level[3], points[3]; } got;
static uint32_t coins;     /* the Play Coins these results brought */
enum { GOT_KILLS, GOT_COMBO, GOT_SCORE, GOT_POINTS, GOT_SKILLS };

static int special;       /* the credits' way: SPECIAL_* */
enum { SPECIAL_NONE, SPECIAL_SAVES, SPECIAL_COMES, SPECIAL_STARTS };

/* a test's results: REM3D_TEST_RESULTS="after=3000,end=kills,stage=404,score=61234,kills=42,combo=17,
 * time=0,use=D0400,level=1,up=5,skills=13,people=4,sets=2,unknown=1,saves=0,type=1": the mission ends this many ms into play, by its
 * kills or its time (which ends w/ results only where the mission's kind says so), and is told as
 * this one w/ these numbers; time: what's left, in seconds; stage in hex, level << 8 | number. use:
 * the skills in use, a byte each in hex, 1F none, and level: theirs, 0-2. up: which of them go up a
 * level, skills, people, sets: what's new, a bit each, in hex; saves=0: AUTO SAVE off;
 * type: the controls', 0 TYPE A to 3. Each
 * mission of the run, once. Nothing left out is changed */
static struct {
    int on, done;
    long after, stage, score, kills, combo, time, use, level, up, skills, people, sets, unknown, saves, type;
    int by_time;
    uint64_t since;
} test = {.on = -1};

static void test_set_up(void) {
    const char *text = getenv("REM3D_TEST_RESULTS");
    test.on = text && *text;
    test.after = test.stage = test.score = test.kills = test.combo = test.time = test.use = test.level = test.saves = test.type = -1;
    if (!test.on) return;
    struct { const char *name; long *to; int base; } names[] = {
        {"after=", &test.after, 10}, {"stage=", &test.stage, 16}, {"score=", &test.score, 10}, {"kills=", &test.kills, 10},
        {"combo=", &test.combo, 10}, {"time=", &test.time, 10}, {"use=", &test.use, 16}, {"level=", &test.level, 10}, {"up=", &test.up, 16}, {"skills=", &test.skills, 16},
        {"people=", &test.people, 16}, {"sets=", &test.sets, 16}, {"unknown=", &test.unknown, 10}, {"saves=", &test.saves, 10}, {"type=", &test.type, 10},
    };
    for (const char *at = text; at; at = strchr(at, ',') ? strchr(at, ',') + 1 : NULL) {
        if (!strncmp(at, "end=time", 8)) test.by_time = 1;
        for (size_t i = 0; i < sizeof names / sizeof *names; i++)
            if (!strncmp(at, names[i].name, strlen(names[i].name))) *names[i].to = strtol(at + strlen(names[i].name), NULL, names[i].base);
    }
}

static void write_float(Context *ctx, uint32_t at, float value) {
    uint32_t bits;
    memcpy(&bits, &value, sizeof bits);
    mem_write32(ctx, at, bits);
}

/* where the player's kills are counted */
static uint32_t kills_at(Context *ctx) {
    uint32_t record = mem_read32(ctx, RECORD_PTR), list = record ? mem_read32(ctx, record + 0x30) : 0, first = list ? mem_read32(ctx, list) : 0;
    return first ? first + 0xC : 0;
}

static void test_frame(Context *ctx, int in_play) {
    if (test.on < 0) test_set_up();
    if (!test.on || test.after < 0) return;
    if (!in_play) {
        test.since = 0;
        if (sub) test.done = 0;
        return;
    }
    if (test.done) return;
    if (!test.since) test.since = now_ms();
    if (now_ms() - test.since < (uint64_t)test.after) return;
    uint32_t kills = kills_at(ctx), mission = mem_read32(ctx, MISSION_PTR);
    if (test.by_time && mission) write_float(ctx, mission + 0x68, 1.0f);
    else if (kills) mem_write32(ctx, kills, 9999);
    uint32_t options = mem_read32(ctx, 0x008D583Cu); /* loading.c AUTO_SAVE_PTR */
    if (test.saves >= 0 && options) mem_write8(ctx, options + 0x24, (uint8_t)test.saves);
    uint32_t pad = mem_read32(ctx, PAD_PTR);
    if (test.type >= 0 && pad) mem_write8(ctx, pad + 0x145, (uint8_t)test.type); /* menus.c PAD_DATA_TYPE */
    test.done = 1;
}

static void test_numbers(Context *ctx) {
    uint32_t mission = mem_read32(ctx, MISSION_PTR), kills = kills_at(ctx), skills = mem_read32(ctx, SKILL_PTR);
    if (test.on <= 0 || !mission || !skills) return;
    if (test.stage >= 0) mem_write16(ctx, mission + 0x18, (uint16_t)test.stage);
    if (test.score >= 0) mem_write32(ctx, mission + 0x7C, (uint32_t)test.score);
    if (test.combo >= 0) mem_write32(ctx, mission + 0x90, (uint32_t)test.combo);
    if (test.time >= 0) write_float(ctx, mission + 0x68, (float)test.time);
    if (test.kills >= 0 && kills) mem_write32(ctx, kills, (uint32_t)test.kills);
    for (uint32_t i = 0; i < 3; i++) {
        if (test.use >= 0) mem_write8(ctx, skills + 0x188 + i * 8, (uint8_t)(test.use >> i * 8 & 0x1F) == NO_SKILL ? 0xFF : (uint8_t)(test.use >> i * 8 & 0x1F));
        uint32_t id = mem_read8(ctx, skills + 0x188 + i * 8), at = skills + 0x20 + id * 12;
        if (id < SKILLS && test.level >= 0) mem_write32(ctx, at, test.level < 2 ? 1000 : 0), mem_write32(ctx, at + 4, (uint32_t)test.level);
        if (!(test.up >> i & 1) || id >= SKILLS || mem_read32(ctx, at + 4) > 1) continue;
        uint32_t need = mem_read32(ctx, SKILL_NEEDS + mem_read32(ctx, SKILL_TYPES + id * 4) * 8 + mem_read32(ctx, at + 4) * 4);
        mem_write32(ctx, at, need - 1);
    }
}

/* what's new, once the game has worked its own out (0x5CE044) */
static void test_gains(Context *ctx) {
    uint32_t progress = mem_read32(ctx, PROGRESS_PTR);
    if (test.on <= 0 || !progress) return;
    for (uint32_t i = 0; i < SKILLS; i++) if (test.skills >> i & 1) mem_write8(ctx, progress + 0x45 + i, 1);
    for (uint32_t i = 0; i < 16; i++) if (test.people >> i & 1) mem_write8(ctx, progress + 0x35 + i, 1);
    for (uint32_t i = 0; i < 9; i++) if (test.sets >> i & 1) mem_write8(ctx, progress + 0x63 + i, 1);
}

static uint32_t needed(Context *ctx, uint32_t skill, uint32_t level) {
    return skill < SKILLS && level < 2 ? mem_read32(ctx, SKILL_NEEDS + mem_read32(ctx, SKILL_TYPES + skill * 4) * 8 + level * 4) : 0;
}

RECOMP_OVERRIDE(0x004C09AC) { /* uGUI_ResultMain is set up */
    memset(&got, 0, sizeof got);
    sub = 0, ours = -1, answered = sent = 0, sounds = 0, special = SPECIAL_NONE;
    if (test.on < 0) test_set_up();
    test_numbers(ctx);
    uint32_t skills = mem_read32(ctx, SKILL_PTR);
    for (uint32_t i = 0; skills && i < 3; i++) {
        uint32_t id = mem_read8(ctx, skills + 0x188 + i * 8);
        got.skill[i] = id < SKILLS ? id : NO_SKILL;
        if (id >= SKILLS) continue;
        got.points[i] = mem_read32(ctx, skills + 0x20 + id * 12);
        got.level[i] = mem_read32(ctx, skills + 0x24 + id * 12);
    }
    got.seen = skills ? 1u << GOT_SKILLS : 0;
    TAIL_CALL(RECOMP_ORIGINAL(0x004C09AC));
}

RECOMP_OVERRIDE(0x004D23B8) { /* a text from a format and a number (unit, text, format, number) */
    int which = -1;
    switch (ctx->r[14]) {
    case 0x004C10A8: which = GOT_KILLS; break;
    case 0x004C10DC: which = GOT_COMBO; break;
    case 0x004C110C: which = GOT_SCORE; break;
    case 0x004C1170: which = GOT_POINTS; break;
    }
    if (which >= 0) got.number[which] = ctx->r[3], got.seen |= 1u << which;
    TAIL_CALL(RECOMP_ORIGINAL(0x004D23B8));
}

RECOMP_OVERRIDE(0x004BCA30) { /* uGUI_ResultSub is set up */
    sub = ctx->r[0];
    /* once for each results: only a mission that was cleared has them, and points */
    coins = rem3d_play_coins_earned(ctx, got.number[GOT_SCORE]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004BCA30));
}

static uint32_t gains_back;
RECOMP_OVERRIDE(0x005CE044) { /* sProgress: what a clear opens. For a test's gains alone: it comes back here */
    if (gains_back) {
        ctx->r[14] = gains_back, gains_back = 0;
        test_gains(ctx);
        RETURN_TO(ctx->r[14]);
    }
    if (test.on > 0 && ctx->r[14] == 0x004BCAB0u) {
        gains_back = ctx->r[14];
        ctx->r[14] = 0x005CE044u;
        if (RECOMP_ORIGINAL(0x005CE044)(ctx) == RECOMP_STOPPED) return RECOMP_STOPPED;
        ctx->r[14] = gains_back, gains_back = 0;
        test_gains(ctx);
        RETURN_TO(ctx->r[14]);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x005CE044));
}

/* a gain as we have it, -1 one we don't know */
static int gain(Context *ctx, uint32_t at) {
    uint32_t message = mem_read32(ctx, at), number = mem_read32(ctx, at + 4);
    switch (message) {
    case 0x399: return number < SKILLS ? (int)(number | GAIN_UP << 6) : -1;
    case 0x39C: return number < SKILLS ? (int)(number | GAIN_SKILL << 6) : -1;
    case 0x39D: /* the second outfits' names are 10-17 */
        if (number >= 10) number -= 2;
        else if (number > 7) return -1;
        return number < 16 ? (int)(number | GAIN_PERSON << 6) : -1;
    case 0x39E: return number < 9 ? (int)(number | GAIN_SET << 6) : -1;
    }
    return -1;
}

/* hands the results over; what of them isn't known, NULL when all is */
static uint32_t results_count;
static const char *hand_over(Context *ctx, uint32_t main) {
    static const uint8_t missions[] = {3, 3, 5, 5, 5, 9};
    uint32_t mission = mem_read32(ctx, MISSION_PTR), skills = mem_read32(ctx, SKILL_PTR), net = mem_read32(ctx, NET_PTR);
    uint32_t gains = mem_read32(ctx, sub + 0x7A0), rank = 0, words[SLOTS_GAINS] = {0};
    if (!mission || !skills || got.seen != 0x1F) return "a number";
    if (net && mem_read8(ctx, net + 0x1A)) return "a second player";
    uint32_t stage = mem_read16(ctx, mission + 0x18);
    if (stage >> 8 >= sizeof missions || (stage & 0xFF) >= missions[stage >> 8]) return "the mission";
    if (gains > 4 * SLOTS_GAINS || test.unknown > 0) return "a gain";
    for (uint32_t i = 0; i < gains; i++) {
        int one = gain(ctx, sub + 0x198 + i * 12);
        if (one < 0) return "a gain";
        words[i / 4] |= (uint32_t)one << i % 4 * 8;
    }
    /* 0x715268 */
    while (rank < 5 && mem_read32(ctx, mission + 0x2C + rank * 4) > got.number[GOT_SCORE]) rank++;
    uint32_t before[3];
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t id = got.skill[i], up = mem_read8(ctx, main + 0x188 + i) != 0, now = 0, need = 0;
        if (id < SKILLS) {
            now = mem_read32(ctx, skills + 0x20 + id * 12);
            need = needed(ctx, id, mem_read32(ctx, skills + 0x24 + id * 12));
        }
        before[i] = needed(ctx, id, got.level[i]);
        zakuro_frontend_set(SLOT_BEFORE + i, id | (got.level[i] & 3) << 5 | up << 7 | got.points[i] << 8);
        zakuro_frontend_set(SLOT_AFTER + i, (now & 0xFFFF) | need << 16);
    }
    zakuro_frontend_set(SLOT_NEEDED, before[0] | before[1] << 16);
    zakuro_frontend_set(SLOT_NEEDED + 1, before[2] | (coins ? coins << 25 | rem3d_play_coins(ctx) << 16 : 0));
    for (uint32_t i = 0; i < 4; i++) zakuro_frontend_set(SLOT_NUMBERS + i, got.number[i]);
    for (uint32_t i = 0; i < SLOTS_GAINS; i++) zakuro_frontend_set(SLOT_GAINS + i, words[i]);
    rem3d_hub_data(ctx);
    zakuro_frontend_take(SLOT_ASK);
    zakuro_frontend_set(SLOT_RESULTS, 1 | (mem_read32(ctx, main + 0x184) != 0) << 4 | rank << 5 | gains << 8 | (++results_count & 0xFFFF) << 16);
    return NULL;
}

static uint32_t shown; /* uGUI_ResultMain while these results are ours */
static int medals_ours, medals_play, medal_idle = 99; /* told by us: from the results on, in a mission */
static uint32_t medal, credits_idle = 99;
static uint32_t fade_black; /* the darkest fade drawn since the last game frame, 0-255 */
static int credits_skip;

static int results_ours(Context *ctx) {
    uint32_t main = mem_read32(ctx, MAIN_PTR);
    if (!main || !sub) return 0;
    if (ours < 0) {
        ours = 0;
        if (!rem3d_own_menus()) return 0;
        const char *unknown = hand_over(ctx, main);
        if (unknown) fprintf(stderr, "[rem3d] results: %s isn't known: the game's own screen\n", unknown);
        else ours = medals_ours = 1, medals_play = 0, shown = main;
    }
    return ours;
}

/* aim.c: the results are up, the game's or ours */
int rem3d_results_up(Context *ctx) { return mem_read32(ctx, MAIN_PTR) != 0; }

/* loading.c: one of the game's windows that ours stands for */
int rem3d_results_hidden(Context *ctx, uint32_t unit, uint32_t vtable) {
    if (vtable == MAIN_VTABLE || vtable == SUB_VTABLE) return results_ours(ctx);
    if (vtable != MEDAL_VTABLE) return 0;
    results_ours(ctx);
    uint32_t number = mem_read32(ctx, unit + 0x17C) + 1; /* the game's from 0: its name is message 0x117 + it, trophy_name_01 the first */
    if (!(medals_ours || medals_play) || number < 1 || number > MEDALS) return 0;
    if (mem_read32(ctx, unit + 0x158) & 1) medal = number, medal_idle = 0;
    return 1;
}

/* a fade's draw (two classes, the game's and the engine's): on at +0x12C, its colour at +0x110, the alpha its highest byte */
static void fade_drawn(Context *ctx, uint32_t unit) {
    uint32_t alpha = mem_read8(ctx, unit + 0x113);
    if (mem_read8(ctx, unit + 0x12C) && alpha > fade_black) fade_black = alpha;
}

RECOMP_OVERRIDE(0x004EA9D8) { /* uFade::vf11 */
    fade_drawn(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x004EA9D8));
}

RECOMP_OVERRIDE(0x003DC560) { /* the other's */
    fade_drawn(ctx, ctx->r[0]);
    TAIL_CALL(RECOMP_ORIGINAL(0x003DC560));
}

/* menus.c, a game sound: 1 not to be played */
int rem3d_results_sound(Context *ctx) { return ctx->r[14] == 0x004C0968u && results_ours(ctx); }

/* REM3D_TEST_MEDALS="5000,31,8": this many ms into play these medals are told, one after the other, as if won. Nothing
 * is unlocked. 0x8D5874: the ring of 9 at +0x18, the next free one at +0x40 */
static void test_medals(Context *ctx, int in_play) {
    static const char *text;
    static uint64_t since;
    if (!text) text = getenv("REM3D_TEST_MEDALS") ? getenv("REM3D_TEST_MEDALS") : "";
    if (!*text || !in_play) return;
    if (!since) since = now_ms();
    uint32_t told = mem_read32(ctx, 0x008D5874u);
    char *at;
    if (!told || now_ms() - since < strtoul(text, &at, 10)) return;
    while (*at == ',') {
        uint32_t number = strtoul(at + 1, &at, 10), next = mem_read32(ctx, told + 0x40);
        if (number < 1 || number > MEDALS || next > 8) continue;
        mem_write32(ctx, told + 0x18 + 4 * next, number - 1);
        mem_write32(ctx, told + 0x40, (next + 1) % 9);
    }
    text = "";
}

/* REM3D_TEST_COMBO="5000,12,3400": this many ms into play a combo of 12 runs, 9 s till its end tells 3400 points, and
 * "COMBO TIME" (a combo bonus item's) for the first 5. The mission's object: the points +0x80, the count +0x88, the
 * seconds left +0x94, the item's +0x9C and its bonus +0xA4 */
static void test_combo(Context *ctx, int in_play) {
    static const char *text;
    static uint64_t since;
    if (!text) text = getenv("REM3D_TEST_COMBO") ? getenv("REM3D_TEST_COMBO") : "";
    if (!*text || !in_play) return;
    if (!since) since = now_ms();
    uint32_t mission = mem_read32(ctx, MISSION_PTR);
    unsigned after, count, points;
    if (sscanf(text, "%u,%u,%u", &after, &count, &points) != 3) return;
    if (!mission || now_ms() - since < after) return;
    float left[2] = {9.0f, 5.0f};
    uint32_t bits[2];
    memcpy(bits, left, 8);
    mem_write32(ctx, mission + 0x80, points);
    mem_write32(ctx, mission + 0x88, count);
    mem_write32(ctx, mission + 0x94, bits[0]);
    mem_write32(ctx, mission + 0x9C, bits[1]);
    mem_write32(ctx, mission + 0xA4, 100);
    text = "";
}

/* every game frame (aim.c's aim_game_frame) */
static uint32_t other_was;
void results_frame(Context *ctx, int in_play) {
    test_frame(ctx, in_play);
    test_medals(ctx, in_play);
    test_combo(ctx, in_play);
    if (in_play) medals_ours = 0, medals_play = rem3d_own_menus();
    else if (hub_is_up()) medals_play = 0;
    if (!mem_read32(ctx, MAIN_PTR)) {
        if (shown) zakuro_frontend_set(SLOT_RESULTS, 0);
        shown = sub = 0;
    } else if (results_ours(ctx)) {
        zakuro_menu_input_mark(0);
        rem3d_hud_covered();
    }
    if (medal_idle < 99) medal_idle++;
    if (credits_idle < 99) credits_idle++;
    uint32_t value = (medal_idle <= 2 ? medal : 0) | (uint32_t)(credits_idle <= 2 && credits_skip) << 8;
    if (medals_play) value |= 1u << 9 | fade_black << 16;
    fade_black = 0;
    if (value != other_was) zakuro_frontend_set(SLOT_OTHER, value);
    other_was = value;
}

/* "credits seen", the word it's in, 0 not found */
static uint32_t credits_seen(Context *ctx) {
    uint32_t flags = mem_read32(ctx, FLAGS_PTR), n = flags ? mem_read32(ctx, flags + 0x1C) : 0, list = flags ? mem_read32(ctx, flags + 0x28) : 0;
    for (uint32_t i = 0; list && i < n && i < 32; i++) {
        uint32_t one = mem_read32(ctx, list + i * 4);
        if (one && mem_read32(ctx, one) == EVENT_FLAGS_VTABLE) return one + 0xC;
    }
    return 0;
}

RECOMP_OVERRIDE(0x004BCE78) { /* uGUI_ResultSub::vf8, its update */
    if (!help_sound_back(ctx, 0x004BCE78u) && ctx->r[0] == sub && results_ours(ctx)) {
        uint32_t pad = mem_read32(ctx, PAD_PTR), main = mem_read32(ctx, MAIN_PTR), ask = zakuro_frontend_take(SLOT_ASK);
        uint32_t gains = mem_read32(ctx, sub + 0x7A0), state = mem_read32(ctx, sub + 0x798);
        if (gains) mem_write32(ctx, sub + 0x79C, gains - 1);
        sounds |= ask & (ASK_SKIP_SOUND | ASK_HIGH_SOUND);
        if (ask & ASK_OK && !answered) {
            answered = 1;
            uint32_t seen = mem_read8(ctx, main + 0x18C) ? credits_seen(ctx) : 0;
            if (seen) {
                mem_write32(ctx, seen, mem_read32(ctx, seen) | 1);
                mem_write8(ctx, main + 0x18C, 0);
                special = SPECIAL_SAVES;
            }
        }
        /* not once OK went thru: this window is still there under the save's messages, which want A */
        if (pad && !sent) {
            uint32_t pressed = mem_read32(ctx, pad + 0x94) & ~(PAD_A | PAD_TOUCH), bars = mem_read8(ctx, main + 0x175);
            if (state == 2) {
                if (bars == 0) pressed |= PAD_A; /* only puts them in place */
                else if (bars == 1 && answered) pressed |= PAD_A, sent = 1;
            }
            mem_write32(ctx, pad + 0x94, pressed);
        }
        uint32_t one = sounds & ASK_SKIP_SOUND ? ASK_SKIP_SOUND : sounds;
        sounds &= ~one;
        if (one && rem3d_unit_sound(ctx, 0x004BCE78u, sub, one == ASK_SKIP_SOUND ? 9 : 0x42) == RECOMP_STOPPED) return RECOMP_STOPPED;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004BCE78));
}

RECOMP_OVERRIDE(0x006F3A18) { /* whether medals wait to be told: not for OK */
    if (ctx->r[14] == 0x004BCFD4u && results_ours(ctx)) {
        ctx->r[0] = 0;
        RETURN_TO(ctx->r[14]);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x006F3A18));
}

RECOMP_OVERRIDE(0x004E6490) { /* sGameArea::vf11: what comes next */
    if (special == SPECIAL_SAVES && ctx->r[1] == SCENE_HUB) ctx->r[1] = SCENE_CREDITS, special = SPECIAL_COMES;
    TAIL_CALL(RECOMP_ORIGINAL(0x004E6490));
}

RECOMP_OVERRIDE(0x004E3420) { /* aMerceStaffRoll::vf7, its start: sets "credits seen" again */
    uint32_t seen = special == SPECIAL_COMES ? credits_seen(ctx) : 0;
    if (seen) mem_write32(ctx, seen, mem_read32(ctx, seen) & ~1u), special = SPECIAL_STARTS;
    TAIL_CALL(RECOMP_ORIGINAL(0x004E3420));
}

RECOMP_OVERRIDE(0x004E3C08) { /* aMerceStaffRoll::vf8, its update */
    if (special == SPECIAL_STARTS) {
        uint32_t unit = mem_read32(ctx, ctx->r[0] + 0x4C);
        mem_write8(ctx, ctx->r[0] + 0x58, 0);      /* no save after them */
        if (unit) mem_write8(ctx, unit + 0x175, 0); /* a press skips them */
        special = SPECIAL_NONE;
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004E3C08));
}

/* the credits: a press skips them (the game's: A, B, Start) once they've been there a moment, so the
 * last one of before doesn't */
#define CREDITS_GUARD 1000u /* ms */
static uint64_t credits_since;
RECOMP_OVERRIDE(0x004BFC1C) { /* uGUI_StaffRoll::vf8, its update */
    uint32_t unit = ctx->r[0], pad = mem_read32(ctx, PAD_PTR);
    if (rem3d_own_menus() && pad) {
        if (credits_idle > 2) credits_since = now_ms();
        credits_idle = 0;
        int may = !mem_read8(ctx, unit + 0x175) && mem_read8(ctx, unit + 0x176) != 1 && mem_read8(ctx, unit + 0x17C) != 0xFB;
        credits_skip = may && now_ms() - credits_since >= CREDITS_GUARD;
        uint32_t ask = zakuro_frontend_take(SLOT_ASK), pressed = mem_read32(ctx, pad + 0x94);
        if (!credits_skip) mem_write32(ctx, pad + 0x94, pressed & ~(PAD_A | PAD_B | PAD_START | PAD_TOUCH));
        else if (ask & ASK_CREDITS_SKIP) mem_write32(ctx, pad + 0x94, pressed | PAD_A);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x004BFC1C));
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
void zakuro_state_time(const char *name, uint64_t *at, uint64_t (*now)(void));
#define REMEMBER(what) zakuro_state_memory("results." #what, &what, sizeof what)
#define REMEMBER_TIME(what) zakuro_state_time("results." #what, &what, now_ms)
void results_remember(void) {
    REMEMBER(sub); REMEMBER(ours); REMEMBER(answered); REMEMBER(sent); REMEMBER(sounds); REMEMBER(got); REMEMBER(coins);
    REMEMBER(special); REMEMBER(gains_back); REMEMBER(results_count); REMEMBER(shown); REMEMBER(medals_ours);
    REMEMBER(medals_play); REMEMBER(medal_idle); REMEMBER(medal); REMEMBER(credits_idle); REMEMBER(fade_black);
    REMEMBER(credits_skip); REMEMBER(other_was); REMEMBER_TIME(credits_since);
}
