//! The ships whose parent changed in this step (frame thread): a ship that came into a zone, docked or undocked.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, gate, image};

/// X4's function 624 of a ship: the ship, two words of the connection, the new parent, the parent's connection, a flag.
pub(super) type ChangeParent = extern "C" fn(usize, usize, usize, usize, u64, u64) -> u64;

/// The most ships kept of one step; one more is treated as a ship that did not move, the same on every client.
const KEPT: usize = 1024;

/// The step the list is of.
static STEP: Cell<u64> = Cell::new(0);
/// How many.
static N: Cell<usize> = Cell::new(0);
/// Their addresses.
static AT: Cell<[usize; KEPT]> = Cell::new([0; KEPT]);
/// Those that found no place.
static LOST: AtomicU64 = AtomicU64::new(0);

/// `ship` has another parent since step `step`.
fn note(step: u64, ship: usize) {
    if STEP.get() != step {
        STEP.set(step);
        N.set(0);
    }
    let n = N.get();
    if n == KEPT {
        LOST.fetch_add(1, Relaxed);
        return;
    }
    AT.set_at(n, ship);
    N.set(n + 1);
}

/// `ship`'s parent changed in step `step`.
pub(super) fn in_step(step: u64, ship: usize) -> bool {
    STEP.get() == step && (0..N.get()).any(|i| AT.at(i) == ship)
}

/// Nothing is known (a session begins).
pub(super) fn forget() {
    STEP.set(0);
    N.set(0);
    LOST.store(0, Relaxed);
}

/// Ships that found no place in the list.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// In the place of X4's function: a ship that gets another parent is noted first, for X4 may wake it in there.
pub(super) extern "C" fn change_parent(
    ship: usize,
    a: usize,
    b: usize,
    parent: usize,
    c: u64,
    d: u64,
) -> u64 {
    if super::answer::in_step() {
        let now = Address::new(ship).offset(component::PARENT.offset).load_plain::<usize>();
        if now != parent {
            note(gate::tick(), ship);
            let runtime = Address::new(ship).offset(component::RUNTIME_ID.offset).load_plain::<u64>();
            super::published::note(gate::tick(), runtime, parent);
        }
    }
    image::address(super::CHANGE_PARENT)
        .as_c_fn::<ChangeParent>()
        .map_or(0, |own| own(ship, a, b, parent, c, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship is known for the step of its change alone, and a full list says so.
    #[test]
    fn a_change_is_known_for_its_step() {
        forget();
        assert!(!in_step(0, 0x10) && !in_step(7, 0x10));
        note(7, 0x10);
        note(7, 0x20);
        assert!(in_step(7, 0x10) && in_step(7, 0x20) && !in_step(7, 0x30) && !in_step(8, 0x10));
        note(8, 0x30);
        assert!(in_step(8, 0x30) && !in_step(8, 0x10) && !in_step(7, 0x10));
        for ship in 0..KEPT {
            note(9, 0x1000 + ship);
        }
        assert_eq!(lost(), 0);
        note(9, 0x10);
        assert!(lost() == 1 && !in_step(9, 0x10) && in_step(9, 0x1000 + KEPT - 1));
        forget();
        assert!(!in_step(9, 0x1000) && lost() == 0);
    }
}
