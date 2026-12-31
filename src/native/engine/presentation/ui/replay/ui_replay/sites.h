/* UI replay, part: the call specs; the soft target sites, the pin table and the pin check; X4's
 * functions. */

/* ---- Call specs: the generic calls and the queue editor ---- */

/* The generic calls: an argument spec and what a captured call returns (the check-only variant's answer, or
 * 1). Spec letters: P the player, C a component pointer, I a UniverseID, b a byte, w a word, V a pointer to
 * 16 bytes, s a string, k the check-only flag (set: the call is a query and passes), - passed through as
 * 0. */
static const uirep_call_spec uirep_call_specs[] = {
        {UIREP_H_AP_START, "PCVbbbk",
         UIREP_RET_ONE}, /* player, target, offset, r9, 5th, flag (+0xc3 of the guidance), check only */
        {UIREP_H_AP_STOP, "Pbbbk", UIREP_RET_PREDICT},
        {UIREP_H_QUICKDOCK, "P", UIREP_RET_ONE},
        {UIREP_H_DOCKAT, "Ik", UIREP_RET_PREDICT}, /* container, check only */
        {UIREP_H_DOCKREASON, "Ik", UIREP_RET_PREDICT},
        {UIREP_H_UNDOCK, "Pk",
         UIREP_RET_PREDICT}, /* player, check only: the status UndockPlayerShip turns into its text */
        {UIREP_H_WGROUP_ACTIVE, "Ibw", UIREP_RET_ONE}, /* defensible, primary, group (1-based) */
        {UIREP_H_WGROUP_SET, "IIbwb", UIREP_RET_ONE}, /* defensible, weapon, primary, group, active */
        {UIREP_H_WMODE, "Is", UIREP_RET_ONE}, /* weapon, mode */
        {UIREP_H_FASSIST, "P", UIREP_RET_ONE}, /* the player: its assist, its controller's (void) */
        {UIREP_H_TURRET_MODE, "w",
         UIREP_RET_ONE}, /* turret group number of the singleton's ship, 1-based (void) */
        {UIREP_H_TURRET_MISSILE, "w", UIREP_RET_ONE},
        {UIREP_H_DRONES, "w", UIREP_RET_ONE}, /* drone type 1..3 (void) */
        {UIREP_H_DRONE_MODE, "w", UIREP_RET_ONE},
        {UIREP_H_LAUNCH_LASERTOWER, "Is",
         UIREP_RET_ONE}, /* the launching ship, the deployable's macro name (void) */
        {UIREP_H_LAUNCH_MINE, "Is", UIREP_RET_ONE},
        {UIREP_H_LAUNCH_NAVBEACON, "Is", UIREP_RET_ONE},
        {UIREP_H_LAUNCH_PROBE, "Is", UIREP_RET_ONE},
        {UIREP_H_LAUNCH_SATELLITE, "Is", UIREP_RET_ONE},
        {UIREP_H_WEAPON_ARMED, "Ib", UIREP_RET_ONE},
        {UIREP_H_WEAPON_AMMO, "Is", UIREP_RET_ONE},
        {UIREP_H_TGROUP_MODE, "Iisss", UIREP_RET_ONE},
        {UIREP_H_TGROUP_ARMED, "Iissb", UIREP_RET_ONE},
        {UIREP_H_TURRETS_MODE, "Is", UIREP_RET_ONE},
        {UIREP_H_TURRETS_ARMED, "Ib", UIREP_RET_ONE},
        {UIREP_H_MTURRETS_MODE, "Is", UIREP_RET_ONE},
        {UIREP_H_MTURRETS_ARMED, "Ib", UIREP_RET_ONE},
        {UIREP_H_NTURRETS_MODE, "Is", UIREP_RET_ONE},
        {UIREP_H_NTURRETS_ARMED, "Ib", UIREP_RET_ONE},
        {UIREP_H_DRONE_SET_MODE, "Iss", UIREP_RET_ONE},
        {UIREP_H_DRONE_TYPE_ARMED, "Isb", UIREP_RET_ONE},
        {UIREP_H_DRONES_ARMED, "Ib", UIREP_RET_ONE},
        {UIREP_H_ACTIVATE, "Ib", UIREP_RET_ONE},
        {UIREP_H_SELF_DESTRUCT, "I", UIREP_RET_ONE},
        {UIREP_H_DROP_CARGO, "Isw", UIREP_RET_ONE},
        {UIREP_H_SCAN_START, "PC--",
         UIREP_RET_ONE}, /* the player, the target; the action's data and the force flag go as 0 */
        {UIREP_H_COVER_FACTION, "Is", UIREP_RET_ONE}, /* the ship, the faction ("" none) (void) */
        {UIREP_H_COVER_LAST, "s", UIREP_RET_ONE}, /* the faction (void) */
        {UIREP_H_STANCE, "Is", UIREP_RET_ONE},
        {UIREP_H_CONSOLE_LIGHT, "Iss", UIREP_RET_ONE}, /* the room, the console's connection, on or off */
        {UIREP_H_CINE_ACTIVATE, "-", UIREP_RET_ONE}, /* (rcx) (void) */
        {UIREP_H_CINE_LIVESTREAM, "-C", UIREP_RET_ONE}, /* (rcx, the component to watch) (void) */
        {UIREP_H_CINE_TARGET, "-w", UIREP_RET_ONE}, /* (rcx, an int) (void) */
        {UIREP_H_CINE_LOCATION, "-w", UIREP_RET_ONE},
        {UIREP_H_CINE_DEACTIVATE, "-b", UIREP_RET_ONE}};
