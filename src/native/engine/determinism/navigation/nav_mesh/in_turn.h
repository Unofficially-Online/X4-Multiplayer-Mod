/* Nav meshes, part: whose turn it is (perf/sector_owner, the rule 'near').
 * X4's thread goes round its four sets, one plan of each in turn, and then does one rebuild. A PC that works out a sector of its own
 * has plans of its own among those every PC asked for. Behind one of its own it would come to the common ones in another order than
 * the other PCs, and later: with their input read later, and let out later.
 * So before the join opens, what is this PC's own is taken out of X4's sets and set aside. While a plan of everybody's waits it
 * stays there. When none does and X4's thread has nothing in hand, one of them goes back, X4's most urgent first, and always into
 * the last set: behind that one the thread begins with the first set again, as it does where it had nothing to do. Its own rebuilds
 * leave X4's list and come back to it all at once: X4 does several of one interior in one go.
 * WITH 'apart' EVERYBODY'S WAIT ON EVERY PC FOR ONE THAT IS IN HAND ALREADY, not only on the PC that has it. Before, the join of that
 * PC stood until it was done (owned.h). MEASURED (kit 0519): 12 times in 7 games, for 0.1 to 1.2 seconds, as the players came to
 * where they meet; and the long ones in owned.h. A plan takes 0.1 to 0.5 seconds, the longest 21.5.
 * All PCs see everybody's plans asked for in the same step. In that step, `shut`, each sets them aside, and begins none of its own
 * from then on, nor one of a sector that is handed over. Each PC says in every step whether it has a plan in hand (agreed.h). When
 * all have said in a step from `shut` on that they have none, everybody's go back into X4's sets, in the join of that admission, the
 * same on every PC: X4 takes them in the same steps and in the same order everywhere, and no PC has anything of its own before
 * them. They run on until none waits and none is in hand; then each PC has its own again. So the first of such a run comes the few
 * steps later that a word takes to all PCs, and as long as somebody has another in hand: turns= says how many runs there were, how
 * many steps all of them waited, the longest, and how many a PC never said its word for (NMESH_AGREE_CAP steps: must stay 0).
 * aside_full= must stay 0, too: one there was no room for would be taken at once on this PC alone.
 * A RUN CAN BEGIN ON ONE PC ALONE, and the floors wait there as long as another PC goes on with its own. MEASURED (kit 0595w15,
 * builtmad569): turns=0 on PC 1 and 2:355:309 on PC 2, as player 1's ship came in; so in four more games of some sixteen, each time
 * on PC 2 as that ship came to its player. turn_by= says for which plan: the step the last run was begun in, the key and the class of
 * the interior of the first plan of everybody's that waited, its sector (0: none), X4's set (4: a rebuild), and how many of
 * everybody's waited. The same on every PC, or that is the fault.
 * WHAT HAS ENDED MAKES NOBODY WAIT. MEASURED (ways580-0595w20, both logs): all seven runs PC 2 began alone, and one both PCs began, were
 * for the offices X4 makes in a station while somebody is near (virtual_navcontext_macro). In the step a run began they hung in no
 * sector any more, and two steps later they had left X4's map, on both PCs in the same step. PC 1, whose player had been there, had
 * had their plans for 240 steps and more; on PC 2 they waited, were taken for everybody's, and nobody else ever asked. The run stood
 * there for 43 to 248 steps, for nothing: none of these plans was made. The one of both stood for 215 steps on both. So the plan of
 * such a thing is each PC's own (nmesh_is_owned_native). plans_ended= says how often one was found, each PC's own number;
 * X4MP_PLANS_ENDED=0: as before.
 * Those of a sector that was handed over and is not open yet (owned.h) go in X4's own order, but not during such a run: not every PC
 * has the same ones.
 * WHERE THE PCs HAVE TOLD THAT THEY HAVE OTHER ONES (plans.rs) none of them goes on in the same step on every PC. MEASURED (kit
 * 0521, near21-fly-shot, step 2,060): 76 plans waited on one PC and 88 on the other, one was made every six steps, and the
 * first of the two rows was some twelve plans ahead for good. The sector waited for 178 steps, until its patience was over, and
 * behind its opening the floors of ships came in other steps on each PC until step 3,600: X4's scripts put people on a floor
 * when it comes. So from that step on all of these wait for the opening (nmesh_handed_rests), and each PC tells its row
 * (nmesh_row_told). Those that not every PC has so hurry: they go at once, before this PC's own, and are let out as they are
 * built. The sector opens when nobody has one of those left. Then the rest is everybody's: a run as above, from one step on, of
 * the same plans in the same sets on every PC. X4 takes them by runtime ID. That is another one on each PC for what was made in
 * the session, but they are in the same order: MEASURED for 281 interiors both PCs made there, no two were made the other way
 * round. The rebuilds stand as they were asked for, which is each PC's own order: they are put in that of their interiors'
 * keys. READING, not measured: the set can be another one on each PC, for X4 chooses it by who is near when it asks; such a
 * plan is one that not every PC has so.
 * READING of X4's loop (0x1087810): a pass takes the first of each set and takes it out by its ID when it is built, and passes go on
 * until all four are empty. X4's own request (0x1087df0) puts an ID into one set and takes it out of the others. When nobody wants
 * a plan any longer X4 leaves it in its set and does not publish it, so one that is set aside is asked after first.
 * X4 reads the first ID of a set under its lock and then once more without it, so nothing is moved unless the thread is known to
 * stand: between two joins it is in a plan or at its wait, but for the first joins of a session, before it has come to its wait.
 * A limit: what is set aside waits as long as one of everybody's waits, and the sector it lies in stays shut meanwhile
 * (perf/sector_owner/plans.rs; sown_fp_waits shows it).
 * While no sector has an owner, as while somebody joins, all is everybody's and nothing waits for a word.
 * By the rule 'far' nobody is near anything in a sector that has an owner: nothing is ever set aside (aside=0:0:0).
 * WHAT IS IN A SECTOR WITH AN OWNER IS THERE. nmesh_exists says no to all of that, for the receipt leaves it out (receipt.h), and
 * was asked here before one went back: so all of them were thrown away. MEASURED in 46 games of kits 0511 and 0512: 5,030 were set
 * aside, up to 917 on a PC, and in 33 of the games not one plan was made in a sector with an owner. READING: X4 asks once, when
 * somebody comes near, so a player who came to a dock in a sector of his own found nobody walking there, and where two met one PC
 * opened the sector without the floor of the other's ship (sown_fs_bare=1). aside_back= says how many went back, and how many
 * nobody wanted any longer.
 * WHAT LIES IN A SECTOR THAT HAD AN OWNER IS THERE, TOO. nmesh_exists says no to that as well, for good: the receipt never takes it
 * back (plan.rs, is_outside). So each plan that stood aside as its sector opened was thrown away, and X4, which asks once when
 * somebody comes near, waited for it (READING). MEASURED (seated-0595t): 36 and 21 were on the two PCs, 4 and 4 of them as the
 * sector opened that both players were in; and the four plans that were left off (owned.h) in 16 games were never made again.
 * AND IT IS EVERYBODY'S. To this part such a thing was one X4 does not have any longer, for it asked nmesh_exists: its plan stayed
 * in X4's sets, no run began for it, and each PC's thread took it right behind what it had in hand of its own. READING: that is
 * every sector that was ever dealt out; a run began only for what lies in one that never was, or in none. MEASURED (walkin633-0595wsp2-red, both
 * logs): turns=0 on both PCs. In sector bdb48, player 2's in 1,270 and everybody's in 5,900, both PCs had a rebuild of their own in
 * hand since 5,956, done in 5,962 on PC 2 and in 5,968 on PC 1. A ship's floor behind it was taken in those steps and let out in
 * 5,976 and 5,984. In 5,983 a script asked whether its pilot can walk there: yes on PC 2, no on PC 1, and the shared numbers
 * parted for 1,000 steps.
 * Now the plan of a thing that is there, and that nobody owns, is everybody's wherever it lies (nmesh_kind_of). So X4's people have
 * a floor there some steps later than before where nothing else was in hand: the word of all PCs has to come first. While no
 * sector has an owner, as before a join or a resync, each PC takes such a floor behind its own as before, and no join waits: a big
 * station's floor is 22 to 45 s of work, and the world is loaded anew behind that.
 * turns_reopened= says how many runs began for such a plan; X4MP_PLANS_REOPENED=0: as before, with turns_reopened=0.
 * Now it goes back into the set it was in, in the step of the opening. Those that every PC had to wait with go back on all of them
 * in that step, in X4's order. Where one PC alone has one the scripts hear of that room when all have it, or not at all
 * (perf/sector_owner/rooms_ready.rs), and the receipt has none of them. aside_opened= says how many went back so, aside_lost=
 * how many were thrown away though X4 wanted them: 0, but with X4MP_PLANS_OPENED=0. */

