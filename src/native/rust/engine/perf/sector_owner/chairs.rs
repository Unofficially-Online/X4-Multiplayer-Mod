//! A CHAIR THAT STILL TURNS WHEN ITS SHIP IS POSED. One step behind an opening and behind a crossing `poses` sends the chair of
//! each player who sits there X4's two events, has every body's parts posed as they are, and does all of it once more 24 steps
//! later. X4 brings a chair that did not stand so yet to its place only in the steps behind the events (INFERENCE), so the first
//! time the shape gets it on its way.
//! MEASURED (docks33-gun2, kit 0533, opening of 1,792, every part in every step): the chair of player 2's ship looked backwards on
//! player 1's PC until then. In 1,793 it stood tilted by 30.0 degrees in the shape there and by 29.0 on player 2's PC, the one
//! part of 26 that was unlike; in 1,817 it had 29.0 on both. What hits the ship in between meets another shape on each PC. No
//! game has parted by it.
//!
//! So that ship alone is posed in each step between the two times, too, on every PC that has a body of it: the shapes are alike as
//! soon as the chair is. Whatever else moves on that ship goes along, a turret too.
//! ALL ITS BODIES, NOT THE FIRST ALONE: a ship has up to three, and the chair stands in the second one's shape. MEASURED
//! (docks37-chair, kit 0537, which posed the first alone): that one was alike in all 25 steps and never moved, and the second was
//! otherwise in 1,759, the step behind the opening, and nothing posed it again until 1,783.
//! `sown_ca_times`: ships it was begun for, the same on every PC. Each PC's own: `sown_ca_posed`, bodies posed, two of a ship
//! in a step; `sown_ca_moved`, those of them that found a part elsewhere than the step before; `sown_ca_last`, the most steps
//! behind the events in which one did: 23 says that the time between the two is too short, or that something else moves there.
//! `sown_ca_full`: there was no room, which must stay 0.
//! THE STEP OF THE EVENTS AND THE NEXT ONE WERE STILL OTHERWISE. MEASURED (near40-shots, kit 0540, opening of 5,628): of 850
//! bodies the second one of player 2's ship alone was unlike in 5,629 and 5,630, and alike in the 23 steps behind. X4 lets the
//! chair turn the last degree in that time. So the events are told as if a second ago (players/on_foot, `chair_apply::stands`), and
//! the chair is there in the first of these steps. `sown_ca_first`: a number of where the parts of such ships stand in that
//! very step, and `sown_ca_seen`, how many bodies are in it. Where `_seen` is alike on two PCs `_first` must be: it was not without
//! this. A PC that has no body of the ship then counts none.
//! Not covered: a chair in a room of a big ship whose parts are not in the ship's shape: that room has no body (READING).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, registry};

use super::attention::{chain, runtime_of};
use super::events::count;
use super::poses::{self, BETWEEN, NAMELESS, Posed};
use super::{Decides, asks, decides, flies, leave, local, pilot, travel};
use crate::session::join::join_body::{BODIES_PER_OBJECT, find_body};

/// Ships at most: more than there are players, for one may change ships within the time.
const ROOM: usize = 16;
/// A ship's runtime ID, and the step behind which its chair was told.
pub(super) type Told = (u64, u64);

/// The ships whose chair was told,
static TOLD: [Cell<Told>; ROOM] = [const { Cell::new((0, 0)) }; ROOM];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);

/// See the head.
static TIMES: AtomicU64 = AtomicU64::new(0);
/// See the head.
static POSED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static LAST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FIRST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SEEN: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    [&TIMES, &POSED, &MOVED, &LAST, &FULL, &FIRST, &SEEN].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC behind the step `tick`: a chair in the live thing with the runtime ID `on` was told, and its ship is posed.
pub(super) fn told(on: u64, tick: u64) {
    let ship = registry::find(on).and_then(|own| chain(Address::of(own)).find(|&own| pilot::is_ship(own)));
    match ship.map(|own| add(&TOLD, &USED, (runtime_of(own), tick))) {
        Some(Added::New) => count(&TIMES),
        Some(Added::Full) => count(&FULL),
        Some(Added::Known) | None => {}
    }
}

