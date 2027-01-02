/* Nav meshes, part: the plans of a sector one PC works out for all (perf/sector_owner, the rule 'near').
 * X4 asks for the plan of an interior where somebody is near it. Beside a player whose own PC works the place out no
 * other PC asks, so none can ever report such a plan built: 'agreed' would hold it back until its cap, and nobody walks
 * around the player until then. It is released at the first join at which this PC has it.
 * The cache's thread builds one plan at a time. While it has such a one, a plan that every PC asked for in this step would be
 * taken later here than there: with its input read later, and released later, if at all before the cap. So such a one goes first:
 * the join waits for what is in front of it (a stall), and it is taken in this step on every PC. With 'apart' all PCs hold it back
 * instead until nobody has another in hand (in_turn.h).
 * And what is built for such a sector stays out of the receipt, also when the sector is everybody's by the time it is done.
 * perf/sector_owner/plans.rs asks what is under way: a sector is everybody's again when no PC still makes a plan of it.
 * FROM ITS HAND-OVER TO ITS OPENING every PC asks for the plans of such a sector, as all fly it by then. A PC that has said that
 * it has all of them may be asked for one more, and nobody knows the step of the opening before it comes. MEASURED
 * (docks15-stop2, 0515): a dock's new room was taken in step 2,227 on both PCs and released where it was built, in 2,229 on one
 * and in 2,230 on the other, with the opening between: X4 told its scripts of the room in another step on each, they put people
 * into it in another step, and the worlds parted in 2,231. So a plan taken in that time is released as one of everybody's: where
 * sectors are loaded by need once every PC is through with it ('apart', agreed.h), else at T + K on every PC (model.h), and a
 * join waits for one that takes longer. The opening waits for it, too (`plans.rs`).
 * Where the plans under way are the same on every PC in one step the opening does not wait for them (plans.rs): the next ones are
 * taken and released in the same steps everywhere, behind the opening as before it (nmesh_lane_number).
 * WHERE THEY ARE NOT THE SAME T + K IS OF NO USE: the others have no such plan under way, or took it in another step. MEASURED
 * (docks17-own1, docks17-start1): a station's plan was built after 2 and 3 seconds, and a K of 399 steps kept it back on the PC of
 * the player who came, while the other had had it since before; the sector stayed shut for 259 and 266 steps for that alone. So
 * those that some PC does not have so are released when they are built (nmesh_hurry), and no join waits for one: which those
 * are the PCs tell each other (plans.rs), and all others wait for the opening (in_turn.h). Those are everybody's as before:
 * scripts put people into a room when its plan comes, on every PC in the same step. plans_hurried= says how many went so.
 * It is not in the receipt either: the owner may have had plans in hand as he handed the sector over, and the first ones behind
 * those are taken in another step there. That does no harm, as no PC has said by then that it has all, and the sector is shut.
 * plans_shared= says how many there were, and how many a join waited for.
 * ONE THAT WAS IN HAND BEFORE, AS ITS SECTOR WAS HANDED OVER OR OPENED, is agreed on from that step on (`from`, plans_handed=), as
 * if it had been taken in it: all PCs that have one in hand then release it in one step, whenever each took it, and no join waits
 * for it. MEASURED (kit 0519): docks19-walk stood 13.1 and 12.5 seconds in step 902 for one both PCs had taken in 891, docks19-own1
 * 6.7 in 2,061 and docks19-start1 6.1 in 2,072, and in none of them was the next plan taken in that step. READING: X4 keeps a plan
 * in its set until it is built, so as its sector opened it counted there as one of everybody's that waited behind itself.
 * One that hurries still would have the join of its opening wait: the others have it already, and their people walk by it. READING:
 * no join of a game ever waited so, for what had an owner was no one's here once it was open, and none does now that it is
 * everybody's (`is_late`): a sector opens when none of those is left, or after its patience, and then a step would stand for it.
 * THIS PC'S OWN IS LEFT OFF WHERE EVERYBODY'S COME BEHIND IT. In the step of a hand-over the plans of that sector wait behind the
 * one this PC has in hand, and are to be taken in that step on every PC: the join waited for the one in hand. MEASURED (507 games
 * of kits 0560 to 0594): in four it was a big station's, 338 or 390 tiles and 22 to 45 s of work, and the step stood 12.0 to 32.3
 * seconds on the one PC. Now the thread makes no more of its tiles (some 0.1 s each), X4 frees what there is, and the plan is set
 * aside to be made anew behind everybody's: nobody else knows of it, so it is each PC's own matter when it comes. NOT COVERED: a
 * rebuild, whose boxes are out of X4's list by then, is waited for as before (none of the four was one; the longest took 24 s).
 * plans_left= says how many were left off.
 * A SHIP THAT CAME OUT OF A SECTOR WITH AN OWNER has a plan there that one PC alone asked for, and no opening makes them the same: its
 * plans stay each PC's own wherever it flies, until a sector it is in opens (perf/sector_owner/plans_apart.rs).
 * NOT COVERED: a plan one PC has and another asks for only when the sector is everybody's again: with 'agreed' it waits for its
 * cap there (capped=), with 'apart' it does not.
 * With 'apart' the second number of owned=, plans a join waited for, should stay 0 but for those that hurry.
 * plans_took= counts everybody's plans as they are taken, those of them in a sector that had an owner, and sums up whose they were
 * and the step: where the three are not the same on every PC a floor was begun in another step on one of them, and X4's scripts
 * may ask for it in between.
 * The Rust half of this module, which is not built, lacks this file: it needs it before it is chosen. */

