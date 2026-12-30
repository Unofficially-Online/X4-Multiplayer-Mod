//! The questions: X4's answer, or in factions mode "the player faction's" for an object of slot k's own company;
//! each records the object and the slot on the asking thread. SIMULATION-AFFECTING: X4 branches on the answer.
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{ATTACKED, LAST_SLOT};

/// An object's true owner (a C test's, else ui_trade's) (fnot_owner_of).
fn owner_of(object: Address) -> Address {
    match STATE.owner_test.get() {
        Some(test) => c_api::owner_by_test(test, object),
        None => c_api::trade_owner(object),
    }
}

/// Slot k (2..N) whose own company `owner` is (its persistent company faction, pilot ship owner, or seated ship
/// owner), 0 none (fnot_company).
fn company(owner: Address) -> u32 {
    if owner.is_null() {
        return 0;
    }
    let count = c_api::pilot_slot_count();
    let live = STATE.owner_test.get().is_none();
    for k in 2..=LAST_SLOT {
        if live {
            let faction = c_api::slot_faction(k);
            if !faction.is_null() && faction == owner {
                return k;
            }
        }
        let mut ship = if k <= count { c_api::pilot_slot_object(k - 1) } else { Address::NULL };
        if live && !ship.is_null() {
            let runtime = c_api::pilot_slot_runtime(k - 1);
            if c_api::pilot_slot_dead(k - 1) != 0 || (runtime != 0 && c_api::component_of(runtime) != ship) {
                ship = Address::NULL;
            }
        }
        if !ship.is_null() && owner_of(ship) == owner {
            return k;
        }
        let mut seat = c_api::slot_ship(k);
        if live && !seat.is_null() {
            let runtime = c_api::slot_runtime(k);
            if c_api::slot_seated(k) == 0 || (runtime != 0 && c_api::component_of(runtime) != seat) {
                seat = Address::NULL;
            }
        }
        if !seat.is_null() && seat != ship && owner_of(seat) == owner {
            return k;
        }
    }
    0
}

/// Records what question q saw on this thread (fnot_note).
fn note(q: u32, object: Address, company: u32, yes: bool) {
    let i = q as usize;
    let mut record = c_api::records.at(i).expect("fnot_records index");
    record.object = object;
    record.company = company;
    record.yes = u8::from(yes);
    let seq = c_api::seq.get().wrapping_add(1);
    c_api::seq.set(seq);
    record.seq = seq;
    c_api::records.set_at(i, record);
    STATE.asked.fetch_add(1, Ordering::SeqCst);
}

/// X4's player faction of the moment (a C test's cell, else ui_trade's); null when there is no cell.
fn player_faction_now() -> Address {
    let cell =
        if c_api::cell_test_set() != 0 { c_api::cell_from_test() } else { c_api::player_faction_cell() };
    if cell.is_null() { Address::NULL } else { Address::new(cell.load_plain::<usize>()) }
}

/// The company question q answers for (slot k), 0 none; the attacked object's with its switch on, while slot k has a
/// player (its post would go to player 1) and on the frame thread only (its post elsewhere would stay player 1's:
/// counted as aside) (fnot_answer).
fn answer(q: u32, owner: Address) -> u32 {
    if c_api::question_answers(q) == 0 || (q == ATTACKED && !STATE.attacked_on.is_set()) {
        return 0;
    }
    let company = company(owner);
    if q == ATTACKED && company != 0 && c_api::slot_player(company).is_null() {
        return 0;
    }
    if q == ATTACKED && company != 0 && x4::os::thread_id() != c_api::ui_thread() {
        STATE.aside.fetch_add(1, Ordering::SeqCst);
        return 0;
    }
    company
}

/// What question q decides for `object`: its owner, X4's player faction now, slot k's company (0 none).
fn decide(q: u32, object: Address) -> (Address, Address, u32) {
    let owner = owner_of(object);
    let now = player_faction_now();
    let company = if !owner.is_null() && !now.is_null() && owner != now { answer(q, owner) } else { 0 };
    (owner, now, company)
}

/// An inline question: X4's owner, or X4's player faction of the moment for slot k's company (fnot_owner).
pub fn owner(q: u32, object: Address) -> Address {
    if object.is_null() {
        return Address::NULL;
    }
    let (owner, now, company) = decide(q, object);
    note(q, object, company, (!owner.is_null() && owner == now) || company != 0);
    if company != 0 {
        STATE.company_answers.fetch_add(1, Ordering::SeqCst);
        return now;
    }
    owner
}

/// A question as a call: yes when X4 says so, or for slot k's company (fnot_is_players).
pub fn is_players(q: u32, object: Address) -> u8 {
    if object.is_null() {
        return 0;
    }
    let (owner, now, company) = decide(q, object);
    let yes = (!owner.is_null() && owner == now) || company != 0;
    note(q, object, company, yes);
    if company != 0 {
        STATE.company_answers.fetch_add(1, Ordering::SeqCst);
    }
    u8::from(yes)
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::{company, is_players, owner};

    #[test]
    fn null_inputs_short_circuit_safely() {
        assert_eq!(company(Address::NULL), 0);
        assert!(owner(4, Address::NULL).is_null());
        assert_eq!(is_players(0, Address::NULL), 0);
    }
}