/* Set aside: the plans that do not have their turn, and which of X4's sets each was in, or its node of X4's rebuild list. The main
 * thread's, between two steps and in the join before it opens. */
typedef struct {
    uint64_t id;
    unsigned set; /* NMESH_IN_LIST: a rebuild */
    unsigned kind; /* what it is in this step (nmesh_turn_of), asked once a step: each question goes to X4's map and to the
                    * sectors. MEASURED (shipped83-0583): two to four a step for each, 1.1 to 1.8 ms with 130 to 230 of them */
    unsigned char *node;
} nmesh_waits;
static nmesh_waits nmesh_aside[NMESH_IDS];

/* An ID in one of X4's trees. */
static int nmesh_tree_has(const unsigned char *tree, uint64_t id) {
    const unsigned char *node = *(unsigned char *const *)(tree + 8);
    while (node) {
        const uint64_t key = *(const uint64_t *)(node + NMESH_NODE_KEY);
        if (key == id) {
            return 1;
        }
        node = *(unsigned char *const *)(node + (key < id ? NMESH_NODE_RIGHT : NMESH_NODE_LEFT));
    }
    return 0;
}
/* It is set aside; 0: there is no room, and it stays where it is. One that X4 asked for again keeps the more urgent set. */
static int nmesh_set_aside(uint64_t id, unsigned set, unsigned kind, unsigned char *node) {
    for (unsigned i = 0; i < nmesh_asides && !node; i++) {
        if (nmesh_aside[i].id == id && !nmesh_aside[i].node) {
            if (set < nmesh_aside[i].set) {
                nmesh_aside[i].set = set;
            }
            return 1;
        }
    }
    if (nmesh_asides >= NMESH_IDS) {
        ++nmesh_aside_full;
        return 0;
    }
    nmesh_aside[nmesh_asides].id = id;
    nmesh_aside[nmesh_asides].kind = kind;
    nmesh_aside[nmesh_asides].node = node;
    nmesh_aside[nmesh_asides++].set = set;
    ++nmesh_set_asides;
    return 1;
}
/* The most urgent plan of this PC's own that is no rebuild; nmesh_asides: there is none. */
static unsigned nmesh_next_aside(void) {
    unsigned best = nmesh_asides;
    for (unsigned i = 0; i < nmesh_asides; i++) {
        const int is_own = !nmesh_aside[i].node && nmesh_aside[i].kind == NMESH_OWN;
        if (is_own && (best == nmesh_asides || nmesh_aside[i].set < nmesh_aside[best].set)) {
            best = i;
        }
    }
    return best;
}
/* The rebuild at `a` goes behind that at `b` on every PC; what is no rebuild goes before all of them. */
static int nmesh_is_behind(const nmesh_waits *a, const nmesh_waits *b) {
    if (!a->node || !b->node) {
        return a->node && !b->node;
    }
    unsigned klass_a = WORLD_KEY_NONE, klass_b = WORLD_KEY_NONE;
    const uint64_t key_a = world_identity_key(a->id, &klass_a), key_b = world_identity_key(b->id, &klass_b);
    if (klass_a != klass_b) {
        return klass_a > klass_b;
    }
    return klass_a == WORLD_KEY_NONE ? a->id > b->id : key_a > key_b;
}
/* The rebuilds that are set aside stand in one order on every PC; those of one interior stay as they were asked for. */
static void nmesh_sort_rebuilds(void) {
    for (unsigned i = 1; i < nmesh_asides; i++) {
        const nmesh_waits own = nmesh_aside[i];
        unsigned at = i;
        for (; at && nmesh_is_behind(&nmesh_aside[at - 1], &own); at--) {
            nmesh_aside[at] = nmesh_aside[at - 1];
        }
        nmesh_aside[at] = own;
    }
}
/* Of the `n` in X4's rebuild list, in their order and each of one of the `kinds`, those whose kind `rests` are set aside. */
static void nmesh_list_aside(unsigned char *cache, const unsigned char *kinds, unsigned rests, unsigned n) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
    EnterCriticalSection(lock);
    unsigned char *head = *(unsigned char **)(cache + NMESH_LIST);
    unsigned char *node = head ? *(unsigned char **)head : NULL;
    for (unsigned i = 0; i < n && node && node != head; i++) {
        unsigned char *next = *(unsigned char **)node, *prev = *(unsigned char **)(node + 8);
        if ((rests >> kinds[i] & 1u) &&
            nmesh_set_aside(*(const uint64_t *)(node + 0x10), NMESH_IN_LIST, kinds[i], node)) {
            *(unsigned char **)prev = next;
            *(unsigned char **)(next + 8) = prev;
            --*(uint64_t *)(cache + NMESH_LIST_SIZE);
        }
        node = next;
    }
    LeaveCriticalSection(lock);
}
/* A rebuild goes back to the end of X4's list, and X4's thread is woken for it, as X4's own request does. */
static void nmesh_list_back(unsigned char *cache, unsigned char *node) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
    EnterCriticalSection(lock);
    unsigned char *head = *(unsigned char **)(cache + NMESH_LIST), *last = *(unsigned char **)(head + 8);
    *(unsigned char **)last = node;
    *(unsigned char **)(node + 8) = last;
    *(unsigned char **)node = head;
    *(unsigned char **)(head + 8) = node;
    ++*(uint64_t *)(cache + NMESH_LIST_SIZE);
    HANDLE wake = *(HANDLE *)(void *)(cache + NMESH_SEMAPHORE);
    if (wake) {
        ReleaseSemaphore(wake, 1, NULL);
    }
    LeaveCriticalSection(lock);
}
/* Under the lock: X4's thread takes nothing until the join opens: it has a plan in hand, or is at its wait. */
static int nmesh_stands_locked(void) {
    return nmesh_closed && (nmesh_held || nmesh_tstate == NS_PARKED || nmesh_tstate == NS_TAKE_WAIT);
}
/* It goes back: X4 wants its plan still, and the thing is there, in a sector with an owner, in one that had one, or in one of
 * everybody's. */
