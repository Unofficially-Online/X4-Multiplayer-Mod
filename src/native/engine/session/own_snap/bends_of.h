#ifndef OWN_SNAP_BENDS_OF_H
#define OWN_SNAP_BENDS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- The way a flight model keeps by itself ----
 * A ship that flies to a point far off, or to one it is to stand still at, has X4's model that flies a spline. X4 works its
 * way out once and keeps it in the model alone: two lists of pieces, a bend to each, where on it the ship is, and what it has
 * asked X4's calculator for. The autopilot's own waypoints may be gone by then. No record of a turn or a crossing had this way,
 * only a late join tells it (SPLM, join_world/capture/flight_models.h). So a ship that was put the same on every PC flew on by
 * what each PC's own model had from a time before that.
 * MEASURED in docks09-meet (0509): in the sector both players were in, 11 ships stood in a dock's zone without a waypoint. They
 * were set at 1,166, 1,260 and 1,366; behind each of the three PC 1 had them standing and PC 2 flew them off, up to 340 m
 * within the steps they were flown on (sown_cy_furthest 296 | 340). They were unlike in every look, and the sector did not open
 * for 1,040 steps. All of them had this model; of all ships set or crossed in eight games 24 of 31 with it were unlike
 * behind that, and about 60 of 12,000 with another one. near07-meet has one such ship, at 1,934.
 * So the way goes with the ship's other records, and is taken in where the model is: X4's own two functions empty the lists and
 * call back what was asked, on every PC, also on the one that tells, and the join's part writes the way that was told.
 * A question that was open is asked no more, as at a late join: the ship flies the way it had meanwhile, on every PC the same
 * (sown_bd_asked).
 * THE LOOKS BEFORE A SECTOR OPENS COMPARE THE WAY, TOO (row 408; own_snap_bends_look, sums.h). They did not until 0583, for it was
 * not known whether all its bytes are alike where nothing is wrong. THE FAULT, MEASURED (lays73-near-c, 0581sr, both PCs' logs): a
 * small ship crossed in 3,820 into a sector that was being handed over, and in 3,821 the second piece of its way was asked for with
 * other numbers on each PC. Everything a look compares was alike, so the sector opened in 3,870, and in that step the ship was
 * 4 mm aside on one PC and flew elsewhere from there on, for good. INFERENCE: it came onto that second piece just then. r49c (0550)
 * had one of the kind, bc834: alike in the step its sector opened, elsewhere 46 steps later.
 * MEASURED that it can be compared (lays72-red-b and -c, 0581sr, in step all the way): the rows about opened sectors name a ship on
 * a spline 1,275 times, and never was its model otherwise, or the number of its pieces, or a bend; the pieces were in their last
 * 16 bytes alone. READING of 0xebcad0, which lays a piece: ten of those bytes it never writes (OWN_SNAP_BENDS_SET).
 * The row of a crossing has the way (way=).
 * THE SHIP OF A PLAYER ON AUTOPILOT HAS SUCH A WAY, TOO (row 605), and until 0595w24 it was left out of all this. In a sector one
 * PC works out each PC's model works out a way of its own for it. MEASURED (the public server, 0.29.9.3, 1 Jan 2027, the logs of
 * player 3's PC and of another one): their ship flew in travel, 0.1 degrees apart, 8 m more to the side every 60 steps. The looks
 * before the opening found it unlike and had it put twice, in 15,684 and 15,726, and its way (way=) was another one still behind
 * that. After 646 steps the sector opened all the same, 76 m apart, and the game parted in that step, 15,763. So a ship that is put
 * once more or crosses gets its way as any other does, also on the PC of its player, and the looks compare it. A sector's turn
 * leaves a player's ship alone, as ever. X4MP_PILOT_WAYS=0: a player's ship is left out again (the red game).
 * Not covered: a way the join cannot hold (more than 64 pieces), which every PC keeps as it is.
 * Included by own_snap.h, after steers_of.h. */

/* X4: a list of pieces is empty, and their room is X4's again; the questions a model has asked are called back. */
typedef void (*own_snap_bends_fn)(void *);
#define OWN_SNAP_BENDS_CLEAR 0xf1c960u
#define OWN_SNAP_BENDS_CALL_BACK 0xeb66a0u
#define OWN_SNAP_BENDS_LIST 0x28u /* the size of a list; the two lie one behind the other */
/* How the two begin, up to the first byte that hangs on where X4 lies. */
static const uint64_t own_snap_bends_begin[2][3] = {
        {0x74894808245c8948ull, 0x4820ec8348571024ull, 0x20498b48f633d98bull},
        {0x83485708245c8948ull, 0x000428b98d4860ecull, 0x178b48184f8b4c00ull},
};

/* What was taken in with one state: ways; of these the ones that were others here; those told with an open question; those
 * that were told and could not be taken in; and a number for all that was told, the same on every PC. */
typedef struct {
    uint64_t taken, other, asked, refused, sum;
} own_snap_bends_had;

/* Both lists of `model` are empty and nothing is asked any more; 0: these are not X4's functions, and nothing is done. */
static int own_snap_bends_x4(unsigned char *model) {
    unsigned char *const clear = X4P(OWN_SNAP_BENDS_CLEAR), *const call_back = X4P(OWN_SNAP_BENDS_CALL_BACK);
    uint64_t is[2][3];
    if (!join_read(clear, is[0], sizeof(is[0])) || !join_read(call_back, is[1], sizeof(is[1])) ||
        memcmp(is, own_snap_bends_begin, sizeof(is))) {
        return 0;
    }
    for (unsigned l = 0; l < 2; l++) {
        ((own_snap_bends_fn)(void *)clear)(model + X4_OFF_SPLINE_FLIGHT_CONTROL_MODEL_DEQUES + l * OWN_SNAP_BENDS_LIST);
    }
    ((own_snap_bends_fn)(void *)call_back)(model);
    return 1;
}
/* As a test replaces it. */
static int (*own_snap_bends_empty)(unsigned char *) = own_snap_bends_x4;

/* So many bytes of a piece are set, up to its number and its two marks; what is behind them is left from whoever had the
 * memory before. */
#define OWN_SNAP_BENDS_SET 0x46u
/* Where in a model the place is that the last route was asked to (READING of 0xeb55a0), four rows. */
#define OWN_SNAP_BENDS_TO 0x450u
/* A number for the pieces of one way and their bends, in whatever order they stand. */
static uint64_t own_snap_bends_sum(const join_splme_rec *e, uint32_t ne, const join_spline_rec *g, uint32_t ng) {
    uint64_t sum = ne;
    for (uint32_t i = 0; i < ne; i++) {
        join_splme_rec own = e[i];
        memset(own.entry + OWN_SNAP_BENDS_SET, 0, sizeof(own.entry) - OWN_SNAP_BENDS_SET);
        sum += own_snap_bytes(&own, sizeof(own), 1u);
    }
    for (uint32_t i = 0; i < ng; i++) {
        sum += own_snap_bytes(&g[i], sizeof(g[i]), 2u);
    }
    return sum;
}
/* One for where the last route was asked to. */
static uint64_t own_snap_bends_to(const join_splm_rec *r) {
    return own_snap_bytes(r->model + OWN_SNAP_BENDS_TO, 0x40, 4u);
}
/* What two PCs do not have alike of the way `model`, the ship `key`'s, has here: with `whole` everything, for a look, 0 when the
 * join cannot hold it, for then nobody could put it right; else its pieces and where the last route was asked to, which do not
 * change while the ship flies along one piece. */
static uint64_t own_snap_bends_here(const unsigned char *model, uint64_t key, int whole) {
    join_tables own;
    uint64_t sum = 0;
    memset(&own, 0, sizeof(own));
    join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
    if (join_capture_splm(&own, model, key) && own.nsplm && !(whole && (own.splm[0].flags & JOIN_SPLM_UNCARRIED))) {
        sum = own_snap_bends_sum(own.splme, own.nsplme, own.splmseg, own.nsplmseg) +
              (whole ? own_snap_bytes(&own.splm[0], sizeof(own.splm[0]), 3u) : own_snap_bends_to(&own.splm[0]));
    }
    join_splm_mcap = join_splm_ecap = join_splm_scap = 0;
    join_tables_free(&own);
    return sum;
}
/* As a test replaces it. */
static int32_t (*own_snap_bends_pilots)(void) = x4sown_bends_pilots;
/* The model the way of the ship `key` goes into; NULL: it has none here that flies a spline, or it is a player's and those are
 * not meant (`pilots`). */
static unsigned char *own_snap_bends_model(uint64_t key, int pilots) {
    const uint64_t runtime = own_snap_runtime(key);
    unsigned char *const object = runtime ? join_object(runtime) : NULL;
    unsigned char *const agent = object ? join_nav_agent(object) : NULL, *model = NULL;
    return agent && own_snap_model_here(agent) == JOIN_SPLINE_VTABLE &&
                           (pilots || !own_snap_is_players(object)) && join_read(agent + JOIN_AGENT_MODEL, &model, 8)
                   ? model
                   : NULL;
}

/* Behind own_snap_steers_make: the ways of `told` go into `t`, the records to be taken in, and their models are empty. What has
 * no model here goes out of `told`: the join would count it as wrong. `crosses`: a ship that crosses or is put once more, and not a
 * sector's turn. */
static void own_snap_bends_take(join_tables *told, join_tables *t, own_snap_bends_had *had, int crosses) {
    const int pilots = crosses && own_snap_bends_pilots();
    uint32_t e = 0, g = 0, n = 0, ne = 0, ng = 0;
    memset(had, 0, sizeof(*had));
    for (uint32_t i = 0; own_snap_zones_on && i < told->nsplm; i++) {
        const join_splm_rec r = told->splm[i];
        const uint32_t e0 = e, g0 = g;
        while (e < told->nsplme && told->splme[e].portable == r.portable) {
            e++;
        }
        while (g < told->nsplmseg && told->splmseg[g].portable == r.portable) {
            g++;
        }
        unsigned char *const model = r.flags & JOIN_SPLM_UNCARRIED ? NULL : own_snap_bends_model(r.portable, pilots);
        const uint64_t is = own_snap_bends_sum(told->splme + e0, e - e0, told->splmseg + g0, g - g0);
        had->sum += own_snap_bytes(&r, sizeof(r), 3u) + is;
        if (!model) {
            continue;
        }
        const uint64_t was = own_snap_bends_here(model, r.portable, 0);
        if (!own_snap_bends_empty(model)) {
            had->refused++;
            continue;
        }
        const int is_other = was != is + own_snap_bends_to(&r);
        had->other += is_other;
        if (pilots && !own_snap_bends_model(r.portable, 0)) {
            x4sown_bends_pilot(r.portable, is_other);
        }
        had->asked += (r.flags & JOIN_SPLM_REQUESTS) != 0;
        told->splm[n++] = r;
        memmove(told->splme + ne, told->splme + e0, (size_t)(e - e0) * sizeof(*told->splme));
        memmove(told->splmseg + ng, told->splmseg + g0, (size_t)(g - g0) * sizeof(*told->splmseg));
        ne += e - e0;
        ng += g - g0;
    }
    t->splm = told->splm;
    t->splme = told->splme;
    t->splmseg = told->splmseg;
    t->nsplm = n;
    t->nsplme = ne;
    t->nsplmseg = ng;
}
/* Behind the admission, before join_rx is another's again. */
static void own_snap_bends_count(own_snap_bends_had *had, int crosses) {
    had->taken = join_rx.splm_applied;
    had->refused += join_rx.splm_missing + join_rx.splm_kind + join_rx.splm_shape + join_rx.splm_alloc;
    x4sown_bends_put(crosses, had->taken, had->other, had->asked, had->refused, had->sum);
}

/* One number for the ways the ships of `t` have here, for a look. */
static uint64_t own_snap_bends_look(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; x4sown_bends_look() && i < t->nnav; i++) {
        const uint64_t key = t->nav[i].portable;
        const unsigned char *const model = own_snap_bends_model(key, own_snap_bends_pilots());
        sum += model ? own_snap_bends_here(model, key, 1) : 0;
    }
    return sum;
}

