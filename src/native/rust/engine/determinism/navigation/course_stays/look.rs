//! X4's look at the way of a ship that a player flies (the threads that work out the ways, several at once), and what
//! is counted of it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, flight_point, nav_point, navigation_agent};
use x4::lockstep::mix;
use x4::{Address, Component, Row, gate, image, registry};

use super::{ON, X4S_OWN, in_step, mode};
use crate::determinism::attention::view_points::sector_find;
use crate::determinism::navigation::path_transforms::has_player_controller;

/// X4 looks at the points of a way: (the agent, where what is to be said is put). What it answers nobody reads.
pub(super) type Look = extern "C" fn(agent: Address, says: usize) -> u64;
/// How far a point is from the place it keeps, in square metres; less than 0: it keeps none.
type Away = extern "C" fn(point: Address) -> f32;
/// X4's `Away`.
const AWAY: u32 = 0x00ea_b2c0;
/// From here on X4 takes it for too far: 50 km.
const TOO_FAR: f32 = 2.5e9;

/// A point of a way in bytes.
const POINT: usize = flight_point::proposed::SIZE as usize;
/// More points than any way has.
const POINTS: usize = 256;

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: looks at a player's way to a ship that is in the sector the way was laid to; those of them with the
/// way's end over 50 km from where it was laid; ways that X4 threw away in such a look; looks with the ship in
/// another sector, and with no word of which sector it was in (both X4's own).
const COUNT_NAMES: [&str; 5] = ["cs_seen", "cs_far", "cs_lost", "cs_moved", "cs_open"];
/// The ship is where the way was laid to.
const SEEN: usize = 0;
/// Too far for X4.
const FAR: usize = 1;
/// The way is gone.
const LOST: usize = 2;
/// The ship is in another sector.
const MOVED: usize = 3;
/// X4 did not keep the sector.
const OPEN: usize = 4;
/// Of every look in `SEEN` the step and the distance: the same on every client.
static SUM: AtomicU64 = AtomicU64::new(0);

/// How many ways of `LOST` the row names.
const NAMED: usize = 4;
/// Of one: the step, the ship's and its target's runtime ID, the distance in km.
const WORDS: usize = 4;
/// The last ones, the newest at `(LOST's count - 1) % NAMED`.
static LAST: [[AtomicU64; WORDS]; NAMED] = [const { [const { AtomicU64::new(0) }; WORDS] }; NAMED];

/// One more of `count`; how many there were.
fn bump(count: usize) -> u64 {
    COUNTS[count].fetch_add(1, Relaxed)
}

/// An object's runtime ID.
fn id_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// X4's `Away` is there to be asked.
pub(super) fn ready() -> bool {
    image::mapped(AWAY)
}

/// The points of the way an agent flies, {begin, end}.
fn points(agent: Address) -> [usize; 2] {
    let list = agent.offset(navigation_agent::PATH_FIRST);
    [0, size_of::<usize>()].map(|at| list.offset(at).load_plain::<usize>())
}

/// The place `point` keeps for where its target was, null: none.
fn kept(point: Address) -> Address {
    point.offset(flight_point::SUB_POINT).load_plain::<Address>()
}

/// The last point of the way of `agent` that hangs on a ship and keeps where that one was, and the ship.
fn to_a_ship(agent: Address) -> Option<(Address, Component)> {
    let [begin, end] = points(agent);
    let many = if begin == 0 { 0 } else { end.saturating_sub(begin) / POINT };
    let is_ship = |target: &Component| target.is_class(class_id::proposed::SHIP as i32) == Some(true);
    (0..many.min(POINTS)).rev().find_map(|i| {
        let point = Address::new(begin).offset(i * POINT);
        if kept(point).is_null() {
            return None;
        }
        let target = registry::find(point.offset(nav_point::REFERENCE).load_plain())?;
        is_ship(&target).then_some((point, target))
    })
}

/// X4's `look` without the place that `point` keeps: about such a point X4 asks nothing but whether its target is
/// there. The point has it again behind the look when the way `is_there` still. (Of a way that X4 has thrown away the
/// place's 96 bytes are left over.)
fn without_place<R>(point: Address, look: impl FnOnce() -> R, is_there: impl FnOnce() -> bool) -> R {
    let place = kept(point);
    point.offset(flight_point::SUB_POINT).store_plain(Address::NULL);
    let said = look();
    if is_there() {
        point.offset(flight_point::SUB_POINT).store_plain(place);
    }
    said
}

