/* Stock piloting input-context dispatch & replay (pilot_stock) on native Linux ELF64 (611726 & 634655):
 * the Linux twin of players/input/pilot_stock.h. Included by gate_linux.c after gate_pilot_inputs.h.
 *
 * Verified ELF64 611726 RVAs & layouts (translated via LX() / X4P() for 634655):
 *   InputManager*               0x3daaaf8 (XLib::MultiMap headers at +0x63f0 action, +0x6430 state, +0x6470 range)
 *   XLib::MultiMap layout       header+0x08 = root node; node: parent +0x00, left +0x08, right +0x10,
 *                               color +0x18, int32 key +0x20, fn* handler +0x28 (verified from 0x1fa6770 & 0x1050fa0)
 *   Input state dispatcher      0x1050fa0 (rdi=map_action, esi=id, dl=state -> walks +0x40 state map)
 *   PlayerController handlers   action 0x166c2f0, state 0x166c6f0, range 0x1658280, SPACE 0x165d950
 *   Fire trigger state handler  0x1247080 (ids 0x18, 0x19, 0x30, 0x31 -> triggers 0x3e5b29c..0x3e5b29f)
 *   Flight input bank globals   flight 0x3d8daa8, autopilot 0x3d8da58, keys 0x3d8da68 (4B),
 *                               ramp 0x3d8d9ac (3 f32), rot 0x3d8d9d0 (3 f32),
 *                               steer_lock 0x3ee2dc9, throttle_lock 0x3ee9a01
 *
 * Wire record format (PSTK_VERSION = 5) is bit-for-bit identical to Windows players/input/pilot_stock/record.h. */

#define LX_PSTK_STOP_REASON 155u
#define LX_PSTK_VERSION 5u
#define LX_PSTK_HEAD 43u
#define LX_PSTK_EVENT 6u
#define LX_PSTK_EVENTS_MAX 31u
#define LX_PSTK_BYTES_MAX (LX_PSTK_HEAD + LX_PSTK_EVENT * LX_PSTK_EVENTS_MAX)
#define LX_PSTK_PICK 44u
#define LX_PSTK_PICK_EVENTS_MAX ((LX_PSTK_BYTES_MAX - LX_PSTK_HEAD - LX_PSTK_PICK) / LX_PSTK_EVENT)
#define LX_PSTK_RING 64u
#define LX_PSTK_DOMAIN 0x5053544f434b3156ULL /* "PSTOCK1V" */

#define LX_PSTK_FLAG_ACTIVE 1u
#define LX_PSTK_FLAG_CURSOR 2u
#define LX_PSTK_FLAG_AIM 4u
#define LX_PSTK_FLAG_VIEW 8u
#define LX_PSTK_FLAG_FIRE 16u
#define LX_PSTK_FLAG_FIRE2 32u
#define LX_PSTK_FLAG_PICK 64u
#define LX_PSTK_FLAG_HITCH 128u
#define LX_PSTK_FLAGS_KNOWN 0xffu

#define LX_PAIM_STEER_MANUAL 2u
#define LX_PAIM_STEER_ASSIST 4u

#define LX_INPUT_STATE_DISPATCH_VA 0x1050fa0u
#define LX_FIRE_STATE_HANDLER_VA 0x1247080u

enum {
    LX_PSTK_ACTION = 0,
    LX_PSTK_STATE = 1,
    LX_PSTK_RANGE = 2,
    LX_PSTK_SPACE = 3,
    LX_PSTK_KINDS = 4
};

enum {
    LX_PSTK_LOCAL = 0,
    LX_PSTK_REPLAY = 1,
    LX_PSTK_REFUSE = 2
};

typedef struct {
    unsigned char kind;
    uint16_t id;
    uint32_t value;
} lx_pstk_event;

typedef struct {
    unsigned char flags;
    uint16_t capture16;
    float cursor[3];
    float aim[3];
    unsigned char steer, view;
    float fov;
    uint64_t target;
    unsigned count;
    lx_pstk_event events[LX_PSTK_EVENTS_MAX];
    uint64_t pick;
    float pick_point[4], pick_vector[4], pick_distance;
    unsigned char has_ledger;
    uint32_t ledger;
} lx_pstk_record;

typedef struct {
    uint64_t tick;
    unsigned length, present;
    unsigned char bytes[LX_PSTK_BYTES_MAX];
} lx_pstk_staged;

typedef struct {
    uint64_t tick, hash;
    lx_pstk_record r;
    unsigned flight, flight_known;
} lx_pstk_slot_frame;

/* XLib::MultiMap red-black tree node on Linux ELF64 (verified from 0x1fa6770 & 0x1050fa0). */
typedef struct lx_imap_node {
    struct lx_imap_node *parent;
    struct lx_imap_node *left;
    struct lx_imap_node *right;
    int32_t color;
    int32_t pad;
    int32_t key;
    int32_t pad2;
    void *handler;
} lx_imap_node;

/* ---- Replay/refuse ID tables (identical to Windows pilot_stock/c_kept_verdict.h) ---- */

static const uint16_t lx_pstk_replay_actions[] = {0x7b, 0x12f, 0x131, 0xdd, 0x105, 0x148};
static const uint16_t lx_pstk_replay_states[] = {2,    3,    4,    5,    6,    7,    8,    9,    0xd,
                                                 0xe,  0xf,  0x10, 0x11, 0x12, 0x13, 0x5a, 0x70, 0x71,
                                                 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x50, 0x85};
static const uint16_t lx_pstk_replay_ranges[] = {1, 2, 3, 4, 5, 6, 0xa};
static const uint16_t lx_pstk_refuse_actions[] = {
        0x75,  0x82,  0x83,  0xa0,  0xa1,  0xe1,  0x130, 0xb3,  0x13f, 0xaf,  0xd3,  0x115, 0x133,
        0x149, 0x157, 0x158, 0x159, 0x15a, 0x15b, 0x15c, 0x15d, 0x15e, 0x15f, 0x160, 0x179, 0x17d,
        0x122, 0x123, 0x8,   0x9,   0xa,   0xb,   0x8b,  0x8c,  0x8d,  0x8e,  0x8f,  0x90,  0x91,
        0x92,  0x93,  0x94,  0x95,  0x96,  0x97,  0x98,  0x99,  0x9a,  0x9b,  0x9c,  0x9d,  0x9e,
        0x141, 0x14a, 0x14b, 0x176, 0x147, 0x81,  0x16c, 0x16d, 0xd0,  0x142, 0x143, 0x107};
