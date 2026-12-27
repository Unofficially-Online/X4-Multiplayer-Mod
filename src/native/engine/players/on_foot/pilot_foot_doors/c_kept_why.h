/* Both builds keep the door observations under one lock. The observation never opens a door.
 * Lowercase is a guest test. Uppercase records the answer returned for the first player. */
#include "diagnostics/status_builder.h" /* this C row writer stays in the all-Rust DLL too */
#define PFWHY_WINDOW 60u
#define PFWHY_CHAIN 5u
typedef struct {
    uint64_t window, component, mine, theirs, chain[PFWHY_CHAIN];
    float excess;
    char result, tags[PFWHY_CHAIN];
    int valid;
} pfwhy_ask;
typedef void (*pfwhy_own_fn)(unsigned char *, unsigned char *, unsigned char *, int);
typedef unsigned char (*pfwhy_class_fn)(unsigned char *, int);
static void pfwhy_own(unsigned char *, unsigned char *, unsigned char *, int);
static struct {
    pfwhy_ask asks[PILOT_SLOTS + 1];
    LONG64 nearby[PILOT_SLOTS + 1];
    SRWLOCK lock;
    pfwhy_own_fn own;
} pfwhy_state = {.lock = SRWLOCK_INIT, .own = pfwhy_own};
#define pfwhy pfwhy_state.asks
#define pfwhy_near pfwhy_state.nearby
#define pfwhy_own_of pfwhy_state.own

