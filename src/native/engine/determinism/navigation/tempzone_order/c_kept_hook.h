/* Tempzone order, kept C until a later part: the request hook, the install, the check and the restore.
 * Included by the C module (determinism/navigation/tempzone_order.h) and by the Rust shell (rust.h). */

/* ---- The request hook ---- */

static int tz_request_site(uint32_t site) {
    return site == TZ_PATH_CREATE || site == TZ_PATH_FIND || site == TZ_SWITCH_CREATE ||
           site == TZ_SWITCH_FIND;
}
/* native_gate_tempzone_near: a ship thrown out of its sector.
 * In players' games a small craft was thrown twice as far with every change of its zone, 5e25 m in the end; such a
 * zone is saved, and past the end of the numbers X4's next save ends the game. The pathing job of a ship that far
 * out, or at a place that is no number, asks for the zone over the sector's middle. X4 then changes the ship's zone
 * and does the rest itself: a ship more than 1e7 m from its new zone's middle is put there, its flight begun anew
 * (0xe92430). The place comes from the simulation, so every PC does it in the same step. */
static const _Alignas(16) float tz_near_place[16] = {0.0f, TZ_NEAR_HEIGHT, 0.0f, 0.0f, 1.0f, 0.0f, 0.0f, 0.0f,
                                                     0.0f, 1.0f,           0.0f, 0.0f, 0.0f, 0.0f, 1.0f, 0.0f};
static const void *tz_near_of(const void *position) {
    float at[3];
    if (!read_local(position, at, sizeof(at))) {
        return position;
    }
    for (unsigned i = 0; i < 3; i++) {
        if (!(at[i] >= -TZ_NEAR_LIMIT && at[i] <= TZ_NEAR_LIMIT)) { /* no number: no comparison holds */
            InterlockedIncrement64(&tz_near_asks);
            return tz_near_place;
        }
    }
    return position;
}
/* After tz_arm('order'), before the first admitted frame, on the UI thread. */
static int tz_near_arm(void) {
    if (tz_near) {
        return stats.active != 0; /* identical rerun after a loading-UI reload */
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread || !tz_installed ||
        tz_mode != TZ_ORDER) {
        return 0;
    }
    tz_near_asks = 0;
    tz_near = 1;
    return 1;
}
/* Every call of FUN_140785db0 while armed; ret is the caller's return address. */
static int64_t *tz_find_run(tz_find_fn original, uintptr_t ret, void *sector, int64_t *out,
                            const void *position, unsigned char create) {
    if (tz_near && tz_request_site(tz_site(ret)) && InterlockedCompareExchange(&tz_active, 0, 0)) {
        position = tz_near_of(position);
    }
    if (create && InterlockedCompareExchange(&tz_active, 0, 0) && !tz_request_site(tz_site(ret))) {
        const unsigned asking = path_thread_class();
        /* native_gate_tempzone_record: the whole request is the record's (its own last error kept) */
        if (asking != PATH_THREAD_MOVEWORKER && asking != PATH_THREAD_MAIN && tz_record &&
            tz_mode == TZ_ORDER) {
            DWORD error = GetLastError();
            tz_last_ret = ret;
            int64_t *answer = tz_record_run(original, ret, sector, out, position, asking);
            SetLastError(error);
            return answer;
        }
        /* out is the caller's empty return slot (X4's lookup constructs it): written, never read. */
        if (asking != PATH_THREAD_MOVEWORKER && asking != PATH_THREAD_MAIN &&
            tz_pending_take(sector, position, out)) {
            InterlockedIncrement64(&tz_other_creates);
            InterlockedIncrement64(&tz_other_same);
            tz_last_ret = ret;
            return out;
        }
    }
    const int apart = create && tz_request_site(tz_site(ret)) && InterlockedCompareExchange(&tz_active, 0, 0) &&
                      path_thread_class() != PATH_THREAD_PASS;
    int64_t *result = apart ? tz_ask_apart(original, sector, out, position)
                            : original(sector, out, position, create);
    if (!InterlockedCompareExchange(&tz_active, 0, 0)) {
        return result;
    }
    DWORD error = GetLastError();
    uint32_t site = tz_site(ret);
    int64_t zone = 0;
    unsigned thread = path_thread_class();
    tz_last_ret = ret;
    if (out) {
        read_local(out, &zone, 8);
    }
    int request = tz_request_site(site);
    if (!request) {
        if (create && thread != PATH_THREAD_MOVEWORKER && thread != PATH_THREAD_MAIN) {
            InterlockedIncrement64(&tz_other_creates);
            if (zone && !tz_active_view((const unsigned char *)zone)) {
                InterlockedIncrement64(&tz_other_made);
                if (thread == PATH_THREAD_PASS) {
                    InterlockedIncrement64(&tz_other_in_pass);
                }
                tz_observe_row(TZ_ROW_OTHER, sector, position, site, zone, thread);
                tz_pending_add(sector, position, zone);
            }
        }
    } else if (thread != PATH_THREAD_PASS) {
        InterlockedIncrement64(&tz_outside);
    } else {
        InterlockedIncrement64(create ? &tz_creates : &tz_finds);
        if (!create && !zone) {
            InterlockedIncrement64(&tz_misses);
        }
        if (tz_mode == TZ_ORDER) {
            if (create) {
                InterlockedIncrement64(&tz_unblocked); /* a job saw the flag clear in a parked pass */
            } else if (!zone) {
                tz_note(sector, position, site);
            }
        } else if (create) {
            tz_observe_row(TZ_ROW_CREATE, sector, position, site, zone, thread);
        }
    }
    SetLastError(error);
    return result;
}

