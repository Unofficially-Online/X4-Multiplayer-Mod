/* The word with the running build's distance to the same function in the call (bytes 3 to 6). */
static inline uint64_t uirh_word(uint64_t word) {
    const uint32_t d900 = (uint32_t)(word >> 24);
    const uint32_t d = (uint32_t)X4D(UIRH_JUMP + 7u + d900, UIRH_JUMP + 7u);
    return word ^ (uint64_t)(d900 ^ d) << 24;
}
/* A test can request one UI reload by tick, 0: in the common wait. Read when arming the hold; kept with one
 * added, 0: none. */
static uint64_t uirh_test_tick;
static void crash_note_write(const char *text,
                             int length);   /* diagnostics/crash_note.h, included after this file */
static void uirh_test_read(void) {
    char text[24];
    const DWORD n = GetEnvironmentVariableA("X4LS_TEST_UI_RELOAD_TICK", text, sizeof(text));
    uirh_test_tick = 0;
    if (!n || n >= sizeof(text)) {
        return;
    }
    char *end = NULL;
    const unsigned long long tick = strtoull(text, &end, 10);
    if (end != text && !*end) {
        uirh_test_tick = tick + 1u;
    }
}
static void uirh_test_pass(uint64_t tick, const volatile unsigned char *flag) {
    if (tick + 1u != uirh_test_tick || !flag) {
        return;
    }
    *(volatile unsigned char *)flag = 1;
    char line[96];
    const int n = snprintf(line, sizeof(line), "[X4LAN] NATIVE_GATE UI_RELOAD_TEST set tick=%llu\r\n",
                           (unsigned long long)tick);
    if (n > 0 && (size_t)n < sizeof(line)) {
        crash_note_write(line, n);
    }
}
