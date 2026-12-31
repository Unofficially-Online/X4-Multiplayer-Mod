/* Traffic rows, part: a running sum over the lanes of every traffic object that is switched on (traffic_lanes=). */

/* X4 lays a traffic object's lanes when it switches the object on (0x8aacb0 -> 0x8ad220), from the path trees of the
 * big objects around it. The members then ride on those lanes. So when two PCs part in the members, this row says
 * whether they already had other lanes. Per lane: where it starts and ends (+0x10, +0x20: three floats each) and its
 * speed (+0x80). SUM does not know the order in the list, ORDER does. It only reads, once per switch-on, on the
 * thread that did it; X4MP_TRAFFIC_SUM=0 leaves it out with the members' sum. It starts again with that sum.
 * The last ones are named, too (_at=STEP:ZONE:LANES:MEMBERS, the newest first): MEASURED in hl88-loop, one PC switched one
 * object more on than the other and sent four craft out of it, and no row said where. */
#define TP_LANES_MOST 65536u /* more entries than this is no list */
#define TP_LANES_NAMED 8u
_Static_assert(X4_OFF_MASS_TRAFFIC_OBJECT_LANES_END == X4_OFF_MASS_TRAFFIC_OBJECT_LANES + 8u, "one read");
_Static_assert(X4_OFF_MASS_TRAFFIC_LANE_END == X4_OFF_MASS_TRAFFIC_LANE_START + 16u, "one read");
/* what lies behind a lane is another lane on one PC and anything on another */
_Static_assert(X4_OFF_MASS_TRAFFIC_LANE_SPEED + 4u <= X4_MASS_TRAFFIC_LANE_SIZE, "inside the lane");
static struct {
    SRWLOCK lock;
    uint64_t from, builds, lanes, sum, order, bad;
    uint64_t tick, last; /* the last switch-on: its step and its lanes */
    struct {
        uint64_t tick, zone, lanes, members;
    } at[TP_LANES_NAMED]; /* the switch-on n at n % TP_LANES_NAMED, counted by builds */
} tp_lanes;
static void tp_lanes_reset(void) {
    AcquireSRWLockExclusive(&tp_lanes.lock);
    tp_lanes.from = tp_lanes.builds = tp_lanes.lanes = tp_lanes.sum = tp_lanes.order = tp_lanes.bad = 0;
    tp_lanes.tick = tp_lanes.last = 0;
    ReleaseSRWLockExclusive(&tp_lanes.lock);
}
/* The portable key of the zone a traffic object is in; 0: none. */
static uint64_t tp_lanes_zone(const unsigned char *traffic) {
    void *zone = NULL;
    if (!read_local(traffic + X4_OFF_TRAFFIC_OBJECT_ZONE, &zone, sizeof(zone)) || !zone) {
        (void)read_local(traffic + X4_OFF_TRAFFIC_OBJECT_ZONE_FALLBACK, &zone, sizeof(zone));
    }
    return zone ? tp_zone_key(zone) : 0;
}
/* Right behind X4's switch-on, for an object that went from off to on. */
static void tp_lanes_note(const unsigned char *traffic) {
    const uint64_t from = (uint64_t)InterlockedCompareExchange64(&tp_rebuild_tick, 0, 0), tick = stats.issued;
    if (tp_members.off || (from && tick < from + TP_MEMBERS_SETTLE)) {
        return;
    }
    uintptr_t list[2] = {0, 0};
    uint64_t sum = 0, order = 0, bad = 0;
    const int known = read_local(traffic + X4_OFF_MASS_TRAFFIC_OBJECT_LANES, list, sizeof(list));
    const uint64_t count = known && list[0] && list[1] >= list[0] ? (list[1] - list[0]) / sizeof(void *) : 0;
    if (!known || list[1] < list[0] || count > TP_LANES_MOST) {
        bad = 1;
    }
    for (uint64_t i = 0; !bad && i < count; i++) {
        const unsigned char *lane = NULL;
        uint32_t ends[8] = {0}, speed = 0;
        if (!read_local((const void *)(list[0] + i * sizeof(void *)), &lane, sizeof(lane)) || !lane ||
            !read_local(lane + X4_OFF_MASS_TRAFFIC_LANE_START, ends, sizeof(ends)) ||
            !read_local(lane + X4_OFF_MASS_TRAFFIC_LANE_SPEED, &speed, sizeof(speed))) {
            bad = 1;
            break;
        }
        uint64_t one = speed + 1u;
        for (unsigned k = 0; k < 8; k++) {
            one = k % 4u == 3u ? one : lockstep_mix(one ^ ends[k]); /* the fourth of each is no coordinate */
        }
        sum += one;
        order += lockstep_mix(one + i);
    }
    uintptr_t members[2] = {0, 0};
    (void)read_local(traffic + X4_OFF_MASS_TRAFFIC_OBJECT_MEMBERS, members, sizeof(members));
    const uint64_t zone = tp_lanes_zone(traffic),
                   riders = members[1] > members[0] ? (members[1] - members[0]) / X4_MASS_TRAFFIC_MEMBER_ENTRY_SIZE : 0;
    AcquireSRWLockExclusive(&tp_lanes.lock);
    if (tp_lanes.from != from) {
        tp_lanes.from = from;
        tp_lanes.builds = tp_lanes.lanes = tp_lanes.sum = tp_lanes.order = tp_lanes.bad = 0;
    }
    if (bad) {
        tp_lanes.bad++;
    } else {
        const uint64_t place = tp_lanes.builds++ % TP_LANES_NAMED;
        tp_lanes.at[place].tick = tick;
        tp_lanes.at[place].zone = zone;
        tp_lanes.at[place].lanes = count;
        tp_lanes.at[place].members = riders;
        tp_lanes.lanes += count;
        tp_lanes.sum += lockstep_mix(sum ^ count);
        tp_lanes.order += lockstep_mix(order ^ count);
        tp_lanes.tick = tick;
        tp_lanes.last = count;
    }
    ReleaseSRWLockExclusive(&tp_lanes.lock);
}
/* traffic_lanes=BUILDS/LANES/SUM/ORDER, the last switch-on's own _last=STEP/LANES, _bad. */
static void tp_lanes_status(status_row *row) {
    AcquireSRWLockShared(&tp_lanes.lock);
    if (!tp_members.off) {
        status_key(row, "traffic_lanes");
        status_append_u64(row, tp_lanes.builds);
        status_append_text(row, "/");
        status_append_u64(row, tp_lanes.lanes);
        status_append_text(row, "/");
        status_append_hex64(row, tp_lanes.sum);
        status_append_text(row, "/");
        status_append_hex64(row, tp_lanes.order);
        status_key(row, "traffic_lanes_last");
        status_append_u64(row, tp_lanes.tick);
        status_append_text(row, "/");
        status_append_u64(row, tp_lanes.last);
        status_u64(row, "traffic_lanes_bad", tp_lanes.bad);
        for (uint64_t n = 0; n < TP_LANES_NAMED && n < tp_lanes.builds; n++) {
            const uint64_t place = (tp_lanes.builds - 1 - n) % TP_LANES_NAMED;
            if (n) {
                status_append_text(row, ",");
            } else {
                status_key(row, "traffic_lanes_at");
            }
            status_append_u64(row, tp_lanes.at[place].tick);
            status_append_text(row, ":");
            status_append_hex64(row, tp_lanes.at[place].zone);
            status_append_text(row, ":");
            status_append_u64(row, tp_lanes.at[place].lanes);
            status_append_text(row, ":");
            status_append_u64(row, tp_lanes.at[place].members);
        }
    }
    ReleaseSRWLockShared(&tp_lanes.lock);
}