/* A test's (sector_owner/bends.rs): the bends of the ship `key`'s way lie so many metres aside here from its piece `first` on; it
 * flies on piece 0 now. X4 keeps a bend's points from the middle of it, whose place comes first (READING of 0x857960). 1: it had
 * such a piece. */
#define OWN_SNAP_BENDS_ASIDE 0.03125f
static int32_t own_snap_bends_shift(uint64_t key, uint32_t first) {
    const unsigned char *const model = own_snap_bends_model(key, 0);
    int32_t is_aside = 0;
    for (unsigned l = 0; model && l < 2; l++) {
        uintptr_t blocks[JOIN_SPLM_ENTRIES];
        uint32_t n = 0;
        if (!join_splm_deque(model + X4_OFF_SPLINE_FLIGHT_CONTROL_MODEL_DEQUES + l * OWN_SNAP_BENDS_LIST, blocks,
                             JOIN_SPLM_ENTRIES, &n)) {
            continue;
        }
        for (uint32_t k = first; k < n; k++) {
            const unsigned char *way = NULL;
            uintptr_t bends[3];
            uint64_t many = 0, room = 0;
            if (!join_read((const void *)blocks[k], &way, 8) || !way ||
                !join_flight_vector(way + 0x10, JOIN_FLIGHT_SEGMENT, bends, &many, &room)) {
                continue;
            }
            for (uint64_t i = 0; i < many; i++) {
                const uintptr_t at = bends[0] + i * JOIN_FLIGHT_SEGMENT;
                float east = 0.0f;
                if (join_read((const void *)at, &east, 4)) {
                    east += OWN_SNAP_BENDS_ASIDE;
                    is_aside |= join_poke(at, &east, 4);
                }
            }
        }
    }
    return is_aside;
}

