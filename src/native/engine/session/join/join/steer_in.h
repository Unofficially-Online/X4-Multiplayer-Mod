/* Join part: what every steered ship near a player steers by at T, for the log. Included by session/join/join.h only. */

/* After a join's first step join/moved.h can say of a ship 'it wanted to fly otherwise'. What a steering model (X4's
 * 0xec7200) wants comes from the numbers below. A PC of the session writes them after step T, the joiner after its
 * admission. Compare a ship's row by its key: the first group apart names what the join did not carry. All groups equal
 * and the ship apart after T+1: the cause lies in step T+1 itself. Both write the same rows after T+1, too: there another
 * class or other words of a behaviour name one X4 made anew in that step.
 * JOIN_STEER_IN: key: the classes of its two behaviours, then a hash per group, in the order of join_steer_in_names,
 * and in plain numbers what the group way is made of.
 * X4's addresses count as one mark (which differ on every PC), its object numbers as their keys. Read only. */
#define JOIN_STEER_IN_GROUPS 16u
#define JOIN_STEER_IN_ROWS 260u /* our bound: ships */
#define JOIN_STEER_IN_ADDRESS(q) ((q) >= 0x100000000ull && (q) < 0x800000000000ull && !((q) & 7u))
#define JOIN_STEER_IN_WAY 5u
#define JOIN_STEER_IN_BANKS 0xad0u /* an Agent's two pathing state banks, behind each other */
static const char join_steer_in_names[] = "aim,set,want,frames,size,wander,rest,behaviour,fallback,probes,lengths,limits,"
                                          "now,target,way,solver";
typedef struct {
    uint32_t group;
    join_steer_range r;
} join_steer_in_range;
/* The model's words, as join_steer_ranges has them (vectors: x, y, z alone). */
static const join_steer_in_range join_steer_in_model[] = {
        {0, {0x20, 0x40, 1}},  {0, {0x68, 8, 0}},     {1, {0x120, 0xa0, 1}}, {1, {0x1c0, 8, 0}},
        {2, {0x1d0, 0x20, 0}}, {3, {0x1f0, 0x80, 1}}, {3, {0x270, 4, 0}},    {3, {0x280, 0x80, 1}},
        {4, {0x330, 0xc, 0}},  {5, {JOIN_STEER_LOCAL, 8, 0}},    {6, {0xa8, 0xc, 0}},   {6, {0xb8, 0x60, 0}},
        {6, {0x350, 0x10, 1}}, {6, {0x378, 9, 0}},    {6, {0x390, 8, 0}}};
/* The Agent's own flight parameters without their padding (join_param_padding); a bank's place, turn and speeds. */
static const join_steer_range join_steer_in_limits[] = {{0, 0x5c, 0}, {0x60, 0x89, 0}, {0xec, 4, 0}, {0x100, 0x3c, 0}};
static const join_steer_range join_steer_in_bank[] = {{0, 0x60, 1}, {0xcc, 4, 0}};
typedef struct {
    uint32_t ships, unread, over;
} join_steer_in_counts;
static join_steer_in_counts join_steer_in; /* the last call's */

