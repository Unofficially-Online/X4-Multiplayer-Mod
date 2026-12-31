#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the admission of versions 9 and 10: STEER, SOLVER, PCSV. Included by
 * session/join/join_world.h only. */

/* ---- Version 9: STEER ---- */

#ifdef X4_RUST_BRIDGE
extern void x4sown_steer_nobody(void); /* perf/sector_owner/equal.rs: a target without a name is nobody since a put */
#else
static void x4sown_steer_nobody(void) {}
#endif
/* The target (`slot` 0) or its container (1) of a steering model goes in by its name. In a join always: one without a name
 * leaves both as they are here, for the host does not take in what it told. A ship that is told while the game runs
 * (join_world_narrow) is put at its owner, too: a target without a name, which is gone or only there, is nobody then, on
 * every PC. Left alone, the owner steered at the one that was gone and the others at nobody after every put (MEASURED,
 * walk50f-meet-b: ship 8de52, seven puts, and its sector opened as it was in 1,520), and X4 begins the way anew when the
 * next target is another one than that which stands there (READING, 0xec5170). In Rust: `names` in
 * session/join/join_world/admit/steering_splines.rs. */
static int join_world_narrow; /* admit/world.h */
static int join_steer_by_name(uint32_t flags, unsigned slot) {
    return !join_world_narrow || !(flags & (slot ? JOIN_STEER_UNMAPPED : 1u));
}

/* in Rust: session/join/join_world/admit/steering_splines.rs */
static void join_steer_other_note(uint32_t vtable) {
    if (!vtable || vtable == JOIN_UNDK_VTABLE || vtable == JOIN_DOCKP_VTABLE) {
        return;
    }
    for (unsigned i = 0; i < JOIN_STEER_OTHER_CLASSES; ++i) {
        if (join_steer_other_cls[i].vtable == vtable) {
            ++join_steer_other_cls[i].n;
            return;
        }
        if (!join_steer_other_cls[i].vtable) {
            join_steer_other_cls[i].vtable = vtable;
            join_steer_other_cls[i].n = 1;
            return;
        }
    }
}
static void join_steer_other_text(char *out, size_t cap) {
    size_t at = 0;
    snprintf(out, cap, "-");
    for (unsigned i = 0; i < JOIN_STEER_OTHER_CLASSES && join_steer_other_cls[i].vtable && at + 24 < cap;
         ++i) {
        at += (size_t)snprintf(out + at, cap - at, "%s%x:%u", i ? "," : "", join_steer_other_cls[i].vtable,
                               join_steer_other_cls[i].n);
    }
}
/* The joiner's path vector equals the session's points (refs: the joiner's runtime IDs of their two). */
static int join_steer_path_equal(unsigned char *model, const join_route_rec *points, uint32_t n,
                                 uint64_t (*refs)[2]) {
    uintptr_t v[3];
    uint64_t have = 0, room = 0;
    if (!join_flight_vector(model + JOIN_STEER_PATH, JOIN_AGENT_WAYPOINT, v, &have, &room) || have != n) {
        return 0;
    }
    for (uint32_t i = 0; i < n; i++) {
        if (!join_route_equal(v[0] + (uintptr_t)i * JOIN_AGENT_WAYPOINT, &points[i], refs[i][0],
                              refs[i][1])) {
            return 0;
        }
    }
    return 1;
}
/* STEER and STEERPT into the joiner's steering models (boot phase 3: no pass runs). The model must be the
 * steering class owned by the ship's Agent. Its path vector is rebuilt through ROUTE's functions where it
 * differs (steer rebuilt); the carried ranges, the two IDs and each behaviour of the same class are written
 * (steer fixed). Counted without touching the model: missing, kind, shape, unmapped. Counted with the rest
 * written: other (a behaviour or path the record does not carry), job (an async path job pending at T on the
 * session). */
