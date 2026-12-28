/* Mouse aiming (M7 key map, 2026-12-10): while the game aims, the mouse's
 * motion moves the aim, in proportion, on top of the circle pad's.
 *
 * How the game aims. sGamePad (the sPad at *0x8BE7D8) keeps a PadData per
 * player at +0x140 (0x78 each): +4 mAimStickType (bit 1 inverts Y, bit 2 X:
 * the options' AIM CONTROLS), +5 mControlType (0-3, TYPE A-D), +6 mAimSpeedType
 * (AIM SPEED, 0-4), +8 mMoveAnalog, +0x10 mRotateAnalog, +0x18 mAimAnalog,
 * +0x2C mAccelTime. Its update (0x3D1A54, twin 0x4D40F8) makes mAimAnalog each
 * frame: TYPE A, B, D from the circle pad (dead zone, inversion, the speed
 * table at 0x8BF1A8 {0.6 0.8 1 1.2 1.4}, a ramp over mAccelTime, hand jiggle);
 * TYPE C from the face buttons held (A right, Y left, X up, B down). The
 * player (uPlayer, its pad read at 0x4193E8 / twin 0x5875A4) then asks
 * getAimVector (0x6E012C, twin 0x6F8804: the code is in the binary twice,
 * byte for byte, with the same globals; missions run the second, the title and
 * hub the first) for the aim this frame and keeps it in
 * its mAimAnalog (+0xE30 / +0xE38), which the aim states turn into rotation.
 *
 * getAimVector gives mAimAnalog only while the game aims, else nothing:
 *   TYPE A, B, D: R held (sPad +0x8C 0x200) and L not (0x100; L + circle pad
 *                 strafes, or moves while aiming), see 0x6E0748; the mouse
 *                 aims in TYPE A on the keyboard with L held too, see keyboard.c;
 *   TYPE C:       always (the face buttons turn the player too), and the game
 *                 aims while L is held.
 * This override is that function again, adding the mouse's motion when the
 * game aims (TYPE C: L held) for the local player (index 0): the motion this
 * frame, from zakuro (raw counts times settings.toml's mouse_aim_sensitivity),
 * times the game's AIM SPEED, divided by the frame's mDeltaTime (sMain at
 * *0x8BE7C0, +0x5C: 0.5 at 60 fps), since the game turns by aim x delta, so
 * the same motion turns as far at any frame rate. AIM CONTROLS' inversion
 * applies as it does to the stick. No ramp, no dead zone: still mouse, no aim.
 * When the game doesn't aim, the motion is dropped (zakuro also drops what a
 * frame didn't take), so nothing piles up for the next aim.
 * The OS pointer is hidden and held all through a mission in play (not only
 * while aiming): see aim_game_frame below.
 *
 * TYPE A on the controller (launcher/src/pad.rs, the user, 2026-12-21): while LT aims, the right
 * stick aims as the mouse does, the left stick walking (keyboard.c's L, which the right stick's aim
 * goes thru as the mouse's does). The launcher hands it over after its dead zone (SLOT_PAD_STICK_X /
 * Y); full tilt turns as fast as the circle pad at full tilt does (PAD_AIM, the game's own
 * mAimAnalog measured, no ramp), times AIM SPEED, w/ AIM CONTROLS' inversion. Not divided by
 * mDeltaTime: a stick is a speed, which the game turns by aim x delta, the same at 30 and 60 fps.
 *
 * The player's own speeds (OPTIONS > RECOMP SETTINGS > CAMERA AND AIM, 25-300 %, sideways and up / down, the
 * mouse's and the controller's) are over AIM SPEED: on the mouse's motion, on the right stick, and on
 * the game's own aim on a controller in the other types. A scope's aim comes thru here too.
 *
 * REM3D_AIM_LOG=<file> logs each frame the local player aims or the mouse
 * moves: type, R/L held, the touch screen touched, whether it aims, the
 * mouse's counts, the game's own aim, ours, and the player's facing (yaw from
 * its quaternion, +0x50).
 * REM3D_AIM_SCALE=<x> sets the aim a count gives (default MOUSE_AIM), and
 * REM3D_PAD_AIM=<x> the right stick's at full tilt (default PAD_AIM), for tuning; REM3D_AIM_TYPE=<0-3> plays as CONTROL TYPE A-D whatever the options
 * say (it writes the PadData's type each frame), for testing each.
 */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "overrides.h"

