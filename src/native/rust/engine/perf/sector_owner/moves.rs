//! Where a ship flies to when the place lies in another sector, across the border of one with an owner. X4's move needs a
//! zone there to say where the place is: it takes the one around the place, and where there is none it makes one. A
//! pilot of an owned sector does that on its owner's PC alone, so the other sector had a zone more there, linked with its
//! neighbours by two shared numbers each (MEASURED, s65-new: a move of player 1's own at step 1,173, one zone and two
//! numbers more, and the PCs were apart by the next number alone; a zone made at 1,165 had no neighbour, took no shared
//! number, and nobody saw it).
//! Now such a move takes a zone of the map: the one around the place, or the next one to it. X4 tells the place from
//! that zone, so the ship flies to the same spot, nothing is made, and every PC knows the zone. A zone X4 made for ships is
//! not taken: it may be gone on one PC sooner than on the other. A move every PC makes into an owned sector does the
//! same: each PC has other zones there. The ship begins its way anew when it is across, on every PC.
//! X4's move asks for a zone in two places, and its search for a way in a third: all three are here. At the first X4 does
//! not look whether it got a zone, so it always gets one. What the player's own map asks for stays as it is.
//! Not covered: a sector without any zone of the map (`sown_mz_none`): X4 makes one there as before.
//!
//! Searches count for themselves (`sown_mz_way`): a mod may keep what it found out about a way in one table of all its scripts,
//! which the pilots of owned sectors fill on their owner's PC alone. Then a pilot of all PCs searches on one PC and not on
//! another, and does the same on both. What the moves got (`sown_mz_sum`) has to be equal.
//!
//! `sown_mz_last` names the last moves every PC made, `sown_mz_ways` the last searches: `step:who:zone:place:call`. Who is
//! the ship whose script runs, else the object X4 delivers an event of, 0: neither. The place is x, y and z in steps of 100 m (`marked`),
//! the call 0 or 1 of a move, 2 of a search for a way.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_script_context, class_id, component, sector, zone};
use x4::float::to_i64_c;
use x4::{Address, Row, gate};

use super::commands::Runs;
use super::events::count;
use super::lasts::Lasts;
use super::safe::{self, FindFn, Way};
use super::{built, decides, leave, local, share};
use crate::determinism::creation::world_identity;
use crate::determinism::navigation::tempzone_local;
use crate::determinism::scripts::md::script_rng;

/// What the three calls ask.
pub(super) const FIND: u32 = sector::function::FIND_ZONE_AT.rva;

/// The call of X4's search for a way.
pub(super) const SEARCH: u64 = 2;

/// Moves every PC makes that got a zone of the map: the same number on every PC.
static ALL: AtomicU64 = AtomicU64::new(0);
/// Made of the zones they got, the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Searches of scripts of every PC that got one,
static WAYS: AtomicU64 = AtomicU64::new(0);
/// and what they got: may differ, see above.
static WAYS_SUM: AtomicU64 = AtomicU64::new(0);
/// Moves of this PC's own sectors that got one.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Those of both kinds for which no zone lay around the place.
static NEXT: AtomicU64 = AtomicU64::new(0);
/// The last of `ALL`,
static LAST: Lasts<5, 24> = Lasts::new();
/// and of `WAYS`.
static LAST_WAYS: Lasts<5, 8> = Lasts::new();
/// The sector has no zone of the map.
static NONE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SUM.store(0, Relaxed);
    WAYS_SUM.store(0, Relaxed);
    LAST.clear();
    LAST_WAYS.clear();
}

/// X4 works here on what every PC does in this step: no sector's own pilot or work is at it.
pub(super) fn is_everyones() -> bool {
    let is_open = script_rng::open_ai_contexts().next().is_some();
    leave::is_as_is() || !is_alone(is_open, local::works(), local::here())
}

