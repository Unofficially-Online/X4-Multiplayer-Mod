#ifndef OWN_SNAP_AWAKE_OF_H
#define OWN_SNAP_AWAKE_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Whether X4 has a ship awake ----
 * X4 flies a ship near a player in full and one far from all of them in a simple way. Whether it does is a byte the ship keeps by
 * itself, and nothing told it. Only where that byte changes X4 wakes the ship or lets it sleep: its autopilot is told so and
 * ordered a model of X4's choice, and a ship that wakes looks for a free place (0x3d5660, 0x7d5270, 0x6d2520).
 * A ship is told some steps before it crosses. How near a player is, whether its autopilot is awake and its model were taken in
 * as told then, the byte was not. MEASURED in sa-on-10 (kit 0510): bb439 crossed at step 3,063, told asleep. At its owner a player
 * had come nearer in between, 6 to 7 at step 3,056, so there the byte said awake already: as the ship came into its new zone
 * nothing changed, and it kept the sleeping autopilot and the simple model of the telling. On the other PC it said asleep, the
 * ship woke there and got the model of its highway. 18 steps later the PCs were apart. Of 446 crossings it was the only one
 * with a player near on one PC alone before it and on both behind it.
 * So before anything else of it is taken in X4 brings the ship to the nearness it was told with, where it is awake here and was
 * told asleep, or the other way round. What it moves, orders and makes with that is written over by what was told
 * (steers_of.h carries the orders out). Behind that the ship's coming into its new zone is the same change on every PC.
 * The autopilot's word says what the byte was (0xea4e90 begins it, 0x6d2520 alone changes it). The thread's random word is as
 * before afterwards; the scripts hear of nearness from a ship's owner alone (perf/sector_owner/events.rs).
 * A ship a player is in is never let sleep.
 * Not covered: a ship without an autopilot; a sector's last turn, where every PC works out how near its players are in the next
 * step, and a ship that is awake here and slept at the owner is changed on some PCs alone.
 * Included by own_snap.h. */

/* The random word of X4's this thread draws from; NULL: it has none. */
static uint64_t *own_snap_thread_word(void) {
    void **const tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}

/* A player is so near to `object` now, and X4 does what goes with it. */
static void own_snap_awake_x4(unsigned char *object, uint32_t level) {
    const x4_function *const f = &x4_fn_component_set_attention;
    uint64_t *const word = own_snap_thread_word();
    if (!word || !hash_ok(X4P(f->rva), f->size, f->sha900)) {
        return;
    }
    const uint64_t before = *word;
    join_set_attention(object, level);
    *word = before;
}
/* As a test replaces it. */
static void (*own_snap_awake_set)(unsigned char *, uint32_t) = own_snap_awake_x4;
/* Since the start: ships woken, or let sleep, as they were told. */
static uint64_t own_snap_awake_puts;

/* The byte of `object` as it is now. */
static int own_snap_awake_here(unsigned char *object) {
    uint32_t level = 0;
    return join_read(object + JOIN_ATTENTION, &level, 4) && join_attn_flag(object, level, 0);
}

/* Before the records `t` of a ship that crosses, or is put once more, go in, and before its wheel and its model are made. */
static void own_snap_awake_put(const join_tables *t) {
    uint64_t asked = 0, put = 0, apart = 0, sum = 0;
    for (uint32_t i = 0; own_snap_zones_on && i < t->nnav; i++) {
        const uint64_t key = t->nav[i].portable, runtime = own_snap_runtime(key);
        const int told = t->nav[i].params_on != 0;
        const uint32_t level = join_gravp_live_attention(t, key);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        if (level == UINT32_MAX || !object || !own_snap_drive_class(object, OWN_SNAP_SHIP_CLASS)) {
            continue;
        }
        const uint64_t says[3] = {key, level, (uint64_t)told};
        asked++;
        sum += own_snap_bytes(says, sizeof(says), 1u);
        if (own_snap_awake_here(object) == told || (!told && own_snap_is_players(object))) {
            continue;
        }
        own_snap_awake_set(object, level);
        own_snap_awake_puts++;
        put++;
        apart += own_snap_awake_here(object) != told;
    }
    x4sown_awake_put(asked, put, apart, sum);
}
#endif
#endif
