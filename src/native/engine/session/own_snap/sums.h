#ifndef OWN_SNAP_SUMS_H
#define OWN_SNAP_SUMS_H
/* ---- What is in a sector now, in some numbers for the log ----
 * A sector that was handed over is nobody's: every PC works it out again, and no carry mends what is apart. The step check
 * leaves it out until all PCs have told the same number for it (perf/sector_owner/back.rs). And in a test (check=true) every
 * PC writes one row about it, in the same steps (perf/sector_owner/sums.rs says which): a sum for each part, compared by a
 * reader; no game stops on them. The parts:
 * the sections of the carry but ATTN, which each PC has its own; the zones; what is held and booked; the ships' orders and
 * what everybody at a post does and keeps in mind; what the weapons shot (drives_of.h); and what a late join carries for an object and a carry does not. Only
 * that: the radar and how far a script has come are in no sum, and what waits there has lines of its own among the asks
 * (perf/sector_owner/pending.rs). What was attacked last, and by whom (hits_of.h), and what keeps a ship from travelling
 * (halts_of.h), what is towed and when a wreck goes (tows_of.h), where the large ships are parked (parks_of.h),
 * and the bodies in the physics (bodies_of.h) are in the
 * row alone. Included by own_snap.h. */
#ifdef X4_RUST_BRIDGE
/* the sector whose row is due after this step, each once in `every`; 0: none */
extern uint64_t x4sown_sums_of(uint64_t tick, uint64_t every);
extern int32_t x4sown_was_owned(uint64_t sector); /* 1: it has or had an owner */
extern uint64_t x4sown_sums_held(const uint64_t *runtimes, size_t count); /* a number for what these objects hold */
extern uint64_t x4sown_sums_people(const uint64_t *runtimes, size_t count); /* and for what is ordered and done there */
extern uint64_t x4sown_sums_solid(const uint64_t *runtimes, size_t count); /* and for the ships that fly through what they touch */
/* perf/sector_owner/staff.rs: who is aboard and who works there, in six numbers; what each is stands there */
enum { OWN_SNAP_STAFF = 6 };
extern void x4sown_sums_staff(const uint64_t *runtimes, size_t count, uint64_t *numbers);
/* perf/sector_owner/rock_sums.rs: the rocks named by their place, which no other sum has: how many, and a sum each of their names,
 * of how many hold them and of what is in them */
enum { OWN_SNAP_ROCKS = 4, OWN_SNAP_ROCKS_ROOM = 1 << 17 };
extern void x4sown_sums_rocks(const uint64_t *runtimes, size_t count, uint64_t *numbers);
/* So much was left out of the sums so far: the sign of zeros (join_flight_zeros), shields of wrecks, the times of engines whose
 * ship has no autopilot */
extern void x4sown_sums_left(uint64_t zeros, uint64_t wrecks, uint64_t rests);
/* and so many ships gave way to something, and the place of so many people (own_snap_people_out) */
extern void x4sown_sums_yields(uint64_t ships, uint64_t people);
extern void x4sown_sums_helms(uint64_t ships); /* so many ships of players were read by their bank (own_snap_sum_helms) */
/* What the C half of the join met in the solvers it read so far (join_solver_met, join_world/solver.h) */
extern void x4sown_sums_solvers(uint64_t strays, uint64_t at, uint64_t curves, uint64_t gone, uint64_t numbers);
extern void x4sown_sums_older(uint64_t slots); /* and so many older values of what a ship can fly (own_snap_older_out) */
extern int32_t x4sown_sums_times(void);        /* not 0: those and their times count, too, for a counter-proof */
extern int32_t x4sown_hands_look(void);        /* 0: whether a ship is to steer is in no look, for a counter-proof */
/* perf/sector_owner/persons.rs: the runtime IDs of the people near a player whom one PC tells of, as many as there is room for:
 * how many. The same people on every PC */
extern size_t x4sown_sums_told(uint64_t *runtimes, size_t room);

/* perf/sector_owner/back.rs Doors: what each does stands there */
typedef struct {
    int64_t (*begin)(uint64_t sector);
    int32_t (*add)(uint64_t tick, uint32_t part, uint32_t parts, uint64_t *sum);
} own_snap_back_doors;
extern void x4sown_back_by(const own_snap_back_doors *doors);

/* perf/sector_owner/equal.rs Doors: what it does stands there */
typedef struct {
    uint32_t (*ships)(const uint64_t *runtimes, size_t count, uint64_t tick, uint64_t *marks);
    uint64_t (*probes)(void);
    uint64_t (*offers)(void);
    uint32_t (*parts)(uint64_t *to);
    uint32_t (*shields)(uint32_t which, uint64_t *to);
} own_snap_equal_doors;
extern void x4sown_equal_by(const own_snap_equal_doors *doors);

/* perf/sector_owner/bends.rs Doors: what it does stands there (bends_of.h) */
typedef struct {
    int32_t (*shifts)(uint64_t key, uint32_t first);
} own_snap_bends_doors;
extern void x4sown_bends_by(const own_snap_bends_doors *doors);

/* perf/sector_owner/list_missiles.rs Doors: what it does stands there (aims_of.h) */
typedef struct {
    uint32_t (*clears)(unsigned char *holder);
} own_snap_list_doors;
extern void x4sown_list_missiles_by(const own_snap_list_doors *doors);

/* The sums of the zones and of the order come after those of the sections, and then the join's parts. */
enum { OWN_SNAP_SEED_ZONE = OWN_SNAP_SECTIONS + 1, OWN_SNAP_SEED_ORDER, OWN_SNAP_SEED_JOIN, OWN_SNAP_SEED_DOCKS = 64,
       OWN_SNAP_SEED_SHIELDS, OWN_SNAP_SEED_RAMPS, OWN_SNAP_SEED_ASKED, OWN_SNAP_SEED_LINE, OWN_SNAP_SEED_LEFT, OWN_SNAP_SEED_HELMS };
/* What a late join carries for each object beside the sections: a station's next trade offers and economy runs, weapons'
 * next update, production's next update, needs, places reserved in a zone. The shields and the engines' ramps are parts of
 * their own (own_snap_sum_shields, own_snap_sum_ramps). */
#define OWN_SNAP_JOIN_PARTS(X) X(trdn) X(ecos) X(turt) X(pmod) X(need) X(resv)
#define OWN_SNAP_ONE(f) +1
/* The places of the parts: the sections' first. */
enum {
    OWN_SNAP_PART_ZONE = OWN_SNAP_SECTIONS,
    OWN_SNAP_PART_ORDER,
    OWN_SNAP_PART_HELD,
    OWN_SNAP_PART_PEOPLE,
    OWN_SNAP_PART_GUNS,
    OWN_SNAP_PART_SHIELDS,
    OWN_SNAP_PART_RAMPS,
    OWN_SNAP_PART_JOIN,
    OWN_SNAP_PART_LINE = OWN_SNAP_PART_JOIN OWN_SNAP_JOIN_PARTS(OWN_SNAP_ONE),
    OWN_SNAP_PART_SOLID, /* the last: readers of a look's two bits a part go by these places */
    OWN_SNAP_SUM_PARTS
};
enum { OWN_SNAP_PART_SPLINE = 7 }; /* the section `spline` of OWN_SNAP_EACH: the ways that models keep go with it */
enum { OWN_SNAP_PART_POSE = 1 };   /* the section `pose`: where the ships are that a player's controller steers goes with it */
#undef OWN_SNAP_ONE

/* One number for `n` records of `each` bytes at `records`, in whatever order they are. */
static uint64_t own_snap_sum_records(const void *records, uint32_t n, size_t each, uint64_t seed) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < n; i++) {
        sum += own_snap_bytes((const unsigned char *)records + (size_t)i * each, each, seed);
    }
    return sum;
}

/* One number for where the ships of `t` are that have a player's controller, which way they point and how fast they go, by the bank
 * the last pass left. X4 takes a player's ship or suit from there whenever it is not flown by hand: under its autopilot, and
 * while its player's controls are parked (READING, 0xd8a680 and the test 0xd981bb). Every other ship has that in NAV and any
 * other controller in POSE, but of these no part said where they are: only their solver was looked at, which stands still then.
 * MEASURED (turns309-0584, kit 0584, step 5,325, both logs): player 1 drifted in the suit, and in the step its sector opened the
 * suit lay five last digits elsewhere on the two PCs; every part of the sector was alike, and the game parted in that step.
 * Flown by hand the bank has the same place: X4 puts it there in each step (READING, 0xd97e80, its SetTransform), so nobody has to
 * ask which way a ship is flown. The other bank is written by the next pass, and what the two name is in the part of the zones. */
static uint64_t own_snap_helms_read; /* since the start: such ships */
static uint64_t own_snap_sum_helms(const join_tables *t) {
    uint64_t sum = 0;
    own_snap_helms_read += t->npbnk;
    for (uint32_t i = 0; i < t->npbnk; i++) {
        const join_pbnk_rec *const own = &t->pbnk[i];
        sum += own_snap_bytes((const unsigned char *)own->bank[0].xyz, sizeof(own->bank[0].xyz),
                              own->portable ^ OWN_SNAP_SEED_HELMS);
    }
    return sum;
}