static int pfentry_on;
static int pfentry_status(char *out, size_t capacity);
static int pfplace_status(char *out, size_t capacity); /* c_kept_place.h */
static void pfwhy_reset(void) {
    memset(pfwhy, 0, sizeof(pfwhy));
    memset(pfwhy_near, 0, sizeof(pfwhy_near));
    pfwhy_own_of = pfwhy_own;
}
static char pfwhy_tag(unsigned char *c) {
    static const int classes[] = {X4_CLASS_ID_ROOM, X4_CLASS_ID_SHIP, X4_CLASS_ID_OBJECT};
    pfwhy_class_fn *vt = NULL;
    if (!read_local(c, &vt, sizeof(vt)) || !vt) {
        return '?';
    }
    for (unsigned i = 0; i < 3; ++i) {
        unsigned char matches;
        __try {
            matches = vt[X4_SLOT_COMPONENT_IS_CLASS](c, classes[i]);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            return '?';
        }
        if (matches) {
            return "rxo"[i];
        }
    }
    return '-';
}
static uint64_t pfwhy_id(const unsigned char *c) {
    uint64_t id = 0;
    return c && x4_component_read_runtime_id_at(c, &id, sizeof(id)) ? id : 0;
}
static void pfwhy_note(unsigned k, char result, unsigned char *component, unsigned char *mine,
                       unsigned char *theirs, float excess) {
    if (!k || k > PILOT_SLOTS) {
        return;
    }
    const uint64_t window = stats.issued / PFWHY_WINDOW;
    if ((result == 'r' || result == 'R') && excess < 2.0f) {
        InterlockedIncrement64(&pfwhy_near[k]);
    }
    AcquireSRWLockExclusive(&pfwhy_state.lock);
    pfwhy_ask *a = &pfwhy[k];
    if (pfwhy_replace(a->valid, a->window, window, a->excess, excess)) {
        unsigned char *c = component;
        a->valid = 1;
        a->window = window;
        a->result = result;
        a->excess = excess;
        a->component = pfwhy_id(component);
        a->mine = pfwhy_id(mine);
        a->theirs = pfwhy_id(theirs);
        for (unsigned i = 0; i < PFWHY_CHAIN; ++i) {
            if (c && !x4_component_read_parent_at(c, &c, 8)) {
                c = NULL;
            }
            a->chain[i] = pfwhy_id(c);
            a->tags[i] = c ? pfwhy_tag(c) : 0;
        }
    }
    ReleaseSRWLockExclusive(&pfwhy_state.lock);
}
static void pfwhy_guest(unsigned char *player, unsigned char *component, unsigned char *mine,
                        unsigned char *theirs, int answer, float excess) {
    if (!player) {
        return;
    }
    unsigned k = 1;
    if (player != pslot_p1) {
        for (k = 2; k <= PILOT_SLOTS && pslots[k].player != player; ++k) {
        }
    }
    pfwhy_note(k, answer == -2 ? 'r' : answer ? 'o' : 'f', component, mine, theirs, excess);
}
static int pfwhy_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_append_text(&row, " door_why=");
    int any = 0;
    AcquireSRWLockShared(&pfwhy_state.lock);
    for (unsigned k = 1; k <= PILOT_SLOTS && status_fits(&row); ++k) {
        const pfwhy_ask *a = &pfwhy[k];
        if (!a->valid) {
            continue;
        }
        any = 1;
        status_append_uint(&row, k);
        status_append_char(&row, ':');
        status_append_i64(&row, pfwhy_near[k]);
        status_append_char(&row, ':');
        status_append_u64(&row, a->window * PFWHY_WINDOW);
        status_append_char(&row, ':');
        status_append_char(&row, a->result);
        status_append_char(&row, ':');
        status_append_fixed(&row, a->excess, 2);
        const uint64_t ids[] = {a->component, a->mine, a->theirs};
        for (unsigned i = 0; i < 3; ++i) {
            status_append_char(&row, ':');
            status_append_hex_u64(&row, ids[i]);
        }
        status_append_char(&row, ':');
        for (unsigned i = 0; i < PFWHY_CHAIN && a->tags[i]; ++i) {
            if (i) {
                status_append_char(&row, '>');
            }
            status_append_char(&row, a->tags[i]);
            status_append_hex_u64(&row, a->chain[i]);
        }
        status_append_char(&row, ',');
    }
    ReleaseSRWLockShared(&pfwhy_state.lock);
    if (!any) {
        status_append_char(&row, '-');
    }
    if (pfnobody_installed) { /* c_kept_nobody.h: triggers X4 found nobody at / held for a walking slot */
        status_append_text(&row, " door_nobody=1/");
        status_append_i64(&row, pfnobody_asks);
        status_append_char(&row, '/');
        status_append_i64(&row, pfnobody_held);
    }
    int n = status_end(&row);
    if (n > 0 && (size_t)n < capacity) {
        n += pfplace_status(out + n, capacity - (size_t)n); /* c_kept_place.h */
    }
    if (pfentry_on && n > 0 && (size_t)n < capacity) {
        n += pfentry_status(out + n, capacity - (size_t)n);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static void pfwhy_own(unsigned char *player, unsigned char *component, unsigned char *trigger, int answer) {
    float *box = NULL, b[14];
    double now = 0;
    void *mine = NULL, *theirs = NULL;
    __attribute__((aligned(16))) float m[16];
    if (!pftr_relative || !pfdoor_room || !pnat_fn.time || !pnat_fn.time(&now) ||
        !x4_trigger_read_box_at(trigger, &box, 8) || !box || !read_local(box, b, sizeof(b))) {
        return;
    }
    pftr_identity(m);
    __try {
        pfdoor_room(player, &mine, 1);
        pfdoor_room(component, &theirs, 1);
        pftr_relative(player, m, now, component, 0);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return;
    }
    const char result = answer ? 'O' : !mine || mine != theirs ? 'R' : 'F';
    pfwhy_note(1, result, component, mine, theirs, pfdoor_excess(m, b));
}
/* X4LS_DOOR_TRACE=1 (default off, read at the doors' install). Sample each walking player's own trigger records
 * immediately after refresh, before X4 decides whether to request an animation. Include overlapping boxes and
 * locked records. A positive presence answer is matched by the entry itself, never inferred from a different
 * player's copy of it. Each visit starts again after a gap, so a return by transporter has its own initial state.
 * Status door_in=cuts;slot:component/connection-hash:first-last:initial/current/locked:state-at-first-yes/mask,
 * where zero means no yes yet and mask has bit N for each state N seen on this visit. No addresses logged.
 * door_box=slot:component/connection-hash:first:centre-X/Z:half-X/Z/radius:initial-queue/count:last-queue/count
 * In the trigger component's frame, metres. A walk beyond the last trigger can meet a wall. State 1
 * alone cannot distinguish a running animation from a motion with no animation left to finish it.
 * The box rows follow the visit rows only while room is left for the rest of the pilot status.
 *   pfentry_arm()             the doors' install (pfdoor_install, both builds)
 *   pfentry_yes(entry)        pfdoor_present, when the answer is yes
 *   pfentry_sample(k, player) pflock_refresh, after X4's refresh of a walking player's records
 *   pfentry_walk(...)         the record walk: locks.h in C, door_locks.rs in Rust */
#define PFENTRY_MAX 4u
typedef struct {
    float x, z, hx, hz, radius;
    int queued, count;
} pfentry_box;
typedef struct {
    const void *entry;
    uint64_t component, first, last;
    unsigned hash, initial, current, locked, yes, mask;
    pfentry_box box;
    int queued, count;
} pfentry_visit;
static pfentry_visit pfentry_visits[PILOT_SLOTS + 1][PFENTRY_MAX];
static volatile LONG64 pfentry_cuts;
#ifndef X4MP_RUST_PILOT_FOOT_DOORS
static int pfentry_walk(unsigned k, unsigned char *player, void *room, double now); /* locks.h */
#endif
static void pfentry_arm(void) {
    char text[8];
    pfentry_on = GetEnvironmentVariableA("X4LS_DOOR_TRACE", text, sizeof(text)) == 1 && text[0] == '1';
    memset(pfentry_visits, 0, sizeof(pfentry_visits));
    pfentry_cuts = 0;
}
static void pfentry_note(unsigned k, const void *entry, uint64_t component, unsigned hash, unsigned state,
                         unsigned locked, const pfentry_box *box) {
    const uint64_t tick = stats.issued;
    AcquireSRWLockExclusive(&pfwhy_state.lock);
    pfentry_visit *v = NULL, *oldest = &pfentry_visits[k][0];
    for (unsigned i = 0; i < PFENTRY_MAX; i++) {
        pfentry_visit *a = &pfentry_visits[k][i];
        if (a->entry && a->component == component && a->hash == hash) {
            v = a;
            break;
        }
        if (!a->entry || a->last < oldest->last) {
            oldest = a;
        }
    }
    if (!v && oldest->entry && oldest->last == tick) {
        InterlockedIncrement64(&pfentry_cuts);
    } else {
        if (!v || tick - v->last > 1) {
            if (!v) {
                v = oldest;
            }
            memset(v, 0, sizeof(*v));
            v->component = component;
            v->hash = hash;
            v->first = tick;
            v->initial = state;
            v->box = *box;
        }
        v->entry = entry;
        v->current = state;
        v->last = tick;
        v->locked = locked;
        v->queued = box->queued;
        v->count = box->count;
        if (state < 32) {
            v->mask |= 1u << state;
        }
    }
    ReleaseSRWLockExclusive(&pfwhy_state.lock);
}
static void pfentry_yes(const void *entry) {
    AcquireSRWLockExclusive(&pfwhy_state.lock);
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < PFENTRY_MAX; i++) {
            pfentry_visit *a = &pfentry_visits[k][i];
            if (a->entry == entry && a->last == stats.issued && !a->yes) {
                a->yes = a->current;
            }
        }
    }
    ReleaseSRWLockExclusive(&pfwhy_state.lock);
}
/* One trigger record of player k's (pfentry_walk's visit). All geometry and record reads finish before
 * taking the lock. */
