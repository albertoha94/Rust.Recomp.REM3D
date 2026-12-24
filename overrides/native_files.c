/* Native file loading (roadmap step 2).
 *
 * The game reads its data through the 3DS SDK (nn::fs): a stream opens a
 * path like "rom:/archive/foo.arc" on a mounted archive and gets back a file
 * object, then reads, sizes and closes it through three generic functions.
 * These overrides serve files that exist in a folder on the PC (the
 * extracted RomFS) and hand everything else to the original code, which
 * goes through zakuro's emulated fs service as before.
 *
 * A file opened here stands in for the SDK's file object with a tagged
 * value that no guest pointer can be. The read, size and close overrides
 * recognize it, and the original code never sees it.
 *
 * Folder, first that exists:
 *   %REM3D_ROMFS%
 *   <exe dir>\romfs
 *   <exe dir>\game\romfs              (the release, where rem3d-setup puts it)
 *   <exe dir>\..\..\..\build\romfs   (the dev layout: port\target\release)
 * Without one, nothing changes. REM3D_FILES_LOG=1 logs every open.
 */
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <sys/stat.h>
#include <sys/types.h>
#define _fseeki64(f, at, from) fseeko(f, (off_t)(at), from)
#define _ftelli64(f) ftello(f)
#endif

#include "overrides.h"

/* nn::fs, found in RE: The Mercenaries 3D USA Rev 1 (see tools/manual_symbols.csv) */
#define FS_STREAM_OPEN   0x0080B9CC /* (stream, const char16 *path, u32 mode) -> result */
#define FS_FILE_READ_AT  0x003217FC /* (u32 *read, file, s64 offset, [sp] void *buf, [sp+4] u32 size) -> result */
#define FS_FILE_GET_SIZE 0x00321978 /* (s64 *size, file) -> result */
#define FS_OBJECT_CLOSE  0x00808B14 /* (object) -> result, object->vtable[8] */

#define OPEN_READ 1
#define MAX_FILES 256
/* top byte no guest address uses, low bit clear (the SDK keeps a flag there) */
#define TAG 0xF7000000u
#define TAG_MASK 0xFF000000u

typedef struct {
    FILE *file;
    uint64_t size;
} HostFile;

static HostFile files[MAX_FILES];
static atomic_flag lock = ATOMIC_FLAG_INIT;
static char root[1024];
static int state; /* 0 not looked yet, 1 on, -1 off */
static int verbose;
static unsigned long native_opens, fallback_opens;

static void take(void) { while (atomic_flag_test_and_set_explicit(&lock, memory_order_acquire)) {} }
static void give(void) { atomic_flag_clear_explicit(&lock, memory_order_release); }

static int is_dir(const char *path) {
#ifdef _WIN32
    DWORD a = GetFileAttributesA(path);
    return a != INVALID_FILE_ATTRIBUTES && (a & FILE_ATTRIBUTE_DIRECTORY);
#else
    struct stat s;
    return !stat(path, &s) && S_ISDIR(s.st_mode);
#endif
}

static void find_root(void) {
    const char *env = getenv("REM3D_ROMFS");
    const char *log = getenv("REM3D_FILES_LOG");
    verbose = log && *log && *log != '0';
    if (env && *env && is_dir(env)) {
        snprintf(root, sizeof root, "%s", env);
    } else {
#ifdef _WIN32
        char exe[MAX_PATH];
        DWORD n = GetModuleFileNameA(NULL, exe, MAX_PATH);
        char *slash = n ? strrchr(exe, '\\') : NULL;
        if (slash) {
            *slash = 0;
            char a[1024], b[1024], c[1024];
            snprintf(a, sizeof a, "%s\\romfs", exe);
            snprintf(c, sizeof c, "%s\\game\\romfs", exe);
            snprintf(b, sizeof b, "%s\\..\\..\\..\\build\\romfs", exe);
            if (is_dir(a)) snprintf(root, sizeof root, "%s", a);
            else if (is_dir(c)) snprintf(root, sizeof root, "%s", c);
            else if (is_dir(b)) snprintf(root, sizeof root, "%s", b);
        }
#endif
    }
    state = root[0] ? 1 : -1;
    if (state > 0) fprintf(stderr, "[rem3d] native file loading from %s\n", root);
    else fprintf(stderr, "[rem3d] native file loading off, no romfs folder (set REM3D_ROMFS)\n");
}

/* "rom:/a/b.arc" from guest UTF-16 into root + "/a/b.arc", 0 when it isn't a plain rom: path */
static int host_path(Context *ctx, uint32_t path, char *out, size_t cap) {
    char guest[512];
    size_t n = 0;
    for (;;) {
        uint16_t c = mem_read16(ctx, path + 2 * (uint32_t)n);
        if (!c) break;
        if (c >= 0x80 || n + 1 >= sizeof guest) return 0;
        guest[n++] = (char)c;
    }
    guest[n] = 0;
    if (strncmp(guest, "rom:/", 5) != 0) return 0;
    int len = snprintf(out, cap, "%s%s", root, guest + 4);
    if (len < 0 || (size_t)len >= cap) return 0;
#ifdef _WIN32
    for (char *p = out; *p; p++) if (*p == '/') *p = '\\';
#endif
    return 1;
}

