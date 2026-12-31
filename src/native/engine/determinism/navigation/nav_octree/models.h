/* Nav octrees, part: one object's parts for all objects of a model (Rust twin: models_track.rs).
 *
 * X4 keeps one octree for all objects of a model (its first macro) and flag; only a station has one of its own. Its
 * builder thread works that octree out from the object it takes first, the lowest runtime ID waiting at that moment.
 * Two PCs do not share that moment, and two ships of one model carry other engines, turrets and shields: the model's
 * octree was another one on each PC, for the rest of the session. Here a model's octree is worked out from the parts
 * of one object, the same on every PC: of the objects captured at the join that captures the model's first request,
 * the one with the lowest (class, portable key), whichever object the thread takes. The parts are a copy, so what
 * becomes of that object later changes nothing. Everything here is under the octree lock. */

#define NOCT_MODELS 4096u /* models with an octree, two flags each: X4 has some three hundred things big enough */
#define NOCT_MODEL_DEPTH 16u /* macros between an object's and the first of its model, at most */

/* What is known of a model beside its parts. */
typedef struct {
    unsigned klass; /* the class and portable key of the object its parts are from */
    unsigned own;   /* that object's record was this PC's own: no other PC has these parts */
    uint64_t portable;
    uint64_t key; /* that object's runtime ID and the flag */
    uint64_t content, cells; /* the octree's; 0 while it is not worked out here */
} noct_origin;
/* The models' parts. A key is the first macro's address and, in its lowest bit, the flag. */
static noct_snap noct_models[NOCT_MODELS];
static noct_origin noct_origins[NOCT_MODELS];
static unsigned noct_model_count;
/* The first macros of the objects the join is capturing, in the order of the queue; 0: not captured. */
static uint64_t noct_roots[NOCT_FRESH];
static uint64_t noct_settled; /* the tick after the last join whose captures are all in */
/* The request whose octree is being worked out, and its model: X4 asked for the model's octree and there was none.
 * X4 builds under one lock, so there is one at a time; a station's request never comes here. */
static uint64_t noct_model_request, noct_model_root;
/* Octrees worked out from a model's parts; of these, the ones X4's thread had taken another object for; octrees of a
 * model worked out from the parts of the object the thread took: no portable object asked for the model. */
static uint64_t noct_model_used, noct_model_other, noct_model_own;
static uint64_t noct_shown_sum; /* a number made of every octree the session showed: object, flag, content */

/* A test switch's number, 0 without it. The environment is read once. */
static unsigned noct_test_number(const char *name, volatile LONG *known) {
    LONG number = InterlockedCompareExchange(known, 0, 0);
    if (number < 0) {
        char text[16];
        const DWORD got = GetEnvironmentVariableA(name, text, sizeof(text));
        const unsigned long read = got && got < sizeof(text) ? strtoul(text, NULL, 10) : 0;
        number = read > 0x7fffffffu ? 0x7fffffff : (LONG)read;
        InterlockedExchange(known, number);
    }
    return (unsigned)number;
}
static volatile LONG noct_test_delay = -1, noct_test_old = -1; /* -1: not read */
/* Tests: X4MP_OCTREE_TEST_DELAY, how many milliseconds the builder thread sleeps before each request it takes, so that
 * it takes them in another order than another PC's thread does. No octree may differ for it. */
static void noct_test_sleep(void) {
    const unsigned delay = noct_test_number("X4MP_OCTREE_TEST_DELAY", &noct_test_delay);
    if (delay) {
        Sleep(delay);
    }
}
/* Tests: X4MP_OCTREE_TEST_OLD=1 works every octree out as before this file and the simulation's places, on every PC of
 * the test alike: the game that shows what they are for. */
static int noct_old_way(void) {
    return noct_test_number("X4MP_OCTREE_TEST_OLD", &noct_test_old) != 0;
}

