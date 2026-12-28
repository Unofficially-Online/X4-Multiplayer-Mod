/* View points, part: evaluations kept out of the simulation.
 * With view points, the level an evaluation computes no longer depends on the camera, but whether it runs
 * still can. Some evaluations run on one PC only: X4 asks for them when that PC's camera or UI does
 * something. Their results then differ between PCs. Two filters answer such an evaluation with the object's
 * current level instead:
 *   triggers  native_gate_view_triggers: known call sites in camera and cutscene code
 *   ui        native_gate_view_ui: any evaluation while the frame thread is in a client-local scope
 * 'block' keeps them out, 'observe' only counts them. Both are on ('block') in every session. */

/* ---- Triggers: camera and cutscene call sites ---- */

/* The SetAttention calls a camera or a cutscene shot makes, by their return addresses (x4/:
 * x4_attention_trigger_returns: the camera handlers first, then the cutscene shots). Other evaluations (view
 * point changes, Moves, the parent propagation, ConnectTo) are not touched.
 * Status: triggers=mode:the five camera counts blocked=, cutscene=the four shot counts. */
static int view_trigger_mode;          /* shared: tests read it */
static uint64_t view_trigger_blocked; /* shared: tests read it */
static struct view_points_filter_counts view_points_filter_counts;

/* Each site is a 5-byte call of SetAttention that ends at the listed return address. */
static int view_trigger_sites_ok(void) {
    for (unsigned i = 0; i < VIEW_TRIGGERS; i++) {
        unsigned char call[5];
        int32_t rel;
        if (!read_local(X4P(x4_attention_trigger_returns[i]) - 5, call, 5) || call[0] != 0xe8) {
            return 0;
        }
        memcpy(&rel, call + 1, 4);
        if (X4REL(x4_attention_trigger_returns[i], rel) != X4_RVA_COMPONENT_SET_ATTENTION) {
            return 0;
        }
    }
    return 1;
}
/* The index of the trigger's call site, or -1. */
static int view_trigger_match(uint32_t trigger) {
    for (unsigned i = 0; i < VIEW_TRIGGERS; i++) {
        if (trigger == x4_attention_trigger_returns[i]) {
            return (int)i;
        }
    }
    return -1;
}
/* 1 when the evaluation is answered with the object's current level (*result). */
static int view_trigger_apply(x4_component object, int index, int *result) {
    if (index < 0) {
        return 0;
    }
    ++view_points_filter_counts.trigger_counts[index];
    if (view_trigger_mode != VIEW_TRIGGER_BLOCK) {
        return 0;
    }
    /* A simulation cutscene's camera shot: a viewer from the next latch on. */
    vcam_note(x4_attention_trigger_returns[index]);
    const x4_i32 current = x4_component_attention(object);
    if (!current.ok) {
        ++view_points_counts.unreadable;
        return 0;
    }
    ++view_trigger_blocked;
    *result = current.value;
    return 1;
}
/* gate.view_points_triggers(mode): before the first step, on the frame thread, after view_arm. */
static int view_triggers_arm(int mode) {
    /* An identical re-arm (the UI reloads after the snapshot load) is accepted even after the first tick. */
    if (view_trigger_mode) {
        return view_trigger_mode == mode;
    }
    if ((mode != VIEW_TRIGGER_BLOCK && mode != VIEW_TRIGGER_OBSERVE) || !view_installed || stats.issued ||
        GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!view_trigger_sites_ok()) {
        view_points_arming.stage = "trigger_sites";
        return 0;
    }
    memset(view_points_filter_counts.trigger_counts, 0, sizeof(view_points_filter_counts.trigger_counts));
    view_trigger_blocked = 0;
    view_trigger_mode = mode;
    return 1;
}

/* ---- UI: client-local scopes ---- */

/* An evaluation on the frame thread inside one of these scopes is presentation, not simulation:
 *   present   a presentation scope is open (players/slots/pilot_present.h)
 *   view      a call this client makes alone for its own view (rid_scope)
 *   dispatch  the stock slot-4 dispatch of a presentation id
 *   render    GameRender::Move (VBI slot 10)
 *   ui        UI::CUIController::Move (VBI slot 6), except the probe's own frame and the gate's own refresh
 *   camera    a camera event: a return address inside the function that posts CameraEntered/CameraLeft events
 * It is answered with the object's current level, unless the object is this client's own (its runtime ID is
 * from a local list: the map, UI elements, effects), which the UI needs evaluated as X4 does.
 * Status: ui=mode:present/view/dispatch/render/ui/camera ui_blocked= ui_local=. */
static int view_ui_mode; /* shared: tests read it */
/* Tests only: the image return addresses of the evaluation's stack, innermost first. */
static unsigned (*view_ui_stack_override)(uint32_t *frames, unsigned capacity);

/* The image return addresses among raw stack frames, as 9.00 RVAs. */
static unsigned view_ui_rvas(void *const *raw, USHORT got, uint32_t *frames) {
    unsigned n = 0;
    for (USHORT i = 0; i < got; i++) {
        const x4_u32 code = x4_code_rva(raw[i]);
        if (code.ok) {
            frames[n++] = code.value;
        }
    }
    return n;
}
/* The stack walk goes through the gate's stub pages (x4/unwind.h), where RtlCaptureStackBackTrace
 * stops. */