static int is_ours(uint32_t object) { return (object & TAG_MASK) == TAG; }

static HostFile *ours(uint32_t object) {
    uint32_t id = (object & ~TAG_MASK) >> 4;
    return id < MAX_FILES && files[id].file ? &files[id] : NULL;
}

RECOMP_OVERRIDE(0x0080B9CC) {
    uint32_t stream = ctx->r[0], path = ctx->r[1], mode = ctx->r[2];
    if (!state) find_root();
    char host[1100];
    if (state > 0 && mode == OPEN_READ && host_path(ctx, path, host, sizeof host)) {
        FILE *f = fopen(host, "rb");
        if (f) {
            take();
            int id = -1;
            for (int i = 0; i < MAX_FILES; i++) if (!files[i].file) { id = i; break; }
            if (id >= 0) {
                _fseeki64(f, 0, SEEK_END);
                files[id].size = (uint64_t)_ftelli64(f);
                _fseeki64(f, 0, SEEK_SET);
                files[id].file = f;
                native_opens++;
            }
            give();
            if (id >= 0) {
                if (verbose) fprintf(stderr, "[rem3d] native  %s (%llu bytes)\n", host, (unsigned long long)files[id].size);
                mem_write32(ctx, stream, TAG | ((uint32_t)id << 4));
                ctx->r[0] = 0;
                RETURN_TO(ctx->r[14]);
            }
            fclose(f);
        }
    }
    fallback_opens++;
    if (verbose && state > 0) fprintf(stderr, "[rem3d] emulated open, mode %u\n", mode);
    TAIL_CALL(RECOMP_ORIGINAL(0x0080B9CC));
}

RECOMP_OVERRIDE(0x003217FC) {
    uint32_t out = ctx->r[0], object = ctx->r[1];
    if (!is_ours(object)) TAIL_CALL(RECOMP_ORIGINAL(0x003217FC));
    uint64_t offset = (uint64_t)ctx->r[2] | ((uint64_t)ctx->r[3] << 32);
    uint32_t buffer = mem_read32(ctx, ctx->r[13]);
    uint32_t size = mem_read32(ctx, ctx->r[13] + 4);
    uint32_t done = 0;
    take();
    HostFile *h = ours(object);
    if (h && offset < h->size) {
        if (size > h->size - offset) size = (uint32_t)(h->size - offset);
        _fseeki64(h->file, (long long)offset, SEEK_SET);
        uint8_t bounce[4096];
        while (done < size) {
            uint32_t at = buffer + done;
            uint32_t chunk = 0x1000 - (at & 0xFFF); /* up to the end of the guest page */
            if (chunk > size - done) chunk = size - done;
            uint8_t *span = mem_write_span(ctx, at, chunk);
            uint8_t *into = span ? span : bounce;
            size_t got = fread(into, 1, chunk, h->file);
            if (!span) for (size_t i = 0; i < got; i++) mem_write8(ctx, at + (uint32_t)i, bounce[i]);
            done += (uint32_t)got;
            if (got < chunk) break;
        }
    }
    give();
    if (out) mem_write32(ctx, out, done);
    ctx->r[0] = 0;
    RETURN_TO(ctx->r[14]);
}

RECOMP_OVERRIDE(0x00321978) {
    uint32_t out = ctx->r[0], object = ctx->r[1];
    if (!is_ours(object)) TAIL_CALL(RECOMP_ORIGINAL(0x00321978));
    take();
    HostFile *h = ours(object);
    uint64_t size = h ? h->size : 0;
    give();
    if (out) {
        mem_write32(ctx, out, (uint32_t)size);
        mem_write32(ctx, out + 4, (uint32_t)(size >> 32));
    }
    ctx->r[0] = 0;
    RETURN_TO(ctx->r[14]);
}

RECOMP_OVERRIDE(0x00808B14) {
    uint32_t object = ctx->r[0];
    if (!is_ours(object)) TAIL_CALL(RECOMP_ORIGINAL(0x00808B14));
    take();
    HostFile *h = ours(object);
    if (h) {
        fclose(h->file);
        h->file = NULL;
    }
    give();
    if (verbose) fprintf(stderr, "[rem3d] closed native file %u (%lu native, %lu emulated opens so far)\n",
                         (object & ~TAG_MASK) >> 4, native_opens, fallback_opens);
    ctx->r[0] = 0;
    RETURN_TO(ctx->r[14]);
}
