/* A ship can leave a dock before its local contact list updates. Keep the dock speed limit
 * during the controller handoff and while the agent is actively undocking. Keep real contacts
 * and the normal limit calculation, including travel and boost exceptions. */
#define BPOSE_DOCK_TEST 0x7dae86u
#define BPOSE_DOCK_SIZE 11u
#define BPOSE_DOCK_HEAD_SHA "89d7b73fc521ca0cb988dc932d43dd1b8e3c17f7c5a30eacc69948e09be87b6f"
#define BPOSE_DOCK_STUB BPOSE_SITES
#define BPOSE_CODE_SIZE (0x10u * (BPOSE_SITES + 1u))
static const unsigned char bpose_dock_original[BPOSE_DOCK_SIZE] = {0x48, 0x83, 0xb9, 0xb8, 0x0b, 0,
                                                                   0,    0,    0x48, 0x8b, 0xd9};
static unsigned char bpose_dock_patched[BPOSE_DOCK_SIZE];
static int bpose_dock_done;
static volatile LONG64 bpose_undocks, bpose_undock_changes;
#ifndef X4MP_RUST_BODY_POSE
/* MoveWorker only. Keep both ticks so a different ship's departure cannot evict this one.
 * No pointers are retained. The runtime ID is only compared with itself on this client. */
typedef struct {
    uint64_t tick;
    unsigned count;
    uint64_t ids[256];
} bpose_departures;
static bpose_departures bpose_departed[2];
static int bpose_departing(uint64_t id, uint64_t tick, int undock) {
    if (!id) {
        return 0;
    }
    for (unsigned age = 0; age <= (undock ? 0u : 1u) && age <= tick; age++) {
        bpose_departures *d = &bpose_departed[(tick - age) & 1u];
        if (d->tick == tick - age) {
            for (unsigned i = 0; i < d->count; i++) {
                if (d->ids[i] == id) {
                    return 1;
                }
            }
        }
    }
    if (!undock) {
        return 0;
    }
    bpose_departures *d = &bpose_departed[tick & 1u];
    if (d->tick != tick) {
        d->tick = tick;
        d->count = 0;
    }
    if (d->count >= sizeof(d->ids) / sizeof(d->ids[0])) {
        bpose_stage = "departures";
        InterlockedIncrement64(&bpose_failures);
        return 0;
    }
    d->ids[d->count++] = id;
    return 1;
}
#endif

static int bpose_is_ship(const unsigned char *ship) {
    static const uint32_t vts[5] = {0x2b7d738u, 0x2b7feb8u, 0x2b82440u, 0x2b9bff8u, 0x2b99a88u};
    const unsigned char *vt = *(const unsigned char *const *)ship;
    for (unsigned i = 0; i < 5; i++) {
        if (vt == X4P(vts[i])) {
            return 1;
        }
    }
    return 0;
}

static int bpose_dock_contact(const unsigned char *ship) {
    const int contact = *(const uint64_t *)(ship + 0xbb8) != 0;
    if (!bpose_on() || bpose_mode != BPOSE_SIM || !stats.active || boot_phase != 3 ||
        GetCurrentThreadId() != ui_thread || !bpose_is_ship(ship) ||
        *(const int *)(ship + 0x1ec) != 7) {
        return contact;
    }
    const unsigned char *ctrl = *(const unsigned char *const *)(ship + 0x200);
    if (!ctrl) {
        return contact;
    }
    const int undock = *(const unsigned char *const *)ctrl == X4P(UNDOCK_CONTROLLER_VTABLE);
    if ((!undock && *(const unsigned char *const *)ctrl != X4P(0x2c51158u)) ||
        *(const unsigned char *const *)(ctrl + (undock ? 0x70 : 0x28)) != ship) {
        return contact;
    }
    for (unsigned i = 0; i < pilot_slot_count; i++) {
        if (pilot_slots[i].object == ship) {
            return contact;
        }
    }
    if (!bpose_departing(*(const uint64_t *)(ship + 8), stats.issued, undock) &&
        (undock || !pdock_undocking(ship, ctrl))) {
        return contact;
    }
    InterlockedIncrement64(&bpose_undocks);
    if (!contact) {
        InterlockedIncrement64(&bpose_undock_changes);
    }
    return 1;
}

/* The prologue has already saved rbx. Copy rcx to rbx before the call, then test al for
 * the conditional jump. The intervening SIMD store preserves the flags. */
static int bpose_dock_code(void) {
    const unsigned char code[BPOSE_DOCK_SIZE] = {0x48, 0x8b, 0xd9, 0xe8, 0, 0, 0, 0, 0x84, 0xc0, 0x90};
    const intptr_t delta =
            (intptr_t)(bpose_page + 0x10 * BPOSE_DOCK_STUB) - (intptr_t)(X4P(BPOSE_DOCK_TEST) + 8);
    if (delta < INT32_MIN || delta > INT32_MAX) {
        return 0;
    }
    const int32_t rel = (int32_t)delta;
    memcpy(bpose_dock_patched, code, sizeof(code));
    memcpy(bpose_dock_patched + 4, &rel, 4);
    return 1;
}
static int bpose_dock_state(void) {
    const void *p = X4P(BPOSE_DOCK_TEST);
    if (!memcmp(p, bpose_dock_original, BPOSE_DOCK_SIZE)) {
        return 0;
    }
    return bpose_dock_done && !memcmp(p, bpose_dock_patched, BPOSE_DOCK_SIZE) ? 1 : -1;
}

static void bpose_dock_reset(void) {
#ifndef X4MP_RUST_BODY_POSE
    memset(bpose_departed, 0, sizeof(bpose_departed));
#endif
    bpose_undocks = bpose_undock_changes = 0;
}
static int bpose_dock_install(void) {
    bpose_dock_done = 1;
    if (view_cas_bytes(BPOSE_DOCK_TEST, bpose_dock_original, bpose_dock_patched, BPOSE_DOCK_SIZE)) {
        return 1;
    }
    bpose_dock_done = 0;
    return 0;
}
static int bpose_dock_restore(void) {
    if (!bpose_dock_done) {
        return 1;
    }
    const int state = bpose_dock_state();
    if (state == 0 || (state == 1 && view_cas_bytes(BPOSE_DOCK_TEST, bpose_dock_patched, bpose_dock_original,
                                                    BPOSE_DOCK_SIZE))) {
        bpose_dock_done = 0;
        return 1;
    }
    return 0;
}
static int bpose_dock_overlaps(uintptr_t a, uintptr_t b) {
    const uintptr_t s = (uintptr_t)X4P(BPOSE_DOCK_TEST);
    return *(volatile int *)&bpose_dock_done && s < b && s + BPOSE_DOCK_SIZE > a;
}
static void bpose_dock_original_copy(uintptr_t a, unsigned char *copy, size_t bytes) {
    if (!bpose_dock_overlaps(a, a + bytes)) {
        return;
    }
    const uintptr_t s = (uintptr_t)X4P(BPOSE_DOCK_TEST);
    for (unsigned k = 0; k < BPOSE_DOCK_SIZE; k++) {
        if (s + k >= a && s + k < a + bytes) {
            copy[s + k - a] = bpose_dock_original[k];
        }
    }
}
