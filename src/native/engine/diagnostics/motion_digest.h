/* Hash nearby ship motion each step and one slice of remote space every 64 steps.
 * Sort the blocks by portable identity before publishing them. The diagnostic ring
 * keeps exact per-ship rows in hash order, including docked ships and platform state.
 * A capped walk contributes a marker. On overflow only order-independent counts remain.
 * The spaces are walked one after the other, or by up to MDG_WALKS threads at once (X4MP_V3_PROBE part 16,
 * diagnostics/lua/motion_beside.h): each leaves rows and blocks of its own, and the step's hash is made of all
 * blocks in the order of their keys, so it does not depend on who walked what. */
#include "core/v3_probe.h"
#include "x4/diagnostics/motion_layout.h"
#define MDG_PERIOD 64u
#define MDG_DEPTH 8u
#define MDG_ENTRIES_MAX 2048u              /* sectors and cluster highways */
#define MDG_SPACES_MAX 1024u               /* spaces a step hashes */
#define MDG_SPACE_CHILDREN 32768u
#define MDG_SPACE_SHIPS 2048u
#define MDG_STEP_ROWS 16384u
#define MDG_RING_STEPS 256u
#define MDG_RING_ROWS 131072u
#define MDG_FLAG_NEAR 1u
#define MDG_FLAG_SLICE 2u
#define MDG_FLAG_NOKEY 4u                  /* no portable key */
#define MDG_FLAG_UNREAD 8u                 /* its controller's state unreadable */
#define MDG_FLAG_UNKNOWN 16u               /* a controller of a kind the census does not read either */
#define MDG_FLAG_CAPPED 32u                /* a marker row: the space held too many children or ships */
#define MDG_FLAG_DOCKED 64u                /* a ship in a docking bay of a near space (space = the bay) */
/* Slice watch (diagnostic, native_gate_motion_slice_watch = k, 1..64; default off): every step, after the step's
 * hash, the ships of the slice entries of index k-1 (the sectors and highways step 64n+k-1 hashes) go into the ring
 * as extra rows, never into the hash: a WATCH row (the bank the step produced, as above) and, for a
 * NavigationController, an OTHER row: the other bank's words, count = the read selector | the controller's cursor
 * +0xc8 << 8 | 1 << 16 when its Agent (+0x40, back pointer +0xef0) is read | the Agent's +0xf79 << 20 | +0xf7a << 24,
 * ctl = the Agent's flight model vtable RVA (+0xf10; 0 none), aux = the portable key of the Agent's reference +0xef8
 * (its runtime ID with bit 63 when it has no key). A far ship of one sector showed its pose equal and its velocity
 * apart at one slice step only; the sampled rows cannot say which bank or frame it came from. */