/* One number for the zones the objects of `t` sit in. */
static uint64_t own_snap_sum_zones(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        int nameless = 0;
        const own_snap_zone_rec own = {t->ids[i].portable,
                                       own_snap_zone_of(join_object(t->ids[i].runtime), &nameless)};
        sum += own.zone ? own_snap_bytes(&own, sizeof(own), OWN_SNAP_SEED_ZONE) : 0;
    }
    return sum;
}

/* " <name>=<sum>" to the end of `row`, eight digits. */
static void own_snap_sum_put(char *row, size_t size, const char *name, uint64_t sum) {
    const size_t used = strlen(row);
    snprintf(row + used, size - used, " %s=%08x", name, (uint32_t)(sum ^ sum >> 32));
}

/* " docks=<sum> promised=<n> waiting=<n>" to the end of `row`: how each dock of `t` is set and whom it belongs to, and the
 * ships that wait for one in each station's three lists. A turn tells which ship is in a dock (docks_of.h) and nothing of
 * this. So it is in the row alone, not in the number that brings a sector back into the step check: that would never be the
 * same. */
static void own_snap_docks_put(const join_tables *t, char *row, size_t size) {
    enum { LISTS = 3 };
    const unsigned char *const tls = own_snap_tls();
    const int known = own_snap_docks_known();
    uint64_t sum = 0, waiting = 0;
    uint32_t promised = 0;
    double now = 0.0;
    if (tls) {
        memcpy(&now, tls + OWN_SNAP_TLS_TIME, 8);
    }
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *const object = join_object(t->ids[i].runtime);
        join_dq_bay own;
        if (join_dq_bay_read(object, &own)) {
            unsigned char *const ship = known ? own_snap_dock_who(OWN_SNAP_DOCK_BELONGS, object) : NULL;
            uint64_t runtime = 0;
            double until;
            memcpy(&until, &own.until, 8);
            const uint64_t dock[4] = {t->ids[i].portable,
                                      ship && join_read(ship + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8)
                                              ? world_identity_portable(runtime)
                                              : 0,
                                      own.state | (uint64_t)own.flag << 32 | (uint64_t)own.off << 40,
                                      until > now ? own.until : 0};
            sum += own_snap_bytes(dock, sizeof(dock), OWN_SNAP_SEED_DOCKS);
            promised += ship && !own_snap_sits_in(ship, object);
        } else if (own_snap_is_class(object, X4_CLASS_ID_CONTAINER)) {
            join_dq_line list;
            for (unsigned k = 0; k < LISTS && join_dq_read(object, k, &list); k++) {
                list.traffic = 0;
                waiting += list.count;
                sum += list.count ? own_snap_fold(own_snap_bytes(&list, sizeof(list), OWN_SNAP_SEED_DOCKS + k) ^
                                                  t->ids[i].portable)
                                  : 0;
            }
        }
    }
    own_snap_sum_put(row, size, "docks", sum);
    const size_t used = strlen(row);
    snprintf(row + used, size - used, " promised=%u waiting=%llu", promised, (unsigned long long)waiting);
}

/* The runtime IDs of the objects of `t`, to be freed; NULL: no memory. */
static uint64_t *own_snap_runtimes_of(const join_tables *t) {
    uint64_t *const runtimes = malloc((size_t)(t->nids ? t->nids : 1u) * sizeof(*runtimes));
    for (uint32_t i = 0; runtimes && i < t->nids; i++) {
        runtimes[i] = t->ids[i].runtime;
    }
    return runtimes;
}

/* The numbers of x4sown_sums_staff to the end of `row`: a count as it is, a sum in eight digits. */
static void own_snap_staff_row(const uint64_t numbers[OWN_SNAP_STAFF], char *row, size_t size) {
    static const struct {
        const char *name;
        int is_count;
    } own[OWN_SNAP_STAFF] = {{"crew", 0},   {"crewmen", 1},   {"posts", 0},
                             {"labour", 0}, {"labourers", 1}, {"coming", 0}};
    for (unsigned i = 0; i < OWN_SNAP_STAFF; i++) {
        const size_t used = strlen(row);
        if (own[i].is_count) {
            snprintf(row + used, size - used, " %s=%llu", own[i].name, (unsigned long long)numbers[i]);
        } else {
            own_snap_sum_put(row, size, own[i].name, numbers[i]);
        }
    }
}

/* " crew=<sum> crewmen=<n> posts=<sum> labour=<sum> labourers=<n> coming=<sum>" to the end of `row`; nothing without memory. In the
 * row alone, as the docks are. */
static void own_snap_staff_put(const join_tables *t, char *row, size_t size) {
    uint64_t *const runtimes = own_snap_runtimes_of(t);
    if (runtimes) {
        uint64_t numbers[OWN_SNAP_STAFF] = {0};
        x4sown_sums_staff(runtimes, t->nids, numbers);
        own_snap_staff_row(numbers, row, size);
    }
    free(runtimes);
}

/* " rocks=<n> rname=<sum> rheld=<sum> rmuch=<sum>" to the end of `row`, for the rocks under `root`; nothing where there is no room for
 * all. In the row alone, as the docks are: a rock has no key in `join_tables`, so this goes by all that hangs there. */
static void own_snap_rocks_put(const unsigned char *root, char *row, size_t size) {
    uint64_t *const under = malloc(OWN_SNAP_ROCKS_ROOM * sizeof(*under));
    const int64_t count = under ? own_snap_runtimes_under(root, under, OWN_SNAP_ROCKS_ROOM) : -1;
    if (count >= 0 && count <= OWN_SNAP_ROCKS_ROOM) {
        static const char *const names[OWN_SNAP_ROCKS] = {"rocks", "rname", "rheld", "rmuch"};
        uint64_t numbers[OWN_SNAP_ROCKS] = {0};
        x4sown_sums_rocks(under, (size_t)count, numbers);
        const size_t used = strlen(row);
        snprintf(row + used, size - used, " %s=%llu", names[0], (unsigned long long)numbers[0]);
        for (unsigned i = 1; i < OWN_SNAP_ROCKS; i++) {
            own_snap_sum_put(row, size, names[i], numbers[i]);
        }
    }
    free(under);
}

/* `runtime` is one of the `count` people at `people`. */
static int own_snap_is_one_of(uint64_t runtime, const uint64_t *people, size_t count) {
    size_t i = 0;
    while (i < count && people[i] != runtime) {
        i++;
    }
    return i < count;
}
/* One number for the order in which every object of `t` has its children, those with a key; X4's scripts and its own step
 * go through them in it. Not of the `npeople` at `people`, whom one PC tells of: they walk from room to room between two looks,
 * beside a player step by step and elsewhere at once, and every PC puts them in one order when their sector opens
 * (perf/sector_owner/kids.rs, where it is MEASURED). 0 in `*ok`: X4 keeps them otherwise. */
static uint64_t own_snap_sum_order(const join_tables *t, const uint64_t *people, size_t npeople, int *ok) {
    own_snap_nodes kids = {0};
    uint64_t sum = 0;
    *ok = 1;
    for (uint32_t i = 0; *ok && i < t->nids; i++) {
        const unsigned char *object = join_object(t->ids[i].runtime);
        uint64_t order = own_snap_bytes(&t->ids[i].portable, 8, OWN_SNAP_SEED_ORDER);
        kids.n = 0;
        *ok = object && own_snap_kids(object, &kids);
        for (uint32_t k = 0; *ok && k < kids.n; k++) {
            uint64_t runtime = 0;
            *ok = join_read(kids.p[k] + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8);
            const uint64_t key = own_snap_is_one_of(runtime, people, npeople) ? 0 : world_identity_portable(runtime);
            order = key ? own_snap_fold(order ^ key) : order;
        }
        sum += order;
    }
    free(kids.p);
    return sum;
}

/* One number for the objects of `t` by `sum`, one of perf/sector_owner's. 0 in `*ok`: no memory. */
static uint64_t own_snap_sum_by(uint64_t (*sum)(const uint64_t *, size_t), const join_tables *t, int *ok) {
    uint64_t *const runtimes = own_snap_runtimes_of(t);
    *ok = runtimes != NULL;
    const uint64_t all = *ok ? sum(runtimes, t->nids) : 0;
    free(runtimes);
    return all;
}

/* The component `object` is a wreck. */
static int own_snap_is_wreck(const unsigned char *object) {
    uint32_t state = 0;
    return object && join_read(object + OWN_SNAP_DRIFT_STATE, &state, 4) && state == OWN_SNAP_DRIFT_WRECK;
}
/* So many groups of wrecks were left out of the sums of shields. */
static uint64_t own_snap_wrecks_out;
/* X4 calls a shield group by a number: the place its name has in this PC's table of names, in the order in which the PC first
 * met them. MEASURED: ring12-places-0591, rows SLOT_WALK: 1,495 names on each of three PCs, in another order on PC 1 from step
 * 5,000 at the latest. So a group that is not full was another one there in every look, and the sector opened as it was (INFERENCE;
 * 8adcc, 17,900 to 18,140, in the shields alone). The sum takes what stands for the name on every PC. So many groups were counted
 * so, and so many had a name that could not be read (goal 0; they count without one). */
