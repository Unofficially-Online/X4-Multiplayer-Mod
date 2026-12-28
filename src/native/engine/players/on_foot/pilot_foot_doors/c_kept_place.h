/* Pilot foot doors, part kept in C in both builds: where X4's own player stands when X4 asks if they are at a
 * door.
 * X4's presence test (0x739e30) takes the entity's place in the door's frame from the picture's copy of the
 * transforms (0x3dde10), which X4 writes once in an update. In the first step behind an arrival that copy can
 * be older on one PC than on another: the same door then opens one step apart, and its two listeners take
 * their numbers in different steps. Here the test gets the simulation's place of X4's own player at the
 * current time, the one the test for the walking slots 2..N (pfdoor_slot_near) has used from the start. The
 * room, the filter and the cylinder stay X4's own. Everybody else keeps the copy: whether their live place is
 * this step's or the last one's hangs on the order of the room's list, which the copy does not.
 * One call is pointed at a stub that adds the trigger (X4 holds it in r15) and jumps to pfplace_ask.
 * No stop reason: when the place or the page is not as studied, or the simulation's place cannot be had, X4's
 * copy answers as before.
 * Status, behind the why row (c_kept_why.h):
 *   door_place=installed/asks/yes/cold/sum:turned/far/faults:step/metres/who:own/step/metres
 * Alike on all PCs, unless each has other people near: asks; yes, by the place given; cold, a yes for a door
 * whose animations are not there (the wrapper takes that back); sum, over all places given. Each PC's own:
 * turned, asks that the copy and the simulation answer differently; far, those of them with the two more than
 * a metre apart; faults; the step, the distance and the entity (1: X4's own player, 0: somebody else) of the
 * last far one; how many far ones were X4's own player's, and the step and the distance of the first. */

#define PFPLACE_SITE 0x739fb4u /* in the presence test: call 0x3dde10(entity, out, component, 0) */
#define PFPLACE_COPY 0x3dde10u
#define PFPLACE_STUB_BYTES 17u
typedef void *(*pfplace_copy_fn)(void *entity, float *inout, void *component, unsigned char flag);
static const unsigned char pfplace_head[5] = {0xe8, 0x57, 0x3e, 0xca, 0xff};
#define pfplace_head X4EXPECT(PFPLACE_SITE, pfplace_head, 5)
static struct {
    int installed;
    volatile LONG64 asks, yes, cold, sum, turned, apart, faults;
    volatile LONG64 last_step, last_metres, last_who, own, own_step, own_metres;
    pfplace_copy_fn copy; /* X4's, set at install (a test may set its own) */
    unsigned char *page;  /* made once, at the first install (UI thread) */
    unsigned char patched[5];
} pfplace;

/* The door's part animations are not there yet: the wrapper answers no whatever X4 says. */
static int pfplace_cold(const void *component) {
    const void *parts = NULL;
    uintptr_t bounds[2] = {0, 0};
    if (!x4_positional_read_animations_at(component, &parts, sizeof(parts))) {
        return 0;
    }
    return !parts || (read_local(parts, bounds, sizeof(bounds)) && bounds[0] == bounds[1]);
}
/* given: the one of the two that X4 gets. */
static void pfplace_count(int own, const void *component, const void *trigger, const float copy[16],
                          const float place[16], const float given[16]) {
    float *box = NULL, b[14];
    uint64_t h = 0xcbf29ce484222325ull;
    for (unsigned i = 0; i < 3; i++) {
        uint32_t bits;
        memcpy(&bits, &given[i], 4);
        h = (h ^ bits) * 0x100000001b3ull;
    }
    InterlockedExchangeAdd64(&pfplace.sum, (LONG64)h);
    if (!x4_trigger_read_box_at(trigger, &box, 8) || !box || !read_local(box, b, sizeof(b))) {
        return;
    }
    if (pfdoor_in_cylinder(given, b)) {
        InterlockedIncrement64(&pfplace.yes);
        if (pfplace_cold(component)) {
            InterlockedIncrement64(&pfplace.cold);
        }
    }
    if (pfdoor_in_cylinder(place, b) == pfdoor_in_cylinder(copy, b)) {
        return;
    }
    InterlockedIncrement64(&pfplace.turned);
    const float dx = copy[0] - place[0], dy = copy[1] - place[1], dz = copy[2] - place[2];
    const float square = dx * dx + dy * dy + dz * dz;
    if (!(square <= 1.0f)) {
        const LONG64 metres = square < 1.0e12f ? (LONG64)sqrtf(square) : -1;
        InterlockedIncrement64(&pfplace.apart);
        InterlockedExchange64(&pfplace.last_step, (LONG64)stats.issued);
        InterlockedExchange64(&pfplace.last_metres, metres);
        InterlockedExchange64(&pfplace.last_who, own);
        if (own && InterlockedIncrement64(&pfplace.own) == 1) {
            InterlockedExchange64(&pfplace.own_step, (LONG64)stats.issued);
            InterlockedExchange64(&pfplace.own_metres, metres);
        }
    }
}
/* Called by the stub in X4's test (main thread, the door pass of each player's update). X4 has laid the
 * identity into `inout` and reads the place from it afterwards; it ignores what comes back. */
