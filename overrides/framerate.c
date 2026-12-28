/* 60 fps (roadmap M4.3).
 *
 * sMain::vf7 (0x609790) runs once a frame. It measures the time since the last
 * frame in units of 1/mFps seconds (mDeltaTime, which the game's motion and
 * timers advance by), sleeps until at least mFps/mMaxFps of a frame has passed,
 * or, with mFixedStep set, waits for whole frames and reports 1.0.
 *
 * sMain fields: +0x2C mFps, +0x30 mMaxFps, +0x34 mActualFps, +0x56 fixed step,
 * +0x57 mPause, +0x5C mDeltaTime, +0x60 mDeltaTimeBorder, +0x64 mDeltaTimeLimite,
 * +0x68 mGlobalSpeed. The constructor sets mFps 60, mMaxFps 3000.
 *
 * The game runs with mFps 30 and mMaxFps 30: a step of 1.0 every 1/30 s.
 * Raising mMaxFps to 60 runs it twice as often with steps of 0.5, which the
 * engine already scales its motion and timers by (measured: 60 frames a
 * second, delta 0.501). REM3D_60FPS=0 (the launcher's option) keeps 30.
 *
 * REM3D_FPS_LOG=<file> logs them every second, with how often the game
 * actually got here. For experiments: REM3D_FPS_MAX, REM3D_FPS_BASE set mMaxFps
 * and mFps, REM3D_FPS_FIXED=0/1 the fixed step.
 */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "overrides.h"

#ifdef _WIN32
#include <windows.h>
static double now_s(void) {
    static LARGE_INTEGER freq;
    LARGE_INTEGER t;
    if (!freq.QuadPart) QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&t);
    return (double)t.QuadPart / (double)freq.QuadPart;
}
#else
#include <time.h>
static double now_s(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}
#endif

static int set_up_done;
static FILE *fps_log;
static float force_max = -1, force_base = -1;
static int force_fixed = -1;
static double window_start;
static unsigned frames;
static float delta_sum, delta_min, delta_max;

static float as_float(uint32_t bits) { float f; memcpy(&f, &bits, 4); return f; }
static uint32_t as_bits(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }

static float env_float(const char *name) {
    const char *v = getenv(name);
    return v && *v ? (float)atof(v) : -1.0f;
}

static void set_up(void) {
    set_up_done = 1;
    const char *path = getenv("REM3D_FPS_LOG");
    if (path && *path) fps_log = fopen(path, "w");
    force_max = env_float("REM3D_FPS_MAX");
    const char *on = getenv("REM3D_60FPS");
    if (force_max <= 0 && !(on && *on == '0')) force_max = 60.0f;
    force_base = env_float("REM3D_FPS_BASE");
    force_fixed = (int)env_float("REM3D_FPS_FIXED");
    window_start = now_s();
    delta_min = 1e9f;
}

void aim_game_frame(Context *ctx); /* aim.c: a mission in play, for zakuro's pointer hold */
uint32_t help_sound(Context *ctx, uint32_t at); /* menus.c: our help screen's */
int help_sound_back(Context *ctx, uint32_t at);
static void step_frame(Context *ctx); /* below */

