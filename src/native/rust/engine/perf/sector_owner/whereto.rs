//! WHERE A SCRIPT PUTS A SHIP, when that is a zone not all PCs have by one name.
//! X4's mission scripts put ships beside the player: thirteen kinds of encounters, every some minutes. The script names a sector
//! and a place, and X4 takes the zone that lies there or makes one. Every PC runs that script, and the ship's owner keeps the
//! crossing back and tells it, by the names of the ship and of the zone (`leave`). In a sector with an owner such a zone has a
//! number of each PC's own, and one X4 has just made has no name at all: that comes at the end of the step in which the zone
//! joins its sector, and X4 delivers the ship's event in the middle of it. So the crossing could not be told, X4 did it on the
//! owner's PC alone, and the other PCs had dropped theirs.
//! MEASURED (test-meets-0516, second world, steps 2,207 to 2,232): 13 ships of four encounters put beside player 2, in a sector
//! PC 1 worked out, 5 on PC 1 alone and 8 on PC 2 alone; none of the zones took a number of the list all PCs share, and the
//! one zone made for it, in 2,206, had its name one step behind the first two losses. In 2,231 the PCs made 382 and 383
//! numbers. No other game of 0500 to 0516 had an encounter where sectors have owners.
//!
//! So such a crossing is kept with this PC's number of the zone (`Leaving::into_unnamed`). After each step, before this PC's
//! message, the zone is looked at (`where_to`):
//! - it has no name yet: once more after the next step;
//! - all PCs have it, by its number, by a turn or by a record: the crossing gets the name and is told as any other;
//! - else this PC tells the zone by a record (`open_zones`), also when its sector is another PC's. For where the owner has a
//!   zone at that place that nobody was told of, X4 takes that one there and makes none, and the zone made here is here alone.
//!   With the record every PC has it, and the ship goes some steps later;
//! - it is gone, or has waited for `PATIENCE` steps: the ship stays where it is, on every PC, for the others dropped theirs.
//!
//! `sown_in_asked` counts such crossings of this PC's and `sown_in_named` those that got a name: above 0 this stands, and
//! `sown_lv_lost` stays 0. Goal 0: `sown_in_nowhere` and `sown_in_late`. `sown_in_longest`: steps one waited.
//!
//! A ZONE THAT WAS THERE FOR ALL MAY BE GONE ON THE PC THAT WORKS ITS SECTOR OUT. X4 takes a zone it made for ships away when it is
//! empty; the others keep it until a turn tells so, and one something still holds here longer. MEASURED (s2-0552h-02-far, step
//! 13,610): player 1 jumped into a zone of player 2's sector that had ended there in 6,148 and was told as gone in 6,548. On
//! player 1's PC it stood still, X4 took it for the jump, and on player 2's PC the ship had nowhere to go: `gone=92dab/c`. The
//! sector had opened for it as it should. No script there heard that the player had come, and 715 numbers were made on one PC
//! alone. So a ship that goes into such a zone of another PC's sector is told only when a record has told the zone
//! (`is_there_for_all`, `open_zones`): behind it every PC has the zone, made anew where it was gone, and keeps it until the
//! hand-over. A player's ship waits for the hand-over at the same time, so it comes no later.
//! `sown_in_first`: crossings of this PC's whose zone was told so. Goal 0: `sown_in_unsure`, those that waited too long for that
//! and went as before. `sown_oz_back`: zones that were gone on this PC, their sector's, when such a record came: each is a ship
//! that would have been lost here.
//!
//! A ROCK FIELD'S ZONE NEVER GETS A NAME ON A PC THAT DOES NOT WORK ITS SECTOR OUT (`local::has_no_name`): X4's thread for regions makes
//! those around each player that counts, on every PC, and the owner's alone get names, which his next turn tells. A ship put into one
//! before that waited here for a name that was not to come, and stayed where it was. MEASURED (row 474, tunnel466b-0594): both PCs made
//! 15 such zones in 9e5 in step 1,729; on player 2's, the owner's, they had names in 1,730, on player 1's none (`rec_owned`). A
//! script's warp of player 1's ship into that sector in 1,890 was given up 201 steps later (`sown_in_late`), and the ship never came.
//! In tunnel466-0594 the same warp came in 1,290, before any of these: X4 made a zone for it, that had its name one step later, and
//! the ship came. X4's stories put their ships so. That the zone without a name was one of the 15 is INFERENCE.
//! So such a zone gets the name of its place, on the PC whose ship goes into it (`names`), and the record tells it as any other. The
//! owner has two zones at that place then, as where X4 has made one here for the ship. It gets its name only in a step in which the
//! record can go (`open_zones::can_tell`): a zone with a name on this PC alone would stay behind the opening. One that was made while
//! the sector was everybody's has a number all PCs share, and none has a name for it: every PC gives it the record's (`is_named`),
//! and nobody makes another. `sown_in_given` counts the first, `sown_in_shared` the second, each PC's own; `sown_in_ungiven`, goal 0:
//! looks at one that could get none.
//! A ship with a player aboard that a script puts from a sector that is everybody's goes by the same (`jumps`).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::zone;
use x4::{Address, Cell, Row, gate, registry};

