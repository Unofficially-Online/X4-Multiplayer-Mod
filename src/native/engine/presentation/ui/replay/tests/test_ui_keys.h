/* presentation/ui/replay/ui_keys.h: the chat key's state only in the foreground window, its bits as GetAsyncKeyState gives them. */
static SHORT test_ui_key_value;
static int test_ui_key_asked;
static int test_ui_focus_resets;
static void test_ui_focus_reset(void) {
    ++test_ui_focus_resets;
}
static SHORT WINAPI test_ui_key_fn(int vk) {
    test_ui_key_asked = vk;
    return test_ui_key_value;
}
static void test_ui_keys(void) {
    ui_key_override = test_ui_key_fn;
    ui_key_foreground_override = 1;
    test_ui_key_value = (SHORT)0x8000;
    assert(ui_key_state(0xbf) == 0x8000 && test_ui_key_asked == 0xbf);
    test_ui_key_value = 1;
    assert(ui_key_state(0xbf) == 1);
    test_ui_key_value = (SHORT)0x8001;
    assert(ui_key_state(0x11) == 0x8001 && test_ui_key_asked == 0x11);
    test_ui_key_asked = 0;
    ui_key_foreground_override = -1;
    test_ui_key_value = (SHORT)0x8000;
    assert(ui_key_state(0xbf) == 0 &&
           test_ui_key_asked == 0); /* another window has the focus: not even asked */
    assert(ui_key_state(0) == -1 && ui_key_state(255) == -1);
#ifndef X4MP_RUST_UI_KEYS /* the Rust half's own test: x4/src/os.rs */
    /* Whose a window of a class is. */
    assert(front_class(L"X4", 2) == FRONT_OTHER_X4 && front_class(L"X4OnlineProgress", 15) == FRONT_LAUNCHER);
    assert(front_class(L"X4On", 4) == FRONT_OTHER && front_class(L"X", 1) == FRONT_OTHER &&
           front_class(L"#32769", 6) == FRONT_OTHER && front_class(L"", 0) == FRONT_OTHER);
#endif
    /* X4's cursor mode set again once the window is back in front (not at the first poll, not while it stays) */
    {
        const LONG64 was = ui_focus_refreshes;
        ui_focus_reset_test = test_ui_focus_reset;
        test_ui_focus_resets = 0;
        ui_focus_was = -1;
        ui_focus_note(1);
        assert(!test_ui_focus_resets);
        ui_focus_note(1);
        assert(!test_ui_focus_resets);
        ui_focus_note(0);
        ui_focus_note(0);
        assert(!test_ui_focus_resets);
        ui_focus_note(1);
        assert(test_ui_focus_resets == 1 && ui_focus_refreshes == was + 1);
        ui_focus_note(1);
        assert(test_ui_focus_resets == 1);
        ui_focus_note(0);
        ui_focus_note(1);
        assert(test_ui_focus_resets == 2);
        ui_focus_reset_test = NULL;
        ui_focus_was = -1;
    }
    ui_key_override = NULL;
    ui_key_foreground_override = 0;
    puts("ui keys: foreground only, GetAsyncKeyState bits, range, cursor mode again at the front PASS");
}
