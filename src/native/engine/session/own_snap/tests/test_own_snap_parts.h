/* A sector's turn in parts (own_snap/turn.h). THE RULE: however many parts a piece goes in, the world that took all of them
 * in is byte for byte the world that took it in as one, and both PCs know the same of it afterwards.
 * The world is the one of the join's tests (tw_world: a ship with what belongs to it, and another ship), with a sector, two
 * zones and a dock around it: the owner's as its session left it, the other PC's as its load did. */
enum {
    TTP_SECTOR,
    TTP_ZONE,
    TTP_DOCK,
    TTP_NEW,
    TTP_FAR,
    TTP_THERE, /* a zone in that one */
    TTP_PLACES
};
#define TTP_KEY 0x2100u /* the sector's, and those of the other places behind it */
typedef struct {
    tw_world world;
    unsigned char place[TTP_PLACES][0x100];
    uint64_t place_runtime; /* the sector's */
} ttp_pc;
static ttp_pc ttp_owner, ttp_other;
static ttp_pc *ttp_here; /* whose world this process has at the moment */

static void *ttp_find(void *map, uint64_t runtime, unsigned mode) {
    const uint64_t place = runtime - ttp_here->place_runtime;
    if (place < TTP_PLACES) {
        uint64_t own = 0;
        memcpy(&own, ttp_here->place[place] + 8, 8);
        return own == runtime ? ttp_here->place[place] : NULL;
    }
    return tw_find(map, runtime, mode);
}
static int ttp_class(const unsigned char *object, unsigned klass) {
    const ttp_pc *const pc[2] = {&ttp_owner, &ttp_other};
    int is = 0;
    for (unsigned i = 0; i < 2 && object; i++) {
        is |= klass == X4_ZONE_CLASS_ZONE &&
              (object == pc[i]->place[TTP_ZONE] || object == pc[i]->place[TTP_NEW]);
        is |= klass == OWN_SNAP_DOCK_CLASS && object == pc[i]->place[TTP_DOCK];
        is |= klass == OWN_SNAP_SHIP_CLASS &&
              (object == pc[i]->world.object[TW_SHIP] || object == pc[i]->world.object[TW_FULL]);
    }
    return is;
}
/* This process has the world of `pc` now: its objects, their keys, and which of the two pathing banks is read. */
static void ttp_go(ttp_pc *pc) {
    ttp_here = pc;
    tw_find_world = &pc->world;
    join_world_map = &pc->world;
    tw_phase(pc == &ttp_other);
    memset(world_identities, 0, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY);
    world_identity_count = 0;
    for (unsigned i = 0; i < TW_OBJECTS; i++) {
        assert(world_identity_record(pc->world.runtime[i], tw_portable[i]));
    }
    for (unsigned i = 0; i < TTP_PLACES; i++) {
        uint64_t runtime = 0;
        memcpy(&runtime, pc->place[i] + 8, 8);
        assert(!runtime || world_identity_record(runtime, TTP_KEY + i));
    }
}
static void ttp_place(ttp_pc *pc, unsigned i, const unsigned char *up) {
    static const uintptr_t vtable[TTP_PLACES] = {0x1030, 0x1040, 0x1070, 0x1040, 0x1030, 0x1040};
    const uint64_t runtime = pc->place_runtime + i;
    memcpy(pc->place[i], &vtable[i], 8);
    memcpy(pc->place[i] + 8, &runtime, 8);
    test_osk_sit(pc->place[i], up);
}
/* The owner has a zone the other PC has not, and its ship is in it; the other ship let go of the dock it is in there. */
static void ttp_build(void) {
    memset(&ttp_owner, 0, sizeof(ttp_owner));
    memset(&ttp_other, 0, sizeof(ttp_other));
    for (unsigned k = 0; k < 2; k++) {
        ttp_pc *pc = k ? &ttp_other : &ttp_owner;
        tw_build(&pc->world, (int)k);
        pc->place_runtime = k ? 0xa001 : 0x9001;
        for (unsigned i = 0; i < TTP_PLACES; i++) {
            const unsigned in = i == TTP_DOCK ? TTP_ZONE : i == TTP_THERE ? TTP_FAR : TTP_SECTOR;
            if (!k || (i != TTP_NEW && i != TTP_THERE)) {
                ttp_place(pc, i, i == TTP_SECTOR || i == TTP_FAR ? NULL : pc->place[in]);
            }
        }
        for (unsigned i = 0; i < TW_OBJECTS; i++) {
            test_osk_sit(pc->world.object[i], pc->world.object[TW_SHIP]);
        }
        test_osk_sit(pc->world.object[TW_SHIP], pc->place[k ? TTP_ZONE : TTP_NEW]);
        test_osk_sit(pc->world.object[TW_FULL], pc->place[k ? TTP_DOCK : TTP_ZONE]);
    }
}
static unsigned ttp_moves, ttp_makes;
static int ttp_move(unsigned char *zone, unsigned char *object) {
    ttp_moves++;
    test_osk_sit(object, zone);
    return 1;
}
/* X4's make: the zone is there, with its key. */
static void ttp_make(const own_snap_make_rec *r, uint32_t n) {
    assert(ttp_here == &ttp_other && n == 1 && r->key == TTP_KEY + TTP_NEW &&
           r->sector == TTP_KEY + TTP_SECTOR);
    assert(own_snap_make_at_once); /* an empty zone, too, is in its sector on return */
    ttp_makes++;
    ttp_place(&ttp_other, TTP_NEW, ttp_other.place[TTP_SECTOR]);
    ttp_go(&ttp_other);
    own_snap_cr.row.made++;
    own_snap_cr.nrefs = 1; /* a reference that the next piece gives back */
    own_snap_cr.refs[0] = 0;
}

/* A ship's way goes through a zone of another of the owner's sectors, which the other PC does not have: THE FAULT was that it
 * took in nothing of the way. Every part names it. */
