/* Travel snapshot, part. The C shell and the C module share the sites, offsets and job signature. */

#ifndef LOCKSTEP_TRAVEL_SNAPSHOT_TYPES_H
#define LOCKSTEP_TRAVEL_SNAPSHOT_TYPES_H

/* The Linux gate (linux/gate_travel_snapshot.h) defines these for its executable, and its own arming. */
#ifndef TSNAP_OWN_PLATFORM
#define TSNAP_READ_WORD 0xe918d0u /* aligned word; byte 7 is the disp32 low byte at 0xe918d7 */
#define TSNAP_LEA_A 0xeae930u /* 16-byte window: lea rdx,[rip+d32] at +4, d32 at +7 */
#define TSNAP_LEA_B 0xeae990u /* lea rdx,[rip+d32] at +2, d32 at +5 */
#define TSNAP_JOB_THUNK 0xf29cd0u
#define TSNAP_FLAG 0xf7bu
#define TSNAP_PAD 0xf88u
#define TSNAP_DISP_FLAG 0x7bu /* low byte of disp32 0x00000f7b; 0x0f stays */
#define TSNAP_DISP_PAD 0x88u /* low byte of disp32 0x00000f88 */
#define TSNAP_SLOT 4064u
#define TSNAP_AGENT_OBJECT 0xef0
#define TSNAP_FRESH 0x178
#define TSNAP_BATCHES 0x180
#define TSNAP_BATCHES_END 0x188
#endif

#define TSNAP_WAIT_MS 30000u
typedef void (*tsnap_job_fn)(void *, void *);

#endif