static noct_snap *noct_snap_find(uint64_t key);
/* The first macro of an object's model; 0: none. */
static uint64_t noct_model_of(const unsigned char *object) {
    uint64_t at = 0, next = 0;
    if (!x4_component_read_macro_at(object, &at, 8)) {
        return 0;
    }
    for (unsigned depth = 0; depth < NOCT_MODEL_DEPTH && at; depth++) {
        if (!x4_macro_read_base_at((const unsigned char *)(uintptr_t)at, &next, 8)) {
            return 0;
        }
        if (!next) {
            return at;
        }
        at = next;
    }
    return 0;
}
/* The place of a model; NOCT_MODELS: not known. */
static unsigned noct_model_find(uint64_t model) {
    for (unsigned i = 0; i < noct_model_count; i++) {
        if (noct_models[i].key == model) {
            return i;
        }
    }
    return NOCT_MODELS;
}
/* The model's octree is gone: its next one is worked out from whoever asks first then. */
static void noct_model_forget(uint64_t model) {
    const unsigned i = noct_model_find(model);
    if (i == NOCT_MODELS) {
        return;
    }
    free(noct_models[i].parts);
    --noct_model_count;
    noct_models[i] = noct_models[noct_model_count];
    noct_origins[i] = noct_origins[noct_model_count];
    memset(&noct_models[noct_model_count], 0, sizeof(noct_models[0]));
    memset(&noct_origins[noct_model_count], 0, sizeof(noct_origins[0]));
}
/* Copy the parts of the model's object. */
static int noct_model_keep(unsigned i) {
    const noct_snap *from = noct_snap_find(noct_origins[i].key);
    noct_snap *model = &noct_models[i];
    if (!from) {
        return 0;
    }
    const size_t bytes = (size_t)from->count * NOCT_SNAP_ENTRY;
    unsigned char *parts = bytes ? malloc(bytes) : NULL;
    if (bytes && !parts) {
        return 0;
    }
    if (bytes) {
        memcpy(parts, from->parts, bytes);
    }
    model->parts = parts;
    model->count = from->count;
    memcpy(model->box, from->box, sizeof(model->box));
    model->state = NOCT_S_CAPTURED;
    return 1;
}
/* A join begins to capture at tick: until noct_models_settle an object captured now waits for its model's choice, also
 * in the second and later rounds of a joiner's first join, which stay at one tick. */
static void noct_models_open(uint64_t tick) {
    if (tick < noct_settled) {
        noct_settled = tick;
    }
}
/* A request of the joiner's own load the session has no record of. */
static int noct_join_is_extra(uint64_t key) {
    for (unsigned i = 0; i < noct_join_nextra; i++) {
        if (noct_join_extra[i] == key) {
            return 1;
        }
    }
    return 0;
}
/* Every object of this join is captured: each model without parts takes those of its lowest object. */
static void noct_models_settle(const uint64_t *keys, unsigned count, uint64_t tick) {
    const unsigned known = noct_model_count;
    for (unsigned at = 0; at < count && !noct_old_way(); at++) {
        const noct_snap *e = noct_roots[at] ? noct_snap_find(keys[at]) : NULL;
        if (!e || e->state != NOCT_S_CAPTURED) {
            continue;
        }
        const uint64_t model = noct_roots[at] | (keys[at] & 1u);
        unsigned i = noct_model_find(model), klass = WORLD_KEY_NONE;
        if (i < known || noct_join_is_extra(keys[at])) { /* the session's octree is not from a joiner's own request */
            continue;
        }
        const uint64_t portable = world_identity_key(keys[at] >> 1, &klass);
        if (klass == WORLD_KEY_NONE) {
            continue;
        }
        const noct_record *r = noct_find(keys[at]);
        const unsigned own = r && noct_is_own(r);
        if (i < NOCT_MODELS) { /* the lowest; one everybody asked for before this PC's own */
            const noct_origin *first = &noct_origins[i];
            if (first->own < own ||
                (first->own == own &&
                 (first->klass < klass || (first->klass == klass && first->portable <= portable)))) {
                continue;
            }
        } else if (noct_model_count < NOCT_MODELS) {
            i = noct_model_count++;
        } else {
            noct_fail("models_full");
            return;
        }
        noct_models[i] = (noct_snap){.key = model, .tick = tick, .state = NOCT_S_PENDING};
        noct_origins[i] = (noct_origin){.klass = klass, .own = own, .portable = portable, .key = keys[at]};
    }
    for (unsigned i = 0; i < noct_model_count; i++) {
        if (noct_models[i].state != NOCT_S_PENDING) {
            continue;
        }
        const noct_snap *from = noct_snap_find(noct_origins[i].key);
        if (i < known && (!from || from->state != NOCT_S_CAPTURED)) { /* told by an owner, and gone since (told.h) */
            ++noct_told_missing;
            noct_model_forget(noct_models[i].key);
            --i;
            continue;
        }
        if (!noct_model_keep(i)) {
            noct_fail("model_memory");
            return;
        }
    }
    noct_settled = tick + 1;
}
/* The model whose octree the request key is worked out for; 0: a station's own, or no such request. */
static uint64_t noct_model_building(uint64_t key) {
    return noct_model_root && noct_model_request == key ? noct_model_root | (key & 1u) : 0;
}
/* Whose parts an octree is worked out from: the model's, not known before the join's captures are all in, or the
 * object's own. */
