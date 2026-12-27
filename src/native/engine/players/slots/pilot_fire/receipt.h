/* Pilot fire, part: the PFIRE_1 receipt of the guns' state after the step, and the guns as text. */

/* ---- The receipt (slot 6) ---- */

#define PFIRE_SEEN_GUNS 32u
#define PFIRE_MAX_GROUPS 16u
#define PFIRE_MAX_GROUP_IDS 32u
#define PFIRE_KIDS_BLOCKS 256u
#define PFIRE_KIDS_PER_BLOCK 4096u
#define PFIRE_MAX_CHILD_VISITS 512u

typedef struct {
    uint64_t runtime;
    unsigned char *object;
} pfire_seen_gun;
typedef struct {
    unsigned count, cursor;
    pfire_seen_gun guns[PFIRE_SEEN_GUNS];
} pfire_seen_slot;
static pfire_seen_slot pfire_seen[PILOT_SLOTS];

static void pfire_seen_clear(void) {
    memset(pfire_seen, 0, sizeof(pfire_seen));
}
static void pfire_seen_remember(unsigned slot_idx, uint64_t runtime, unsigned char *object) {
    if (slot_idx >= PILOT_SLOTS || !runtime || !object) {
        return;
    }
    pfire_seen_slot *s = &pfire_seen[slot_idx];
    for (unsigned k = 0; k < s->count; k++) {
        if (s->guns[k].runtime == runtime) {
            s->guns[k].object = object;
            return;
        }
    }
    if (s->count < PFIRE_SEEN_GUNS) {
        s->guns[s->count].runtime = runtime;
        s->guns[s->count].object = object;
        ++s->count;
    } else {
        unsigned at = s->cursor % PFIRE_SEEN_GUNS;
        s->guns[at].runtime = runtime;
        s->guns[at].object = object;
        s->cursor = (at + 1u) % PFIRE_SEEN_GUNS;
    }
}
static void pfire_refill_once(unsigned slot_idx, uint64_t runtime, unsigned char *gun, double now,
                              unsigned char *refilled[PFIRE_SEEN_GUNS], unsigned *refilled_count) {
    if (!gun) {
        return;
    }
    for (unsigned k = 0; k < *refilled_count; k++) {
        if (refilled[k] == gun) {
            return;
        }
    }
    if (*refilled_count < PFIRE_SEEN_GUNS) {
        refilled[(*refilled_count)++] = gun;
    }
    pfire_seen_remember(slot_idx, runtime, gun);
    uint64_t before = 0, after = 0;
    const int known = read_local(gun + PFIRE_LAST_SHOT, &before, 8);
    ((pfire_reload_fn)(X4P(PFIRE_RELOAD)))(gun, now);
    if (known && read_local(gun + PFIRE_LAST_SHOT, &after, 8) && after != before) {
        ++pfire_filled; /* a fill writes the last shot; the same count on every PC */
        pfire_filled_tick = stats.issued;
    }
}
static void pfire_refill_ship_groups(unsigned slot_idx, unsigned char *ship, double now,
                                     unsigned char *refilled[PFIRE_SEEN_GUNS], unsigned *refilled_count) {
    unsigned char *groups[2] = {NULL, NULL};
    if (!read_local(ship + PFIRE_GROUPS, groups, 16) || !groups[0] || groups[1] < groups[0] ||
        (size_t)(groups[1] - groups[0]) % 0x18u) {
        return;
    }
    size_t count = (size_t)(groups[1] - groups[0]) / 0x18u;
    if (count > PFIRE_MAX_GROUPS) {
        count = PFIRE_MAX_GROUPS;
    }
    for (size_t g = 0; g < count; g++) {
        unsigned char *ids[2] = {NULL, NULL};
        if (!read_local(groups[0] + g * 0x18u, ids, 16) || !ids[0] || ids[1] < ids[0] ||
            (size_t)(ids[1] - ids[0]) % 8u) {
            continue;
        }
        size_t n = (size_t)(ids[1] - ids[0]) / 8u;
        if (n > PFIRE_MAX_GROUP_IDS) {
            n = PFIRE_MAX_GROUP_IDS;
        }
        for (size_t k = 0; k < n; k++) {
            uint64_t runtime = 0;
            unsigned char *gun = NULL;
            if (!read_local(ids[0] + k * 8u, &runtime, 8) || !(gun = pfire_find(runtime)) ||
                !pfire_is(gun, PFIRE_WEAPON_VTABLE) || !pfire_under(gun, ship)) {
                continue;
            }
            pfire_refill_once(slot_idx, runtime, gun, now, refilled, refilled_count);
        }
    }
}
static void pfire_refill_children(unsigned slot_idx, unsigned char *parent, unsigned depth, unsigned *visits,
                                  double now, unsigned char *refilled[PFIRE_SEEN_GUNS],
                                  unsigned *refilled_count) {
    unsigned char *table = NULL, *begin = NULL, *end = NULL;
    if (!parent || *visits >= PFIRE_MAX_CHILD_VISITS ||
        !read_local(parent + X4_OFF_COMPONENT_CHILDREN, &table, 8) || !table ||
        !read_local(table + X4_OFF_COMPONENT_CHILDREN_BLOCKS_BEGIN, &begin, 8) ||
        !read_local(table + X4_OFF_COMPONENT_CHILDREN_BLOCKS_END, &end, 8) || !begin || end < begin ||
        (size_t)(end - begin) % X4_COMPONENT_CHILDREN_BLOCK_SIZE ||
        (size_t)(end - begin) / X4_COMPONENT_CHILDREN_BLOCK_SIZE > PFIRE_KIDS_BLOCKS) {
        return;
    }
    for (unsigned char *b = begin; b < end && *visits < PFIRE_MAX_CHILD_VISITS;
         b += X4_COMPONENT_CHILDREN_BLOCK_SIZE) {
        unsigned char *at = NULL, *last = NULL;
        if (!read_local(b + X4_OFF_COMPONENT_CHILDREN_BLOCK_BEGIN, &at, 8) ||
            !read_local(b + X4_OFF_COMPONENT_CHILDREN_BLOCK_END, &last, 8) || !at || last < at ||
            (size_t)(last - at) % sizeof(void *) ||
            (size_t)(last - at) / sizeof(void *) > PFIRE_KIDS_PER_BLOCK) {
            continue;
        }
        for (unsigned char *p = at; p < last && *visits < PFIRE_MAX_CHILD_VISITS; p += sizeof(void *)) {
            unsigned char *kid = NULL;
            ++(*visits);
            if (!read_local(p, &kid, 8) || !kid) {
                continue;
            }
            if (pfire_is(kid, PFIRE_WEAPON_VTABLE)) {
                uint64_t runtime = 0;
                if (read_local(kid + X4_OFF_COMPONENT_RUNTIME_ID, &runtime, 8) && pfire_find(runtime) == kid) {
                    pfire_refill_once(slot_idx, runtime, kid, now, refilled, refilled_count);
                }
            } else if (depth > 0) {
                pfire_refill_children(slot_idx, kid, depth - 1u, visits, now, refilled, refilled_count);
            }
        }
    }
}
static void pfire_refill_slot_seen(unsigned slot_idx, double now, unsigned char *refilled[PFIRE_SEEN_GUNS],
                                   unsigned *refilled_count) {
    if (slot_idx >= PILOT_SLOTS) {
        return;
    }
    pfire_seen_slot *s = &pfire_seen[slot_idx];
    for (unsigned k = 0; k < s->count;) {
        uint64_t runtime = s->guns[k].runtime;
        unsigned char *object = s->guns[k].object;
        if (runtime && pfire_find(runtime) == object && pfire_is(object, PFIRE_WEAPON_VTABLE)) {
            pfire_refill_once(slot_idx, runtime, object, now, refilled, refilled_count);
            ++k;
        } else {
            s->guns[k] = s->guns[s->count - 1u];
            s->guns[s->count - 1u].runtime = 0;
            s->guns[s->count - 1u].object = NULL;
            --s->count;
        }
    }
}

