/* Faction present, part: the faction tree exchange at a scope's entry and exit. */

/* ---- The faction tree exchange ---- */

/* Reads and writes of 8-byte words in the tree, and an exchange of n bytes. */
static void *fpres_get(const unsigned char *at) {
    void *v;
    memcpy(&v, at, 8);
    return v;
}
static void fpres_put(unsigned char *at, void *v) {
    memcpy(at, &v, 8);
}
static uint64_t fpres_key(const unsigned char *at) {
    uint64_t v;
    memcpy(&v, at, 8);
    return v;
}
static void fpres_trade(unsigned char *a, unsigned char *b, size_t n) {
    unsigned char t[FPRES_F_ID_SIZE];
    memcpy(t, a, n);
    memcpy(a, b, n);
    memcpy(b, t, n);
}
/* X4's hash of a faction id: an FNV start in a 64-bit word, times the prime, xor the sign-extended byte. */
static uint64_t fpres_hash(const char *id) {
    uint64_t h = 0x811c9dc5u;
    for (; *id; id++) {
        h *= 0x1000193u;
        h ^= (uint64_t)(int64_t)(signed char)*id;
    }
    return h;
}
/* The node the tree finds under a key, as the inlined lookup walks; NULL when there is none. */
static unsigned char *fpres_find(const unsigned char *anchor, uint64_t key) {
    unsigned char *n = fpres_get(anchor + FPRES_N_LEFT);
    for (unsigned depth = 0; n && depth < FPRES_DEPTH; depth++) {
        uint64_t k = fpres_key(n + FPRES_N_KEY);
        if (k == key) {
            return n;
        }
        n = fpres_get(n + (k < key ? FPRES_N_RIGHT : FPRES_N_LEFT));
    }
    return NULL;
}
/* A faction whose node the tree finds under the hash the faction itself holds. */
static int fpres_listed(const unsigned char *anchor, const unsigned char *faction) {
    const unsigned char *node = faction - FPRES_N_FACTION;
    uint64_t key = fpres_key(node + FPRES_N_KEY);
    return key == fpres_key(faction + FPRES_F_HASH) && fpres_find(anchor, key) == node;
}
/* A faction with this short id. */
static int fpres_named(const unsigned char *faction, const char *id) {
    size_t n = strlen(id);
    uint64_t size = fpres_key(faction + FPRES_F_ID + 0x10), capacity = fpres_key(faction + FPRES_F_ID + 0x18);
    return n < 16 && size == n && capacity < 16 && !memcmp(faction + FPRES_F_ID, id, n) &&
           fpres_key(faction + FPRES_F_HASH) == fpres_hash(id);
}
/* Where a node's parent names the node that stood in its place before; the anchor is the root's parent, its
 * "left" the root. NULL when the parent is the other node of the exchange: its links are right already. */
static unsigned char *fpres_parent_link(unsigned char *n, unsigned char *other) {
    unsigned char *p = fpres_get(n + FPRES_N_PARENT);
    if (!p || p == other) {
        return NULL;
    }
    if (fpres_get(p + FPRES_N_LEFT) == other) {
        return p + FPRES_N_LEFT;
    }
    if (fpres_get(p + FPRES_N_RIGHT) == other) {
        return p + FPRES_N_RIGHT;
    }
    return NULL;
}
/* Two nodes change places in the tree and take each other's key; their factions take each other's hash and
 * id. The tree's order holds: each key sits where it sat. The same call again undoes it. */
