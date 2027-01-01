//! WHOM A SCRIPT ALL PCs RUN TAKES OUT OF THE WORLD, all of them hear of in that step. X4's mission scripts end people and the rooms
//! made for them as they need: every PC's in the same step, also in a sector with an owner. What has a hull dies by its owner's
//! record (`leave::hold_death`); a person or a room has none and ends at once on each PC. But the event that says so (`DESTROYED`)
//! went the way of all that happens in an owned sector: the owner kept it and told it steps later, the others dropped theirs.
//! X4's scripts live by hearing it at once (READING): the course of doings that puts a person into a room ends itself on that
//! person's death, and two others take who works in a room out of it when the room is just being taken away.
//! MEASURED (r187m-aboard-2, kit 0565fm, both PCs): in 770, behind player 1's way out of a station, fifteen of its people end; in
//! the same step a script puts one of them, dead, into another room, so X4's list of who is in the station names him again; 116
//! steps later his memory is given back, and in 892 a script counts the people and X4 falls at that address. In the scene's games
//! on kit 0568ro the owner kept 38 to 52 such events in these steps, and two of five fell.
//! So who is ended by a mission script, or in the work of a record, is noted as X4 is asked for it (`asked`), and when a script is to
//! hear of that end every PC's hears it at once (`events::is_death`), as of any death. A room that goes with what it hangs on is one,
//! too, where that is noted; a person who does is not: who is in a room can differ from PC to PC.
//! WHO GOES WITH A SHIP goes for all, too: it dies by a record, in the same step on every PC, and X4 names everybody in it in the same
//! call. Its end was heard at once (it has a hull), theirs was kept. MEASURED (kit 0568rp, ten games of the scene, none fell): 4 to 11
//! ends were still kept between 740 and 800. In the four games that log what is made these are exactly the pilots of the very small
//! ships that ended then, 23 of 23, each on both PCs and in the same step. That one of them was put anywhere dead is not
//! shown (`pd_dead` 0 in all ten), but X4's scripts hear of him at once, so ours do.
//! A SHIP THAT LEAVES A WRECK is not marked as ending: it stays, and its pilot goes. MEASURED (first68, kit 0568, busy save): from
//! 1,040 on two scripts each waited for the turn with the end of the pilot of a ship that was shot down, 18 on one PC and 10 on the
//! other to 2,180, and all 13 of them that were looked up in the save sat in a cockpit. So the record's own word counts, too
//! (`leave::ended_for_all`). READING that these ships left wrecks.
//! A SHIP A YARD TAKES APART has no record of its death: X4 makes a wreck of it by itself, in the work of the record that lets the
//! yard's slot go on (`built`), on every PC, and marks it as ending no more than other wrecks. MEASURED (ten-0571-01-far, kit 0571, both
//! logs): the owner kept four ends in 24,485 steps, two each for the pilots of two ships with the order to be recycled, and let them go
//! 7 steps after the other PC. These two are the only ships of that game that X4 ended in a record nobody had told a death with
//! (`sown_lv_unasked` 2 there, the last with the second ship's key). So such an end is noted, too (`by_work`).
//! Who has no name for all, and whom X4 ends by itself on the owner's PC alone, is told as before.
//!
//! In `PERF_SINCE`. The same on every PC: `sown_ed_heard`, scripts that heard such an end at once, above 0 says that this
//! stands, `_aboard`, those of them who went with a ship, `_wrecks`, those of these whose ship left a wreck, and `_sum`, one number
//! of whose end, who heard it and the step: unlike says that somebody was in another place on one PC; `_in_work`, those who went with a
//! ship X4 ended in a record's work: above 0 says that this part stands. Each PC's own: `sown_ed_asked`,
//! ends noted; `_kept`, scripts of the owner that were to hear of the end of somebody or something without a hull whom all PCs have,
//! and wait for the turn: goal 0; `_kept_last`, the last of them; `_beside`, those of a person who went with a room that was noted:
//! goal 0; `_nameless`, scripts that wait for the turn with the end of one no other PC can name.
//! INFERENCE until games have shown it: that X4 falls there no more.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, gate, lockstep};

use super::events::{self, count};
use super::wreck_ends::Asked;
use super::{leave, local, persons, wrote};
use crate::determinism::scripts::md::script_rng::{self, Running};

