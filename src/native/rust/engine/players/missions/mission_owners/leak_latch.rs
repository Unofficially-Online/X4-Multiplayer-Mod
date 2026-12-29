//! The mission behind a signal leak is the first player's who opened it, as if they had accepted its offer:
//! X4's contact, voice and briefing come in later frames, which were nobody's and so player 1's.
//! SIMULATION-AFFECTING: X4's scan runs for every player object on every PC; the offers are the session's.
use x4::data::{cue, mission_manager};
use x4::{Address, Ordering, Row};

use super::c_api::{self, NAME_BYTES, OFFER_ENTRY_BYTES, sample_u64};
use super::claims_set;
use super::owners_find::{definition_of, is_cue_at, slot_of};
use super::state::{STATE, count};
use super::types::{DEPTH, LEAK_STEP, OFFERS_MAX, SLOTS_U32, VECTOR_END};

/// X4's one step that tells an offer that its leak was opened, by its own name (mpp_leak_step).
fn leak_step(made: Address) -> bool {
    let mut name = [0u8; NAME_BYTES];
    let n = c_api::cue_string_at(definition_of(made).value().wrapping_add(cue::OWN_NAME), &mut name);
    n > 0 && &name[..n as usize] == LEAK_STEP
}

/// The manager's list of offers as (begin, entries); None when unreadable or malformed (mpp_offers_of).
fn offers() -> Option<(Address, usize)> {
    let m = c_api::mission_manager();
    if m.is_null() {
        return None;
    }
    let begin = sample_u64(m.offset(mission_manager::OFFERS))?;
    let end = sample_u64(m.offset(mission_manager::OFFERS + VECTOR_END))?;
    if begin == 0 || end < begin {
        return None;
    }
    let n = (end - begin) as usize / OFFER_ENTRY_BYTES;
    (n <= OFFERS_MAX).then_some((Address::new(begin as usize), n))
}

/// The offer this step stands under: the nearest cue from it upwards that the manager lists, 0 none
/// (mpp_offer_above).
pub fn offer_above(step: Address) -> u64 {
    let Some((begin, n)) = offers() else {
        return 0;
    };
    let mut at = step;
    for _ in 0..DEPTH {
        if !is_cue_at(at) {
            return 0;
        }
        let Some(id) = sample_u64(at.offset(cue::ID)) else {
            return 0;
        };
        if id != 0 && (0..n).any(|i| sample_u64(begin.offset(i * OFFER_ENTRY_BYTES)) == Some(id)) {
            return id;
        }
        let Some(parent) = sample_u64(at.offset(cue::PARENT)) else {
            return 0;
        };
        at = Address::new(parent as usize);
    }
    0
}

/// An instance was made: of the leak's step, its offer is for good the player's whose scan runs now; an offer
/// somebody has stays theirs (mpp_leak_opened).
pub fn opened(made: Address) {
    if !leak_step(made) {
        return;
    }
    let k = c_api::scanner();
    count(&STATE.counts.leaks);
    if slot_of(made) != 0 {
        return;
    }
    let offer = if (1..=SLOTS_U32).contains(&k) { offer_above(made) } else { 0 };
    let given = offer != 0 && claims_set::claim_id(k, offer);
    count(if given { &STATE.counts.leak_claims } else { &STATE.counts.leak_none });
}

/// ` leaks=<opened, a mission behind it>/<given to who opened it>/<nobody's and left so: 0>`: alike on every
/// PC (mpp_status_leaks).
pub fn status(row: &mut Row<'_>) {
    row.key("leaks").append_i64(STATE.counts.leaks.load(Ordering::SeqCst));
    for counter in [&STATE.counts.leak_claims, &STATE.counts.leak_none] {
        row.append_text("/").append_i64(counter.load(Ordering::SeqCst));
    }
}
