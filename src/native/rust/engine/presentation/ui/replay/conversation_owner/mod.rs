//! Conversation owner: the world's one conversation belongs to the player who started it. The replayed start
//! takes it for its slot; only the owner answers; the four conversation events run in the owner's scope; its
//! dialog and menus show on the owner's screen only. One conversation at a time. Arms the cancel too
//! (conversation_cancel).
//! History: docs/native/history/conversation_owner.md
mod c_api;
mod events_dispatch;
mod lua_export;
mod owner_arm;
mod owner_take;
mod screen_install;
mod slots_install;
mod starts_queue;
mod state;
mod status_write;
mod types;
mod waiting_talks;
mod x4_needs;
