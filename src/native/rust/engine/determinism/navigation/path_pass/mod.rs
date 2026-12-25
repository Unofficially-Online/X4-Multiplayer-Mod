//! Path pass: RunPass's own walks over every agent run on the pathing pass's threads, not on one thread. Run's call
//! of RunPass comes here and does RunPass's five steps in its order (the manager's lock by hand, the new agents
//! dealt by X4's calls, the per-agent sync and the counts on path_parallel's threads, the events in the map's
//! order); X4's RunPass runs instead when a step does not fit (counted). 'check' runs X4's and compares. On in
//! every session: native_gate_path_pass (needs path_parallel). Stop 242 (path_parallel's). Kept C: path_parallel,
//! the thread freezer. History: docs/native/history/path_pass.md. C twin: determinism/navigation/path_pass.h.

pub mod c_api;

pub(super) mod agent_sync;
mod counts_write;
pub(super) mod events_splice;
mod lock_take;
mod lua_export;
mod pass_run;
mod site_switch;
mod state;
mod status_write;
mod types;

pub(crate) use counts_write::{count_of, count_offset};