/// Ends remembered: the oldest makes room. X4 posts an end for the same step or the next one.
const ROOM: usize = 512;
/// Things above another one, at most.
const PARENTS: usize = 16;
/// More ships than the yards take apart in a step or two.
const SHIPS: usize = 32;

/// The runtime IDs of those X4 was asked to end,
static NOTED: [AtomicU64; ROOM] = [const { AtomicU64::new(0) }; ROOM];
/// and how many there were: this PC's own number.
static ASKED: AtomicUsize = AtomicUsize::new(0);
/// The ships X4 ended in a record's work, with the step. On the frame thread alone.
static BY_WORK: Asked<SHIPS> = Asked::new();
/// Scripts that heard of one at once,
static HEARD: AtomicU64 = AtomicU64::new(0);
/// and one number of them.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those that wait for the turn though all have who ended,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// those who went with a ship and were heard,
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// and those of them whose ship left a wreck,
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// or was one of `BY_WORK`,
static IN_WORK: AtomicU64 = AtomicU64::new(0);
/// those without a name for all, which wait, too,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// whose end the last of `KEPT` was,
static KEPT_LAST: AtomicU64 = AtomicU64::new(0);
/// and of people who went with their room.
static BESIDE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    NOTED
        .iter()
        .chain([&HEARD, &SUM, &KEPT, &KEPT_LAST, &BESIDE, &ABOARD, &NAMELESS, &WRECKS, &IN_WORK])
        .for_each(|own| own.store(0, Relaxed));
    ASKED.store(0, Relaxed);
    BY_WORK.clear();
}

/// An end asked for now is asked for on every PC: by a mission script, or in a record's work (`in_record`) and not while another
/// PC's turn is written (`in_sector`).
pub(super) const fn is_for_all(by_mission: bool, in_record: bool, in_sector: bool) -> bool {
    by_mission || in_record && !in_sector
}

/// X4 is asked to end the live `victim`, which has no hull.
pub(super) fn asked(victim: Address) {
    if !gate::on_frame_thread() {
        return;
    }
    let by_mission = matches!(script_rng::running(), Some(Running::Mission(_)));
    let runtime = runtime_of(victim);
    if runtime == 0 || !is_for_all(by_mission, leave::is_as_is(), local::in_sector()) || is_in(runtime) {
        return;
    }
    let many = ASKED.fetch_add(1, Relaxed);
    NOTED[many % ROOM].store(runtime, Relaxed);
}

/// X4 ends a ship by itself, in the work every PC does for a record: no record of its death asked for that (`is_told`), for that one says
/// who has the ship (`leave::note_killed`), and no other PC's turn is written (`in_sector`).
pub(super) const fn is_by_work(is_told: bool, in_record: bool, in_sector: bool) -> bool {
    !is_told && is_for_all(false, in_record, in_sector)
}

/// X4 ends the live `victim` now; by the record of its death when `is_told`. What has no hull is `asked`'s.
pub(super) fn by_work(victim: Address, is_told: bool) {
    let is_works = gate::on_frame_thread() && is_by_work(is_told, leave::is_as_is(), local::in_sector());
    if is_works && leave::is_kept(victim) {
        BY_WORK.add(runtime_of(victim), gate::tick());
    }
}

/// X4 ends the live thing at `own` in a record's work: now, or a step or two ago (`Asked::has`).
fn goes_by_work(own: Address) -> bool {
    BY_WORK.has(runtime_of(own), gate::tick())
}

/// The runtime ID of the live thing at `own`; 0: it has none.
fn runtime_of(own: Address) -> u64 {
    own.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// The end of `runtime` was asked for.
fn is_in(runtime: u64) -> bool {
    runtime != 0 && NOTED.iter().any(|own| own.load(Relaxed) == runtime)
}

/// How an end came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Came {
    /// It was asked for on every PC.
    Alike,
    /// With a ship, or another thing with a hull, whose end every PC has in this step.
    Aboard,
    /// Of a person, with something that was.
    Beside,
    /// Not so.
    Alone,
}

