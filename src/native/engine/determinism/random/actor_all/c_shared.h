/* Actor all, part: the thread-locals C neighbours write or read (path_parallel's hints, agent.h's depth);
 * they stay C's in both builds (the Rust module reaches them by imports). Variables only. */

#ifndef ACTOR_ALL_OWN_PLATFORM
static _Thread_local unsigned actor_all_agent_depth;
/* path_lean: the identity of the agent whose update follows on this thread, as the parallel pathing pass's
 * key stage found it (the same read and lookup; the simulation is parked in between). Set and cleared
 * around each update by ppar_run_group. */
static __thread const void *actor_all_hint_agent;
static __thread uint64_t actor_all_hint_id;
static __thread unsigned actor_all_hint_klass;
#endif
