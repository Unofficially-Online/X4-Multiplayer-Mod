/* The build and assets families (presentation/ui/menus/ui_build.h) on a private executable region: a stand-in for every claimed
 * function behind the guard's real hook and shared routine, called the way LuaJIT calls them (struct arguments by
 * pointer, floats in xmm1 and on the stack, a struct returned through the hidden pointer). Captured in a local phase
 * (nothing runs, the predicted answers), the open batch and its flush into parts, the order with another family's
 * event, the wire check, reassembly on two "clients" (the same calls with the same contents, the same receipt), the
 * in-batch references (token, plot, condition, the plot size read at the apply), the slot rules at capture and at the
 * apply, refusals (too long, queue full, unmapped, outside a local phase, a query), torn and malformed batches, gone and
 * mismatched references. The image test: every claim is an FFI entry of the generated guard table, the pins. */
#include <stdarg.h>
static unsigned char *tub_region;
static __attribute__((aligned(16))) unsigned char tub_components[8][0x100];
static unsigned char tub_map_marker[16];
static uint64_t tub_salt;
enum {
    TUB_FIRST = 0x7001,
    TUB_SHIP = TUB_FIRST + 2,
    TUB_YARD = TUB_FIRST + 3
};
static void *tub_find(void *map, uint64_t id, unsigned flags) {
    assert(flags == 4 && map == (void *)tub_map_marker);
    return id >= TUB_FIRST && id <= 0x7006 ? tub_components[id - 0x7000] : NULL;
}
static uint64_t tub_portable(uint64_t runtime) {
    return runtime >= 0x7001 && runtime <= 0x7006 ? (0xabc000 + runtime) ^ tub_salt : 0;
}
/* The ship each slot's player holds a post on (the crew claims' held-post rule), in place of the world's. */
static unsigned char **tub_posts(void) {
    static unsigned char *posts[PILOT_SLOTS + 1];
    return posts;
}
static unsigned char *tub_post_ship(unsigned k) {
    return k <= PILOT_SLOTS ? tub_posts()[k] : NULL;
}
/* What a stand-in saw: its claim, the check-only flag, a canonical text of every argument's contents. */
static char tub_seen[UIBUILD_CLAIMS][8192];
static unsigned tub_calls[UIBUILD_CLAIMS], tub_queries[UIBUILD_CLAIMS];
static uint64_t tub_bt6_answer = 0x4242, tub_plot_answer = 0x7003, tub_extend_answer = 1,
                tub_board_answer = 257;
static float tub_level;
static unsigned tub_level_calls;
static void tub_cat(char *out, size_t cap, const char *fmt, ...) {
    size_t n = strlen(out);
    va_list v;
    va_start(v, fmt);
    vsnprintf(out + n, cap - n, fmt, v);
    va_end(v);
}
static const char *tub_s(const char *s) {
    return s ? s : "(null)";
}
static void tub_describe(const uibuild_claim *c, const uint64_t a[UIBUILD_ARGS], char *out, size_t cap) {
    out[0] = 0;
    for (unsigned i = 0; c->spec[i]; i++) {
        uint64_t v = a[i];
        switch (c->spec[i]) {
            case 'h':
            case 'n':
                break;
            case 'k':
                tub_cat(out, cap, "k%u;", (unsigned)(v & 0xff));
                break;
            case 'I':
            case 'i':
            case 'B':
            case 't':
            case 'u':
            case 'U':
            case 'K':
                tub_cat(out, cap, "%llx;", (unsigned long long)v);
                break;
            case 'b':
                tub_cat(out, cap, "b%u;", (unsigned)(v & 0xff));
                break;
            case 's':
            case 'z':
                tub_cat(out, cap, "'%s';", tub_s((const char *)(uintptr_t)v));
                break;
            case 'F':
                tub_cat(out, cap, "F%08x;", (unsigned)(uint32_t)v);
                break;
            case 'P': {
                const uint32_t *p = (const uint32_t *)(uintptr_t)v;
                tub_cat(out, cap, "P");
                for (int k = 0; k < 6; k++) {
                    tub_cat(out, cap, "%08x,", p[k]);
                }
                tub_cat(out, cap, ";");
                break;
            }
            case 'C': {
                const uint32_t *p = (const uint32_t *)(uintptr_t)v;
                tub_cat(out, cap, "C%08x,%08x,%08x;", p[0], p[1], p[2]);
                break;
            }
            case 'L': {
                const uibuild_loadout2 *l = (const uibuild_loadout2 *)(uintptr_t)v;
                const uibuild_macro2 *m[4] = {l->weapons, l->turrets, l->shields, l->engines};
                uint32_t mn[4] = {l->nweapons, l->nturrets, l->nshields, l->nengines};
                for (int k = 0; k < 4; k++) {
                    for (uint32_t e = 0; e < mn[k]; e++) {
                        tub_cat(out, cap, "m%d:%s/%s/%zu/%u/%s/%s,", k, tub_s(m[k][e].macro),
                                tub_s(m[k][e].type), m[k][e].slot, m[k][e].optional,
                                tub_s(m[k][e].setting.ammo), tub_s(m[k][e].setting.mode));
                    }
                }
                const uibuild_group2 *g[2] = {l->turretgroups, l->shieldgroups};
                uint32_t gn[2] = {l->nturretgroups, l->nshieldgroups};
                for (int k = 0; k < 2; k++) {
                    for (uint32_t e = 0; e < gn[k]; e++) {
                        tub_cat(out, cap, "g%d:%s/%s/%s/%u/%u/%s/%s,", k, tub_s(g[k][e].macro),
                                tub_s(g[k][e].path), tub_s(g[k][e].group), g[k][e].count, g[k][e].optional,
                                tub_s(g[k][e].setting.ammo), tub_s(g[k][e].setting.mode));
                    }
                }
                for (uint32_t e = 0; e < l->nammo; e++) {
                    tub_cat(out, cap, "a:%s/%u/%u,", tub_s(l->ammo[e].macro), l->ammo[e].amount,
                            l->ammo[e].optional);
                }
                for (uint32_t e = 0; e < l->nunits; e++) {
                    tub_cat(out, cap, "u:%s/%u/%u,", tub_s(l->units[e].macro), l->units[e].amount,
                            l->units[e].optional);
                }
                for (uint32_t e = 0; e < l->nsoftware; e++) {
                    tub_cat(out, cap, "s:%s,", tub_s(l->software[e].ware));
                }
                tub_cat(out, cap, "t:%s/%u,", tub_s(l->thruster.macro), l->thruster.optional);
                for (uint32_t e = 0; e < l->ncrew; e++) {
                    tub_cat(out, cap, "c:%s/%u/%u,", tub_s(l->crew[e].role), l->crew[e].count,
                            l->crew[e].optional);
                }
                tub_cat(out, cap, "x%u;", l->hascrewexperience);
                break;
            }
            case 'T': {
                const uibuild_xferinfo2 *t = (const uibuild_xferinfo2 *)(uintptr_t)v;
                const uibuild_xfer2 *x[3] = {t->removed, t->added, t->transferred};
                uint32_t xn[3] = {t->nremoved, t->nadded, t->ntransferred};
                for (int k = 0; k < 3; k++) {
                    for (uint32_t e = 0; e < xn[k]; e++) {
                        tub_cat(out, cap, "T%d:%s/%llx/%u/%lld,", k, tub_s(x[k][e].role),
                                (unsigned long long)x[k][e].seed, x[k][e].amount, (long long)x[k][e].price);
                    }
                }
                tub_cat(out, cap, ";");
                break;
            }
            case 'X': {
                const uibuild_task6info *x = (const uibuild_task6info *)(uintptr_t)v;
                if (!x) {
                    tub_cat(out, cap, "X-;");
                    break;
                }
                for (uint32_t e = 0; e < x->nblacklists; e++) {
                    tub_cat(out, cap, "bl%d/%s,", x->blacklists[e].id, tub_s(x->blacklists[e].type));
                }
                for (uint32_t e = 0; e < x->nfightrules; e++) {
                    tub_cat(out, cap, "fr%d/%s,", x->fightrules[e].id, tub_s(x->fightrules[e].type));
                }
                tub_cat(out, cap, "p%s;", tub_s(x->paint));
                break;
            }
            case 'G': {
                const uibuild_actor *g = (const uibuild_actor *)(uintptr_t)v;
                tub_cat(out, cap, "G%llx/%llx/%llx;", (unsigned long long)g->entity,
                        (unsigned long long)g->personcontrollable, (unsigned long long)g->seed);
                break;
            }
            case 'N': {
                const uint64_t *s = (const uint64_t *)(uintptr_t)v;
                uint32_t n = (uint32_t)a[i + 1];
                tub_cat(out, cap, "N%u:", n);
                for (uint32_t e = 0; e < n; e++) {
                    tub_cat(out, cap, "%llx,", (unsigned long long)s[e]);
                }
                tub_cat(out, cap, ";");
                break;
            }
            case 'W':
            case 'w': {
                const uint32_t *x = (const uint32_t *)(uintptr_t)v;
                const char *at = strchr(c->spec + i, 'n');
                uint32_t n = at ? (uint32_t)a[at - c->spec] : 0;
                tub_cat(out, cap, "%c%u:", c->spec[i], n);
                for (uint32_t e = 0; e < n; e++) {
                    tub_cat(out, cap, "%u,", x[e]);
                }
                tub_cat(out, cap, ";");
                break;
            }
            case 'R': {
                const uibuild_xfer *x = (const uibuild_xfer *)(uintptr_t)v;
                uint32_t n = (uint32_t)a[i + 1];
                tub_cat(out, cap, "R%u:", n);
                for (uint32_t e = 0; e < n; e++) {
                    tub_cat(out, cap, "%s/%llx/%u,", tub_s(x[e].role), (unsigned long long)x[e].seed,
                            x[e].amount);
                }
                tub_cat(out, cap, ";");
                break;
            }
            default:
                break;
        }
    }
}
static const char tub_ok_reason[] = "", tub_no_reason[] = "NotPossible";
/* A cancel that takes the task out of the yard's queue, as X4 does (test_ui_construct's marked tasks). */
static void (*tub_cancel_hook)(uint64_t container, uint64_t task);
/* Orders and payments as pairs (tub_orders): each order answers a task of its own, each payment must name the
 * task of the order before it and carry its own sum. 0: off. */
static uint64_t tub_pair_task;
static unsigned tub_pairs;
static uint64_t tub_record(unsigned claim, uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4,
                           uint64_t a5, uint64_t a6, uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10,
                           uint64_t a11) {
    const uibuild_claim *c = &uibuild_claims[claim];
    uint64_t a[UIBUILD_ARGS] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11};
    const char *k = strchr(c->spec, 'k');
    unsigned query = k && (a[k - c->spec] & 0xff);
    if (query) {
        ++tub_queries[claim];
    } else {
        ++tub_calls[claim];
    }
    if (!query) {
        tub_describe(c, a, tub_seen[claim], sizeof(tub_seen[claim]));
        if (tub_cancel_hook && !strcmp(c->name, "CancelConstruction")) {
            tub_cancel_hook(a0, a1);
        }
    }
    if (tub_pair_task && !strcmp(c->name, "SetBuildTaskTransferredMoney")) {
        tub_pairs += a0 == tub_pair_task && a1 == 120000u + tub_calls[claim];
    }
    if (!strcmp(c->name, "AddBuildTask6")) {
        if (tub_pair_task) {
            return ++tub_pair_task;
        }
        return tub_bt6_answer;
    }
    if (!strcmp(c->name, "ReserveBuildPlot")) {
        return tub_plot_answer;
    }
    if (!strcmp(c->name, "ExtendBuildPlot")) {
        return tub_extend_answer;
    }
    if (!strcmp(c->name, "CreateBoardingOperation")) {
        return tub_board_answer;
    }
    if (c->ret == UIBUILD_RET_REASON) {
        return (uint64_t)(uintptr_t)(query ? tub_no_reason : tub_ok_reason);
    }
    if (c->ret == UIBUILD_RET_STRUCT_REASON) {
        const char *r = query ? tub_no_reason : tub_ok_reason;
        memcpy((void *)(uintptr_t)a0, &r, 8);
        return a0;
    }
    return c->ret == UIBUILD_RET_VOID ? 0xdeadbeefu : 0x101; /* a bool in al */
}
#define TUB(n)                                                                                               \
    static uint64_t tub_fn_##n(uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4, uint64_t a5, \
                               uint64_t a6, uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10,             \
                               uint64_t a11) {                                                               \
        return tub_record(n, a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11);                              \
    }
TUB(0)
TUB(1)
TUB(2)
TUB(3)
TUB(4)
TUB(5)
TUB(6)
TUB(8)
TUB(9)
TUB(10)
TUB(11)
TUB(12)
TUB(13)
TUB(14)
TUB(15)
TUB(16)
TUB(17)
TUB(18)
TUB(19)
TUB(20)
TUB(21)
TUB(22)
TUB(23)
TUB(24)
TUB(25)
TUB(26)
TUB(27)
TUB(28)
TUB(29)
TUB(30)
TUB(31)
TUB(32)
TUB(33)
TUB(34)
TUB(35)
TUB(36)
TUB(37)
TUB(38)
TUB(39)
static void tub_float(uint64_t station, float v) {
    assert(station == 0x7001);
    tub_level = v;
    ++tub_level_calls;
    ++tub_calls[7];
}
static void *const tub_fns[] = {
        (void *)tub_fn_0,  (void *)tub_fn_1,  (void *)tub_fn_2,  (void *)tub_fn_3,  (void *)tub_fn_4,
        (void *)tub_fn_5,  (void *)tub_fn_6,  (void *)tub_float, (void *)tub_fn_8,  (void *)tub_fn_9,
        (void *)tub_fn_10, (void *)tub_fn_11, (void *)tub_fn_12, (void *)tub_fn_13, (void *)tub_fn_14,
        (void *)tub_fn_15, (void *)tub_fn_16, (void *)tub_fn_17, (void *)tub_fn_18, (void *)tub_fn_19,
        (void *)tub_fn_20, (void *)tub_fn_21, (void *)tub_fn_22, (void *)tub_fn_23, (void *)tub_fn_24,
        (void *)tub_fn_25, (void *)tub_fn_26, (void *)tub_fn_27, (void *)tub_fn_28, (void *)tub_fn_29,
        (void *)tub_fn_30, (void *)tub_fn_31, (void *)tub_fn_32, (void *)tub_fn_33, (void *)tub_fn_34,
        (void *)tub_fn_35, (void *)tub_fn_36, (void *)tub_fn_37, (void *)tub_fn_38, (void *)tub_fn_39};