static uint64_t own_snap_shields_named, own_snap_shields_unnamed;
static uint32_t own_snap_shield_name(uint32_t number) {
    uint32_t key = 0;
    if (slotw_number_key(number, &key)) {
        own_snap_shields_named++;
        return key;
    }
    own_snap_shields_unnamed++;
    return 0;
}
/* The first of the groups that the last reading counted, for a test's line (perf/sector_owner/left_over.rs): the container, the
 * ship or station the group is of, its name, what it has and since when, what it may have, and its generators. */
enum { OWN_SNAP_SHIELDS_LAST = 8, OWN_SNAP_SHIELD_WORDS = 7 };
static uint64_t own_snap_shields_last[OWN_SNAP_SHIELDS_LAST][OWN_SNAP_SHIELD_WORDS];
static uint32_t own_snap_shields_read;
/* Group `which` of these into `to`; 0: there is none. */
static uint32_t own_snap_shields_left(uint32_t which, uint64_t *to) {
    const int is_one = which < own_snap_shields_read && which < OWN_SNAP_SHIELDS_LAST;
    if (is_one) {
        memcpy(to, own_snap_shields_last[which], sizeof(own_snap_shields_last[which]));
    }
    return (uint32_t)is_one;
}
/* One number for the shields of the objects of `t`, at this thread's game time. X4 makes such a group when somebody asks for
 * it, and writes down that it is full when somebody asks after that: a picture of one PC is enough. So a full one counts as
 * none (as in determinism/physics/shield_state.h), and so does what is no such group, as the join has it. A wreck's counts as
 * none, too: it stays in the wreck's list as it was at the last hit, which only the owner of the sector knew, and X4 says of
 * every wreck that it has no shield (READING). MEASURED in t84-third, in the 20 sectors whose rows had other shields: of 22,218
 * groups 46 were others, 45 of them wrecks', and one of a ship that was just hit. 0 in `*ok`: the time could not be read. */
static uint64_t own_snap_sum_shields(const join_tables *t, int *ok) {
    const unsigned char *const tls = own_snap_tls();
    double now = 0.0;
    uint64_t sum = 0;
    *ok = tls && join_read(tls + OWN_SNAP_TLS_TIME, &now, 8);
    own_snap_shields_read = 0;
    for (uint32_t i = 0; *ok && i < t->nids; i++) {
        const unsigned char *const object = join_object(t->ids[i].runtime);
        uintptr_t all[2] = {0, 0};
        if (own_snap_is_wreck(object) || !own_snap_shield_list(object, all)) {
            continue;
        }
        for (uintptr_t at = all[0]; at < all[1]; at += 8u) {
            unsigned char *group = NULL;
            uint64_t value = 0, changed = 0, most = 0, ship = 0;
            uint32_t count = 0, which = 0;
            int full = 0;
            /* it reads the group whose address stands so far behind what it is given: here that is the place in the list */
            if (!join_shield_read((const unsigned char *)(at - JOIN_SHIELD_GROUP), &group, &value, &changed, &most,
                                  &count, &now, &full) ||
                !group || full || !join_read(group, &ship, 8) || !join_read(group + 8, &which, 4)) {
                continue;
            }
            if (own_snap_is_drained(most) && !value && !changed) {
                continue; /* drained_of.h */
            }
            if (own_snap_is_wreck(ship ? join_object(ship) : NULL)) {
                own_snap_wrecks_out++;
                continue;
            }
            const uint64_t own[] = {t->ids[i].portable, world_identity_portable(ship), own_snap_shield_name(which), value,
                                    changed};
            if (own_snap_shields_read < OWN_SNAP_SHIELDS_LAST) {
                const uint64_t last[OWN_SNAP_SHIELD_WORDS] = {own[0], own[1], own[2], value, changed, most, count};
                memcpy(own_snap_shields_last[own_snap_shields_read], last, sizeof(last));
            }
            own_snap_shields_read++;
            sum += own_snap_bytes(own, sizeof(own), OWN_SNAP_SEED_SHIELDS);
        }
    }
    return sum;
}

/* The bytes of a reserved place that say nothing: X4 sets the first 4 of the 16 at the box's +0x20 and copies all of them
 * (0x8350c1), so the other 12 are what lay on its stack, another thing on every PC. */
enum { OWN_SNAP_RESV_CHANCE = 0x24, OWN_SNAP_RESV_CHANCE_BYTES = 12 };
static void own_snap_chance_out(join_tables *t) {
    for (uint32_t i = 0; i < t->nresv; i++) {
        memset(t->resv[i].box + OWN_SNAP_RESV_CHANCE, 0, OWN_SNAP_RESV_CHANCE_BYTES);
    }
}

/* What X4 works out only when somebody asks says who asked, not what is so: the sums have it as X4 would take it at `now`.
 * MEASURED: in 4 games of 4 the engines and the weapons of sectors that never had an owner differed at step 600 already, and
 * such a sector is never found the same again (perf/sector_owner/back.rs). */
/* A weapon whose next update is due is due, whenever that was: nobody has updated it since the load. And a container whose
 * needs X4 works out anew at the next question (all stations when their sector changes hands, stock.rs) has none. */
static void own_snap_forms_out(join_tables *t, double now) {
    uint32_t kept = 0;
    int counts = 0;
    own_snap_chance_out(t);
    for (uint32_t i = 0; i < t->nturt; i++) {
        if (t->turt[i].next <= now) {
            t->turt[i].next = 0.0;
        }
    }
    for (uint32_t i = 0; i < t->nneed; i++) {
        if (!t->need[i].which) { /* a container's head, before its wares */
            counts = t->need[i].flags & 1u;
        }
        if (counts) {
            t->need[kept++] = t->need[i];
        }
    }
    t->nneed = kept;
}
/* The probe ahead of a ship looks the next time X4 steers the ship when its time is over, whenever that was, and just so when
 * this PC has not steered the ship yet (nav_cadence), which NAV has without a time (join_nav_probe_set). So it is the same,
 * and has no time here. When it looks after that comes from the step it looked in (READING).
 * MEASURED (hl06-loop, 0506): eight ships were otherwise in nav alone, put once more, which left nothing but this time, and
 * otherwise again. Their sector stood 420 steps, until it had its whole turn; one that is found equal stands some 45.
 * How many such times were left out on this PC: another number on every one. */
static uint64_t own_snap_probes_over;
static void own_snap_probes_out(join_tables *t, double now) {
    for (uint32_t i = 0; i < t->nnav; i++) {
        double due;
        memcpy(&due, &t->nav[i].probe_due, sizeof(due));
        if (t->nav[i].probe_due && due <= now) {
            t->nav[i].probe_due = 0;
            own_snap_probes_over++;
        }
    }
}
static uint64_t own_snap_probes_were(void) {
    return own_snap_probes_over;
}
/* How many things a ship gives way to that X4's steering model flies (STEER, join_capture_steer). X4 makes that list of what
 * the ship's radar saw when the radar has looked, and each PC's radar looks at a time of its own in a sector with an owner
 * (perf/sector_owner/radars.rs). No record says what is in it, so none can set how many: a late join leaves it to X4, too.
 * Where a ship is put, and where its sector opens, its radar begins anew on every PC, and X4 empties the list and makes it
 * anew (perf/sector_owner/anew.rs). So how many there are is no difference here. What such a thing does to the way the ship
 * flies is one, in its place and speed.
 * MEASURED (docks10-harm, docks10-rocks, docks09-land2): in 30 of 30 readings right behind a put a ship on this model was
 * otherwise in this part, and in no other; up to 36 ships were, in every look, of a sector two players met in, whose eight
 * rounds put them all each time and opened it as unlike. By reading a put sets all else in the record but a way that is still
 * worked out, of which there was none; a behaviour of another kind is made as told before it (does_of.h).
 * How many ships had such a list on this PC: another number on every one. */
static uint64_t own_snap_yields_ships;
/* So many things are in the lists of all ships of `t`. */
static uint32_t own_snap_yields_out(join_tables *t) {
    uint32_t all = 0;
    for (uint32_t i = 0; i < t->nsteer; i++) {
        own_snap_yields_ships += t->steer[i].contacts != 0;
        all += t->steer[i].contacts;
        t->steer[i].contacts = 0;
    }
    return all;
}
/* Where the people near a player stand, and which way they look, is in no sum. X4 gives them a body, and that turns and shifts them
 * by each PC's own clock. One PC tells of them, scripts go by that on every PC, and when their sector is everybody's again every PC
 * puts them where they were told last (perf/sector_owner/clips.rs, where it is MEASURED).
 * `runtimes`: they. The IDs of `t` are in the order of the runtime IDs, its places in that of the keys. */
#define OWN_SNAP_PEOPLE 1024u
static uint64_t own_snap_people_left;
static void own_snap_people_out(join_tables *t, const uint64_t *runtimes, size_t count) {
    for (size_t i = 0; t->nids && t->npose && i < count; i++) {
        const join_id_rec id = {.runtime = runtimes[i]};
        const join_id_rec *const own = bsearch(&id, t->ids, t->nids, sizeof(*t->ids), own_snap_id_cmp);
        const join_pose_rec key = {.portable = own ? own->portable : 0};
        join_pose_rec *const place =
                own ? bsearch(&key, t->pose, t->npose, sizeof(*t->pose), join_pose_cmp) : NULL;
        if (place) {
            *place = key;
            own_snap_people_left++;
        }
    }
}
/* The same for all who are told of now. */
static void own_snap_told_out(join_tables *t) {
    static uint64_t runtimes[OWN_SNAP_PEOPLE];
    own_snap_people_out(t, runtimes, x4sown_sums_told(runtimes, OWN_SNAP_PEOPLE));
}
/* Whether a container of X4's (join_ecos_type) ever has offers: a station and a building site do, a ship by its macro, and most
 * do not. It stays as it is for good. */
