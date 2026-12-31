/* Spawn RNG, part kept in C in both builds (Windows): the pins of Generate and the two functions it reaches,
 * the 8-byte interlocked swap of Generate's entry word (VirtualProtect around it), and the creation trace's
 * started flag (a variable of diagnostics/traces/creation_trace, declared here first as in the unit). The
 * core has no entry-word swap with a jump to a thunk slot yet (RESHAPE/CORE-REQUESTS.md "spawn_rng"); the
 * Rust module calls these by their C names. */

static int spawn_rng_pins(void) {
    static const unsigned char entry[8] = {0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x74};
    return hash_ok(X4P(SPAWN_RNG_ENTRY), 1090,
                   "ed86616b763698739cd1635d6de0e430f804971eb10f63e9c1ae78e856b7cb5e") &&
           hash_ok(X4P(0xc82060), 3073, "fbfd2881e3e95f5225c74c2646046cf2ca3b7f27f9c9f3f77fb3e37becdf78ba") &&
           hash_ok(X4P(0x50e4a0), 4119, "bb77fd0b832098a6478588b40f756ee84ab6c6a9af321826c742900ae428761c") &&
           !memcmp(X4P(SPAWN_RNG_ENTRY), entry, sizeof(entry));
}
/* StationGenerator::{Generate,ApplyLoadout} and God{Production,Station}Entry::Spawn: 16-byte entry
 * prologues are identical on X4 9.00 (611726) and hotfix 634655 (zero RIP-relative operands). */
static int spawn_rng_station_pins(void) {
    static const unsigned char gen_entry[8] = {0x4c, 0x89, 0x4c, 0x24, 0x20, 0x4c, 0x89, 0x44};
    static const unsigned char loadout_entry[8] = {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10, 0x48};
    static const unsigned char god_prod_entry[8] = {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x18, 0x48};
    static const unsigned char god_station_entry[8] = {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x20, 0x4c};
    return hash_ok(X4P(SPAWN_RNG_STATION_ENTRY), 16,
                   "c7aac4f2213af2f3a9b2c10e768a804d20e24c60637edf2ddb08e679e705a920") &&
           hash_ok(X4P(SPAWN_RNG_STATION_LOADOUT_ENTRY), 16,
                   "d449744b25d003b1fc77329ff0390f5b76a7da692511bdebf1b4747794b9a178") &&
           hash_ok(X4P(SPAWN_RNG_GOD_PROD_ENTRY), 16,
                   "5bc9f0ccf50efcd9b928a6eba3ccf23aaee7e41054eb7a5b03f7cae6418aea55") &&
           hash_ok(X4P(SPAWN_RNG_GOD_STATION_ENTRY), 16,
                   "232fa642af313f273a4172413bc13bdafa0702758bcf4111f441f275cde91afc") &&
           !memcmp(X4P(SPAWN_RNG_STATION_ENTRY), gen_entry, sizeof(gen_entry)) &&
           !memcmp(X4P(SPAWN_RNG_STATION_LOADOUT_ENTRY), loadout_entry, sizeof(loadout_entry)) &&
           !memcmp(X4P(SPAWN_RNG_GOD_PROD_ENTRY), god_prod_entry, sizeof(god_prod_entry)) &&
           !memcmp(X4P(SPAWN_RNG_GOD_STATION_ENTRY), god_station_entry, sizeof(god_station_entry));
}
static int spawn_rng_resarea_pins(void) {
    static const unsigned char entry[16] = {0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c,
                                            0x24, 0x18, 0x48, 0x89, 0x4c, 0x24, 0x08, 0x56};
    return hash_ok(X4P(SPAWN_RNG_RESAREA_ENTRY), 16,
                   "2a8677b164152fe84aebe72e7019a500913d0529fde8565117642cb8fd8559a0") &&
           !memcmp(X4P(SPAWN_RNG_RESAREA_ENTRY), entry, sizeof(entry));
}
static int spawn_rng_mt_call_ok(unsigned call_rva) {
    unsigned char *at = X4P(call_rva);
    unsigned char *target = X4P(SPAWN_RNG_MT_TARGET);
    if (at[0] != 0xe8) {
        return 0;
    }
    int32_t rel = 0;
    memcpy(&rel, at + 1, 4);
    return (at + 5 + (intptr_t)rel) == target;
}
/* Both e8 call sites of U::MassTraffic::MakeRealShip (0x8beac6, 0x8bf416 -> 0x8bfb40;
 * 634655: 0x8bebe6, 0x8bf536 -> 0x8bfc60). Checking the call sites never touches 0x8bfb40's
 * entry, so it coexists cleanly with split-attention autoid_lane site 1. */
