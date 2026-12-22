//! Path parallel: X4's pathing pass on the pathing thread and helper JobThreads, with the inline result.
//! RunPass's queue calls are only recorded, and its barrier wait goes through a slot of a page near the image
//! to the pass: the walk, the keys shared with the helpers, the groups by union-find over formation links and
//! unkeyed batches run largest first, the splices in the inline order, the cursors and the barrier. Keyed
//! turns: a far ship's full update comes by its own key. On in every session: native_gate_path_parallel = 7
//! helpers, native_gate_path_keyed = 5. Stop reason 242. History:
//! docs/native/history/path_parallel.md. C twin: determinism/navigation/path_parallel.h.

pub mod c_api;

mod batch_record;
mod deal_write;
mod dock_group;
mod fast_cheap;
mod groups_run;
mod keyed_turns;
mod keys_stage;
mod lists_walk;
mod lua_export;
mod map_find;
mod pass_drive;
mod site_patch;
mod state;
mod status_write;
mod tables_make;
pub(super) mod types;
mod update_replay;
mod walk_finish;

pub(crate) use site_patch::auto_max_helpers;
