/* UI missions, part: X4's mission and conversation managers, read only. */

/* ---- X4's mission and conversation managers, read only ---- */

/* The manager a global at rva points to, NULL when unreadable. */
static unsigned char *uimis_manager(unsigned rva) {
    unsigned char *m = NULL;
    return read_local(X4B(pnat_base, rva), &m, 8) ? m : NULL;
}
/* The number of entries of a vector at m + at, -1 when unreadable or not a whole number of entries. */
static long uimis_count(unsigned char *m, unsigned at, unsigned size) {
    uintptr_t b[2] = {0, 0};
    if (!m || !read_local(m + at, b, 16) || b[1] < b[0] || (b[1] - b[0]) % size) {
        return -1;
    }
    return (long)((b[1] - b[0]) / size);
}
/* The conversation manager's state and whether it holds a conversation; 0 when unreadable. */
static int uimis_conv_state(int *state, int *current) {
    unsigned char *m = uimis_manager(UIMIS_CONVERSATION_MANAGER);
    uintptr_t c = 0;
    *state = -1;
    *current = 0;
    if (!m || !read_local(m + UIMIS_CONV_STATE, state, 4) || !read_local(m + UIMIS_CONV_CURRENT, &c, 8)) {
        return 0;
    }
    *current = c != 0;
    return 1;
}
/* Every non-zero offer ID directly in X4's mission manager vector (UIMIS_MISSION_MANAGER + UIMIS_OFFERS),
 * unfiltered by player/scope/discovery (used by continue tick-2 M.offers() before P_2..N exist).
 * Returns the count written (0..min(n, cap)), or -1 when the manager or vector is unreadable/invalid. */
static int uimis_raw_offers(uint64_t *out, unsigned cap) {
    unsigned char *m = uimis_manager(UIMIS_MISSION_MANAGER);
    uintptr_t b[2] = {0, 0};
    if (!m || !read_local(m + UIMIS_OFFERS, b, 16) || b[1] < b[0] || (b[1] - b[0]) % UIMIS_OFFER_SIZE) {
        return -1;
    }
    const size_t n = (b[1] - b[0]) / UIMIS_OFFER_SIZE;
    if (!n) {
        return 0;
    }
    if (!b[0] || n > UIMIS_RAW_OFFERS_MAX) {
        return -1;
    }
    unsigned got = 0;
    for (size_t i = 0; i < n; i++) {
        uint64_t id = 0;
        if (!read_local((const unsigned char *)b[0] + i * UIMIS_OFFER_SIZE, &id, 8)) {
            return -1;
        }
        if (id && out && got < cap) {
            out[got++] = id;
        }
    }
    return (int)got;
}
