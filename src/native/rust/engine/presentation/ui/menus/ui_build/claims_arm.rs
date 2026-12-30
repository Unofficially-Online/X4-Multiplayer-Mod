//! Arming (C's control.h), from Lua after gate.ui_replay and gate.ui_guard, before the first tick: the pins of the
//! plot functions and of ui_construct, X4's functions bound, every claim found in the guard's table by name and
//! claimed for the families the replay runs, everything counted from zero; and each slot's faction ID.
use core::ffi::c_int;
use core::sync::atomic::Ordering::SeqCst;

use x4::data::lua;
use x4::{CText, Row};

use super::c_api;
use super::refusal_note::open_reset;
use super::state::STATE;
use super::types::{CLAIMS, CoordFn, FACTION_ID, FAMILIES, FAMILY_BUILD, Fns, GUARD_MAX, Rx, SLOTS};

/// Arming refused for `why` (kept for the Lua answer): 0.
pub fn refuse(why: CText) -> c_int {
    STATE.arm_why.set(why);
    0
}

/// Arming refused for the text `text` writes into `buffer` (C's snprintf into a static buffer that arm_why keeps).
fn refuse_with<const N: usize>(buffer: &x4::Cell<[u8; N]>, text: impl FnOnce(&mut Row<'_>)) -> c_int {
    buffer.with_mut(|out| {
        let mut row = Row::begin(out);
        text(&mut row);
    });
    refuse(c_api::buffer_text(buffer))
}

/// True when the plot functions are the pinned ones; else the failing RVA goes to pin_failed_rva.
pub fn pins() -> bool {
    for index in 0..c_api::pin_count() {
        if c_api::pin_holds(index) == 0 {
            c_api::set_pin_failed(c_api::pin_rva(index));
            return false;
        }
    }
    c_api::plot_pins() != 0
}

/// The claims found in the guard's table and claimed, the counters reset: 1, or 0 with arm_why.
pub fn arm_using(factions: c_int) -> c_int {
    if STATE.armed.get() != 0 {
        return if STATE.factions.get() == c_int::from(factions != 0) {
            1
        } else {
            refuse(CText::of(c"rerun"))
        };
    }
    if c_api::replay_armed() == 0 || c_api::families() & FAMILIES == 0 {
        return refuse(CText::of(c"needs_family"));
    }
    if c_api::guard_armed() == 0 {
        return refuse(CText::of(c"needs_ui_guard"));
    }
    if c_api::guard_installed() != 0 {
        return refuse(CText::of(c"after_install"));
    }
    for claim in 0..CLAIMS as u32 {
        let Some(found) = guard_entry_of(claim) else {
            return refuse_with(&STATE.missing, |row| {
                row.append_text("claim:").append_ctext(c_api::claim_name(claim));
            });
        };
        STATE.guard_of.set_at(claim as usize, found);
    }
    STATE.claim_at.fill(c_api::NO_CLAIM);
    c_api::unclaim_all();
    for claim in 0..CLAIMS as u32 {
        if c_api::families() & c_api::claim_family(claim) == 0 {
            continue;
        }
        let guard = STATE.guard_of.at(claim as usize);
        if c_api::claim_guard(u32::from(guard)) == 0 {
            c_api::unclaim_all();
            STATE.claim_at.fill(c_api::NO_CLAIM);
            return refuse_with(&STATE.missing, |row| {
                row.append_ctext(c_api::claim_why()).append_text(":").append_ctext(c_api::claim_name(claim));
            });
        }
        STATE.claim_at.set_at(usize::from(guard), c_api::claim_entry(claim));
    }
    counters_reset(factions);
    c_api::construct_reset();
    STATE.cid_on.set(c_int::from(c_api::families() & FAMILY_BUILD != 0 && STATE.construct_ready.get() != 0));
    STATE.arm_why.set(CText::of(c"-"));
    STATE.armed.set(1);
    1
}

/// Claim `claim`'s entry in the guard's table: the last FFI entry of its name, None when there is none.
fn guard_entry_of(claim: u32) -> Option<u16> {
    let mut found = None;
    let count = c_api::guard_count().min(GUARD_MAX as u32);
    for index in 0..count {
        if c_api::guard_entry_names(index, claim) != 0 {
            found = Some(index as u16);
        }
    }
    found
}

/// The mode kept, the open batch, the received batches, the ring, the receipt and the counters from zero.
fn counters_reset(factions: c_int) {
    STATE.factions.set(c_int::from(factions != 0));
    open_reset();
    super::plot_size::forget();
    STATE.seq.set(0);
    STATE.rx.fill(Rx::EMPTY);
    STATE.ring_head.set(0);
    STATE.ring_tail.set(0);
    STATE.frame_tick.set(0);
    STATE.sale_count.set(0);
    STATE.frame_batches.set(0);
    STATE.frame_hash.set(0);
    for counter in [
        &STATE.captured,
        &STATE.refused,
        &STATE.batches_out,
        &STATE.parts_out,
        &STATE.dropped,
        &STATE.parts_in,
        &STATE.torn,
        &STATE.batches_in,
        &STATE.records_ran,
        &STATE.records_skipped,
        &STATE.lua_records,
        &STATE.checks,
    ] {
        counter.store(0, SeqCst);
    }
}

/// Slot k's faction ID from "id1,id2,..." in slot order (letters, digits, '_'; the text ends at its first zero):
/// true, or false when malformed (nothing kept). None (C's NULL) keeps nothing and is true.
pub fn faction_ids(csv: Option<&[u8]>) -> bool {
    STATE.faction_id.fill([0; _]);
    let Some(csv) = csv else {
        return true;
    };
    let mut text = csv.split(|&b| b == 0).next().unwrap_or(&[]);
    for slot in 0..SLOTS {
        if text.is_empty() {
            break;
        }
        let end = text.iter().position(|&b| b == b',');
        let id = &text[..end.unwrap_or(text.len())];
        if id.len() > FACTION_ID || !id.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_') {
            STATE.faction_id.fill([0; _]);
            return false;
        }
        STATE.faction_id.with_mut(|ids| {
            for (to, &from) in ids[slot].iter_mut().zip(id) {
                *to = from as core::ffi::c_char;
            }
            ids[slot][id.len()] = 0;
        });
        match end {
            Some(end) => text = &text[end + 1..],
            None => break,
        }
    }
    true
}