/* Waiting at most: MEASURED 2 to 22 at one time, in one battle 124, and 345 as a player came to a place full of stations. With room
 * for 256 the other 89 stayed in X4's sets, and the one of everybody's that came behind them, too: the join of that step waited for
 * all in front of it, 26 plans and 3.7 s on one PC, 59 and 8.1 s on the other (shipped83-0583, step 1,608). `ROOM` in
 * perf/sector_owner/plans.rs is the same number: there the plans of a sector are told and looked for before it opens. */
#define NMESH_IDS 1024u
#define NMESH_SETS 0x220u /* cache: the four priority sets, 0x40 apart; the root at +8; a node as the map's */
#define NMESH_NODE_LEFT 8u
#define NMESH_NODE_RIGHT 0x10u
#define NMESH_NODE_KEY 0x20u
#define NMESH_DEPTH 64u
#define NMESH_IN_LIST 4u /* not in one of the four sets, but in the rebuild list */
#define NMESH_LAST_SET 3u
#define NMESH_WANTED 0x330u /* cache: the IDs somebody asked for and nobody gave back, a tree as the sets */

#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_object_owned(uintptr_t object);
extern int32_t x4sown_object_shared(uintptr_t object);
extern int32_t x4sown_plan_apart(uintptr_t object);
extern int32_t x4sown_plan_ended(uintptr_t object);
extern int32_t x4sown_has_owner(void);
extern uint64_t x4sown_plan_sector(uintptr_t object);
extern int32_t x4sown_plans_rest(void);
extern int32_t x4sown_room_ready(uintptr_t object, uintptr_t event);
/* perf/sector_owner/plans.rs Doors: what it does stands there */
typedef struct {
    uint64_t (*lane)(void);
    uint32_t (*row)(uint64_t *ids, uint64_t *marks, uint32_t room);
    void (*hurry)(const uint64_t *ids, uint32_t n);
    uint32_t (*hurried)(uint64_t *ids, uint32_t room);
    uint32_t (*waiting)(uint64_t *ids, uint32_t room);
} nmesh_plan_doors;
extern void x4sown_plans_by(const nmesh_plan_doors *doors);
#endif
/* The object is there still, in a sector that has an owner, or came out of one: its plan is one PC's own. */
static int nmesh_lies_owned_native(uint64_t id) {
    const void *object = join_object(id);
#ifdef X4_RUST_BRIDGE
    return object && (x4sown_object_owned((uintptr_t)object) || x4sown_plan_apart((uintptr_t)object));
#else
    (void)object;
    return 0;
#endif
}
/* Or it has ended, and no plan is to wait for it (in_turn.h). */
static int nmesh_is_owned_native(uint64_t id) {
#ifdef X4_RUST_BRIDGE
    const void *object = join_object(id);
    if (object && !nmesh_ended_off && x4sown_plan_ended((uintptr_t)object)) {
        InterlockedIncrement64(&nmesh_plans_over);
        return 1;
    }
#endif
    return nmesh_lies_owned_native(id);
}
#ifdef X4_RUST_BRIDGE
/* The key of the sector the object lies in; 0: it is not there, or in none. */
static uint64_t nmesh_sector_of_native(uint64_t id) {
    const void *object = join_object(id);
    return object ? x4sown_plan_sector((uintptr_t)object) : 0;
}
#endif
/* The object is there and in a sector that was handed over and is not open yet. The same on every PC. */
static int nmesh_is_shared_native(uint64_t id) {
    const void *object = join_object(id);
#ifdef X4_RUST_BRIDGE
    return object && x4sown_object_shared((uintptr_t)object);
#else
    (void)object;
    return 0;
#endif
}
static int nmesh_shared_now(uint64_t id) {
    return nmesh_is_shared && nmesh_is_shared(id);
}
/* What a plan's interior is to the PCs. */
enum {
    NMESH_GONE, /* X4 does not have it any longer */
    NMESH_COMMON, /* it is in no sector anybody owns now, whether one had an owner or not: every PC asks for its plan */
    NMESH_HANDED, /* its sector was handed over and is not open yet: most PCs ask for it */
    NMESH_OWN, /* one PC works it out: nobody else asks */
    NMESH_HURRIES, /* as NMESH_HANDED, but not every PC has it, or has it so (nmesh_turn_of) */
};
static unsigned nmesh_kind_of(uint64_t id) {
    if (nmesh_is_owned && nmesh_is_owned(id)) {
        return nmesh_shared_now(id) ? NMESH_HANDED : NMESH_OWN;
    }
    /* What the receipt leaves out because its sector had an owner is there all the same (in_turn.h). */
    const nmesh_exists_fn is_there = nmesh_is_there && !nmesh_reopened_off ? nmesh_is_there : nmesh_exists;
    return !is_there || is_there(id) ? NMESH_COMMON : NMESH_GONE;
}
/* Those of a sector on its way to everybody that no other PC has under way as this one does. The main thread's. */
static uint64_t nmesh_hurried[NMESH_IDS];
static unsigned nmesh_nhurried;
static uint64_t nmesh_hurried_out; /* so many were released when they were built */
static int nmesh_is_hurried(uint64_t id) {
    unsigned i = 0;
    while (i < nmesh_nhurried && nmesh_hurried[i] != id) {
        i++;
    }
    return i < nmesh_nhurried;
}
/* What it is as the plans have their turns. */
static unsigned nmesh_turn_of(uint64_t id) {
    const unsigned own = nmesh_kind_of(id);
    return own == NMESH_HANDED && nmesh_is_hurried(id) ? NMESH_HURRIES : own;
}
#ifdef X4_RUST_BRIDGE
/* Of these the ones in a sector that is handed over hurry from now on. */
static void nmesh_hurry(const uint64_t *ids, uint32_t n) {
    for (uint32_t i = 0; i < n && nmesh_nhurried < NMESH_IDS; i++) {
        if (nmesh_turn_of(ids[i]) == NMESH_HANDED) {
            nmesh_hurried[nmesh_nhurried++] = ids[i];
        }
    }
}
#endif
/* Only those of the `n` that wait stay, and the one in hand: one that is asked for anew is everybody's again. */
static void nmesh_hurried_left(const uint64_t *ids, unsigned n) {
    EnterCriticalSection(&nmesh_lock);
    const uint64_t in_hand = nmesh_b.active && !nmesh_b.released ? nmesh_b.id : 0;
    LeaveCriticalSection(&nmesh_lock);
    unsigned kept = 0;
    for (unsigned i = 0; i < nmesh_nhurried; i++) {
        unsigned at = 0;
        while (at < n && ids[at] != nmesh_hurried[i]) {
            at++;
        }
        if (at < n || nmesh_hurried[i] == in_hand) {
            nmesh_hurried[kept++] = nmesh_hurried[i];
        }
    }
    nmesh_nhurried = kept;
}
/* The IDs that wait in the sets and in the rebuild list, the one that is built now among them; at most `room`. `where`: the number
 * of the set, or NMESH_IN_LIST, whose IDs are the last, in their order. */
