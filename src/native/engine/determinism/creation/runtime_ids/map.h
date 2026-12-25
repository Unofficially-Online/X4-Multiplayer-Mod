/* Runtime IDs, part: caller table storage, the map's layout, the agreed head, the local lists' swap. */

/* ---- Caller table storage, failures ---- */

static struct {
    SRWLOCK lock;
    rid_caller_t entries[RID_CALLERS];
    unsigned count;
    /* Sample new stacks after the main table fills, one per hash bucket. */
    rid_caller_t late[RID_CALLERS_LATE];
    unsigned late_count;
    uint64_t replaced;
} rid_caller_table = {.lock = SRWLOCK_INIT};

/* Share the same lvalue names as the Rust view and the standalone tests. */
#define rid_callers_lock rid_caller_table.lock
#define rid_callers rid_caller_table.entries
#define rid_caller_count rid_caller_table.count
#define rid_callers_late rid_caller_table.late
#define rid_caller_late_count rid_caller_table.late_count
#define rid_caller_late_replaced rid_caller_table.replaced

static int rid_fail(const char *why) {
    rid_stage = why;
    InterlockedIncrement64(&rid_failures);
    return 0;
}
/* ---- The map's layout ---- */

static unsigned char *rid_map(void) {
    return *(unsigned char *volatile *)(X4P(RID_MAP));
}
/* The bucket of a 1-based slot and its index in it; NULL when the slot's block does not exist. */
static unsigned char *rid_bucket(unsigned char *map, uint32_t slot, unsigned *entry) {
    if (!slot) {
        return NULL;
    }
    const uint32_t index = slot - 1u, block = index >> 20;
    if (block >= 32u) {
        return NULL;
    }
    unsigned char *base = *(unsigned char *volatile *)(map + RID_F_BLOCKS + block * 8u);
    if (!base) {
        return NULL;
    }
    const uint32_t low = index & 0xfffffu;
    *entry = low % 3u;
    return base + (uint64_t)(low / 3u) * 0x20u;
}
static volatile uint64_t *rid_slot(unsigned char *map, uint32_t slot) {
    unsigned entry;
    unsigned char *b = rid_bucket(map, slot, &entry);
    return b ? (volatile uint64_t *)(b + entry * 8u) : NULL;
}
static int rid_slot_used(unsigned char *map, uint32_t slot) {
    unsigned entry;
    unsigned char *b = rid_bucket(map, slot, &entry);
    return !b || ((*(volatile uint32_t *)(b + 0x1c) >> (entry * 4u + 16u)) & 1u);
}
static uint32_t rid_slot_generation(unsigned char *map, uint32_t slot) {
    unsigned entry;
    unsigned char *b = rid_bucket(map, slot, &entry);
    if (!b) {
        return 0xffffffffu;
    }
    return (*(volatile uint32_t *)(b + 0x18 + (entry >> 1) * 4u) >> ((entry & 1u) * 16u)) & 0xffffu;
}
static rid_counts_t rid_counts(unsigned char *map) {
    rid_counts_t c;
    memset(&c, 0, sizeof(c));
    c.inserts = *(volatile uint64_t *)(map + RID_F_INSERTS);
    c.live = *(volatile uint32_t *)(map + RID_F_LIVE);
    c.free = *(volatile uint32_t *)(map + RID_F_FREE);
    c.generation = *(volatile uint32_t *)(map + RID_F_GENERATION);
    c.head = *(volatile uint32_t *)(map + RID_F_HEAD);
    c.tail = *(volatile uint32_t *)(map + RID_F_TAIL);
    return c;
}
/* Under the critical section: the ID the next allocation gets (AssignNewID, unless a new block is due first;
 * free stays far above that). */
static uint64_t rid_next(unsigned char *map) {
    const uint32_t head = *(volatile uint32_t *)(map + RID_F_HEAD);
    return head ? ((uint64_t)(rid_slot_generation(map, head) & 0xffffu) << 25) | head : 0;
}
/* ---- Set mode: the agreed head ---- */

/* Under the critical section: head and tail end up identical on every client. 0 with rid_stage set: nothing
 * changed. */
