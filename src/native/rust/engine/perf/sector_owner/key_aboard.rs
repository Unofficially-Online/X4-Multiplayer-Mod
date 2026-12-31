//! THE UNDOCK KEY ON A LANDING PAD belongs to the PC of the player who pressed it. X4 lets a player on foot into a ship of
//! their own that is docked where they stand: if just one is, and X4 says that they may, they are aboard at once; else a menu
//! asks which ship. The key comes to every PC in one step, and each PC asked its own world. In a sector one PC works out the
//! answers can be unlike: whether the ship is on its way into the station's store, or whether its bridge has a free place.
//! MEASURED (s4-0557b-13-walk, step 2,176, and all ten walks of the kits 0550f to 0557b): player 1 stands beside a docked
//! ship of theirs and presses the key. PC 1 opened the menu and left them on the pad, PC 2 took them aboard in 2,179. In the
//! kits 0534 and 0535 both PCs took them aboard. Which of the answers was unlike is not measured.
//!
//! So in an owned sector X4's way aboard (`GO`, its last step behind the key) is done by no PC at once. The PC of the player
//! who pressed asks X4 as ever. Says it menu, that menu opens there, as before, and nobody goes. Says it aboard, that PC
//! tells who and into which ship (`records::KEY_ABOARD`), and in the record's step every PC does it by X4's own function:
//! player 1, whose key X4 hears itself, as every other, whose key we do (`pilot_teleport/undock.h`). In a sector that is
//! everybody's nothing changes.
//! WHAT IT COSTS: in an owned sector the player is aboard as many steps later as a record takes. `sown_ka_longest` has the
//! most.
//!
//! In `PERF_FRESH`: `sown_ka_done`, `_void`, `_longest` and `_sum`, made of each of them: the same on every PC, and `_done`
//! above 0 says that this stands. Each PC's own: `sown_ka_told`; `_waited`, how often X4 would have let somebody aboard on a
//! PC that is not theirs; `_otherwise`, those done here though this PC's own answer was no: above 0 the key would have had
//! two ends. Goals 0: `_crowded`, this PC has no free place on that bridge, so X4 leaves the player where they are; `_apart`,
//! it was done on one PC and not on another (then the game is out of step); `_nameless`, the ship has no name for all;
//! `_unsent`, no room for the record. In the last two nothing happens, and the player presses again.
//! Not covered: a ship picked in that menu or on the map. Every PC does that click and asks its own world, too (READING).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, player};
use x4::{Address, Row, gate, image};

use super::events::count;
use super::lacks::STEP;
use super::records::{self, Numbers};
use super::wishes::Asks;
use super::{Decides, afoot, built, decides, leave, local, scans};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::slots::pilot_death::suit_entry::{self, Went};

/// X4's TeleportTo: player, ship, at the helm, stands up, at once, by force, when, room, place in it, without a sign.
pub(super) type GoFn = extern "C" fn(Address, Address, u8, u8, u8, u8, f64, Address, Address, u8) -> u8;
/// Where that stands (9.00).
pub(super) const GO: u32 = player::proposed::function::TELEPORT_TO.rva;
/// What the word of X4's look for a free place is made of besides (`built::with_word`): the letters X4LAKEYA.
const WORD: u64 = 0x5834_4c41_4b45_5941;

/// The ways aboard that were told.
static ASKS: Asks = Asks::new();
/// One number of all that were done,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and the most steps from the key to the record's step.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Another player's key had a ship here.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// This PC's own answer was no.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// There was no free place here.
static CROWDED: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    [&SUM, &LONGEST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What a PC does when X4 would let a player aboard behind the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// As X4 does: it is everybody's sector.
    Now,
    /// It is this PC's player: it tells all.
    Tells,
    /// It is another PC's: it waits for that one's word, if there is any.
    Waits,
}

