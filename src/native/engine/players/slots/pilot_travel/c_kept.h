/* Pilot travel, kept C part (C in both builds: pilot_travel.h includes it at its place, the Rust build's
 * rust.h at its end): the two vtable swaps of the cruise and their check, the site bytes, the trampolines and
 * the page near the sites, the pins, install and uninstall through view_cas_bytes, the tick check and arm
 * (RESHAPE CORE-REQUESTS: pilot_travel). */
static void **ptrv_auto_entry(void) {
    return (void **)(void *)(X4P(PTRV_AUTO_VTABLE) + 8u * PTRV_AUTO_ROLL_SLOT);
}
/* X4's answer there is the option and nothing else. */
static int ptrv_auto_pin(void) {
    const unsigned char *const at = X4P(PTRV_AUTO_ROLL);
    unsigned char now[8];
    int32_t rel;
    if (!read_local(at, now, 8) || now[0] != 0x0f || now[1] != 0xb6 || now[2] != 0x05 || now[7] != 0xc3) {
        return 0;
    }
    memcpy(&rel, now + 3, 4);
    return at + 7 + rel == X4P(PTRV_CRUISE_AUTOROLL);
}
static int ptrv_cruise_install(void) {
    if (!script_rng_slot_swap(PTRV_CRUISE_SPEED_ENTRY, X4P(PTRV_CRUISE_SPEED), (void *)ptrv_cruise_speed)) {
        return 0;
    }
    if (!script_rng_slot_swap(PTRV_CRUISE_ROLL_ENTRY, X4P(PTRV_CRUISE_ROLL), (void *)ptrv_cruise_roll)) {
        (void)script_rng_slot_swap(PTRV_CRUISE_SPEED_ENTRY, (void *)ptrv_cruise_speed,
                                   X4P(PTRV_CRUISE_SPEED));
        return 0;
    }
    if (!pnat_swap8(ptrv_auto_entry(), X4P(PTRV_AUTO_ROLL), (void *)ptrv_auto_roll, 1)) {
        (void)script_rng_slot_swap(PTRV_CRUISE_ROLL_ENTRY, (void *)ptrv_cruise_roll, X4P(PTRV_CRUISE_ROLL));
        (void)script_rng_slot_swap(PTRV_CRUISE_SPEED_ENTRY, (void *)ptrv_cruise_speed,
                                   X4P(PTRV_CRUISE_SPEED));
        return 0;
    }
    ptrv_cruise_done = 1;
    return 1;
}
static void ptrv_cruise_restore(void) {
    if (!ptrv_cruise_done) {
        return;
    }
    const int a =
            script_rng_slot_swap(PTRV_CRUISE_SPEED_ENTRY, (void *)ptrv_cruise_speed, X4P(PTRV_CRUISE_SPEED));
    const int b =
            script_rng_slot_swap(PTRV_CRUISE_ROLL_ENTRY, (void *)ptrv_cruise_roll, X4P(PTRV_CRUISE_ROLL));
    const int c = pnat_swap8(ptrv_auto_entry(), (void *)ptrv_auto_roll, X4P(PTRV_AUTO_ROLL), 1);
    if (!a || !b || !c) {
        ptrv_why = "restore";
    }
    ptrv_cruise_done = 0;
}
static int ptrv_cruise_owned(void) {
    return !ptrv_cruise_done ||
           (*(void *volatile *)(X4P(PTRV_CRUISE_SPEED_ENTRY)) == (void *)ptrv_cruise_speed &&
            *(void *volatile *)(X4P(PTRV_CRUISE_ROLL_ENTRY)) == (void *)ptrv_cruise_roll &&
            *(void *volatile *)ptrv_auto_entry() == (void *)ptrv_auto_roll);
}