#define OWN_SNAP_OFFERS_EVER (0x2318u / 8u)
typedef unsigned char (*own_snap_offers_fn)(unsigned char *container);
static int own_snap_offers_x4(unsigned char *container) {
    const own_snap_offers_fn *vtable = NULL;
    return !join_ecos_type(container) || !join_read(container, &vtable, 8) || vtable[OWN_SNAP_OFFERS_EVER](container);
}
/* As a test replaces it. */
static int (*own_snap_offers_ever)(unsigned char *) = own_snap_offers_x4;
/* When the offers of a container are made anew (TRDN). Of one that never has any X4 sets it to 20 minutes from now whenever
 * somebody looks for some, and does not read it (READING). In a sector with an owner its PC alone looks. So it has no time
 * here.
 * MEASURED (near06-meet, 0506): two ships of the police were otherwise in seven looks from step 2,507 to 3,553, one of them in
 * this alone, the other in no part the two bits show; they were put five times, which does not touch it, and the sector two
 * players met in opened behind the eighth round, the last there is.
 * How many such times were left out on this PC: another number on every one. */
static uint64_t own_snap_offers_never;
static void own_snap_offers_out(join_tables *t) {
    for (uint32_t i = 0; t->ntrdn && i < t->nids; i++) {
        const join_trdn_rec key = {.portable = t->ids[i].portable};
        join_trdn_rec *const r = bsearch(&key, t->trdn, t->ntrdn, sizeof(*t->trdn), join_trdn_cmp);
        if (r && r->next != 0.0 && !own_snap_offers_ever(join_object(t->ids[i].runtime))) {
            r->next = 0.0;
            own_snap_offers_never++;
        }
    }
}
static uint64_t own_snap_offers_were(void) {
    return own_snap_offers_never;
}
/* What a ship can fly stands in three places (PARAM): X4 writes one of two in turn, each with the time it was worked out at, and
 * the autopilot has its own. READING: before X4 writes one that is older than the other it takes the other's values over
 * (0xe84970 in 0xea9740), and the autopilot takes a newer one than its own (0xe8f020). So the older of the two says nothing, and
 * no time but which of them is the newer. The sum has the newer one's values in both places, the autopilot's, and no time.
 * MEASURED (s1-0550h-24-gate-ap, kit 0550h): 51b76 was worked out in every step on the PC that flew up to it and now and then on
 * its owner's, with the same values each time; the times and the older place were unlike in eight looks, in spite of each put,
 * and its sector opened as it was in 9,822. A ship that can fly otherwise is otherwise still. */
static uint64_t own_snap_older; /* since the start: older ones that held something else than the newer */
static void own_snap_older_out(join_tables *t) {
    for (uint32_t i = 0; i < t->nparam; i++) {
        join_param_rec *const r = &t->param[i];
        double at[2];
        for (unsigned role = 0; role < 2; role++) {
            memcpy(&at[role], r->slot[role] + JOIN_PARAMB_TIME, 8);
        }
        const unsigned newer = at[1] >= at[0];
        for (unsigned role = 0; role < JOIN_PARAM_ROLES; role++) {
            memset(r->slot[role] + JOIN_PARAMB_TIME, 0, 8);
        }
        own_snap_older += memcmp(r->slot[0], r->slot[1], JOIN_PARAM_SLOT) != 0;
        memcpy(r->slot[!newer], r->slot[newer], JOIN_PARAM_SLOT);
        r->flags = (r->flags & ~3u) | ((r->flags >> newer & 1u) ? 3u : 0u); /* whose object has no name */
    }
}
/* Which piece of a ship's navigation makes two PCs' "nav" unequal, in the row alone: nothing here is taken out of the part.
 * MEASURED in 5 games of 5, without owners and without sector loading too: the sector b8469, which never had an owner, is
 * otherwise in nav from step 750 on, and in no other part. The world census of a long game was equal 13 times of 13 (to step
 * 39,600): it has all of these but the probe's due time, and no ship a player flies (session/world_nav.h, the exact vtable).
 * So it is one of those two: an inference, which these columns settle. */
enum {
    OWN_SNAP_NAV_ASKED, /* when it last took its place from the pathing, and from which bank */
    OWN_SNAP_NAV_DUES,  /* when its parameters are due */
    OWN_SNAP_NAV_PROBE, /* when its probe is due */
    OWN_SNAP_NAV_BANKS, /* the two banks, and what in them has no name */
    OWN_SNAP_NAV_PIECES
};
enum { OWN_SNAP_NAV_MARKS = 64 };
static struct {
    uint64_t sums[OWN_SNAP_NAV_PIECES];
    uint8_t marks[OWN_SNAP_NAV_MARKS]; /* half a byte for the whole records of the ships whose keys leave this rest */
} own_snap_nav_sum;
static void own_snap_nav_pieces(const join_tables *t) {
    uint64_t marks[OWN_SNAP_NAV_MARKS] = {0}, *const sums = own_snap_nav_sum.sums;
    memset(sums, 0, sizeof(own_snap_nav_sum.sums));
    for (uint32_t i = 0; i < t->nnav; i++) {
        const join_nav_rec *const r = &t->nav[i];
        const uint64_t asked[3] = {r->portable, r->refresh, r->relation}, dues[3] = {r->portable, r->params_due, r->params_on},
                       probe[3] = {r->portable, r->probe_due, r->probe_on};
        join_nav_rec banks = *r;
        banks.refresh = banks.params_due = banks.probe_due = 0;
        banks.relation = 0;
        banks.params_on = banks.probe_on = 0;
        sums[OWN_SNAP_NAV_ASKED] += own_snap_bytes(asked, sizeof(asked), OWN_SNAP_SEED_ASKED);
        sums[OWN_SNAP_NAV_DUES] += own_snap_bytes(dues, sizeof(dues), OWN_SNAP_SEED_ASKED);
        sums[OWN_SNAP_NAV_PROBE] += own_snap_bytes(probe, sizeof(probe), OWN_SNAP_SEED_ASKED);
        sums[OWN_SNAP_NAV_BANKS] += own_snap_bytes(&banks, sizeof(banks), OWN_SNAP_SEED_ASKED);
        marks[r->portable % OWN_SNAP_NAV_MARKS] += own_snap_bytes(r, sizeof(*r), OWN_SNAP_SEED_ASKED);
    }
    for (unsigned i = 0; i < OWN_SNAP_NAV_MARKS; i++) {
        own_snap_nav_sum.marks[i] = (uint8_t)(own_snap_fold(marks[i]) & 15u);
    }
}
/* " nava= navd= navp= navb=<sums> navs=<a digit for each rest>" to the end of `row`. */
static void own_snap_nav_put(char *row, size_t size) {
    static const char *const names[OWN_SNAP_NAV_PIECES] = {"nava", "navd", "navp", "navb"};
    for (unsigned i = 0; i < OWN_SNAP_NAV_PIECES; i++) {
        own_snap_sum_put(row, size, names[i], own_snap_nav_sum.sums[i]);
    }
    size_t used = strlen(row);
    snprintf(row + used, size - used, " navs=");
    for (unsigned i = 0; i < OWN_SNAP_NAV_MARKS; i++) {
        used = strlen(row);
        snprintf(row + used, size - used, "%x", own_snap_nav_sum.marks[i]);
    }
}
/* One number for the two factors of an engine, each with the time it was worked out at: from there X4 goes on when the ship
 * boosts or travels again, so an engine at rest with another time flies another way then. And for what the engine does: when
 * its boost began and ended, when it will end by itself, and whether it travels.
 * THE FAULT: those four stayed out, as if the ship's own parts had them. Its autopilot has whether it boosts, but copies that
 * from the engines at the ship's next refresh, up to 10 s later. MEASURED (docks26b-exhaust, kit 0526): behind an opening three
 * engines of the destroyer 9a86e boosted on PC 2 alone, two looks said 'the same', and in 3,058, 11 steps behind the refresh,
 * PC 1's autopilot asked for a boost and the other did not. */
static uint64_t own_snap_ramps_of(const own_snap_drive_rec *r) {
    return own_snap_bytes(r, sizeof(*r), OWN_SNAP_SEED_RAMPS);
}
/* One number for when the travel of a ship with the record `r` begins: its charge has an end that waits. 0: none waits.
 * MEASURED (gate27-ap, kit 0527): one waited for 52bb1 on one PC alone when 4fa79 opened, and that ship parted 14 steps on. */