static const uint16_t lx_pstk_refuse_states[] = {0x5b, 0x18, 0x19, 0x30, 0x31};
static const uint16_t lx_pstk_refuse_ranges[] = {0x11, 0x12, 0x13, 0x14};

/* ---- State ---- */

static int lx_pstk_armed, lx_pstk_capturing, lx_pstk_own_options, lx_pstk_pins_checked;
static unsigned lx_pstk_slot_mask;
static uint64_t lx_pstk_capture_start, lx_pstk_first_apply, lx_pstk_frame_tick, lx_pstk_frame_hash;
static uint64_t lx_pstk_settings;
static unsigned lx_pstk_frame_events, lx_pstk_flight, lx_pstk_flight_known;
static const char *lx_pstk_arm_why = "-", *lx_pstk_stage_name = "off";
static lx_pstk_staged lx_pstk_ring[LX_PILOT_SLOTS][LX_PSTK_RING];
static lx_pstk_slot_frame lx_pstk_slot_frames[LX_PILOT_SLOTS];
static lx_pstk_record lx_pstk_last_record[LX_PILOT_SLOTS];
static lx_pstk_event lx_pstk_pending_events[LX_PSTK_EVENTS_MAX];
static unsigned lx_pstk_pending_count;
static float lx_pstk_cursor_script[3];
static int lx_pstk_cursor_scripted;
static float lx_pstk_cursor_replay[3];
static float lx_pstk_aim_replay[LX_PILOT_SLOTS][3];
static unsigned char lx_pstk_aim_valid[LX_PILOT_SLOTS], lx_pstk_aim_steer[LX_PILOT_SLOTS];
static uint64_t lx_pstk_aim_tick[LX_PILOT_SLOTS];
static uint64_t lx_pstk_fire_tick[LX_PILOT_SLOTS];
static unsigned char lx_pstk_fire_on[LX_PILOT_SLOTS], lx_pstk_fire2_on[LX_PILOT_SLOTS];
static unsigned char lx_pstk_local_fire, lx_pstk_local_fire2;
static volatile LONG64 lx_pstk_recorded, lx_pstk_replayed, lx_pstk_records, lx_pstk_staged_count;
static volatile LONG64 lx_pstk_injected, lx_pstk_local_pressed, lx_pstk_space_replayed, lx_pstk_failures;

/* Local presentation key queue */
#define LX_PSTK_LOCAL_QUEUE 8u
static struct {
    unsigned kind, id;
    uint32_t value;
} lx_pstk_local_q[LX_PSTK_LOCAL_QUEUE];
static unsigned lx_pstk_local_q_count;

/* Test overrides & cross-module hooks */
static unsigned char *lx_pstk_input_override;
static void (*lx_pstk_dispatch_override)(unsigned kind, int id, uint32_t value);
static int lx_pearly_ledger_at(uint64_t tick, uint32_t *out);
static int lx_paim_sample_capture(unsigned slot, float aim[3], unsigned char *steer);
static int lx_pres_is_open(void);
static unsigned lx_pres_current_slot(void);

/* Forward declaration for pilot_early flag (defined in gate_linux.c / gate_pilot_weapons.h). */
static int lx_pilot_early;
static int lx_pilot_held;

/* ---- Verdict ---- */

static int lx_pstk_listed(const uint16_t *list, size_t count, int id) {
    for (size_t i = 0; i < count; i++) {
        if (list[i] == (uint16_t)id) {
            return 1;
        }
    }
    return 0;
}

static unsigned lx_pstk_verdict(unsigned kind, int id) {
    if (kind == LX_PSTK_ACTION) {
        return lx_pstk_listed(lx_pstk_replay_actions, sizeof(lx_pstk_replay_actions) / sizeof(*lx_pstk_replay_actions),
                              id)
                       ? LX_PSTK_REPLAY
               : lx_pstk_listed(lx_pstk_refuse_actions,
                                sizeof(lx_pstk_refuse_actions) / sizeof(*lx_pstk_refuse_actions), id)
                       ? LX_PSTK_REFUSE
                       : LX_PSTK_LOCAL;
    }
    if (kind == LX_PSTK_STATE) {
        return lx_pstk_listed(lx_pstk_replay_states, sizeof(lx_pstk_replay_states) / sizeof(*lx_pstk_replay_states), id)
                       ? LX_PSTK_REPLAY
               : lx_pstk_listed(lx_pstk_refuse_states, sizeof(lx_pstk_refuse_states) / sizeof(*lx_pstk_refuse_states),
                                id)
                       ? LX_PSTK_REFUSE
                       : LX_PSTK_LOCAL;
    }
    if (kind == LX_PSTK_RANGE) {
        return lx_pstk_listed(lx_pstk_replay_ranges, sizeof(lx_pstk_replay_ranges) / sizeof(*lx_pstk_replay_ranges), id)
                       ? LX_PSTK_REPLAY
               : lx_pstk_listed(lx_pstk_refuse_ranges, sizeof(lx_pstk_refuse_ranges) / sizeof(*lx_pstk_refuse_ranges),
                                id)
                       ? LX_PSTK_REFUSE
                       : LX_PSTK_LOCAL;
    }
    return LX_PSTK_LOCAL;
}

/* ---- Record codec (PSTK_VERSION = 5, bit-for-bit identical to Windows pilot_stock/record.h) ---- */

static uint64_t lx_pstk_fnv(const unsigned char *b, size_t n, uint64_t h) {
    for (size_t i = 0; i < n; i++) {
        h ^= b[i];
        h *= 0x100000001b3ULL;
    }
    return h;
}