static unsigned ttp_named;
static uint32_t ttp_names(const join_tables *t, uint64_t but, own_snap_make_rec *out, uint32_t n) {
    assert(ttp_here == &ttp_owner && t == &own_snap_turn.changed && but == TTP_KEY + TTP_SECTOR && n <= 1);
    ttp_named++;
    memset(out, 0, sizeof(*out));
    out->key = TTP_KEY + TTP_THERE;
    out->sector = TTP_KEY + TTP_FAR;
    return 1;
}
static int ttp_is_made; /* X4 makes the zone of the other sector */
static void ttp_make_both(const own_snap_make_rec *r, uint32_t n) {
    assert(n == 2 && r[1].key == TTP_KEY + TTP_THERE && r[1].sector == TTP_KEY + TTP_FAR);
    if (ttp_is_made) {
        ttp_place(&ttp_other, TTP_THERE, ttp_other.place[TTP_FAR]);
    }
    ttp_make(r, 1);
}
static int ttp_is_open; /* that sector is not being handed over */
static int ttp_fits(const own_snap_make_rec *r) {
    assert(ttp_here == &ttp_other && r->sector == TTP_KEY + TTP_FAR);
    return ttp_is_open;
}
static void ttp_make_there(const own_snap_make_rec *r, uint32_t n) {
    assert(n == 1 && r->key == TTP_KEY + TTP_THERE && own_snap_make_at_once);
    own_snap_make_refuse(r->key, "sector");
}

/* The owner has its sector's objects in the list; `is_empty`: it has none. */
static void ttp_list(int is_empty) {
    own_snap_turn_end();
    own_snap_turn.sector = TTP_KEY + TTP_SECTOR;
    own_snap_turn.ids.ids = calloc(TW_OBJECTS + TTP_PLACES, sizeof(*own_snap_turn.ids.ids));
    assert(own_snap_turn.ids.ids);
    for (unsigned i = 0; !is_empty && i < TW_OBJECTS; i++) {
        own_snap_turn.ids.ids[own_snap_turn.ids.nids++] =
                (join_id_rec){ttp_owner.world.runtime[i], tw_portable[i], WORLD_KEY_SAVED, 0};
    }
    for (unsigned i = 0; !is_empty && i < TTP_FAR; i++) {
        own_snap_turn.ids.ids[own_snap_turn.ids.nids++] =
                (join_id_rec){ttp_owner.place_runtime + i, TTP_KEY + i, WORLD_KEY_SAVED, 0};
    }
}
/* The owner reads its sector, `most` objects at once (the first with `is_empty`: none), and cuts the piece after `full`
 * bytes: in how many parts it goes. `makes`: the others have to make the zone. */
static unsigned ttp_read(uint32_t most, uint64_t full, int makes, int is_empty) {
    ttp_go(&ttp_owner);
    ttp_list(is_empty);
    int64_t left = 0;
    do {
        left = own_snap_turn_read(30, most, 1, full);
    } while (left > 0);
    assert(!left);
    if (makes) {
        own_snap_turn.make = calloc(OWN_SNAP_MAKE_MAX, sizeof(*own_snap_turn.make));
        assert(own_snap_turn.make);
        own_snap_turn.make[0].key = TTP_KEY + TTP_NEW;
        own_snap_turn.make[0].sector = TTP_KEY + TTP_SECTOR;
        own_snap_turn.nmake = 1;
    }
    int64_t parts = 0;
    while (!parts) {
        parts = own_snap_turn_ready(1);
    }
    assert(parts > 0 && parts == own_snap_turn_ready(1));
    return (unsigned)parts;
}
/* What the other PC has after the turn, and what both say of it. */
typedef struct {
    ttp_pc world;
    own_snap_turn_had in;
    int64_t apart;
    own_snap_told told;
    char not_taken[sizeof(own_snap_not_taken)];
} ttp_end;
/* The parts go to the other PC, one after the other; `between` (NULL: nothing) happens there after each but the last. */
static void ttp_take(unsigned parts, void (*between)(unsigned part), ttp_end *end) {
    static unsigned char piece[1u << 17];
    end->apart = 0;
    for (unsigned part = 1; part <= parts; part++) {
        ttp_go(&ttp_owner);
        const int64_t size = own_snap_turn_piece(piece, sizeof(piece));
        assert(size > 0 && (own_snap_turn.sector != 0) == (part < parts));
        ttp_go(&ttp_other);
        const int64_t apart = own_snap_turn_set(TTP_KEY + TTP_SECTOR, piece, (size_t)size, 2,
                                                parts > 1 ? part : 0, part < parts);
        assert(apart >= 0);
        end->apart += apart;
        if (between && part < parts) {
            between(part);
        }
    }
    end->world = ttp_other;
    end->in = own_snap_turn_in;
    memset(end->in.took, 0, sizeof(end->in.took)); /* times: never the same twice */
    memcpy(end->not_taken, own_snap_not_taken, sizeof(end->not_taken));
    end->told = *own_snap_told_at(TTP_KEY + TTP_SECTOR);
}
/* The others have of the sector what they had when it became this PC's own: nothing, but for an object that is gone. */
static void ttp_forget(void) {
    const own_snap_ix gone = {0x2fee, 1, 0};
    own_snap_turns_by();
    assert(own_snap_turn_know(TTP_KEY + TTP_SECTOR, (const unsigned char *)&gone, sizeof(gone)) == 0);
}
static void ttp_same(const ttp_end *one, const ttp_end *parts) {
    assert(!memcmp(&one->world, &parts->world, sizeof(one->world)) &&
           !memcmp(&one->in, &parts->in, sizeof(one->in)));
    assert(one->apart == parts->apart && !strcmp(one->not_taken, parts->not_taken));
}
/* After the first part an object leaves the sector by a record of its own, and another one, which the owner had not when it
 * read, comes in. */
static void ttp_cross(unsigned part) {
    if (part == 1) {
        const double hull = 77.0, own = 11.0;
        test_osk_sit(ttp_other.world.object[TW_CARGO], ttp_other.place[TTP_FAR]);
        memcpy(ttp_other.world.object[TW_CARGO] + JOIN_HULL, &hull, 8);
        test_osk_sit(ttp_other.world.object[TW_ODD], ttp_other.place[TTP_ZONE]);
        memcpy(ttp_other.world.object[TW_ODD] + JOIN_HULL, &own, 8);
    }
}

/* This PC looks at the sector in so many portions, each in the step after the last one; `moves` (NULL: nothing) happens after
 * the first. How many objects it has. */
