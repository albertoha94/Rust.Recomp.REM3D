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
 * The touch screen (4:3) and orthographic cameras are left alone. The HUD is
 * narrowed to match, see uGUI::vf22 below.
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

/* The HUD. uGUI::vf22 (0x475DB8) sets up a GUI layer's screen transform:
 * from the layer's pixel rectangle it writes clip = pixel * scale + offset as
 * four floats {scale x, scale y, offset x, offset y} into a uniform block, then
 * draws the layer. The block is read while the frame is being drawn, so it has
 * to be right before it is written: the function is rewritten here, the same
 * as the game's ARM code apart from one step. Along the 400-pixel axis, scale
 * and offset are multiplied by 5:3 / wide, which keeps the HUD centred and
 * unstretched once zakuro widens the screen. Full-screen 2D (fades, menu
 * backdrops) narrows the same way, leaving thin bars at the sides.
 *
 *   this+0xF0   object whose +0x68 bits 1-2 pick the layer's depth source
 *   this+0xF4   the GUI instance drawn after, this+0x158 flags, +0x15C its layer
 *   arg+4       draw context: +0x12C rect x0, y0, x1, y1 (ints, pixels)
 *               +0x14/+0x18 command buffer cursor/limit, +0x720 the block
 *   arg+0x1C    depth written for the layer
 */
#define GUI_GLOBALS   0x0083D510u /* +0xF8, +0xFC: GUI scale x, y */
#define GUI_SHAKE_PTR 0x008BE790u /* -> object, +0x64 screen id, +0x68/+0x6C offset */
#define GUI_SCREEN_PTR 0x008BE7B0u /* -> sLtRender: +0x6C30, +0x6BB0 bit 3 rotated; +0x6BA4.. buffer */
#define GUI_DEPTH_PTR 0x008BE780u /* -> viewports, 0x198 each, +0x1B4 depth */
#define GUI_DRAW      0x001EFB4Cu /* (instance, arg): draws the layer */

/* 0x489954 and the allocator it calls (0x69EBE8): a fresh 4 KiB of command
 * buffer for the draw context, or what is left, or none */
static void gui_grow(Context *ctx, uint32_t draw) {
    uint32_t render = mem_read32(ctx, GUI_SCREEN_PTR) + 0x6000;
    uint32_t cur = mem_read32(ctx, render + 0xBA8), lim = mem_read32(ctx, render + 0xBAC);
    uint32_t want = 0x1000, got, at;
    if (cur + want < lim) {
        mem_write32(ctx, render + 0xBA8, cur + want);
        got = want;
        at = cur + mem_read32(ctx, render + 0xBA4);
    } else if (cur >= lim) {
        got = 0;
        at = 0;
    } else {
        got = lim - cur;
        at = cur + mem_read32(ctx, render + 0xBA4);
        mem_write32(ctx, render + 0xBA8, lim);
    }
    mem_write32(ctx, draw + 0x14, at);
    mem_write32(ctx, draw + 0x18, at ? at + got : 0);
}

