/* Pilot join modules, part: st, settings X4's save does not hold as the session has them, at the join save T.
 * The number the next rule gets, one per kind (blacklists, fight rules, trade rules): X4's load sets it to the
 * highest rule there is; where the newest rule was deleted, the session stands higher. It counts in every receipt
 * (UIFAC_1), and the next rule would get another number on the joiner.
 * The own settings of slots 2..8 (presentation/ui/menus/player_settings: paint, clothing, loadout level, the two waits,
 * illegal wares, the reservation): that table is filled once, from player 1's settings of that moment, so a joiner
 * would fill it from player 1's settings at T. Themes and wares go over by X4's hash of their ID.
 * The log's row JOIN_SETTINGS (both sides) says what went over.
 * History: docs/native/history/pilot_join.md, 24 Dec */

#define PJOIN_ST_WARES 512u /* of all slots together */
#define PJOIN_ST_THEMES 4u  /* paint, its last valid, clothing, its last valid */
#define PJOIN_ST_NODE 0x30u /* X4's list of themes holds the theme itself, behind the node's key: its ID's hash */
typedef struct {
    uint64_t theme[PJOIN_ST_THEMES];
    uint32_t level, filled, first, wares; /* filled: 1, or 2 where a ware did not go over: the joiner keeps its own */
    unsigned char waits[2], reserve, unused[5];
} pjoin_st_slot;
typedef struct {
    uint64_t tick; /* T; 0: the saver stood in a slot's scope and nothing went over */
    int32_t counter[UIFAC_KINDS]; /* by kind from 1; -1: not readable */
    uint32_t armed, wares;
    pjoin_st_slot slot[PILOT_SLOTS];
    uint64_t ware[PJOIN_ST_WARES];
} pjoin_st;
static pjoin_st pjoin_st_tx, pjoin_st_rx;
static int pjoin_st_seen;

/* ---- X4's lists by ID ---- */

/* X4's hash of a ware's ID, the key its list is sorted by; 0 none or not readable. */
static uint64_t pjoin_st_key(const unsigned char *ware) {
    uint64_t size = 0, capacity = 0, h = 0x811c9dc5ull;
    const unsigned char *text = ware + X4_OFF_WARE_ID;
    char id[128];
    if (!ware || !read_local(text + 0x10, &size, 8) || !read_local(text + 0x18, &capacity, 8) || !size ||
        size > sizeof(id) || (capacity > 15u && !read_local(text, &text, 8)) || !read_local(text, id, (size_t)size)) {
        return 0;
    }
    for (uint64_t i = 0; i < size; i++) {
        h = h * 0x1000193ull ^ (uint64_t)(int64_t)(signed char)id[i];
    }
    return h;
}
/* The node of `key` at or below `node`, NULL none. */
static unsigned char *pjoin_st_below(unsigned char *node, uint64_t key) {
    for (unsigned d = 0; node && d < UIFAC_DEPTH_MAX; d++) {
        uint64_t at = 0;
        if (!read_local(node + UIFAC_N_KEY, &at, 8) || at == key) {
            return at == key ? node : NULL;
        }
        if (!read_local(node + (at < key ? UIFAC_N_RIGHT : UIFAC_N_LEFT), &node, 8)) {
            return NULL;
        }
    }
    return NULL;
}
/* The theme of `key`, from any other theme up X4's list of them: its address is not one the build table knows. */
static unsigned char *pjoin_st_theme(unsigned char *known, uint64_t key) {
    unsigned char *node = known ? known - PJOIN_ST_NODE : NULL, *up = NULL, *left = NULL, *right = NULL;
    for (unsigned d = 0; node && key && d < UIFAC_DEPTH_MAX; d++) {
        unsigned char *found = pjoin_st_below(node, key);
        if (found) {
            return found + PJOIN_ST_NODE;
        }
        if (!read_local(node, &up, 8) || !up || !read_local(up + UIFAC_N_LEFT, &left, 8) ||
            !read_local(up + UIFAC_N_RIGHT, &right, 8) || (left != node && right != node)) {
            return NULL;
        }
        node = up;
    }
    return NULL;
}
static void *pjoin_st_ware(uint64_t key) {
    unsigned char *list = NULL, *node = NULL, *ware = NULL;
    if (!key || !read_local(X4B(pnat_base, X4_RVA_WARE_DB_DATABASE), &list, 8) || !list ||
        !read_local(list + X4_OFF_WARE_DB_DATABASE_MAP + UIFAC_N_LEFT, &node, 8) ||
        !(node = pjoin_st_below(node, key)) || !read_local(node + UIFAC_N_VALUE, &ware, 8)) {
        return NULL;
    }
    return ware;
}

