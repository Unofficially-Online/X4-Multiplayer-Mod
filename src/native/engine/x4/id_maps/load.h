#include "x4/id_maps/banks.h"

/* Platform interface shared by the C and Rust builds. Validate each map, hold its native lock and
 * run the selected canonicalization once after the load's original world reset. The call site's
 * argument clears, destination and aligned compare-and-swap must all match to install the hook. */
static unsigned char *idm_map(unsigned k) {
    if (idm_map_test[k]) {
        return idm_map_test[k];
    }
    unsigned char *m = NULL;
    return image && read_local(X4P(idm_map_rva[k]), &m, 8) ? m : NULL;
}
/* What outlives its world keeps no number, under the map's lock: each PC has other such things, so each would
 * count on from another list, or not begin anew at all (a used slot above bank 0 refuses). MEASURED,
 * s76-fight: a deal whose goods had come and whose order a hand-over had taken away was still there at the next
 * load, with a number of perf/sector_owner/numbers; every order had another one on each PC from then on. All that has
 * a number of the orders' map belongs to a world; of the accounts one in bank 0 is X4's own and stays. The
 * object, when it is there and has the number, has none from now on, as X4's destructor leaves it: its end
 * takes none away from an object of the new world. */
static void idm_let_go(unsigned char *map, unsigned k) {
    idm_outlived_t *o = &idm_outlived[k];
    memset(o, 0, sizeof(*o));
    for (unsigned b = k ? 1u : 0u; b < IDM_BANKS; b++) {
        unsigned char *bank = idm_bank(map, b);
        for (uint32_t i = 0; bank && i < idm_bank_slots(b); i++) {
            if (!idm_used(bank, i)) {
                continue;
            }
            unsigned e;
            unsigned char *g = idm_group(bank, i, &e);
            const uint64_t id = ((uint64_t)idm_generation(bank, i) << 18) | (b * IDM_BANK_SLOTS + i + 1u);
            uint64_t *object = *(uint64_t *volatile *)(g + (size_t)e * 8u);
            uint64_t now[2]; /* its vtable, its number */
            if (object && read_local(object, now, sizeof(now)) && now[1] == id) {
                object[1] = 0;
                if (!o->objects++) {
                    o->vtable = (uint32_t)(now[0] - (uint64_t)(uintptr_t)image);
                }
            }
            *(volatile uint32_t *)(g + 0x1c) &= ~(0xfu << (16u + 4u * e));
            ++o->numbers;
        }
    }
}
/* The orders' map, when nothing in it is left: as in an X4 that has just begun, without a bank (X4 makes one for
 * the first order; what is let go of here is not freed, as nothing is of the banks above). So a PC whose X4 was
 * started anew for a load that the others make in place gives every order the same number as they do. MEASURED,
 * lg-never-0293a3-p2: 0x7054 there and 0x47054 here for the next order, all through that round. */
static void idm_as_new(unsigned char *map, idm_result_t *r) {
    static const unsigned char left[] = {IDM_F_LIVE,       IDM_F_FREE, IDM_F_PEAK,
                                         IDM_F_GENERATION, IDM_F_HEAD, IDM_F_TAIL};
    void *none = NULL;
    memcpy(map + IDM_F_BANKS, &none, 8);
    for (unsigned i = 0; i < sizeof(left); i++) {
        *(volatile uint32_t *)(map + left[i]) = 0;
    }
    r->next_after = idm_next(map);
    r->why = "as_new";
}
/* Each map: its vtable as GameClient::Init made it, then idm_canon under its lock. */
static void idm_canon_all(void) {
    for (unsigned k = 0; k < IDM_MAPS; k++) {
        unsigned char *map = idm_map(k);
        uintptr_t vt = 0;
        if (!map) {
            memset(&idm_result[k], 0, sizeof(idm_result[k]));
            idm_result[k].why = "no_map";
            InterlockedIncrement64(&idm_refusals);
            continue;
        }
        if (!idm_map_test[k] && (!read_local(map, &vt, 8) || vt != (uintptr_t)X4P(idm_vtable_rva[k]))) {
            memset(&idm_result[k], 0, sizeof(idm_result[k]));
            idm_result[k].why = "vtable";
            InterlockedIncrement64(&idm_refusals);
            continue;
        }
        CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
        EnterCriticalSection(lock);
        idm_let_go(map, k);
        const int ok = idm_canon(map, &idm_result[k]);
        if (ok && k == 0 && !idm_result[k].used) {
            idm_as_new(map, &idm_result[k]);
        }
        LeaveCriticalSection(lock);
        InterlockedIncrement64(ok ? &idm_resets : &idm_refusals);
    }
}
/* A joining PC's load gives each order, trade and build task the number it has in the file, and so on the PCs that
 * play (perf/sector_owner/filed.rs): armed before the load, begun when the maps are empty, ended behind it. */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_filed_arm(void);