#define MDG_FLAG_WATCH 128u
#define MDG_FLAG_OTHER 256u
#define MDG_CTL_NONE 0u
typedef struct {
    uint64_t key, space; /* portable keys (0: none) */
    uint32_t type, ctl, flags, count; /* count: a marker row's children */
    uint32_t words
            [18]; /* six vectors' x/y/z bits; a dock controller: its state's 64-bit hash in words[0..1] */
    uint64_t aux; /* a docked row: its bay's platform hash; a ship that flies by a formula: its clock's (0 otherwise) */
    uint64_t hash;
} mdg_row;
typedef struct {
    uint64_t key, hash;
    uint32_t first, count, flags, walk; /* walk: whose rows (mdg.walks) */
} mdg_block;
typedef struct {
    uint64_t tick, hash, first, tlate;
    uint32_t count, near_rows, slice_rows, spaces;
} mdg_step; /* tlate: see MOTION_STEP */
typedef struct {
    uint64_t key, runtime;
} mdg_entry;
typedef struct {
    uint64_t key, hash;
    const mdg_row *row;
} mdg_ref;
#define MDG_WALKS 3u /* two lanes and the frame thread */
#define MDG_TASKS_MAX (PILOT_SLOTS + MDG_ENTRIES_MAX / MDG_PERIOD + 1u)
/* What one thread leaves of the spaces it walked in a step: rows, blocks and counts. */
typedef struct {
    mdg_row *rows; /* MDG_STEP_ROWS */
    unsigned nrows, nblocks, children;
    int overflow;
    uint64_t tally, unread_spaces;
    uint64_t capped, nokey, unread, unknown, docked_rows, dock_capped;
    uint64_t bays, bays_read; /* docking bays walked; those whose key and platform were read */
    uint64_t dock_children;   /* children the docked walks read */
    uint64_t near_ticks;      /* the near spaces' time (counter ticks) */
    uint64_t index_rows, index_ties, index_mismatch, watch_rows, watch_dropped;
    mdg_block blocks[MDG_SPACES_MAX];
    mdg_ref refs[MDG_STEP_ROWS];
} mdg_walk;
/* A space to walk: a near one, or an entry of the slice (space NULL: looked up by its ID). */
typedef struct {
    unsigned char *space;
    uint64_t runtime, key;
} mdg_task;
static struct {
    int armed;
    mdg_walk walks[MDG_WALKS];
    mdg_task tasks[MDG_TASKS_MAX]; /* this step's */
    unsigned ntasks;
    LONGLONG from;                    /* when the step's part was begun */
    mdg_block blocks[MDG_SPACES_MAX]; /* the step's, of all walks, in the hash's order */
    mdg_entry entries[MDG_ENTRIES_MAX];
    unsigned nentries, entries_full;
    uint64_t entries_tick; /* the step the slice list was built at (0: never) */
    mdg_row *ring; /* MDG_RING_ROWS rows */
    mdg_step steps[MDG_RING_STEPS];
    uint64_t ring_written; /* rows written to the ring since the start */
    uint64_t calls, us, max_us, sum_us, last_tick, last_hash, capped, nokey, unread, unknown;
    unsigned last_near, last_slice, last_spaces, last_children, galaxy_missing;
    mdg_row shadow[MDG_SPACE_SHIPS]; /* index 2 alone, which one thread walks */
    unsigned index;
    uint64_t index_rows, index_ties, index_mismatch;
    int overflow;
    uint64_t overflows, dock_capped;
    unsigned last_docked;
    uint64_t bays, bays_read, dock_children, near_ticks; /* of all walks */
    unsigned watch_slice; /* 0: off; k: slice index k-1 every step (MDG_FLAG_WATCH) */
    uint64_t watch_rows, watch_dropped;
} mdg;
static const char *mdg_stage = "not_started";

static uint64_t mdg_mix(uint64_t h, uint64_t v) {
    return lockstep_mix(h ^ v ^ 0x6d6f74696f6e3121ULL);
}
#include "x4/diagnostics/motion_controller.h"
static uint64_t mdg_row_hash(const mdg_row *r) {
    uint64_t h = mdg_mix(0, r->key);
    h = mdg_mix(h, r->space);
    h = mdg_mix(h, (uint64_t)r->type | (uint64_t)r->ctl << 32);
    h = mdg_mix(h, (uint64_t)(r->flags & ~(MDG_FLAG_NEAR | MDG_FLAG_SLICE)) | (uint64_t)r->count << 32);
    for (unsigned i = 0; i < 18; i += 2) {
        h = mdg_mix(h, (uint64_t)r->words[i] | (uint64_t)r->words[i + 1] << 32);
    }
    if ((r->flags & MDG_FLAG_DOCKED) || mdg_by_formula(r->ctl)) {
        h = mdg_mix(h, r->aux);
    }
    return h;
}
static int mdg_row_order(const void *x, const void *y) {
    const mdg_row *a = x, *b = y;
    if (a->key != b->key) {
        return a->key < b->key ? -1 : 1;
    }
    return a->hash < b->hash ? -1 : a->hash > b->hash;
}
/* X4MP_MOTION_INDEX=1 sorts references, 2 compares the resulting rows and hash to the original sort.
 * Only its walk's thread writes a walk's scratch array. A block never exceeds MDG_SPACE_SHIPS (a cap emits one
 * row). */

