/* Script RNG, part: the module's state (UI thread unless Interlocked). */

static volatile LONG script_rng_active;
static int script_rng_armed, script_rng_mode, script_rng_restored, script_rng_cue_installed,
        script_rng_stack_installed, script_rng_exec_owned;
static int script_rng_rows; /* explicit full trace */
static int script_rng_draw_ring; /* AI runs and handlers that drew, kept in the idle census ring */
static unsigned script_rng_mask, script_rng_depth_max, script_rng_name_count, script_rng_options;
static LONG64 script_rng_unmapped_keyed, script_rng_unkeyed_rows;
static uint32_t script_rng_epoch;
static script_rng_ai_entry script_rng_ai_cache[SCRIPT_RNG_AI_CACHE];
static script_rng_saved_entry script_rng_saved_cache[SCRIPT_RNG_SAVED_CACHE];
static const world_identity_entry *script_rng_cache_table;
static LONG64 script_rng_ai_hits, script_rng_ai_misses;
/* Self-timing: TSC ticks spent in scope entry/exit (never the original). */
static uint64_t script_rng_self, script_rng_tsc0;
static LARGE_INTEGER script_rng_qpc0;
static script_rng_slot script_rng_slots[SCRIPT_RNG_TABLE];
static script_rng_name script_rng_names[SCRIPT_RNG_NAMES];
static script_rng_row_t script_rng_ring[SCRIPT_RNG_RING];
static script_rng_tally script_rng_now, script_rng_last;
/* Wake histories begin at arm. Compare digests only between clients that loaded together. */
static uint64_t script_rng_wake_digest, script_rng_wake_steps, script_rng_ai_digest, script_rng_ai_steps;
static script_rng_tally script_rng_wake_last, script_rng_ai_last;
static volatile LONG64 script_rng_cursor, script_rng_failures, script_rng_threads;
static LONG64 script_rng_created; /* keyed scopes whose owner is a created ID */
static LONG64 script_rng_sources[SR_SOURCES], script_rng_why[SR_REASONS], script_rng_outer, script_rng_child,
        script_rng_same, script_rng_nested_unkeyed, script_rng_unkeyed, script_rng_table_full,
        script_rng_restores, script_rng_draws_unknown;
static uint64_t script_rng_draws;
static _Thread_local script_rng_frame *script_rng_current;
