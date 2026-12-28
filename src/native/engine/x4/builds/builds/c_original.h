/* ---- RVA map and memo: forward (9.00 to the running build), then back ---- */

static const x4_segment *x4_segment_of(const x4_segment *rows, unsigned n, size_t rva) {
    unsigned lo = 0, hi = n;
    while (lo < hi) {
        unsigned mid = (lo + hi) / 2;
        if (rows[mid].end <= rva) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return lo < n && rows[lo].start <= rva && rva < rows[lo].end ? &rows[lo] : NULL;
}
#include "x4/builds/builds/c_shared.h"
static inline uint32_t x4_memo_key(size_t rva) {
    return ((uint32_t)x4_build << 28) | (uint32_t)rva;
}
/* Below the first section (the PE headers) and past the image an RVA is the same in every build. */
static __attribute__((noinline)) size_t x4_rva_miss(size_t rva) {
    const x4_build_info *b = &x4_builds[x4_build];
    const x4_segment *s = x4_segment_of(b->forward, b->rows, rva);
    if (s) {
        const size_t mapped = (size_t)((int64_t)rva + s->delta);
        const uint32_t key = x4_memo_key(rva);
        if (mapped <= 0xffffffffu) {
            x4_rva_memo[X4_MEMO_SLOT(key)] = ((uint64_t)key << 32) | (uint32_t)mapped;
        }
        return mapped;
    }
    if (InterlockedIncrement(&x4_unmapped) == 1) {
        x4_unmapped_first = (uint32_t)rva;
    }
    return rva;
}
/* Behind the image an RVA keeps its distance from the image's end (GOG's image ends 0xd000 sooner); an
 * address below the image, which wraps, keeps its value. */
static inline size_t x4_rva_behind(size_t rva, uint32_t end, uint32_t other_end) {
    return rva > 0xffffffffu ? rva : rva - end + other_end;
}
static inline size_t x4_rva_slow(size_t rva) {
    if (rva < 0x1000u) {
        return rva;
    }
    if (rva >= x4_builds[0].image_size) {
        return x4_rva_behind(rva, x4_builds[0].image_size, x4_builds[x4_build].image_size);
    }
    const uint32_t key = x4_memo_key(rva);
    const uint64_t word = x4_rva_memo[X4_MEMO_SLOT(key)];
    return (uint32_t)(word >> 32) == key ? (size_t)(uint32_t)word : x4_rva_miss(rva);
}
static inline size_t x4_rva(size_t rva) {
    return x4_build ? x4_rva_slow(rva) : rva;
}
static __attribute__((noinline)) size_t x4_rva900_miss(size_t rva) {
    const x4_build_info *b = &x4_builds[x4_build];
    const x4_segment *s = x4_segment_of(b->back, b->rows, rva);
    if (s) {
        const size_t mapped = (size_t)((int64_t)rva + s->delta);
        const uint32_t key = x4_memo_key(rva);
        if (mapped <= 0xffffffffu) {
            x4_rva900_memo[X4_MEMO_SLOT(key)] = ((uint64_t)key << 32) | (uint32_t)mapped;
        }
        return mapped;
    }
    if (InterlockedIncrement(&x4_unmapped_back) == 1) {
        x4_unmapped_back_first = (uint32_t)rva;
    }
    return X4_NO_RVA;
}
static inline size_t x4_rva900_slow(size_t rva) {
    if (rva < 0x1000u) {
        return rva;
    }
    if (rva >= x4_builds[x4_build].image_size) {
        return x4_rva_behind(rva, x4_builds[x4_build].image_size, x4_builds[0].image_size);
    }
    const uint32_t key = x4_memo_key(rva);
    const uint64_t word = x4_rva900_memo[X4_MEMO_SLOT(key)];
    return (uint32_t)(word >> 32) == key ? (size_t)(uint32_t)word : x4_rva900_miss(rva);
}
static inline size_t x4_rva900(size_t rva) {
    return x4_build ? x4_rva900_slow(rva) : rva;
}

/* The 9.00 RVA a rel32 field of the running image reaches: the field at 9.00 RVA `field`, its instruction
 * ending at 9.00 RVA `end` (both in one function, so they move together). */
static inline size_t x4_rel_target(size_t end, size_t field) {
    int32_t rel;
    memcpy(&rel, X4P(field), 4);
    return x4_rva900((size_t)((int64_t)x4_rva(end) + rel));
}

/* ---- Pins and expected bytes ---- */

/* A pin inside the image: the running build's hash for it (the 9.00 hash on 9.00 and for unmoved bytes). */
static inline const char *x4_pin_sha(size_t rva, unsigned long length, const char *expected) {
    if (!x4_build || !expected) {
        return expected;
    }
    const x4_build_info *b = &x4_builds[x4_build];
    unsigned lo = 0, hi = b->npins;
    while (lo < hi) {
        unsigned mid = (lo + hi) / 2;
        if (b->pins[mid].rva < rva || (b->pins[mid].rva == rva && b->pins[mid].length < length)) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    for (unsigned i = lo; i < b->npins && b->pins[i].rva == rva && b->pins[i].length == length; i++) {
        if (!strcmp(b->pins[i].sha900, expected)) {
            return b->pins[i].sha;
        }
    }
    return expected;
}
/* Code bytes a module compares or copies at a 9.00 RVA: the running build's bytes there when they moved
 * (a rel32 or RIP-relative field of the literal; the row was proven equivalent), else the literal itself. */
static inline const void *x4_expect(size_t rva, const void *expected, size_t length) {
    if (!x4_build || !expected) {
        return expected;
    }
    const x4_build_info *b = &x4_builds[x4_build];
    for (unsigned i = 0; i < b->nbytes; i++) {
        if (b->bytes[i].rva == rva && b->bytes[i].length == length &&
            !memcmp(b->bytes[i].bytes900, expected, length)) {
            return b->bytes[i].bytes;
        }
    }
    return expected;
}
/* A pin a module checks on its own copy of image bytes, its patches undone and displacements masked: the
 * running build's hash for that 9.00 hash and length, found by the hash since the copy is not in the image.
 * The 9.00 hash when no pin row has it. */
static inline const char *x4_pin_sha_copy(unsigned long length, const char *expected) {
    if (!x4_build || !expected) {
        return expected;
    }
    const x4_build_info *b = &x4_builds[x4_build];
    unsigned lo = 0, hi = b->npins;
    while (lo < hi) {
        unsigned mid = (lo + hi) / 2;
        const x4_pin *p = &b->pins[b->pin_order[mid]];
        int c = strcmp(p->sha900, expected);
        if (c < 0 || (c == 0 && p->length < length)) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if (lo < b->npins) {
        const x4_pin *p = &b->pins[b->pin_order[lo]];
        if (!strcmp(p->sha900, expected) && p->length == length) {
            return p->sha;
        }
    }
    return expected;
}

/* ---- Selecting a build ---- */

/* The build of an executable by its file size and PE timestamp (verify checks the SHA-256); -1 if none. */
static inline int x4_build_of(unsigned long long size, uint32_t timestamp) {
    for (unsigned i = 0; i < X4_BUILDS; i++) {
        if (x4_builds[i].size == size && x4_builds[i].timestamp == timestamp) {
            return (int)i;
        }
    }
    return -1;
}
/* Tests: select the build of an image read from a file by its PE timestamp; 1 if the gate accepts it. */
static inline int x4_select_timestamp(uint32_t timestamp) {
    for (unsigned i = 0; i < X4_BUILDS; i++) {
        if (x4_builds[i].timestamp == timestamp) {
            x4_build = i;
            return 1;
        }
    }
    return 0;
}
/* Tests: select the build of an X4.exe file by its PE timestamp, read only; 1 if the gate accepts it. */
static inline int x4_select_file(const char *path) {
    FILE *f = path ? fopen(path, "rb") : NULL;
    if (!f) {
        return 0;
    }
    unsigned char head[0x400];
    size_t got = fread(head, 1, sizeof(head), f);
    fclose(f);
    if (got < 0x40) {
        return 0;
    }
    uint32_t pe;
    memcpy(&pe, head + 0x3c, 4);
    if (pe + 12 > got || memcmp(head + pe, "PE\0\0", 4)) {
        return 0;
    }
    uint32_t stamp;
    memcpy(&stamp, head + pe + 8, 4);
    return x4_select_timestamp(stamp);
}
static inline int x4_select_size(unsigned long long size) {
    for (unsigned i = 0; i < X4_BUILDS; i++) {
        if (x4_builds[i].size == size) {
            x4_build = i;
            return 1;
        }
    }
    return 0;
}