/* (rcx, a flag) (void) */ /* the ship, the stance (void) */
/* The queue editor (family queue), Lua-run events in call order, applied in the probe's frame: q is an order
 * index (as the capturing menu saw the queue), o an index with that order's own number behind it, u a 32-bit
 * value taken as it is, p a coordination point as the menus count them (uirep_point_number), the create's answer is predicted (UIREP_RET_ORDER), void returns nothing. */
static const uirep_call_spec uirep_queue_specs[] = {
        {UIREP_H_CREATE3, "Isbbb",
         UIREP_RET_ORDER}, /* controllable, order definition, default, override, temporary */
        {UIREP_H_DEPLOY, "I", UIREP_RET_ORDER},
        {UIREP_H_ENABLE, "Iq", UIREP_RET_ONE},
        {UIREP_H_ADJUST, "Iqqbbk", UIREP_RET_PREDICT}, /* idx, newidx, enabled, forcestates, check only */
        {UIREP_H_REMOVE2, "Iqbkb", UIREP_RET_PREDICT}, /* idx, playercancelled, check only, onlyimmediate */
        {UIREP_H_RESET, "Iqb", UIREP_RET_VOID}, /* idx, usedefault */
        {UIREP_H_PLANNED_ENABLE, "Ik", UIREP_RET_PREDICT},
        {UIREP_H_PLANNED_REMOVE, "I", UIREP_RET_VOID},
        {UIREP_H_LOOP, "Iqk", UIREP_RET_PREDICT},
        {UIREP_H_LOOP_CURRENT, "Iqbbk", UIREP_RET_VOID},
        {UIREP_H_RESET_LOOP, "I", UIREP_RET_VOID},
        {UIREP_H_FAILURE_REMOVE, "Iu", UIREP_RET_VOID}, /* the failure's ID, as X4 numbers it: no index */
        {UIREP_H_FAILURE_DEFAULT, "I", UIREP_RET_VOID},
        /* Coordination points: a ship waits at one until it is released. A point has a number, or it is an order's. */
        {UIREP_H_POINT_SET, "Iopk", UIREP_RET_PREDICT}, /* the order, the point's number, check only */
        {UIREP_H_POINT_REMOVE, "Io", UIREP_RET_VOID},
        {UIREP_H_POINT_RELEASE, "p", UIREP_RET_VOID},
        {UIREP_H_POINT_RELEASE_ORDER, "Io", UIREP_RET_VOID},
        {UIREP_H_POINT_AUTO, "pbb", UIREP_RET_VOID}, /* released by itself: when all are there, when one is */
        {UIREP_H_POINT_AUTO_ORDER, "Iobb", UIREP_RET_VOID}};
static const uirep_call_spec *uirep_queue_spec_of(unsigned hook) {
    for (unsigned i = 0; i < sizeof(uirep_queue_specs) / sizeof(*uirep_queue_specs); i++) {
        if (uirep_queue_specs[i].hook == hook) {
            return &uirep_queue_specs[i];
        }
    }
    return NULL;
}
/* In a queue event's first byte, beside its hook: names of orders follow (queue.h). */
#define UIREP_Q_NAMED 0x80u
_Static_assert(UIREP_HOOKS <= UIREP_Q_NAMED, "a hook's number and the bit beside it");
/* hook, seen (2), the arguments, the predicted index (4) of a create, and with UIREP_Q_NAMED a name (8) for each
 * order index; 0 = not a valid queue event. */