extern void x4sown_filed_begin(void);
extern int32_t x4sown_filed_end(void); /* 1: every loaded thing has its number, and nothing else has one */
/* Around the save for somebody who joins (perf/sector_owner/joiners.rs): the free numbers come in one order on every PC
 * before step T + 1, in which numbers are given back and taken again. */
extern void x4sown_join_even(uint64_t tick);     /* every PC that plays, right before the save, behind all that ends an order */
extern uint32_t x4sown_join_word(uint64_t tick); /* for the save's package; 0: none */
extern void x4sown_join_admitted(uint32_t word); /* the joiner is admitted, its first step comes next */
#else
static __attribute__((unused)) int32_t x4sown_filed_arm(void) {
    return 0;
}
static void x4sown_filed_begin(void) {
}
static __attribute__((unused)) int32_t x4sown_filed_end(void) {
    return 0;
}
static __attribute__((unused)) void x4sown_join_even(uint64_t tick) {
    (void)tick;
}
static __attribute__((unused)) uint32_t x4sown_join_word(uint64_t tick) {
    (void)tick;
    return 0;
}
static __attribute__((unused)) void x4sown_join_admitted(uint32_t word) {
    (void)word;
}
#endif
/* A player joins, and the list of orders' and trades' numbers is made the same on every PC
 * (determinism/creation/own_numbers/evened.rs): behind the save's step on those that play, around the load on the one that
 * joins. A C build has none of it. */
