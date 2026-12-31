/* ---- State ---- */

static event_order_run event_order_runs[EVENT_ORDER_CAPACITY];
static event_order_entry event_order_entries[EVENT_ORDER_CAPACITY];
static event_order_mark event_order_marks[EVENT_ORDER_CAPACITY];
/* Install (UI thread at arm, main thread at the stop); then the pass's next slot and its marked end. */
static volatile LONG event_order_armed;
static int event_order_installed, event_order_restored;
static uint64_t event_order_original_word, event_order_patched_word, event_order_next, event_order_marked;
/* Counters of the status row (the delivering thread; failures Interlocked). */
static uint64_t event_order_calls, event_order_passes, event_order_boot_passes, event_order_total,
        event_order_run_total;
static uint64_t event_order_local, event_order_ties, event_order_local_ties, event_order_collisions,
        event_order_moved, event_order_created;
static uint64_t event_order_saturated, event_order_hash = 0xcbf29ce484222325ULL, event_order_view_runs,
                                       event_order_view_entries;
static unsigned event_order_last_count, event_order_last_runs;
static volatile LONG64 event_order_failures;
static const char *event_order_stage = "idle";
/* Census rows (native_gate_event_rows): one per collected batch entry, written when its pass is ordered.
 * The delivering thread writes them; the cursor publishes them. */
static event_order_row_t event_order_ring[EVENT_ORDER_ROWS];
static volatile LONG64 event_order_row_cursor;
static volatile LONG event_order_rows_armed;
static unsigned event_order_rows_ticks;
/* Rows for from <= issued <= from + ticks (0: 1..ticks); a hot joiner's window starts at its join tick. */
static uint64_t event_order_rows_from;
static uint64_t event_order_row_faults;
/* 1 (X4MP_EVENT_TIMES=0): all due events of a source stand where its first one does. 0, the default: each at its
 * own time. Runs begun because the time changed: each PC's own number, its own player's events are in it. */
static unsigned event_order_by_source;
static uint64_t event_order_split;
/* At the arm, before the first pass. */
static void event_order_read_switch(void) {
    char value[4];
    event_order_by_source =
            GetEnvironmentVariableA("X4MP_EVENT_TIMES", value, sizeof(value)) == 1 && value[0] == '0';
}
