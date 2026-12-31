//! Arming: the pins, then the claims on the UI guard's entries, before the guard installs and the first tick.
use x4::Ordering::SeqCst;
use x4::{CText, Row};

use super::c_api::{self, FAMILY_FACTION, GUARD_ENTRIES_MAX, GUARD_KIND_FFI};
use super::claims::COUNT as CLAIM_COUNT;
use super::pins_verify::pins;
use super::reads_resolve;
use super::state::STATE;
use super::types::{Mapping, RX_IDLE};

/// Arming refused: the reason kept; false (uifac_refuse).
fn refuse(why: CText) -> bool {
    STATE.arm_why.set(why);
    false
}

/// After gate.ui_replay (with the family) and gate.ui_guard, before the guard installs: the claims; false and why
/// when refused (uifac_arm_using).
pub fn arm_using() -> bool {
    if STATE.armed.is_set() {
        return true;
    }
    if c_api::replay_armed() == 0 || c_api::families() & FAMILY_FACTION == 0 {
        return refuse(CText::of(c"needs_family"));
    }
    if c_api::guard_armed() == 0 {
        return refuse(CText::of(c"needs_ui_guard"));
    }
    if c_api::guard_installed() != 0 {
        return refuse(CText::of(c"after_install"));
    }
    for c in 0..CLAIM_COUNT {
        let name = STATE.claims.at(c).name.bytes().expect("uifac_claims name");
        let mut found = GUARD_ENTRIES_MAX;
        let mut i = 0u32;
        while i < c_api::guard_count() && i < GUARD_ENTRIES_MAX {
            if c_api::guard_kind(i) == GUARD_KIND_FFI
                && c_api::guard_name(i).bytes().expect("uiguard_tab name") == name
            {
                found = i; // the last equal entry, as C's loop keeps it
            }
            i += 1;
        }
        if found == GUARD_ENTRIES_MAX {
            STATE.missing.with_mut(|m| {
                Row::begin(m).append_text("claim:").append_ctext(STATE.claims.at(c).name);
            });
            return refuse(c_api::missing_text());
        }
        STATE.guard_of.set_at(c, found as u16);
    }
    STATE.claim_at.fill(None);
    c_api::guard_unclaim();
    for c in 0..CLAIM_COUNT {
        let guard = u32::from(STATE.guard_of.at(c));
        if c_api::guard_claim(guard) == 0 {
            // another family's entry: nothing claimed
            c_api::guard_unclaim();
            STATE.claim_at.fill(None);
            let claim_why = c_api::guard_claim_why();
            STATE.missing.with_mut(|m| {
                Row::begin(m).append_ctext(claim_why).append_text(":").append_ctext(STATE.claims.at(c).name);
            });
            return refuse(c_api::missing_text());
        }
        STATE.claim_at.set_at(guard as usize, Some(c as u8));
    }
    reads_resolve::claim();
    for x in &STATE.rx {
        x.state.set(RX_IDLE);
        x.seq.set(0);
        x.count.set(0);
        x.next.set(0);
        x.length.set(0);
        x.claim.set(0);
        x.subject_at.set(0);
        x.token.set(0);
        x.buf.fill(0);
    }
    STATE.map.fill(Mapping::EMPTY);
    STATE.map_count.set(0);
    STATE.map_next.set(0);
    STATE.seq.set(0);
    STATE.token_seq.set(0);
    STATE.pad.set(0);
    STATE.guess.set((0, 0, 0));
    STATE.hash.set(0);
    STATE.ring_head.set(0);
    STATE.ring_tail.set(0);
    for counter in [
        &STATE.captured,
        &STATE.refused,
        &STATE.records_out,
        &STATE.parts_out,
        &STATE.dropped,
        &STATE.records_in,
        &STATE.parts_in,
        &STATE.torn,
        &STATE.ran,
        &STATE.skipped,
        &STATE.scopes,
        &STATE.scope_same,
        &STATE.tokens_mapped,
        &STATE.tokens_unknown,
        &STATE.views,
        &STATE.views_nested,
        &STATE.views_refused,
    ] {
        counter.store(0, SeqCst);
    }
    STATE.view_open.set(false);
    STATE.why.set(CText::of(c"-"));
    STATE.arm_why.set(CText::of(c"-"));
    STATE.armed.set(true);
    true
}

/// gate.ui_faction(): before the first tick, on the UI thread; the pins first (uifac_arm).
pub fn arm() -> bool {
    if STATE.armed.is_set() {
        return arm_using();
    }
    if c_api::issued() != 0 {
        return refuse(CText::of(c"after_first_tick"));
    }
    if x4::os::thread_id() != c_api::ui_thread() {
        return refuse(CText::of(c"thread"));
    }
    if !pins() {
        let rva = c_api::pin_failed_rva();
        STATE.pin_why.with_mut(|w| {
            Row::begin(w).append_text("pins_ui_faction:").append_hex(rva);
        });
        return refuse(c_api::pin_why_text());
    }
    if c_api::trade_pins() == 0 {
        let rva = c_api::pin_failed_rva();
        STATE.pin_why.with_mut(|w| {
            Row::begin(w).append_text("pins_ui_trade:").append_hex(rva);
        });
        return refuse(c_api::pin_why_text()); // the scope, the owner
    }
    STATE.entry_fn.set(None);
    arm_using()
}

/// The replay's first pass (fail closed): a family named but never armed leaves its entries to the guard.
pub fn ready() -> bool {
    if c_api::families() & FAMILY_FACTION == 0 {
        return true;
    }
    if !STATE.armed.is_set() {
        STATE.why.set(CText::of(c"ui_faction_not_armed"));
        return false;
    }
    if c_api::guard_armed() == 0 {
        STATE.why.set(CText::of(c"ui_faction_need_guard"));
        return false;
    }
    true
}