static int nmesh_goes_back(const unsigned char *cache, uint64_t id) {
    if (!nmesh_tree_has(cache + NMESH_WANTED, id)) {
        return 0;
    }
    if (nmesh_is_owned(id) || !nmesh_exists || nmesh_exists(id)) {
        return 1;
    }
    const int is_there = nmesh_is_there && nmesh_is_there(id);
    nmesh_asides_lost += is_there && nmesh_opened_off;
    nmesh_asides_opened += is_there && !nmesh_opened_off;
    return is_there && !nmesh_opened_off;
}
/* The one at `at` is set aside no longer: it goes back into this `set` of X4's, or into its list. 0: nobody wants it any more. */
static int nmesh_give_back(unsigned char *cache, unsigned at, unsigned set) {
    const uint64_t id = nmesh_aside[at].id;
    unsigned char *node = nmesh_aside[at].node;
    --nmesh_asides;
    memmove(nmesh_aside + at, nmesh_aside + at + 1, (nmesh_asides - at) * sizeof(*nmesh_aside));
    if (node) {
        nmesh_list_back(cache, node);
    } else if (nmesh_goes_back(cache, id)) {
        nmesh_ask_call(cache, id, 1, set);
    } else {
        ++nmesh_asides_dropped;
        return 0;
    }
    ++nmesh_asides_back;
    return 1;
}
/* The main thread, when a join is over: the plan that was left off in it (owned.h) is set aside, behind all others of this PC's
 * own. */