/// See the head: the end of the thing `itself` was asked for, or of one it is in (`above`), or a ship it is in ends (`aboard`); it is a
/// person or not; all PCs have it or not.
pub(super) const fn came(itself: bool, above: bool, aboard: bool, is_person: bool, all_have: bool) -> Came {
    match (itself, aboard, above) {
        _ if !all_have => Came::Alone,
        (true, _, _) => Came::Alike,
        (false, true, _) => Came::Aboard,
        (false, false, true) if is_person => Came::Beside,
        (false, false, true) => Came::Alike,
        (false, false, false) => Came::Alone,
    }
}

/// What the live thing at `own` is in, from the nearest on.
pub(super) fn above(own: Address) -> impl Iterator<Item = Address> {
    let parent = |of: &Address| {
        of.offset(component::PARENT.offset).read::<Address>().filter(|parent| !parent.is_null())
    };
    core::iter::successors(parent(&own), parent).take(PARENTS)
}

/// X4 has marked the live thing at `own` as ending.
fn is_ending(own: Address) -> bool {
    own.offset(component::LIFECYCLE).read::<u8>().is_some_and(|life| life != 0)
}

/// The live thing at `own` has a hull and just ends, by a record every PC does in this step (`leave::hold_death`): X4 has marked it,
/// or makes a wreck of it, as the record says or in its work.
fn ends_for_all(own: Address) -> bool {
    leave::is_kept(own)
        && leave::key_of(runtime_of(own))
            .is_some_and(|key| is_ending(own) || leave::ended_for_all(key, gate::tick()) || goes_by_work(own))
}

/// See `came`, for the `victim` with the runtime ID `runtime`.
fn of(runtime: u64, victim: Address) -> Came {
    let itself = is_in(runtime);
    let is_above = !itself && above(victim).any(|own| is_in(runtime_of(own)));
    let is_aboard = !itself && above(victim).any(ends_for_all);
    if !(itself || is_above || is_aboard) {
        return Came::Alone;
    }
    came(itself, is_above, is_aboard, persons::is_person(victim), leave::key_told(runtime).is_some())
}

/// Every PC's scripts hear at once of the end of `victim`, which has no hull.
pub(super) fn is_alike(runtime: u64, victim: Address) -> bool {
    matches!(of(runtime, victim), Came::Alike | Came::Aboard)
}

/// The mission script `script` hears of an end at once: of one of these, or of what has a hull.
pub(super) fn heard(script: Address) {
    let Some((runtime, victim)) = events::about(script).filter(|&(_, victim)| !leave::is_kept(victim)) else {
        return;
    };
    count(&HEARD);
    let is_aboard = of(runtime, victim) == Came::Aboard;
    ABOARD.fetch_add(is_aboard.into(), Relaxed);
    WRECKS.fetch_add(
        (is_aboard && !above(victim).any(|own| leave::is_kept(own) && is_ending(own))).into(),
        Relaxed,
    );
    IN_WORK.fetch_add((is_aboard && above(victim).any(goes_by_work)).into(), Relaxed);
    let key = leave::key_told(runtime).unwrap_or(0);
    SUM.fetch_add(lockstep::seed(key, wrote::hearer(script).into(), gate::tick(), 0, 0, 0), Relaxed);
}

/// The owner keeps back that something has ended which the mission script `script` was to hear of.
pub(super) fn is_kept_back(script: Address) {
    let Some((runtime, victim)) = events::about(script).filter(|&(_, victim)| !leave::is_kept(victim)) else {
        return;
    };
    let Some(key) = leave::key_told(runtime) else { return count(&NAMELESS) };
    if of(runtime, victim) == Came::Beside {
        count(&BESIDE);
    }
    count(&KEPT);
    KEPT_LAST.store(key, Relaxed);
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ed_heard", HEARD.load(Relaxed)).hex_u64("sown_ed_sum", SUM.load(Relaxed));
    row.u64("sown_ed_asked", ASKED.load(Relaxed) as u64).u64("sown_ed_kept", KEPT.load(Relaxed));
    row.hex_u64("sown_ed_kept_last", KEPT_LAST.load(Relaxed)).u64("sown_ed_beside", BESIDE.load(Relaxed));
    row.u64("sown_ed_aboard", ABOARD.load(Relaxed)).u64("sown_ed_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_ed_wrecks", WRECKS.load(Relaxed)).u64("sown_ed_in_work", IN_WORK.load(Relaxed));
}