static unsigned ptrv_length(unsigned i) {
    return ptrv_sites[i].op == PTRV_OP_JCC ? 6u : 5u;
}
/* The site's bytes aimed at `to`: X4's (its routine) or ours (the site's trampoline). */
static void ptrv_bytes(unsigned i, const unsigned char *to, unsigned char out[6]) {
    const ptrv_site *s = &ptrv_sites[i];
    const unsigned n = ptrv_length(i);
    const int32_t rel = (int32_t)((intptr_t)to - (intptr_t)(X4P(s->site) + n));
    if (s->op == PTRV_OP_JCC) {
        out[0] = 0x0f;
        out[1] = 0x84;
        memcpy(out + 2, &rel, 4);
    } else {
        out[0] = s->op == PTRV_OP_CALL ? 0xe8 : 0xe9;
        memcpy(out + 1, &rel, 4);
        out[5] = 0;
    }
}
static void ptrv_original(unsigned i, unsigned char out[6]) {
    ptrv_bytes(i, X4P(ptrv_sites[i].target), out);
}
/* jmp [rip]; abs64 rule */
static void ptrv_write_trampoline(unsigned char *p, unsigned i) {
    p[0] = 0xff;
    p[1] = 0x25;
    memset(p + 2, 0, 4);
    memcpy(p + 6, &ptrv_rules[i], 8);
}
static int ptrv_pins(void) {
    for (unsigned i = 0; i < sizeof(ptrv_fn_pins) / sizeof(*ptrv_fn_pins); i++) {
        if (!hash_ok(X4P(ptrv_fn_pins[i].rva), ptrv_fn_pins[i].size, ptrv_fn_pins[i].sha)) {
            pin_failed_rva = ptrv_fn_pins[i].rva;
            return 0;
        }
    }
    for (unsigned i = 0; i < PTRV_SITES; i++) {
        const ptrv_site *s = &ptrv_sites[i];
        unsigned char want[6], now[6];
        const unsigned n = ptrv_length(i);
        ptrv_original(i, want);
        if (s->block > s->site || s->site + n > s->block + s->block_size ||
            !hash_ok(X4P(s->block), s->block_size, s->block_sha) || !read_local(X4P(s->site), now, n) ||
            memcmp(now, want, n)) {
            pin_failed_rva = s->site;
            return 0;
        }
    }
    if (!ptrv_auto_pin()) {
        pin_failed_rva = PTRV_AUTO_ROLL;
        return 0;
    }
    return 1;
}
static unsigned char *ptrv_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(0x900000u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x60000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, PTRV_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reachable = 1;
            for (unsigned i = 0; i < PTRV_SITES; i++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(ptrv_sites[i].site) + 6);
                if (d <= INT32_MIN + 0x10000 || d >= INT32_MAX - 0x10000) {
                    reachable = 0;
                }
            }
            if (reachable) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static void ptrv_uninstall(void) {
    if (!ptrv_installed) {
        return;
    }
    ptrv_installed = 0; /* the rules call X4's routines as they are from here on */
    ptrv_cruise_restore();
    for (unsigned i = 0; i < PTRV_SITES; i++) {
        unsigned char original[6];
        ptrv_original(i, original);
        if (!view_cas_bytes(ptrv_sites[i].site, ptrv_patched[i], original, ptrv_length(i))) {
            ptrv_why = "restore";
        }
    }
}
/* The trampolines and the sites (CAS of each 16-byte block a site touches). 0 refused, nothing written. */
static int ptrv_install(void) {
    if (ptrv_installed) {
        return 1;
    }
    if (!ptrv_page) {
        ptrv_page = ptrv_alloc_page();
    }
    if (!ptrv_page) {
        ptrv_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(ptrv_page, PTRV_PAGE, PAGE_READWRITE, &old)) {
        ptrv_why = "page";
        return 0;
    }
    memset(ptrv_page, 0xcc, PTRV_PAGE);
    for (unsigned i = 0; i < PTRV_SITES; i++) {
        ptrv_write_trampoline(ptrv_page + i * PTRV_TRAMP, i);
    }
    if (!VirtualProtect(ptrv_page, PTRV_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        ptrv_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ptrv_page, PTRV_PAGE);
    ptrv_installed = 1;
    for (unsigned i = 0; i < PTRV_SITES; i++) {
        unsigned char original[6];
        ptrv_original(i, original);
        ptrv_bytes(i, ptrv_page + i * PTRV_TRAMP, ptrv_patched[i]);
        if (!view_cas_bytes(ptrv_sites[i].site, original, ptrv_patched[i], ptrv_length(i))) {
            for (unsigned j = 0; j < i; j++) {
                unsigned char o[6];
                ptrv_original(j, o);
                view_cas_bytes(ptrv_sites[j].site, ptrv_patched[j], o, ptrv_length(j));
            }
            ptrv_installed = 0;
            ptrv_why = "site";
            return 0;
        }
    }
    if (!ptrv_cruise_install()) {
        ptrv_uninstall();
        ptrv_why = "cruise";
        return 0;
    }
    return 1;
}
static int ptrv_check(void) {
    if (!ptrv_installed) {
        return 1;
    }
    if (!ptrv_cruise_owned()) {
        if (!strcmp(ptrv_check_why, "-")) {
            ptrv_check_why = "cruise_lost";
        }
        return 0;
    }
    for (unsigned i = 0; i < PTRV_SITES; i++) {
        unsigned char now[6];
        if (!read_local(X4P(ptrv_sites[i].site), now, ptrv_length(i)) ||
            memcmp(now, ptrv_patched[i], ptrv_length(i))) {
            if (!strcmp(ptrv_check_why, "-")) {
                ptrv_check_why = "site_lost";
            }
            return 0;
        }
    }
    return 1;
}
/* gate.pilot_travel(): before the snapshot load and the first admitted frame, on the UI thread; 1 armed. */
static int ptrv_arm(void) {
    if (ptrv_installed) {
        return stats.active != 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        ptrv_why = "late";
        return 0;
    }
    if (!ptrv_pins()) {
        ptrv_why = "pins";
        return 0;
    }
    if (!ptrv_install()) {
        return 0;
    }
    ptrv_armed = 1;
    return 1;
}
/* Player 1 behind a Resync or in a continued save. X4 reads from the save that its own player is in travel mode,
 * but starts no drive for it, and every drive in that save is at rest: the mode shows and the ship creeps. So its
 * drive starts as X4's setter starts it (0x710ed0: the mode first, then the start), once, in the same step as
 * players 2..N's (pilot_start.h), from the death module's pass, outside every scope. A drive that runs stays. */
static void ptrv_first(uint64_t tick) {
    unsigned char *player, *const ship = pnat_ship, runs = 0;
    int activity = 0;
    void *drive = NULL;
    if (tick != pilot_start + PSTART_LAG || !ptrv_installed || !uirep_armed || !ship || pilot_slots[0].dead ||
        !(player = pnat_player()) || !read_local(player + UIREP_PLAYER_ACTIVITY, &activity, 4) ||
        activity != UIREP_ACTIVITY_TRAVEL) {
        return;
    }
    uirep_fn.drive(ship, &drive);
    if (drive && (!read_local((unsigned char *)drive + UIREP_DRIVE_ACTIVE, &runs, 1) || runs)) {
        return;
    }
    const int can = drive && uirep_fn.can_travel(ship);
    if (can && ptrv_target_test) {
        ptrv_target_test(PTRV_KIND_START, ship, 0.0);
    } else if (can) {
        ((ptrv_fn)(void *)(X4P(PTRV_START)))(ship, 0.0);
    }
    pdeath_event(can ? "travel" : "notravel", 1);
}