/* At stop, put every free low slot in front of the free list for the menu. At reuse, leave the menu's low
 * range alone and rebuild the first bank from the agreed base. Refuse live objects past the base unless
 * eviction was explicitly enabled. */
static int rid_again_on;
static uint32_t rid_low_given, rid_low_room, rid_again_used, rid_again_blocks;
/* Test only. With native_gate_again_evict, detach any remaining occupied slots from the old session.
 */
static int rid_again_evict;
static uint32_t rid_again_evicted;
/* native_gate_again_foreign: this X4 made a universe without runtime IDs before (the host's capture). A head
 * past the base restarts at the base when no slot up there is used. 1 asked, 2 head path ran, 3 floor path ran. */
static int rid_again_foreign;
static uint64_t rid_floor_heads; /* the free-list head before << 32 | the base (0: refused) */
static void rid_link_next(volatile uint64_t *word, uint32_t next) {
    *word = (*word & 0xffffffffULL) | ((uint64_t)next << 32);
}
/* At stop: every free slot below the base in front of the session's list, lowest first, its generation kept;
 * once a session. Each return starts with the whole range again, not with what the return before left of it.
 * None of them is on a list: the arm cut them off, and Remove takes a low slot off again while a session runs. */
static int rid_give_low(unsigned char *map) {
    if (!rid_again_on || rid_mode != RID_SET || rid_base < 2u || rid_low_given) {
        return 0;
    }
    const uint32_t head = *(volatile uint32_t *)(map + RID_F_HEAD);
    volatile uint64_t *next = head >= rid_base ? rid_slot(map, head) : NULL;
    if (!next || (uint32_t)*next || !rid_slot(map, rid_base - 1u)) {
        return 0;
    }
    uint32_t last = 0, given = 0;
    for (uint32_t slot = 1; slot < rid_base; slot++) {
        if (rid_slot_used(map, slot)) {
            continue;
        }
        *rid_slot(map, slot) = last;
        if (last) {
            rid_link_next(rid_slot(map, last), slot);
        } else {
            *(volatile uint32_t *)(map + RID_F_HEAD) = slot;
        }
        last = slot;
        ++given;
    }
    if (!last) {
        return 0;
    }
    rid_link_next(rid_slot(map, last), head);
    *next = (*next & 0xffffffff00000000ULL) | last;
    *(volatile uint32_t *)(map + RID_F_FREE) += given;
    rid_low_given = given;
    return 1;
}
/* How many slots below the base stand in front of the list: the room the menu had left at this start. */
static uint32_t rid_low_room_of(unsigned char *map, uint32_t base) {
    uint32_t at = *(volatile uint32_t *)(map + RID_F_HEAD), room = 0;
    while (at && at < base && room < base) {
        ++room;
        const volatile uint64_t *p = rid_slot(map, at);
        at = p ? (uint32_t)(*p >> 32) : 0;
    }
    return room;
}
/* The next session's start: the slots from the base up unused and in order again; below it nothing is written,
 * the menu lives there. Refused when the menu's list ran past the base and a slot up there is used: it may be
 * the menu's. */
/* The later banks the last session left, detached below: the two local lists take one each (rid_local_build), the others
 * go back to X4's heap at the seal, when the map has not named them since the arm. Before, four banks of 11 MB
 * stayed behind with every Resync. */