static int mdg_ref_order(const void *x, const void *y) {
    const mdg_ref *a = x, *b = y;
    if (a->key != b->key) {
        return a->key < b->key ? -1 : 1;
    }
    return a->hash < b->hash ? -1 : a->hash > b->hash;
}
static uint64_t mdg_block_hash(const mdg_block *b, const mdg_ref *refs) {
    const mdg_row *rows = mdg.walks[b->walk].rows + b->first;
    uint64_t h = mdg_mix(0x5350414345ULL, b->key);
    h = mdg_mix(h, b->count);
    for (unsigned i = 0; i < b->count; i++) {
        h = mdg_mix(h, refs ? refs[i].hash : rows[i].hash);
    }
    return h;
}
/* Sort within a space. Keep block offsets stable when the blocks themselves are sorted later. */
static uint64_t mdg_order_block(const mdg_block *b) {
    mdg_walk *o = &mdg.walks[b->walk];
    mdg_row *rows = o->rows + b->first;
    const unsigned n = b->count;
    if (mdg.index && n > 1 && n <= MDG_SPACE_SHIPS) {
        mdg_ref *refs = o->refs + b->first;
        for (unsigned i = 0; i < n; i++) {
            refs[i] = (mdg_ref){rows[i].key, rows[i].hash, &rows[i]};
        }
        qsort(refs, n, sizeof(*refs), mdg_ref_order);
        /* A qsort tie can reorder different raw payloads differently at the two record widths.
         * Fall back for the entire block so the forensic ring stays byte-for-byte identical too. */
        for (unsigned i = 1; i < n; i++) {
            if (refs[i - 1].key == refs[i].key && refs[i - 1].hash == refs[i].hash) {
                ++o->index_ties;
                refs[0].row = NULL;
                qsort(rows, n, sizeof(*rows), mdg_row_order);
                return mdg_block_hash(b, NULL);
            }
        }
        o->index_rows += n;
        const uint64_t indexed = mdg_block_hash(b, refs);
        if (mdg.index == 1) {
            return indexed;
        }
        for (unsigned i = 0; i < n; i++) {
            mdg.shadow[i] = *refs[i].row;
        }
        qsort(rows, n, sizeof(*rows), mdg_row_order);
        const uint64_t old = mdg_block_hash(b, NULL);
        if (indexed != old || memcmp(mdg.shadow, rows, n * sizeof(*rows))) {
            ++o->index_mismatch;
        }
        return old;
    }
    qsort(rows, n, sizeof(*rows), mdg_row_order);
    return mdg_block_hash(b, NULL);
}
/* One gather into the ring in final block order. Singletons include missing-sector markers,
 * which have no index. Off and verify both publish the original sort's complete rows. */
static void mdg_ring_block(const mdg_block *b) {
    const unsigned n = b->count;
    if (!n) {
        return;
    }
    const mdg_walk *o = &mdg.walks[b->walk];
    const mdg_ref *refs = mdg.index == 1 && n > 1 && n <= MDG_SPACE_SHIPS && o->refs[b->first].row
                                  ? o->refs + b->first
                                  : NULL;
    for (unsigned j = 0; j < n; j++) {
        mdg.ring[(mdg.ring_written + j) % MDG_RING_ROWS] = refs ? *refs[j].row : o->rows[b->first + j];
    }
    mdg.ring_written += n;
}

static int mdg_block_order(const void *x, const void *y) {
    const mdg_block *a = x, *b = y;
    if (a->key != b->key) {
        return a->key < b->key ? -1 : 1;
    }
    return a->hash < b->hash ? -1 : a->hash > b->hash;
}
/* One space's ships into this step's rows (a block). A step whose rows or spaces do not fit
 * (overflow) keeps walking and counting: its hash is then the overflow marker and the counts
 * (each space's ships, or its cap), which no order changes. */
typedef struct {
    mdg_walk *out; /* whose rows it writes */
    uint64_t space;
    unsigned flags, children, ships, dock_children, dock_capped;
    int no_docks; /* near, but its sector had an owner once: what lies in docks there was not compared since */
} mdg_space_walk;
#ifdef X4_RUST_BRIDGE
/* A SHIP WITH A TUNNEL'S CONTROLLER IN FRONT. That one says nothing of where the ship is, so its row is the same wherever
 * along the highway this PC has it, and two PCs that had it at two places there went on in step until it changed its zone
 * (row 614). What steers it stands behind: the digest that has goes into a sum beside the step's own, which stops nobody
 * (perf/sector_owner/fronts.rs). `is_bare`: it hangs in no tunnel. 0: it has no such controller. */