/* zakuro, see crates/zakuro/src/lib.rs */
void zakuro_mouse_aim_take(float *dx, float *dy);
void zakuro_pointer_hold(int in_play);
int rem3d_mission_menu(void); /* menus.c */
int rem3d_results_up(Context *ctx); /* results.c */
void menu_buttons_frame(int in_menu); /* menus.c */
void help_frame(Context *ctx, int playing, int takes);
void continue_frame(Context *ctx);      /* menus.c */
void loading_frame(Context *ctx);       /* loading.c */
void results_frame(Context *ctx, int in_play); /* results.c */
void hud_pieces_frame(void);            /* single_screen.c */
void pause_frame(Context *ctx);         /* menus.c */
void rem3d_pause_frame(Context *ctx);   /* pause.c */
void focus_pause_frame(int stepping, int in_play, unsigned takes, unsigned acts); /* focus_pause.c */
void signal_wheel_frame(Context *ctx, int in_play, unsigned acts); /* signal_wheel.c */
int hub_is_up(void);                    /* menus.c */
void type_c_frame(Context *ctx, int in_play); /* type_c.c */
uint32_t zakuro_frontend_get(uint32_t slot);
#define SLOT_INV_FLAGS 80 /* the launcher's: INV_KEYBOARD, the keyboard and mouse used last */
#define INV_KEYBOARD 1u
#define SLOT_PAD_STICK_X 84 /* the launcher's: the right stick while LT aims, f32 bits */
#define SLOT_PAD_STICK_Y 85
#define SLOT_PAD_LAYER 86 /* the launcher's: PAD_LAYER_ON, its TYPE A controller layout is on */
#define PAD_LAYER_ON 1u
/* the launcher's (CAMERA AND AIM, launcher/src/controls.rs): the aim's speeds in percent, the mouse's sideways and up /
 * down, then the controller's; 0 not told yet */
#define SLOT_AIM_SPEED 114
void inventory_frame(Context *ctx, int play, int pages); /* inventory.c */
int rem3d_player_acts(Context *ctx);
void keyboard_frame(Context *ctx, int in_play, int fresh); /* keyboard.c */

#define GAMEPAD_PTR 0x008BE7D8u /* -> sGamePad (sPad) */
#define MAIN_PTR 0x008BE7C0u    /* -> sMain */
#define SPEED_TABLE 0x008BF1A8u /* AIM SPEED's factors */
#define ZERO_VEC 0x008BE588u    /* (0, 0) */

#define PAD_L 0x100u
#define PAD_R 0x200u
#define PAD_TOUCH 0x1000000u /* the touch screen touched (sPad::Pad::vf8 0x473DEC) */

/* the aim one count of the mouse gives at 30 fps steps (mDeltaTime 1), at the
 * default sensitivity and AIM SPEED. Measured 2026-12-10 (TYPE A, 60 fps): 0.02
 * turned 0.084 degrees a count (200 counts 16.8, 400 counts 33.8 in half a
 * second or 34.1 in a whole one); 0.012 makes it 0.05, about 40 degrees an inch
 * at 800 DPI (checked: 200 / 400 / 800 counts turned 10.0 / 19.9 / 40.7 at
 * 60 fps, 9.7 / 20.3 / 41.1 at 30). The circle pad turns about 70 degrees in
 * its first second. */
#define MOUSE_AIM 0.012f
/* the aim the right stick gives at full tilt: the circle pad's at full tilt once ramped up, the
 * game's mAimAnalog measured (2026-12-21, REM3D_AIM_LOG, TYPE A, R + the circle pad all the way
 * right: it ramps from 0.23 to 0.6 in about 0.3 s and stays at 0.6, 70 degrees in the first second,
 * 77 a second after). Same speed then, w/o the ramp */
#define PAD_AIM 0.6f

static float as_float(uint32_t bits) { float f; memcpy(&f, &bits, 4); return f; }
static uint32_t as_bits(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }

static int set_up_done;
static FILE *aim_log;
static float aim_scale = MOUSE_AIM;
static float pad_aim = PAD_AIM;
static int force_type = -1;
static unsigned frame;
static unsigned aim_reads; /* player 0's aim reads since the game's last frame */

static void set_up(void) {
    set_up_done = 1;
    const char *path = getenv("REM3D_AIM_LOG");
    if (path && *path) aim_log = fopen(path, "w");
    const char *scale = getenv("REM3D_AIM_SCALE");
    if (scale && *scale) aim_scale = (float)atof(scale);
    const char *stick = getenv("REM3D_PAD_AIM");
    if (stick && *stick) pad_aim = (float)atof(stick);
    const char *type = getenv("REM3D_AIM_TYPE");
    if (type && *type >= '0' && *type <= '3') force_type = *type - '0';
}

