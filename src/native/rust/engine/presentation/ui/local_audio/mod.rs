//! Local audio: each player hears the music, region ambience and pick-up sound of its own place and ship. X4 has
//! one music system per PC and plays the collect sound for its own player; here music calls from X4's player code
//! reach the music system only on the client of the player they are about, and players 2..N get their own space
//! music and pick-up sound. The near page, the sites and the music entry stay C (presentation/ui/local_audio/
//! c_kept*.h). History: docs/native/history/local_audio.md.
mod alerts;
pub(crate) mod c_api;
mod collect_sound_apply;
mod collect_sound_filter;
mod hook_restore;
mod hook_verify;
mod lua_export;
mod music_filter;
mod pins_verify;
mod space_music_apply;
mod space_music_find;
mod state;
mod status_write;
mod types;
