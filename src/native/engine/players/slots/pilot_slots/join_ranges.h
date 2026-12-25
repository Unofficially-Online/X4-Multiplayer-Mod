/* Pilot slots, part: the runtime IDs the steps that build P_k took, for a joiner to replay. */

/* ---- Join ranges ---- */

/* With native_gate_runtime_ids in set mode a step takes its IDs off the front of the shared list, on one thread and the
 * same on every client. Freed slots come back to that front (runtime_ids/recycle.h), so the next slot need not be
 * one more. The front is read before the step, and the head after it says how many went; a joiner replays them
 * (players/slots/pilot_join.h). */

/* The IDs of the first `most` slots of the shared list; how many. 0 when runtime IDs are not in set mode. */
static uint32_t pjoin_front(uint64_t *ids, uint32_t most) {
    unsigned char *map = rid_mode == RID_SET ? rid_map() : NULL;
    if (!map) {
        return 0;
    }
    uint32_t n = 0;
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(map + 0x10);
    EnterCriticalSection(lock);
    for (uint32_t slot = *(volatile uint32_t *)(map + RID_F_HEAD); slot && n < most;) {
        const volatile uint64_t *link = rid_slot(map, slot);
        ids[n++] = (uint64_t)(rid_slot_generation(map, slot) & 0xffffu) << 25 | slot;
        slot = link ? (uint32_t)(*link >> 32) : 0u;
    }
    LeaveCriticalSection(lock);
    return n;
}
/* Before a step (`after` 0) and after it. A step that took more than PJOIN_TOOK_MAX has none here: the joiner refuses
 * a player without IDs by name (players_count). */
static void pjoin_mark(unsigned k, unsigned step, int after) {
    static uint64_t front[PJOIN_TOOK_MAX + 1u];
    static uint32_t known;
    if (k < 2 || k > PILOT_SLOTS || step >= PJOIN_STEPS) {
        return;
    }
    uint64_t *took = pjoin_took[k][step], head = 0;
    uint32_t n = 0;
    took[0] = 0;
    if (!after) {
        known = pjoin_front(front, PJOIN_TOOK_MAX + 1u);
        return;
    }
    if (!pjoin_front(&head, 1u)) {
        return;
    }
    while (n < known && front[n] != head) {
        ++n;
    }
    if (n < known) {
        took[0] = n;
        memcpy(took + 1, front, n * sizeof(*front));
    }
}