_Static_assert(sizeof(tub_fns) / sizeof(*tub_fns) == UIBUILD_CLAIMS, "a stand-in per claim");
/* The plot's size and centre at the apply (GetBuildPlotSize, GetBuildPlotCenterOffset). */
static float tub_plot_size[3] = {7000, 8000, 9000}, tub_plot_center[3] = {1, 2, 3};
static void *tub_get_size(void *out, uint64_t station) {
    assert(station == 0x7003);
    memcpy(out, tub_plot_size, 12);
    return out;
}
static void *tub_get_center(void *out, uint64_t station) {
    assert(station == 0x7003);
    memcpy(out, tub_plot_center, 12);
    return out;
}
/* The guard table of the stand-ins: entry i at 0x1000 + 0x40*i: mov [rsp+8],rbx; mov rax,stand-in; jmp rax. One more
 * entry that no family claims (the guard refuses it as before). */
#define TUB_ENTRIES (UIBUILD_CLAIMS + 1)
static uiguard_entry tub_table[TUB_ENTRIES];
static unsigned tub_rva(unsigned i) {
    return 0x1000u + 0x40u * i;
}
static void tub_table_build(void) {
    static const unsigned char pro[5] = {0x48, 0x89, 0x5c, 0x24, 0x08};
    for (unsigned i = 0; i < TUB_ENTRIES; i++) {
        unsigned char *p = tub_region + tub_rva(i);
        memcpy(p, pro, 5);
        void *target = i < UIBUILD_CLAIMS ? tub_fns[i] : (void *)tub_fn_0;
        p[5] = 0x48;
        p[6] = 0xb8;
        memcpy(p + 7, &target, 8);
        p[15] = 0xff;
        p[16] = 0xe0;
        uiguard_entry *e = &tub_table[i];
        memset(e, 0, sizeof(*e));
        e->name = i < UIBUILD_CLAIMS ? uibuild_claims[i].name : "Unclaimed";
        e->rva = tub_rva(i);
        e->kind = UIGUARD_FFI;
        e->group = i < UIBUILD_CLAIMS && uibuild_claims[i].family == UIREP_FAMILY_ASSETS ? UIGUARD_G_ASSETS
                                                                                         : UIGUARD_G_BUILD;
        e->checkonly = -1;
        e->prefix = 5;
        memcpy(e->bytes, pro, 5);
        e->pin = 5;
        e->sha = "-";
        if (i < UIBUILD_CLAIMS) {
            const char *k = strchr(uibuild_claims[i].spec, 'k');
            if (k) {
                e->checkonly = (signed char)(k - uibuild_claims[i].spec);
            }
            if (uibuild_claims[i].ret == UIBUILD_RET_STRUCT_REASON) {
                e->ret = UIGUARD_RET_STRUCT;
                e->size = 24;
                e->strings = 1;
            }
            if (uibuild_claims[i].ret == UIBUILD_RET_REASON) {
                e->ret = UIGUARD_RET_STRING;
            }
        }
    }
}
static unsigned tub_claim(const char *name) {
    for (unsigned i = 0; i < UIBUILD_CLAIMS; i++) {
        if (!strcmp(uibuild_claims[i].name, name)) {
            return i;
        }
    }
    assert(0);
    return 0;
}
static void *tub_entry(const char *name) {
    return tub_region + tub_rva(tub_claim(name));
}
typedef uint64_t (*tub_bt6_fn)(uint64_t, uint64_t, const char *, const uibuild_loadout2 *, int64_t,
                               const uibuild_xferinfo2 *, unsigned char, const char *,
                               const uibuild_task6info *);
typedef void (*tub_money_fn)(uint64_t, int64_t);
typedef uint64_t (*tub_reserve_fn)(uint64_t, const char *, const char *, const float *, float, float, float);
typedef void (*tub_pay_fn)(uint64_t, const float *, const float *);
typedef unsigned char (*tub_extend_fn)(uint64_t, const float *, const float *, unsigned char);
typedef void (*tub_level_fn)(uint64_t, float);
typedef struct {
    const char *reason;
    uint64_t person, partner;
} tub_exchange_result;
typedef tub_exchange_result (*tub_exchange_fn)(uint64_t, uint64_t, const uint64_t *, uint32_t,
                                               const uint64_t *, uint32_t, uint64_t, uint64_t, unsigned char,
                                               unsigned char);
typedef const char *(*tub_assign_fn)(const uibuild_actor *, uint64_t, const char *, const char *,
                                     unsigned char);
typedef void (*tub_reassign_fn)(uint64_t, const uibuild_xfer *, uint32_t);
typedef unsigned char (*tub_take_fn)(uint64_t, unsigned char, unsigned char);
typedef unsigned char (*tub_mod_fn)(uint64_t, const char *);
typedef unsigned char (*tub_paint_fn)(uint64_t, const char *, unsigned char);
typedef void (*tub_dismantle_fn)(uint64_t);
typedef unsigned char (*tub_board_op_fn)(uint64_t, const char *, uint32_t, uint32_t);
typedef unsigned char (*tub_board_attacker_fn)(uint64_t, uint64_t, const char *, const char *, uint32_t *,
                                               int32_t *, uint32_t);
typedef unsigned char (*tub_board_start_fn)(uint64_t, const char *);
/* The parts this client queued, in order (the wire's), then the queue is empty. */
typedef struct {
    unsigned op, length;
    unsigned char data[UIREP_EVENT_MAX];
} tub_event;
static tub_event tub_wire[UIREP_QUEUE];
static unsigned tub_wire_count;
static void tub_take_queue(void) {
    tub_wire_count = 0;
    while (uirep_queue_count) {
        const uirep_event *e = &uirep_queue[uirep_queue_head % UIREP_QUEUE];
        tub_wire[tub_wire_count].op = e->op;
        tub_wire[tub_wire_count].length = e->length;
        memcpy(tub_wire[tub_wire_count].data, e->data, e->length);
        ++tub_wire_count;
        uirep_queue_head = (uirep_queue_head + 1) % UIREP_QUEUE;
        --uirep_queue_count;
    }
}
/* One client's apply of the wire's parts of slot `slot`: every record stepped, Lua records answered ok; the run's rows. */
static char tub_rows[4096];
/* Stand-ins for slot k's own scope (uibuild_own_enter/leave): what was entered and left, with the mod calls made by then. */
static char tub_own_log[64];
static int tub_own_fail;
static int tub_own_enter(unsigned k) {
    if (tub_own_fail == 1) {
        return 0;
    }
    tub_cat(tub_own_log, sizeof(tub_own_log), "e%u:%u;", k, (unsigned)tub_calls[tub_claim("InstallShipMod")]);
    return 1;
}
static int tub_own_leave(unsigned k) {
    tub_cat(tub_own_log, sizeof(tub_own_log), "l%u:%u;", k, (unsigned)tub_calls[tub_claim("InstallShipMod")]);
    return tub_own_fail != 2;
}
static int tub_apply_credit(unsigned slot, uint64_t tick, unsigned *lua_ids, unsigned *lua_count,
                            int decline) {
    tub_rows[0] = 0;
    if (lua_count) {
        *lua_count = 0;
    }
    InterlockedExchange(&uirep_replaying, 1);
    uirep_ui_depth = 0;
    int result = 1;
    for (unsigned i = 0; i < tub_wire_count && result > 0; i++) {
        if (tub_wire[i].op != UIBUILD_OP_PART) {
            continue;
        }
        const char *why = NULL;
        int r = uibuild_part(slot, tub_wire[i].data, tub_wire[i].length, &why);
        if (r < 0) {
            tub_cat(tub_rows, sizeof(tub_rows), "part:%s|", why);
            result = r;
            break;
        }
        if (r == 0) {
            continue;
        }
        for (;;) {
            char what[128];
            unsigned lua = 0, length = 0;
            const unsigned char *payload = NULL;
            const char *w2 = NULL;
            int s = uibuild_step(slot, tick, what, sizeof(what), &lua, &payload, &length, &w2, NULL);
            if (s < 0) {
                tub_cat(tub_rows, sizeof(tub_rows), "stop:%s|", w2);
                result = -3;
                break;
            }
            if (s == 0) {
                tub_cat(tub_rows, sizeof(tub_rows), "done|");
                break;
            }
            if (s == 2) {
                char hex[2 * UIBUILD_BATCH_MAX + 1];
                pilot_hex(payload, length, hex);
                tub_cat(tub_rows, sizeof(tub_rows), "lua%u:%s|", lua, hex);
                if (lua_ids) {
                    lua_ids[(*lua_count)++] = lua;
                }
                assert(!decline || (lua == 2 && !strcmp(hex, "0405")));
                assert(uibuild_lua_done(slot, !decline));
                continue;
            }
            tub_cat(tub_rows, sizeof(tub_rows), "%s|", what);
        }
    }
    InterlockedExchange(&uirep_replaying, 0);
    return result;
}
static int tub_apply(unsigned slot, uint64_t tick, unsigned *lua_ids, unsigned *lua_count) {
    return tub_apply_credit(slot, tick, lua_ids, lua_count, 0);
}
static void tub_reset_counts(void) {
    memset(tub_calls, 0, sizeof(tub_calls));
    memset(tub_queries, 0, sizeof(tub_queries));
    memset(tub_seen, 0, sizeof(tub_seen));
    tub_level_calls = 0;
}
static void tub_capture_phase(int on) {
    uirep_ui_depth = on ? 1 : 0;
}
/* An order of many ships as the yard's menu makes it: the money for each hundred ships, then for every ship its
 * order and its payment. However the calls fall into batches, every ship is ordered once and paid once: 1. */
static int tub_orders(unsigned ships, const uibuild_loadout2 *loadout, const uibuild_xferinfo2 *xfer) {
    static const unsigned char money[3] = {1, 2, 3};
    unsigned lua[8], count = 0;
    const char *why = "";
    assert(!uibuild_open_records && ships <= 800);
    tub_reset_counts();
    tub_capture_phase(1);
    for (unsigned i = 0; i < ships; i++) {
        assert(i % 100 || uibuild_add_lua(1, money, sizeof(money), 0, &why));
        const uint64_t token = ((tub_bt6_fn)tub_entry("AddBuildTask6"))(
                0x7001, 0, "ship_arg_s_scout_01_a_macro", loadout, 120000, xfer, 0, "Probe One", NULL);
        assert((token & 0xffffffffff000000ULL) == UIBUILD_TOKEN);
        ((tub_money_fn)tub_entry("SetBuildTaskTransferredMoney"))(token, 120001 + (int64_t)i);
    }
    tub_capture_phase(0);
    assert(uibuild_flush("test"));
    tub_take_queue();
    tub_pair_task = 0x5000;
    tub_pairs = 0;
    const int applied = tub_apply(1, 560, lua, &count);
    tub_pair_task = 0;
    printf("UI build orders: %u ships, %u ordered, %u payments, %u of them to their own order\n", ships,
           tub_calls[tub_claim("AddBuildTask6")], tub_calls[tub_claim("SetBuildTaskTransferredMoney")],
           tub_pairs);
    assert(applied == 1 && count == (ships + 99) / 100 && tub_calls[tub_claim("AddBuildTask6")] == ships);
    const int paid =
            tub_calls[tub_claim("SetBuildTaskTransferredMoney")] == ships && tub_pairs == ships;
    tub_reset_counts();
    return paid;
}
/* Another family's claim (the dispatch keeps one family per entry). */
static int test_ub_other_claim(unsigned index, const uint64_t *frame, uint64_t *ret) {
    (void)index;
    (void)frame;
    (void)ret;
    return 0;
}
#ifndef X4MP_RUST_UI_BUILD /* long transfers are the C module's */
/* ---- Long transfers: parts grow into each step's room (ui_replay/section.h uirep_take_fill) ---- */
/* A long batch of `bytes` data bytes (its check and batch: what every client joins), alone or between two
 * calls of another family, taken step by step within `budget` bytes of ui section and joined by a receiver:
 * the step the batch is whole at (1 = the first). Its parts, as they went, are left in tub_wire. */