use super::attention::runtime_of;
use super::events::count;
use super::leave::Leaving;
use super::{Decides, decides, leave, local, open_zones, put_down, share, turns, waits, zones};
use crate::determinism::creation::world_created;

/// So many steps one waits at most. A record takes some ten; the last turns of a sector that is handed over some dozens.
pub(super) const PATIENCE: u64 = 200;
/// One that was not looked at for so many steps waits anew.
pub(super) const REST: u64 = 40;
/// So many crossings wait at one time for a record of their zone.
const MOST: usize = 64;
/// So many zones of rock fields without a name are remembered: some thirty come at once where a player flies in.
const FIELD_ZONES: usize = 1024;

/// In place of the first look's step: the record is done.
const DONE: u64 = u64::MAX;

/// A crossing that waits for a record of its zone: the key of the ship and of the zone, the step of the first look (`DONE`: the
/// record is done) and of the last.
pub(super) type Wait = [u64; 4];
/// How a crossing's zone stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    /// Its record was done while the crossing waited.
    Yes,
    /// Not yet, since so many steps.
    Since(u64),
    /// Nobody can say: there is no room.
    Unsure,
}
/// Those of this PC, in any order; a ship of 0: none.
static WAITS: [Cell<Wait>; MOST] = [const { Cell::new([0; 4]) }; MOST];
/// Crossings whose zone a record told first,
static FIRST: AtomicU64 = AtomicU64::new(0);
/// and those that went without one: they waited too long, or there is no room for more told zones.
static UNSURE: AtomicU64 = AtomicU64::new(0);

/// Zones of rock fields that were left without a name on this PC, the last ones,
static FIELDS: zones::Lately<FIELD_ZONES> = zones::Lately::new();
/// those of them that got one because a ship goes into them,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// those with a number all PCs share that got their name by a record,
static SHARED: AtomicU64 = AtomicU64::new(0);
/// and looks at one that could get none.
static UNGIVEN: AtomicU64 = AtomicU64::new(0);

/// What becomes of a crossing into a zone that has no name for all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Goes {
    /// All PCs have the zone by this portable key.
    Into(u64),
    /// Not yet.
    Waits,
    /// The ship stays where it is.
    Nowhere,
}

/// Crossings of this PC's into a zone without a name for all,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// those whose zone got one,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// those whose zone was gone before,
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// those that waited too long,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and the most steps one waited.
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&ASKED, &NAMED, &NOWHERE, &LATE, &LONGEST, &FIRST, &UNSURE, &GIVEN, &SHARED, &UNGIVEN];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    WAITS.iter().for_each(|own| own.set([0; 4]));
    FIELDS.clear();
}

/// X4's thread for regions has made the zone with the runtime ID `zone`, and it gets no name (`local::has_no_name`). On any thread.
pub(super) fn is_left_unnamed(zone: u64) {
    FIELDS.add(zone);
}

