/* ---- State ---- */

/* Arming (UI thread before load). */
static volatile LONG ai_sched_armed;
static unsigned ai_sched_mask;
/* The bound worker and Run's frame on the radar thread's stack; the boot and model counters (main thread at
 * boot, MoveWorker per frame). */
static unsigned char *ai_sched_worker;
static uintptr_t ai_sched_entry;
static volatile uint64_t *ai_sched_slot;
static int ai_sched_zeroed, ai_sched_latched, ai_sched_admitted, ai_sched_pending, ai_sched_restored;
static uint64_t ai_sched_binds, ai_sched_boot_checks, ai_sched_boot_busy, ai_sched_boot_writes,
        ai_sched_boot_prior;
static uint64_t ai_sched_boot_cursor, ai_sched_boot_count, ai_sched_cursor, ai_sched_count, ai_sched_samples;
static uint64_t ai_sched_sample_tick, ai_sched_irregular, ai_sched_hash = 0xcbf29ce484222325ULL;
static volatile LONG64 ai_sched_failures;
static const char *ai_sched_stage = "idle";
static uint64_t ai_sched_window[AI_SCHED_WINDOW / 8];
/* Hold (mask 2) and order (mask 4): the MoveWorker, under X4's list lock while permuted. */
static int ai_sched_held, ai_sched_released, ai_sched_permuted;
static uint64_t ai_sched_hold_phase, ai_sched_hold_enabled, ai_sched_orders, ai_sched_order_restores,
        ai_sched_order_moved;
static uint64_t ai_sched_order_hash, ai_sched_order_unmapped, ai_sched_order_fallback,
        ai_sched_order_collisions;
#define AI_SCHED_FALLBACK_BIT 0x8000000000000000ULL
#define AI_SCHED_NOTES 8u
static char ai_sched_fallback_note[1024];
static unsigned ai_sched_order_count;
static uint64_t ai_sched_priority_native, ai_sched_priority_portable;
static uint32_t ai_sched_perm[AI_SCHED_ORDER_CAP];
static uint64_t ai_sched_keys[AI_SCHED_ORDER_CAP];
static uintptr_t ai_sched_order_bounds[2], ai_sched_order_sectors[AI_SCHED_ORDER_CAP];
static unsigned char ai_sched_order_copy[AI_SCHED_ORDER_CAP][32];
/* A late joiner's list: how many of its sectors the session's radar does not go round, which (1, by their place in
 * X4's own list, which X4 builds at a load and never changes) and the passes that ran without them. */
static unsigned ai_sched_left;
static unsigned char ai_sched_left_out[AI_SCHED_ORDER_CAP];
static uint64_t ai_sched_left_passes;

/* ---- The cursor model ---- */

/* X4's round-robin arithmetic in Run. The divisor is the last kicked pass's (X4's 10; radar/gravidar_turn.h
 * sets it), and ai_sched_turn is that module's: the next pass's divisor, at the end of ai_sched_frame. */
static uint64_t ai_sched_divisor = 10;
static int (*ai_sched_turn)(void);
