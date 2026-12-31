//! The libraries' exchange: player 1 and slot k's player change library vectors for a scope (nothing is copied
//! into them), and change back when it closes. SIMULATION-AFFECTING: the players' libraries are X4 state.
use x4::data::player;
use x4::{Address, Ordering};

use super::types::{AGENTS_AT, AGENTS_BYTES, INFLUENCE_AT, INFLUENCE_BYTES, KNOWN_AT, KNOWN_LIST_BYTES};

use super::c_api;
use super::kinds_resolve::kind_of;
use super::state::STATE;
use super::types::{KIND_OWN, KIND_SHARED, LIBRARY_BYTES};

// What makes a research show: the headquarters' research menu lists a research only when the universe's player knows it
// as one of the 'researchables' (IsKnownItem), where MD's add_encyclopedia_entry puts it; inside slot k's scope that
// player is P_k, so a script run as slot k (its Timelines reward, a plot copy) unhid its research in a list no menu
// reads (measured 15 Dec in a coop save: slot 2's Odachi research). Exchanged in the same scopes as the library, the
// list slot k's scripts add to is the one its menus read.
/// `N` bytes at `at` of the two players change places (rsch_swap: C's three memcpy, plain).
fn swap<const N: usize>(a: Address, b: Address, at: usize) {
    let (a_part, b_part) = (a.offset(at), b.offset(at));
    let held = a_part.load_plain::<[u8; N]>();
    a_part.store_plain(b_part.load_plain::<[u8; N]>());
    b_part.store_plain(held);
}

/// The two players' library vectors change places, with native_gate_research_known their researchables lists, and with
/// native_gate_diplomacy_company influence and diplomacy agents (rsch_exchange).
fn exchange(a: Address, b: Address) {
    swap::<LIBRARY_BYTES>(a, b, player::BLUEPRINTS);
    if STATE.known.is_set() {
        swap::<KNOWN_LIST_BYTES>(a, b, KNOWN_AT);
    }
    if STATE.diplomacy.is_set() {
        swap::<INFLUENCE_BYTES>(a, b, INFLUENCE_AT);
        swap::<AGENTS_BYTES>(a, b, AGENTS_AT);
    }
    STATE.exchanges.fetch_add(1, Ordering::SeqCst);
}

/// The player whose object holds `player`'s library while slot `open`'s and player 1's are exchanged (0: none are).
fn held_by(player: u32, open: u32) -> u32 {
    match player {
        1 if open != 0 => open,
        k if k == open => 1,
        k => k,
    }
}

/// The player object that holds `player`'s library now: a slot's scope has the shared one in the slot's own object.
pub(crate) fn holder(player: u32) -> Address {
    c_api::player(held_by(player, STATE.open.get()))
}

/// The blueprints and the research of two player objects change places, nothing else of theirs; whoever does it does it again
/// when the question is answered (`company_accounts::yards`).
pub(crate) fn exchange_libraries(a: Address, b: Address) {
    swap::<LIBRARY_BYTES>(a, b, player::BLUEPRINTS);
}

/// Two lists, blueprints and research.
pub(crate) type Library = [u8; LIBRARY_BYTES];

/// That of a player who knows nothing: both lists without a place in memory.
pub(crate) const NO_LIBRARY: Library = [0; LIBRARY_BYTES];

/// The same with a library that no player object has.
pub(crate) fn exchange_library_with(a: Address, other: &mut Library) {
    let part = a.offset(player::BLUEPRINTS);
    let held = part.load_plain::<Library>();
    part.store_plain(*other);
    *other = held;
}

/// Player 1 and slot k's player exchange libraries until `close(k)`; true when this call did it (rsch_open_for).
pub fn open_for(k: u32) -> bool {
    let p1 = c_api::player(1);
    let pk = c_api::player(k);
    if !STATE.armed.is_set() || k < 2 || p1.is_null() || pk.is_null() || p1 == pk {
        return false;
    }
    if STATE.open.get() != 0 {
        STATE.nested.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    exchange(p1, pk);
    STATE.open.set(k);
    true
}

/// The exchange of `open_for(k)` back (rsch_close).
pub fn close(k: u32) {
    let p1 = c_api::player(1);
    let pk = c_api::player(k);
    if STATE.open.get() == 0 || STATE.open.get() != k {
        return;
    }
    if !p1.is_null() && !pk.is_null() {
        exchange(p1, pk);
    }
    STATE.open.set(0);
}

/// Slot k's own scope opens: in coop it shows the one shared library (rsch_slot_enter).
pub fn slot_enter(k: u32) {
    if STATE.armed.is_set() && kind_of(k) == KIND_SHARED {
        let _ = open_for(k);
    }
}

/// Slot k's own scope closes (rsch_slot_leave).
pub fn slot_leave(k: u32) {
    if STATE.armed.is_set() {
        close(k);
    }
}

/// A scope in which X4's own player stands for slot k: in factions mode it shows slot k's library
/// (rsch_view_enter).
pub fn view_enter(k: u32) {
    if STATE.armed.is_set() && kind_of(k) == KIND_OWN {
        let _ = open_for(k);
    }
}

/// That scope closes (rsch_view_leave).
pub fn view_leave(k: u32) {
    if STATE.armed.is_set() {
        close(k);
    }
}

#[cfg(test)]
mod tests {
    use super::held_by;

    /// Only the two that are exchanged stand for each other.
    #[test]
    fn a_library_is_found_in_a_scope() {
        assert_eq!([1, 2, 3].map(|player| held_by(player, 0)), [1, 2, 3]);
        assert_eq!([1, 2, 3].map(|player| held_by(player, 2)), [2, 1, 3]);
    }
}
