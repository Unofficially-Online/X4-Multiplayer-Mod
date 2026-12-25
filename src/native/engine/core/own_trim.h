/* X4MP_OWN_TRIM's parts that are C (the switch: rust/engine/perf/own_trim; the parts: rust/x4/src/own_trim.rs). */
#ifndef X4MP_CORE_OWN_TRIM_H
#define X4MP_CORE_OWN_TRIM_H
/* The damage ring's rows of removed objects without their stack. */
#define OWN_TRIM_KILLS 4u
/* The animation clock's two counters without a bus lock (two threads at once may lose one of them). */
#define OWN_TRIM_COUNTS 32u
#ifdef X4_RUST_BRIDGE
uint32_t x4_own_trim(void);
#else
#define x4_own_trim() 0u
#endif
#endif
