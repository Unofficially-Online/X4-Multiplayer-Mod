/* Pilot death, part: the X4 code it relies on (its pins), the failure and the event text. */

/* ---- Pins ---- */

#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PSUIT_FILTER_VTABLE 0x2b9f320u /* the eject's ware filter "tagged equipment" (suit_kit.h) */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: suit_state.rs */
static int psuit_filter_ok(void);
static void pvehk_equip(unsigned k, unsigned char *suit); /* a suit's weapon groups and bombs (suit_kit.h) */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (x4_needs.rs PINS) */
static const struct {
    unsigned rva, size;
    const char *sha;
} pdeath_pin_table[] = {
        {0x518210, 1396,
         "521c1f3b8aee2f13c5ca701477cc2c8c7061ed928f17bb9774072cdf28734906"}, /* the hull at zero */
        {0x710a90, 60, "a45746776fb1d406eab65098063421f2423e9c6be634f6320f876859515db7ba"}, /* eject active */
        {0x70efd0, 5055, "00ae115c9190fe969bdaa82d59007880d8281133f9a0e05d2596c4fb728b9bff"}, /* the eject */
        {0x7046e0, 1343,
         "454f24948e328debb1f721c1bfa1ec978d99da02994af76a488c472680845c76"}, /* the player killed */
        {0x5c3660, 1726,
         "72630dcf8622f42576b5979a635ebfde6f52e2653961ea310e942d9975d192f9"}, /* the game over */
        {0x7052f0, 1965,
         "c1344ac923adb1aca9fcf4ef5ed44173145a42631183992a873e131a6d61443c"}, /* the teleport event */
        {0x7154b0, 4538,
         "7f5210c56c082b9baf59be35b6d58c1f4072ee18a3ddcd57ffdd0bea9d77d9ce"}, /* the teleport */
        /* the suit's weapons as the eject installs them (pvehk_equip) */
        {0x4d08a0, 0x23d,
         "73bec8bb05e85b2b1b8b883d2f8be28c9c537b0cd562dc2caa7ab0497b533382"}, /* a ship's weapon of a macro */
        {0x4e54c0, 0x37,
         "2083f135f1e033fe41391afdd048b628ea732a6add082fc7cdc9346b71c6651b"}, /* into its weapon group */
        {0x4e4a70, 0x2d,
         "0ba1635085785d8ec7ed4cf3f1aa4dd81b546856c166d0880d5b630378330125"}, /* the active group */
        {0x59bdb0, 0xbb,
         "e263a08b00707549efe1aba1f6b740af0eadfb7bf15096b5fc36bc0a2dd2702e"}, /* the ship macro's data (its group counts) */
        {0x11ded0, 0x1e,
         "cc74f421cb491db7782bd543d0c3555c2d6fc2a8e739ebd1d1463ac642ccbc71"}, /* the install description's end */
        /* the suit's equipment from its player's own things (psuit_wares, psuit_ammo) */
        {0x7ab730, 0xc1,
         "8bb1a0ad14efe33d17db98791b5ad8e5d425209dd75dd017cb492f589da6f89f"}, /* a character macro's properties */
        {0x55fb00, 0x65,
         "70a76fc945eb7e23271cabdb4f0f6653044a7117b8616e8a0387d19caedee719"}, /* ...its spacesuit macro */
        {0xa2c820, 0x1c5,
         "d3716c7f8a274e10c99b45f8bb851be6fd68d90a9ec979793e86c815f263c260"}, /* a macro's built-in connection macros */
        {0x490430, 0xc1,
         "e0dab5c898d9ace2b75a829394bc06caf41eac9f2b617b4c12045fcfb6dee462"}, /* a component macro's properties */
        {0x8eff70, 0x258,
         "2e7f3cbc01bc9a00ff86c9b0250e74189634e5410c9f119a27987e6951636612"}, /* an inventory's wares through a filter */
        {0x8ee5b0, 0x13,
         "318fefcfbaa7a07dbaecb2d1ab7a0cd1a2ab6dd55a51434fdff3705f0eeee11d"}, /* ...the filter "tagged equipment" */
        {0x8ee1d0, 0xa5,
         "62a650afd093656c3caea9aea805de7eb5e0e97d9e7083b2338062ec2f0e625b"}, /* ...the filter of a tag (cached) */
        {0x81e0d0, 0x19d,
         "36815c9b0e6e94354f50f7c3ef6491e15a0e638a1cca4c8eed57da018b584962"}, /* a launcher's ammunition from a ware map */
        {0x5b2450, 0x1c1,
         "db3f72bd902e04586542892f40cd6b87d50c4d4aafa11ee29492d16d8b4677da"}, /* a component's weapons: the first */
        {0x126410, 0x111,
         "60be61bd30d4256624467d9a376e5f00f148992390212224392d9a2bc8f13edc"}, /* ...the next */
        {0x174f74c, 8,
         "4b4906e2929003be6ee4555ff07aa4fb6311a2323b7355e0650563bb6c3bc7d8"}, /* a ware map's storage freed (SMem) */
        /* the suit's start as the eject gives it (pvehk_launch) */
        {0x4e7e50, 0x10d,
         "e48eca9fe3c28e54c564c75265df0309286401c9030b255023bc766422124006"}, /* the eject's place and push */
        {0x3db8a0, 0x465,
         "6e28847e1ab6eb2e206ec564645b32dee94a0fdd2eefe0884bdedad46da1ad90"}, /* ...its pose (GetTransformRelativeTo) */
        {0x3dc690, 0xa48,
         "325cf23e8c8c6233175773f2acc8c24b8515e0e479cdecab41fe3e9f34e3eaae"}, /* ...or its pose and velocity */
        {0x3dc040, 0x643,
         "d0455a15969addc25f201703da416f281cedc7c2d44fa9737ab1cb20037e7be8"}, /* a component's velocity (the rows) */
        {0x14b7140, 0x160,
         "2f92bf1bda4f4f9e7bfa7bdd22e5f146ef38f9bca8caa7cabfba71a89939e38e"}, /* SMem::Allocate */
        {0xe23440, 0xd1,
         "cf11e81a5bf496f1284f98c9b34a8245df44a27e304640186309244cc0d2dcf0"}, /* U::LinearVelocityController's constructor */
        {0x6cd8b0, 0x27,
         "9317be9e33cdf30695ab01f4dfb062d85b836a872a3019c103cf9279c4ff2a32"}, /* the suit's slot 829 (its
                                          setter 0x745e00 not: the creation trace hooks that entry) */
        /* the eject's later steps (pvehk_exit) */
        {0x6e0160, 420,
         "9b441ecf2bc85e16441f507cb8fed2de86b36a7a7fe3e9132c81ad224f281471"}, /* an object's path */
        {0x6e1ac0, 117,
         "593df90ff1c393c4b455fa4cad8f2fdf27248620afdbaf798eac91ed45e7c4b4"}, /* ...its flight assist */
        {0xea3b70, 111,
         "2a0e2ad42e0f4db66820c7c0e24b39147ebf585295a0987eeca5eda6ad4452fd"}, /* ...a forced reference */
        {0x417160, 388,
         "a1a6c7785213ab0edba3d20c5404478ff008ed8b3946c2f8a4c4d713af1fdcaf"}, /* ...the hatch filter */
        {0x3f6ec0, 388,
         "448e99ed0d8105268365c607067145dad6f8aeb5afa5dc50cb17c59b55630995"}, /* ...its first child */
        {0x53d530, 1361,
         "ad34fed9164b9f6b3ee7382cc739ed754b1c976846829087c960c662cae5fccf"}, /* ...the hatch admits */
        {0x53e2f0, 262,
         "62250a393dcee1e74299c16230dd512b0112fd37a250a439a66ca079bf879bd1"}}; /* ...and opens */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (pins_verify) */