static unsigned nmesh_waiting(unsigned char *cache, uint64_t *ids, unsigned char *where, unsigned room) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
    unsigned n = 0;
    EnterCriticalSection(lock);
    for (unsigned i = 0; i < 4; i++) {
        const unsigned char *open[NMESH_DEPTH];
        unsigned depth = 0;
        open[0] = *(unsigned char *const *)(cache + NMESH_SETS + 0x40u * i + 8);
        depth += open[0] != NULL;
        while (depth && n < room) {
            const unsigned char *node = open[--depth],
                                *left = *(unsigned char *const *)(node + NMESH_NODE_LEFT),
                                *right = *(unsigned char *const *)(node + NMESH_NODE_RIGHT);
            where[n] = (unsigned char)i;
            ids[n++] = *(const uint64_t *)(node + NMESH_NODE_KEY);
            if (left && depth < NMESH_DEPTH) {
                open[depth++] = left;
            }
            if (right && depth < NMESH_DEPTH) {
                open[depth++] = right;
            }
        }
    }
    const unsigned char *head = *(unsigned char *const *)(cache + NMESH_LIST);
    for (const unsigned char *node = head ? *(unsigned char *const *)head : NULL;
         node && node != head && n < room; node = *(unsigned char *const *)node) {
        where[n] = NMESH_IN_LIST;
        ids[n++] = *(const uint64_t *)(node + 0x10);
    }
    LeaveCriticalSection(lock);
    return n;
}
/* What X4's thread has in hand; 0: nothing. X4 takes it out of its set, or off the front of the rebuild list, when it is done. */
static uint64_t nmesh_in_hand(unsigned *kind) {
    EnterCriticalSection(&nmesh_lock);
    const uint64_t id = nmesh_held ? nmesh_held_id : 0;
    *kind = nmesh_held_kind;
    LeaveCriticalSection(&nmesh_lock);
    return id;
}
/* The one at place `i` of those that wait is that one, and not a second plan of the same interior. */
static int nmesh_is_in_hand(const uint64_t *ids, const unsigned char *where, unsigned i, uint64_t in_hand,
                            unsigned kind) {
    const int is_rebuild = kind == NMESH_K_REGENERATE, is_listed = where[i] == NMESH_IN_LIST;
    return in_hand && ids[i] == in_hand && is_listed == is_rebuild &&
           (!is_listed || !i || where[i - 1] != NMESH_IN_LIST);
}
/* One of the plans that wait behind the one in hand is one every PC has asked for: of a sector that is everybody's, or, if not
 * `only_everybodys`, of one that is about to be. The join's thread, without nmesh_lock; asked only while a plan of a sector with
 * an owner is in flight. */