static unsigned lx_pstk_encode(const lx_pstk_record *r, unsigned char *out) {
    out[0] = LX_PSTK_VERSION;
    out[1] = r->flags;
    out[2] = (unsigned char)r->capture16;
    out[3] = (unsigned char)(r->capture16 >> 8);
    for (unsigned i = 0; i < 3u; i++) {
        uint32_t v = 0;
        memcpy(&v, &r->cursor[i], 4);
        for (unsigned b = 0; b < 4u; b++) {
            out[4u + 4u * i + b] = (unsigned char)(v >> (8u * b));
        }
    }
    for (unsigned i = 0; i < 3u; i++) {
        uint32_t v = 0;
        memcpy(&v, &r->aim[i], 4);
        for (unsigned b = 0; b < 4u; b++) {
            out[16u + 4u * i + b] = (unsigned char)(v >> (8u * b));
        }
    }
    out[28] = r->steer;
    out[29] = r->view;
    {
        uint32_t v = 0;
        memcpy(&v, &r->fov, 4);
        for (unsigned b = 0; b < 4u; b++) {
            out[30u + b] = (unsigned char)(v >> (8u * b));
        }
    }
    for (unsigned b = 0; b < 8u; b++) {
        out[34u + b] = (unsigned char)(r->target >> (8u * b));
    }
    out[42] = (unsigned char)r->count;
    for (unsigned i = 0; i < r->count; i++) {
        unsigned char *e = out + LX_PSTK_HEAD + LX_PSTK_EVENT * i;
        uint16_t head = (uint16_t)(((unsigned)r->events[i].kind << 14) | r->events[i].id);
        e[0] = (unsigned char)head;
        e[1] = (unsigned char)(head >> 8);
        for (unsigned b = 0; b < 4u; b++) {
            e[2u + b] = (unsigned char)(r->events[i].value >> (8u * b));
        }
    }
    unsigned n = LX_PSTK_HEAD + LX_PSTK_EVENT * r->count;
    if (r->flags & LX_PSTK_FLAG_PICK) {
        for (unsigned b = 0; b < 8u; b++) {
            out[n + b] = (unsigned char)(r->pick >> (8u * b));
        }
        for (unsigned i = 0; i < 9u; i++) {
            uint32_t v = 0;
            const float *f = i < 4u ? &r->pick_point[i] : i < 8u ? &r->pick_vector[i - 4u] : &r->pick_distance;
            memcpy(&v, f, 4);
            for (unsigned b = 0; b < 4u; b++) {
                out[n + 8u + 4u * i + b] = (unsigned char)(v >> (8u * b));
            }
        }
        n += LX_PSTK_PICK;
    }
    if (r->has_ledger && n + 4u <= LX_PSTK_BYTES_MAX) {
        out[42] |= 0x80u;
        for (unsigned b = 0; b < 4u; b++) {
            out[n + b] = (unsigned char)(r->ledger >> (8u * b));
        }
        n += 4u;
    }
    return n;
}

static int lx_pstk_decode(const unsigned char *in, unsigned length, lx_pstk_record *r) {
    if (length < LX_PSTK_HEAD || in[0] != LX_PSTK_VERSION || (in[1] & ~LX_PSTK_FLAGS_KNOWN)) {
        return 0;
    }
    const unsigned ledger = lx_pilot_early && (in[42] & 0x80u) ? 4u : 0u;
    const unsigned events = ledger ? (in[42] & 0x7fu) : in[42];
    if (events > LX_PSTK_EVENTS_MAX) {
        return 0;
    }
    if (length != LX_PSTK_HEAD + LX_PSTK_EVENT * events + ((in[1] & LX_PSTK_FLAG_PICK) ? LX_PSTK_PICK : 0u) + ledger ||
        ((in[1] & LX_PSTK_FLAG_PICK) && events > LX_PSTK_PICK_EVENTS_MAX)) {
        return 0;
    }
    memset(r, 0, sizeof(*r));
    r->flags = in[1];
    r->capture16 = (uint16_t)(in[2] | ((uint16_t)in[3] << 8));
    r->count = events;
    r->steer = in[28];
    r->view = in[29];
    if (ledger) {
        r->has_ledger = 1;
        for (unsigned b = 0; b < 4u; b++) {
            r->ledger |= (uint32_t)in[length - 4u + b] << (8u * b);
        }
    }
    {
        uint32_t v = 0;
        for (unsigned b = 0; b < 4u; b++) {
            v |= (uint32_t)in[30u + b] << (8u * b);
        }
        memcpy(&r->fov, &v, 4);
    }
    for (unsigned b = 0; b < 8u; b++) {
        r->target |= (uint64_t)in[34u + b] << (8u * b);
    }
    if (r->flags & LX_PSTK_FLAG_VIEW) {
        if (r->view > 3u || !isfinite(r->fov)) {
            return 0;
        }
    } else if (r->view || r->target) {
        return 0;
    } else {
        uint32_t v = 0;
        memcpy(&v, &r->fov, 4);
        if (v) {
            return 0;
        }
    }
    for (unsigned i = 0; i < 3u; i++) {
        uint32_t v = 0;
        for (unsigned b = 0; b < 4u; b++) {
            v |= (uint32_t)in[4u + 4u * i + b] << (8u * b);
        }
        memcpy(&r->cursor[i], &v, 4);
        if (!isfinite(r->cursor[i]) || (!(r->flags & LX_PSTK_FLAG_CURSOR) && v)) {
            return 0;
        }
        v = 0;
        for (unsigned b = 0; b < 4u; b++) {
            v |= (uint32_t)in[16u + 4u * i + b] << (8u * b);
        }
        memcpy(&r->aim[i], &v, 4);
        if (!isfinite(r->aim[i]) || (!(r->flags & LX_PSTK_FLAG_AIM) && v)) {
            return 0;
        }
    }
    if (r->steer > (1u | LX_PAIM_STEER_MANUAL | LX_PAIM_STEER_ASSIST) ||
        (!(r->flags & LX_PSTK_FLAG_AIM) && r->steer)) {
        return 0;
    }
    for (unsigned i = 0; i < r->count; i++) {
        const unsigned char *e = in + LX_PSTK_HEAD + LX_PSTK_EVENT * i;
        uint16_t head = (uint16_t)(e[0] | ((uint16_t)e[1] << 8));
        uint32_t v = 0;
        for (unsigned b = 0; b < 4u; b++) {
            v |= (uint32_t)e[2u + b] << (8u * b);
        }
        lx_pstk_event *x = &r->events[i];
        x->kind = (unsigned char)(head >> 14);
        x->id = (uint16_t)(head & 0x3fffu);
        x->value = v;
        if (x->id >= 512u) {
            return 0;
        }
        if (x->kind == LX_PSTK_ACTION && v) {
            return 0;
        }
        /* an edge has the answer of its player's own PC beside it (PSTK_SPACE_HELD) */
        if ((x->kind == LX_PSTK_STATE && v > 1u) || (x->kind == LX_PSTK_SPACE && v > 3u)) {
            return 0;
        }
        if (x->kind == LX_PSTK_SPACE && x->id != 8u) {
            return 0;
        }
        if (x->kind == LX_PSTK_RANGE) {
            float f = 0.0f;
            memcpy(&f, &v, 4);
            if (!isfinite(f)) {
                return 0;
            }
        }
        if (x->kind != LX_PSTK_SPACE && lx_pstk_verdict(x->kind, x->id) != LX_PSTK_REPLAY) {
            return 0;
        }
    }
    if (r->flags & LX_PSTK_FLAG_PICK) {
        const unsigned char *at = in + LX_PSTK_HEAD + LX_PSTK_EVENT * r->count;
        if (!(r->flags & LX_PSTK_FLAG_FIRE)) {
            return 0;
        }
        for (unsigned b = 0; b < 8u; b++) {
            r->pick |= (uint64_t)at[b] << (8u * b);
        }
        for (unsigned i = 0; i < 9u; i++) {
            uint32_t v = 0;
            for (unsigned b = 0; b < 4u; b++) {
                v |= (uint32_t)at[8u + 4u * i + b] << (8u * b);
            }
            float *f = i < 4u ? &r->pick_point[i] : i < 8u ? &r->pick_vector[i - 4u] : &r->pick_distance;
            memcpy(f, &v, 4);
            if (!isfinite(*f)) {
                return 0;
            }
        }
        if (!r->pick || !(r->pick_distance >= 0.0f)) {
            return 0;
        }
    }
    return 1;
}