#ifdef X4_RUST_BRIDGE
extern void x4own_join_even(uint64_t tick);     /* every PC that plays, before the save */
extern uint32_t x4own_join_word(uint64_t tick); /* for the save's package; 0 none */
extern void x4own_join_arm(uint32_t word);      /* the joiner, before its load */
extern void x4own_join_begin(void);             /* the old world is gone */
extern void x4own_join_end(uint64_t tick);      /* the joiner is admitted, its first step comes next */
extern int32_t x4own_join_text(char *out, uint32_t room);
#else
static __attribute__((unused)) void x4own_join_even(uint64_t tick) {
    (void)tick;
}
static __attribute__((unused)) uint32_t x4own_join_word(uint64_t tick) {
    (void)tick;
    return 0;
}
static __attribute__((unused)) void x4own_join_arm(uint32_t word) {
    (void)word;
}
static void x4own_join_begin(void) {
}
static __attribute__((unused)) void x4own_join_end(uint64_t tick) {
    (void)tick;
}
static __attribute__((unused)) int32_t x4own_join_text(char *out, uint32_t room) {
    (void)out;
    (void)room;
    return 0;
}
#endif
/* GameClass::Load's call to the world's reset, through the stub (the thread that loads). */
static void idm_world_reset(uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    idm_original(a, b, c, d);
    InterlockedIncrement64(&idm_loads);
    if (InterlockedExchange(&idm_armed, 0)) {
        idm_canon_all();
        x4sown_filed_begin();
    }
    x4own_join_begin();
}
static int32_t idm_rel_to(const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(IDM_LOAD_CALL) + 5));
}
/* 0 X4's call, 1 ours (this copy's stub), -1 anything else. */
static int idm_site_state(void) {
    unsigned char now[10];
    if (!image || !read_local(X4P(IDM_LOAD_CALL) - 5u, now, sizeof(now)) || memcmp(now, idm_site_head, 5) ||
        now[5] != 0xe8) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 6, 4);
    if (d == idm_rel_to(X4P(IDM_WORLD_RESET))) {
        return 0;
    }
    return idm_page && d == idm_rel_to(idm_page) ? 1 : -1;
}
/* The rel32 by one 16-byte CAS of its aligned block. */
static int idm_cas(int32_t expected, int32_t value) {
    unsigned char *at = X4P(IDM_LOAD_CALL) + 1, *block = (unsigned char *)((uintptr_t)at & ~(uintptr_t)15);
    const unsigned off = (unsigned)(at - block);
    DWORD old, ignored;
    if (off > 12u || !VirtualProtect(block, 16, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    unsigned __int128 current, desired;
    memcpy(&current, (const void *)block, 16);
    desired = current;
    int ok = !memcmp((unsigned char *)&current + off, &expected, 4);
    if (ok) {
        memcpy((unsigned char *)&desired + off, &value, 4);
        ok = __sync_val_compare_and_swap((unsigned __int128 *)block, current, desired) == current;
    }
    VirtualProtect(block, 16, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), block, 16);
    return ok;
}
static unsigned char *idm_alloc_near(void) {
    const uintptr_t at = (uintptr_t)(X4P(IDM_LOAD_CALL)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), IDM_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t lo = (intptr_t)p - (intptr_t)(X4P(IDM_LOAD_CALL) + 5),
                           hi = (intptr_t)(p + IDM_PAGE) - (intptr_t)(X4P(IDM_LOAD_CALL) + 5);
            if (lo >= INT32_MIN && hi <= INT32_MAX) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* The stub: jmp [rip+0] to idm_world_reset (the return address stays GameClass::Load's). */
static int idm_write_stub(void) {
    DWORD old, ignored;
    if (!VirtualProtect(idm_page, IDM_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *target = (void *)idm_world_reset;
    memset(idm_page, 0xcc, 32);
    memcpy(idm_page, jump, 6);
    memcpy(idm_page + 6, &target, 8);
    const int ok = VirtualProtect(idm_page, IDM_PAGE, PAGE_EXECUTE_READ, &ignored) != 0;
    FlushInstructionCache(GetCurrentProcess(), idm_page, IDM_PAGE);
    return ok;
}
/* Tests only: X4's call again. */
static __attribute__((unused)) int idm_remove(void) {
    const int state = idm_site_state();
    if (state == 1 && !idm_cas(idm_rel_to(idm_page), idm_rel_to(X4P(IDM_WORLD_RESET)))) {
        return 0;
    }
    if (state < 0) {
        return 0;
    }
    idm_installed = 0;
    idm_stage = "removed";
    return 1;
}
/* gate.id_maps(): before LoadGame (UI thread). Installs the site once per copy (image_restore takes it
 * back with the copy's other patches at the session's end) and arms the next load. 1 armed. */
static int idm_arm(void) {
    if (!image) {
        idm_stage = "image";
        return 0;
    }
    if (!idm_installed) {
        if (idm_site_state() != 0) {
            idm_stage = "site";
            return 0;
        }
        for (unsigned k = 0; k < IDM_MAPS; k++) {
            unsigned char *map = idm_map(k);
            uintptr_t vt = 0;
            if (!map || !read_local(map, &vt, 8) || vt != (uintptr_t)X4P(idm_vtable_rva[k])) {
                idm_stage = "vtable";
                return 0;
            }
        }
        if (!idm_page && !(idm_page = idm_alloc_near())) {
            idm_stage = "page";
            return 0;
        }
        idm_original = (idm_reset_fn)(void *)X4P(IDM_WORLD_RESET);
        if (!idm_write_stub()) {
            idm_stage = "stub";
            return 0;
        }
        if (!idm_cas(idm_rel_to(X4P(IDM_WORLD_RESET)), idm_rel_to(idm_page))) {
            idm_stage = "cas";
            return 0;
        }
        idm_installed = 1;
    }
    InterlockedExchange(&idm_armed, 1);
    idm_stage = "armed";
    return 1;
}
/* IDMAPS status: per map what the last load found and did; next= the ID the map hands out now. */
static int idm_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity,
                     "installed=%d site=%d armed=%ld stage=%s loads=%lld resets=%lld refusals=%lld",
                     idm_installed, idm_site_state(), (long)InterlockedCompareExchange(&idm_armed, 0, 0),
                     idm_stage, (long long)InterlockedCompareExchange64(&idm_loads, 0, 0),
                     (long long)InterlockedCompareExchange64(&idm_resets, 0, 0),
                     (long long)InterlockedCompareExchange64(&idm_refusals, 0, 0));
    for (unsigned k = 0; k < IDM_MAPS && n > 0 && (size_t)n < capacity; k++) {
        const idm_result_t *r = &idm_result[k];
        unsigned char *map = idm_map(k);
        n += snprintf(out + n, capacity - (size_t)n,
                      " %s=%s:%s/used:%u/digest:%016llx/unused:%u/dropped:%u/bank:%u/"
                      "before:live%u,free%u,head%u,tail%u,next%llx/after:%llx/next=%llx",
                      idm_names[k], r->done ? "done" : "no", r->why ? r->why : "-", r->used,
                      (unsigned long long)r->used_digest, r->unused, r->dropped, r->why_bank, r->live_before,
                      r->free_before, r->head_before, r->tail_before, (unsigned long long)r->next_before,
                      (unsigned long long)r->next_after, (unsigned long long)(map ? idm_next(map) : 0));
    }
    for (unsigned k = 0; k < IDM_MAPS && n > 0 && (size_t)n < capacity; k++) {
        const idm_outlived_t *o = &idm_outlived[k];
        n += snprintf(out + n, capacity - (size_t)n, " %s_outlived=%u/%u/%x", idm_names[k], o->numbers,
                      o->objects, o->vtable);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
