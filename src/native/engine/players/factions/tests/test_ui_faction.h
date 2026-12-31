/* The faction family (players/factions/ui_faction.h) on a private executable region: a stand-in for every claimed function behind the
 * guard's real hook and shared routine, called the way LuaJIT calls them (structs by pointer, floats in xmm0/xmm1), and
 * stand-in rule managers of X4's layout (counter, tree, rules owned by g_PlayerFaction at the create) and player entity.
 * The arming and its refusals, capture in a local phase (nothing runs, a token for a create, the parts), the slot rules at
 * capture, the wire check, reassembly and the apply on two "clients" in factions mode (the slot's faction scope, the token
 * becoming the same real ID, "player" becoming the slot's faction) and in coop, the authority (not_owner, gone, token,
 * depends, a faction that is not the slot's, the Lua half's verdict), torn and malformed records, faults, the receipt and the
 * pass. The image test: every claim an FFI export of its name in the generated guard table, no family covers it, the pins. */
#include <stdarg.h>
#define TUF_ENTRIES (UIFAC_CLAIMS + 3) /* one unclaimed, two of X4's readers */
static unsigned char *tuf_region;
static __attribute__((aligned(16))) unsigned char tuf_components[6][0x400];
static unsigned char tuf_map_marker[16];
static uint64_t tuf_salt;
static unsigned char tuf_fac[2][0x400]; /* faction 0 `player`, faction 1 x4lan_player2 */
static unsigned char *tuf_object(uint64_t id) {
    return id >= 0x7001 && id <= 0x7005 ? tuf_components[id - 0x7000] : NULL;
}
static void *tuf_find(void *map, uint64_t id, unsigned flags) {
    assert(flags == 4 && map == (void *)tuf_map_marker);
    return tuf_object(id);
}
static uint64_t tuf_portable(uint64_t id) {
    return tuf_object(id) ? (0xfac000 + id) ^ tuf_salt : 0;
}
static void *tuf_owner(void *object) {
    void *f = NULL;
    memcpy(&f, (unsigned char *)object + 0x348, 8);
    return f;
}
static void tuf_own(uint64_t id, unsigned faction) {
    void *f = tuf_fac[faction];
    memcpy(tuf_object(id) + 0x348, &f, 8);
}
static void *tuf_now(void) {
    void *f = NULL;
    memcpy(&f, tuf_region + UITRADE_PLAYER_FACTION, 8);
    return f;
}
static void tuf_set_now(void *f) {
    memcpy(tuf_region + UITRADE_PLAYER_FACTION, &f, 8);
}
/* Stand-in rule managers in X4's layout: a chain of nodes in ID order (each the right child of the one before). */
#define TUF_NODES 64u
typedef struct {
    unsigned char *parent, *left, *right;
    uint64_t color;
    int32_t key;
    int32_t pad;
    unsigned char *value;
} tuf_node;
typedef struct {
    int32_t counter, pad;
    uint64_t unused;
    unsigned char *h_parent, *root, *h_right;
    uint64_t h_color;
    unsigned char *leftmost;
    uint64_t size;
} tuf_manager;
_Static_assert(__builtin_offsetof(tuf_node, key) == UIFAC_N_KEY &&
                       __builtin_offsetof(tuf_node, value) == UIFAC_N_VALUE &&
                       __builtin_offsetof(tuf_node, right) == UIFAC_N_RIGHT,
               "node");
_Static_assert(__builtin_offsetof(tuf_manager, root) == UIFAC_M_ROOT &&
                       __builtin_offsetof(tuf_manager, leftmost) == UIFAC_M_LEFTMOST &&
                       __builtin_offsetof(tuf_manager, size) == UIFAC_M_SIZE,
               "manager");
static tuf_manager tuf_managers[UIFAC_KINDS];
static tuf_node tuf_nodes[UIFAC_KINDS][TUF_NODES];
static void *tuf_rules[UIFAC_KINDS][TUF_NODES]; /* a rule: +0 its owner */
static unsigned tuf_node_count[UIFAC_KINDS];
static void tuf_reset_managers(int32_t start) {
    memset(tuf_managers, 0, sizeof(tuf_managers));
    memset(tuf_nodes, 0, sizeof(tuf_nodes));
    memset(tuf_rules, 0, sizeof(tuf_rules));
    memset(tuf_node_count, 0, sizeof(tuf_node_count));
    for (unsigned k = 1; k < UIFAC_KINDS; k++) {
        tuf_managers[k].counter = start;
        tuf_manager *m = &tuf_managers[k];
        memcpy(tuf_region + uifac_manager_rva[k], &m, 8);
    }
}
static int32_t tuf_insert(unsigned kind, void *owner) {
    tuf_manager *m = &tuf_managers[kind];
    unsigned i = tuf_node_count[kind]++;
    assert(i < TUF_NODES);
    tuf_node *n = &tuf_nodes[kind][i];
    unsigned char *header = (unsigned char *)m + UIFAC_M_HEADER;
    int32_t id = ++m->counter;
    tuf_rules[kind][i] = owner;
    n->key = id;
    n->value = (unsigned char *)&tuf_rules[kind][i];
    if (!i) {
        n->parent = header;
        m->root = (unsigned char *)n;
        m->leftmost = (unsigned char *)n;
    } else {
        n->parent = (unsigned char *)&tuf_nodes[kind][i - 1];
        tuf_nodes[kind][i - 1].right = (unsigned char *)n;
    }
    ++m->size;
    return id;
}
/* The player entity (X4's own player) with the settings' offsets. */
static unsigned char tuf_player[0x8a7e0];
static unsigned char tuf_game[0x400];
/* What a stand-in saw: claim, g_PlayerFaction during the call, every argument's contents. */
static char tuf_seen[UIFAC_CLAIMS][4096];
static unsigned tuf_calls[UIFAC_CLAIMS];
static void *tuf_seen_faction[UIFAC_CLAIMS];
static int32_t tuf_create_answer = -2; /* -2: as X4 (++counter), else this */
static int tuf_fault;
static void tuf_cat(char *out, size_t cap, const char *fmt, ...) {
    size_t n = strlen(out);
    va_list v;
    va_start(v, fmt);
    vsnprintf(out + n, cap - n, fmt, v);
    va_end(v);
}
static const char *tuf_s(const char *s) {
    return s ? s : "(null)";
}
static unsigned tuf_claim(const char *name) {
    for (unsigned i = 0; i < UIFAC_CLAIMS; i++) {
        if (!strcmp(uifac_claims[i].name, name)) {
            return i;
        }
    }
    assert(0);
    return 0;
}
static uint64_t tuf_record(unsigned claim, uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4,
                           uint64_t a5) {
    if (tuf_fault) {
        volatile int *nothing = NULL;
        *nothing = 1;
    }
    const uifac_claim *c = &uifac_claims[claim];
    uint64_t a[UIFAC_ARGS] = {a0, a1, a2, a3, a4, a5};
    char *out = tuf_seen[claim];
    size_t cap = sizeof(tuf_seen[claim]);
    ++tuf_calls[claim];
    tuf_seen_faction[claim] = tuf_now();
    out[0] = 0;
    for (unsigned i = 0; c->spec[i]; i++) {
        uint64_t v = a[i];
        switch (c->spec[i]) {
            case 'I':
            case 'C':
                tuf_cat(out, cap, "%llx;", (unsigned long long)v);
                break;
            case 'U':
            case 'u':
                tuf_cat(out, cap, "u%llx;", (unsigned long long)v);
                break;
            case 'r':
                tuf_cat(out, cap, "r%d;", (int)(int32_t)v);
                break;
            case 'i':
                tuf_cat(out, cap, "i%d;", (int)(int32_t)v);
                break;
            case 's':
            case 'F':
                tuf_cat(out, cap, "'%s';", tuf_s((const char *)(uintptr_t)v));
                break;
            case 'b':
                tuf_cat(out, cap, "b%u;", (unsigned)(v & 0xff));
                break;
            case 'P':
                for (unsigned e = 0; e < UIFAC_PLACE; e++) {
                    tuf_cat(out, cap, "%s%g", e ? "/" : "P", (double)((const float *)(uintptr_t)v)[e]);
                }
                tuf_cat(out, cap, ";");
                break;
            case 'B': {
                const uifac_blacklist *b = (const uifac_blacklist *)(uintptr_t)v;
                tuf_cat(out, cap, "B%d/%s/%s/%u/", (int)b->id, tuf_s(b->type), tuf_s(b->name),
                        b->usemacrowhitelist);
                for (uint32_t e = 0; e < b->nummacros; e++) {
                    tuf_cat(out, cap, "m:%s,", b->macros[e]);
                }
                tuf_cat(out, cap, "/%u/", b->usefactionwhitelist);
                for (uint32_t e = 0; e < b->numfactions; e++) {
                    tuf_cat(out, cap, "f:%s,", b->factions[e]);
                }
                tuf_cat(out, cap, "/%s/%u;", tuf_s(b->relation), b->hazardous);
                break;
            }
            case 'G': {
                const uifac_fightrule *g = (const uifac_fightrule *)(uintptr_t)v;
                tuf_cat(out, cap, "G%d/%s/", (int)g->id, tuf_s(g->name));
                for (uint32_t e = 0; e < g->numfactions; e++) {
                    tuf_cat(out, cap, "%s=%s:%s,", g->factions[e].faction, tuf_s(g->factions[e].civilian),
                            tuf_s(g->factions[e].military));
                }
                tuf_cat(out, cap, ";");
                break;
            }
            case 'T': {
                const uifac_traderule *t = (const uifac_traderule *)(uintptr_t)v;
                tuf_cat(out, cap, "T%d/%s/", (int)t->id, tuf_s(t->name));
                for (uint32_t e = 0; e < t->numfactions; e++) {
                    tuf_cat(out, cap, "%s,", t->factions[e]);
                }
                tuf_cat(out, cap, "/%u;", t->iswhitelist);
                break;
            }
            case 'L': {
                const uifac_logo *l = (const uifac_logo *)(uintptr_t)v;
                tuf_cat(out, cap, "L%s/%s/%u;", tuf_s(l->file), tuf_s(l->icon), l->ispersonal);
                break;
            }
            case 'q':
                tuf_cat(out, cap, "q%u;", (unsigned)v);
                break;
            case 'W': {
                const uifac_weapon *w = (const uifac_weapon *)(uintptr_t)v;
                tuf_cat(out, cap, "W%u:", (unsigned)a[i + 1]);
                for (uint32_t e = 0; e < (uint32_t)a[i + 1]; e++) {
                    tuf_cat(out, cap, "%s%s%c", w[e].id, w[e].name ? w[e].name : "", w[e].active ? '+' : '-');
                }
                tuf_cat(out, cap, ";");
                break;
            }
            case 'O': {
                const uifac_supply *s = (const uifac_supply *)(uintptr_t)v;
                uint32_t n = (uint32_t)a[i + 1];
                tuf_cat(out, cap, "O%u:", n);
                for (uint32_t e = 0; e < n; e++) {
                    tuf_cat(out, cap, "%s=%d,", tuf_s(s[e].macro), s[e].amount);
                }
                tuf_cat(out, cap, ";");
                break;
            }
            default:
                break;
        }
    }
    if (c->pred == UIFAC_PRED_TOKEN) {
        return tuf_create_answer != -2 ? (uint64_t)(uint32_t)tuf_create_answer
                                       : (uint64_t)(uint32_t)tuf_insert(c->kind, tuf_now());
    }
    if (!strcmp(c->name, "RemoveBlacklist") || !strcmp(c->name, "RemoveFightRule") ||
        !strcmp(c->name, "RemoveTradeRule")) {
        for (unsigned i = 0; i < tuf_node_count[c->kind]; i++) {
            if (tuf_nodes[c->kind][i].key == (int32_t)a0) {
                tuf_nodes[c->kind][i].value = NULL;
            }
        }
    }
    if (!strcmp(c->name, "SetPlayerShipsWaitForPlayer")) {
        tuf_player[UIFAC_E_SHIPS_WAIT] = (unsigned char)(a0 & 0xff);
    }
    return c->ret == UIFAC_RET_BOOL ? 0x101 : 0xdeadbeefu;
}
#define TUF(n)                                                                                  \
    static uint64_t tuf_fn_##n(uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4, \
                               uint64_t a5) {                                                   \
        return tuf_record(n, a0, a1, a2, a3, a4, a5);                                           \
    }
