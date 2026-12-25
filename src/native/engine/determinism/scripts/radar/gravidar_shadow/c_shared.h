/* Gravidar shadow, part: the side table's state and each pathing thread's stand-in unit; they stay C's in
 * both builds (included by gravidar_shadow.h in the C build, by rust.h in the Rust build). */

/* The side table (its buckets: gshadow_table, above): gshadow_lock, exclusive to link and allocate, shared to
 * find. */
static uint32_t gshadow_gen;
static gshadow_chunk *gshadow_chunks, *gshadow_chunk_now;
static SRWLOCK gshadow_lock = SRWLOCK_INIT;
/* Pins filed in the current window: 0 lets gshadow_lookup skip the pin hash probe completely. */
static volatile LONG gshadow_pins_window;
/* Each pathing thread's stand-in unit and its scratch for a capture. */
static _Thread_local gshadow_standin_t gshadow_standin;
static _Thread_local uint64_t *gshadow_scratch;
static _Thread_local size_t gshadow_scratch_cap;
