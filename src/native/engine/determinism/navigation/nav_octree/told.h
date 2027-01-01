/* Nav octrees, part: what an owner has in its sector, told before the sector is everybody's.
 *
 * X4 takes up to 6 seconds for one octree (MEASURED, eight logs), and asks for one only where a player is. So where two
 * players met, everybody had to wait for the octrees of what is there, the owner too: its own went (own.h).
 * Now the owner tells each one it has there as soon as it is built (perf/sector_owner/octrees.rs), and what is in it. In the
 * step of that record every PC gives it one number (noct_assign), as if all had asked for it in that step.
 * The owner keeps what it has. The others work theirs out from the parts of the same object, which are the same there as
 * long as nobody changed it; noct_told_unlike counts those that came out otherwise. Once all have one it shows, and every
 * PC knows that in the same step from the reports that go with the input. The sector waits for that before it is anybody
 * else's. One whose first object is gone all work out anew.
 * Main thread, between two steps, but for noct_assign's part. */

/* One of them. The layout is Rust's octrees.rs `Told`. */
typedef struct {
    uint64_t object;     /* its runtime ID on this PC; 0: it is not here */
    uint64_t origin;     /* that of the object its model's parts are from; 0: it has parts of its own */
    uint64_t content;    /* what is in it (noct_content); 0: all work it out anew */
    uint64_t portable;   /* the object's key and class, the same on every PC */
    uint32_t klass, flag; /* X4 has one with each flag (bit 0); bit 1: the model's first object is not here */
} noct_told;

/* This PC's own ones, by their request keys; how many. */
static uint32_t noct_told_own(uint64_t *keys, uint32_t room) {
    uint32_t n = 0;
    if (!noct_lock_ready || noct_mode != NOCT_AGREED) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    unsigned left = 0;
    for (unsigned i = 0; i < noct_own_count; i++) { /* those given up since fall out of the list */
        const uint64_t key = noct_own_keys[i];
        const noct_record *r = noct_find(key);
        if (!r || !noct_is_own(r)) {
            continue;
        }
        noct_own_keys[left++] = key;
        if (n < room) {
            keys[n++] = key;
        }
    }
    noct_own_count = left;
    LeaveCriticalSection(&noct_lock);
    return n;
}
/* What is to be told of the own one key: 1; 0: nothing, for all have it, or it is gone, or its object has no key; 2: it is not
 * built yet. */
static int32_t noct_told_about(uint64_t key, noct_told *out) {
    unsigned klass = WORLD_KEY_NONE;
    void *object = NULL;
    uint64_t root = 0;
    *out = (noct_told){.object = key >> 1, .portable = world_identity_key(key >> 1, &klass), .flag = (uint32_t)(key & 1u)};
    out->klass = klass;
    noct_lookup_original(&object, key >> 1);
    if (object) {
        root = noct_model_of(object);
        noct_object_release(object);
    }
    EnterCriticalSection(&noct_lock);
    const noct_record *r = noct_find(key);
    const int is_own = object && klass != WORLD_KEY_NONE && r && noct_is_own(r);
    const int is_built = is_own && noct_finished(r);
    const int at = is_built && r->octree ? noct_hidden_find(r->octree) : -1;
    const int is_told = at >= 0 && noct_hidden[at].due == NOCT_OWN;
    if (is_told && r->content) {
        const unsigned i = root ? noct_model_find(root | (key & 1u)) : NOCT_MODELS;
        out->content = r->content;
        if (i < NOCT_MODELS && noct_origins[i].content == r->content) { /* a station's model has none */
            out->origin = noct_origins[i].key >> 1;
        }
    }
    LeaveCriticalSection(&noct_lock);
    return is_told ? 1 : is_own && !is_built ? 2 : 0;
}
/* This PC has it, with the same in it: it waits for its number from now on, and stays where it is. Under the lock. */
static int noct_told_keeps(uint64_t key, uint64_t content) {
    noct_record *r = noct_find(key);
    if (!content || !r || !noct_is_own(r) || !noct_finished(r) || !r->octree || r->content != content) {
        return 0;
    }
    const int at = noct_hidden_find(r->octree);
    if (at < 0 || noct_hidden[at].due != NOCT_OWN) {
        return 0;
    }
    noct_hidden[at].due = r->due = NOCT_NEVER;
    for (unsigned i = 0; i < noct_model_count; i++) {
        if (noct_origins[i].own && noct_origins[i].content == content) {
            noct_origins[i].own = 0;
        }
    }
    return 1;
}
/* What this PC has under the request key goes, its own and everybody's. */
static void noct_told_drop_with(unsigned char *cache, uint64_t key) {
    noct_own_give(cache, key);
    EnterCriticalSection(&noct_lock);
    noct_record *r = noct_find(key);
    const int is_old = r != NULL;
    if (is_old) { /* the owner has thrown this one away since all had it */
        noct_own_forget(r);
        noct_show(NULL, key);
    }
    LeaveCriticalSection(&noct_lock);
    if (is_old) {
        (noct_own_take_test ? noct_own_take_test : (noct_take_fn)(void *)(X4P(NOCT_TAKE_OUT)))(
                cache,
                cache + (key & 1u ? X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT_FLAG1 : X4_OFF_NAV_OCTREE_CACHE_BY_OBJECT),
                key >> 1);
    }
}
/* The octree is worked out anew here: what this PC has goes, and the model's parts are to be those of the origin.
 * is_late: it gets no number. */
