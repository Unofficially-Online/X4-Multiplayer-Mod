/* View points, part: recomputing levels up a chain of parents.
 * X4 recomputes a zone's level only when something in it moves, and zones of level 5 or less not at all. So
 * when a view point arrives or leaves, the gate itself recomputes the view point and each of its parents, on
 * every PC. */

/* Hooks of the physics scenes (determinism/attention/view_scenes.h sets both when its group is armed).
 * view_before_refresh: before the latch's refresh, bring the scenes up to the new latch, so an object raised
 * near a view point finds its sector's scene and gets its physics body. Then the zone a view point left is
 * refreshed too, so that sector drops in the same step, as X4's own player's does. Counted: sector_moves=.
 * view_refresh_hold: 1 while the scenes' zone slot is not ours yet. The refresh is then owed, and the first
 * latch that finds the slot ours makes it (refresh_holds= in the scenes' status). */
static void (*view_before_refresh)(uint64_t tick);
static int (*view_refresh_hold)(void);
static uint64_t view_refresh_holds; /* shared: the scenes' status reads it */
static struct view_points_refresh view_points_refresh;

/* The component itself or its nearest ancestor of class `wanted`; none when there is none. */
static x4_component view_class_of(x4_component component, int wanted) {
    for (unsigned depth = 0; !x4_is_null(component) && depth < VIEW_CLASS_SEARCH_DEPTH; depth++) {
        const x4_bool matches = x4_component_is_class(component, wanted);
        if (!matches.ok) {
            return x4_component_none();
        }
        if (matches.value) {
            return component;
        }
        component = x4_component_parent(component);
    }
    return x4_component_none();
}
/* The zone a component is in, for the latch's "did it move" test; none when there is none. */
static x4_component view_zone_of(x4_component component) {
    return view_class_of(component, X4_CLASS_ZONE);
}

/* SetAttention(component, 1) as the gate's own refresh: never a client-local scope (native_gate_view_ui). */
static void view_recompute(x4_component component) {
    ++view_points_counts.refreshing;
    if (view_set_attention_override) {
        view_set_attention_override(component, 1);
    } else {
        x4_component_set_attention(component, 1);
    }
    --view_points_counts.refreshing;
}

/* Recompute the component and every ancestor that keeps its own level, bottom-up, as X4 propagates. An
 * ancestor without its own level is skipped: SetAttention(x, 1) would set it to 1. */
static void view_refresh_chain(x4_component component) {
    for (unsigned depth = 0; !x4_is_null(component) && depth < VIEW_CHAIN_DEPTH; depth++) {
        const x4_u8 own = x4_component_in_universe(component);
        if (!own.ok) {
            return;
        }
        if (own.value) {
            view_recompute(component);
            ++view_points_counts.refreshes;
        }
        component = x4_component_parent(component);
    }
}

/* Asks the zones linked to each of `zones` (the ones view points came into) for their level, each once. */
static void view_refresh_neighbours(const x4_component *zones, unsigned count) {
    uint64_t last = 0;
    view_neighbours_name(zones, count);
    for (unsigned i = 0; i < view_neighbours.count; i++) {
        const view_neighbour_t next = view_neighbours.named[i];
        const x4_u8 own = x4_component_in_universe(next.zone);
        int seen = next.id == last;
        for (unsigned j = 0; !seen && j < count; j++) {
            seen = x4_same(zones[j], next.zone); /* asked with its view point's chain */
        }
        if (seen) {
            continue;
        }
        last = next.id;
        if (!own.ok || !own.value) {
            continue;
        }
        const x4_i32 from = x4_component_attention(next.zone);
        view_recompute(next.zone);
        ++view_neighbours.asked;
        const x4_i32 to = x4_component_attention(next.zone);
        const int before = from.ok ? from.value : 0, after = to.ok ? to.value : 0;
        if (before < (int)X4_ATTENTION_LEVEL_ADJACENTZONE && after >= (int)X4_ATTENTION_LEVEL_ADJACENTZONE) {
            ++view_neighbours.raised;
            view_neighbours.last_tick = stats.issued;
            view_neighbours.last_id = next.id;
            view_neighbours.last_from = before;
            view_neighbours.last_to = after;
        }
    }
}

/* 1 when the component is a latched view point (or a phantom player's ship) or one of its ancestors, as X4
 * asks of its own player's chain. */
static int view_point_chain_has(x4_component component) {
    x4_component points[VIEW_MAX + VIEW_EXTRA_MAX];
    unsigned n = 0;
    EnterCriticalSection(&view_lock);
    if (view_latched) {
        for (unsigned i = 0; i < view_count && i < VIEW_MAX; i++) {
            points[n++] = view_points[i];
        }
        for (unsigned i = 0; i < view_points_phantom_set.count && i < VIEW_EXTRA_MAX; i++) {
            const x4_u64 id = x4_component_runtime_id(view_points_phantom_set.points[i]);
            if (id.ok && id.value == view_points_phantom_set.ids[i]) {
                points[n++] = view_points_phantom_set.points[i];
            }
        }
    }
    LeaveCriticalSection(&view_lock);
    for (unsigned i = 0; i < n; i++) {
        x4_component link = points[i];
        for (unsigned depth = 0; !x4_is_null(link) && depth < VIEW_CHAIN_DEPTH; depth++) {
            if (x4_same(link, component)) {
                return 1;
            }
            link = x4_component_parent(link);
        }
    }
    return 0;
}

/* The new parent's chain, top-down: each ancestor that keeps its own level, recomputed before the ones below
 * it. */
static void view_raise_chain(x4_component parent) {
    x4_component chain[VIEW_CHAIN_DEPTH];
    unsigned n = 0;
    for (x4_component link = parent; !x4_is_null(link) && n < VIEW_CHAIN_DEPTH;
         link = x4_component_parent(link)) {
        chain[n++] = link;
    }
    while (n) {
        const x4_component link = chain[--n];
        const x4_u8 own = x4_component_in_universe(link);
        if (!own.ok || !own.value) {
            continue;
        }
        view_recompute(link);
    }
}
