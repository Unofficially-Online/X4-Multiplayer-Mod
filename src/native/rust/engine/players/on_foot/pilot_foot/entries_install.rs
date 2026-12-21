//! The swap of the context vector's entries: X4 pushes its FIRST_PERSON callback once at start and once per
//! FirstPersonController it builds, so a client holds two or more entries; every one becomes ours, a later one
//! at the next pass. With K3's look patch (kept C) they make the install.
use x4::Address;
use x4::data::input;

use super::bank_compute;
use super::state::{STATE, count};
use super::types::{FootState, VECTOR_LIMIT, kind};
use super::{c_api, input_object, look_swap, read_pointer};

/// Every entry of the input object's context vector holding `from` becomes `to`: the number swapped, -1 if one
/// could not be (pfoot_swap_all).
fn swap_all(input_of: Address, from: Address, to: Address) -> i32 {
    let Some(begin) = read_pointer(input_of.offset(input::proposed::CONTEXT_CALLBACKS)) else { return -1 };
    let Some(end) = read_pointer(input_of.offset(input::proposed::CONTEXT_CALLBACKS_END)) else { return -1 };
    let entry_bytes = size_of::<usize>();
    if begin.is_null()
        || end.value() < begin.value()
        || (end.value() - begin.value()) / entry_bytes > VECTOR_LIMIT
    {
        return -1;
    }
    let mut swapped = 0;
    let mut p = begin;
    while p.value() < end.value() {
        if read_pointer(p) == Some(from) {
            if c_api::swap8(p, from, to) == 0 {
                return -1;
            }
            swapped += 1;
        }
        p = p.offset(entry_bytes);
    }
    swapped
}

/// X4's FIRST_PERSON callback as the state holds it (the image's, or a test's).
fn original() -> Address {
    c_api::context_original_address()
}

/// Whether installing on slot 1's own client must emit an initial FIRST_PERSON=1 edge because X4 already
/// activated FIRST_PERSON during pre-window load while the canonical bank starts at 0.
fn should_emit_initial_fp_edge(
    local_on: bool,
    replayed_on: bool,
    state: FootState,
    capturing: bool,
    capture_slot: u32,
) -> bool {
    local_on && !replayed_on && state == FootState::WALKING && capturing && capture_slot == 1
}

/// Every entry swapped and the look patch on: true, or false with nothing changed (pfoot_install).
pub fn install() -> bool {
    let input_of = input_object();
    if STATE.installed.is_set() {
        return true;
    }
    let Some(input_of) = input_of else { return false };
    if original().is_null()
        || c_api::vector_find(input_of, original()) == 0
        || c_api::vector_find(input_of, c_api::context_hook()) != 0
    {
        return false;
    }
    let swapped = swap_all(input_of, original(), c_api::context_hook());
    if swapped < 1 || !look_swap::install() {
        let _ = swap_all(input_of, c_api::context_hook(), original());
        return false;
    }
    STATE.entries.set(swapped as u32);
    STATE.installed.set(true);
    STATE.restored.set(false);
    let active = u8::from(STATE.on.is_set());
    bank_compute::canonicalize(active);
    let flag = input_of.offset(input::proposed::FIRST_PERSON_CONTEXT).load_plain::<u8>();
    let local_on = flag != 0;
    STATE.local_fp.set(i32::from(local_on));
    if should_emit_initial_fp_edge(
        local_on,
        STATE.on.is_set(),
        STATE.state.get(),
        c_api::capturing() != 0,
        c_api::capture_slot(),
    ) && c_api::record_event(kind::SPACE, input::proposed::CONTEXT_FIRST_PERSON, 1) != 0
    {
        count(&STATE.edges_recorded);
    }
    true
}

/// Every pass: an entry pushed since is swapped too; then none of X4's is left, at least one is ours and the look
/// patch holds (pfoot_intact).
pub fn intact() -> bool {
    let input_of = input_object();
    let Some(input_of) = input_of.filter(|_| STATE.installed.is_set()) else { return false };
    let more = swap_all(input_of, original(), c_api::context_hook());
    if more < 0 {
        return false;
    }
    if more > 0 {
        STATE.entries.set(STATE.entries.get().wrapping_add(more as u32));
        STATE.entries_late.fetch_add(i64::from(more), x4::Ordering::SeqCst);
    }
    c_api::vector_find(input_of, c_api::context_hook()) >= 1
        && c_api::vector_find(input_of, original()) == 0
        && look_swap::intact()
}

/// At the stop: X4's entries and the look site back (pfoot_uninstall).
pub fn uninstall() {
    super::sensitivities_read::restore_fp_sensitivities();
    let input_of = input_object();
    if !STATE.installed.is_set() {
        STATE.restored.set(true);
        return;
    }
    let look = look_swap::uninstall();
    let back = input_of.is_some_and(|input_of| {
        swap_all(input_of, c_api::context_hook(), original()) >= 0
            && c_api::vector_find(input_of, c_api::context_hook()) == 0
    });
    if back && look {
        STATE.installed.set(false);
        STATE.restored.set(true);
    } else {
        STATE.restored.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::{FootState, should_emit_initial_fp_edge};

    /// Focused slot 1 starting on foot must emit an initial FIRST_PERSON=1 edge so replay propagates
    /// FIRST_PERSON=1 deterministically to all clients after install() canonicalizes the bank to 0.
    #[test]
    fn focused_slot1_walking_start_emits_initial_first_person_edge() {
        assert!(should_emit_initial_fp_edge(true, false, FootState::WALKING, true, 1));
    }

    /// Unfocused starts, non-walking starts, remote/joiner slots, non-capturing clients, and already-on
    /// replay states must never emit a synthetic FIRST_PERSON=1 edge.
    #[test]
    fn non_focused_or_non_slot1_walking_starts_do_not_emit_initial_edge() {
        assert!(!should_emit_initial_fp_edge(false, false, FootState::WALKING, true, 1));
        assert!(!should_emit_initial_fp_edge(true, true, FootState::WALKING, true, 1));
        assert!(!should_emit_initial_fp_edge(true, false, FootState::WALKING, false, 1));
        assert!(!should_emit_initial_fp_edge(true, false, FootState::WALKING, true, 2));
        assert!(!should_emit_initial_fp_edge(true, false, FootState::SEATED, true, 1));
        assert!(!should_emit_initial_fp_edge(true, false, FootState::DOCKED, true, 1));
        assert!(!should_emit_initial_fp_edge(true, false, FootState::POST, true, 1));
        assert!(!should_emit_initial_fp_edge(true, false, FootState::LEAVING, true, 1));
    }
}