static unsigned uirep_queue_length(const unsigned char *data, unsigned n) {
    const uirep_call_spec *c = n >= 3 ? uirep_queue_spec_of(data[0] & ~UIREP_Q_NAMED) : NULL;
    unsigned at = 3, places = 0;
    if (!c) {
        return 0;
    }
    for (unsigned i = 0; c->spec[i]; i++) {
        unsigned need = c->spec[i] == 'I'                        ? UIREP_REF
                        : c->spec[i] == 'q' || c->spec[i] == 'u' ? 4
                        : c->spec[i] == 'p'                      ? 4
                        : c->spec[i] == 'o'                      ? 12
                        : c->spec[i] == 'b'                      ? 1
                                                                 : 0;
        if (c->spec[i] == 's') {
            if (at >= n || data[at] > UIREP_STRING_MAX) {
                return 0;
            }
            need = 1u + data[at];
        }
        if (need > n - at) {
            return 0;
        }
        at += need;
        places += c->spec[i] == 'q';
    }
    if (c->returns == UIREP_RET_ORDER) {
        if (n - at < 4) {
            return 0;
        }
        at += 4;
    }
    if (data[0] & UIREP_Q_NAMED) {
        if (!places || n - at < 8 * places) {
            return 0;
        }
        at += 8 * places;
    }
    return at;
}
static const uirep_call_spec *uirep_spec_of(unsigned hook) {
    for (unsigned i = 0; i < UIREP_CALL_SPECS; i++) {
        if (uirep_call_specs[i].hook == hook) {
            return &uirep_call_specs[i];
        }
    }
    return NULL;
}
#ifndef X4MP_RUST_UI_REPLAY /* callers calls.h, queue.h are C only; Rust: calls_capture.rs check_only_at */
static int uirep_spec_checkonly(const char *spec) {
    const char *k = strchr(spec, 'k');
    return k ? (int)(k - spec) : -1;
}
#endif

/* ---- X4 code: the soft target sites, the pins, X4's functions ---- */

/* The soft target blocks: five bytes inside one aligned 16-byte block (one CAS), the continuation behind each
 * block. The clear block starts across a 16-byte boundary, so the patch sits on the lookup's result in front
 * of it (mov rbx,rax; test rax,rax; jne 0xaecfdc): the stride repeats those and goes on to the stock error
 * path at 0xaecfcb without a component. */
