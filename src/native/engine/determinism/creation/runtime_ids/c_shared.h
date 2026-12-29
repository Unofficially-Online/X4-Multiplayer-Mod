/* Runtime IDs, part: variables other modules own that runtime_ids declares, for their include order: the
 * presentation scope and dispatch depth, the load effect depth (determinism/random/present_rng.h), the
 * joiner's load list (session/join/join_ids.h). Included by runtime_ids.h, and by runtime_ids/rust.h when
 * the module is Rust (Rust reads them by import). */

/* players/slots/pilot_present.h: its scope is open, on the UI thread (or on the HUD helper: core/gate/hud_thread.h) */
#ifdef X4MP_GATE_HUD_THREAD_H
static volatile LONG pres_opens[2];
#define pres_open (pres_opens[hud_here()])
#else
static volatile LONG pres_open;
#endif
#ifndef RID_OWN_PLATFORM
/* players/input/pilot_inputs.h: the stock dispatch of this client's presentation ids */
static volatile LONG uirep_dispatch_depth;
#endif
/* Inside an effect call before the first admitted frame (determinism/random/present_rng.h brackets
 * SpawnEffect): how many objects a load effect makes depends on the client, so before the seal such an
 * allocation takes its full stack, and one the table routes to the view list takes this client's own ID. */
static _Thread_local unsigned rid_load_effect_depth;
/* native_gate_join_attn_states: this thread's shared allocations take the joiner's load list (join_ids_route)
 * during the admission's native SetAttention calls, so the per-level state they rebuild (animation units)
 * leaves the session's next ID where it is. */
static __thread int join_ids_admit_load __attribute__((unused));
#ifndef RID_OWN_PLATFORM
/* This call makes something of the simulation's world: on the MoveWorker, or at a late join's admission,
 * where the MoveWorker stands and the main thread lets X4 make what the session has. The loaders of files
 * ask it (shape_order.h, anim_load.h): a file one of them leaves to X4's own thread comes a step late. */
static __inline int step_makes_here(void) {
    return join_ids_admit_load || GetCurrentThreadId() == ui_thread;
}
/* session/join/join_ids.h (native_gate_join_ids): a hot joiner's load list, block 29, and the route of its
 * load's shared allocations. */
static int join_ids_built;
static rid_local_t join_ids_list;
static volatile LONG join_ids_active;
static created_assign_fn join_ids_route(created_assign_fn shared, uint32_t caller);
#define RID_JOIN_ALLOCS ((unsigned long long)join_ids_list.allocs)
#else
#define RID_JOIN_ALLOCS 0ULL
#endif
