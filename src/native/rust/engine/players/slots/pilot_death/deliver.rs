//! Deliver deferred events in the seated player's scope and keep events with only shared listeners.
use x4::c::Opaque;
use x4::data::{cue, event_source, listener_entry::proposed};
use x4::guard::{Filter, catch};
use x4::{Address, CText, image};

use super::forward_calls::MAX;
use super::state::STATE;
use super::types::PLAYER_SLOTS;
use super::{c_api, x4_needs};
use crate::perf::sector_owner::late::handed_on;

/// What a company is told, not one player: a finished trade, and the library's five notices (research unlocked,
/// production started, finished and cancelled, blueprint added; research_owner's notices). X4 tells its player,
/// player 1: in a shared company every other seated player's own steps hear it as well, each as its player
/// (`pvehk_company_types`).
pub const COMPANY_TYPES: [u32; 6] = [0x1f2, 0x164, 0x175, 0x172, 0x171, 0x151];

/// The event is one a company is told.
fn company_event(kind: u32) -> bool {
    COMPANY_TYPES.contains(&kind)
}

/// A negative slot means its scope was open already and belongs to the caller.
pub fn enter(source: Opaque) -> i32 {
    if source.is_null() || c_api::events_more() == 0 {
        return 0;
    }
    for k in 2..=PLAYER_SLOTS {
        if c_api::slot_player(k).value() != source.value() {
            continue;
        }
        if c_api::seated(k) == 0 {
            c_api::delivered_unseated_add();
            return 0;
        }
        if c_api::scope_slot() == k {
            c_api::delivered_inside_add();
            return -(k as i32);
        }
        if c_api::scope_enter(k) != 0 {
            c_api::delivered_scoped_add();
            return k as i32;
        }
        c_api::delivered_plain_add();
        return 0;
    }
    0
}

/// Close only a successful entry whose scope is still current.
pub fn leave(scope: i32) {
    if (2..=PLAYER_SLOTS as i32).contains(&scope) && c_api::scope_slot() == scope as u32 {
        c_api::scope_leave(scope as u32);
    }
}

/// Both signs forward to the same player's shared listeners, who hear the event as the player's own did (`handed_on`).
pub fn forward(scope: i32, event: Opaque, time: f64) {
    let slot = scope.unsigned_abs();
    if (2..=PLAYER_SLOTS).contains(&slot) {
        let player = c_api::slot_player(slot).value();
        handed_on(player, event.value(), || {
            c_api::event_forward(slot, Address::new(event.value()), time);
        });
    }
}

/// Snapshot up to `MAX` listeners from a listener entry.
fn snapshot(entry: Address, out: &mut [Address; MAX]) -> usize {
    if entry.is_null() {
        return 0;
    }
    let Some(mut at) = entry.offset(proposed::BEGIN).read::<Address>() else {
        return 0;
    };
    let Some(end) = entry.offset(proposed::END).read::<Address>() else {
        return 0;
    };
    if at.is_null() {
        return 0;
    }
    let mut n = 0;
    while at.value() < end.value() && n < MAX {
        let Some(cue) = at.read::<Address>() else {
            break;
        };
        out[n] = cue;
        n += 1;
        at = at.offset(8);
    }
    n
}

/// Whether `cue` is registered on `source` for `kind` (live: X4's check; test: scan the mock list).
fn is_registered(source: Address, cue: Address, kind: u32) -> bool {
    if source.is_null() || cue.is_null() {
        return false;
    }
    if c_api::due_test() != 0 {
        let mut list = [Address::NULL; MAX];
        let n = snapshot(listeners(source, kind, 0), &mut list);
        return list[..n].contains(&cue);
    }
    let at = image::address_in(c_api::native_base(), event_source::function::IS_LISTENER_REGISTERED.rva);
    let check: extern "C" fn(Address, Address, u32) -> u8 = at.as_c_fn().expect("listener check");
    check(source, cue, kind) != 0
}

/// True when `slot` shares the canonical player faction (co-op mode), false in split-company mode.
fn slot_is_coop(slot: u32) -> bool {
    if slot == 1 {
        return true;
    }
    if !(2..=PLAYER_SLOTS).contains(&slot) {
        return false;
    }
    if let Some(test) = STATE.trade_coop_test.get() {
        return test(slot) != 0;
    }
    if c_api::due_test() != 0 {
        return false;
    }
    let p1_faction =
        if c_api::scope_slot() == 0 { c_api::trade_player_faction() } else { c_api::trade_slot_faction(1) };
    let slot_faction = c_api::trade_slot_faction(slot);
    !p1_faction.is_null() && !slot_faction.is_null() && slot_faction == p1_faction
}

/// Pure decision helper for unit tests: whether `source_slot`'s trade should fan out to `target_slot`.
#[cfg(test)]
fn should_fan_out_trade(source_slot: u32, target_slot: u32, source_coop: bool, target_coop: bool) -> bool {
    source_slot != 0 && target_slot != 0 && source_slot != target_slot && source_coop && target_coop
}