static void noct_told_anew(unsigned char *cache, const noct_told *own, int is_late) {
    const uint32_t flag = own->flag & 1u;
    const uint64_t key = own->object * 2 + flag;
    noct_told_drop_with(cache, key);
    uint64_t root = 0;
    void *from = NULL;
    if (own->origin) {
        noct_lookup_original(&from, own->origin);
        if (from) {
            root = noct_model_of(from);
            noct_object_release(from);
        }
    }
    EnterCriticalSection(&noct_lock);
    noct_told_missing += (own->flag & 2u) || (own->origin && !from);
    const uint64_t model = root ? root | flag : 0;
    if (model && noct_model_count < NOCT_MODELS && noct_model_find(model) == NOCT_MODELS) {
        unsigned klass = WORLD_KEY_NONE;
        const uint64_t portable = world_identity_key(own->origin, &klass);
        noct_models[noct_model_count] = (noct_snap){.key = model, .state = NOCT_S_PENDING};
        noct_origins[noct_model_count++] =
                (noct_origin){.klass = klass, .portable = portable, .key = own->origin * 2 + flag};
        noct_snap_note(own->origin, flag);
    }
    noct_note_request(own->object, flag);
    noct_snap_note(own->object, flag);
    if (is_late) {
        --noct_requested; /* that one counts what gets a number */
        noct_told_late(key);
    }
    LeaveCriticalSection(&noct_lock);
    (noct_join_request_test ? noct_join_request_test : (noct_request_fn)(void *)(X4P(NOCT_REQUEST)))(
            cache, own->object, flag);
}
/* Every PC in the same step: these get a number at the next join. What shows here since it was told before goes: when the
 * sector opens and nobody has proved that all have it, they are told once more, and all build it anew. */
static void noct_tell_with(unsigned char *cache, const noct_told *all, uint32_t count) {
    if (!noct_installed || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return;
    }
    for (uint32_t i = 0; i < count; i++) {
        const noct_told *own = &all[i];
        const uint32_t flag = own->flag & 1u;
        const uint64_t key = own->object ? own->object * 2 + flag : 0;
        EnterCriticalSection(&noct_lock);
        if (noct_named_count >= NOCT_NAMED) {
            noct_fail("named_full");
            LeaveCriticalSection(&noct_lock);
            return;
        }
        (void)noct_was_absent(own->portable, own->klass, flag);
        if (!key) {
            if (noct_absent_count == NOCT_ABSENTS) { /* the oldest goes: it would only be asked for once too often */
                memmove(noct_absents, noct_absents + 1, --noct_absent_count * sizeof(*noct_absents));
            }
            noct_absents[noct_absent_count++] =
                    (noct_fresh_entry){.key = flag, .portable = own->portable, .klass = own->klass};
        }
        noct_named[noct_named_count++] =
                (noct_fresh_entry){.key = key ? key : flag, .portable = own->portable, .klass = own->klass};
        /* The model's first object has died on the way: the others build it of other parts, and so does this PC. */
        const int keeps = key && !(own->flag & 2u) && noct_told_keeps(key, own->content);
        ++noct_told_all;
        noct_told_kept += keeps;
        noct_told_absent += !key;
        noct_requested += keeps || !key; /* as on the PCs that ask for it now */
        noct_told_was[noct_told_all % NOCT_NAMED] = (noct_told_content){key, key ? own->content : 0};
        LeaveCriticalSection(&noct_lock);
        if (key && !keeps) {
            noct_told_anew(cache, own, 0);
        }
    }
}
static void noct_tell(const noct_told *all, uint32_t count) {
    unsigned char *cache = NULL;
    if (count && read_local(X4P(NOCT_CACHE), &cache, 8) && cache) {
        noct_tell_with(cache, all, count);
    }
}
/* Has this PC what was told, for everybody, before the sector is everybody's? 1: yes, or its object is not here. 0: no.
 * how 1: what is missing is built, and shows when it is there: its object came only behind the record, or it has changed since
 * all had it. Nobody asks for a number for it (noct_assign): all have one, or all lack it alike.
 * how 2, on the owner's PC: X4 is asked for it as if somebody there needed it, and then it is told again. */