static const struct {
    unsigned rva, resume;
    unsigned char bytes[5];
} uirep_sites[UIREP_SITES] = {
        {0xaecfc3u, 0xaed0b3u, {0x48, 0x8b, 0xd8, 0x48, 0x85}}, /* mov rbx,rax; test rax,rax */
        {0xaed115u,
         0xaed219u,
         {0x41, 0x0f, 0xb6, 0x6d, 0x31}}, /* movzx ebp,byte [r13+0x31]: rbx = the target, r13 = the element */
        {0xde9c41u,
         0xde9c4au,
         {0x83, 0xfe, 0x18, 0x0f, 0x87}}, /* cmp esi,24; ja: has the point a name of its own? esi is used for its text only */
};
#define UIREP_LABEL_NUMBERED 0xde9d13u /* where that jump goes: the point is called by its number */
static const struct {
    unsigned rva, size;
    const char *sha;
} uirep_pin_table[] = {
        {0x710ed0u, 1268,
         "9ec1a432995414451cee06a8e063412551a756680fb20e3e6a32097dfa90c4c9"}, /* the activity setter */
        {0x55aeb0u, 142,
         "b95c394b389e23c19cd668e9d15d5210cafde0810e5ebe1d3d957a73757b2a51"}, /* the player's ship */
        {0x7e1c80u, 301,
         "f60d70b2f2888c1ae13328d2ca150332b3f47df28b5dddbcc3b85280ceae8a5c"}, /* can travel: vfunc1008 */
        {0x6d6d80u, 40,
         "4e40c27773f0457d146b6307457bffe330fa2fc92c933d4c53d6199954d1c0aa"}, /* the ship's travel drive */
        {0x314e80u, 34,
         "69af1b534cdebe97eee6c3732cfc8fbb7ac33bf31e991ec53f92933ad43121cc"}, /* a stored ID's component */
        {0x3e73f0u, 355, "bac88a495e92607e803b53d50bb580380adcfeca989e59cc465d4ccbd0dd586c"}, /* target set */
        {0x3e7560u, 288,
         "a9edb6b8cfea1d92476c39ac4f09760431e347dba5a66ddb14242241be5abeee"}, /* target clear */
        {0xaecb60u, 1915,
         "eec1c6e468a9a2dfa26dab7fd4915b96aea64f5d4a78d7c8d4afc1e48d32fa57"}, /* the UI's target writer */
        {0xaf1db0u, 0x1ccc,
         "bd760df9eaf2e6bb4203a012be153bdfef709853df591149f4f86cefa7e42eae"}, /* the weapon group keys */
        {0xde9720u, 4339, "7aed70d49acef19d6d777a74b227271f79a43c7d096cf48e334182ea808e7ac8"}, /* the map's points */
        {UIREP_NUM_ORDERS, 0xae,
         "3986c71ab2b808b44a27f37c0e7ff3338b09f6a8057187ba5ea8c4a9eb133bd6"}, /* GetNumOrders */
        {0x1135bc0u, 0x300,
         "d0148366c93c695bedf997aad74fe065379ced6b1b147d5d73d14d1c442dce72"}, /* MD set_player_target */
        {0x1135f20u, 0x3a,
         "7ed58062e2316ef6581bf44921b466a3aac4b45a8924f506d4fbc16303832af2"}, /* MD clear_player_target */
};
#ifndef X4MP_RUST_UI_REPLAY /* Rust: pins_verify.rs */
static int uirep_pins(void) {
    if (!uirep_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < UIREP_HOOKS; i++) {
            if (!(ok = hash_ok(X4P(uirep_hooks[i].rva), uirep_hooks[i].pin, uirep_hooks[i].sha) &&
                       !memcmp(X4P(uirep_hooks[i].rva), UIREP_HOOK_BYTES(i), uirep_hooks[i].prefix))) {
                pin_failed_rva = uirep_hooks[i].rva;
            }
        }
        for (unsigned i = 0; ok && i < UIREP_PIN_COUNT; i++) {
            if (!(ok = hash_ok(X4P(uirep_pin_table[i].rva), uirep_pin_table[i].size,
                               uirep_pin_table[i].sha))) {
                pin_failed_rva = uirep_pin_table[i].rva;
            }
        }
        for (unsigned i = 0; ok && i < UIREP_SITES; i++) {
            if (!(ok = !memcmp(X4P(uirep_sites[i].rva), uirep_sites[i].bytes, 5))) {
                pin_failed_rva = uirep_sites[i].rva;
            }
        }
        if (ok && ((void **)(X4P(UIREP_MD_SET_VTABLE)))[3] != (void *)(X4P(UIREP_MD_SET_FN))) {
            ok = 0;
            pin_failed_rva = UIREP_MD_SET_VTABLE;
        }
        if (ok && ((void **)(X4P(UIREP_MD_CLEAR_VTABLE)))[3] != (void *)(X4P(UIREP_MD_CLEAR_FN))) {
            ok = 0;
            pin_failed_rva = UIREP_MD_CLEAR_VTABLE;
        }
        uirep_pins_checked = ok ? 1 : -1;
    }
    return uirep_pins_checked == 1;
}
#endif /* X4MP_RUST_UI_REPLAY */
static unsigned char uirep_can_travel_vtable(void *ship) {
    return ((unsigned char (*)(void *))(*(void ***)ship)[UIREP_SHIP_CAN_TRAVEL])(ship);
}
static void uirep_use_image(void) {
    uirep_fn.set_activity = (void (*)(void *, int))(X4P(0x710ed0u));
    uirep_fn.can_travel = uirep_can_travel_vtable;
    uirep_fn.drive = (void **(*)(void *, void **))(X4P(0x6d6d80u));
    uirep_fn.target_set = (void (*)(void *, const void *, unsigned char))(X4P(0x3e73f0u));
    uirep_fn.target_clear = (void (*)(void *))(X4P(0x3e7560u));
    uirep_fn.find = (void *(*)(void *, uint64_t, unsigned))(X4P(0xced70u));
    uirep_fn.enter = pslot_enter;
    uirep_fn.leave = pslot_leave;
    uirep_fn.portable = world_identity_portable;
    /* X4's own FFI exports (by name, as the Lua's ffi.C finds them: the same on every build) */
    HMODULE image = GetModuleHandleW(NULL);
    uirep_fn.class_of = (const char *(*)(uint64_t))(void (*)(void))GetProcAddress(image, "GetComponentClass");
    uirep_fn.context = (uint64_t (*)(uint64_t, const char *, unsigned char))(void (*)(void))GetProcAddress(
            image, "GetContextByClass");
    uirep_fn.position = (uirep_posrot (*)(uint64_t, uint64_t))(void (*)(void))GetProcAddress(
            image, "GetPositionalOffset");
}

#ifndef X4MP_RUST_UI_REPLAY /* Rust: replays_arm.rs */
static int uirep_fail(const char *why) {
    uirep_stage_name = "failed";
    if (!strcmp(uirep_why, "-")) {
        uirep_why = why;
    }
    uirep_failed = 1;
    return 0;
}
#endif /* X4MP_RUST_UI_REPLAY */