static void *rid_spare[32];
static uint32_t rid_spare_back; /* used again or freed */
static void *rid_spare_take(void) {
    for (unsigned b = 0; b < 32u; b++) {
        void *bank = rid_spare[b];
        if (bank) {
            rid_spare[b] = NULL;
            ++rid_spare_back;
            return bank;
        }
    }
    return NULL;
}
static int rid_again(unsigned char *map, uint32_t base) {
    const uint32_t menu = *(volatile uint32_t *)(map + RID_F_HEAD), last = RID_BLOCK_LAST;
    const int past = !menu || menu > base;
    if (rid_again_foreign) {
        rid_floor_heads = (uint64_t)menu << 32;
        rid_again_foreign = past ? 3 : 2;
    }
    rid_stage = "again_head";
    if (!base || (past && rid_again_foreign != 3) || !rid_slot(map, base)) {
        return 0;
    }
    rid_stage = "again_used";
    rid_again_used = rid_again_blocks = 0;
    for (uint32_t slot = base; slot <= last; slot++) {
        if (rid_slot_used(map, slot)) {
            ++rid_again_used;
        }
    }
    for (unsigned b = 1; b < 32u; b++) {
        const unsigned char *at = *(unsigned char *volatile *)(map + RID_F_BLOCKS + b * 8u);
        if (!at) {
            continue;
        }
        ++rid_again_blocks;
        for (uint32_t k = 0; k < RID_BLOCK_BYTES / 0x20u; k++) {
            const uint32_t f = *(const volatile uint32_t *)(at + k * 0x20u + 0x1cu) >> 16;
            rid_again_used += (f & 1u) + ((f >> 4) & 1u) + ((f >> 8) & 1u);
        }
    }
    if (rid_again_used && (!rid_again_evict || rid_again_foreign == 3)) { /* past the base: never evicted */
        rid_stage = rid_again_foreign == 3 ? "again_foreign_used" : rid_stage;
        return 0;
    }
    if (rid_again_foreign) {
        rid_floor_heads |= base;
    }
    if (rid_again_used) {
        for (uint32_t slot = base; slot <= last; slot++) {
            if (rid_slot_used(map, slot)) {
                unsigned entry;
                unsigned char *b = rid_bucket(map, slot, &entry);
                *(volatile uint32_t *)(b + 0x1c) &= ~(0xfu << (entry * 4u + 16u));
            }
        }
        *(volatile uint32_t *)(map + RID_F_LIVE) -= rid_again_used;
        rid_again_evicted = rid_again_used;
        rid_stage = "again_evicted";
    }
    unsigned char *none = NULL;
    for (unsigned b = 1; b < 32u; b++) {
        if (!rid_spare[b]) {
            memcpy(&rid_spare[b], map + RID_F_BLOCKS + b * 8u, 8);
        }
        memcpy(map + RID_F_BLOCKS + b * 8u, &none, 8);
    }
    for (uint32_t slot = base; slot <= last; slot++) {
        unsigned entry;
        unsigned char *b = rid_bucket(map, slot, &entry);
        *(uint64_t *)(b + entry * 8u) = (slot == base ? 0ULL : (uint64_t)(slot - 1u)) |
                                        ((uint64_t)(slot < last ? slot + 1u : 0u) << 32);
        *(volatile uint32_t *)(b + 0x18 + (entry >> 1) * 4u) &=
                ~(0xffffu << ((entry & 1u) * 16u));   /* the generation */
    }
    *(volatile uint32_t *)(map + RID_F_HEAD) = base;
    *(volatile uint32_t *)(map + RID_F_TAIL) = last;
    *(volatile uint32_t *)(map + RID_F_FREE) = last - base + 1u;
    return 1;
}
static int rid_block_present(const unsigned char *map, unsigned offset) {
    return *(unsigned char *volatile const *)(map + offset) != NULL;
}

static int rid_any_later_bank(const unsigned char *map) {
    for (unsigned b = 1; b < 32u; b++) {
        if (rid_block_present(map, RID_F_BLOCKS + b * 8u)) {
            return 1;
        }
    }
    return 0;
}

static int rid_check_virgin(unsigned char *map, uint32_t base, uint32_t *out_freed) {
    const rid_counts_t c = rid_counts(map);
    const uint32_t last = RID_BLOCK_LAST;
    rid_stage = "head_past_base";
    if (!c.head || c.head > base) {
        return 0;
    }
    rid_stage = "block_layout";
    if (!rid_block_present(map, RID_F_BLOCKS) || rid_any_later_bank(map)) {
        return 0;
    }
    rid_stage = "free_count";
    if (c.free < last - c.head + 1u) {
        return 0;
    }
    const uint32_t freed = c.free - (last - c.head + 1u);
    /* The fresh run: every slot unused, generation 0, linked to its neighbours. */
    rid_stage = "fresh_run";
    for (uint32_t slot = c.head; slot <= last; slot++) {
        const volatile uint64_t *p = rid_slot(map, slot);
        if (!p || rid_slot_used(map, slot) || rid_slot_generation(map, slot)) {
            return 0;
        }
        const uint64_t v = *p;
        const uint32_t prev = (uint32_t)v, next = (uint32_t)(v >> 32);
        if (prev != (slot == c.head ? 0u : slot - 1u)) {
            return 0;
        }
        if (slot < last ? next != slot + 1u : (freed ? !next : next != 0u)) {
            return 0;
        }
    }
    /* Behind it: exactly the slots freed so far. */
    rid_stage = "freed_run";
    if (freed ? c.tail == last : c.tail != last) {
        return 0;
    }
    uint32_t at = (uint32_t)(*rid_slot(map, last) >> 32), seen = 0;
    for (; at && seen <= freed; seen++) {
        const volatile uint64_t *p = rid_slot(map, at);
        if (!p || rid_slot_used(map, at)) {
            return 0;
        }
        if (!(uint32_t)(*p >> 32) && at != c.tail) {
            return 0;
        }
        at = (uint32_t)(*p >> 32);
    }
    if (seen != freed) {
        return 0;
    }
    *out_freed = freed;
    return 1;
}

