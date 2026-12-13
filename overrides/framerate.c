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

RECOMP_OVERRIDE(0x00609790) {
    uint32_t self = ctx->r[0];
    aim_game_frame(ctx);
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
    TAIL_CALL(RECOMP_ORIGINAL(0x00609790));
}
