//! A received UICS_OP event's check, and its apply on every client at one tick: slot 1 canonically, slot k in its
//! scope. A click whose state changed by then is stale.
use x4::guard::{self, Filter};
use x4::{Address, CText};

use super::c_api::{self, HackFn, REF, SlotArg, TransportFn, Why};
use super::classes_read::{
    CLASS_AIRLOCK, CLASS_CONTROL, CLASS_HACK, CLASS_TELEPORT, CLASS_TRANSPORT, is_switch, is_zone,
    slot_performs, verdict,
};
use super::clicks_resolve::goto_run;
use super::performs_filter::call;
use super::seats_resolve::{other_slot_seat, slot_airlock};
use super::state::{STATE, bump};
use super::types::{MODE_APPLY, NAME_MAX, TYPE_MAX};

/// The event's class: 4 bytes after its reference and its action byte, low byte first.
fn class_of(data: &[u8]) -> u32 {
    u32::from_le_bytes([data[REF + 1], data[REF + 2], data[REF + 3], data[REF + 4]])
}

/// The guard's trampoline of a claimed entry as the C function `F`, None when the entry is not claimed.
fn trampoline<F: x4::facts::CFn>(index: u32) -> Option<F> {
    if index < c_api::guard_max() { c_api::code::<F>(c_api::guard_trampoline(index)) } else { None }
}

/// A received event: its length, its name and a class this build lets the slot use (uics_event_ok).
pub fn event_ok(slot: u32, _op: u32, data: &[u8], why: Why) -> bool {
    let n = data.len();
    if !STATE.arming.armed.is_set()
        || n < REF + 1 + 4 + 1 + 1
        || data[REF + 5] < 1
        || usize::from(data[REF + 5]) > NAME_MAX
        || n < REF + 6 + usize::from(data[REF + 5])
    {
        why.set(c"ui_compslot");
        return false;
    }
    let class = class_of(data);
    let at = REF + 6 + usize::from(data[REF + 5]); // a hack: the type's id follows the name
    let malformed = if class == CLASS_HACK {
        n < at + 2 || data[at] < 1 || usize::from(data[at]) > TYPE_MAX || n != at + 1 + usize::from(data[at])
    } else {
        n != at
    };
    if malformed {
        why.set(c"ui_compslot");
        return false;
    }
    if verdict(slot, class) == 0 {
        why.set(c"ui_compslot_class"); // a class this build does not let the slot use
        return false;
    }
    true
}

/// A placed bomb's action of slot k: X4's own perform as slot k's player, in its scope only (uics_bomb_run).
pub fn bomb_run(slot: u32, runtime: u64, name: CText, action: u32, class: u32, why: Why) -> bool {
    if c_api::scope_slot() != slot {
        bump(&STATE.counts.stale);
        bump(&STATE.counts.bomb_stale);
        return true;
    }
    if !call(MODE_APPLY, runtime, name, action, class) {
        why.set(c"ui_compslot_fault");
        return false;
    }
    let ran = STATE.call.ran.get() != 0;
    bump(if ran { &STATE.counts.applied } else { &STATE.counts.stale });
    bump(if ran { &STATE.counts.bomb_applied } else { &STATE.counts.bomb_stale });
    true
}

/// A device switched on or off, or match speed: X4's own perform, slot 1 canonically, slot k in its scope and with its
/// company as the player's, which X4 asks for (uics_switch_run).
pub fn switch_run(slot: u32, runtime: u64, name: CText, action: u32, class: u32, why: Why) -> bool {
    if slot >= 2 && c_api::scope_slot() != slot {
        bump(&STATE.counts.stale);
        bump(&STATE.counts.switch_stale);
        return true;
    }
    let company = slot >= 2 && c_api::company_enter(slot) != 0;
    let called = call(MODE_APPLY, runtime, name, action, class);
    if company {
        c_api::company_leave(slot);
    }
    if !called {
        why.set(c"ui_compslot_fault");
        return false;
    }
    let ran = STATE.call.ran.get() != 0;
    bump(if ran { &STATE.counts.applied } else { &STATE.counts.stale });
    bump(match (ran, STATE.call.did.get() != 0) {
        (false, _) => &STATE.counts.switch_stale,
        (true, true) => &STATE.counts.switch_applied,
        (true, false) => &STATE.counts.switch_refused,
    });
    true
}

/// The question's Yes: X4's export as X4's player, slot 1 canonically, slot k in its scope.
fn hack_run(slot: u32, runtime: u64, name: &[u8], data: &[u8], length: usize, why: Why) -> bool {
    let hack = match STATE.seams.hack.get() {
        Some(test) => Some(test),
        None => trampoline::<HackFn>(STATE.arming.hack_index.get()),
    };
    let typed = usize::from(data[REF + 6 + length]);
    let mut kind = [0u8; TYPE_MAX + 1];
    let target = SlotArg::of(runtime, name);
    kind[..typed].copy_from_slice(&data[REF + 7 + length..REF + 7 + length + typed]);
    kind[typed] = 0;
    let hack = match hack {
        Some(hack) if !(slot >= 2 && (c_api::scope_slot() != slot || c_api::walking_fpc(slot).is_null())) => {
            hack
        }
        _ => {
            bump(&STATE.counts.stale);
            bump(&STATE.counts.hack_stale);
            return true;
        }
    };
    if guard::catch(Filter::AccessViolation, || c_api::hack(hack, &target, &kind)).is_err() {
        bump(&STATE.counts.faults);
        why.set(c"ui_compslot_fault");
        return false;
    }
    bump(&STATE.counts.applied);
    bump(&STATE.counts.hack_applied);
    true
}

