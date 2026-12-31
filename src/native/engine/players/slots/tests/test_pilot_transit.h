/* A player 2..N's gates on its own client (players/slots/pilot_transit.h): the gate pass's player test notes the passing ship
 * when it is this client's own slot's, X4's answer unchanged; the next UI frame in the scope runs X4's player branch
 * (the player's ship, the external view, the controlled ship, its cockpit, the cockpit effect) for slots 2, 3 and 8;
 * outside the scope nothing; the site by CAS, the tick check, a fault. */
static unsigned char *tptran_player_ship, *tptran_controlled, *tptran_cockpit;
static unsigned tptran_fx_calls, tptran_ship_calls;
static unsigned char tptran_external_answer;
static void *tptran_fx_on;
static void **tptran_player_ship_fn(void *unused, void **out) {
    (void)unused;
    tptran_ship_calls++;
    *out = tptran_player_ship;
    return out;
}
static void **tptran_controlled_fn(void *entity, void **out) {
    (void)entity;
    *out = tptran_controlled;
    return out;
}
static void **tptran_cockpit_fn(void *ship, void **out) {
    *out = ship == tptran_controlled ? tptran_cockpit : NULL;
    return out;
}
static unsigned char tptran_external_fn(void) {
    return tptran_external_answer;
}
static void tptran_fx_fn(void *cockpit) {
    tptran_fx_calls++;
    tptran_fx_on = cockpit;
}
static void tptran_fault_fn(void *cockpit) {
    (void)cockpit;
    *(volatile int *)(uintptr_t)8 = 1;
}
static void test_pilot_transit(void) {
    static unsigned char ships[9][0x80], other[0x80], cockpits[9][0x40], player[0x300], universe[0x400];
    const unsigned saved_slot = pres_slot;
    const LONG saved_open = pres_open;
    pslot_slot saved[PILOT_SLOTS + 1];
    memcpy(saved, pslots, sizeof(saved));
    for (unsigned k = 1; k <= 8; k++) {
        uint64_t id = 0x3f100u + k;
        memset(ships[k], 0, sizeof(ships[k]));
        memcpy(ships[k] + 8, &id, 8);
    }
    {
        uint64_t id = 0x3f1ffu;
        memset(other, 0, sizeof(other));
        memcpy(other + 8, &id, 8);
    }
    {
        void *p = player;
        memset(universe, 0, sizeof(universe));
        memcpy(universe + PTRAN_PLAYER, &p, 8);
    }
    unsigned char *universe_at = universe;
    ptran_fn.player_ship = tptran_player_ship_fn;
    ptran_fn.controlled = tptran_controlled_fn;
    ptran_fn.cockpit = tptran_cockpit_fn;
    ptran_fn.external = tptran_external_fn;
    ptran_fn.fx = tptran_fx_fn;
    ptran_fn.universe_at = (unsigned char *)&universe_at;
    ptran_reset();
    ptran_on = 1;
    ptran_installed = 1;
    const unsigned slots[3] = {2, 3, 8};
    for (unsigned j = 0; j < 3; j++) {
        const unsigned k = slots[j];
        void *answer = NULL;
        pres_slot = k;
        memset(&pslots[k], 0, sizeof(pslots[k]));
        pslots[k].seated = 1;
        pslots[k].player = player;
        pslots[k].ship = ships[k];
        tptran_player_ship = ships[1]; /* X4's answer outside the scope: slot 1's ship */
        /* another ship through the gate: X4's answer, nothing noted */
        tptran_ship_calls = 0;
        assert(ptran_gate_test(NULL, &answer, other) == &answer && answer == ships[1] &&
               tptran_ship_calls == 1 && !ptran_pending);
        /* slot 1's ship (X4's own test is its own): nothing noted */
        assert(ptran_gate_test(NULL, &answer, ships[1]) == &answer && !ptran_pending);
        /* slot k's ship: X4's answer unchanged, its ID noted */
        answer = NULL;
        assert(ptran_gate_test(NULL, &answer, ships[k]) == &answer && answer == ships[1] &&
               (uint64_t)ptran_pending == 0x3f100u + k);
        /* outside the scope: kept for the next frame in it */
        InterlockedExchange(&pres_open, 0);
        tptran_fx_calls = 0;
        ptran_scope_pass();
        assert(!tptran_fx_calls && ptran_pending);
        /* in the scope: X4's player is slot k's, the camera in the cockpit: the cockpit effect on slot k's cockpit, once */
        InterlockedExchange(&pres_open, 1);
        tptran_player_ship = ships[k];
        tptran_controlled = ships[k];
        tptran_cockpit = cockpits[k];
        tptran_external_answer = 0;
        const LONG64 effects = ptran_effects;
        ptran_scope_pass();
        assert(tptran_fx_calls == 1 && tptran_fx_on == cockpits[k] && ptran_effects == effects + 1 &&
               !ptran_pending);
        ptran_scope_pass();
        assert(tptran_fx_calls == 1); /* nothing noted: nothing */
        /* the camera in an external view: X4 gives none */
        ptran_gate_test(NULL, &answer, ships[k]);
        tptran_external_answer = 1;
        {
            const LONG64 external = ptran_external;
            ptran_scope_pass();
            assert(tptran_fx_calls == 1 && ptran_external == external + 1);
        }
        tptran_external_answer = 0;
        /* the player's ship in the scope is another one than the noted (slot k left it before the frame): none */
        ptran_gate_test(NULL, &answer, ships[k]);
        tptran_player_ship = other;
        {
            const LONG64 others = ptran_other;
            ptran_scope_pass();
            assert(tptran_fx_calls == 1 && ptran_other == others + 1);
        }
        /* a ship without a cockpit: none, counted */
        ptran_gate_test(NULL, &answer, ships[k]);
        tptran_player_ship = ships[k];
        tptran_cockpit = NULL;
        {
            const LONG64 others = ptran_other;
            ptran_scope_pass();
            assert(tptran_fx_calls == 1 && ptran_other == others + 1);
        }
        tptran_cockpit = cockpits[k];
        /* not seated (dead, in transit): nothing noted */
        pslots[k].seated = 0;
        ptran_gate_test(NULL, &answer, ships[k]);
        assert(!ptran_pending);
        pslots[k].seated = 1;
        InterlockedExchange(&pres_open, 0);
    }
    /* client 1 never notes; the module off notes nothing */
    tptran_player_ship = ships[1];
    pres_slot = 1;
    {
        void *answer = NULL;
        ptran_gate_test(NULL, &answer, ships[1]);
        assert(!ptran_pending && answer == ships[1]);
    }
    pres_slot = 2;
    ptran_installed = 0;
    {
        void *answer = NULL;
        ptran_gate_test(NULL, &answer, ships[2]);
        assert(!ptran_pending && answer == ships[1]);
    }
    ptran_installed = 1;
    {
        char row[160];
        assert(ptran_status(row, sizeof(row)) && !strcmp(row, " transit=1/1/12/12/3/3/6/0"));
    }
    /* a fault in X4's effect: the module off on this client (the site back), why gate_fault; the session goes on */
    {
        unsigned char *const block = VirtualAlloc(NULL, 0x10000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(block);
        unsigned char *const region = block - 0x5ce000u;
        unsigned char *const saved_base = pnat_base;
        unsigned char *const saved_page = ptran_page;
        pnat_base = region;
        ptran_page = NULL;
        ptran_installed = 0;
        unsigned char original[5];
        ptran_original(original);
        memcpy(region + PTRAN_GATE_SITE, original, 5);
        assert(((PTRAN_GATE_SITE + 4u) & ~15u) == (PTRAN_GATE_SITE & ~15u));
        assert(ptran_install() && ptran_installed && ptran_page && ptran_check());
        {
            int32_t rel;
            memcpy(&rel, region + PTRAN_GATE_SITE + 1, 4);
            assert(region[PTRAN_GATE_SITE] == 0xe8 && region + PTRAN_GATE_SITE + 5 + rel == ptran_page);
            assert(!memcmp(ptran_page, "\x4c\x8b\xc7\xff\x25\0\0\0\0", 9));
            void *to = NULL;
            memcpy(&to, ptran_page + 9, 8);
            assert(to == (void *)ptran_gate_test);
        }
        region[PTRAN_GATE_SITE + 2] ^= 1;
        assert(!ptran_check() && !strcmp(ptran_check_why, "gate_site_lost"));
        region[PTRAN_GATE_SITE + 2] ^= 1;
        ptran_check_why = "-";
        assert(ptran_check());
        pslots[2].seated = 1;
        pslots[2].player = player;
        pslots[2].ship = ships[2];
        {
            void *answer = NULL;
            ptran_gate_test(NULL, &answer, ships[2]);
        }
        InterlockedExchange(&pres_open, 1);
        tptran_player_ship = ships[2];
        tptran_controlled = ships[2];
        tptran_cockpit = cockpits[2];
        ptran_fn.fx = tptran_fault_fn;
        ptran_scope_pass();
        assert(ptran_faults == 1 && !ptran_installed && !strcmp(ptran_why, "gate_fault") &&
               !memcmp(region + PTRAN_GATE_SITE, original, 5) && ptran_check());
        InterlockedExchange(&pres_open, 0);
        /* the site not X4's: refused */
        region[PTRAN_GATE_SITE] = 0xcc;
        ptran_why = "-";
        assert(!ptran_install() && !ptran_installed && !strcmp(ptran_why, "site"));
        VirtualFree(ptran_page, 0, MEM_RELEASE);
        ptran_page = saved_page;
        pnat_base = saved_base;
        VirtualFree(block, 0, MEM_RELEASE);
    }
    ptran_on = 0;
    ptran_installed = 0;
    ptran_reset();
    memset(&ptran_fn, 0, sizeof(ptran_fn));
    memcpy(pslots, saved, sizeof(saved));
    pres_slot = saved_slot;
    InterlockedExchange(&pres_open, saved_open);
    printf("pilot transit: the gate pass's player test noted for slot k's ship only (slots 2, 3, 8), X4's cockpit effect in the scope, the external view, another ship, no cockpit, not seated, client 1, off, the site, fault tests PASS\n");
}
/* X4's place behind the damage call as it stands in 0xee1a50: its registers and its frame, then the patched seven
 * bytes. The call that comes here stands for X4's frame below its rsp, so X4's [rsp+0x44] is 8 lower. */
typedef struct {
    unsigned char *ship, *field, *frame; /* rdi, r12, rbp */
    uint64_t shield;                     /* the byte at [rsp+0x44] */
    double *now;                         /* rbx + r14 */
    uint64_t rax, hull_zero;             /* in: X4's rax; out: rax behind it, and what X4's je would see */
    float strength;                      /* xmm11 */
} tptran_hurt;
__attribute__((naked)) static void tptran_field_x4(__attribute__((unused)) void *place,
                                                   __attribute__((unused)) tptran_hurt *at) {
    __asm__ volatile("pushq %rbp\n\tpushq %rbx\n\tpushq %rdi\n\tpushq %r12\n\tpushq %r14\n\tpushq %r15\n\t"
                     "subq $0x60, %rsp\n\tmovaps %xmm11, 0x48(%rsp)\n\tmovq %rdx, %r15\n\t"
                     "movq (%r15), %rdi\n\tmovq 8(%r15), %r12\n\tmovq 16(%r15), %rbp\n\t"
                     "movb 24(%r15), %al\n\tmovb %al, 0x3c(%rsp)\n\tmovl $0x300, %ebx\n\t"
                     "movq 32(%r15), %r14\n\tsubq %rbx, %r14\n\tmovss 56(%r15), %xmm11\n\tmovq 40(%r15), %rax\n\t"
                     "callq *%rcx\n\tmovq %rax, 40(%r15)\n\tsete %al\n\tmovzbl %al, %eax\n\tmovq %rax, 48(%r15)\n\t"
                     "movaps 0x48(%rsp), %xmm11\n\taddq $0x60, %rsp\n\t"
                     "popq %r15\n\tpopq %r14\n\tpopq %r12\n\tpopq %rdi\n\tpopq %rbx\n\tpopq %rbp\n\tretq\n\t");
}
/* The two moves of 0x3ca1b0 behind its look-up: what goes to SpawnEffect in rdx, 0 when r8 differs. */
__attribute__((naked)) static uint64_t tptran_fx_x4(__attribute__((unused)) void *place,
                                                    __attribute__((unused)) uint64_t found) {
    __asm__ volatile("subq $0x28, %rsp\n\tmovq %rdx, %rax\n\tcallq *%rcx\n\txorl %eax, %eax\n\t"
                     "cmpq %rdx, %r8\n\tcmoveq %rdx, %rax\n\taddq $0x28, %rsp\n\tretq\n\t");
}
static uint64_t tptran_field_seen; /* the effect X4's maker would start with, by the patched moves */
static void *tptran_field_place;
static void tptran_field_fx(void *target) {
    tptran_fx_calls++;
    tptran_fx_on = target;
    tptran_field_seen = tptran_fx_x4(tptran_field_place, 0x7a7eu);
}
static unsigned char tptran_field_is_class(void *c, int cls) {
    return cls == X4_COMPONENT_CLASS_SHIP && *(uint32_t *)((unsigned char *)c + 0x90) == 1u;
}
static unsigned char tptran_field_inside;
static unsigned char tptran_field_drawn(void *part, int view) {
    (void)part;
    return view == 0 && tptran_field_inside;
}
/* A field hurts ships: only the one this client's own player is in is noted, on its seat or on foot, for players 2, 3 and
 * 8; the hull's effect before the shield's; the field's own delays by its strength; the effect once, in the cockpit or on
 * the ship seen from outside; a field without an effect, the cockpit gone, a fault; the two places given back. */
static void test_pilot_transit_field(void) {
    static void *ship_vt[X4_SLOT_COMPONENT_IS_CLASS + 1], *part_vt[6];
    static unsigned char ships[2][0x100], room[0x100], player[0x300], field[0x1200], frame[0x2a0], cockpit[0x100];
    const unsigned saved_slot = pres_slot;
    const LONG saved_open = pres_open;
    pslot_slot saved[PILOT_SLOTS + 1];
    memcpy(saved, pslots, sizeof(saved));
    unsigned char *const saved_base = pnat_base, *const saved_page = ptran_page;
    /* X4's code from 0x3ca000 to 0xee2000: the three places alone */
    unsigned char *const block = VirtualAlloc(NULL, 0xb20000u, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(block);
    unsigned char *const region = block - 0x3ca000u;
    unsigned char gate[5];
    pnat_base = region;
    ptran_page = NULL;
    ptran_original(gate);
    memcpy(region + PTRAN_GATE_SITE, gate, 5);
    memcpy(region + PTRAN_FIELD_SITE, ptran_field_original, 7);
    memcpy(region + PTRAN_FX_SITE, ptran_fx_original, 6);
    assert(((PTRAN_FIELD_SITE + 6u) & ~15u) == (PTRAN_FIELD_SITE & ~15u) &&
           ((PTRAN_FX_SITE + 5u) & ~15u) == (PTRAN_FX_SITE & ~15u));
    ship_vt[X4_SLOT_COMPONENT_IS_CLASS] = (void *)tptran_field_is_class;
    part_vt[5] = (void *)tptran_field_drawn;
    void *part_object = part_vt, *part = &part_object, *hull_effect = ships, *shield_effect = room, *up;
    for (unsigned i = 0; i < 2; i++) {
        const uint64_t id = 0x3f200u + i;
        void *vt = ship_vt;
        memset(ships[i], 0, sizeof(ships[i]));
        memcpy(ships[i], &vt, 8);
        memcpy(ships[i] + 8, &id, 8);
        ships[i][0x90] = 1;
    }
    {
        void *vt = ship_vt;
        memset(room, 0, sizeof(room));
        memcpy(room, &vt, 8);
        up = ships[0];
        memcpy(room + 0x70, &up, 8); /* the bridge in the ship */
        up = room;
        memset(player, 0, sizeof(player));
        memcpy(player + 0x70, &up, 8); /* the player on the bridge */
        memcpy(cockpit + 0x58, &part, 8);
    }
    const double delays[2] = {1.5, 2.5};
    memset(field, 0, sizeof(field));
    memcpy(field + PTRAN_FIELD_HULL, &hull_effect, 8);
    memcpy(field + PTRAN_FIELD_SHIELD, &shield_effect, 8);
    memcpy(field + PTRAN_FIELD_DELAYS, delays, 16);
    ptran_fn.fx = tptran_field_fx;
    ptran_fn.player_ship = tptran_player_ship_fn;
    ptran_field_occupied = tptran_player_ship_fn;
    ptran_field_cockpit = tptran_controlled_fn;
    ptran_reset();
    ptran_on = 1;
    ptran_installed = 0;
    /* X4's code not as read: the gate's part alone, the row says so */
    ptran_field_ready = 0;
    assert(ptran_install() && ptran_installed && !ptran_field_in && ptran_check() &&
           !memcmp(region + PTRAN_FIELD_SITE, ptran_field_original, 7));
    ptran_uninstall();
    ptran_field_ready = 1;
    /* one place taken by somebody else: neither */
    region[PTRAN_FIELD_SITE] = 0xcc;
    assert(ptran_install() && !ptran_field_in && !memcmp(region + PTRAN_FX_SITE, ptran_fx_original, 6));
    ptran_uninstall();
    region[PTRAN_FIELD_SITE] = 0x80;
    assert(ptran_install() && ptran_field_in && ptran_check());
    DWORD old;
    assert(VirtualProtect(region + (PTRAN_FIELD_SITE & ~0xfffu), 0x1000, PAGE_EXECUTE_READWRITE, &old) &&
           VirtualProtect(region + (PTRAN_FX_SITE & ~0xfffu), 0x1000, PAGE_EXECUTE_READWRITE, &old));
    region[PTRAN_FIELD_SITE + 7] = region[PTRAN_FX_SITE + 6] = 0xc3; /* the test's way back out of X4's code */
    tptran_field_place = region + PTRAN_FX_SITE;
    double now = 100.0;
    tptran_hurt hit = {ships[0], field, frame, 0, &now, 0x1234567890u, 9, 1.0f};
#define TPTRAN_HIT(who, hull, shield_, strength_)                                                        \
    do {                                                                                                 \
        hit.ship = (who);                                                                                \
        frame[0x298] = (hull);                                                                           \
        hit.shield = (shield_);                                                                          \
        hit.strength = (strength_);                                                                      \
        hit.rax = 0x1234567890u;                                                                         \
        tptran_field_x4(region + PTRAN_FIELD_SITE, &hit);                                                \
        assert(hit.rax == 0x1234567890u && hit.hull_zero == !(hull));                                    \
    } while (0)
    const unsigned slots[3] = {2, 3, 8};
    for (unsigned j = 0; j < 3; j++) {
        const unsigned k = slots[j];
        const LONG64 hits = ptran_field_hits, held = ptran_field_held;
        pres_slot = k;
        memset(&pslots[k], 0, sizeof(pslots[k]));
        pslots[k].player = player; /* on foot on the bridge: X4 asks for the ship above, not for a seat */
        tptran_player_ship = ships[0];
        tptran_controlled = cockpit;
        tptran_field_inside = 1;
        tptran_fx_calls = 0;
        now += 100.0;
        TPTRAN_HIT(ships[1], 1, 1, 1.0f); /* somebody else's ship */
        TPTRAN_HIT(ships[0], 0, 0, 1.0f); /* no damage came through */
        assert(ptran_field_hits == hits && !ptran_field_ship);
        TPTRAN_HIT(ships[0], 1, 1, 1.0f);
        assert(ptran_field_hits == hits + 1 && ptran_field_ship == 0x3f200);
        ptran_field_pass(); /* outside the scope: kept */
        assert(!tptran_fx_calls && ptran_field_ship);
        InterlockedExchange(&pres_open, 1);
        ptran_field_pass();
        assert(tptran_fx_calls == 1 && tptran_fx_on == cockpit && tptran_field_seen == (uint64_t)(uintptr_t)hull_effect &&
               !ptran_fx_wanted);
        ptran_field_pass();
        assert(tptran_fx_calls == 1 && tptran_fx_x4(tptran_field_place, 0x55u) == 0x55u); /* the gate's own again */
        now += 1.0; /* full strength: every 1.5 s */
        TPTRAN_HIT(ships[0], 1, 0, 1.0f);
        assert(ptran_field_held == held + 1 && !ptran_field_ship);
        now += 0.6;
        TPTRAN_HIT(ships[0], 0, 1, 0.0f); /* the shield's; at the rim the next only after 2.5 s */
        tptran_field_inside = 0;
        ptran_field_pass(); /* seen from outside: on the ship */
        assert(tptran_fx_calls == 2 && tptran_fx_on == ships[0] &&
               tptran_field_seen == (uint64_t)(uintptr_t)shield_effect);
        now += 2.4;
        TPTRAN_HIT(ships[0], 0, 1, 0.0f);
        assert(ptran_field_held == held + 2);
        now += 0.2;
        TPTRAN_HIT(ships[0], 0, 1, 0.0f);
        tptran_controlled = NULL; /* the player left before the picture: nothing, and no delay for the next */
        ptran_field_pass();
        assert(tptran_fx_calls == 2 && ptran_field_gone == j + 1);
        TPTRAN_HIT(ships[0], 0, 1, 0.0f);
        tptran_controlled = cockpit;
        ptran_field_pass();
        assert(tptran_fx_calls == 3);
        now -= 90.0; /* an older world was loaded */
        TPTRAN_HIT(ships[0], 1, 0, 1.0f);
        ptran_field_pass();
        assert(tptran_fx_calls == 4);
        InterlockedExchange(&pres_open, 0);
    }
    now += 100.0;
    memset(field + PTRAN_FIELD_HULL, 0, 8);
    TPTRAN_HIT(ships[0], 1, 1, 1.0f); /* a hull hit of a field without a hull effect: X4 shows none */
    assert(!ptran_field_ship && ptran_field_none == 1);
    memcpy(field + PTRAN_FIELD_HULL, &hull_effect, 8);
    pres_slot = 1; /* player 1: X4's own */
    TPTRAN_HIT(ships[0], 1, 1, 1.0f);
    assert(!ptran_field_ship);
    pres_slot = 2;
    {
        char row[200];
        assert(ptran_row(row, sizeof(row)) &&
               !strcmp(row, " transit=1/1/0/0/0/0/0/0 field=1/22/3/9/6/1/3/0"));
    }
    region[PTRAN_FX_SITE + 1] ^= 1;
    assert(!ptran_check() && !strcmp(ptran_check_why, "field_site_lost"));
    region[PTRAN_FX_SITE + 1] ^= 1;
    ptran_check_why = "-";
    TPTRAN_HIT(ships[0], 1, 1, 1.0f);
    InterlockedExchange(&pres_open, 1);
    ptran_fn.fx = tptran_fault_fn;
    ptran_field_pass(); /* a fault in X4's maker: the field's part ends on this client, the gate's goes on */
    assert(ptran_field_faults == 1 && !ptran_field_in && ptran_installed && ptran_check() && !ptran_fx_wanted);
    InterlockedExchange(&pres_open, 0);
    ptran_uninstall();
    assert(!memcmp(region + PTRAN_FIELD_SITE, ptran_field_original, 7) &&
           !memcmp(region + PTRAN_FX_SITE, ptran_fx_original, 6) && !memcmp(region + PTRAN_GATE_SITE, gate, 5));
#undef TPTRAN_HIT
    VirtualFree(ptran_page, 0, MEM_RELEASE);
    VirtualFree(block, 0, MEM_RELEASE);
    ptran_page = saved_page;
    pnat_base = saved_base;
    ptran_on = ptran_installed = ptran_field_ready = 0;
    ptran_field_hits = ptran_field_shown = ptran_field_outside = ptran_field_held = ptran_field_none = 0;
    ptran_field_gone = ptran_field_faults = 0;
    ptran_field_occupied = ptran_field_cockpit = NULL;
    ptran_reset();
    memset(&ptran_fn, 0, sizeof(ptran_fn));
    memcpy(pslots, saved, sizeof(saved));
    pres_slot = saved_slot;
    InterlockedExchange(&pres_open, saved_open);
    printf("pilot transit field: the own player's ship only (slots 2, 3, 8), hull before shield, the field's delays, cockpit or ship, X4's registers and compare kept, places given back PASS\n");
}
static void test_pilot_transit_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    unsigned count = nt.FileHeader.NumberOfSections;
    assert(fread(sections, sizeof(*sections), count, f) == count);
    static unsigned char bytes[0x420];
    for (unsigned i = 0; i < PTRAN_PIN_COUNT; i++) {
        assert(test_pnat_file_bytes(f, sections, count, ptran_pin_table[i].rva, ptran_pin_table[i].size,
                                    bytes) &&
               hash_ok(bytes, ptran_pin_table[i].size, ptran_pin_table[i].sha));
    }
    for (unsigned i = 0; i < sizeof(ptran_field_pins) / sizeof(*ptran_field_pins); i++) {
        assert(test_pnat_file_bytes(f, sections, count, ptran_field_pins[i].rva, ptran_field_pins[i].size, bytes) &&
               hash_ok(bytes, ptran_field_pins[i].size, ptran_field_pins[i].sha));
    }
    assert(test_pnat_file_bytes(f, sections, count, PTRAN_FIELD_SITE, 7, bytes) &&
           !memcmp(bytes, ptran_field_original, 7));
    assert(test_pnat_file_bytes(f, sections, count, PTRAN_FX_SITE, 6, bytes) && !memcmp(bytes, ptran_fx_original, 6));
/* the player test: call 0x9f7b30 (the passing ship in rdi compared with its answer), IsExternalViewActive, X4's player
 * (Universe+0x230), its controlled ship 0x55b150, the cockpit 0x7cf7c0, the effect 0x3ca1b0 */
#define TPTRAN_CALL(site, target)                                                               \
    do {                                                                                        \
        int32_t r_;                                                                             \
        assert(test_pnat_file_bytes(f, sections, count, (site), 5, bytes) && bytes[0] == 0xe8); \
        memcpy(&r_, bytes + 1, 4);                                                              \
        assert(X4REL((unsigned)((site) + 5), r_) == (unsigned)(target));                        \
    } while (0)
    TPTRAN_CALL(PTRAN_GATE_SITE, PTRAN_PLAYER_SHIP);
    TPTRAN_CALL(0x5cefdeu, PTRAN_EXTERNAL);
    TPTRAN_CALL(0x5cf010u, PTRAN_CONTROLLED);
    TPTRAN_CALL(0x5cf025u, PTRAN_COCKPIT);
    TPTRAN_CALL(0x5cf033u, PTRAN_GATE_FX);
#undef TPTRAN_CALL
    assert(test_pnat_file_bytes(f, sections, count, 0x5cefd9u, 3, bytes) &&
           !memcmp(bytes, "\x48\x3b\x38", 3)); /* cmp rdi, [rax] */
    assert(test_pnat_file_bytes(f, sections, count, 0x5ceff1u, 7, bytes) &&
           !memcmp(bytes, "\x48\x8d\x88\x30\x02\x00\x00", 7)); /* lea rcx, [rax+0x230] */
    /* the callers of the pass: the trigger's handler (jmp), Gate slot 1068 and the highway's gates (rdx = the ship) */
    {
        int32_t r;
        assert(test_pnat_file_bytes(f, sections, count, 0x5cdbbeu, 5, bytes) && bytes[0] == 0xe9);
        memcpy(&r, bytes + 1, 4);
        assert(X4REL(0x5cdbc3u, r) == 0x5ce690u);
    }
    fclose(f);
    printf("pilot transit image: pins, the gate pass's player branch (calls, compare, X4's player) PASS\n");
}
