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
 * unstretched once zakuro widens the screen. Pieces as wide as the 3DS's
 * screen (bands, fades) go without that step, see "Full-width pieces" below.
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
#define TUTORIAL_VTABLE 0x0087C100u /* uGUI_CockpitTutorial */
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
    uint32_t narrow, full;            /* this frame's transform blocks: the layer's, and one not narrowed (0: none) */
    uint32_t moved, block_size;       /* the last one made for a piece at a full-width one's end; a block's size */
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
    if (!anchoring || l->last_count == 0 || l->vtable == TUTORIAL_VTABLE) return CENTRE;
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

/* Full-width pieces. The band behind MISSION START, the death screen's dark and
 * the pause's bar are as wide as the 3DS's screen, so narrowed they end before
 * the edges. Such a piece is drawn with the layer's transform as the game has
 * it, which zakuro then widens to the whole screen.
 *
 * It is a texture or a polygon 400 pixels wide, alone or as a row: pieces of one
 * parent side by side at the same height (MISSION START's band is two). A texture
 * that is nearly as tall as the screen is a picture, and keeps its shape. Where it
 * is doesn't matter, so one that slides in is wide from its first frame. The
 * width has to be the same as in the frame before: the death screen's blood
 * shrinks through 400 on its way to 380 and stays narrow.
 *
 * Its ends go PAST_ENDS further, out of the screen: the picture of MISSION START's and MISSION
 * OVER's band fades out in its last pixel at the right, 4 of a 1920 screen's, where what's
 * behind it showed.
 *
 *   object+8    matrix, +0x4C bit 21: times the layer's, bit 0: shown
 *   object+0x68 first child, +0x6C next one of the same parent, +0x70 parent
 *   object+0xA0 pivot: bits 0-1 along x, bits 2-3 along y (start, middle, end)
 *   object+0xB4 width, +0xB8 height
 *   instance    a unit's (+0xF4) are a tree too, same links; +0xDC the root of its objects
 */
#define TEXTURE_VT 0x0085AFE8u
#define POLYGON_VT 0x0085AF9Cu
#define ANIMATION_VT 0x0085C3ECu /* cGUIInstAnimation; its two kinds: */
#define VARIABLE_VT 0x0085D0BCu
#define CONTROL_VT 0x0085CBC8u
typedef struct { float lo, hi, top, bottom; } Extent; /* along the 400-pixel axis, and across it */

static int extent_of(Context *ctx, uint32_t obj, uint32_t arg, int axis, Extent *e) {
    uint32_t vt = mem_read32(ctx, obj);
    if (vt != TEXTURE_VT && vt != POLYGON_VT) return 0;
    int through = (mem_read32(ctx, obj + 0x4C) & 0x200000) != 0;
    uint32_t pivot = mem_read32(ctx, obj + 0xA0);
    float w = as_float(mem_read32(ctx, obj + 0xB4)), h = as_float(mem_read32(ctx, obj + 0xB8));
    float x = -0.5f * w * (float)(pivot & 3), y = -0.5f * h * (float)(pivot >> 2 & 3);
    float lo[2], hi[2];
    for (int corner = 0; corner < 4; corner++) {
        float in[4] = {corner & 1 ? x + w : x, corner & 2 ? y + h : y, 0.0f, 1.0f}, out[4];
        if (through) in[1] = -in[1];
        for (int pass = 0; pass <= through; pass++) {
            uint32_t m = pass ? arg + 0x38 : obj + 8;
            for (uint32_t c = 0; c < 4; c++) {
                out[c] = 0.0f;
                for (uint32_t i = 0; i < 4; i++) out[c] += in[i] * as_float(mem_read32(ctx, m + i * 16 + c * 4));
            }
            memcpy(in, out, sizeof in);
        }
        for (uint32_t c = 0; c < 2; c++) {
            if (through) out[c] += as_float(mem_read32(ctx, mem_read32(ctx, arg + 4) + 0xE0 + c * 4));
            if (!(fabsf(out[c]) < 1e6f)) return 0; /* NaN too */
            if (!corner || out[c] < lo[c]) lo[c] = out[c];
            if (!corner || out[c] > hi[c]) hi[c] = out[c];
        }
    }
    e->lo = lo[axis], e->hi = hi[axis], e->top = lo[1 - axis], e->bottom = hi[1 - axis];
    return 1;
}

