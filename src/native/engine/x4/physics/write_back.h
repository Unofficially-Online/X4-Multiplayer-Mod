/* Write-back: behind the physics step the bodies that were pushed come first, alike on every PC. X4 walks
 * all bodies of a scene in the order of their slots: it tells the object of a pushed body its new speed
 * and puts every body where its object now is. A rock has two bodies, one that is pushed and one that the
 * ships' steering looks at. If the second one stood first in the walk it was put where the rock was before
 * the push, else where it is after it. The slots are given out as bodies come and go, so a friend who came
 * in late has others than the PCs that played on: a ship beside two rocks that touched steered otherwise
 * there (a test of 27 December). Now the walk begins with the pushed bodies, by their portable names; then
 * come the others that can be pushed; every body that only follows its object comes last.
 * Turn on: native_gate_write_back_order (a session default; Windows gate).
 * History: docs/native/history/join_world.md */

/* Entry points.
 *   wback_arm()               gate.write_back_order(1), before the first step
 *   wback_restore()           the stop: X4's bytes back
 *   wback_status(out, size)   gate.write_back_order_status()
 *   wback_bodies              called by X4 through the page's stub, in place of its own list of the bodies */

#define WBACK_ROOM 0x10000u /* bodies: as many as X4 makes a scene for */
#define WBACK_PUSHED 512u /* pushed in one step; more stay behind these, in the order of their slots */
#define WBACK_SLOT 0x7fffffu /* a body's ID: its slot */

typedef struct {
    uint64_t count, room;
    uint32_t *ids;
} wback_list; /* X4's own list of body IDs */
typedef void (*wback_bodies_fn)(unsigned char *system, wback_list *list);
/* A pushed body: its object's name, where it stands, its ID. */
typedef struct {
    uint64_t key;
    uint32_t place[3], id;
} wback_push;
typedef struct {
    x4_patch_site site;
    unsigned char *page;
    uint32_t *last; /* the bodies that go to the end, WBACK_ROOM */
    const char *why;
    volatile LONG busy;
    volatile LONG64 walks, pushed;
    volatile LONG64 passed, over; /* walks left in X4's order; pushed beyond the room */
    volatile LONG64 same; /* pushed, alike in name and place: these still go by their slots */
    wback_push push[WBACK_PUSHED];
} wback_state;
static wback_state *wback_self(void) {
    static wback_state state = {.why = "-"};
    return &state;
}

/* ---- The order (the thread that steps the scene) ---- */