/* " way=" two digits for each 64 bytes of the model, "/" its pieces in the two lists, "/" what it has asked, "/" its pieces and
 * bends: of the ship `key`, if its model keeps one. */
static void own_snap_bends_row(const join_tables *t, uint64_t key, char *text, size_t room) {
    uint32_t e = 0, g = 0, ne = 0, ng = 0;
    for (uint32_t i = 0; i < t->nsplm; i++) {
        const join_splm_rec *const r = &t->splm[i];
        if (r->portable != key) {
            continue;
        }
        while (e < t->nsplme && t->splme[e].portable < key) {
            e++;
        }
        while (e + ne < t->nsplme && t->splme[e + ne].portable == key) {
            ne++;
        }
        while (g < t->nsplmseg && t->splmseg[g].portable < key) {
            g++;
        }
        while (g + ng < t->nsplmseg && t->splmseg[g + ng].portable == key) {
            ng++;
        }
        own_snap_marks_put(text, room, "way", r->model, sizeof(r->model), 64);
        const size_t used = strlen(text);
        snprintf(text + used, room - used, "/%u.%u/%u/%04x", r->entries[0], r->entries[1], r->requests,
                 (unsigned)(own_snap_bends_sum(t->splme + e, ne, t->splmseg + g, ng) & 0xffffu));
        break;
    }
}
#endif
#endif