static int rid_apply(unsigned char *map, uint32_t base) {
    const uint32_t menu = *(volatile uint32_t *)(map + RID_F_HEAD);
    uint32_t freed;
    rid_low_room = rid_low_room_of(map, base);
    if (!rid_check_virgin(map, base, &freed)) {
        if (!rid_again_on || !rid_block_present(map, RID_F_BLOCKS) || !rid_again(map, base)) {
            return 0;
        }
        if (!rid_check_virgin(map, base, &freed)) {
            return 0;
        }
    }
    const uint32_t last = RID_BLOCK_LAST;
    volatile uint64_t *first = rid_slot(map, base), *end = rid_slot(map, last);
    *first &= 0xffffffff00000000ULL; /* no previous slot */
    *end &= 0xffffffffULL; /* no next slot */
    *(volatile uint32_t *)(map + RID_F_HEAD) = base;
    *(volatile uint32_t *)(map + RID_F_TAIL) = last;
    *(volatile uint32_t *)(map + RID_F_FREE) = last - base + 1u;
    rid_head_before = menu && menu < base ? menu : base; /* the base when the menu's list stood past it */
    rid_cut = freed;
    rid_skipped = base - rid_head_before;
    rid_stage = "set";
    return 1;
}
/* ---- Local lists in and out ---- */

/* Under the critical section: AssignNewID and Remove work on this list until rid_local_out. */
static void rid_local_in(unsigned char *map, const rid_local_t *list, rid_fields_t *shared) {
    shared->head = *(volatile uint32_t *)(map + RID_F_HEAD);
    shared->tail = *(volatile uint32_t *)(map + RID_F_TAIL);
    shared->free = *(volatile uint32_t *)(map + RID_F_FREE);
    *(volatile uint32_t *)(map + RID_F_HEAD) = list->head;
    *(volatile uint32_t *)(map + RID_F_TAIL) = list->tail;
    *(volatile uint32_t *)(map + RID_F_FREE) = list->free + RID_FREE_MIN;
}
static void rid_local_out(unsigned char *map, rid_local_t *list, const rid_fields_t *shared) {
    list->head = *(volatile uint32_t *)(map + RID_F_HEAD);
    list->tail = *(volatile uint32_t *)(map + RID_F_TAIL);
    list->free = *(volatile uint32_t *)(map + RID_F_FREE) - RID_FREE_MIN;
    *(volatile uint32_t *)(map + RID_F_HEAD) = shared->head;
    *(volatile uint32_t *)(map + RID_F_TAIL) = shared->tail;
    *(volatile uint32_t *)(map + RID_F_FREE) = shared->free;
}
static rid_local_t *rid_local_of(uint32_t slot) {
    if (!slot) {
        return NULL;
    }
    const uint32_t block = (slot - 1u) >> 20;
#ifndef RID_OWN_PLATFORM
    if (join_ids_built && block == RID_JOIN_BLOCK) {
        return &join_ids_list;
    }
#endif
    if (!rid_local_built) {
        return NULL;
    }
    return block == RID_LOCAL_UI_BLOCK     ? &rid_local[RID_ROUTE_UI]
           : block == RID_LOCAL_VIEW_BLOCK ? &rid_local[RID_ROUTE_VIEW]
                                           : NULL;
}
