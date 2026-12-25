/* Traffic rows, part: a craft's new target, put right behind the orders of the step. */

/* X4 gives every real craft of the traffic its place on the lane as a target, counted in the zone the craft
 * hangs in (0x6e59b0). When a craft changes its zone, its parent is the new one from the event on; its pathing
 * agent still counts in the old one, and an order that turns the agent's numbers waits for the step's end. X4
 * places from the picture, behind that. We place inside the step, before it: the order turned the target once
 * more, although it was in the new zone's numbers already, and the craft flew to a place that is wrong by the
 * way between the two zones. Over 50 km out it got another zone there, was placed between event and order
 * again, and was thrown about twice as far each time.
 * So a target written for a craft whose agent counts in another zone is kept, and written once more behind the
 * orders. An order that turned nothing (a warp to a given place) left the same numbers: nothing changes then.
 * Every PC keeps and writes the same ones, from the same step's events. */

/* The pathing agent of a craft flown by X4's own navigation; NULL for any other. */
static unsigned char *tp_agent(unsigned char *craft) {
    unsigned char *controller = NULL, *table = NULL, *owner = NULL, *agent = NULL, *banks = NULL;
    if (!craft || !read_local(craft + X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER, &controller, 8) || !controller ||
        !read_local(controller, &table, 8) || table != X4P(X4_RVA_NAVIGATION_CONTROLLER_VTABLE) ||
        !read_local(controller + X4_OFF_NAVIGATION_CONTROLLER_OWNER, &owner, 8) || owner != craft ||
        !read_local(controller + X4_OFF_NAVIGATION_CONTROLLER_AGENT, &agent, 8) || !agent ||
        !read_local(controller + X4_OFF_NAVIGATION_CONTROLLER_STATE_SLOTS, &banks, 8) ||
        banks != agent + X4_OFF_NAVIGATION_AGENT_STATE_BANKS) {
        return NULL;
    }
    return agent;
}
/* The live component of a runtime ID. */
static unsigned char *tp_component(uint64_t id) {
    return tp_component_native ? tp_component_native(id) : (unsigned char *)x4_registry_find(id).raw;
}
/* Keeps the target about to be written when the craft's agent does not count in the craft's zone yet. */
static void tp_keep(unsigned char *craft, const void *pos, const void *posrot) {
    unsigned char *const agent = tp_agent(craft), *parent = NULL;
    uint64_t counted = 0;
    tp_kept_t kept;
    if (!agent || !pos || !posrot || !read_local(agent + TP_AGENT_ZONE, &counted, 8) ||
        !read_local(craft + X4_OFF_COMPONENT_PARENT, &parent, 8) || !parent ||
        !read_local(parent + X4_OFF_COMPONENT_RUNTIME_ID, &kept.zone, 8) || kept.zone == counted ||
        !read_local(craft + X4_OFF_COMPONENT_RUNTIME_ID, &kept.craft, 8)) {
        return;
    }
    kept.bank = *(const volatile uint32_t *)(X4P(X4_RVA_PATHING_MANAGER_STATE_BUFFER_INDEX_READ)) & 1u;
    kept.pad = 0;
    memcpy(kept.target, pos, 64);
    memcpy(kept.target + 16, posrot, 64);
    const LONG at = InterlockedIncrement(&tp_kept_count) - 1;
    if (at >= (LONG)TP_KEPT) {
        InterlockedIncrement64(&tp_turned_full);
        return;
    }
    tp_kept[at] = kept;
}
/* Behind the step's orders and before its pathing pass, the pathing threads idle: the kept targets of the
 * craft whose agent counts in that zone now. A craft that is gone, or whose agent was not told (it hangs in
 * something that is no zone of its own), keeps what it has. */
static void tp_settle(void) {
    const LONG count = InterlockedExchange(&tp_kept_count, 0);
    for (LONG k = 0; k < count && k < (LONG)TP_KEPT; k++) {
        const tp_kept_t *const kept = &tp_kept[k];
        unsigned char *const agent = tp_agent(tp_component(kept->craft));
        uint64_t counted = 0;
        float now[32];
        ++tp_turned_kept;
        if (!agent || !read_local(agent + TP_AGENT_ZONE, &counted, 8) || counted != kept->zone) {
            ++tp_turned_left;
            continue;
        }
        unsigned char *const target = agent + X4_OFF_NAVIGATION_AGENT_STATE_BANKS +
                                      kept->bank * X4_PATHING_STATE_BANK_SIZE + TP_BANK_TARGET;
        if (!read_local(target, now, sizeof(now)) || !memcmp(now, kept->target, sizeof(now))) {
            continue;
        }
        double way = 0;
        for (unsigned j = 0; j < 3; j++) {
            const double d = (double)now[j] - (double)kept->target[j];
            way += d * d;
        }
        way = sqrt(way);
        memcpy(target, kept->target, sizeof(now));
        ++tp_turned_righted;
        tp_turned_step = (LONG64)stats.issued;
        if (way > tp_turned_metres) {
            tp_turned_metres = way;
        }
    }
}
