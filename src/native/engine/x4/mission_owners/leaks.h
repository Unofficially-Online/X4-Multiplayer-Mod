/* Mission owners, part: the mission behind a signal leak is the first player's who opened it.
 * SIMULATION-AFFECTING: X4's scan runs for every player object on every PC; the offers are the session's. */

static volatile LONG64 mpp_leaks, mpp_leak_claims, mpp_leak_none;
/* X4's one step that tells an offer that its leak was opened, by its own name. */
static int mpp_leak_step(const unsigned char *made) {
    uintptr_t def = 0;
    char name[CUE_PATH_NAME_MAX];
    uint64_t size = 0;
    if (!sample_read(made + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)made;
    }
    const int n = cue_string_with(read_local, def + CUE_PATH_NAME, name, sizeof(name), &size);
    return n > 0 && (size_t)n == strlen(MPP_LEAK_STEP) && !memcmp(name, MPP_LEAK_STEP, (size_t)n);
}
/* The manager's list of offers, *n entries; NULL when unreadable or malformed. */
static const unsigned char *mpp_offers_of(size_t *n) {
    const unsigned char *const m = uimis_manager(UIMIS_MISSION_MANAGER);
    const unsigned char *begin = NULL, *end = NULL;
    if (!m || !sample_read(m + UIMIS_OFFERS, &begin, 8) || !sample_read(m + UIMIS_OFFERS + 8, &end, 8) ||
        !begin || end < begin) {
        return NULL;
    }
    *n = (size_t)(end - begin) / UIMIS_OFFER_SIZE;
    return *n <= MPP_OFFERS_MAX ? begin : NULL;
}
/* The offer this step stands under: the nearest cue from it upwards that the manager lists, 0 none. */
static uint64_t mpp_offer_above(const unsigned char *step) {
    size_t n = 0;
    const unsigned char *const offers = mpp_offers_of(&n);
    for (unsigned up = 0; offers && step && up < MPP_DEPTH; up++) {
        uintptr_t vt = 0;
        uint64_t id = 0;
        if (!sample_read(step, &vt, 8) || vt != (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT)) ||
            !sample_read(step + MPP_CUE_ID, &id, 8)) {
            return 0;
        }
        for (size_t i = 0; id && i < n; i++) {
            uint64_t listed = 0;
            if (sample_read(offers + i * UIMIS_OFFER_SIZE, &listed, 8) && listed == id) {
                return id;
            }
        }
        if (!sample_read(step + MPP_CUE_PARENT, &step, 8)) {
            return 0;
        }
    }
    return 0;
}
/* An instance was made: of the leak's step, its offer is for good the player's whose scan runs now; an offer
 * somebody has stays theirs. */
static void mpp_leak_opened(const unsigned char *made) {
    if (!mpp_leak_step(made)) {
        return;
    }
    const unsigned k = pvehk_scanner;
    InterlockedIncrement64(&mpp_leaks);
    if (mpp_slot_of(made)) {
        return;
    }
    const uint64_t offer = k >= 1 && k <= PILOT_SLOTS ? mpp_offer_above(made) : 0;
    InterlockedIncrement64(offer && mpp_claim_id(k, offer) ? &mpp_leak_claims : &mpp_leak_none);
}
/* ` leaks=<opened, a mission behind it>/<given to who opened it>/<nobody's and left so: 0>`: alike on every
 * PC. */
static void mpp_status_leaks(status_row *row) {
    status_key(row, "leaks");
    status_append_i64(row, mpp_leaks);
    status_append_text(row, "/");
    status_append_i64(row, mpp_leak_claims);
    status_append_text(row, "/");
    status_append_i64(row, mpp_leak_none);
}