TUF(0)
TUF(1)
TUF(2)
TUF(3)
TUF(4)
TUF(5)
TUF(6)
TUF(7)
TUF(8)
TUF(9)
TUF(10)
TUF(11)
TUF(12)
TUF(13)
TUF(14)
TUF(15)
TUF(16)
TUF(17)
TUF(18)
TUF(19)
TUF(20)
TUF(21)
TUF(22)
TUF(23)
TUF(24)
TUF(25)
TUF(26)
TUF(27)
TUF(28)
TUF(29)
TUF(30)
TUF(31)
TUF(32)
TUF(33)
TUF(34)
TUF(35)
TUF(36)
TUF(37)
TUF(38)
TUF(39)
TUF(40)
TUF(41)
TUF(42)
TUF(43)
TUF(44)
TUF(45)
TUF(46)
TUF(47)
TUF(48)
TUF(49)
TUF(50)
TUF(51)
TUF(52)
TUF(53)
TUF(54)
TUF(55)
TUF(56)
static const uifac_call_fn tuf_fns[] = {
        tuf_fn_0,  tuf_fn_1,  tuf_fn_2,  tuf_fn_3,  tuf_fn_4,  tuf_fn_5,  tuf_fn_6,  tuf_fn_7,  tuf_fn_8,
        tuf_fn_9,  tuf_fn_10, tuf_fn_11, tuf_fn_12, tuf_fn_13, tuf_fn_14, tuf_fn_15, tuf_fn_16, tuf_fn_17,
        tuf_fn_18, tuf_fn_19, tuf_fn_20, tuf_fn_21, tuf_fn_22, tuf_fn_23, tuf_fn_24, tuf_fn_25, tuf_fn_26,
        tuf_fn_27, tuf_fn_28, tuf_fn_29, tuf_fn_30, tuf_fn_31, tuf_fn_32, tuf_fn_33, tuf_fn_34, tuf_fn_35,
        tuf_fn_36, tuf_fn_37, tuf_fn_38, tuf_fn_39, tuf_fn_40, tuf_fn_41, tuf_fn_42, tuf_fn_43, tuf_fn_44,
        tuf_fn_45, tuf_fn_46, tuf_fn_47, tuf_fn_48, tuf_fn_49, tuf_fn_50, tuf_fn_51, tuf_fn_52, tuf_fn_53,
        tuf_fn_54, tuf_fn_55, tuf_fn_56,
};
_Static_assert(sizeof(tuf_fns) / sizeof(*tuf_fns) == UIFAC_CLAIMS, "a stand-in per claim");
static float tuf_level, tuf_resupply;
static uint64_t tuf_resupply_of;
static void tuf_level_fn(float v) {
    unsigned c = tuf_claim("SetPlayerGlobalLoadoutLevel");
    ++tuf_calls[c];
    tuf_level = v;
    memcpy(tuf_player + UIFAC_E_LOADOUT, &v, 4);
}
static void tuf_resupply_fn(uint64_t id, float v) {
    unsigned c = tuf_claim("SetDefensibleLoadoutLevel");
    ++tuf_calls[c];
    tuf_resupply_of = id;
    tuf_resupply = v;
    tuf_seen_faction[c] = tuf_now();
}
/* SetRelationBoostToFaction: the floats arrive in xmm3 and on the stack, the double on the stack. */
static void tuf_boost_fn(uint64_t id, const char *faction, const char *reason, float value, float decay,
                         double delay) {
    unsigned c = tuf_claim("SetRelationBoostToFaction");
    ++tuf_calls[c];
    tuf_seen_faction[c] = tuf_now();
    tuf_seen[c][0] = 0;
    tuf_cat(tuf_seen[c], sizeof(tuf_seen[c]), "%llx;'%s';'%s';f%.3f;f%.3f;d%.1f;", (unsigned long long)id,
            tuf_s(faction), tuf_s(reason), (double)value, (double)decay, delay);
}
/* SetDockingBayReservation: the double arrives in xmm1. */
static void tuf_hold_fn(uint64_t pad, double seconds) {
    const unsigned c = tuf_claim("SetDockingBayReservation");
    ++tuf_calls[c];
    snprintf(tuf_seen[c], sizeof(tuf_seen[c]), "%llx;h%.1f;", (unsigned long long)pad, seconds);
}
/* X4's readers of a rule: what they were asked for. */
static uint64_t tuf_read_into;
static int32_t tuf_read_id;
static uint64_t tuf_info_fn(uint64_t info, uint64_t id) {
    tuf_read_into = info;
    tuf_read_id = (int32_t)id;
    return 1;
}
static uint64_t tuf_counts_fn(uint64_t id) {
    tuf_read_id = (int32_t)id;
    return 7;
}
static uiguard_entry tuf_table[TUF_ENTRIES];
static unsigned tuf_rva(unsigned i) {
    return 0x1000u + 0x40u * i;
}
static void tuf_table_build(void) {
    static const unsigned char pro[5] = {0x48, 0x89, 0x5c, 0x24, 0x08};
    for (unsigned i = 0; i < TUF_ENTRIES; i++) {
        unsigned char *p = tuf_region + tuf_rva(i);
        memcpy(p, pro, 5);
        void *target = i == UIFAC_CLAIMS + 1                     ? (void *)tuf_info_fn
                       : i == UIFAC_CLAIMS + 2                   ? (void *)tuf_counts_fn
                       : i == UIFAC_CLAIMS                       ? (void *)tuf_fn_0
                       : !strcmp(uifac_claims[i].spec, "IFsffd") ? (void *)tuf_boost_fn
                       : !strcmp(uifac_claims[i].spec, "Ih")     ? (void *)tuf_hold_fn
                       : uifac_claims[i].spec[0] == 'f'          ? (void *)tuf_level_fn
                       : uifac_claims[i].spec[1] == 'f'          ? (void *)tuf_resupply_fn
                                                                 : (void *)tuf_fns[i];
        p[5] = 0x48;
        p[6] = 0xb8;
        memcpy(p + 7, &target, 8);
        p[15] = 0xff;
        p[16] = 0xe0;
        uiguard_entry *e = &tuf_table[i];
        memset(e, 0, sizeof(*e));
        e->name = i < UIFAC_CLAIMS        ? uifac_claims[i].name
                  : i == UIFAC_CLAIMS     ? "Unclaimed"
                  : i == UIFAC_CLAIMS + 1 ? "GetBlacklistInfo2"
                                          : "GetBlacklistInfoCounts";
        e->rva = tuf_rva(i);
        e->kind = UIGUARD_FFI;
        e->group = i > UIFAC_CLAIMS ? UIGUARD_G_READS : UIGUARD_G_FACTION;
        e->checkonly = -1;
        if (i < UIFAC_CLAIMS && uifac_claims[i].spec[0] == 'H') {
            e->ret = UIGUARD_RET_STRUCT;
            e->size = 40;
            e->strings = 3;
        }
        e->prefix = 5;
        memcpy(e->bytes, pro, 5);
        e->pin = 5;
        e->sha = "-";
    }
}
static void *tuf_entry(const char *name) {
    return tuf_region + tuf_rva(tuf_claim(name));
}
typedef uint64_t (*tuf_ptr_fn)(const void *);
typedef void (*tuf_rule_fn)(int32_t);
typedef void (*tuf_bdefault_fn)(int32_t, const char *, const char *, unsigned char);
typedef void (*tuf_ctl_fn)(uint64_t, int32_t, const char *, unsigned char);
typedef void (*tuf_str2_fn)(const char *, const char *);
typedef void (*tuf_strb_fn)(const char *, unsigned char);
typedef void (*tuf_bool_fn)(unsigned char);
typedef void (*tuf_float_fn)(float);
typedef void (*tuf_resupply_t)(uint64_t, float);
typedef unsigned char (*tuf_response_fn)(const char *, unsigned char, const char *, const char *,
                                         const char *);
typedef void (*tuf_supply_fn)(uint64_t, const uifac_supply *, uint32_t);
typedef void (*tuf_group_role_fn)(uint64_t, int, const char *);
typedef void (*tuf_group_flag_fn)(uint64_t, int, unsigned char);
typedef void (*tuf_named_fn)(uint64_t, const char *);
typedef void (*tuf_weapons_t)(uint64_t, size_t, unsigned char, const uifac_weapon *, uint32_t);
typedef void (*tuf_hold_t)(uint64_t, double);
typedef void *(*tuf_formation_t)(void *, uint64_t, const char *);
typedef void (*tuf_war_t)(const char *, const char *, float);
typedef void (*tuf_boost_t)(uint64_t, const char *, const char *, float, float, double);
/* The wire this client queued, in order; then the queue is empty. */
typedef struct {
    unsigned op, length;
    unsigned char data[UIREP_EVENT_MAX];
} tuf_event;
static tuf_event tuf_wire[UIREP_QUEUE];
static unsigned tuf_wire_count;
static void tuf_take_queue(void) {
    tuf_wire_count = 0;
    while (uirep_queue_count) {
        const uirep_event *e = &uirep_queue[uirep_queue_head % UIREP_QUEUE];
        tuf_wire[tuf_wire_count].op = e->op;
        tuf_wire[tuf_wire_count].length = e->length;
        memcpy(tuf_wire[tuf_wire_count].data, e->data, e->length);
        ++tuf_wire_count;
        uirep_queue_head = (uirep_queue_head + 1) % UIREP_QUEUE;
        --uirep_queue_count;
    }
}
/* One client applies the wire as slot `slot` (self: the slot faction's ID the Lua half reads; refuse: every record's Lua
 * verdict): the rows, -2/-1 when a part stopped or dropped, -3 when a run stopped. */
