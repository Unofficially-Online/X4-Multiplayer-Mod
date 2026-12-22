//! The shared-listener pins, one-call event kinds and the active cue's object mapping.
use x4::c::flag;
use x4::data::{
    component, md_cue, player_owned_object_attacked_object_event as attacked, ui_triggered_event,
};
use x4::{Address, gate, image};

use super::{c_api, x4_needs};

/// An answer uses the event class also listed in the immediate-post table.
pub fn answer(table: Address) -> bool {
    !table.is_null() && table == image::address_in(c_api::native_base(), x4_needs::FWD_ANSWER_EVENT)
}

/// `U::SignalUnlock{Failed,Finished,Impossible,Started}Event::GetType()` (`0x1b0..=0x1b3`).
/// MD's `OnSignalUnlock*` handlers ignore the event source and zero `event.object`, so forwarding both
/// `first` and `own` would fire every unowned listener twice on the same tick.
pub const SIGNAL_UNLOCK_TYPE_FIRST: u32 = 0x1b0;
/// Last `SignalUnlock*Event` type ID (`U::SignalUnlockStartedEvent`).
pub const SIGNAL_UNLOCK_TYPE_LAST: u32 = 0x1b3;

/// True for event types whose MD handler ignores the event source and must be delivered once.
pub fn once_type(kind: u32) -> bool {
    (SIGNAL_UNLOCK_TYPE_FIRST..=SIGNAL_UNLOCK_TYPE_LAST).contains(&kind)
}

/// The slot's own form alone reaches UI, attack, answer and travel listeners.
pub fn once(table: Address) -> bool {
    let matches = |rva| table == image::address_in(c_api::native_base(), rva);
    matches(ui_triggered_event::global::VTABLE.rva)
        || matches(attacked::global::VTABLE.rva)
        || answer(table)
        || (0..c_api::once_count()).any(|i| matches(c_api::once_kind(i)))
}

/// Clear any outer mapping even when this event has no distinct counterpart.
pub fn aim(k: u32, cue: Address, first: Address, own: Address) {
    let twin = if own.is_null() && first == c_api::first_player() { c_api::slot_player(k) } else { own };
    c_api::aim_clear();
    if c_api::aim_installed() == 0 || twin.is_null() {
        return;
    }
    let Some(from) = first.offset(component::RUNTIME_ID.offset).read::<u64>() else {
        return;
    };
    let Some(to) = twin.offset(component::RUNTIME_ID.offset).read::<u64>() else {
        return;
    };
    if from != 0 && to != 0 && from != to {
        c_api::aim_set(cue.offset(md_cue::proposed::EVENT), from, to);
    }
}

/// A nested call borrows the outer cue's rewrite state for one callback.
pub struct Mapping {
    /// The event being rewritten.
    event: Address,
    /// The source ID before the rewrite.
    from: u64,
    /// The source ID after the rewrite.
    to: u64,
}

impl Mapping {
    /// Save before clearing the current target.
    pub fn save() -> Self {
        Self { event: c_api::aim_event(), from: c_api::aim_from(), to: c_api::aim_to() }
    }

    /// Restore the three fields before considering the second callback.
    pub fn restore(self) {
        c_api::aim_set(self.event, self.from, self.to);
    }
}

/// When both listener pins hold, try both optional sites even if page allocation failed.
pub fn arm() -> i32 {
    let pinned = !c_api::native_base().is_null() && c_api::lookup_pin() != 0 && c_api::listens_pin() != 0;
    c_api::forward_set(flag(pinned));
    if c_api::forward_on() != 0 && c_api::page().is_null() {
        c_api::page_alloc();
    }
    if c_api::forward_on() != 0 {
        c_api::install_due();
        c_api::install_place();
    }
    c_api::forward_on()
}

/// Only an active frame thread before the first tick may reset and arm shared chains.
pub fn chains() -> bool {
    if c_api::forward_on() == 0 || !gate::active() || c_api::issued() != 0 || !gate::on_frame_thread() {
        return false;
    }
    c_api::chains_start();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_unlock_event_types_forward_once() {
        // Failed (0x1b0), Finished (0x1b1), Impossible (0x1b2), Started (0x1b3)
        for kind in 0x1b0..=0x1b3 {
            assert!(once_type(kind), "expected SignalUnlock type {kind:#x} to forward once");
        }
        assert!(!once_type(0));
        assert!(!once_type(0x49)); // ChangedEnvironmentObjectEvent
        assert!(!once_type(0x1af));
        assert!(!once_type(0x1b4));
    }
}
