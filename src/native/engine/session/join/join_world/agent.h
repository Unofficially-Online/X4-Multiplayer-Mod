#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the T+1 probe; AGTT, AGCB, PBNK, PEND and ARES, the Agent's other state. Included by
 * session/join/join_world.h only. */

/* ---- The T+1 probe ---- */

/* in Rust: session/join/join_world/state.rs */
/* Both sides list the linear models FLIGHT covers and read them again after the step of T+1: stepped (a full
 * update), newleg (its leg started then), pending (a SetState since its leg started), retarget (another
 * target than at T). The two sides' counts show whether the joiner's Agents re-targeted. Status
 * t1=listed:probed:stepped:newleg:pending:retarget:missing. */
static join_t1_state join_t1;
/* in Rust: session/join/join_world/state.rs */
/* The steering and spline models at the same probe: one row per Agent whose solver SOLVER carries as active
 * (gate.join_t1_row): what the model asked for, its avoidance cache and the solver's clock. A ship that
 * differs at T+1 with equal rows differs inside the solver. */
static join_t1x_rows join_t1x;
static void join_t1x_add(uint64_t runtime, uint64_t portable) {
#ifdef JW_PLANT_R5LIMIT
    if (join_t1x.n + 1u < JOIN_T1X) {
#else
    if (join_t1x.n < JOIN_T1X) {
#endif
        join_t1x.runtime[join_t1x.n] = runtime;
        join_t1x.portable[join_t1x.n] = portable;
        ++join_t1x.n;
    }
}
static const char *join_t1x_row(unsigned i) {
    return i >= 1 && i <= join_t1x.nrows ? join_t1x.rows[i - 1] : NULL;
}
static void join_t1_reset(void) {
    free(join_t1.items);
    memset(&join_t1, 0, sizeof(join_t1));
    memset(&join_t1x, 0, sizeof(join_t1x));
}
static int join_t1_add(uint64_t runtime, const unsigned char *target) {
    join_t1_item item;
    item.runtime = runtime;
    memcpy(item.target, target, sizeof(item.target));
    return JOIN_PUSH(join_t1.items, join_t1.n, join_t1.cap, item);
}
static void join_t1_arm(uint64_t tick) {
    join_t1.tick = tick;
    join_t1.listed = join_t1.n;
#ifdef JW_PLANT_R5LIST
    ++join_t1.listed;
#endif
    join_t1.armed = join_t1.n != 0 || join_t1x.n != 0;
}

/* ---- AGTT, AGCB, PBNK, PEND, ARES: the Agent's other state ---- */

/* in Rust: session/join/join_world/agent_state.rs */
/* An object's navigation Agent, NULL without one: a NavigationController's, or a pilot slot ship's (X4's
 * PlayerController or a slot's copy of it, players/slots/pilot_slots.h). */
static unsigned char *join_nav_agent(const unsigned char *object) {
    unsigned char *controller = NULL, *agent = NULL;
    uintptr_t vt = 0;
    if (!join_read(object + JOIN_CONTROLLER, &controller, 8) || !controller ||
        !join_read(controller, &vt, 8)) {
        return NULL;
    }
    vt = pslot_canonical_vtable(vt);
    if ((vt != (uintptr_t)X4P(JOIN_NAV_VTABLE) && vt != (uintptr_t)X4P(PSLOT_VTABLE)) ||
        !join_read(controller + 0x40, &agent, 8)) {
        return NULL;
    }
    return agent;
}
/* the Agent's motion solver (0: it never stepped a steering or spline model) */
#define JOIN_AGENT_SOLVER 0xf80u
/* AGTT: what AGENT does not carry. The Agent's times its load resets: its load time, its last travel mode
 * decision and the last one it posted; a loaded Agent decided at once. And how a script told the ship to fly:
 * a ship of another PC's sector has its orders there alone. Status agtt=written:equal:missing. */
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs agtt_at */
static const unsigned join_agtt_at[JOIN_AGTT_FIELDS] = {0x658u, 0xf40u, 0xf38u};
/* in Rust: x4 facts (port_tail_join.facts), read by c_api.rs agtt_fly_at and agtt_flag_at */
#define JOIN_AGTT_FLY_AT 0xf68u
static const unsigned join_agtt_flag_at[JOIN_AGTT_WAY] = {0xf32u, 0xf78u, 0xf59u, 0xf5au, 0xf5bu};
/* in Rust: session/join/join_world/state.rs */
static uint64_t join_agtt_written, join_agtt_equal, join_agtt_missing;
static uint32_t join_agtt_capn;
/* AGCB: a pilot slot ship's Agent command and probe block, which a load leaves zero; raw, written at the
 * admission. A navigation ship's block comes out of a load byte-equal. */
static uint64_t join_agcb_written, join_agcb_equal, join_agcb_missing;
static uint32_t join_agcb_capn;
/* native_gate_join_agcb_nav: the saver records every navigation ship's block too, and the joiner writes them
 * only with the switch. A block the session computed shortly before T differs after a load. */
static int join_agcb_nav_on;
/* native_gate_join_probe_roles (default off). A probe that is not due copies the read bank to the write bank.
 * With opposite selectors, restoring both banks by address lets the first step copy an older hit. Order the
 * vectors, cached hit target and target-relative position by role. Stop before the first pathing vector,
 * which NAV or PBNK already restores by role. Leave the engine selectors alone. join_probe_trace: the
 * JOIN_AVDC_FRAME and JOIN_AVDC_PROBE rows beside each JOIN_AVDC_DOCK row (avoidance.h). */
/* in Rust: c_api.rs constants */
#define JOIN_PROBE_COUNT 18u
#define JOIN_PROBE_BANK 0x120u
#define JOIN_PROBE_VECTORS 0x50u
#define JOIN_PROBE_TARGET 0x3b0u
#define JOIN_PROBE_POINT 0x3c0u
#define JOIN_PROBE_BYTES 0x3f0u
_Static_assert(JOIN_PROBE_BANK == JOIN_PROBE_COUNT * 16u && JOIN_PROBE_BYTES == JOIN_AGCB_BYTES - 16u,
               "a probe bank holds its vectors");
_Static_assert(JOIN_PROBE_POINT + 32u == JOIN_NAV_PROBE_DUE && JOIN_AGCB_AT + JOIN_PROBE_BYTES == 0xad0u,
               "AGCB ends at the pathing banks");
/* in Rust: session/join/join_world/state.rs */
static int join_probe_roles_on, join_probe_trace;
/* in Rust: session/join/join_world/agent_state.rs */
static void join_probe_swap(unsigned char *pair, size_t stride) {
    unsigned char tmp[JOIN_PROBE_BANK];
    memcpy(tmp, pair, stride);
    memcpy(pair, pair + stride, stride);
    memcpy(pair + stride, tmp, stride);
}
/* The same permutation packs physical to role order and unpacks role to physical order. */
static void join_probe_order(unsigned char *block, unsigned read) {
    if (!read) {
        return;
    }
    join_probe_swap(block + JOIN_PROBE_VECTORS, JOIN_PROBE_BANK);
    join_probe_swap(block + JOIN_PROBE_TARGET, 8);
    join_probe_swap(block + JOIN_PROBE_POINT, 16);
}
/* No raw runtime ID may name an unrelated object on the other client. Zero means no target. */
static void join_probe_targets(unsigned char *block, const join_tables *mine) {
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *slot = block + JOIN_PROBE_TARGET + 8 * i;
        uint64_t id;
        memcpy(&id, slot, 8);
        if (!id) {
            continue;
        }
        id = mine ? join_runtime_of(mine, id) : join_nav_key(id);
        memcpy(slot, &id, 8);
    }
}
/* AGCB's record of a controller's Agent: 1 recorded or nothing to record, 0 on failure. */
static int join_capture_agcb(join_tables *t, const unsigned char *controller, uint64_t portable) {
    unsigned char *agent = NULL;
    join_agcb_rec *c = calloc(1, sizeof(*c));
    if (!c) {
        return join_note("memory");
    }
    c->portable = portable;
    const size_t bytes = join_probe_roles_on ? JOIN_PROBE_BYTES : JOIN_AGCB_BYTES;
    const int ok = join_read(controller + 0x40, &agent, 8) && agent &&
                   join_read(agent + JOIN_AGCB_AT, c->block, bytes);
    if (ok && join_probe_roles_on) {
        unsigned read, write;
        if (!join_param_selectors(&read, &write)) {
            free(c);
            return join_note("agcb,check=selectors");
        }
        join_probe_order(c->block, read);
        join_probe_targets(c->block, NULL);
        t->flags |= JOIN_FLAG_PROBE_ROLES;
    }
    if (ok && !JOIN_PUSH(t->agcb, t->nagcb, join_agcb_capn, *c)) {
        free(c);
        return join_note("memory");
    }
    free(c);
    return 1;
}
/* PBNK: a pilot slot ship's Agent's pathing banks, which NAV and NAVT carry for navigation controllers only;
 * by role as in NAV, relative to the joiner's selectors at the admission. */