/// Of a distance in square metres.
fn kilometres(squared: f32) -> u64 {
    ((squared / 1e6) as u64).isqrt()
}

/// In the place of X4's look at the way of `agent`.
pub(super) extern "C" fn on_look(agent: Address, says: usize) -> u64 {
    let Some(x4s_look) = X4S_OWN.get() else { return 0 }; // never: it is there before the entry is ours
    let look = || x4s_look(agent, says);
    if agent.is_null() || !in_step() {
        return look();
    }
    let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    if ship.is_null() || !has_player_controller(ship) {
        return look();
    }
    let Some((point, target)) = to_a_ship(agent) else { return look() };
    let place = registry::find(kept(point).offset(nav_point::REFERENCE).load_plain());
    // None on a super highway, for both.
    let Some(laid) = sector_find(place) else {
        bump(OPEN);
        return look();
    };
    if sector_find(Some(target)) != Some(laid) {
        bump(MOVED);
        return look();
    }
    let Some(away) = image::address(AWAY).as_c_fn::<Away>().map(|away| away(point)) else { return look() };
    bump(SEEN);
    SUM.fetch_add(word(gate::tick(), away), Relaxed);
    if away > TOO_FAR {
        bump(FAR);
    }
    let named = [gate::tick(), id_of(ship), id_of(Address::of(target)), kilometres(away)];
    let before = points(agent);
    let is_there = || points(agent) == before;
    let said = if mode() == ON { without_place(point, look, is_there) } else { look() };
    if !is_there() {
        let n = bump(LOST) as usize;
        LAST[n % NAMED].iter().zip(named).for_each(|(place, word)| place.store(word, Relaxed));
    }
    said
}

/// What one look adds to `SUM`.
fn word(tick: u64, away: f32) -> u64 {
    mix(mix(tick) ^ u64::from(away.to_bits()))
}

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    COUNTS.iter().chain(LAST.iter().flatten()).for_each(|word| word.store(0, Relaxed));
    SUM.store(0, Relaxed);
}

/// The status row's fields, all the same on every client; `cs_last`: the last of `cs_lost`, `step:ship:target:km`.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("cs_sum", SUM.load(Relaxed)).key("cs_last");
    let mut none = true;
    for [tick, ship, target, km] in LAST.each_ref().map(|one| one.each_ref().map(|w| w.load(Relaxed))) {
        if tick == 0 {
            continue;
        }
        if !none {
            row.append_text(",");
        }
        none = false;
        row.append_u64(tick).append_text(":").append_hex_u64(ship);
        row.append_text(":").append_hex_u64(target).append_text(":").append_u64(km);
    }
    if none {
        row.append_text("-");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A point of a way in X4's shape.
    #[repr(C, align(16))]
    struct Point([u64; POINT / 8]);

    /// `point`, which keeps the place at `place`.
    fn laid(point: &mut Point, place: usize) -> Address {
        let own = Address::new(core::ptr::from_mut(point).expose_provenance());
        own.offset(flight_point::SUB_POINT).store_plain(Address::new(place));
        own
    }

    /// X4 is not shown the place, and the point has it again behind the look.
    #[test]
    fn x4_does_not_see_the_place_of_a_way_that_stays() {
        let mut point = Point([0; POINT / 8]);
        let own = laid(&mut point, 0x5000);
        let mut saw = Address::new(1);
        let said = without_place(
            own,
            || {
                saw = kept(own);
                7
            },
            || true,
        );
        assert_eq!((said, saw, kept(own)), (7, Address::NULL, Address::new(0x5000)));
    }

    /// X4 has thrown the points away for something else: nothing is written where they were.
    #[test]
    fn nothing_is_written_to_a_way_that_is_gone() {
        let mut point = Point([0; POINT / 8]);
        let own = laid(&mut point, 0x5000);
        without_place(own, || own.offset(flight_point::SUB_POINT).store_plain(Address::new(0x77)), || false);
        assert_eq!(kept(own), Address::new(0x77));
    }

    /// A look's word hangs on its step and on the distance; the row's distances are whole kilometres.
    #[test]
    fn a_look_has_its_own_word() {
        assert_eq!(word(3085, 2.6e9), word(3085, 2.6e9));
        assert!(word(3085, 2.6e9) != word(3086, 2.6e9) && word(3085, 2.6e9) != word(3085, 2.7e9));
        assert_eq!([kilometres(TOO_FAR), kilometres(3.844e9), kilometres(-1.0)], [50, 62, 0]);
    }
}
