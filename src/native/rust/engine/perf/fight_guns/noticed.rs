//! Who has a player's ship in the line makes it harder to hit for a while, whichever player that is.
//!
//! X4 does so for its own player alone (`NOTE_TARGET`): a gun that aims at the ship this player steers, or at a part of it, goes
//! into their list, and if it was not in there lately the number of `evasion` goes up. In a step X4's own player is player 1
//! on every PC, so the ships of all others stayed as easy to hit as any. READING (0x7e6a50, 0x7d62c0), 31 Dec; with shared
//! sectors and without.
//! Here X4 does the same once more for whoever steers the ship that is aimed at, inside that player's scope, in the same place
//! of the step. `X4MP_GUNS_NOTICE_ALL=1`: so; unset or 0: as before. It changes how hard a fight is for players 2 and up, and
//! all PCs of a game need the same. Only while this folder runs the guns (`GUNS_ON`). NOT PLAYED when written.
//! `fg_notes_all`: done so, and `fg_notes_short`, goal 0: that player's scope did not open. Where no sector is shared both are the
//! same on every PC; else a gun aims at its owner's alone.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row};

use super::UNREAD;
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::perf::switches;
use crate::players::missions::mission_owners;
use crate::players::slots::pilot_slots;

/// A gun's controller: what it aims at,
const TARGET: usize = 0x10;
/// and when X4 noted that last (f64): it does so four times a second at most.
const NOTED_AT: usize = 0x58;

/// `X4MP_GUNS_NOTICE_ALL`: 0 or 1, `UNREAD` at first.
static SWITCH: AtomicU32 = AtomicU32::new(UNREAD);
/// See the head.
static ALL: AtomicU64 = AtomicU64::new(0);
static SHORT: AtomicU64 = AtomicU64::new(0);

/// The switch, read once.
fn is_on() -> bool {
    let now = SWITCH.load(Relaxed);
    if now != UNREAD {
        return now == 1;
    }
    let mut text = [0u8; 8];
    let is_on = switches::setting(c"X4MP_GUNS_NOTICE_ALL", &mut text) == 1 && text[0] == b'1';
    SWITCH.store(is_on.into(), Relaxed);
    is_on
}

/// X4's `note` for the gun's `controller`, and the same for every other player whose ship it aims at. On the main thread.
pub(super) fn for_all(controller: usize, note: impl Fn()) {
    let noted_at = Address::new(controller + NOTED_AT);
    let before = noted_at.load_plain::<u64>();
    note();
    let now = noted_at.load_plain::<u64>();
    // Alike: it was not time yet.
    if now == before || !is_on() {
        return;
    }
    let target = Address::new(controller + TARGET).load_plain::<Address>();
    for slot in 2..=PLAYERS_MAX as u32 {
        if pilot_slots::at_controls(slot).is_none_or(|(_, ship)| !lies_in(target, ship)) {
            continue;
        }
        noted_at.store_plain(before);
        if mission_owners::as_player(slot, &note).is_some() {
            ALL.fetch_add(1, Relaxed);
        } else {
            SHORT.fetch_add(1, Relaxed);
        }
        noted_at.store_plain(now);
    }
}

/// The live thing at `target` is `ship` or hangs on it, as X4 looks.
fn lies_in(target: Address, ship: Address) -> bool {
    let live = |own: Address| Some(own).filter(|own| !own.is_null());
    let over = |own: &Address| live(own.offset(component::PARENT.offset).load_plain());
    core::iter::successors(live(target), over).any(|own| own == ship)
}

/// Fields `fg_notes_all` and `fg_notes_short`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("fg_notes_all", ALL.load(Relaxed)).u64("fg_notes_short", SHORT.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use x4::Cell;

    use super::*;

    /// As many words as reach a thing's parent.
    const WORDS: usize = component::PARENT.offset / 8 + 1;

    /// A thing of X4's that hangs on `over`.
    fn thing(over: Address) -> [Cell<Address>; WORDS] {
        let own = [const { Cell::new(Address::NULL) }; WORDS];
        own[WORDS - 1].set(over);
        own
    }

    fn at<T>(own: &T) -> Address {
        Address::new(core::ptr::from_ref(own) as usize)
    }

    /// A gun that aims at a turret on the ship has the ship in the line; one that aims at the zone or at nothing has not.
    #[test]
    fn a_part_counts_as_its_ship() {
        let zone = thing(Address::NULL);
        let ship = thing(at(&zone));
        let turret = thing(at(&ship));
        let other = thing(at(&zone));
        assert!(lies_in(at(&turret), at(&ship)) && lies_in(at(&ship), at(&ship)));
        assert!(!lies_in(at(&other), at(&ship)) && !lies_in(at(&zone), at(&ship)));
        assert!(!lies_in(Address::NULL, at(&ship)));
    }
}