enum {
    NOCT_FROM_MODEL,
    NOCT_FROM_WAIT,
    NOCT_FROM_OWN
};
/* The parts for the request key, whose own capture is own. */
static int noct_model_source(uint64_t key, const noct_snap *own, const noct_snap **parts) {
    const uint64_t model = noct_model_building(key);
    const unsigned i = model ? noct_model_find(model) : NOCT_MODELS;
    *parts = own;
    if (i < NOCT_MODELS) {
        *parts = &noct_models[i];
        return NOCT_FROM_MODEL;
    }
    return model && own && own->state == NOCT_S_CAPTURED && own->tick >= noct_settled ? NOCT_FROM_WAIT
                                                                                      : NOCT_FROM_OWN;
}
/* The own request key is worked out from parts no other PC has: 0 for a model whose parts are everybody's. */
static int noct_model_is_own(uint64_t key) {
    const uint64_t model = noct_model_building(key);
    const unsigned i = model ? noct_model_find(model) : NOCT_MODELS;
    return i == NOCT_MODELS || noct_origins[i].own;
}
/* Count an octree whose parts were put in for the request key. */
static void noct_model_count_use(uint64_t key) {
    const uint64_t model = noct_model_building(key);
    if (!model) {
        return;
    }
    const unsigned i = noct_model_find(model);
    if (i == NOCT_MODELS) {
        ++noct_model_own;
        return;
    }
    ++noct_model_used;
    if (noct_origins[i].key != key) {
        ++noct_model_other;
    }
}
/* The request key gave an octree with this content. */
static void noct_model_made(uint64_t key, uint64_t content, uint64_t cells) {
    const uint64_t model = noct_model_building(key);
    const unsigned i = model ? noct_model_find(model) : NOCT_MODELS;
    if (i < NOCT_MODELS) {
        noct_origins[i].content = content;
        noct_origins[i].cells = cells;
    }
}
/* X4 looked for the octree of the model root for the request key: it works it out now, or the request shows the one
 * there, whose content the row names as well. */
static void noct_model_looked(uint64_t key, uint64_t root, const void *octree) {
    if (!octree) {
        noct_model_request = key;
        noct_model_root = root;
        return;
    }
    const unsigned i = noct_model_find(root | (key & 1u));
    noct_record *r = noct_find(key);
    if (i < NOCT_MODELS && noct_origins[i].content && r && r->state == NOCT_R_REQUESTED) {
        r->content = noct_origins[i].content;
        r->cells = noct_origins[i].cells;
    }
}
/* An octree is shown: the same objects with the same contents in the same order on every PC. */
static void noct_model_shown(const noct_record *r) {
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t word[3] = {world_identity_key(r->key >> 1, &klass), r->key & 1u, r->content};
    for (unsigned i = 0; i < 3; i++) {
        noct_shown_sum = lockstep_mix(noct_shown_sum ^ word[i]);
    }
}
/* Forget every model (arming). */
static void noct_models_clear(void) {
    for (unsigned i = 0; i < noct_model_count; i++) {
        free(noct_models[i].parts);
    }
    memset(noct_models, 0, sizeof(noct_models));
    memset(noct_origins, 0, sizeof(noct_origins));
    noct_model_count = 0;
    noct_settled = noct_model_request = noct_model_root = 0;
    noct_model_used = noct_model_other = noct_model_own = noct_shown_sum = 0;
}
/* models=there/worked out from a model's parts/of these for another object/from an object's own, and trees=, equal on
 * every PC at the same step. */
static void noct_models_status(status_row *row) {
    if (!status_fits(row) || (!noct_old_way() && !noct_model_count)) {
        return;
    }
    const status_mark mark = status_mark_here(row);
    if (noct_old_way()) {
        status_uint(row, "old_way", 1);
    }
    if (noct_test_delay > 0) {
        status_uint(row, "test_delay", (unsigned)noct_test_delay);
    }
    status_key(row, "models");
    status_append_u64(row, noct_model_count);
    status_append_text(row, "/");
    status_append_u64(row, noct_model_used);
    status_append_text(row, "/");
    status_append_u64(row, noct_model_other);
    status_append_text(row, "/");
    status_append_u64(row, noct_model_own);
    status_hex64(row, "trees", noct_shown_sum);
    status_keep_whole(row, mark, 0);
}
