/* Spline phase: the facts, layout numbers and bounds the C body, its Rust twin, the passengers of
 * diagnostics/watches/spline_calc_watch.h and the tests share (determinism/flight/spline_phase.h); the hooks'
 * function types; the passengers' functions the phase calls. */

#define SCW_STOP_REASON 199u
#define SCW_ENTRY 0xec0cb0u
#define SCW_RESUME 0xec0cb7u
#define SCW_SIZE 256u
#define SCW_SHA "814c2328b986198ce9699f0dba5ad127a2be2813789eb7cd1e0cbcfc86d5f8bc"
#define SCW_PAGE_ANCHOR 0xec0000u
#define SCW_STUB 0x00u
#define SCW_TRAMP 0x20u
#define SCW_STEER_STUB 0x80u /* STEER_PHASE: the steering path job's entry */
#define SCW_STEER_TRAMP 0xa0u
#define SCW_CODE 0xc0u
#define SCW_QUEUE_LOCK 0x3d74910u
#define SCW_QUEUE_COUNT 0x3d74980u
#define SCW_STEER_ENTRY 0xecc6f0u
#define SCW_STEER_RESUME 0xecc6f7u
#define SCW_STEER_SHA "04b4281ce2924529b63dd2a65012ab45dfcbc4c5a9b843994bcb2eb86484c713"
#define SCW_STEER_LOCK 0x3d74998u
#define SCW_STEER_COUNT 0x3d74a08u
#define SCW_PHASE_WAIT_MS 10000u
#define SCW_PHASE_HOLDS 15u /* of them while steps run: longer than the relay waits for anybody (120 s) */
#define SCW_DRAIN_MS 25000u
#define SCW_DELAY_MAX_MS 200u
#define SCW_ENTRIES 2u
#define SCW_OBSTACLES_MAX 65536u
#define SCW_OBSTACLES_STACK 256u
#define SCW_OBSTACLES_INSERTION 32u

typedef uint64_t (*scw_fn)(void *, void *, void *, void *);
typedef void (*scw_steer_fn)(void *);