/* ---- XLib::MultiMap walk & stock handler dispatch ---- */

static lx_imap_node *lx_imap_first(const unsigned char *header, int id, lx_imap_node **upper_out) {
    lx_imap_node *root = NULL;
    if (!header || !gate_read_local(header + 8u, &root, 8) || !root) {
        *upper_out = NULL;
        return NULL;
    }
    lx_imap_node *lo = NULL, *hi = NULL, *cur = root;
    unsigned steps = 0;
    while (cur && steps++ < 256u) {
        if (cur->key >= id) {
            lo = cur;
            cur = cur->left;
        } else {
            cur = cur->right;
        }
    }
    cur = root;
    steps = 0;
    while (cur && steps++ < 256u) {
        if (cur->key > id) {
            hi = cur;
            cur = cur->left;
        } else {
            cur = cur->right;
        }
    }
    *upper_out = hi;
    return lo && lo->key == id ? lo : NULL;
}

static lx_imap_node *lx_imap_next(lx_imap_node *n) {
    if (!n) {
        return NULL;
    }
    if (n->right) {
        n = n->right;
        for (unsigned steps = 0; n->left && steps < 256u; steps++) {
            n = n->left;
        }
        return n;
    }
    lx_imap_node *p = n->parent;
    for (unsigned steps = 0; p && p->right == n && steps < 256u; steps++) {
        n = p;
        p = p->parent;
    }
    return p;
}

static int lx_pstk_handler_ok(const void *handler) {
    if (!handler || !image) {
        return 0;
    }
    return handler == (const void *)LX(LX_PC_ACTION_HANDLER_VA) ||
           handler == (const void *)LX(LX_PC_STATE_HANDLER_VA) ||
           handler == (const void *)LX(LX_PC_RANGE_HANDLER_VA) ||
           handler == (const void *)LX(LX_FIRE_STATE_HANDLER_VA) ||
           handler == (const void *)LX(LX_PC_SPACE_VA);
}

static void lx_pstk_call_handler(void *handler, unsigned kind, int id, uint32_t value) {
    if (lx_pstk_dispatch_override) {
        lx_pstk_dispatch_override(kind, id, value);
        return;
    }
    if (kind == LX_PSTK_ACTION) {
        ((void (*)(int))handler)(id);
    } else if (kind == LX_PSTK_STATE) {
        ((void (*)(int, unsigned char))handler)(id, (unsigned char)value);
    } else if (kind == LX_PSTK_RANGE) {
        float f = 0.0f;
        memcpy(&f, &value, 4);
        ((void (*)(int, float))handler)(id, f);
    }
}

static unsigned char *lx_pstk_input_manager(void) {
    if (lx_pstk_input_override) {
        return lx_pstk_input_override;
    }
    unsigned char *mgr = NULL;
    if (!image || !gate_read_local(LX(LX_INPUT_MANAGER_VA), &mgr, 8)) {
        return NULL;
    }
    return mgr;
}

static int lx_pstk_replay_handlers_ok(unsigned char *mgr, const lx_pstk_event *x) {
    if (lx_pstk_dispatch_override || x->kind == LX_PSTK_SPACE) {
        return 1;
    }
    if (!mgr) {
        return 0;
    }
    unsigned char *header = mgr + LX_INPUT_MAP_ACTION + 0x40u * x->kind;
    lx_imap_node *upper = NULL;
    lx_imap_node *n = lx_imap_first(header, (int)x->id, &upper);
    for (unsigned steps = 0; n && n != upper && steps < 64u; n = lx_imap_next(n), steps++) {
        if (!lx_pstk_handler_ok(n->handler)) {
            return 0;
        }
    }
    return 1;
}

static void lx_pstk_replay_walk(unsigned char *mgr, unsigned kind, int id, uint32_t value) {
    if (lx_pstk_dispatch_override) {
        lx_pstk_dispatch_override(kind, id, value);
        return;
    }
    if (kind == LX_PSTK_SPACE) {
        ((void (*)(int, unsigned char))(void *)LX(LX_PC_SPACE_VA))(id, (unsigned char)(value & 1u));
        InterlockedIncrement64(&lx_pstk_space_replayed);
        return;
    }
    if (!mgr) {
        return;
    }
    unsigned char *header = mgr + LX_INPUT_MAP_ACTION + 0x40u * kind;
    lx_imap_node *upper = NULL;
    lx_imap_node *n = lx_imap_first(header, id, &upper);
    if (!n) {
        /* Fallback directly to pinned PlayerController handler if map has no registered entry. */
        void *direct = kind == LX_PSTK_ACTION  ? (void *)LX(LX_PC_ACTION_HANDLER_VA)
                       : kind == LX_PSTK_STATE ? (void *)LX(LX_PC_STATE_HANDLER_VA)
                                               : (void *)LX(LX_PC_RANGE_HANDLER_VA);
        lx_pstk_call_handler(direct, kind, id, value);
        return;
    }
    for (unsigned steps = 0; n && n != upper && steps < 64u; steps++) {
        lx_imap_node *next = lx_imap_next(n);
        lx_pstk_call_handler(n->handler, kind, id, value);
        n = next;
    }
}

/* ---- Pins ---- */

