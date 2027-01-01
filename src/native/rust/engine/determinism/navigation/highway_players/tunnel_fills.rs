//! X4 fills the tunnel of a highway around its rider with small ships of its own (READING, 0x5ef820): so many as it opens, and up to
//! three more whenever it looks and some are gone. One function makes each (0x5f06b0), called from those two places.
//!
//! With shared sectors only the PCs that show a tunnel make its ships. While its sector stands between its hand-over and its opening
//! that is one thing more for the PCs to find unequal: a ship that one of them lacks costs the sector another turn before it opens.
//! MEASURED (loop3-0562-newborn, kit 0562, three players): 94f was handed over in 4,004 with player 1 on the way into it, PCs 1 and 3
//! made ships for a tunnel from 4,018 on, and in 4,074 the look of PC 2, whose sector it was, found five that it did not have
//! (`sown_eq_alone` 5, which must stay 0). They ended behind one more turn, in 4,187. That the tunnel lay in 94f is an INFERENCE.
//! The small traffic outside of tunnels makes no ship in such a sector (`craft`), and now a tunnel there gets none either. X4 looks
//! again at its next pass, and fills the tunnel as soon as the sector is open. A rider sees none of them meanwhile.
//!
//! Both calls go through one jump of ours. A client that cannot put it in makes the ships as before, and the look finds them.
//! `sown_cf_fills`: 1 ours, 2 refused. `sown_cf_unfilled`: ships a tunnel did not get, each PC's own number, for only some show
//! it; above 0 it says that the case has come and this stands. `sown_eq_alone` is to stay 0 then.
//! Not covered: the ships a tunnel has when its sector is handed over; they are told to the other PCs as any new ship is.
//!
//! WHEN A SECTOR OPENS ITS TUNNELS BEGIN ANEW (row 466). A scene has a list with a place for each ship made for it. READING
//! (0x5ef820): while there is no place at all X4 fills the tunnel whole, at one go; else it fills up to three of the places whose
//! ship is gone, by a random number, and a place stays when its ship goes. Only the PC that works a sector out fills the tunnels
//! there, so behind an opening its scene had places and the scenes of the other PCs had none.
//! MEASURED (noise402-0593, both logs): sector 3bf opened in 7,252 with a player in its highway. In 7,253 the PC that had owned it
//! made 3 small ships there, all by the later call, and the other one 7, five of them by the call for a tunnel without places. That
//! was 32 shared numbers and 89 draws of the common random word more on one PC, and the worlds parted in 7,254.
//! So in that step every PC takes all places from each tunnel of the sector (`begins_anew`), behind the end of the ships that were
//! made for them (`craft`), and X4 fills each whole in its next pass, everywhere the same.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::data::{component, highway, highway_scene};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, image};

use super::ships_read::find_highway;
use super::state::STATE;
use crate::perf::sector_owner::{craft, tunnel_ends};

/// X4 makes one ship for a scene: the scene, which job it is to come from, and whether the tunnel has just opened.
type Fills = extern "C" fn(Address, Address, u8);
/// X4 lets go of the thing whose counted reference stands at an address.
type ReleaseFn = extern "C" fn(Address);

/// Where it is.
const FILLS: u32 = 0x005f_06b0;
/// Its calls: as a tunnel opens, and later.
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x005e_fa70, &[], None, FILLS, SiteKind::Call, 0),
    facts::Site::new(0x005f_01ed, &[], None, FILLS, SiteKind::Call, 0),
];
/// Our jump's bytes.
const PAGE: usize = 4096;

/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Their jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// A step begins (frame thread): the calls are ours before the first scene can ask.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if STATE.installed.is_set() => {
            let is_ours = arm();
            if !is_ours {
                give_back();
            }
            ARMED.store(if is_ours { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// See `sown_cf_fills`.
pub(crate) fn armed() -> u64 {
    ARMED.load(Relaxed).into()
}

/// Both of X4's calls go to `fills` through a jump of ours; or false.
fn arm() -> bool {
    if SITES.iter().all(Site::installed) {
        return true;
    }
    let aim = |to: Option<Code>| {
        SITES.iter().zip(&CALLS).for_each(|(site, call)| site.aim_call(call, c"tunnel_fills", to));
    };
    aim(None);
    let reaches = |start| SITES.iter().all(|site| site.reaches(start));
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALLS[0], Code::of::<Fills>(fills), reaches)) else {
        return false;
    };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    reaches(stub.code()) && SITES.iter().all(Site::install)
}

/// What is ours of them is X4's again.
fn give_back() -> bool {
    SITES.iter().fold(true, |ok, site| (!site.installed() || site.restore()) && ok)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    give_back()
}

