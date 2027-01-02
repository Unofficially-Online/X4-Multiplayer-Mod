/* A player's own faction as the player faction on its own client (players/factions/faction_present.h): the exchange of two
 * nodes of a stand-in faction tree in every relative position, what the lookup then finds, every byte back after the
 * second exchange; the scope's enter and exit with their refusals. No native code runs. */
#define TFP_NODES 9u
#define TFP_NODE 0x60u
static _Alignas(16) unsigned char tfp_arena[0x40 + TFP_NODES * TFP_NODE];
static void *volatile tfp_cell;
static void *tfp_slot_faction[4];
static void *tfp_known_set, *tfp_known_by[2];
static unsigned tfp_known_asked;
/* X4's "known to" in the test: the set is known to up to two factions. */
static unsigned char tfp_known(void *set, void *faction) {
    ++tfp_known_asked;
    return set == tfp_known_set && faction && (faction == tfp_known_by[0] || faction == tfp_known_by[1]);
}
static void *tfp_owner;
static unsigned tfp_info_asked;
/* The fake player object's owner (its vtable's get_owner): tfp_owner. */
static unsigned char *tfp_player_owner(unsigned char *player) {
    (void)player;
    return tfp_owner;
}
static void *tfp_owner_of(void *component) {
    (void)component;
    return tfp_owner;
}
static unsigned char tfp_info(void *manager, int kind, unsigned char *component) {
    (void)manager;
    (void)component;
    ++tfp_info_asked;
    return kind == 7;
}
static void *tfp_cast_asked;
static unsigned tfp_cast_calls;
static unsigned char tfp_cast_flag;
static void *tfp_cast_a6;
/* X4's lookup in the test: remembers the one faction it was asked about. */
static void *tfp_cast(void *definitions, void *tags, void *a3, unsigned char *factions, unsigned char flag,
                      void *a6) {
    (void)definitions;
    (void)tags;
    (void)a3;
    uint64_t capacity, size;
    void *data;
    ++tfp_cast_calls;
    tfp_cast_flag = flag;
    tfp_cast_a6 = a6;
    tfp_cast_asked = NULL;
    memcpy(&capacity, factions + 0x10, 8);
    memcpy(&size, factions + 0x18, 8);
    if (size >= 1) {
        if (capacity == 2) {
            data = factions;
        } else {
            memcpy(&data, factions, 8);
        }
        memcpy(&tfp_cast_asked, data, 8);
    }
    return tfp_cast_asked;
}
static unsigned char *tfp_hostile_owner, *tfp_hostile_cover, *tfp_hostile_faction;
/* What the stand-ins of X4's relation answer and hostility test saw: the universe's player character of the
 * test, its owner and cover, the component and the connection name the answer ran with; the calls. */
static struct {
    unsigned char object[X4_OFF_ENTITY_COVER + 8u];
    unsigned char *owner, *cover;
    uint64_t component;
    const char *connection;
    unsigned calls, hostile_calls;
} tfp_seen;
/* X4's hostility test in the test: remembers the faction and the object's true owner and cover it ran with;
 * answers the flag plus one (the caller's arguments pass through). */
static unsigned char tfp_hostile(unsigned char *faction, unsigned char *object, unsigned char flag) {
    ++tfp_seen.hostile_calls;
    tfp_hostile_faction = faction;
    tfp_hostile_owner = tfp_hostile_cover = NULL;
    if (object) {
        memcpy(&tfp_hostile_owner, object + X4_OFF_ENTITY_OWNER, sizeof(tfp_hostile_owner));
        memcpy(&tfp_hostile_cover, object + X4_OFF_ENTITY_COVER, sizeof(tfp_hostile_cover));
    }
    return (unsigned char)(flag + 1u);
}
/* X4's relation answer of an object in the test: remembers the component, the connection name and the player
 * object's true owner and cover it ran with; answers its record (the caller's arguments pass through). */
static unsigned char *tfp_target(unsigned char *out, uint64_t component, const char *connection) {
    ++tfp_seen.calls;
    tfp_seen.component = component;
    tfp_seen.connection = connection;
    memcpy(&tfp_seen.owner, tfp_seen.object + X4_OFF_ENTITY_OWNER, sizeof(tfp_seen.owner));
    memcpy(&tfp_seen.cover, tfp_seen.object + X4_OFF_ENTITY_COVER, sizeof(tfp_seen.cover));
    return out;
}
/* An object's faction field: written, read. */
static void tfp_put(unsigned char *object, unsigned at, unsigned char *faction) {
    memcpy(object + at, &faction, sizeof(faction));
}
static unsigned char *tfp_get(const unsigned char *object, unsigned at) {
    unsigned char *faction = NULL;
    memcpy(&faction, object + at, sizeof(faction));
    return faction;
}
/* The universe's player object in the test: ours, or none. */
static unsigned char *tfp_target_player(void) {
    return tfp_seen.object;
}
static unsigned char *tfp_target_none(void) {
    return NULL;
}
static unsigned char *tfp_list(unsigned char *list, void *faction, int inline_data, void **heap) {
    uint64_t capacity = inline_data ? 2 : 4, size = faction ? 1 : 0;
    memset(list, 0, 0x20);
    if (inline_data) {
        memcpy(list, &faction, 8);
    } else {
        heap[0] = faction;
        memcpy(list, &heap, 8);
    }
    memcpy(list + 0x10, &capacity, 8);
    memcpy(list + 0x18, &size, 8);
    return list;
}
static unsigned char *tfp_node(unsigned i);
static unsigned char *tfp_anchor(void) {
    return tfp_arena + FPRES_ANCHOR;
}
static void *volatile *tfp_cell_of(void) {
    return &tfp_cell;
}
/* Slot 2's ship once it was given to player 1: found, and its owner is player 1's company. */
static void *tfp_given_ship(void *map, uint64_t id, unsigned flags) {
    (void)flags;
    return map == tfp_arena && id == 77 ? tfp_arena : NULL;
}
static void *tfp_given_owner(void *object) {
    return object == tfp_arena ? tfp_node(0) + FPRES_N_FACTION : NULL;
}
static void *tfp_faction_of(unsigned slot) {
    return slot < 4 ? tfp_slot_faction[slot] : NULL;
}
static unsigned char *tfp_node(unsigned i) {
    return tfp_arena + 0x40 + i * TFP_NODE;
}
static unsigned char *tfp_faction(unsigned i) {
    return tfp_node(i) + FPRES_N_FACTION;
}
static void tfp_name(unsigned i, const char *id) {
    unsigned char *f = tfp_faction(i);
    uint64_t h = fpres_hash(id), n = strlen(id), cap = 15;
    memset(f, 0, TFP_NODE - FPRES_N_FACTION);
    memcpy(f + FPRES_F_HASH, &h, 8);
    memcpy(f + FPRES_F_ID, id, n);
    memcpy(f + FPRES_F_ID + 0x10, &n, 8);
    memcpy(f + FPRES_F_ID + 0x18, &cap, 8);
    memcpy(tfp_node(i) + FPRES_N_KEY, &h, 8);
}
/* A plain insert by key; the colour byte is the node's number, so the test sees it travel with the place. */
static void tfp_insert(unsigned i) {
    unsigned char *anchor = tfp_anchor(), *n = tfp_node(i), *at = anchor,
                  *next = fpres_get(anchor + FPRES_N_LEFT);
    unsigned side = FPRES_N_LEFT;
    while (next) {
        at = next;
        side = fpres_key(at + FPRES_N_KEY) < fpres_key(n + FPRES_N_KEY) ? FPRES_N_RIGHT : FPRES_N_LEFT;
        next = fpres_get(at + side);
    }
    fpres_put(at + side, n);
    fpres_put(n + FPRES_N_PARENT, at);
    fpres_put(n + FPRES_N_LEFT, NULL);
    fpres_put(n + FPRES_N_RIGHT, NULL);
    n[0x18] = (unsigned char)(i + 1);
}
/* The tree's order and its links hold below a node; counts the nodes. */
static unsigned tfp_check(unsigned char *n, unsigned char *parent, uint64_t low, uint64_t high) {
    if (!n) {
        return 0;
    }
    uint64_t key = fpres_key(n + FPRES_N_KEY);
    assert(fpres_get(n + FPRES_N_PARENT) == parent && key > low && key < high &&
           key == fpres_key(n + FPRES_N_FACTION + FPRES_F_HASH));
    return 1 + tfp_check(fpres_get(n + FPRES_N_LEFT), n, low, key) +
           tfp_check(fpres_get(n + FPRES_N_RIGHT), n, key, high);
}
static unsigned char *tfp_leftmost(void) {
    unsigned char *n = fpres_get(tfp_anchor() + FPRES_N_LEFT);
    while (fpres_get(n + FPRES_N_LEFT)) {
        n = fpres_get(n + FPRES_N_LEFT);
    }
    return n;
}
static const char *const tfp_ids[TFP_NODES] = {"player", "x4lan_player2", "argon", "paranid", "teladi",
                                               "xenon",  "x4lan_player3", "khaak", "split"};