/// Check if `source` has at least one cue eligible under `(only_owner, skip_on)`.
fn has_matching_listener(kind: u32, source: Address, only_owner: u32, skip_on: Address) -> bool {
    let mut list = [Address::NULL; MAX];
    let n = snapshot(listeners(source, kind, 0), &mut list);
    let cue_vt = image::address_in(c_api::native_base(), cue::global::VTABLE.rva);
    let testing = c_api::owner_test() != 0;
    for &c in &list[..n] {
        if c.is_null() || !is_registered(source, c, kind) {
            continue;
        }
        if c.read::<Address>() != Some(cue_vt) {
            continue;
        }
        if !skip_on.is_null() && is_registered(skip_on, c, kind) {
            continue;
        }
        if only_owner != 0 {
            if !testing {
                c_api::once_check(c);
            }
            if c_api::cue_owner(c) != only_owner {
                continue;
            }
        }
        return true;
    }
    false
}

/// Notify matching listeners of a company's notice from `source`, delivering with event source `target`.
fn notify_listeners(
    kind: u32,
    source: Address,
    target: Address,
    event: Address,
    due: f64,
    only_owner: u32,
    skip_on: Address,
) {
    let mut list = [Address::NULL; MAX];
    let n = snapshot(listeners(source, kind, 0), &mut list);
    if n == 0 {
        return;
    }
    let cue_vt = image::address_in(c_api::native_base(), cue::global::VTABLE.rva);
    let testing = c_api::owner_test() != 0;
    for &c in &list[..n] {
        if c.is_null() || !is_registered(source, c, kind) {
            continue;
        }
        if c.read::<Address>() != Some(cue_vt) {
            continue;
        }
        if !skip_on.is_null() && is_registered(skip_on, c, kind) {
            continue;
        }
        if only_owner != 0 {
            if !testing {
                c_api::once_check(c);
            }
            if c_api::cue_owner(c) != only_owner {
                continue;
            }
        }
        x4_needs::notify(cue_vt, c, target, due, kind, event);
    }
}

/// Run `f` inside slot `k`'s scope and faction (live), or directly in mock listener tests.
fn with_slot_scope(k: u32, f: impl FnOnce()) {
    if c_api::due_test() != 0 {
        f();
        return;
    }
    let entered = c_api::scope_slot() != k && c_api::scope_enter(k) != 0;
    if c_api::scope_slot() == k {
        let faction = c_api::trade_faction_enter(k) != 0;
        f();
        if faction {
            c_api::trade_faction_leave(k);
        }
    }
    if entered {
        c_api::scope_leave(k);
    }
}

/// Post-delivery hook for what a company is told (`COMPANY_TYPES`): recovers owned cues on `P_1`
/// after continue/hot-join and fans out a shared company's notices without crossing companies.
pub fn after(source: Opaque, event: Opaque, due: f64) {
    let first = c_api::first_player();
    if c_api::forward_on() == 0 || source.is_null() || event.is_null() || first.is_null() {
        return;
    }
    let src = Address::new(source.value());
    let source_slot = if src == first {
        1
    } else {
        (2..=PLAYER_SLOTS).find(|&k| c_api::slot_player(k) == src).unwrap_or(0)
    };
    if source_slot == 0 {
        return;
    }
    let ev = Address::new(event.value());
    let _ = catch(Filter::AccessViolation, || {
        let Some(table) = ev.read::<Address>().filter(|p| !p.is_null()) else {
            return;
        };
        let kind = x4_needs::event_type(table, ev);
        if !company_event(kind) {
            return;
        }
        handed_on(src.value(), ev.value(), || completed(kind, source_slot, src, ev, due));
    });
}

/// What `ev` of type `kind`, due at `due`, tells a company: X4 delivered it at `src`, the player of `source_slot`.
fn completed(kind: u32, source_slot: u32, src: Address, ev: Address, due: f64) {
    let first = c_api::first_player();
    // Step A: continue / hot-join recovery — owned slot k >= 2 cue left on P_1 (both modes).
    if source_slot >= 2
        && c_api::seated(source_slot) != 0
        && has_matching_listener(kind, first, source_slot, src)
    {
        with_slot_scope(source_slot, || {
            notify_listeners(kind, first, src, ev, due, source_slot, src);
        });
    }
    // Step B: co-op fan-out (never crosses split-company boundaries).
    if !slot_is_coop(source_slot) {
        return;
    }
    if source_slot >= 2 && has_matching_listener(kind, first, 1, Address::NULL) {
        notify_listeners(kind, first, first, ev, due, 1, Address::NULL);
    }
    for m in 2..=PLAYER_SLOTS {
        if m == source_slot || c_api::seated(m) == 0 || !slot_is_coop(m) {
            continue;
        }
        let player_m = c_api::slot_player(m);
        if player_m.is_null() {
            continue;
        }
        let own_has = has_matching_listener(kind, player_m, 0, Address::NULL);
        let p1_has = source_slot != 1 && has_matching_listener(kind, first, m, player_m);
        if !own_has && !p1_has {
            continue;
        }
        with_slot_scope(m, || {
            if own_has {
                notify_listeners(kind, player_m, player_m, ev, due, 0, Address::NULL);
            }
            if p1_has {
                notify_listeners(kind, first, player_m, ev, due, m, player_m);
            }
        });
    }
}

