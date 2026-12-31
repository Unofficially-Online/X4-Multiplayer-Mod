//! Join body: the session's physics bodies of destructible objects, written onto a joiner's bodies. The saver
//! records each body's pose, motion and step velocities (BODY records, sorted by portable ID); the joiner's admission
//! writes those that differ. A body the joiner lacks keeps X4's own state (its object can be named for the ID
//! allocator: native_gate_join_body_make). Always with a hot join. History: docs/native/history/join_body.md
mod bodies_apply;
mod bodies_find;
mod bodies_read;
mod c_api;
mod records_verify;
mod records_write;
mod state;
mod types;

pub(crate) use bodies_find::{body_at, find_body};
pub(crate) use types::BODIES_PER_OBJECT;