/// What `add` did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Added {
    /// It is behind the others now,
    New,
    /// it was there already, and goes on as it is: the second time tells the same chair again,
    Known,
    /// or there is no room.
    Full,
}

/// `own` goes behind the `used` ones of `all`, if its ship is not there.
pub(super) fn add(all: &[Cell<Told>], used: &AtomicUsize, own: Told) -> Added {
    let at = used.load(Relaxed);
    if all[..at].iter().any(|known| known.get().0 == own.0) {
        return Added::Known;
    }
    let Some(place) = all.get(at) else { return Added::Full };
    place.set(own);
    used.store(at + 1, Relaxed);
    Added::New
}

/// Behind the step `tick` those of the `used` ones of `all` leave whose second time has come. Those that are posed alone behind
/// it go into `to`; how many.
pub(super) fn now(all: &[Cell<Told>], used: &AtomicUsize, tick: u64, to: &mut [Told]) -> usize {
    let (mut left, mut many) = (0, 0);
    for at in 0..used.load(Relaxed) {
        let own = all[at].get();
        if tick >= own.1 + BETWEEN {
            continue;
        }
        all[left].set(own);
        left += 1;
        if tick > own.1 {
            to[many] = own;
            many += 1;
        }
    }
    used.store(left, Relaxed);
    many
}

/// The live ship with this runtime ID was posed with all others in the step its chair was told in: where its parts stand now.
fn look(runtime: u64) {
    let Some(own) = registry::find(runtime).map(Address::of) else { return };
    let key = leave::key_by_all(runtime).unwrap_or(NAMELESS);
    let mut posed = Posed::default();
    for body in (0..BODIES_PER_OBJECT).filter_map(|which| find_body(own, which)) {
        poses::pose_one([body.record, body.body], (key, true), |_, _, _, _| (), &mut posed);
    }
    FIRST.fetch_add(posed.shapes, Relaxed);
    SEEN.fetch_add(posed.bodies, Relaxed);
}

/// Every PC after step `tick`, behind `poses::go`: see the head.
pub(super) fn go(tick: u64) {
    if USED.load(Relaxed) == 0 {
        return;
    }
    TOLD[..USED.load(Relaxed)].iter().map(Cell::get).filter(|own| own.1 == tick).for_each(|own| look(own.0));
    let mut those = [(0, 0); ROOM];
    let many = now(&TOLD, &USED, tick, &mut those);
    if many == 0 {
        return;
    }
    travel::between_steps(|| {
        for &(runtime, since) in &those[..many] {
            let ship = registry::find(runtime).map(Address::of);
            // in a sector with an owner it is posed again when that opens
            let sector = |own: &Address| local::sector_key(own.value());
            let is_by_all =
                |own: &Address| poses::by_all(decides(sector(own)), || flies::lets_in(sector(own))).is_some();
            let Some(own) = ship.filter(is_by_all) else { continue };
            let key = leave::key_by_all(runtime).unwrap_or(NAMELESS);
            let is_open = decides(sector(&own)) == Decides::Everyone;
            let mut posed = Posed::default();
            for which in 0..BODIES_PER_OBJECT {
                let Some(body) = find_body(own, which) else { continue };
                poses::pose_one([body.record, body.body], (key, is_open), poses::refresh, &mut posed);
                if asks::wanted() {
                    poses::name(body.record, body.body, |_| Some(key));
                    poses::name_parts(body.record, key, which as usize, poses::FEW, true);
                }
            }
            POSED.fetch_add(posed.bodies, Relaxed);
            MOVED.fetch_add(posed.moved, Relaxed);
            if posed.moved != 0 {
                LAST.fetch_max(tick - since, Relaxed);
            }
        }
    });
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ca_times", TIMES.load(Relaxed)).u64("sown_ca_posed", POSED.load(Relaxed));
    row.u64("sown_ca_moved", MOVED.load(Relaxed)).u64("sown_ca_last", LAST.load(Relaxed));
    row.u64("sown_ca_full", FULL.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ca_first", FIRST.load(Relaxed)).u64("sown_ca_seen", SEEN.load(Relaxed));
}