/* ---- Install, check, restore (Windows; the Linux gate brings its own) ---- */

#ifndef TZ_OWN_PLATFORM
/* noinline: the return address read is the native caller's (entered by jmp from the thunk). */
static __attribute__((noinline)) int64_t *tz_find(void *sector, int64_t *out, const void *position,
                                                  unsigned char create) {
    return tz_find_run(tz_original(), (uintptr_t)__builtin_return_address(0), sector, out, position, create);
}
static int tz_swap(uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(TZ_FIND), 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)(X4P(TZ_FIND)), (LONG64)value,
                                                             (LONG64)expected);
    VirtualProtect(X4P(TZ_FIND), 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(TZ_FIND), 8);
    return actual == expected;
}
/* Before the first admitted frame, on the UI thread; needs the pathing join and the world identities. */
static int tz_arm(int mode, unsigned options) {
    if (tz_installed) {
        return stats.active && mode == tz_mode; /* Identical rerun after a loading-UI reload. */
    }
    if ((mode != TZ_ORDER && mode != TZ_OBSERVE) || !stats.active || (boot_mode && boot_phase) ||
        stats.issued || GetCurrentThreadId() != ui_thread || !(options & 1)) {
        return 0;
    }
    if (!world_identity_installed) {
        tz_stage = "needs";
        return 0;
    }
    if (!tz_pins(1)) {
        tz_stage = "pins";
        return 0;
    }
    intptr_t distance = thunk ? (intptr_t)(thunk + TZ_THUNK + 32) - (intptr_t)(X4P(TZ_FIND) + 5) : 0;
    if (!thunk || distance < INT32_MIN || distance > INT32_MAX || !thunk_slot_ready(TZ_THUNK)) {
        tz_stage = "thunk";
        return 0;
    }
    tz_noted = tz_rows = tz_failures = tz_finds = tz_misses = tz_creates = tz_unblocked = tz_other_creates =
            tz_other_made = tz_other_in_pass = tz_outside = 0;
    tz_passes = tz_blocks = tz_opens = tz_cleared = tz_granted = tz_stored = tz_found = tz_waits =
            tz_overflow = tz_requests = tz_max = tz_drew = tz_unmapped = tz_gone = 0;
    tz_blocked = tz_open = 0;
    tz_live_reset(); /* a new install starts without 'live'; tz_live_arm follows when the session asks for it */
    tz_near = 0;     /* and without 'near'; tz_near_arm likewise */
    tz_record_clear();
    tz_record_reset(); /* and without the record; tz_record_arm likewise */
    InterlockedExchange(&tz_apart_count, 0);
    memcpy(&tz_original_word, X4P(TZ_FIND), 8);
    tz_patched_word = tz_original_word;
    unsigned char *patch = (unsigned char *)&tz_patched_word;
    patch[0] = 0xe9;
    int32_t rel = (int32_t)distance;
    memcpy(patch + 1, &rel, 4);
    tz_mode = mode;
    InterlockedExchange(&tz_active, 1);
    if (!tz_swap(tz_original_word, tz_patched_word)) {
        InterlockedExchange(&tz_active, 0);
        tz_stage = "entry";
        return 0;
    }
    tz_installed = 1;
    tz_restored = 0;
    tz_stage = "armed";
    return 1;
}
#endif
#ifndef TZ_OWN_PLATFORM
/* native_gate_tempzone_live: right after tz_arm('order'), on the same thread and before the first admitted
 * frame, so every client grants by the same rule from the first pass. */
static int tz_live_arm(void) {
    if (tz_live) {
        return stats.active; /* identical rerun after a loading-UI reload */
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        tz_stage = "live_late";
        return 0;
    }
    if (!tz_installed || tz_mode != TZ_ORDER) {
        tz_stage = "live_needs_order";
        return 0;
    }
    if (!tz_live_pins()) {
        tz_stage = "live_pins";
        return 0;
    }
    tz_live_reset();
    tz_live = 1;
    return 1;
}
#endif
#ifndef TZ_OWN_PLATFORM
static int tz_after_join(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tz_after_join_with(slots ? (unsigned char *)slots[0] : NULL);
}
/* Main-thread tick check; any failure stops the gate with reason 144. */
static int tz_check(void) {
    if (InterlockedCompareExchange64(&tz_failures, 0, 0)) {
        return 0;
    }
    const char *why = !tz_owned()                  ? "entry_changed"
                      : !tz_pins(0)                ? "block_changed"
                      : tz_live && !tz_live_pins() ? "live_changed"
                                                   : NULL;
    if (why) {
        tz_stage = why;
        InterlockedIncrement64(&tz_failures);
        return 0;
    }
    return 1;
}
static void tz_restore(void) {
    InterlockedExchange(&tz_active, 0);
    tz_pending_clear();
    tz_record_clear(); /* the record's zones give their references back */
    InterlockedExchange(&tz_apart_count, 0);
    tz_record = 0;
    tz_unpark(); /* a slot changed meanwhile stays as it is */
    if (!tz_installed) {
        return;
    }
    if (!tz_swap(tz_patched_word, tz_original_word)) {
        return; /* a foreign value stays */
    }
    tz_installed = 0;
    tz_restored = 1;
}
#endif