static int nmesh_common_waits_native(unsigned char *cache, int only_everybodys) {
    uint64_t ids[NMESH_IDS];
    unsigned char where[NMESH_IDS];
    unsigned kind;
    const unsigned n = nmesh_waiting(cache, ids, where, NMESH_IDS);
    const uint64_t in_hand = nmesh_in_hand(&kind);
    const int has_gate = !nmesh_has_owner || nmesh_has_owner();
    for (unsigned i = 0; i < n; i++) {
        const unsigned what =
                nmesh_is_in_hand(ids, where, i, in_hand, kind) ? NMESH_GONE : nmesh_turn_of(ids[i]);
        /* While nobody has a sector, as before a join or a resync, no step stands for what lies in one that had an owner. */
        const int is_common = what == NMESH_COMMON && (has_gate || !nmesh_exists || nmesh_exists(ids[i]));
        if (is_common || (what == NMESH_HANDED && !only_everybodys)) {
            return 1;
        }
    }
    return 0;
}
/* What the join has asked about the plan in flight. */
typedef struct {
    uint64_t id; /* it lies in no sector anybody owns, or in one (`is_owned`); 0: nothing had to be asked */
    int is_owned;
    int is_shared; /* and every PC has asked for it, as that sector is about to be everybody's */
    int is_handed; /* it was taken as this PC's own, and its sector is handed over now, or open */
    int waits; /* it is known for one of an owned sector, and one of everybody's waits behind it, or it hurries and is late */
    int leaves; /* it is this PC's own alone: it is left off for the one behind it */
} nmesh_asked;
/* Under the lock: a plan is in flight that has its input, and waits to be built and released. */
static int nmesh_in_flight_locked(void) {
    return nmesh_is_owned && nmesh_b.active && nmesh_b.async && nmesh_b.snapped && !nmesh_b.released &&
           nmesh_b.k;
}
/* The join, without the lock: X4 and the sectors have locks of their own. */
static nmesh_asked nmesh_ask(unsigned char *cache) {
    nmesh_asked own = {0, 0, 0, 0, 0, 0};
    EnterCriticalSection(&nmesh_lock);
    const int is_in_flight = nmesh_in_flight_locked(), is_judged = nmesh_b.judged, is_owned = nmesh_b.owned;
    const int is_shared = nmesh_b.shared;
    const uint64_t id = nmesh_b.id;
    LeaveCriticalSection(&nmesh_lock);
    if (is_in_flight && !is_judged) {
        own.id = id;
        own.is_owned = nmesh_is_owned(id);
        own.is_shared = own.is_owned && nmesh_shared_now(id);
    }
    if (!is_in_flight || !is_owned) {
        return own;
    }
    const unsigned what = nmesh_kind_of(id);
    if (!is_shared && nmesh_agreed == NMESH_APART && (what == NMESH_HANDED || what == NMESH_COMMON)) {
        own.id = id;
        own.is_handed = 1;
        return own; /* the join looks once more */
    }
    /* Its sector is open: every PC has it in hand or had it before, and where nothing says that they release it in one step this
     * PC does so in this one. */
    const int is_late = what == NMESH_COMMON && (!is_shared || nmesh_is_hurried(id)) &&
                        (!nmesh_exists || nmesh_exists(id));
    /* One of a sector that is about to be everybody's holds up no other of that kind: they are taken one behind the other. */
    own.waits = is_late || (nmesh_common_waits && nmesh_common_waits(cache, what == NMESH_HANDED));
    own.leaves = own.waits && !is_shared && what != NMESH_HANDED && what != NMESH_COMMON && nmesh_ask_call;
    return own;
}
/* Under the lock: the plan in flight is one of everybody's, and was taken in its step. */
static void nmesh_note_taken_locked(void) {
    ++nmesh_took;
    nmesh_took_reopened += !nmesh_b.here;
    const uint64_t key = nmesh_b.klass == WORLD_KEY_NONE ? 0 : nmesh_b.key;
    nmesh_took_sum += nmesh_fnv(nmesh_fnv(nmesh_fnv(1, key), nmesh_b.klass), nmesh_b.take);
}
/* Under the lock, in the join of step `tick`, with what it has `asked` just before: a plan of an owned sector is released now when
 * it is built and no other PC has asked for it, or when one of everybody's has to go first. 1: the join has to look once more. */
