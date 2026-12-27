/* Row JOIN_PLANS (below); 0 while this part is Rust. */
static int join_plans_on = 1;
static uint64_t join_plans_written, join_plans_equal, join_plans_unlike, join_plans_missing;
static uint32_t join_plans_stations, join_plans_tasks, join_plans_unread;
#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: where a station's planned modules stand. Included by session/join/join_world.h only. */

/* A station's modules, built or planned, stand in a construction sequence: the station's own, and one in every build task
 * that waits or runs at it. X4 places a new module where its entry says. The save writes an entry's place as a position
 * and three angles; the position comes back exact, the turn does not: a load works its three rows out of the angles anew.
 * So what a joiner builds later stood turned by the last bits, and everything docked at or near it went apart.
 * The saver writes every entry's place as it stands in memory. The joiner's own entry takes it when both sequences have
 * as many entries and the two places are the same but for JOIN_PLANS_NEAR; anything else is counted and left.
 * An entry's ID comes from a counter of each X4, a task's too: here a task is named by its place in the container's list.
 * READING: the rounding and the fields; that this parted a game is not proven, hence the counters. */
#define JOIN_PLANS_OWN 0x590u      /* U::Defensible: its own sequence, a pointer */
#define JOIN_PLANS_TASKS 0xa68u    /* U::Container: a pointer to its build tasks' lists */
#define JOIN_PLANS_LIST 0x18u      /* each a vector of IDs: the waiting, then the running */
#define JOIN_PLANS_TASK_VT 0x2aa88b8u
#define JOIN_PLANS_SEQUENCE 0x48u  /* U::BuildTask: its sequence, a vector of pointers to entries */
#define JOIN_PLANS_PLACE 0x30u     /* an entry: its position and three rows, four floats each */
#define JOIN_PLANS_LIST_MAX 4096u
#define JOIN_PLANS_NEAR 0.01f
static const uint32_t join_plans_vt[] = {0x2b764d8u, 0x2aaca18u}; /* U::Station, U::BuildStorage */

