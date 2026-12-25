#ifndef X4_UI_NAV_VIEW_H
#define X4_UI_NAV_VIEW_H
/* Two display paths look an octree up on one PC alone: the processing module's route to a docked player's
 * station (NOCT_VIEW_ASK), and the approach line a docking bay draws for this PC's own player once the bay is
 * theirs (NOCT_DOCK_LINE_ASK). Their lookup can read an existing octree. Only a simulation request may start a
 * missing one in deadline or agreed mode: an ask of one PC's display takes a place in the list every PC shares.
 * Match the whole argument and call block before changing the one-byte ask flag. */
#define NOCT_VIEW_ASK 0x5797abu
static const unsigned char noct_view_ask_block[19] = {0x41, 0xb0, 0x01, 0x48, 0x8d, 0x95, 0x60,
                                                      0x03, 0x00, 0x00, 0x48, 0x8b, 0xcb, 0xff,
                                                      0x90, 0xd8, 0x1b, 0x00, 0x00};
#define NOCT_DOCK_LINE_ASK 0x53b82eu
static const unsigned char noct_dock_line_ask_block[23] = {
    0x4c, 0x8b, 0x89, 0xd8, 0x1b, 0x00, 0x00, 0x41, 0xb0, 0x01, 0x48, 0x8d,
    0x95, 0xb0, 0x00, 0x00, 0x00, 0x48, 0x8b, 0xc8, 0x41, 0xff, 0xd1};
#ifndef X4MP_RUST_NAV_OCTREE /* Rust: nav_octree's sites_update.rs (the facts nav_view.view_ask_call and dock_line_ask_call) */
/* 0 native (asks), 1 ours (does not ask), -1 anything else. `flag` is the ask flag's byte in the block. */
static int noct_view_call_state(unsigned rva, const unsigned char *block, unsigned size, unsigned flag) {
    unsigned char now[32];
    if (!image || size > sizeof(now) || !read_local(X4P(rva), now, size) || memcmp(now, block, flag) ||
        memcmp(now + flag + 1, block + flag + 1, size - flag - 1)) {
        return -1;
    }
    return now[flag] == 0x01 ? 0 : now[flag] == 0x00 ? 1 : -1;
}
/* The state both share; -1 when one is foreign or they differ. */
static int noct_view_ask_state(void) {
    const int route = noct_view_call_state(NOCT_VIEW_ASK, noct_view_ask_block, sizeof(noct_view_ask_block), 2);
    const int line = noct_view_call_state(NOCT_DOCK_LINE_ASK, noct_dock_line_ask_block,
                                          sizeof(noct_dock_line_ask_block), 9);
    return route == line ? route : -1;
}
static int noct_view_ask_patch(int on) {
    static const unsigned char ask[1] = {0x01}, none[1] = {0x00};
    const unsigned char *const from = on ? ask : none, *const to = on ? none : ask;
    if (!view_cas_bytes(NOCT_VIEW_ASK + 2, from, to, 1)) {
        return 0;
    }
    if (!view_cas_bytes(NOCT_DOCK_LINE_ASK + 9, from, to, 1)) {
        (void)view_cas_bytes(NOCT_VIEW_ASK + 2, to, from, 1);
        return 0;
    }
    return 1;
}
#endif
#endif
