/* UI build, part: the state; a refusal, and the open batch emptied. */

/* ---- State ---- */

/* Arming: the UI thread at arming. uibuild_faction_id is slot k's faction ID, the identity plan's:
 * ReserveBuildPlot names its faction by ID. */
static int uibuild_armed, uibuild_factions;
static const char *uibuild_arm_why = "-";
static unsigned short uibuild_guard_of[UIBUILD_CLAIMS]; /* the guard table's index of each claim */
static const uibuild_claim *uibuild_claim_at[UIGUARD_MAX];
static char uibuild_faction_id[PILOT_SLOTS][UIBUILD_FACTION_ID_BYTES];
/* X4's functions (types.h uibuild_fns). */
static uibuild_fns uibuild_fn;
/* Refusals: the capture writes the ring on the UI thread, the Lua surface drains it. */
static uibuild_refusal uibuild_ring[UIBUILD_RING];
static unsigned uibuild_ring_head, uibuild_ring_tail;
/* Counters of the status row: interlocked. The plan commit's counts (ui_construct.h) live here too: captured
 * and refused at the capture; ran, X4 kept a task, skipped at the apply. */
static volatile LONG64 uibuild_captured, uibuild_refused, uibuild_batches_out, uibuild_parts_out,
        uibuild_dropped, uibuild_parts_in, uibuild_torn, uibuild_batches_in, uibuild_records_ran,
        uibuild_records_skipped, uibuild_lua_records, uibuild_checks;
static volatile LONG64 uicons_captured, uicons_refused, uicons_ran, uicons_valid, uicons_skipped,
        uicons_cid_rewound, uicons_cid_rewinds;
static const char *uicons_last_why = "-";
static volatile LONG64 uibuild_own_scopes;
/* The open batch of this client's slot, the record being written and the predicted tokens: the UI thread at
 * the capture, the probe's frame at the flush. */
/* A hook's writer points into static storage so a long plan never grows its stack frame. */
static struct {
    unsigned record_string_at[UIBUILD_STRINGS_CAP];
    int enabled;
    uint64_t part_tick;
    volatile LONG64 dropped;
    volatile LONG64 pairs; /* ship orders that began the next batch so that their payment stands behind them */
    unsigned sent_parts, sent_seq, sent_new, sent_bytes;
    /* Local quote, never sent. The yard occupies the payment's position, then one ID per sale.
     * A matched hull is cleared. A cleared yard invalidates the entire selection. */
    unsigned sale_records;
    uint64_t sale_ids[UIBUILD_RECORDS_CAP];
} uibuild_stream;
static unsigned uibuild_batch_limit(void) {
    return uibuild_stream.enabled ? UIBUILD_BATCH_CAP : UIBUILD_BATCH_MAX;
}
static unsigned uibuild_record_head(void) {
    return uibuild_stream.enabled ? UIBUILD_LONG_RECORD_HEAD : UIBUILD_RECORD_HEAD;
}
static unsigned uibuild_records_limit(void) {
    return uibuild_stream.enabled ? UIBUILD_RECORDS_CAP : UIBUILD_RECORDS_MAX;
}
static unsigned uibuild_strings_limit(void) {
    return uibuild_stream.enabled ? UIBUILD_STRINGS_CAP : UIBUILD_STRINGS_MAX;
}
static unsigned char uibuild_open[UIBUILD_BATCH_CAP];
static unsigned uibuild_open_length, uibuild_open_records, uibuild_open_strings;
static unsigned char uibuild_open_claim[UIBUILD_RECORDS_CAP]; /* 1 + claim index, 0 a Lua record */
static unsigned uibuild_open_string_at[UIBUILD_STRINGS_CAP]; /* each literal's place in the pool */
static char uibuild_open_pool[UIBUILD_BATCH_CAP];
static unsigned uibuild_open_pool_length;
static unsigned char uibuild_seq; /* the open batch's sequence */
static int uibuild_flushing;
static unsigned char uibuild_record_buffer[UIBUILD_BATCH_CAP];
static char uibuild_record_pool[UIBUILD_BATCH_CAP];
static uint64_t uibuild_tokens[UIBUILD_RECORDS_CAP];
/* Test seams: slot k's own scope in place of mission_owners.h's. */
static int (*uibuild_own_enter)(unsigned k), (*uibuild_own_leave)(unsigned k);
/* Received batches per slot and the frame's receipt: the frame thread at the apply. */
static uibuild_rx uibuild_rx_slot[PILOT_SLOTS];
static uint64_t uibuild_frame_tick, uibuild_frame_hash;
static unsigned uibuild_frame_batches;
static __attribute__((aligned(16))) unsigned char uibuild_arena[UIBUILD_ARENA_BYTES];
static unsigned uibuild_arena_used;
/* ui_construct.h's switches, defined here because this family's rows read them first: the construction ID
 * counter is kept canonical; its pins held and its functions are bound. */
static int uicons_cid_on;
static int uicons_ready;

/* ---- Refusals and the open batch ---- */

/* A refusal: counted, and into the ring when it has room. */
static void uibuild_note(const char *what, const char *why) {
    InterlockedIncrement64(&uibuild_refused);
    if (!strcmp(what, UIBUILD_PLAN_CLAIM)) {
        InterlockedIncrement64(&uicons_refused);
        uicons_last_why = why;
    }
    if (uibuild_ring_head - uibuild_ring_tail >= UIBUILD_RING) {
        return;
    }
    uibuild_refusal *r = &uibuild_ring[uibuild_ring_head % UIBUILD_RING];
    r->tick = stats.issued;
    r->what = what;
    r->why = why;
    ++uibuild_ring_head;
}
/* The open batch emptied. */
static void uibuild_reset_open(void) {
    uibuild_stream.sale_records = 0;
    uibuild_open_length = uibuild_open_records = uibuild_open_strings = uibuild_open_pool_length = 0;
    memset(uibuild_open_claim, 0, sizeof(uibuild_open_claim));
}