static unsigned tub_fill_run(unsigned bytes, unsigned budget, int fill, int calls, unsigned *parts_out) {
    static unsigned char tub_fill_payload[UIBUILD_BATCH_CAP];
    const unsigned length = bytes - UIBUILD_LONG_CHECK - UIBUILD_HEAD - UIBUILD_LONG_RECORD_HEAD;
    unsigned char call[40];
    const char *why = "";
    for (unsigned i = 0; i < length; i++) {
        tub_fill_payload[i] = (unsigned char)(i * 7u + 3u);
    }
    memset(call, 197, sizeof(call));
    uibuild_flush("test");
    tub_take_queue(); /* nothing open, nothing queued */
    if (calls) {
        assert(uirep_push(UIREP_OP_LUA_CALL, call, sizeof(call)));
    }
    assert(uibuild_add_lua(1, tub_fill_payload, length, 0, &why));
    if (calls) {
        call[0] = 92;
        /* it closes the batch first: after its parts */
        assert(uirep_push(UIREP_OP_LUA_CALL, call, sizeof(call)));
    } else {
        assert(uibuild_flush("test"));
    }
    assert(uibuild_stream.sent_bytes == bytes);
    const unsigned want = uibuild_stream.sent_parts;
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    unsigned steps = 0, parts = 0, seen = 0, whole = 0;
    while (uirep_queue_count) {
        unsigned char section[UIREP_SECTION_MAX];
        const uint64_t tick = 3000u + steps;
        const unsigned n = fill ? uirep_take_fill(tick, budget, section) : uirep_take(tick, budget, section);
        assert(n && n <= budget && steps < 1000u);
        ++steps;
        const unsigned count = section[3];
        unsigned at = UIREP_HEAD;
        for (unsigned e = 0; e < count; e++) {
            const unsigned op = section[at], len = section[at + 1];
            const unsigned char *data = section + at + 2;
            at += 2u + len;
            assert(at <= n);
            /* another family's events: their bytes, before and after the parts */
            if (op != UIBUILD_OP_PART) {
                assert(op == UIREP_OP_LUA_CALL && len == sizeof(call) && data[1] == 197 &&
                       data[0] == (seen ? 92 : 197) && (seen ? whole != 0 : parts == 0));
                ++seen;
                continue;
            }
            assert(len > UIBUILD_LONG_HEAD && len <= UIREP_EVENT_MAX &&
                   (unsigned)(data[1] | data[2] << 8) == parts &&
                   (unsigned)(data[3] | data[4] << 8) == want && parts < UIREP_QUEUE);
            assert(uirep_event_ok(1, UIBUILD_OP_PART, data, len, &why)); /* every receiver's rule */
            tub_wire[parts].op = op;
            tub_wire[parts].length = len;
            memcpy(tub_wire[parts].data, data, len);
            uibuild_stream.part_tick = tick;
            const int r = uibuild_part(1, data, len, &why);
            ++parts;
            assert(parts < want ? r == 0 : r == 1);
            if (r == 1) {
                whole = steps;
            }
        }
        assert(at == n);
    }
    tub_wire_count = parts;
    const uibuild_rx *x = &uibuild_rx_slot[0];
    assert(seen == (calls ? 2u : 0u) && parts == want && whole && x->length == bytes - UIBUILD_LONG_CHECK &&
           !memcmp(x->buf + UIBUILD_HEAD + UIBUILD_LONG_RECORD_HEAD, tub_fill_payload, length));
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    *parts_out = parts;
    return whole;
}
/* One client's results for the wire's parts in `order` (indices into tub_wire), into `out`. */
static void tub_fill_feed(const unsigned *order, unsigned n, int *out, const char **whys) {
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    for (unsigned i = 0; i < n; i++) {
        const char *why = NULL;
        out[i] = uibuild_part(1, tub_wire[order[i]].data, tub_wire[order[i]].length, &why);
        whys[i] = why;
    }
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
}
static void tub_fill(void) {
    const int saved_long = uibuild_stream.enabled;
    uibuild_stream.enabled = 1;
    tub_capture_phase(0);
    /* Steps to a whole record, as before (plain) and grown (filled), for the ui section's room: no stock
     * section (236 bytes), a full one (2 + 43 bytes before it: 191) and the least a 160-byte part needs (166:
     * today's cut). The parts, their count and the joined bytes are the same; 18,300 bytes: the owner's
     * 129-module plan (18,290). */
    static const struct {
        unsigned bytes, budget, plain, filled;
    } rows[] = {
            {18300u, UIREP_SECTION_MAX, 118u, 91u}, {18300u, 191u, 118u, 103u}, {18300u, 166u, 119u, 119u},
            {7126u, UIREP_SECTION_MAX, 46u, 36u},   {7126u, 191u, 46u, 40u},    {7126u, 166u, 46u, 46u},
            {4476u, UIREP_SECTION_MAX, 29u, 23u},   {4476u, 191u, 29u, 26u},    {4476u, 166u, 29u, 29u},
            {3486u, UIREP_SECTION_MAX, 23u, 18u},   {3486u, 191u, 23u, 20u},    {3486u, 166u, 23u, 23u},
    };
    for (unsigned i = 0; i < sizeof(rows) / sizeof(*rows); i++) {
        unsigned plain_parts = 0, parts = 0;
        const unsigned plain = tub_fill_run(rows[i].bytes, rows[i].budget, 0, 0, &plain_parts);
        const unsigned filled = tub_fill_run(rows[i].bytes, rows[i].budget, 1, 0, &parts);
        printf("UI build fill: %u bytes, ui room %u: %u steps as before, %u grown (%u parts)\n",
               rows[i].bytes, rows[i].budget, plain, filled, parts);
        assert(plain == rows[i].plain && filled == rows[i].filled && parts == plain_parts &&
               parts == (rows[i].bytes + UIBUILD_LONG_DATA - 1u) / UIBUILD_LONG_DATA);
    }
    /* Other families' events before and after the record: their bytes and order as before, the record
     * whole. */
    {
        unsigned parts = 0;
        assert(tub_fill_run(18300u, UIREP_SECTION_MAX, 1, 1, &parts) <= 92u && parts == 119u);
    }
    /* A lost, a duplicated, a reordered part: torn at the same part on every client, never whole. */
    {
        unsigned parts = 0;
        assert(tub_fill_run(3486u, UIREP_SECTION_MAX, 1, 0, &parts) == 18u && parts == 23u);
        static unsigned order[3][24];
        static const unsigned sizes[3] = {22u, 24u, 23u};
        for (unsigned k = 0; k < 23u; k++) {
            order[0][k] = k < 5u ? k : k + 1u; /* part 5 lost */
            order[1][k] = k < 6u ? k : k - 1u; /* part 5 twice */
            order[2][k] = k == 5u ? 6u : k == 6u ? 5u : k; /* parts 5 and 6 swapped */
        }
        order[1][23] = 22u;
        for (unsigned c = 0; c < 3u; c++) {
            int a[24], b[24];
            const char *wa[24], *wb[24];
            const unsigned torn = c == 1u ? 6u : 5u; /* where the order breaks */
            tub_fill_feed(order[c], sizes[c], a, wa);
            tub_fill_feed(order[c], sizes[c], b, wb);
            for (unsigned k = 0; k < sizes[c]; k++) {
                assert(a[k] == b[k] && (wa[k] == wb[k] || (wa[k] && wb[k] && !strcmp(wa[k], wb[k]))));
                assert(k < torn ? a[k] == 0 : k == torn ? a[k] == -1 && !strcmp(wa[k], "torn") : a[k] != 1);
            }
        }
    }
    uibuild_stream.enabled = saved_long;
    tub_take_queue();
    printf("UI build fill: parts grow into the room; same parts, bytes and other events; refusals alike\n");
}
#ifndef X4MP_RUST_UI_REPLAY /* the take that holds a reference is the C module's */
/* ---- The bulk lane (core/net/bulk_lane.h): a long batch as one reference, taken once every client holds it
 * ---- */
/* The events of one take as op:length, in order, into out. */
static unsigned tub_lane_take(uint64_t tick, char *out, size_t capacity, unsigned char *ref) {
    unsigned char section[UIREP_SECTION_MAX];
    const unsigned n = uirep_take_fill(tick, UIREP_SECTION_MAX, section);
    out[0] = 0;
    if (!n) {
        return 0;
    }
    unsigned at = UIREP_HEAD;
    for (unsigned e = 0; e < section[3]; e++) {
        const unsigned op = section[at], len = section[at + 1];
        tub_cat(out, capacity, "%u:%u;", op, len);
        if (op == UIBUILD_OP_PART && len == UIBUILD_LANE_REF && ref) {
            memcpy(ref, section + at + 2, len);
        }
        at += 2u + len;
    }
    assert(at == n);
    return section[3];
}
/* Every receiver: a lane reference is the whole batch at its step, the same bytes; a reference of another
 * length, or on a client without the bytes: a stop on that client. */
static void tub_lane_receive(const unsigned char ref[UIBUILD_LANE_REF], const unsigned char *payload,
                             unsigned length, unsigned bytes) {
    const char *bad = NULL;
    assert(uirep_event_ok(2, UIBUILD_OP_PART, ref, UIBUILD_LANE_REF, &bad));
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    uibuild_stream.part_tick = 4002;
    assert(uibuild_part(2, ref, UIBUILD_LANE_REF, &bad) == 1);
    const uibuild_rx *x = &uibuild_rx_slot[1];
    assert(x->length == bytes - UIBUILD_LONG_CHECK &&
           !memcmp(x->buf + UIBUILD_HEAD + UIBUILD_LONG_RECORD_HEAD, payload, length));
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(!uirep_event_ok(2, UIBUILD_OP_PART, ref, UIBUILD_LANE_REF - 1u, &bad));
    unsigned char other[UIBUILD_LANE_REF];
    memcpy(other, ref, sizeof(other));
    other[UIBUILD_LONG_HEAD] ^= 1u;
    assert(uibuild_part(2, other, sizeof(other), &bad) == -2 && !strcmp(bad, "bulk_lane_missing"));
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
}
static void tub_lane(void) {
    static unsigned char payload[UIBUILD_BATCH_CAP];
    const int saved_long = uibuild_stream.enabled;
    char saved_secret[sizeof(secret)], seen[256], text[160], id[2 * BLANE_ID + 1];
    const unsigned saved_slot = stats.slot;
    memcpy(saved_secret, secret, sizeof(secret));
    uibuild_stream.enabled = 1;
    tub_capture_phase(0);
    uibuild_flush("test");
    tub_take_queue();
    strcpy(secret, "ffffffffffffffffffffffffffffffff");
    stats.slot = 1;
    /* Off (no NGBLON): the batch goes as parts, as before. */
    const unsigned length = 7000u,
                   bytes = length + UIBUILD_LONG_CHECK + UIBUILD_HEAD + UIBUILD_LONG_RECORD_HEAD;
    for (unsigned i = 0; i < length; i++) {
        payload[i] = (unsigned char)(i * 11u + 1u);
    }
    const char *why = "";
    assert(!blane_armed() && uibuild_add_lua(1, payload, length, 0, &why) && uibuild_flush("test"));
    assert(uibuild_stream.sent_parts == (bytes + UIBUILD_LONG_DATA - 1u) / UIBUILD_LONG_DATA);
    tub_take_queue();
    /* On: an order before, the long batch, an order after it, a short batch after that. */
    const char *on = "NGBLON|1|ffffffffffffffffffffffffffffffff|1";
    assert(blane_receive(on, strlen(on)) == 1 && blane_armed());
    unsigned char call[40];
    memset(call, 7, sizeof(call));
    assert(uirep_push(UIREP_OP_LUA_CALL, call, 30));
    assert(uibuild_add_lua(1, payload, length, 0, &why));
    assert(uirep_push(UIREP_OP_LUA_CALL, call, 31)); /* closes the batch: its reference */
    assert(uibuild_stream.sent_parts == 1u && uibuild_stream.sent_bytes == bytes && uirep_queue_count == 3u);
    assert(uibuild_add_lua(1, payload, 20, 0, &why) && uibuild_flush("test")); /* short: one part */
    assert(uibuild_stream.sent_parts == 1u && uirep_queue_count == 4u);
    /* The reference waits for every client to hold the record; the orders pass it, the short batch waits
     * behind it. */
    assert(tub_lane_take(4000, seen, sizeof(seen), NULL) == 2u && !strcmp(seen, "67:30;67:31;"));
    assert(uirep_queue_count == 2u && !tub_lane_take(4001, seen, sizeof(seen), NULL));
    const uirep_event *head = &uirep_queue[uirep_queue_head % UIREP_QUEUE];
    unsigned char name[BLANE_ID], ref[UIBUILD_LANE_REF];
    assert(uirep_lane_ref(head, name) && !blane_ok(name));
    blane_hex(name, BLANE_ID, id);
    snprintf(text, sizeof(text), "NGBLOK|1|ffffffffffffffffffffffffffffffff|1|%s", id);
    assert(blane_receive(text, strlen(text)) == 1 && blane_ok(name));
    assert(tub_lane_take(4002, seen, sizeof(seen), ref) == 2u && !strncmp(seen, "80:25;80:", 9) &&
           !uirep_queue_count);
    tub_lane_receive(ref, payload, length, bytes);
    /* The same batch again (a re-Confirm): every client holds it, so its reference goes at once. */
    assert(uibuild_add_lua(1, payload, length, 0, &why) && uibuild_flush("test") && uirep_queue_count == 1u);
    assert(tub_lane_take(4003, seen, sizeof(seen), NULL) == 1u && !strcmp(seen, "80:25;"));
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        blane_free(&blane.records[i]);
    }
    memset(&blane, 0, sizeof(blane));
    uibuild_stream.enabled = saved_long;
    memcpy(secret, saved_secret, sizeof(secret));
    stats.slot = saved_slot;
    tub_take_queue();
    printf("UI build lane: a long batch as one reference, held until every client has it, orders pass it, "
           "the short batch behind it waits, the receiver's batch whole at its step, a re-Confirm at once\n");
}
#endif
#endif
/* ---- Build plot move hook (apply_build_plot_placement): local capture, epilogue reset, lockstep replay ---- */
static unsigned tub_plot_apply_calls, tub_plot_dtor_calls;
static uint64_t tub_plot_last_station, tub_plot_last_sector;
static uint8_t tub_plot_last_valid;
static int tub_plot_last_map_ok, tub_plot_last_holo_null;
static unsigned char tub_plot_last_box[UIBUILD_PLOT_BOX_BYTES];
static unsigned char tub_plot_last_xform[UIBUILD_PLOT_XFORM_BYTES];
static void tub_plot_apply_fake(void *behavior) {
    unsigned char *b = (unsigned char *)behavior;
    ++tub_plot_apply_calls;
    memcpy(&tub_plot_last_station, b + UIBUILD_PLOT_OFF_STATION, 8);
    memcpy(&tub_plot_last_sector, b + UIBUILD_PLOT_OFF_SECTOR, 8);
    tub_plot_last_valid = b[UIBUILD_PLOT_OFF_VALID];
    void *holo = NULL;
    memcpy(&holo, b + 0x10u, 8);
    tub_plot_last_holo_null = holo == NULL;
    void **map = (void **)(b + UIBUILD_PLOT_OFF_MAP);
    tub_plot_last_map_ok = map[0] == (void *)map && map[4] == (void *)map;
    memcpy(tub_plot_last_box, b + UIBUILD_PLOT_OFF_BOX, sizeof(tub_plot_last_box));
    memcpy(tub_plot_last_xform, b + UIBUILD_PLOT_OFF_XFORM, sizeof(tub_plot_last_xform));
    if (!tub_plot_last_valid || !tub_plot_last_station) {
        /* Mimic X4 epilogue (0xe0375e): clear station_id and sector_id without mutating simulation. */
        uint64_t z = 0;
        memcpy(b + UIBUILD_PLOT_OFF_STATION, &z, 8);
        memcpy(b + UIBUILD_PLOT_OFF_SECTOR, &z, 8);
    }
}
static void tub_plot_dtor_fake(void *map) {
    assert(map != NULL);
    ++tub_plot_dtor_calls;
}
static unsigned char tub_plot_player_faction[16], tub_plot_other_faction[16];
static void *tub_plot_owner_target;
static void *tub_plot_owner_fake(void *object) {
    return object == tub_components[3] ? tub_plot_owner_target : (void *)tub_plot_player_faction;
}
typedef void (*tub_sell_fn)(uint64_t, uint64_t);
/* Exercise the actual Lua entry. Only "0405" should ever appear as the payment on the wire. */
typedef struct {
    char ids[(UIBUILD_RECORDS_CAP + 1) * sizeof(uint64_t)];
    size_t size;
    int result;
    const char *error;
} tub_quote_args;
static tub_quote_args *tub_offer(void) {
    static tub_quote_args args;
    return &args;
}
static double tub_quote_number(lua_State *L, int index) {
    (void)L;
    assert(index == 1 || index == 3);
    return index == 1 ? 2 : 1;
}
static const char *tub_quote_text(lua_State *L, int index, size_t *length) {
    (void)L;
    assert(index == 2 || index == 4);
    *length = index == 2 ? 4 : tub_offer()->size;
    return index == 2 ? "0405" : tub_offer()->ids;
}
static void tub_quote_push(lua_State *L, double value) {
    (void)L;
    tub_offer()->result = value == 1;
}
static void tub_quote_reason(lua_State *L, const char *text, size_t n) {
    (void)L;
    const char *error = tub_offer()->error;
    assert(error && strlen(error) == n && !memcmp(text, error, n));
    tub_offer()->error = NULL;
}
static void tub_quote(const uint64_t *ids, unsigned count, const char *error) {
    __typeof__(p_lua_tonumber) number = p_lua_tonumber;
    __typeof__(p_lua_tolstring) string = p_lua_tolstring;
    __typeof__(p_lua_pushnumber) push = p_lua_pushnumber;
    __typeof__(p_lua_pushlstring) reason = p_lua_pushlstring;
    p_lua_tonumber = tub_quote_number;
    p_lua_tolstring = tub_quote_text;
    p_lua_pushnumber = tub_quote_push;
    p_lua_pushlstring = tub_quote_reason;
    tub_quote_args *args = tub_offer();
    args->size = count * sizeof(*ids);
    assert(args->size <= sizeof(args->ids));
    memcpy(args->ids, ids, args->size);
    args->error = error;
    args->result = -1;
    assert(lua_ui_build_add(NULL) == (error ? 2 : 1));
    assert(args->result == !error && !args->error);
    p_lua_tonumber = number;
    p_lua_tolstring = string;
    p_lua_pushnumber = push;
    p_lua_pushlstring = reason;
}
/* Replay the map payment followed by its actual ship IDs, without altering the fake
 * owner after a call. A second confirmation may arrive before X4 changes ownership. */
