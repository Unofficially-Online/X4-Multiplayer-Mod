//! Snapshot the first player's listeners before a callback can mutate the list.
use x4::data::{cue, event_source, listener_entry::proposed};
use x4::guard::{Filter, catch};
use x4::{Address, image};

use super::shared_listeners::{self, Mapping};
use super::types::PLAYER_SLOTS;
use super::{answers, c_api, x4_needs};
use crate::perf::sector_owner::late::at_once;

/// Bound on one dispatch's saved listeners, including null entries.
pub const MAX: usize = 512;

/// Save the readable prefix. Only a further entry beyond the bound counts as overflow.
fn snapshot(entry: Address, listeners: &mut [Address; MAX]) -> Option<usize> {
    if entry.is_null() {
        return None;
    }
    let mut at = entry.offset(proposed::BEGIN).read::<Address>()?;
    let end = entry.offset(proposed::END).read::<Address>()?;
    if at.is_null() {
        return None;
    }
    let mut n = 0;
    while at.value() < end.value() {
        if n == MAX {
            c_api::forward_over_add();
            break;
        }
        let Some(cue) = at.read() else {
            break;
        };
        listeners[n] = cue;
        n += 1;
        at = at.offset(8);
    }
    Some(n)
}

/// One player's event and the two possible sources passed to a cue.
struct Dispatch {
    /// The player whose event this is.
    slot: u32,
    /// Slot 1's player, the source X4 knows.
    first: Address,
    /// The slot's own player.
    own: Address,
    /// The forwarded event.
    event: Address,
    /// The game time of the call.
    now: f64,
    /// The event's form.
    kind: u32,
    /// Check the cue's once test before it is aimed and notified.
    once: bool,
    /// An answer can also reach the acting slot's own story.
    answer: bool,
}

impl Dispatch {
    /// The lookup never creates a missing list.
    fn lookup(&self) -> Address {
        if c_api::lookup_test() != 0 {
            return c_api::lookup_call(self.first, self.kind);
        }
        let rva = event_source::function::GET_LISTENERS_FOR_TYPE.rva;
        let at = image::address_in(c_api::native_base(), rva);
        let get: extern "C" fn(Address, u32, u8) -> Address = at.as_c_fn().expect("listener lookup");
        get(self.first, self.kind, 0)
    }

    /// The first callback may have removed this cue from the list.
    fn registered(&self, cue: Address) -> bool {
        if c_api::lookup_test() != 0 {
            return true;
        }
        let rva = event_source::function::IS_LISTENER_REGISTERED.rva;
        let at = image::address_in(c_api::native_base(), rva);
        let test: extern "C" fn(Address, Address, u32) -> u8 = at.as_c_fn().expect("listener check");
        test(self.first, cue, self.kind) != 0
    }

    /// Filter by cue vtable, ownership and the place rule before counting the call.
    fn eligible(&self, cue: Address) -> Option<Address> {
        if cue.is_null() || !self.registered(cue) {
            return None;
        }
        let table = cue.read::<Address>()?;
        if table != image::address_in(c_api::native_base(), cue::global::VTABLE.rva) {
            return None;
        }
        let testing = c_api::owner_test() != 0;
        if !testing {
            c_api::once_check(cue);
        }
        let owner = c_api::cue_owner(cue);
        if owner != 0 || (!testing && c_api::first_script(cue) != 0) {
            if !answers::own(owner, self.slot, self.answer) {
                c_api::forward_owned_add();
                return None;
            }
            c_api::forward_answers_add();
        }
        if c_api::in_place() != 0 && c_api::cue_denied(cue) != 0 {
            c_api::place_denied_add();
            return None;
        }
        c_api::forward_calls_add();
        Some(table)
    }

    /// Surround both forms with one chain and slot scope. Only the first form redirects event.object.
    fn notify(&self, cue: Address, table: Address) {
        let chain = c_api::in_place() != 0 || (c_api::chains_on() != 0 && c_api::script_denied(cue) == 0);
        if chain && c_api::in_place() == 0 {
            c_api::chain_calls_add();
        }
        let before = if chain { c_api::cue_state(cue) } else { 0 };
        if chain {
            c_api::place_call(self.slot, cue);
        }
        let outer = c_api::forward_slot();
        c_api::forward_slot_set(self.slot);
        if !self.once {
            let saved = Mapping::save();
            shared_listeners::aim(self.slot, cue, self.first, self.own);
            x4_needs::notify(table, cue, self.first, self.now, self.kind, self.event);
            saved.restore();
        }
        if !self.own.is_null() && (self.once || self.registered(cue)) {
            x4_needs::notify(table, cue, self.own, self.now, self.kind, self.event);
        }
        c_api::forward_slot_set(outer);
        if chain {
            c_api::place_call(0, Address::NULL);
            c_api::place_fired(self.slot, cue, before);
        }
    }

    /// Count the event before filtering its listeners, including lists containing only null entries.
    fn run(&self) {
        if c_api::private_event(self.slot, self.kind) != 0 {
            return;
        }
        let entry = self.lookup();
        let mut listeners = [Address::NULL; MAX];
        let Some(n) = snapshot(entry, &mut listeners) else {
            return;
        };
        if n != 0 {
            c_api::forward_events_add();
        }
        for &cue in &listeners[..n] {
            if let Some(table) = self.eligible(cue) {
                self.notify(cue, table);
            }
        }
    }
}

/// Test the one-call class and read the event type separately, under the same exception boundary.
pub fn from(slot: u32, first: Address, own: Address, event: Address, now: f64) {
    if c_api::forward_on() == 0
        || !(2..=PLAYER_SLOTS).contains(&slot)
        || c_api::scope_slot() != slot
        || event.is_null()
        || first.is_null()
        || first == own
    {
        return;
    }
    let result = catch(Filter::AccessViolation, || {
        if let Some(table) = event.read::<Address>().filter(|p| !p.is_null()) {
            let kind = x4_needs::event_type(table, event);
            let once = !own.is_null() && (shared_listeners::once(table) || shared_listeners::once_type(kind));
            let answer = !own.is_null() && shared_listeners::answer(table);
            Dispatch { slot, first, own, event, now, kind, once, answer }.run();
        }
    });
    if result.is_err() {
        c_api::forward_set(0);
        c_api::forward_slot_set(0);
        c_api::place_call(0, Address::NULL);
        c_api::aim_drop_event();
    }
}

/// Reject invalid slots before reading the corresponding player. Those who listen hear it from that player (`at_once`).
pub fn forward(k: u32, event: Address, now: f64) {
    if (2..=PLAYER_SLOTS).contains(&k) {
        let own = c_api::slot_player(k);
        at_once(own.value(), event.value(), || from(k, c_api::first_player(), own, event, now));
    }
}