static int64_t ttp_look(uint32_t of, void (*moves)(void)) {
    own_snap_beside_swap();
    ttp_list(0);
    own_snap_beside_swap();
    for (uint32_t part = 0; part < of; part++) {
        assert(!own_snap_look_read(30u + part, part, of));
        if (!part && moves) {
            moves();
        }
    }
    const int64_t n = own_snap_look_end();
    assert(!own_snap_beside.sector && !own_snap_beside.ids.ids);
    return n;
}
static void ttp_hull(void) {
    const double hull = 5.0;
    memcpy(ttp_here->world.object[TW_CARGO] + JOIN_HULL, &hull, 8);
    memcpy(ttp_here->world.object[TW_TURRET] + JOIN_HULL, &hull, 8);
}
/* A turn of another sector is checked between two portions, at once; that one is nowhere here. */
static void ttp_check(void) {
    const uint64_t parts[OWN_SNAP_CHECK_PARTS] = {0};
    assert(own_snap_beside.sector == TTP_KEY + TTP_SECTOR && own_snap_turn_now(0x99, 30, parts) == -1);
    own_snap_answer_end();
}
/* The rest of a sector is read while the frame waits (own_snap_twice_keep): the turn goes on where it was, and what changes in
 * between is found, whatever the portions; what was not kept, or not read yet, is not compared. */
static void test_own_snap_twice(void) {
    static ttp_pc before;
    uint64_t told[3] = {9, 9, 9};
    ttp_build();
    ttp_forget();
    ttp_go(&ttp_owner);
    before = ttp_owner;
    assert(own_snap_twice_keep(30, 9) == -1 && own_snap_twice_compare(told) == -1 && !told[0]);
    for (int moves = 0; moves < 2; moves++) {
        for (uint32_t most = 1; most < 9; most += 3) {
            ttp_list(0);
            const uint32_t all = own_snap_turn.ids.nids;
            assert(own_snap_turn_read(30, 1, 0, 0) == all - 1);
            const uint32_t sums = own_snap_turn.count;
            assert(own_snap_twice_keep(30, UINT32_MAX) == all - 1);
            assert(own_snap_turn.at == 1 && own_snap_turn.count == sums && own_snap_turn.ids.nids == all);
            if (moves) {
                ttp_hull();
            }
            int64_t left = 0;
            do {
                left = own_snap_turn_read(30, most, 0, 0);
            } while (left > 0);
            const int64_t otherwise = own_snap_twice_compare(told);
            assert(!left && told[0] == all - 1 && otherwise == (moves ? 2 : 0) && !told[1] == !moves);
            assert(own_snap_twice_compare(told) == -1 && !own_snap_twice.sums);
            ttp_owner = before;
        }
    }
    /* three of them kept, two read; then none kept: only what waits for the ships was carried out */
    ttp_list(0);
    assert(own_snap_twice_keep(30, 3) == 3 && own_snap_turn_read(30, 2, 0, 0) > 0);
    assert(!own_snap_twice_compare(told) && told[0] == 2);
    assert(own_snap_twice_keep(30, 0) == 0 && own_snap_twice_compare(told) == -1);
    /* another sector is read meanwhile */
    assert(own_snap_twice_keep(30, 3) == 3);
    own_snap_turn.sector++;
    assert(own_snap_twice_compare(told) == -1 && !own_snap_twice.sector);
    own_snap_turn_end();
}
/* A sector is looked at in portions: the same as at once, what is half read beside it goes on, and two PCs whose sectors
 * change in the same way meanwhile find the same. */
static void test_own_snap_look(void) {
    const uint64_t sector = TTP_KEY + TTP_SECTOR;
    uint64_t parts[OWN_SNAP_CHECK_PARTS];
    unsigned char out[8 + (TW_OBJECTS + TTP_PLACES) * sizeof(own_snap_ix)];
    ttp_build();
    ttp_forget();
    ttp_go(&ttp_owner);
    ttp_list(0);
    assert(own_snap_turn_read(30, 2, 0, 0) > 0);
    const uint32_t at = own_snap_turn.at, nids = own_snap_turn.ids.nids;
    own_snap_told *told = own_snap_told_at(sector);
    const int64_t n = ttp_look(1, NULL);
    own_snap_ix *const sums = told->now;
    told->now = NULL;
    assert(n > 0 && sums && told->nnow == n);
    for (uint32_t of = 2; of < 40u; of += 9u) {
        assert(ttp_look(of, of % 2u ? ttp_check : NULL) == n &&
               !memcmp(told->now, sums, (size_t)n * sizeof(*sums)));
    }
    /* the owner tells what it has read; another PC that has the same answers with no sum */
    assert(!own_snap_look_tell(sector, parts) && told->count == n && told->sums != told->now);
    own_snap_ix *const owners = told->now;
    told->now = NULL;
    assert(ttp_look(5, NULL) == n && !own_snap_look_answer(sector, parts) && !told->now);
    assert(own_snap_turn_answer(out, sizeof(out)) == 8);
    told->now = owners;
    told->nnow = (uint32_t)n;
    assert(!own_snap_turn_check(sector, out, 8) && !told->now && told->count == n);
    /* two objects change after the first of three steps, on both; and on one alone: that is found */
    static ttp_pc before;
    before = ttp_owner;
    assert(ttp_look(3, ttp_hull) == n && !own_snap_look_tell(sector, parts));
    free(told->now);
    told->now = NULL;
    ttp_owner = before;
    assert(ttp_look(3, ttp_hull) == n && !own_snap_look_answer(sector, parts) && !own_snap_answer.count);
    ttp_owner = before;
    assert(ttp_look(3, NULL) == n && !own_snap_look_answer(sector, parts) && own_snap_answer.sums);
    own_snap_answer_end();
    ttp_owner = before;
    assert(own_snap_turn.at == at && own_snap_turn.ids.nids == nids);
    /* one that is nowhere: the owner has nothing to tell, and the answer says so */
    assert(own_snap_look_begin(0x99, 1) == -1 && own_snap_look_list(1) == -1 && own_snap_look_read(30, 0, 1) == -1);
    assert(own_snap_look_end() == -1 && own_snap_look_tell(0x99, parts) == -1);
    assert(own_snap_look_answer(0x99, parts) == -1 && own_snap_turn_answer(out, sizeof(out)) == 1);
    free(sums);
    own_snap_turn_end();
}