static void fpres_exchange(unsigned char *anchor, unsigned char *a, unsigned char *b) {
    static const unsigned links[3] = {FPRES_N_PARENT, FPRES_N_LEFT, FPRES_N_RIGHT};
    unsigned char *pair[2] = {a, b};
    fpres_trade(a, b, FPRES_N_KEY); /* parent, left, right, colour */
    /* a link to itself: the other node was its neighbour and now stands where it stood */
    for (unsigned i = 0; i < 2; i++) {
        for (unsigned l = 0; l < 3; l++) {
            if (fpres_get(pair[i] + links[l]) == pair[i]) {
                fpres_put(pair[i] + links[l], pair[1 - i]);
            }
        }
    }
    /* Both found before either is written. */
    unsigned char *up[2] = {fpres_parent_link(a, b), fpres_parent_link(b, a)};
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *n = pair[i], *left = fpres_get(n + FPRES_N_LEFT),
                      *right = fpres_get(n + FPRES_N_RIGHT);
        if (up[i]) {
            fpres_put(up[i], n);
        }
        if (left) {
            fpres_put(left + FPRES_N_PARENT, n);
        }
        if (right) {
            fpres_put(right + FPRES_N_PARENT, n);
        }
    }
    {
        unsigned char *begin = fpres_get(anchor + FPRES_BEGIN);
        if (begin == a) {
            fpres_put(anchor + FPRES_BEGIN, b);
        } else if (begin == b) {
            fpres_put(anchor + FPRES_BEGIN, a);
        }
    }
    fpres_trade(a + FPRES_N_KEY, b + FPRES_N_KEY, 8);
    fpres_trade(a + FPRES_N_FACTION + FPRES_F_HASH, b + FPRES_N_FACTION + FPRES_F_HASH, 8);
    fpres_trade(a + FPRES_N_FACTION + FPRES_F_ID, b + FPRES_N_FACTION + FPRES_F_ID, FPRES_F_ID_SIZE);
}
/* The tree's anchor in X4's faction table; NULL when there is none. */
static unsigned char *fpres_anchor(void) {
    if (fpres_anchor_test) {
        return fpres_anchor_test();
    }
    unsigned char *table = NULL;
    if (!pnat_base || !read_local(X4B(pnat_base, FPRES_TABLE), &table, 8) || !table) {
        return NULL;
    }
    return table + FPRES_ANCHOR;
}
/* Whether X4's faction tree still holds faction: its node found by a walk of the tree's links from the root, the
 * faction itself never read, so a faction kept from an earlier read that is no longer X4's is never touched (the
 * slot faction of ui_trade). At most 4096 nodes, a stack of 256. */
static int fpres_holds(const uint8_t *faction) {
    const unsigned char *anchor = faction ? fpres_anchor() : NULL;
    if (!anchor) {
        return 0;
    }
    const unsigned char *target = faction - FPRES_N_FACTION, *stack[256];
    unsigned top = 0, seen = 0;
    unsigned char *root = fpres_get(anchor + FPRES_N_LEFT);
    if (root) {
        stack[top++] = root;
    }
    while (top > 0 && seen < 4096u) {
        const unsigned char *n = stack[--top];
        if (n == target) {
            return 1;
        }
        seen++;
        unsigned char *left = fpres_get(n + FPRES_N_LEFT), *right = fpres_get(n + FPRES_N_RIGHT);
        if (left && top < 256u) {
            stack[top++] = left;
        }
        if (right && top < 256u) {
            stack[top++] = right;
        }
    }
    return 0;
}
/* The player's company with this id (`player`, a pool faction x4lan_player<k>) in X4's faction tree; NULL when there is
 * none (a joiner's slots, ui_trade). */
static void *fpres_company(const char *id) {
    const unsigned char *anchor = fpres_anchor();
    unsigned char *node = anchor ? fpres_find(anchor, fpres_hash(id)) : NULL;
    unsigned char *faction = node ? node + FPRES_N_FACTION : NULL;
    return faction && fpres_named(faction, id) && (fpres_named(faction, "player") || fpres_pool_faction(faction))
                   ? faction
                   : NULL;
}
/* The cell of g_PlayerFaction. */
static void *volatile *fpres_cell(void) {
    return fpres_cell_test ? fpres_cell_test() : uitrade_player_faction();
}
/* The universe's player character (a test's, else X4's; none: NULL), and its owner and cover fields. */
static unsigned char *fpres_player(void) {
    return fpres_target_player_test ? fpres_target_player_test()
                                    : (unsigned char *)x4_universe_player(x4_universe_get()).raw;
}
static const unsigned fpres_player_fields[2] = {X4_OFF_ENTITY_OWNER, X4_OFF_ENTITY_COVER};
/* At the scope's entry, after the exchange: the player character's owner and cover that hold the simulation's
 * player faction hold the slot's own for the scope. X4's UI reads the relation word, value, LED, boost, the
 * hostility flag and the target system's colour from that owner directly, not from g_PlayerFaction. */
static void fpres_player_move(void) {
    unsigned char *const player = fpres_player();
    fpres_player_open = player;
    fpres_moved = 0;
    for (unsigned i = 0; i < 2u && player; i++) {
        unsigned char *was = NULL;
        memcpy(&was, player + fpres_player_fields[i], sizeof(was));
        if (was && was == fpres_canonical) {
            memcpy(player + fpres_player_fields[i], &fpres_own, sizeof(fpres_own));
            fpres_moved |= 1u << i;
        }
    }
    if (fpres_moved) {
        InterlockedIncrement64(&fpres_moves);
    }
}
/* At the scope's exit (or a step's start): each moved field that still holds the slot's own back to the
 * simulation's player faction; one X4 changed meanwhile stays as X4 wrote it (counted). */