RECOMP_OVERRIDE(0x00609790) {
    if (help_sound_back(ctx, 0x00609790u)) TAIL_CALL(RECOMP_ORIGINAL(0x00609790));
    uint32_t self = ctx->r[0];
    aim_game_frame(ctx);
    step_frame(ctx);
    if (!set_up_done) set_up();
    if (force_max > 0) mem_write32(ctx, self + 0x30, as_bits(force_max));
    if (force_base > 0) mem_write32(ctx, self + 0x2C, as_bits(force_base));
    if (force_fixed >= 0) mem_write8(ctx, self + 0x56, (uint8_t)force_fixed);
    if (fps_log) {
        /* the delta the last frame ended with */
        float delta = as_float(mem_read32(ctx, self + 0x5C));
        frames++;
        delta_sum += delta;
        if (delta < delta_min) delta_min = delta;
        if (delta > delta_max) delta_max = delta;
        double t = now_s();
        if (t - window_start >= 1.0) {
            fprintf(fps_log,
                    "%.0f frames/s | mFps %.2f mMaxFps %.2f actual %.2f fixed %u pause %u | delta avg %.3f min %.3f max %.3f "
                    "border %.2f limit %.2f speed %.2f\n",
                    frames / (t - window_start), as_float(mem_read32(ctx, self + 0x2C)),
                    as_float(mem_read32(ctx, self + 0x30)), as_float(mem_read32(ctx, self + 0x34)),
                    mem_read8(ctx, self + 0x56), mem_read8(ctx, self + 0x57), delta_sum / frames, delta_min, delta_max,
                    as_float(mem_read32(ctx, self + 0x60)), as_float(mem_read32(ctx, self + 0x64)),
                    as_float(mem_read32(ctx, self + 0x68)));
            fflush(fps_log);
            window_start = t;
            frames = 0;
            delta_sum = delta_max = 0;
            delta_min = 1e9f;
        }
    }
    if (help_sound(ctx, 0x00609790u) == RECOMP_STOPPED) return RECOMP_STOPPED;
    TAIL_CALL(RECOMP_ORIGINAL(0x00609790));
}

/* The range of a shot at 60 fps.
 *
 * The weapons' move (0x58F3D8, once a step) takes the whole velocity off the
 * range left, but moves the shot by velocity x step. The two only agree at steps
 * of 1.0: at 0.5 every shot stopped at half its range, short of what the laser
 * dot was on. The range left is set here so that the game's own sum takes off
 * only what the shot will really move, and the last step ends at the range.
 *
 * Fields: +0x14 the step, +0xE34 flags (1: thrown, falls, 4: has a range, 0x10: in use),
 * +0xE3C the range left (0: the shot ends), +0xE40 the velocity (x, y, z),
 * +0x40 the place (x, y, z).
 *
 * REM3D_SHOT_LOG=<file> logs every step of every shot and throw: the object, its
 * class's vtable, the flags, the step, the game's range left before the step, the speed, the place,
 * and for a spinning throw (below) the time and how it's turned (a quaternion). Also every step of
 * the two enemies' counters below.
 */
static FILE *shot_log(void) {
    static FILE *shots;
    static int looked;
    if (!looked) {
        const char *path = getenv("REM3D_SHOT_LOG");
        looked = 1;
        if (path && *path) shots = fopen(path, "w");
    }
    return shots;
}

static void log_shot(Context *ctx, uint32_t self, uint32_t flags, float step, float left, float speed) {
    FILE *shots = shot_log();
    if (!shots) return;
    fprintf(shots, "%08X %08X flags %X step %.3f left %.1f speed %.1f at %.1f %.1f %.1f\n", self, mem_read32(ctx, self), flags,
            step, left, speed, as_float(mem_read32(ctx, self + 0x40)), as_float(mem_read32(ctx, self + 0x44)),
            as_float(mem_read32(ctx, self + 0x48)));
    fflush(shots);
}

/* The spin of a thrown weapon at 60 fps.
 *
 * uWeapon::vf35 (0x592974) moves a weapon, then turns what is thrown by +0xE50 once
 * a step, whatever the step's length: twice as fast at 60. The throws set it to 25
 * degrees. It's scaled from the move until the next one or the next frame; another class of
 * weapon keeps a height there, so only those 25 degrees are touched.
 */
#define SPIN 0x3EDF66F4u
static struct { uint32_t at, scaled; } spin;

static void spin_back(Context *ctx) {
    if (spin.at && mem_read32(ctx, spin.at) == spin.scaled) mem_write32(ctx, spin.at, SPIN);
    spin.at = 0;
}