static int lx_pstk_pins(void) {
    if (!lx_pstk_pins_checked) {
        static const unsigned char p_disp[8] = {0x48, 0x8b, 0x4f, 0x48, 0x48, 0x85, 0xc9, 0x0f};
        int ok = lx_pslot_pins() && lx_pilot_pins() &&
                 lx_pslot_code_pin(LX_INPUT_STATE_DISPATCH_VA, 96u,
                                   "699620c93c65f6705da388ca43b93f96abe0a47f8a5894e95a11bf9543b20744", p_disp,
                                   sizeof(p_disp));
        lx_pstk_pins_checked = ok ? 1 : -1;
        if (!ok) {
            lx_pstk_arm_why = "stock_pins";
        }
    }
    return lx_pstk_pins_checked == 1;
}

/* ---- Capture, staging, and per-tick replay ---- */

static int lx_pstk_inject(unsigned kind, unsigned id, uint32_t value) {
    if (!lx_pstk_armed || !lx_pstk_capturing || kind >= LX_PSTK_SPACE || id >= 512u) {
        return 0;
    }
    if (lx_pstk_verdict(kind, (int)id) != LX_PSTK_REPLAY) {
        return 0;
    }
    if (lx_pstk_pending_count >= LX_PSTK_EVENTS_MAX) {
        return 0;
    }
    lx_pstk_event *e = &lx_pstk_pending_events[lx_pstk_pending_count++];
    e->kind = (unsigned char)kind;
    e->id = (uint16_t)id;
    e->value = value;
    InterlockedIncrement64(&lx_pstk_injected);
    InterlockedIncrement64(&lx_pstk_recorded);
    return 1;
}

static int lx_pstk_local_press(unsigned kind, unsigned id, uint32_t value) {
    if (!lx_pstk_armed || kind >= LX_PSTK_SPACE || id >= 512u || lx_pstk_local_q_count >= LX_PSTK_LOCAL_QUEUE) {
        return 0;
    }
    if (lx_pstk_verdict(kind, (int)id) != LX_PSTK_LOCAL) {
        return 0;
    }
    lx_pstk_local_q[lx_pstk_local_q_count].kind = kind;
    lx_pstk_local_q[lx_pstk_local_q_count].id = id;
    lx_pstk_local_q[lx_pstk_local_q_count].value = value;
    ++lx_pstk_local_q_count;
    InterlockedIncrement64(&lx_pstk_local_pressed);
    return 1;
}

static int lx_pstk_capture(uint64_t tick, unsigned char *out, unsigned *length, const char **why) {
    if (!lx_pstk_armed || !lx_pstk_capturing) {
        *why = "not_capturing";
        return 0;
    }
    if (!lx_pstk_capture_start || tick < lx_pstk_capture_start) {
        *why = "not_live";
        return 0;
    }
    lx_pstk_record r;
    memset(&r, 0, sizeof(r));
    r.capture16 = (uint16_t)tick;
    if (image) {
        unsigned char flight = 0;
        if (gate_read_local(LX(LX_PC_FLIGHT_VA), &flight, 1) && flight) {
            r.flags |= LX_PSTK_FLAG_ACTIVE;
        }
        unsigned char triggers[4] = {0};
        if (gate_read_local(LX(LX_PC_TRIGGERS_VA), triggers, 4)) {
            if (triggers[0] || triggers[1] || lx_pstk_local_fire) {
                r.flags |= LX_PSTK_FLAG_FIRE;
            }
            if (triggers[2] || triggers[3] || lx_pstk_local_fire2) {
                r.flags |= LX_PSTK_FLAG_FIRE2;
            }
        }
    } else {
        if (lx_pstk_local_fire) {
            r.flags |= LX_PSTK_FLAG_FIRE;
        }
        if (lx_pstk_local_fire2) {
            r.flags |= LX_PSTK_FLAG_FIRE2;
        }
    }
    if (lx_pstk_cursor_scripted) {
        memcpy(r.cursor, lx_pstk_cursor_script, sizeof(r.cursor));
        r.flags |= LX_PSTK_FLAG_CURSOR;
        lx_pstk_cursor_scripted = 0;
    }
    if (lx_paim_sample_capture(stats.slot ? stats.slot : 1u, r.aim, &r.steer)) {
        r.flags |= LX_PSTK_FLAG_AIM;
    }
    r.count = lx_pstk_pending_count;
    if (r.count) {
        memcpy(r.events, lx_pstk_pending_events, r.count * sizeof(*r.events));
        lx_pstk_pending_count = 0;
    }
    uint32_t ledger = 0;
    if (lx_pilot_early && lx_pearly_ledger_at(tick, &ledger)) {
        r.has_ledger = 1;
        r.ledger = ledger;
    }
    *length = lx_pstk_encode(&r, out);
    return 1;
}

static int lx_pstk_stage(unsigned slot, const unsigned char *bytes, unsigned length, uint64_t now) {
    if (!lx_pstk_armed || slot < 1u || slot > LX_PILOT_SLOTS || !(lx_pstk_slot_mask & (1u << (slot - 1u)))) {
        return 0;
    }
    lx_pstk_record tmp;
    if (!lx_pstk_decode(bytes, length, &tmp)) {
        return 0;
    }
    uint64_t back = (uint16_t)(now - tmp.capture16);
    if (back > now) {
        return 0;
    }
    uint64_t capture = now - back;
    uint64_t apply = capture + lx_pilot_delay;
    if (lx_pilot_early && capture && apply == now) {
        const lx_pstk_staged *done = &lx_pstk_ring[slot - 1u][apply % LX_PSTK_RING];
        return done->tick == apply && done->length == length && !memcmp(done->bytes, bytes, length);
    }
    if (!capture || capture < lx_pstk_capture_start || apply <= now || apply >= now + LX_PSTK_RING) {
        return 0;
    }
    lx_pstk_staged *st = &lx_pstk_ring[slot - 1u][apply % LX_PSTK_RING];
    if (st->present && st->tick == apply) {
        return st->length == length && !memcmp(st->bytes, bytes, length);
    }
    st->tick = apply;
    st->length = length;
    st->present = 1;
    memcpy(st->bytes, bytes, length);
    InterlockedIncrement64(&lx_pstk_staged_count);
    return 1;
}