static int spawn_rng_mt_pins(void) {
    return spawn_rng_mt_call_ok(SPAWN_RNG_MT_CALL_MOVE) && spawn_rng_mt_call_ok(SPAWN_RNG_MT_CALL_DIRECT);
}
static int spawn_rng_swap_at(unsigned rva, uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(rva), 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)(X4P(rva)),
                                                             (LONG64)value, (LONG64)expected);
    VirtualProtect(X4P(rva), 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(rva), 8);
    return actual == expected;
}
static int spawn_rng_swap(uint64_t expected, uint64_t value) {
    return spawn_rng_swap_at(SPAWN_RNG_ENTRY, expected, value);
}
typedef uintptr_t (*spawn_rng_resarea_fn)(uintptr_t, uintptr_t, uintptr_t, unsigned char, uintptr_t);
static uintptr_t spawn_rng_resarea_execute(spawn_rng_resarea_fn original, uintptr_t area,
                                           uintptr_t yield_def, uintptr_t sector,
                                           unsigned char randomize_yield, uintptr_t transform) {
    spawn_rng_scope scope;
    DWORD saved_error = GetLastError();
    spawn_rng_begin_resarea(yield_def, sector, randomize_yield, &scope);
    SetLastError(saved_error);
    uintptr_t result = 0;
    __try {
        result = original(area, yield_def, sector, randomize_yield, transform);
    } __finally {
        saved_error = GetLastError();
        spawn_rng_end(&scope, !AbnormalTermination());
        SetLastError(saved_error);
    }
    return result;
}
static __attribute__((noinline)) uintptr_t spawn_rng_resarea(uintptr_t area, uintptr_t yield_def,
                                                             uintptr_t sector,
                                                             unsigned char randomize_yield,
                                                             uintptr_t transform) {
    return spawn_rng_resarea_execute((spawn_rng_resarea_fn)(thunk + SPAWN_RNG_RESAREA_THUNK), area,
                                     yield_def, sector, randomize_yield, transform);
}
typedef uintptr_t (*spawn_rng_mt_fn)(uintptr_t, uintptr_t, uintptr_t);
/* perf/sector_owner/craft.rs: in a sector with an owner X4 may not take one of the ships it keeps for use again, and in
 * one that was handed over and is not open yet it gets no ship at all. */
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_craft_gives_none(uintptr_t traffic);
extern int32_t x4sown_craft_hides(uintptr_t traffic);
extern void x4sown_craft_shows(void);
#else
static int32_t spawn_rng_test_none;
static int32_t x4sown_craft_gives_none(uintptr_t traffic) {
    (void)traffic;
    return spawn_rng_test_none;
}
static int32_t x4sown_craft_hides(uintptr_t traffic) {
    (void)traffic;
    return 0;
}
static void x4sown_craft_shows(void) {
}
#endif
static uintptr_t spawn_rng_mt_execute(spawn_rng_mt_fn original, uintptr_t site_rva, uintptr_t network,
                                      uintptr_t out_ship, uintptr_t member) {
    spawn_rng_scope scope;
    DWORD saved_error = GetLastError();
    /* Only where Zone::Move asks: 0x8be450 goes on to the next one when there is no ship, and asks again in the next
     * step. A script that asks (the other call) wants its ship. */
    if (out_ship && site_rva - SPAWN_RNG_MT_CALL_MOVE <= 5 && x4sown_craft_gives_none(network)) {
        *(uintptr_t *)out_ship = 0;
        SetLastError(saved_error);
        return out_ship;
    }
    spawn_rng_begin_mt(network, site_rva, &scope);
    SetLastError(saved_error);
    uintptr_t result = 0;
    const int hidden = x4sown_craft_hides(network);
    __try {
        result = original(network, out_ship, member);
    } __finally {
        saved_error = GetLastError();
        if (hidden) {
            x4sown_craft_shows();
        }
        spawn_rng_end(&scope, !AbnormalTermination());
        SetLastError(saved_error);
    }
    return result;
}
static __attribute__((noinline)) uintptr_t spawn_rng_mt_make_real(uintptr_t network, uintptr_t out_ship,
                                                                  uintptr_t member) {
    uintptr_t ret = (uintptr_t)__builtin_return_address(0);
    uintptr_t site = SPAWN_RNG_MT_TARGET;
    if (image && ret >= (uintptr_t)image && X4R(ret) < 0x10000000u) {
        site = (uintptr_t)X4RB(image, (const unsigned char *)ret);
    }
    return spawn_rng_mt_execute((spawn_rng_mt_fn)(void *)X4P(SPAWN_RNG_MT_TARGET), site, network, out_ship,
                                member);
}