static void tfp_build(const unsigned order[TFP_NODES]) {
    unsigned char *anchor = tfp_anchor();
    memset(tfp_arena, 0, sizeof(tfp_arena));
    fpres_put(anchor + FPRES_N_PARENT, anchor);
    for (unsigned i = 0; i < TFP_NODES; i++) {
        tfp_name(i, tfp_ids[i]);
    }
    for (unsigned i = 0; i < TFP_NODES; i++) {
        tfp_insert(order[i]);
    }
    fpres_put(anchor + FPRES_BEGIN, tfp_leftmost());
}
/* fpres_discover's chain: a ship in a zone in a sector in a cluster (classes by component), SetKnown noted. */
/* ship, tempzone-less zone, sector, cluster, galaxy; then company vision's sectors A, B, C (tcv_build) */
static unsigned char tfd_parts[8][0x80];
static void *tfd_vt[FPRES_SET_KNOWN_SLOT + 1];
static unsigned tfd_known_n;
static void *tfd_known_space[8], *tfd_known_faction[8];
static const void *tfd_ship; /* the one object that is a ship */
static unsigned char tfd_is_class(void *component, int cls) {
    static const int classes[5] = {0x49, 0x6d, 0x58, 0x0f, 0x02};
    for (unsigned i = 0; i < 8; i++) {
        if (component == tfd_parts[i]) {
            return classes[i < 5 ? i : 2] == cls; /* 5..7: sectors as 2 */
        }
    }
    return component && component == tfd_ship && cls == 0x75;
}
static void tfd_set_known(void *space, void *faction) {
    if (tfd_known_n < 8) {
        tfd_known_space[tfd_known_n] = space;
        tfd_known_faction[tfd_known_n] = faction;
    }
    tfd_known_n++;
}
static void tfd_build(void) {
    tfd_vt[FPRES_IS_CLASS_SLOT] = (void *)tfd_is_class;
    for (unsigned i = 0; i < 5; i++) {
        void **vt = tfd_vt;
        unsigned char *parent = i < 4 ? tfd_parts[i + 1] : NULL;
        memset(tfd_parts[i], 0, 0x80);
        memcpy(tfd_parts[i], &vt, 8);
        memcpy(tfd_parts[i] + 0x70, &parent, 8);
    }
}
#ifdef X4MP_RUST_FACTION_PRESENT
/* Company vision's objects: 0 player 2's scout, 1 player 1's ship, 2 an NPC only the scout sees, 3 an NPC
 * only player 1's ship sees, 4 an NPC no radar has reported, 5 player 3's satellite, 6 an NPC beside it no
 * radar has reported; each its runtime ID, owner, X4's answers and sector: 0, 2, 4 in sector A, 1, 3 in B,
 * 5, 6 in C (tfd_parts[5..7], classes by tfd_is_class). */
#define TCV_OBJECTS 7u
static _Alignas(16) unsigned char tcv_obj[TCV_OBJECTS][sizeof tfd_parts[0]];
static void *tcv_owner[TCV_OBJECTS];
static uint8_t tcv_x4_source[TCV_OBJECTS], tcv_x4_live[TCV_OBJECTS];
static unsigned tcv_live_asked;
static int tcv_index(const unsigned char *object) {
    for (unsigned i = 0; i < TCV_OBJECTS; i++) {
        if (object == tcv_obj[i]) {
            return (int)i;
        }
    }
    return -1;
}
static uint64_t tcv_id(unsigned i) {
    return 5000011ULL + 65536ULL * i;
}
static void *tcv_owner_of(void *component) {
    const int i = tcv_index(component);
    return i < 0 ? NULL : tcv_owner[i];
}
/* X4's source test (player-owned) and live-view test as the shared game answers them. */
static uint8_t tcv_source(void *object) {
    const int i = tcv_index(object);
    return i < 0 ? 0 : tcv_x4_source[i];
}
static uint8_t tcv_live(void *object) {
    const int i = tcv_index(object);
    ++tcv_live_asked;
    return i < 0 ? 0 : tcv_x4_live[i];
}
/* X4's "has a snapshot" of a station. */
static uint8_t tcv_snapshot;
static uint8_t tcv_pictured(void *station) {
    (void)station;
    return tcv_snapshot;
}
/* X4's lookup of a runtime ID: the object, NULL when destroyed (its ID cleared here) or unknown. */
static uint8_t *tcv_component(uint64_t runtime) {
    for (unsigned i = 0; i < TCV_OBJECTS; i++) {
        uint64_t held = 0;
        memcpy(&held, tcv_obj[i] + X4_OFF_COMPONENT_RUNTIME_ID, 8);
        if (runtime && runtime == held) {
            return tcv_obj[i];
        }
    }
    return NULL;
}
static void tcv_build(void) {
    static const unsigned in_sector[TCV_OBJECTS] = {5, 6, 5, 6, 5, 7, 7};
    tfd_build();
    for (unsigned s = 5; s < 8; s++) { /* the sectors: tfd's vtable, in tfd's cluster */
        unsigned char *cluster = tfd_parts[3];
        memset(tfd_parts[s], 0, sizeof(tfd_parts[s]));
        memcpy(tfd_parts[s], tfd_parts[0], 8);
        memcpy(tfd_parts[s] + X4_OFF_COMPONENT_PARENT, &cluster, 8);
    }
    for (unsigned i = 0; i < TCV_OBJECTS; i++) {
        const uint64_t id = tcv_id(i);
        unsigned char *sector = tfd_parts[in_sector[i]];
        memset(tcv_obj[i], 0, sizeof(tcv_obj[i]));
        memcpy(tcv_obj[i], tfd_parts[0], 8); /* tfd's vtable */
        memcpy(tcv_obj[i] + X4_OFF_COMPONENT_RUNTIME_ID, &id, 8);
        memcpy(tcv_obj[i] + X4_OFF_COMPONENT_PARENT, &sector, 8);
        tcv_owner[i] = tfp_faction(2); /* argon */
        tcv_x4_source[i] = 0;
        tcv_x4_live[i] = 1; /* the shared game's radar sees them all */
    }
    tcv_owner[0] = tfp_faction(1); /* x4lan_player2 */
    tcv_owner[1] = tfp_faction(0); /* player */
    tcv_owner[5] = tfp_faction(6); /* x4lan_player3 */
    tcv_x4_source[1] = 1;
    tcv_x4_live[0] = 0; /* not the player faction's: X4 alone would not show it */
}
/* The sources' radar reports: the scout sees object 2, player 1's ship object 3 (a 0 contact is skipped). */
static void tcv_stamp(void) {
    const uint64_t scout[2] = {0, tcv_id(2)}, ship[1] = {tcv_id(3)}, npc[1] = {tcv_id(1)};
    fpres_vision_stamp(tcv_id(0), scout, 2);
    fpres_vision_stamp(tcv_id(1), ship, 1);
    fpres_vision_stamp(tcv_id(4), npc, 1); /* not a source: nothing */
}
/* A player joins (vision_even.rs): from behind the save's step through the one after it no owner update
 * notes a source, though it answers as ever, and the row counts them; then each does again. Also when no
 * second call comes. With the switch off each does all along. */