static int lx_pstk_slot_replay(unsigned k) {
    if (k < 2u || k > LX_PILOT_SLOTS) {
        return 0;
    }
    lx_pstk_slot_frame *f = &lx_pstk_slot_frames[k - 1u];
    if (f->tick != lx_pstk_frame_tick) {
        return 0;
    }
    unsigned char *mgr = lx_pstk_input_manager();
    if (!mgr && !lx_pstk_dispatch_override) {
        return 0;
    }
    for (unsigned i = 0; i < f->r.count; i++) {
        lx_pstk_event *x = &f->r.events[i];
        lx_pstk_replay_walk(mgr, x->kind, (int)x->id, x->value);
    }
    if (image) {
        unsigned char fl = 0;
        if (gate_read_local(LX(LX_PC_FLIGHT_VA), &fl, 1)) {
            f->flight = fl != 0;
            f->flight_known = 1;
        }
    }
    InterlockedExchangeAdd64(&lx_pstk_replayed, (LONG64)f->r.count);
    return 1;
}

static int lx_pstk_frame(uint64_t tick, const char **why) {
    if (!lx_pstk_armed) {
        return 1;
    }
    lx_pstk_frame_tick = tick;
    lx_pstk_frame_events = 0;
    lx_pstk_frame_hash = 0;
    if (tick < lx_pstk_first_apply || tick > lx_pilot_stop) {
        return 1;
    }
    unsigned char *mgr = lx_pstk_input_manager();
    /* Slot 1 replay on canonical P_1. */
    if (lx_pstk_slot_mask & 1u) {
        lx_pstk_staged *e = &lx_pstk_ring[0][tick % LX_PSTK_RING];
        lx_pstk_record r;
        if (lx_pilot_held) {
            r = lx_pstk_last_record[0];
            r.count = 0;
            r.has_ledger = 0;
            r.flags &= (unsigned char)~LX_PSTK_FLAG_HITCH;
        } else if (!e->present || e->tick != tick) {
            *why = "stock_missing";
            return 0;
        } else if (!lx_pstk_decode(e->bytes, e->length, &r) ||
                   r.capture16 != (uint16_t)(tick - lx_pilot_delay)) {
            *why = "stock_delay_mismatch";
            return 0;
        } else {
            lx_pstk_last_record[0] = r;
        }
        for (unsigned i = 0; i < r.count; i++) {
            if (!lx_pstk_replay_handlers_ok(mgr, &r.events[i])) {
                *why = "stock_foreign_handler";
                return 0;
            }
        }
        for (unsigned i = 0; i < r.count; i++) {
            lx_pstk_replay_walk(mgr, r.events[i].kind, (int)r.events[i].id, r.events[i].value);
        }
        InterlockedExchangeAdd64(&lx_pstk_replayed, (LONG64)r.count);
        if (r.flags & LX_PSTK_FLAG_CURSOR) {
            memcpy(lx_pstk_cursor_replay, r.cursor, sizeof(lx_pstk_cursor_replay));
        } else {
            memset(lx_pstk_cursor_replay, 0, sizeof(lx_pstk_cursor_replay));
        }
        lx_pstk_aim_valid[0] = (r.flags & LX_PSTK_FLAG_AIM) != 0;
        memcpy(lx_pstk_aim_replay[0], r.aim, sizeof(lx_pstk_aim_replay[0]));
        lx_pstk_aim_steer[0] = r.steer;
        lx_pstk_aim_tick[0] = tick;
        lx_pstk_fire_tick[0] = tick;
        lx_pstk_fire_on[0] = (r.flags & LX_PSTK_FLAG_FIRE) != 0;
        lx_pstk_fire2_on[0] = (r.flags & LX_PSTK_FLAG_FIRE2) != 0;
        lx_pstk_frame_events = r.count;
        lx_pstk_frame_hash = lx_pilot_held ? 0 : lx_pstk_fnv(e->bytes, e->length, LX_PSTK_DOMAIN);
        if (!lx_pilot_held) {
            e->present = 0;
            InterlockedIncrement64(&lx_pstk_records);
        }
        if (image) {
            unsigned char fl = 0;
            if (gate_read_local(LX(LX_PC_FLIGHT_VA), &fl, 1)) {
                lx_pstk_flight = fl != 0;
                lx_pstk_flight_known = 1;
            }
        }
    }
    /* Slots 2..N: decode, validate, and replay in each seated slot's scope. */
    for (unsigned k = 2u; k <= LX_PILOT_SLOTS; k++) {
        if (!(lx_pstk_slot_mask & (1u << (k - 1u)))) {
            continue;
        }
        if (lx_pilot_absent_mask & (1u << (k - 1u))) {
            lx_pstk_fire_tick[k - 1u] = tick;
            lx_pstk_fire_on[k - 1u] = 0;
            lx_pstk_fire2_on[k - 1u] = 0;
            continue;
        }
        lx_pstk_staged *s = &lx_pstk_ring[k - 1u][tick % LX_PSTK_RING];
        lx_pstk_slot_frame *f = &lx_pstk_slot_frames[k - 1u];
        lx_pstk_record q;
        if (lx_pilot_held) {
            q = lx_pstk_last_record[k - 1u];
            q.count = 0;
            q.has_ledger = 0;
            q.flags &= (unsigned char)~LX_PSTK_FLAG_HITCH;
        } else {
            if (!s->present || s->tick != tick) {
                *why = "stock_missing_slot";
                return 0;
            }
            if (!lx_pstk_decode(s->bytes, s->length, &q) ||
                q.capture16 != (uint16_t)(tick - lx_pilot_delay)) {
                *why = "stock_delay_mismatch";
                return 0;
            }
            lx_pstk_last_record[k - 1u] = q;
        }
        for (unsigned i = 0; i < q.count; i++) {
            if (!lx_pstk_replay_handlers_ok(mgr, &q.events[i])) {
                *why = "stock_foreign_handler";
                return 0;
            }
        }
        f->tick = tick;
        f->r = q;
        f->hash = lx_pilot_held ? 0 : lx_pstk_fnv(s->bytes, s->length, LX_PSTK_DOMAIN + k);
        if (!lx_pilot_held) {
            s->present = 0;
        }
        lx_pstk_aim_valid[k - 1u] = (q.flags & LX_PSTK_FLAG_AIM) != 0;
        memcpy(lx_pstk_aim_replay[k - 1u], q.aim, sizeof(lx_pstk_aim_replay[k - 1u]));
        lx_pstk_aim_steer[k - 1u] = q.steer;
        lx_pstk_aim_tick[k - 1u] = tick;
        lx_pstk_fire_tick[k - 1u] = tick;
        lx_pstk_fire_on[k - 1u] = (q.flags & LX_PSTK_FLAG_FIRE) != 0;
        lx_pstk_fire2_on[k - 1u] = (q.flags & LX_PSTK_FLAG_FIRE2) != 0;
        if (lx_pslots[k].seated && lx_pslot_enter(k)) {
            lx_pstk_slot_replay(k);
            lx_pslot_leave();
        }
        InterlockedIncrement64(&lx_pstk_records);
    }
    /* Drain queued local presentation keys (never simulated). */
    for (unsigned i = 0; i < lx_pstk_local_q_count; i++) {
        lx_pstk_replay_walk(mgr, lx_pstk_local_q[i].kind, (int)lx_pstk_local_q[i].id, lx_pstk_local_q[i].value);
    }
    lx_pstk_local_q_count = 0;
    return 1;
}