static void pjoin_st_row(const char *side, const pjoin_st *g, const int32_t *before, unsigned differed,
                         unsigned lost) {
    char row[400];
    unsigned filled = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        filled |= g->slot[k - 1].filled ? 1u << (k - 1) : 0u;
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_SETTINGS tick=%llu side=%s rules=%d,%d,%d before=%d,%d,%d "
                           "armed=%u slots=%x wares=%u differed=%u lost=%u\r\n",
                           (unsigned long long)g->tick, side, g->counter[1], g->counter[2], g->counter[3], before[1],
                           before[2], before[3], g->armed, filled, g->wares, differed, lost);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
static void pjoin_st_counters(int32_t counter[UIFAC_KINDS]) {
    counter[0] = 0;
    for (unsigned kind = 1; kind < UIFAC_KINDS; kind++) {
        unsigned char *manager = NULL;
        if (!read_local(X4B(pnat_base, uifac_manager_rva[kind]), &manager, 8) || !manager ||
            !read_local(manager, &counter[kind], 4)) {
            counter[kind] = -1;
        }
    }
}

/* ---- The saver ---- */

static void pjoin_st_pack_slot(pjoin_st *g, unsigned k, unsigned *lost) {
    const unsigned char *const v = pss_slots[k].values;
    pjoin_st_slot *const to = &g->slot[k - 1];
    uint64_t capacity = 0, size = 0;
    const unsigned char *wares = v + PSS_AT_WARES;
    for (unsigned i = 0; i < PJOIN_ST_THEMES; i++) {
        const unsigned char *theme = NULL;
        memcpy(&theme, v + PSS_AT_PAINT + 8u * i, 8);
        *lost += theme && !read_local(theme - PJOIN_ST_NODE + UIFAC_N_KEY, &to->theme[i], 8);
    }
    memcpy(&to->level, v + PSS_AT_LEVEL, 4);
    memcpy(to->waits, v + PSS_AT_WAITS, 2);
    to->reserve = v[PSS_AT_RESERVE];
    to->filled = 1;
    to->first = g->wares;
    memcpy(&capacity, wares + X4_OFF_WARE_VECTOR_PLAYER_ILLEGAL_WARES_CAPACITY, 8);
    memcpy(&size, wares + X4_OFF_WARE_VECTOR_PLAYER_ILLEGAL_WARES_SIZE, 8);
    if (capacity != 4u) {
        memcpy(&wares, wares, 8);
    }
    for (uint64_t i = 0; i < size; i++) {
        const unsigned char *ware = NULL;
        uint64_t key = 0;
        if (g->wares >= PJOIN_ST_WARES || !read_local(wares + 8u * i, &ware, 8) || !(key = pjoin_st_key(ware)) ||
            pjoin_st_ware(key) != ware) {
            to->filled = 2;
            ++*lost;
            break;
        }
        g->ware[g->wares++] = key;
        ++to->wares;
    }
}
static void pjoin_st_pack(uint64_t t) {
    pjoin_st *g = &pjoin_st_tx;
    unsigned lost = 0;
    memset(g, 0, sizeof(*g));
    if (!pnat_base || pres_open || pstk_scope_slot || pss_swap_slot) {
        return;
    }
    g->tick = t;
    pjoin_st_counters(g->counter);
    g->armed = pss_armed != 0;
    for (unsigned k = 2; g->armed && k <= PILOT_SLOTS; k++) {
        if (pss_slots[k].filled) {
            pjoin_st_pack_slot(g, k, &lost);
        }
    }
    pjoin_st_row("session", g, g->counter, 0, lost);
}

/* ---- The joiner ---- */