static void spin_scale(Context *ctx, uint32_t self, float step) {
    FILE *shots = shot_log();
    if (mem_read32(ctx, self + 0xE50) != SPIN) return;
    if (shots)
        fprintf(shots, "%.4f spin %08X %08X turned %.4f %.4f %.4f %.4f\n", now_s(), self, mem_read32(ctx, self),
                as_float(mem_read32(ctx, self + 0x50)), as_float(mem_read32(ctx, self + 0x54)),
                as_float(mem_read32(ctx, self + 0x58)), as_float(mem_read32(ctx, self + 0x5C)));
    if (force_max <= 0 || step <= 0 || step == 1.0f) return;
    spin.at = self + 0xE50;
    spin.scaled = as_bits(as_float(SPIN) * step);
    mem_write32(ctx, spin.at, spin.scaled);
}

RECOMP_OVERRIDE(0x0058F3D8) {
    uint32_t self = ctx->r[0];
    uint32_t flags = mem_read32(ctx, self + 0xE34);
    spin_back(ctx);
    if ((flags & 1) && ctx->r[14] == 0x00592A48u) spin_scale(ctx, self, as_float(mem_read32(ctx, self + 0x14)));
    if (flags & 0x10) {
        float step = as_float(mem_read32(ctx, self + 0x14));
        float left = as_float(mem_read32(ctx, self + 0xE3C));
        float x = as_float(mem_read32(ctx, self + 0xE40));
        float y = as_float(mem_read32(ctx, self + 0xE44));
        float z = as_float(mem_read32(ctx, self + 0xE48));
        float speed = sqrtf(x * x + y * y + z * z);
        log_shot(ctx, self, flags, step, left, speed);
        if (force_max > 0 && (flags & 4) && step > 0 && step != 1.0f && left > 0 && speed > 0) {
            float moved = speed * step;
            /* the game then does: left -= speed, or, below speed, cuts the velocity to left and ends */
            left = left >= moved ? left - moved + speed : left / step;
            mem_write32(ctx, self + 0xE3C, as_bits(left));
        }
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x0058F3D8));
}

/* The Gatling man's gun at 60 fps.
 *
 * His shooting state's update (cMerceGatlinggunStateGunShot::vf11) changes the
 * gun's pitch (+0x30, degrees) by a fixed amount a step: raising it, following the
 * player and bringing it back, all twice as fast at 60. What a step changed is scaled after the
 * update; where a phase ends (*(+4)+0x14) it sets the pitch, which stays. The pitch in radians goes
 * to the man (+0x10) at +0x14B0.
 *
 * The update comes back to this address, so that it also does after the host took over in between.
 */
#define GUN 0x0054FC8Cu
static struct { uint32_t lr, sp, self, phase; float pitch, step; } gun;

static uint32_t gun_phase(Context *ctx, uint32_t self) { return mem_read32(ctx, mem_read32(ctx, self + 4) + 0x14); }

static uint32_t gun_done(Context *ctx) {
    uint32_t lr = gun.lr, man = mem_read32(ctx, gun.self + 0x10), phase = gun_phase(ctx, gun.self);
    float pitch = as_float(mem_read32(ctx, gun.self + 0x30));
    gun.lr = 0;
    if (force_max > 0 && gun.step > 0 && gun.step != 1.0f && phase == gun.phase && pitch != gun.pitch) {
        pitch = gun.pitch + (pitch - gun.pitch) * gun.step;
        mem_write32(ctx, gun.self + 0x30, as_bits(pitch));
        mem_write32(ctx, man + 0x14B0, as_bits(pitch * as_float(0x3C8EFA36u)));
    }
    if (shot_log()) fprintf(shot_log(), "%.4f gun %08X step %.3f phase %u pitch %.2f shots %u\n", now_s(), man, gun.step, phase, pitch,
                            mem_read32(ctx, gun.self + 0x34));
    RETURN_TO(lr);
}

RECOMP_OVERRIDE(0x0054FC8C) {
    if (gun.lr && ctx->r[13] == gun.sp) return gun_done(ctx);
    uint32_t self = ctx->r[0];
    gun.lr = ctx->r[14];
    gun.sp = ctx->r[13];
    gun.self = self;
    gun.phase = gun_phase(ctx, self);
    gun.pitch = as_float(mem_read32(ctx, self + 0x30));
    gun.step = as_float(mem_read32(ctx, mem_read32(ctx, self + 0x10) + 0x14));
    ctx->r[14] = GUN;
    uint32_t back = RECOMP_ORIGINAL(0x0054FC8C)(ctx);
    return back == GUN ? gun_done(ctx) : back;
}

