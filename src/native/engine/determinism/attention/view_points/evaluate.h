/* View points, part: one object's level over all view points.
 * X4's SetAttention calls view_attention instead of the object's own slot-703 function. view_attention runs
 * that function once per view point, with the stand-in universe record holding the view point as its player,
 * and returns the highest level: X4's own rules combine viewers by their maximum. */

/* A view point itself evaluates at least this level, as X4's own player's ship always does (Ship's rule: 9
 * for the ship the player sits in). Without it a slot ship that X4 connects into a zone nobody has raised yet
 * takes the zone's low level for a moment, goes inactive and loses its parts' state.
 * Counted: point_floor=. */
static uint64_t view_point_floors;

#ifdef PTELE_ROOM_SUPPORT
/* An occupied station's exterior viewpoint cannot supply the dock's interior attention. */
static struct {
    volatile LONG64 calls, raised;
    uint64_t ids[VIEW_MAX];
} view_arrival;
static x4_component view_arrival_player(unsigned index, x4_component object);

static int view_arrival_compute(view_attention_fn native) {
    return native == (view_attention_fn)X4P(X4_RVA_ROOM_COMPUTE_ATTENTION) ||
           native == (view_attention_fn)X4P(X4_RVA_WALKABLE_MODULE_COMPUTE_ATTENTION);
}

static int view_arrival_level(view_attention_fn native, x4_component object, unsigned index,
                              x4_component *player, int level) {
    if (ptele_room_entry && view_latched && view_arrival_compute(native)) {
        const x4_component walker = view_arrival_player(index, object);
        if (!x4_is_null(walker)) {
            *player = walker;
            const int interior = native(object);
            ++view_points_counts.evaluations;
            ++view_points_counts.frame_evaluations;
            InterlockedIncrement64(&view_arrival.calls);
            if (interior > level) {
                InterlockedIncrement64(&view_arrival.raised);
                return interior;
            }
        }
    }
    return level;
}
#endif

/* A new step: this step's counters start at zero. */
static void view_roll(void) {
    if (view_tick == stats.issued) {
        return;
    }
    view_tick = stats.issued;
    view_points_counts.frame_calls = 0;
    view_points_counts.frame_evaluations = 0;
    view_points_counts.frame_differ = 0;
    memset(view_points_counts.frame_levels, 0, sizeof(view_points_counts.frame_levels));
}

/* The highest level of `object` over the view points (before the first latch: the live player object), then
 * the phantom players' ships. With no
 * point that counts, X4's function runs once without a viewer. */
static int view_evaluate(view_attention_fn native, x4_component object) {
    volatile x4_universe *slot = view_universe_slot();
    x4_component *player = x4_universe_standin_player(view_page + VIEW_PAGE_SHADOW);
    const x4_universe standin = x4_universe_standin(view_page + VIEW_PAGE_SHADOW);
    x4_universe saved_slot = *slot;
    x4_component saved_player = *player;
    x4_component points[VIEW_MAX];
    unsigned n = 0;
    if (view_latched) {
        n = view_count;
        memcpy(points, view_points, sizeof(points));
    } else {
        const x4_component live = x4_universe_player(x4_universe_get());
        if (!x4_is_null(live)) {
            points[0] = live;
            n = 1;
        }
    }
    int best = 0;
    unsigned counted = 0;
    ++view_depth;
    if (vcam_shown) {
        vcam_anchors(); /* the stand-in cameras' anchors, found again by their IDs */
    }
    *slot = standin;
    for (unsigned i = 0; i < n; i++) {
        *player = points[i];
        *slot = standin;
        int r = native(object);
        ++view_points_counts.evaluations;
        ++view_points_counts.frame_evaluations;
        ++counted;
        if (x4_same(points[i], object) && r < VIEW_POINT_FLOOR) {
            r = VIEW_POINT_FLOOR;
            ++view_point_floors;
        }
#ifdef PTELE_ROOM_SUPPORT
        r = view_arrival_level(native, object, i, player, r);
#endif
        if (r > best) {
            best = r;
        }
    }
    /* The phantom players' ships, each a viewer like a player's. */
    for (unsigned i = 0; view_latched && i < view_points_phantom_set.count; i++) {
        const x4_u64 id = x4_component_runtime_id(view_points_phantom_set.points[i]);
        if (!id.ok || id.value != view_points_phantom_set.ids[i]) {
            continue; /* gone since the latch */
        }
        *player = view_points_phantom_set.points[i];
        *slot = standin;
        int r = native(object);
        ++view_points_counts.evaluations;
        ++view_points_counts.frame_evaluations;
        ++counted;
        if (x4_same(view_points_phantom_set.points[i], object) && r < VIEW_POINT_FLOOR) {
            r = VIEW_POINT_FLOOR;
            ++view_point_floors;
        }
        if (r > best) {
            best = r;
        }
    }
    if (!counted) {
        *player = x4_component_none();
        *slot = standin;
        best = native(object);
        ++view_points_counts.evaluations;
        ++view_points_counts.frame_evaluations;
    }
    --view_depth;
    *player = saved_player;
    *slot = saved_slot;
    return best;
}

