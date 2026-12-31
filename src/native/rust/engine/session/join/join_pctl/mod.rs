//! Join pctl: a joiner takes the session's PlayerController words at its admission. The saver's package line
//! join_pctl = v1|<the controlled ship's runtime ID>|<the words in pilot_join's offsets order>; the joiner writes
//! them into its own controller when that steers the same ship (a load rebuilds the controller at its defaults).
//! Turn on: native_gate_join_pctl, a join default. It never refuses a join. History: docs/native/history/join_pctl.md
mod admission_arm;
mod c_api;
mod controller_read;
mod lines_decode;
mod lines_encode;
mod lua_export;
mod state;
mod status_write;
mod types;
mod words_apply;

pub(crate) use c_api::pctl_offset;
pub(crate) use types::WORDS;