static char tuf_rows[4096];
static int tuf_apply(unsigned slot, const char *self, const char *refuse) {
    tuf_rows[0] = 0;
    int result = 1;
    InterlockedExchange(&uirep_replaying, 1);
    uirep_ui_depth = 0;
    for (unsigned i = 0; i < tuf_wire_count && result > 0; i++) {
        if (tuf_wire[i].op != UIFAC_OP_PART) {
            continue;
        }
        const char *why = NULL;
        int r = uifac_part(slot, tuf_wire[i].data, tuf_wire[i].length, &why);
        if (r < 0) {
            tuf_cat(tuf_rows, sizeof(tuf_rows), "part:%s|", why);
            result = r;
            break;
        }
        if (!r) {
            continue;
        }
        const char *name = NULL;
        uint64_t subject = 0;
        int s = uifac_ready_subject(slot, &name, &subject);
        if (s < 0) {
            tuf_cat(tuf_rows, sizeof(tuf_rows), "subject_mismatch|");
            result = -3;
            break;
        }
        char what[160];
        int ran = uifac_run(slot, self, refuse, what, sizeof(what));
        if (ran < 0) {
            tuf_cat(tuf_rows, sizeof(tuf_rows), "stop:%s|", what);
            result = -3;
            break;
        }
        tuf_cat(tuf_rows, sizeof(tuf_rows), "%s|", what);
    }
    InterlockedExchange(&uirep_replaying, 0);
    return result;
}
/* A page asks X4's readers for the rule of `token`: X4's own number `real` goes in, and what is no number of ours
 * as it is. */