#define MDG_FRONT_OWN 0x80u
static int mdg_behind(const unsigned char *ship, const mdg_row *r, uint64_t *hash, int *is_bare) {
    unsigned char *front = NULL, *own = NULL, *up = NULL;
    uintptr_t is = 0;
    if (r->ctl != X4_RVA_HIGHWAY_SHIP_CONTROLLER_VTABLE_2C3F090 || !mdg_read(ship + 0x200, &front, 8) ||
        !mdg_read(front + MDG_FRONT_OWN, &own, 8) || !own || !mdg_read(own, &is, 8) ||
        is != (uintptr_t)X4P(MDG_NAV_VTABLE)) {
        return 0;
    }
    mdg_row behind = *r;
    behind.ctl = MDG_NAV_VTABLE;
    mdg_nav_motion(own, &behind);
    *hash = mdg_row_hash(&behind);
    *is_bare = !(mdg_read(ship + 0x70, &up, 8) && up && mdg_read(up, &is, 8) &&
                 is == (uintptr_t)X4P(X4_RVA_HIGHWAY_SCENE_VTABLE));
    return 1;
}
extern void x4sown_front_seen(uint64_t hash, int32_t is_bare);
#endif
/* One ship's row: space is the near space's key, or a docked ship's bay key (with its platform hash). */
static int mdg_ship_row(mdg_space_walk *w, unsigned char *ship, uint64_t runtime, uint32_t type,
                        uint64_t space, unsigned flags, uint64_t aux) {
    mdg_walk *o = w->out;
    if (++w->ships > MDG_SPACE_SHIPS) {
        return 0;
    }
    if (o->overflow || o->nrows >= MDG_STEP_ROWS) {
        o->overflow = 1;
        return 1;
    }
    mdg_row *r = &o->rows[o->nrows++];
    memset(r, 0, sizeof(*r));
    r->key = mdg_key(runtime);
    r->space = space;
    r->type = type;
    r->flags = flags;
    r->aux = aux;
    if (!r->key) {
        r->flags |= MDG_FLAG_NOKEY;
        ++o->nokey;
    }
    mdg_motion(ship, r);
    if (r->flags & MDG_FLAG_UNREAD) {
        ++o->unread;
    }
    if (r->flags & MDG_FLAG_UNKNOWN) {
        ++o->unknown;
    }
    if (flags & MDG_FLAG_DOCKED) {
        ++o->docked_rows;
    }
    r->hash = mdg_row_hash(r);
#ifdef X4_RUST_BRIDGE
    uint64_t behind = 0;
    int is_bare = 0;
    if (!(flags & MDG_FLAG_WATCH) && mdg_behind(ship, r, &behind, &is_bare)) {
        x4sown_front_seen(behind, is_bare);
    }
#endif
    if (flags & MDG_FLAG_WATCH) {
        ++o->watch_rows;
        if (r->ctl == MDG_NAV_VTABLE) {
            mdg_watch_other(o, ship, r);
        }
    }
    return 1;
}
#ifdef X4_RUST_BRIDGE
extern int x4sown_left_out(uint64_t key);
extern int32_t x4sown_near_left_out(uintptr_t space);
extern int32_t x4sown_object_left_out(uintptr_t object);
#endif
/* The sector `space` lies in had an owner, or has one (perf/sector_owner). */
static int mdg_was_owned(unsigned char *space) {
#ifdef X4_RUST_BRIDGE
    return x4sown_object_left_out((uintptr_t)space) != 0;
#else
    (void)space;
    return 0;
#endif
}
#include "x4/diagnostics/motion_spaces.h"
static int mdg_alloc_walk(mdg_walk *o) {
    if (!o->rows) {
        o->rows = VirtualAlloc(NULL, sizeof(*o->rows) * MDG_STEP_ROWS, MEM_COMMIT | MEM_RESERVE,
                               PAGE_READWRITE);
#ifdef SESSION_BUFFER
        SESSION_BUFFER(o->rows);
#endif
    }
    return o->rows != NULL;
}
static int mdg_alloc(void) {
    if (!mdg.ring) {
        mdg.ring = VirtualAlloc(NULL, sizeof(*mdg.ring) * MDG_RING_ROWS, MEM_COMMIT | MEM_RESERVE,
                                PAGE_READWRITE);
#ifdef SESSION_BUFFER
        SESSION_BUFFER(mdg.ring);
#endif
    }
    return mdg_alloc_walk(&mdg.walks[0]) && mdg.ring;
}
static void mdg_walk_clear(mdg_walk *o) {
    memset(&o->nrows, 0, offsetof(mdg_walk, blocks) - offsetof(mdg_walk, nrows));
}

static unsigned char *mdg_near_tasks(void) {
    /* NEAR: the spaces holding a slot ship (each once) */
    unsigned char *held[PILOT_SLOTS], *galaxy = NULL;
    unsigned nheld = 0;
    for (unsigned i = 0; i < pilot_slot_count && i < PILOT_SLOTS; i++) {
        unsigned char *ship = mdg_live(mdg_find(pilot_slots[i].runtime), NULL, NULL);
        uint64_t runtime = 0;
        if (!ship) {
            continue;
        }
        if (!galaxy) {
            galaxy = mdg_galaxy(ship);
        }
        unsigned char *space = mdg_space_of(ship, &runtime);
        if (!space) {
            continue;
        }
#ifdef X4_RUST_BRIDGE
        if (x4sown_near_left_out((uintptr_t)space)) { /* a script put the player into a sector that has an owner still */
            continue;
        }
#endif
        unsigned seen = 0;
        for (unsigned j = 0; j < nheld; j++) {
            seen |= held[j] == space;
        }
        if (seen) {
            continue;
        }
        held[nheld++] = space;
        mdg.tasks[mdg.ntasks++] = (mdg_task){space, runtime, 0};
    }
    return galaxy;
}