static void fpres_player_back(void) {
    unsigned char *const player = fpres_player_open;
    for (unsigned i = 0; i < 2u && player; i++) {
        unsigned char *now = NULL;
        if (!(fpres_moved & (1u << i))) {
            continue;
        }
        memcpy(&now, player + fpres_player_fields[i], sizeof(now));
        if (now == fpres_own) {
            memcpy(player + fpres_player_fields[i], &fpres_canonical, sizeof(fpres_canonical));
            InterlockedIncrement64(&fpres_restored);
        } else {
            InterlockedIncrement64(&fpres_kept);
        }
    }
    fpres_moved = 0;
    fpres_player_open = NULL;
}
/* At every step's start (frame thread): the player character's owner and cover are simulation state, the
 * slot's own there only inside a presentation scope. A moved field found here is counted and put back. */
static void fpres_tick(void) {
    if (!fpres_moved) {
        return;
    }
    InterlockedIncrement64(&fpres_tick_moved);
    fpres_why = "tick_moved";
    fpres_player_back();
}
/* 1 when slot has its own faction distinct from the simulation's canonical player faction (factions mode),
 * so GameRender must run inside fpres_enter(slot) on the frame thread rather than on a helper thread that
 * cannot swap process-global g_PlayerFaction. */
static __attribute__((unused)) int fpres_needs_scope(unsigned slot) {
    if (!fpres_armed || slot < 2u) {
        return 0;
    }
    unsigned char *own = fpres_slot_faction_test ? fpres_slot_faction_test(slot) : uitrade_slot_faction(slot);
    void *player = fpres_true_player();
    return own != NULL && player != NULL && (void *)own != player;
}
/* In pres_enter, last: the slot's faction in the player faction's place. 1 when it is (fpres_open). */
static int fpres_enter(unsigned slot) {
    if (!fpres_armed || fpres_open) {
        return 0;
    }
    void *volatile *cell = fpres_cell();
    unsigned char *own = fpres_slot_faction_test ? fpres_slot_faction_test(slot) : uitrade_slot_faction(slot),
                  *player = cell ? *cell : NULL;
    if (!own || !player) {
        fpres_why = "no_faction";
        InterlockedIncrement64(&fpres_refused);
        return 0;
    }
    if (own == player) {
        return 0; /* coop, or slot 1: its faction is the player faction */
    }
    unsigned char *anchor = fpres_anchor();
    if (!anchor) {
        fpres_why = "no_table";
        InterlockedIncrement64(&fpres_refused);
        return 0;
    }
    if (!fpres_named(player, "player")) {
        fpres_why = "player_name";
        InterlockedIncrement64(&fpres_refused);
        return 0;
    }
    if (!fpres_listed(anchor, player) || !fpres_listed(anchor, own)) {
        fpres_why = "not_listed";
        InterlockedIncrement64(&fpres_refused);
        return 0;
    }
    fpres_exchange(anchor, player - FPRES_N_FACTION, own - FPRES_N_FACTION);
    fpres_canonical = player;
    fpres_own = own;
    fpres_anchor_open = anchor;
    fpres_cell_open = cell;
    *cell = own;
    fpres_player_move();
    fpres_open = 1;
    fpres_slot_last = slot;
    InterlockedIncrement64(&fpres_swaps);
    return 1;
}
/* In pres_leave, first: every byte back (the player character's fields first). */
static void fpres_leave(void) {
    if (!fpres_open) {
        return;
    }
    if (!fpres_cell_open) { /* the other thread's exit gave everything back already: only this thread's flag is left */
        fpres_open = 0;
        fpres_why = "left_empty";
        InterlockedIncrement64(&fpres_broken);
        return;
    }
    fpres_player_back();
    InterlockedIncrement64(&fpres_left);
    if (*fpres_cell_open != fpres_own) {
        InterlockedIncrement64(&fpres_changed);
    }
    fpres_exchange(fpres_anchor_open, (unsigned char *)fpres_canonical - FPRES_N_FACTION,
                   fpres_own - FPRES_N_FACTION);
    *fpres_cell_open = fpres_canonical;
    if (!fpres_named(fpres_canonical, "player") || !fpres_listed(fpres_anchor_open, fpres_canonical) ||
        !fpres_listed(fpres_anchor_open, fpres_own)) {
        fpres_why = "broken";
        InterlockedIncrement64(&fpres_broken);
    }
    fpres_open = 0;
    fpres_canonical = NULL;
    fpres_own = NULL;
    fpres_anchor_open = NULL;
    fpres_cell_open = NULL;
}
