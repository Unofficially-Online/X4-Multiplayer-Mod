//! X4MP_SCOPE_ORDERS (default `1`, `stations`): what X4 counts of its player's orders goes to the ship he is in, also
//! while he is lent to slot k's picture.
//!
//! X4 counts at every object the orders for its published copies that run at it and below it (+0x1e8), up the parents,
//! and `BuildCache` 0x3d4a80 passes an object by whose count is 0. The presentation scope hangs X4's player under slot
//! k's seat. An order that began on him, or on what hangs on him, in the scope was counted up at slot k's ship, and
//! counted down at slot 1's when it had run out: slot 1's ship came to stand below what runs there. Once player 1 had
//! left it, it stood at -1; the next order for its place made that 0, and from then on X4 passed the ship by. The order
//! never ran out, and both copies went on with the ship where they stand still on client 1. The radar and `cansee` read
//! the copies: the same ship at two places on two PCs.
//!
//! Here the scope's end takes what the player's own count has grown by from slot k's side and gives it to slot 1's.
//! 0: as before, for a test. The same value on every client.
//! In the MAP_SPECS row, a PC's own numbers: `scope_orders` the switch, `scope_moves` scopes that moved something (0 on
//! client 1, above 0 on the others), `scope_moved` how much, `scope_odd` scopes in which the player got another parent
//! (nothing is moved then; 0).
//! History: docs/native/history/pilot_present.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_SCOPE_ORDERS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// More parents than any object has.
const DEPTH: usize = 64;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The player's count when the scope began.
static BEFORE: AtomicI32 = AtomicI32::new(0);
/// Scopes that moved something.
static MOVES: AtomicU64 = AtomicU64::new(0);
/// How much, whichever way.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Scopes in which the player got another parent.
static ODD: AtomicU64 = AtomicU64::new(0);

/// Whether the switch is on.
fn is_on() -> bool {
    if SWITCHED.load(Relaxed) == UNREAD {
        let mut text = [0; 2];
        let is_one = switches::setting(SWITCH, &mut text) == 1 && text[0] == b'1';
        SWITCHED.store(is_one.into(), Relaxed);
    }
    SWITCHED.load(Relaxed) == 1
}

/// The orders at `object` and below it, as X4 counts them.
fn count(object: Address) -> i32 {
    object.offset(component::SUBTREE_SPEC_COUNT).load_plain::<i32>()
}

/// What `object` hangs on.
fn parent(object: Address) -> Address {
    object.offset(component::PARENT.offset).load_plain::<Address>()
}

/// `by` more at `from` and at all above it (X4's `AddCacheSpecCountUp`, 0x3d55c0).
fn raise(from: Address, by: i32) {
    let mut at = from;
    for _ in 0..DEPTH {
        if at.is_null() {
            return;
        }
        at.offset(component::SUBTREE_SPEC_COUNT).store_plain::<i32>(count(at).wrapping_add(by));
        at = parent(at);
    }
}

/// The scope begins: X4's `player` hangs where he is still.
fn begin(player: Address) {
    BEFORE.store(count(player), Relaxed);
}

/// The scope ends: `player` hangs on `lent`, slot k's seat, still, and goes back to `own`.
fn end(player: Address, lent: Address, own: Address) {
    let more = count(player).wrapping_sub(BEFORE.load(Relaxed));
    if more == 0 || !is_on() {
        return;
    }
    if parent(player) != lent {
        ODD.fetch_add(1, Relaxed);
        return;
    }
    raise(lent, more.wrapping_neg());
    raise(own, more);
    MOVES.fetch_add(1, Relaxed);
    MOVED.fetch_add(more.unsigned_abs().into(), Relaxed);
}

/// The row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("scope_orders", is_on().into());
    for (name, counted) in [("scope_moves", &MOVES), ("scope_moved", &MOVED), ("scope_odd", &ODD)] {
        row.u64(name, counted.load(Relaxed));
    }
}

/// C's calls in `pres_enter` and `pres_leave` (players/slots/pilot_present/scope.h).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4pres orders_begin(player: Address) = super::begin(player) }
    x4::c_api_function! { [] x4pres orders_end(player: Address, lent: Address, own: Address)
    = super::end(player, lent, own) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of a made up object.
    const WORDS: usize = component::SUBTREE_SPEC_COUNT / 8 + 1;

    /// An object that hangs on `parent` and counts `count` orders.
    fn object(parent: usize, count: i32) -> [AtomicU64; WORDS] {
        let words = [const { AtomicU64::new(0) }; WORDS];
        words[component::PARENT.offset / 8].store(parent as u64, Relaxed);
        words[component::SUBTREE_SPEC_COUNT / 8].store(count.cast_unsigned().into(), Relaxed);
        words
    }

    /// What a scope moves goes from slot k's seat and ship to slot 1's, and what is above both stays; a scope in which
    /// nothing began, one with another parent and the switch at 0 move nothing.
    #[test]
    fn a_scope_gives_the_orders_to_the_players_own_ship() {
        let at = |object: &[AtomicU64; WORDS]| Address::new(object.as_ptr() as usize);
        let zone = object(0, 100);
        let ships = [object(at(&zone).value(), 10), object(at(&zone).value(), 3)];
        let seats = [object(at(&ships[0]).value(), 4), object(at(&ships[1]).value(), 1)];
        let player = object(at(&seats[0]).value(), 4);
        let hang = |on: Address| at(&player).offset(component::PARENT.offset).store_plain(on);
        let all = || [&player, &seats[0], &ships[0], &seats[1], &ships[1], &zone].map(|one| count(at(one)));
        let scope = |more: i32, to: Address| {
            begin(at(&player));
            hang(at(&seats[1]));
            raise(at(&player), more); // X4, in the scope
            hang(to);
            end(at(&player), at(&seats[1]), at(&seats[0]));
            hang(at(&seats[0]));
        };
        SWITCHED.store(1, Relaxed);
        scope(0, at(&seats[1]));
        assert_eq!((all(), MOVES.load(Relaxed)), ([4, 4, 10, 1, 3, 100], 0));
        scope(9, at(&seats[1]));
        assert_eq!(all(), [13, 13, 19, 1, 3, 109]);
        raise(at(&player), -9); // they have run out, behind the scope
        assert_eq!(all(), [4, 4, 10, 1, 3, 100]);
        scope(-2, at(&seats[1]));
        assert_eq!(all(), [2, 2, 8, 1, 3, 98]);
        assert_eq!([&MOVES, &MOVED, &ODD].map(|counted| counted.load(Relaxed)), [2, 11, 0]);
        scope(1, at(&zone));
        assert_eq!((all(), ODD.load(Relaxed)), ([3, 2, 8, 2, 4, 99], 1));
        SWITCHED.store(0, Relaxed);
        scope(1, at(&seats[1]));
        assert_eq!((all(), MOVES.load(Relaxed)), ([4, 2, 8, 3, 5, 100], 2));
        SWITCHED.store(UNREAD, Relaxed);
    }
}
