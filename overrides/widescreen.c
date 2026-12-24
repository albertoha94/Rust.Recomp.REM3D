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

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#endif

#include "overrides.h"

#define PERSPECTIVE 0x0066DBBC

static float wide = -1.0f; /* 0 when off */

static void pick_aspect(void) {
    const char *env = getenv("REM3D_ASPECT");
    const char *on = getenv("REM3D_WIDESCREEN"); /* the launcher's option */
    int w = 16, h = 9;
    if (on && *on == '0') w = 0;
    else if (env && *env) {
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
/* single_screen.c: the touch-screen pieces shown on the top screen follow the GUI units drawn */
void rem3d_gui_unit_drawn(Context *ctx, uint32_t unit);
/* menus.c: a GUI unit drew objects on the touch screen last time */
void rem3d_touch_unit_drawn(Context *ctx, uint32_t unit);
/* menus.c: not seen there now, so not drawn */
int rem3d_touch_skips(Context *ctx, uint32_t unit);
/* loading.c: a window of the game's that ours stands for, on both screens */
int rem3d_unit_hidden(Context *ctx, uint32_t unit);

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

/* Edge anchoring. Narrowing a whole layer toward the centre leaves HUD parts
 * that belong at the screen's sides a little way in. Each 2D object draws
 * with its own matrix (object+8, in layer pixels, times the layer matrix at
 * arg+0x38 when object+0x4C has 0x200000), so where a layer's objects sit is
 * known after it is drawn. A layer whose objects all sit in the left 40% of
 * the screen is moved out to the left edge on the next frame, one in the
 * right 40% to the right edge, the rest stay centred. REM3D_HUD_ANCHOR=0 turns
 * this off; REM3D_GUI_LOG=1 prints what each layer was given every few seconds
 * (REM3D_GUI_LOG=<file> writes it there).
 */
#define MAX_LAYERS 256
enum { CENTRE, LEFT, RIGHT };
static const char *const anchor_names[] = {"centre", "left", "right"};
typedef struct {
    uint32_t self, vtable;
    int bottom;                       /* drawn on the touch screen: a unit draws once a screen */
    int axis, anchor, uses;
    int count, last_count;            /* objects drawn this time and last time */
    float lo, hi, last_lo, last_hi;   /* object origins along the 400-pixel axis */
    float scale_lo, scale_hi;         /* object matrix scale along it, for the log */
} Layer;
static Layer layers[MAX_LAYERS];
static int layer_count, anchoring = -1, gui_log;
static FILE *gui_out;                 /* the log: stderr, or the file REM3D_GUI_LOG names */
static Layer *current;                /* the layer whose objects are being drawn */
static uint64_t log_due;

static Layer *find_layer(uint32_t self, int bottom) {
    for (int i = 0; i < layer_count; i++) if (layers[i].self == self && layers[i].bottom == bottom) return &layers[i];
    if (layer_count == MAX_LAYERS) {  /* full: start over, the next frames refill it */
        layer_count = 0;
        current = NULL;
    }
    Layer *l = &layers[layer_count++];
    memset(l, 0, sizeof *l);
    l->self = self;
    l->bottom = bottom;
    return l;
}

static int pick_anchor(const Layer *l) {
    if (!anchoring || l->last_count == 0) return CENTRE;
    if (l->last_hi < 400.0f * 0.4f) return LEFT;
    if (l->last_lo > 400.0f * 0.6f) return RIGHT;
    return CENTRE;
}

static void log_layers(void) {
    fprintf(gui_out, "[rem3d] gui layers (%d):\n", layer_count);
    for (int i = 0; i < layer_count; i++) {
        const Layer *l = &layers[i];
        fprintf(gui_out, "  %08X %s vt %08X axis %d %-6s objs %3d origin %7.1f..%7.1f scale %7.2f..%7.2f uses %d\n",
                l->self, l->bottom ? "touch" : "top  ", l->vtable, l->axis, anchor_names[l->anchor], l->last_count, l->last_lo, l->last_hi,
                l->scale_lo, l->scale_hi, l->uses);
    }
    fflush(gui_out);
}

#ifdef _WIN32
static uint64_t now_ms(void) { return GetTickCount64(); }
#else
#include <time.h>
static uint64_t now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000;
}
#endif

/* an object of the current layer is about to be drawn: note where */
static void note_object(Context *ctx, uint32_t obj, uint32_t arg) {
    Layer *l = current;
    if (!l) return;
    if (l->axis < 0) { /* not the top screen's 400-pixel axis: only counted */
        l->count++;
        return;
    }
    uint32_t m = obj + 8;
    float tx = as_float(mem_read32(ctx, m + 0x30)), ty = as_float(mem_read32(ctx, m + 0x34));
    float tz = as_float(mem_read32(ctx, m + 0x38)), tw = as_float(mem_read32(ctx, m + 0x3C));
    float sc = as_float(mem_read32(ctx, m + (l->axis ? 0x14 : 0x00)));
    float pos = l->axis ? ty : tx;
    if (mem_read32(ctx, obj + 0x4C) & 0x200000) {
        uint32_t L = arg + 0x38, c = (uint32_t)l->axis * 4;
        pos = tx * as_float(mem_read32(ctx, L + 0x00 + c)) + ty * as_float(mem_read32(ctx, L + 0x10 + c))
            + tz * as_float(mem_read32(ctx, L + 0x20 + c)) + tw * as_float(mem_read32(ctx, L + 0x30 + c))
            + as_float(mem_read32(ctx, mem_read32(ctx, arg + 4) + 0xE0 + c));
    }
    if (!(pos == pos)) return; /* NaN */
    if (l->count == 0) l->lo = l->hi = pos, l->scale_lo = l->scale_hi = sc;
    if (pos < l->lo) l->lo = pos;
    if (pos > l->hi) l->hi = pos;
    if (sc < l->scale_lo) l->scale_lo = sc;
    if (sc > l->scale_hi) l->scale_hi = sc;
    l->count++;
}

/* cGUIObjTexture, cGUIObjTextureSet, cGUIObjPolygon, cGUIObjMessage ::vf10, the draws: (object, arg) */
RECOMP_OVERRIDE(0x002292E4) { note_object(ctx, ctx->r[0], ctx->r[1]); TAIL_CALL(RECOMP_ORIGINAL(0x002292E4)); }
RECOMP_OVERRIDE(0x002697A8) { note_object(ctx, ctx->r[0], ctx->r[1]); TAIL_CALL(RECOMP_ORIGINAL(0x002697A8)); }
RECOMP_OVERRIDE(0x002285B8) { note_object(ctx, ctx->r[0], ctx->r[1]); TAIL_CALL(RECOMP_ORIGINAL(0x002285B8)); }
RECOMP_OVERRIDE(0x00227278) { note_object(ctx, ctx->r[0], ctx->r[1]); TAIL_CALL(RECOMP_ORIGINAL(0x00227278)); }

RECOMP_OVERRIDE(0x00475DB8) {
    if (wide < 0) pick_aspect();
    if (anchoring < 0) {
        const char *a = getenv("REM3D_HUD_ANCHOR"), *g = getenv("REM3D_GUI_LOG");
        anchoring = !(a && *a == '0');
        gui_log = g && *g && *g != '0';
        gui_out = stderr;
        if (gui_log && strcmp(g, "1") != 0) {  /* a file to write it to */
            FILE *f = fopen(g, "w");
            if (f) gui_out = f;
        }
    }
    if (gui_log && now_ms() >= log_due) {
        if (log_due) log_layers();
        log_due = now_ms() + 3000;
    }
    uint32_t self = ctx->r[0], arg = ctx->r[1], link = ctx->r[14];
    uint32_t draw = mem_read32(ctx, arg + 4);
    rem3d_gui_unit_drawn(ctx, self);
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
    int bottom = 0;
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
        /* the widescreen step: narrow along the 400-pixel axis, toward the
         * centre or, for a layer at one side, toward that side's edge */
        int axis = x1 - x0 == 400 ? 0 : y1 - y0 == 400 ? 1 : -1;
        /* the touch screen is 320 pixels along its long side */
        bottom = x1 - x0 == 320 || y1 - y0 == 320;
        Layer *l = find_layer(self, bottom);
        l->vtable = mem_read32(ctx, self);
        l->axis = axis;
        l->uses++;
        l->last_count = l->count, l->last_lo = l->lo, l->last_hi = l->hi;
        l->count = 0;
        l->anchor = pick_anchor(l);
        current = l;
        if (bottom && l->last_count > 0) rem3d_touch_unit_drawn(ctx, self);
        if (wide > 0 && axis >= 0) {
            float k = (5.0f / 3.0f) / wide;
            float edge = l->anchor == LEFT ? v[axis + 2] : l->anchor == RIGHT ? v[axis] * 400.0f + v[axis + 2] : 0.0f;
            v[axis] *= k;
            v[axis + 2] = v[axis + 2] * k + (1.0f - k) * edge;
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
    if ((flags & 1) && instance && !(bottom && rem3d_touch_skips(ctx, self)) && !rem3d_unit_hidden(ctx, self)) {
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
