/* Hit native, part: a shot where one PC works a sector out for all (perf/sector_owner/shots.rs says why).
 * There no other PC has the shot, so nobody could find what a claim names. In that sector's Move X4's own hit on a
 * player's ship stands and nothing is claimed; a claim that was under way when the sector got its owner is answered
 * 'projectile' on every PC, as by those that have no such shot. The shot has its name all the same: when the sector is
 * everybody's again, what was shot while it flew is claimed by it. */

#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_moves_now(void); /* the Move of a sector with an owner runs */
extern int32_t x4sown_object_owned(uintptr_t object);
#else
static int32_t test_hitn_moves_now, test_hitn_object_owned; /* tests */
static int32_t x4sown_moves_now(void) {
    return test_hitn_moves_now;
}
static int32_t x4sown_object_owned(uintptr_t object) {
    (void)object;
    return test_hitn_object_owned;
}
#endif
static uint64_t hitn_place_hits;   /* X4's hits on a player's ship that counted at once, on this PC */
static uint64_t hitn_place_claims; /* claims for a shot this PC has in such a sector: each PC's own number */

static int hitn_place_hit(const unsigned char *result) {
    if (!x4sown_moves_now()) {
        return 0;
    }
    unsigned char *component = *(unsigned char *const volatile *)(result + 0x28);
    hitn_place_hits += *(const volatile float *)(result + 0x20) >= 0.0f && component && hitn_slot_of(component);
    return 1;
}
static int hitn_place_shot(const unsigned char *bullet) {
    const int owned = x4sown_object_owned((uintptr_t)bullet) != 0;
    hitn_place_claims += (unsigned)owned;
    return owned;
}