static uint64_t join_pbnk_written, join_pbnk_equal, join_pbnk_missing, join_pbnk_unmapped;
static uint32_t join_pbnk_capn;
/* PEND: the pending view cache flags, which BuildCache passes down to republish a child. A load leaves every
 * component pending, so the joiner republishes everything at T+1. With native_gate_join_pend (off) the joiner
 * takes the session's word on every component, never on one whose views lack a pose. Status
 * pend=on:written:equal:unposed:missing. */
/* view 0's pose pointer (JOIN_VIEW_SLOTS + JOIN_VIEW_POSE); view 1's is one stride further */
#define JOIN_PEND_VIEW_POSE 0x108u
/* in Rust: session/join/join_world/state.rs */
static int join_pend_on;
static uint64_t join_pend_written, join_pend_equal, join_pend_unposed, join_pend_missing;
static uint32_t join_pend_capn;
/* in Rust: session/join/join_world/agent_state.rs */
static int join_pend_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_pend_rec *)a)->portable, y = ((const join_pend_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_capture_pend(join_tables *t) {
    join_pend_capn = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *object = join_object(t->ids[i].runtime);
        join_pend_rec r = {0, 0, 0};
        if (!object || !t->ids[i].portable || !join_read(object + JOIN_PEND_AT, &r.word, 4) || !r.word) {
            continue;
        }
        r.portable = t->ids[i].portable;
        if (!JOIN_PUSH(t->pend, t->npend, join_pend_capn, r)) {
            return;
        }
    }
    if (t->npend > 1) {
        qsort(t->pend, t->npend, sizeof(*t->pend), join_pend_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->npend; i++) {
            if (k && t->pend[k - 1].portable == t->pend[i].portable) {
                continue;
            }
            t->pend[k++] = t->pend[i];
        }
        t->npend = k;
    }
}
static void join_admit_pend(const join_tables *s, const join_tables *mine) {
    join_pend_written = join_pend_equal = join_pend_unposed = join_pend_missing = 0;
    if (!join_pend_on) {
        return;
    }
    for (uint32_t i = 0; i < mine->nids; i++) {
        unsigned char *object = join_object(mine->ids[i].runtime), *p0 = NULL, *p1 = NULL;
        uint32_t have = 0, want = 0;
        if (!object || !mine->ids[i].portable) {
            continue;
        }
        if (!join_read(object + JOIN_PEND_AT, &have, 4)) {
            ++join_pend_missing;
            continue;
        }
        uint32_t lo = 0, hi = s->npend;
        while (lo < hi) {
            uint32_t mid = lo + (hi - lo) / 2u;
            if (s->pend[mid].portable < mine->ids[i].portable) {
                lo = mid + 1u;
            } else {
                hi = mid;
            }
        }
        if (lo < s->npend && s->pend[lo].portable == mine->ids[i].portable) {
            want = s->pend[lo].word;
        }
        if (have == want) {
            ++join_pend_equal;
            continue;
        }
        if (!join_read(object + JOIN_PEND_VIEW_POSE, &p0, 8) ||
            !join_read(object + JOIN_PEND_VIEW_POSE + 0x80u, &p1, 8) || !p0 || !p1) {
            ++join_pend_unposed;
            continue;
        }
        if (join_poke((uintptr_t)(object + JOIN_PEND_AT), &want, 4)) {
            ++join_pend_written;
        } else {
            ++join_pend_equal;
        }
    }
}
static int join_pbnk_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_pbnk_rec *)a)->portable, y = ((const join_pbnk_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_agcb_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_agcb_rec *)a)->portable, y = ((const join_agcb_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* One AGTT record for the AGENT record just pushed, read from the same Agent: a lookup by portable ID during
 * the capture, before the ID list is sorted, found other Agents. */
static int join_agtt_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_agtt_rec *)a)->portable, y = ((const join_agtt_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
/* ARES (native_gate_join_ares): the Agent result banks, which a load leaves empty, so escorts took fresh
 * splines. Captured with AGTT, written at the admission by role through each side's read selector. Status
 * ares=on:written:equal:missing:unmapped. */
#define JOIN_ARES_AT 0xe10u
#define JOIN_ARES_BANK 0x60u
/* the C twin's only */
#define JOIN_READ_SELECTOR 0x38f4ee4u /* g_PathingStateBufferIndex */
/* in Rust: session/join/join_world/state.rs */
static int join_ares_on;
static uint64_t join_ares_written, join_ares_equal, join_ares_missing, join_ares_unmapped;
static uint32_t join_ares_capn;
/* in Rust: native_calls.rs */
static uint32_t join_read_selector_native(void) {
    uint32_t sel = 2;
    if (!join_read(X4P(JOIN_READ_SELECTOR), &sel, 4)) {
        sel = 2;
    }
    return sel;
}
static uint32_t (*join_read_selector)(void) = join_read_selector_native; /* tests replace it */
/* in Rust: session/join/join_world/agent_state.rs */
static int join_ares_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_ares_rec *)a)->portable, y = ((const join_ares_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static int join_ares_push(join_tables *t, const unsigned char *agent, uint64_t portable) {
    const uint32_t sel = join_read_selector();
    if (sel > 1u) {
        return 1;
    }
    join_ares_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    for (unsigned role = 0; role < 2; role++) {
        const unsigned b = role ? 1u - sel : sel;
        uint64_t runtime = 0;
        unsigned klass = 0;
        if (!join_read(agent + JOIN_ARES_AT + JOIN_ARES_BANK * b, r.bank[role], JOIN_ARES_BANK)) {
            return 1;
        }
        memcpy(&runtime, r.bank[role], 8);
        memset(r.bank[role], 0, 8);
        if (runtime) {
            r.ref[role] = join_key(runtime, &klass);
            if (!r.ref[role]) {
                r.flags |= 1u << role;
            }
        }
    }
    return JOIN_PUSH(t->ares, t->nares, join_ares_capn, r);
}
static int join_agtt_push(join_tables *t, const unsigned char *agent, uint64_t portable) {
    join_agtt_rec r;
    memset(&r, 0, sizeof(r));
    r.portable = portable;
    for (unsigned k = 0; k < JOIN_AGTT_FIELDS; k++) {
        if (join_agtt_at[k] && !join_read(agent + join_agtt_at[k], &r.v[k], 8)) {
            r.v[k] = 0;
        }
    }
    if (!join_read(agent + JOIN_AGTT_FLY_AT, &r.fly, 4)) {
        r.fly = 0;
    }
    for (unsigned k = 0; k < JOIN_AGTT_WAY; k++) {
        if (!join_read(agent + join_agtt_flag_at[k], &r.flag[k], 1)) {
            r.flag[k] = 0;
        }
    }
    return JOIN_PUSH(t->agtt, t->nagtt, join_agtt_capn, r) &&
           join_ares_push(t, agent, portable); /* ARES with it */
}

/* ---- The T+1 probe's rows ---- */

#define JOIN_SPLINE_VTABLE 0x2c4f480u /* U::Path::SplineFlightControlModel */
#define JOIN_SPLINE_STATE 0x218u /* the spline model's state word (8: no route, it brakes) */
/* in Rust: session/join/join_world/agent_state.rs */
static void join_t1x_probe(void) {
    for (unsigned i = 0; i < join_t1x.n; i++) {
        unsigned char *object = join_object(join_t1x.runtime[i]),
                      *agent = object ? join_nav_agent(object) : NULL, *model = NULL, *solver = NULL;
        uintptr_t vtable = 0, v[3];
        uint64_t rem = 0, clock = 0, stamp = 0, contacts = 0, room = 0;
        uint32_t subs = 0, state = 0;
        unsigned char want[32];
        char hex[65] = "-";
        if (agent && (!join_read(agent + JOIN_AGENT_MODEL, &model, 8) ||
                      !join_read(agent + JOIN_AGENT_SOLVER, &solver, 8))) {
            model = NULL;
            solver = NULL;
        }
        if (model && !join_read(model, &vtable, 8)) {
            vtable = 0;
        }
        if (solver && (!join_read(solver + 8, &rem, 8) || !join_read(solver + 0x18, &subs, 4) ||
                       !join_read(solver + 0x40, &clock, 8))) {
            solver = NULL;
        }
        const uint32_t kind = vtable >= (uintptr_t)image ? (uint32_t)(X4R(vtable)) : 0u;
        if (kind == JOIN_STEER_VTABLE) {
            if (!join_read(model + 0x88, &stamp, 8)) {
                stamp = 0;
            }
            if (!join_flight_vector(model + JOIN_STEER_CONTACTS, JOIN_STEER_CONTACT, v, &contacts, &room)) {
                contacts = 0;
            }
            if (join_read(model + 0x1d0, want, 32)) {
                for (unsigned b = 0; b < 32; b++) {
                    snprintf(hex + 2 * b, 3, "%02x", want[b]);
                }
            }
        } else if (kind == JOIN_SPLINE_VTABLE && !join_read(model + JOIN_SPLINE_STATE, &state, 4)) {
            state = 0;
        }
        snprintf(
                join_t1x.rows[join_t1x.nrows++], sizeof(join_t1x.rows[0]),
                "id=%016llx kind=%x solver=%d rem=%016llx subs=%u clock=%016llx stamp=%016llx contacts=%llu state=%u want=%s",
                (unsigned long long)join_t1x.portable[i], kind, solver != NULL, (unsigned long long)rem, subs,
                (unsigned long long)clock, (unsigned long long)stamp, (unsigned long long)contacts, state,
                hex);
    }
}
static void join_t1_probe(uint64_t completed, double now) {
    if (!join_t1.armed || completed <= join_t1.tick) {
        return;
    }
    if (completed == join_t1.tick + 1) {
        for (uint32_t i = 0; i < join_t1.n; i++) {
            const join_t1_item *it = &join_t1.items[i];
            unsigned char *object = join_object(it->runtime), *agent = object ? join_nav_agent(object) : NULL,
                          *model = NULL;
            uintptr_t vtable = 0;
            double last = 0, start = 0;
            unsigned char pending = 0, target[0x40];
            if (!agent || !join_read(agent + JOIN_AGENT_MODEL, &model, 8) || !model ||
                !join_read(model, &vtable, 8) || vtable != (uintptr_t)X4P(JOIN_FLIGHT_LINEAR) ||
                !join_read(model + 0x88, &last, 8) || !join_read(model + 0x80, &start, 8) ||
                !join_read(model + 0x6d, &pending, 1) || !join_read(model + 0x20, target, sizeof(target))) {
                ++join_t1.missing;
                continue;
            }
            ++join_t1.probed;
            if (last == now) {
                ++join_t1.stepped;
                if (start == now) {
                    ++join_t1.newleg;
                }
            }
            if (pending) {
                ++join_t1.pending;
            }
            if (memcmp(target, it->target, sizeof(target))) {
                ++join_t1.retarget;
            }
        }
        join_t1x_probe();
    }
    free(join_t1.items);
    join_t1.items = NULL;
    join_t1.n = join_t1.cap = 0;
    join_t1.armed = 0; /* once (a later tick: nothing probed) */
}
#endif