static uint64_t own_snap_charge_of(const own_snap_drive_rec *r) {
    const own_snap_drive_rec own = {.key = r->key, .start = r->start};
    return r->start < 0.0 ? 0 : own_snap_bytes(&own, sizeof(own), OWN_SNAP_SEED_RAMPS);
}
/* One number for what `ship` with the record `r` has left for its boost at `now`, for the looks at a sector that opens; 0:
 * it is full, or none of X4's ships.
 * THE FAULT: it was in no number at all. At a hand-over the owner's ships are some steps ahead of what was told of them; the
 * looks put again what they find otherwise, and a ship that was otherwise in this alone stayed so. MEASURED (tow149-0564 and
 * tow188-0564, both PCs' logs, the first one's saves too): in the looks before 98fcb opened one miner of 64 ships had another
 * boost left; 256 steps behind the opening its pilot asked whether that was more than half, yes on one PC and no on the other,
 * and from 94 and 96 steps later on it flew otherwise.
 * Full is full, whatever stands there: X4 writes that down when somebody asks. The rest it writes only when the ship boosts, so
 * there the value and its moment are compared, and when the last boost began. */
static uint64_t own_snap_left_of(unsigned char *ship, const own_snap_drive_rec *r, double now) {
    if (!(r->on & 1u) || own_snap_store_left(ship, now) >= OWN_SNAP_STORE_FULL) {
        return 0;
    }
    const own_snap_drive_rec own = {.key = r->key, .from = r->from, .ramp = r->ramp, .travel = r->travel};
    return own_snap_bytes(&own, sizeof(own), OWN_SNAP_SEED_LEFT);
}
/* One number for that the ship with the record `r` is to steer, though its autopilot has a way (stores_of.h); 0: it is not.
 * THE FAULT: a turn tells that byte, but no look compared it. The event that ends the launch of a laser tower sets it and asks for
 * no other model (0x6d1740), so nothing else of the tower changes then. Between the reading of a sector's last turn and the step
 * the turn is put in, that comes on the owner's PC alone, for the others had the launch ended with the turn (launch_ends.rs).
 * MEASURED (lays69-near, 0568, both PCs' logs): the last turn of a sector was put in 6,943, the looks found the same everywhere, it
 * opened in 7,090, and in 7,093 a tower was turned once on its owner's PC alone, as X4's steering does it. INFERENCE, by where its
 * ship's towers lay: it left that ship near 6,840, so its launch was over near 6,940. READING: in 7,093 its pilot's script asked X4
 * for the model the tower is to have, which goes by this byte: steering there, a spline on the other PC. */
static uint64_t own_snap_forced_of(const own_snap_drive_rec *r) {
    const own_snap_drive_rec own = {.key = r->key, .on = OWN_SNAP_SHIP_STEERED};
    return (r->on & OWN_SNAP_SHIP_STEERED) && x4sown_hands_look() ? own_snap_bytes(&own, sizeof(own), OWN_SNAP_SEED_LEFT) : 0;
}
/* Since the start: engines that were summed without the times of their ramps. */
static uint64_t own_snap_rests_out;
/* The times of the ramps of `engine` say nothing: its ship has no autopilot. X4 then works out what the ship can do anew for
 * whoever asks, the map, a picture or a script (0x6dd090), and writes the moment into the engine, on the one PC where somebody
 * asks. A new autopilot works both out in its first step on every PC (0xea4e90), before anything can boost. MEASURED
 * (docks09-land2, 0509): behind each put the ship 650dd, in a dock, was the same on both PCs, and in each look the times of its
 * engines, and nothing else, were not. The factors stay in the sum. */
static int own_snap_is_resting(const unsigned char *engine) {
    const unsigned char *at = engine;
    for (unsigned d = 0; d < OWN_SNAP_DEPTH && at; d++) {
        if (own_snap_drive_class(at, OWN_SNAP_SHIP_CLASS)) {
            return !join_nav_agent(at);
        }
        if (!join_read(at + OWN_SNAP_PARENT_OFFSET, &at, 8)) {
            break;
        }
    }
    return 0;
}
/* One number for the engines of `t`, for what waits for its ships, for what they have left for their boost and whether they
 * are to steer. */
static uint64_t own_snap_sum_ramps(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_drive_rec r;
        unsigned char *const object = join_object(t->ids[i].runtime);
        const int kind = own_snap_drive_of(t->ids[i].portable, object, &r);
        if (kind == OWN_SNAP_DRIVES) {
            if (own_snap_is_resting(object)) {
                r.ramp_time = r.travel_time = 0.0;
                own_snap_rests_out++;
            }
            own_snap_busy_summed += r.from >= 0.0 || r.start >= 0.0 || r.on;
            sum += own_snap_ramps_of(&r);
        } else if (kind == OWN_SNAP_SHIPS) {
            own_snap_busy_summed += r.start >= 0.0;
            sum += own_snap_charge_of(&r) + own_snap_left_of(object, &r, own_snap_drive_now()) + own_snap_forced_of(&r);
        }
    }
    return sum;
}

/* One number for the places the ships of `t` have in the lines of the docks they fly into or out of: which part of a station,
 * which of its ways, and the number (UNDK, session/join/join_world/lines.h). Not the rest of that state: some of it X4 leaves
 * as it found the memory. Nor one whose station has no key: it cannot be told. */
static uint64_t own_snap_sum_lines(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nundk; i++) {
        const join_undk_rec *const r = &t->undk[i];
        uint64_t own[3] = {r->portable, r->ref, 0};
        memcpy(&own[2], r->state + DLINE_WAY - JOIN_UNDK_FROM, 8); /* the number stands behind the way */
        sum += r->flags & 1u ? 0 : own_snap_bytes(own, sizeof(own), OWN_SNAP_SEED_LINE);
    }
    return sum;
}

/* What the readings of at most OWN_SNAP_SMALL objects took since the start: how many there were, and the nanoseconds of each
 * piece of the work, for a test's row about a sector: a look reads ships one by one, and most of that goes before the first
 * object. */
#define OWN_SNAP_SMALL 64u
enum {
    OWN_SNAP_LAP_WALK, /* the objects are looked up, */
    OWN_SNAP_LAP_CAPTURE, /* their records made, */
    OWN_SNAP_LAP_PEOPLE, /* the order of children, holds, people and shields, */
    OWN_SNAP_LAP_DRIVES, /* guns, engines and what is left out, */
    OWN_SNAP_LAP_RECORDS, /* the sums of the records, */
    OWN_SNAP_LAP_JOIN, /* and the parts only a join has. */
    OWN_SNAP_LAPS
};
static struct {
    uint64_t readings, ns[OWN_SNAP_LAPS];
    LARGE_INTEGER last;
} own_snap_small;
static void own_snap_lap_begin(void) {
    QueryPerformanceCounter(&own_snap_small.last);
}
static void own_snap_lap(const join_tables *t, unsigned lap) {
    LARGE_INTEGER now, frequency;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&frequency);
    if (t->nids <= OWN_SNAP_SMALL && frequency.QuadPart > 0) {
        const int64_t ticks = now.QuadPart - own_snap_small.last.QuadPart;
        own_snap_small.ns[lap] += (uint64_t)(ticks * 1000000000LL / frequency.QuadPart);
        own_snap_small.readings += lap == OWN_SNAP_LAP_JOIN;
    }
    own_snap_small.last = now;
}
/* " small=<readings>:<mean microseconds of each piece>/..." to the end of `row`. */
static void own_snap_small_put(char *row, size_t size) {
    size_t used = strlen(row);
    snprintf(row + used, size - used, " small=%llu", (unsigned long long)own_snap_small.readings);
    for (unsigned i = 0; own_snap_small.readings && i < OWN_SNAP_LAPS; i++) {
        used = strlen(row);
        snprintf(row + used, size - used, "%c%.1f", i ? '/' : ':',
                 (double)own_snap_small.ns[i] / 1000.0 / (double)own_snap_small.readings);
    }
}

/* One number for each part of the objects of `t`, as they are after step `tick`; 0: they could not be read. `t` is to be
 * freed in either case. ATTN stays 0. */