static int join_admit_steer(const join_tables *s, const join_tables *mine) {
    memset(join_steer_other_cls, 0, sizeof(join_steer_other_cls));
    static uint64_t refs[JOIN_ROUTE_POINTS][2];
    static __attribute__((aligned(16))) unsigned char entry[JOIN_AGENT_WAYPOINT], sub[JOIN_ROUTE_SUBSIZE];
    unsigned rows = 0;
    uint32_t j = 0;
    for (uint32_t i = 0; i < s->nsteer; i++) {
        const join_steer_rec *r = &s->steer[i];
        while (j < s->nsteerpt && s->steerpt[j].portable < r->portable) {
            ++j;
        }
        const join_route_rec *points = s->steerpt + j;
        const uint32_t np = (r->flags & JOIN_STEER_POINTS) ? 0u : r->points;
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *object = join_object(runtime), *agent = object ? join_nav_agent(object) : NULL;
        unsigned char *model = NULL, *owner = NULL;
        uintptr_t vtable = 0;
        if (!object) {
            ++join_rx.steer_missing;
            join_world_row(&rows, "steer side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)r->portable, (unsigned long long)runtime);
            continue;
        }
        if (!agent || !join_read(agent + JOIN_AGENT_MODEL, &model, 8) || !model) {
            ++join_rx.steer_shape;
            join_world_row(&rows, "steer side=joiner id=%016llx why=shape check=agent",
                           (unsigned long long)r->portable);
            continue;
        }
        if (!join_read(model, &vtable, 8) || vtable != (uintptr_t)X4P(r->kind)) {
            ++join_rx.steer_kind;
            join_world_row(&rows, "steer side=joiner id=%016llx why=kind kind=%x/%llx",
                           (unsigned long long)r->portable, r->kind,
                           (unsigned long long)(vtable ? X4R(vtable) : 0));
            continue;
        }
        if (!join_read(model + JOIN_FLIGHT_OWNER, &owner, 8) || owner != agent) {
            ++join_rx.steer_shape;
            join_world_row(&rows, "steer side=joiner id=%016llx why=shape check=owner",
                           (unsigned long long)r->portable);
            continue;
        }
        int ok = 1, id_ok = 1;
        uint64_t ids[2];
        if (!join_steer_by_name(r->flags, 1)) {
            x4sown_steer_nobody();
        }
        for (unsigned k = 0; k < 2; k++) {
            int one = 1;
            ids[k] = join_steer_by_name(r->flags, k) ? join_route_runtime(mine, r->ref[k], r->flags, k, &one) : 0;
            if (!one) {
                id_ok = 0;
            }
        }
        for (uint32_t k = 0; k < np; k++) {
            for (unsigned q = 0; q < 2; q++) {
                refs[k][q] = join_route_runtime(mine, points[k].ref[q], points[k].flags, q, &ok);
            }
        }
        uint32_t connections = 0;
        for (uint32_t k = 0; k < np; k++) {
            connections |= points[k].flags & (JOIN_ROUTE_CONN | JOIN_ROUTE_SUB_CONN);
        }
        if (!ok) {
            ++join_rx.steer_unmapped;
#ifdef JW_PLANT_SSID
            ++join_rx.steer_unmapped;
#endif
            join_world_row(&rows, "steer side=session id=%016llx why=unmapped check=points points=%u",
                           (unsigned long long)r->portable, np);
            continue;
        }
        unsigned other = 0;
        if ((r->flags & JOIN_STEER_POINTS) || connections) {
            other |= 1u;
        } else {
            uintptr_t v[3];
            uint64_t have = 0, room = 0;
            if (!join_flight_vector(model + JOIN_STEER_PATH, JOIN_AGENT_WAYPOINT, v, &have, &room)) {
                ++join_rx.steer_shape;
                join_world_row(&rows, "steer side=joiner id=%016llx why=shape check=path",
                               (unsigned long long)r->portable);
                continue;
            }
            if (!join_steer_path_equal(model, points, np, refs)) {
                join_route_clear(model + JOIN_STEER_PATH);
                for (uint32_t k = 0; k < np; k++) {
                    const join_route_rec *p = &points[k];
                    uintptr_t subp = (p->flags & JOIN_ROUTE_SUB) ? (uintptr_t)sub : 0;
                    memset(entry, 0, sizeof(entry));
                    memset(sub, 0, sizeof(sub));
                    memcpy(entry + 0x10, &refs[k][0], 8);
                    memcpy(entry + 0x20, p->data, 0x48);
                    memcpy(entry + 0x70, p->data + 0x48, 0x20);
                    memcpy(entry + JOIN_ROUTE_SUBPOINT, &subp, 8);
                    if (subp) {
                        memcpy(sub + 0x10, &refs[k][1], 8);
                        memcpy(sub + 0x20, p->data + 0x68, 0x40);
                    }
                    join_route_push(model + JOIN_STEER_PATH, entry);
                }
                if (!join_steer_path_equal(model, points, np, refs)) {
                    ++join_rx.steer_shape;
                    join_world_row(&rows, "steer side=joiner id=%016llx why=shape check=rebuilt points=%u",
                                   (unsigned long long)r->portable, np);
                    continue;
                }
                ++join_rx.steer_rebuilt;
#ifdef JW_PLANT_SSPATH
                ++join_rx.steer_rebuilt;
#endif
            }
        }
        int changed = join_steer_write(model, join_steer_ranges, JOIN_STEER_NRANGES, r->model);
        if (id_ok) {
            changed |= join_poke((uintptr_t)model + JOIN_STEER_IDS_AT0, &ids[0], 8);
            changed |= join_poke((uintptr_t)model + JOIN_STEER_IDS_AT1, &ids[1], 8);
        } else {
            ++join_rx.steer_unmapped;
            join_world_row(&rows, "steer side=session id=%016llx why=unmapped check=ids flags=%x",
                           (unsigned long long)r->portable, r->flags);
        }
        uint32_t own[2] = {0, 0}; /* the joiner's kinds */
        for (unsigned b = 0; b < 2; b++) {
            unsigned char *behaviour = NULL;
            uintptr_t bvt = 0;
            if (!join_read(model + JOIN_STEER_BEHAVIOURS + 8u * b, &behaviour, 8) ||
                (behaviour && !join_read(behaviour, &bvt, 8))) {
                other |= 2u << b;
                continue;
            }
            const uint32_t have = behaviour && bvt >= (uintptr_t)image ? (uint32_t)(X4R(bvt)) : 0u;
            own[b] = have;
            if (have != r->behaviour[b] || (r->flags & (JOIN_STEER_UNCARRIED0 << b))) {
                if (have || r->behaviour[b]) {
                    other |= 2u << b;
                }
                continue;
            }
            const int k = join_steer_class_of(have);
            if (!behaviour || k < 0) {
                if (behaviour) {
                    other |= 2u << b;
                }
                continue;
            } /* a class the record does not carry (shape refuses it) */
            unsigned char state[JOIN_STEER_STATE];
            memcpy(state, r->state[b], sizeof(state));
            if (have == JOIN_STEER_AUTOPILOT) { /* its target by this PC's number */
                unsigned char *at = state + join_steer_place(join_steer_classes[k].r, join_steer_classes[k].n,
                                                             JOIN_STEER_AUTOPILOT_TARGET);
                uint64_t target = 0;
                memcpy(&target, at, 8);
                target = target && id_ok ? ids[0] : 0;
                memcpy(at, &target, 8);
            }
            changed |= join_steer_write(behaviour, join_steer_classes[k].r, join_steer_classes[k].n, state);
        }
        if (other) {
            for (unsigned b = 0; b < 2; ++b) {
                if (other & (2u << b)) {
                    join_steer_other_note(r->behaviour[b]);
                }
            }
            ++join_rx.steer_other;
            join_world_row(
                    &rows,
                    "steer side=session id=%016llx why=other what=%x flags=%x behaviours=%x/%x points=%u "
                    "joiner=%x/%x",
                    (unsigned long long)r->portable, other, r->flags, r->behaviour[0], r->behaviour[1],
                    r->points, own[0], own[1]);
        }
        if (r->flags & JOIN_STEER_JOB) {
            ++join_rx.steer_job;
#ifdef JW_PLANT_SSJOB
            ++join_rx.steer_job;
#endif
            join_world_row(&rows, "steer side=session id=%016llx why=job", (unsigned long long)r->portable);
        }
        if (changed) {
            ++join_rx.steer_fixed;
#ifdef JW_PLANT_SSMODEL
            ++join_rx.steer_fixed;
#endif
        }
        ++join_rx.steer_applied;
    }
    return 1;
}

/* ---- Version 10: SOLVER and PCSV ---- */
#endif

#ifndef X4MP_RUST_JOIN_WORLD
/* X4's own preparation of an Agent's solver, when the joiner's has none yet. */
typedef void *(*join_solver_prepare_fn)(void *agent);
#endif
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: native_calls.rs */
static void *join_solver_prepare_native(void *agent) {
    return ((void *(*)(void *, int, int, float))(void *)(X4P(JOIN_SOLVER_PREPARE)))(agent, 1, 0, 0.0f);
}
static join_solver_prepare_fn join_solver_prepare = join_solver_prepare_native; /* tests replace it */
static unsigned char join_solver_buffer[JOIN_SOLVER_BYTES]; /* the admission's scratch (main thread) */
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/admit/steering_splines.rs */
/* Whether this PC's map knows every place of X4 the record names. X4 calls through them at the first
 * step, so a record with one it does not know is refused whole: counted, with its row of `section`. */
static int join_solver_places(const join_solver_rec *r, const char *section, unsigned *rows) {
    int known = !(r->flags & JOIN_SOLVER_UNKNOWN);
    for (uint32_t k = 0; known && k < r->pointers; k++) {
        uint64_t q;
        memcpy(&q, r->data + (r->pointer[k] >> 1) * 8u, 8);
        known = !(r->pointer[k] & 1u) || x4_rva900(x4_rva((size_t)q)) == (size_t)q;
    }
    if (!known) {
        ++join_rx.solver_unknown;
        join_world_row(rows, "%s side=joiner id=%016llx why=shape check=place", section,
                       (unsigned long long)r->portable);
    }
    return known;
}
/* Whether the record names X4's tables as the joiner's own block at `solver` does: the same table at every place, and
 * no place more or less. X4 sets them when it makes a solver and never again, the same in each. The map alone
 * does not tell a table: it knows every place in X4's code, so another program's number may lie in it. Any other
 * record is refused whole: counted, with its row of `section`. A number (join_solver_numbers) names no table. */
static int join_solver_tables(const join_solver_rec *r, const unsigned char *solver, const char *section,
                              unsigned *rows) {
    static unsigned char own[JOIN_SOLVER_BYTES];
    const uint64_t *const numbers = join_solver_numbers();
    int alike = join_read(solver, own, JOIN_SOLVER_BYTES);
    uint32_t k = 0;
    for (uint32_t at = 0; alike && at + 8u <= JOIN_SOLVER_BYTES; at += 8) {
        uint64_t here, told;
        memcpy(&here, own + at, 8);
        while (k < r->pointers && !(r->pointer[k] & 1u)) {
            ++k;
        }
        const int is_told = k < r->pointers && (r->pointer[k] >> 1) * 8u == at;
        const int is_number = (int)(numbers[at / 512u] >> (at / 8u % 64u) & 1u);
        alike = is_told == (!is_number && here >= (uintptr_t)image && here < (uintptr_t)X4P(JOIN_FLIGHT_IMAGE));
        if (is_told) {
            memcpy(&told, r->data + at, 8);
            alike = alike && here == X4B((uint64_t)(uintptr_t)image, told);
            ++k;
        }
    }
    if (!alike) {
        ++join_rx.solver_unknown;
        join_world_row(rows, "%s side=joiner id=%016llx why=shape check=table", section,
                       (unsigned long long)r->portable);
    }
    return alike;
}
/* A record's bytes for the joiner's solver block at `solver` into join_solver_buffer. A session heap pointer
 * is never copied: from version 12 the joiner keeps its own value where the saver marked one
 * (JOIN_SOLVER_HEAP), before it wherever a qword looks like a user address (solver_heap). Then the listed
 * pointers are made absolute for this block and this image, X4's by their 9.00 RVAs. */
static void join_solver_absolute(const join_solver_rec *r, unsigned char *solver, uint32_t version) {
    static unsigned char own[JOIN_SOLVER_BYTES];
    memcpy(join_solver_buffer, r->data, JOIN_SOLVER_BYTES);
    if (join_read(solver, own, JOIN_SOLVER_BYTES)) {
        for (unsigned at = 0; at + 8u <= JOIN_SOLVER_BYTES; at += 8) {
            uint64_t q;
            memcpy(&q, join_solver_buffer + at, 8);
            if (version >= 12 ? q == JOIN_SOLVER_HEAP : JOIN_HEAPISH(q)) {
                memcpy(join_solver_buffer + at, own + at, 8);
                ++join_rx.solver_heap;
#ifdef JW_PLANT_SSHEAP
                ++join_rx.solver_heap;
#endif
            }
        }
    }
    for (uint32_t k = 0; k < r->pointers; k++) {
        const uint32_t e = r->pointer[k], at = (e >> 1) * 8u;
        uint64_t q;
        memcpy(&q, r->data + at, 8);
        q = (e & 1u) ? X4B((uint64_t)(uintptr_t)image, q) : q + (uint64_t)(uintptr_t)solver;
        memcpy(join_solver_buffer + at, &q, 8);
    }
}
/* SOLVER into the joiner's Agents (boot phase 3: no pass runs): the Agent's solver, prepared through the
 * engine when it has none (solver created), takes every byte of the session's with its pointers made absolute
 * (solver fixed). Counted: missing, shape (no Agent, no solver, a record the saver could not normalize), kind
 * (another model class: the bytes are still written; STEER and FLIGHT count the model itself). */
static int join_admit_solver(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0;
    for (uint32_t i = 0; i < s->nsolver; i++) {
        const join_solver_rec *r = &s->solver[i];
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *object = join_object(runtime), *agent = object ? join_nav_agent(object) : NULL;
        unsigned char *solver = NULL, *model = NULL;
        uintptr_t vtable = 0;
        if (!object) {
            ++join_rx.solver_missing;
            join_world_row(&rows, "solver side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)r->portable, (unsigned long long)runtime);
            continue;
        }
        if (!agent || (r->flags & JOIN_SOLVER_OVERFLOW) ||
            !join_read(agent + JOIN_AGENT_SOLVER, &solver, 8)) {
            ++join_rx.solver_shape;
            join_world_row(&rows, "solver side=joiner id=%016llx why=shape check=%s",
                           (unsigned long long)r->portable, agent ? "record" : "agent");
            continue;
        }
        if (!join_solver_places(r, "solver", &rows)) {
            ++join_rx.solver_shape;
            continue;
        }
        if (!solver) {
            if (!join_solver_prepare(agent) || !join_read(agent + JOIN_AGENT_SOLVER, &solver, 8) || !solver) {
                ++join_rx.solver_shape;
                join_world_row(&rows, "solver side=joiner id=%016llx why=shape check=prepare",
                               (unsigned long long)r->portable);
                continue;
            }
            ++join_rx.solver_created;
#ifdef JW_PLANT_SSCREATE
            ++join_rx.solver_created;
#endif
        }
        if (!join_solver_tables(r, solver, "solver", &rows)) {
            ++join_rx.solver_shape;
            continue;
        }
        /* no flight model on either side (a docked ship) is the same kind */
        if (!join_read(agent + JOIN_AGENT_MODEL, &model, 8) ||
            (model && !join_read(model, &vtable, 8)) ||
            vtable != (r->kind == JOIN_FLIGHT_NOMODEL ? 0u : (uintptr_t)X4P(r->kind))) {
            ++join_rx.solver_kind;
            join_world_row(&rows, "solver side=joiner id=%016llx why=kind kind=%x/%llx",
                           (unsigned long long)r->portable, r->kind,
                           (unsigned long long)(vtable >= (uintptr_t)image ? X4R(vtable) : 0));
        }
        join_solver_absolute(r, solver, s->version);
        if (join_poke((uintptr_t)solver, join_solver_buffer, JOIN_SOLVER_BYTES)) {
            ++join_rx.solver_fixed;
#ifdef JW_PLANT_SSSOLVE
            ++join_rx.solver_fixed;
#endif
        }
        ++join_rx.solver_applied;
        if (r->flags & JOIN_SOLVER_ACTIVE) {
            join_t1x_add(runtime, r->portable);
        }
    }
    return 1;
}
/* PCSV into the joiner's PlayerControllers (native_gate_join_pcsv, a join default): each record's solver
 * block into the controller of the same ship, as SOLVER writes an Agent's. Counted: written, equal, missing
 * (no object or no PlayerController: a slot the resume builds later), shape (a record not carried, of
 * another kind, with a place of X4 this PC's map does not know or with other tables than the block here). */
static void join_admit_pcsv(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0;
    join_pcsv_written = join_pcsv_equal = join_pcsv_missing = join_pcsv_shape = 0;
    if (!join_pcsv_on) {
        return;
    }
    for (uint32_t i = 0; i < s->npcsv; i++) {
        const join_solver_rec *r = &s->pcsv[i];
        unsigned char *controller = join_pcsv_controller(join_object(join_runtime_of(mine, r->portable)));
        if (!controller) {
            ++join_pcsv_missing;
            continue;
        }
        if ((r->flags & JOIN_SOLVER_OVERFLOW) || r->kind != PSLOT_VTABLE) {
            ++join_pcsv_shape;
            continue;
        }
        if (!join_solver_places(r, "pcsv", &rows) ||
            !join_solver_tables(r, controller + JOIN_PCSV_AT, "pcsv", &rows)) {
            ++join_pcsv_shape;
            continue;
        }
        join_solver_absolute(r, controller + JOIN_PCSV_AT, s->version);
        if (join_poke((uintptr_t)(controller + JOIN_PCSV_AT), join_solver_buffer, JOIN_SOLVER_BYTES)) {
            ++join_pcsv_written;
#ifdef JW_PLANT_SSPCSV
            ++join_pcsv_written;
#endif
        } else {
            ++join_pcsv_equal;
        }
    }
}
#endif /* X4MP_RUST_JOIN_WORLD */
