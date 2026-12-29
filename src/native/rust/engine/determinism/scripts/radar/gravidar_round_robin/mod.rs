//! Follow Gravidar's cursor from boot through each admitted frame. A pass may borrow a portable
//! sector order between publish and the worker going idle. Restore the live entries before the next
//! publish. History in docs/native/history/gravidar_round_robin.md.
mod c_api;
mod cursor_read;
mod frame_sample;
mod keys_resolve;
mod lua_export;
mod order_apply;
mod order_leave;
mod order_restore;
mod schedule_arm;
mod state;
mod status_write;
mod types;
mod worker_bind;
mod x4_needs;
