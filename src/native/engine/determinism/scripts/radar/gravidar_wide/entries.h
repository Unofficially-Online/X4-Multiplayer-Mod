/* Gravidar wide, part: the worker's sector entries and their zone groups. */

static int gwide_vector(const void *at, size_t stride, size_t max, uintptr_t bounds[2]) {
    return read_local(at, bounds, 16) && bounds[1] >= bounds[0] && !((bounds[1] - bounds[0]) % stride) &&
           (bounds[1] - bounds[0]) / stride <= max;
}
#ifndef GWIDE_OWN_PLATFORM
static int gwide_record_holds(uintptr_t r, const unsigned char *group, uintptr_t groups[2], unsigned *index) {
    uintptr_t g[2];
    if (!gwide_vector((const void *)(r + X4_OFF_GRAVIDAR_SECTOR_ENTRY_GROUPS), GWIDE_GROUP, GWIDE_GROUPS_MAX,
                      g) ||
        (uintptr_t)group < g[0] || (uintptr_t)group >= g[1] || ((uintptr_t)group - g[0]) % GWIDE_GROUP) {
        return 0;
    }
    groups[0] = g[0];
    groups[1] = g[1];
    if (index) {
        *index = (unsigned)(((uintptr_t)group - g[0]) / GWIDE_GROUP);
    }
    return 1;
}
#include "determinism/scripts/radar/gravidar_wide/c_shared_hint.h"
#define GWIDE_LOOKUP_SLOTS 1024u
#define GWIDE_LOOKUP_PROBES 8u
typedef struct {
    uintptr_t page;
    uintptr_t record;
} gwide_rec_slot_t;
typedef struct {
    uint64_t sector;
    uintptr_t record;
    uintptr_t group_at;
} gwide_sector_slot_t;
static gwide_rec_slot_t gwide_rec_cache[GWIDE_LOOKUP_SLOTS];
static gwide_sector_slot_t gwide_sector_cache[GWIDE_LOOKUP_SLOTS];
static unsigned gwide_hash_u64(uint64_t key) {
    key ^= key >> 33;
    key *= 0xff51afd7ed558ccdULL;
    key ^= key >> 33;
    return (unsigned)key & (GWIDE_LOOKUP_SLOTS - 1u);
}
static int gwide_record_aligned(uintptr_t r, const uintptr_t records[2]) {
    return r >= records[0] && r < records[1] && !((r - records[0]) % GWIDE_RECORD);
}
/* The worker's sector entry whose group vector holds group; groups gets that vector, *index the group's. */
static const unsigned char *gwide_record_of(const unsigned char *worker, const unsigned char *group,
                                            uintptr_t groups[2], unsigned *index) {
    uintptr_t records[2];
    if (!worker || !gwide_vector(worker + GWIDE_SECTORS, GWIDE_RECORD, GWIDE_RECORDS_MAX, records)) {
        return NULL;
    }
    if (gwide_record_aligned(gwide_hint, records) && gwide_record_holds(gwide_hint, group, groups, index)) {
        return (const unsigned char *)gwide_hint;
    }
    /* Open-addressed page-keyed cache: O(1) hit across sectors; every hit is re-validated by gwide_record_holds. */
    const uintptr_t page = (uintptr_t)group >> 12;
    const unsigned home = gwide_hash_u64((uint64_t)page);
    for (unsigned p = 0; p < GWIDE_LOOKUP_PROBES; p++) {
        const gwide_rec_slot_t *s = &gwide_rec_cache[(home + p) & (GWIDE_LOOKUP_SLOTS - 1u)];
        if (!s->record) {
            break;
        }
        if (s->page == page && gwide_record_aligned(s->record, records) &&
            gwide_record_holds(s->record, group, groups, index)) {
            gwide_hint = s->record;
            return (const unsigned char *)s->record;
        }
    }
    for (uintptr_t r = records[0]; r < records[1]; r += GWIDE_RECORD) {
        if (gwide_record_holds(r, group, groups, index)) {
            gwide_hint = r;
            unsigned put = home;
            for (unsigned p = 0; p < GWIDE_LOOKUP_PROBES; p++) {
                const unsigned idx = (home + p) & (GWIDE_LOOKUP_SLOTS - 1u);
                if (!gwide_rec_cache[idx].record || gwide_rec_cache[idx].page == page) {
                    put = idx;
                    break;
                }
            }
            gwide_rec_cache[put].page = page;
            gwide_rec_cache[put].record = r;
            return (const unsigned char *)r;
        }
    }
    return NULL;
}
static int gwide_entry_in_group(uintptr_t at, const unsigned char *entry, unsigned *wide) {
    for (unsigned k = 0; k < 2; k++) {
        uintptr_t list[2];
        if (!gwide_vector((const void *)(at + (k ? GWIDE_WIDE : GWIDE_NEAR)), GWIDE_ENTRY,
                          GWIDE_GROUPS_MAX * 16u, list) ||
            (uintptr_t)entry < list[0] || (uintptr_t)entry >= list[1] ||
            ((uintptr_t)entry - list[0]) % GWIDE_ENTRY) {
            continue;
        }
        *wide = k;
        return 1;
    }
    return 0;
}
static int gwide_entry_in_record(uintptr_t r, uint64_t sector, const unsigned char *entry,
                                 uintptr_t groups[2], unsigned *group, unsigned *wide, uintptr_t group_hint,
                                 uintptr_t *found_at) {
    const unsigned char *object = NULL;
    uint64_t id = 0;
    uintptr_t g[2];
    if (!read_local((const void *)r, &object, 8) || !object || !read_local(object + 8, &id, 8) ||
        id != sector || !gwide_vector((const void *)(r + 8), GWIDE_GROUP, GWIDE_GROUPS_MAX, g)) {
        return 0;
    }
    if (group_hint >= g[0] && group_hint < g[1] && !((group_hint - g[0]) % GWIDE_GROUP) &&
        gwide_entry_in_group(group_hint, entry, wide)) {
        groups[0] = g[0];
        groups[1] = g[1];
        *group = (unsigned)((group_hint - g[0]) / GWIDE_GROUP);
        if (found_at) {
            *found_at = group_hint;
        }
        return 1;
    }
    for (uintptr_t at = g[0]; at < g[1]; at += GWIDE_GROUP) {
        if (gwide_entry_in_group(at, entry, wide)) {
            groups[0] = g[0];
            groups[1] = g[1];
            *group = (unsigned)((at - g[0]) / GWIDE_GROUP);
            if (found_at) {
                *found_at = at;
            }
            return 1;
        }
    }
    return 0;
}
/* The sector entry, group index and list (0 near, 1 wide) of a scan entry, found by its sector's runtime ID
 * (+0x08). */
