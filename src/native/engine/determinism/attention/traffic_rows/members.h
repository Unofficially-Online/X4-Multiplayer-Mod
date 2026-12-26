/* Traffic rows, part: a running sum over the members of every traffic network (REGION_CAMERA traffic_members=). */

/* A member is one small ship of a station's traffic before X4 makes it real: its way and its start time decide where
 * it appears. MASS_TRAFFIC total_draws only counts the dice: two PCs can come level again and still hold other members,
 * and one of them appears beside a player much later, at another place on each PC. So the members themselves are summed,
 * by X4's own key (0x8bd190: its way's place in the object's list, ten times the start time), at Zone::Move's ready check in
 * every TP_MEMBERS_EVERYth step, when the traffic's thread is parked. The running sum never comes level again: one
 * row apart stays apart. It only reads; X4MP_TRAFFIC_SUM=0 leaves it out. It starts again TP_MEMBERS_SETTLE steps after a
 * join's restart, which every PC has in the same step. */
#define TP_MEMBERS_EVERY 16u /* with 4 it took 0.045 ms a step */
#define TP_MEMBERS_SETTLE 64u
#define TP_MEMBERS_MOST 65536u /* more entries than this in one object is no list */
static struct {
    SRWLOCK lock;
    int off;
    uint64_t from, seen, sum;     /* the restart it began behind, members counted, their sum */
    uint64_t tick, now, now_sum;  /* the last counted step's own */
    uint64_t bad, ticks;          /* lists that could not be read; its own time (QPC) */
} tp_members;
static uint64_t tp_zone_key(void *zone);
static void tp_members_reset(void) {
    char text[4];
    const DWORD got = GetEnvironmentVariableA("X4MP_TRAFFIC_SUM", text, sizeof(text));
    AcquireSRWLockExclusive(&tp_members.lock);
    tp_members.off = got == 1 && text[0] == '0';
    tp_members.from = tp_members.seen = tp_members.sum = 0;
    tp_members.tick = tp_members.now = tp_members.now_sum = 0;
    tp_members.bad = tp_members.ticks = 0;
    ReleaseSRWLockExclusive(&tp_members.lock);
}
/* One object's members into count and sum; 0 when its list could not be read. */
static int tp_members_object(const unsigned char *object, uint64_t key, uint64_t *count, uint64_t *sum) {
    uintptr_t list[2] = {0, 0};
    if (!read_local(object + X4_OFF_MASS_TRAFFIC_OBJECT_MEMBERS, list, sizeof(list))) {
        return 0;
    }
    if (list[0] == list[1]) {
        return 1;
    }
    const uintptr_t bytes = list[1] - list[0];
    if (!list[0] || list[1] < list[0] || bytes % X4_MASS_TRAFFIC_MEMBER_ENTRY_SIZE ||
        bytes / X4_MASS_TRAFFIC_MEMBER_ENTRY_SIZE > TP_MEMBERS_MOST) {
        return 0;
    }
    uint64_t seen = 0, total = 0;
    for (uintptr_t at = list[0]; at < list[1]; at += X4_MASS_TRAFFIC_MEMBER_ENTRY_SIZE) {
        struct {
            uint64_t id;
            double start;
            uint64_t other;
            const unsigned char *way;
        } entry;
        uint32_t place = 0;
        if (!read_local((const void *)at, &entry, sizeof(entry)) || !entry.way ||
            !read_local(entry.way + X4_OFF_MASS_TRAFFIC_WAY_PLACE, &place, sizeof(place))) {
            return 0;
        }
        const double tenths = entry.start * 10.0;
        const uint32_t start = tenths > -2.0e9 && tenths < 2.0e9 ? (uint32_t)(int32_t)tenths : 0x80000000u;
        total += lockstep_mix(key ^ lockstep_mix((uint64_t)place << 32 | start));
        ++seen;
    }
    *count += seen;
    *sum += total;
    return 1;
}
/* 0x834ca9, before X4's own check: this zone's network, on whichever thread moves the zone. from: the last join's
 * restart, 0 without one. */
static void tp_members_note(unsigned char *network, void *zone, uint64_t from) {
    const uint64_t tick = stats.issued;
    if (tp_members.off || tick % TP_MEMBERS_EVERY || (from && tick < from + TP_MEMBERS_SETTLE)) {
        return;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    unsigned char *objects[128];
    const unsigned n = tq_objects(network, objects, 128);
    const uint64_t key = tp_zone_key(zone);
    uint64_t count = 0, sum = 0, bad = 0;
    for (unsigned i = 0; i < n; i++) {
        bad += !tp_members_object(objects[i], lockstep_mix(key + i + 1u), &count, &sum);
    }
    QueryPerformanceCounter(&t1);
    AcquireSRWLockExclusive(&tp_members.lock);
    if (tp_members.from != from) {
        tp_members.from = from;
        tp_members.seen = tp_members.sum = tp_members.bad = 0;
    }
    if (tp_members.tick != tick) {
        tp_members.tick = tick;
        tp_members.now = tp_members.now_sum = 0;
    }
    tp_members.seen += count;
    tp_members.sum += count ? lockstep_mix(sum ^ lockstep_mix(tick)) : 0;
    tp_members.now += count;
    tp_members.now_sum += sum;
    tp_members.bad += bad;
    tp_members.ticks += (uint64_t)(t1.QuadPart - t0.QuadPart);
    ReleaseSRWLockExclusive(&tp_members.lock);
}
/* traffic_members=FROM/COUNTED/SUM, the last counted step's own _now=STEP/MEMBERS/SUM, _bad and its time. */
static void tp_members_status(status_row *row) {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    AcquireSRWLockShared(&tp_members.lock);
    if (!tp_members.off) {
        status_key(row, "traffic_members");
        status_append_u64(row, tp_members.from);
        status_append_text(row, "/");
        status_append_u64(row, tp_members.seen);
        status_append_text(row, "/");
        status_append_hex64(row, tp_members.sum);
        status_key(row, "traffic_members_now");
        status_append_u64(row, tp_members.tick);
        status_append_text(row, "/");
        status_append_u64(row, tp_members.now);
        status_append_text(row, "/");
        status_append_hex64(row, tp_members.now_sum);
        status_u64(row, "traffic_members_bad", tp_members.bad);
        status_u64(row, "traffic_members_us",
                   f.QuadPart > 0 ? (uint64_t)((double)tp_members.ticks * 1000000.0 / (double)f.QuadPart) : 0);
    }
    ReleaseSRWLockShared(&tp_members.lock);
}