/// X4's move, or its search for a way, looks for the zone at the place `at` of the sector `space`.
pub(super) extern "C" fn on_find<const CALL: u64>(space: usize, to: Address, at: usize) -> usize {
    let every = is_everyones();
    let runs = if every { Runs::Everyone } else { Runs::Here };
    let crosses = safe::is_ours() && safe::way(runs, decides(local::sector_key(space))) != Way::X4s;
    if !crosses || tempzone_local::is_interface() {
        return sector::function::FIND_ZONE_AT.as_c_fn::<FindFn>()(space, to, at);
    }
    let answer = safe::find_for(Way::Common, space, to, at);
    if to.load_plain::<Address>().is_null() {
        let place = Address::new(at).load_plain::<[f32; 3]>();
        let Some(next) = of_the_map(Address::new(space), place) else {
            count(&NONE);
            return answer;
        };
        count(&NEXT);
        to.store_plain::<Address>(next);
    }
    if every {
        let zone = key_of(to.load_plain::<Address>());
        let own = [gate::tick(), whose(), zone, marked(Address::new(at).load_plain::<[f32; 3]>()), CALL];
        let (all, sum) = if CALL == SEARCH { (&WAYS, &WAYS_SUM) } else { (&ALL, &SUM) };
        count(all);
        sum.store(more(sum.load(Relaxed), zone), Relaxed);
        if CALL == SEARCH { LAST_WAYS.add(own) } else { LAST.add(own) }
    } else {
        count(&OWN);
    }
    answer
}

/// Whether this PC alone makes the move. With a script open that script says it, by the sector it `works` for: every PC runs
/// one from outside, also when it hears an event of an owned sector, which the work `here` is then. Without one it is the
/// work that runs.
pub(super) fn is_alone(is_script_open: bool, works: bool, here: bool) -> bool {
    if is_script_open { works } else { here }
}

/// `sum` with one more zone, `key`.
pub(super) fn more(sum: u64, key: u64) -> u64 {
    (sum ^ key).wrapping_mul(0x100_0000_01b3).rotate_left(23)
}

/// The place `at` as one number: x, y and z in steps of 100 m from 0x80000 on, five digits each.
pub(super) fn marked(at: [f32; 3]) -> u64 {
    at.into_iter()
        .fold(0, |all, own| all << 20 | (to_i64_c(f64::from(own / 100.0)) + 0x8_0000) as u64 & 0xf_ffff)
}

/// The key of the ship whose script runs, or of what X4 delivers an event of; 0: neither.
pub(super) fn whose() -> u64 {
    let ship = script_rng::open_ai_contexts()
        .next()
        .map(|context| Address::new(context).offset(ai_script_context::ENTITY).load_plain::<Address>());
    let own = ship.unwrap_or(Address::new(local::source()));
    let runtime = (!own.is_null()).then(|| own.offset(component::RUNTIME_ID.offset));
    runtime.and_then(|runtime| leave::key_of(runtime.load_plain::<u64>())).unwrap_or(0)
}

/// The save's key of `zone`.
fn key_of(zone: Address) -> u64 {
    world_identity::saved_key(zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The zone of the map in `sector` that is next to the place `at`. X4's fixed zones only: they lie at the same places on
/// every PC.
pub(super) fn of_the_map(sector: Address, at: [f32; 3]) -> Option<Address> {
    let zones = fixed_zones(sector).filter(|&own| key_of(own) != 0);
    nearest(zones.filter_map(|own| Some((own, key_of(own), share::place_in(own, sector)?))), at)
}

/// The zones in `sector` that X4 did not make for ships, or in which a station stands since; no highways.
pub(super) fn fixed_zones(sector: Address) -> impl Iterator<Item = Address> {
    let is =
        |own: Address, class: u32| own.component().and_then(|own| own.is_class(class as i32)) == Some(true);
    built::children(sector).filter(move |&own| {
        is(own, zone::CLASS_ID as u32)
            && !is(own, class_id::proposed::HIGHWAY)
            && own.offset(zone::proposed::IS_TEMPORARY).read::<u8>() == Some(0)
    })
}

/// The zone of the map next to `object` in its sector. None: that has none.
pub(super) fn next_to(object: Address) -> Option<Address> {
    let sector = local::sector_of(object.value())?;
    of_the_map(sector, share::place_in(object, sector)?)
}

/// Of `all`, each with its key and its place, the one next to `at`; of two as near the one with the lower key.
pub(super) fn nearest<T>(all: impl Iterator<Item = (T, u64, [f32; 3])>, at: [f32; 3]) -> Option<T> {
    all.map(|(own, key, place)| (share::distance(place, at), key, own))
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, _, own)| own)
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mz_all", ALL.load(Relaxed));
    row.u64("sown_mz_own", OWN.load(Relaxed));
    row.u64("sown_mz_next", NEXT.load(Relaxed));
    row.u64("sown_mz_none", NONE.load(Relaxed));
    row.hex_u64("sown_mz_sum", SUM.load(Relaxed));
    row.u64("sown_mz_way", WAYS.load(Relaxed));
    row.hex_u64("sown_mz_way_sum", WAYS_SUM.load(Relaxed));
    LAST.field(row, "sown_mz_last");
    LAST_WAYS.field(row, "sown_mz_ways");
}