RECOMP_OVERRIDE(0x00475DB8) {
    if (wide < 0) pick_aspect();
    uint32_t self = ctx->r[0], arg = ctx->r[1], link = ctx->r[14];
    uint32_t draw = mem_read32(ctx, arg + 4);
    float gsx = as_float(mem_read32(ctx, GUI_GLOBALS + 0xF8)), gsy = as_float(mem_read32(ctx, GUI_GLOBALS + 0xFC));
    float tx = 0.0f, ty = 0.0f;
    int32_t x0 = (int32_t)mem_read32(ctx, draw + 0x12C), y0 = (int32_t)mem_read32(ctx, draw + 0x130);
    int32_t x1 = (int32_t)mem_read32(ctx, draw + 0x134), y1 = (int32_t)mem_read32(ctx, draw + 0x138);
    uint32_t depth_from = 0, t = mem_read32(ctx, self + 0xF0);
    if (t) depth_from = (mem_read32(ctx, t + 0x68) >> 1) & 3;
    uint32_t flags = mem_read32(ctx, self + 0x158);
    if (flags & 0x10000) {
        uint32_t layer = (mem_read32(ctx, draw + 0x1D4) >> 1) & 0x1F;
        uint32_t shake = mem_read32(ctx, GUI_SHAKE_PTR);
        if (layer == ((mem_read32(ctx, shake + 0x64) >> 8) & 0xFF)) {
            tx += (float)(int32_t)mem_read32(ctx, shake + 0x68);
            ty += (float)(int32_t)mem_read32(ctx, shake + 0x6C);
        }
    }
    mem_write32(ctx, draw + 0x4C, mem_read32(ctx, draw + 0x4C) | 2);
    uint32_t size = mem_read32(ctx, mem_read32(ctx, mem_read32(ctx, draw + 8) + 0x4F8) + 0x14);
    size = (((size & 0xFFFF) << 2) + 0xF) & ~0xFu;
    if (mem_read32(ctx, draw + 0x14) + size > mem_read32(ctx, draw + 0x18)) gui_grow(ctx, draw);
    uint32_t block = mem_read32(ctx, draw + 0x14);
    mem_write32(ctx, draw + 0x720, block);
    mem_write32(ctx, draw + 0x14, block + size);
    mem_write32(ctx, draw + 0x1A0, mem_read32(ctx, draw + 0x1A0) | 1);
    if (block) {
        float sx = 2.0f / (float)(x1 - x0), sy = -2.0f / (float)(y1 - y0), ox, oy = 1.0f;
        uint32_t screen = mem_read32(ctx, GUI_SCREEN_PTR) + 0x6000;
        if (mem_read32(ctx, screen + 0xC30) && (mem_read32(ctx, screen + 0xBB0) & 8)) {
            float old_tx = tx;
            ox = 1.0f;
            tx = -ty;
            ty = old_tx;
        } else {
            ox = -1.0f + sx * 0.5f;
        }
        float v[4] = {sx * gsx, sy * gsy, ox + tx * sx, oy + ty * sy};
        /* the widescreen step */
        int axis = x1 - x0 == 400 ? 0 : y1 - y0 == 400 ? 1 : -1;
        if (wide > 0 && axis >= 0) {
            float k = (5.0f / 3.0f) / wide;
            v[axis] *= k;
            v[axis + 2] *= k;
        }
        for (int i = 0; i < 4; i++) mem_write32(ctx, block + 4u * (uint32_t)i, as_bits(v[i]));
        mem_write32(ctx, block + 0x10, (mem_read32(ctx, draw + 0x1D4) & 0x80) ? 1 : 0);
        mem_write32(ctx, draw + 0x4C, mem_read32(ctx, draw + 0x4C) & ~2u);
    }
    float layer_depth = 0.0f;
    if (depth_from == 1) {
        uint32_t layer = (mem_read32(ctx, draw + 0x1D4) >> 1) & 0x1F;
        layer_depth = as_float(mem_read32(ctx, mem_read32(ctx, GUI_DEPTH_PTR) + layer * 0x198 + 0x1B4));
    } else if (depth_from == 2) {
        layer_depth = as_float(mem_read32(ctx, (mem_read32(ctx, draw + 0x3D8) & ~0xFu) + 0xC));
    }
    mem_write32(ctx, arg + 0x1C, as_bits(layer_depth));
    ctx->vfp[0] = as_bits(layer_depth);
    uint32_t instance = mem_read32(ctx, self + 0xF4);
    if ((flags & 1) && instance) {
        uint32_t d = mem_read32(ctx, draw + 0x1D0);
        mem_write32(ctx, draw + 0x1D0, (d & 0x1F) | (mem_read32(ctx, self + 0x15C) << 5));
        ctx->r[0] = instance;
        ctx->r[1] = arg;
        ctx->r[14] = link;
        ctx->r[15] = GUI_DRAW;
        ctx->thumb = 0;
        TAIL_CALL(recomp_call);
    }
    RETURN_TO(link);
}

RECOMP_OVERRIDE(0x0066DBBC) {
    if (wide < 0) pick_aspect();
    if (wide > 0) {
        float aspect = as_float(ctx->vfp[3]);
        if (fabsf(aspect - 5.0f / 3.0f) < 0.02f) ctx->vfp[3] = as_bits(wide);
        else if (fabsf(aspect - 3.0f / 5.0f) < 0.01f) ctx->vfp[3] = as_bits(1.0f / wide);
    }
    TAIL_CALL(RECOMP_ORIGINAL(0x0066DBBC));
}