static void tub_sell_selection(uint64_t a, uint64_t b) {
    const uint64_t ids[] = {TUB_YARD, b ? b : a, a}; /* the hooks arrive in reverse order */
    tub_sell_fn sell = tub_entry("SellPlayerShip");
    tub_capture_phase(1);
    tub_quote(ids, b ? 3 : 2, NULL);
    sell(a, TUB_YARD);
    if (b) {
        sell(b, TUB_YARD);
    }
    tub_capture_phase(0);
    assert(uibuild_flush("test"));
    tub_take_queue();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
}
static void tub_test_sale_limits(void) {
    uint64_t many[UIBUILD_RECORDS_CAP + 1];
    for (unsigned i = 0; i <= UIBUILD_RECORDS_CAP; ++i) {
        many[i] = (UINT64_C(1) << 60) + i;
    }
    tub_quote(many, UIBUILD_RECORDS_MAX, NULL);
    assert(!uibuild_flush("missing") && !uirep_queue_count);
    tub_quote(many, UIBUILD_RECORDS_MAX + 1, "sale_limit");
#ifndef X4MP_RUST_UI_BUILD
    int was = uibuild_stream.enabled;
    uibuild_stream.enabled = 1;
    tub_quote(many, UIBUILD_RECORDS_CAP, NULL);
    assert(!uibuild_flush("missing") && !uirep_queue_count);
    tub_quote(many, UIBUILD_RECORDS_CAP + 1, "sale_limit");
    uibuild_stream.enabled = was;
#endif
}
static void tub_test_sale_capture(void) {
    const uint64_t ids[] = {TUB_YARD, TUB_FIRST, TUB_SHIP};
    tub_sell_fn sell = tub_entry("SellPlayerShip");
    const char *why = "";
    unsigned char credit[] = {7};
    tub_capture_phase(1);
    assert(!uibuild_open_records && !uirep_queue_count);
    tub_quote(ids, 1, "incomplete_sale");
    const uint64_t duplicate[] = {TUB_YARD, TUB_FIRST, TUB_FIRST};
    tub_quote(duplicate, 3, "incomplete_sale");
    sell(TUB_FIRST, TUB_YARD); /* no accepted payment */
    assert(!uibuild_open_records);
    /* A half-full batch of independent credits must survive both an early and a late refusal. */
    for (unsigned i = 0; i < UIBUILD_RECORDS_MAX / 2; ++i) {
        assert(uibuild_add_lua(2, credit, sizeof(credit), 1, &why));
    }
    pilot_slot saved_slots[2];
    memcpy(saved_slots, pilot_slots, sizeof(saved_slots));
    unsigned saved_count = pilot_slot_count;
    pilot_slot_count = 2;
    pilot_slots[0].object = NULL;
    pilot_slots[1].object = tub_components[3];
    for (unsigned i = 0; i < 2; ++i) {
        tub_quote(ids, 3, NULL);
        sell(ids[1 + i], ids[0]);
        sell(ids[2 - i], ids[0]);
        assert(uibuild_open_records == 2 && !uibuild_flush("partial") && !uibuild_open_records);
    }
    memcpy(pilot_slots, saved_slots, sizeof(saved_slots));
    pilot_slot_count = saved_count;
    tub_capture_phase(0);
    tub_take_queue();
    unsigned lua[UIBUILD_RECORDS_MAX], count = 0;
    assert(tub_apply(1, 550, lua, &count) == 1 && count == UIBUILD_RECORDS_MAX / 2);
    assert(!tub_calls[tub_claim("SellPlayerShip")] && !strstr(tub_rows, "lua2:0405"));
    tub_capture_phase(1);
    /* Wrong yard, replaced hull and a repeated row must all cancel the whole payment. */
    for (unsigned i = 0; i < 3; ++i) {
        tub_quote(ids, 3, NULL);
        sell(ids[1], ids[0]);
        sell(i == 0 ? ids[2] : i == 1 ? TUB_FIRST + 1 : ids[1], i == 0 ? TUB_YARD + 1 : ids[0]);
        assert(!uibuild_flush("wrong") && !uirep_queue_count);
    }
    /* Even an unexpected third call after both matches cancels the credit. */
    tub_quote(ids, 3, NULL);
    sell(ids[1], ids[0]);
    sell(ids[2], ids[0]);
    sell(ids[1], ids[0]);
    assert(!uibuild_flush("extra") && !uirep_queue_count);
    tub_test_sale_limits();
    char rows[2048];
    assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":SellPlayerShip:other_slot_ship") &&
           strstr(rows, ":SellPlayerShip:incomplete_sale"));
    tub_capture_phase(0);
}
static void tub_test_sale(void) {
    tub_plot_owner_target = tub_plot_player_faction;
    const unsigned sell = tub_claim("SellPlayerShip");
    tub_reset_counts();
    tub_test_sale_capture();
    tub_sell_selection(TUB_SHIP, 0);
    assert(tub_apply(1, 551, NULL, NULL) == 1 && strstr(tub_rows, "lua2:0405|SellPlayerShip|done|"));
    assert(tub_apply(2, 551, NULL, NULL) == 1 &&
           !strcmp(tub_rows, "SellPlayerShip skipped=already_sold|done|"));
    assert(tub_calls[sell] == 1);
    /* One stale hull invalidates the entire bulk payment, leaving the other hull free. */
    tub_sell_selection(TUB_FIRST, TUB_SHIP);
    assert(tub_apply(2, 551, NULL, NULL) == 1 &&
           !strcmp(tub_rows, "SellPlayerShip skipped=already_sold|done|"));
    tub_sell_selection(TUB_FIRST, 0);
    assert(tub_apply(2, 551, NULL, NULL) == 1 && strstr(tub_rows, "lua2:0405|SellPlayerShip|done|"));
    assert(tub_calls[sell] == 2);
    tub_plot_owner_target = tub_plot_other_faction;
    tub_sell_selection(TUB_SHIP, 0);
    assert(tub_apply(2, 552, NULL, NULL) == 1 && !strcmp(tub_rows, "SellPlayerShip skipped=owner|done|"));
    assert(tub_calls[sell] == 2);
    tub_plot_owner_target = tub_plot_player_faction;
    /* A sender now refuses duplicates. Still check a duplicate arriving from an older sender. */
    tub_sell_selection(TUB_SHIP, TUB_FIRST);
    const unsigned start = UIBUILD_PART_HEAD + UIBUILD_HEAD + UIBUILD_RECORD_HEAD + 2;
    assert(tub_wire_count == 1 && tub_wire[0].length > start);
    unsigned char *ship = tub_wire[0].data + start;
    unsigned size = UIBUILD_RECORD_HEAD + ship[3] + (ship[4] << 8);
    assert(ship[0] == 'N' && ship[1] == sell && start + 2 * size == tub_wire[0].length);
    memcpy(ship + size, ship, size);
    assert(tub_apply(2, 553, NULL, NULL) == 1 && strstr(tub_rows, "skipped=already_sold|done|"));
    assert(tub_calls[sell] == 2);
    tub_sell_selection(TUB_SHIP, TUB_FIRST);
    assert(tub_apply(2, 553, NULL, NULL) == 1 &&
           strstr(tub_rows, "lua2:0405|SellPlayerShip|SellPlayerShip|done|"));
    assert(tub_calls[sell] == 4);
    /* A failed credit does not authorize either hull or consume a reservation in this step. */
    tub_sell_selection(TUB_SHIP, TUB_FIRST);
    assert(tub_apply_credit(1, 554, NULL, NULL, 1) == 1 &&
           !strcmp(tub_rows, "lua2:0405|SellPlayerShip skipped=unpaid|SellPlayerShip skipped=unpaid|done|"));
    assert(tub_calls[sell] == 4);
    assert(tub_apply(2, 554, NULL, NULL) == 1 && tub_calls[sell] == 6);
    tub_reset_counts();
}
static void tub_test_plot_move(void) {
    void *(*saved_owner)(void *) = uitrade_owner_fn;
    void *saved_pf = *uitrade_player_faction();
    uibuild_plot_apply_fn saved_apply = uibuild_plot_original_test;
    uibuild_plot_dtor_fn saved_dtor = uibuild_plot_dtor_test;
    uitrade_owner_fn = tub_plot_owner_fake;
    *uitrade_player_faction() = (void *)tub_plot_player_faction;
    uibuild_plot_original_test = tub_plot_apply_fake;
    uibuild_plot_dtor_test = tub_plot_dtor_fake;

    __attribute__((aligned(16))) unsigned char behavior[UIBUILD_PLOT_BEHAVIOR_SIZE];
    unsigned char want_box[UIBUILD_PLOT_BOX_BYTES], want_xform[UIBUILD_PLOT_XFORM_BYTES];
    for (unsigned i = 0; i < sizeof(want_box); i++) {
        want_box[i] = (unsigned char)(0x20u + i);
    }
    for (unsigned i = 0; i < sizeof(want_xform); i++) {
        want_xform[i] = (unsigned char)(0x80u + i);
    }

    /* 1. valid == 0 in local UI phase: passes through to epilogue reset, nothing queued. */
    memset(behavior, 0, sizeof(behavior));
    {
        uint64_t st = 0x7003, sec = 0x7004;
        memcpy(behavior + UIBUILD_PLOT_OFF_STATION, &st, 8);
        memcpy(behavior + UIBUILD_PLOT_OFF_SECTOR, &sec, 8);
        behavior[UIBUILD_PLOT_OFF_VALID] = 0;
    }
    tub_plot_apply_calls = tub_plot_dtor_calls = 0;
    tub_plot_owner_target = (void *)tub_plot_player_faction;
    tub_capture_phase(1);
    uibuild_plot_hook(behavior);
    tub_capture_phase(0);
    assert(tub_plot_apply_calls == 1 && !tub_plot_last_valid && !uibuild_open_records);

    /* 2. valid == 1, owned station in local UI phase: captured into open batch, local station_id cleared
     *    before original epilogue runs (zero local simulation mutation). */
    memset(behavior, 0, sizeof(behavior));
    {
        uint64_t st = 0x7003, sec = 0x7004;
        memcpy(behavior + UIBUILD_PLOT_OFF_STATION, &st, 8);
        memcpy(behavior + UIBUILD_PLOT_OFF_SECTOR, &sec, 8);
        memcpy(behavior + UIBUILD_PLOT_OFF_BOX, want_box, sizeof(want_box));
        memcpy(behavior + UIBUILD_PLOT_OFF_XFORM, want_xform, sizeof(want_xform));
        behavior[UIBUILD_PLOT_OFF_VALID] = 1;
    }
    tub_plot_apply_calls = tub_plot_dtor_calls = 0;
    tub_capture_phase(1);
    uibuild_plot_hook(behavior);
    tub_capture_phase(0);
    assert(uibuild_open_records == 1 && tub_plot_apply_calls == 1 && tub_plot_last_station == 0 &&
           tub_plot_dtor_calls == 0);

    /* Flush, reassemble, and replay on two clients: both invoke apply_build_plot_placement with exact fields
     * and destroy the temporary +0x10c0 map via dtor. */
    assert(uibuild_flush("test"));
    tub_take_queue();
    uint64_t hash1 = 0;
    for (int client = 0; client < 2; client++) {
        tub_plot_apply_calls = tub_plot_dtor_calls = 0;
        tub_plot_last_station = tub_plot_last_sector = 0;
        tub_plot_last_valid = 0;
        tub_plot_last_map_ok = tub_plot_last_holo_null = 0;
        memset(tub_plot_last_box, 0, sizeof(tub_plot_last_box));
        memset(tub_plot_last_xform, 0, sizeof(tub_plot_last_xform));
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        uibuild_frame_tick = 0;
        assert(tub_apply(1, 505, NULL, NULL) == 1);
        assert(tub_plot_apply_calls == 1 && tub_plot_dtor_calls == 1);
        assert(tub_plot_last_station == 0x7003 && tub_plot_last_sector == 0x7004 && tub_plot_last_valid == 1);
        assert(tub_plot_last_map_ok && tub_plot_last_holo_null);
        assert(!memcmp(tub_plot_last_box, want_box, sizeof(want_box)));
        assert(!memcmp(tub_plot_last_xform, want_xform, sizeof(want_xform)));
        assert(strstr(tub_rows, "MoveBuildPlot|done|"));
        if (client == 0) {
            hash1 = uibuild_frame_hash;
        } else {
            assert(uibuild_frame_hash == hash1);
        }
    }

    /* 3. Unowned station at apply: skipped deterministically with skipped=owner. */
    tub_plot_owner_target = (void *)tub_plot_other_faction;
    tub_plot_apply_calls = tub_plot_dtor_calls = 0;
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(tub_apply(1, 506, NULL, NULL) == 1);
    assert(tub_plot_apply_calls == 0 && tub_plot_dtor_calls == 0 &&
           strstr(tub_rows, "MoveBuildPlot skipped=owner|done|"));

    /* 4. Unowned station at capture: refused, NOT queued, and still clears local station_id (never mutates!). */
    memset(behavior, 0, sizeof(behavior));
    {
        uint64_t st = 0x7003, sec = 0x7004;
        memcpy(behavior + UIBUILD_PLOT_OFF_STATION, &st, 8);
        memcpy(behavior + UIBUILD_PLOT_OFF_SECTOR, &sec, 8);
        memcpy(behavior + UIBUILD_PLOT_OFF_BOX, want_box, sizeof(want_box));
        memcpy(behavior + UIBUILD_PLOT_OFF_XFORM, want_xform, sizeof(want_xform));
        behavior[UIBUILD_PLOT_OFF_VALID] = 1;
    }
    tub_plot_apply_calls = 0;
    uibuild_ring_head = uibuild_ring_tail = 0;
    tub_capture_phase(1);
    uibuild_plot_hook(behavior);
    tub_capture_phase(0);
    assert(!uibuild_open_records && tub_plot_apply_calls == 1 && tub_plot_last_station == 0);
    {
        char ref[128];
        assert(uibuild_refusals_text(ref, sizeof(ref)) > 0 && strstr(ref, "MoveBuildPlot:owner"));
    }

    tub_test_sale(); /* Same fake owners and components as the plot. */
    uitrade_owner_fn = saved_owner;
    *uitrade_player_faction() = saved_pf;
    uibuild_plot_original_test = saved_apply;
    uibuild_plot_dtor_test = saved_dtor;
}