static void lx_pstk_restore(void) {
    lx_pstk_armed = 0;
    lx_pstk_capturing = 0;
    lx_pstk_pending_count = 0;
    lx_pstk_local_q_count = 0;
    lx_pstk_stage_name = "off";
}

/* ---- Receipt & status formatting ---- */

static int lx_pstk_frame_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, "PSTOCK_1:%llu:%u:%016llx:%u:%016llx",
                     (unsigned long long)lx_pstk_frame_tick, lx_pstk_frame_events,
                     (unsigned long long)lx_pstk_frame_hash, lx_pstk_flight, (unsigned long long)lx_pstk_settings);
    for (unsigned k = 2u; n > 0 && (size_t)n < capacity && k <= LX_PILOT_SLOTS; k++) {
        const lx_pstk_slot_frame *f = &lx_pstk_slot_frames[k - 1u];
        if (!(lx_pstk_slot_mask & (1u << (k - 1u)))) {
            continue;
        }
        int fresh = f->tick == lx_pstk_frame_tick;
        int more = snprintf(out + n, capacity - (size_t)n, "|S%u:%u:%016llx:%u", k, fresh ? f->r.count : 0u,
                            (unsigned long long)(fresh ? f->hash : 0), f->flight);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lx_pstk_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "armed=%d stage=%s why=%s stock=%s slots=%x flight=%u/%u capture_start=%llu first_apply=%llu "
            "recorded=%lld replayed=%lld records=%lld staged=%lld space=%lld injected=%lld local_pressed=%lld own=%d",
            lx_pstk_armed, lx_pstk_stage_name, lx_pstk_arm_why, lx_pstk_capturing ? "capture" : "replay",
            lx_pstk_slot_mask, lx_pstk_flight, lx_pstk_flight_known, (unsigned long long)lx_pstk_capture_start,
            (unsigned long long)lx_pstk_first_apply, (long long)lx_pstk_recorded, (long long)lx_pstk_replayed,
            (long long)lx_pstk_records, (long long)lx_pstk_staged_count, (long long)lx_pstk_space_replayed,
            (long long)lx_pstk_injected, (long long)lx_pstk_local_pressed, lx_pstk_own_options);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lx_pstk_unhex(const char *text, size_t length, unsigned char *out, unsigned capacity, unsigned *n) {
    if (!text || !length || (length & 1u) || length / 2u > capacity) {
        return 0;
    }
    for (size_t i = 0; i < length; i++) {
        char c = text[i];
        unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                     : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                            : 16u;
        if (d > 15u) {
            return 0;
        }
        if (i & 1u) {
            out[i / 2u] = (unsigned char)(out[i / 2u] | d);
        } else {
            out[i / 2u] = (unsigned char)(d << 4);
        }
    }
    *n = (unsigned)(length / 2u);
    return 1;
}

/* ---- Lua surface (100% compatible with Windows pilot_stock/c_kept_lua.h) ---- */

static int lua_pilot_stock(lua_State *L) {
    double capture = p_lua_tonumber(L, 1), slots = p_lua_tonumber(L, 2), own = p_lua_tonumber(L, 3);
    if (slots == 0.0) {
        slots = 1.0;
    }
    lx_pstk_arm_why = "arguments";
    int ok = (capture == 0.0 || capture == 1.0) && (own == 0.0 || own == 1.0) && isfinite(slots) &&
             floor(slots) == slots && slots >= 1.0 && slots < (double)(1u << LX_PILOT_SLOTS);
    if (ok) {
        if (!accept_ui() || !stats.active || !lx_pilot_armed || lx_pilot_source != LX_PILOT_SOURCE_WIRE) {
            lx_pstk_arm_why = "state";
            ok = 0;
        } else if (lx_pstk_armed) {
            ok = lx_pstk_capturing == (capture == 1.0) && lx_pstk_slot_mask == (unsigned)slots &&
                 lx_pstk_own_options == (own == 1.0);
            if (!ok) {
                lx_pstk_arm_why = "mismatch";
            }
        } else if (stats.issued) {
            lx_pstk_arm_why = "late";
            ok = 0;
        } else if (!lx_pstk_pins()) {
            ok = 0;
        } else {
            memset(lx_pstk_ring, 0, sizeof(lx_pstk_ring));
            memset(lx_pstk_slot_frames, 0, sizeof(lx_pstk_slot_frames));
            memset(lx_pstk_last_record, 0, sizeof(lx_pstk_last_record));
            lx_pstk_pending_count = 0;
            lx_pstk_capturing = capture == 1.0;
            lx_pstk_slot_mask = (unsigned)slots;
            lx_pstk_own_options = own == 1.0;
            lx_pstk_capture_start = lx_pilot_start;
            lx_pstk_first_apply = lx_pilot_start + lx_pilot_delay;
            lx_pstk_armed = 1;
            lx_pstk_stage_name = "armed";
            lx_pstk_arm_why = "-";
            if (lx_pstk_slot_mask & ~1u) {
                lx_pslot_mask = lx_pstk_slot_mask;
                lx_pslot_armed = 1;
                lx_pslot_stage = "armed";
            }
        }
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_pstk_arm_why, strlen(lx_pstk_arm_why));
    return 2;
}

static int lua_pilot_stock_pins(lua_State *L) {
    lx_pstk_arm_why = "thread";
    int ok = accept_ui() && image != NULL && lx_pstk_pins();
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, lx_pstk_arm_why, strlen(lx_pstk_arm_why));
    return 2;
}

static int lua_pilot_stock_capture(lua_State *L) {
    unsigned char record[LX_PSTK_BYTES_MAX];
    char hex[2u * LX_PSTK_BYTES_MAX + 1u];
    unsigned length = 0;
    const char *why = "ui";
    if (!accept_ui() || boot_phase != 3 || !stats.active || !lx_pstk_armed ||
        !lx_pstk_capture(stats.issued, record, &length, &why)) {
        p_lua_pushnil(L);
        p_lua_pushlstring(L, why, strlen(why));
        return 2;
    }
    lx_pilot_hex(record, length, hex);
    p_lua_pushlstring(L, hex, 2u * length);
    return 1;
}

