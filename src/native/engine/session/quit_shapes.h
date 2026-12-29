/* An X4 that shuts down takes no more collision files: Rust's (rust/engine/session/quit_shapes.rs), also while the gate
 * ships as C. Called at a session's start and at the start menu, when X4's own bytes were put back there. This copy of
 * the library stays loaded for the two functions it leaves in X4's tables. */
#pragma once
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
void x4perf_quit_shapes(void);
#else
static inline void x4perf_quit_shapes(void) {
}
#endif
static void quit_shapes_stand(void) {
    if (wire_clients > 1 && gate_pin_module()) {
        x4perf_quit_shapes();
    }
}
