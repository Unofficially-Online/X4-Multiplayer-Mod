/* A question that sets, part of solver init: counted.
 * An autopilot's ship can keep its place relative to another object. When its controller is asked for its
 * place or its speed (0xea5a90, 0xea6290) and that object's zone, live, is gone or lies in another sector
 * than the space that is asked for, X4 ends the bond inside the QUESTION (0xea3c20): the ship is set to the
 * place it kept (0xea5390, an order for the pathing manager with the asking thread's time) and gets its speed
 * (0xea5790). A question of one client's own HUD, map or picture could so give the simulation an order the
 * others do not have.
 *
 * The two calls go through ours: X4's function runs unchanged, and each question that set something is
 * counted by who asked. It changes nothing.
 * The BOND_ENDED row: gate.solver_init_status(1). A test, X4MP_BOND_ASK=N: on client N one of its own
 * questions in NSET_TEST_EVERY steps is put for a space without a zone, so X4 ends that ship's bond there and
 * on no other client; the worlds may part from it. History: docs/native/history/solver_init.md */

/* ---- X4 facts ---- */

/* (controller, &reference, &space): 1 the bond holds; 0 it was ended, or the ship is itself the reference */
#define NSET_BOND 0xea3c20u
#define NSET_SHIP 0x28u /* the controller's ship */
#define NSET_PARENT 0x70u /* a component's parent */
#define NSET_PAGE 0x1000u

/* The two calls of it (the call instruction), and windows without an address in them: the arguments, the
 * answer, and in the function what it reads and what it does at the end. */
static const uint32_t nset_calls[2] = {0xea5d9fu, 0xea64a5u};
static const struct {
    uint32_t at, size;
    const char *sha;
} nset_pins[] = {
        {0xea3c30u, 0x35u, "90175f7606475069bdd6221148467c1858913f8b42c312b473f04a74c170fe28"},
        {0xea3d35u, 0x22u, "08b981be67eea68c05cb4e3092a110d9b106e6e521e15ff26fec10c6a933d867"},
        {0xea5d93u, 0xcu, "e705be74f3cc02b80aa2cc251e73dde347228b2a2f6783ccbac74fdb4b0a84ab"},
        {0xea5da4u, 0xcu, "c5e8d18d9f514aea876ee48b83f03cec70369f148e68568ea70bc181b5c95988"},
        {0xea6498u, 0xdu, "8816694643e1a209c1ada76e524274130c96e9b658094ca5de610a05bcbea094"},
        {0xea64aau, 0xcu, "8b0c62fa673890664a8f6025ba870f3236881171a5c22e93d269287b27fe1545"},
};
typedef uint8_t (*nset_bond_fn)(void *, void **, void **);

static unsigned nlh_scope(void); /* determinism/navigation/nav_local_hold.h */

/* ---- State ---- */

static nset_bond_fn nset_x4; /* tests put a stand-in there */
static int nset_hooked;      /* bit i: call i is ours */
static unsigned char *nset_page;
/* Questions of a ship with a bond, on any thread (this client's own). Those that ended one: asked by the
 * simulation or its pathing pass (equal on all clients), by this client's own phases, its HUD's helper or its
 * picture (above 0: only this client has the order), by any other thread (above 0: in no step: the same). */
static volatile LONG64 nset_asked, nset_sim, nset_here, nset_other;
static volatile LONG64 nset_sum;             /* over the simulation's: step times ship; equal everywhere */
static volatile LONG64 nset_last, nset_ship; /* step and ship of the last that was not the simulation's */
/* The test: 1 on its client; the step of its next question; how many bonds it ended. */
static unsigned nset_test;
static volatile LONG64 nset_test_next, nset_tested;
#define NSET_TEST_FROM 600
#define NSET_TEST_EVERY 200

/* ---- The call ---- */

/* The test: the same question for the top of the space's parents, which is in no zone. 1: the bond ended. */
static int nset_test_ask(void *controller, void **reference, void **space) {
    void *top = *space;
    const LONG64 step = (LONG64)stats.issued;
    if (!top || step < nset_test_next) {
        return 0;
    }
    for (void *up = top; up; up = *(void **)((unsigned char *)up + NSET_PARENT)) {
        top = up;
    }
    nset_test_next = step + NSET_TEST_EVERY;
    if (nset_x4(controller, reference, &top)) {
        return 0;
    }
    InterlockedIncrement64(&nset_tested);
    return 1;
}
static uint8_t nset_answer(void *controller, void **reference, void **space, unsigned thread,
                           int own_phase) {
    void *const kept_to = *reference;
    void *const ship = *(void **)((unsigned char *)controller + NSET_SHIP);
    const int own = thread == PATH_THREAD_MAIN || (thread == PATH_THREAD_MOVEWORKER && own_phase);
    uint8_t holds = nset_x4(controller, reference, space);
    if (!kept_to || ship == kept_to) {
        return holds;
    }
    InterlockedIncrement64(&nset_asked);
    if (holds && own && nset_test && nset_test_ask(controller, reference, space)) {
        holds = 0;
    }
    if (holds) {
        return holds;
    }
    const LONG64 id = ship ? *(const LONG64 *)((const unsigned char *)ship + 8) : 0;
    if (!own && (thread == PATH_THREAD_PASS || thread == PATH_THREAD_MOVEWORKER)) {
        InterlockedIncrement64(&nset_sim);
        InterlockedExchangeAdd64(&nset_sum, (LONG64)((uint64_t)id * (uint64_t)stats.issued));
    } else {
        InterlockedIncrement64(own ? &nset_here : &nset_other);
        nset_last = (LONG64)stats.issued;
        nset_ship = id;
    }
    return holds;
}
/* The HUD's helper (X4MP_PIPE_HUD) asks as this client's own, whatever else runs beside it. */
static uint8_t nset_call(void *controller, void **reference, void **space) {
    const unsigned thread = hud_here() ? PATH_THREAD_MAIN : path_thread_class();
    return nset_answer(controller, reference, space, thread, nlh_scope() != 0);
}