#define PAST_ENDS 2.0f        /* of the 400, at each end */
#define PICTURE_HEIGHT 200.0f /* of the screen's 240 */

static int near_to(float a, float b) { return fabsf(a - b) < 0.5f; }

/* how wide the row is that the piece is in */
static float row_width(Context *ctx, uint32_t obj, uint32_t arg, int axis) {
    Extent row, e;
    if (!extent_of(ctx, obj, arg, axis, &row)) return 0.0f;
    if (row.hi - row.lo < 40.0f) return 0.0f; /* letters, icons */
    if (mem_read32(ctx, obj) == TEXTURE_VT && row.bottom - row.top >= PICTURE_HEIGHT) return 0.0f;
    uint32_t parent = mem_read32(ctx, obj + 0x70);
    if (!parent) return row.hi - row.lo;
    for (int found = 1, rounds = 0; found && rounds < 8 && row.hi - row.lo < 399.5f; rounds++) {
        uint32_t o = mem_read32(ctx, parent + 0x68);
        found = 0;
        for (int i = 0; o && i < 64; i++, o = mem_read32(ctx, o + 0x6C)) {
            if (o == obj || !(mem_read32(ctx, o + 0x4C) & 1) || !extent_of(ctx, o, arg, axis, &e)) continue;
            if (!near_to(e.top, row.top) || !near_to(e.bottom, row.bottom)) continue;
            if (near_to(e.lo, row.hi) && e.hi > row.hi) row.hi = e.hi, found = 1;
            else if (near_to(e.hi, row.lo) && e.lo < row.lo) row.lo = e.lo, found = 1;
        }
    }
    return row.hi - row.lo;
}

/* one of the instances from this one down has the object tree */
static int has_objects(Context *ctx, uint32_t instance, uint32_t root, int depth) {
    if (!instance || depth > 8) return 0;
    uint32_t vt = mem_read32(ctx, instance);
    if ((vt == ANIMATION_VT || vt == VARIABLE_VT || vt == CONTROL_VT) && mem_read32(ctx, instance + 0xDC) == root) return 1;
    uint32_t child = mem_read32(ctx, instance + 0x68);
    for (int i = 0; child && i < 256; i++, child = mem_read32(ctx, child + 0x6C))
        if (has_objects(ctx, child, root, depth + 1)) return 1;
    return 0;
}

/* the widths of the wide pieces, from one frame to the next */
#define MAX_PIECES 64
static struct { uint32_t obj, self; int use, steady; float width; } pieces[MAX_PIECES];
static int next_piece;

static int full_width(Context *ctx, uint32_t obj, uint32_t arg) {
    const Layer *l = current;
    float width = row_width(ctx, obj, arg, l->axis);
    if (width < 300.0f) return 0;
    /* units placed in the stage draw their objects without the layer's function */
    uint32_t root = obj;
    for (int i = 0; i < 16 && mem_read32(ctx, root + 0x70); i++) root = mem_read32(ctx, root + 0x70);
    if (!has_objects(ctx, mem_read32(ctx, l->self + 0xF4), root, 0)) return 0;
    int i = 0, steady = 1; /* drawn for the first time: nothing to compare with */
    while (i < MAX_PIECES && (pieces[i].obj != obj || pieces[i].self != l->self)) i++;
    if (i == MAX_PIECES) {
        i = next_piece;
        next_piece = (next_piece + 1) % MAX_PIECES;
        pieces[i].obj = obj, pieces[i].self = l->self;
    } else if (pieces[i].use == l->uses) steady = pieces[i].steady;
    else if (pieces[i].use == l->uses - 1) steady = fabsf(pieces[i].width - width) < 0.1f;
    pieces[i].use = l->uses, pieces[i].width = width, pieces[i].steady = steady;
    return steady && near_to(width, 400.0f);
}

/* The pause's bar has an arrowhead past each end (out of the 3DS's screen but for the slide).
 * One goes with the end it is at: is the piece next to a full-width one of the same height,
 * and which edge do they share? */