static void *pfplace_ask(void *entity, float *inout, void *component, void *trigger) {
    __attribute__((aligned(16))) float copy[16], place[16];
    double now = 0;
    int placed = 0;
    memcpy(copy, inout, sizeof(copy));
    memcpy(place, inout, sizeof(place));
    pfplace.copy(entity, copy, component, 0);
    InterlockedIncrement64(&pfplace.asks);
    if (pftr_relative && pnat_fn.time && pnat_fn.time(&now)) {
        __try {
            pftr_relative(entity, place, now, component, 0);
            placed = 1;
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            placed = 0;
        }
    }
    if (!placed) {
        InterlockedIncrement64(&pfplace.faults);
        memcpy(inout, copy, sizeof(copy));
        return inout;
    }
    const int own = entity == pslot_p1;
    const float *const given = own ? place : copy;
    pfplace_count(own, component, trigger, copy, place, given);
    memcpy(inout, given, sizeof(place));
    return inout;
}
/* mov r9, r15 (the trigger, in place of the flag that is always 0 there); jmp [ask]. */
static void pfplace_stub(unsigned char *p, const void *ask) {
    static const unsigned char trigger[3] = {0x4d, 0x89, 0xf9};
    memcpy(p, trigger, sizeof(trigger));
    pview_abs_jump(p + sizeof(trigger), ask);
}
static int pfplace_make(void) {
    DWORD old;
    if (pfplace.page) {
        return 1;
    }
    unsigned char *const page = pslot_alloc_page();
    if (!page) {
        return 0;
    }
    pfplace_stub(page, (void *)pfplace_ask);
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_EXECUTE_READ, &old)) {
        VirtualFree(page, 0, MEM_RELEASE);
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, PFPLACE_STUB_BYTES);
    pfplace.page = page;
    return 1;
}
/* on: behind the wrapper's own install, which has checked the test's fingerprint (this call lies in it); off:
 * before its restore, so that a second install finds the test as X4 has it. */
static void pfplace_install(int on) {
    if (on && pfdoor_installed && !pfplace.installed) {
        pfplace.asks = pfplace.yes = pfplace.cold = pfplace.sum = 0;
        pfplace.turned = pfplace.apart = pfplace.faults = 0;
        pfplace.last_step = pfplace.last_metres = pfplace.last_who = 0;
        pfplace.own = pfplace.own_step = pfplace.own_metres = 0;
        if (memcmp(X4P(PFPLACE_SITE), pfplace_head, 5) || !pfplace_make()) {
            return;
        }
        pfplace.copy = (pfplace_copy_fn)(X4P(PFPLACE_COPY));
        const int32_t rel = (int32_t)((intptr_t)pfplace.page - (intptr_t)(X4P(PFPLACE_SITE) + 5));
        pfplace.patched[0] = 0xe8;
        memcpy(pfplace.patched + 1, &rel, 4);
        pfplace.installed = pview_cas(PFPLACE_SITE, pfplace_head, pfplace.patched, 5);
    } else if (!on && pfplace.installed && pview_cas(PFPLACE_SITE, pfplace.patched, pfplace_head, 5)) {
        pfplace.installed = 0;
    }
}
/* The row's part, 0 when it does not fit (the rest of the row stays). */
static int pfplace_status(char *out, size_t capacity) {
    if (!pfplace.installed) {
        return 0;
    }
    const int n = snprintf(
            out, capacity, " door_place=1/%lld/%lld/%lld/%llx:%lld/%lld/%lld:%lld/%lld/%lld:%lld/%lld/%lld",
            (long long)pfplace.asks, (long long)pfplace.yes, (long long)pfplace.cold,
            (unsigned long long)pfplace.sum, (long long)pfplace.turned, (long long)pfplace.apart,
            (long long)pfplace.faults, (long long)pfplace.last_step, (long long)pfplace.last_metres,
            (long long)pfplace.last_who, (long long)pfplace.own, (long long)pfplace.own_step,
            (long long)pfplace.own_metres);
    if (n <= 0 || (size_t)n >= capacity) {
        if (capacity) {
            out[0] = 0;
        }
        return 0;
    }
    return n;
}