static const unsigned char *gwide_entry_home(const unsigned char *worker, const unsigned char *entry,
                                             uintptr_t groups[2], unsigned *group, unsigned *wide) {
    uintptr_t records[2];
    uint64_t sector = 0;
    if (!worker || !entry || !read_local(entry + 8, &sector, 8) || !sector ||
        !gwide_vector(worker + GWIDE_SECTORS, GWIDE_RECORD, GWIDE_RECORDS_MAX, records)) {
        return NULL;
    }
    /* Open-addressed sector-ID cache with last-group hint: O(1) hit, fully re-validated against live vectors. */
    const unsigned home = gwide_hash_u64(sector);
    unsigned put = home;
    int put_found = 0;
    for (unsigned p = 0; p < GWIDE_LOOKUP_PROBES; p++) {
        const unsigned idx = (home + p) & (GWIDE_LOOKUP_SLOTS - 1u);
        gwide_sector_slot_t *s = &gwide_sector_cache[idx];
        if (!s->sector) {
            if (!put_found) {
                put = idx;
                put_found = 1;
            }
            break;
        }
        if (s->sector == sector) {
            put = idx;
            put_found = 1;
            uintptr_t found_at = 0;
            if (gwide_record_aligned(s->record, records) &&
                gwide_entry_in_record(s->record, sector, entry, groups, group, wide, s->group_at, &found_at)) {
                s->group_at = found_at;
                return (const unsigned char *)s->record;
            }
            break;
        }
    }
    for (uintptr_t r = records[0]; r < records[1]; r += GWIDE_RECORD) {
        uintptr_t found_at = 0;
        if (gwide_entry_in_record(r, sector, entry, groups, group, wide, 0, &found_at)) {
            gwide_sector_cache[put].sector = sector;
            gwide_sector_cache[put].record = r;
            gwide_sector_cache[put].group_at = found_at;
            return (const unsigned char *)r;
        }
    }
    return NULL;
}
static gwide_apply_fn gwide_native(void) {
    return gwide_apply_override ? gwide_apply_override : (gwide_apply_fn)(void *)(X4P(GWIDE_APPLY));
}
#endif
static void gwide_fail(const char *stage) {
    gwide_stage = stage;
    InterlockedIncrement64(&gwide_failures);
}
