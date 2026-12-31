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

/// A talk that was told to every PC goes into the queue next: the line as it is before (perf::sector_owner::talks).
pub(crate) fn told_next() {
    c_api::start_told_c();
}

/// A talk that was told to every PC has gone into the queue: it is the player's in `slot` (perf::sector_owner::talks). By C, for
/// that half has the mark in the library.
pub(crate) fn queued_for(slot: u32) {
    c_api::start_queued_c(slot);
}