static void tcv_join_hold(void) {
#ifdef X4_RUST_BRIDGE
    extern void x4vis_join_even(uint64_t tick);
    extern int32_t x4vis_join_text(char *out, uint32_t room);
    char was[8] = {0}, row[480] = {0};
    const DWORD was_set = GetEnvironmentVariableA("X4MP_JOIN_VISION", was, sizeof(was));
    const uint64_t issued_was = stats.issued;
    SetEnvironmentVariableA("X4MP_JOIN_VISION", "1");
    fpres_vision_clear();
    stats.issued = 100;
    x4vis_join_even(100); /* no radar of X4's to ask: state 3 */
    assert(x4vis_join_text(row, sizeof(row)) > 0 && strstr(row, " state=3 ") && strstr(row, " held=0 "));
    for (stats.issued = 100; stats.issued < 102; stats.issued++) {
        assert(fpres_source(tcv_obj[0]) == 1 && fpres_source(tcv_obj[1]) == 1);
        assert(!fpres_source(tcv_obj[2]));
        assert(!fpres_vision_sources(1) && !fpres_vision_sources(2));
    }
    stats.issued = 101;
    x4vis_join_even(101);
    assert(x4vis_join_text(row, sizeof(row)) > 0 && strstr(row, " held=4 "));
    assert(fpres_source(tcv_obj[0]) == 1 && fpres_source(tcv_obj[1]) == 1);
    assert(fpres_vision_sources(1) == 1 && fpres_vision_sources(2) == 1);
    fpres_vision_clear();
    x4vis_join_even(200);
    stats.issued = 202;
    assert(fpres_source(tcv_obj[0]) == 1 && fpres_vision_sources(2) == 1);
    SetEnvironmentVariableA("X4MP_JOIN_VISION", "0");
    fpres_vision_clear();
    x4vis_join_even(202);
    assert(x4vis_join_text(row, sizeof(row)) > 0 && strstr(row, " state=0 "));
    assert(fpres_source(tcv_obj[0]) == 1 && fpres_vision_sources(2) == 1);
    fpres_vision_clear();
    stats.issued = issued_was;
    SetEnvironmentVariableA("X4MP_JOIN_VISION", was_set ? was : NULL);
#endif
}
/* Minimal Lua stack shims for calling lua_own_predict_hud(0|1|2) directly in the company vision test. */
static double tcv_hud_arg;
static double tcv_hud_number(lua_State *L, int idx) {
    (void)L;
    return idx == 1 ? tcv_hud_arg : 0.0;
}
static void tcv_hud_push(lua_State *L, double v) {
    (void)L;
    (void)v;
}
#endif
static void test_faction_present(void) {
    static unsigned char before[sizeof(tfp_arena)];
    unsigned char *anchor = tfp_anchor();
    /* X4's hash of the two ids, as read from a running client. */
    assert(fpres_hash("player") == 0x71c3ba713fbe3c2aULL &&
           fpres_hash("x4lan_player2") == 0x9a39ab21d5e005a0ULL);
    /* Every insertion order of a few (the two nodes far apart, parent and child either way, under one parent, at the
     * root, leftmost), every pair of nodes: after the exchange the tree is in order, each id finds the other node,
     * each faction says the other's id, the colour stayed with the place; after the second every byte is back. */
    static const unsigned orders[6][TFP_NODES] = {{0, 1, 2, 3, 4, 5, 6, 7, 8}, {8, 7, 6, 5, 4, 3, 2, 1, 0},
                                                  {4, 0, 1, 2, 3, 5, 6, 7, 8}, {1, 0, 2, 3, 4, 5, 6, 7, 8},
                                                  {2, 0, 1, 3, 4, 5, 6, 7, 8}, {5, 3, 7, 0, 1, 2, 4, 6, 8}};
    unsigned pairs = 0;
    for (unsigned o = 0; o < 6; o++) {
        for (unsigned i = 0; i < TFP_NODES; i++) {
            for (unsigned j = 0; j < TFP_NODES; j++) {
                if (i == j) {
                    continue;
                }
                tfp_build(orders[o]);
                memcpy(before, tfp_arena, sizeof(before));
                unsigned char *a = tfp_node(i), *b = tfp_node(j), *root = fpres_get(anchor + FPRES_N_LEFT);
                assert(tfp_check(root, anchor, 0, ~0ULL) == TFP_NODES &&
                       fpres_find(anchor, fpres_hash(tfp_ids[i])) == a &&
                       fpres_listed(anchor, tfp_faction(i)));
                unsigned char place_a = a[0x18], place_b = b[0x18];
                fpres_exchange(anchor, a, b);
                root = fpres_get(anchor + FPRES_N_LEFT);
                assert(tfp_check(root, anchor, 0, ~0ULL) == TFP_NODES &&
                       fpres_get(anchor + FPRES_BEGIN) == tfp_leftmost());
                assert(fpres_find(anchor, fpres_hash(tfp_ids[i])) == b &&
                       fpres_find(anchor, fpres_hash(tfp_ids[j])) == a);
                assert(fpres_named(tfp_faction(j), tfp_ids[i]) && fpres_named(tfp_faction(i), tfp_ids[j]) &&
                       a[0x18] == place_b && b[0x18] == place_a);
                for (unsigned k = 0; k < TFP_NODES; k++) {
                    if (k != i && k != j) {
                        assert(fpres_find(anchor, fpres_hash(tfp_ids[k])) == tfp_node(k));
                    }
                }
                fpres_exchange(anchor, a, b);
                assert(!memcmp(before, tfp_arena, sizeof(before)));
                ++pairs;
            }
        }
    }
    assert(pairs == 6 * TFP_NODES * (TFP_NODES - 1));
    /* The scope. Not armed: nothing. Slot 1 and coop (the slot's faction is the player faction): nothing. */
    tfp_build(orders[5]);
    memcpy(before, tfp_arena, sizeof(before));
    fpres_anchor_test = tfp_anchor;
    fpres_cell_test = tfp_cell_of;
    fpres_slot_faction_test = tfp_faction_of;
    fpres_target_player_test = tfp_target_none; /* no player character until the case of its own */
    tfp_cell = tfp_faction(0);
    tfp_slot_faction[1] = tfp_faction(0);
    tfp_slot_faction[2] = tfp_faction(1);
    tfp_slot_faction[3] = NULL;
    fpres_armed = 0;
    fpres_open = 0;
    fpres_swaps = fpres_refused = fpres_changed = fpres_broken = 0;
    fpres_why = "-";
    assert(!fpres_enter(2) && !fpres_open && !fpres_swaps);
    assert(!fpres_needs_scope(2)); /* unarmed */
    fpres_armed = 1;
    assert(!fpres_needs_scope(0) && !fpres_needs_scope(1) && !fpres_needs_scope(3));
    assert(fpres_needs_scope(2) == 1); /* split-company: slot 2's faction differs from player 1's */
    tfp_slot_faction[2] = tfp_faction(0);
    assert(!fpres_needs_scope(2)); /* coop: slot 2 shares player 1's faction */
    tfp_slot_faction[2] = tfp_faction(1);
    /* A player's company by its id, for a joiner whose slot's ship was sold before it came (gate.ui_trade_company): the
     * slot keeps it without a ship; no other faction, no company this game does not hold, no slot out of range. */
    {
        const int count_was = (int)pilot_slot_count;
        const uint64_t runtime_was = pilot_slots[1].runtime;
        pilot_slot_count = 3;
        pilot_slots[1].runtime = 0;
        assert(fpres_company("player") == tfp_faction(0) && fpres_company("x4lan_player2") == tfp_faction(1));
        assert(!fpres_company("argon") && !fpres_company("x4lan_player7") && !fpres_company(""));
        assert(!uitrade_company_keep(2, "argon") && !uitrade_company_keep(0, "player") &&
               !uitrade_company_keep(4, "player") && !uitrade_slot_faction(2));
        assert(uitrade_company_keep(2, "x4lan_player2") == 1 && uitrade_slot_faction(2) == tfp_faction(1));
        assert(!uitrade_company_keep(2, "x4lan_player7") && uitrade_slot_faction(2) == tfp_faction(1));
        /* It is settled then: the ship they gave to player 1 does not make player 1's company theirs (25 Dec). */
        void *(*const owner_was)(void *) = uitrade_owner_fn;
        const uirep_fns fn_was = uirep_fn;
        unsigned char *const base_was = pnat_base;
        unsigned char *const region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        void *const map = tfp_arena;
        assert(region);
        memcpy(region + UIREP_MAP, &map, sizeof(map));
        pnat_base = region;
        uirep_fn.find = tfp_given_ship;
        uitrade_owner_fn = tfp_given_owner;
        pilot_slots[1].runtime = 77;
        assert(uitrade_slot_faction(2) == tfp_faction(1));
        /* Nor is that ship theirs any more for what knows a player by their ship, though they flew no other since; it is
         * while they sit in it, and in a game of one company (nothing settled) every ship stays as it was. */
        unsigned char *const object_was = pilot_slots[1].object;
        pilot_slots[1].object = tfp_arena;
        uirep_post_ship_test = test_uirep_post_ship;
        memset(test_uirep_post, 0, sizeof(test_uirep_post));
        assert(uitrade_ship_given(2, tfp_arena) == 1 && !uirep_other_slot_ship(77, 1));
        assert(!uitrade_ship_given(1, tfp_arena) && !uitrade_ship_given(0, tfp_arena) && !uitrade_ship_given(2, NULL));
        assert(uirep_friends_ship(77, 2) == 1 && !uirep_friends_ship(77, 1) && !uirep_friends_ship(0, 2));
        test_uirep_post[2] = tfp_arena;
        assert(!uitrade_ship_given(2, tfp_arena) && uirep_other_slot_ship(77, 1) && !uirep_other_slot_ship(77, 2));
        test_uirep_post[2] = NULL;
        assert(uitrade_company_keep(2, "") == 1 && uitrade_slot_faction(2) == tfp_faction(0)); /* a new world */
        assert(uitrade_company_keep(2, "") == 1);
        assert(!uitrade_ship_given(2, tfp_arena) && uirep_other_slot_ship(77, 1));
        uirep_post_ship_test = NULL;
        pilot_slots[1].object = object_was;
        uitrade_owner_fn = owner_was;
        uirep_fn = fn_was;
        pnat_base = base_was;
        VirtualFree(region, 0, MEM_RELEASE);
        pilot_slots[1].runtime = runtime_was;
        pilot_slot_count = count_was;
    }
    assert(!fpres_enter(1) && !fpres_open && !fpres_refused && !memcmp(before, tfp_arena, sizeof(before)));
    /* Slot 2 with its own faction: "player" finds it, it is g_PlayerFaction, the simulation's one is kept for the
     * modules that ask (the faction family, the player settings, the research owner). */
    assert(fpres_enter(2) == 1 && fpres_open && tfp_cell == tfp_faction(1) &&
           fpres_canonical == tfp_faction(0) && fpres_swaps == 1);
    assert(fpres_needs_scope(2) == 1); /* still true while open (compares against canonical player) */
    assert(fpres_find(anchor, fpres_hash("player")) == tfp_node(1) && fpres_named(tfp_faction(1), "player") &&
           fpres_named(tfp_faction(0), "x4lan_player2"));
    assert(!fpres_enter(2) && fpres_swaps == 1); /* open already */
    /* A kept faction (ui_trade's slot company): every faction of the tree is held, inside the exchange too; an
     * address outside it is not, and is never read (a faction gone with an earlier game). */
    for (unsigned i = 0; i < TFP_NODES; i++) {
        assert(fpres_holds(tfp_faction(i)));
    }
    {
        static unsigned char gone[TFP_NODE];
        assert(!fpres_holds(gone + FPRES_N_FACTION) && !fpres_holds(NULL));
    }
    /* The shared map: inside the scope the slot's own faction knows what the simulation's player faction knows and
     * what it knows itself; another faction's knowledge stays its own, and so does an unknown thing. */
    {
        static int set_a, set_b;
        const DWORD thread_was = ui_thread;
        fpres_known_test = tfp_known;
        fpres_known_shared = 0;
        ui_thread = GetCurrentThreadId();
        tfp_known_set = &set_a;
        tfp_known_by[0] = tfp_faction(0);
        tfp_known_by[1] = NULL;
        assert(fpres_known_to(&set_a, tfp_faction(1)) == 1 &&
               fpres_known_shared == 1); /* the player faction knows it */
        assert(fpres_known_to(&set_a, tfp_faction(0)) == 1 && fpres_known_shared == 1);
        assert(fpres_known_to(&set_a, tfp_faction(2)) == 0 &&
               fpres_known_shared == 1); /* a third faction does not */
        assert(fpres_known_to(&set_b, tfp_faction(1)) == 0 &&
               fpres_known_shared == 1); /* nobody knows this one */
        tfp_known_by[0] = tfp_faction(1);
        assert(fpres_known_to(&set_a, tfp_faction(1)) == 1 &&
               fpres_known_shared == 1); /* its own knowledge: no second question */
        tfp_known_by[0] = tfp_faction(0);
        ui_thread = thread_was;
    }
    /* The UI's player faction (the side of the relation names and colours): the player object's owner
     * through its slot; inside the scope on the UI thread the simulation's player faction answers as the
     * slot's own, a cover's owner (another faction) and NULL as they are; off the UI thread or with the
     * scope closed, X4's answer. */
    {
        static unsigned char *(*vtable[X4_SLOT_ENTITY_GET_OWNER + 1u])(unsigned char *);
        unsigned char object[8];
        const uintptr_t at = (uintptr_t)vtable;
        const DWORD thread_was = ui_thread;
        memcpy(object, &at, sizeof(at));
        vtable[X4_SLOT_ENTITY_GET_OWNER] = tfp_player_owner;
        ui_thread = GetCurrentThreadId();
        fpres_ui_owner_answers = 0;
        tfp_owner = tfp_faction(0);
        assert(fpres_ui_owner(object) == tfp_faction(1) && fpres_ui_owner_answers == 1);
        tfp_owner = tfp_faction(2);
        assert(fpres_ui_owner(object) == tfp_faction(2) && fpres_ui_owner_answers == 1);
        tfp_owner = NULL;
        assert(fpres_ui_owner(object) == NULL && fpres_ui_owner_answers == 1);
        tfp_owner = tfp_faction(0);
        fpres_open = 0;
        assert(fpres_ui_owner(object) == tfp_faction(0) && fpres_ui_owner_answers == 1);
        fpres_open = 1;
        ui_thread = 0;
        assert(fpres_ui_owner(object) == tfp_faction(0) && fpres_ui_owner_answers == 1);
        ui_thread = thread_was;
        tfp_owner = NULL;
        fpres_ui_owner_answers = 0;
    }
    /* A player's own property is unlocked for every kind: the slot's own faction inside the scope (its id is
     * "player" there), and the faction named x4lan_player<k> (player 1's, by the exchanged id, inside the scope).
     * Another faction's is X4's answer. */
    {
        unsigned char thing[8];
        fpres_owner_test = tfp_owner_of;
        fpres_info_test = tfp_info;
        fpres_info_own = 0;
        tfp_info_asked = 0;
        tfp_owner = tfp_faction(1);
        assert(fpres_info(NULL, 3, thing) == 1 && fpres_info_own == 1 && !tfp_info_asked);
        tfp_owner = tfp_faction(0);
        assert(fpres_info(NULL, 3, thing) == 1 && fpres_info_own == 2 && !tfp_info_asked);
        tfp_owner = tfp_faction(2);
        assert(fpres_info(NULL, 3, thing) == 0 && fpres_info(NULL, 7, thing) == 1 && fpres_info_own == 2 &&
               tfp_info_asked == 2);
    }
    fpres_leave();
    /* Outside the scope: the pool faction's property is unlocked the same (on every client), the player faction's
     * and the others' are X4's answer. */
    {
        unsigned char thing[8];
        tfp_owner = tfp_faction(1);
        assert(fpres_info(NULL, 3, thing) == 1 && fpres_info_own == 3 && tfp_info_asked == 2);
        tfp_owner = tfp_faction(6);
        assert(fpres_info(NULL, 3, thing) == 1 && fpres_info_own == 4); /* x4lan_player3 */
        tfp_owner = tfp_faction(0);
        assert(fpres_info(NULL, 3, thing) == 0 && fpres_info(NULL, 7, thing) == 1 && fpres_info_own == 4 &&
               tfp_info_asked == 4);
        tfp_owner = NULL;
        assert(fpres_info(NULL, 7, thing) == 1 && tfp_info_asked == 5);
        assert(!fpres_pool_faction(NULL));
        assert(!fpres_pool_faction(tfp_faction(2)) && !fpres_pool_faction(tfp_faction(0)) &&
               fpres_pool_faction(tfp_faction(1)));
        fpres_owner_test = NULL;
        fpres_info_test = NULL;
        fpres_info_own = 0;
    }
    /* Outside the scope the question is X4's alone. */
    assert(fpres_known_to(tfp_known_set, tfp_faction(1)) == 0 &&
           fpres_known_to(tfp_known_set, tfp_faction(0)) == 1 && fpres_known_shared == 1);
    fpres_known_test = NULL;
    fpres_known_shared = 0;
    assert(!fpres_open && !fpres_canonical && tfp_cell == tfp_faction(0) &&
           !memcmp(before, tfp_arena, sizeof(before)) && !fpres_changed && !fpres_broken);
    fpres_leave();
    assert(!memcmp(before, tfp_arena, sizeof(before)));
    /* One thread's flag alone is left when the other thread closed the scope both were in (a stop inside the UI move on
     * its helper): nothing is given back twice, the flag goes. Before 25 Dec this read address 0. */
    fpres_open = 1;
    fpres_leave();
    assert(!fpres_open && fpres_broken == 1 && !strcmp(fpres_why, "left_empty") &&
           tfp_cell == tfp_faction(0) && !memcmp(before, tfp_arena, sizeof(before)));
    fpres_broken = 0;
    fpres_why = "-";
    /* g_PlayerFaction changed inside the scope: counted, everything back all the same. */
    assert(fpres_enter(2) == 1);
    tfp_cell = tfp_faction(2);
    fpres_leave();
    assert(fpres_changed == 1 && tfp_cell == tfp_faction(0) && !memcmp(before, tfp_arena, sizeof(before)));
    /* The player character (X4's UI reads the relation word, value, LED, boost, the hostility flag and
     * the target system's colour from its owner directly): inside slot k's scope its owner and cover that
     * hold the simulation's player faction hold slot k's own company (three companies: slot 2's and slot
     * 3's each their own); every other byte, another company's owner or cover, slot 1 and coop stay; at
     * the exit the moved fields are back and the character is byte-equal; one X4 changed inside the scope
     * stays X4's (counted); a moved field found at a step's start is counted and put back. The hostility
     * test and the relation answer run inside the scope on the UI thread and count the calls answered
     * with a moved owner. */
    {
        unsigned char *const player = tfp_seen.object;
        unsigned char was[sizeof(tfp_seen.object)], other[X4_OFF_ENTITY_COVER + 8u] = {0}, record[16] = {0};
        const char *const name = "";
        const DWORD thread_was = ui_thread;
        const LONG64 swaps_was = fpres_swaps;
        memset(player, 90, sizeof(tfp_seen.object)); /* every other byte: a mark */
        tfp_put(player, X4_OFF_ENTITY_OWNER, tfp_faction(0));
        tfp_put(player, X4_OFF_ENTITY_COVER, NULL);
        tfp_put(other, X4_OFF_ENTITY_OWNER, tfp_faction(0));
        memcpy(was, player, sizeof(was));
        fpres_target_player_test = tfp_target_player;
        fpres_hostile_test = tfp_hostile;
        fpres_target_test = tfp_target;
        fpres_left = fpres_moves = fpres_restored = fpres_kept = fpres_tick_moved = 0;
        fpres_hostile_answers = fpres_target_answers = 0;
        tfp_seen.calls = tfp_seen.hostile_calls = 0;
        ui_thread = GetCurrentThreadId();
        /* slot 2: its own company */
        assert(fpres_enter(2) == 1 && fpres_moved == 1u && fpres_moves == 1 &&
               tfp_get(player, X4_OFF_ENTITY_OWNER) == tfp_faction(1) &&
               !tfp_get(player, X4_OFF_ENTITY_COVER));
        assert(fpres_hostile(tfp_faction(2), player, 1) == 2 && tfp_hostile_faction == tfp_faction(2) &&
               tfp_hostile_owner == tfp_faction(1) && fpres_hostile_answers == 1);
        assert(fpres_hostile(tfp_faction(2), other, 0) == 1 && tfp_hostile_owner == tfp_faction(0) &&
               fpres_hostile_answers == 1); /* another object: as it is, not counted */
        assert(fpres_hostile(tfp_faction(2), NULL, 0) == 1 && fpres_hostile_answers == 1);
        assert(fpres_target(record, 77u, name) == record && tfp_seen.component == 77u &&
               tfp_seen.connection == name && tfp_seen.owner == tfp_faction(1) && !tfp_seen.cover &&
               fpres_target_answers == 1);
        ui_thread = 0;
        assert(fpres_target(record, 78u, name) == record && tfp_seen.component == 78u &&
               fpres_target_answers == 1); /* another thread: X4's answer, not counted */
        assert(fpres_hostile(tfp_faction(2), player, 0) == 1 && fpres_hostile_answers == 1);
        ui_thread = GetCurrentThreadId();
        fpres_leave();
        assert(!memcmp(was, player, sizeof(was)) && !fpres_moved && fpres_restored == 1 && fpres_left == 1 &&
               !fpres_kept && !memcmp(before, tfp_arena, sizeof(before)));
        /* a closed scope (a stand-in opens none): X4's owner, not counted */
        assert(fpres_target(record, 79u, name) == record && tfp_seen.owner == tfp_faction(0) &&
               fpres_target_answers == 1);
        assert(fpres_hostile(tfp_faction(2), player, 0) == 1 && tfp_hostile_owner == tfp_faction(0) &&
               fpres_hostile_answers == 1);
        /* slot 3: its own company, not slot 2's */
        tfp_slot_faction[3] = tfp_faction(2);
        assert(fpres_enter(3) == 1 && fpres_moved == 1u &&
               tfp_get(player, X4_OFF_ENTITY_OWNER) == tfp_faction(2));
        assert(fpres_target(record, 80u, name) == record && tfp_seen.owner == tfp_faction(2) &&
               fpres_target_answers == 2);
        assert(fpres_hostile(tfp_faction(1), player, 0) == 1 && tfp_hostile_owner == tfp_faction(2) &&
               fpres_hostile_answers == 2);
        fpres_leave();
        assert(!memcmp(was, player, sizeof(was)) && fpres_restored == 2 &&
               !memcmp(before, tfp_arena, sizeof(before)));
        tfp_slot_faction[3] = NULL;
        /* player 1's company as the cover too: both moved, both back */
        tfp_put(player, X4_OFF_ENTITY_COVER, tfp_faction(0));
        memcpy(was, player, sizeof(was));
        assert(fpres_enter(2) == 1 && fpres_moved == 3u &&
               tfp_get(player, X4_OFF_ENTITY_OWNER) == tfp_faction(1) &&
               tfp_get(player, X4_OFF_ENTITY_COVER) == tfp_faction(1));
        assert(fpres_target(record, 81u, name) == record && tfp_seen.cover == tfp_faction(1) &&
               fpres_target_answers == 3);
        fpres_leave();
        assert(!memcmp(was, player, sizeof(was)) && fpres_restored == 4 && fpres_moves == 3);
        /* another company's owner and cover stay; nothing counted */
        tfp_put(player, X4_OFF_ENTITY_OWNER, tfp_faction(2));
        tfp_put(player, X4_OFF_ENTITY_COVER, tfp_faction(3));
        memcpy(was, player, sizeof(was));
        assert(fpres_enter(2) == 1 && !fpres_moved && !memcmp(was, player, sizeof(was)) && fpres_moves == 3);
        assert(fpres_target(record, 82u, name) == record && tfp_seen.owner == tfp_faction(2) &&
               fpres_target_answers == 3);
        fpres_leave();
        assert(!memcmp(was, player, sizeof(was)) && fpres_restored == 4 && fpres_left == 4);
        /* X4 changes the owner inside the scope: it stays as X4 wrote it, counted */
        tfp_put(player, X4_OFF_ENTITY_OWNER, tfp_faction(0));
        tfp_put(player, X4_OFF_ENTITY_COVER, NULL);
        assert(fpres_enter(2) == 1 && fpres_moved == 1u);
        tfp_put(player, X4_OFF_ENTITY_OWNER, tfp_faction(3));
        fpres_leave();
        assert(tfp_get(player, X4_OFF_ENTITY_OWNER) == tfp_faction(3) && fpres_kept == 1 &&
               fpres_restored == 4 &&
               !fpres_moved);
        /* the step check: nothing moved, nothing; a moved field at a step's start: counted and put back,
         * the scope's exit then has nothing to put back */
        tfp_put(player, X4_OFF_ENTITY_OWNER, tfp_faction(0));
        memcpy(was, player, sizeof(was));
        fpres_tick();
        assert(!fpres_tick_moved && !memcmp(was, player, sizeof(was)));
        assert(fpres_enter(2) == 1 && fpres_moved == 1u);
        fpres_tick();
        assert(fpres_tick_moved == 1 && !fpres_moved && !memcmp(was, player, sizeof(was)) &&
               !strcmp(fpres_why, "tick_moved") && fpres_restored == 5);
        fpres_leave();
        fpres_tick();
        assert(fpres_tick_moved == 1 && !memcmp(was, player, sizeof(was)) && fpres_restored == 5 &&
               fpres_left == 6 &&
               !memcmp(before, tfp_arena, sizeof(before)));
        /* slot 1 and coop (slot 2's company is the player faction): nothing moves */
        assert(!fpres_enter(1) && !fpres_moved && !memcmp(was, player, sizeof(was)));
        tfp_slot_faction[2] = tfp_faction(0);
        assert(!fpres_enter(2) && !fpres_open && !fpres_moved && !memcmp(was, player, sizeof(was)));
        tfp_slot_faction[2] = tfp_faction(1);
        ui_thread = thread_was;
        fpres_target_player_test = tfp_target_none;
        fpres_hostile_test = NULL;
        fpres_target_test = NULL;
        fpres_left = fpres_moves = fpres_restored = fpres_kept = fpres_tick_moved = 0;
        fpres_hostile_answers = fpres_target_answers = 0;
        fpres_swaps = swaps_was;
        fpres_why = "-";
    }
    /* The simulation's update of a container: its owner as the player faction when that is a slot's own faction
     * (x4lan_player<k> and some slot's), and back; nothing for the player faction's own, another faction's, a pool
     * faction no slot has, inside the presentation scope or a scope already open. */
    {
        unsigned char box[8];
        fpres_owner_test = tfp_owner_of;
        ui_thread = GetCurrentThreadId();
        fpres_sim_scopes = 0;
        tfp_owner = tfp_faction(1);
        assert(fpres_sim_enter(box) == 1 && fpres_sim_slot == 2 && fpres_sim_saved == tfp_faction(0) &&
               tfp_cell == tfp_faction(1) && fpres_sim_scopes == 1);
        assert(uifac_player_faction() == tfp_faction(0)); /* the modules that ask get the simulation's own */
        assert(!fpres_sim_enter(box) && !fpres_enter(2) && fpres_sim_scopes == 1);
        fpres_sim_leave();
        assert(!fpres_sim_slot && !fpres_sim_saved && tfp_cell == tfp_faction(0));
        fpres_sim_leave();
        assert(tfp_cell == tfp_faction(0));
        tfp_owner = tfp_faction(0);
        assert(!fpres_sim_enter(box));
        tfp_owner = tfp_faction(2);
        assert(!fpres_sim_enter(box));
        tfp_owner = tfp_faction(6);
        assert(!fpres_sim_enter(box)); /* x4lan_player3: no slot's */
        tfp_owner = tfp_faction(1);
        assert(!fpres_sim_enter(NULL));
        assert(fpres_enter(2) == 1 && !fpres_sim_enter(box));
        fpres_leave();
        assert(tfp_cell == tfp_faction(0) && fpres_sim_scopes == 1 &&
               !memcmp(before, tfp_arena, sizeof(before)));
        fpres_owner_test = NULL;
        fpres_sim_scopes = 0;
    }
    /* The character lookup: a list of one player's own faction is asked as the simulation's player faction (outside
     * the scope by its id x4lan_player<k>; inside, the slot's own named "player" and player 1's named x4lan_player2
     * swap places in the answer); the player faction's own, another faction's, an empty list or two factions are
     * asked as they are. The other arguments go through unchanged. */
    {
        unsigned char list[0x20];
        void *heap[4];
        int marker;
        fpres_cast_test = tfp_cast;
        fpres_cast_player = 0;
        tfp_cast_calls = 0;
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(1), 1, heap), 1, &marker) ==
                       tfp_faction(0) &&
               fpres_cast_player == 1 && tfp_cast_flag == 1 && tfp_cast_a6 == &marker);
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(6), 0, heap), 0, NULL) ==
                       tfp_faction(0) &&
               fpres_cast_player == 2 && !tfp_cast_flag);
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(0), 1, heap), 1, NULL) ==
                       tfp_faction(0) &&
               fpres_cast_player == 2);
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(2), 1, heap), 1, NULL) ==
                       tfp_faction(2) &&
               fpres_cast_player == 2);
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, NULL, 1, heap), 1, NULL) == NULL &&
               fpres_cast_player == 2);
        {
            uint64_t two = 2;
            tfp_list(list, tfp_faction(1), 1, heap);
            memcpy(list + 8, &heap, 8);
            memcpy(list + 0x18, &two, 8);
            assert(fpres_cast(NULL, NULL, NULL, list, 1, NULL) == tfp_faction(1) && fpres_cast_player == 2);
        } /* two factions: as asked */
        tfp_cast_calls = 0;
        assert(fpres_enter(2) == 1);
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(1), 1, heap), 1, NULL) ==
                       tfp_faction(0) &&
               fpres_cast_player == 3); /* the slot's own, named "player" */
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(0), 1, heap), 1, NULL) ==
                       tfp_faction(0) &&
               fpres_cast_player == 3); /* player 1's, named x4lan_player2 */
        fpres_leave();
        fpres_armed = 0;
        assert(fpres_cast(NULL, NULL, NULL, tfp_list(list, tfp_faction(1), 1, heap), 1, NULL) ==
               tfp_faction(1));
        fpres_armed = 1;
        assert(!memcmp(before, tfp_arena, sizeof(before)));
        fpres_cast_test = NULL;
        fpres_cast_player = 0;
    }
    /* Refused, nothing touched: a slot without a faction; a player faction that is not named "player"; a faction
     * whose node the tree does not find under its key. */
    assert(!fpres_enter(3) && fpres_refused == 1 && !strcmp(fpres_why, "no_faction"));
    tfp_cell = tfp_faction(2);
    assert(!fpres_enter(2) && fpres_refused == 2 && !strcmp(fpres_why, "player_name"));
    tfp_cell = tfp_faction(0);
    tfp_faction(1)[FPRES_F_HASH] ^= 1;
    assert(!fpres_enter(2) && fpres_refused == 3 && !strcmp(fpres_why, "not_listed"));
    tfp_faction(1)[FPRES_F_HASH] ^= 1;
    assert(!fpres_open && !memcmp(before, tfp_arena, sizeof(before)));
    fpres_target_player_test = NULL;
    {
        char status[320];
        assert(fpres_status(status, sizeof(status)) > 0 &&
               !strcmp(status,
                       "armed=1 open=0 slot=2 swaps=4 refused=3 changed=1 broken=0 known=0 info=0 sim=0 cast=0 discovered=0 ui_owner=0 owner=0 "
                       "ui_hostile=0 hostile=0 hostile_scoped=0 ui_target=0 target=0 left=2 moves=0 "
                       "restored=0 kept=0 tick_moved=0 why=not_listed"));
    }
    /* A player's own faction discovers where its ship goes: a ship of x4lan_player2 (and of x4lan_player3) has its
     * zone, sector and cluster made known to that faction, in that order, nothing else; a ship of the player faction (X4
     * knows those itself), of an NPC faction, or with the switch off: nothing. */
    {
        tfd_build();
        fpres_set_known_test = tfd_set_known;
        fpres_owner_test = tfp_owner_of;
        fpres_discover_on = 1;
        const unsigned owners[2] = {1, 6};
        for (unsigned j = 0; j < 2; j++) {
            tfp_owner = tfp_faction(owners[j]);
            tfd_known_n = 0;
            const LONG64 before_n = fpres_discovered;
            fpres_discover(tfd_parts[0]);
            assert(tfd_known_n == 3 && fpres_discovered == before_n + 3);
            for (unsigned i = 0; i < 3; i++) {
                assert(tfd_known_space[i] == tfd_parts[i + 1] &&
                       tfd_known_faction[i] == tfp_faction(owners[j]));
            }
        }
        tfd_known_n = 0;
        tfp_owner = tfp_faction(0);
        fpres_discover(tfd_parts[0]);
        assert(!tfd_known_n); /* the player faction's */
        tfp_owner = tfp_faction(2);
        fpres_discover(tfd_parts[0]);
        assert(!tfd_known_n); /* argon's */
        tfp_owner = tfp_faction(1);
        fpres_discover_on = 0;
        fpres_discover(tfd_parts[0]);
        assert(!tfd_known_n);
        fpres_discover_on = 1;
        fpres_discover(NULL);
        assert(!tfd_known_n);
        fpres_set_known_test = NULL;
        fpres_owner_test = NULL;
        fpres_discover_on = 0;
        fpres_discovered = 0;
    }