static int nmesh_owned_locked(uint64_t tick, const nmesh_asked *asked) {
    if (!nmesh_in_flight_locked()) {
        return 0;
    }
    if (!nmesh_b.judged) {
        if (asked->id != nmesh_b.id) {
            return 1; /* it got its input a moment ago */
        }
        nmesh_b.judged = 1;
        nmesh_b.owned = asked->is_owned;
        if (!nmesh_b.owned) {
            nmesh_note_taken_locked();
            return 0;
        }
        ++nmesh_owned_builds;
        const int is_agreed = asked->is_shared && nmesh_agreed == NMESH_APART;
        if (nmesh_ag_take == nmesh_b.take && !is_agreed) {
            nmesh_ag_take = 0; /* nobody else reports it */
        }
        if (nmesh_ready_take == nmesh_b.take) {
            --nmesh_ready_take; /* nor does this PC: one of everybody's may be taken in this step yet */
        }
        if (asked->is_shared) {
            nmesh_b.shared = 1;
            if (!is_agreed) {
                nmesh_b.release = nmesh_b.take + nmesh_b.k; /* also where 'agreed' put it off to its cap */
            }
            ++nmesh_shared_builds;
        }
        return 1;
    }
    if (asked->is_handed && asked->id == nmesh_b.id && !nmesh_b.shared && nmesh_tstate != NS_RELEASING) {
        nmesh_b.shared = 1;
        nmesh_b.from = nmesh_ag_take = tick;
        nmesh_b.release = tick + NMESH_AGREE_CAP;
        nmesh_b.k = nmesh_b.release - nmesh_b.take;
        ++nmesh_handed;
        return 1;
    }
    /* The open join woke the cache's thread, which may let the plan out before this look: built in time, no late one. */
    const int is_built = nmesh_tstate == NS_RELEASE_WAIT || nmesh_tstate == NS_RELEASING;
    const int hurries = nmesh_b.shared && nmesh_is_hurried(nmesh_b.id);
    /* Not where the join waits for it all the same: it would be put off and called back at each look of that join, and counted. */
    if (hurries && !is_built && !asked->waits && tick >= nmesh_b.release) {
        nmesh_b.release = tick + 1; /* the other PCs have it, or have it in another step: nobody waits */
        nmesh_b.k = nmesh_b.release - nmesh_b.take;
    }
    if (nmesh_b.shared == 1 && !is_built && tick >= nmesh_b.release) {
        nmesh_b.shared = 2;
        ++nmesh_shared_late;
    }
    if (nmesh_b.owned && nmesh_b.release > tick &&
        ((is_built && (!nmesh_b.shared || hurries)) || asked->waits)) {
        nmesh_owned_first += !is_built;
        /* One in a join: a second one would take the place of the first (nmesh_cut_id), and nobody would ask for that again. */
        nmesh_b.is_left = !is_built && asked->leaves && nmesh_b.kind == NMESH_K_GENERATE && !nmesh_cut_id;
        nmesh_hurried_out += is_built && hurries;
        nmesh_b.release = tick;
        nmesh_b.k = tick > nmesh_b.take ? tick - nmesh_b.take : 1;
    }
    return 0;
}