static int at_the_end(Context *ctx, uint32_t obj, uint32_t arg, float *edge) {
    int axis = current->axis;
    uint32_t vt = mem_read32(ctx, obj), parent = mem_read32(ctx, obj + 0x70), height = mem_read32(ctx, obj + 0xB8);
    if ((vt != TEXTURE_VT && vt != POLYGON_VT) || !parent) return 0;
    uint32_t o = mem_read32(ctx, parent + 0x68);
    for (int i = 0; o && i < 64; i++, o = mem_read32(ctx, o + 0x6C)) {
        Extent a, b;
        if (o == obj || mem_read32(ctx, o + 0xB8) != height || !(mem_read32(ctx, o + 0x4C) & 1)) continue;
        if (!extent_of(ctx, o, arg, axis, &b) || b.hi - b.lo < 40.0f || !extent_of(ctx, obj, arg, axis, &a)) continue;
        if (!near_to(a.top, b.top) || !near_to(a.bottom, b.bottom)) continue;
        if (!near_to(a.hi, b.lo) && !near_to(a.lo, b.hi)) continue;
        if (!full_width(ctx, o, arg)) continue;
        *edge = near_to(a.hi, b.lo) ? b.lo : b.hi;
        return 1;
    }
    return 0;
}

/* the layer's transform moved so that `edge` is where the full-width piece has it */
static uint32_t moved_block(Context *ctx, uint32_t draw, float edge) {
    const Layer *l = current;
    uint32_t size = l->block_size, axis = (uint32_t)l->axis * 4;
    if (mem_read32(ctx, draw + 0x14) + size > mem_read32(ctx, draw + 0x18)) gui_grow(ctx, draw);
    uint32_t block = mem_read32(ctx, draw + 0x14);
    if (!block) return l->narrow;
    for (uint32_t i = 0; i < size; i += 4) mem_write32(ctx, block + i, mem_read32(ctx, l->narrow + i));
    float by = (as_float(mem_read32(ctx, l->full + axis)) - as_float(mem_read32(ctx, l->narrow + axis))) * edge;
    mem_write32(ctx, block + 8 + axis, as_bits(as_float(mem_read32(ctx, l->full + 8 + axis)) + by));
    mem_write32(ctx, draw + 0x14, block + size);
    return block;
}

/* A sniper scope's dark surround is one texture set, whose tiles go a little past both edges of
 * the 3DS's screen (-208..208 from the middle) and round the scope's rings, which must keep their
 * shape. So only the edges past the screen's move out, to where they are without the narrowing.
 * They stay there (a set's tiles are vertices the GPU reads later); moved, they are past the
 * whole screen's edges and aren't moved again.
 *
 *   object+0xE0 tiles, +0xE8 where they start in the vertex buffer at +0xEC (+0x18 its data)
 *   tile        0x34 bytes, x0, y0, x1, y1 first
 */
#define MAX_TILES 64

static void widen_set(Context *ctx, uint32_t obj) {
    int axis = current->axis;
    uint32_t count = mem_read32(ctx, obj + 0xE0), buffer = mem_read32(ctx, obj + 0xEC), m = obj + 8;
    if (!buffer || count == 0 || count > MAX_TILES || (mem_read32(ctx, obj + 0x4C) & 0x200000)) return;
    uint32_t data = mem_read32(ctx, buffer + 0x18);
    if (!data) return;
    data += mem_read32(ctx, obj + 0xE8);
    /* neither turned nor scaled: a tile's x runs along the 400 pixels */
    float along = as_float(mem_read32(ctx, m + (uint32_t)axis * 4)), across = as_float(mem_read32(ctx, m + 0x10 + (uint32_t)axis * 4));
    if (fabsf(along - 1.0f) > 0.001f || fabsf(across) > 0.001f) return;
    float at = as_float(mem_read32(ctx, m + 0x30 + (uint32_t)axis * 4)), lo = 200.0f, hi = 200.0f;
    for (uint32_t i = 0; i < count * 2; i++) {
        float x = at + as_float(mem_read32(ctx, data + i / 2 * 0x34 + i % 2 * 8));
        if (x < lo) lo = x;
        if (x > hi) hi = x;
    }
    if (!(lo < 0.0f && hi > 400.0f)) return;
    float out = wide / (5.0f / 3.0f); /* how much wider the screen is */
    for (uint32_t i = 0; i < count * 2; i++) {
        uint32_t edge = data + i / 2 * 0x34 + i % 2 * 8;
        float x = at + as_float(mem_read32(ctx, edge)) - 200.0f;
        if (fabsf(x) > 200.0f && fabsf(x) < 200.0f * out) mem_write32(ctx, edge, as_bits(200.0f + x * out - at));
    }
}