#ifdef X4MP_RUST_FACTION_PRESENT
    /* Company vision, A: player 2's scout is a radar source of company 2 (X4 says no: it is not the player
     * faction's); player 1's ship stays one of company 1; an NPC is none. What the scout sees is made known
     * to x4lan_player2, not to "player"; what player 1's ship sees to "player"; player 3's satellite is one
     * of company 3. An object nobody of ours saw or a stale stamp (older than 3 s of ticks): nobody's (own
     * companies); another faction's call, the switch off: X4's call. */
    {
        const DWORD thread_was = ui_thread;
        const unsigned hz_was = gate_tick_hz;
        const uint64_t issued_was = stats.issued;
        tcv_build();
        tfd_known_n = 0;
        fpres_set_known_test = tfd_set_known;
        fpres_owner_test = tcv_owner_of;
        fpres_source_test = tcv_source;
        fpres_live_test = tcv_live;
        fpres_target_player_test = tfp_target_none;
        fpres_discover_on = 1;
        fpres_vision_on = 1;
        fpres_vision_clear();
        gate_tick_hz = 30;
        stats.issued = 100; /* stamps say 101 */
        assert(fpres_vision_all() == 1);
        /* native_gate_company_known: at its owner update a company's asset becomes known to its own company,
         * with its spaces, as X4 does for player 1's; X4's own work for player 1's ship, nothing for an NPC.
         * The switch off: nothing (a ship player 2 bought: "Unknown Ship"). */
        fpres_own_known = 0;
        assert(fpres_source(tcv_obj[0]) == 1 && !tfd_known_n && !fpres_vision_own_known(2));
        fpres_own_known = 1;
        assert(fpres_source(tcv_obj[0]) == 1 && fpres_vision_own_known(2) == 1);
        assert(tfd_known_n >= 2 && tfd_known_space[0] == tcv_obj[0]);
        for (unsigned i = 0; i < tfd_known_n; i++) {
            assert(tfd_known_faction[i] == tfp_faction(1));
        }
        tfd_known_n = 0;
        assert(fpres_source(tcv_obj[1]) == 1 && fpres_source(tcv_obj[2]) == 0 && !tfd_known_n);
        assert(!fpres_vision_own_known(1) && fpres_vision_own_known(2) == 1);
        assert(fpres_source(tcv_obj[5]) == 1 && fpres_vision_own_known(3) == 1);
        assert(tfd_known_n >= 2 && tfd_known_space[0] == tcv_obj[5]);
        fpres_own_known = 0;
        fpres_vision_clear();
        assert(!fpres_vision_own_known(2));
        fpres_discovered = 0;
        tfd_known_n = 0;
        tcv_join_hold();
        assert(fpres_source(tcv_obj[0]) == 1 && fpres_vision_sources(2) == 1);
        assert(fpres_source(tcv_obj[1]) == 1 && fpres_vision_sources(1) == 1);
        assert(fpres_source(tcv_obj[2]) == 0 && fpres_vision_sources(1) == 1 && fpres_vision_sources(2) == 1);
        assert(fpres_source(tcv_obj[5]) == 1 && fpres_vision_sources(3) == 1 && fpres_vision_sources(2) == 1);
        tcv_stamp();
        assert(fpres_vision_seen(1) == 1 && fpres_vision_seen(2) == 1 && !fpres_vision_seen(3));
        fpres_credit(tcv_obj[2], tfp_faction(0), 1);
        assert(tfd_known_n == 1 && tfd_known_space[0] == tcv_obj[2] &&
               tfd_known_faction[0] == tfp_faction(1) && fpres_vision_credited(2) == 1 &&
               !fpres_vision_credited(1));
        fpres_credit(tcv_obj[3], tfp_faction(0), 1);
        assert(tfd_known_n == 2 && tfd_known_space[1] == tcv_obj[3] &&
               tfd_known_faction[1] == tfp_faction(0) && fpres_vision_credited(1) == 1 &&
               fpres_vision_credited(2) == 1);
        /* nobody of ours saw it: in own companies nobody's (never "player", company 1, alone) */
        fpres_credit(tcv_obj[4], tfp_faction(0), 1);
        assert(tfd_known_n == 2 && fpres_vision_credited(1) == 1 && fpres_vision_credited(2) == 1 &&
               !fpres_vision_credited(3) && fpres_credited_nobody == 1);
        fpres_credit(tcv_obj[2], tfp_faction(2), 1); /* another faction's call */
        assert(tfd_known_n == 3 && tfd_known_faction[2] == tfp_faction(2) && fpres_vision_credited(2) == 1);
        stats.issued = 190; /* 191 - 101 = 90 = 3 s x 30: still fresh */
        fpres_credit(tcv_obj[2], tfp_faction(0), 1);
        assert(tfd_known_n == 4 && tfd_known_faction[3] == tfp_faction(1) && fpres_vision_credited(2) == 2);
        stats.issued = 191; /* 91: stale: nobody's */
        fpres_credit(tcv_obj[2], tfp_faction(0), 1);
        assert(tfd_known_n == 4 && fpres_vision_credited(2) == 2 && fpres_vision_credited(1) == 1 &&
               fpres_credited_nobody == 2);
        stats.issued = 100;
        fpres_vision_on = 0; /* off: X4's answers and calls, nothing counted */
        assert(fpres_vision_all() == 0 && fpres_source(tcv_obj[0]) == 0 && fpres_vision_sources(2) == 1);
        fpres_credit(tcv_obj[2], tfp_faction(0), 1);
        assert(tfd_known_n == 5 && tfd_known_faction[4] == tfp_faction(0) && fpres_vision_credited(2) == 2);
        tcv_stamp();
        assert(fpres_vision_seen(1) == 1 && fpres_vision_seen(2) == 1);
        /* Coop: every slot's ships are the player faction's: company 1's, as X4 has it. */
        fpres_vision_on = 1;
        fpres_vision_clear();
        tcv_owner[0] = tfp_faction(0);
        tcv_x4_source[0] = 1;
        assert(fpres_source(tcv_obj[0]) == 1 && fpres_source(tcv_obj[1]) == 1 &&
               fpres_vision_sources(1) == 2 && !fpres_vision_sources(2));
        tcv_stamp();
        assert(fpres_vision_seen(1) == 2 && !fpres_vision_seen(2));
        fpres_credit(tcv_obj[2], tfp_faction(0), 1);
        assert(tfd_known_n == 6 && tfd_known_faction[5] == tfp_faction(0) && fpres_vision_credited(1) == 1 &&
               !fpres_vision_credited(2));
        /* Coop, B: no company's own view: client 2's and client 1's maps get X4's shared answer, by a scope's
         * entry or by a frame's mark alike. */
        ui_thread = GetCurrentThreadId();
        tcv_live_asked = 0;
        tfp_slot_faction[2] = tfp_faction(0);
        assert(!fpres_enter(2) && fpres_view_slot == 2 && fpres_live(tcv_obj[3]) == 1 && tcv_live_asked == 1);
        fpres_leave();
        assert(!fpres_view_slot && !fpres_enter(1) && fpres_view_slot == 1);
        assert(fpres_live(tcv_obj[2]) == 1 && tcv_live_asked == 2);
        fpres_leave();
        fpres_view_mark(1);
        assert(fpres_view_slot == 1 && fpres_live(tcv_obj[4]) == 1 && tcv_live_asked == 3);
        fpres_view_mark(0);
        tfp_slot_faction[2] = tfp_faction(1);
        tfp_slot_faction[3] = tfp_faction(6);
        /* Own companies, B, three companies: player 2's scout in sector A, player 1's ship in B, player 3's
         * satellite in C. Each map: its own assets, what its own radar reported and what is part of that; nothing
         * else, also not what X4's radars see in a sector where it has an asset of its own (another company's). */
        tcv_build();
        fpres_vision_clear();
        fpres_component_test = tcv_component;
        assert(fpres_source(tcv_obj[0]) == 1 && fpres_source(tcv_obj[1]) == 1);
        assert(fpres_source(tcv_obj[5]) == 1);
        tcv_stamp();
        const uint64_t beside[1] = {tcv_id(6)};
        fpres_vision_stamp(tcv_id(5), beside, 1);
        tcv_live_asked = 0;
        {
            const LONG64 own_was = fpres_view_company, shared_was = fpres_view_shared;
            /* Client 2's map (the scope open, ids exchanged): its scout and the scout's find; not the NPC in the
             * scout's sector that no radar of its own reported, not player 1's ship nor its find, not player 3's
             * satellite nor the NPC beside it. */
            assert(fpres_enter(2) == 1 && fpres_open && fpres_view_slot == 2);
            assert(fpres_live(tcv_obj[0]) == 1 && fpres_live(tcv_obj[2]) == 1 && fpres_live(tcv_obj[4]) == 0);
            assert(fpres_live(tcv_obj[3]) == 0 && fpres_live(tcv_obj[1]) == 0);
            assert(fpres_live(tcv_obj[5]) == 0 && fpres_live(tcv_obj[6]) == 0);
            tcv_x4_live[4] = 0;
            assert(fpres_live(tcv_obj[4]) == 0);
            tcv_x4_live[4] = 1;
            assert(tcv_live_asked == 6 && fpres_view_company == own_was + 8);
            assert(fpres_view_shared == shared_was);
            /* That NPC docked at the scout's find: seen with it, while X4's radars see it at all; a find of player
             * 1's ship carries nothing over to player 2. */
            unsigned char *const sector = tfd_parts[5], *carrier = tcv_obj[2];
            memcpy(tcv_obj[4] + X4_OFF_COMPONENT_PARENT, &carrier, 8);
            assert(fpres_live(tcv_obj[4]) == 1);
            tcv_x4_live[4] = 0;
            assert(fpres_live(tcv_obj[4]) == 0);
            tcv_x4_live[4] = 1;
            carrier = tcv_obj[3];
            memcpy(tcv_obj[4] + X4_OFF_COMPONENT_PARENT, &carrier, 8);
            assert(fpres_live(tcv_obj[4]) == 0);
            memcpy(tcv_obj[4] + X4_OFF_COMPONENT_PARENT, &sector, 8);
            /* Player 2 aboard the ship only player 1's radar sees: it is on player 2's map while they are in it. */
            {
                static _Alignas(16) unsigned char person[sizeof tfd_parts[0]];
                unsigned char *const was = pslots[2].player, *const ship = tcv_obj[3];
                memcpy(person, tfd_parts[0], 8);
                memcpy(person + X4_OFF_COMPONENT_PARENT, &ship, 8);
                tfd_ship = ship;
                pslots[2].player = person;
                stats.issued++; /* looked up once a tick */
                assert(fpres_live(tcv_obj[3]) == 1 && fpres_live(tcv_obj[1]) == 0);
                pslots[2].player = was;
                tfd_ship = NULL;
                stats.issued--;
                assert(fpres_live(tcv_obj[3]) == 0);
            }
            fpres_leave();
            assert(!fpres_view_slot && !fpres_open && !memcmp(before, tfp_arena, sizeof(before)));
        }
        /* Client 1, the mirror, by a frame's mark (no scope on client 1): its own ship and what it sees; not
         * the scout, its find or the NPC in the scout's sector; not company 3's. */
        fpres_view_mark(1);
        assert(fpres_view_slot == 1 && fpres_live(tcv_obj[1]) == 1 && fpres_live(tcv_obj[3]) == 1);
        assert(fpres_live(tcv_obj[2]) == 0 && fpres_live(tcv_obj[0]) == 0 && fpres_live(tcv_obj[4]) == 0);
        assert(fpres_live(tcv_obj[5]) == 0 && fpres_live(tcv_obj[6]) == 0);
        /* An NPC whose radar X4 lends to player 1: no radar lists itself, yet it is on player 1's map, as long as it
         * is lent. */
        tcv_x4_source[6] = 1;
        assert(fpres_source(tcv_obj[6]) == 1 && fpres_live(tcv_obj[6]) == 1);
        tcv_x4_source[6] = 0;
        assert(fpres_source(tcv_obj[6]) == 0 && fpres_live(tcv_obj[6]) == 0);
        fpres_view_mark(0);
        /* Client 3 (a frame without its scope): its satellite and the NPC beside it; nothing of 1 or 2. */
        fpres_view_mark(3);
        assert(fpres_view_slot == 3 && fpres_live(tcv_obj[5]) == 1 && fpres_live(tcv_obj[6]) == 1);
        assert(fpres_live(tcv_obj[0]) == 0 && fpres_live(tcv_obj[1]) == 0 && fpres_live(tcv_obj[2]) == 0);
        assert(fpres_live(tcv_obj[3]) == 0 && fpres_live(tcv_obj[4]) == 0);
        /* The satellite destroyed: 3 s of ticks after its last report (tick 101) nothing beside it is seen. */
        memset(tcv_obj[5] + X4_OFF_COMPONENT_RUNTIME_ID, 0, 8);
        stats.issued += 90;
        assert(fpres_live(tcv_obj[6]) == 1);
        stats.issued++;
        assert(fpres_live(tcv_obj[6]) == 0);
        stats.issued -= 91;
        fpres_view_mark(0);
        /* A scope open keeps its own slot against a frame's mark. */
        assert(fpres_enter(2) == 1 && fpres_view_slot == 2);
        fpres_view_mark(1);
        assert(fpres_view_slot == 2);
        fpres_view_mark(0);
        assert(fpres_view_slot == 2);
        fpres_leave();
        assert(!fpres_view_slot);
        tfp_slot_faction[3] = NULL;
        fpres_component_test = NULL;
        /* Outside a frame, in a simulation scope, off the UI thread: the shared answer. */
        tcv_live_asked = 2;
        assert(!fpres_view_slot && fpres_live(tcv_obj[3]) == 1 && fpres_live(tcv_obj[0]) == 0 &&
               tcv_live_asked == 4);
        fpres_view_slot = 2;
        assert(fpres_sim_enter(tcv_obj[0]) == 1 && fpres_sim_slot == 2);
        assert(fpres_live(tcv_obj[3]) == 1 && tcv_live_asked == 5);
        fpres_sim_leave();
        ui_thread = GetCurrentThreadId() + 1;
        assert(fpres_live(tcv_obj[3]) == 1 && tcv_live_asked == 6);
        fpres_view_slot = 0;
        fpres_sim_scopes = 0;
        /* Canonical/probe/replay/trade/mission/faction/stock scopes force fpres_live() to fall through to X4's
         * shared live view even when fpres_view_slot == 1 (Split Companies AddTradeToShipQueue fix). */
        {
            const LONG saved_probe = InterlockedCompareExchange(&rid_probe_frame, 0, 0);
            const LONG saved_rep = InterlockedCompareExchange(&uirep_replaying, 0, 0);
            const int saved_trade = uitrade_scope_open, saved_mpp = mpp_faction_open,
                      saved_uifac = uifac_view_open;
            const unsigned saved_pstk = pstk_scope_slot;
            ui_thread = GetCurrentThreadId();
            fpres_component_test = tcv_component;
            InterlockedExchange(&rid_probe_frame, 0);
            InterlockedExchange(&uirep_replaying, 0);
            uitrade_scope_open = mpp_faction_open = uifac_view_open = 0;
            pstk_scope_slot = 0;
            fpres_view_mark(1);
            assert(fpres_view_slot == 1 && fpres_live(tcv_obj[2]) == 0); /* hidden from company 1 in presentation */
            InterlockedExchange(&rid_probe_frame, 1);
            assert(fpres_live(tcv_obj[2]) == 1);
            InterlockedExchange(&rid_probe_frame, 0);
            InterlockedExchange(&uirep_replaying, 1);
            assert(fpres_live(tcv_obj[2]) == 1);
            InterlockedExchange(&uirep_replaying, 0);
            uitrade_scope_open = 1;
            assert(fpres_live(tcv_obj[2]) == 1);
            uitrade_scope_open = 0;
            mpp_faction_open = 1;
            assert(fpres_live(tcv_obj[2]) == 1);
            mpp_faction_open = 0;
            uifac_view_open = 1;
            assert(fpres_live(tcv_obj[2]) == 1);
            uifac_view_open = 0;
            pstk_scope_slot = 1;
            assert(fpres_live(tcv_obj[2]) == 1);
            pstk_scope_slot = 0;
            assert(fpres_live(tcv_obj[2]) == 0); /* company 1 filtering back once canonical scopes close */
            fpres_view_mark(0);
            fpres_component_test = NULL;
            InterlockedExchange(&rid_probe_frame, saved_probe);
            InterlockedExchange(&uirep_replaying, saved_rep);
            uitrade_scope_open = saved_trade;
            mpp_faction_open = saved_mpp;
            uifac_view_open = saved_uifac;
            pstk_scope_slot = saved_pstk;
        }
        /* Symmetry: gate.own_predict_hud(0)/(1) clears and restores fpres_view_slot on Slot 1 inside ophud_ui_move,
         * leaves diagnostic (2) and paused Slot 2+ scopes untouched, and never disturbs an open fpres_enter scope. */
        {
            __typeof__(p_lua_tonumber) const old_number = p_lua_tonumber;
            __typeof__(p_lua_pushnumber) const old_push = p_lua_pushnumber;
            const int saved_in_ui = ophud_in_ui, saved_paused = pres_paused, saved_open = ophud_open;
            const unsigned saved_slot = stats.slot;
            const uint64_t saved_unbal = ophud_unbalanced, saved_enters = ophud_enters;
            p_lua_tonumber = tcv_hud_number;
            p_lua_pushnumber = tcv_hud_push;
            ui_thread = GetCurrentThreadId();
            ophud_in_ui = 1;
            ophud_open = 0;
            pres_paused = 0;
            stats.slot = 1;
            fpres_view_mark(1);
            assert(fpres_view_slot == 1);
            tcv_hud_arg = 0.0;
            assert(lua_own_predict_hud(NULL) == 1 && fpres_view_slot == 0);
            tcv_hud_arg = 2.0;
            assert(lua_own_predict_hud(NULL) == 1 && fpres_view_slot == 0);
            tcv_hud_arg = 0.0;
            assert(lua_own_predict_hud(NULL) == 1 && fpres_view_slot == 0);
            tcv_hud_arg = 1.0;
            assert(lua_own_predict_hud(NULL) == 1 && fpres_view_slot == 1);
            /* Slot 2 paused by pilot_present_pause: own_predict_hud(1) leaves view_slot=0 for pilot_present_resume. */
            stats.slot = 2;
            pres_paused = 1;
            fpres_view_mark(0);
            tcv_hud_arg = 1.0;
            assert(lua_own_predict_hud(NULL) == 1 && fpres_view_slot == 0);
            /* Open fpres_enter(2) scope: own_predict_hud(0) does not disturb fpres_view_slot. */
            pres_paused = 0;
            assert(fpres_enter(2) == 1 && fpres_view_slot == 2);
            tcv_hud_arg = 0.0;
            assert(lua_own_predict_hud(NULL) == 1 && fpres_view_slot == 2);
            fpres_leave();
            assert(fpres_view_slot == 0);
            ophud_in_ui = saved_in_ui;
            pres_paused = saved_paused;
            ophud_open = saved_open;
            ophud_unbalanced = saved_unbal;
            ophud_enters = saved_enters;
            stats.slot = saved_slot;
            p_lua_tonumber = old_number;
            p_lua_pushnumber = old_push;
        }
        /* With company vision on, the "either" rule is off for both spaces and objects: a sector or ship
         * player 1 knows does not leak onto x4lan_player2's map. Turning company vision off restores the
         * shared fallback. */
        {
            static _Alignas(16) unsigned char sector_set[FPRES_KNOWN_SET_COMPONENT + 8],
                    ship_set[FPRES_KNOWN_SET_COMPONENT + 8];
            unsigned char *sector = tfd_parts[2], *ship = tfd_parts[0];
            tfd_build();
            memcpy(sector_set + FPRES_KNOWN_SET_COMPONENT, &sector, 8);
            memcpy(ship_set + FPRES_KNOWN_SET_COMPONENT, &ship, 8);
            ui_thread = GetCurrentThreadId();
            fpres_known_test = tfp_known;
            tfp_known_by[0] = tfp_faction(0);
            tfp_known_by[1] = NULL;
            assert(fpres_enter(2) == 1);
            tfp_known_set = sector_set;
            assert(fpres_known_to(sector_set, tfp_faction(1)) == 0);
            tfp_known_set = ship_set;
            assert(fpres_known_to(ship_set, tfp_faction(1)) == 0);
            fpres_vision_on = 0;
            tfp_known_set = sector_set;
            assert(fpres_known_to(sector_set, tfp_faction(1)) == 1);
            fpres_vision_on = 1;
            fpres_leave();
            fpres_known_test = NULL;
            fpres_known_shared = 0;
            tfp_known_set = NULL;
        }
        /* X4 keeps one snapshot of a station for everybody and draws the station by it: on a player's map it counts
         * when their own company knows the station, the question by which X4 names it. What the step does, a frame
         * without the scope of its company and the switch's 0 (3, counted alone) get X4's answer. */
        {
            static _Alignas(16) unsigned char station[X4_OFF_OBJECT_KNOWN_TO + 8];
            const LONG64 unnamed_was = fpres_view_unnamed;
            const unsigned pictures_was = fpres_pictures;
            ui_thread = GetCurrentThreadId();
            fpres_pictured_test = tcv_pictured;
            fpres_known_test = tfp_known;
            assert(fpres_source(tcv_obj[0]) == 1); /* a company of player 2's own */
            tfp_known_set = station + X4_OFF_OBJECT_KNOWN_TO;
            tfp_known_by[1] = NULL;
            tcv_snapshot = 1;
            fpres_pictures = 1;
            /* Player 1's company alone knows it. */
            tfp_known_by[0] = tfp_faction(0);
            assert(fpres_enter(2) == 1 && fpres_pictured(station) == 0 &&
                   fpres_view_unnamed == unnamed_was + 1);
            fpres_pictures = 3;
            assert(fpres_pictured(station) == 1 && fpres_view_unnamed == unnamed_was + 2);
            fpres_pictures = 1;
            fpres_leave();
            fpres_view_mark(1);
            assert(fpres_pictured(station) == 1);
            /* Player 2's company alone does. */
            tfp_known_by[0] = tfp_faction(1);
            fpres_view_mark(2);
            assert(fpres_view_slot == 2 && fpres_pictured(station) == 1);
            fpres_view_mark(1);
            assert(fpres_view_unnamed == unnamed_was + 2 && fpres_pictured(station) == 0 &&
                   fpres_view_unnamed == unnamed_was + 3);
            tcv_snapshot = 0;
            assert(fpres_pictured(station) == 0 && fpres_view_unnamed == unnamed_was + 3);
            tcv_snapshot = 1;
            fpres_view_mark(0);
            assert(fpres_pictured(station) == 1);
            assert(fpres_enter(2) == 1 && fpres_pictured(station) == 1);
            fpres_leave();
            assert(fpres_view_unnamed == unnamed_was + 3);
            fpres_view_unnamed = unnamed_was;
            fpres_pictures = pictures_was;
            fpres_pictured_test = NULL;
            fpres_known_test = NULL;
            tfp_known_set = NULL;
        }
        fpres_vision_clear();
        fpres_vision_on = 0;
        fpres_discover_on = 0;
        fpres_view_company = fpres_view_shared = 0;
        fpres_set_known_test = NULL;
        fpres_owner_test = NULL;
        fpres_source_test = NULL;
        fpres_live_test = NULL;
        fpres_target_player_test = NULL;
        ui_thread = thread_was;
        gate_tick_hz = hz_was;
        stats.issued = issued_was;
        printf("faction present: company vision: sources, credit, the live view per company; tests PASS\n");
    }