/// Missing and unreadable entries are empty, as are matching endpoints.
pub fn empty(entry: Address) -> bool {
    if entry.is_null() {
        return true;
    }
    let Some(begin) = entry.offset(proposed::BEGIN).read::<Address>() else {
        return true;
    };
    entry.offset(proposed::END).read::<Address>().is_none_or(|end| begin == end)
}

/// The test lookup ignores the creation flag.
fn listeners(source: Address, kind: u32, create: u8) -> Address {
    if c_api::due_test() != 0 {
        return c_api::due_test_lookup(source, kind);
    }
    let at = image::address_in(c_api::native_base(), event_source::function::GET_LISTENERS_FOR_TYPE.rva);
    let get: extern "C" fn(Address, u32, u8) -> Address = at.as_c_fn().expect("listener lookup");
    get(source, kind, create)
}

/// The one-entry stand-in retains the original link that the delivery pass reads after the list.
fn batch(entry: Address) -> Address {
    let fake = STATE.due_fake.address();
    let mut behind = Address::NULL;
    if !entry.is_null() {
        behind = entry.offset(proposed::NEXT).read().unwrap_or(Address::NULL);
    }
    STATE.due_fake.bytes.set([0; 48]);
    fake.offset(proposed::BEGIN).store_plain(fake);
    fake.offset(proposed::END).store_plain(fake.offset(8));
    fake.offset(proposed::NEXT).store_plain(behind);
    c_api::due_batched_add();
    fake
}

/// Force batching only for a seated player with no listeners when the first player has some,
/// or for a company's notice on `P_1` when a seated co-op slot has listeners.
pub fn lookup(source: Address, kind: u32, create: u8) -> Address {
    let entry = listeners(source, kind, create);
    let first = c_api::first_player();
    if c_api::forward_on() == 0 || source.is_null() || first.is_null() {
        return entry;
    }
    if source == first {
        if company_event(kind) && empty(entry) {
            for k in 2..=PLAYER_SLOTS {
                let player = c_api::slot_player(k);
                if !player.is_null()
                    && c_api::seated(k) != 0
                    && slot_is_coop(k)
                    && !empty(listeners(player, kind, 0))
                {
                    return batch(entry);
                }
            }
        }
        return entry;
    }
    for k in 2..=PLAYER_SLOTS {
        if c_api::slot_player(k) == source {
            if c_api::seated(k) != 0 && empty(entry) && !empty(listeners(first, kind, 0)) {
                return batch(entry);
            }
            break;
        }
    }
    entry
}

/// The order pass must pin the original routine before the listener lookup changes.
pub fn install() {
    if c_api::due_installed() != 0 {
        return;
    }
    if c_api::due_order() == 0 {
        c_api::due_reason(CText::of(c"event_order"));
    } else if c_api::page().is_null() || c_api::due_pin() == 0 {
        c_api::due_reason(CText::of(c"pins"));
    } else if c_api::due_patch() == 0 {
        c_api::due_reason(CText::of(c"site"));
    } else {
        c_api::due_set(1);
        c_api::due_reason(CText::of(c"-"));
    }
}

/// Retain ownership of the patch until the original call is back.
pub fn restore() {
    if c_api::due_installed() != 0 && c_api::due_unpatch() != 0 {
        c_api::due_set(0);
    }
}

#[cfg(test)]
mod trade_delivery_tests {
    use super::should_fan_out_trade;

    /// Verifies co-op trade fan-out runs only between distinct active co-op slots.
    #[test]
    fn coop_fans_out_between_distinct_coop_slots_only() {
        assert!(should_fan_out_trade(1, 2, true, true));
        assert!(should_fan_out_trade(2, 1, true, true));
        assert!(should_fan_out_trade(2, 3, true, true));
        assert!(!should_fan_out_trade(2, 2, true, true));
        assert!(!should_fan_out_trade(0, 2, true, true));
        assert!(!should_fan_out_trade(1, 0, true, true));
    }

    /// Verifies split-company mode never fans out trades across distinct player companies.
    #[test]
    fn split_company_never_crosses_between_slots() {
        assert!(!should_fan_out_trade(1, 2, true, false));
        assert!(!should_fan_out_trade(2, 1, false, true));
        assert!(!should_fan_out_trade(2, 3, false, false));
        assert!(!should_fan_out_trade(2, 3, false, true));
    }
}