static void tuf_reads(int32_t token, int32_t real, unsigned mapped) {
    void *const at[2] = {tuf_region + tuf_rva(UIFAC_CLAIMS + 1), tuf_region + tuf_rva(UIFAC_CLAIMS + 2)};
    uint64_t (*info)(uint64_t, uint64_t) = (uint64_t(*)(uint64_t, uint64_t))at[0];
    uint64_t (*counts)(uint64_t) = (uint64_t(*)(uint64_t))at[1];
    const uint64_t into = 5000;
    const uint32_t unknown = (uint32_t)token | UINT16_MAX;
    char row[1024], want[24];
    uirep_ui_depth = 1;
    assert(info(into, (uint32_t)token) == 1 && tuf_read_id == real && tuf_read_into == into);
    assert(counts((uint32_t)token) == 7 && tuf_read_id == real);
    assert(counts(41) == 7 && tuf_read_id == 41);
    assert(info(into, unknown) == 1 && tuf_read_id == (int32_t)unknown); /* not known yet */
    uirep_ui_depth = 0;
    assert(info(into, (uint32_t)token) == 1 && tuf_read_id == token); /* no page asks */
    snprintf(want, sizeof(want), " reads=%u", mapped);
    assert(uifac_status(row, sizeof(row)) && strstr(row, want) && !uirep_queue_count);
}
/* Two numbers of the status row: records that named another company's rule, own calls sent. */
static int tuf_shares(unsigned friends, unsigned owners) {
    char row[1024], want[48];
    snprintf(want, sizeof(want), " friends=%u owners=%u", friends, owners);
    return uifac_status(row, sizeof(row)) && strstr(row, want);
}
static void tuf_reset_counts(void) {
    memset(tuf_calls, 0, sizeof(tuf_calls));
    memset(tuf_seen, 0, sizeof(tuf_seen));
    memset(tuf_seen_faction, 0, sizeof(tuf_seen_faction));
}
static void tuf_client_reset(void) {
    memset(uifac_rx_slot, 0, sizeof(uifac_rx_slot));
    memset(uifac_map, 0, sizeof(uifac_map));
    uifac_map_count = uifac_map_next = 0;
    uifac_hash = 0;
}
static int test_uf_other_claim(unsigned index, const uint64_t *frame, uint64_t *ret) {
    (void)index;
    (void)frame;
    (void)ret;
    return 0;
}
static void test_ui_faction(void) {
    unsigned char *saved_base = pnat_base, *saved_image = image;
    DWORD saved_ui = ui_thread;
    uint64_t saved_issued = stats.issued, saved_stop = pilot_stop, saved_start = pstk_capture_start;
    int saved_capturing = pstk_capturing, saved_armed = pnat_armed, saved_mode = pnat_mode,
        saved_slots = pslot_armed, saved_present = pres_armed;
    unsigned saved_capture_slot = pstk_capture_slot, saved_count = pilot_slot_count,
             saved_mask = pstk_slot_mask;
    uirep_fns saved_fn = uirep_fn;
    const uiguard_entry *saved_tab = uiguard_tab;
    unsigned saved_tab_count = uiguard_count;
    pilot_slot saved_pilot[2];
    memcpy(saved_pilot, pilot_slots, sizeof(saved_pilot));
    unsigned char *region =
            VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(region);
    tuf_region = region;
    pnat_base = image = region;
    ui_thread = GetCurrentThreadId();
    memset(region, 0xcc, 0x4000);
    test_uirep_reset();
    {
        void *map = tuf_map_marker;
        memcpy(region + UIREP_MAP, &map, 8);
    }
    uirep_fn = (uirep_fns){.find = tuf_find, .portable = tuf_portable};
    uitrade_owner_fn = tuf_owner;
    uitrade_scope_open = 0;
    /* The world: slot 1's ship 0x7001 and station 0x7004 the player's; slot 2's ship 0x7002, station 0x7003 and its module 0x7005
     * x4lan_player2's (factions mode); g_PlayerFaction the player faction; X4's player with its settings. */
    tuf_own(0x7001, 0);
    tuf_own(0x7002, 1);
    tuf_own(0x7003, 1);
    tuf_own(0x7004, 0);
    tuf_own(0x7005, 1);
    tuf_set_now(tuf_fac[0]);
    memset(pilot_slots, 0, sizeof(saved_pilot));
    pilot_slots[0].runtime = 0x7001;
    pilot_slots[1].runtime = 0x7002;
    {
        unsigned char *game = tuf_game, *player = tuf_player;
        memcpy(region + UIFAC_GAME, &game, 8);
        memcpy(tuf_game + UIFAC_GAME_PLAYER, &player, 8);
    }
    memset(tuf_player, 0, sizeof(tuf_player));
    tuf_player[UIFAC_E_SHIPS_WAIT] = 1;
    tuf_player[UIFAC_E_TAXI_WAITS] = 1;
    tuf_player[UIFAC_E_LOOP_RESERVE] = 1;
    tuf_reset_managers(40);
    tuf_table_build();
    uiguard_tab = tuf_table;
    uiguard_count = TUF_ENTRIES;
    uiguard_region = NULL;
    uiguard_installed = 0;
    uiguard_armed = 0;
    memset(uiguard_on, 0, sizeof(uiguard_on));
    uiguard_unclaim(NULL);
    uifac_armed = 0;
    pnat_armed = 1;
    pnat_mode = PNAT_MODE_STOCK;
    pstk_capturing = 1;
    pilot_slot_count = 2;
    pstk_slot_mask = 3;
    pslot_armed = 1;
    pres_armed = 1;
    pstk_capture_start = 1;
    stats.issued = 10;
    pilot_stop = 100000;
    pstk_capture_slot = 2;
    rid_probe_frame = 0;
    pres_open = 0;
    render_rng_in_slot = 0;
    uirep_dispatch_depth = 0;
    /* Arming: what it needs, a claim the table lacks, another family's entry, an entry an armed family covers. */
    assert(uirep_arm_using(UIREP_FAMILY_TRAVEL));
    assert(!uifac_arm_using() && !strcmp(uifac_arm_why, "needs_family"));
    uirep_armed = 0;
    assert(uirep_arm_using(UIREP_FAMILY_FACTION | UIREP_FAMILY_TRAVEL) &&
           (UIREP_FAMILIES & UIREP_FAMILY_FACTION));
    assert(!uifac_ready() && !strcmp(uifac_why, "ui_faction_not_armed"));
    assert(!uifac_arm_using() && !strcmp(uifac_arm_why, "needs_ui_guard"));
    uiguard_groups = 0;
    assert(uiguard_arm_using(1u << UIGUARD_G_FLIGHT)); /* the guard's groups need not hold the entries */
    tuf_table[3].name = "NotSetPlayerBlacklistDefault";
    assert(!uifac_arm_using() && !strcmp(uifac_arm_why, "claim:SetPlayerBlacklistDefault"));
    tuf_table[3].name = uifac_claims[3].name;
    assert(uiguard_claim(5, test_uf_other_claim) && !uifac_arm_using() &&
           !strncmp(uifac_arm_why, "claim_taken:", 12));
    for (unsigned i = 0; i < UIGUARD_MAX; i++) {
        assert(uiguard_claim_by[i] != uifac_claim_decide);
    }
    uiguard_unclaim(test_uf_other_claim);
    tuf_table[7].covered = UIREP_FAMILY_TRAVEL;
    assert(!uifac_arm_using() && !strncmp(uifac_arm_why, "claim_covered:", 14));
    tuf_table[7].covered = 0;
    assert(uifac_arm_using() && uifac_armed && uifac_ready() &&
           uiguard_claim_by[uifac_guard_of[0]] == uifac_claim_decide);
    assert(uifac_arm_using()); /* a rerun answers 1 */
    /* The guard installs every claimed entry; the unclaimed one stays as it was. */
    assert(uiguard_install() && uiguard_intact());
    uiguard_live = 1;
    for (unsigned i = 0; i < UIFAC_CLAIMS; i++) {
        assert(uiguard_on[i] && region[tuf_rva(i)] == 0xe9);
    }
    assert(!uiguard_on[UIFAC_CLAIMS] && region[tuf_rva(UIFAC_CLAIMS)] == 0x48);
    assert(uiguard_on[UIFAC_CLAIMS + 1] && uiguard_on[UIFAC_CLAIMS + 2]);
    /* Outside a local phase X4's function runs at once, nothing is captured. */
    tuf_reset_counts();
    uirep_ui_depth = 0;
    ((tuf_str2_fn)tuf_entry("SetFactionDefaultWeaponMode"))("player", "attack");
    assert(tuf_calls[tuf_claim("SetFactionDefaultWeaponMode")] == 1 && !uirep_queue_count);
    /* ---- client 2 (slot 2), factions mode: the player information menu's blacklist confirm, a weapon mode, a ship's rule ---- */
    const char *macros[2] = {"cluster_01_sector001_macro", "cluster_02_sector001_macro"},
               *factions[3] = {"player", "argon", "x4lan_player2"};
    uifac_blacklist bl = {0, "sectortravel",          "Keep out", 1, 2, (const char **)macros, 1,
                          3, (const char **)factions, "enemy",    1};
    tuf_reset_counts();
    uirep_ui_depth = 1;
    int32_t token = (int32_t)((tuf_ptr_fn)tuf_entry("CreateBlacklist2"))(&bl);
    assert(uifac_is_token(token) && ((uint32_t)token >> 16 & 0xff) == 2 && !tuf_calls[0] &&
           uirep_queue_count == 1 && uifac_captured == 1);
    /* Player 1's PC answers for all: what this page makes goes nowhere, and has the number it has there. */
    {
        const unsigned own = uifac_token_seq, taken = uirep_mute(1, 3), creates = uirep_mute_creates();
        uint32_t theirs[4];
        for (unsigned i = 0; i < 4; i++) {
            if (i == 2) {
                uirep_mute(1, 0); /* that answer has not run yet: the next numbers there */
            }
            theirs[i] = (uint32_t)((tuf_ptr_fn)tuf_entry("CreateBlacklist2"))(&bl);
        }
        assert(uirep_mute(0, 0) == taken + 4u && uirep_mute_creates() == creates + 4u);
        const uint32_t first = UIFAC_TOKEN | (1u << 16) | 1u;
        assert(theirs[0] == first + 2u && theirs[1] == first + 3u);
        assert(theirs[2] == first && theirs[3] == first + 1u);
        assert(uifac_token_seq == own && uirep_queue_count == 1 && !tuf_calls[0]);
        uifac_captured = 1;
    }
    ((tuf_bdefault_fn)tuf_entry("SetPlayerBlacklistDefault"))(token, "sectortravel", "civilian", 1);
    ((tuf_str2_fn)tuf_entry("SetFactionDefaultWeaponMode"))("player", "attack");
    const uint64_t wing = 0x7002; /* slot 2's ship */
    ((tuf_ctl_fn)tuf_entry("SetControllableBlacklist"))(wing, token, "sectortravel", 1);
    assert(uirep_queue_count == 4 && !tuf_calls[tuf_claim("SetPlayerBlacklistDefault")]);
    /* The player entity's settings are refused for a slot of another faction: nothing queued, a row. */
    ((tuf_bool_fn)tuf_entry("SetPlayerShipsWaitForPlayer"))(0);
    assert(uirep_queue_count == 4 && !tuf_calls[tuf_claim("SetPlayerShipsWaitForPlayer")]);
    {
        char rows[256];
        assert(uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, ":SetPlayerShipsWaitForPlayer:player_entity"));
    }
    /* A trade rule with many factions: several parts; a float in xmm1; supply overrides; a component the map does not know. */
    static char names[200][24];
    static const char *many[200];
    for (unsigned i = 0; i < 200; i++) {
        snprintf(names[i], sizeof(names[i]), "faction_%03u", i);
        many[i] = names[i];
    }
    many[0] = "player";
    uifac_traderule tr = {0, "Long list", 200, (const char **)many, 1};
    /* One free event cannot fit the whole rule. Refuse before enqueueing even its first part. */
    {
        unsigned pending = uirep_queue_count;
        char rows[512];
        uirep_queue_count = UIREP_QUEUE - 1;
        ((tuf_ptr_fn)tuf_entry("CreateTradeRule"))(&tr);
        assert(uirep_queue_count == UIREP_QUEUE - 1);
        assert(uifac_refusals_text(rows, sizeof(rows)) && strstr(rows, "CreateTradeRule:queue_full"));
        uirep_queue_count = pending;
    }
    int32_t ttoken = (int32_t)((tuf_ptr_fn)tuf_entry("CreateTradeRule"))(&tr);
    assert(uifac_is_token(ttoken) && ttoken != token && uirep_queue_count >= 4 + 10);
    ((tuf_resupply_t)tuf_entry("SetDefensibleLoadoutLevel"))(0x7003, 0.375f);
    uifac_supply supply[2] = {{"ship_gen_s_fightingdrone_01_a_macro", 4}, {NULL, -1}};
    ((tuf_supply_fn)tuf_entry("UpdateSupplyOverrides"))(0x7003, supply, 2);
    /* a wing's group settings (an int between the commander and the value) and a fleet's name */
    ((tuf_group_role_fn)tuf_entry("SetSubordinateGroupAssignment"))(wing, 3, "attack");
    ((tuf_group_flag_fn)tuf_entry("SetSubordinateGroupDockAtCommander"))(wing, 3, 1);
    ((tuf_group_flag_fn)tuf_entry("SetSubordinateGroupAttackOnSight"))(wing, -1, 0);
    ((tuf_named_fn)tuf_entry("SetFleetName"))(wing, "Second Fleet");
    /* "Mark as hostile": another faction's object (slot 1's station), "player" is the slot's faction at the apply */
    ((tuf_boost_t)tuf_entry("SetRelationBoostToFaction"))(0x7004, "player", "markedashostile", -1.0f, 1.0f,
                                                          600.0);
    ((tuf_strb_fn)tuf_entry("SetNotificationTypeEnabled"))("npc_await_orders", 0);
    assert(!tuf_calls[tuf_claim("SetNotificationTypeEnabled")]);
    assert(!tuf_calls[tuf_claim("SetSubordinateGroupAssignment")] && !tuf_calls[tuf_claim("SetFleetName")] &&
           !tuf_calls[tuf_claim("SetRelationBoostToFaction")]);
    unsigned queued = uirep_queue_count;
    ((tuf_ctl_fn)tuf_entry("SetControllableBlacklist"))(0x7999, token, "sectortravel", 1);
    assert(uirep_queue_count == queued); /* unmapped */
    ((tuf_ptr_fn)tuf_entry("CreateBlacklist2"))(NULL);
    assert(uirep_queue_count == queued); /* unreadable */
    {
        char rows[512];
        assert(uifac_refusals_text(rows, sizeof(rows)) && strstr(rows, "SetControllableBlacklist:unmapped") &&
               strstr(rows, "CreateBlacklist2:memory"));
    }
    for (unsigned i = 0; i < UIFAC_CLAIMS; i++) {
        assert(!tuf_calls[i]);
    }
    uirep_ui_depth = 0;
    tuf_take_queue();
    /* The wire's section check: the parts with the family, refused without it. */
    {
        const char *why = NULL;
        assert(uirep_event_ok(2, UIFAC_OP_PART, tuf_wire[0].data, tuf_wire[0].length, &why));
        unsigned f = uirep_families;
        uirep_families = UIREP_FAMILY_TRAVEL;
        assert(!uirep_event_ok(2, UIFAC_OP_PART, tuf_wire[0].data, tuf_wire[0].length, &why) &&
               !strcmp(why, "ui_faction"));
        uirep_families = f;
        unsigned char bad[4] = {0, 3, 3, 0};
        assert(!uifac_event_ok(2, UIFAC_OP_PART, bad, 4, &why));
        assert(!strcmp(uirep_op_name(UIFAC_OP_PART), "faction_part"));
    }
    /* Two clients apply the same wire: the same calls, the same real IDs, in slot 2's faction scope; "player" is x4lan_player2. */
    char rows_a[4096];
    char frames[2][512];
    for (int client = 0; client < 2; client++) {
        tuf_reset_counts();
        tuf_client_reset();
        tuf_reset_managers(40);
        tuf_insert(UIFAC_K_BLACKLIST, tuf_fac[0]); /* the player's rule 41 */
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1);
        assert(tuf_calls[0] == 1 && tuf_seen_faction[0] == tuf_fac[1] && tuf_now() == tuf_fac[0]);
        assert(!strcmp(
                tuf_seen[0],
                "B0/sectortravel/Keep out/1/m:cluster_01_sector001_macro,m:cluster_02_sector001_macro,/1/f:x4lan_player2,f:argon,f:x4lan_player2,/enemy/1;"));
        assert(!strcmp(tuf_seen[tuf_claim("SetPlayerBlacklistDefault")],
                       "r42;'sectortravel';'civilian';b1;"));
        tuf_reads(token, 42, 2u * ((unsigned)client + 1u));
        assert(!strcmp(tuf_seen[tuf_claim("SetFactionDefaultWeaponMode")], "'x4lan_player2';'attack';"));
        assert(!strcmp(tuf_seen[tuf_claim("SetControllableBlacklist")], "7002;r42;'sectortravel';b1;"));
        assert(strstr(tuf_seen[tuf_claim("CreateTradeRule")], "T0/Long list/x4lan_player2,faction_001,") &&
               strstr(tuf_seen[tuf_claim("CreateTradeRule")], "faction_199,/1;"));
        assert(tuf_resupply_of == 0x7003 && tuf_resupply == 0.375f &&
               tuf_seen_faction[tuf_claim("SetDefensibleLoadoutLevel")] == tuf_fac[1]);
        assert(!strcmp(tuf_seen[tuf_claim("UpdateSupplyOverrides")],
                       "7003;O2:ship_gen_s_fightingdrone_01_a_macro=4,(null)=-1,;"));
        assert(!strcmp(tuf_seen[tuf_claim("SetSubordinateGroupAssignment")], "7002;i3;'attack';") &&
               tuf_calls[tuf_claim("SetSubordinateGroupAssignment")] == 1);
        assert(!strcmp(tuf_seen[tuf_claim("SetSubordinateGroupDockAtCommander")], "7002;i3;b1;"));
        assert(!strcmp(tuf_seen[tuf_claim("SetSubordinateGroupAttackOnSight")], "7002;i-1;b0;"));
        assert(!strcmp(tuf_seen[tuf_claim("SetFleetName")], "7002;'Second Fleet';") &&
               tuf_seen_faction[tuf_claim("SetFleetName")] == tuf_fac[1]);
        assert(strstr(
                tuf_rows,
                "|SetSubordinateGroupAssignment scope|SetSubordinateGroupDockAtCommander scope|SetSubordinateGroupAttackOnSight scope|SetFleetName scope|"
                "SetRelationBoostToFaction scope|SetNotificationTypeEnabled scope|"));
        assert(!strcmp(tuf_seen[tuf_claim("SetRelationBoostToFaction")],
                       "7004;'x4lan_player2';'markedashostile';f-1.000;f1.000;d600.0;") &&
               tuf_calls[tuf_claim("SetRelationBoostToFaction")] == 1 &&
               tuf_seen_faction[tuf_claim("SetRelationBoostToFaction")] == tuf_fac[1]);
        assert(strstr(
                tuf_rows,
                "CreateBlacklist2 scope=42|SetPlayerBlacklistDefault scope|SetFactionDefaultWeaponMode scope|SetControllableBlacklist scope|CreateTradeRule scope=41|"));
        assert(!strcmp(tuf_seen[tuf_claim("SetNotificationTypeEnabled")], "'npc_await_orders';b0;") &&
               tuf_calls[tuf_claim("SetNotificationTypeEnabled")] == 1);
        assert(uifac_frame_text(frames[client], sizeof(frames[client]), 1));
        assert(strstr(frames[client], "UIFAC_1:b42.2,f40.0,t41.1;1.0.0,1.0.1;w111.00000000;n-;h"));
        if (!client) {
            memcpy(rows_a, tuf_rows, sizeof(rows_a));
        } else {
            assert(!strcmp(rows_a, tuf_rows));
        }
    }
    assert(!strcmp(frames[0], frames[1]));
    /* ---- authority at the apply, the same on every client ---- */
    /* The pointer at each node names its enabled and explicitly set bytes. */
    {
        tuf_manager nm = {0};
        unsigned char nodes[3][UIFAC_NOTIFY_FLAGS + 8] = {0};
        unsigned char flags[3][2] = {{1, 0}, {0, 1}, {1, 1}};
        unsigned char *header = (unsigned char *)&nm + UIFAC_M_HEADER;
        for (unsigned i = 0; i < 3; i++) {
            unsigned char *parent = i ? nodes[i - 1] : header;
            unsigned char *right = i < 2 ? nodes[i + 1] : NULL;
            unsigned char *pair = flags[i];
            uint64_t key = 4096u * (i + 1);
            memcpy(nodes[i], &parent, 8);
            memcpy(nodes[i] + UIFAC_N_RIGHT, &right, 8);
            memcpy(nodes[i] + UIFAC_N_KEY, &key, 8);
            memcpy(nodes[i] + UIFAC_NOTIFY_FLAGS, &pair, 8);
        }
        nm.root = nm.leftmost = nodes[0];
        nm.size = 3;
        tuf_manager *pm = &nm;
        memcpy(region + UIFAC_NOTIFY, &pm, 8);
        char a[512], b[512];
        assert(uifac_frame_text(a, sizeof(a), 0) && strstr(a, ";n3.2.3ed126b9"));
        flags[1][0] = 1;
        assert(uifac_frame_text(b, sizeof(b), 0) && strstr(b, ";n3.3.") && strcmp(a, b));
        flags[1][0] = 0;
        assert(uifac_frame_text(b, sizeof(b), 0) && !strcmp(a, b));
        flags[1][1] = 0;
        assert(uifac_frame_text(b, sizeof(b), 0) && strstr(b, ";n3.2.") && strcmp(a, b));
        memset(nodes[2] + UIFAC_NOTIFY_FLAGS, 0, 8);
        assert(uifac_frame_text(b, sizeof(b), 0) && strstr(b, ";n?"));
        nm.size = 4;
        unsigned char *pair = flags[2];
        memcpy(nodes[2] + UIFAC_NOTIFY_FLAGS, &pair, 8);
        assert(uifac_frame_text(b, sizeof(b), 0) && strstr(b, ";n?"));
        memset(region + UIFAC_NOTIFY, 0, 8);
        assert(uifac_frame_text(b, sizeof(b), 0) && strstr(b, ";n-"));
    }
    { /* the player's rule 41 removed by slot 2 (factions): not_owner; the same by slot 1: runs */
        tuf_reset_counts();
        tuf_client_reset();
        uirep_ui_depth = 1;
        ((tuf_rule_fn)tuf_entry("RemoveBlacklist"))(41);
        ((tuf_rule_fn)tuf_entry("RemoveBlacklist"))(77); /* 77: no such rule */
        ((tuf_rule_fn)tuf_entry("RemoveBlacklist"))(
                (int32_t)(UIFAC_TOKEN | (2u << 16) | 0x777u)); /* a token nobody created */
        ((tuf_str2_fn)tuf_entry("SetFactionBuildMethod"))("argon", "default"); /* another faction */
        uirep_ui_depth = 0;
        tuf_take_queue();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !tuf_calls[tuf_claim("RemoveBlacklist")]);
        assert(strstr(
                tuf_rows,
                "RemoveBlacklist skipped=not_owner|RemoveBlacklist skipped=gone|RemoveBlacklist skipped=token|SetFactionBuildMethod skipped=not_owner|"));
        assert(tuf_apply(1, "player", NULL) == 1 && tuf_calls[tuf_claim("RemoveBlacklist")] == 1 &&
               !strstr(tuf_rows, "RemoveBlacklist=") && strstr(tuf_rows, "RemoveBlacklist|"));
        assert(strstr(tuf_rows,
                      "RemoveBlacklist skipped=token|")); /* slot 2's token is no rule of slot 1's either */
    }
    /* A mod that knows one player keeps one list for all, player 1's company's: slot 2's ship gets it, and
     * slot 2 brings it up to date in its owner's scope. It is no default of slot 2's company. */
    {
        const uint64_t ship = 0x7002, station = 0x7004;
        uifac_blacklist kept = {41, "sectortravel", "A mod's", 0, 0, NULL, 0, 0, NULL, NULL, 0};
        const tuf_ctl_fn give = (tuf_ctl_fn)tuf_entry("SetControllableBlacklist");
        const tuf_ptr_fn update = (tuf_ptr_fn)tuf_entry("UpdateBlacklist2");
        tuf_reset_counts();
        tuf_client_reset();
        tuf_reset_managers(40);
        tuf_insert(UIFAC_K_BLACKLIST, tuf_fac[0]);
        uirep_ui_depth = 1;
        give(ship, 41, "sectortravel", 1);
        update(&kept);
        ((tuf_bdefault_fn)tuf_entry("SetPlayerBlacklistDefault"))(41, "sectortravel", "civilian", 1);
        uirep_ui_depth = 0;
        tuf_take_queue();
        assert(tuf_shares(0, 0) && tuf_apply(2, "x4lan_player2", NULL) == 1 && tuf_shares(2, 0));
        assert(!strcmp(tuf_rows, "SetControllableBlacklist scope|UpdateBlacklist2|SetPlayerBlacklistDefault "
                                 "skipped=not_owner|"));
        assert(tuf_seen_faction[tuf_claim("SetControllableBlacklist")] == tuf_fac[1] &&
               tuf_seen_faction[tuf_claim("UpdateBlacklist2")] == tuf_fac[0] && tuf_now() == tuf_fac[0]);
        /* A script's word that is nobody's, answered by player 1's PC: the call about this player's ship goes
         * out from here, any other is player 1's PC's; of a word that is a player's own nothing does. */
        uirep_ui_depth = 1;
        const unsigned taken = uirep_mute(1, 0);
        uirep_owners_word = 1;
        give(ship, 41, "sectortravel", 1);
        assert(uirep_queue_count == 1 && uirep_answerer() == 1 && tuf_shares(2, 1));
        give(station, 41, "sectortravel", 1);
        update(&kept);
        uirep_owners_word = 0;
        give(ship, 41, "sectortravel", 1);
        assert(uirep_queue_count == 1 && tuf_shares(2, 1) && uirep_mute(0, 0) == taken + 4u);
        /* The answer makes a list, gives this player's ship one and makes another: each has its number. */
        uifac_blacklist fresh = {0, "sectortravel", "A mod's", 0, 0, NULL, 0, 0, NULL, NULL, 0};
        const tuf_ptr_fn create = (tuf_ptr_fn)tuf_entry("CreateBlacklist2");
        (void)uirep_mute(1, 7);
        uirep_owners_word = 1;
        const uint32_t made = (uint32_t)create(&fresh);
        give(ship, 41, "sectortravel", 1);
        assert(uirep_queue_count == 2 && tuf_shares(2, 2) && uirep_answerer() == 1);
        assert(made == (UIFAC_TOKEN | (1u << 16) | 7u) && (uint32_t)create(&fresh) == made + 1u);
        uirep_owners_word = 0;
        (void)uirep_mute(0, 0);
        /* One company: player 1's PC says it all. */
        tuf_own(ship, 0);
        (void)uirep_mute(1, 0);
        uirep_owners_word = 1;
        give(ship, 41, "sectortravel", 1);
        uirep_owners_word = 0;
        (void)uirep_mute(0, 0);
        assert(uirep_queue_count == 2 && tuf_shares(2, 2));
        tuf_own(ship, 1);
        uirep_ui_depth = 0;
        tuf_take_queue();
    }
    /* Lost ships: the switch of a fleet's leader, and the calls about a ship that waits to be built again. X4's map of
     * the fleets holds the player's with one such ship, then slot 2's with two. */
    {
        enum { THEIRS = 0x40007, OURS = 0x80009, ITS = 0x4000b, NOBODYS = 0x40099 };
        const uint64_t ship = 0x7002, unknown = 0x7999;
        uint64_t units[2][2] = {{THEIRS, 0}, {OURS, ITS}};
        unsigned char head[UIFAC_FLEET_UNITS_END + 8] = {0}, nodes[2][sizeof(head)] = {{0}};
        for (unsigned i = 0; i < 2; i++) {
            const void *link[] = {i ? nodes[0] : head, NULL, i ? NULL : nodes[1]};
            const void *fleet[] = {tuf_fac[i], units[i], units[i] + 1 + i};
            memcpy(nodes[i], link, sizeof(link));
            memcpy(nodes[i] + UIFAC_FLEET_COMPANY, fleet, sizeof(fleet));
        }
        unsigned char *first = nodes[0], *map = head;
        memcpy(head + UIFAC_N_LEFT, &first, 8);
        memcpy(head + UIFAC_N_KEY, &first, 8);
        const uifac_call_fn lead = (uifac_call_fn)tuf_entry("SetFleetUnitCommander"),
                            add = (uifac_call_fn)tuf_entry("AddFleetUnitSubordinate"),
                            end = (uifac_call_fn)tuf_entry("RemoveFleetUnit");
        tuf_reset_counts();
        tuf_client_reset();
        uirep_ui_depth = 1;
        end(THEIRS, 0, 0, 0, 0, 0); /* no fleet at all */
        assert(!uirep_queue_count);
        memcpy(region + UIFAC_FLEETS, &map, 8);
        ((uifac_call_fn)tuf_entry("SetFleetManagement"))(ship, 1, 0, 0, 0, 0);
        lead(OURS, ship, 0, 3, 0, 0);
        lead(OURS, 0, ITS, 4, 0, 0);
        add(ITS, 0, OURS, 5, 0, 0);
        ((tuf_group_role_fn)tuf_entry("SetFleetUnitSubordinateGroupAssignment"))(ITS, 5, "attack");
        ((uifac_call_fn)tuf_entry("ReassignControllableToFleetUnit"))(ship, ITS, 2, 0, 0, 0);
        end(THEIRS, 0, 0, 0, 0, 0);
        assert(uirep_queue_count == 7);
        char rows[512];
        (void)uifac_refusals_text(rows, sizeof(rows));
        end(0, 0, 0, 0, 0, 0);
        end(NOBODYS, 0, 0, 0, 0, 0);
        lead(NOBODYS, ship, 0, 1, 0, 0);
        lead(OURS, ship, NOBODYS, 1, 0, 0);
        lead(OURS, unknown, 0, 1, 0, 0);
        assert(uirep_queue_count == 7 && uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "RemoveFleetUnit:unmapped") && strstr(rows, "SetFleetUnitCommander:unmapped"));
        for (unsigned i = 0; i < UIFAC_CLAIMS; i++) {
            assert(!tuf_calls[i]);
        }
        uirep_ui_depth = 0;
        tuf_take_queue();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1);
        assert(!strcmp(tuf_rows, "SetFleetManagement scope|SetFleetUnitCommander scope|SetFleetUnitCommander scope|"
                                 "AddFleetUnitSubordinate scope|SetFleetUnitSubordinateGroupAssignment scope|"
                                 "ReassignControllableToFleetUnit scope|RemoveFleetUnit skipped=not_owner|"));
        assert(!strcmp(tuf_seen[tuf_claim("SetFleetManagement")], "7002;b1;") &&
               tuf_seen_faction[tuf_claim("SetFleetManagement")] == tuf_fac[1]);
        assert(tuf_calls[tuf_claim("SetFleetUnitCommander")] == 2 &&
               !strcmp(tuf_seen[tuf_claim("SetFleetUnitCommander")], "u80009;0;u4000b;i4;"));
        assert(!strcmp(tuf_seen[tuf_claim("AddFleetUnitSubordinate")], "u4000b;0;u80009;i5;"));
        assert(!strcmp(tuf_seen[tuf_claim("SetFleetUnitSubordinateGroupAssignment")],
                       "u4000b;i5;'attack';"));
        assert(!strcmp(tuf_seen[tuf_claim("ReassignControllableToFleetUnit")], "7002;u4000b;i2;"));
        /* The Lua half is asked about the commander when there is one. */
        for (unsigned i = 1; i <= 2; i++) {
            const char *why = NULL, *name = NULL;
            uint64_t subject = 0;
            tuf_client_reset();
            assert(uifac_part(2, tuf_wire[i].data, tuf_wire[i].length, &why) == 1);
            assert(uifac_ready_subject(2, &name, &subject) == (i == 1) && subject == (i == 1 ? ship : 0));
        }
        /* Slot 1 may not touch slot 2's. One of them was built before the call ran: gone, the same everywhere. */
        tuf_client_reset();
        assert(tuf_apply(1, "player", NULL) == 1 &&
               strstr(tuf_rows, "|SetFleetUnitCommander skipped=not_owner|") && strstr(tuf_rows, "|RemoveFleetUnit|"));
        const uint64_t *shorter = units[1] + 1;
        memcpy(nodes[1] + UIFAC_FLEET_UNITS_END, &shorter, 8);
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1);
        assert(strstr(tuf_rows, "|SetFleetUnitCommander scope|SetFleetUnitCommander skipped=gone|"
                                "AddFleetUnitSubordinate skipped=gone|") &&
               strstr(tuf_rows, "|ReassignControllableToFleetUnit skipped=gone|"));
        /* No number where one must stand, and a byte that is neither none nor one: malformed. */
        const tuf_event keep = tuf_wire[0];
        tuf_wire[0] = tuf_wire[6];
        memset(tuf_wire[0].data + UIFAC_PART_HEAD + 1, 0, 8);
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == -2 && !strcmp(tuf_rows, "part:ui_faction_record|"));
        tuf_wire[0] = tuf_wire[1];
        tuf_wire[0].data[UIFAC_PART_HEAD + 1 + 8] = 2;
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == -2 && !strcmp(tuf_rows, "part:ui_faction_record|"));
        tuf_wire[0] = keep;
        memset(region + UIFAC_FLEETS, 0, 8);
    }
    /* Position defence: the place a wing's group holds, in a sector that is nobody's or in none, and its ships'
     * way back. */
    {
        const uint64_t ship = 0x7002, sector = 0x7004, unknown = 0x7999;
        const float place[UIFAC_PLACE] = {1500, -2, 3, 0, 0.25f, -1};
        const uifac_call_fn hold = (uifac_call_fn)tuf_entry("SetSubordinateGroupProtectedLocation"),
                            back = (uifac_call_fn)tuf_entry("ReleaseDetachedSubordinateGroup");
        const char *const seen = tuf_seen[tuf_claim("SetSubordinateGroupProtectedLocation")];
        char rows[512];
        tuf_reset_counts();
        tuf_client_reset();
        (void)uifac_refusals_text(rows, sizeof(rows));
        uirep_ui_depth = 1;
        hold(ship, 3, sector, (uint64_t)(uintptr_t)place, 0, 0);
        hold(ship, 4, 0, (uint64_t)(uintptr_t)place, 0, 0);
        back(ship, 4, 0, 0, 0, 0);
        assert(uirep_queue_count == 3);
        hold(ship, 3, unknown, (uint64_t)(uintptr_t)place, 0, 0);
        hold(ship, 3, sector, 0, 0, 0);
        uirep_ui_depth = 0;
        assert(uirep_queue_count == 3 && uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "SetSubordinateGroupProtectedLocation:unmapped") &&
               strstr(rows, "SetSubordinateGroupProtectedLocation:memory"));
        tuf_take_queue();
        tuf_wire_count = 1;
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
               !strcmp(tuf_rows, "SetSubordinateGroupProtectedLocation scope|") &&
               !strcmp(seen, "7002;i3;7004;P1500/-2/3/0/0.25/-1;"));
        tuf_wire_count = 3;
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !strcmp(seen, "7002;i4;0;P1500/-2/3/0/0.25/-1;") &&
               !strcmp(tuf_seen[tuf_claim("ReleaseDetachedSubordinateGroup")], "7002;i4;"));
        /* The sector is not there: skipped, the same everywhere. Its reference is behind the ship's, the group and
         * the byte that says there is one. */
        tuf_wire_count = 1;
        tuf_wire[0].data[UIFAC_PART_HEAD + 1 + UIREP_REF + 4 + 1 + 3] ^= 0x80;
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
               !strcmp(tuf_rows, "SetSubordinateGroupProtectedLocation skipped=gone|"));
    }
    /* A fleet's logo: by its leader; none is an empty file, no file at all is refused. */
    {
        const uint64_t ship = 0x7002;
        const uifac_call_fn paint = (uifac_call_fn)tuf_entry("SetFleetLogo");
        const char *const seen = tuf_seen[tuf_claim("SetFleetLogo")];
        const uifac_logo wolf = {.file = "wolf.dds", .icon = "logo_wolf", .ispersonal = 0},
                         own = {.file = "my own.dds", .icon = "logo_own", .ispersonal = 1},
                         none = {.file = "", .icon = "", .ispersonal = 0},
                         bad = {.file = NULL, .icon = "", .ispersonal = 0};
        char rows[512];
        tuf_reset_counts();
        tuf_client_reset();
        (void)uifac_refusals_text(rows, sizeof(rows));
        uirep_ui_depth = 1;
        paint(ship, (uint64_t)(uintptr_t)&wolf, 0, 0, 0, 0);
        paint(ship, (uint64_t)(uintptr_t)&own, 0, 0, 0, 0);
        paint(ship, (uint64_t)(uintptr_t)&none, 0, 0, 0, 0);
        const unsigned parts = uirep_queue_count;
        paint(ship, (uint64_t)(uintptr_t)&bad, 0, 0, 0, 0);
        uirep_ui_depth = 0;
        assert(parts && uirep_queue_count == parts && uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "SetFleetLogo:"));
        tuf_take_queue();
        assert(tuf_apply(1, "player", NULL) == 1 && !strcmp(tuf_rows, "SetFleetLogo|SetFleetLogo|SetFleetLogo|") &&
               !strcmp(seen, "7002;L//0;"));
        for (unsigned i = 0; i < tuf_wire_count; i++) { /* the last record gone: the player's own file */
            if (tuf_wire[i].data[0] == tuf_wire[tuf_wire_count - 1].data[0]) {
                tuf_wire_count = i;
            }
        }
        tuf_client_reset();
        assert(tuf_apply(1, "player", NULL) == 1 && !strcmp(tuf_rows, "SetFleetLogo|SetFleetLogo|") &&
               !strcmp(seen, "7002;Lmy own.dds/logo_own/1;"));
    }
    /* "Declare war": X4's own step against a faction of X4, else refused at the click. The Lua half makes the call. */
    {
        const unsigned claim = tuf_claim("SetFactionRelationToPlayerFaction");
        const tuf_war_t war = (tuf_war_t)tuf_entry("SetFactionRelationToPlayerFaction");
        char rows[1024];
        tuf_reset_counts();
        tuf_client_reset();
        (void)uifac_refusals_text(rows, sizeof(rows));
        uirep_ui_depth = 1;
        war("argon", "wardeclaration", -0.32f);
        assert(uirep_queue_count == 1);
        war("argon", "wardeclaration", -0.33f);
        war("argon", "wardeclaration", 1.0f);
        war("argon", "wardeclarations", -0.32f);
        war("argon", NULL, -0.32f);
        assert(uifac_refusals_text(rows, sizeof(rows)));
        const char *at = rows;
        for (unsigned i = 0; i < 4; i++) {
            at = strstr(at, "SetFactionRelationToPlayerFaction:no_war");
            assert(at++);
        }
        war("player", "wardeclaration", -0.32f);
        war("x4lan_player2", "wardeclaration", -0.32f);
        war("x4lan_player8", "wardeclaration", -0.32f);
        assert(uifac_refusals_text(rows, sizeof(rows)));
        at = rows;
        for (unsigned i = 0; i < 3; i++) {
            at = strstr(at, "SetFactionRelationToPlayerFaction:company");
            assert(at++);
        }
        war(NULL, "wardeclaration", -0.32f);
        uirep_ui_depth = 0;
        assert(uirep_queue_count == 1 && uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "SetFactionRelationToPlayerFaction:string"));
        tuf_take_queue();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !tuf_calls[claim] && !uitrade_scope_open &&
               !strcmp(tuf_rows, "SetFactionRelationToPlayerFaction says=argon|"));
    }
    /* The weapons for an order or by default: the list whole, the order at the place it has when the call runs. */
    {
        const uint64_t ship = 0x7002;
        const char *const seen = tuf_seen[tuf_claim("SetAllowedWeaponSystems")];
        const tuf_weapons_t allow = (tuf_weapons_t)tuf_entry("SetAllowedWeaponSystems");
        const uifac_weapon list[] = {{.id = "missile", .active = 1},
                                     {.id = "torpedo", .active = 0},
                                     {.id = "beam", .active = 1}},
                           bad[] = {{.id = "missile", .active = 1}, {.id = NULL, .active = 1}};
        char rows[512];
        tuf_reset_counts();
        tuf_client_reset();
        (void)uifac_refusals_text(rows, sizeof(rows));
        uirep_ui_depth = 1;
        allow(ship, 2, 0, list, 3);
        assert(uirep_queue_count == 1);
        allow(ship, 2, 0, bad, 2);
        allow(ship, (size_t)1 << 32, 0, list, 3);
        uirep_ui_depth = 0;
        assert(uirep_queue_count == 1 && uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "SetAllowedWeaponSystems:string") && strstr(rows, "SetAllowedWeaponSystems:index"));
        tuf_take_queue();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !strcmp(tuf_rows, "SetAllowedWeaponSystems scope|") &&
               !strcmp(seen, "7002;q2;b0;W3:missile+torpedo-beam+;"));
        uirep_ui_depth = 1;
        allow(ship, 0, 1, list, 1);
        allow(ship, 0, 1, NULL, 0);
        uirep_ui_depth = 0;
        tuf_take_queue();
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !strcmp(seen, "7002;q0;b1;W0:;"));
        tuf_wire_count = 1;
        tuf_client_reset();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !strcmp(seen, "7002;q0;b1;W1:missile+;"));
    }
    /* A pad asked for every 4 s while a page is open: one word, and another when that one is running out; the pad
     * may be anybody's. */
    {
        const uint64_t pad = 0x7004, other = 0x7005, was = stats.issued;
        const char *const seen = tuf_seen[tuf_claim("SetDockingBayReservation")];
        const tuf_hold_t hold = (tuf_hold_t)tuf_entry("SetDockingBayReservation");
        const uifac_call_fn back = (uifac_call_fn)tuf_entry("RemoveDockingBayReservation");
        char rows[512];
        tuf_reset_counts();
        tuf_client_reset();
        (void)uifac_refusals_text(rows, sizeof(rows));
        uirep_ui_depth = 1;
        for (unsigned step = 0; step < 500; step += 120) {
            stats.issued = was + step;
            hold(pad, 5.0);
        }
        assert(uirep_queue_count == 1 && !uifac_refusals_text(rows, sizeof(rows)));
        stats.issued = was + 600;
        hold(pad, 5.0);
        assert(uirep_queue_count == 2);
        hold(other, 5.0);
        assert(uirep_queue_count == 3);
        hold(other, 5.0);
        back(other, 0, 0, 0, 0, 0);
        assert(uirep_queue_count == 4);
        hold(other, 5.0); /* given back: a new word */
        assert(uirep_queue_count == 5);
        hold(pad, 0.0);
        hold(pad, 1e9);
        uirep_ui_depth = 0;
        assert(uirep_queue_count == 5 && uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "SetDockingBayReservation:duration"));
        tuf_take_queue();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
               !strcmp(tuf_rows, "SetDockingBayReservation scope|SetDockingBayReservation scope|"
                                 "SetDockingBayReservation scope|RemoveDockingBayReservation scope|"
                                 "SetDockingBayReservation scope|") &&
               !strcmp(seen, "7005;h40.0;") &&
               !strcmp(tuf_seen[tuf_claim("RemoveDockingBayReservation")], "7005;"));
        stats.issued = was;
    }
    /* A wing's formation: the page gets an empty struct, captured or refused; the Lua half makes the call. */
    {
        const tuf_formation_t shape = (tuf_formation_t)tuf_entry("SetFormationShape");
        struct {
            const char *shape, *name;
            uint32_t skill;
            float radius;
            unsigned char roll[8];
            size_t line;
        } info;
        char rows[512];
        _Static_assert(sizeof(info) == 40, "UIFormationInfo");
        tuf_reset_counts();
        tuf_client_reset();
        (void)uifac_refusals_text(rows, sizeof(rows));
        uirep_ui_depth = 1;
        for (unsigned turn = 0; turn < 2; turn++) {
            memset(&info, 0xcc, sizeof(info));
            assert(shape(&info, 0x7002, turn ? NULL : "delta") == &info);
            assert(info.shape && !info.shape[0] && info.name && !info.name[0] && !info.skill && !info.line);
            assert(uirep_queue_count == 1);
        }
        uirep_ui_depth = 0;
        assert(uifac_refusals_text(rows, sizeof(rows)) && strstr(rows, "SetFormationShape:string"));
        tuf_take_queue();
        assert(tuf_apply(2, "x4lan_player2", NULL) == 1 && !tuf_calls[tuf_claim("SetFormationShape")] &&
               !strcmp(tuf_rows, "SetFormationShape says=delta|"));
    }
    /* A create X4 answers with 0: what names its token is skipped (depends), the same everywhere. */
    tuf_reset_counts();
    tuf_client_reset();
    uirep_ui_depth = 1;
    {
        uifac_fightrule fr = {0, "Defend", 0, NULL};
        int32_t ft = (int32_t)((tuf_ptr_fn)tuf_entry("CreateFightRule"))(&fr);
        ((tuf_ctl_fn)tuf_entry("SetControllableFightRule"))(0x7002, ft, "attack", 1);
        ((tuf_ctl_fn)tuf_entry("SetControllableFightRule"))(0x7002, -1, "attack", 0);
    }
    uirep_ui_depth = 0;
    tuf_take_queue();
    tuf_create_answer = 0;
    assert(tuf_apply(2, "x4lan_player2", NULL) == 1);
    tuf_create_answer = -2;
    assert(strstr(
            tuf_rows,
            "CreateFightRule scope=0|SetControllableFightRule skipped=depends|SetControllableFightRule scope|"));
    assert(!strcmp(tuf_seen[tuf_claim("SetControllableFightRule")], "7002;r-1;'attack';b0;"));
    /* An update and a removal naming the token of a create made in an earlier click: the real ID, the slot's faction's rule. */
    tuf_reset_counts();
    tuf_client_reset();
    uirep_ui_depth = 1;
    {
        uifac_blacklist b2 = {0, "sectoractivity", "Two", 0, 0, NULL, 0, 0, NULL, NULL, 0};
        int32_t t2 = (int32_t)((tuf_ptr_fn)tuf_entry("CreateBlacklist2"))(&b2);
        b2.id = (uint32_t)t2;
        b2.name = "Two renamed";
        ((tuf_ptr_fn)tuf_entry("UpdateBlacklist2"))(&b2);
        ((tuf_rule_fn)tuf_entry("RemoveBlacklist"))(t2);
    }
    uirep_ui_depth = 0;
    tuf_take_queue();
    tuf_reset_managers(40);
    assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
           strstr(tuf_rows, "CreateBlacklist2 scope=41|UpdateBlacklist2 scope|RemoveBlacklist scope|"));
    assert(!strcmp(tuf_seen[tuf_claim("UpdateBlacklist2")],
                   "B41/sectoractivity/Two renamed/0//0//(null)/0;") &&
           !strcmp(tuf_seen[tuf_claim("RemoveBlacklist")], "r41;"));
    /* The Lua half's verdict, a subject gone, a subject whose identity differs, the two faction readings that differ. */
    tuf_reset_counts();
    tuf_client_reset();
    uirep_ui_depth = 1;
    ((tuf_ctl_fn)tuf_entry("SetControllableBlacklist"))(0x7004, -1, "sectortravel", 0);
    uirep_ui_depth = 0;
    tuf_take_queue();
    assert(tuf_apply(2, "x4lan_player2", "not_owner") == 1 &&
           strstr(tuf_rows, "SetControllableBlacklist skipped=not_owner|") &&
           !tuf_calls[tuf_claim("SetControllableBlacklist")]);
    tuf_client_reset();
    assert(tuf_apply(2, "", NULL) == 1 && strstr(tuf_rows, "skipped=no_faction"));
    tuf_client_reset();
    assert(tuf_apply(2, "player", NULL) == -3 && strstr(tuf_rows, "stop:ui_faction_view"));
    tuf_client_reset();
    tuf_salt = 1; /* another object has the subject's ID here: gone, the same everywhere */
    assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
           strstr(tuf_rows, "SetControllableBlacklist skipped=gone|") &&
           !tuf_calls[tuf_claim("SetControllableBlacklist")]);
    tuf_salt = 0;
    /* Gone: the record names a runtime ID the map does not know (any more), the same everywhere. */
    tuf_client_reset();
    tuf_wire[0].data[UIFAC_PART_HEAD + 1 + 3] ^= 0x80;
    assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
           strstr(tuf_rows, "SetControllableBlacklist skipped=gone|"));
    /* ---- coop: slot 2's ship and station are the player's; the entity's settings for every slot ---- */
    tuf_own(0x7002, 0);
    tuf_own(0x7003, 0);
    tuf_reset_counts();
    tuf_client_reset();
    uirep_ui_depth = 1;
    ((tuf_bool_fn)tuf_entry("SetPlayerShipsWaitForPlayer"))(0);
    ((tuf_float_fn)tuf_entry("SetPlayerGlobalLoadoutLevel"))(0.75f);
    ((tuf_str2_fn)tuf_entry("SetFactionDefaultWeaponMode"))("player", "defend");
    assert(((tuf_response_fn)tuf_entry("SetDefaultResponseToSignalForFaction2"))("flee", 0, "attacked",
                                                                                 "player", "") == 1);
    {
        uifac_logo logo = {"logo.dds", NULL, 1};
        ((tuf_ptr_fn)tuf_entry("SetPlayerLogo"))(&logo);
    }
    uirep_ui_depth = 0;
    tuf_take_queue();
    assert(tuf_wire_count == 5);
    tuf_reset_managers(40);
    assert(tuf_apply(2, "player", NULL) == 1);
    assert(tuf_player[UIFAC_E_SHIPS_WAIT] == 0 && tuf_level == 0.75f &&
           !strcmp(tuf_seen[tuf_claim("SetFactionDefaultWeaponMode")], "'player';'defend';"));
    assert(tuf_seen_faction[tuf_claim("SetFactionDefaultWeaponMode")] == tuf_fac[0] &&
           !strcmp(tuf_seen[tuf_claim("SetPlayerLogo")], "Llogo.dds/(null)/1;"));
    assert(strstr(
            tuf_rows,
            "SetPlayerShipsWaitForPlayer|SetPlayerGlobalLoadoutLevel|SetFactionDefaultWeaponMode|SetDefaultResponseToSignalForFaction2=1|SetPlayerLogo|"));
    {
        char frame[512];
        assert(uifac_frame_text(frame, sizeof(frame), 0) && strstr(frame, ";w011.3f400000") &&
               !strstr(frame, ";h"));
    }
    /* Factions mode again: a client that sends an entity setting of slot 2 anyway is skipped everywhere. */
    tuf_own(0x7002, 1);
    tuf_own(0x7003, 1);
    tuf_client_reset();
    tuf_reset_counts();
    assert(tuf_apply(2, "x4lan_player2", NULL) == 1 &&
           strstr(tuf_rows, "SetPlayerShipsWaitForPlayer skipped=player_entity|") &&
           !tuf_calls[tuf_claim("SetPlayerShipsWaitForPlayer")]);
    /* ---- the faction view (factions mode, client 2's own menus): X4's player faction is slot 2's for a wrapped menu function ---- */
    uirep_ui_depth = 0;
    assert(uifac_view_enter() == -1 && tuf_now() == tuf_fac[0]); /* not a local phase */
    uirep_ui_depth = 1;
    InterlockedExchange(&uirep_replaying, 1);
    assert(uifac_view_enter() == -1);
    InterlockedExchange(&uirep_replaying, 0); /* an apply */
    assert(uifac_view_enter() == 1 && tuf_now() == tuf_fac[1] && uifac_player_faction() == tuf_fac[0]);
    assert(uifac_view_enter() == 2 && uifac_views_nested == 1); /* nested: the outer one closes it */
    {
        unsigned queued = uirep_queue_count;
        tuf_reset_counts();
        ((tuf_bool_fn)tuf_entry("SetPlayerShipsWaitForPlayer"))(
                1); /* still slot 2's entity rule, not the view's */
        assert(uirep_queue_count == queued && !tuf_calls[tuf_claim("SetPlayerShipsWaitForPlayer")]);
        char rows[256];
        assert(uifac_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, "SetPlayerShipsWaitForPlayer:player_entity"));
    }
    {
        char what[64];
        uifac_rx_slot[1].state = UIFAC_RX_READY;
        uifac_rx_slot[1].claim = tuf_claim("SetPlayerFactionName");
        assert(uifac_run(2, "x4lan_player2", NULL, what, sizeof(what)) == -1 &&
               !strcmp(what, "ui_faction_view_open"));
    } /* an apply never inside it */
    assert(uifac_view_leave() && tuf_now() == tuf_fac[0] && !uifac_view_open);
    assert(uifac_view_enter() == 1);
    tuf_set_now(tuf_fac[1] + 8);
    assert(!uifac_view_leave() && tuf_now() == tuf_fac[0]); /* changed inside: put back, reported */
    assert(uifac_view_enter() == 1 && !uifac_pass(7) && !strcmp(uifac_why, "ui_faction_view_open") &&
           tuf_now() == tuf_fac[0] && !uifac_view_open);
    uifac_why = "-";
    tuf_own(0x7002, 0);
    assert(uifac_view_enter() == 0 && tuf_now() == tuf_fac[0]);
    tuf_own(0x7002, 1); /* coop: never needed */
    pilot_slots[1].runtime = 0;
    assert(uifac_view_enter() == -1);
    pilot_slots[1].runtime = 0x7002; /* no ship */
    uirep_ui_depth = 0;
    /* ---- torn, malformed, overlap, a fault, a scope left open ---- */
    tuf_reset_counts();
    tuf_client_reset();
    uirep_ui_depth = 1;
    ((tuf_ptr_fn)tuf_entry("CreateTradeRule"))(&tr);
    uirep_ui_depth = 0;
    tuf_take_queue();
    assert(tuf_wire_count >= 2);
    {
        tuf_event keep = tuf_wire[1];
        tuf_wire[1] = tuf_wire[tuf_wire_count - 1];
        assert(tuf_apply(2, "x4lan_player2", NULL) == -1 && strstr(tuf_rows, "part:torn"));
        tuf_wire[1] = keep;
    }
    tuf_client_reset();
    {
        unsigned char keep = tuf_wire[0].data[UIFAC_PART_HEAD];
        tuf_wire[0].data[UIFAC_PART_HEAD] = UIFAC_CLAIMS;
        assert(tuf_apply(2, "x4lan_player2", NULL) == -2 && strstr(tuf_rows, "part:ui_faction_record"));
        tuf_wire[0].data[UIFAC_PART_HEAD] = keep;
    }
    tuf_client_reset();
    {
        unsigned char keep = tuf_wire[0].data[UIFAC_PART_HEAD + 3];
        tuf_wire[0].data[UIFAC_PART_HEAD + 3] = 1; /* the token names slot 1 */
        assert(tuf_apply(2, "x4lan_player2", NULL) == -2);
        tuf_wire[0].data[UIFAC_PART_HEAD + 3] = keep;
    }
    tuf_client_reset();
    {
        unsigned char one[1 + 4 + UIFAC_PART_HEAD] = {0, 0, 1, (unsigned char)tuf_claim("RemoveTradeRule"),
                                                      5, 0, 0, 0};
        const char *why = NULL;
        assert(uifac_part(2, one, 8, &why) == 1 && uifac_part(2, one, 8, &why) == -2 &&
               !strcmp(why, "ui_faction_overlap"));
    }
    tuf_client_reset();
    uirep_ui_depth = 1;
    ((tuf_str2_fn)tuf_entry("SetFactionDefaultWeaponMode"))("player", "attack");
    uirep_ui_depth = 0;
    tuf_take_queue();
    tuf_fault = 1;
    assert(tuf_apply(2, "x4lan_player2", NULL) == -3 && strstr(tuf_rows, "stop:ui_fault") &&
           !uitrade_scope_open && tuf_now() == tuf_fac[0]);
    tuf_fault = 0;
    InterlockedExchange(&uirep_replaying, 1);
    assert(uitrade_scope_enter(2) == 1);
    InterlockedExchange(&uirep_replaying, 0);
    assert(!uifac_pass(5) && !strcmp(uifac_why, "ui_faction_scope_open") && !uitrade_scope_open &&
           tuf_now() == tuf_fac[0]);
    uifac_why = "-";
    assert(uifac_pass(6));
    {
        char text[512];
        assert(uifac_status(text, sizeof(text)) && strstr(text, "ui_faction=armed") &&
               strstr(text, "claims=57"));
    }
    /* The probe's own frame and an apply pass to X4's function; a query-free claim never declines in a local phase. */
    tuf_reset_counts();
    uirep_ui_depth = 1;
    InterlockedExchange(&rid_probe_frame, 1);
    ((tuf_bool_fn)tuf_entry("SetPlayerTaxiWaitsForPlayer"))(1);
    InterlockedExchange(&rid_probe_frame, 0);
    assert(tuf_calls[tuf_claim("SetPlayerTaxiWaitsForPlayer")] == 1 && !uirep_queue_count);
    uirep_ui_depth = 0;
    uiguard_uninstall();
    uiguard_unclaim(NULL);
    uiguard_armed = 0;
    uiguard_live = 0;
    uifac_armed = 0;
    if (uiguard_region) {
        VirtualFree(uiguard_region, 0, MEM_RELEASE);
        uiguard_region = NULL;
    }
    uitrade_owner_fn = NULL;
    uiguard_tab = saved_tab;
    uiguard_count = saved_tab_count;
    memcpy(pilot_slots, saved_pilot, sizeof(saved_pilot));
    test_uirep_reset();
    VirtualFree(region, 0, MEM_RELEASE);
    pnat_base = saved_base;
    image = saved_image;
    uirep_fn = saved_fn;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    pilot_stop = saved_stop;
    pstk_capture_start = saved_start;
    pstk_capturing = saved_capturing;
    pnat_armed = saved_armed;
    pnat_mode = saved_mode;
    pslot_armed = saved_slots;
    pres_armed = saved_present;
    pstk_capture_slot = saved_capture_slot;
    pilot_slot_count = saved_count;
    pstk_slot_mask = saved_mask;
    printf("UI faction: claims, capture, tokens, parts, factions and coop apply, authority, receipt and pass on stand-ins\n");
}
static void test_ui_faction_native_image(const char *path) {
    unsigned char *prior = image, *prior_base = pnat_base;
    const uiguard_entry *saved_tab = uiguard_tab;
    unsigned saved_count = uiguard_count;
    image = test_pmath_map(path);
    pnat_base = image;
    uiguard_tab = uiguard_table;
    uiguard_count = UIGUARD_ENTRIES;
    uifac_pin_tab = uifac_pin_table;
    uifac_pin_count = UIFAC_PIN_COUNT;
    uifac_pins_checked = 0;
    assert(uifac_pins());
    /* Every claim is an FFI export of its name in the generated table, and no family covers it (one patch per entry). */
    unsigned dir = test_uiguard_export_dir(path);
    assert(dir);
    for (unsigned c = 0; c < UIFAC_CLAIMS; c++) {
        const uiguard_entry *e = NULL;
        for (unsigned i = 0; i < UIGUARD_ENTRIES; i++) {
            if (uiguard_table[i].kind == UIGUARD_FFI &&
                !strcmp(uiguard_table[i].name, uifac_claims[c].name)) {
                e = &uiguard_table[i];
            }
        }
        assert(e && test_uiguard_export(image, dir, e->name) == x4_rva(e->rva) && !e->covered &&
               e->checkonly < 0 &&
               e->ret == (uifac_claims[c].spec[0] == 'H' ? UIGUARD_RET_STRUCT : UIGUARD_RET_ZERO));
        assert(e->group == UIGUARD_G_FACTION || e->group == UIGUARD_G_FLEET || e->group == UIGUARD_G_TRADE ||
               (e->group == UIGUARD_G_CONFLICT &&
                !strcmp(e->name, "SetRelationBoostToFaction")) || /* "Mark as hostile" */
               (e->group == UIGUARD_G_FLIGHT && (!strcmp(e->name, "SetAllowedWeaponSystems") ||
                                                 strstr(e->name, "DockingBayReservation"))) ||
               (e->group == UIGUARD_G_CHEAT &&
                !strcmp(e->name, "SetFactionRelationToPlayerFaction"))); /* "Declare war" */
        for (unsigned i = 0; uifac_claims[c].spec[i]; i++) {
            if (uifac_claims[c].spec[i] == 'I') {
                assert(uifac_claims[c].subject == (signed char)i); /* one that must be there is the subject */
            }
        }
    }
    /* The rule managers' lookups the run mirrors: RemoveBlacklist / RemoveFightRule / RemoveTradeRule read [manager]+0x18, the
     * key at +0x20, the children at +8 / +0x10, the rule at +0x28 (their bytes, the guard pins them too). */
    static const unsigned removes[3] = {0x1b62e0u, 0x1b6670u, 0x1b6b70u};
    for (unsigned k = 0; k < 3; k++) {
        const unsigned char *p = X4P(removes[k]);
        int32_t rel = 0;
        memcpy(&rel, p + 7, 4);
        assert(p[4] == 0x4c && p[5] == 0x8b && p[6] == 0x0d &&
               X4REL(removes[k] + 11u, rel) == uifac_manager_rva[k + 1]); /* mov r9,[manager] */
        assert(p[11] == 0x49 && p[12] == 0x8b && p[13] == 0x41 && p[14] == UIFAC_M_ROOT && p[0x20] == 0x39 &&
               p[0x22] == UIFAC_N_KEY);
    }
    /* Tampered code refuses. */
    X4P(0x371370u + 0x20)[0] ^= 1;
    uifac_pins_checked = 0;
    assert(!uifac_pins() && pin_failed_rva == 0x371370u);
    X4P(0x371370u + 0x20)[0] ^= 1;
    X4P(0x1f0e70u + 0x26)[0] ^= 1;
    uifac_pins_checked = 0;
    assert(!uifac_pins() && pin_failed_rva == 0x1f0e70u);
    X4P(0x1f0e70u + 0x26)[0] ^= 1;
    uifac_pins_checked = 0;
    assert(uifac_pins());
    uifac_pins_checked = 0;
    uiguard_tab = saved_tab;
    uiguard_count = saved_count;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_base;
    printf("UI faction verified on the pinned image: %u claims, %u pinned functions, the three rule lookups\n",
           (unsigned)UIFAC_CLAIMS, (unsigned)UIFAC_PIN_COUNT);
}
