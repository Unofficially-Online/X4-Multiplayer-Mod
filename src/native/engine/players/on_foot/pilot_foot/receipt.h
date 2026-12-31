/* Pilot foot, part: the bank and the receipt. */

/* ---- The bank and the receipt ---- */

/* Canonicalize X4's walking bank and canonical player's FIRST_PERSON_CONTROLS byte to `active` without
 * calling X4's context callback (preserving client-local CONTEXTS_REQUESTED, SEAT_COUNT, and +0x9063). */
static void pfoot_canonicalize_bank(unsigned char active) {
    unsigned char probe[PFOOT_BANK_SIZE], flag = 0, *universe = NULL, *player = NULL;
    if (!pnat_base) {
        return;
    }
    if (read_local(X4B(pnat_base, PFOOT_BANK), probe, sizeof(probe))) {
        static const struct {
            unsigned at, size;
        } zero[] = {{0x40, 8}, {0x48, 4}, {0x4c, 8}, {0x54, 4}, {0x58, 8}, {0x60, 4},
                    {0x64, 8}, {0x6c, 4}, {0x78, 4}, {0x84, 8}, {0x8c, 4}, {0x90, 1}};
        for (unsigned i = 0; i < sizeof(zero) / sizeof(*zero); i++) {
            memset(X4B(pnat_base, 0x38f4e00u + zero[i].at), 0, zero[i].size);
        }
        double minus = -1.0;
        memcpy(X4B(pnat_base, PFOOT_TAP_TIME), &minus, 8);
        X4B(pnat_base, PFOOT_ACTIVE)[0] = active;
    }
    if (read_local(X4B(pnat_base, 0x3d198f8u), &universe, 8) && universe &&
        read_local(universe + 0x230, &player, 8) && player &&
        read_local(player + PFOOT_PLAYER_FLAG, &flag, 1)) {
        player[PFOOT_PLAYER_FLAG] = active;
    }
}
/* Whether X4's walking update (d7f8d0) writes the bank's byte `i`: what it makes of the held keys, the look values it uses up,
 * the stick's it divides in place (d7ed80), the run flag it takes off when nobody goes forward. The others are the input's
 * alone: the held keys, crouching, the stick's walk, the last forward press. */
static int pfoot_bank_moved(unsigned i) {
    return i < 0x1cu || (i >= 0x20u && i < 0x28u) || (i >= 0x2cu && i < 0x30u) || i == PFOOT_RUNS - PFOOT_BANK;
}
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_player_apart(uint32_t slot); /* perf/sector_owner/compared.rs: one PC alone moves that player */
extern int32_t x4sown_is_far(void); /* perf/sector_owner/travel.rs: the sectors are shared, the whole session */
#else
#define X4SOWN_PLAYER_APART_IS_HERE /* presentation/ui/replay/ui_replay/ui_replay_kept_lua.h asks too */
static int32_t x4sown_player_apart(uint32_t slot) {
    (void)slot;
    return 0;
}
static int32_t test_sown_far; /* a test shares the sectors */
static int32_t x4sown_is_far(void) {
    return test_sown_far;
}
#endif
/* The walking bank's hash without this client's own bytes, then the player's first-person flag. Where one PC alone moves
 * slot 1's player, X4's update runs there alone: then without the bytes it writes. */
static uint64_t pfoot_bank_hash(void) {
    unsigned char bank[PFOOT_BANK_SIZE], flag = 0, *player = NULL, *universe = NULL;
    if (!pnat_base || !read_local(X4B(pnat_base, PFOOT_BANK), bank, sizeof(bank))) {
        return 0;
    }
    memset(bank + (PFOOT_COUNTER - PFOOT_BANK), 0, 4);
    bank[PFOOT_FP_REQUESTED - PFOOT_BANK] = 0; /* this client's own context requests (K1 below) */
    if (x4sown_player_apart(1)) {
        for (unsigned i = 0; i < sizeof(bank); i++) {
            bank[i] = pfoot_bank_moved(i) ? 0 : bank[i];
        }
    }
    /* The two look values: a negative zero is a zero (a menu on slot 1's client passes -0.0). */
    {
        static const unsigned look[2] = {0x38f4e48u - PFOOT_BANK, 0x38f4e54u - PFOOT_BANK};
        for (unsigned i = 0; i < 2; i++) {
            uint32_t bits = 0;
            memcpy(&bits, bank + look[i], 4);
            if (bits == 0x80000000u) {
                memset(bank + look[i], 0, 4);
            }
        }
    }
    uint64_t h = PFOOT_DOMAIN;
    for (unsigned i = 0; i < sizeof(bank); i++) {
        h ^= bank[i];
        h *= 0x100000001b3ULL;
    }
    if (read_local(X4B(pnat_base, 0x3d198f8u), &universe, 8) && universe &&
        read_local(universe + 0x230, &player, 8) && player &&
        read_local(player + PFOOT_PLAYER_FLAG, &flag, 1)) {
        h ^= flag;
        h *= 0x100000001b3ULL;
    }
    return h | 1u;
}
/* The tick's receipt part (after the replay): hashed while slot 1 walks or its context is on. Where one PC alone moves slot 1
 * (`apart`), its ship lands and starts there some steps before it does on the others (perf/sector_owner/moors.rs): in its seat
 * is in its seat then, in a dock or not. */
static void pfoot_frame_of(int apart) {
    const unsigned state = apart && pfoot_state == PFOOT_DOCKED ? PFOOT_SEATED : (unsigned)pfoot_state;
    pfoot_frame_flag = (unsigned char)((state & 3u) | (pfoot_on ? 4u : 0u) | (state == PFOOT_POST ? 8u : 0u));
    pfoot_frame_hash = (pfoot_on || state != PFOOT_SEATED) ? pfoot_bank_hash() : 0;
}
static void pfoot_frame(void) {
    pfoot_frame_of(x4sown_player_apart(1));
}
/* The receipt part: |W<state>.<on>:<bank hash>. */
static int pfoot_frame_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, "|W%u.%u:%016llx",
                     (pfoot_frame_flag & 3u) | ((pfoot_frame_flag >> 1) & 4u), (pfoot_frame_flag >> 2) & 1u,
                     (unsigned long long)pfoot_frame_hash);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
