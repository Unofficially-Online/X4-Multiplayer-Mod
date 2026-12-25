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
/* The ships that left a dock in that step, for a joiner (players/slots/pilot_join_modules.h). */
static unsigned bpose_departed_at(uint64_t tick, uint64_t *ids, unsigned capacity) {
    const bpose_departures *d = &bpose_departed[tick & 1u];
    const unsigned n = d->tick != tick ? 0 : d->count < capacity ? d->count : capacity;
    memcpy(ids, d->ids, n * sizeof(ids[0]));
    return n;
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

/* Who asks? X4's refresh of a ship's flight limits is the one that writes them into the simulation, and X4 runs it when
 * it builds a ship's flight controller, while the ship still has its undock controller. This PC's own view asks too, and
 * not only in the phases nlh_scope knows (the player's camera, the glow and the jets of engines), as often as this PC
 * happens to. So the refresh is looked for on the stack; the few questions about a ship leaving a dock can afford it. */
#define BPOSE_DOCK_REFRESH X4_RVA_NAVIGATION_CONTROLLER_UPDATE_ENGINE_PARAMETERS
#define BPOSE_DOCK_REFRESH_SIZE 0xb9fu
#define BPOSE_DOCK_FRAMES 16u /* the refresh is the fourth or fifth of X4's functions above ours */
#define BPOSE_DOCK_ASKERS 8u  /* others named in the log, each once */
static USHORT (*bpose_dock_capture_test)(void **frames, unsigned capacity); /* tests: the stack of a question */
static uint64_t bpose_dock_askers[BPOSE_DOCK_ASKERS]; /* the frame thread's alone, as the count */
static unsigned bpose_dock_asker_count;
/* Crash note DOCK_ASKED: X4's functions above a question that was not the refresh's, as offsets of 9.00. */
static void bpose_dock_note(void **frames, unsigned n) {
    char row[320];
    uint64_t key = 0;
    int at = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE DOCK_ASKED step=%llu frames=",
                      (unsigned long long)stats.issued);
    for (unsigned k = 0, x4 = 0; k < n && x4 < 10; k++) {
        if (X4R((uintptr_t)frames[k]) < 0x6fa9000u) {
            const unsigned long long rva = (unsigned long long)X4R(frames[k]);
            key = key * 31u + rva;
            at += snprintf(row + at, sizeof(row) - (size_t)at, "%s%llx", x4++ ? "," : "", rva);
        }
    }
    for (unsigned i = 0; i < bpose_dock_asker_count; i++) {
        if (bpose_dock_askers[i] == key) {
            return;
        }
    }
    if (bpose_dock_asker_count < BPOSE_DOCK_ASKERS) {
        bpose_dock_askers[bpose_dock_asker_count++] = key;
        at += snprintf(row + at, sizeof(row) - (size_t)at, "\r\n");
        crash_note_write(row, at);
    }
}
static int bpose_dock_refreshes(void) {
    void *frames[BPOSE_DOCK_FRAMES];
    const unsigned n = bpose_dock_capture_test ? bpose_dock_capture_test(frames, BPOSE_DOCK_FRAMES)
                                               : unwind_capture(0, BPOSE_DOCK_FRAMES, frames, NULL);
    for (unsigned k = 0; k < n; k++) {
        const uintptr_t in = (uintptr_t)frames[k] - (uintptr_t)X4P(BPOSE_DOCK_REFRESH);
        if (in && in <= BPOSE_DOCK_REFRESH_SIZE) {
            return 1;
        }
    }
    bpose_dock_note(frames, n);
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
    const uint64_t id = *(const uint64_t *)(ship + 8);
    if (undock ? !id : !bpose_departing(id, stats.issued, 0) && !pdock_undocking(ship, ctrl)) {
        return contact;
    }
    /* Everybody gets the same answer, but only the refresh's question may count and enter the list, which decides the
     * next step's limit on every PC. */
    if (nlh_scope() || !bpose_dock_refreshes()) {
        return 1;
    }
    if (undock && !bpose_departing(id, stats.issued, 1)) {
        return contact; /* the list is full: a failure, counted */
    }
    InterlockedIncrement64(&bpose_undocks);
    if (!contact) {
        InterlockedIncrement64(&bpose_undock_changes);
    }
    return 1;
}

/* Would the simulation's question above keep the dock limit for this ship, whatever its contact list says? Reads only.
 * Ships' movement spread over cores (X4MP_FIGHT_MOVE) has no frame thread, so there the question gets X4's own answer:
 * such a ship moves in X4's walk instead, on the frame thread. */
static __attribute__((unused)) int bpose_dock_leaving(const unsigned char *ship) {
    const unsigned char *ctrl = NULL, *vt = NULL;
    uint64_t id = 0;
    if (!bpose_on() || bpose_mode != BPOSE_SIM || !stats.active || boot_phase != 3 || !bpose_is_ship(ship) ||
        !read_local(ship + 0x200, &ctrl, 8) || !ctrl || !read_local(ctrl, &vt, 8) ||
        !read_local(ship + 8, &id, 8)) {
        return 0;
    }
    return vt == X4P(UNDOCK_CONTROLLER_VTABLE) ||
           (vt == X4P(0x2c51158u) && (bpose_departing(id, stats.issued, 0) || pdock_undocking(ship, ctrl)));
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
    bpose_dock_asker_count = 0;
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