/* the player's facing in degrees, from its quaternion (x y z w at +0x50; +0x40 is where it is) */
static float yaw_of(Context *ctx, uint32_t unit) {
    if (unit < 0x100000u || unit >= 0x40000000u) return 0;
    float x = as_float(mem_read32(ctx, unit + 0x50)), y = as_float(mem_read32(ctx, unit + 0x54));
    float z = as_float(mem_read32(ctx, unit + 0x58)), w = as_float(mem_read32(ctx, unit + 0x5C));
    return atan2f(2 * (w * y + x * z), 1 - 2 * (x * x + y * y)) * 57.29578f;
}

/* one of the player's own speeds, over AIM SPEED (25-300 %) */
static float own_speed(uint32_t which) {
    uint32_t percent = zakuro_frontend_get(SLOT_AIM_SPEED + which);
    return percent >= 1 && percent <= 1000 ? (float)percent / 100.0f : 1.0f;
}

/* getAimVector(out, sGamePad, player) */
static void aim_vector(Context *ctx, uint32_t which) {
    if (!set_up_done) set_up();
    uint32_t out = ctx->r[0], pad = ctx->r[1], player = ctx->r[2];
    float x = as_float(mem_read32(ctx, ZERO_VEC)), y = as_float(mem_read32(ctx, ZERO_VEC + 4));
    if (player == 0) aim_reads++;
    if (mem_read8(ctx, pad + 0x2A8)) {
        uint32_t game = mem_read32(ctx, GAMEPAD_PTR);
        if (force_type >= 0) {
            mem_write8(ctx, pad + 0x140 + player * 0x78 + 5, (uint8_t)force_type);
            mem_write8(ctx, game + 0x140 + player * 0x78 + 5, (uint8_t)force_type);
        }
        uint32_t held = mem_read32(ctx, game + player * 0x90 + 0x8C);
        uint32_t own = game + 0x140 + player * 0x78; /* the PadData 0x6E0748 reads */
        uint32_t data = pad + 0x140 + player * 0x78;
        uint8_t own_type = mem_read8(ctx, own + 5), type = mem_read8(ctx, data + 5);
        int four = own_type == 0 || own_type == 1 || own_type == 3;
        /* 0x6E0748: the aim button */
        int aim = mem_read8(ctx, game + 0x2A8) && mem_read8(ctx, game + 0x2A9) &&
                  ((four && (held & PAD_R)) || (own_type == 2 && (held & PAD_L)));
        int strafe = mem_read8(ctx, game + 0x2A8) && four && (held & PAD_L);
        int gives = 0;   /* the game's aim goes thru */
        int aiming = 0;  /* and the game aims: the mouse's too */
        int pad_layer = 0; /* TYPE A's controller layout: the right stick's too */
        switch (type) {
        /* TYPE A on the keyboard: L walks while the right button aims (keyboard.c), the mouse still aims;
         * the same w/ the controller's layout (LT aims, the left stick walks, the right stick aims) */
        case 0:
            gives = aim && !strafe;
            pad_layer = (zakuro_frontend_get(SLOT_PAD_LAYER) & PAD_LAYER_ON) != 0;
            aiming = aim && (!strafe || (zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD) || pad_layer);
            break;
        case 1: case 3: gives = aiming = aim && !strafe; break;
        case 2: gives = 1; aiming = aim; break;
        default: break;
        }
        if (gives) {
            x = as_float(mem_read32(ctx, data + 0x18));
            y = as_float(mem_read32(ctx, data + 0x1C));
        }
        if (player == 0) {
            float mx = 0, my = 0;
            zakuro_mouse_aim_take(&mx, &my);
            float gx = x, gy = y, ax = 0, ay = 0;
            float sx = pad_layer ? as_float(zakuro_frontend_get(SLOT_PAD_STICK_X)) : 0, sy = pad_layer ? as_float(zakuro_frontend_get(SLOT_PAD_STICK_Y)) : 0;
            if (!(sx >= -1.0f && sx <= 1.0f)) sx = 0;
            if (!(sy >= -1.0f && sy <= 1.0f)) sy = 0;
            /* the game's own aim on a controller: the left stick's in TYPE B and D, the face buttons' in TYPE C */
            if (aiming && gives && !(zakuro_frontend_get(SLOT_INV_FLAGS) & INV_KEYBOARD)) x *= own_speed(2), y *= own_speed(3);
            if (aiming && (mx != 0 || my != 0 || sx != 0 || sy != 0)) {
                uint32_t main = mem_read32(ctx, MAIN_PTR);
                float delta = main ? as_float(mem_read32(ctx, main + 0x5C)) : 1.0f;
                if (!(delta > 0.05f && delta < 4.0f)) delta = 1.0f;
                uint8_t speed_type = mem_read8(ctx, data + 6);
                float speed = speed_type < 5 ? as_float(mem_read32(ctx, SPEED_TABLE + speed_type * 4)) : 1.0f;
                if (!(speed > 0 && speed < 10)) speed = 1.0f;
                float k = aim_scale * speed / delta;
                ax = mx * k * own_speed(0) + sx * pad_aim * speed * own_speed(2);
                ay = -my * k * own_speed(1) + sy * pad_aim * speed * own_speed(3); /* the mouse's down is the stick's -y */
                uint8_t invert = mem_read8(ctx, data + 4);
                if (invert & 2) ax = -ax;
                if (invert & 1) ay = -ay;
                x += ax;
                y += ay;
            }
            if (aim_log && (aim || mx != 0 || my != 0 || sx != 0 || sy != 0 || gx != 0 || gy != 0 || frame % 60 == 0)) {
                fprintf(aim_log,
                        "%6u %s type %u R %u L %u touch %u aims %d | mouse %7.1f %7.1f stick %5.2f %5.2f | game %6.3f %6.3f | ours %6.3f %6.3f | out %6.3f %6.3f | yaw %8.3f\n",
                        frame, which == 0x006E012Cu ? "a" : "b", type, !!(held & PAD_R), !!(held & PAD_L), !!(held & PAD_TOUCH), aiming, mx, my, sx, sy, gx, gy, ax,
                        ay, x, y, yaw_of(ctx, ctx->r[4]));
                fflush(aim_log);
            }
            frame++;
        }
    }
    mem_write32(ctx, out, as_bits(x));
    mem_write32(ctx, out + 4, as_bits(y));
}

