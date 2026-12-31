//! Render frames: X4 draws extra frames between the fixed simulation steps, up to the display's rate. A
//! render-only frame is one more X4 frame tick with no time advance in which only the render step runs: every VBI
//! slot but the render one masked, the synced passes held, FrameTick's dt 0 for that tick only, the MoveWorker's
//! pathing kick a no-op. The gate plans each one from the next step's permit and pace deadline, so a step is never
//! late for it (C: presentation/render/render_frames.h; history docs/native/history/render_frames.md).
//! Written in readable form, not yet proven (off by default: modules.txt `c`).
mod c_api;
mod clock_read;
mod display_look;
mod failure_note;
mod frame_render;
mod gap_close;
mod interval_compute;
mod lua_export;
mod pacing_set;
mod passes_hold;
mod permit_wire;
mod plan_choose;
mod ready_check;
mod state;
mod status_write;
mod step_admit;
mod table_mask;
mod thread_time;
mod types;
mod worker_track;

pub(crate) use passes_hold::running as passes_run;
