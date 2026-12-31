//! Area jobs: three background jobs of the simulation take effect at the tick of their request on every PC. The
//! three QueueJob calls (a resource area query, a construction sequence, a probe's scan) go through stubs on the
//! slots' near page to our filter: the construction sequence runs at once on the asking thread with a job
//! thread's context; the area job runs on X4's job thread and its one post is made 600 ticks after the request, or
//! behind the step of a save (stop 259 when it does not end), a probe's scan the same way 10 ticks after it when
//! `probe_scans` is on, else it leaves its event at once and its number is worked out beside the step
//! (perf/probe_helpers). Kept C: the pinned site table, the area post site's install on its own page.
//! C twin: determinism/threads/area_jobs.h.

pub mod c_api;

mod defer_resolve;
mod jobs_apply;
mod keys_compute;
mod lua_export;
mod posts_apply;
mod probe_scans;
mod requests_filter;
mod rows_write;
mod saves_note;
mod sites_arm;
mod sites_restore;
mod state;
mod status_write;
mod types;

pub(crate) use jobs_apply::{at_step, in_job_context};