#endif
    fpres_anchor_test = NULL;
    fpres_cell_test = NULL;
    fpres_slot_faction_test = NULL;
    fpres_armed = 0;
    fpres_swaps = fpres_refused = fpres_changed = fpres_broken = 0;
    fpres_why = "-";
    fpres_slot_last = 0;
    printf("faction present: two factions change places in the tree and back, in every relative position; scope and refusals; tests PASS\n");
}
/* The pinned image: the lookup's bytes and the table it names; one changed byte refuses. */
static void test_faction_present_native_image(const char *path) {
    unsigned char *prior = image, *prior_base = pnat_base;
    image = test_pmath_map(path);
    pnat_base = image;
    assert(fpres_pins());
    for (unsigned i = 0; i < FPRES_PINS; i++) {
        X4P(fpres_pin_table[i].rva)[0] ^= 1;
        assert(!fpres_pins());
        X4P(fpres_pin_table[i].rva)[0] ^= 1;
    }
    X4P(0x19897au)[0] ^= 1;
    assert(!fpres_pins());
    X4P(0x19897au)[0] ^= 1; /* the table's address */
    assert(fpres_pins());
    /* g_PlayerFaction is the global the owner test of 0xafe053 reads. */
    {
        int32_t rel;
        memcpy(&rel, X4P(0xafe056u), 4);
        assert(X4P(0xafe053u)[0] == 0x48 && X4REL(0xafe05au, rel) == UITRADE_PLAYER_FACTION);
    }
    /* "Known to": the pinned function (the flag for all at +0x72, the owner at +0x60, the list from +0x78), its first
     * two instructions (a compare and a short jump to the "yes" exit, which the trampoline makes as a near jump), the
     * five patched bytes inside one 16-byte block; a space's name asks it directly (0x7edcb4); stub and trampoline in
     * their places. */
    assert(hash_ok(X4P(FPRES_KNOWN), FPRES_KNOWN_SIZE, FPRES_KNOWN_SHA) &&
           X4P(FPRES_KNOWN + FPRES_KNOWN_SIZE - 1)[0] == 0xc3);
    assert(!memcmp(X4P(FPRES_KNOWN), fpres_known_head, sizeof(fpres_known_head)) &&
           ((FPRES_KNOWN + 4) & ~15u) == (FPRES_KNOWN & ~15u));
    assert(FPRES_KNOWN + 6u + fpres_known_head[5] == FPRES_KNOWN_YES &&
           !memcmp(X4P(FPRES_KNOWN_YES), "\xb0\x01\xc3", 3));
    {
        int32_t rel;
        memcpy(&rel, X4P(0x7edcb5u), 4);
        assert(X4P(0x7edcb4u)[0] == 0xe8 && X4REL(0x7edcb9u, rel) == FPRES_KNOWN);
    }
    for (unsigned i = 0; i < 3; i++) {
        static const uint32_t tails[3] = {0x554f07u, 0x6d3d57u, 0x7ed7c7u};
        int32_t rel;
        memcpy(&rel, X4P(tails[i]) + 1, 4);
        assert(X4P(tails[i])[0] == 0xe9 && X4REL(tails[i] + 5u, rel) == FPRES_KNOWN);
    }
    assert(FPRES_KNOWN_STUB >= ANIML_TRAMPOLINE + sizeof(animl_head) + 14 &&
           FPRES_KNOWN_STUB + 14 <= FPRES_INFO_STUB);
    assert(FPRES_INFO_TRAMPOLINE + sizeof(fpres_info_head) + 14 <= FPRES_KNOWN_TRAMPOLINE &&
           FPRES_KNOWN_TRAMPOLINE + 24 <= FPRES_CAST_STUB);
    /* The character lookup: the pinned function, its first instruction (five bytes, position-independent), the patch in
     * one 16-byte block; the control entity's creation calls it twice (tags of the post, then the entity type). */
    assert(hash_ok(X4P(FPRES_CAST), FPRES_CAST_SIZE, FPRES_CAST_SHA) &&
           !memcmp(X4P(FPRES_CAST), fpres_cast_head, sizeof(fpres_cast_head)));
    assert(((FPRES_CAST + 4) & ~15u) == (FPRES_CAST & ~15u) &&
           X4P(FPRES_CAST + FPRES_CAST_SIZE - 1)[0] == 0xc3);
    assert(FPRES_CAST_STUB + 14 <= FPRES_CAST_TRAMPOLINE &&
           FPRES_CAST_TRAMPOLINE + sizeof(fpres_cast_head) + 14 <= PSLOT_CTL_END_STUB);
    {
        static const uint32_t sites[2] = {0x44e98au, 0x44eb5eu};
        for (unsigned i = 0; i < 2; i++) {
            int32_t rel;
            memcpy(&rel, X4P(sites[i]) + 1, 4);
            assert(X4P(sites[i])[0] == 0xe8 && X4REL(sites[i] + 5u, rel) == FPRES_CAST);
        }
    }
    /* The info test: the pinned function, its two first instructions (six bytes, nothing in them depends on where
     * they run), the five patched bytes inside one 16-byte block; stub and trampoline in their places. */
    assert(hash_ok(X4P(FPRES_INFO), FPRES_INFO_SIZE, FPRES_INFO_SHA) &&
           !memcmp(X4P(FPRES_INFO), fpres_info_head, sizeof(fpres_info_head)));
    assert(X4P(FPRES_INFO + FPRES_INFO_SIZE - 1)[0] == 0xc3 &&
           ((FPRES_INFO + 4) & ~15u) == (FPRES_INFO & ~15u));
    assert(FPRES_INFO_STUB + 14 <= FPRES_INFO_TRAMPOLINE &&
           FPRES_INFO_TRAMPOLINE + sizeof(fpres_info_head) + 14 <= PSLOT_CTL_END_STUB);
    {
        int32_t rel;
        memcpy(&rel, X4P(0x1b2ff4u), 4);
        assert(X4P(0x1b2ff3u)[0] == 0xe8 && X4REL(0x1b2ff8u, rel) == FPRES_INFO);
    } /* IsInfoUnlockedForPlayer calls it */
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_base;
    printf("faction present: the pinned lookup of this build; tests PASS\n");
}
