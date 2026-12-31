//! Speech local: a spoken line is heard on the client of the player it is about, and nowhere else. Each client
//! mutes a line's voice during a join's catch-up, away from player 1's sector, and for a line another player owns
//! (mission, conversation, target readout); subtitles and line cuts follow the owner. The answer sits in the
//! speak timer's mute site; X4's lines and timers stay simulation state. The near page's writes and the line
//! end's entry stay C (presentation/ui/speech_local/c_kept.h). History: docs/native/history/speech_local.md.
mod answer_resolve;
mod answer_set;
mod c_api;
mod cut_resolve;
mod durations_log;
mod lines_apply;
mod lua_export;
mod pins_verify;
mod request_apply;
mod rows_write;
mod session_arm;
mod speakers_find;
mod speakers_write;
mod state;
mod status_write;
mod subtitles_filter;
mod types;

pub(crate) use request_apply::as_told;