static int lua_pilot_stock_apply(lua_State *L) {
    double slot = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    unsigned char record[LX_PSTK_BYTES_MAX];
    unsigned n = 0;
    int ok = accept_ui() && stats.active && boot_phase == 3 && lx_pstk_armed && isfinite(slot) &&
             floor(slot) == slot && slot >= 1.0 && slot <= LX_PILOT_SLOTS &&
             lx_pstk_unhex(text, length, record, sizeof(record), &n) &&
             lx_pstk_stage((unsigned)slot, record, n, stats.issued);
    if (!ok && lx_pstk_armed) {
        InterlockedIncrement64(&lx_pstk_failures);
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_stock_frame(lua_State *L) {
    char out[1024];
    int n = accept_ui() && lx_pstk_armed ? lx_pstk_frame_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_stock_status(lua_State *L) {
    char out[512];
    int n = lx_pstk_status(out, sizeof(out));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_stock_cursor(lua_State *L) {
    float v[3];
    int ok = accept_ui() && stats.active && boot_phase == 3 && lx_pstk_capturing;
    for (int i = 0; i < 3; i++) {
        double d = p_lua_tonumber(L, i + 1);
        v[i] = (float)d;
        ok = ok && isfinite(d) && fabs(d) <= 1.0;
    }
    if (ok) {
        memcpy(lx_pstk_cursor_script, v, sizeof(v));
        lx_pstk_cursor_scripted = 1;
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_stock_inject(lua_State *L) {
    size_t len = 0;
    const char *kind = p_lua_tolstring(L, 1, &len);
    double id = p_lua_tonumber(L, 2), value = p_lua_tonumber(L, 3);
    unsigned k = kind && !strcmp(kind, "action")  ? LX_PSTK_ACTION
                 : kind && !strcmp(kind, "state") ? LX_PSTK_STATE
                 : kind && !strcmp(kind, "range") ? LX_PSTK_RANGE
                                                  : LX_PSTK_KINDS;
    uint32_t bits = 0;
    int ok = 0;
    if (k < LX_PSTK_SPACE && isfinite(id) && floor(id) == id && id >= 0.0 && id < 512.0 && isfinite(value) &&
        accept_ui() && stats.active && boot_phase == 3) {
        if (k == LX_PSTK_RANGE) {
            float f = (float)value;
            memcpy(&bits, &f, 4);
            ok = lx_pstk_inject(k, (unsigned)id, bits);
        } else if (value == 0.0 || value == 1.0) {
            bits = (uint32_t)value;
            if (k == LX_PSTK_STATE && (id == 0x18 || id == 0x19 || id == 0x30 || id == 0x31)) {
                if (lx_pstk_capturing) {
                    if (id == 0x18 || id == 0x19) {
                        lx_pstk_local_fire = (unsigned char)bits;
                    } else {
                        lx_pstk_local_fire2 = (unsigned char)bits;
                    }
                    ok = 1;
                }
            } else {
                ok = lx_pstk_inject(k, (unsigned)id, bits);
            }
        }
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_stock_local(lua_State *L) {
    size_t len = 0;
    const char *kind = p_lua_tolstring(L, 1, &len);
    double id = p_lua_tonumber(L, 2), value = p_lua_tonumber(L, 3);
    unsigned k = kind && !strcmp(kind, "action")  ? LX_PSTK_ACTION
                 : kind && !strcmp(kind, "state") ? LX_PSTK_STATE
                 : kind && !strcmp(kind, "range") ? LX_PSTK_RANGE
                                                  : LX_PSTK_KINDS;
    uint32_t bits = 0;
    int ok = 0;
    if (k < LX_PSTK_SPACE && isfinite(id) && floor(id) == id && id >= 0.0 && id < 512.0 && isfinite(value) &&
        accept_ui() && stats.active && boot_phase == 3) {
        if (k == LX_PSTK_RANGE) {
            float f = (float)value;
            memcpy(&bits, &f, 4);
            ok = lx_pstk_local_press(k, (unsigned)id, bits);
        } else if (value == 0.0 || value == 1.0) {
            bits = (uint32_t)value;
            ok = lx_pstk_local_press(k, (unsigned)id, bits);
        }
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

static int lua_pilot_input_bank(lua_State *L) {
    if (!accept_ui() || !image) {
        p_lua_pushnil(L);
        return 1;
    }
    unsigned char flight = 0, keys[4] = {0}, steer_lock = 0;
    uint64_t autopilot = 0;
    float ramp[3] = {0}, rot[3] = {0};
    if (!gate_read_local(LX(LX_PC_FLIGHT_VA), &flight, 1) ||
        !gate_read_local(LX(0x3d8da58u), &autopilot, 8) ||
        !gate_read_local(LX(0x3d8da68u), keys, 4) ||
        !gate_read_local(LX(0x3d8d9acu), ramp, 12) ||
        !gate_read_local(LX(0x3d8d9d0u), rot, 12) ||
        !gate_read_local(LX(LX_PC_STEER_SAVED_VA + 1u), &steer_lock, 1)) {
        p_lua_pushnil(L);
        return 1;
    }
    char scope[16] = "-";
    if (lx_pres_is_open()) {
        snprintf(scope, sizeof(scope), "pres:%u", lx_pres_current_slot());
    } else if (lx_pslot_active_scope) {
        snprintf(scope, sizeof(scope), "sim:%u", lx_pslot_active_scope);
    }
    char out[224];
    int n = snprintf(
            out, sizeof(out),
            "flight=%u ap=%u keys=%02x%02x%02x%02x ramp=%.3f/%.3f/%.3f rot=%.3f/%.3f/%.3f lock=%u/0 scope=%s",
            (unsigned)flight, autopilot ? 1u : 0u, keys[0], keys[1], keys[2], keys[3], (double)ramp[0],
            (double)ramp[1], (double)ramp[2], (double)rot[0], (double)rot[1], (double)rot[2],
            (unsigned)steer_lock, scope);
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_pilot_why(lua_State *L) {
    const char *why = strcmp(lx_pstk_arm_why, "-") ? lx_pstk_arm_why
                      : strcmp(lx_pslot_why, "-")  ? lx_pslot_why
                                                   : lx_pilot_stage;
    p_lua_pushlstring(L, why, strlen(why));
    return 1;
}
