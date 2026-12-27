//! MD full screen: a mission's full-screen cutscene shows on its owner's screen only. md_media's action hook
//! latches the slot whose cue made each scene; on another slot's client the presentation does not run, the shots'
//! cameras get an entry that turns them off, the end is jumped over and the listener keeps this client's camera.
//! The owner's presentation runs with the simulation's RNG word held. The scene's keys run X4's handler on every
//! client at the stock record's tick. The near-page stubs and the sites stay kept C (c_kept.h).
//! History: docs/native/history/md_fullscreen.md
mod c_api;
mod cameras_apply;
mod keys_apply;
mod keys_filter;
mod lua_export;
mod owners_latch;
mod pins_verify;
mod presentation_filter;
mod scenes_count;
mod scenes_end;
mod scenes_find;
mod session_arm;
mod session_restore;
mod state;
mod status_write;
mod types;

pub(crate) use scenes_end::end as end_scenes;