/* The step's spaces: the near ones, then this step's entries of the slice list, which is built at each
 * period's start (and at the first call). */
static void mdg_tasks_make(uint64_t tick) {
    LARGE_INTEGER from;
    QueryPerformanceCounter(&from);
    mdg.from = from.QuadPart;
    mdg.ntasks = 0;
    for (unsigned i = 0; i < MDG_WALKS; i++) {
        mdg_walk_clear(&mdg.walks[i]);
    }
    unsigned char *galaxy = mdg_near_tasks();
    mdg_stage = "slice";
    if (!mdg.entries_tick || !mdg.nentries || tick % MDG_PERIOD == 0) {
        mdg_list_build(galaxy, tick);
    }
    for (unsigned i = (unsigned)(tick % MDG_PERIOD); i < mdg.nentries; i += MDG_PERIOD) {
#ifdef X4_RUST_BRIDGE
        if (x4sown_left_out(mdg.entries[i].key)) { /* one PC decides for it (perf/sector_owner) */
            continue;
        }
#endif
        mdg.tasks[mdg.ntasks++] = (mdg_task){NULL, mdg.entries[i].runtime, mdg.entries[i].key};
    }
}
/* An entry that is gone: a marker, the same on every client. */
static void mdg_slice_gone(mdg_walk *o, uint64_t key) {
    o->tally += mdg_mix(mdg_mix(MDG_FLAG_SLICE, key), 0xfffffffcu);
    if (o->overflow || o->nrows >= MDG_STEP_ROWS || o->nblocks >= MDG_SPACES_MAX) {
        o->overflow = 1;
        return;
    }
    mdg_row *r = &o->rows[o->nrows];
    memset(r, 0, sizeof(*r));
    r->space = key;
    r->flags = MDG_FLAG_SLICE | MDG_FLAG_CAPPED;
    r->count = 0xfffffffcu;
    r->hash = mdg_row_hash(r);
    o->blocks[o->nblocks++] = (mdg_block){
            r->space, mdg_mix(0x474f4e45ULL, r->hash), o->nrows, 1, MDG_FLAG_SLICE, (uint32_t)(o - mdg.walks)};
    ++o->nrows;
}
/* One of the step's spaces, into the walk `o` of the thread that calls. */
static void mdg_task_run(mdg_walk *o, const mdg_task *t) {
    if (t->space) {
        LARGE_INTEGER from, to;
        QueryPerformanceCounter(&from);
        mdg_space(o, t->space, t->runtime, MDG_FLAG_NEAR);
        QueryPerformanceCounter(&to);
        o->near_ticks += (uint64_t)(to.QuadPart - from.QuadPart);
        return;
    }
    uint64_t runtime = 0;
    uint32_t type = 0;
    unsigned char *entry = mdg_live(mdg_find(t->runtime), &runtime, &type);
    if (!entry) {
        mdg_slice_gone(o, t->key);
        return;
    }
    mdg_space(o, entry, runtime, MDG_FLAG_SLICE); /* a highway, or the ships right under the sector */
    if (type != MDG_HIGHWAY && mdg_children(entry, mdg_slice_space, o) < 0) {
        ++o->unread;
        ++o->unread_spaces;
    }
}
/* All walks' blocks in one row: the near ones, then the slice's, each group in (key, hash) order. */
static unsigned mdg_gather(unsigned *near_blocks) {
    unsigned n = 0;
    for (unsigned slice = 0; slice < 2; slice++) {
        const unsigned first = n;
        for (unsigned i = 0; i < MDG_WALKS; i++) {
            const mdg_walk *o = &mdg.walks[i];
            for (unsigned j = 0; j < o->nblocks; j++) {
                const unsigned is_slice = o->blocks[j].flags & MDG_FLAG_NEAR ? 0u : 1u;
                if (is_slice == slice) {
                    mdg.blocks[n++] = o->blocks[j];
                }
            }
        }
        qsort(mdg.blocks + first, n - first, sizeof(*mdg.blocks), mdg_block_order);
        if (!slice) {
            *near_blocks = n;
        }
    }
    return n;
}
/* A walk's counts into the session's. */
static void mdg_count_walk(const mdg_walk *o) {
    mdg.last_children += o->children;
    mdg.last_docked += (unsigned)o->docked_rows;
    mdg.capped += o->capped;
    mdg.nokey += o->nokey;
    mdg.unread += o->unread;
    mdg.unknown += o->unknown;
    mdg.dock_capped += o->dock_capped;
    mdg.bays += o->bays;
    mdg.bays_read += o->bays_read;
    mdg.dock_children += o->dock_children;
    mdg.near_ticks += o->near_ticks;
    mdg.index_rows += o->index_rows;
    mdg.index_ties += o->index_ties;
    mdg.index_mismatch += o->index_mismatch;
}
/* What a step's walks left, together. */
typedef struct {
    uint64_t hash;
    unsigned rows, near_rows, blocks;
} mdg_total;
static mdg_total mdg_order_spaces(uint64_t tick) {
    mdg_total all = {0};
    uint64_t tally = 0, unread = 0; /* unread: sectors whose zones could not all be read */
    unsigned near_blocks = 0;
    mdg_stage = "hash";
    mdg.overflow = 0;
    mdg.last_children = mdg.last_docked = 0;
    for (unsigned i = 0; i < MDG_WALKS; i++) {
        const mdg_walk *o = &mdg.walks[i];
        all.rows += o->nrows;
        all.blocks += o->nblocks;
        tally += o->tally;
        unread += o->unread_spaces;
        mdg.overflow |= o->overflow;
        mdg_count_walk(o);
    }
    if (mdg.overflow || all.rows > MDG_STEP_ROWS || all.blocks > MDG_SPACES_MAX) {
        /* too much for the rows: the counts alone (no rows in the ring) */
        mdg.overflow = 1;
        ++mdg.overflows;
        const uint64_t h = mdg_mix(mdg_mix(0x4f564552464c4f57ULL, tick % MDG_PERIOD), tally);
        return (mdg_total){.hash = mdg_mix(mdg_mix(h, mdg.nentries), unread)};
    }
    all.blocks = mdg_gather(&near_blocks);
    uint64_t h = mdg_mix(0x4d4f54494f4e31ULL, tick % MDG_PERIOD);
    h = mdg_mix(h, mdg.nentries);
    h = mdg_mix(h, near_blocks);
    for (unsigned i = 0; i < all.blocks; i++) {
        h = mdg_mix(h, mdg.blocks[i].hash);
        all.near_rows += i < near_blocks ? mdg.blocks[i].count : 0u;
    }
    all.hash = mdg_mix(h, unread);
    return all;
}

