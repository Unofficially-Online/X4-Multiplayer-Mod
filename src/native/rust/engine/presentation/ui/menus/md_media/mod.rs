//! MD media: a mission's picture on the target monitor starts in the simulation, shown on its owner's screen.
//! After PlayCutsceneAction's execute (or a conversation's add) the notification's cutscene starts on every client
//! at one tick, owned by the slot whose cue made it; another player's picture goes to a render target no monitor
//! shows. The UI's four Lua functions answer here first; a timeout ends a picture at one tick everywhere. The
//! near-page stubs, the vtable slot's swap and the UI's Lua hooks stay kept C (c_kept*.h, c_kept_lua.h).
//! History: docs/native/history/md_media.md
mod answer_apply;
mod c_api;
mod calls_end;
mod calls_write;
mod frame_apply;
mod lua_export;
mod notes_latch;
mod pictures_apply;
mod pictures_find;
mod pins_verify;
mod questions_find;
mod questions_name;
pub(crate) mod questions_told;
mod session_arm;
mod session_restore;
mod state;
mod status_write;
mod types;
mod ui_filter;
mod x4_needs;

pub(crate) use questions_name::asks;
