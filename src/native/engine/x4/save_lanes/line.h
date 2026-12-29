/* A save as a line of parts: helpers fill it in any order, one signer empties it in the file's order.
 * A part is a block of X4's own text or a whole sector. Helpers write the sectors (calls.sector) and pack
 * every block; the signer hands the plain text to calls.sign and the packed blocks to calls.put, so the file
 * is one ordinary .gz whose bytes depend on the text alone, never on the number of helpers or on time.
 * Included behind session/join/deflate.h, crc_join.h and text_cut.h. */
#pragma once

#ifdef _WIN32
#define SVL_SECTORS 1000u /* the mark has three digits */
/* Plain text waiting for the signer, in bytes; the sectors' and X4's own are counted apart, for X4's may lie
 * behind the very sector the signer stands at. Beyond it no sector is begun but that one, and X4's text waits
 * as with its own job. Bytes and not blocks: each mark ends a block, so a hundred small ones are nothing. The
 * part at the head is always begun: the signer goes on meanwhile. */
#define SVL_ROOM ((size_t)256 << 20)
#define SVL_STAND_MS 10000u /* so long without a move, twice: a fault */

typedef struct svl_block {
    struct svl_block *next, *next_job; /* of the same part; that waits for a packer */
    unsigned char *text;
    size_t size, held; /* held: so much of the line's room, a sector's text alone */
    gzd_out packed;
    uint32_t crc;
    int ready;
} svl_block;
typedef struct svl_part {
    struct svl_part *next;
    svl_block *first, *last;
    int taken, whole, linked; /* a helper has it; no more blocks come; it stands in the line */
    int own;           /* X4's text: the part is freed when it leaves the line */
} svl_part;
typedef struct {
    /* on a helper, by its number: writes the sector */
    int (*sector)(void *context, unsigned helper, unsigned sector, svl_cutter *out);
    int (*sign)(void *context, const unsigned char *text, size_t size);
    int (*put)(void *context, const unsigned char *bytes, size_t size);
    void *context;
} svl_calls;
typedef struct {
    CRITICAL_SECTION lock;
    CONDITION_VARIABLE changed;
    svl_calls calls;
    unsigned depth;    /* how far the packer looks back (gzd_out) */
    svl_part *sectors; /* count of them; their marks say where each belongs */
    unsigned count, next, taken, written;
    int go; /* the sectors may be begun; still 0 at the text's end: X4 wrote them itself */
    svl_part *head, *tail;
    svl_block *jobs, *jobs_last;
    size_t held, own, room, block; /* sectors' text not signed yet, X4's own; the room of each */
    size_t most;                   /* of both together, at any time */
    int ended, failed;
    uint32_t crc;
    uint64_t bytes; /* signed so far, with their CRC */
    /* the clock, all threads together: sectors written (with their packing), the longest one, packing,
     * signing with the file's writing; and when the signer was through */
    uint64_t wrote, longest, packing, signing, through;
} svl_line;

static uint64_t svl_clock(void) {
    LARGE_INTEGER t;
    QueryPerformanceCounter(&t);
    return (uint64_t)t.QuadPart;
}

