//! MD presentation: what a mission's cue shows runs on its owner's client only. MD runs on every client, so 16
//! stock actions (help, notification, menu, tint, fade, music, sounds, achievement, a live stream's banner and
//! muffled sound) are wrapped in their vtables: another owner's cue skips them; open_menu's cancel of a running
//! conversation is decided alike everywhere. Also
//! MD's player.isinfullscreenmenu answers false while a session runs. The slot swap and the code write stay C
//! (c_kept_slot.h, c_kept_menu.h). History: docs/native/history/md_presentation.md.
mod c_api;
mod help_set;
mod hook_install;
mod hook_restore;
mod lua_export;
mod notify_filter;
mod owner_filter;
mod raise_marks;
mod signals;
mod state;
mod status_write;
mod types;

pub(crate) use c_api::own_slot;
pub(crate) use notify_filter::note_money_transfer;
pub(crate) use owner_filter::{Writer, open_told, written_for};