static int32_t noct_told_has_with(unsigned char *cache, const noct_told *own, int32_t how) {
    const uint32_t flag = own->flag & 1u;
    const uint64_t key = own->object * 2 + flag;
    if (!own->object || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return 1;
    }
    EnterCriticalSection(&noct_lock);
    const noct_record *r = noct_find(key);
    const int is_own = r && noct_is_own(r);
    const int has = r && !is_own &&
                    (r->index != NOCT_LATE || r->state == NOCT_R_VISIBLE || noct_waits_for_other(r, 0));
    const int asks = how == 2 && !r;
    if (asks) {
        noct_note_request_of(own->object, flag, 1);
        noct_snap_note(own->object, flag);
    }
    const int keeps = how == 1 && is_own && !(own->flag & 2u) && noct_told_keeps(key, own->content);
    if (keeps) {
        noct_told_late(key);
    }
    LeaveCriticalSection(&noct_lock);
    if (asks) {
        (noct_join_request_test ? noct_join_request_test : (noct_request_fn)(void *)(X4P(NOCT_REQUEST)))(
                cache, own->object, flag);
    }
    if (how == 1 && (!r || is_own) && !keeps) {
        noct_told_anew(cache, own, 1);
    }
    return has;
}
static int32_t noct_told_has(const noct_told *own, int32_t how) {
    unsigned char *cache = NULL;
    return !read_local(X4P(NOCT_CACHE), &cache, 8) || !cache || noct_told_has_with(cache, own, how);
}
/* What is in the one this PC has of a told one: what was told, but in one it built since without a number what came out. */
static uint64_t noct_told_content_here(const noct_told *own) {
    uint64_t content = own->content;
    if (!own->object || !noct_lock_ready) {
        return content;
    }
    EnterCriticalSection(&noct_lock);
    const noct_record *r = noct_find(own->object * 2 + (own->flag & 1u));
    if (r && !noct_is_own(r) && r->index == NOCT_LATE && r->content) {
        content = r->content;
    }
    LeaveCriticalSection(&noct_lock);
    return content;
}
/* How many numbers were given, and up to which all are shown: the same on every PC behind each step. How many objects
 * kept their octrees here when they left the physics. And looks in a sector that flies: for this PC's own ones, and for one
 * it alone lacks. Requests the builder thread dropped, for nobody wanted them any more, and octrees worked out without a
 * record: such a one shows on this PC alone. And this PC's own stations that waited while their sector was looked at.
 * Requests the builder thread took out of X4's order (turns.h): for a sector that waits, and for this PC's report; and this
 * PC's reports that could not tell of every number. Numbers given in the looks of all at a station, the same on every PC; and
 * those of them for which this PC worked nothing out (shapes.h). */
static void noct_told_numbers(uint64_t out[13]) {
    out[0] = noct_next_index;
    out[1] = noct_shown_index;
    out[2] = noct_own_stays;
    out[3] = noct_own_unseen;
    out[4] = noct_own_lacked;
    out[5] = noct_left_dropped;
    out[6] = noct_unrecorded;
    out[7] = noct_shape_rested;
    out[8] = noct_first_taken;
    out[9] = noct_oldest_taken;
    out[10] = noct_reports_short;
    out[11] = noct_stays_all + noct_looks_renewed;
    out[12] = noct_stays_all;
}
/* What this PC has of the octree a station has for itself, with this flag. 0: none that is everybody's; 1: it shows, and
 * out->content is what is in it; 2: everybody's, and it does not show yet; -1: nobody can ask for it, the station has no key. */