/* X4's own question in the write-back: is one of the six speeds a ten-thousandth off what it noted? */
static int wback_is_pushed(const unsigned char *body, const unsigned char *record) {
    static const unsigned char lanes[6] = {0, 1, 2, 4, 5, 6}; /* along x, y, z; about x, y, z */
    const float *now, *noted = (const float *)(const void *)(record + X4_OFF_PHYSICS_BODY_RECORD_VELOCITIES);
    memcpy(&now, body + X4_OFF_JOLT_BODY_MOTION_PROPERTIES, 8);
    for (unsigned i = 0; now && i < 6; i++) {
        if (!(fabsf(now[lanes[i]] - noted[lanes[i]]) < 0.0001f)) {
            return 1;
        }
    }
    return 0;
}
/* The name of the object a body belongs to; one without a name comes behind all others. */
static uint64_t wback_key(const unsigned char *record) {
    const unsigned char *owner;
    uint64_t runtime = 0, key;
    unsigned klass;
    memcpy(&owner, record + X4_OFF_PHYSICS_BODY_RECORD_OWNER, 8);
    if (owner) {
        memcpy(&runtime, owner + X4_OFF_COMPONENT_RUNTIME_ID, 8);
    }
    key = runtime ? world_identity_key(runtime, &klass) : 0;
    return key ? key : UINT64_MAX;
}
/* By name, by place, by slot. */
static int wback_before(const wback_push *a, const wback_push *b) {
    const int place = memcmp(a->place, b->place, sizeof(a->place));
    return a->key != b->key ? a->key < b->key : place ? place < 0 : a->id < b->id;
}
/* Into its place among the n pushed bodies so far. */
static void wback_put(wback_push *push, unsigned n, wback_push one) {
    while (n && wback_before(&one, &push[n - 1])) {
        push[n] = push[n - 1];
        n--;
    }
    push[n] = one;
}
/* The pushed bodies first. */
static void wback_lead(wback_state *s, uint32_t *ids, unsigned pushed) {
    unsigned same = 0;
    for (unsigned i = 0; i < pushed; i++) {
        const wback_push *p = &s->push[i];
        same += i && p->key == p[-1].key && !memcmp(p->place, p[-1].place, sizeof(p->place));
        ids[i] = p->id;
    }
    InterlockedExchangeAdd64(&s->pushed, pushed);
    InterlockedExchangeAdd64(&s->same, same);
}
static void wback_sort(wback_state *s, const unsigned char *system, wback_list *list) {
    unsigned char *const *slots;
    unsigned pushed = 0, front = 0, last = 0, over = 0;
    memcpy(&slots, system + X4_OFF_PHYSICS_SYSTEM_BODIES, 8);
    for (uint64_t i = 0; i < list->count; i++) {
        const uint32_t id = list->ids[i];
        const unsigned char *const body = slots[id & WBACK_SLOT], *record;
        memcpy(&record, body + X4_OFF_JOLT_BODY_USER_DATA, 8);
        if (!record || !record[X4_OFF_PHYSICS_BODY_RECORD_DYNAMIC] ||
            record[X4_OFF_PHYSICS_BODY_RECORD_NO_FEEDBACK]) {
            s->last[last++] = id;
        } else if (!wback_is_pushed(body, record)) {
            list->ids[front++] = id;
        } else if (pushed == WBACK_PUSHED) {
            list->ids[front++] = id;
            ++over;
        } else {
            wback_push one = {.key = wback_key(record), .id = id};
            memcpy(one.place, body + X4_OFF_JOLT_BODY_POSITION, sizeof(one.place));
            wback_put(s->push, pushed++, one);
        }
    }
    memmove(list->ids + pushed, list->ids, front * sizeof(*list->ids));
    wback_lead(s, list->ids, pushed);
    memcpy(list->ids + pushed + front, s->last, last * sizeof(*list->ids));
    InterlockedExchangeAdd64(&s->over, over);
}
/* X4's list, then our order. In a session's steps alone: a load's frames keep X4's. */
static __attribute__((noinline)) void wback_bodies(unsigned char *system, wback_list *list) {
    wback_state *s = wback_self();
    ((wback_bodies_fn)(void *)X4P(X4_RVA_PHYSICS_SYSTEM_GET_BODIES))(system, list);
    if (!stats.active || !list->count) {
        return;
    }
    if (list->count > WBACK_ROOM || InterlockedExchange(&s->busy, 1)) {
        InterlockedIncrement64(&s->passed);
        return;
    }
    wback_sort(s, system, list);
    InterlockedIncrement64(&s->walks);
    InterlockedExchange(&s->busy, 0);
}

/* ---- In and out ---- */

static int wback_restore(void) {
    x4_patch_site *site = &wback_self()->site;
    return !site->installed || x4_patch_restore(site);
}
static int wback_stub(unsigned char *page) {
    DWORD old, ignored;
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(page, (const unsigned char *)(uintptr_t)wback_bodies);
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, PVIEW_PAGE);
    return 1;
}
/* Our memory, once: 0 when there is none. */
static int wback_memory(wback_state *s) {
    if (!s->last) {
        s->last = VirtualAlloc(NULL, WBACK_ROOM * sizeof(*s->last), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    }
    if (!s->page && s->last) {
        s->page = pslot_alloc_page();
    }
    return s->last && s->page;
}
/* 1: the walk's list goes through wback_bodies. */
static int wback_arm(void) {
    static const x4_function *const needs[] = {&x4_pin_physics_system_get_bodies,
                                               &x4_pin_physics_scene_step_write_back_walk,
                                               &x4_fn_physics_body_record_write_back};
    static unsigned char copy[0x800];
    wback_state *s = wback_self();
    if (x4_patch_owned(&s->site)) {
        return 1;
    }
    s->why = !image                                        ? "no_image"
             : !x4_require(needs, 3, copy, sizeof(copy)) ? "pins"
             : !wback_memory(s)                            ? "memory"
             : !wback_stub(s->page)                        ? "protect"
                                                           : "-";
    if (s->why[0] != '-') {
        return 0;
    }
    x4_patch_aim_call(&s->site, &x4_site_physics_scene_step_write_back_bodies_call, "write_back", s->page);
    if (!s->site.aimed || !x4_patch_reaches(&s->site, s->page) || !x4_patch_install(&s->site)) {
        s->why = "site";
        return 0;
    }
    return 1;
}
/* walks: ours; pushed: bodies pushed in them; same, passed, over: 0 expected. */
static int wback_status(char *out, size_t capacity) {
    const wback_state *s = wback_self();
    const int n = snprintf(out, capacity,
                           "in=%d walks=%lld pushed=%lld same=%lld passed=%lld over=%lld why=%s",
                           x4_patch_owned(&s->site), (long long)s->walks, (long long)s->pushed,
                           (long long)s->same, (long long)s->passed, (long long)s->over, s->why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