/* A mission in play, checked once a game frame (sMain::vf7, see framerate.c),
 * for zakuro to hide the OS pointer and hold it at the window's middle while
 * it is (zakuro_pointer_hold, see zakuro's pointer.rs), so a click never leaves
 * the game. The player's step runs (it reads its aim, getAimVector for player
 * 0, every step whether it aims or not; not on the title, the mission select
 * or loading) and sGamePad +0x2A8 says the game takes the pad: 0 in the pause
 * menu, time up and its CONTINUE? / results, but also in the message pages a
 * mission starts with ("Defeat all the enemies..."). So a mission's start
 * counts as play until the pad is first taken: from the step's first run to
 * then, it's held whatever +0x2A8 says; after, +0x2A8 decides. +0x2A9 (0 under
 * MISSION START, the player can't act yet) doesn't: MISSION START is play too
 * (2026-12-13, the user: the pointer wasn't held at the start of play; their
 * log let it go for MISSION START, and it was never held over the pages).
 * MISSION OVER and a death, scenes with nothing to click, are held too: until the results, "Continue?" or the hub is up.
 * Measured by REM3D_PLAY_LOG=<file>, which logs each change, and the game's A
 * and B as it sees them pressed. */
#define PLAY_FRESH 3 /* game frames w/o an aim read that still count */
static FILE *play_log;
static int play_set_up;
static unsigned game_frame, last_key = 0xFFFFFFFFu, quiet_reads = PLAY_FRESH + 1;
/* for the controller's A and B (menu_buttons_frame): in play, start pages too, until the game stops
 * taking the pad (pause, time up, results). The player's step stopping alone doesn't end it, so
 * the buttons can't change under a scene in the mission; PLAY_LOST only if no end is ever seen.
 * After CONTINUE? / results the step runs 4 frames more w/ the pad taken, on the way to the hub and
 * its save notices: play that only began (PLAY_BRIEF) ends w/ the step */
#define PLAY_LOST 300 /* game frames */
#define PLAY_BRIEF 30
static int playing;
static unsigned unstepped, stepped; /* since the step stopped; frames it ran since playing began */
static int pad_taken; /* the pad was taken since the step began running: past the start pages */
/* What the overrides keep of the game between calls (which menu of its is up, what they waited for, counts the launcher
 * follows) belongs to the moment played, so it goes into a save state and comes back with it (zakuro_state_memory; the
 * front end's slots go along). Before, loading a mission's state in the hub left the hub over the game: only the hub's
 * own change of state takes it down, and a load skips that. A state saved without them puts them all as they start.
 * Each file names its own, in <file>_remember; settings, set-up marks, files and logs aren't the game's and stay out.
 * A new variable that says what the game is at belongs in its file's list */