/* One evaluation under the lock: the filters first, then the view points; in 'observe' X4's own (camera)
 * level is computed too, counted where it differs, and returned. */
static int view_attention_locked(view_attention_fn native, x4_component object) {
    const x4_universe universe = x4_universe_get();
    volatile x4_universe *slot = view_universe_slot();
    if (!view_depth) {
        *slot = universe; /* the live universe between evaluations */
    }
    if (!InterlockedCompareExchange(&view_active, 0, 0)) {
        return native(object);
    }
    view_roll();
    ++view_points_counts.calls;
    ++view_points_counts.frame_calls;
    int noted;
    if (view_neighbour_note(object, &noted)) {
        view_kept_object = object;
        return noted;
    }
    if (view_rows_armed) {
        view_caller_note();
    }
    if (view_trigger_mode && (!boot_mode || boot_phase == 3)) {
        int kept;
        if (view_trigger_apply(object, view_trigger_match(view_row_trigger()), &kept)) {
            view_kept_object = object;
            return kept;
        }
    }
    if (view_ui_mode && (!boot_mode || boot_phase == 3)) {
        int kept;
        if (view_ui_apply(object, &kept)) {
            view_kept_object = object;
            return kept;
        }
    }
    int result = view_evaluate(native, object);
    int camera = -1;
    int evaluated = result;
    if (view_mode == VIEW_OBSERVE) {
        x4_universe saved = *slot;
        *slot = universe;
        camera = native(object);
        *slot = saved;
        if (camera != result) {
            ++view_points_counts.differ;
            ++view_points_counts.frame_differ;
            if (!view_points_counts.first_differ) {
                view_points_counts.first_differ = stats.issued;
            }
        }
        result = camera;
    }
    if (view_rows_armed) {
        view_row_note(object, evaluated, camera);
    }
    ++view_points_counts.frame_levels[result >= 0 && result < (int)VIEW_LEVELS ? result : 0];
    return result;
}

/* The rewritten slot-703 call: X4 calls this instead of the object's own function, with the object (a handle
 * is passed like the pointer X4 passes). Every evaluation takes the lock (the stand-in record is shared).
 * Calls off the frame thread (loading may compute levels elsewhere) are counted and evaluated alike. */
static int view_attention(x4_component object) {
    view_attention_fn native = x4_component_attention_compute(object);
    int result = 0;
    view_kept_object = x4_component_none();
    EnterCriticalSection(&view_lock);
    __try {
        if (GetCurrentThreadId() != ui_thread) {
            InterlockedIncrement64(&view_points_arming.foreign);
        }
        result = view_attention_locked(native, object);
    } __finally {
        LeaveCriticalSection(&view_lock);
    }
    return result;
}
