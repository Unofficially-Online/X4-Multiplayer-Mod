static unsigned char *unwind_room(const unsigned char *close_to, unsigned bytes) {
    bytes = (bytes + 7u) & ~7u;
    /* Keep the UNWIND_INFO arena at or above the stub (`at >= close_to`) so
     * `c_kept_publish.h` sets `e->base = begin`, `BeginAddress = 0`, `EndAddress = size`.
     * Under Wine/Proton (`dlls/ntdll/unwind.c`), `lookup_dynamic_function_table` stops at
     * the first entry whose `[base, base + EndAddress)` contains `pc`; if an arena sat below
     * `begin`, `base = at` spanned `[at, begin + size)` and shadowed earlier/intervening
     * stubs like `thunk + 1344` (`npc_deadline_unwind`), breaking `RtlLookupFunctionEntry`. */
    for (unsigned i = 0; i < UNWIND_ARENAS; i++) {
        if (unwind_arenas[i].at && unwind_arenas[i].at >= close_to &&
            unwind_reach(unwind_arenas[i].at, close_to) &&
            unwind_arenas[i].used + bytes <= UNWIND_ARENA) {
            unsigned char *p = unwind_arenas[i].at + unwind_arenas[i].used;
            unwind_arenas[i].used += bytes;
            return p;
        }
    }
    for (unsigned i = 0; i < UNWIND_ARENAS; i++) {
        if (unwind_arenas[i].at) {
            continue;
        }
        const uintptr_t at = (uintptr_t)close_to & ~(uintptr_t)65535;
        /* Pass 1: prefer +64 MiB above `close_to` so one arena sits cleanly above all nearby
         * stubs (and `thunk`), then scan upward from +64 KiB..+0x60000000. Pass 2: fallback
         * below `close_to` only if the entire upward window is exhausted. */
        static const uintptr_t preferred = 0x04000000u;
        for (int pass = 0; pass < 3; pass++) {
            const uintptr_t start = pass == 0 ? preferred : 65536u;
            const uintptr_t limit = pass == 0 ? preferred + 0x04000000u : 0x60000000u;
            const int sign = pass == 2 ? -1 : 1;
            for (uintptr_t distance = start; distance < limit; distance += 65536u) {
                if (sign < 0 && distance > at) {
                    continue;
                }
                const uintptr_t cand = sign < 0 ? at - distance : at + distance;
                if (sign > 0 && cand < (uintptr_t)close_to) {
                    continue;
                }
                unsigned char *p = VirtualAlloc((void *)cand, UNWIND_ARENA, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
                if (!p) {
                    continue;
                }
                if ((sign > 0 && p < close_to) || !unwind_reach(p, close_to)) {
                    VirtualFree(p, 0, MEM_RELEASE);
                    continue;
                }
                unwind_arenas[i].at = p;
                unwind_arenas[i].used = bytes;
                return p;
            }
        }
        return NULL;
    }
    return NULL;
}