/// The tunnel of the live highway `road` has no places for ships any longer: how many there were, and in how many of them a ship
/// was. None: X4 shows no tunnel there.
pub(crate) fn begins_anew(road: Address) -> Option<[u64; 2]> {
    let scene = road.offset(highway::SCENE).read::<Address>().filter(|own| !own.is_null())?;
    let releases = |ship: Address| {
        let own = Cell::new(ship);
        let at = Address::new((&raw const own).expose_provenance());
        component::function::RELEASE_REF.as_c_fn::<ReleaseFn>()(at);
    };
    Some(empties(scene.offset(highway_scene::proposed::SHIPS), releases))
}

/// The `list` of a scene has no places any longer, and its room stays; `releases` lets go of each ship in it, behind its place.
fn empties(list: Address, releases: impl Fn(Address)) -> [u64; 2] {
    let [first, end] = list.load_plain::<[usize; 2]>();
    let many = end.saturating_sub(first) / size_of::<usize>();
    let mut ships = 0;
    for place in (0..many).map(|at| Address::new(first).offset(at * size_of::<usize>())) {
        let ship = place.load_plain::<Address>();
        if !ship.is_null() {
            place.store_plain(0_usize);
            releases(ship);
            ships += 1;
        }
    }
    list.offset(size_of::<usize>()).store_plain(first);
    [many as u64, ships]
}

/// Which place in the `list` of a scene gets the next ship: the first one without a ship, or a new one behind them all (READING,
/// 0x5f06b0).
fn next_place(list: Address) -> usize {
    let [first, end] = list.load_plain::<[usize; 2]>();
    let many = end.saturating_sub(first) / size_of::<usize>();
    (0..many).find(|&at| ship_in(list, at).is_none()).unwrap_or(many)
}

/// The ship in the place `at` of the `list` of a scene; None: there is none, or no such place.
fn ship_in(list: Address, at: usize) -> Option<Address> {
    let [first, end] = list.load_plain::<[usize; 2]>();
    let place = first + at * size_of::<usize>();
    (place < end).then(|| Address::new(place).load_plain::<Address>()).filter(|ship| !ship.is_null())
}

/// X4 makes a ship for the tunnel of `scene`: not while its sector stands. One that this PC alone has is noted (`tunnel_ends`).
extern "C" fn fills(scene: Address, job: Address, is_opening: u8) {
    let list = scene.offset(highway_scene::proposed::SHIPS);
    let mut noted = None;
    if STATE.installed.is_set()
        && let Some(road) = find_highway(scene)
    {
        if craft::is_unfilled(road) {
            return;
        }
        craft::fills_tunnel(road, job.load_plain::<u64>(), is_opening != 0);
        noted = tunnel_ends::is_ours(road).then(|| (road, next_place(list)));
    }
    if let Some(x4s) = image::address(FILLS).as_c_fn::<Fills>() {
        x4s(scene, job, is_opening);
    }
    if let Some((road, at)) = noted
        && let Some(ship) = ship_in(list, at)
    {
        tunnel_ends::made(road, ship);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three places, the ship of the middle one is gone: X4 lets go of the two others, once each, and there is room as before.
    #[test]
    fn a_tunnel_that_begins_anew_has_no_places() {
        let mut places = [72_usize, 0, 88];
        let first = places.as_mut_ptr() as usize;
        let mut list = [first, first + 24, first + 32];
        let at = Address::new(list.as_mut_ptr() as usize);
        let gone = Cell::new([0_usize; 2]);
        let releases = |ship: Address| gone.set([gone.get()[1], ship.value()]);
        assert_eq!(empties(at, releases), [3, 2]);
        assert_eq!(gone.get(), [72, 88]);
        assert_eq!(at.load_plain::<[usize; 3]>(), [first, first, first + 32]);
        assert_eq!(Address::new(first).load_plain::<[usize; 3]>(), [0; 3]);
        // As on a PC whose scene never had a place.
        assert_eq!(empties(at, releases), [0, 0]);
        assert_eq!(gone.get(), [72, 88]);
    }

    /// X4 puts a new ship into the first place without one, or behind the last. One that ended in the same call left its place empty.
    #[test]
    fn the_next_ship_is_found_by_its_place() {
        let mut places = [72_usize, 0, 88, 0];
        let first = places.as_mut_ptr() as usize;
        let mut list = [first, first + 24, first + 32];
        let at = Address::new(list.as_mut_ptr() as usize);
        assert_eq!(next_place(at), 1);
        assert_eq!(ship_in(at, 1), None);
        Address::new(first + 8).store_plain(80_usize);
        assert_eq!(ship_in(at, 1), Some(Address::new(80)));
        assert_eq!((next_place(at), ship_in(at, 3)), (3, None));
        at.store_plain([first, first]);
        assert_eq!((next_place(at), ship_in(at, 0)), (0, None));
    }
}