/* The task at the right ("Keep taking them out!", in uGUI_CockpitTutorial) slides in from past the
 * 3DS screen's edge and waits out there after its slide out, all through MISSION OVER. A wider
 * screen shows a part of that place: 21:9 the text's first letters. So its slide goes further, by
 * as much as the screen is wider at that side. At rest it is where it was.
 *
 * Its pieces' parent is what the game slides, a plain node at TASK_AT along the 400-pixel axis at rest. */
#define NODE_VT 0x00858F2Cu
#define TASK_AT 190.0f
#define TASK_OUT 400.0f

/* how much further out the piece goes, in the layer's pixels */
static float task_slide(Context *ctx, uint32_t obj) {
    if (current->vtable != TUTORIAL_VTABLE) return 0.0f;
    uint32_t node = mem_read32(ctx, obj + 0x70);
    if (!node || mem_read32(ctx, node) != NODE_VT) return 0.0f;
    float out = (as_float(mem_read32(ctx, node + 8 + 0x30 + (uint32_t)current->axis * 4)) - TASK_AT) / (TASK_OUT - TASK_AT);
    if (!(out > 0.0f)) return 0.0f;
    return (out > 1.0f ? 1.0f : out) * 200.0f * (wide / (5.0f / 3.0f) - 1.0f);
}

/* "COMBO TIME", "n COMBO" and the points are in the 3DS's top right corner, where the port shows the
 * map. While it's there they are under the task at the right (approved mock 27 A), all by the same
 * way: their right end in line with the task's and the map's. REM3D_SINGLE_SCREEN=0, no map: they stay.
 *
 * uGUI_CockpitMain's instances (its 0x4B97D0 runs them): "n COMBO", the two rows of points, "COMBO TIME".
 * The points grow to the right, the combo's count to the left: a row of points goes back by as much as it is longer
 * than four figures, which is where it ends in line with the rest. */
#define COCKPIT_MAIN_VT 0x0087BF58u
#define COMBO_ALONG 16.9f  /* 76 of the 1080 picture's pixels */
#define COMBO_DOWN 89.8f   /* 404 */
#define FIGURE 11.5f       /* from one figure to the next */
int rem3d_map_on_top(void); /* single_screen.c */

static uint32_t figures[2] = {4, 4}; /* the points', a row each */

/* lessons.c: a message object gets a text this long, from here */
void rem3d_text_set(uint32_t from, uint32_t length) {
    if (from == 0x004B9CC8u) figures[0] = length;
    else if (from == 0x004B9D20u) figures[1] = length;
}

/* how far along the piece goes, 0: none of the combo's */
static float combo_along(Context *ctx, uint32_t obj) {
    static const uint32_t parts[] = {0x2CC, 0x2D8, 0x2D0, 0x2D4};
    if (current->vtable != COCKPIT_MAIN_VT || !rem3d_map_on_top()) return 0.0f;
    uint32_t root = obj;
    for (int i = 0; i < 16 && mem_read32(ctx, root + 0x70); i++) root = mem_read32(ctx, root + 0x70);
    for (int i = 0; i < 4; i++) if (has_objects(ctx, mem_read32(ctx, current->self + parts[i]), root, 0))
            return COMBO_ALONG + (i < 2 ? 0.0f : (4.0f - (float)figures[i - 2]) * FIGURE);
    return 0.0f;
}

/* the layer's transform, its pieces this many pixels further along, and across: down is less there on the 3DS's
 * screen, which stands on its side */