static void test_ui_build(void) {
    unsigned char *saved_base = pnat_base, *saved_image = image;
    DWORD saved_ui = ui_thread;
    uint64_t saved_issued = stats.issued, saved_stop = pilot_stop, saved_start = pstk_capture_start;
    int saved_capturing = pstk_capturing;
    unsigned saved_capture_slot = pstk_capture_slot, saved_families = uirep_families;
    uirep_fns saved_fn = uirep_fn;
    unsigned char *region =
            VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(region);
    tub_region = region;
    pnat_base = image = region;
    ui_thread = GetCurrentThreadId();
    memset(region, 0xcc, 0x4000);
    {
        void *map = tub_map_marker;
        memcpy(region + UIREP_MAP, &map, 8);
    }
    uirep_fn = (uirep_fns){.find = tub_find, .portable = tub_portable};
    tub_table_build();
    uiguard_tab = tub_table;
    uiguard_count = TUB_ENTRIES;
    uiguard_region = NULL;
    uiguard_installed = 0;
    uiguard_armed = 0;
    memset(uiguard_on, 0, sizeof(uiguard_on));
    uiguard_unclaim(NULL);
    uibuild_armed = 0;
    uirep_armed = 1;
    uirep_failed = 0;
    uirep_stopped = 0;
    uirep_replaying = 0;
    uirep_queue_head = uirep_queue_count = 0;
    uirep_refusal_head = uirep_refusal_tail = 0;
    pstk_capturing = 1;
    pstk_capture_start = 1;
    stats.issued = 10;
    pilot_stop = 100000;
    pstk_capture_slot = 1;
    rid_probe_frame = 0;
    pres_open = 0;
    render_rng_in_slot = 0;
    uirep_dispatch_depth = 0;
    /* Arming: what it needs. */
    uirep_families = UIREP_FAMILY_TRAVEL;
    assert(!uibuild_arm_using(0) && !strcmp(uibuild_arm_why, "needs_family"));
    uirep_families = UIBUILD_FAMILIES;
    assert(!uibuild_arm_using(0) && !strcmp(uibuild_arm_why, "needs_ui_guard"));
    uiguard_groups = 0;
    assert(uiguard_arm_using(1u << UIGUARD_G_FLIGHT)); /* the guard's groups do not select build or assets */
    tub_table[3].name = "NotPayBuildPlotSize";
    assert(!uibuild_arm_using(0) && !strcmp(uibuild_arm_why, "claim:PayBuildPlotSize"));
    tub_table[3].name = uibuild_claims[3].name;
    /* Another family's claim on one of the entries refuses the arming (and leaves nothing claimed); then the real one. */
    assert(uiguard_claim(uibuild_guard_of[0], test_ub_other_claim) && !uibuild_arm_using(0) &&
           !strncmp(uibuild_arm_why, "claim_taken:", 12));
    for (unsigned i = 0; i < UIGUARD_MAX; i++) {
        assert(uiguard_claim_by[i] != uibuild_claim_decide);
    }
    uiguard_unclaim(test_ub_other_claim);
    /* An entry an armed family covers with its own hook is never claimed (two patches at one entry). */
    tub_table[uibuild_guard_of[0]].covered = UIREP_FAMILY_BUILD;
    assert(!uibuild_arm_using(0) && !strncmp(uibuild_arm_why, "claim_covered:", 14));
    tub_table[uibuild_guard_of[0]].covered = 0;
    assert(uibuild_arm_using(0) && uibuild_armed &&
           uiguard_claim_by[uibuild_guard_of[0]] == uibuild_claim_decide);
    assert(uibuild_arm_using(0) && !uibuild_arm_using(1) && !strcmp(uibuild_arm_why, "rerun"));
    uibuild_fn.entry = NULL;
    uibuild_fn.plot_size = tub_get_size;
    uibuild_fn.plot_center = tub_get_center;
    /* The guard installs every claimed entry although its groups do not hold them; the unclaimed one stays as it was. */
    assert(uiguard_install() && uiguard_intact());
    uiguard_live = 1;
    for (unsigned i = 0; i < UIBUILD_CLAIMS; i++) {
        assert(uiguard_on[i] && region[tub_rva(i)] == 0xe9);
    }
    assert(!uiguard_on[UIBUILD_CLAIMS] && region[tub_rva(UIBUILD_CLAIMS)] == 0x48);
    /* Outside a local phase X4's function runs at once; nothing is captured. */
    tub_reset_counts();
    tub_capture_phase(0);
    assert(((tub_mod_fn)tub_entry("InstallShipMod"))(0x7002, "modx") == 1 &&
           tub_calls[tub_claim("InstallShipMod")] == 1 && !uibuild_open_records);
    /* ---- a ship purchase as menu_ship_configuration.lua's buttonConfirm makes it: money (a Lua record), the build task, its
     * transferred money with the token the menu got back. ---- */
    static uibuild_macro2 weapons[24];
    static char macros[24][40];
    for (unsigned i = 0; i < 24; i++) {
        snprintf(macros[i], sizeof(macros[i]), "weapon_gen_s_laser_%02u_mk1_macro", i % 6);
        weapons[i] = (uibuild_macro2){
                macros[i], "weapon", i, (unsigned char)(i & 1), {i % 3 ? "ammo_x_macro" : NULL, "default"}};
    }
    uibuild_group2 turrets[2] = {{"turret_a_macro", "..", "group_1", 2, 0, {NULL, "attackenemies"}},
                                 {"turret_b_macro", "..", "group_2", 4, 1, {"", ""}}};
    uibuild_ammo ammo[1] = {{"missile_a_macro", 8, 0}},
                 units[1] = {{"ship_gen_xs_cargodrone_empty_01_a_macro", 2, 1}};
    uibuild_software software[2] = {{"software_dockmk2"}, {"software_scannerlongrangemk1"}};
    uibuild_crewdata crew[1] = {{"service", 3, 0}};
    uibuild_loadout2 loadout = {0};
    loadout.weapons = weapons;
    loadout.nweapons = 24;
    loadout.turretgroups = turrets;
    loadout.nturretgroups = 2;
    loadout.ammo = ammo;
    loadout.nammo = 1;
    loadout.units = units;
    loadout.nunits = 1;
    loadout.software = software;
    loadout.nsoftware = 2;
    loadout.thruster = (uibuild_vmacro){"thruster_gen_s_allround_01_mk1_macro", 0};
    loadout.ncrew = 1;
    loadout.crew = crew;
    loadout.hascrewexperience = 1;
    uibuild_xfer2 added[2] = {{"service", 0x1111222233334444ULL, 1, 500}, {"marine", 0x5555ULL, 2, -7}};
    uibuild_xferinfo2 xfer = {0};
    xfer.added = added;
    xfer.nadded = 2;
    uibuild_typeid blacklists[1] = {{3, "sectortravel"}}, fightrules[2] = {{-1, "attack"}, {7, "defend"}};
    uibuild_task6info info = {blacklists, 1, fightrules, 2, NULL};
    /* What the stand-in sees when the menu's call runs as it is: the reference for the apply. */
    static char expected[8192];
    tub_reset_counts();
    ((tub_bt6_fn)tub_fns[0])(0x7001, 0, "ship_arg_s_scout_01_a_macro", &loadout, 120000, &xfer, 0,
                             "Probe One", &info);
    memcpy(expected, tub_seen[0], sizeof(expected));
    assert(strstr(expected, "m0:weapon_gen_s_laser_05_mk1_macro/weapon/23/1/ammo_x_macro/default"));
    tub_reset_counts();
    tub_capture_phase(1);
    uint64_t token = ((tub_bt6_fn)tub_entry("AddBuildTask6"))(0x7001, 0, "ship_arg_s_scout_01_a_macro",
                                                              &loadout, 120000, &xfer, 0, "Probe One", &info);
    assert((token & 0xffffffffff000000ULL) == UIBUILD_TOKEN && !tub_calls[0] && uibuild_open_records == 1);
    {
        const char *why = "";
        static const unsigned char money[3] = {1, 2, 3};
        /* a Lua record lands behind it; the money call came first in the menu, the test's order is the record's order */
        assert(uibuild_add_lua(1, money, 3, 0, &why) && uibuild_open_records == 2);
    }
    ((tub_money_fn)tub_entry("SetBuildTaskTransferredMoney"))(token, 120000);
    assert(uibuild_open_records == 3 && !tub_calls[1]);
    /* An unknown token is refused (nothing queued). */
    ((tub_money_fn)tub_entry("SetBuildTaskTransferredMoney"))(token + 1, 5);
    assert(uibuild_open_records == 3);
    {
        char rows[256];
        assert(uibuild_refusals_text(rows, sizeof(rows)) &&
               strstr(rows, ":SetBuildTaskTransferredMoney:token"));
    }
    unsigned strings = uibuild_open_strings;
    assert(strings >= 20 && strings < 32); /* 24 weapons, six macros: each once */
    /* Another family's event closes the batch first: the parts, then that event. */
    {
        unsigned char other[2] = {9, 9};
        tub_capture_phase(0);
        assert(uirep_push(UIREP_OP_LUA_CALL, other, 2));
    }
    assert(!uibuild_open_records && uirep_queue_count >= 3);
    tub_take_queue();
    {
        unsigned parts = 0;
        for (unsigned i = 0; i < tub_wire_count; i++) {
            if (tub_wire[i].op == UIBUILD_OP_PART) {
                assert(i == parts);
                ++parts;
            }
        }
        assert(parts >= 2 && tub_wire[tub_wire_count - 1].op == UIREP_OP_LUA_CALL);
        /* every part leaves in a tick whose blob also carries the slot's stock section: what the mux then gives this
         * section is 240 - 2 - (2 + PSTK_HEAD) - 2 bytes (a 200-byte part never left: the queue stood for good) */
        for (unsigned i = 0; i < parts; i++) {
            assert(tub_wire[i].length <= UIREP_EVENT_FIT &&
                   UIREP_HEAD + 2u + tub_wire[i].length <= 240u - 2u - (2u + PSTK_HEAD) - 2u);
        }
        assert(tub_wire[0].length == UIREP_EVENT_FIT); /* a full part is exactly what fits */
        /* the wire's section check accepts the parts, refuses a part without the families */
        const char *why = NULL;
        assert(uirep_event_ok(1, UIBUILD_OP_PART, tub_wire[0].data, tub_wire[0].length, &why));
        unsigned f = uirep_families;
        uirep_families = UIREP_FAMILY_TRAVEL;
        assert(!uirep_event_ok(1, UIBUILD_OP_PART, tub_wire[0].data, tub_wire[0].length, &why) &&
               !strcmp(why, "ui_build"));
        uirep_families = f;
        unsigned char bad[4] = {0, 3, 3, 0};
        assert(!uibuild_event_ok(1, UIBUILD_OP_PART, bad, 4, &why));
    }
    /* Client A and client B apply the same wire: the stand-ins see the menu's contents, the token is X4's build task ID. */
    uint64_t hashes[2];
    const uint64_t original_task = tub_bt6_answer;
    for (int client = 0; client < 2; client++) {
        tub_bt6_answer = client ? 20817 : 16962;
        tub_reset_counts();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        uibuild_frame_tick = 0;
        unsigned lua[8], lua_count = 0;
        assert(tub_apply(1, 500, lua, &lua_count) == 1);
        assert(tub_calls[0] == 1 && !strcmp(tub_seen[0], expected) && tub_calls[1] == 1 && lua_count == 1 &&
               lua[0] == 1);
        assert(!strcmp(tub_seen[1], client ? "5151;1d4c0;" : "4242;1d4c0;"));
        const char *detail = client ? "AddBuildTask6=20817|lua1:010203|SetBuildTaskTransferredMoney|done|"
                                    : "AddBuildTask6=16962|lua1:010203|SetBuildTaskTransferredMoney|done|";
        assert(strstr(tub_rows, detail));
        char frame[96];
        assert(uibuild_frame_text(500, frame, sizeof(frame)) && strstr(frame, "UIBUILD_1:500:1:"));
        hashes[client] = uibuild_frame_hash;
    }
    assert(hashes[0] == hashes[1] && hashes[0]);
    tub_bt6_answer = original_task;
    /* X4 answers 0 at the apply: the transferred money is skipped, the same everywhere; the receipt differs from the above. */
    tub_bt6_answer = 0;
    tub_reset_counts();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(tub_apply(1, 501, NULL, NULL) == 1 && tub_calls[0] == 1 && !tub_calls[1] &&
           strstr(tub_rows, "SetBuildTaskTransferredMoney skipped=depends"));
    assert(uibuild_frame_hash != hashes[0]);
    tub_bt6_answer = 0x4242;
    /* ---- a plot: ReserveBuildPlot (floats on the stack) answers 0, the PayBuildPlotSize(0) behind it takes the new plot ---- */
    tub_reset_counts();
    tub_capture_phase(1);
    float location[6] = {1.5f, -2.25f, 1e6f, 0.5f, 0, -0.125f}, size[3] = {4000, 4000, 4000},
          center[3] = {10, 20, 30};
    static char expected_reserve[8192];
    assert(((tub_reserve_fn)tub_entry("ReserveBuildPlot"))(0x7004, "player", "factory", location, 4000.0f,
                                                           5000.5f, -6000.25f) == 0);
    ((tub_pay_fn)tub_entry("PayBuildPlotSize"))(0, size, center);
    /* ExtendBuildPlot answers true; the PayBuildPlotSize right behind it is conditional and reads the size at the apply. */
    assert(((tub_extend_fn)tub_entry("ExtendBuildPlot"))(0x7003, size, center, 1) == 1);
    ((tub_pay_fn)tub_entry("PayBuildPlotSize"))(0x7003, center, center);
    ((tub_level_fn)tub_entry("SetStationModuleLoadoutLevel"))(0x7001, 0.625f);
    assert(uibuild_open_records == 5 && !tub_calls[2] && !tub_calls[3] && !tub_level_calls);
    tub_capture_phase(0);
    ((tub_reserve_fn)tub_fns[2])(0x7004, "player", "factory", location, 4000.0f, 5000.5f, -6000.25f);
    memcpy(expected_reserve, tub_seen[2], sizeof(expected_reserve));
    {
        float f[3] = {4000.0f, 5000.5f, -6000.25f};
        uint32_t b[3];
        memcpy(b, f, 12);
        char want[64];
        snprintf(want, sizeof(want), "F%08x;F%08x;F%08x;", b[0], b[1], b[2]);
        assert(strstr(expected_reserve, want) &&
               strstr(expected_reserve, "7004;'player';'factory';P3fc00000,c0100000,"));
    }
    tub_reset_counts();
    assert(uibuild_flush("test"));
    tub_take_queue();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(tub_apply(1, 502, NULL, NULL) == 1);
    assert(!strcmp(tub_seen[2], expected_reserve) && tub_calls[3] == 2 && tub_level_calls == 1 &&
           tub_level == 0.625f);
    {
        char want[160];
        uint32_t s0, s1, s2;
        memcpy(&s0, &tub_plot_size[0], 4);
        memcpy(&s1, &tub_plot_size[1], 4);
        memcpy(&s2, &tub_plot_size[2], 4);
        snprintf(want, sizeof(want), "7003;C%08x,%08x,%08x;", s0, s1, s2);
        assert(!strncmp(tub_seen[3], want, strlen(want)));
    } /* the second: sizes as X4 has them now */
    assert(strstr(
            tub_rows,
            "ReserveBuildPlot=28675|PayBuildPlotSize|ExtendBuildPlot=1|PayBuildPlotSize|SetStationModuleLoadoutLevel|done|"));
    /* The same batch where the extension fails at the apply: the payment behind it is skipped. */
    tub_extend_answer = 0;
    tub_reset_counts();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(tub_apply(1, 503, NULL, NULL) == 1 && tub_calls[3] == 1 &&
           strstr(tub_rows, "ExtendBuildPlot=0|PayBuildPlotSize skipped=condition"));
    tub_extend_answer = 1;
    /* ReserveBuildPlot answers 0 at the apply: its bound payment is skipped. */
    tub_plot_answer = 0;
    tub_reset_counts();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(tub_apply(1, 504, NULL, NULL) == 1 &&
           strstr(tub_rows, "ReserveBuildPlot=0|PayBuildPlotSize skipped=depends"));
    tub_plot_answer = 0x7003;
#ifdef X4_RUST_BRIDGE
    /* A slider drawn on before its first steps have landed (each step is an addition to the one before): the sizes to
     * reach go out, so each apply adds what is missing where the plot stands then, and never past X4's 20 km. */
    {
        static char status_text_out[512];
        float old_size[3], old_center[3], none[3] = {0, 0, 0}, up[3] = {0, 8000, 0}, more[3] = {0, 5000, 0};
        memcpy(old_size, tub_plot_size, 12);
        memcpy(old_center, tub_plot_center, 12);
        for (int i = 0; i < 3; i++) {
            tub_plot_size[i] = 4000;
            tub_plot_center[i] = 0;
        }
        x4plot_forget(); /* the resize further up was of the same station, and of a plot of another size */
        tub_reset_counts();
        tub_capture_phase(1);
        const float *const steps[3] = {up, up, more}; /* 2 km stand: 10, 18, 23 km */
        const float reached[3] = {8000, 16000, 16000}; /* the stand-in adds nothing: from 2 km each time */
        for (int i = 0; i < 3; i++) {
            tub_capture_phase(1);
            assert(((tub_extend_fn)tub_entry("ExtendBuildPlot"))(0x7003, steps[i], none, 1) == 1);
            tub_capture_phase(0);
            assert(uibuild_flush("test"));
            tub_take_queue();
            memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
            tub_reset_counts();
            assert(tub_apply(1, 505 + (unsigned)i, NULL, NULL) == 1 && strstr(tub_rows, "ExtendBuildPlot=1"));
            uint32_t bits;
            memcpy(&bits, &reached[i], 4);
            char want[64];
            snprintf(want, sizeof(want), "7003;C00000000,%08x,00000000;C00000000,00000000,00000000;", bits);
            assert(!strncmp(tub_seen[tub_claim("ExtendBuildPlot")], want, strlen(want)));
        }
        /* A plot that is too long already, 32 km up and 2 down, on a station that needs 3 km up: the menus show 18 and 2;
         * a wider plot puts the height right with it. */
        const float least[UIBUILD_HALVES] = {0, 3000, 0, 0, 0, 0}, wider[3] = {1000, 0, 0};
        float stands[UIBUILD_HALVES], shown[UIBUILD_HALVES];
        tub_plot_size[1] = 34000;
        tub_plot_center[1] = 15000;
        x4plot_forget();
        assert(uibuild_plot_stands(0x7003, stands) && stands[1] == 32000 && stands[4] == 2000);
        assert(x4plot_show(0x7003, stands, least, stats.issued, shown) == 2 && shown[1] == 18000 &&
               shown[4] == 2000);
        tub_capture_phase(1);
        assert(((tub_extend_fn)tub_entry("ExtendBuildPlot"))(0x7003, wider, none, 1) == 1);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(1, 508, NULL, NULL) == 1);
        assert(!strncmp(tub_seen[tub_claim("ExtendBuildPlot")],
                        "7003;C447a0000,c65ac000,00000000;C00000000,00000000,", 51));
        assert(uibuild_status(status_text_out, sizeof(status_text_out)) &&
               strstr(status_text_out, " plot_cut=1/1 "));
        memcpy(tub_plot_size, old_size, 12);
        memcpy(tub_plot_center, old_center, 12);
    }