/* Once, at the arming: every function of the table, X4's player-killed slot and the suit's movement
 * setter. */
static int pdeath_pins(void) {
    if (!pdeath_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < sizeof(pdeath_pin_table) / sizeof(*pdeath_pin_table); i++) {
            if (!(ok = hash_ok(X4P(pdeath_pin_table[i].rva), pdeath_pin_table[i].size,
                               pdeath_pin_table[i].sha))) {
                pin_failed_rva = pdeath_pin_table[i].rva;
            }
        }
        if (ok && !(ok = ((void **)(X4P(VPS_PLAYER_VTABLE)))[PDEATH_PLAYER_KILLED_SLOT] ==
                         (void *)(X4P(0x7046e0)))) {
            pin_failed_rva = VPS_PLAYER_VTABLE;
        }
        if (ok && !(ok = ((void **)(X4P(0x2b789b0u)))[829] == (void *)(X4P(0x6cd8b0)))) {
            pin_failed_rva = 0x2b789b0u; /* SpaceSuit: its movement setter */
        }
        if (ok && !(ok = psuit_filter_ok())) {
            pin_failed_rva = PSUIT_FILTER_VTABLE; /* the eject's equipment filter and its test */
        }
        pdeath_pins_checked = ok ? 1 : -1;
    }
    return pdeath_pins_checked == 1;
}
/* The first failure's why stays; the pass stops the session on it (stop 163). */
static int pdeath_fail(const char *why) {
    pdeath_stage = "failed";
    if (!strcmp(pdeath_why, "-")) {
        pdeath_why = why;
    }
    pdeath_failed = 1;
    return 0;
}
/* One event for gate.pilot_death_frame: kind:slot. */
static void pdeath_event(const char *kind, unsigned k) {
    int n = snprintf(pdeath_events + pdeath_event_length, sizeof(pdeath_events) - pdeath_event_length,
                     "%s%s:%u", pdeath_event_length ? "," : "", kind, k);
    if (n > 0 && pdeath_event_length + (size_t)n < sizeof(pdeath_events)) {
        pdeath_event_length += (size_t)n;
    }
}
#endif

