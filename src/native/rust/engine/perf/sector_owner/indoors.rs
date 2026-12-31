//! Whom a script's search finds in a ship, a module or a room. X4 goes through all that hangs on the place, people too, and
//! those hang where this PC has them. A sector's owner has somebody on the way through a ship step by step beside its player,
//! and every other PC has the same person at the end of that way at once (`persons`). A script every PC runs was told so, when it
//! asked such a person where they are, and its search was not.
//! MEASURED (sr19-rocks, 0519, step 2,729): a pilot walked through his ship beside player 2, whose PC worked the sector out, and
//! the player left. The things at the ship's dock went, and X4's script looked for people in that dock first, then in a second
//! ship, then in the whole of the first. It found him in the dock on PC 1 alone and in the whole ship on both. So two people
//! were taken out of the world in the other order on each PC, and from there on the numbers of new things were unlike.
//!
//! So a search of a script from outside finds people where everybody was told they are: who hangs somewhere else goes out of X4's
//! list, and who was told to be in the place and hangs elsewhere here is put before X4 on a stand-in for it, so that X4 itself
//! says whether that is somebody the script looks for (as for ships, `searched`). X4 does not go into some things on its way
//! down, such as a ship in the dock of another one: neither does this. The order does not count: a script gets the found ones in
//! one order (`find_order`), and so does a condition that counts (`tallies`). Of who was sent off by a script and is not told of
//! yet it counts what they were in then (`sent`).
//!
//! In `PERF_LATEST`: `sown_ip_found` and `sown_ip_sum` are the same on every PC: people such searches found who are told of, and
//! one number made of them and the places. Each PC's own: `sown_ip_added` and `sown_ip_left_out`, how often this PC had them
//! elsewhere; one of them above 0 on some PC says that this works.
//! Not covered: a player on foot (`afoot`); what somebody holds; a search of a whole sector; a place where nothing at all hangs
//! on this PC, for X4 does not look there; and people of whom nothing was told, who are where X4 has them.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, gate, lockstep};

use super::attention::chain;
use super::closest::{COLLECT, CollectFn};
use super::events::count;
use super::searched::{self, FitsFn};
use super::wanted::x4s;
use super::{built, gives, local, persons, told};

/// X4's question to a filter whether something is as it wants, in the table of the filter's kind.
const FITS: usize = 0x18;

/// People such searches of the scripts every PC runs found who are told of,
static FOUND: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static SUM: AtomicU64 = AtomicU64::new(0);
/// People who were told to be in the place and are not here,
static ADDED: AtomicU64 = AtomicU64::new(0);
/// and those who are here and were told to be elsewhere.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&FOUND, &SUM].iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 comes from `place` down to all of `chain`, which goes up from the thing somebody is in: `place` is in it, and nothing below
/// that X4 `stops` at.
pub(super) fn is_reached<T: PartialEq + Copy>(
    mut chain: impl Iterator<Item = T>,
    place: T,
    stops: impl Fn(T) -> bool,
) -> bool {
    chain.find(|&own| own == place || stops(own)) == Some(place)
}

/// X4 does not go into the live thing at `own`: `stops` is its filter for that, or 0.
fn stops_at(stops: usize, own: Address) -> bool {
    if stops == 0 {
        return false;
    }
    let filter = Address::new(stops).load_plain::<Address>();
    let fits = filter.load_plain::<Address>().offset(FITS).load_plain::<Address>();
    fits.as_c_fn::<FitsFn>().expect("indoors: X4's filter")(filter, own.value()) != 0
}

/// X4 goes through `parts`, all that hangs on something a script looks into, and puts what is `wished` for into its list `found`.
pub(super) extern "C" fn on_inside(parts: Address, found: Address, wished: usize, stops: usize, anew: u8) {
    let walk = |parts, anew| x4s::<CollectFn>(COLLECT)(parts, found, wished, stops, anew);
    let before = if anew == 0 { searched::length(found) } else { 0 };
    walk(parts, anew);
    if !told::is_outside() || !persons::is_any() {
        return;
    }
    let Some(part) = built::listed(parts).next() else { return };
    let place = part.offset(component::PARENT.offset).load_plain::<Address>();
    if place.is_null() {
        return;
    }
    let is_in = |from: Address| is_reached(chain(from), place, |own| stops_at(stops, own));
    let hangs_on = |own: Address| own.offset(component::PARENT.offset).load_plain::<Address>();
    let stays = |own: Address| own.is_null() || persons::holder_of(own, false).is_none_or(is_in);
    LEFT_OUT.fetch_add(searched::keep(found, before, stays) as u64, Relaxed);
    let here = searched::length(found);
    let told = persons::held_in(local::sector_key(place.value()));
    let others = told.filter(|&(own, holder)| is_in(holder) && !is_in(hangs_on(own)));
    searched::stand_ins(others.map(|own| own.0), |place| {
        walk(place.offset(component::CHILDREN).load_plain::<Address>(), 0);
    });
    ADDED.fetch_add((searched::length(found) - here) as u64, Relaxed);
    if told::is_common() {
        note(place, found, before);
    }
}

/// Every PC finds these of the people who are told of in `place`: what is in X4's list at `found` from `before` on.
fn note(place: Address, found: Address, before: usize) {
    let first = found.load_plain::<Address>();
    let key = |own: Address| gives::key_at(own).unwrap_or(0);
    for own in (before..searched::length(found)).map(|i| first.offset(i * 8).load_plain::<Address>()) {
        if !own.is_null() && persons::holder_of(own, false).is_some() {
            SUM.fetch_add(lockstep::seed(0, gate::tick(), key(place), key(own), 0, 0), Relaxed);
            count(&FOUND);
        }
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ip_found", FOUND.load(Relaxed));
    row.hex_u64("sown_ip_sum", SUM.load(Relaxed));
    row.u64("sown_ip_added", ADDED.load(Relaxed));
    row.u64("sown_ip_left_out", LEFT_OUT.load(Relaxed));
}