#endif
    tub_test_plot_move();
    /* ---- crew: the exchange answers with X4's own answer to the same call as a query, the apply runs it for real ---- */
    tub_reset_counts();
    tub_capture_phase(1);
    uint64_t left[3] = {0xa1, 0xa2, 0xa3}, right[1] = {0xb1};
    tub_exchange_result res = ((tub_exchange_fn)tub_entry("PerformCrewExchange2"))(0x7001, 0x7002, left, 3,
                                                                                   right, 1, 0xa1, 0, 1, 0);
    assert(res.reason == tub_no_reason && tub_queries[tub_claim("PerformCrewExchange2")] == 1 &&
           !tub_calls[tub_claim("PerformCrewExchange2")]);
    uibuild_actor actor = {0, 0x7002, 0xcafe};
    const char *reason = ((tub_assign_fn)tub_entry("AssignHiredActor"))(&actor, 0x7001, "aipilot", NULL, 0);
    assert(reason == tub_no_reason && tub_queries[tub_claim("AssignHiredActor")] == 1);
    /* a query passes as it is (the menus ask to enable a button) */
    assert(((tub_take_fn)tub_entry("TakeShipFromInternalStorage"))(0x7002, 0, 1) == 1 &&
           tub_queries[tub_claim("TakeShipFromInternalStorage")] == 1);
    uibuild_xfer reassigned[2] = {{"marine", 0x51, 1}, {NULL, 0x52, 2}};
    ((tub_reassign_fn)tub_entry("ReassignPeople"))(0x7001, reassigned, 2);
    assert(((tub_take_fn)tub_entry("TakeShipFromInternalStorage"))(0x7002, 1, 0) == 1 &&
           tub_queries[tub_claim("TakeShipFromInternalStorage")] == 2);
    assert(uibuild_open_records == 4);
    tub_capture_phase(0);
    static char expected_ex[8192], expected_as[8192], expected_re[8192];
    {
        tub_exchange_result r2 = ((tub_exchange_fn)tub_fns[tub_claim("PerformCrewExchange2")])(
                0x7001, 0x7002, left, 3, right, 1, 0xa1, 0, 1, 0);
        (void)r2;
    }
    memcpy(expected_ex, tub_seen[tub_claim("PerformCrewExchange2")], sizeof(expected_ex));
    ((tub_assign_fn)tub_fns[tub_claim("AssignHiredActor")])(&actor, 0x7001, "aipilot", NULL, 0);
    memcpy(expected_as, tub_seen[tub_claim("AssignHiredActor")], sizeof(expected_as));
    ((tub_reassign_fn)tub_fns[tub_claim("ReassignPeople")])(0x7001, reassigned, 2);
    memcpy(expected_re, tub_seen[tub_claim("ReassignPeople")], sizeof(expected_re));
    assert(strstr(expected_ex, "N3:a1,a2,a3,;N1:b1,;a1;0;b1;k0;") &&
           strstr(expected_as, "G0/7002/cafe;7001;'aipilot';'(null)';k0;") &&
           strstr(expected_re, "R2:marine/51/1,(null)/52/2,;"));
    tub_reset_counts();
    assert(uibuild_flush("test"));
    tub_take_queue();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    assert(tub_apply(1, 505, NULL, NULL) == 1);
    assert(!strcmp(tub_seen[tub_claim("PerformCrewExchange2")], expected_ex) &&
           !strcmp(tub_seen[tub_claim("AssignHiredActor")], expected_as) &&
           !strcmp(tub_seen[tub_claim("ReassignPeople")], expected_re));
    assert(strstr(
            tub_rows,
            "PerformCrewExchange2=ok|AssignHiredActor=ok|ReassignPeople|TakeShipFromInternalStorage=1|done|"));
    /* ---- boarding (the map's boarding context): the operation, an attacker with its marines per tier (two arrays, one
     * count after both), the start; captured, every client runs the same calls with the same arrays ---- */
    {
        tub_reset_counts();
        tub_capture_phase(1);
        uint32_t amounts[3] = {2, 1, 0};
        int32_t skills[3] = {20, 40, 60};
        assert(((tub_board_op_fn)tub_entry("CreateBoardingOperation"))(0x7001, "player", 30, 60) == 1);
        assert(((tub_board_attacker_fn)tub_entry("AddAttackerToBoardingOperation"))(
                       0x7001, 0x7002, "player", "boardingaction", amounts, skills, 3) == 1);
        assert(((tub_board_start_fn)tub_entry("StartBoardingOperation"))(0x7001, "player") == 1);
        assert(uibuild_open_records == 3 && !tub_calls[tub_claim("CreateBoardingOperation")] &&
               !tub_calls[tub_claim("StartBoardingOperation")]);
        tub_capture_phase(0);
        static char want_create[8192], want_add[8192], want_start[8192];
        ((tub_board_op_fn)tub_fns[tub_claim("CreateBoardingOperation")])(0x7001, "player", 30, 60);
        memcpy(want_create, tub_seen[tub_claim("CreateBoardingOperation")], sizeof(want_create));
        ((tub_board_attacker_fn)tub_fns[tub_claim("AddAttackerToBoardingOperation")])(
                0x7001, 0x7002, "player", "boardingaction", amounts, skills, 3);
        memcpy(want_add, tub_seen[tub_claim("AddAttackerToBoardingOperation")], sizeof(want_add));
        ((tub_board_start_fn)tub_fns[tub_claim("StartBoardingOperation")])(0x7001, "player");
        memcpy(want_start, tub_seen[tub_claim("StartBoardingOperation")], sizeof(want_start));
        assert(strstr(want_create, "7001;'player';1e;3c;") &&
               strstr(want_add, "7001;7002;'player';'boardingaction';W3:2,1,0,;w3:20,40,60,;") &&
               strstr(want_start, "7001;'player';"));
        tub_reset_counts();
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        const int armed_was = mpp_armed;
        mpp_armed = 1;
        mpp_expect_count = 0;
        mpp_expect_pushed = mpp_expect_dropped = 0;
        assert(tub_apply(1, 506, NULL, NULL) == 1);
        assert(mpp_expect_count == 1 && mpp_expect_slots[0] == 1);
        assert(mpp_expect_pushed == 1 && !mpp_expect_dropped);
        assert(!strcmp(tub_seen[tub_claim("CreateBoardingOperation")], want_create) &&
               !strcmp(tub_seen[tub_claim("AddAttackerToBoardingOperation")], want_add) &&
               !strcmp(tub_seen[tub_claim("StartBoardingOperation")], want_start));
        assert(strstr(
                tub_rows,
                "CreateBoardingOperation=1|AddAttackerToBoardingOperation=1|StartBoardingOperation=1|done|"));
        /* The low byte is false. Remove this create while preserving the previous caller. */
        tub_reset_counts();
        tub_capture_phase(1);
        tub_board_answer = 256;
        assert(((tub_board_op_fn)tub_entry("CreateBoardingOperation"))(28673, "player", 30, 60) == 1);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        assert(tub_apply(1, 508, NULL, NULL) == 1 && strstr(tub_rows, "CreateBoardingOperation=0|"));
        assert(mpp_expect_count == 1 && mpp_expect_slots[0] == 1);
        assert(mpp_expect_pushed == 2 && mpp_expect_dropped == 1);
        tub_board_answer = 257;
        mpp_expect_count = 0;
        mpp_expect_pushed = mpp_expect_dropped = 0;
        mpp_armed = armed_was;
        /* an attacker with no marines: empty arrays and a 0 count */
        tub_reset_counts();
        tub_capture_phase(1);
        assert(((tub_board_attacker_fn)tub_entry("UpdateAttackerOfBoardingOperation"))(
                       0x7001, 0x7002, "player", "boardingaction", NULL, NULL, 0) == 1);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(1, 507, NULL, NULL) == 1 &&
               strstr(tub_seen[tub_claim("UpdateAttackerOfBoardingOperation")], "W0:;w0:;"));
    }
    /* ---- slot rules: mods from the inventory, slot 1 only; factions mode, slot 1 only ---- */
    pstk_capture_slot = 2;
    tub_reset_counts();
    tub_capture_phase(1);
    assert(((tub_mod_fn)tub_entry("InstallWeaponMod"))(0x7002, "mod_weapon_damage_01_mk1") == 0 &&
           !uibuild_open_records);
    ((tub_dismantle_fn)tub_entry("DismantleShipMod"))(0x7002);
    assert(!uibuild_open_records);
    assert(((tub_paint_fn)tub_entry("InstallPaintMod"))(0x7002, "paintmod_0001", 1) == 0 &&
           !uibuild_open_records);
    assert(((tub_paint_fn)tub_entry("InstallPaintMod"))(0x7002, "paintmod_0001", 0) == 1 &&
           uibuild_open_records == 1);
    {
        char rows[512];
        assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":InstallWeaponMod:inventory") &&
               strstr(rows, ":DismantleShipMod:inventory") && strstr(rows, ":InstallPaintMod:inventory"));
    }
    assert(!tub_calls[tub_claim("InstallWeaponMod")] && !tub_calls[tub_claim("InstallPaintMod")]);
    tub_capture_phase(0);
    assert(uibuild_flush("test"));
    tub_take_queue();
    /* slot 2's default paint runs everywhere; a slot 1 batch with an inventory mod applied as slot 2's is skipped */
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    tub_reset_counts();
    assert(tub_apply(2, 506, NULL, NULL) == 1 && tub_calls[tub_claim("InstallPaintMod")] == 1);
    pstk_capture_slot = 1;
    tub_capture_phase(1);
    ((tub_mod_fn)tub_entry("InstallShipMod"))(0x7002, "modx");
    tub_capture_phase(0);
    assert(uibuild_flush("test"));
    tub_take_queue();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    tub_reset_counts();
    assert(tub_apply(2, 507, NULL, NULL) == 1 && !tub_calls[tub_claim("InstallShipMod")] &&
           strstr(tub_rows, "InstallShipMod skipped=inventory"));
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    tub_reset_counts();
    assert(tub_apply(1, 508, NULL, NULL) == 1 && tub_calls[tub_claim("InstallShipMod")] == 1);
    /* With missions per player slot 2's inventory mods are its own: applied inside slot 2's scope (entered before X4's
     * function, left after it); slot 1's run without one; a scope that cannot be entered or left stops the replay. */
    {
        const int m = mpp_armed;
        const LONG64 scopes = uibuild_own_scopes;
        mpp_armed = 1;
        uibuild_own_enter = tub_own_enter;
        uibuild_own_leave = tub_own_leave;
        tub_own_log[0] = 0;
        tub_own_fail = 0;
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(2, 509, NULL, NULL) == 1 && tub_calls[tub_claim("InstallShipMod")] == 1);
        assert(!strcmp(tub_own_log, "e2:0;l2:1;") &&
               uibuild_own_scopes == scopes + 1); /* the call ran between them */
        tub_own_log[0] = 0;
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(1, 510, NULL, NULL) == 1 && !tub_own_log[0]);
        tub_own_fail = 1;
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(2, 511, NULL, NULL) < 0 && strstr(tub_rows, "stop:ui_build_inventory_scope") &&
               !tub_calls[tub_claim("InstallShipMod")]);
        tub_own_fail = 2;
        tub_own_log[0] = 0;
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(2, 512, NULL, NULL) < 0 && strstr(tub_rows, "stop:ui_build_inventory_scope") &&
               tub_calls[tub_claim("InstallShipMod")] == 1);
        tub_own_fail = 0;
        mpp_armed = m;
        uibuild_own_enter = NULL;
        uibuild_own_leave = NULL;
    }
    /* AddBuildTask6 with a non-empty paintmod ware requires the slot's own inventory scope on slot 2+, just like
     * InstallPaintMod(useinventory=1); without paint (NULL or ""), slot 2 can build without mpp_armed. */
    {
        uibuild_task6info painted = {NULL, 0, NULL, 0, "paintmod_0048"};
        uibuild_task6info empty_paint = {NULL, 0, NULL, 0, ""};
        pstk_capture_slot = 2;
        tub_capture_phase(1);
        assert(((tub_bt6_fn)tub_entry("AddBuildTask6"))(0x7001, 0, "m", &loadout, 100, &xfer, 0, "P2",
                                                        &painted) == 0 &&
               !uibuild_open_records);
        {
            char rows[512];
            assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":AddBuildTask6:inventory"));
        }
        assert(((tub_bt6_fn)tub_entry("AddBuildTask6"))(0x7001, 0, "m", &loadout, 100, &xfer, 0, "P2",
                                                        &empty_paint) != 0 &&
               uibuild_open_records == 1);
        /* SetPaintModLocked is captured and replayed for slot 2. */
        typedef void (*tub_lock_fn)(uint64_t, unsigned char);
        ((tub_lock_fn)tub_entry("SetPaintModLocked"))(0x7002, 1);
        assert(uibuild_open_records == 2);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(2, 513, NULL, NULL) == 1 && tub_calls[tub_claim("AddBuildTask6")] == 1 &&
               tub_calls[tub_claim("SetPaintModLocked")] == 1 &&
               !strcmp(tub_seen[tub_claim("SetPaintModLocked")], "7002;b1;"));
        /* With mpp_armed, AddBuildTask6 with paint enters and leaves slot 2's own scope. */
        const int m = mpp_armed;
        const LONG64 scopes = uibuild_own_scopes;
        mpp_armed = 1;
        uibuild_own_enter = tub_own_enter;
        uibuild_own_leave = tub_own_leave;
        tub_own_log[0] = 0;
        tub_own_fail = 0;
        tub_capture_phase(1);
        assert(((tub_bt6_fn)tub_entry("AddBuildTask6"))(0x7001, 0, "m", &loadout, 100, &xfer, 0, "P2",
                                                        &painted) != 0 &&
               uibuild_open_records == 1);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(2, 514, NULL, NULL) == 1 && tub_calls[tub_claim("AddBuildTask6")] == 1 &&
               !strcmp(tub_own_log, "e2:0;l2:0;") && uibuild_own_scopes == scopes + 1);
        mpp_armed = m;
        uibuild_own_enter = NULL;
        uibuild_own_leave = NULL;
    }
    uibuild_factions = 1;
    pstk_capture_slot = 2;
    tub_capture_phase(1);
    ((tub_dismantle_fn)tub_entry("RemoveBuildStorage"))(0x7001);
    assert(!uibuild_open_records);
    {
        const char *why = "";
        static const unsigned char name[2] = {4, 5};
        /* Unscoped repair signal (id=4) is refused in factions mode; rename (id=3) is allowed unconditionally
         * for slot 2+ (ownership enforced via K.other_ship) and runs with scope=0 at apply. */
        assert(!uibuild_add_lua(4, name, 2, 0, &why) && !strcmp(why, "factions"));
        assert(!uibuild_add_lua(4, name, 2, 1, &why) && !strcmp(why, "factions")); /* needs trade family */
        assert(uibuild_add_lua(3, name, 2, 0, &why) && uibuild_open_records == 1);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        assert(tub_apply(2, 509, NULL, NULL) == 1 && strstr(tub_rows, "lua3:0405|done|"));
        /* With the trade family armed, scoped repair signal (id=4) is accepted and runs in slot 2's faction scope. */
        uirep_families |= UIREP_FAMILY_TRADE;
        tub_capture_phase(1);
        assert(uibuild_add_lua(4, name, 2, 1, &why) && uibuild_open_records == 1);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        assert(tub_apply(2, 509, NULL, NULL) == 1 && strstr(tub_rows, "lua4:0405|done|"));
        uirep_families &= ~UIREP_FAMILY_TRADE;
        tub_capture_phase(1);
    }
    pstk_capture_slot = 1;
    ((tub_dismantle_fn)tub_entry("RemoveBuildStorage"))(0x7001);
    assert(uibuild_open_records == 1);
    tub_capture_phase(0);
    assert(uibuild_flush("test"));
    tub_take_queue();
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    tub_reset_counts();
    assert(tub_apply(2, 509, NULL, NULL) == 1 && strstr(tub_rows, "RemoveBuildStorage skipped=factions"));
    uibuild_factions = 0;
    /* own companies: station construction, ship purchase/upgrade/repair/sale, ship claim/storage,
     * equipment/paint mods, crew, and boarding all run in the slot's faction scope. */
    {
        static const char *const scoped[] = {"AddBuildTask6",
                                             "SetBuildTaskTransferredMoney",
                                             "ClaimShip",
                                             "SellPlayerShip",
                                             "PutShipIntoStorage",
                                             "TakeShipFromInternalStorage",
                                             "RequestShipFromInternalStorage2",
                                             "InstallWeaponMod",
                                             "InstallEngineMod",
                                             "InstallShieldMod",
                                             "InstallGroupedWeaponMod",
                                             "InstallShipMod",
                                             "InstallPaintMod",
                                             "SetPaintModLocked",
                                             "DismantleWeaponMod",
                                             "DismantleEngineMod",
                                             "DismantleShieldMod",
                                             "DismantleGroupedWeaponMod",
                                             "DismantleShipMod",
                                             "PerformCrewExchange2",
                                             "AssignHiredActor",
                                             "ReassignPeople",
                                             "RemovePerson",
                                             "ReleasePersonFromCrewTransfer",
                                             UIBUILD_PLAN_CLAIM,
                                             "RemoveBuildStorage",
                                             "CreateBoardingOperation",
                                             "AddAttackerToBoardingOperation",
                                             "StartBoardingOperation",
                                             "AbortBoardingOperation",
                                             "SetFleetUnitLoadout"};
        for (unsigned i = 0; i < sizeof(scoped) / sizeof(*scoped); i++) {
            int found = 0;
            for (unsigned c = 0; c < UIBUILD_CLAIMS; c++) {
                if (!strcmp(uibuild_claims[c].name, scoped[i])) {
                    found = 1;
                    assert(uibuild_claim_scoped(&uibuild_claims[c]));
                }
            }
            assert(found);
        }
    }
    /* The loadout of a lost ship that waits to be built again: X4's map of the fleets holds one of the player's and
     * one of another company's. */
    {
        enum { OURS = 0x40007, THEIRS = 0x80009, NOBODYS = 0x40099 };
        typedef void (*tub_unit_fn)(uint64_t, const char *, const uibuild_loadout2 *);
        static char own_faction[64], other_faction[64];
        const tub_unit_fn carry = (tub_unit_fn)tub_entry("SetFleetUnitLoadout");
        void *const saved_faction = *uitrade_player_faction();
        uint64_t units[2] = {OURS, THEIRS};
        unsigned char head[UIFAC_FLEET_UNITS_END + 8] = {0}, nodes[2][sizeof(head)] = {{0}};
        for (unsigned i = 0; i < 2; i++) {
            const void *link[] = {i ? nodes[0] : head, NULL, i ? NULL : nodes[1]};
            const void *fleet[] = {i ? other_faction : own_faction, units + i, units + i + 1};
            memcpy(nodes[i], link, sizeof(link));
            memcpy(nodes[i] + UIFAC_FLEET_COMPANY, fleet, sizeof(fleet));
        }
        unsigned char *first = nodes[0], *map = head;
        memcpy(head + UIFAC_N_LEFT, &first, 8);
        memcpy(head + UIFAC_N_KEY, &first, 8);
        *uitrade_player_faction() = own_faction;
        pstk_capture_slot = 1;
        tub_capture_phase(1);
        carry(OURS, "m", &loadout); /* no fleet at all */
        assert(!uibuild_open_records);
        memcpy(region + UIFAC_FLEETS, &map, 8);
        carry(NOBODYS, "m", &loadout);
        carry(OURS, NULL, &loadout);
        assert(!uibuild_open_records);
        {
            char rows[512];
            assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":SetFleetUnitLoadout:unmapped"));
        }
        carry(OURS, "m", &loadout);
        carry(THEIRS, "m", &loadout);
        assert(uibuild_open_records == 2);
        tub_capture_phase(0);
        assert(uibuild_flush("test"));
        tub_take_queue();
        const unsigned claim = tub_claim("SetFleetUnitLoadout");
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(1, 515, NULL, NULL) == 1 && tub_calls[claim] == 1 &&
               !strncmp(tub_seen[claim], "40007;'m';", 10) &&
               strstr(tub_rows, "SetFleetUnitLoadout skipped=owner"));
        /* Built before the call ran: gone, the same everywhere. */
        units[0] = NOBODYS;
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(1, 516, NULL, NULL) == 1 && !tub_calls[claim] &&
               strstr(tub_rows, "SetFleetUnitLoadout skipped=gone"));
        memset(region + UIFAC_FLEETS, 0, 8);
        *uitrade_player_faction() = saved_faction;
    }
    /* ---- refusals: unmapped components, a batch too long, a full queue ---- */
    tub_capture_phase(1);
    ((tub_dismantle_fn)tub_entry("RemoveBuildStorage"))(0x9999);
    assert(!uibuild_open_records);
    {
        char rows[256];
        assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":RemoveBuildStorage:unmapped"));
    }
    static uibuild_macro2 many[255];
    static char long_macros[255][64];
    for (unsigned i = 0; i < 255; i++) {
        snprintf(long_macros[i], sizeof(long_macros[i]), "macro_%03u_with_a_long_name_that_is_unique_xx", i);
        many[i] = (uibuild_macro2){long_macros[i], "engine", i, 0, {NULL, NULL}};
    }
    uibuild_loadout2 huge = {0};
    huge.engines = many;
    huge.nengines = 255;
    assert(((tub_bt6_fn)tub_entry("AddBuildTask6"))(0x7001, 0, "m", &huge, 1, &xfer, 0, NULL, NULL) == 0 &&
           !uibuild_open_records);
    {
        char rows[256];
        assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":AddBuildTask6:"));
    }
    ((tub_dismantle_fn)tub_entry("RemoveBuildStorage"))(0x7001);
    {
        unsigned saved_count = uirep_queue_count;
        uirep_queue_count = UIREP_QUEUE; /* the replay's queue is full */
        tub_capture_phase(0);
        assert(!uibuild_flush("test") && !uibuild_open_records);
        uirep_queue_count = saved_count;
        char rows[256];
        assert(uibuild_refusals_text(rows, sizeof(rows)) && strstr(rows, ":batch:queue_full"));
    }
    /* ---- the apply: a torn batch is dropped everywhere, a malformed one stops; gone and mismatched references ---- */
    tub_capture_phase(1);
    ((tub_bt6_fn)tub_entry("AddBuildTask6"))(0x7001, 0, "ship_arg_s_scout_01_a_macro", &loadout, 120000,
                                             &xfer, 0, "Probe One", &info);
    tub_capture_phase(0);
    assert(uibuild_flush("test"));
    tub_take_queue();
    assert(tub_wire_count >= 2);
    {
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        const char *why = NULL;
        assert(uibuild_part(1, tub_wire[1].data, tub_wire[1].length, &why) == -1 &&
               !strcmp(why, "torn")); /* a middle part without its start */
        why = NULL;
        assert(uibuild_part(1, tub_wire[0].data, tub_wire[0].length, &why) == 0);
        tub_event e = tub_wire[0];
        e.data[0] ^= 1;
        e.data[1] = 1;
        why = NULL;
        assert(uibuild_part(1, e.data, e.length, &why) == -1); /* another batch's sequence */
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        e = tub_wire[0];
        e.data[UIBUILD_PART_HEAD] = 9;
        why = NULL; /* version 9 */
        for (unsigned i = 0; i < tub_wire_count; i++) {
            int r = uibuild_part(1, i ? tub_wire[i].data : e.data, i ? tub_wire[i].length : e.length, &why);
            if (i + 1 < tub_wire_count) {
                assert(r == 0);
            } else {
                assert(r == -2 && !strcmp(why, "ui_build_batch"));
            }
        }
    }
    tub_salt = 1;
    memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
    tub_reset_counts(); /* another object has the container's ID here: gone, the same everywhere */
    assert(tub_apply(1, 510, NULL, NULL) == 1 && !tub_calls[0] &&
           strstr(tub_rows, "AddBuildTask6 skipped=gone"));
    tub_salt = 0;
    {
        unsigned char saved[0x100];
        memcpy(saved, tub_components[1], 0x100); /* the container is gone: skipped, the same everywhere */
        uirep_fn.find = NULL;
        memset(uibuild_rx_slot, 0, sizeof(uibuild_rx_slot));
        tub_reset_counts();
        assert(tub_apply(1, 511, NULL, NULL) == 1 && !tub_calls[0] &&
               strstr(tub_rows, "AddBuildTask6 skipped=gone"));
        uirep_fn.find = tub_find;
        memcpy(tub_components[1], saved, 0x100);
    }
    /* Another player's ship (0x7003 is slot 2's; manual test of 0.24.0): a claim that names it as a
     * component is refused at capture on slot 1's client (nothing runs, nothing queued) and skipped at
     * the apply (uibuild_step: the same test); on slot 2's client it is the own ship. A container that
     * is no slot's ship passes. */
    {
        pilot_slot saved_slots[2];
        memcpy(saved_slots, pilot_slots, sizeof(saved_slots));
        unsigned saved_count = pilot_slot_count;
        pilot_slot_count = 2;
        pilot_slots[0].object = NULL;
        pilot_slots[1].object = tub_components[3];
        const uibuild_claim *sell = &uibuild_claims[tub_claim("SellPlayerShip")];
        uint64_t a[UIBUILD_ARGS] = {0x7001, 0x7003};
        assert(uibuild_other_ship(sell, a, 1) && !uibuild_other_ship(sell, a, 2));
        a[1] = 0x7002;
        assert(!uibuild_other_ship(sell, a, 1));
        unsigned records = uibuild_open_records;
        tub_reset_counts();
        tub_capture_phase(1);
        pstk_capture_slot = 1;
        assert(((tub_mod_fn)tub_entry("InstallShipMod"))(0x7003, "modx") == 0 &&
               !tub_calls[tub_claim("InstallShipMod")] && uibuild_open_records == records);
        {
            char rows[256];
            assert(uibuild_refusals_text(rows, sizeof(rows)) &&
                   strstr(rows, ":InstallShipMod:other_slot_ship"));
        }
        tub_capture_phase(0);
        /* Crew claims (a player's report, 18 Dec: captains could not be reassigned). Coop: refused only while
         * another player holds a post on the ship; slot 2's ship stays its ship after its player left it. Own
         * companies: another player's ship stays refused; a ship of no slot is X4's owner check. */
        {
            const uibuild_claim *fire = &uibuild_claims[tub_claim("RemovePerson")];
            const uibuild_claim *hire = &uibuild_claims[tub_claim("AssignHiredActor")];
            const uint64_t ship1 = a[0], ship2 = a[1], ship3 = ship2 + 1; /* slot 1's, no slot's, slot 2's */
            uint64_t on3[UIBUILD_ARGS] = {ship3, 5}, on2[UIBUILD_ARGS] = {ship2, 5};
            uint64_t on1[UIBUILD_ARGS] = {ship1, 5}, to3[UIBUILD_ARGS] = {51, ship3};
            unsigned char **tub_post = tub_posts();
            pilot_slots[0].object = tub_components[1];
            memset(tub_post, 0, (PILOT_SLOTS + 1) * sizeof(*tub_post));
            uirep_post_ship_test = tub_post_ship;
            /* coop, slot 2's player left its ship: slot 1 crews it; a sale stays refused */
            assert(!uibuild_other_ship(fire, on3, 1) && !uibuild_other_ship(hire, to3, 1));
            a[1] = ship3;
            assert(uibuild_other_ship(sell, a, 1));
            /* slot 2's player sits in it: refused for slot 1, its own post for slot 2 */
            tub_post[2] = tub_components[3];
            assert(uibuild_other_ship(fire, on3, 1) && uibuild_other_ship(hire, to3, 1));
            assert(!uibuild_other_ship(fire, on3, 2) && !uibuild_other_ship(hire, to3, 2));
            /* slot 2's player at the helm of a ship of no slot: that one refused, its old ship free */
            tub_post[2] = tub_components[2];
            assert(uibuild_other_ship(fire, on2, 1) && !uibuild_other_ship(fire, on3, 1));
            /* own companies, nobody at a post: slot 2's own second ship passes, slot 1's ship is refused */
            tub_post[2] = NULL;
            uibuild_factions = 1;
            assert(!uibuild_other_ship(fire, on2, 2) && uibuild_other_ship(fire, on1, 2));
            assert(uibuild_other_ship(fire, on3, 1) && !uibuild_other_ship(fire, on1, 1));
            uibuild_factions = 0;
            uirep_post_ship_test = NULL;
        }
        memcpy(pilot_slots, saved_slots, sizeof(saved_slots));
        pilot_slot_count = saved_count;
    }
    /* A float the menu passes in a register position is read from the saved xmm (frame - 0x40 + 16*i). */
    {
        uint64_t frame_block[24] = {0};
        float v = 3.5f;
        memcpy((unsigned char *)&frame_block[8] - 0x40 + 16, &v, 4);
        uint32_t bits = uibuild_xmm(&frame_block[8], 1), want = 0;
        memcpy(&want, &v, 4);
        assert(bits == want);
    }
    /* Orders of many ships: a full batch must not part a ship's order from its payment. */
    {
        static const unsigned ships[] = {15, 16, 40};
        uibuild_loadout2 bare = {0};
        int paid = 1;
        for (unsigned i = 0; i < sizeof(ships) / sizeof(*ships); i++) {
            paid &= tub_orders(ships[i], &bare, &xfer);
        }
#ifndef X4MP_RUST_UI_BUILD
        uibuild_stream.enabled = 1; /* long batches: 255 records, real loadouts */
        static const unsigned many[] = {100, 127, 128, 130, 170, 200, 255, 300};
        for (unsigned i = 0; i < sizeof(many) / sizeof(*many); i++) {
            paid &= tub_orders(many[i], &loadout, &xfer);
        }
        uibuild_stream.enabled = 0;
#endif
        assert(paid);
    }
