/* A stand-in for X4's table of names: "" is its "no name", then the names shield_1 .. shield_7. */
static void test_names_put(int there) {
    static uint64_t entries[8][4], table[16];
    const uint64_t at = there ? (uint64_t)(uintptr_t)table : 0;
    for (unsigned i = 0; i < 8; i++) {
        entries[i][2] = (uint64_t)snprintf((char *)entries[i], 16, i ? "shield_%u" : "", i);
        entries[i][3] = 15;
    }
    table[8] = (uint64_t)(uintptr_t)entries;
    table[9] = (uint64_t)(uintptr_t)(entries + 8);
    memcpy(X4P(SLOTW_STRINGS), &at, 8);
    memset(X4P(SLOTW_NO_NAME), 0, 4);
}
/* X4's own table back in its place, as it was at the first call. */
static void test_names_keep(int back) {
    static uint64_t strings;
    static uint32_t none;
    if (!back) {
        memcpy(&strings, X4P(SLOTW_STRINGS), 8);
        memcpy(&none, X4P(SLOTW_NO_NAME), 4);
        return;
    }
    memcpy(X4P(SLOTW_STRINGS), &strings, 8);
    memcpy(X4P(SLOTW_NO_NAME), &none, 4);
}
