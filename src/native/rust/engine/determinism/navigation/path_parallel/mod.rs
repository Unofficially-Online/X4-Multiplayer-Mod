//! Path parallel: X4's pathing pass on the pathing thread and helper JobThreads, with the inline result.
//! RunPass's queue calls are only recorded, and its barrier wait goes through a slot of a page near the image
//! to the pass: the walk, the keys shared with the helpers, the groups by union-find over formation links and
//! unkeyed batches run largest first, the splices in the inline order, the cursors and the barrier. Keyed
//! turns: a far ship's full update comes by its own key. On in every session: native_gate_path_parallel = 7
//! helpers, native_gate_path_keyed = 5. Stop reason 242. History:
//! docs/native/history/path_parallel.md. C twin: determinism/navigation/path_parallel.h.

pub mod c_api;

pub(crate) mod alone;
mod batch_record;
mod deal_write;
mod dock_group;
pub(crate) mod fast_cheap;
mod groups_run;
mod keyed_turns;
mod keys_stage;
pub(crate) mod late_commands;
mod leavers;
pub(crate) mod leavers_alone;
mod lists_walk;
mod long_job;
mod lua_export;
mod map_find;
mod pass_drive;
pub(crate) mod posts_keep;
mod site_patch;
mod sleep;
mod state;
mod status_write;
mod tables_make;
mod thrown;
pub(super) mod types;
mod update_replay;
mod walk_due;
mod walk_finish;
pub(crate) mod writes_probe;

pub(crate) use keyed_turns::period;
pub(crate) use map_find::{MapView, map_get};
pub(crate) use site_patch::{auto_max_helpers, detected_topology};
pub(crate) use tables_make::{classes_table, ids_table, tasks_table};
pub(crate) use types::{List, Node, Task};
pub(crate) use update_replay::{move_list, readers_enter, readers_leave, with_queue};