/* Records of 24 bytes sorted in runs: a pass makes half as many, and what is sorted already stays where it is. */
static void test_own_snap_runs(void) {
    enum {
        MOST = 1000
    };
    static own_snap_ix all[MOST];
    for (uint32_t i = 0; i < MOST; i++) {
        all[i] = (own_snap_ix){(i * 7919u) % 1009u, i, i};
    }
    for (uint32_t run = 1; run <= MOST; run = run * 3u + 4u) {
        for (uint32_t n = 0; n <= MOST; n = n * 2u + 1u) {
            /* After a pass the records stand in the other room, which is no larger than they are. */
            own_snap_ix *sums = malloc((n + 1u) * sizeof(*sums));
            void *spare = NULL;
            assert(sums);
            memcpy(sums, all, n * sizeof(*sums));
            for (uint32_t at = 0; at < n; at += run) {
                qsort(sums + at, n - at < run ? n - at : run, sizeof(*sums), own_snap_ix_cmp);
            }
            void *own = sums;
            int whole = 0, passes = 0;
            while (!whole) {
                whole = own_snap_runs_merge(&own, &spare, n);
                passes++;
            }
            sums = own;
            assert(whole == 1 && passes <= 11);
            for (uint32_t i = 0; i < n; i++) {
                assert((!i || sums[i - 1].key < sums[i].key) &&
                       sums[i].key == (sums[i].hash * 7919u) % 1009u);
            }
            free(spare);
            free(sums);
        }
    }
}

static void ttp_hull_set(ttp_pc *pc, unsigned object, double hull) {
    memcpy(pc->world.object[object] + JOIN_HULL, &hull, 8);
}
static double ttp_hull_of(const ttp_pc *pc, unsigned object) {
    double hull = 0.0;
    memcpy(&hull, pc->world.object[object] + JOIN_HULL, 8);
    return hull;
}
/* The sum the owner says the others have of an object. */
static uint64_t ttp_sum(unsigned object) {
    const own_snap_told *told = own_snap_told_at(TTP_KEY + TTP_SECTOR);
    const own_snap_ix *own = own_snap_sum_of(told->sums, told->count, tw_portable[object]);
    assert(own);
    return own->hash;
}
/* The owner tells its turret by itself (quick.h), as it is now, and the other PC takes that in. Two more are asked for: one is
 * nowhere, one in another sector. Neither PC loses anything of the turn that is under way. */
static void ttp_quick(void) {
    static unsigned char piece[1u << 16];
    const uint64_t keys[3] = {0x2ffeu, tw_portable[TW_TURRET], TTP_KEY + TTP_FAR};
    uint32_t left = 9;
    ttp_go(&ttp_owner);
    const uint64_t sector = own_snap_turn.sector, parts = own_snap_turn.nparts, sent = own_snap_turn.sent;
    const int64_t size =
            own_snap_quick_read(TTP_KEY + TTP_SECTOR, keys, 3, 31, piece, sizeof(piece), &left);
    assert(size > 0 && left == 2);
    assert(own_snap_turn.sector == sector && own_snap_turn.nparts == parts && own_snap_turn.sent == sent);
    assert(own_snap_quick_read(TTP_KEY + TTP_SECTOR, keys, 1, 31, piece, sizeof(piece), &left) == -1 && left == 1);
    assert(own_snap_quick_read(TTP_KEY + TTP_SECTOR, keys, 3, 31, piece, (size_t)size - 1u, &left) == -1);
    assert(own_snap_quick_read(TTP_KEY + TTP_SECTOR, keys, 3, 31, piece, sizeof(piece), &left) == size);
    ttp_go(&ttp_other);
    const own_snap_turn_had in = own_snap_turn_in;
    static ttp_pc before;
    before = ttp_other;
    for (int64_t cut = 0; cut < size; cut += 7) {
        assert(own_snap_quick_put(TTP_KEY + TTP_SECTOR, piece, (size_t)cut, 2) == -1);
    }
    own_snap_refused[0] = 0;
    assert(!memcmp(&before, &ttp_other, sizeof(before)));
    assert(own_snap_quick_put(TTP_KEY + TTP_SECTOR, piece, (size_t)size, 2) == 0);
    assert(!memcmp(&in, &own_snap_turn_in, sizeof(in)));
    for (unsigned i = 0; i < TW_OBJECTS; i++) { /* the others are as they were */
        assert(i == TW_TURRET || !memcmp(before.world.object[i], ttp_other.world.object[i], sizeof(before.world.object[i])));
    }
    assert(ttp_hull_of(&ttp_other, TW_TURRET) == ttp_hull_of(&ttp_owner, TW_TURRET));
    if (!own_snap_newer[2].is_open) { /* where the turret is gone the piece lacks it, and the log can name it */
        memset(world_identities, 0, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY);
        world_identity_count = 0;
        for (unsigned i = 0; i < TW_OBJECTS; i++) {
            assert(i == TW_TURRET || world_identity_record(ttp_other.world.runtime[i], tw_portable[i]));
        }
        for (unsigned i = 0; i < TTP_PLACES; i++) { /* without its sector no piece is taken at all */
            uint64_t runtime = 0;
            memcpy(&runtime, ttp_other.place[i] + 8, 8);
            assert(!runtime || world_identity_record(runtime, TTP_KEY + i));
        }
        /* one: the turret is absent, and nothing else of the piece stayed out (no field by name) */
        assert(own_snap_quick_put(TTP_KEY + TTP_SECTOR, piece, (size_t)size, 2) == 1);
        assert(own_snap_named_nlacks == 1 && own_snap_named_lacks[0] == tw_portable[TW_TURRET]);
        assert(!own_snap_named_over && !own_snap_dr.lost);
        ttp_go(&ttp_other);
    }
}
static void ttp_quick_between(unsigned part) {
    if (part == 1) {
        ttp_hull_set(&ttp_owner, TW_TURRET, 1234.0);
        ttp_quick();
    }
}
static void test_own_snap_quick(void) {
    static ttp_end end;
    /* Behind a turn: what it told of the turret counts no longer, and the next turn tells the turret again, though nothing
     * happened to it since; the cargo, which changed as well, waited for that turn. */
    ttp_build();
    ttp_forget();
    assert(ttp_read(UINT32_MAX, 0, 1, 0) == 1);
    ttp_take(1, NULL, &end);
    const uint64_t turret = ttp_sum(TW_TURRET), cargo = ttp_sum(TW_CARGO);
    const double was = ttp_hull_of(&ttp_other, TW_CARGO);
    ttp_quick(); /* it is as it was told: nothing is unsure */
    assert(ttp_sum(TW_TURRET) == turret);
    ttp_hull_set(&ttp_owner, TW_TURRET, 1234.0);
    ttp_hull_set(&ttp_owner, TW_CARGO, 55.0);
    ttp_quick();
    const uint64_t unsure = ttp_sum(TW_TURRET);
    assert(unsure != turret && ttp_sum(TW_CARGO) == cargo && ttp_hull_of(&ttp_other, TW_CARGO) == was);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1 && own_snap_turn.nchanged == 2);
    ttp_take(1, NULL, &end);
    assert(ttp_sum(TW_TURRET) != turret && ttp_sum(TW_TURRET) != unsure && ttp_sum(TW_CARGO) != cargo);
    assert(ttp_hull_of(&ttp_other, TW_CARGO) == 55.0 && ttp_hull_of(&ttp_other, TW_TURRET) == 1234.0);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1 && !own_snap_turn.nchanged);
    ttp_take(1, NULL, &end);

    /* In the middle of a turn in parts: its later parts were read before, and leave the turret as it is now. The next turn
     * tells it again. */
    ttp_build();
    ttp_forget();
    const unsigned parts = ttp_read(1, 1, 1, 0);
    assert(parts > 2);
    ttp_take(parts, ttp_quick_between, &end);
    assert(ttp_hull_of(&ttp_other, TW_TURRET) == 1234.0 && end.in.left_out == 1 && !end.apart);
    assert(ttp_sum(TW_TURRET) != turret && !own_snap_newer[2].is_open && !own_snap_newer[2].n);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1 && own_snap_turn.nchanged == 1);
    ttp_take(1, NULL, &end);
    assert(ttp_hull_of(&ttp_other, TW_TURRET) == 1234.0);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1 && !own_snap_turn.nchanged);
    ttp_take(1, NULL, &end);

    /* A ship in a zone X4 made since the last turn is left out until the others have that zone. */
    const uint64_t zone = CREATED_BIT | 0x77u, ship = tw_portable[TW_SHIP];
    static unsigned char piece[1u << 16];
    uint32_t left = 0;
    ttp_build();
    ttp_forget();
    ttp_go(&ttp_owner);
    memset(world_identities, 0, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY);
    world_identity_count = 0;
    for (unsigned i = 0; i < TW_OBJECTS; i++) {
        assert(world_identity_record(ttp_owner.world.runtime[i], tw_portable[i]));
    }
    for (unsigned i = 0; i < TTP_PLACES; i++) {
        assert(world_identity_record(ttp_owner.place_runtime + i, i == TTP_NEW ? zone : TTP_KEY + i));
    }
    assert(own_snap_quick_read(TTP_KEY + TTP_SECTOR, &ship, 1, 31, piece, sizeof(piece), &left) == -1 && left == 1);
    const own_snap_ix has_zone = {zone, 1, 0};
    assert(own_snap_turn_know(TTP_KEY + TTP_SECTOR, (const unsigned char *)&has_zone, sizeof(has_zone)) == 0);
    assert(own_snap_quick_read(TTP_KEY + TTP_SECTOR, &ship, 1, 31, piece, sizeof(piece), &left) > 0 && !left);
}