static void nmesh_cut_aside(unsigned char *cache) {
    EnterCriticalSection(&nmesh_lock);
    const uint64_t id = nmesh_cut_id;
    nmesh_cut_id = 0;
    LeaveCriticalSection(&nmesh_lock);
    if (id && !nmesh_set_aside(id, NMESH_LAST_SET, NMESH_OWN, NULL)) {
        nmesh_ask_call(cache, id, 1, NMESH_LAST_SET);
    }
}
/* Under the lock, in the join of step `tick`: whether everybody's plans are under way or wait. Of what every PC knows alike:
 * `has_gate`, some sector has an owner; `is_common`, one of everybody's waits; `is_busy`, X4's thread has one of them in hand. */
static void nmesh_turn_locked(uint64_t tick, int has_gate, int is_common, int is_busy) {
    if (nmesh_shut) {
        const int is_late = tick >= nmesh_shut + NMESH_AGREE_CAP;
        if (has_gate && !nmesh_opens && !is_late) {
            return;
        }
        const uint64_t steps = tick - nmesh_shut;
        nmesh_shut_steps += steps;
        nmesh_shut_most = steps > nmesh_shut_most ? steps : nmesh_shut_most;
        nmesh_shut_capped += has_gate && !nmesh_opens;
        nmesh_shut = 0;
        nmesh_common_run = 1;
    } else if (!has_gate) {
        nmesh_common_run = 1;
    } else if (nmesh_common_run) {
        nmesh_common_run = is_common || is_busy;
    } else if (is_common) {
        nmesh_shut = tick;
        nmesh_opens = 0;
        ++nmesh_shuts;
    }
}
/* The main thread: everybody's plans wait from step `tick` on. Which these are: of the `n` `ids` that wait, and of those set aside. */
static void nmesh_note_shut(uint64_t tick, const uint64_t *ids, const unsigned char *where,
                            const unsigned char *what, unsigned n) {
    memset(&nmesh_shut_by, 0, sizeof(nmesh_shut_by));
    nmesh_shut_by.step = tick;
    nmesh_shut_by.klass = WORLD_KEY_NONE;
    for (unsigned i = 0; i < n + nmesh_asides; i++) {
        const int waits = i < n;
        const uint64_t id = waits ? ids[i] : nmesh_aside[i - n].id;
        if ((waits ? what[i] : nmesh_aside[i - n].kind) != NMESH_COMMON || nmesh_shut_by.many++) {
            continue;
        }
        nmesh_shut_by.set = waits ? where[i] : nmesh_aside[i - n].set;
        nmesh_shut_by.key = world_identity_key(id, &nmesh_shut_by.klass);
        nmesh_shut_by.sector = nmesh_sector_of ? nmesh_sector_of(id) : 0;
        nmesh_shut_reopened += nmesh_exists && !nmesh_exists(id);
    }
}
/* The main thread, before the join of step `tick` opens. */
static void nmesh_in_turn(unsigned char *cache, uint64_t tick) {
    if (!nmesh_is_owned || !nmesh_ask_call || !nmesh_erase_call || nmesh_mode != NMESH_ASYNC) {
        return;
    }
    uint64_t ids[2 * NMESH_IDS];
    unsigned char where[NMESH_IDS], what[NMESH_IDS];
    const unsigned n = nmesh_waiting(cache, ids, where, NMESH_IDS);
    if (nmesh_nhurried) {
        for (unsigned i = 0; i < nmesh_asides; i++) {
            ids[n + i] = nmesh_aside[i].id;
        }
        nmesh_hurried_left(ids, n + nmesh_asides);
    }
    const int has_gate = nmesh_agreed == NMESH_APART && nmesh_has_owner && nmesh_has_owner();
    const int is_put_off = has_gate && nmesh_handed_rests && nmesh_handed_rests();
    const unsigned owned = 1u << NMESH_OWN | 1u << NMESH_HANDED | 1u << NMESH_HURRIES;
    const unsigned before_own = 1u << NMESH_COMMON | 1u << NMESH_HANDED | 1u << NMESH_HURRIES;
    unsigned kind, seen = 0; /* a bit for each kind of those that wait or are set aside */
    const uint64_t in_hand = nmesh_in_hand(&kind);
    /* While none of everybody's is under way the thread takes this PC's own alone. One of those holds no run, though its
     * sector may be open by now: the other PCs do not have it in hand. */
    if (in_hand != nmesh_own_in_hand) {
        nmesh_own_in_hand = nmesh_common_run ? 0 : in_hand;
    }
    for (unsigned i = 0; i < n; i++) {
        what[i] = (unsigned char)nmesh_turn_of(ids[i]);
        if (nmesh_is_in_hand(ids, where, i, in_hand, kind)) {
            what[i] = NMESH_GONE; /* it stays where it is */
        }
        seen |= 1u << what[i];
    }
    for (unsigned i = 0; i < nmesh_asides; i++) {
        nmesh_aside[i].kind = nmesh_turn_of(nmesh_aside[i].id);
        seen |= 1u << nmesh_aside[i].kind;
    }
    if (!has_gate && !nmesh_shut && !nmesh_asides && !(seen & owned)) {
        nmesh_common_run = 1;
        return;
    }
    const int is_common = seen >> NMESH_COMMON & 1u;
    const uint64_t runs = nmesh_shuts;
    EnterCriticalSection(&nmesh_lock);
    const int stands = nmesh_stands_locked();
    if (stands) {
        nmesh_turn_locked(tick, has_gate, is_common, in_hand != nmesh_own_in_hand);
    }
    /* A bit for each kind that does not have its turn; those of this PC alone, but for its rebuilds, have it one by one. */
    unsigned rests = nmesh_shut ? 1u << NMESH_COMMON : 0;
    rests |= has_gate && (nmesh_shut || nmesh_common_run) ? owned : 0;
    rests |= is_put_off ? 1u << NMESH_HANDED : 0;
    rests |= seen & before_own & ~rests ? 1u << NMESH_OWN : 0;
    LeaveCriticalSection(&nmesh_lock);
    if (nmesh_shuts != runs) {
        nmesh_note_shut(tick, ids, where, what, n);
    }
    if (!stands) {
        ++nmesh_aside_skipped;
        return;
    }
    unsigned first = n; /* of the rebuild list */
    for (unsigned i = 0; i < n; i++) {
        const int goes = rests >> what[i] & 1u;
        if (where[i] == NMESH_IN_LIST) {
            first = i < first ? i : first;
        } else if ((goes || what[i] == NMESH_OWN) && nmesh_set_aside(ids[i], where[i], what[i], NULL)) {
            CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(cache + NMESH_LIST_LOCK);
            EnterCriticalSection(lock);
            nmesh_erase_call(cache + NMESH_SETS + 0x40u * where[i], &ids[i]);
            LeaveCriticalSection(lock);
        }
    }
    nmesh_list_aside(cache, what + first, rests, n - first);
    if (is_put_off) {
        nmesh_sort_rebuilds();
    }
    for (unsigned i = 0; i < nmesh_asides;) {
        const unsigned own = nmesh_aside[i].kind;
        const int stays = (rests >> own & 1u) || (own == NMESH_OWN && !nmesh_aside[i].node);
        if (stays) {
            i++;
        } else {
            nmesh_give_back(cache, i, nmesh_aside[i].set);
        }
    }
    int is_free = !in_hand && !(rests >> NMESH_OWN & 1u);
    while (is_free && nmesh_next_aside() < nmesh_asides) {
        is_free = !nmesh_give_back(cache, nmesh_next_aside(), NMESH_LAST_SET);
    }
}
#ifdef X4_RUST_BRIDGE
/* What waits in X4's sets and its rebuild list, and behind that what is set aside: at most 2 * NMESH_IDS. */
static unsigned nmesh_all_waiting(unsigned char *cache, uint64_t *ids, unsigned char *where) {
    unsigned n = nmesh_waiting(cache, ids, where, NMESH_IDS);
    for (unsigned i = 0; i < nmesh_asides; i++) {
        ids[n] = nmesh_aside[i].id;
        where[n++] = (unsigned char)nmesh_aside[i].set;
    }
    return n;
}
/* `number` with one plan more that every PC asks for: its interior's key, and `where` it waits. One without a key has its runtime ID,
 * which is each PC's own: nobody can say that the others have the same. */