static void pfentry_record(unsigned k, unsigned char *player, void *room, double now,
                           unsigned char *component, unsigned char *entry) {
    unsigned char *connection = NULL, locked = 0;
    float *box = NULL, b[14];
    void *here = NULL;
    unsigned hash = 0, state = 0;
    __attribute__((aligned(16))) float m[16];
    if (!read_local(entry, &connection, 8) || !read_local(entry + 8, &box, 8) || !box || !connection ||
        !read_local(box, b, sizeof(b))) {
        return;
    }
    __try {
        pfdoor_room(component, &here, 1);
        if (here == room) {
            pftr_identity(m);
            pftr_relative(player, m, now, component, 0);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return;
    }
    pfentry_box door = {b[4], b[6], b[0], b[2], b[12], 0, 0};
    if (here != room || !pfdoor_in_cylinder(m, b) || !read_local(connection + 8, &hash, 4) ||
        !read_local(entry + PFLOCK_STATE, &state, 4) || !read_local(entry + PFLOCK_LOCKED, &locked, 1) ||
        !read_local(entry + PFLOCK_QUEUED, &door.queued, 4) ||
        !read_local(entry + PFLOCK_COUNT, &door.count, 4)) {
        return;
    }
    pfentry_note(k, entry, pfwhy_id(component), hash, state, locked, &door);
}
/* Player k's own records after X4's refresh, in its room; a cut or faulted walk counts. */
static void pfentry_sample(unsigned k, unsigned char *player) {
    void *room = NULL;
    double now = 0;
    int n = 0;
    if (!pfdoor_room || !pftr_relative || !pnat_fn.time || !pnat_fn.time(&now)) {
        return;
    }
    __try {
        pfdoor_room(player, &room, 1);
        if (room) {
            n = pfentry_walk(k, player, room, now);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        n = -1;
    }
    if (n < 0) {
        InterlockedIncrement64(&pfentry_cuts);
    }
}
static int pfentry_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity, " door_in=%lld;", (long long)pfentry_cuts);
    int extra = 0;
    char boxes[1024];
    AcquireSRWLockShared(&pfwhy_state.lock);
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < PFENTRY_MAX && n > 0 && (size_t)n < capacity; i++) {
            const pfentry_visit *v = &pfentry_visits[k][i];
            if (!v->entry || stats.issued - v->last > PFWHY_WINDOW) {
                continue;
            }
            n += snprintf(out + n, capacity - (size_t)n, "%u:%llx/%x:%llu-%llu:%u/%u/%u:%u/%x,", k,
                          (unsigned long long)v->component, v->hash, (unsigned long long)v->first,
                          (unsigned long long)v->last, v->initial, v->current, v->locked, v->yes, v->mask);
            const pfentry_box *b = &v->box;
            if (extra >= 0 && (size_t)extra < sizeof(boxes)) {
                const int len =
                        snprintf(boxes + extra, sizeof(boxes) - (size_t)extra,
                                 "%s%u:%llx/%x:%llu:%.2f/%.2f:%.2f/%.2f/%.2f:%d/%d:%d/%d,",
                                 extra ? "" : " door_box=", k, (unsigned long long)v->component, v->hash,
                                 (unsigned long long)v->first, (double)b->x, (double)b->z, (double)b->hx,
                                 (double)b->hz, (double)b->radius, b->queued, b->count, v->queued, v->count);
                extra = len > 0 ? extra + len : -1;
            }
        }
    }
    ReleaseSRWLockShared(&pfwhy_state.lock);
    /* Leave room for the remaining pilot status fields. The original visit rows take priority. */
    if (n > 0 && extra > 0 && (size_t)extra < sizeof(boxes) && (size_t)n + (size_t)extra + 512u < capacity) {
        memcpy(out + n, boxes, (size_t)extra + 1);
        n += extra;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
