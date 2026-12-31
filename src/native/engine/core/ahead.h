/* The lanes beside the frame thread, for the C parts (their threads: rust/x4/src/ahead.rs). */
#ifndef X4MP_CORE_AHEAD_H
#define X4MP_CORE_AHEAD_H
/* The lane that sends the bulk lane's datagrams (core/net/bulk_lane.h): ahead::SENDS. */
#define X4_AHEAD_SENDS 3u
#ifdef X4_RUST_BRIDGE
/* 1: the job is handed to the lane; 0: it may not, or has no thread. */
int x4_ahead_start(uint32_t lane, void (*job)(void));
/* 1: the lane's job has run; 0: it had none. */
int x4_ahead_join(uint32_t lane);
/* A compared lane's result differed. */
void x4_ahead_differs(uint32_t lane);
/* No job of the lane is under way when this returns (any thread). What it uses is taken away before. */
void x4_ahead_settle(uint32_t lane);
#else
#define x4_ahead_start(lane, job) ((job)(), 1)
#define x4_ahead_join(lane) 1
#define x4_ahead_differs(lane) ((void)0)
#define x4_ahead_settle(lane) ((void)0)
#endif
#endif