static uint32_t slid_block(Context *ctx, uint32_t draw, float by, float across) {
    const Layer *l = current;
    uint32_t size = l->block_size, axis = (uint32_t)l->axis * 4;
    if (mem_read32(ctx, draw + 0x14) + size > mem_read32(ctx, draw + 0x18)) gui_grow(ctx, draw);
    uint32_t block = mem_read32(ctx, draw + 0x14);
    if (!block) return l->narrow;
    for (uint32_t i = 0; i < size; i += 4) mem_write32(ctx, block + i, mem_read32(ctx, l->narrow + i));
    mem_write32(ctx, block + 8 + axis, as_bits(as_float(mem_read32(ctx, block + 8 + axis)) + as_float(mem_read32(ctx, block + axis)) * by));
    axis = 4 - axis;
    mem_write32(ctx, block + 8 + axis, as_bits(as_float(mem_read32(ctx, block + 8 + axis)) + as_float(mem_read32(ctx, block + axis)) * across));
    mem_write32(ctx, draw + 0x14, block + size);
    return block;
}

enum { PLAIN, PIECE, SET };

static void before_draw(Context *ctx, int kind) {
    uint32_t obj = ctx->r[0], arg = ctx->r[1];
    note_object(ctx, obj, arg);
    Layer *l = current;
    if (!l || !l->full) return;
    uint32_t draw = mem_read32(ctx, arg + 4), at = draw + 0x720, block = mem_read32(ctx, at);
    if (block != l->narrow && block != l->full && block != l->moved) return;
    /* every object's draw has the context send its blocks again */
    float edge, slide = task_slide(ctx, obj), along = combo_along(ctx, obj);
    block = l->narrow;
    if (slide > 0.0f) block = l->moved = slid_block(ctx, draw, slide, 0.0f);
    else if (along != 0.0f) block = l->moved = slid_block(ctx, draw, along, l->axis ? -COMBO_DOWN : COMBO_DOWN);
    else if (kind == PIECE && full_width(ctx, obj, arg)) block = l->full;
    else if (kind == PIECE && at_the_end(ctx, obj, arg, &edge)) block = l->moved = moved_block(ctx, draw, edge);
    mem_write32(ctx, at, block);
    if (kind == SET) widen_set(ctx, obj);
}

/* cGUIObjTexture, cGUIObjTextureSet, cGUIObjPolygon, cGUIObjMessage ::vf10, the draws: (object, arg) */
RECOMP_OVERRIDE(0x002292E4) { before_draw(ctx, PIECE); TAIL_CALL(RECOMP_ORIGINAL(0x002292E4)); }
RECOMP_OVERRIDE(0x002697A8) { before_draw(ctx, SET); TAIL_CALL(RECOMP_ORIGINAL(0x002697A8)); }
RECOMP_OVERRIDE(0x002285B8) { before_draw(ctx, PIECE); TAIL_CALL(RECOMP_ORIGINAL(0x002285B8)); }
RECOMP_OVERRIDE(0x00227278) { before_draw(ctx, PLAIN); TAIL_CALL(RECOMP_ORIGINAL(0x00227278)); }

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
        l->narrow = block, l->full = l->moved = 0, l->block_size = size;
        current = l;
        if (bottom && l->last_count > 0) rem3d_touch_unit_drawn(ctx, self);
        if (wide > 0 && axis >= 0) {
            float k = (5.0f / 3.0f) / wide;
            /* the transform before the step, for the full-width pieces */
            if (mem_read32(ctx, draw + 0x14) + size > mem_read32(ctx, draw + 0x18)) gui_grow(ctx, draw);
            uint32_t full = mem_read32(ctx, draw + 0x14);
            if (full) {
                float past = 1.0f + PAST_ENDS / 200.0f, plain[2] = {v[axis], v[axis + 2]};
                v[axis] *= past;
                v[axis + 2] *= past;
                for (int i = 0; i < 4; i++) mem_write32(ctx, full + 4u * (uint32_t)i, as_bits(v[i]));
                mem_write32(ctx, full + 0x10, (mem_read32(ctx, draw + 0x1D4) & 0x80) ? 1 : 0);
                mem_write32(ctx, draw + 0x14, full + size);
                l->full = full;
                v[axis] = plain[0], v[axis + 2] = plain[1];
            }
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