static int32_t noct_told_stands(uint64_t id, uint32_t flag, noct_told *out) {
    unsigned klass = WORLD_KEY_NONE;
    *out = (noct_told){.object = id, .portable = world_identity_key(id, &klass), .flag = flag & 1u};
    out->klass = klass;
    if (klass == WORLD_KEY_NONE || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return -1;
    }
    int32_t stands = 0;
    EnterCriticalSection(&noct_lock);
    const noct_record *r = noct_find(id * 2 + (flag & 1u));
    if (r && !noct_is_own(r)) {
        stands = r->state == NOCT_R_VISIBLE ? 1 : 2;
        out->content = stands == 1 ? r->content : 0;
    }
    LeaveCriticalSection(&noct_lock);
    return stands;
}
/* The request keys of everybody's that do not show yet and are asked for here; how many. */
static uint32_t noct_told_waits(uint64_t *keys, uint32_t room) {
    uint32_t n = 0;
    if (!noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    for (uint64_t i = noct_shown_index; i < noct_next_index && n < room; i++) {
        const noct_order_entry *e = noct_entry(i);
        const noct_record *r = e->shown ? NULL : noct_find(e->key);
        if (r && r->gen == e->gen) {
            keys[n++] = e->key;
        }
    }
    LeaveCriticalSection(&noct_lock);
    return n;
}
/* Every PC in the same step, a moment after a sector has opened: all ask for the station's octree with this flag, whatever they
 * have of it, and the next join gives it one number on every PC. */
static void noct_told_ask_with(unsigned char *cache, uint64_t id, uint32_t flag) {
    const noct_told own = {.object = id, .flag = flag & 1u};
    if (id && noct_installed && noct_lock_ready && noct_mode == NOCT_AGREED && !noct_apart) {
        noct_told_anew(cache, &own, 0);
    }
}
static void noct_told_ask(uint64_t id, uint32_t flag) {
    unsigned char *cache = NULL;
    if (read_local(X4P(NOCT_CACHE), &cache, 8) && cache) {
        noct_told_ask_with(cache, id, flag);
    }
}
/* Every PC in the step a sector opens without a proof: nobody has one of the station any more. */
static void noct_told_drop(uint64_t id, uint32_t flag) {
    unsigned char *cache = NULL;
    if (id && noct_installed && noct_lock_ready && noct_mode == NOCT_AGREED && !noct_apart &&
        read_local(X4P(NOCT_CACHE), &cache, 8) && cache) {
        noct_told_drop_with(cache, id * 2 + (flag & 1u));
    }
}
/* Every PC in the same step, a moment after a sector has opened: the next join looks at the parts of the station once more,
 * whether X4 asked this PC for that or not (octrees.rs `ask_all`). 1: there is a copy to hold them against. flag, bit 1: it gets
 * a number on every PC, whatever this one finds (shapes.h). */
static int32_t noct_told_look(uint64_t id, uint32_t flag) {
    if (!id || !noct_lock_ready || noct_mode != NOCT_AGREED || noct_apart) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    noct_shape *s = noct_shape_find(id * 2 + (flag & 1u));
    if (s) {
        noct_shape_asks += !s->asked;
        s->asked = 1;
        s->all_look |= (flag >> 1) & 1u;
    } else if (flag & 2u) {
        noct_shape_stays(id * 2 + (flag & 1u));
    }
    LeaveCriticalSection(&noct_lock);
    return s != NULL;
}
#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/octrees.rs Doors: what each does stands there. */
typedef struct {
    uint32_t (*own)(uint64_t *keys, uint32_t room);
    int32_t (*about)(uint64_t key, noct_told *out);
    void (*tell)(const noct_told *all, uint32_t count);
    void (*numbers)(uint64_t *out);
    int32_t (*has)(const noct_told *own, int32_t how);
    uint64_t (*content)(const noct_told *own);
    int32_t (*stands)(uint64_t id, uint32_t flag, noct_told *out);
    uint32_t (*waits)(uint64_t *keys, uint32_t room);
    void (*ask)(uint64_t id, uint32_t flag);
    void (*drop)(uint64_t id, uint32_t flag);
    int32_t (*look)(uint64_t id, uint32_t flag);
    void (*first)(const uint64_t *keys, uint32_t count);
} noct_told_doors;
extern void x4sown_octrees_by(const noct_told_doors *doors);
static void noct_told_open(void) {
    static const noct_told_doors doors = {.own = noct_told_own,
                                          .about = noct_told_about,
                                          .tell = noct_tell,
                                          .numbers = noct_told_numbers,
                                          .has = noct_told_has,
                                          .content = noct_told_content_here,
                                          .stands = noct_told_stands,
                                          .waits = noct_told_waits,
                                          .ask = noct_told_ask,
                                          .drop = noct_told_drop,
                                          .look = noct_told_look,
                                          .first = noct_told_first};
    x4sown_octrees_by(&doors);
}
#else
static void noct_told_open(void) { /* a program without the Rust library: nobody owns a sector */
    (void)noct_told_own;
    (void)noct_told_about;
    (void)noct_tell;
    (void)noct_told_numbers;
    (void)noct_told_has;
    (void)noct_told_content_here;
    (void)noct_told_stands;
    (void)noct_told_waits;
    (void)noct_told_ask;
    (void)noct_told_drop;
    (void)noct_told_look;
    (void)noct_told_first;
}
#endif
