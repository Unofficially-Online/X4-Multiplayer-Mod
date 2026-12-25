#include "x4/ui/nav_view.h" /* the blocks; the C module includes it too, the Rust one exports the same calls */
/* Check both states and reject a foreign block, even if the flag itself is valid. */
static void test_noct_view_ask_flag(unsigned char *call, unsigned flag, unsigned other) {
    call[other] ^= 1;
    assert(noct_view_ask_state() < 0);
    call[other] ^= 1;
    call[flag] = 2;
    assert(noct_view_ask_state() < 0);
    /* One of the two is ours already: nothing may be half done, whichever comes first. */
    call[flag] = 0;
    assert(noct_view_ask_state() < 0 && !noct_view_ask_patch(1) && !call[flag]);
    call[flag] = 1;
    assert(noct_view_ask_state() == 0);
}
static void test_noct_view_ask(void) {
    unsigned char *const route = X4P(NOCT_VIEW_ASK), *const line = X4P(NOCT_DOCK_LINE_ASK);
    assert(noct_view_ask_state() == 0 && !memcmp(route, noct_view_ask_block, sizeof(noct_view_ask_block)));
    assert(!memcmp(line, noct_dock_line_ask_block, sizeof(noct_dock_line_ask_block)));
    assert(noct_view_ask_patch(1) && noct_view_ask_state() == 1 && !route[2] && !line[9]);
    assert(!noct_view_ask_patch(1) && noct_view_ask_state() == 1);
    assert(noct_view_ask_patch(0) && noct_view_ask_state() == 0 && route[2] == 1 && line[9] == 1);
    test_noct_view_ask_flag(route, 2, 14);
    test_noct_view_ask_flag(line, 9, 20);
}
