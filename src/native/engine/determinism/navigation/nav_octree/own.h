/* Nav octrees, part: what is this PC's own while a sector has an owner.
 *
 * Where one PC works a sector out (perf/sector_owner, the rule 'near') only its owner has a player there, so only its
 * owner needs the octrees of what is there. The PCs counted them by a running number, and that holds only while all ask
 * for the same: the owner waited for good for the others, who never asked. Its ships docked without them, and the small
 * traffic of a station did not begin.
 * So what is asked for in such a sector is that PC's own (NOCT_OWN): it has no number, nobody waits for it, and a look in
 * a sector with an owner sees it as soon as it is there. A look in a sector that is everybody's does not see it.
 * WHILE THE SECTOR IS HANDED OVER IN FLIGHT (perf/sector_owner/flies.rs) it has its owner still, but every PC works out what
 * flies there, and so does the owner alone in its last turns, which the others fly later. A builder thread is through by
 * the clock. MEASURED (near03-meet): both PCs had asked for a station part's octree right before, a ship asked in each step
 * for a way round it, and one PC had the octree 13 steps before the other: the ship turned off 13 steps earlier there, and
 * the game parted. So there a look sees what all have agreed on, and nobody's own (noct_whose, hooks.h noct_get_with).
 * When everybody asks for one of these, the PC that has it gives it up at the next join, the one at which the request gets
 * its number on every PC: the octree and, for one all objects of a model share, the model's parts and all own records of
 * it. It is asked for like a new one, so every PC works it out from the parts of the same object at the same step.
 * An own one can be of parts everybody has (hooks.h noct_octree_with): it is hidden like everybody's then, but its record
 * is this PC's own and has no number. MEASURED (s2-0552h-25-ring): in 2,664 all asked for such an object's octree; one PC found
 * a hidden one and asked for no number, the other got one. From then on the numbers stood for other octrees on the two, a
 * station's showed 108 steps apart, and in 2,973 a ship flew another way. So it is met like the rest (noct_own_shared_met).
 * A joiner gets none of them: every PC gives up its own before the package is made (noct_own_out).
 * WHAT ALL HAD AGREED ON BEFORE the sector had an owner: X4 throws an octree away when its object leaves the physics, and on
 * the PCs that do not work the sector out any more everything there does, while its owner keeps what he has. When the others
 * came back X4 asked there for new ones, two numbers a station on those PCs alone, and from then on the numbers parted for
 * good (requested= and assigned= unlike). MEASURED in three games: the thrown away ones, on one PC alone, in the step it lost
 * the sector. So they stay, with their numbers (hooks.h noct_stays), whoever has the sector and however often that changes.
 * One can still go on one PC alone, for a station changes while nobody else is near. So before a sector is everybody's again
 * each PC says what it has of all stations there (told.h noct_told_stands), and if that is not the same all throw them away.
 * What a station has none of, all ask for in one step, a moment after the opening: X4 asks when the station comes into the
 * physics, and where the owner was near already it does not (octrees.rs `settle`).
 * Not covered: until all have built it a station has none, some seconds, where a sector is everybody's again. */

static noct_take_fn noct_own_take_test; /* tests only */

/* X4's map with the model's octree (the model's lowest bit is the flag), and that octree; NULL: none. */
static unsigned char *noct_own_map(unsigned char *cache, uint64_t model) {
    return cache + (model & 1u ? X4_OFF_NAV_OCTREE_CACHE_BY_ROOT_FLAG1 : X4_OFF_NAV_OCTREE_CACHE_BY_ROOT);
}
static void *noct_own_tree(unsigned char *cache, uint64_t model) {
    CRITICAL_SECTION *maps = (CRITICAL_SECTION *)(cache + X4_OFF_NAV_OCTREE_CACHE_MAPS_LOCK);
    void *octree = NULL;
    EnterCriticalSection(maps);
    const unsigned char *node = noct_tree_node(noct_own_map(cache, model), model & ~1ull);
    if (node) {
        created_read(node + X4_OFF_X4_TREE_NODE_VALUE, &octree, 8);
    }
    LeaveCriticalSection(maps);
    return octree;
}
/* The builder thread has taken this request and is not through with it. An object has two octrees, one with each flag, and
 * each is asked for by itself. Under the lock. */
static int noct_holds(uint64_t key) {
    return noct_held && noct_held_id * 2 + (noct_held_flag & 1u) == key;
}
/* An own record goes, with its parts. If the builder thread has its request, nothing comes of that: it is dropped like the
 * request of an object that changed, or its build is thrown away when it is through. Not so when the thread has the other
 * octree of the object: X4 has no request for that one any more, so thrown away it would never come, and everybody waits
 * for it. MEASURED (docks10-meet; the same standstill in docks09-meet and hl10-near): one PC threw a station's octree away
 * because its owner told the other one 28 steps later. No PC showed it from then on, and the station's sector opened 1,220
 * steps after its hand-over without one look at its ships. noct_own_spared counts them.
 * A request the thread has not taken yet stays in X4's queue, for we throw away our record alone. MEASURED (loop3-0550f): the
 * queue of one PC was some hundred steps behind, a sector opened without a proof and all threw away what they had there, and
 * then that PC's thread worked out three stations' octrees nobody had a record of. Such a one shows at once, on that PC
 * alone. 300 steps later a player came to that station: two PCs asked for its octree and gave a number, the third had one. From
 * then on every number stood for another station there, and in 2,469 the small traffic of a zone, with its police ships,
 * began four steps later on that PC. So the thread drops such a request when it comes to it (noct_unwanted), unless somebody
 * has asked again. Under the lock. */