/* ---- Install, check, restore ---- */

static int32_t nset_rel(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(nset_calls[i]) + 5));
}
/* A call's state: 0 X4's, 1 ours, -1 anything else. The bytes as they are (read_local shows X4's). */
static int nset_state(unsigned i) {
    unsigned char now[5];
    int32_t d;
    memcpy(now, X4P(nset_calls[i]), 5);
    memcpy(&d, now + 1, 4);
    if (now[0] != 0xe8) {
        return -1;
    }
    return d == nset_rel(i, X4P(NSET_BOND)) ? 0 : nset_page && d == nset_rel(i, nset_page) ? 1 : -1;
}
static int nset_swap(unsigned i, const void *from, const void *to) {
    const int32_t a = nset_rel(i, from), b = nset_rel(i, to);
    unsigned char expected[4], value[4];
    memcpy(expected, &a, 4);
    memcpy(value, &b, 4);
    return view_cas_bytes(nset_calls[i] + 1, expected, value, 4);
}
static int nset_pins_ok(void) {
    for (unsigned i = 0; i < sizeof(nset_pins) / sizeof(nset_pins[0]); i++) {
        if (!hash_ok(X4P(nset_pins[i].at), nset_pins[i].size, nset_pins[i].sha)) {
            return 0;
        }
    }
    return nset_state(0) == 0 && nset_state(1) == 0;
}
/* A page within reach of the two calls: jmp [rip], the address of ours. Kept for good. */
static int nset_make_page(void) {
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *const ours = (void *)nset_call;
    const uintptr_t at = (uintptr_t)(X4P(nset_calls[0])) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; !nset_page && distance < 0x70000000; distance += 65536) {
        for (int sign = -1; !nset_page && sign <= 1; sign += 2) {
            nset_page = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), NSET_PAGE,
                                     MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        }
    }
    DWORD old;
    if (!nset_page || !VirtualProtect(nset_page, NSET_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(nset_page, 0xcc, 64);
    memcpy(nset_page, jump, 6);
    memcpy(nset_page + 6, &ours, 8);
    const int ok = VirtualProtect(nset_page, NSET_PAGE, PAGE_EXECUTE_READ, &old) != 0;
    FlushInstructionCache(GetCurrentProcess(), nset_page, NSET_PAGE);
    return ok;
}
static void nset_restore(void) {
    for (unsigned i = 0; i < 2; i++) {
        if ((nset_hooked & (1 << i)) && nset_state(i) == 1) {
            (void)nset_swap(i, nset_page, X4P(NSET_BOND));
        }
    }
    nset_hooked = 0;
}
/* UI thread, before the first frame (sinit_arm). */
static int nset_arm(unsigned slot) {
    if (!nset_pins_ok() || !nset_make_page()) {
        return 0;
    }
    nset_x4 = (nset_bond_fn)(void *)X4P(NSET_BOND);
    nset_asked = nset_sim = nset_here = nset_other = nset_sum = nset_ship = 0;
    nset_last = -1;
    nset_test = slot && tow_switch("X4MP_BOND_ASK", 0u) == slot;
    nset_test_next = NSET_TEST_FROM;
    nset_tested = 0;
    for (unsigned i = 0; i < 2; i++) {
        if (!nset_swap(i, X4P(NSET_BOND), nset_page)) {
            nset_restore();
            return 0;
        }
        nset_hooked |= 1 << i;
    }
    return 1;
}
static int nset_owned(void) {
    return nset_state(0) == (nset_hooked & 1) && nset_state(1) == (nset_hooked >> 1 & 1);
}
/* Other modules' pins see X4's bytes (sinit_overlaps, sinit_unpatch_copy). */
static int nset_overlaps(const unsigned char *s, size_t bytes) {
    for (unsigned i = 0; i < 2; i++) {
        const unsigned char *p = X4P(nset_calls[i]) + 1;
        if ((nset_hooked & (1 << i)) && p < s + bytes && p + 4 > s) {
            return 1;
        }
    }
    return 0;
}
static void nset_unpatch_copy(const unsigned char *s, unsigned char *copy, size_t bytes) {
    for (unsigned i = 0; i < 2; i++) {
        const int32_t rel = nset_rel(i, X4P(NSET_BOND));
        unsigned char original[4];
        memcpy(original, &rel, 4);
        for (unsigned j = 0; (nset_hooked & (1 << i)) && j < 4; j++) {
            const unsigned char *p = X4P(nset_calls[i]) + 1 + j;
            if (p >= s && p < s + bytes) {
                copy[p - s] = original[j];
            }
        }
    }
}
/* The BOND_ENDED row. */
static int nset_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "on", nset_hooked == 3);
    status_i64(&row, "asked", nset_asked);
    status_i64(&row, "sim", nset_sim);
    status_hex_u64(&row, "sum", (uint64_t)nset_sum);
    status_i64(&row, "here", nset_here);
    status_i64(&row, "last", nset_last);
    status_hex_u64(&row, "ship", (uint64_t)nset_ship);
    status_i64(&row, "other", nset_other);
    status_i64(&row, "tested", nset_tested);
    return status_end(&row);
}
