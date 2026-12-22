/* X4 ends only the universe player's animation. A guest's unqueued, unlocked entry with
 * no animation left will otherwise keep the entire lift moving for that player. */
static int uics_group_member(unsigned char *record, unsigned char *other, int none) {
    int a = 0, b = 0;
    return record == other || (record && other && x4_connection_read_group_at(record, &a, 4) && a != none &&
                               x4_connection_read_group_at(other, &b, 4) && a == b);
}

#include "presentation/ui/menus/ui_compslot/group_view.h"

static int uics_entry_settle(unsigned char *entry) {
    unsigned char head[32];
    if (!entry || !uics_part_read(entry, head, sizeof(head))) {
        return 0;
    }
    const int state = uics_entry_int(head, UICS_ENTRY_STATE);
    if ((state != 1 && state != 3) || uics_entry_int(head, UICS_ENTRY_QUEUED) ||
        uics_entry_int(head, UICS_ENTRY_COUNT) || head[UICS_ENTRY_LOCKED]) {
        return 0;
    }
    uics_entry_rest(entry, uics_part_rest(state));
    return 1;
}

typedef struct {
    unsigned char *record;
    int none;
    unsigned rested;
} uics_group_job;

static void uics_group_settle(uics_part_object context, unsigned list, unsigned char *component,
                              unsigned char *entry) {
    uics_group_job *const job = context;
    unsigned char *rec = NULL;
    (void)list;
    (void)component;
    if (uics_part_read(entry, &rec, 8) && uics_group_member(job->record, rec, job->none)) {
        job->rested += (unsigned)uics_entry_settle(entry);
    }
}

static unsigned uics_group_rest_all(unsigned char *component, unsigned char *record) {
    uics_group_job job = {.record = record};
    unsigned char *seen[PILOT_SLOTS + 1];
    unsigned n = 0;
    int fault = 0;
    if (!component || !record || !uics_group_none(&job.none)) {
        return 0;
    }
    unsigned char *const p1 = uics_slot_player(1);
    __try {
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            unsigned char *const player = uics_slot_player(k);
            int twice = !player || player == p1;
            for (unsigned i = 0; i < n && !twice; i++) {
                twice = seen[i] == player;
            }
            if (twice) {
                continue;
            }
            seen[n++] = player;
            if (uics_memory_walk(player, component, uics_group_settle, &job) < 0) {
                InterlockedIncrement64(&uics_group_cuts);
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&uics_faults);
    }
    InterlockedIncrement64(&uics_group_calls);
    InterlockedAdd64(&uics_group_rested, (LONG64)job.rested);
    return job.rested;
}

/* X4LS_DOOR_REST (default on, 0 off; read with X4LS_LIFT_RIDE). A second player's bridge triggers stayed in state 1 from
 * its first teleport until it returned by transporter. X4 only finishes the first player's entries. At the next
 * refresh, let a nearby door finish the direction it already took if nothing is counted, queued or locked. The usual
 * door pass follows and decides whether anyone is present. Never request an animation or change a lock here. Status
 * door_rest=opened/closed/busy (with the switch on). */
static void uics_door_rest(unsigned char *entry) {
    unsigned char *record = NULL;
    uint64_t flags = 0;
    const int state = uics_entry_int(entry, UICS_ENTRY_STATE);
    if ((state != 1 && state != 3) || !uics_part_read(entry, &record, 8) || !record ||
        !uics_part_read(record + UICS_RECORD_FLAGS, &flags, 8) || !(flags & UICS_RECORD_NEARBY)) {
        return;
    }
    if (!uics_entry_settle(entry)) {
        InterlockedIncrement64(&uics_door_busy);
        return;
    }
    InterlockedIncrement64(state == 1 ? &uics_door_opened : &uics_door_closed);
}
typedef struct {
    unsigned char *component, *record;
    int group, state;
} uics_p1_rest_entry;
typedef struct {
    unsigned char *component;
    int group;
} uics_p1_busy_group;
static uics_p1_rest_entry uics_p1_rest_table[UICS_MEMORY_BOUND];
static uics_p1_busy_group uics_p1_busy_table[UICS_MEMORY_BOUND];
typedef struct {
    unsigned count, busy_count;
    int valid, has_none, none;
} uics_p1_rest_table_state;
typedef struct {
    unsigned rested;
    uics_p1_rest_table_state p1;
} uics_memory_job;

