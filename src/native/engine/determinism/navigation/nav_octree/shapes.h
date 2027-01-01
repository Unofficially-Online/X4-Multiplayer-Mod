/* Nav octrees, part: the shapes of the objects that have an octree of their own, which are the stations.
 *
 * X4 asks for a station's octree again whenever one of its modules or parts comes or goes near a player, and puts the new
 * one in the old one's place when its thread is done with it, on each PC at another moment. That thread works from the
 * copy of the parts taken at the first request, so the new octree was the old one once more: no PC parted from it, but no
 * ship ever found its way by what the station had gained or lost, and a PC that loaded later had another shape than the
 * others.
 * So, while the PCs agree on their octrees, X4 is not asked at once. At the next join every PC compares which parts the
 * station has with those of its copy. If they are the same nothing is worked out. If not, the parts are copied anew, X4 is
 * asked, and the station's request gets a number like a first one; until every PC has the new octree and says so, everybody
 * finds the old one, which we hold: X4 keeps an octree somebody holds, and frees it in a later frame (0x1092e80) when
 * nobody does. In the agreed step all change over. What comes or goes meanwhile is looked at when that octree shows.
 * Where a part is does not count, only the row tells of it (moved=): modules do not move, but some have a part that turns.
 * That one is elsewhere in every step, and whether two PCs, one of which has loaded, see it at the same place is not known;
 * a PC that alone worked out a new octree would part from the numbers of the others, and the game would end.
 * A PC that loads in takes its copy from the station as it is at that step, so every PC of the session looks at all its
 * stations there (noct_shapes_leave): one that is not as in its copy, or whose new octree is still to come, has none from
 * that step on, on every PC, until the new one is agreed on.
 * The NAV_OCTREE row:
 *   shapes=  stations' octrees, two to a station : of these shown : asked for again : the parts were as in the copy : they
 *            were not : put in the place of a shown one : of these with another content : the step of the last one
 *   now=     a number made of all that are shown, station, flag and content, whatever their order
 *   renewed= worked out anew, the parts were others : of these in force : had none from a late join on : had no old one to
 *            go on with, which must be 0
 *   alone=   worked out anew in a sector this PC works out by itself (this PC's own)
 *   rested=  asked for again in such a sector while it was looked at: it waited for the others (this PC's own)
 *   moved=   the parts were as in the copy, but not all of them where they were then (this PC's own)
 *   look_us= what collecting the parts once more has cost the main thread : the longest one (this PC's own)
 *   copies=  a number made of the names of the parts in the copies of all that are shown. Where now= is the same on
 *            two PCs this has to be, too, or the next look gives a station new numbers on one of them alone: every later
 *            octree then shows at other steps there, and a PC waits for ever for a number nobody else has (MEASURED,
 *            walk543-0595w7)
 *   other=   the last look in everybody's sector that found other parts: key.flag : step : parts in the copy : parts now :
 *            what one of the two has alone, + the station, - the copy, with the end of its name; ~ more than one part
 * Where one PC works a sector out it renews its stations' octrees alone, and tells them like its others (told.h).
 * X4 asks at other times on each PC there, so a moment after such a sector was opened all look at all its stations
 * (noct_told_look).
 * FROM ITS HAND-OVER ON THE OWNER WAITS LIKE THE OTHERS (NOCT_RESTS). Each PC says once what it has of the stations, and
 * where that is the same the sector opens as proved. MEASURED (jumps54-far-b): player 1 jumped to a station in player 2's
 * sector, X4 asked for its octrees again, and behind his word player 2's PC found other parts and renewed them alone. The
 * sector opened in 8,410: one PC found the old octree, the other a hidden one of its own, and in 8,421 X4 began the station's
 * small traffic on the first PC alone, 41 ships with everybody's numbers.
 * THAT LOOK GIVES EVERY STATION A NUMBER, ON EVERY PC (row 546), also where the parts are as in the copy. One PC's copy can be
 * of other parts than the others': it alone worked that octree out anew and gave it a number, and from then on each number
 * meant another octree on that PC than on the rest (MEASURED: walk543-0595w7, and r60on-dayCr-0595w22-1, where the two of one
 * station then showed 20 steps apart, the other way round on each PC, and three police ships flew off on one of them alone).
 * The number of one that stays as it is has nothing to wait for: it is done here at once (agreed.h noct_index_done), and
 * nothing is worked out or hidden for it. Who did find other parts works its octree out, and all change over in the step in
 * which everybody has it, as ever.
 * While no far sector is another PC's, now=, renewed= and all of shapes= but the last three are the same on every PC in
 * the same step. The last three are this PC's own: an octree its builder thread made twice takes the place of its twin;
 * the middle one is 0 while the PCs agree on their octrees. BEHIND A LATE JOIN COMPARE now= ONLY: the counts of the PC
 * that joined begin at 0, the others' go on; and a station with a part that turns may have another content there.
 * Everything here is under the octree lock but where it says otherwise. C only: the Rust module has no such part. */