static unsigned view_ui_stack(uint32_t *frames, unsigned capacity) {
    if (view_ui_stack_override) {
        return view_ui_stack_override(frames, capacity);
    }
    void *raw[VIEW_UI_STACK];
    const USHORT got = unwind_capture(1, capacity < VIEW_UI_STACK ? capacity : VIEW_UI_STACK, raw, NULL);
    return view_ui_rvas(raw, got, frames);
}
/* The scope the stack shows. The camera scope is tested first, before the probe's-frame exemption. */
static unsigned view_ui_scope_of(const uint32_t *frames, unsigned n) {
    for (unsigned i = 0; i < n; i++) {
        if (frames[i] >= X4_RVA_CAMERA_POST_EVENTS && frames[i] < X4_RVA_CAMERA_POST_EVENTS_END) {
            return VIEW_UI_CAMERA; /* a camera event */
        }
    }
    if (InterlockedCompareExchange(&rid_probe_frame, 0, 0)) {
        return VIEW_UI_NONE; /* the probe's frame: canonical gate work */
    }
    if (InterlockedCompareExchange(&uirep_ui_depth, 0, 0) > 0) {
        return VIEW_UI_SLOT6;
    }
    for (unsigned i = 0; i < n; i++) {
        if (frames[i] >= X4_RVA_UI_CONTROLLER_MOVE && frames[i] < X4_RVA_UI_CONTROLLER_MOVE_END) {
            return VIEW_UI_SLOT6;
        }
        if (frames[i] >= X4_RVA_GAME_RENDER_MOVE && frames[i] < X4_RVA_GAME_RENDER_MOVE_END) {
            return VIEW_UI_RENDER;
        }
    }
    return VIEW_UI_NONE;
}
/* core/scope_flags.h: 1 when the flags show the frame thread in no camera event, not in the render's
 * Move, and the UI's Move counted, so the stack walk would find none of the three; 2: the same, and the walk
 * is made and compared. */
static unsigned scf_quick(unsigned query);
static void scf_compare(unsigned query, unsigned walk, unsigned flags);
/* Which client-local scope the frame thread is in (VIEW_UI_NONE: the simulation's own). */
static unsigned view_ui_scope(void) {
    if (GetCurrentThreadId() != ui_thread || view_points_counts.refreshing) {
        return VIEW_UI_NONE;
    }
    if (InterlockedCompareExchange(&pres_open, 0, 0)) {
        return VIEW_UI_PRESENT;
    }
    if (rid_scope_thread && rid_scope_thread == GetCurrentThreadId()) {
        return VIEW_UI_VIEW;
    }
    if (InterlockedCompareExchange(&uirep_dispatch_depth, 0, 0) > 0) {
        return VIEW_UI_DISPATCH;
    }
    if (InterlockedCompareExchange(&render_rng_in_slot, 0, 0)) {
        return VIEW_UI_RENDER;
    }
    const unsigned quick = view_ui_stack_override ? 0u : scf_quick(0u); /* SCF_Q_VIEW */
    if (quick == 1u) {
        return view_ui_scope_of(NULL, 0); /* a stack with none of the bodies: the flags' part alone */
    }
    uint32_t frames[VIEW_UI_STACK];
    const unsigned n = view_ui_stack(frames, VIEW_UI_STACK);
    const unsigned scope = view_ui_scope_of(frames, n);
    if (quick == 2u) {
        scf_compare(0u, scope, view_ui_scope_of(NULL, 0));
    }
    if (InterlockedCompareExchange(&unwind_compare_on, 0, 0) &&
        !view_ui_stack_override) { /* native_gate_unwind_compare */
        void *raw[VIEW_UI_STACK];
        uint32_t old[VIEW_UI_STACK];
        const unsigned m = view_ui_rvas(raw, RtlCaptureStackBackTrace(0, VIEW_UI_STACK, raw, NULL), old);
        unwind_compare_note(UNWIND_TEST_VIEW_UI, n > m, view_ui_scope_of(old, m), scope, stats.issued);
    }
    return scope;
}
/* 1 when the evaluation is answered with the object's current level (*result). */
static int view_ui_apply(x4_component object, int *result) {
    const unsigned scope = view_ui_scope();
    if (scope == VIEW_UI_NONE) {
        return 0;
    }
    ++view_points_filter_counts.ui_counts[scope];
    const x4_u64 runtime = x4_component_runtime_id(object);
    if (runtime.ok && rid_local_of((uint32_t)runtime.value & X4_UNIVERSE_ID_INDEX_MASK)) {
        ++view_points_filter_counts.ui_local;
        return 0;
    }
    if (view_ui_mode != VIEW_UI_BLOCK) {
        return 0;
    }
    const x4_i32 current = x4_component_attention(object);
    if (!current.ok) {
        ++view_points_counts.unreadable;
        return 0;
    }
    ++view_points_filter_counts.ui_blocked;
    *result = current.value;
    return 1;
}
/* The camera scope's range is X4's camera event function (x4/camera.h checks its entry, its end and ~Camera's
 * call into it). */
static int view_ui_camera_ok(void) {
    return x4_camera_post_events_found();
}
/* gate.view_points_ui(mode): before the first step, on the frame thread, after view_arm. */
static int view_ui_arm(int mode) {
    if (view_ui_mode) {
        return view_ui_mode == mode; /* identical re-arm after a UI reload */
    }
    if ((mode != VIEW_UI_BLOCK && mode != VIEW_UI_OBSERVE) || !view_installed || stats.issued ||
        GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!view_ui_camera_ok()) {
        view_points_arming.stage = "ui_camera";
        return 0;
    }
    memset(view_points_filter_counts.ui_counts, 0, sizeof(view_points_filter_counts.ui_counts));
    view_points_filter_counts.ui_blocked = view_points_filter_counts.ui_local = 0;
    view_ui_mode = mode;
    return 1;
}
