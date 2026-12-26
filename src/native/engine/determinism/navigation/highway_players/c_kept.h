/* Highway players, kept C part (included by highway_players.h in the C build and by rust.h in the Rust
 * build): the rules' table, the trampolines written as machine code on a near page, the original bytes, the
 * pins, the page, install, uninstall, check and arming. The trampolines call the Rust rules by their C
 * names; the arming writes the Rust state by its C names. RESHAPE CORE-REQUESTS: highway_players. */

static void *const hwp_rules[HWP_SITES] = {(void *)hwp_rule_0,  (void *)hwp_rule_1,  (void *)hwp_rule_2,
                                           (void *)hwp_rule_3,  (void *)hwp_rule_4,  (void *)hwp_rule_5,
                                           (void *)hwp_rule_6,  (void *)hwp_rule_7,  (void *)hwp_rule_8,
                                           (void *)hwp_rule_9,  (void *)hwp_rule_10, (void *)hwp_rule_11,
                                           (void *)hwp_rule_12, (void *)hwp_rule_13, (void *)hwp_rule_14};

/* ---- The page and the sites ---- */

/* mov r8|rdx, <context>; [mov r9, <highway>;] jmp [rip]; abs64 rule */
static void hwp_write_trampoline(unsigned char *p, unsigned i) {
    unsigned n = 0;
    memcpy(p + n, hwp_sites[i].mov, 3);
    n += 3;
    if (hwp_sites[i].mov2[0]) {
        memcpy(p + n, hwp_sites[i].mov2, 3);
        n += 3;
    }
    p[n] = 0xff;
    p[n + 1] = 0x25;
    memset(p + n + 2, 0, 4);
    memcpy(p + n + 6, &hwp_rules[i], 8);
}
static void hwp_original(unsigned i, unsigned char out[5]) {
    const int32_t rel =
            (int32_t)((intptr_t)(X4P(hwp_sites[i].target)) - (intptr_t)(X4P(hwp_sites[i].site) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
}

/* ---- A player leaves the tree, their seat goes on ---- */

/* X4's change of a player's parent gives the ship that player left to the highway's traffic, where a player's
 * controls find no way out. X4 has one player, so it does not ask who else is aboard: here the ship goes when the
 * last player has left it. While anybody is on foot the players of slots 2..N hang off the tree with their seats
 * going on (players/on_foot/pilot_foot_body): they have not left at all. */
static int hwp_hand_install(void);
static void hwp_park(int on) {
    hwp_parking = on;
    if (on && hwp_installed) {
        (void)hwp_hand_install(); /* a player without a ship of their own parks before any take */
    }
}
/* A player, seated or on foot, is aboard that ship: X4's own question of the one who moves, the first ship up from
 * their place (a ship docked aboard another is the one that counts; a station answers for itself). A parked player's
 * place is kept too, and at X4's call the one who moves has their new place already. */
static int hwp_aboard(const unsigned char *ship) {
    for (unsigned k = 1; ship && k <= PILOT_SLOTS; k++) {
        unsigned char *at = NULL;
        if (hwp_aboard_ship) {
            at = hwp_aboard_ship(k);
        } else if (k == 1) {
            at = pfslot_ship_of(pfslot_p1_place());
        } else if (pslots[k].seated && pslots[k].player &&
                   read_local(pslots[k].player + X4_OFF_COMPONENT_PARENT, &at, 8)) {
            at = pfslot_ship_of(at);
        }
        if (at == ship) {
            return 1;
        }
    }
    return 0;
}
static void hwp_hand(void *scene, void *ship) {
    if (hwp_parking || hwp_aboard(ship)) {
        InterlockedIncrement64(&hwp_kept_out);
        return;
    }
    hwp_hand_native(scene, ship);
}
#define HWP_HAND_TRAMP (HWP_SITES * HWP_TRAMP) /* on the page, behind the sites' */
static void hwp_hand_call(const void *target, unsigned char out[5]) {
    const int32_t rel = (int32_t)((intptr_t)target - (intptr_t)(X4P(HWP_HAND_SITE) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
}
/* Behind the seats' arming (the foot bodies' pin of that function reads X4's own bytes): at the first take of a
 * ship or the first park. 1 in place. */
static int hwp_hand_install(void) {
    unsigned char original[5];
    if (hwp_hand_installed) {
        return 1;
    }
    if (!hwp_page) {
        hwp_why = "hand";
        return 0;
    }
    hwp_hand_call(X4P(HWP_ADD_SCENE), original);
    hwp_hand_call(hwp_page + HWP_HAND_TRAMP, hwp_hand_patched);
    if (!view_cas_bytes(HWP_HAND_SITE, original, hwp_hand_patched, 5)) {
        hwp_why = "hand";
        return 0;
    }
    hwp_hand_installed = 1;
    return 1;
}
static void hwp_hand_uninstall(void) {
    unsigned char original[5];
    if (!hwp_hand_installed) {
        return;
    }
    hwp_hand_call(X4P(HWP_ADD_SCENE), original);
    if (!view_cas_bytes(HWP_HAND_SITE, hwp_hand_patched, original, 5)) {
        hwp_why = "restore";
        return;
    }
    hwp_hand_installed = 0;
}
/* The site as it should be: ours when installed, else X4's call of the hand-over. */
static int hwp_hand_intact(void) {
    unsigned char now[5], want[5];
    hwp_hand_call(X4P(HWP_ADD_SCENE), want);
    return read_local(X4P(HWP_HAND_SITE), now, 5) &&
           !memcmp(now, hwp_hand_installed ? hwp_hand_patched : want, 5);
}

/* Another module's pin over [rva, rva+size) (determinism/attention/region_camera.h rc_pins_ok): these sites
 * read as X4's. */
static void hwp_original_view(unsigned rva, unsigned char *copy, unsigned size) {
    if (!hwp_installed) {
        return;
    }
    for (unsigned i = 0; i < HWP_SITES; i++) {
        unsigned char original[5];
        hwp_original(i, original);
        for (unsigned b = 0; b < 5; b++) {
            const unsigned at = hwp_sites[i].site + b;
            if (at >= rva && at < rva + size) {
                copy[at - rva] = original[b];
            }
        }
    }
    if (hwp_hand_installed) {
        unsigned char original[5];
        hwp_hand_call(X4P(HWP_ADD_SCENE), original);
        for (unsigned b = 0; b < 5; b++) {
            if (HWP_HAND_SITE + b >= rva && HWP_HAND_SITE + b < rva + size) {
                copy[HWP_HAND_SITE + b - rva] = original[b];
            }
        }
    }
}
static int hwp_pins(void) {
    for (unsigned i = 0; i < sizeof(hwp_fn_pins) / sizeof(*hwp_fn_pins); i++) {
        if (!hash_ok(X4P(hwp_fn_pins[i].rva), hwp_fn_pins[i].size, hwp_fn_pins[i].sha)) {
            pin_failed_rva = hwp_fn_pins[i].rva;
            return 0;
        }
    }
    for (unsigned i = 0; i < HWP_SITES; i++) {
        const hwp_site *s = &hwp_sites[i];
        unsigned char want[5], now[5];
        hwp_original(i, want);
        if (s->block > s->site || s->site + 5 > s->block + s->block_size ||
            !hash_ok(X4P(s->block), s->block_size, s->block_sha) || !read_local(X4P(s->site), now, 5) ||
            memcmp(now, want, 5)) {
            pin_failed_rva = s->site;
            return 0;
        }
    }
    if (!hwp_hand_intact()) {
        pin_failed_rva = HWP_HAND_SITE;
        return 0;
    }
    hwp_hand_native = (hwp_leave_fn)(void *)(X4P(HWP_ADD_SCENE));
    hwp_fn.camera = (hwp_out_fn)(void *)(X4P(HWP_CAMERA_CTRL));
    hwp_fn.ship = (hwp_out_fn)(void *)(X4P(HWP_PLAYER_SHIP));
    hwp_fn.id = (hwp_id_fn)(void *)(X4P(HWP_PLAYER_ID));
    hwp_fn.highway_vt = X4P(HWP_HIGHWAY_VT);
    hwp_fn.leave_scene = (hwp_leave_fn)(void *)(X4P(HWP_LEAVE_SCENE));
    return 1;
}
/* X4's own call for its player's ship: out of the scene's traffic (its controller there, its booster), back into the
 * highway. 0 faulted. */
static int hwp_free_ship(unsigned char *scene, unsigned char *ship) {
    __try {
        hwp_fn.leave_scene(scene, ship);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return 0;
    }
    return 1;
}
/* A player whose body was off the tree leaves this ship for good (into a suit, by the airlock), their seat has ended:
 * the park left X4's hand-over out, and X4 asks only once. So it comes now, by X4's own condition: the first highway
 * above the ship has a scene. Not while another player is aboard; a ship that is traffic already stays as it is, as in
 * X4's call. */
static void hwp_player_left(unsigned char *ship) {
    unsigned char *at = NULL, *scene = NULL;
    if (!hwp_hand_installed || !ship || hwp_aboard(ship) ||
        !read_local(ship + X4_OFF_COMPONENT_PARENT, &at, 8)) {
        return; /* before the first take of a ship X4's own call did it */
    }
    unsigned char *const parent = at;
    for (unsigned depth = 0; at && depth < HWP_DEPTH; depth++) {
        const unsigned char *vt = NULL;
        if (!read_local(at, &vt, 8)) {
            return;
        }
        if (vt == hwp_fn.highway_vt) {
            if (read_local(at + HWP_SCENE, &scene, 8) && scene && scene != parent) {
                InterlockedIncrement64(&hwp_given);
                hwp_hand_native(scene, ship);
            }
            return;
        }
        if (!read_local(at + X4_OFF_COMPONENT_PARENT, &at, 8)) {
            return;
        }
    }
}
static unsigned char *hwp_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(0x7a0000u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, HWP_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reachable = 1;
            for (unsigned i = 0; i < HWP_SITES; i++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(hwp_sites[i].site) + 5);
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

/* ---- Install, check, restore ---- */

static void hwp_uninstall(void) {
    if (!hwp_installed) {
        return;
    }
    hwp_installed = 0; /* the rules answer X4's from here on */
    hwp_hand_uninstall();
    for (unsigned i = 0; i < HWP_SITES; i++) {
        unsigned char original[5];
        hwp_original(i, original);
        if (!view_cas_bytes(hwp_sites[i].site, hwp_patched[i], original, 5)) {
            hwp_why = "restore";
        }
    }
    hwp_installed = hwp_hand_installed; /* not put back: the stop sees it (core/gate/finish.h) */
}
/* The trampolines and the sites (CAS of each 16-byte block a site touches). 0 refused, nothing written. */
static int hwp_install(void) {
    if (hwp_installed) {
        return 1;
    }
    if (!hwp_page) {
        hwp_page = hwp_alloc_page();
    }
    if (!hwp_page) {
        hwp_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(hwp_page, HWP_PAGE, PAGE_READWRITE, &old)) {
        hwp_why = "page";
        return 0;
    }
    memset(hwp_page, 0xcc, HWP_PAGE);
    for (unsigned i = 0; i < HWP_SITES; i++) {
        hwp_write_trampoline(hwp_page + i * HWP_TRAMP, i);
    }
    { /* the hand-over's: jmp [rip]; abs64 */
        static const unsigned char jump[6] = {0xff, 0x25};
        void *const hand = (void *)hwp_hand;
        memcpy(hwp_page + HWP_HAND_TRAMP, jump, 6);
        memcpy(hwp_page + HWP_HAND_TRAMP + 6, &hand, 8);
    }
    if (!VirtualProtect(hwp_page, HWP_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        hwp_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), hwp_page, HWP_PAGE);
    memset(hwp_records, 0, sizeof(hwp_records));
    hwp_parking = 0;
    hwp_installed = 1;
    for (unsigned i = 0; i < HWP_SITES; i++) {
        unsigned char original[5];
        hwp_original(i, original);
        const int32_t rel =
                (int32_t)((intptr_t)(hwp_page + i * HWP_TRAMP) - (intptr_t)(X4P(hwp_sites[i].site) + 5));
        hwp_patched[i][0] = 0xe8;
        memcpy(hwp_patched[i] + 1, &rel, 4);
        if (!view_cas_bytes(hwp_sites[i].site, original, hwp_patched[i], 5)) {
            for (unsigned j = 0; j < i; j++) {
                unsigned char o[5];
                hwp_original(j, o);
                view_cas_bytes(hwp_sites[j].site, hwp_patched[j], o, 5);
            }
            hwp_installed = 0;
            hwp_why = "site";
            return 0;
        }
    }
    return 1;
}
static const char *hwp_check_why = "-";
static int hwp_check(void) {
    if (!hwp_installed) {
        return 1;
    }
    for (unsigned i = 0; i < HWP_SITES; i++) {
        unsigned char now[5];
        if (!read_local(X4P(hwp_sites[i].site), now, 5) || memcmp(now, hwp_patched[i], 5)) {
            if (!strcmp(hwp_check_why, "-")) {
                hwp_check_why = "site_lost";
            }
            return 0;
        }
    }
    if (hwp_hand_installed && !hwp_hand_intact()) {
        if (!strcmp(hwp_check_why, "-")) {
            hwp_check_why = "hand_lost";
        }
        return 0;
    }
    return 1;
}
/* gate.highway_players(): before the snapshot load and the first admitted frame, on the UI thread; 1
 * armed. */
static int hwp_arm(void) {
    if (hwp_installed) {
        return stats.active != 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        hwp_why = "late";
        return 0;
    }
    if (!hwp_pins()) {
        hwp_why = "pins";
        return 0;
    }
    if (!hwp_install()) {
        return 0;
    }
    hwp_armed = 1;
    return 1;
}
