/* Part of players/missions/mission_owners.h: the order in which missions were active.
 * X4 numbers every change of the active place (the mission's number, the next one in the manager; all 0 when nothing is
 * active), and a script's remove_mission activate="previous" takes the mission with the highest. A course takes the
 * place on its player's client alone, in the Guidance script's frame, so such a frame leaves the numbers as it found
 * them and a mission made in it has none: the simulation's choice is the same on every client, and never a course.
 * SIMULATION-AFFECTING. Frame thread. */

static struct {
    uint64_t id;
    uint32_t number;
} mpp_order[MPP_ORDER_MAX];
static unsigned mpp_order_count;
static uint32_t mpp_order_next;
static int mpp_order_open;
static volatile LONG64 mpp_order_back; /* numbers put back */
static volatile LONG64 mpp_order_left; /* Guidance frames whose numbers could not be read */

static int mpp_order_missions(const unsigned char *m, unsigned char **begin, size_t *n) {
    unsigned char *end = NULL;
    if (!sample_read(m + UIMIS_MISSIONS, begin, 8) || !sample_read(m + UIMIS_MISSIONS + 8, &end, 8) ||
        end < *begin) {
        return 0;
    }
    *n = (size_t)(end - *begin) / UIMIS_MISSION_SIZE;
    return *n <= MPP_ORDER_MAX;
}
/* An MD frame begins: MPP_FRAME_ORDER when it is the Guidance script's, and mpp_order_leave is owed. */
static unsigned mpp_order_enter(const unsigned char *cue) {
    unsigned char *m, *begin = NULL;
    size_t n = 0;
    if (!mpp_armed || mpp_order_open || !pslot_frame_thread() ||
        !(mpp_frame_is_guidance() || (cue && mpp_cue_of_module(cue, "Guidance"))) ||
        !(m = uimis_manager(UIMIS_MISSION_MANAGER))) {
        return 0;
    }
    if (!mpp_order_missions(m, &begin, &n) || !sample_read(m + MPP_MGR_ACTIVE_NEXT, &mpp_order_next, 4)) {
        InterlockedIncrement64(&mpp_order_left);
        return 0;
    }
    for (size_t i = 0; i < n; i++) {
        const unsigned char *at = begin + i * UIMIS_MISSION_SIZE;
        if (!sample_read(at, &mpp_order[i].id, 8) ||
            !sample_read(at + MPP_MISSION_ACTIVE_NUMBER, &mpp_order[i].number, 4)) {
            InterlockedIncrement64(&mpp_order_left);
            return 0;
        }
    }
    mpp_order_count = (unsigned)n;
    mpp_order_open = 1;
    return MPP_FRAME_ORDER;
}
/* ...and ends. X4 appends new missions and keeps the others' order. */
static void mpp_order_leave(void) {
    unsigned char *m, *begin = NULL;
    size_t n = 0;
    unsigned next = 0;
    if (!mpp_order_open) {
        return;
    }
    mpp_order_open = 0;
    if (!(m = uimis_manager(UIMIS_MISSION_MANAGER)) || !mpp_order_missions(m, &begin, &n)) {
        InterlockedIncrement64(&mpp_order_left);
        return;
    }
    for (size_t i = 0; i < n; i++) {
        unsigned char *at = begin + i * UIMIS_MISSION_SIZE;
        uint64_t id = 0;
        uint32_t now = 0, number = 0;
        if (!sample_read(at, &id, 8) || !sample_read(at + MPP_MISSION_ACTIVE_NUMBER, &now, 4)) {
            InterlockedIncrement64(&mpp_order_left);
            return;
        }
        for (unsigned j = next; j < mpp_order_count; j++) {
            if (mpp_order[j].id == id) {
                number = mpp_order[j].number;
                next = j + 1;
                break;
            }
        }
        if (now != number) {
            *(volatile uint32_t *)(at + MPP_MISSION_ACTIVE_NUMBER) = number;
            InterlockedIncrement64(&mpp_order_back);
        }
    }
    *(volatile uint32_t *)(m + MPP_MGR_ACTIVE_NEXT) = mpp_order_next;
}