/* The slots' ranges in the list of wares are the list's own. */
static int pjoin_st_sound(const pjoin_st *g) {
    if (g->wares > PJOIN_ST_WARES) {
        return 0;
    }
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        if (g->slot[i].wares > g->wares || g->slot[i].first > g->wares - g->slot[i].wares) {
            return 0;
        }
    }
    return 1;
}
/* Slot k's wares, in the session's order, or its own when one of them is not known here. */
static unsigned pjoin_st_apply_wares(const pjoin_st *g, const pjoin_st_slot *from, unsigned char *vector) {
    void *ware[PJOIN_ST_WARES];
    const uint64_t none = 0;
    if (from->filled != 1) {
        return 1;
    }
    for (unsigned i = 0; i < from->wares; i++) {
        if (!(ware[i] = pjoin_st_ware(g->ware[from->first + i]))) {
            return 1;
        }
    }
    memcpy(vector + X4_OFF_WARE_VECTOR_PLAYER_ILLEGAL_WARES_SIZE, &none, 8);
    for (unsigned i = 0; i < from->wares; i++) {
        pss_fn.push_back(vector, &ware[i]);
    }
    return 0;
}
static void pjoin_st_apply_slot(const pjoin_st *g, unsigned k, unsigned char *known, unsigned *differed,
                                unsigned *lost) {
    const pjoin_st_slot *from = &g->slot[k - 1];
    pss_slot_t *s = &pss_slots[k];
    unsigned char *const v = s->values, was[PSS_AT_WARES];
    const uint64_t inline_wares = 4;
    if (!from->filled) { /* the next pass fills it here as in the session */
        *differed += s->filled != 0;
        s->filled = 0;
        s->used = 0;
        return;
    }
    if (!s->filled) {
        memset(v, 0, PSS_BLOCK);
        memcpy(v + PSS_AT_WARES + X4_OFF_WARE_VECTOR_PLAYER_ILLEGAL_WARES_CAPACITY, &inline_wares, 8);
    }
    memcpy(was, v, sizeof(was));
    for (unsigned i = 0; i < PJOIN_ST_THEMES; i++) {
        unsigned char *theme = pjoin_st_theme(known, from->theme[i]);
        if (theme || !from->theme[i]) {
            memcpy(v + PSS_AT_PAINT + 8u * i, &theme, 8);
        } else {
            ++*lost;
        }
    }
    memcpy(v + PSS_AT_LEVEL, &from->level, 4);
    memcpy(v + PSS_AT_WAITS, from->waits, 2);
    *differed += !s->filled || memcmp(was, v, sizeof(was)) || v[PSS_AT_RESERVE] != from->reserve;
    v[PSS_AT_RESERVE] = from->reserve;
    *lost += pjoin_st_apply_wares(g, from, v + PSS_AT_WARES);
    s->filled = 1;
}
/* Before the joiner's first pass of the settings at T+1. */
static void pjoin_st_apply(void) {
    const pjoin_st *g = &pjoin_st_rx;
    int32_t before[UIFAC_KINDS];
    unsigned differed = 0, lost = 0;
    unsigned char *known = NULL, *const player = pnat_base ? pjoin_b1_player() : NULL;
    if (!pjoin_st_seen || !g->tick || !pnat_base) {
        return;
    }
    pjoin_st_counters(before);
    for (unsigned kind = 1; kind < UIFAC_KINDS; kind++) {
        unsigned char *manager = NULL;
        if (g->counter[kind] < 0 || before[kind] < 0) {
            lost += g->counter[kind] != before[kind];
        } else if (g->counter[kind] != before[kind] &&
                   read_local(X4B(pnat_base, uifac_manager_rva[kind]), &manager, 8)) {
            memcpy(manager, &g->counter[kind], 4);
            ++differed;
        }
    }
    if (g->armed && pss_armed && pss_fn.push_back && player && !pss_swap_slot) {
        for (unsigned i = 0; i < PJOIN_ST_THEMES && !known; i++) { /* any theme player 1 has */
            read_local(player + pss_regions[PSS_R_THEMES].offset + 8u * i, &known, 8);
        }
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            pjoin_st_apply_slot(g, k, known, &differed, &lost);
        }
    } else {
        lost += g->armed;
    }
    pjoin_st_row("joiner", g, before, differed, lost);
}