/* The slice watch's rows (see MDG_FLAG_WATCH): after the step's hash and ring rows, appended to the step.
 * Its walk's counts go nowhere: every counter, cap and list the hash or the status reads is as before. */
static void mdg_watch_step(mdg_step *s) {
    mdg_walk *o = &mdg.walks[0];
    mdg_walk_clear(o);
    for (unsigned i = mdg.watch_slice - 1u; i < mdg.nentries; i += MDG_PERIOD) {
        uint64_t runtime = 0;
        uint32_t type = 0;
        unsigned char *entry = mdg_live(mdg_find(mdg.entries[i].runtime), &runtime, &type);
        if (!entry) {
            continue;
        }
        mdg_space(o, entry, runtime, MDG_FLAG_SLICE | MDG_FLAG_WATCH);
        if (type != MDG_HIGHWAY) {
            (void)mdg_children(entry, mdg_watch_space, o);
        }
    }
    mdg.watch_rows += o->watch_rows;
    mdg.watch_dropped += o->watch_dropped + (uint64_t)(o->overflow != 0);
    for (unsigned i = 0; i < o->nblocks; i++) {
        mdg_ring_block(&o->blocks[i]);
    }
    s->count = (uint32_t)(mdg.ring_written - s->first);
}

/* All of the step's spaces are walked: its hash, its rows in the ring and its text, "MOTION_1:<hash>:<near
 * rows>:<slice rows>". 0 on a failure (the stage says where). */