#ifndef X4MP_RUST_UI_BUILD
    assert(uibuild_stream.pairs); /* orders that began the next batch with their payment */
    tub_fill();
#ifndef X4MP_RUST_UI_REPLAY
    tub_lane();
#endif
#endif
    /* ---- after the window everything is X4's again ---- */
    uirep_stopped = 1;
    tub_reset_counts();
    tub_capture_phase(1);
    ((tub_dismantle_fn)tub_entry("RemoveBuildStorage"))(0x7001);
    assert(tub_calls[tub_claim("RemoveBuildStorage")] == 1 && !uibuild_open_records);
    tub_capture_phase(0);
    uirep_stopped = 0;
    {
        char status[512];
        assert(uibuild_status(status, sizeof(status)) && strstr(status, "ui_build=armed families=3000"));
    }
    uiguard_uninstall();
    assert(uiguard_restored);
    if (uiguard_region) {
        VirtualFree(uiguard_region, 0, MEM_RELEASE);
        uiguard_region = NULL;
    }
    uiguard_unclaim(NULL);
    memset(uibuild_claim_at, 0, sizeof(uibuild_claim_at));
    uibuild_armed = 0;
    uiguard_armed = 0;
    uiguard_live = 0;
    uiguard_installed = 0;
    uiguard_groups = 0;
    uiguard_tab = uiguard_table;
    uiguard_count = UIGUARD_ENTRIES;
    uirep_armed = 0;
    uirep_families = saved_families;
    uirep_fn = saved_fn;
    uirep_queue_head = uirep_queue_count = 0;
    uibuild_fn.plot_size = uibuild_fn.plot_center = NULL;
    pnat_base = saved_base;
    image = saved_image;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    pilot_stop = saved_stop;
    pstk_capture_start = saved_start;
    pstk_capturing = saved_capturing;
    pstk_capture_slot = saved_capture_slot;
    VirtualFree(region, 0, MEM_RELEASE);
    printf("UI build families verified on stand-ins: %u claims through the guard's hook, batches, parts, two clients\n",
           (unsigned)UIBUILD_CLAIMS);
}
/* The pinned image: every claim is an FFI entry of the generated guard table, in the group the families expect; the pins. */
static void test_ui_build_native_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    for (unsigned c = 0; c < UIBUILD_CLAIMS; c++) {
        unsigned found = 0;
        for (unsigned i = 0; i < UIGUARD_ENTRIES; i++) {
            if (uiguard_table[i].kind == UIGUARD_FFI &&
                !strcmp(uiguard_table[i].name, uibuild_claims[c].name)) {
                ++found;
                const uiguard_entry *e = &uiguard_table[i];
                const char *k = strchr(uibuild_claims[c].spec, 'k');
                assert(k ? e->checkonly == (int)(k - uibuild_claims[c].spec) : e->checkonly < 0);
                assert((uibuild_claims[c].ret == UIBUILD_RET_STRUCT_REASON) ==
                       (e->ret == UIGUARD_RET_STRUCT));
                assert(!e->covered); /* no other replay family captures below these */
            }
        }
        assert(found == 1);
    }
    assert(uibuild_pins());
    X4P(UIBUILD_PLOT_SIZE + 0x20)[0] ^= 1;
    assert(!uibuild_pins() && pin_failed_rva == UIBUILD_PLOT_SIZE);
    X4P(UIBUILD_PLOT_SIZE + 0x20)[0] ^= 1;
    X4P(UIBUILD_PLOT_APPLY + 0x10)[0] ^= 1;
    assert(!uibuild_pins() && pin_failed_rva == UIBUILD_PLOT_APPLY);
    X4P(UIBUILD_PLOT_APPLY + 0x10)[0] ^= 1;
    X4P(UIBUILD_PLOT_MAP_DTOR + 0x10)[0] ^= 1;
    assert(!uibuild_pins() && pin_failed_rva == UIBUILD_PLOT_MAP_DTOR);
    X4P(UIBUILD_PLOT_MAP_DTOR + 0x10)[0] ^= 1;
    assert(uibuild_pins());
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("UI build families verified on the pinned image: %u claims, pins\n", (unsigned)UIBUILD_CLAIMS);
}
