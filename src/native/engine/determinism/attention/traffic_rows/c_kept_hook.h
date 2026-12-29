/* The hook is shared by C and Rust builds. */
static unsigned tp_hook_stub_bytes(unsigned char *p) {
    return x4_traffic_hook_bytes(p, &tp_render_state.skip, &tp_render_state.only, X4P(TP_HOOK_CALL),
                                 X4P(TP_HOOK_AFTER));
}
static unsigned tp_start_stub_bytes(unsigned char *p) {
    return x4_traffic_start_bytes(p, &tp_render_state.only, X4P(TP_START_AFTER), X4P(TP_START_SKIP));
}
static unsigned tp_end_stub_bytes(unsigned char *p) {
    return x4_traffic_end_bytes(p, &tp_render_state.only, &tp_render_state.kept, &tp_render_state.own,
                                X4P(TP_END_AFTER));
}