static int mdg_finish(uint64_t tick, char *out, size_t capacity) {
    const mdg_total all = mdg_order_spaces(tick);
    /* the ring, in block order */
    mdg_step *s = &mdg.steps[tick % MDG_RING_STEPS];
    s->tick = tick;
    s->hash = all.hash;
    s->first = mdg.ring_written;
    s->near_rows = all.near_rows;
    s->slice_rows = all.rows - all.near_rows;
    s->spaces = all.blocks;
    s->tlate = (uint64_t)tp_late
            /* the traffic pass's own late queues so far (determinism/attention/traffic_rows.h; 0
             * without it) */
            [1];
    for (unsigned i = 0; i < all.blocks; i++) {
        mdg_ring_block(&mdg.blocks[i]);
    }
    s->count = (uint32_t)(mdg.ring_written - s->first);
    if (mdg.watch_slice && mdg.watch_slice <= MDG_PERIOD) {
        mdg_stage = "watch";
        mdg_watch_step(s);
    }
    mdg.last_tick = tick;
    mdg.last_hash = all.hash;
    mdg.last_near = all.near_rows;
    mdg.last_slice = all.rows - all.near_rows;
    mdg.last_spaces = all.blocks;
    LARGE_INTEGER stop, frequency;
    QueryPerformanceCounter(&stop);
    QueryPerformanceFrequency(&frequency);
    mdg.us = frequency.QuadPart ? (uint64_t)((stop.QuadPart - mdg.from) * 1000000 / frequency.QuadPart) : 0;
    if (mdg.us > mdg.max_us) {
        mdg.max_us = mdg.us;
    }
    mdg.sum_us += mdg.us;
    ++mdg.calls;
    mdg_stage = "ok";
    const int n = snprintf(out, capacity, "MOTION_1:%016llx:%u:%u", (unsigned long long)all.hash,
                           all.near_rows, all.rows - all.near_rows);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* The step's part, all of it made by the calling thread. */
static int mdg_frame(uint64_t tick, char *out, size_t capacity) {
    mdg_stage = "alloc";
    if (!tick || !mdg_alloc()) {
        return 0;
    }
    mdg_tasks_make(tick);
    for (unsigned i = 0; i < mdg.ntasks; i++) {
        mdg_task_run(&mdg.walks[0], &mdg.tasks[i]);
    }
    return mdg_finish(tick, out, capacity);
}
#include "x4/diagnostics/motion_pins.h"
/* Of the sectors and highways in the list, those whose ships are left out now. The same on every PC. */
static unsigned mdg_entries_out(void) {
    unsigned n = 0;
#ifdef X4_RUST_BRIDGE
    for (unsigned i = 0; i < mdg.nentries; i++) {
        n += x4sown_left_out(mdg.entries[i].key) != 0;
    }
#endif
    return n;
}
static uint64_t mdg_near_average(void) {
    LARGE_INTEGER frequency;
    QueryPerformanceFrequency(&frequency);
    return mdg.calls && frequency.QuadPart > 0
                   ? (uint64_t)((double)mdg.near_ticks * 1e6 / (double)frequency.QuadPart / (double)mdg.calls)
                   : 0;
}
static int mdg_status(char *out, size_t capacity) {
    const int n = snprintf(
            out, capacity,
            "armed=%d stage=%s steps=%llu tick=%llu hash=%016llx near=%u slice=%u spaces=%u "
            "children=%u entries=%u "
            "period=%u us=%llu max_us=%llu avg_us=%llu capped=%llu nokey=%llu unread=%llu "
            "unknown=%llu overflows=%llu galaxy_missing=%u "
            "docked=%u dock_capped=%llu out=%u bays=%llu bays_read=%llu dock_children=%llu near_avg_us=%llu",
            mdg.armed, mdg_stage, (unsigned long long)mdg.calls, (unsigned long long)mdg.last_tick,
            (unsigned long long)mdg.last_hash, mdg.last_near, mdg.last_slice, mdg.last_spaces,
            mdg.last_children, mdg.nentries, MDG_PERIOD, (unsigned long long)mdg.us,
            (unsigned long long)mdg.max_us, (unsigned long long)(mdg.calls ? mdg.sum_us / mdg.calls : 0),
            (unsigned long long)mdg.capped, (unsigned long long)mdg.nokey, (unsigned long long)mdg.unread,
            (unsigned long long)mdg.unknown, (unsigned long long)mdg.overflows, mdg.galaxy_missing,
            mdg.last_docked, (unsigned long long)mdg.dock_capped, mdg_entries_out(),
            (unsigned long long)mdg.bays, (unsigned long long)mdg.bays_read,
            (unsigned long long)mdg.dock_children, (unsigned long long)mdg_near_average());
    if (!mdg.index || n < 0 || (size_t)n >= capacity) {
        return n;
    }
    const uint64_t saved = mdg.index == 1 ? mdg.index_rows * (sizeof(mdg_row) - sizeof(mdg_ref)) : 0;
    const int extra =
            snprintf(out + n, capacity - (size_t)n,
                     " index=%u index_rows=%llu sort_bytes_saved=%llu index_ties=%llu index_mismatch=%llu",
                     mdg.index, (unsigned long long)mdg.index_rows, (unsigned long long)saved,
                     (unsigned long long)mdg.index_ties, (unsigned long long)mdg.index_mismatch);
    return extra < 0 ? extra : n + extra;
}

static size_t mdg_raw_rows(const mdg_step *s, uint64_t t, char *out, size_t capacity, size_t at, int *full) {
    int n;
    for (uint32_t j = 0; j < s->count; j++) {
        const mdg_row *r = &mdg.ring[(s->first + j) % MDG_RING_ROWS];
        n = snprintf(out + at, capacity - at,
                     "MOTION_SHIP tick=%llu key=%016llx space=%016llx type=%x ctl=%x flags=%x count=%u "
                     "hash=%016llx w=",
                     (unsigned long long)t, (unsigned long long)r->key, (unsigned long long)r->space, r->type,
                     r->ctl, r->flags, r->count, (unsigned long long)r->hash);
        if (n < 0 || (size_t)n + 18u * 8u + 24u >= capacity - at) {
            out[at] = 0;
            *full = 1;
            return at;
        }
        at += (size_t)n;
        at += (size_t)hex_words(out + at, capacity - at, r->words, 18);
        if ((r->flags & (MDG_FLAG_DOCKED | MDG_FLAG_OTHER)) || mdg_by_formula(r->ctl)) {
            /* a docked row: its bay's platform hash; a watch's OTHER row: the reference; a formula's clock */
            n = snprintf(out + at, capacity - at, " aux=%016llx", (unsigned long long)r->aux);
            if (n < 0 || (size_t)n + 2u >= capacity - at) {
                out[at] = 0;
                *full = 1;
                return at;
            }
            at += (size_t)n;
        }
        out[at++] = '\n';
        out[at] = 0;
    }
    return at;
}

#define MDG_HASHES_PER_LINE 120u
static size_t mdg_hash_rows(const mdg_step *s, uint64_t t, int all, char *out, size_t capacity, size_t at,
                            int *full) {
    int n = snprintf(
            out + at, capacity - at,
            "MOTION_STEP tick=%llu hash=%016llx near=%u slice=%u spaces=%u rows=%u scope=%s tlate=%llu\n",
            (unsigned long long)t, (unsigned long long)s->hash, s->near_rows, s->slice_rows, s->spaces,
            s->count, all ? "all" : "near", (unsigned long long)s->tlate);
    if (n < 0 || (size_t)n >= capacity - at) {
        out[at] = 0;
        *full = 1;
        return at;
    }
    at += (size_t)n;
    size_t line = 0;
    unsigned in_line = 0;
    for (uint32_t j = 0; j < s->count; j++) {
        const mdg_row *r = &mdg.ring[(s->first + j) % MDG_RING_ROWS];
        if (!all && !(r->flags & MDG_FLAG_NEAR)) {
            continue;
        }
        if (!in_line) {
            line = at;
            n = snprintf(out + at, capacity - at, "MOTION_HASHES tick=%llu i=%u", (unsigned long long)t, j);
            if (n < 0 || (size_t)n >= capacity - at) {
                out[line] = 0;
                *full = 1;
                return line;
            }
            at += (size_t)n;
        }
        n = snprintf(out + at, capacity - at, " %llx:%llx:%016llx:%x", (unsigned long long)r->key,
                     (unsigned long long)r->space, (unsigned long long)r->hash, r->flags);
        if (n < 0 || (size_t)n + 2u >= capacity - at) {
            out[line] = 0;
            *full = 1;
            return line;
        }
        at += (size_t)n;
        if (++in_line == MDG_HASHES_PER_LINE) {
            out[at++] = '\n';
            out[at] = 0;
            in_line = 0;
        }
    }
    if (in_line) {
        out[at++] = '\n';
        out[at] = 0;
    }
    return at;
}

/* Emit hashes for the near rows or every row, followed by raw rows inside the requested
 * window. If an output line does not fit, return only the preceding complete lines. */
static size_t mdg_rows_text(uint64_t from, uint64_t to, uint64_t all_from, uint64_t all_to, uint64_t raw_from,
                            uint64_t raw_to, char *out, size_t capacity) {
    size_t at = 0;
    int full = 0;
    if (!mdg.ring || !capacity) {
        return 0;
    }
    out[0] = 0;
    for (uint64_t t = from; t <= to && t >= from; t++) {
        const mdg_step *s = &mdg.steps[t % MDG_RING_STEPS];
        if (s->tick != t || s->first + MDG_RING_ROWS < mdg.ring_written) {
            continue; /* not held, or its rows overwritten */
        }
        const int all = t >= all_from && t <= all_to;
        at = mdg_hash_rows(s, t, all, out, capacity, at, &full);
        if (full) {
            return at;
        }
        if (t < raw_from || t > raw_to) {
            continue;
        }
        at = mdg_raw_rows(s, t, out, capacity, at, &full);
        if (full) {
            return at;
        }
    }
    return at;
}
