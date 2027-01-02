#ifndef OWN_SNAP_TOWS_OF_H
#define OWN_SNAP_TOWS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What a ship of an owned sector tows, and how long a wreck and what floats there stay ----
 * A tow is a connection between the ship and the thing, and a movement controller of the thing that keeps it a rope's length
 * behind the ship. Scripts begin and end it, at the owner alone, and no section has either. MEASURED in q71-first: the salvager
 * 447a8 crossed a gate with a wreck in tow of which only its owner knew; on the other PC its pilot found that it towed
 * nothing and called its order off, and the worlds parted (5,040).
 * So who tows what goes in a record of its own among those of the engines (drives_of.h), for each ship with a gun that
 * tows, with nothing in it too, for a ship whose gun was shot tows nothing any more: with a turn that closes the sector or
 * takes it together for a save, and with a ship that crosses. It is taken in before the state, for that has the pose of a
 * thing that drifts and none of one that is towed: where that is comes from its ship (determinism/flight/solver_init/
 * tow_state.h). X4's own two functions begin and end the tow here, with a word of its own for their draws and with runtime
 * numbers of this PC's own. Of what they raise nobody hears here: its owner's has heard it.
 * When a tow begins, X4 forgets when the wreck was to go, and when it ends it sets that anew. So a wreck has a record,
 * too: when it goes, why and by whom, and when X4 looks next whether it may. And so has all else that is to go: a
 * crate, or what a drill broke off a rock. Another PC makes it with the sector's turn only, so X4 would let it go later
 * there. A ship that lives has one, too, when its end is due: a drone some seconds before it is put away. Not one with
 * a gun that tows.
 * WHAT X4 SETS HERE when it ends a tow for us is this PC's own word, and is taken back at once (own_snap_tow_ends):
 * what the owner has set comes with that record, and where none comes there is none. MEASURED in join70-friend (0570):
 * in a sector that was everybody's an end waited for the wreck e11d3 on player 2's PC alone, from the first row to the
 * last, due 1,800 s after about 2,548, the step in which that PC took in the turn that changed a tow. own_snap_tows_sum
 * was alike all that time, so the wreck has no record on either PC (READING: a state above OWN_SNAP_TOW_WRECK).
 * When a ship with a tow crosses, X4 lets the thing follow within the same call. So the ship's state has the thing in it,
 * too (own_snap_ship_tables), and its crossing is held back nowhere (perf/sector_owner/tows). MEASURED in s76-long: held back
 * and told by itself it came 21 steps behind its ship, and a gun on this side lets go of what is on the other one. The old
 * scripts of the pilot end before that, and what they do to the rope counts on no PC.
 * A ROCK A SHIP HAS TAKEN HOLD OF hangs below it, on a connection of its own, and a script does that, too: a miner's or
 * its drone's, at the owner alone. On the other PCs the same rock lay in space still, and the ship had an object less.
 * MEASURED (row 197, open-0565-battle): two drones of one miner were told so at each look at b8469 (objects=6 and 5). All
 * eight looks were unlike, and it opened so. The rocks were gone with their drones at the owner, and lay there on the other
 * PC 1,500 steps later. In 8,557 a pilot of that miner went on 12 steps earlier there; that the rocks made it so is
 * INFERENCE. So a rock that hangs below a ship has a record, with the ship in the place of what is towed, and X4's own
 * function hangs it there (own_snap_hold_does). `sown_eq_*` hears of it, for it is in own_snap_tows_sum. What is on its way
 * to the ship only is rests_of.h's.
 * A CRATE A CARGO DRONE HAS TAKEN IN hangs below it by that same function of X4's, and nothing told it. MEASURED (row 572,
 * crates572-0595w20, both logs and both saves): three drones of a sector had a crate each at their owner, and on the other PC
 * the crates lay in space. Nineteen looks from 4,167 to 5,016 found the three crates on one PC alone, and the three drones
 * otherwise, however often they were put, for each had five objects at its owner and four there. The sector opened so in
 * 5,046, one of the drones lay 8.4 m aside on the two PCs, and the game parted in that step. So a crate goes as a rock does:
 * with a record of its own, and X4's function hangs it there. `sown_xd_held` counts them (perf/sector_owner/with_a_drone.rs).
 * X4MP_CRATE_HOLDS=0, the same on every PC: as before, for the red game.
 * A SHIP WHOSE LOAD ANOTHER ONE TOOK KEPT ITS OLD ROPE HERE. Its owner's scripts ended the rope, and the second ship left
 * with the load before the first had a record of its own. X4 begins a rope beside the old one, and only the load's mover says
 * whose it is, so nothing here saw the old one any more. X4 itself does not ask the mover: when a ship changes its sector it
 * sends the thing on its FIRST rope after it (READING, 0x7ccdf0). MEASURED (row 646, a round of 0.29.9.5, both logs): dd6ef had
 * dd73a in tow, a7ead crossed with dd73a in 86,527, and in 92,637 dd6ef crossed with b9bc9; on the other PC that load stayed
 * behind, and four looks were unlike. That X4 had the old rope first there is INFERENCE. An old load that lies in a sector of
 * everybody's would be moved on one PC alone.
 * So a second ship's rope ends the first one's, as its owner's script did. And old ropes are cut before a ship's record counts
 * (X4's own cut, which touches neither the thing nor the guns). Where the record is taken in it says what the ship tows, and
 * every rope that does not move what is on it is old. Its owner, which can have some out of a save another PC made, cuts when it
 * writes the record, and only what is old for certain: another ship's rope moves that thing, or the ship tows something else. Who
 * can say that X4 never gives a load another mover for a moment (LEAD's question)? A good rope cut there would be gone for all.
 * `sown_tow_old` counts all of them (perf/sector_owner/tows.rs). X4MP_TOW_OLD=0, the same on every PC: as before, for the red game.
 * Not covered: the ropes between other things; what else a ship may take hold of, a wreck or what was laid out; a rock or a
 * crate that hangs below a ship here and not at its owner (own_snap_holds_left counts those that have an end at their owner,
 * goal 0).
 * Included by drives_of.h. */

/* In the place of an engine's record (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    uint64_t thing;        /* a ship: what it tows, 0: nothing */
    double ends, looks;    /* what goes: when, and when X4 looks whether it may; -1: nothing waits */
    uint64_t by, nothing;  /* who makes it go; 0: nobody */
    uint32_t why, mark;    /* X4's reason why it goes; OWN_SNAP_TOW_MARK: no other record has that there */
    uint32_t goes, nothing_more; /* it is a wreck, or X4 has set when it goes */
} own_snap_tow_rec;
#define OWN_SNAP_TOW_MARK 4u
_Static_assert(sizeof(own_snap_tow_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_tow_rec, mark) == offsetof(own_snap_drive_rec, on),
               "own_snap_tow_rec: the same place in a piece, and known by its mark");
#define OWN_SNAP_TOW_STATE 0x68u /* in an object: 0 it lives, */
#define OWN_SNAP_TOW_WRECK 1u    /* it is a wreck */
/* A component's connections are lists, one for each kind; in a node of one: the other end, and in that whose it is. */
#define OWN_SNAP_TOW_KIND 0x12u
#define OWN_SNAP_TOW_LIST 0x18u
#define OWN_SNAP_TOW_OTHER 0x20u
#define OWN_SNAP_TOW_WHOSE 0x18u
#define OWN_SNAP_TOW_END_AT 0x10u /* where in a node the own end of it begins */
/* x4sown_tow_old: a second ship's rope ended the first one's; an old rope was cut; X4 did not cut it; the owner left one that
 * moves nothing, for it may be a good one */
#define OWN_SNAP_TOW_OLD_ENDED 0
#define OWN_SNAP_TOW_OLD_CUT 1
#define OWN_SNAP_TOW_OLD_STAYS 2
#define OWN_SNAP_TOW_OLD_LEFT 3
#define OWN_SNAP_TOW_NODES 16u /* looked at */
/* A component's children are lists, too: from the place +8 to +0x10, one for each kind, and guns that tow are in one from the
 * sixth on (as X4 looks for them), each a row of pointers. */
#define OWN_SNAP_TOW_FIRST 5u
#define OWN_SNAP_TOW_GUNS 512u /* looked at in one list */
#define OWN_SNAP_TOW_GUN_CLASS 0x6bu
/* U::TowingMovementController, and in it the runtime ID of the ship. The connection has the same kind at both of its ends. */
#define OWN_SNAP_TOW_CONTROLLER 0x2b96cc8u
#define OWN_SNAP_TOW_BY 0xb0u
/* U::KillEvent, posted for the moment a wreck goes: how large it is, where its reason stands, and the runtime ID of who
 * did it. */
#define OWN_SNAP_TOW_GOES 0x2baad90u
#define OWN_SNAP_TOW_GOES_BYTES 0x28u
#define OWN_SNAP_TOW_GOES_WHY 0x18u
#define OWN_SNAP_TOW_GOES_BY 0x20u
/* X4's numbers of what a tow raises: the wreck was claimed as salvage, the ship signals 'stopped_towing'. */
#define OWN_SNAP_TOW_CLAIMED 0x5f
#define OWN_SNAP_TOW_STOPPED 0x132
/* And for the gun that towed: a ship that hears that such a gun has no ammunition lets go of what it tows. X4 takes it out
 * when a tow ends, so the ship would hear it behind the tow that begins here at once. */
#define OWN_SNAP_TOW_GUN_EMPTY 0x221
/* X4's class of rocks (region_things.rs) and that of crates of every kind (lone.rs), and what a ship that takes hold of one
 * raises, for itself and for the thing. */
#define OWN_SNAP_HOLD_CLASS 4u
#define OWN_SNAP_HOLD_CRATE 0x29u
#define OWN_SNAP_HOLD_TOOK 0x14a
#define OWN_SNAP_HOLD_TAKEN 0x12f
#define OWN_SNAP_HOLD_DOES 9u /* own_snap_dock_word: which call (8: hulls_of.h) */
/* Since the start: rocks and crates hung below their ship here as at their owner, those that could not be, and those left there. */
static uint64_t own_snap_holds_taken, own_snap_holds_none, own_snap_holds_left;
/* Since the start: tows begun or ended here as at their owner, and those that could not be. */
static uint64_t own_snap_tows_taken, own_snap_tows_none;
/* Ends X4 set here for what was on a rope when we ended the tow, taken back. */
static uint64_t own_snap_tows_undone;
/* Ships that live whose end is due here since a turn said so. */
static uint64_t own_snap_ends_taken;

enum { OWN_SNAP_TOW_BEGIN, OWN_SNAP_TOW_END, OWN_SNAP_TOW_HOLD, OWN_SNAP_TOW_CUT, OWN_SNAP_TOW_CALLS };
/* X4's: (ship, thing), (ship, 1: the thing drifts on), (ship, rock: it takes hold of it), (ship, its end of a connection, which
 * goes at both ends). Each with its first 16 bytes. */
static const struct {
    uint32_t rva;
    const char *sha;
} own_snap_tow_code[OWN_SNAP_TOW_CALLS] = {
        {0x7e0d80u, "a37bc314eac46e705d27cbdf932dafe32b3fc38289cc001d8dc72310aee19c71"},
        {0x7e1470u, "7a388050e7fdee89641be51cc278f4a62271a0def20daffaba6c18bb82a5a4ca"},
        {0x7d32a0u, "1236731bffd745af4bf5ceaa6084b469c224a0fed1e4a0d95d5a4982f9979e15"},
        {0x3d8a50u, "f9134d4d64b960d9816cb9f816ab12fc63f2a85e57a52eed260216c3d1d5e8e1"},
};
static int own_snap_tows_known(void) {
    static int known;
    for (unsigned i = 0; !known && i < OWN_SNAP_TOW_CALLS; i++) {
        unsigned char first[16];
        if (!join_read((const void *)X4P(own_snap_tow_code[i].rva), first, sizeof(first)) ||
            !hash_ok(first, sizeof(first), own_snap_tow_code[i].sha)) {
            return 0;
        }
    }
    known = 1;
    return 1;
}
/* `ship` has a gun that tows, broken or not. X4's own question is only whether one works. */
static int own_snap_tow_guns(const unsigned char *ship) {
    const unsigned char *children = NULL, *lists[2] = {NULL, NULL};
    if (!join_read(ship + X4_OFF_COMPONENT_CHILDREN, &children, 8) || !children ||
        !join_read(children + 8, lists, sizeof(lists)) || !lists[0]) {
        return 0;
    }
    for (const unsigned char *at = lists[0] + (size_t)OWN_SNAP_TOW_FIRST * 0x20u;
         (uintptr_t)at + 0x20u <= (uintptr_t)lists[1]; at += 0x20) {
        unsigned char *const *guns[2] = {NULL, NULL}, *gun = NULL;
        if (!join_read(at, guns, sizeof(guns))) {
            return 0;
        }
        for (unsigned i = 0; i < OWN_SNAP_TOW_GUNS && guns[0] && guns[0] + i < guns[1]; i++) {
            if (!join_read(guns[0] + i, &gun, 8)) {
                return 0;
            }
            if (gun && own_snap_drive_class(gun, OWN_SNAP_TOW_GUN_CLASS)) {
                return 1;
            }
        }
    }
    return 0;
}
/* `thing` NULL: the tow ends. */
static void own_snap_tow_does_native(unsigned char *ship, unsigned char *thing, uint64_t key) {
    unsigned char *const tls = own_snap_tls();
    if (!tls || !own_snap_tows_known()) {
        return;
    }
    const uint64_t before = own_snap_dock_word(tls, key, thing ? 4 : 5);
    if (thing) {
        ((void (*)(void *, void *))(void *)X4P(own_snap_tow_code[OWN_SNAP_TOW_BEGIN].rva))(ship, thing);
    } else {
        ((void (*)(void *, char))(void *)X4P(own_snap_tow_code[OWN_SNAP_TOW_END].rva))(ship, 1);
    }
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
}
static void own_snap_hold_does_native(unsigned char *ship, unsigned char *rock, uint64_t key) {
    unsigned char *const tls = own_snap_tls();
    if (!tls || !own_snap_tows_known()) {
        return;
    }
    const uint64_t before = own_snap_dock_word(tls, key, OWN_SNAP_HOLD_DOES);
    ((void (*)(void *, void *))(void *)X4P(own_snap_tow_code[OWN_SNAP_TOW_HOLD].rva))(ship, rock);
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
}
static void own_snap_tow_cut_native(unsigned char *ship, unsigned char *end, uint64_t key) {
    unsigned char *const tls = own_snap_tls();
    if (!tls || !own_snap_tows_known()) {
        return;
    }
    const uint64_t before = own_snap_dock_word(tls, key, 5);
    ((void (*)(void *, void *))(void *)X4P(own_snap_tow_code[OWN_SNAP_TOW_CUT].rva))(ship, end);
    memcpy(tls + OWN_SNAP_TLS_WORD, &before, 8);
}
/* tests replace them */
static void (*own_snap_tow_does)(unsigned char *, unsigned char *, uint64_t) = own_snap_tow_does_native;
static void (*own_snap_hold_does)(unsigned char *, unsigned char *, uint64_t) = own_snap_hold_does_native;
static void (*own_snap_tow_cut)(unsigned char *, unsigned char *, uint64_t) = own_snap_tow_cut_native;
static void own_snap_due_put(unsigned char *object, uint32_t vtable, double due); /* drives_of.h */

/* The runtime ID of the ship that tows `thing`; 0: none does. */
static uint64_t own_snap_towed_by(const unsigned char *thing) {
    const unsigned char *controller = NULL;
    uintptr_t is = 0;
    uint64_t own = 0;
    return join_read(thing + JOIN_CONTROLLER, &controller, 8) && controller && join_read(controller, &is, 8) &&
                           is == (uintptr_t)X4P(OWN_SNAP_TOW_CONTROLLER) && join_read(controller + OWN_SNAP_TOW_BY, &own, 8)
                   ? own
                   : 0;
}
/* `thing` is towed by the ship with the runtime ID `by`. */
static int own_snap_is_towed(const unsigned char *thing, uint64_t by) {
    return by && own_snap_towed_by(thing) == by;
}

/* The ring of `object`'s connections of the kind `kind`: its end; NULL: it has none. */
static const unsigned char *own_snap_ties(const unsigned char *object, uint32_t kind) {
    const unsigned char *all = NULL, *lists[2] = {NULL, NULL}, *end = NULL;
    const uint32_t at = (kind - 1u) * OWN_SNAP_TOW_LIST;
    const int is_there = join_read(object + X4_OFF_COMPONENT_CONNECTIONS, &all, 8) && all &&
                         join_read(all, lists, sizeof(lists)) && lists[0] &&
                         (uintptr_t)lists[1] >= (uintptr_t)lists[0] + at + OWN_SNAP_TOW_LIST &&
                         join_read(lists[0] + at, &end, 8);
    return is_there ? end : NULL;
}

/* What `ship` tows; NULL: nothing. */
static unsigned char *own_snap_tow_of(const unsigned char *ship) {
    const unsigned char *const end = own_snap_ties(ship, OWN_SNAP_TOW_KIND), *node = end;
    uint64_t runtime = 0;
    if (!end || !join_read(ship + 8, &runtime, 8)) {
        return NULL;
    }
    for (unsigned i = 0; i < OWN_SNAP_TOW_NODES && join_read(node, &node, 8) && node && node != end; i++) {
        const unsigned char *other = NULL;
        unsigned char *thing = NULL;
        if (join_read(node + OWN_SNAP_TOW_OTHER, &other, 8) && other &&
            join_read(other + OWN_SNAP_TOW_WHOSE, &thing, 8) && thing && own_snap_is_towed(thing, runtime)) {
            return thing;
        }
    }
    return NULL;
}

static int own_snap_old_want = -1; /* X4MP_TOW_OLD */
/* The first old rope of `ship`: its own end of it, and into `thing` what is on it; NULL: it has none. `is_told`: its record is
 * about to say what it tows, and every rope is old that does not move what is on it. Else only what is old for certain. */
static unsigned char *own_snap_tow_old(const unsigned char *ship, unsigned char **thing, int is_told) {
    const unsigned char *const end = own_snap_ties(ship, OWN_SNAP_TOW_KIND), *node = end;
    uint64_t runtime = 0;
    if (!end || !join_read(ship + 8, &runtime, 8)) {
        return NULL;
    }
    const int is_any = is_told || own_snap_tow_of(ship);
    for (unsigned i = 0; i < OWN_SNAP_TOW_NODES && join_read(node, &node, 8) && node && node != end; i++) {
        const unsigned char *other = NULL;
        if (join_read(node + OWN_SNAP_TOW_OTHER, &other, 8) && other &&
            join_read(other + OWN_SNAP_TOW_WHOSE, thing, 8) && *thing && !own_snap_is_towed(*thing, runtime) &&
            (is_any || own_snap_towed_by(*thing))) {
            return (unsigned char *)(uintptr_t)(node + OWN_SNAP_TOW_END_AT);
        }
    }
    return NULL;
}
/* The ship with the key `key` keeps no old rope; `is_told`: see own_snap_tow_old. */
static void own_snap_tow_clears(unsigned char *ship, uint64_t key, int is_told) {
    unsigned char *thing = NULL, *rope = NULL;
    if (!own_snap_env_flag("X4MP_TOW_OLD", &own_snap_old_want, 1)) {
        return;
    }
    for (unsigned i = 0; i < OWN_SNAP_TOW_NODES && (rope = own_snap_tow_old(ship, &thing, is_told)) != NULL; i++) {
        const uint64_t was = own_snap_hit_by(thing + 8);
        unsigned char *left = NULL;
        own_snap_tow_cut(ship, rope, key);
        const int is_cut = own_snap_tow_old(ship, &left, is_told) != rope;
        x4sown_tow_old(key, was, is_cut ? OWN_SNAP_TOW_OLD_CUT : OWN_SNAP_TOW_OLD_STAYS);
        if (!is_cut) {
            return;
        }
    }
    if (!is_told && own_snap_tow_old(ship, &thing, 1)) {
        x4sown_tow_old(key, own_snap_hit_by(thing + 8), OWN_SNAP_TOW_OLD_LEFT);
    }
}

static int own_snap_crates_want = -1; /* X4MP_CRATE_HOLDS */
/* `thing` is a crate, and where it hangs is told. */
static int own_snap_is_crate(const unsigned char *thing) {
    return own_snap_env_flag("X4MP_CRATE_HOLDS", &own_snap_crates_want, 1) && own_snap_drive_class(thing, OWN_SNAP_HOLD_CRATE);
}

/* The ship that has taken hold of `thing`, a rock or a crate: it hangs right below it. NULL: no ship has. */
static unsigned char *own_snap_holder_of(const unsigned char *thing) {
    unsigned char *up = NULL;
    return (own_snap_drive_class(thing, OWN_SNAP_HOLD_CLASS) || own_snap_is_crate(thing)) &&
                           join_read(thing + OWN_SNAP_PARENT_OFFSET, &up, 8) && up &&
                           own_snap_drive_class(up, OWN_SNAP_SHIP_CLASS)
                   ? up
                   : NULL;
}

/* `a` and `b` are in one sector. Not own_snap_sector_of: that remembers the sector of a zone by the zone's address for as
 * long as nobody captures by the filter, and X4 gives the address of a zone that is gone to a new one elsewhere. */
static int own_snap_tow_in_one(const unsigned char *a, const unsigned char *b) {
    return own_snap_sector_walk(a) == own_snap_sector_walk(b);
}
/* What goes with `ship` when it crosses; NULL: nothing. */
static const unsigned char *own_snap_tow_along(const unsigned char *ship) {
    const unsigned char *const thing = own_snap_tow_of(ship);
    return thing && own_snap_tow_in_one(ship, thing) ? thing : NULL;
}

/* When `object` goes, into `r`; 0: it could not be read. */
static int own_snap_goes_of(const unsigned char *object, own_snap_tow_rec *r) {
    const unsigned char *const goes = own_snap_event_of(object, OWN_SNAP_TOW_GOES, &r->ends);
    r->looks = own_snap_due_of(object, X4_RVA_KILL_CHECK_EVENT_VTABLE);
    r->by = goes ? own_snap_hit_by(goes + OWN_SNAP_TOW_GOES_BY) : 0;
    r->goes = 1;
    return !goes || join_read(goes + OWN_SNAP_TOW_GOES_WHY, &r->why, 4);
}

/* What `object`, with the key `key`, tows, who has taken hold of it, or when it goes; 0: none of these, and it is no ship
 * with a gun that tows. */
static int own_snap_tow_rec_of(uint64_t key, unsigned char *object, own_snap_tow_rec *r) {
    uint32_t state = 0;
    memset(r, 0, sizeof(*r));
    if (!key || !object || !join_read(object + OWN_SNAP_TOW_STATE, &state, 4) || state > OWN_SNAP_TOW_WRECK) {
        return 0;
    }
    r->key = key;
    r->mark = OWN_SNAP_TOW_MARK;
    r->ends = r->looks = -1.0;
    const int is_ship = own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS);
    if (state == OWN_SNAP_TOW_WRECK || !is_ship) {
        /* a zone is looked at, too, and has its own way (perf/sector_owner/zones) */
        const unsigned char *const holder = is_ship ? NULL : own_snap_holder_of(object);
        r->thing = holder ? own_snap_hit_by(holder + 8) : 0;
        return own_snap_goes_of(object, r) &&
               (r->thing || r->ends >= 0.0 || (state == OWN_SNAP_TOW_WRECK && (is_ship || r->looks >= 0.0)));
    }
    const unsigned char *const thing = own_snap_tow_of(object);
    r->thing = thing ? own_snap_hit_by(thing + 8) : 0;
    if (thing || own_snap_tow_guns(object)) {
        return 1;
    }
    /* a drone that goes into its storage lives until then: its owner asked X4 for its end when the others had none of it, and
     * so told nobody (sector_owner/leave.rs, has_record). With this turn they have the drone, and its end with it. */
    const int goes = own_snap_goes_of(object, r) && r->ends >= 0.0;
    r->goes = (uint32_t)goes;
    return goes;
}