static uint32_t join_steer_in_add(uint32_t h, const unsigned char *p, size_t n) {
    for (size_t i = 0; i < n; i++) {
        h = (h ^ p[i]) * 0x1000193u;
    }
    return h;
}
/* n bytes from `at`, eight by eight, an address as one mark. */
static int join_steer_in_raw(uint32_t *h, const unsigned char *at, size_t n) {
    unsigned char bytes[2u * JOIN_PROBE_BANK];
    if (n > sizeof(bytes) || !join_read(at, bytes, n)) {
        return 0;
    }
    for (size_t i = 0; i < n; i += 8) {
        uint64_t q = 0;
        memcpy(&q, bytes + i, n - i < 8 ? n - i : 8);
        if (JOIN_STEER_IN_ADDRESS(q)) {
            q = 1;
        }
        *h = join_steer_in_add(*h, (const unsigned char *)&q, 8);
    }
    return 1;
}
static int join_steer_in_ranges(uint32_t *h, const unsigned char *at, const join_steer_range *r, unsigned n) {
    unsigned char bytes[0x100];
    for (unsigned i = 0; i < n; i++) {
        if (r[i].len > sizeof(bytes) || !join_steer_read(at, r + i, 1, bytes)) {
            return 0;
        }
        *h = join_steer_in_add(*h, bytes, r[i].vectors ? r[i].len / 16u * 12u : r[i].len);
    }
    return 1;
}
static uint64_t join_steer_in_key(const unsigned char *at) {
    unsigned klass = 0;
    uint64_t runtime = 0;
    return join_read(at, &runtime, 8) && runtime ? join_key(runtime, &klass) : 0;
}
/* The solver as the package takes it: its own places as offsets, X4's memory as one mark wherever it lies. */
static int join_steer_in_solver(uint32_t *h, const unsigned char *solver) {
    const uint32_t mapped = join_cap.solver_mapped; /* the capture's number, not ours */
    memset(&join_solver_scratch, 0, sizeof(join_solver_scratch));
    const int ok = join_solver_fill(&join_solver_scratch, solver) &&
                   !(join_solver_scratch.flags & JOIN_SOLVER_OVERFLOW);
    join_cap.solver_mapped = mapped;
    *h = ok ? join_steer_in_add(*h, join_solver_scratch.data, JOIN_SOLVER_BYTES) : *h;
    return ok;
}
/* The group it leads and the formation it follows (is there one); which of X4's two ways to keep clear it uses. */
static int join_steer_in_way(const unsigned char *agent, unsigned char way[JOIN_STEER_IN_WAY]) {
    uint64_t group[2]; /* not by JOIN_STEER_IN_ADDRESS: under Proton X4's memory begins below 4 GB */
    if (!join_read(agent + 0xf18u, group, 16) || !join_read(agent + 0xf5cu, way + 2, 2) ||
        !join_read(agent + 0xac8u, way + 4, 1)) {
        return 0;
    }
    way[0] = group[0] != 0;
    way[1] = group[1] != 0;
    return 1;
}
/* One Agent's groups: 1, 2 when something could not be read (its group says nothing then), 0 without a steering model. */
static int join_steer_in_of(const unsigned char *agent, uint32_t h[JOIN_STEER_IN_GROUPS], uint32_t kind[2]) {
    unsigned char *model = NULL, *solver = NULL, *target, way[JOIN_STEER_IN_WAY];
    uint64_t runtime = 0;
    uintptr_t vt = 0;
    unsigned read = 0, write = 0;
    int ok = 1;
    if (!join_read(agent + JOIN_AGENT_MODEL, &model, 8) || !model || !join_read(model, &vt, 8) ||
        vt != (uintptr_t)X4P(JOIN_STEER_VTABLE) || !join_param_selectors(&read, &write)) {
        return 0;
    }
    for (unsigned g = 0; g < JOIN_STEER_IN_GROUPS; g++) {
        h[g] = 0x811c9dc5u;
    }
    for (unsigned i = 0; i < sizeof(join_steer_in_model) / sizeof(*join_steer_in_model); i++) {
        ok &= join_steer_in_ranges(&h[join_steer_in_model[i].group], model, &join_steer_in_model[i].r, 1);
    }
    for (unsigned i = 0; i < 2; i++) { /* the object it flies at, and what that one belongs to */
        const uint64_t key = join_steer_in_key(model + (i ? JOIN_STEER_IDS_AT1 : JOIN_STEER_IDS_AT0));
        h[0] = join_steer_in_add(h[0], (const unsigned char *)&key, 8);
    }
    for (unsigned b = 0; b < 2; b++) {
        unsigned char *behaviour = NULL;
        kind[b] = 0;
        if (!join_read(model + JOIN_STEER_BEHAVIOURS + 8 * b, &behaviour, 8) || !behaviour ||
            !join_read(behaviour, &vt, 8) || vt < (uintptr_t)image) {
            continue;
        }
        kind[b] = (uint32_t)X4R(vt);
        const int k = join_steer_class_of(kind[b]);
        ok &= k < 0 || join_steer_in_ranges(&h[7 + b], behaviour, join_steer_classes[k].r, join_steer_classes[k].n);
    }
    /* What its probes found, the object the last one met, and where; then how far and which way each one looks. */
    const unsigned char *probes = agent + JOIN_AGCB_AT;
    const join_steer_range met = {JOIN_PROBE_POINT + 16u * (read & 1u), 16, 1};
    const uint64_t hit = join_steer_in_key(probes + JOIN_PROBE_TARGET + 8u * (read & 1u));
    ok &= join_steer_in_raw(&h[9], probes + JOIN_PROBE_VECTORS + (read & 1u) * JOIN_PROBE_BANK, JOIN_PROBE_BANK);
    ok &= join_steer_in_ranges(&h[9], probes, &met, 1);
    h[9] = join_steer_in_add(h[9], (const unsigned char *)&hit, 8);
    ok &= join_steer_in_raw(&h[10], probes, JOIN_PROBE_VECTORS);
    ok &= join_steer_in_raw(&h[10], probes + JOIN_PROBE_VECTORS + 2u * JOIN_PROBE_BANK, JOIN_PROBE_BANK);
    ok &= join_steer_in_ranges(&h[11], agent + JOIN_PARAM_OWN, join_steer_in_limits, 4);
    const size_t now = JOIN_STEER_IN_BANKS + (size_t)(read & 1u) * JOIN_PARAM_STRIDE;
    ok &= join_steer_in_ranges(&h[12], agent + now, join_steer_in_bank, 2);
    if (join_read(model + JOIN_STEER_IDS_AT0, &runtime, 8) && runtime) {
        unsigned char *object = join_object(runtime);
        target = object ? join_nav_agent(object) : NULL;
        ok &= !target || join_steer_in_ranges(&h[13], target + now, join_steer_in_bank, 2);
    }
    ok &= join_steer_in_way(agent, way) && join_steer_in_raw(&h[14], way, sizeof(way));
    ok &= join_read(agent + JOIN_AGENT_SOLVER, &solver, 8);
    ok &= !solver || join_steer_in_solver(&h[15], solver);
    return ok ? 1 : 2;
}
static void join_steer_in_rows(uint64_t tick) {
    char row[320];
    int n;
    memset(&join_steer_in, 0, sizeof(join_steer_in));
    if (!join_shape_hold_on) {
        return;
    }
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s), **list = NULL;
        uint64_t slots = 0;
        if (!system || !join_read(system + 0x10, &slots, 8) || slots > 0x800000u ||
            !join_read(system + 0x20, &list, 8) || !list) {
            continue;
        }
        for (uint64_t i = 0; i < slots; i++) {
            unsigned char *body = NULL, *record = NULL, *owner = NULL, *agent;
            uint32_t h[JOIN_STEER_IN_GROUPS], kind[2];
            unsigned which = 9u;
            int found;
            if (!join_read(list + i, &body, 8) || !body || ((uintptr_t)body & 1u)) {
                continue;
            }
            const unsigned long long key = join_pair_name(body, &which);
            if (!key || which || !join_read(body + 0x50, &record, 8) || !join_read(record, &owner, 8) ||
                !(agent = join_nav_agent(owner)) || !(found = join_steer_in_of(agent, h, kind))) {
                continue;
            }
            if (join_steer_in.ships >= JOIN_STEER_IN_ROWS) {
                ++join_steer_in.over;
                continue;
            }
            ++join_steer_in.ships;
            join_steer_in.unread += found == 2;
            n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_STEER_IN tick=%llu joiner=%d %llx:%x:%x",
                         (unsigned long long)tick, join_shape_joiner, key, kind[0], kind[1]);
            for (unsigned g = 0; g < JOIN_STEER_IN_GROUPS && n > 0 && n < (int)sizeof(row) - 12; g++) {
                n += snprintf(row + n, sizeof(row) - (size_t)n, " %08x", h[g]);
            }
            unsigned char way[JOIN_STEER_IN_WAY];
            if (join_steer_in_way(agent, way) && n > 0 && n < (int)sizeof(row) - 24) {
                n += snprintf(row + n, sizeof(row) - (size_t)n, " way=%x:%x:%x:%x:%x", way[0], way[1], way[2],
                              way[3], way[4]);
            }
            join_moved_write(row, n, (int)sizeof(row));
        }
    }
    n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_STEER_INS tick=%llu joiner=%d ships=%u unread=%u over=%u groups=%s",
                 (unsigned long long)tick, join_shape_joiner, join_steer_in.ships, join_steer_in.unread,
                 join_steer_in.over, join_steer_in_names);
    join_moved_write(row, n, (int)sizeof(row));
}