/* Slot 6: the guns' native firing state after this tick's walk. */
static uint64_t paim_receipt_take(void); /* players/input/pilot_aim.h: the aims since the last receipt */
static int pfire_frame_text(char *out, size_t capacity) {
    uint64_t fold = 0;
    unsigned firing = 0;
    double now = 0;
    int timed = pfire_now(&now);
    if (!timed) {
        ++pfire_reload_skips;
    }
    for (unsigned i = 0; i < pilot_slot_count; i++) {
        pfire_slot *f = &pfire_slots[i];
        unsigned char *refilled[PFIRE_SEEN_GUNS];
        unsigned refilled_count = 0;
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            unsigned char active = 0;
            double last = 0;
            uint32_t magazine = 0;
            uint64_t bits = 0;
            if (pfire_find(f->guns[g].runtime) != f->guns[g].object) {
                continue; /* destroyed in this tick's walk */
            }
            if (timed) {
                pfire_refill_once(i, f->guns[g].runtime, f->guns[g].object, now, refilled, &refilled_count);
            }
            if (!read_local(f->guns[g].object + PFIRE_FIRING, &active, 1) ||
                !read_local(f->guns[g].object + PFIRE_LAST_SHOT, &last, 8) ||
                !read_local(f->guns[g].object + PFIRE_MAGAZINE, &magazine, 4)) {
                pfire_stage = "receipt";
                InterlockedIncrement64(&pfire_failures);
                return 0;
            }
            memcpy(&bits, &last, 8);
            firing += active != 0;
            fold += lockstep_seed(PFIRE_DOMAIN, stats.issued, pilot_slots[i].saved, g, bits,
                                  ((uint64_t)active << 32) | magazine);
        }
        if (timed) {
            if (pilot_slots[i].resolved && pilot_slots[i].object) {
                unsigned visits = 0;
                pfire_refill_ship_groups(i, pilot_slots[i].object, now, refilled, &refilled_count);
                pfire_refill_children(i, pilot_slots[i].object, 1u, &visits, now, refilled, &refilled_count);
            }
            pfire_refill_slot_seen(i, now, refilled, &refilled_count);
        }
    }
    for (unsigned i = 0; (uirep_families & UIREP_FAMILY_MISSILES) && i < pilot_slot_count; i++) {
        fold += lockstep_seed(
                PFIRE_DOMAIN ^ 0x4dULL, stats.issued, pilot_slots[i].saved, pfire_missiles[i].shooting,
                pfire_missiles[i].shooting ? pfire_missiles[i].target : 0, pfire_missiles[i].count);
    }
    /* every leased gun's aims since the last receipt (pilot_aim.h): the gimbals were the first to part */
    fold += paim_receipt_take();
    pfire_receipt_tick = stats.issued;
    pfire_receipt = fold;
    pfire_frame_firing = firing;
    int n = snprintf(out, capacity, "PFIRE_1:%llu:%u:%016llx", (unsigned long long)stats.issued, firing,
                     (unsigned long long)fold);
    /* Missiles: per slot shooting.launchers after the fold; the target is in the fold (runtime IDs agree on
     * every client). */
    for (unsigned i = 0;
         n > 0 && (size_t)n < capacity && (uirep_families & UIREP_FAMILY_MISSILES) && i < pilot_slot_count;
         i++) {
        const pfire_missile_slot *m = &pfire_missiles[i];
        int more = snprintf(out + n, capacity - (size_t)n, "%s%u.%u", i ? "/" : ":M", m->shooting, m->count);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* ---- The guns as the receipt reads them ---- */

/* The guns as the receipt reads them (slot:gun:active:last shot bits:magazine:controller class). */
static int pfire_guns_text(char *out, size_t capacity) {
    int n = 0;
    out[0] = 0;
    for (unsigned i = 0; i < pilot_slot_count; i++) {
        pfire_slot *f = &pfire_slots[i];
        for (unsigned g = 0; f->leased && g < f->count; g++) {
            unsigned char active = 0, *controller = NULL;
            uint64_t bits = 0;
            uint32_t magazine = 0;
            if (pfire_find(f->guns[g].runtime) != f->guns[g].object) {
                continue;
            }
            if (!read_local(f->guns[g].object + PFIRE_FIRING, &active, 1) ||
                !read_local(f->guns[g].object + PFIRE_LAST_SHOT, &bits, 8) ||
                !read_local(f->guns[g].object + PFIRE_MAGAZINE, &magazine, 4) ||
                !read_local(f->guns[g].object + PFIRE_CONTROLLER, &controller, 8)) {
                continue;
            }
            int more =
                    snprintf(out + n, capacity - (size_t)n, "%s%u:%u:%u:%016llx:%u:%s", n ? "," : "", i + 1,
                             g, active, (unsigned long long)bits, magazine, pfire_class(controller));
            if (more < 0 || (size_t)(n + more) >= capacity) {
                return n;
            }
            n += more;
        }
    }
    return n;
}
