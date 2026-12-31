#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the admission of version 5: FLIGHT and AGENT. Included by session/join/join_world.h
 * only. */

/* ---- Version 5: FLIGHT ---- */

/* in Rust: native_calls.rs */
/* X4's own allocator, for vectors and events the engine frees later. */
static void *join_flight_alloc_native(size_t bytes) {
    return ((void *(*)(size_t))(void *)(X4P(JOIN_FLIGHT_ALLOC)))(bytes);
}
static void *(*join_flight_alloc)(size_t) = join_flight_alloc_native; /* tests replace it */
/* in Rust: session/join/join_world/admit/flight_routes.rs */
static void (*join_door_free)(void *, size_t); /* X4's free (capture/containers_1.h) */
/* One spline vector of the joiner's model holding the session's n elements: its own buffer when it has the
 * room, else a new one from the engine's allocator (the old one goes back to it). The capacity is n: the
 * engine's free derives the size class from it. 1 done, 0 no vector (shape), -1 the allocator failed. */
static int join_flight_put(unsigned char *at, unsigned element, const unsigned char *data, uint32_t n,
                           int *allocated, int *changed) {
    uintptr_t v[3];
    uint64_t have = 0, room = 0;
    if (!join_flight_vector(at, element, v, &have, &room)) {
        return 0;
    }
    if (n > room) {
        unsigned char *p = join_flight_alloc((size_t)n * element), *old = (unsigned char *)v[0];
        if (!p) {
            return -1;
        }
        v[0] = (uintptr_t)p;
        v[2] = v[0] + (uintptr_t)n * element;
        memcpy(at, &v[0], 8);
        memcpy(at + 16, &v[2], 8);
        if (old) {
            const size_t bytes = (size_t)room * element;
            if (bytes >= 0x1000u) { /* X4's own rule: the block begins before the first element */
                memcpy(&old, old - 8, 8);
            }
            join_door_free(old, bytes);
        }
        *allocated = 1;
#ifdef JW_PLANT_FRALLOC
        *allocated = 0;
#endif
    }
    if (n && join_poke(v[0], data, (size_t)n * element)) {
        *changed = 1;
    }
    uintptr_t end = v[0] + (uintptr_t)n * element;
    if (join_poke((uintptr_t)at + 8, &end, 8)) {
        *changed = 1;
    }
    return 1;
}
/* A highway model takes the session's words, the ship it follows as this PC knows it; without that ship it
 * keeps its own. */
static void join_admit_highway(const join_tables *mine, unsigned char *model, const join_flight_rec *r,
                               unsigned *rows) {
    unsigned char words[JOIN_HWF_WORDS];
    uint64_t leader = 0, runtime = 0;
    memcpy(words, r->state, sizeof(words));
    memcpy(&leader, words + JOIN_HWF_LEADER, 8);
    if (leader && !(runtime = join_runtime_of(mine, leader))) {
        ++join_rx.flight_missing;
        join_world_row(rows, "flight side=session id=%016llx why=leader", (unsigned long long)r->portable);
        return;
    }
    memcpy(words + JOIN_HWF_LEADER, &runtime, 8);
    ++join_rx.flight_applied;
    if (join_poke((uintptr_t)model + X4_OFF_HIGHWAY_FLIGHT_CONTROL_MODEL_TARGET, words, sizeof(words))) {
        ++join_rx.flight_fixed;
    }
}
/* FLIGHT and SPLINE into the joiner's models (boot phase 3: no pass runs). The model must be the session's
 * kind; a linear model gets the session's spline first, each segment with this process's BezierSpline vtable,
 * then its state. */
