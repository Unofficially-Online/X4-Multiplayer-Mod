/* UI faction, part: pins, the player settings' declarations and the state. */

/* ---- Pins ---- */

/* What the managers' layout, the creates' counters and owners and the entity's settings rely on (build 9.00). */
static const uifac_pin uifac_pin_table[] = {
        {0x371280u, 0xef,
         "c3be85141dfcc583226d9a7f2d899be4ef7a3296f26c8f8366f8fd9d82bcef50"}, /* blacklist/fight rule lister: +0x30 +0x38 +0x28 [rule] */
        {0x807670u, 0xe9,
         "f555920bd25d3ff5583524e70b38a56e354ac104d187911f9278e8c19858fa2e"}, /* trade rule lister */
        {0x371370u, 0x180,
         "e41961553b67efcf39be3ce09f4e3e90815aa7ca01522e2a487b9265f8cabfe3"}, /* blacklist create: inc [manager], insert */
        {0x370650u, 0x40,
         "678fa7d3394ea24351514f954704da92bd3513bb58797e81cff0ceee1ffc24f4"}, /* blacklist ctor: +0 owner */
        {0x179279u, 0x3d,
         "0112b3a0455b647f9c13c17079bf394ae85184db0570f2bae78b7d511dd79e6f"}, /* CreateFightRule: inc [manager], +0 g_PlayerFaction */
        {0x807760u, 0x17a,
         "6e48da6d49d2a250488eb46a15b7461e9a7271a68e66c4fa0f1149ebba93cc97"}, /* trade rule create: inc [manager], +0 owner */
        {0x1f0e70u, 0x2d,
         "b2cd532721ef3290ab8e471e5ad32bf68694f39976a7fe6b062843edd7cd4273"}, /* SetPlayerShipsWaitForPlayer: +0x8a6b4 */
        {0x1b9980u, 0x2d,
         "b850380e6b515d8290b448be2cc37683f34f2db1f2172d4a851f700e4ab39230"}, /* SetPlayerTaxiWaitsForPlayer: +0x8a6b5 */
        {0x1dcf40u, 0x2c,
         "5b10946d5bb1cbebf98cd166aaa30e2d054f11130bfb517aff3d3888bb5cc56e"}, /* SetPlayerGlobalLoadoutLevel: +0x8a6a8 */
        {0x1b99b0u, 0x2d,
         "4b29fe0d380c7717b3553f6b53b3a7713d241b7f41101fd1ec49ce0ee15bfa21"}, /* SetPlayerTradeLoopCargoReservationSetting: +0x8a720 */
        {0x1b8830u, 189, "cb660b25c80c096576a50048655aae8d6d64d94be6841e1e41246ef34c7e836e"},
        {0x156620u, 175, "cd61c3097831f638d3f21a18fb2fe1ee54cc25017535b126e589094bf9daadff"},
};
static const uifac_pin *uifac_pin_tab = uifac_pin_table; /* tests: none */

/* ---- Player settings per slot: declared here, included after this module (ui_replay.h) ---- */

/* presentation/ui/menus/player_settings.h (native_gate_player_settings_per_slot). */
#ifndef X4MP_RUST_PLAYER_SETTINGS
static int pss_armed;
static const char *pss_why;
#else /* the Rust state as presentation/ui/menus/player_settings/rust.h declares it, needed before it */
int *x4pss_state_pss_armed(void);
#define pss_armed (*x4pss_state_pss_armed())
const char **x4pss_state_pss_why(void);
#define pss_why (*x4pss_state_pss_why())
#endif
static int pss_slot_ready(unsigned slot);
static int pss_apply_enter(unsigned slot);
static int pss_apply_leave(int commit);
static int pss_view_enter(unsigned slot);
static int pss_view_leave(void);
static int pss_pass(uint64_t tick);
static int pss_frame_text(char *out, size_t capacity);
static int pss_entity_own(unsigned char flags[3], uint32_t *loadout);

/* ---- State ---- */

/* Arming (UI thread at arm): the pins, where each claimed function is, the claims by guard entry. */
static unsigned uifac_pin_count = UIFAC_PIN_COUNT;
static struct {
    void *(*entry)(unsigned claim);
} uifac_fn; /* where a claimed function is (tests: stand-ins) */
static int uifac_armed, uifac_pins_checked;
static const char *uifac_why = "-", *uifac_arm_why = "-";
static const uifac_claim *uifac_claim_at[UIGUARD_MAX];
static unsigned short uifac_guard_of[UIFAC_CLAIMS];
/* Capture (UI thread, local phase): the record and token sequences. */
static unsigned char uifac_seq;
static uint32_t uifac_token_seq;
/* The pad this PC's player holds (its runtime ID, 0 none), and the step from which X4's page is heard about it again. */
static uint64_t uifac_pad, uifac_pad_again;
/* Counters of the status row (interlocked); the hash of every record run or skipped (the probe's frame). */
static volatile LONG64 uifac_captured, uifac_refused, uifac_records_out, uifac_parts_out, uifac_dropped,
        uifac_records_in, uifac_parts_in, uifac_torn, uifac_ran, uifac_skipped, uifac_scopes,
        uifac_scope_same, uifac_tokens_mapped, uifac_tokens_unknown;
static uint64_t uifac_hash;
static uifac_refusal uifac_ring[UIFAC_RING];
static unsigned uifac_ring_head, uifac_ring_tail;
/* A refusal of a capture: counted, and a row while the ring has room. */
static void uifac_note(const char *what, const char *why) {
    InterlockedIncrement64(&uifac_refused);
    if (uifac_ring_head - uifac_ring_tail >= UIFAC_RING) {
        return;
    }
    uifac_refusal *r = &uifac_ring[uifac_ring_head % UIFAC_RING];
    r->tick = stats.issued;
    r->what = what;
    r->why = why;
    ++uifac_ring_head;
}