/* Pilot death, part: how a slot's ship died, for the chat's death lines (presentation only). */

/* ---- The cause of a death ---- */

/* X4's KillEvent of a ship names the kill method and the killer. Kept per slot: the last kill of its ship, or
 * of the ship it had at its last death or loss (the event may come after the pass that saw the death). Read
 * only; a delivery off the UI thread is counted, not kept (the record: pdeath_cause_t in types.h). */
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static pdeath_cause_t pdeath_causes[PILOT_SLOTS];
static uint64_t pdeath_cause_ships[PILOT_SLOTS];
static volatile LONG64 pdeath_causes_noted, pdeath_causes_elsewhere;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (cause_note) */
static void pdeath_cause_note(void *self, void *source, unsigned method, void *killer) {
    uint64_t id = 0, by = 0;
    if (!pdeath_armed || !self || self != source || !read_local((unsigned char *)self + 8, &id, 8) || !id) {
        return;
    }
    for (unsigned k = 1; k <= pilot_slot_count && k <= PILOT_SLOTS; k++) {
        if (pilot_slots[k - 1].runtime != id && pdeath_cause_ships[k - 1] != id) {
            continue;
        }
        if (GetCurrentThreadId() != ui_thread) {
            InterlockedIncrement64(&pdeath_causes_elsewhere);
            return;
        }
        if (!killer || !read_local((unsigned char *)killer + 8, &by, 8)) {
            by = 0;
        }
        pdeath_cause_t *c = &pdeath_causes[k - 1];
        if (method == PDEATH_KILL_REMOVED && c->count && c->ship == id && c->method != PDEATH_KILL_REMOVED) {
            return;
        }
        c->tick = stats.issued;
        c->ship = id;
        c->killer = by;
        c->method = method;
        ++c->count;
        InterlockedIncrement64(&pdeath_causes_noted);
        return;
    }
}
/* The slot's last kill (nonzero count) and the ship it had at its last death or loss. */
static int pdeath_cause_of(unsigned k, pdeath_cause_t *out, uint64_t *dead_ship) {
    if (!pdeath_armed || k < 1 || k > pilot_slot_count || k > PILOT_SLOTS || !pdeath_causes[k - 1].count) {
        return 0;
    }
    *out = pdeath_causes[k - 1];
    *dead_ship = pdeath_cause_ships[k - 1];
    return 1;
}
#endif
