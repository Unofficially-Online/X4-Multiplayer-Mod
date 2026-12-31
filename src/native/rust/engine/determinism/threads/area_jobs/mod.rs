//! Area jobs: three background jobs of the simulation take effect at the tick of their request on every PC. The
//! three QueueJob calls (a resource area query, a construction sequence, a probe's scan) go through stubs on the
//! slots' near page to our filter: the last two run at once on the asking thread with a job thread's context (the
//! probe's scan leaves only its event at once, its number is worked out beside: perf/probe_helpers);
//! the area job runs on X4's job thread and its one post is made 600 ticks after the request, or behind the step of a
//! save (stop 259 when it does not end). Kept C: the pinned site table, the post site's install on its own page.
//! C twin: determinism/threads/area_jobs.h.

pub mod c_api;

mod defer_resolve;
mod jobs_apply;
mod keys_compute;
mod lua_export;
mod posts_apply;
mod requests_filter;
mod rows_write;
mod saves_note;
mod sites_arm;
mod sites_restore;
mod state;
mod status_write;
mod types;

pub(crate) use jobs_apply::{at_step, in_job_context};