/* Those of the objects of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has room for `nw`; how
 * many. */
static uint32_t own_snap_tows_tell(const join_tables *t, const uint64_t *w, uint32_t nw,
                                   own_snap_drive_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        unsigned char *const object = !w || own_snap_has(w, nw, key) ? join_object(t->ids[i].runtime) : NULL;
        own_snap_tow_rec r;
        if (object && key && own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS)) {
            own_snap_tow_clears(object, key, 0);
        }
        if (object && own_snap_tow_rec_of(key, object, &r)) {
            memcpy(&out[n++], &r, sizeof(r));
        }
    }
    return n;
}

/* `object` goes when `r` says, and X4 looks at it when it does there. What was due since it was told its owner has had: it
 * comes with what is gone. And when nothing waited there, an end that waits here stays: its record came since then, on every
 * PC (sector_owner/leave.rs). X4 itself forgets one when a tow begins, and that is told by itself; and when a
 * ship takes a piece of a rock in: the owner's last word says that (sector_owner/broken_ore.rs). */
static void own_snap_goes_put(unsigned char *object, const own_snap_tow_rec *r) {
    const double now = own_snap_drive_now();
    own_snap_tow_rec mine;
    memset(&mine, 0, sizeof(mine));
    if (!own_snap_goes_of(object, &mine)) {
        return;
    }
    const uint32_t type = join_evqt_type(OWN_SNAP_TOW_GOES);
    const int is_other = memcmp(&mine.ends, &r->ends, 8) || mine.why != r->why || mine.by != r->by;
    if (type && is_other && r->ends > now) {
        uint64_t *const event = (uint64_t *)join_flight_alloc(OWN_SNAP_TOW_GOES_BYTES);
        if (mine.ends >= 0.0) {
            join_evqt_remove(object, (int)type, -1.0);
        }
        if (event) {
            memset(event, 0, OWN_SNAP_TOW_GOES_BYTES);
            event[0] = (uintptr_t)X4P(OWN_SNAP_TOW_GOES);
            const uint64_t by = r->by ? own_snap_runtime(r->by) : 0;
            memcpy((unsigned char *)event + OWN_SNAP_TOW_GOES_WHY, &r->why, 4);
            memcpy((unsigned char *)event + OWN_SNAP_TOW_GOES_BY, &by, 8);
            join_evqt_post(object, event, r->ends, 0);
            uint32_t state = OWN_SNAP_TOW_WRECK;
            own_snap_ends_taken += (uint64_t)(join_read(object + OWN_SNAP_TOW_STATE, &state, 4) &&
                                              state != OWN_SNAP_TOW_WRECK &&
                                              own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS));
        }
    }
    if (memcmp(&mine.looks, &r->looks, 8) && (r->looks > now || (r->looks < 0.0 && r->ends > now))) {
        own_snap_due_put(object, X4_RVA_KILL_CHECK_EVENT_VTABLE, r->looks);
    }
}