/// gate.ui_build(factions): the pins checked and X4's functions bound, then the arming above: 1, or 0 with arm_why.
pub fn arm(factions: c_int) -> c_int {
    if STATE.armed.get() != 0 {
        let ok = arm_using(factions);
        if ok != 0 && c_api::families() & FAMILY_BUILD != 0 && c_api::plot_install() == 0 {
            return refuse(CText::of(c"plot_hook"));
        }
        return ok;
    }
    if c_api::tick() != 0 {
        return refuse(CText::of(c"after_first_tick"));
    }
    if x4::os::thread_id() != c_api::ui_thread() {
        return refuse(CText::of(c"thread"));
    }
    if c_api::families() & FAMILY_BUILD != 0 && !pins() {
        return refuse_with(&STATE.build_pin_why, |row| {
            row.append_text("pins_ui_build:").append_hex(c_api::pin_failed());
        });
    }
    if c_api::families() & FAMILY_BUILD != 0 && c_api::construct_pins() == 0 {
        return refuse_with(&STATE.construct_pin_why, |row| {
            row.append_text("pins_ui_construct:").append_hex(c_api::pin_failed());
        });
    }
    STATE.fns.set(Fns {
        entry: None,
        plot_size: Some(lua::proposed::function::GET_BUILD_PLOT_SIZE.as_c_fn::<CoordFn>()),
        plot_center: Some(lua::proposed::function::GET_BUILD_PLOT_CENTER_OFFSET.as_c_fn::<CoordFn>()),
    });
    if c_api::families() & FAMILY_BUILD != 0 {
        c_api::construct_bind();
        STATE.construct_ready.set(1);
    }
    let ok = arm_using(factions);
    if ok != 0 && c_api::families() & FAMILY_BUILD != 0 && c_api::plot_install() == 0 {
        STATE.armed.set(0);
        return refuse(CText::of(c"plot_hook"));
    }
    ok
}