/// Whose turn it is: the player in `slot` pressed, `local` is this PC's own, and the sector is everybody's or not.
pub(super) const fn turn(is_everybodys: bool, slot: u32, local: u32) -> Turn {
    match (is_everybodys, slot == local) {
        (true, _) => Turn::Now,
        (false, true) => Turn::Tells,
        (false, false) => Turn::Waits,
    }
}

/// X4 is about to let `player`, who is in `slot`, into `ship` behind the key. True: it does so now. False: every PC does it
/// in the step of the record this one tells, or waits for.
pub(crate) fn is_now(slot: u32, player: Address, ship: Address) -> bool {
    if !super::requested() || player.is_null() || ship.is_null() {
        return true;
    }
    let is_everybodys = matches!(decides(local::sector_key(player.value())), Decides::Everyone);
    match turn(is_everybodys, slot, view_points::local_slot_now()) {
        Turn::Now => return true,
        Turn::Waits => count(&WAITED),
        Turn::Tells => {
            let told = leave::key_told(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
            ASKS.ask(records::KEY_ABOARD, told.map(|ship| [slot.into(), ship, 0, 0]));
        }
    }
    false
}

/// X4's own way aboard behind the key: player 1's, on every PC.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_go(
    player: Address,
    ship: Address,
    helm: u8,
    stands: u8,
    at_once: u8,
    by_force: u8,
    when: f64,
    room: Address,
    place: Address,
    unsigned: u8,
) -> u8 {
    if gate::on_frame_thread() {
        let slot = (1..=PLAYERS_MAX as u32).find(|&slot| scans::player_in(slot) == player);
        if slot.is_some_and(|slot| !is_now(slot, player, ship)) {
            return 1;
        }
    }
    let go = image::address(GO).as_c_fn::<GoFn>().expect("key_aboard: the way");
    go(player, ship, helm, stands, at_once, by_force, when, room, place, unsigned)
}

/// Every PC, in the record's step: that player goes aboard.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |numbers| {
        let &[who, ship, ..] = numbers;
        let is_in = goes(who, ship);
        SUM.store(built::more(SUM.load(Relaxed), who, ship, is_in.into()), Relaxed);
        LONGEST.fetch_max(gate::tick().saturating_sub(numbers[STEP]), Relaxed);
        is_in
    });
}

/// The slot a record names; None: there is no such one.
pub(super) fn slot_of(who: u64) -> Option<u32> {
    (1..=PLAYERS_MAX as u64).contains(&who).then_some(who as u32)
}

/// See `go`. False: the player is not on foot any more, or there is no such ship, or no place in it.
fn goes(who: u64, to: u64) -> bool {
    let walker = slot_of(who).filter(|&slot| afoot::is_walking(slot));
    let Some((slot, ship)) = walker.zip(leave::here(to)) else { return false };
    let mut went = Went::Nobody;
    built::with_word(to ^ who, WORD, || {
        went = suit_entry::goes_aboard(slot, ship);
        0
    });
    match went {
        Went::Otherwise => count(&OTHERWISE),
        Went::Crowded => count(&CROWDED),
        Went::Agreed | Went::Nobody => {}
    }
    matches!(went, Went::Agreed | Went::Otherwise)
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ka_done", &ASKS.done),
        ("sown_ka_void", &ASKS.void),
        ("sown_ka_longest", &LONGEST),
        ("sown_ka_told", &ASKS.told),
        ("sown_ka_waited", &WAITED),
        ("sown_ka_otherwise", &OTHERWISE),
        ("sown_ka_crowded", &CROWDED),
        ("sown_ka_nameless", &ASKS.strangers),
        ("sown_ka_unsent", &ASKS.unsent),
        ("sown_ka_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_ka_sum", SUM.load(Relaxed));
}

/// What our undock key of the players 2 to 8 asks.
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown key_now(slot: u32, player: Address, ship: Address) -> i32 =
    i32::from(super::is_now(slot, player, ship)) }
}