/* The ship is steered by a player's hand, and its solver stands at `mark`. */
static void ttp_fly(ttp_pc *pc, unsigned char *controller, unsigned char mark) {
    const uintptr_t kind = (uintptr_t)X4P(PSLOT_VTABLE);
    unsigned char *const agent = test_osb_agent;
    memset(controller, 0, sizeof(tpcsv_ctl[0]));
    memcpy(controller, &kind, 8);
    memcpy(controller + 0x40, &agent, 8);
    controller[JOIN_PCSV_AT + 0x10] = mark;
    memcpy(pc->world.object[TW_SHIP] + JOIN_CONTROLLER, &controller, 8);
}
/* THE FAULT: the solver of a ship a player flies was told with a piece and with a turn, some steps old, and the other PC went on
 * from that; its owner did not. Neither tells it now, and to neither PC is the ship otherwise because of it. */
static void test_own_snap_flown(void) {
    static unsigned char piece[1u << 18];
    static ttp_end end;
    const uint64_t ship = tw_portable[TW_SHIP];
    const unsigned char *const own = tpcsv_ctl[0] + JOIN_PCSV_AT + 0x10, *const other = tpcsv_ctl[1] + JOIN_PCSV_AT + 0x10;
    uint32_t left = 0;
    ttp_build();
    ttp_forget();
    assert(ttp_read(UINT32_MAX, 0, 1, 0) == 1);
    ttp_take(1, NULL, &end);
    ttp_fly(&ttp_owner, tpcsv_ctl[0], 7);
    ttp_fly(&ttp_other, tpcsv_ctl[1], 9);
    ttp_go(&ttp_owner);
    const int64_t size = own_snap_quick_read(TTP_KEY + TTP_SECTOR, &ship, 1, 31, piece, sizeof(piece), &left);
    assert(size > 0 && size < (int64_t)JOIN_SOLVER_BYTES && !left);
    ttp_go(&ttp_other);
    assert(own_snap_quick_put(TTP_KEY + TTP_SECTOR, piece, (size_t)size, 2) >= 0 && *own == 7 && *other == 9);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1);
    ttp_take(1, NULL, &end);
    assert(*own == 7 && *other == 9);
    const uint64_t sum = ttp_sum(TW_SHIP);
    ttp_fly(&ttp_owner, tpcsv_ctl[0], 8);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1 && !own_snap_turn.nchanged);
    ttp_take(1, NULL, &end);
    assert(ttp_sum(TW_SHIP) == sum && *other == 9);
    /* a look that asks what they have still finds it */
    join_tables t;
    join_id_rec id = {ttp_owner.world.runtime[TW_SHIP], ship, WORLD_KEY_SAVED, 0};
    memset(&t, 0, sizeof(t));
    ttp_go(&ttp_owner);
    t.ids = malloc(sizeof(id));
    assert(t.ids);
    memcpy(t.ids, &id, sizeof(id));
    t.nids = 1;
    assert(own_snap_turn_capture(&t, 30) && t.npcsv == 1 && t.pcsv[0].data[0x10] == 8);
    own_snap_flown_out(&t);
    assert(!t.npcsv);
    join_tables_free(&t);
}