#define NOCT_SHAPES 1024u
/* X4's question to an object whether its octree is its own (0x1093000 asks it before it looks for the model's). The Linux
 * gate has places of its own for this and for the name below, before it takes this file in. */
#ifndef NOCT_ASKS_OWN
#define NOCT_ASKS_OWN 0x1bf8u
#endif
/* In a part's geometry, the first word of its entry: its folder and its name, a string of X4's (its folder alone stands at
 * +0x78: a part that gives way to another one of the same folder would not be seen). In the entry: its place, four vectors. */
#ifndef NOCT_GEOMETRY_NAME
#define NOCT_GEOMETRY_NAME X4_OFF_GEOMETRY_NAME
#endif
#define NOCT_PART_PLACE 0x10u
#ifndef NOCT_GET_NATIVE /* X4's own two functions, each platform's in the order of arguments this file has */
#define NOCT_GET_NATIVE (noct_get_fn)(void *)(X4P(NOCT_GET))
#define NOCT_REQUEST_NATIVE (noct_request_fn)(void *)(X4P(NOCT_REQUEST))
#endif

typedef struct {
    uint64_t key, portable, content;
    noct_mark mark; /* of the copied parts */
    void *old; /* what everybody finds while the new one is worked out; one reference is ours */
    unsigned klass;
    uint8_t shown, asked; /* asked: again, and not looked at since */
    uint8_t anew, gone;   /* anew: its new octree is still to come; gone: and nobody finds the old one any more */
    uint8_t all_had;      /* while this PC's own new one is built: the one before was everybody's, the others have it still */
    uint8_t rested;       /* asked for while its sector is looked at, and counted */
    uint8_t all_look;     /* every PC looks at it in this step: it gets a number whatever comes out */
} noct_shape;
static noct_shape noct_shapes[NOCT_SHAPES];
static unsigned noct_shape_count, noct_shape_asks, noct_shape_held; /* held: how many have an old one */
/* Under noct_lock: the looked at ones that stay as they are, until the next join gives each its number (agreed.h). How many
 * there were, and how many were worked out anew behind such a look: together the same on every PC. */
#define NOCT_STAYS 2u /* noct_fresh_entry told */
static noct_fresh_entry noct_stays_as[NOCT_SHAPES];
static unsigned noct_stays_count;
static uint64_t noct_stays_all, noct_looks_renewed;
static uint64_t noct_shape_renewed, noct_shape_in_force, noct_shape_left, noct_shape_without, noct_shape_alone,
        noct_shape_rested;
static uint64_t noct_shape_again, noct_shape_same, noct_shape_changed, noct_shape_swaps, noct_shape_unlike,
        noct_shape_swap_tick, noct_shape_left_out, noct_shape_look_us, noct_shape_look_max, noct_shape_moved;
/* This thread is inside X4's lookup. It asks for an octree that is not there; nothing has changed about the object, and
 * on one PC the octree may be there already. */
static _Thread_local int noct_in_lookup;

static int noct_finished(const noct_record *r); /* joins.h */