/* A vector of 8-byte items: their count, UINT32_MAX when it does not read as one of at most max. */
static uint32_t join_plans_vector(const unsigned char *at, uint32_t max, uintptr_t *begin) {
    uintptr_t range[2] = {0, 0};
    if (!join_read(at, range, sizeof(range)) || range[1] < range[0] || (range[1] - range[0]) % 8u ||
        (range[1] - range[0]) / 8u > max || (range[1] != range[0] && !range[0])) {
        return UINT32_MAX;
    }
    *begin = range[0];
    return (uint32_t)((range[1] - range[0]) / 8u);
}
/* A build task by its ID in X4's registry; NULL when its slot holds none of that ID. */
static unsigned char *join_plans_task(uint64_t id) {
    const uint64_t low = id & 0x3ffffu;
    unsigned char *reg = join_defr_registry(), *bank = NULL, *o;
    uintptr_t vt = 0;
    uint64_t own = 0;
    if (!low || !reg || ((low - 1u) >> 15) >= 8u || !join_read(reg + 0x58 + ((low - 1u) >> 15) * 8u, &bank, 8) || !bank ||
        !(o = join_defr_slot(bank, (uint32_t)((low - 1u) & 0x7fffu))) || !join_read(o, &vt, 8) ||
        vt != (uintptr_t)X4P(JOIN_PLANS_TASK_VT) || !join_read(o + 8, &own, 8) || own != id) {
        return NULL;
    }
    return o;
}
/* How many tasks a container's list has (list 1 or 2); its own sequence (list 0) is one, if it has one. */
static uint32_t join_plans_count(unsigned char *container, uint32_t list) {
    unsigned char *at = NULL;
    uintptr_t begin;
    if (!join_read(container + (list ? JOIN_PLANS_TASKS : JOIN_PLANS_OWN), &at, 8)) {
        return UINT32_MAX;
    }
    return !at ? 0u : list ? join_plans_vector(at + (list - 1u) * JOIN_PLANS_LIST, JOIN_PLANS_LIST_MAX, &begin) : 1u;
}
/* The entries of a container's own sequence or of the task-th in a list: their count, UINT32_MAX when they do not read. */
static uint32_t join_plans_entries(unsigned char *container, uint32_t list, uint32_t task, uintptr_t *begin) {
    unsigned char *at = NULL;
    uintptr_t ids;
    uint64_t id = 0;
    if (!join_read(container + (list ? JOIN_PLANS_TASKS : JOIN_PLANS_OWN), &at, 8) || !at) {
        return UINT32_MAX;
    }
    if (list) {
        const uint32_t n = join_plans_vector(at + (list - 1u) * JOIN_PLANS_LIST, JOIN_PLANS_LIST_MAX, &ids);
        if (n == UINT32_MAX || task >= n || !join_read((const unsigned char *)ids + 8u * (size_t)task, &id, 8) ||
            !(at = join_plans_task(id))) {
            return UINT32_MAX;
        }
        at += JOIN_PLANS_SEQUENCE;
    }
    return join_plans_vector(at, JOIN_PLANS_ENTRIES_MAX, begin);
}
/* The address of the entry-th entry's place and its twelve numbers; NULL when it does not read. */
static unsigned char *join_plans_place(uintptr_t begin, uint32_t entry, float place[12]) {
    unsigned char *e = NULL;
    float raw[16];
    if (!join_read((const unsigned char *)begin + 8u * (size_t)entry, &e, 8) || !e ||
        !join_read(e + JOIN_PLANS_PLACE, raw, sizeof(raw))) {
        return NULL;
    }
    for (unsigned row = 0; row < 4u; row++) {
        memcpy(place + 3u * row, raw + 4u * row, 12);
    }
    return e + JOIN_PLANS_PLACE;
}
static int join_plans_cmp(const void *a, const void *b) {
    const join_plan_rec *x = a, *y = b;
    return x->portable != y->portable ? (x->portable < y->portable ? -1 : 1)
           : x->list != y->list       ? (x->list < y->list ? -1 : 1)
           : x->task != y->task       ? (x->task < y->task ? -1 : 1)
                                      : (x->entry > y->entry) - (x->entry < y->entry);
}
static void join_capture_plans(join_tables *t) {
    uint32_t cap = 0;
    join_plans_stations = join_plans_tasks = join_plans_unread = 0;
    for (uint32_t i = 0; join_plans_on && i < t->nids; i++) {
        unsigned char *container = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        if (!join_shoot_rva(container, join_plans_vt, sizeof(join_plans_vt) / sizeof(join_plans_vt[0]))) {
            continue;
        }
        const uint32_t before = t->nplans;
        for (uint32_t list = 0; list < 3u; list++) {
            const uint32_t tasks = join_plans_count(container, list);
            if (tasks == UINT32_MAX) {
                ++join_plans_unread;
                continue;
            }
            for (uint32_t task = 0; task < tasks; task++) {
                uintptr_t begin = 0;
                join_plan_rec r = {t->ids[i].portable, list, task, 0, 0, {0}};
                const uint32_t entries = join_plans_entries(container, list, task, &begin);
                r.entries = entries;
                join_plans_unread += entries == UINT32_MAX;
                join_plans_tasks += list && entries != UINT32_MAX && entries;
                for (uint32_t e = 0; entries != UINT32_MAX && e < entries; e++) {
                    int finite = join_plans_place(begin, e, r.place) != NULL;
                    for (unsigned k = 0; finite && k < 12u; k++) {
                        finite = isfinite(r.place[k]) != 0;
                    }
                    if (!finite) {
                        ++join_plans_unread;
                        continue;
                    }
                    r.entry = e;
                    if (!JOIN_PUSH(t->plans, t->nplans, cap, r)) {
                        return;
                    }
                }
            }
        }
        join_plans_stations += t->nplans != before;
    }
    if (t->nplans > 1) {
        qsort(t->plans, t->nplans, sizeof(*t->plans), join_plans_cmp);
    }
}
static void join_admit_plans(const join_tables *s, const join_tables *mine) {
    unsigned char *container = NULL;
    uintptr_t begin = 0;
    uint32_t entries = UINT32_MAX;
    join_plans_written = join_plans_equal = join_plans_unlike = join_plans_missing = 0;
    for (uint32_t i = 0; join_plans_on && i < s->nplans; i++) {
        const join_plan_rec *r = &s->plans[i], *last = i ? r - 1 : NULL;
        float own[12];
        if (!last || last->portable != r->portable) {
            container = join_object(join_runtime_of(mine, r->portable));
            if (!join_shoot_rva(container, join_plans_vt, sizeof(join_plans_vt) / sizeof(join_plans_vt[0]))) {
                container = NULL;
            }
        }
        if (!last || last->portable != r->portable || last->list != r->list || last->task != r->task) {
            entries = container ? join_plans_entries(container, r->list, r->task, &begin) : UINT32_MAX;
        }
        unsigned char *at = entries != UINT32_MAX && r->entry < entries ? join_plans_place(begin, r->entry, own) : NULL;
        if (!at) {
            ++join_plans_missing;
            continue;
        }
        int alike = entries == r->entries, wrote = 0;
        for (unsigned k = 0; alike && k < 12u; k++) { /* what is no number is not alike */
            alike = fabsf(own[k] - r->place[k]) <= JOIN_PLANS_NEAR;
        }
        if (!alike) {
            ++join_plans_unlike;
            continue;
        }
        for (unsigned row = 0; row < 4u; row++) {
            wrote |= join_poke((uintptr_t)(at + 16u * row), r->place + 3u * row, 12);
        }
        if (wrote) {
            ++join_plans_written;
        } else {
            ++join_plans_equal;
        }
    }
    char row[256];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_PLANS on=%d records=%u written=%llu equal=%llu unlike=%llu "
                           "missing=%llu\r\n",
                           join_plans_on, s->nplans, (unsigned long long)join_plans_written,
                           (unsigned long long)join_plans_equal, (unsigned long long)join_plans_unlike,
                           (unsigned long long)join_plans_missing);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
#endif
/* The saver's own row: what of its planned modules is in the package it writes. */
static void join_plans_saved(const join_tables *t) {
    char row[256];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_PLANS_SAVED on=%d records=%u stations=%u tasks=%u unread=%u\r\n",
                           join_plans_on, t->nplans, join_plans_stations, join_plans_tasks, join_plans_unread);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
