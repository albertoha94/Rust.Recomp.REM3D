/* Widescreen (roadmap M4.1).
 *
 * Every perspective camera (uFreeCamera, uMotionCamera, uCameraManage and
 * the base uCamera) builds its projection through one function:
 *
 *   0x0066DBBC  perspective(float4x4 *out [r0], far [s0], near [s1],
 *                           fovy [s2], aspect [s3])
 *
 * sCamera::vf7 (0x65B01C) sets each camera's aspect from its viewport just
 * before that call: 400/240 = 5:3 on the top screen. Changing it here gives
 * a wider view (same vertical field of view, more to the sides) that zakuro
 * then shows on a 16:9 top screen (its "Top screen shape" setting).
 * The view culling planes come from this same projection matrix.
 *
 * REM3D_ASPECT picks the shape: 16:9 (default), 21:9, or off.
 * The touch screen (4:3) and orthographic cameras are left alone.
 */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "overrides.h"

#define PERSPECTIVE 0x0066DBBC

static float wide = -1.0f; /* 0 when off */

static void pick_aspect(void) {
    const char *env = getenv("REM3D_ASPECT");
    int w = 16, h = 9;
    if (env && *env) {
        if (!strcmp(env, "off") || !strcmp(env, "0") || !strcmp(env, "5:3")) w = 0;
        else if (sscanf(env, "%d:%d", &w, &h) != 2 || w <= 0 || h <= 0) w = 16, h = 9;
    }
    wide = w ? (float)w / (float)h : 0.0f;
    if (wide) fprintf(stderr, "[rem3d] widescreen %d:%d (set zakuro's top screen shape to match)\n", w, h);
    else fprintf(stderr, "[rem3d] widescreen off\n");
}

static float as_float(uint32_t bits) { float f; memcpy(&f, &bits, 4); return f; }
static uint32_t as_bits(float f) { uint32_t b; memcpy(&b, &f, 4); return b; }

RECOMP_OVERRIDE(0x0066DBBC) {
    if (wide < 0) pick_aspect();
    if (wide > 0) {
        float aspect = as_float(ctx->vfp[3]);
        if (fabsf(aspect - 5.0f / 3.0f) < 0.02f) ctx->vfp[3] = as_bits(wide);
        else if (fabsf(aspect - 3.0f / 5.0f) < 0.01f) ctx->vfp[3] = as_bits(1.0f / wide);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x0066DBBC));
}