static int own_snap_sum_parts(join_tables *t, uint64_t tick, uint64_t parts[OWN_SNAP_SUM_PARTS]) {
    memset(parts, 0, OWN_SNAP_SUM_PARTS * sizeof(*parts));
    const double now = own_snap_drive_now();
    own_snap_behind_ids(t);
    own_snap_lap_begin();
    int ok = own_snap_turn_capture(t, tick);
    own_snap_lap(t, OWN_SNAP_LAP_CAPTURE);
    static uint64_t people[OWN_SNAP_PEOPLE];
    const size_t npeople = x4sown_sums_told(people, OWN_SNAP_PEOPLE);
    parts[OWN_SNAP_PART_ORDER] = ok ? own_snap_sum_order(t, people, npeople, &ok) : 0;
    parts[OWN_SNAP_PART_HELD] = ok ? own_snap_sum_by(x4sown_sums_held, t, &ok) + own_snap_parks_sum(t) : 0;
    parts[OWN_SNAP_PART_PEOPLE] = ok ? own_snap_sum_by(x4sown_sums_people, t, &ok) : 0;
    parts[OWN_SNAP_PART_SHIELDS] = ok ? own_snap_sum_shields(t, &ok) : 0;
    parts[OWN_SNAP_PART_SOLID] = ok ? own_snap_sum_by(x4sown_sums_solid, t, &ok) : 0;
    if (!ok) {
        own_snap_behind_end();
        return 0;
    }
    own_snap_lap(t, OWN_SNAP_LAP_PEOPLE);
    parts[OWN_SNAP_PART_GUNS] = own_snap_guns_sum(t);
    parts[OWN_SNAP_PART_RAMPS] = own_snap_sum_ramps(t) + own_snap_glides_sum(t);
    own_snap_probes_out(t, now);
    own_snap_yields_out(t);
    if (!x4sown_sums_times()) { /* X4MP_LOOK_TIMES */
        own_snap_older_out(t);
    }
    own_snap_pads_out(t);
    own_snap_people_out(t, people, npeople);
    own_snap_nav_pieces(t);
    own_snap_lap(t, OWN_SNAP_LAP_DRIVES);
#define OWN_SNAP_SUM(s, f)                                                    \
    if (strcmp(own_snap_section_names[s], "attn")) {                         \
        parts[s] += own_snap_sum_records(t->f, t->n##f, sizeof(*t->f), (s) + 1u); \
    }
    OWN_SNAP_EACH_RECORD(OWN_SNAP_SUM)
#undef OWN_SNAP_SUM
    parts[OWN_SNAP_PART_SPLINE] += own_snap_bends_look(t);
    parts[OWN_SNAP_PART_POSE] += own_snap_sum_helms(t);
    parts[OWN_SNAP_PART_ZONE] = own_snap_sum_zones(t);
    parts[OWN_SNAP_PART_LINE] = own_snap_sum_lines(t);
    own_snap_lap(t, OWN_SNAP_LAP_RECORDS);
    unsigned at = 0;
#define OWN_SNAP_SUM(f)         \
    join_capture_##f(t);        \
    if (!at) { /* TRDN */       \
        own_snap_offers_out(t); \
    }                           \
    own_snap_forms_out(t, now); \
    parts[OWN_SNAP_PART_JOIN + at] =  \
            own_snap_sum_records(t->f, t->n##f, sizeof(*t->f), OWN_SNAP_SEED_JOIN + at); \
    at++;
    OWN_SNAP_JOIN_PARTS(OWN_SNAP_SUM)
#undef OWN_SNAP_SUM
    x4sown_sums_left(join_flight_zeros, own_snap_wrecks_out, own_snap_rests_out);
    x4sown_shields_named(own_snap_shields_named, own_snap_shields_unnamed);
    x4sown_sums_yields(own_snap_yields_ships, own_snap_people_left);
    x4sown_sums_older(own_snap_older);
    x4sown_sums_helms(own_snap_helms_read);
    own_snap_behind_end();
    own_snap_lap(t, OWN_SNAP_LAP_JOIN);
    return 1;
}

/* Which ship makes two PCs' parts unequal, in the row of a sector that had an owner alone: " ships=<key>:<digits>,..." and
 * "+<n>" for those there was no room for; half a byte each for a ship's navigation, its flight, its route, its Agent and what it
 * can do.
 * MEASURED why: in m78-fly the first row behind a hand-over was otherwise in flight and route, by one ship of 624 objects,
 * and no row said by which.
 * Behind these five, four more of what no part has and no look compares (own_snap_ship_keeps): the pieces of the way its flight
 * model keeps by itself, the rest of that model (both 0 for a ship that flies no spline), what it gives way to with its probe,
 * and when the radar had looked that this list is of.
 * MEASURED why (r49c, 0550): bc834 flies a spline; every part of it was alike in the step its sector opened, and 46 steps later it
 * alone flew otherwise. Which of these was otherwise by then stood in no row. */
enum { OWN_SNAP_SHIP_NAV, OWN_SNAP_SHIP_FLIGHT, OWN_SNAP_SHIP_ROUTE, OWN_SNAP_SHIP_AGENT, OWN_SNAP_SHIP_PARAM, OWN_SNAP_SHIP_DIGITS };
#define OWN_SNAP_SHIP_PARTS(X) X(NAV, nav) X(FLIGHT, flight) X(ROUTE, route) X(AGENT, agent) X(PARAM, param)
enum { OWN_SNAP_SHIP_KEEPS = 4 };
extern uint64_t x4sown_looked(uintptr_t agent); /* perf/sector_owner/anew.rs */
static void own_snap_ship_keeps_x4(uint64_t key, uint64_t to[OWN_SNAP_SHIP_KEEPS]) {
    const uint64_t runtime = own_snap_runtime(key);
    unsigned char *const object = runtime ? join_object(runtime) : NULL;
    const unsigned char *const agent = object ? join_nav_agent(object) : NULL;
    const unsigned char *const model = agent ? own_snap_bends_model(key, own_snap_bends_pilots()) : NULL;
    if (model) {
        join_tables own;
        memset(&own, 0, sizeof(own));
        join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
        if (join_capture_splm(&own, model, key) && own.nsplm) {
            to[0] = own_snap_bends_sum(own.splme, own.nsplme, own.splmseg, own.nsplmseg);
            to[1] = own_snap_bytes(&own.splm[0], sizeof(own.splm[0]), 3u);
        }
        join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
        join_tables_free(&own);
    }
    if (agent) {
        uint64_t sees[4] = {0, 0, 0, 0};
        x4sown_sees((uintptr_t)agent, sees);
        to[2] = own_snap_bytes(sees, sizeof(sees), 4u);
        to[3] = x4sown_looked((uintptr_t)agent);
    }
}
/* As a test replaces it. */
static void (*own_snap_ship_keeps)(uint64_t, uint64_t *) = own_snap_ship_keeps_x4;
/* " bends=<key>:<pieces>.<bends>/<digits>/<digits>,..." behind that, for the ships whose flight model flies a spline: half a byte
 * for each eight bytes of the pieces, one column of all of them together: first the piece itself (its first two are 0: a pointer
 * and what X4 leaves unset), then its curve, behind the "/" the bends.
 * MEASURED why: in lays66-near-rows (0566) the sixth digit of ships= was alike in 21 of 21 such ships behind the opening of 98fcb
 * and in later rows apart in 9 of 19, 6 of 11 and 11 of 16, every other part alike. Whether that is a place, a time or a byte
 * without meaning stood in no row (row 122).
 * What X4 never writes of a piece (OWN_SNAP_BENDS_SET) counts as 0. MEASURED (lone616b-0595w28b): 18 ways had another digit on each PC
 * in the last two columns of their pieces, and nothing was otherwise. */
enum {
    OWN_SNAP_BENDS_PIECE = (sizeof(((join_splme_rec *)0)->entry) + sizeof(((join_splme_rec *)0)->spline)) / 8,
    OWN_SNAP_BENDS_BEND = JOIN_FLIGHT_SEGMENT / 8,
    OWN_SNAP_BENDS_ROOM = 48 + OWN_SNAP_BENDS_PIECE + OWN_SNAP_BENDS_BEND /* one ship's text at most */
};
/* The text of the pieces `e` and the bends `g`; `to` has OWN_SNAP_BENDS_ROOM. */
static void own_snap_bends_columns(const join_splme_rec *e, uint32_t ne, const join_spline_rec *g, uint32_t ng, char *to) {
    size_t used = (size_t)snprintf(to, OWN_SNAP_BENDS_ROOM, "%u.%u/", ne, ng);
    for (unsigned at = 0; at < OWN_SNAP_BENDS_PIECE + OWN_SNAP_BENDS_BEND; at++) {
        uint64_t sum = 0;
        for (uint32_t i = 0; at < OWN_SNAP_BENDS_PIECE && i < ne; i++) {
            const size_t half = sizeof(e[i].entry) / 8;
            join_splme_rec own = e[i];
            memset(own.entry + OWN_SNAP_BENDS_SET, 0, sizeof(own.entry) - OWN_SNAP_BENDS_SET);
            sum += own_snap_bytes(at < half ? own.entry + at * 8 : own.spline + (at - half) * 8, 8, i + 1u);
        }
        for (uint32_t i = 0; at >= OWN_SNAP_BENDS_PIECE && i < ng; i++) {
            sum += own_snap_bytes(g[i].data + (at - OWN_SNAP_BENDS_PIECE) * 8, 8, i + 1u);
        }
        used += (size_t)snprintf(to + used, OWN_SNAP_BENDS_ROOM - used, "%s%x", at == OWN_SNAP_BENDS_PIECE ? "/" : "",
                                 (unsigned)(own_snap_fold(sum) & 15u));
    }
}
static int own_snap_ship_bends_x4(uint64_t key, char *to) {
    const unsigned char *const model = own_snap_bends_model(key, own_snap_bends_pilots());
    join_tables own;
    if (!model) {
        return 0;
    }
    memset(&own, 0, sizeof(own));
    join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
    const int ok = join_capture_splm(&own, model, key);
    if (ok) {
        own_snap_bends_columns(own.splme, own.nsplme, own.splmseg, own.nsplmseg, to);
    }
    join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
    join_tables_free(&own);
    return ok;
}
/* As a test replaces it: the text of the ship `key`; 0: it flies no spline. */
static int (*own_snap_ship_bends)(uint64_t, char *) = own_snap_ship_bends_x4;
static void own_snap_ships_bends_put(const join_tables *t, char *row, size_t size) {
    size_t used = strlen(row);
    unsigned told = 0;
    for (uint32_t i = 0; i < t->nnav && size - used >= OWN_SNAP_BENDS_ROOM + 32; i++) {
        char text[OWN_SNAP_BENDS_ROOM];
        if (own_snap_ship_bends(t->nav[i].portable, text)) {
            used += (size_t)snprintf(row + used, size - used, "%s%llx:%s", told++ ? "," : " bends=",
                                     (unsigned long long)t->nav[i].portable, text);
        }
    }
}
static void own_snap_ships_put(const join_tables *t, char *row, size_t size) {
    size_t used = strlen(row);
    uint64_t (*const sums)[OWN_SNAP_SHIP_DIGITS] =
            t->nnav && size - used >= 32 ? calloc(t->nnav, sizeof(*sums)) : NULL;
    unsigned more = 0;
    if (!sums) {
        return;
    }
    /* a ship's records stand together, and the ships in one order in every part: the next is mostly the same or the one behind */
#define OWN_SNAP_SHIP(DIGIT, f)                                                                          \
    for (uint32_t i = 0, ship = 0; i < t->n##f; i++) {                                                   \
        uint32_t left = t->nnav;                                                                         \
        for (; left && t->nav[ship].portable != t->f[i].portable; left--) {                              \
            ship = (ship + 1) % t->nnav;                                                                 \
        }                                                                                                \
        sums[ship][OWN_SNAP_SHIP_##DIGIT] +=                                                             \
                left ? own_snap_bytes(&t->f[i], sizeof(t->f[i]), OWN_SNAP_SEED_ASKED) : 0;               \
    }
    OWN_SNAP_SHIP_PARTS(OWN_SNAP_SHIP)
#undef OWN_SNAP_SHIP
    used += (size_t)snprintf(row + used, size - used, " ships=");
    for (uint32_t i = 0; i < t->nnav; i++) {
        if (size - used < 64) {
            more++;
            continue;
        }
        used += (size_t)snprintf(row + used, size - used, "%s%llx:", i ? "," : "", (unsigned long long)t->nav[i].portable);
        for (unsigned digit = 0; digit < OWN_SNAP_SHIP_DIGITS; digit++) {
            used += (size_t)snprintf(row + used, size - used, "%x", (unsigned)(own_snap_fold(sums[i][digit]) & 15u));
        }
        uint64_t keeps[OWN_SNAP_SHIP_KEEPS] = {0, 0, 0, 0};
        own_snap_ship_keeps(t->nav[i].portable, keeps);
        for (unsigned digit = 0; digit < OWN_SNAP_SHIP_KEEPS; digit++) {
            used += (size_t)snprintf(row + used, size - used, "%x", (unsigned)(own_snap_fold(keeps[digit]) & 15u));
        }
    }
    snprintf(row + used, size - used, "+%u", more);
    free(sums);
    own_snap_ships_bends_put(t, row, size);
}
#undef OWN_SNAP_SHIP_PARTS

/* The weapons of `t` that X4 looks at again after `now`, each with the time left, as far as they fit; then how many did not.
 * TURT is their sum: this names the one that differs. */
static void own_snap_due_guns_put(const join_tables *t, double now, char *row, size_t size) {
    size_t used = strlen(row);
    unsigned told = 0, more = 0;
    if (size - used < 32) {
        return;
    }
    used += (size_t)snprintf(row + used, size - used, " due_guns=");
    for (uint32_t i = 0; i < t->nids; i++) {
        const uint64_t key = t->ids[i].portable;
        own_snap_drive_rec r;
        if (own_snap_drive_of(key, join_object(t->ids[i].runtime), &r) != OWN_SNAP_GUNS || !(r.start > now)) {
            continue;
        }
        if (size - used < 64) {
            more++;
            continue;
        }
        used += (size_t)snprintf(row + used, size - used, "%s%llx:%.9g", told++ ? "," : "", (unsigned long long)key,
                                 r.start - now);
    }
    snprintf(row + used, size - used, "+%u", more);
}
#include "session/own_snap/bodies_of.h"
#include "session/own_snap/opened_of.h"

/* The parts of `sector` after step `tick` to the end of `row`; 0: it could not be read. */
static int own_snap_sums_put(uint64_t sector, uint64_t tick, char *row, size_t size) {
    const unsigned char *root = own_snap_anywhere(sector);
    uint64_t parts[OWN_SNAP_SUM_PARTS];
    join_tables t;
    memset(&t, 0, sizeof(t));
    const int ok = root && own_snap_ids_under(&t, &root, 1) && own_snap_sum_parts(&t, tick, parts);
    if (ok) {
        const size_t used = strlen(row);
        snprintf(row + used, size - used, " objects=%u", t.nids);
#define OWN_SNAP_SUM(s, f)                                                    \
    if (strcmp(own_snap_section_names[s], "attn")) {                         \
        own_snap_sum_put(row, size, own_snap_section_names[s], parts[s]);     \
    }
        OWN_SNAP_EACH(OWN_SNAP_SUM)
#undef OWN_SNAP_SUM
        own_snap_sum_put(row, size, "zone", parts[OWN_SNAP_PART_ZONE]);
        own_snap_sum_put(row, size, "order", parts[OWN_SNAP_PART_ORDER]);
        own_snap_sum_put(row, size, "held", parts[OWN_SNAP_PART_HELD]);
        own_snap_sum_put(row, size, "people", parts[OWN_SNAP_PART_PEOPLE]);
        own_snap_sum_put(row, size, "guns", parts[OWN_SNAP_PART_GUNS]);
        own_snap_sum_put(row, size, "shgr", parts[OWN_SNAP_PART_SHIELDS]);
        own_snap_sum_put(row, size, "engr", parts[OWN_SNAP_PART_RAMPS]);
        const uint64_t *at = parts + OWN_SNAP_PART_JOIN;
#define OWN_SNAP_SUM(f) own_snap_sum_put(row, size, #f, *at++);
        OWN_SNAP_JOIN_PARTS(OWN_SNAP_SUM)
#undef OWN_SNAP_SUM
        own_snap_sum_put(row, size, "line", parts[OWN_SNAP_PART_LINE]);
        own_snap_sum_put(row, size, "solid", parts[OWN_SNAP_PART_SOLID]);
        own_snap_docks_put(&t, row, size);
        uint64_t foes;
        own_snap_sum_put(row, size, "hits", own_snap_hits_sum(&t, &foes));
        own_snap_sum_put(row, size, "foes", foes);
        own_snap_sum_put(row, size, "halts", own_snap_halts_sum(&t));
        own_snap_sum_put(row, size, "hard", own_snap_hard_sum(&t));
        own_snap_sum_put(row, size, "tows", own_snap_tows_sum(&t));
        own_snap_sum_put(row, size, "parks", own_snap_parks_sum(&t));
        own_snap_sum_put(row, size, "boxes", own_snap_boxes_sum(&t));
        own_snap_staff_put(&t, row, size);
        own_snap_rocks_put(root, row, size);
        own_snap_nav_put(row, size);
        own_snap_bodies_put(&t, row, size);
        if (x4sown_was_owned(sector)) {
            own_snap_ships_put(&t, row, size);
        }
        own_snap_small_put(row, size);
        own_snap_due_guns_put(&t, own_snap_drive_now(), row, size);
    }
    join_tables_free(&t);
    return ok;
}

/* Where among the parts of a sum stands what a ship or a station needs. */
enum {
#define OWN_SNAP_SUM(f) OWN_SNAP_AT_##f,
    OWN_SNAP_JOIN_PARTS(OWN_SNAP_SUM)
#undef OWN_SNAP_SUM
    OWN_SNAP_PART_NEED = OWN_SNAP_PART_JOIN + OWN_SNAP_AT_need
};

/* The sector that is compared, by its objects. */
static join_tables own_snap_back;

/* Begin with `sector`: how many objects it has, -1 when it is not here or X4 keeps them otherwise. */
static int64_t own_snap_back_begin(uint64_t sector) {
    join_tables_free(&own_snap_back);
    memset(&own_snap_back, 0, sizeof(own_snap_back));
    const unsigned char *root = own_snap_anywhere(sector);
    return root && own_snap_ids_under(&own_snap_back, &root, 1) ? (int64_t)own_snap_back.nids : -1;
}

/* Part `part` of `parts` of its objects, as they are after step `tick`, goes to `sum`; 0: it could not be read. An object is
 * in the part its key says: the list is in the order of the runtime IDs, and those are each PC's own in a sector that had an
 * owner. Every PC has to read an object in the same step, for X4 brings a station's wares up to date when it is asked.
 * What they need is left out, as in own_snap_ships_sum. */
static int32_t own_snap_back_add(uint64_t tick, uint32_t part, uint32_t parts, uint64_t *sum) {
    uint64_t own[OWN_SNAP_SUM_PARTS], gone = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = malloc((size_t)(own_snap_back.nids ? own_snap_back.nids : 1u) * sizeof(*t.ids));
    if (!t.ids) {
        return 0;
    }
    for (uint32_t i = 0; i < own_snap_back.nids; i++) {
        const join_id_rec *id = &own_snap_back.ids[i];
        const uint64_t key = own_snap_fold(id->portable);
        if (key % parts != part) {
            continue;
        }
        if (join_object(id->runtime)) {
            t.ids[t.nids++] = *id;
        } else { /* it went since the sector was listed: on every PC, if they are the same */
            gone += key;
        }
    }
    const uint32_t here = t.nids;
    const int ok = !here || own_snap_sum_parts(&t, tick, own);
    join_tables_free(&t);
    *sum = own_snap_fold(*sum ^ gone);
    for (unsigned i = 0; ok && here && i < OWN_SNAP_SUM_PARTS; i++) {
        *sum = own_snap_fold(*sum ^ (i == OWN_SNAP_PART_NEED ? 0 : own[i]));
    }
    return ok;
}

/* One number of all parts of the objects with these runtime IDs and of what hangs on them, as they are after step `tick`,
 * never 0; and two bits of each part into `marks`, the first part's the lowest: they say what is otherwise. 0: they could
 * not be read. For the ships of a sector that was handed over: every PC reads the same ones in the same step.
 * What a ship needs is left out: X4 works that out when somebody asks, and its pilot asks on the owner's PC alone, the
 * player's menus on his. MEASURED (m82-late, 0482): two sectors stood 14 s and opened as unlike for nothing else. */
_Static_assert(OWN_SNAP_SUM_PARTS <= 32, "marks has two bits for each part");
_Static_assert(OWN_SNAP_PART_PEOPLE == 19, "perf/sector_owner/equal.rs, PEOPLE");
_Static_assert(OWN_SNAP_PART_RAMPS == 22, "perf/sector_owner/fought.rs, RAMPS");
/* The room for the solvers of a few ships, kept from one reading to the next: 1.6 MB, which the heap would fetch from the system
 * and give back for each ship by itself (INFERENCE). NULL: none yet. */
static join_solver_rec *own_snap_solver_room;
/* What the last reading found of each part, for the same line; all 0: nothing could be read. */
static uint64_t own_snap_ships_last[OWN_SNAP_SUM_PARTS];
static uint32_t own_snap_ships_parts(uint64_t *to) {
    memcpy(to, own_snap_ships_last, sizeof(own_snap_ships_last));
    return OWN_SNAP_SUM_PARTS;
}
static uint32_t own_snap_ships_sum(const uint64_t *runtimes, size_t count, uint64_t tick, uint64_t *marks) {
    const unsigned char **const roots = malloc((count ? count : 1u) * sizeof(*roots));
    uint64_t parts[OWN_SNAP_SUM_PARTS], sum = 0;
    int ok = roots != NULL;
    join_tables t;
    memset(&t, 0, sizeof(t));
    for (size_t i = 0; ok && i < count; i++) {
        roots[i] = join_object(runtimes[i]);
        ok = roots[i] != NULL;
    }
    own_snap_lap_begin();
    t.solver = own_snap_solver_room;
    own_snap_solver_room = NULL;
    ok = ok && own_snap_ids_under(&t, roots, (unsigned)count);
    own_snap_orders_first(&t, 0, 0); /* what waits on one PC alone would part them right behind this look */
    own_snap_lap(&t, OWN_SNAP_LAP_WALK);
    ok = ok && own_snap_sum_parts(&t, tick, parts);
#ifndef X4MP_RUST_JOIN_WORLD
    x4sown_sums_solvers(join_solver_met.strays, join_solver_met.stray_at, join_solver_met.curves, join_solver_met.gone,
                        join_solver_met.numbers);
#endif
    if (t.nsolver <= JOIN_FIRST_ROOM) {
        own_snap_solver_room = t.solver;
        t.solver = NULL;
    }
    join_tables_free(&t);
    free((void *)roots);
    *marks = 0;
    memset(own_snap_ships_last, 0, sizeof(own_snap_ships_last));
    for (unsigned i = 0; ok && i < OWN_SNAP_SUM_PARTS; i++) {
        const uint64_t own = i == OWN_SNAP_PART_NEED ? 0 : own_snap_fold(parts[i]);
        own_snap_ships_last[i] = own;
        sum = own_snap_fold(sum ^ own);
        *marks |= (own & 3u) << 2u * i;
    }
    const uint32_t half = (uint32_t)(sum ^ sum >> 32);
    return !ok ? 0 : half ? half : 1u;
}

/* perf/sector_owner/poses.rs Doors: what it does stands there (players/on_foot/pilot_foot_slots/chair.h) */
typedef struct {
    uint64_t (*chair)(unsigned char *player);
    uint32_t (*ours)(unsigned char **scenes, uint32_t room);
    uint32_t (*settles)(unsigned char *gun); /* folds_of.h */
    uint64_t (*joints)(unsigned char *gun);  /* aims_of.h */
    int (*kind)(unsigned char *config);
    int (*turns)(unsigned char *on, unsigned char *name, int kind, int is_active);
    uint64_t (*mounts)(unsigned char *ship, int32_t puts); /* aims_of.h */
} own_snap_pose_doors;
extern void x4sown_poses_by(const own_snap_pose_doors *doors);
/* The physics scenes that the mod made, for each sector with another player in it (determinism/attention/view_scenes.h), at
 * most `room`. How many. */
static uint32_t own_snap_scenes_of_ours(unsigned char **scenes, uint32_t room) {
    uint32_t count = 0;
    for (unsigned i = 0; i < VSC_EXTRA && count < room; i++) {
        unsigned char *const scene = vsc_extra[i];
        if (scene) {
            scenes[count++] = scene;
        }
    }
    return count;
}

/* What a click of this PC's player would come to is captured on its way and sent to all (ui_replay.h), wherever X4's UI is
 * open. It is open between two steps, too, when the records are done. While this is 1 X4's functions run as they are, as for
 * a click that is replayed. What it was. */
static int32_t own_snap_no_click(int32_t on) {
    return (int32_t)InterlockedExchange(&uirep_replaying, on);
}
/* perf/sector_owner/computers.rs Doors */
typedef struct {
    int32_t (*no_click)(int32_t on);
} own_snap_computer_doors;
extern void x4sown_computers_by(const own_snap_computer_doors *doors);

/* perf/sector_owner/fought.rs Doors: what it does stands there (halts_of.h) */
typedef struct {
    int32_t (*opens)(unsigned char *ship, int32_t stays);
    uint64_t (*number)(unsigned char *ship, double now);
    double (*began)(unsigned char *ship);
    void (*keeps)(unsigned char *ship, double start, double length);
} own_snap_fought_doors;
extern void x4sown_fought_by(const own_snap_fought_doors *doors);

/* At the session's arm (op 20). */
static void own_snap_back_by(void) {
    static const own_snap_equal_doors equal = {own_snap_ships_sum, own_snap_probes_were, own_snap_offers_were,
                                               own_snap_ships_parts, own_snap_shields_left};
    x4sown_equal_by(&equal);
    static const own_snap_bends_doors ways = {own_snap_bends_shift};
    x4sown_bends_by(&ways);
    static const own_snap_list_doors lists = {own_snap_aim_lists_clear};
    x4sown_list_missiles_by(&lists);
    static const own_snap_stepped_doors stepped = {own_snap_solver_read};
    x4sown_stepped_by(&stepped);
    static const own_snap_touch_doors touches = {own_snap_touches_forget};
    x4sown_touches_by(&touches);
    static const own_snap_pose_doors poses = {pfslot_chair_stands, own_snap_scenes_of_ours,
                                              own_snap_gun_rests,  own_snap_gun_joints,
                                              pfslot_chair_kind,   pfslot_chair_turns,
                                              own_snap_ship_mounts};
    x4sown_poses_by(&poses);
    static const own_snap_adrift_doors adrift = {own_snap_adrift_read, own_snap_adrift_set};
    x4sown_adrift_by(&adrift);
    static const own_snap_opened_doors opened = {own_snap_opened_read};
    x4sown_opened_by(&opened);
    static const own_snap_fronts_doors fronts = {own_snap_fronts_go};
    x4sown_fronts_by(&fronts);
    static const own_snap_computer_doors computers = {own_snap_no_click};
    x4sown_computers_by(&computers);
    static const own_snap_fought_doors fought = {own_snap_halt_opens, own_snap_halt_number, own_snap_halt_began,
                                                 own_snap_halt_keeps};
    x4sown_fought_by(&fought);
    static const own_snap_back_doors doors = {own_snap_back_begin, own_snap_back_add};
    join_tables_free(&own_snap_back);
    memset(&own_snap_back, 0, sizeof(own_snap_back));
    x4sown_back_by(&doors);
}

/* The row about `sector` after step `tick`. */
static void own_snap_sums_row(uint64_t sector, uint64_t tick) {
    static char parts[sizeof(own_snap_status_text) - 256];
    parts[0] = 0;
    LARGE_INTEGER f, a, b;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&a);
    const int read = own_snap_sums_put(sector, tick, parts, sizeof(parts));
    QueryPerformanceCounter(&b);
    snprintf(own_snap_status_text, sizeof(own_snap_status_text),
             "role=sums tick=%llu sector=%llx owned=%d read=%d%s us=%llu", (unsigned long long)tick,
             (unsigned long long)sector, x4sown_was_owned(sector), read, parts,
             (unsigned long long)own_snap_us(a, b, f));
}

/* Op 24, every PC after every step of a test: the row of the sector whose turn it is, "" for none. */
static void own_snap_sums(uint64_t tick, uint64_t every) {
    const uint64_t sector = x4sown_sums_of(tick, every);
    own_snap_status_text[0] = 0;
    if (sector) {
        own_snap_sums_row(sector, tick);
    }
}
#endif
#endif