static void noct_own_forget(noct_record *r) {
    const uint64_t key = r->key;
    noct_snap *e = noct_snap_find(key);
    if (noct_building == key) {
        noct_building = 0;
    }
    noct_own_spared += noct_held && noct_held_id == key >> 1 && !noct_holds(key);
    if (noct_holds(key)) {
        ++noct_serial;
        noct_invals[noct_inval_count % NOCT_INVALS] = (noct_inval){key >> 1, noct_serial};
        ++noct_inval_count;
    }
    if (r->state == NOCT_R_REQUESTED && !noct_holds(key)) {
        noct_left[noct_left_count++ % NOCT_LEFT] = key;
    }
    noct_erase(r);
    if (e) {
        noct_snap_erase(e);
    }
    noct_shape_drop(key); /* the next one's parts are copied anew */
    ++noct_own_given;
}
/* What this PC has of its own for the request key goes: the object's octree, and the one all objects of its model share,
 * with the model's parts and every own record that shows it. Main thread, between two steps. */
static void noct_own_give(unsigned char *cache, uint64_t key) {
    const noct_take_fn take = noct_own_take_test ? noct_own_take_test : (noct_take_fn)(void *)(X4P(NOCT_TAKE_OUT));
    void *object = NULL;
    uint64_t model = 0;
    noct_lookup_original(&object, key >> 1);
    if (object) {
        const uint64_t root = noct_model_of(object);
        noct_object_release(object);
        model = root ? root | (key & 1u) : 0;
    }
    const void *octree = model ? noct_own_tree(cache, model) : NULL;
    EnterCriticalSection(&noct_lock);
    noct_record *r = noct_find(key);
    if (r && noct_is_own(r)) {
        noct_own_forget(r);
    }
    const int at = octree ? noct_hidden_find(octree) : -1;
    const int shared = at >= 0 && noct_hidden[at].due == NOCT_OWN;
    unsigned known = model ? noct_model_find(model) : NOCT_MODELS;
    if (shared || (known < NOCT_MODELS && noct_origins[known].own)) {
        known = NOCT_MODELS;
        const uint64_t held = noct_held_id * 2 + (noct_held_flag & 1u);
        noct_model_forget(model);
        ++noct_own_given; /* whoever works one out from those parts now is done too late */
        if (noct_held && noct_model_building(held) == model && (r = noct_find(held)) && noct_is_own(r)) {
            noct_own_forget(r); /* the thread works it out from the parts no other PC has */
        }
    }
    for (unsigned i = 0; shared && i < NOCT_RECORDS; i++) {
        while (noct_is_own(&noct_records[i]) && noct_records[i].octree == octree) {
            noct_own_forget(&noct_records[i]); /* the next one of its chain may move here */
        }
    }
    if (shared) {
        noct_show(octree, NOCT_NEVER);
    }
    /* What is hidden under the key: this PC's own goes, but not while the thread has yet to put it into X4's map: whoever asks
     * then finds it hidden, and it goes at the next join. One of everybody's parts waits for their number, under the key of
     * the object the parts are from. */
    int built = 0;
    for (unsigned i = noct_hidden_count; i-- > 0;) {
        if (noct_hidden[i].key != key) {
            continue;
        }
        if (noct_hidden[i].due == NOCT_OWN && !noct_holds(key)) {
            built = 1;
            noct_hidden_drop(i);
        } else if (noct_hidden[i].due == NOCT_NEVER && known < NOCT_MODELS) {
            noct_hidden[i].key = noct_origins[known].key;
        }
    }
    LeaveCriticalSection(&noct_lock);
    if (built) { /* of a ship's X4 has none here, and does nothing */
        take(cache,
             cache + (key & 1u ? X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT_FLAG1 : X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT),
             key >> 1);
    }
    if (shared) {
        take(cache, noct_own_map(cache, model), model & ~1ull);
    }
}
/* Each join, before its captures: what everybody asked for since the last one. The other PCs asked X4 in the step, the one
 * that had its own does it here, and on all of them the request gets its number at this join. */
static void noct_own_join(unsigned char *cache) {
    static uint64_t keys[NOCT_MEETS];
    if (!noct_own_opened && !noct_meet_count) {
        return; /* there never was one */
    }
    EnterCriticalSection(&noct_lock);
    const unsigned met = noct_meet_count, fresh = noct_fresh_count;
    memcpy(keys, noct_meets, met * sizeof(*keys));
    noct_meet_count = 0;
    LeaveCriticalSection(&noct_lock);
    for (unsigned i = 0; i < fresh; i++) { /* another object of the model has asked for this PC alone */
        noct_own_give(cache, noct_fresh[i]);
    }
    for (unsigned i = 0; i < met; i++) {
        const uint64_t id = keys[i] >> 1;
        const uint32_t flag = (uint32_t)(keys[i] & 1u);
        noct_own_give(cache, keys[i]);
        EnterCriticalSection(&noct_lock);
        noct_note_request(id, flag);
        noct_snap_note(id, flag);
        LeaveCriticalSection(&noct_lock);
        (noct_join_request_test ? noct_join_request_test : (noct_request_fn)(void *)(X4P(NOCT_REQUEST)))(cache, id, flag);
    }
}
/* Before a joiner's package is made, on every PC: what is there and its own goes. What it has only asked for stays its
 * own. */
static void noct_own_out(unsigned char *cache) {
    memset(noct_order_told, 0, sizeof(noct_order_told)); /* who joins does not know them */
    for (unsigned i = 0; noct_own_opened && i < NOCT_RECORDS; i++) {
        for (;;) {
            EnterCriticalSection(&noct_lock);
            const noct_record *r = &noct_records[i];
            const uint64_t key = noct_is_own(r) && r->state != NOCT_R_REQUESTED ? r->key : 0;
            LeaveCriticalSection(&noct_lock);
            if (!key) {
                break;
            }
            noct_own_give(cache, key);
        }
    }
}