/* THE FAULT: all that was left behind 22 parts went as one, and one that did not fit into the room was lost with no word about
 * it. The first parts are as large as the switch says, the next ones more, none much more than OWN_SNAP_TURN_PART_MOST. */
static void test_own_snap_sizes(void) {
    static const struct {
        uint32_t before;
        uint64_t full, size;
    } all[] = {{0, 128u << 10, 128u << 10}, {21, 128u << 10, 128u << 10}, {22, 128u << 10, 1u << 20},
               {43, 128u << 10, 1u << 20},  {44, 128u << 10, 4u << 20},   {239, 128u << 10, 4u << 20},
               {0, 1u << 20, 1u << 20},     {22, 1u << 20, 4u << 20},     {44, 1u << 20, 4u << 20}};
    uint64_t bytes = 0;
    for (size_t i = 0; i < sizeof(all) / sizeof(all[0]); i++) {
        assert(own_snap_turn_size(all[i].before, all[i].full) == all[i].size);
    }
    for (uint32_t before = 0; before < OWN_SNAP_TURN_PARTS; before++) {
        bytes += own_snap_turn_size(before, 128u << 10);
    }
    assert(bytes > 7000u * sizeof(join_solver_rec)); /* so many ships fit */
    /* a slice of ships with all they have is no more than a part may have at most */
    assert(OWN_SNAP_TURN_SLICE * sizeof(join_solver_rec) < OWN_SNAP_TURN_PART_MOST);
    assert(own_snap_turn_part_most == OWN_SNAP_TURN_PART_MOST && own_snap_turn_slice == OWN_SNAP_TURN_SLICE);
}
/* The log names the sector that could not be read, and why; at the session's arm nothing is left of it. */
static void test_own_snap_unread(void) {
    static unsigned char piece[16];
    char words[400], wanted[80];
    ttp_build();
    ttp_forget();
    own_snap_lost_why("turns_lost", words, sizeof(words));
    assert(!strstr(words, "unread="));
    assert(ttp_read(UINT32_MAX, 0, 1, 0) == 1 && own_snap_turn_piece(piece, sizeof(piece)) == -1);
    own_snap_lost_why("turns_lost", words, sizeof(words));
    snprintf(wanted, sizeof(wanted), " unread=%x:room:%llu/16", TTP_KEY + TTP_SECTOR,
             (unsigned long long)own_snap_unread.number);
    assert(own_snap_unread.number > sizeof(piece) && strstr(words, wanted));
    assert(own_snap_turn_begin(0x99, 1) == -1);
    own_snap_lost_why("turns_lost", words, sizeof(words));
    assert(strstr(words, " unread=99:begin:0/0"));
    own_snap_turns_by();
    assert(!own_snap_unread.stage);
}

/* A thing that holds still at its owner drifts here (own_snap/rests_of.h). Told in the zone where it hangs here, it holds still
 * here, too, in whatever part of the turn it comes. THE FAULT (READING, never played): only the first part has the zones, and a
 * later one that was asked for them had none, so a rock that was being picked up drifted on. Told inside of the ship, as a cube
 * that its ship had not thrown out yet, it drifts on. */
static unsigned ttp_rested, ttp_rested_first, ttp_inside;
static int ttp_rest(unsigned char *object, uint64_t key, uint32_t kind, const float *place) {
    assert(object == ttp_other.world.object[TW_ODD] && key == tw_portable[TW_ODD] && place &&
           kind == X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE);
    tw_controller(ttp_other.world.controller[3], kind, 9.0f);
    ttp_rested++;
    return 1;
}
static void ttp_rest_did(int32_t what) {
    ttp_inside += what == OWN_SNAP_REST_INSIDE;
}
static void ttp_rest_between(unsigned part) {
    ttp_rested_first += part == 1 ? ttp_rested + ttp_inside : 0;
}
static void test_own_snap_rest_parts(void) {
    void **const answers[2] = {(void **)(X4P(X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE) + 0x30),
                               (void **)(X4P(X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE) + 0x30)};
    void *const answered[2] = {*answers[0], *answers[1]};
    static ttp_end end;
    *answers[0] = X4P(JOIN_POSE_GETTER_10);
    *answers[1] = X4P(JOIN_POSE_GETTER_LINEARD);
    own_snap_glide_make = ttp_rest;
    own_snap_glide_did = ttp_rest_did;
    own_snap_rest_inside_want = 1;
    for (unsigned i = 0; i < 4; i++) {
        const int is_aboard = i % 2 != 0, in_parts = i >= 2;
        ttp_build();
        unsigned char *const its = ttp_owner.world.object[TW_ODD], *const own = ttp_other.world.object[TW_ODD];
        tw_controller(ttp_owner.world.controller[3], X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE, 3.0f);
        tw_controller(ttp_other.world.controller[3], X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE, 5.0f);
        test_osk_sit(its, is_aboard ? ttp_owner.world.object[TW_SHIP] : ttp_owner.place[TTP_ZONE]);
        test_osk_sit(own, ttp_other.place[TTP_ZONE]);
        ttp_forget();
        ttp_rested = ttp_rested_first = ttp_inside = 0;
        const unsigned parts = ttp_read(in_parts ? 1 : UINT32_MAX, in_parts ? 1 : 1u << 20, 1, 0);
        ttp_take(parts, ttp_rest_between, &end);
        printf("a resting thing in a turn of %u: still %u inside %u\n", parts, ttp_rested, ttp_inside);
        assert(in_parts ? parts > 2 : parts == 1);
        assert(!ttp_rested_first); /* it came behind the first part */
        assert(ttp_rested == (unsigned)!is_aboard && ttp_inside == (unsigned)is_aboard);
        assert(own_snap_moved_by(own) == (is_aboard ? X4_RVA_LINEAR_DECELERATION_CONTROLLER_VTABLE
                                                    : X4_RVA_STATIC_MOVEMENT_CONTROLLER_VTABLE));
        assert(is_aboard == (end.apart != 0) && !own_snap_rest_now && !own_snap_rest_kept[2].sector);
    }
    *answers[0] = answered[0];
    *answers[1] = answered[1];
    own_snap_glide_make = own_snap_glide_by_x4;
    own_snap_glide_did = x4sown_glides_did;
    own_snap_rest_inside_want = -1;
}