void menus_remember(void);
void pause_remember(void);
void loading_remember(void);
void results_remember(void);
void inventory_remember(void);
void keyboard_remember(void);
void lessons_remember(void);
void single_screen_remember(void);
void scope_remember(void);
void type_c_remember(void);
void signal_wheel_remember(void);
void framerate_remember(void);
void aim_remember(void);
static void remember(void) {
    static int done;
    if (done) return;
    done = 1;
    menus_remember(), pause_remember(), loading_remember(), results_remember(), inventory_remember(), keyboard_remember(), lessons_remember();
    single_screen_remember(), scope_remember(), type_c_remember(), signal_wheel_remember(), framerate_remember(), aim_remember();
}

void aim_game_frame(Context *ctx) {
    remember();
    if (!play_set_up) {
        play_set_up = 1;
        const char *p = getenv("REM3D_PLAY_LOG");
        if (p && *p) play_log = fopen(p, "w");
    }
    game_frame++;
    if (aim_reads) quiet_reads = 0;
    else if (quiet_reads <= PLAY_FRESH) quiet_reads++;
    aim_reads = 0;
    uint32_t pad = mem_read32(ctx, GAMEPAD_PTR);
    unsigned takes = pad ? mem_read8(ctx, pad + 0x2A8) : 0, acts = (unsigned)rem3d_player_acts(ctx);
    unsigned stepping = quiet_reads <= PLAY_FRESH;
    if (!stepping) pad_taken = 0;
    else if (takes) pad_taken = 1;
    int in_play = stepping && (takes || !pad_taken);
    zakuro_pointer_hold(in_play || (stepping && !takes && !hub_is_up() && !rem3d_mission_menu() && !rem3d_results_up(ctx)));
    if (in_play) stepped = playing ? stepped + 1 : 1, playing = 1, unstepped = 0;
    else if (!takes || ++unstepped > PLAY_LOST || stepped < PLAY_BRIEF) playing = 0;
    menu_buttons_frame(!playing);
    help_frame(ctx, playing, takes);
    type_c_frame(ctx, in_play && takes && !hub_is_up());
    inventory_frame(ctx, playing && takes, in_play && !takes);
    keyboard_frame(ctx, in_play && takes, (in_play && !takes) || hub_is_up() || rem3d_results_up(ctx));
    continue_frame(ctx);
    loading_frame(ctx);
    results_frame(ctx, in_play && takes && !hub_is_up());
    pause_frame(ctx);
    rem3d_pause_frame(ctx);
    focus_pause_frame((int)stepping, in_play, takes, acts);
    signal_wheel_frame(ctx, in_play && takes && !hub_is_up(), acts);
    hud_pieces_frame();
    uint32_t key = takes | acts << 8 | stepping << 16 | (unsigned)pad_taken << 24 | (unsigned)playing << 25;
    if (play_log && key != last_key) {
        fprintf(play_log, "%7.2f s %7u pad %u acts %u player step %u taken %d -> in play %d, buttons %s\n", (double)clock() / CLOCKS_PER_SEC, game_frame,
                takes, acts, stepping, pad_taken, in_play, playing ? "play" : "menu");
        fflush(play_log);
        last_key = key;
    }
    uint32_t pressed = pad ? mem_read32(ctx, pad + 0x94) & 0x6000u : 0;
    if (play_log && pressed) {
        fprintf(play_log, "%7.2f s %7u pressed%s%s\n", (double)clock() / CLOCKS_PER_SEC, game_frame, pressed & 0x2000u ? " A" : "", pressed & 0x4000u ? " B" : "");
        fflush(play_log);
    }
}

RECOMP_OVERRIDE(0x006E012C) { /* getAimVector, sGamePad's */
    aim_vector(ctx, 0x006E012Cu);
    RETURN_TO(ctx->r[14]);
}

RECOMP_OVERRIDE(0x006F8804) { /* its twin */
    aim_vector(ctx, 0x006F8804u);
    RETURN_TO(ctx->r[14]);
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
#define REMEMBER(what) zakuro_state_memory("aim." #what, &what, sizeof what)
void aim_remember(void) {
    REMEMBER(aim_reads); REMEMBER(quiet_reads); REMEMBER(playing); REMEMBER(unstepped); REMEMBER(stepped); REMEMBER(pad_taken);
}