/* Bui Kichwa's entrance at 60 fps: cMerceBuiKichwaStateAppear::vf10 takes 1 off its
 * wait (+0x20, 10 steps) every step; made up to the step's length here. r1 is the enemy. */
RECOMP_OVERRIDE(0x00544730) {
    uint32_t wait = ctx->r[0] + 0x20;
    float step = as_float(mem_read32(ctx, ctx->r[1] + 0x14)), left = as_float(mem_read32(ctx, wait));
    if (shot_log()) fprintf(shot_log(), "%.4f entrance %08X step %.3f left %.2f\n", now_s(), ctx->r[1], step, left);
    if (force_max > 0 && step > 0 && step < 1.0f) mem_write32(ctx, wait, as_bits(left + 1.0f - step));
    TAIL_CALL(RECOMP_ORIGINAL(0x00544730));
}

/* One grenade a throw at 60 fps.
 *
 * Upper::FireState::vf11 (0x56DEE8, r1 the player) throws a grenade (0x55F778, then 0x4FF0A4 takes
 * one off the pack) when the motion's events (player +0x3A8 +0x108) have 0x20000000. At 30 fps that
 * bit is up for one step; at 60 it stays up for two half steps, and the game threw two grenades
 * for one press (seen: the count went 3, 2, 1 on two frames in a row; one at 30). So at a step
 * under 1.0, a bit still up from the step before is hidden for the update and put back after it.
 */
#define THROW_EVENTS 0x4B0u /* 0x3A8 + 0x108 */
#define THROW_BIT 0x20000000u
#define FIRE_UPDATE 0x0056DEE8u
static struct { uint32_t lr, sp, player; int up; } throw_;

static uint32_t throw_done(Context *ctx) {
    uint32_t lr = throw_.lr;
    throw_.lr = 0;
    mem_write32(ctx, throw_.player + THROW_EVENTS, mem_read32(ctx, throw_.player + THROW_EVENTS) | THROW_BIT);
    RETURN_TO(lr);
}

RECOMP_OVERRIDE(0x0056DEE8) {
    if (throw_.lr && ctx->r[13] == throw_.sp) return throw_done(ctx);
    uint32_t player = ctx->r[1];
    int up = (mem_read32(ctx, player + THROW_EVENTS) & THROW_BIT) != 0;
    int again = up && throw_.up && throw_.player == player;
    float step = as_float(mem_read32(ctx, player + 0x14));
    throw_.player = player;
    throw_.up = up;
    if (up && shot_log()) fprintf(shot_log(), "%.4f throw event %08X step %.3f %s\n", now_s(), player, step, again ? "again: hidden" : "first");
    if (!again || force_max <= 0 || step <= 0 || step >= 1.0f) TAIL_CALL(RECOMP_ORIGINAL(0x0056DEE8));
    mem_write32(ctx, player + THROW_EVENTS, mem_read32(ctx, player + THROW_EVENTS) & ~THROW_BIT);
    throw_.lr = ctx->r[14];
    throw_.sp = ctx->r[13];
    ctx->r[14] = FIRE_UPDATE;
    uint32_t back = RECOMP_ORIGINAL(0x0056DEE8)(ctx);
    return back == FIRE_UPDATE ? throw_done(ctx) : back;
}

/* once a frame, none of the above is under way */
static void step_frame(Context *ctx) {
    spin_back(ctx);
    gun.lr = 0;
    throw_.lr = 0;
}

/* into the save states and back, see remember in aim.c */
void zakuro_state_memory(const char *name, void *at, size_t size);
#define REMEMBER(what) zakuro_state_memory("framerate." #what, &what, sizeof what)
void framerate_remember(void) {
    REMEMBER(spin); REMEMBER(gun); REMEMBER(throw_);
}
