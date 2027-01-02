//! WHAT FLIES AT A SHIP, AND WHAT IT IS THROWING ITSELF, WHERE IT CROSSES INTO A SECTOR OF EVERYBODY'S (row 492). X4 keeps with
//! each ship the missiles that are on their way to it, and one byte: would they do for its hull and its shield together? While it
//! is set no launcher and no missile turret fires at the ship (0x816d20). It is worked out only when a missile joins or leaves the
//! list, with the hull and the shield of that moment (0x4e75f0). A missile shot in a sector with an owner is on his PC alone, so
//! the ship has it in its list there alone, for as long as it flies, wherever the ship is by then. And flares and mines are thrown
//! one by one, out of a list the ship works off in its own step (0x4e7f60): where it is only a copy nothing is worked off, so what
//! its owner has thrown long ago is still in there. All of this is READING, no game has shown it at a crossing. Each missile and
//! each flare takes a number all PCs count together.
//! MEASURED beside it (row 478, vm2-day0593-1): from 37,407 on one PC alone gave numbers to missiles that launchers shot;
//! volley438-0594 gave the caller its name. Whether this byte is why no log says.
//!
//! So in the step of such a crossing no missile is on its way to the ship on any PC, they would not do for it, and it has nothing
//! more to throw. X4 takes the emptied throws out itself, with the ship's next step. A missile that chases it flies on and can
//! still hit; it counts again as soon as it aims at the ship anew. What it costs: the rest of a salvo that is under way in that
//! moment, and a player who crosses hears no more of a missile that was left behind the border. A missile that ends later tells the
//! ship so, and a ship that has it in no list does nothing then (0x4e7040, 0x4e7090, READING).
//! `X4MP_SALVOS_OVER=0`: all stays as it is and is counted, for a counter-proof. The same on every PC.
//!
//! ONLY A SHIP OR A STATION HAS ANY OF THIS (row 636). A player who is aboard crosses behind the ship, by an event of X4's and a
//! record of their own, and what is a ship's missiles here is in a player's own body X4's list of the ships near them: +0x618 how
//! far the first is, +0x620 the way back from the second. That was written over, and X4 ended in the next look at that list when
//! two ships of a size were near (MEASURED: walkin633-0595wsp5-red2, step 5,967; who wrote, by a watch on the word, in
//! tree636-0595wsp6tw2-1 and -2: here, at each of player 1's crossings). With three near, +0x670 is a ship's number, and this
//! read at that number (READING). `sown_xm_people`: whoever was let be so, the same on every PC; above 0 it was needed.
//!
//! `sown_xm_ships`: ships that crossed into such a sector, the same on every PC: it says that these numbers stand. Each PC's own:
//! `sown_xm_chased`, those that had missiles on their way then, `sown_xm_enough`, with that byte set, `sown_xm_throws`, those that
//! still had something to throw, and `sown_xm_last`, the last ship with any of it. Unlike on two PCs: this was needed.
//! Not covered: an opening. The missiles of its sector end there on every PC (`missiles`), and X4 strikes them out of the lists
//! with the ship's next step; a salvo is over long before a sector that flies opens (INFERENCE from lengths).
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, net};

use super::events::count;
use super::leave;

/// In a ship: the runtime IDs of the missiles on their way to it, first and behind the last (0x4e7090),
pub(super) const MISSILES: [usize; 2] = [0x618, 0x620];
/// whether they would do for it,
pub(super) const ENOUGH: usize = 0x5fd;
/// and what it is about to throw (0x4ecb90): nothing, or where the first and the end of these stand.
pub(super) const THROWS: usize = 0x670;

/// One of these: whose it is, 0: nothing, how many of it, and when the next goes.
pub(super) const THROW: usize = 0x18;
/// See `THROW`.
pub(super) const MANY: usize = 8;
/// The switch.
const SWITCH: &CStr = c"X4MP_SALVOS_OVER";

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static SHIPS: AtomicU64 = AtomicU64::new(0);
static CHASED: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static THROWING: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static PEOPLE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&SHIPS, &CHASED, &FULL, &THROWING, &LAST, &PEOPLE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_xm_ships", SHIPS.load(Relaxed)).u64("sown_xm_chased", CHASED.load(Relaxed));
    row.u64("sown_xm_enough", FULL.load(Relaxed)).u64("sown_xm_throws", THROWING.load(Relaxed));
    row.hex_u64("sown_xm_last", LAST.load(Relaxed)).u64("sown_xm_people", PEOPLE.load(Relaxed));
}

/// What a ship has of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Has {
    /// Missiles are on their way to it,
    pub(super) is_chased: bool,
    /// and would do for it.
    pub(super) is_enough: bool,
    /// It has something to throw.
    pub(super) throws: bool,
}

/// What the live `ship` has.
pub(super) fn has(ship: Address) -> Has {
    let [first, end] = MISSILES.map(|at| ship.offset(at).load_plain::<Address>());
    Has {
        is_chased: first != end,
        is_enough: ship.offset(ENOUGH).load_plain::<u8>() != 0,
        throws: !ship.offset(THROWS).load_plain::<Address>().is_null(),
    }
}

/// No missile is on its way to the live `ship`, they would not do for it, and it has nothing to throw. X4 takes a throw of nothing,
/// no times, out of the list when it looks at it, and the list with the last one.
pub(super) fn over(ship: Address) {
    let first = ship.offset(MISSILES[0]).load_plain::<Address>();
    ship.offset(MISSILES[1]).store_plain(first);
    ship.offset(ENOUGH).store_plain::<u8>(0);
    let list = ship.offset(THROWS).load_plain::<Address>();
    if list.is_null() {
        return;
    }
    let [first, end] = [0, 8].map(|at| list.offset(at).load_plain::<Address>().value());
    for at in (first..end).step_by(THROW) {
        Address::new(at).store_plain::<u64>(0);
        Address::new(at).offset(MANY).store_plain::<u32>(0);
    }
}

/// Every PC in the same step: the live `ship` with this `key` has crossed into a sector that is everybody's. It may be a player.
pub(super) fn crossed(ship: Address, key: u64) {
    if !leave::is_ship_or_station(ship) {
        return count(&PEOPLE);
    }
    let had = has(ship);
    count(&SHIPS);
    for (is_so, all) in [(had.is_chased, &CHASED), (had.is_enough, &FULL), (had.throws, &THROWING)] {
        all.fetch_add(is_so.into(), Relaxed);
    }
    if had != Has::default() {
        LAST.store(key, Relaxed);
        if IS_ON.load(Relaxed) {
            over(ship);
        }
    }
}