static noct_shape *noct_shape_find(uint64_t key) {
    for (unsigned i = 0; i < noct_shape_count; i++) {
        if (noct_shapes[i].key == key) {
            return &noct_shapes[i];
        }
    }
    return NULL;
}
/* Whether X4 keeps an octree for this object alone. Any thread; without the lock. */
static int noct_keeps_own(void *object) {
    unsigned char *table = NULL;
    void *asks = NULL;
    return created_read(object, &table, 8) && table && created_read(table + NOCT_ASKS_OWN, &asks, 8) && asks &&
           ((uint8_t(*)(void *))asks)(object);
}
/* A number made of vectors of four floats; the fourth of each is not used, and X4 leaves there what it likes. */
static uint64_t noct_mark_vectors(uint64_t mark, const unsigned char *at, unsigned count) {
    for (unsigned i = 0; i < count; i++) {
        uint64_t across = 0, up = 0;
        memcpy(&across, at + i * 16u, 8);
        memcpy(&up, at + i * 16u + 8, 4);
        mark = lockstep_mix(lockstep_mix(mark ^ across) ^ up);
    }
    return mark;
}
/* A geometry's name: its last 64 letters, for many begin alike, and its length. */
static uint64_t noct_name_end(const unsigned char *geometry, uint64_t name[8]) {
    const unsigned char *text = geometry + NOCT_GEOMETRY_NAME;
    uint64_t length[2] = {0, 0};
    memset(name, 0, 8 * sizeof(*name));
#ifdef NPC_STRING_LIBSTDCXX /* native Linux: the address first, then the length */
    if (created_read(text + 8, length, 8) && created_read(text, &text, 8)) {
#else
    if (created_read(text + 0x10, length, sizeof(length)) && (length[1] <= 15 || created_read(text, &text, 8))) {
#endif
        const size_t bytes = length[0] < 8 * sizeof(*name) ? (size_t)length[0] : 8 * sizeof(*name);
        if (!created_read(text + (length[0] - bytes), name, bytes)) {
            memset(name, 0, 8 * sizeof(*name));
        }
    }
    return length[0];
}
/* A number made of both. */
static uint64_t noct_mark_name(const unsigned char *geometry) {
    uint64_t name[8];
    uint64_t mark = lockstep_mix(noct_name_end(geometry, name));
    for (unsigned k = 0; k < 8; k++) {
        mark = lockstep_mix(mark ^ name[k]);
    }
    return mark;
}
/* What the octree is worked out from, each part's name and place and the bounds, as two numbers. No address is in them.
 * Main thread. */
static noct_mark noct_parts_mark(const noct_parts *now) {
    noct_mark mark = {now->count, noct_mark_vectors(now->count, now->box, sizeof(now->box) / 16)};
    for (uint32_t i = 0; i < now->count; i++) {
        const unsigned char *entry = now->parts + (size_t)i * NOCT_SNAP_ENTRY, *geometry = NULL;
        memcpy(&geometry, entry, 8);
        const uint64_t name = noct_mark_name(geometry);
        mark.names += name; /* a part that goes may give its place in the list to the last one */
        mark.places = noct_mark_vectors(mark.places ^ name, entry + NOCT_PART_PLACE, 4);
    }
    return mark;
}
#define NOCT_NAME_SHOWN 40u
/* What the last look in everybody's sector found otherwise, for the row alone (other=). */
typedef struct {
    uint64_t key, tick;
    uint32_t was, now;
    char side, name[NOCT_NAME_SHOWN + 1];
} noct_otherwise;
static noct_otherwise noct_shape_other;
/* The end of the name of the one of these parts whose number is `mark`; 0: there is none. */
static int noct_part_named(const unsigned char *parts, uint32_t count, uint64_t mark, char *out) {
    for (uint32_t i = 0; i < count; i++) {
        const unsigned char *geometry = NULL;
        memcpy(&geometry, parts + (size_t)i * NOCT_SNAP_ENTRY, 8);
        if (noct_mark_name(geometry) != mark) {
            continue;
        }
        uint64_t name[8];
        const uint64_t length = noct_name_end(geometry, name);
        const size_t has = length < sizeof(name) ? (size_t)length : sizeof(name);
        const size_t shown = has < NOCT_NAME_SHOWN ? has : NOCT_NAME_SHOWN;
        memcpy(out, (const char *)name + (has - shown), shown);
        out[shown] = 0;
        for (size_t k = 0; k < shown; k++) { /* one word of a row */
            out[k] = (char)(out[k] > ' ' && out[k] < 127 && out[k] != ':' ? out[k] : '_');
        }
        return 1;
    }
    return 0;
}
/* Under the lock, before the copy goes. names: of the copy and of the station, each the count of its parts and the sum
 * of their numbers, so one part more or less is the difference. */
static void noct_shape_note_other(uint64_t key, uint64_t tick, const noct_parts *now, const noct_snap *copy,
                                  const uint64_t names[2]) {
    noct_otherwise *o = &noct_shape_other;
    const uint32_t was = copy && copy->parts ? copy->count : 0;
    *o = (noct_otherwise){.key = key, .tick = tick, .was = was, .now = now->count, .side = '~'};
    const uint64_t came = names[1] - names[0] - 1u, went = names[0] - names[1] - 1u;
    if (now->count == was + 1u && noct_part_named(now->parts, now->count, came, o->name)) {
        o->side = '+';
    } else if (was == now->count + 1u && noct_part_named(copy->parts, was, went, o->name)) {
        o->side = '-';
    }
}
/* The parts of a station are copied for its first request, in the same join on every PC. */
static void noct_shape_captured(uint64_t key, noct_mark mark) {
    if (!noct_deadline() || noct_shape_find(key)) {
        return;
    }
    if (noct_shape_count >= NOCT_SHAPES) {
        ++noct_shape_left_out;
        return;
    }
    noct_shapes[noct_shape_count++] = (noct_shape){.key = key, .mark = mark, .klass = WORLD_KEY_NONE};
}
/* Whether the station has a name that is the same on every PC. A PC that loads may give it one after the copy. */
static int noct_shape_named(noct_shape *s) {
    if (s->klass == WORLD_KEY_NONE) {
        s->portable = world_identity_key(s->key >> 1, &s->klass);
    }
    return s->klass != WORLD_KEY_NONE;
}
/* All look at this one, and here it stays as it is: a number for it all the same. Under the lock. */
static void noct_shape_stays(uint64_t key) {
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t portable = world_identity_key(key >> 1, &klass);
    if (klass != WORLD_KEY_NONE && noct_stays_count < NOCT_SHAPES) {
        noct_stays_as[noct_stays_count++] =
                (noct_fresh_entry){.key = key, .portable = portable, .klass = klass, .told = NOCT_STAYS};
        ++noct_stays_all;
    }
}
/* The old octree is not needed any more. */
static void noct_shape_release(noct_shape *s) {
    if (s->old) {
        InterlockedDecrement((volatile LONG *)s->old);
        --noct_shape_held;
    }
    s->old = NULL;
    s->anew = s->gone = 0;
}
/* The station has left the physics or is gone. */
static void noct_shape_drop(uint64_t key) {
    noct_shape *s = noct_shape_find(key);
    if (s) {
        noct_shape_release(s);
        noct_shape_asks -= s->asked;
        *s = noct_shapes[--noct_shape_count];
    }
}
static void noct_shapes_clear(void) { /* the old ones may be another session's, whose memory is gone: not touched */
    noct_shape_count = noct_shape_asks = noct_shape_held = 0;
    noct_shape_renewed = noct_shape_in_force = noct_shape_left = noct_shape_without = noct_shape_alone = 0;
    noct_shape_again = noct_shape_same = noct_shape_changed = noct_shape_swaps = noct_shape_unlike = 0;
    noct_shape_swap_tick = noct_shape_left_out = noct_shape_look_us = noct_shape_look_max = noct_shape_moved = 0;
    noct_shape_rested = noct_stays_all = noct_looks_renewed = 0;
    noct_stays_count = 0;
    noct_shape_other = (noct_otherwise){0};
}
static int noct_shapes_agreed(void) {
    return noct_mode == NOCT_AGREED && !noct_apart;
}
/* X4 asks for the octree, not from a lookup: something of the station came or went. 1: the next join sees to it. */
static int noct_shape_ask(uint64_t key) {
    noct_shape *s = noct_in_lookup ? NULL : noct_shape_find(key);
    if (!s) {
        return 0;
    }
    ++noct_shape_again;
    noct_shape_asks += !s->asked;
    s->asked = 1;
    return noct_shapes_agreed() && noct_find(key) != NULL;
}
/* A lookup found octree for the station: what it is to find. hidden: it is to find none; the caller gives back its
 * reference to what comes from here. */
static void *noct_shape_found(uint64_t key, void *octree, int *hidden) {
    const noct_shape *s = noct_shape_held && octree ? noct_shape_find(key) : NULL;
    if (!s || !s->old) {
        return octree;
    }
    if (s->gone) {
        *hidden = 1;
    } else if (*hidden) {
        InterlockedIncrement((volatile LONG *)s->old);
        InterlockedDecrement((volatile LONG *)octree);
        *hidden = 0;
        return s->old;
    }
    return octree;
}
/* Its octree shows, the first or a new one. */
static void noct_shape_shown(uint64_t key, uint64_t content) {
    noct_shape *s = noct_shape_find(key);
    if (s) {
        noct_shape_in_force += s->anew;
        noct_shape_release(s);
        s->shown = 1;
        s->content = content;
    }
}
/* X4 puts an octree in its cache that is seen at once. */
static void noct_shape_put(uint64_t key, uint64_t content) {
    noct_shape *s = noct_shape_find(key);
    if (s && s->shown) {
        ++noct_shape_swaps;
        noct_shape_unlike += s->content != content;
        noct_shape_swap_tick = noct_frame();
    }
    noct_shape_shown(key, content);
}
/* Main thread, without the lock: the station's parts are others than the copy's. They are copied, and its octree is asked
 * for like a first one. The same on every PC but for old, which one that has not built it yet does not have.
 * is_own: this PC works the sector out. It gets no number: it is this PC's own until it is told (told.h), and this PC finds the
 * old one until X4 puts the new one in its place. 1: it gets a number at this join. */
static int noct_shape_renew(unsigned char *cache, void *object, uint64_t key, const noct_parts *now, noct_mark mark,
                             uint64_t tick, int is_own) {
    const noct_get_fn get = noct_join_get_test ? noct_join_get_test : NOCT_GET_NATIVE;
    const noct_request_fn request = noct_join_request_test ? noct_join_request_test : NOCT_REQUEST_NATIVE;
    const size_t bytes = (size_t)now->count * NOCT_SNAP_ENTRY;
    unsigned char *parts = bytes ? malloc(bytes) : NULL;
    void *old = NULL;
    if (bytes && !parts) {
        return noct_fail("snapshot_memory");
    }
    if (bytes) {
        memcpy(parts, now->parts, bytes);
    }
    get(cache, &old, object, (uint32_t)(key & 1u), 0);
    EnterCriticalSection(&noct_lock);
    noct_shape *s = noct_shape_find(key);
    noct_record *r = noct_find(key);
    noct_snap *e = noct_snap_find(key);
    const int can = s && r && e && e->state == NOCT_S_CAPTURED && noct_shape_named(s);
    if (can && !is_own && noct_fresh_count >= NOCT_FRESH) {
        noct_fail("fresh_full");
    } else if (can) {
        const int first = noct_is_live(r) && !s->anew; /* its first octree has not shown yet: nobody finds one */
        unsigned char *before = e->parts;
        e->parts = parts;
        parts = before;
        e->count = now->count;
        memcpy(e->box, now->box, sizeof(e->box));
        e->tick = tick;
        ++noct_snap_turn;
        x4octs_offer((uintptr_t)e->parts, e->count, (uintptr_t)e->box, (uint32_t)(key & 1u));
        if (is_own) {
            noct_shape_release(s);
            s->all_had = s->shown || (s->all_had && r->state == NOCT_R_REQUESTED);
            s->shown = 0;
            if (old) {
                noct_hide(old, NOCT_OWN, key); /* it goes with the record */
            }
        } else if (!s->old && old) {
            s->old = old;
            old = NULL;
            ++noct_shape_held;
        }
        noct_shape_without += !is_own && !first && !s->old;
        s->gone |= !is_own && first;
        s->mark = mark;
        noct_live += !noct_is_live(r);
        r->state = NOCT_R_REQUESTED;
        r->gen = ++noct_gen; /* a build that is under way is of the parts before */
        r->index = 0;
        r->due = is_own ? NOCT_OWN : NOCT_NEVER;
        r->opened = tick;
        r->octree = NULL;
        if (is_own) {
            noct_own_note(key);
            ++noct_shape_alone;
        } else {
            noct_fresh[noct_fresh_count++] = key;
            ++noct_requested;
            ++noct_shape_renewed;
        }
        if (noct_building == key) {
            noct_building = 0;
        }
        s->anew = !is_own;
    }
    LeaveCriticalSection(&noct_lock);
    if (old) {
        InterlockedDecrement((volatile LONG *)old);
    }
    free(parts);
    if (can) {
        request(cache, key >> 1, (uint32_t)(key & 1u));
    }
    return can && !is_own;
}
/* Main thread, without the lock: the station's parts against its copy. 1: others, and it gets a number at this join. */
static int noct_shape_compare(unsigned char *cache, uint64_t key, uint64_t tick) {
    void *object = NULL;
    noct_lookup_original(&object, key >> 1);
    if (!object) {
        return 0;
    }
    noct_parts now;
    const int whole = noct_collect(object, (unsigned)(key & 1u), &now);
    const noct_mark mark = whole ? noct_parts_mark(&now) : (noct_mark){0, 0};
    const int whose = noct_shapes_agreed() ? noct_alone(object, key >> 1) : 0;
    EnterCriticalSection(&noct_lock);
    const noct_shape *s = noct_shape_find(key);
    const noct_record *r = noct_find(key);
    const int other = whole && s && s->mark.names != mark.names;
    /* What is one PC's own in a sector of everybody's goes when somebody asks for it (own.h), and what changes in another
     * PC's sector that one tells. */
    const int renew = other && noct_shapes_agreed() && (whose == 1 || (!whose && !(r && noct_is_own(r))));
    if (whole && s && !whose) {
        ++*(other ? &noct_shape_changed : &noct_shape_same);
        noct_shape_moved += !other && s->mark.places != mark.places;
        if (other) {
            const noct_snap *e = noct_snap_find(key), *copy = e && e->state == NOCT_S_CAPTURED ? e : NULL;
            const uint64_t names[2] = {s->mark.names, mark.names};
            noct_shape_note_other(key, tick, &now, copy, names);
        }
    }
    if (whole) {
        noct_shape_look_us += now.us;
        noct_shape_look_max = now.us > noct_shape_look_max ? now.us : noct_shape_look_max;
    }
    LeaveCriticalSection(&noct_lock);
    const int numbered = renew && noct_shape_renew(cache, object, key, &now, mark, tick, whose == 1);
    noct_object_release(object);
    return numbered;
}
/* The station was asked for again and is not to be looked at yet: see noct_shapes_look. Main thread, without the lock. */
static int noct_shape_waits(noct_shape *s) {
    const int whose = noct_shapes_agreed() ? noct_whose(NULL, s->key >> 1) : 0;
    if (!(whose & (2 | NOCT_RESTS))) {
        return 0;
    }
    if (!(whose & 2) && !s->rested) { /* its owner's own */
        s->rested = 1;
        ++noct_shape_rested;
    }
    return 1;
}
/* Join, main thread, without the lock: each station X4 has asked for again. One whose octree is still to come waits until
 * that shows, in the same step on every PC; one of this PC's own until it is built. And one that is another
 * PC's, or whose sector is looked at or was opened a moment ago, waits until all PCs have it in the physics. */
static void noct_shapes_look(unsigned char *cache, uint64_t tick) {
    for (unsigned at = 0; noct_shape_asks && at < noct_shape_count; at++) {
        /* Its octree was still to come, and the sector has an owner meanwhile, or settles once more: in this step the look of
         * all is over on every PC, or the owner alone would give a number later. The next opening asks for one anew. */
        if (noct_shapes[at].all_look && noct_shapes_agreed() && noct_whose(NULL, noct_shapes[at].key >> 1)) {
            noct_shapes[at].all_look = 0;
        }
        if (!noct_shapes[at].asked || noct_shape_waits(&noct_shapes[at])) {
            continue;
        }
        EnterCriticalSection(&noct_lock);
        const noct_record *r = noct_shapes[at].asked ? noct_find(noct_shapes[at].key) : NULL;
        const int is_built = r && noct_is_own(r) && noct_finished(r);
        const int look = noct_shapes[at].asked && (is_built || !(r && noct_is_live(r)));
        const uint64_t key = noct_shapes[at].key;
        /* One that shows when it is there, without a number, is this PC's alone: the others look now, and a look of its own
         * later would give it a number nobody else has. */
        const int all_look = noct_shapes[at].all_look && (look || (r && r->index == NOCT_LATE));
        if (look || all_look) {
            noct_shapes[at].asked = noct_shapes[at].rested = 0;
            --noct_shape_asks;
        }
        if (all_look) {
            noct_shapes[at].all_look = 0;
        }
        LeaveCriticalSection(&noct_lock);
        const int numbered = look && noct_shape_compare(cache, key, tick);
        if (all_look && noct_shapes_agreed()) {
            EnterCriticalSection(&noct_lock);
            noct_looks_renewed += numbered != 0;
            if (!numbered) {
                noct_shape_stays(key);
            }
            LeaveCriticalSection(&noct_lock);
        }
    }
}
static int noct_assign(uint64_t tick); /* agreed.h */
/* A PC is about to load the session as it is now. Every PC of the session, main thread, the MoveWorker parked, before the
 * package names the octrees: all stations are looked at, and one whose new octree is still to come has none until then,
 * as on the PC that loads. The numbers are given here, for the package tells them. */
static void noct_shapes_leave(unsigned char *cache) {
    const uint64_t tick = noct_visible_tick, before = noct_shape_renewed;
    if (!noct_shapes_agreed()) {
        return;
    }
    for (unsigned at = 0; at < noct_shape_count; at++) {
        EnterCriticalSection(&noct_lock);
        const uint64_t key = noct_shapes[at].key;
        noct_shape_asks -= noct_shapes[at].asked;
        noct_shapes[at].asked = noct_shapes[at].all_look = 0;
        LeaveCriticalSection(&noct_lock);
        (void)noct_shape_compare(cache, key, tick);
    }
    EnterCriticalSection(&noct_lock);
    for (unsigned at = 0; at < noct_shape_count; at++) {
        noct_shape *s = &noct_shapes[at];
        if (s->anew && !s->gone) {
            s->gone = 1;
            ++noct_shape_left;
        }
    }
    if (noct_shape_renewed != before) {
        noct_assign(tick);
    }
    LeaveCriticalSection(&noct_lock);
}
/* copies= and other=, both or neither. */
static void noct_shapes_status_copies(status_row *row, uint64_t copies) {
    const noct_otherwise *o = &noct_shape_other;
    const status_mark mark = status_mark_here(row);
    status_hex64(row, "copies", copies);
    if (o->key) {
        unsigned klass = WORLD_KEY_NONE;
        status_key(row, "other");
        status_append_hex64(row, world_identity_key(o->key >> 1, &klass));
        status_append_text(row, o->key & 1u ? ".1:" : ".0:");
        status_append_u64(row, o->tick);
        status_append_text(row, ":");
        status_append_u64(row, o->was);
        status_append_text(row, ":");
        status_append_u64(row, o->now);
        status_append_text(row, ":");
        status_append_char(row, o->side);
        status_append_text(row, o->name);
    }
    status_keep_whole(row, mark, 0);
}
/* See the head of this file. */
static void noct_shapes_status(status_row *row) {
    if (!noct_shape_count && !noct_shape_again) {
        return;
    }
    uint64_t now = 0, copies = 0;
    unsigned named = 0, shown = 0;
    for (unsigned i = 0; i < noct_shape_count; i++) {
        noct_shape *s = &noct_shapes[i];
        const int has_name = noct_shape_named(s);
        named += has_name != 0;
        if (has_name && s->shown) {
            ++shown;
            now += lockstep_mix(lockstep_mix(s->portable ^ (s->key & 1u)) ^ s->content);
            copies += lockstep_mix(lockstep_mix(s->portable ^ (s->key & 1u)) ^ s->mark.names);
        }
    }
    const uint64_t counts[] = {named,              shown,            noct_shape_again,  noct_shape_same,
                               noct_shape_changed, noct_shape_swaps, noct_shape_unlike, noct_shape_swap_tick};
    const status_mark mark = status_mark_here(row);
    status_key(row, "shapes");
    for (unsigned i = 0; i < sizeof(counts) / sizeof(counts[0]); i++) {
        if (i) {
            status_append_text(row, ":");
        }
        status_append_u64(row, counts[i]);
    }
    status_hex64(row, "now", now);
    status_key(row, "renewed");
    status_append_u64(row, noct_shape_renewed);
    status_append_text(row, ":");
    status_append_u64(row, noct_shape_in_force);
    status_append_text(row, ":");
    status_append_u64(row, noct_shape_left);
    status_append_text(row, ":");
    status_append_u64(row, noct_shape_without);
    status_u64(row, "alone", noct_shape_alone);
    status_u64(row, "rested", noct_shape_rested);
    status_u64(row, "moved", noct_shape_moved);
    status_key(row, "look_us");
    status_append_u64(row, noct_shape_look_us);
    status_append_text(row, ":");
    status_append_u64(row, noct_shape_look_max);
    if (noct_shape_left_out) {
        status_u64(row, "shapes_left_out", noct_shape_left_out);
    }
    status_keep_whole(row, mark, 0);
    if (status_fits(row)) {
        noct_shapes_status_copies(row, copies);
    }
}