static uint64_t nmesh_lane_with(uint64_t number, uint64_t id, uint64_t where) {
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t key = world_identity_key(id, &klass);
    return nmesh_fnv(nmesh_fnv(nmesh_fnv(number, klass == WORLD_KEY_NONE ? id : key), klass), where);
}
/* The one at `a` is taken before that at `b`, one place before it: set by set, the lowest ID of each first, then the rebuild list as
 * it stands. */
static int nmesh_goes_first(uint64_t a, unsigned at_a, uint64_t b, unsigned at_b) {
    return at_a < at_b || (at_a == at_b && (at_a == NMESH_IN_LIST || a <= b));
}
/* One number of the plans under way that every PC asks for: the one in hand, when it was taken and when it is released, those
 * that wait, in the order X4's thread takes them, and whether everybody's are under way or wait. One that is set aside counts as in
 * its set: the others may have it there. This PC's own has no part in it: it stands aside, or is out of the way before one of these
 * is taken. One that hurries (owned.h) is released when it is built, each PC in a step of its own: that is never the same. Where
 * the number is the same on every PC, in one step, all later ones are taken and released in the same steps. 1: there is none.
 * The main thread, between two steps. */
static uint64_t nmesh_lane_number(unsigned char *cache) {
    uint64_t ids[2 * NMESH_IDS], number = 1;
    unsigned char where[2 * NMESH_IDS];
    const unsigned n = nmesh_all_waiting(cache, ids, where);
    for (unsigned i = 1; i < n; i++) {
        const uint64_t id = ids[i];
        const unsigned char set = where[i];
        unsigned at = i;
        for (; at && !nmesh_goes_first(ids[at - 1], where[at - 1], id, set); at--) {
            ids[at] = ids[at - 1];
            where[at] = where[at - 1];
        }
        ids[at] = id;
        where[at] = set;
    }
    EnterCriticalSection(&nmesh_lock);
    /* One it holds and has not begun, as the interior is busy, has neither step yet. */
    const int is_begun = nmesh_b.active && !nmesh_b.released, is_own = nmesh_b.owned && !nmesh_b.shared;
    const uint64_t in_hand = is_begun ? nmesh_b.id : nmesh_held && !nmesh_b.active ? nmesh_held_id : 0;
    const uint64_t take = is_begun ? nmesh_b.take : 0, release = is_begun ? nmesh_b.release : 0,
                   apart = is_begun && is_own ? (uint64_t)nmesh_b.t0.QuadPart : 0;
    const uint64_t turn = nmesh_shut << 1 | (unsigned)nmesh_common_run;
    LeaveCriticalSection(&nmesh_lock);
    int hurries = in_hand && nmesh_is_hurried(in_hand);
    if (in_hand && (!nmesh_is_owned(in_hand) || nmesh_shared_now(in_hand))) {
        number = nmesh_fnv(nmesh_fnv(nmesh_fnv(number, take), release), apart);
        number = nmesh_lane_with(number, in_hand, NMESH_IN_LIST + 1u);
    }
    for (unsigned i = 0; i < n; i++) {
        hurries |= nmesh_is_hurried(ids[i]);
        if (!nmesh_is_owned(ids[i]) || nmesh_shared_now(ids[i])) {
            number = nmesh_lane_with(number, ids[i], where[i]);
        }
    }
    if (hurries) {
        LARGE_INTEGER now;
        QueryPerformanceCounter(&now);
        number = nmesh_fnv(number, (uint64_t)now.QuadPart);
    }
    return number == 1 ? number : nmesh_fnv(number, turn);
}
/* This PC's row of the sectors that are handed over: for each interior its runtime ID, and one number of its key, the set it waits
 * in and how many rebuilds of it wait; 0: it has no key, and nobody can say who else has it. At most `room`; how many they are.
 * What hurries is no part of it, nor what is in hand: that hurries from now on, for the others may have it waiting. */