/// X4's TransportPlayerToTarget through its trampoline under the guard: false with the fault counted.
fn transport_guarded(transport: TransportFn, target: &SlotArg, why: Why) -> bool {
    if guard::catch(Filter::AccessViolation, || c_api::transport(transport, target)).is_err() {
        bump(&STATE.counts.faults);
        why.set(c"ui_compslot_fault");
        return false;
    }
    true
}

/// The transporter command's trampoline, or a test's stand-in.
fn transport_function() -> Option<TransportFn> {
    match STATE.seams.transport.get() {
        Some(test) => Some(test),
        None => trampoline::<TransportFn>(STATE.arming.transport_index.get()),
    }
}

/// The apply: slot 1 canonical, slot k in its scope (uics_run, from ui_replay's uirep_run_native).
pub fn run(slot: u32, data: &[u8], why: Why) -> bool {
    let mut runtime = 0u64;
    let mut component = Address::NULL;
    let mut name = [0u8; NAME_MAX + 1];
    let resolved = c_api::resolve(data, &mut runtime, &mut component);
    if resolved < 0 {
        why.set(c"ui_ref_mismatch");
        return false;
    }
    if resolved == 0 {
        bump(&STATE.counts.stale);
        return true;
    }
    let class = class_of(data);
    let length = usize::from(data[REF + 5]);
    name[..length].copy_from_slice(&data[REF + 6..REF + 6 + length]);
    name[length] = 0;
    if class == CLASS_HACK {
        return hack_run(slot, runtime, &name, data, length, why);
    }
    if class == CLASS_TELEPORT {
        return goto_run(slot, runtime, data[REF], why); // "Go to Ship"
    }
    if slot >= 2 && class == CLASS_TRANSPORT {
        // A walking slot's travel to a place: X4's own export in the slot's scope, where its player is X4's player;
        // the event it posts is noted as the slot's. Never a zone: a slot's spacesuit is the airlock class.
        let transport = transport_function();
        let target = SlotArg::of(runtime, &name);
        let transport = match transport {
            Some(transport)
                if c_api::transport_installed() != 0
                    && !is_zone(component)
                    && !c_api::walking_fpc(slot).is_null()
                    && c_api::scope_slot() == slot =>
            {
                transport
            }
            _ => {
                bump(&STATE.counts.stale);
                return true;
            }
        };
        let wait = c_api::transport_note(slot, runtime);
        c_api::booth_before(slot, component, c_api::buffer_text(&name));
        let ok = transport_guarded(transport, &target, why);
        // a second player's booth doors its press locked stay closed until the carry (release 7abdff868)
        c_api::booth_after(slot, if ok { wait } else { Address::NULL });
        if !ok {
            return false;
        }
        bump(&STATE.counts.applied);
        return true;
    }
    if is_switch(class) {
        return switch_run(slot, runtime, c_api::buffer_text(&name), u32::from(data[REF]), class, why);
    }
    if slot >= 2 && slot_performs(class) {
        return bomb_run(slot, runtime, c_api::buffer_text(&name), u32::from(data[REF]), class, why);
    }
    if class == super::crate_open::CRATE {
        super::crate_open::run(slot, component);
        return true;
    }
    if super::parts_apply::is_part(class) {
        super::parts_apply::run(slot, component, c_api::buffer_text(&name));
        return true;
    }
    if slot >= 2 && class == CLASS_CONTROL {
        // a seat in another ship than its own (c_kept_seat.h)
        if c_api::seat_walked_run(slot, component, c_api::buffer_text(&name), length as u32) == 0 {
            why.set(c"ui_compslot_seat");
            return false;
        }
        return true;
    }
    // Never X4's action for another player than its own: the slot's way out is the death module's.
    if slot >= 2 {
        let applied = slot_airlock(slot, class, component) && c_api::vehicle_ask(slot, c_api::issued()) != 0;
        bump(if applied { &STATE.counts.applied } else { &STATE.counts.stale });
        return true;
    }
    // Slot 1's "Use Spacesuit": X4's export, its eject; a place: its transporter connection's name.
    if class == CLASS_TRANSPORT {
        let transport = transport_function();
        let zone = is_zone(component);
        let target = if zone { SlotArg::of_text(runtime, c"") } else { SlotArg::of(runtime, &name) };
        let Some(transport) = transport else {
            bump(&STATE.counts.stale);
            return true;
        };
        if !zone {
            let _ = c_api::transport_note(1, runtime); // slot 1's own travel: its event is not a slot's
            c_api::booth_before(1, component, c_api::buffer_text(&name));
        }
        let ok = transport_guarded(transport, &target, why);
        if !zone {
            c_api::booth_after(1, Address::NULL);
        }
        if !ok {
            return false;
        }
        bump(&STATE.counts.applied);
        if zone {
            c_api::vehicle_allow(c_api::issued()); // the walking pass may adopt the suit
        }
        return true;
    }
    let action = c_api::seat_heard(class, u32::from(data[REF]), component);
    if !call(MODE_APPLY, runtime, c_api::buffer_text(&name), action, class) {
        why.set(c"ui_compslot_fault");
        return false;
    }
    let ran = STATE.call.ran.get() != 0;
    bump(if ran { &STATE.counts.applied } else { &STATE.counts.stale });
    // Slot 1's player is about to be in another vehicle: the walking pass may adopt it; not at a post of another
    // player's ship, whose own ship stays its own.
    if ran && slot == 1 && class == CLASS_CONTROL && other_slot_seat(component) {
        bump(&STATE.counts.posts_aboard);
        return true;
    }
    if ran && slot == 1 && (class == CLASS_AIRLOCK || class == CLASS_CONTROL) {
        c_api::vehicle_allow(c_api::issued());
    }
    true
}