static void uics_p1_rest_collect(uics_part_object context, unsigned list, unsigned char *component,
                                 unsigned char *entry) {
    uics_p1_rest_table_state *const p1 = context;
    unsigned char head[32], *record = NULL, *box = NULL;
    if (list == 1) {
        if (!uics_part_read(entry + 8, &box, 8) || box) {
            return;
        }
    }
    if (!uics_part_read(entry, head, sizeof(head))) {
        return;
    }
    memcpy(&record, head, 8);
    if (!record) {
        return;
    }
    int group = p1->none;
    if (p1->has_none && !x4_connection_read_group_at(record, &group, 4)) {
        group = p1->none;
    }
    const int state = uics_entry_int(head, UICS_ENTRY_STATE);
    const int queued = uics_entry_int(head, UICS_ENTRY_QUEUED);
    const int count = uics_entry_int(head, UICS_ENTRY_COUNT);
    if ((state == 2 || state == 4) && !queued && !count && !head[UICS_ENTRY_LOCKED]) {
        if (p1->count < UICS_MEMORY_BOUND) {
            uics_p1_rest_entry *const slot = &uics_p1_rest_table[p1->count++];
            slot->component = component;
            slot->record = record;
            slot->group = group;
            slot->state = state;
        }
    } else if (p1->has_none && group != p1->none && p1->busy_count < UICS_MEMORY_BOUND) {
        uics_p1_busy_group *const slot = &uics_p1_busy_table[p1->busy_count++];
        slot->component = component;
        slot->group = group;
    }
}

static int uics_p1_rest_find(const uics_p1_rest_table_state *p1, unsigned char *component,
                             unsigned char *record, int *out_state) {
    if (!p1->valid || !component || !record) {
        return 0;
    }
    for (unsigned i = 0; i < p1->count; i++) {
        if (uics_p1_rest_table[i].component == component && uics_p1_rest_table[i].record == record) {
            const int group = uics_p1_rest_table[i].group;
            if (p1->has_none && group != p1->none) {
                for (unsigned j = 0; j < p1->busy_count; j++) {
                    if (uics_p1_busy_table[j].component == component && uics_p1_busy_table[j].group == group) {
                        return 0;
                    }
                }
            }
            *out_state = uics_p1_rest_table[i].state;
            return 1;
        }
    }
    return 0;
}

/* Reconcile a non-boxed guest entry: local uics_entry_settle runs first for unblocked moving entries;
 * otherwise, if P1's matching entry (and group) is at rest, snap unlocked guest entries with leaked
 * animation count > 0 or UndockCloseInteractables resting-state drift to P1's state (R-V5VB). */
static void uics_memory_settle(uics_part_object context, unsigned list, unsigned char *component,
                               unsigned char *entry) {
    uics_memory_job *const job = context;
    unsigned char *box = NULL;
    if (list == 1) {
        if (!uics_part_read(entry + 8, &box, 8)) {
            return;
        }
        if (box) {
            /* The doors pass owns entries with a box in the second list. */
            if (uics_door_rest_on) {
                uics_door_rest(entry);
            }
            return;
        }
    }
    if (uics_entry_settle(entry)) {
        job->rested += 1u;
        return;
    }
    unsigned char head[32], *record = NULL;
    if (job->p1.valid && uics_part_read(entry, head, sizeof(head))) {
        memcpy(&record, head, 8);
        int p1_state = 0;
        if (!head[UICS_ENTRY_LOCKED] && uics_p1_rest_find(&job->p1, component, record, &p1_state)) {
            const int state = uics_entry_int(head, UICS_ENTRY_STATE);
            const int queued = uics_entry_int(head, UICS_ENTRY_QUEUED);
            const int count = uics_entry_int(head, UICS_ENTRY_COUNT);
            if (state != p1_state || count != 0 || queued != 0) {
                uics_entry_rest(entry, p1_state);
                job->rested += 1u;
            }
        }
    }
}

/* After the guest's native refresh and lock mirror, before its doors pass. */
static inline unsigned uics_memory_rest(unsigned char *player) {
    uics_memory_job job = {0};
    int fault = 0;
    unsigned char *const p1 = uics_slot_player(1);
    if (!player || !uics_group_update_on || !uics_parts_on || player == p1) {
        return 0;
    }
    job.p1.has_none = uics_group_none(&job.p1.none);
    __try {
        if (p1) {
            if (uics_memory_walk(p1, NULL, uics_p1_rest_collect, &job.p1) < 0) {
                InterlockedIncrement64(&uics_group_cuts);
            } else {
                job.p1.valid = 1;
            }
        }
        if (uics_memory_walk(player, NULL, uics_memory_settle, &job) < 0) {
            InterlockedIncrement64(&uics_group_cuts);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        InterlockedIncrement64(&uics_faults);
    }
    if (job.rested) {
        InterlockedAdd64(&uics_update_rested, (LONG64)job.rested);
    }
    return job.rested;
}