/// The zone with the runtime ID `zone` is one of a rock field's that got no name here.
pub(super) fn is_of_a_field(zone: u64) -> bool {
    FIELDS.has(zone)
}

/// Whether a zone without a name gets that of its place when a ship goes into it: one `of_a_field`, for any other gets its own at
/// the end of a step. Where nobody works the sector out, as `who` says, the others would hear of it by no record.
pub(super) const fn gets_one(who: Decides, of_a_field: bool) -> bool {
    of_a_field && !matches!(who, Decides::Everyone)
}

/// The zone at `own` with the runtime ID `runtime` gets the name of its place in `sector` now. None: it is none of `FIELDS`, or
/// it can get none.
fn names(own: Address, runtime: u64, sector: u64) -> Option<u64> {
    let may_get_one = gate::on_frame_thread() && gets_one(decides(sector), FIELDS.has(runtime));
    if !may_get_one || !open_zones::can_tell(sector) {
        return None;
    }
    let place = leave::here(sector).and_then(|space| share::place_in(own, space));
    let name = place.map(|place| put_down::name_at(gate::tick(), sector, place));
    let name = name.filter(|&name| world_created::adopt(runtime, name));
    count(if name.is_some() { &GIVEN } else { &UNGIVEN });
    name
}

/// Every PC but the teller's, before the record of the zone `key` at the place `at` in `sector` is done: when that is one every PC has
/// by its number `runtime` (0: it is not) and none by a name, it gets this one here, too.
pub(super) fn is_named(runtime: u64, key: u64, sector: u64, at: [f32; 3]) {
    let is_its = |own: &Address| local::sector_key(own.value()) == sector;
    let own = Some(runtime).filter(|&own| own != 0 && FIELDS.has(own)).and_then(registry::find);
    let Some(own) = own.map(Address::of).filter(is_its) else { return };
    let place = leave::here(sector).and_then(|space| share::place_in(own, space));
    let lies_there = place.is_some_and(|own| own.iter().zip(at).all(|(own, at)| (own - at).abs() < 1.0));
    if lies_there && leave::key_by_all(runtime).is_none() {
        count(if world_created::adopt(runtime, key) { &SHARED } else { &UNGIVEN });
    }
}

/// Whether all PCs have a zone by its number: that `is_own` or is one all share. A zone `of_a_field` had no name on any PC.
pub(super) const fn by_number(is_own: bool, of_a_field: bool) -> bool {
    !is_own && !of_a_field
}

/// This PC, before its message of step `now`: the zone `crossing` goes into is there on every PC when that is told now. One X4 made
/// for ships, in a sector another PC works out, is told first.
pub(super) fn is_there_for_all(crossing: &Leaving, now: u64) -> bool {
    let own = [crossing.ship(), crossing.target()];
    let is_his = |zone: &Address| {
        zones::is_for_ships(*zone) && decides(local::sector_key(zone.value())) == Decides::Elsewhere
    };
    let zone = leave::here(own[1]).filter(|zone| !crossing.has_one_owner() && is_his(zone));
    let Some(zone) = zone else { return true };
    // The hand-over ends what `open_zones` has. A ship that waits for it at the border needs no second record: nobody takes the
    // zone away before the sector opens.
    let steps = match waited(&WAITS, own, now, open_zones::has(own[1])) {
        Told::Yes => return true,
        // It would wait in vain: it goes at once, as before.
        Told::Since(steps) if open_zones::is_full() => {
            if steps == 0 {
                count(&UNSURE);
            }
            return true;
        }
        Told::Since(steps) => steps,
        Told::Unsure => PATIENCE + 1,
    };
    if steps == 0 {
        count(&FIRST);
    }
    if steps == PATIENCE + 1 {
        count(&UNSURE);
    }
    if steps <= PATIENCE {
        open_zones::wants_for_a_ship(runtime_of(zone));
    }
    steps > PATIENCE
}