#include "session/own_snap/tests/test_words_of.h"
static void test_own_snap_parts(void) {
    world_identity_entry *prior = world_identities;
    const LONG64 prior_count = world_identity_count;
    const LONG prior_sealed = world_identity_sealed;
    join_find_fn prior_find = join_world_find;
    void *prior_map = join_world_map;
    const unsigned classes = world_class_count;
    uint32_t (*type)(uint32_t) = join_evqt_type;
    const int zones_on = own_snap_zones_on;
    test_own_snap_runs();
    test_own_snap_words();
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_sealed = 0;
    join_world_find = ttp_find;
    static const struct {
        unsigned vtable, traits;
    } kinds[5] = {{0x4300, 3},
                  {0x4400, 2},
                  {0x4500, 1},
                  {0x4600, 0x80000000u},
                  {0x4700, 7}}; /* as test_join_world */
    for (unsigned i = 0; i < 5; i++) {
        world_classes[world_class_count++] =
                (world_class_cache){(uintptr_t)X4P(kinds[i].vtable), kinds[i].traits};
        test_osw_kind((uintptr_t)X4P(kinds[i].vtable), 0);
    }
    test_osw_kind(0x1030, 1);
    test_osw_kind(0x1040, 0);
    test_osw_kind(0x1070, 0);
    own_snap_zone_class = own_snap_drive_class = ttp_class;
    own_snap_zone_move = ttp_move;
    own_snap_dock_other = test_osk_other;
    own_snap_dock_leave = test_osk_leave;
    own_snap_dock_enter = test_osk_enter;
    own_snap_turn_makes = ttp_make;
    own_snap_zones_on = 1;
    join_evqt_type = test_osd_type;

    /* The first turn: a zone to make, a ship that goes into it, one that let go of a dock, and all that has a state. */
    static ttp_end one, parted;
    ttp_build();
    const ttp_pc start = ttp_other;
    ttp_forget();
    assert(ttp_read(UINT32_MAX, 0, 1, 0) == 1);
    ttp_take(1, NULL, &one);
    assert(ttp_makes == 1 && one.in.make == 1 && one.in.made == 1 && one.in.gone == 1 && one.in.out == 1);
    assert(!own_snap_make_at_once);
    assert(test_osk_up(ttp_other.world.object[TW_SHIP]) == ttp_other.place[TTP_NEW] &&
           test_osk_up(ttp_other.world.object[TW_FULL]) == ttp_other.place[TTP_ZONE] && ttp_moves == 1);
    assert(!memcmp(ttp_other.world.group[0] + JOIN_SHIELD_CHANGED,
                   ttp_owner.world.group[0] + JOIN_SHIELD_CHANGED, 8));
    assert(memcmp(&one.world, &start, sizeof(start)) && one.told.count == 6 && !one.apart);
    const own_snap_ix *sums = one.told.sums;
    own_snap_ix kept[6];
    memcpy(kept, sums, sizeof(kept));
    /* read at once: one part, however little one may have; an object at a time: each of the six that have a state is one */
    static const struct {
        uint32_t most;
        uint64_t full;
        unsigned parts;
    } cuts[5] = {{UINT32_MAX, 1, 1}, {1, 1u << 20, 1}, {1, 1, 6}, {2, 1, 3}, {4, 1, 2}};
    for (unsigned i = 0; i < 5; i++) {
        ttp_build();
        ttp_forget();
        ttp_makes = ttp_moves = 0;
        const unsigned parts = ttp_read(cuts[i].most, cuts[i].full, 1, 0);
        printf("turn in parts: %u\n", parts);
        assert(parts == cuts[i].parts && own_snap_told_at(TTP_KEY + TTP_SECTOR)->count == 1);
        ttp_take(parts, NULL, &parted);
        ttp_same(&one, &parted);
        assert(ttp_makes == 1 && ttp_moves == 1 && own_snap_cr.nrefs == 1);
        assert(parted.told.count == 6 && !memcmp(parted.told.sums, kept, sizeof(kept)));
    }
    /* Read at once, with more ships than a part may have: it goes in slices, each a part, and all of it comes the same. Without
     * a size for the parts it stays one. */
    test_own_snap_sizes();
    own_snap_turn_part_most = 0; /* the ships of this small world have no solver to weigh */
    for (unsigned i = 0; i < 4; i++) {
        ttp_build();
        ttp_forget();
        ttp_makes = ttp_moves = 0;
        own_snap_turn_slice = i < 3 ? i + 1u : 1u;
        const unsigned parts = ttp_read(UINT32_MAX, i < 3, 1, 0);
        printf("turn in slices: %u\n", parts);
        assert(parts == (i < 3 ? 6u / (i + 1u) : 1u));
        ttp_take(parts, NULL, &parted);
        ttp_same(&one, &parted);
        assert(ttp_makes == 1 && ttp_moves == 1 && own_snap_cr.nrefs == 1);
        assert(parted.told.count == 6 && !memcmp(parted.told.sums, kept, sizeof(kept)));
    }
    own_snap_turn_part_most = OWN_SNAP_TURN_PART_MOST;
    own_snap_turn_slice = OWN_SNAP_TURN_SLICE;

    /* The next turn of that sector: two objects changed, no zone did. The zone's reference goes back with the first part. */
    const double hull = 480.0;
    memcpy(ttp_owner.world.object[TW_TURRET] + JOIN_HULL, &hull, 8);
    memcpy(ttp_owner.world.object[TW_CARGO] + JOIN_HULL, &hull, 8);
    static ttp_pc before[2];
    before[0] = ttp_owner;
    before[1] = ttp_other;
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1);
    ttp_take(1, NULL, &one);
    assert(!memcmp(ttp_other.world.object[TW_TURRET] + JOIN_HULL, &hull, 8) && !own_snap_cr.nrefs &&
           !one.in.gone);
    ttp_owner = before[0];
    ttp_other = before[1];
    ttp_forget();
    assert(own_snap_turn_know(TTP_KEY + TTP_SECTOR, (const unsigned char *)kept, sizeof(kept)) >= 0);
    own_snap_cr.nrefs = 1;
    const unsigned two = ttp_read(1, 1, 0, 0);
    printf("turn in parts: %u\n", two);
    ttp_take(two, NULL, &parted);
    ttp_same(&one, &parted);
    assert(!own_snap_cr.nrefs && two == 2);

    /* Nothing changed, and a sector with nothing in it: one part, whatever a part may have. */
    before[1] = ttp_other;
    assert(ttp_read(1, 1, 0, 0) == 1);
    ttp_take(1, NULL, &one);
    assert(!memcmp(&before[1], &one.world, sizeof(one.world)) && !one.in.gone);
    assert(ttp_read(1, 1, 0, 1) == 1 &&
           own_snap_turn.ngone == 0); /* all of it is still here: it left, nothing is gone */
    ttp_take(1, NULL, &one);
    assert(!memcmp(&before[1], &one.world, sizeof(one.world)) && !one.told.count);

    /* A crossing out and one in between two parts: the parts behind it leave both alone, and all others are as told. */
    ttp_build();
    ttp_forget();
    const unsigned crossed = ttp_read(1, 1, 1, 0);
    ttp_take(crossed, ttp_cross, &one);
    const double gone_hull = 77.0, come_hull = 11.0, own_hull = 3100.0;
    assert(one.in.left_out == 1 && !one.apart);
    assert(!memcmp(ttp_other.world.object[TW_CARGO] + JOIN_HULL, &gone_hull, 8) &&
           test_osk_up(ttp_other.world.object[TW_CARGO]) == ttp_other.place[TTP_FAR]);
    assert(!memcmp(ttp_other.world.object[TW_ODD] + JOIN_HULL, &come_hull, 8) &&
           !memcmp(ttp_other.world.object[TW_SHIP] + JOIN_HULL, &own_hull, 8));

    /* A part that is cut short changes nothing; a turn that stops in the middle leaves its owner's sums as they were, and
     * the next one of that sector begins anew. */
    ttp_build();
    ttp_forget();
    assert(ttp_read(1, 1, 1, 0) == cuts[2].parts);
    static unsigned char piece[1u << 17];
    const int64_t size = own_snap_turn_piece(piece, sizeof(piece));
    ttp_go(&ttp_other);
    for (int64_t cut = 0; cut < size; cut++) {
        assert(own_snap_turn_set(TTP_KEY + TTP_SECTOR, piece, (size_t)cut, 2, 1, 1) == -1);
    }
    own_snap_refused[0] = 0;
    assert(own_snap_turn_set(TTP_KEY + TTP_SECTOR, piece, (size_t)size, 2, 1, 1) == 0);
    assert(own_snap_told_at(TTP_KEY + TTP_SECTOR)->count == 1);
    own_snap_turn_makes = own_snap_make;
    ttp_makes = 0;
    const unsigned again = ttp_read(1, 1, 0, 0);
    ttp_take(again, NULL, &one);
    assert(one.told.count == 6 && !memcmp(one.told.sums, kept, sizeof(kept)) && !one.in.make &&
           !one.in.moved && !ttp_makes);

    /* The zones its ships' ways name in another sector of the owner's go with the first part, once, however many parts there
     * are: they are made with the others, and are none its own sector's turn told. X4 may not make one: nothing of this sector
     * is missing then. While that other sector is handed over none is made. Behind that turn the ways name it still, and it is
     * here. */
    own_snap_turn_names = ttp_names;
    own_snap_brings_fits = ttp_fits;
    for (unsigned i = 0; i < 4; i++) {
        ttp_build();
        ttp_forget();
        ttp_makes = ttp_named = 0;
        ttp_is_made = i < 2;
        ttp_is_open = i < 3;
        own_snap_turn_makes = ttp_is_open ? ttp_make_both : ttp_make;
        const unsigned brings = ttp_read(i ? 1 : UINT32_MAX, i, 1, 0);
        ttp_take(brings, NULL, &one);
        assert(brings == (i ? 6u : 1u) && ttp_named == brings && ttp_makes == 1);
        assert(one.in.make == 1u + (unsigned)ttp_is_open && one.in.brings == 1 && one.in.brought == (i < 2) && !one.apart);
        assert(!own_snap_named_nlacks && one.told.nmade == 2 && one.told.count == 6);
    }
    own_snap_turn_makes = ttp_make_there;
    ttp_is_open = 1;
    ttp_place(&ttp_other, TTP_THERE, ttp_other.place[TTP_FAR]);
    memcpy(ttp_owner.world.object[TW_CARGO] + JOIN_HULL, &gone_hull, 8);
    assert(ttp_read(UINT32_MAX, 1u << 20, 0, 0) == 1 && !own_snap_turn.brings);
    ttp_take(1, NULL, &one);
    assert(one.in.make == 1 && one.in.brings == 1 && !one.in.brought && !one.apart);
    assert(!one.in.made && !one.in.make_there && one.in.unmade == 1 && one.in.unmade_key == TTP_KEY + TTP_THERE &&
           !strcmp(one.in.unmade_why, "sector"));
    own_snap_turn_names = own_snap_brings_tell;
    own_snap_brings_fits = own_snap_is_welcome;

    own_snap_turn_makes = ttp_make;
    test_own_snap_rest_parts();
    test_own_snap_quick();
    test_own_snap_flown();
    test_own_snap_unread();
    own_snap_turn_makes = own_snap_make;

    test_own_snap_twice();
    test_own_snap_look();
    own_snap_quick_by();
    own_snap_turns_by();
    memset(&own_snap_turn_in, 0, sizeof(own_snap_turn_in));
    memset(own_snap_turn_kept, 0, sizeof(own_snap_turn_kept));
    memset(&own_snap_zn, 0, sizeof(own_snap_zn));
    memset(&own_snap_cr.row, 0, sizeof(own_snap_cr.row));
    own_snap_cr.nrefs = 0;
    own_snap_zones_on = zones_on;
    own_snap_zone_class = own_snap_drive_class = own_snap_is_class;
    own_snap_zone_move = own_snap_move_into;
    own_snap_dock_other = own_snap_dock_taken;
    own_snap_dock_leave = own_snap_dock_let_go;
    own_snap_dock_enter = own_snap_dock_put_in;
    join_evqt_type = type;
    world_class_count = classes;
    join_world_find = prior_find;
    join_world_map = prior_map;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    puts("own snap: a sector's turn in parts: the world after 2, 3 and 6 parts is the world after one, with a zone to make, a ship "
         "out of a dock and what is gone; nothing changed, nothing there, crossings between two parts, a part cut short PASS");
}