static uint32_t nmesh_row_of(unsigned char *cache, uint64_t *ids, uint64_t *marks, uint32_t room) {
    uint64_t all[2 * NMESH_IDS];
    unsigned char where[2 * NMESH_IDS];
    unsigned kind;
    const uint64_t in_hand = nmesh_in_hand(&kind);
    const unsigned n = nmesh_all_waiting(cache, all, where);
    uint32_t count = 0;
    if (in_hand) {
        nmesh_hurry(&in_hand, 1);
    }
    for (unsigned i = 0; i < n && count < room; i++) {
        unsigned set = NMESH_IN_LIST, rebuilds = 0, is_first = 1;
        for (unsigned at = 0; at < n; at++) {
            if (all[at] == all[i]) {
                is_first &= at >= i;
                rebuilds += where[at] == NMESH_IN_LIST;
                set = where[at] < set ? where[at] : set;
            }
        }
        if (is_first && nmesh_turn_of(all[i]) == NMESH_HANDED) {
            unsigned klass = WORLD_KEY_NONE;
            const uint64_t key = world_identity_key(all[i], &klass);
            const uint64_t mark = nmesh_fnv(nmesh_fnv(nmesh_fnv(nmesh_fnv(1, key), klass), set), rebuilds);
            ids[count] = all[i];
            marks[count++] = klass == WORLD_KEY_NONE ? 0 : mark | 1u;
        }
    }
    return count;
}
/* X4's cache, for perf/sector_owner/plans.rs; the main thread, between two steps. NULL: nothing of this module goes on. */
static unsigned char *nmesh_cache_now(void) {
    unsigned char *cache = NULL;
    const int is_on = nmesh_installed && nmesh_lock_ready && nmesh_is_owned;
    return is_on && read_local(X4P(NMESH_CACHE), &cache, 8) ? cache : NULL;
}
/* See nmesh_lane_number. */
static uint64_t nmesh_lane(void) {
    unsigned char *cache = nmesh_cache_now();
    return cache ? nmesh_lane_number(cache) : 1;
}
/* See nmesh_row_of. */
static uint32_t nmesh_row_told(uint64_t *ids, uint64_t *marks, uint32_t room) {
    unsigned char *cache = nmesh_cache_now();
    return cache ? nmesh_row_of(cache, ids, marks, room) : 0;
}
/* The interiors whose plans hurry and are not out yet: at most `room`; how many they are. */
static uint32_t nmesh_hurried_now(uint64_t *ids, uint32_t room) {
    unsigned char *cache = nmesh_cache_now();
    uint64_t all[2 * NMESH_IDS];
    unsigned char where[2 * NMESH_IDS];
    if (!cache) {
        return 0;
    }
    nmesh_hurried_left(all, nmesh_all_waiting(cache, all, where));
    const uint32_t n = nmesh_nhurried < room ? nmesh_nhurried : room;
    memcpy(ids, nmesh_hurried, n * sizeof(*ids));
    return n;
}
/* The interiors whose plans are not out yet: those that wait or are set aside, and the one in hand. One may be there more than
 * once. At most `room`; how many they are. */
static uint32_t nmesh_waiting_now(uint64_t *ids, uint32_t room) {
    unsigned char *cache = nmesh_cache_now();
    uint64_t all[2 * NMESH_IDS];
    unsigned char where[2 * NMESH_IDS];
    unsigned kind, n;
    if (!cache || !room) {
        return 0;
    }
    n = nmesh_all_waiting(cache, all, where);
    n = n < room ? n : room - 1u; /* the last place is for the one in hand */
    memcpy(ids, all, n * sizeof(*ids));
    const uint64_t in_hand = nmesh_in_hand(&kind);
    if (in_hand) {
        ids[n++] = in_hand;
    }
    return n;
}
#endif