/* The tow of `thing` by `ship` ends here, as at its owner. When the thing goes, and when X4 looks at it, stays as it was
 * before: X4 sets both anew, from now on. An end that was due already is not put again: that the thing is gone is told. */
static void own_snap_tow_ends(unsigned char *ship, unsigned char *thing, uint64_t key) {
    own_snap_tow_rec had, set;
    memset(&had, 0, sizeof(had));
    memset(&set, 0, sizeof(set));
    const int is_known = own_snap_goes_of(thing, &had);
    own_snap_tow_does(ship, NULL, key);
    if (!is_known || !own_snap_goes_of(thing, &set)) {
        return;
    }
    const uint32_t type = join_evqt_type(OWN_SNAP_TOW_GOES);
    if (type && memcmp(&set.ends, &had.ends, 8)) {
        if (set.ends >= 0.0) {
            join_evqt_remove(thing, (int)type, -1.0);
        }
        own_snap_tows_undone++;
        own_snap_goes_put(thing, &had);
    }
    if (memcmp(&set.looks, &had.looks, 8)) {
        own_snap_due_put(thing, X4_RVA_KILL_CHECK_EVENT_VTABLE, had.looks);
    }
}

/* The same, and nobody hears of it here. */
static void own_snap_tow_stops(unsigned char *ship, unsigned char *thing, uint64_t key) {
    own_snap_tow_ends(ship, thing, key);
    join_evqt_remove(ship, OWN_SNAP_TOW_STOPPED, own_snap_drive_now());
    join_evqt_remove(ship, OWN_SNAP_TOW_GUN_EMPTY, own_snap_drive_now());
}
/* `ship` is about to take `thing` in tow as at its owner: the rope of another ship that has it here ends first. */
static void own_snap_tow_gives_way(const unsigned char *ship, unsigned char *thing) {
    const uint64_t by = own_snap_env_flag("X4MP_TOW_OLD", &own_snap_old_want, 1) ? own_snap_towed_by(thing) : 0;
    unsigned char *const other = by ? join_object(by) : NULL;
    if (other && other != ship && own_snap_tow_of(other) == thing) {
        const uint64_t key = own_snap_hit_by(other + 8);
        own_snap_tow_clears(other, key, 0); /* X4 ends the first rope a ship has (share-audit) */
        own_snap_tow_stops(other, thing, key);
        x4sown_tow_old(key, own_snap_hit_by(thing + 8), OWN_SNAP_TOW_OLD_ENDED);
    }
}