static int join_admit_flight(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0;
    uint32_t j = 0;
    join_t1_reset();
    for (uint32_t i = 0; i < s->nflight; i++) {
        const join_flight_rec *r = &s->flight[i];
        if (r->kind == JOIN_FLIGHT_NOMODEL && r->flags == JOIN_FLIGHT_OTHER) {
            ++join_rx.flight_other;
            continue;
        } /* a slot ship's Agent: AGENT and the rest */
        while (j < s->nspline && s->spline[j].portable < r->portable) {
            ++j;
        }
        const join_spline_rec *g = s->spline + j;
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *object = join_object(runtime), *agent = object ? join_nav_agent(object) : NULL,
                      *model = NULL, *owner = NULL;
        uintptr_t vtable = 0, spline = 0;
        if (!object) {
            ++join_rx.flight_missing;
            join_world_row(&rows, "flight side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)r->portable, (unsigned long long)runtime);
            continue;
        }
        /* a player's ship too: on the autopilot its Agent flies a flight model as any other ship's */
        if (!agent || !join_read(agent + JOIN_AGENT_MODEL, &model, 8)) {
            ++join_rx.flight_shape;
            join_world_row(&rows, "flight side=joiner id=%016llx why=shape check=agent",
                           (unsigned long long)r->portable);
            continue;
        }
        if (!model || !join_read(model, &vtable, 8) || vtable != (uintptr_t)X4P(r->kind)) {
            ++join_rx.flight_kind;
            join_world_row(&rows, "flight side=joiner id=%016llx why=kind kind=%x/%llx",
                           (unsigned long long)r->portable, r->kind,
                           (unsigned long long)(model && vtable ? X4R(vtable) : 0));
            continue;
        }
        if (r->kind == X4_RVA_HIGHWAY_FLIGHT_CONTROL_MODEL_VTABLE && !r->flags) {
            join_admit_highway(mine, model, r, &rows);
            continue;
        }
        if (r->flags == JOIN_FLIGHT_OTHER && r->kind == JOIN_STEER_VTABLE && s->version >= 9) {
            continue; /* STEER carries it (join_admit_steer) */
        }
        if (r->flags == JOIN_FLIGHT_OTHER && r->kind == JOIN_SPLINE_VTABLE && s->version >= 12) {
            continue; /* SPLM carries it (join_admit_splm) */
        }
        if (r->flags & (JOIN_FLIGHT_OTHER | JOIN_FLIGHT_UNCARRIED)) {
            ++join_rx.flight_other;
            join_world_row(&rows, "flight side=session id=%016llx why=other kind=%x flags=%x",
                           (unsigned long long)r->portable, r->kind, r->flags);
            continue;
        }
        if (!join_read(model + JOIN_FLIGHT_OWNER, &owner, 8) || owner != agent ||
            !join_read(model + JOIN_FLIGHT_SPLINE, &spline, 8) ||
            spline != (uintptr_t)X4P(JOIN_FLIGHT_SPLINE_VT)) {
            ++join_rx.flight_shape;
            join_world_row(&rows, "flight side=joiner id=%016llx why=shape check=linear",
                           (unsigned long long)r->portable);
            continue;
        }
        /* the session's segments with this process's BezierSpline vtable */
        for (uint32_t k = 0; k < r->segments; k++) {
            uintptr_t bezier = (uintptr_t)X4P(JOIN_FLIGHT_BEZIER_VT);
            memcpy(join_flight_segments + (size_t)k * JOIN_FLIGHT_SEGMENT, g[k].data, JOIN_FLIGHT_SEGMENT);
            memcpy(join_flight_segments + (size_t)k * JOIN_FLIGHT_SEGMENT + JOIN_FLIGHT_BEZIER_AT, &bezier,
                   8);
        }
        for (uint32_t k = 0; k * JOIN_FLIGHT_PAIRS_PER < r->pairs; k++) {
            uint32_t used = r->pairs - k * JOIN_FLIGHT_PAIRS_PER;
            if (used > JOIN_FLIGHT_PAIRS_PER) {
                used = JOIN_FLIGHT_PAIRS_PER;
            }
            memcpy(join_flight_pairs + (size_t)k * JOIN_FLIGHT_PAIRS_PER * 8u, g[r->segments + k].data,
                   used * 8u);
        }
        int allocated = 0, changed = 0;
        int put = join_flight_put(model + JOIN_FLIGHT_SEGMENTS_AT, JOIN_FLIGHT_SEGMENT, join_flight_segments,
                                  r->segments, &allocated, &changed);
        if (put > 0) {
            put = join_flight_put(model + JOIN_FLIGHT_PAIRS_AT, 8u, join_flight_pairs, r->pairs, &allocated,
                                  &changed);
        }
        if (put <= 0) {
            if (put < 0) {
                ++join_rx.flight_alloc;
            } else {
                ++join_rx.flight_shape;
            }
            join_world_row(&rows, "flight side=joiner id=%016llx why=%s segments=%u pairs=%u",
                           (unsigned long long)r->portable, put < 0 ? "alloc" : "spline", r->segments,
                           r->pairs);
            continue;
        }
        unsigned at = 0;
        for (unsigned k = 0; k < sizeof(join_flight_ranges) / sizeof(*join_flight_ranges); k++) {
            if (join_poke((uintptr_t)model + join_flight_ranges[k].at, r->state + at,
                          join_flight_ranges[k].len)) {
                changed = 1;
            }
            at += join_flight_ranges[k].len;
        }
        /* The word +0x60 stays the joiner's: the linear step does not read it. Version 7 carries it in
         * ROUTE's head. */
        if ((r->flags & JOIN_FLIGHT_WORD) && s->version < 7) {
            ++join_rx.flight_word;
#ifdef JW_PLANT_FRWORD
            ++join_rx.flight_word;
#endif
            join_world_row(&rows, "flight side=session id=%016llx why=word", (unsigned long long)r->portable);
        }
        ++join_rx.flight_applied;
#ifdef JW_PLANT_FRFLIGHT
        ++join_rx.flight_applied;
#endif
        if (changed) {
            ++join_rx.flight_fixed;
        }
        if (allocated) {
            ++join_rx.flight_spline;
        }
        /* the T+1 probe's list (diagnostic: without memory fewer are listed, t1's first count) */
        (void)join_t1_add(runtime, r->state);
    }
    return 1;
}

/* ---- AGENT ---- */

/* in Rust: session/join/join_world/status_write.rs */
/* JOIN_STATUS agent_fields: name:records for every field that differed, '-' when none. */
static void join_agent_fields_text(char *out, size_t cap) {
    size_t used = 0;
    out[0] = 0;
    for (unsigned i = 0; i < JOIN_AGENT_FIELDS && used < cap; i++) {
        if (!join_rx.agent_field[i]) {
            continue;
        }
        int n = snprintf(out + used, cap - used, "%s%s:%llu", used ? "," : "", join_agent_field_names[i],
                         (unsigned long long)join_rx.agent_field[i]);
        if (n < 0 || (size_t)n >= cap - used) {
            break;
        }
        used += (size_t)n;
    }
    if (!used) {
        snprintf(out, cap, "-");
    }
}
/* A field of an AGENT record as a number (the rows' first=<field>:<session>/<joiner>). */
static uint32_t join_agent_field(const join_agent_rec *r, unsigned f) {
    if (f < JOIN_AGENT_VALUES) {
        return r->value[f];
    }
    if (f < JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT) {
        return r->flag[f - JOIN_AGENT_VALUES];
    }
    if (f >= JOIN_AGENT_MADE_FIELD) {
        return r->made[f - JOIN_AGENT_MADE_FIELD];
    }
    const uint32_t counts[5] = {r->waypoints, r->pending, r->members, r->formation, r->waited};
    return counts[f - JOIN_AGENT_VALUES - JOIN_AGENT_FLAG_COUNT];
}
/* in Rust: session/join/join_world/admit/flight_routes.rs */
/* AGENT into the joiner's Agents (boot phase 3: no pass runs): every field compared and counted per field.
 * The values are written (agent fixed); from version 7 the flags too, and the updates since the last of them was set;
 * the two vector lengths are left to ROUTE. The limits of the Agent's making are written like the values.
 * The rest is only counted (agent state): +0xf34, the group's members, the formation. Rows name the differing
 * fields. */
static int join_admit_agent(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0, state_rows = 0;
    const int v7 = s->version >= 7;
    for (uint32_t i = 0; i < s->nagent; i++) {
        const join_agent_rec *r = &s->agent[i];
        uint64_t runtime = join_runtime_of(mine, r->portable);
        unsigned char *object = join_object(runtime), *agent = object ? join_nav_agent(object) : NULL;
        if (!object) {
            ++join_rx.agent_missing;
            join_world_row(&rows, "agent side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)r->portable, (unsigned long long)runtime);
            continue;
        }
        join_agent_rec own;
        memset(&own, 0, sizeof(own));
        own.portable = r->portable;
        if (!agent || !join_agent_read(agent, &own)) {
            ++join_rx.agent_shape;
            join_world_row(&rows, "agent side=joiner id=%016llx why=shape", (unsigned long long)r->portable);
            continue;
        }
        ++join_rx.agent_applied;
        char names[256];
        size_t used = 0;
        int fixed = 0, state = 0, first = -1;
        names[0] = 0;
        const uint32_t counts[5][2] = {{r->waypoints, own.waypoints},
                                       {r->pending, own.pending},
                                       {r->members, own.members},
                                       {r->formation, own.formation},
                                       {r->waited, own.waited}};
        for (unsigned f = 0; f < JOIN_AGENT_FIELDS; f++) {
            int differs = f < JOIN_AGENT_VALUES ? r->value[f] != own.value[f]
                          : f < JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT
                                  ? r->flag[f - JOIN_AGENT_VALUES] != own.flag[f - JOIN_AGENT_VALUES]
                          : f >= JOIN_AGENT_MADE_FIELD
                                  ? r->made[f - JOIN_AGENT_MADE_FIELD] != own.made[f - JOIN_AGENT_MADE_FIELD]
                                  : counts[f - JOIN_AGENT_VALUES - JOIN_AGENT_FLAG_COUNT][0] !=
                                            counts[f - JOIN_AGENT_VALUES - JOIN_AGENT_FLAG_COUNT][1];
            if (!differs) {
                continue;
            }
            ++join_rx.agent_field[f];
#ifdef JW_PLANT_FRFIELD
            ++join_rx.agent_field[f];
#endif
            if (first < 0) {
                first = (int)f;
            }
            int n = snprintf(names + used, sizeof(names) - used, "%s%s", used ? "," : "",
                             join_agent_field_names[f]);
            if (n > 0 && (size_t)n < sizeof(names) - used) {
                used += (size_t)n;
            }
            if (f < JOIN_AGENT_WRITTEN) {
                join_poke((uintptr_t)agent + join_agent_value_at[f], &r->value[f], 4);
                fixed = 1;
            } else if (v7 && f >= JOIN_AGENT_VALUES && f < JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT) {
                join_poke((uintptr_t)agent + join_agent_flag_at[f - JOIN_AGENT_VALUES],
                          &r->flag[f - JOIN_AGENT_VALUES], 1);
                fixed = 1;
            } else if (f >= JOIN_AGENT_MADE_FIELD) {
                join_poke((uintptr_t)agent + join_agent_made_at[f - JOIN_AGENT_MADE_FIELD],
                          &r->made[f - JOIN_AGENT_MADE_FIELD], 4);
                fixed = 1;
            } else if (v7 && f == JOIN_AGENT_MADE_FIELD - 1u) {
                join_poke((uintptr_t)agent + JOIN_AGENT_WAITED, &r->waited, 4);
                fixed = 1;
            } else if (!(v7 && f >= JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT &&
                         f < JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT + 2)) {
                state = 1;
            }
        }
        /* Where this PC's ship waited for nothing, `own` has 0 for what is left of its last wait: 0 told is no difference
         * then. */
        if (v7 && r->flag[JOIN_AGENT_FLAG_COUNT - 1u]) {
            join_poke((uintptr_t)agent + JOIN_AGENT_WAITED, &r->waited, 4);
        }
        if (fixed) {
            ++join_rx.agent_fixed;
            join_world_row(&rows, "agent side=joiner id=%016llx why=values fields=%s first=%s:%08x/%08x",
                           (unsigned long long)r->portable, names, join_agent_field_names[first],
                           join_agent_field(r, (unsigned)first), join_agent_field(&own, (unsigned)first));
        }
        if (state) {
            ++join_rx.agent_state;
#ifdef JW_PLANT_FRSTATE
            ++join_rx.agent_state;
#endif
            join_world_row(
                    &state_rows,
                    "agent side=joiner id=%016llx why=state fields=%s f33=%u/%u waypoints=%u/%u pending=%u/%u members=%u/%u"
                    " formation=%u/%u",
                    (unsigned long long)r->portable, names, r->flag[4], own.flag[4], r->waypoints,
                    own.waypoints, r->pending, own.pending, r->members, own.members, r->formation,
                    own.formation);
        }
    }
    return 1;
}
#endif