static int svl_line_open(svl_line *l, const svl_calls *calls, unsigned count, size_t block, size_t room) {
    memset(l, 0, sizeof(*l));
    InitializeCriticalSection(&l->lock);
    InitializeConditionVariable(&l->changed);
    gzd_crc_init();
    l->calls = *calls;
    l->block = block;
    l->room = room;
    l->sectors = calloc(count ? count : 1u, sizeof(*l->sectors));
    l->failed = !l->sectors || count > SVL_SECTORS;
    l->count = l->failed ? 0 : count;
    return !l->failed;
}
static void svl_line_fail(svl_line *l) {
    EnterCriticalSection(&l->lock);
    l->failed = 1;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
static void svl_block_free(svl_block *b) {
    if (b) {
        free(b->text);
        free(b->packed.data);
        free(b);
    }
}
/* A block of `text`, which is the block's from now on; NULL (the text freed) without memory. */
static svl_block *svl_block_new(unsigned char *text, size_t size) {
    svl_block *const b = calloc(1, sizeof(*b));
    if (!b) {
        free(text);
        return NULL;
    }
    b->text = text;
    b->size = size;
    return b;
}
static int svl_block_pack(const svl_line *l, svl_block *b) {
    b->packed.depth = l->depth;
    b->crc = gzd_crc(0, b->text, b->size);
    return gzd_chunk(b->text, b->size, 0, &b->packed);
}
/* Under the lock. */
static void svl_part_link(svl_line *l, svl_part *p) {
    p->linked = 1;
    if (l->tail) {
        l->tail->next = p;
    } else {
        l->head = p;
    }
    l->tail = p;
}
static void svl_part_add(svl_line *l, svl_part *p, svl_block *b) {
    if (p->last) {
        p->last->next = b;
    } else {
        p->first = b;
    }
    p->last = b;
    l->held += b->held;
    l->most = l->held + l->own > l->most ? l->held + l->own : l->most;
}

/* ---- X4's own text: the cutter's pieces go into the line ---- */

static void svl_line_text(svl_line *l, unsigned char *text, size_t size) {
    svl_block *const b = svl_block_new(text, size);
    svl_part *const p = b ? calloc(1, sizeof(*p)) : NULL;
    if (!p) {
        svl_block_free(b);
        svl_line_fail(l);
        return;
    }
    p->own = p->whole = 1;
    EnterCriticalSection(&l->lock);
    while (l->own >= l->room && !l->failed) {
        SleepConditionVariableCS(&l->changed, &l->lock, INFINITE);
    }
    l->own += size;
    svl_part_add(l, p, b);
    svl_part_link(l, p);
    if (l->jobs) {
        l->jobs_last->next_job = b;
    } else {
        l->jobs = b;
    }
    l->jobs_last = b;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
/* An svl_piece; context: the line. */
static void svl_line_piece(void *context, unsigned char *text, size_t size, unsigned sector) {
    svl_line *const l = context;
    if (text) {
        svl_line_text(l, text, size);
        return;
    }
    EnterCriticalSection(&l->lock);
    if (sector < l->count && !l->sectors[sector].linked) {
        svl_part_link(l, &l->sectors[sector]);
    } else {
        l->failed = 1;
    }
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
/* X4's text is at its end (whole: every sector's mark was met). */
static void svl_line_end(svl_line *l, int whole) {
    EnterCriticalSection(&l->lock);
    l->ended = 1;
    l->failed |= !whole;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}

/* ---- The helpers ---- */

typedef struct {
    svl_line *line;
    svl_part *part;
} svl_into;
/* An svl_piece; context: an svl_into. The helper that wrote the text packs it. */
static void svl_sector_piece(void *context, unsigned char *text, size_t size, unsigned sector) {
    const svl_into *const into = context;
    svl_line *const l = into->line;
    svl_block *const b = svl_block_new(text, size);
    const uint64_t begin = svl_clock();
    (void)sector;
    if (!b || !svl_block_pack(l, b)) {
        svl_block_free(b);
        svl_line_fail(l);
        return;
    }
    b->ready = 1;
    b->held = size;
    const uint64_t packing = svl_clock() - begin;
    EnterCriticalSection(&l->lock);
    l->packing += packing;
    svl_part_add(l, into->part, b);
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
static void svl_help_sector(svl_line *l, unsigned helper, unsigned sector) {
    svl_into into = {l, &l->sectors[sector]};
    svl_cutter out;
    const uint64_t begin = svl_clock();
    int ok = svl_cut_open(&out, 0, l->block, svl_sector_piece, &into);
    if (ok) {
        ok = l->calls.sector(l->calls.context, helper, sector, &out);
        ok &= svl_cut_end(&out);
    }
    const uint64_t wrote = svl_clock() - begin;
    EnterCriticalSection(&l->lock);
    l->wrote += wrote;
    l->longest = wrote > l->longest ? wrote : l->longest;
    into.part->whole = 1;
    l->written++;
    l->failed |= !ok;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
static void svl_help_block(svl_line *l, svl_block *b) {
    const uint64_t begin = svl_clock();
    const int ok = svl_block_pack(l, b);
    const uint64_t packing = svl_clock() - begin;
    EnterCriticalSection(&l->lock);
    l->packing += packing;
    b->ready = ok;
    l->failed |= !ok;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
/* Under the lock: a sector to write now, the caller's from here on; the count: none at present. */
static unsigned svl_sector_take(svl_line *l) {
    svl_part *const head = l->head;
    unsigned sector = l->count;
    while (l->next < l->count && l->sectors[l->next].taken) {
        l->next++;
    }
    if (l->go && head && !head->own && !head->taken) {
        sector = (unsigned)(head - l->sectors);
    } else if (l->go && l->held < l->room) {
        sector = l->next;
    }
    if (sector < l->count) {
        l->sectors[sector].taken = 1;
        l->taken++;
    }
    return sector;
}
static void svl_line_go(svl_line *l) {
    EnterCriticalSection(&l->lock);
    l->go = 1;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
}
/* The next work: a block to pack, else a sector to write (*sector); neither, *sector the count: no more. */
static svl_block *svl_help_next(svl_line *l, unsigned *sector) {
    svl_block *b = NULL;
    *sector = l->count;
    EnterCriticalSection(&l->lock);
    while (!l->failed && !(l->ended && !l->jobs && (!l->go || l->taken == l->count))) {
        if (l->jobs) {
            b = l->jobs;
            l->jobs = b->next_job;
            break;
        }
        *sector = svl_sector_take(l);
        if (*sector < l->count) {
            break;
        }
        SleepConditionVariableCS(&l->changed, &l->lock, INFINITE);
    }
    LeaveCriticalSection(&l->lock);
    return b;
}
/* A helper's whole work; any number of threads, from the opening to the end. */
static void svl_help(svl_line *l, unsigned helper) {
    for (;;) {
        unsigned sector;
        svl_block *const b = svl_help_next(l, &sector);
        if (b) {
            svl_help_block(l, b);
        } else if (sector < l->count) {
            svl_help_sector(l, helper, sector);
        } else {
            return;
        }
    }
}
/* Under the lock, behind a fault: no sector is begun any more; the helpers that are in one come out of it,
 * for the saver holds X4's locks for them. Not without end: one of them may want such a lock itself. */
static void svl_help_stop(svl_line *l) {
    int stood = 0;
    while (l->written < l->taken && stood < 3) {
        stood += !SleepConditionVariableCS(&l->changed, &l->lock, SVL_STAND_MS);
    }
}
/* The saver's own thread, behind its walk: writes sectors too, until every one is written. 1: all are. */
static int svl_help_out(svl_line *l, unsigned helper) {
    int stood = 0; /* as in svl_sign_next */
    EnterCriticalSection(&l->lock);
    while (!l->failed && l->written < l->count) {
        const unsigned sector = svl_sector_take(l);
        if (sector < l->count) {
            LeaveCriticalSection(&l->lock);
            svl_help_sector(l, helper, sector);
            EnterCriticalSection(&l->lock);
            stood = 0;
        } else if (stood) {
            l->failed = 1;
            WakeAllConditionVariable(&l->changed);
        } else {
            stood = !SleepConditionVariableCS(&l->changed, &l->lock, SVL_STAND_MS);
        }
    }
    svl_help_stop(l);
    const int well = !l->failed;
    LeaveCriticalSection(&l->lock);
    return well;
}

/* ---- The signer ---- */

/* Under the lock: the part at the line's head has given its last block. A sector that nobody has begun yet
 * may stand at the head now; with the room full it is the only one to begin, and the helpers sleep. */
static void svl_part_leave(svl_line *l) {
    svl_part *const p = l->head;
    l->head = p->next;
    if (!l->head) {
        l->tail = NULL;
    }
    if (p->own) {
        free(p);
    }
    WakeAllConditionVariable(&l->changed);
}
/* The next block in the file's order, packed; NULL at the end, and at a fault. X4 may be without text for any
 * time; a part at the head may not stand. */
static svl_block *svl_sign_next(svl_line *l) {
    svl_block *b = NULL;
    int stood = 0; /* for SVL_STAND_MS; the head is looked at once more */
    EnterCriticalSection(&l->lock);
    while (!l->failed && !b) {
        svl_part *const p = l->head;
        if (p && p->first && p->first->ready) {
            b = p->first;
            p->first = b->next;
            if (!p->first) {
                p->last = NULL;
            }
        } else if (p && !p->first && p->whole) {
            svl_part_leave(l);
        } else if (!p && l->ended) {
            break;
        } else if (stood) {
            l->failed = 1;
            WakeAllConditionVariable(&l->changed);
        } else {
            const BOOL moved = SleepConditionVariableCS(&l->changed, &l->lock, p ? SVL_STAND_MS : INFINITE);
            stood = p && !moved;
        }
    }
    LeaveCriticalSection(&l->lock);
    return b;
}
static int svl_sign_block(svl_line *l, svl_block *b) {
    const uint64_t begin = svl_clock();
    const int ok = l->calls.sign(l->calls.context, b->text, b->size) &&
                   l->calls.put(l->calls.context, b->packed.data, b->packed.size);
    l->crc = svl_crc_join(l->crc, b->crc, b->size);
    l->bytes += b->size;
    l->signing += svl_clock() - begin;
    EnterCriticalSection(&l->lock);
    l->held -= b->held;
    l->own -= b->held ? 0 : b->size;
    l->failed |= !ok;
    WakeAllConditionVariable(&l->changed);
    LeaveCriticalSection(&l->lock);
    svl_block_free(b);
    return ok;
}
/* The signer's whole work, one thread: the file's first byte to the end of the line. 1 without a fault. */
static int svl_sign(svl_line *l) {
    static const unsigned char head[10] = {0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff};
    if (!l->calls.put(l->calls.context, head, sizeof(head))) {
        svl_line_fail(l);
    }
    for (svl_block *b = svl_sign_next(l); b; b = svl_sign_next(l)) {
        svl_sign_block(l, b);
    }
    l->through = svl_clock();
    return !l->failed;
}
/* Behind the signer: `text` as the file's last block (X4 signs it itself), then checksum and length. */
static int svl_line_close(svl_line *l, const unsigned char *text, size_t size) {
    gzd_out last;
    memset(&last, 0, sizeof(last));
    int ok = !l->failed && gzd_chunk(text, size, 1, &last) &&
             l->calls.put(l->calls.context, last.data, last.size);
    free(last.data);
    const uint32_t end[2] = {svl_crc_join(l->crc, gzd_crc(0, text, size), size), (uint32_t)(l->bytes + size)};
    ok = ok && l->calls.put(l->calls.context, (const unsigned char *)end, sizeof(end));
    return ok;
}
static void svl_part_clear(svl_part *p) {
    while (p->first) {
        svl_block *const b = p->first;
        p->first = b->next;
        svl_block_free(b);
    }
}
/* When no thread is in the line any more: what a fault left behind is freed too. */
static void svl_line_free(svl_line *l) {
    while (l->head) {
        svl_part_clear(l->head);
        svl_part_leave(l);
    }
    for (unsigned i = 0; l->sectors && i < l->count; i++) {
        svl_part_clear(&l->sectors[i]);
    }
    free(l->sectors);
    DeleteCriticalSection(&l->lock);
}
#endif