/// How the zone of the crossing `own`, a ship and its zone, stands in step `now`, by the `list` of those that wait; it is in there
/// from now on. `is_told`: the record is done now.
pub(super) fn waited(list: &[Cell<Wait>], own: [u64; 2], now: u64, is_told: bool) -> Told {
    let is_over = |wait: Wait| wait[0] == 0 || wait[3] + REST < now;
    let place = list.iter().find(|wait| wait.get()[..2] == own);
    let before = place.map(Cell::get).filter(|&wait| !is_over(wait)).map_or(now, |wait| wait[2]);
    let since = if is_told { DONE } else { before };
    if let Some(place) = place.or_else(|| list.iter().find(|wait| is_over(wait.get()))) {
        place.set([own[0], own[1], since, now]);
    } else if !is_told {
        return Told::Unsure;
    }
    if since == DONE { Told::Yes } else { Told::Since(now.saturating_sub(since)) }
}

/// A ship may be put into `space` before all PCs have a name for it: it is a zone. One more such crossing is asked for.
pub(super) fn may_wait(space: Address) -> bool {
    let is_zone = space.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true);
    ASKED.fetch_add(is_zone.into(), Relaxed);
    is_zone
}

/// This PC, after step `tick` and before its message: what waits for the name of its zone.
pub(super) fn look(tick: u64) {
    let name = |zone: u64, since: u32| {
        let waited = u64::from((tick as u32).wrapping_sub(since));
        let goes = in_time(where_to(zone), waited);
        LONGEST.fetch_max(waited, Relaxed);
        match goes {
            Goes::Into(_) => count(&NAMED),
            Goes::Nowhere if waited > PATIENCE => count(&LATE),
            Goes::Nowhere => count(&NOWHERE),
            Goes::Waits => {}
        }
        goes
    };
    leave::name_targets(name, |ship| {
        waits::asks_anew(leave::runtime_of(ship));
    });
}

/// `goes`, for one that has `waited` so many steps.
pub(super) fn in_time(goes: Goes, waited: u64) -> Goes {
    if goes == Goes::Waits && waited > PATIENCE { Goes::Nowhere } else { goes }
}

/// Where a ship goes that X4 puts into the zone with this PC's runtime ID `runtime`, or what lies in it (`region_things`). One
/// the others lack is told.
pub(super) fn where_to(runtime: u64) -> Goes {
    let Some(own) = registry::find(runtime).map(Address::of).filter(|&own| !zones::is_taken(own)) else {
        return Goes::Nowhere;
    };
    let sector = local::sector_key(own.value());
    let all_have = |key: u64| {
        by_number(leave::only_here(runtime), FIELDS.has(runtime))
            || open_zones::has(key)
            || match decides(sector) {
                Decides::Everyone => true,
                Decides::Here => turns::others_have(sector, key),
                Decides::Elsewhere => zones::is_his(own, sector),
            }
    };
    let name = leave::key_by_all(runtime).or_else(|| names(own, runtime, sector));
    by_name(name, all_have, || open_zones::wants_for_a_ship(runtime))
}

/// See `where_to`: the zone has this `name`; `all_have` says it of the name, and `tell` has the others get the zone.
pub(super) fn by_name(
    name: Option<u64>,
    all_have: impl Fn(u64) -> bool,
    tell: impl FnOnce() -> bool,
) -> Goes {
    match name {
        Some(key) if all_have(key) => Goes::Into(key),
        Some(_) => {
            tell(); // no room: once more after the next step
            Goes::Waits
        }
        None => Goes::Waits,
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_in_given", GIVEN.load(Relaxed));
    row.u64("sown_in_shared", SHARED.load(Relaxed));
    row.u64("sown_in_ungiven", UNGIVEN.load(Relaxed));
}

/// The part of the row for the newest.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_in_first", FIRST.load(Relaxed));
    row.u64("sown_in_unsure", UNSURE.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_in_asked", &ASKED),
        ("sown_in_named", &NAMED),
        ("sown_in_nowhere", &NOWHERE),
        ("sown_in_late", &LATE),
        ("sown_in_longest", &LONGEST),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