/* The rock or crate at `rock` hangs below the ship `ship` (NULL: this PC lacks it), as at its owner. Nobody hears of it here. */
static void own_snap_hold_put(unsigned char *rock, unsigned char *ship, uint64_t key) {
    if (ship && own_snap_holder_of(rock) == ship) {
        return;
    }
    /* X4 does not ask where the rock is, nor whether another ship has it */
    if (ship && !own_snap_holder_of(rock) && own_snap_tow_in_one(ship, rock)) {
        own_snap_hold_does(ship, rock, key);
        join_evqt_remove(ship, OWN_SNAP_HOLD_TOOK, own_snap_drive_now());
        join_evqt_remove(rock, OWN_SNAP_HOLD_TAKEN, own_snap_drive_now());
    }
    const int is_held = ship && own_snap_holder_of(rock) == ship;
    own_snap_holds_taken += (uint64_t)is_held;
    own_snap_holds_none += (uint64_t)!is_held;
    if (own_snap_is_crate(rock)) {
        x4sown_crate_held(is_held);
    }
}

/* The tows among the `n` records at `bytes` (at any address) are as told; `sector` as own_snap_drives_put has it. Those that
 * end come first: what they towed may have another ship now. Then what goes, for a tow changes when. */
static void own_snap_tows_put(const void *bytes, uint32_t n, const unsigned char *sector) {
    enum { ENDS, BEGINS, GO, STEPS };
    for (unsigned step = 0; step < STEPS; step++) {
        for (uint32_t i = 0; i < n; i++) {
            own_snap_tow_rec r;
            memcpy(&r, (const unsigned char *)bytes + (size_t)i * sizeof(r), sizeof(r));
            const int is_held = r.goes && r.thing; /* only of a rock or a crate both are told */
            if (r.mark != OWN_SNAP_TOW_MARK || ((r.goes != 0) != (step == GO) && !(is_held && step == BEGINS))) {
                continue;
            }
            const uint64_t runtime = own_snap_runtime(r.key), towed = r.thing ? own_snap_runtime(r.thing) : 0;
            unsigned char *const object = runtime ? join_object(runtime) : NULL;
            unsigned char *const thing = towed ? join_object(towed) : NULL;
            if (!object || (sector && !own_snap_within(object, (uintptr_t)sector))) {
                continue; /* own_snap_drives_put counts it */
            }
            if (step == GO) {
                own_snap_holds_left += (uint64_t)(!r.thing && own_snap_holder_of(object) != NULL);
                own_snap_goes_put(object, &r); /* behind the hold, for which X4 forgets when the rock goes */
                continue;
            }
            if (is_held) {
                own_snap_hold_put(object, thing, r.key);
                continue;
            }
            if (step == ENDS) {
                own_snap_tow_clears(object, r.key, 1);
            }
            unsigned char *const here = own_snap_tow_of(object);
            if (step == ENDS && here && here != thing) {
                own_snap_tow_stops(object, here, r.key);
                own_snap_tows_taken++;
            } else if (step == BEGINS && r.thing && (!thing || here != thing)) {
                /* X4 does not ask where the thing is, and a rope from one sector into another holds nothing */
                if (thing && own_snap_tow_in_one(object, thing)) {
                    own_snap_tow_gives_way(object, thing);
                    own_snap_tow_does(object, thing, r.key);
                    join_evqt_remove(thing, OWN_SNAP_TOW_CLAIMED, own_snap_drive_now());
                }
                const int is_towed = thing && own_snap_tow_of(object) == thing;
                own_snap_tows_taken += (uint64_t)is_towed;
                own_snap_tows_none += (uint64_t)!is_towed;
            }
        }
    }
}

/* One number for what the ships of `t` tow and for what goes when. */
static uint64_t own_snap_tows_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_tow_rec r;
        if (own_snap_tow_rec_of(t->ids[i].portable, join_object(t->ids[i].runtime), &r)) {
            sum += own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
        }
    }
    return sum;
}
#endif
#endif
