//! Somebody whom a script every PC runs puts somewhere, or sends on their way, in a sector with an owner (`persons`).
//!
//! X4 says at once, in the middle of that script, who has left what and who has come into what. It says so where somebody really
//! changes place. Beside a player people walk, elsewhere they are at the end of each way at once, so one PC has somebody in a room
//! whom another has had in the seat all along. What a script raises counts as everybody's, so the scripts of one PC heard of it
//! alone. MEASURED (docks17-foot, step 2,202): X4's story put a pilot, who had walked across the dock beside player 2, into the
//! seat of his ship. PC 2 heard that he had left the station and PC 1 heard nothing. In the next step the script that clears people
//! away ran on PC 2 alone, and the two had unlike numbers from there to the end. So who enters and who leaves is the owner's to
//! tell as long as such a put goes on: all hear it with the next carry, or nobody does (`while_put`, `tells`).
//!
//! From the step in which a script sends somebody off to the owner's first word of them nothing was told of where they are. X4
//! asks how near a player is to them meanwhile, and that went by what they are in on each PC. MEASURED (the same game, steps 2,043
//! to 2,060): that pilot had walked out of his cockpit on PC 2 and was in it on PC 1, so the story looked how far he was
//! from the seat on PC 2 alone. In the step in which they are sent off they are in the same thing on every PC as long as
//! nothing was told of them, so that counts until something is told, or a script puts them somewhere (`leaves`, `held_by`).
//! Nor was anything told of the place they stood at, and a script that asked for it heard of each PC's own. MEASURED
//! (stays2-0562, steps 823 to 860): the sector of player 2, on foot, got an owner in 823, and so much was told at once that the first
//! word about people waited for more than 23 steps. In 829 our own script sent the figure that stands for the player off. In 839 it
//! was at the end of its way on PC 2 and at another place on PC 1, so from 860 on PC 1 alone put it there anew in every step. The
//! owner's word of it came behind the first of these puts there and counted for nothing (`persons::is_old`; `sown_ps_old` one higher
//! on PC 1), and there was no other, for the figure stood. So the place and the way they looked count from the step in which they
//! are sent off, too, while somebody is near it: then its owner is about to tell (`stood`). Where nobody is near all PCs have them
//! at the end of the way at once, and that is right.
//! THAT A ROOM IS NEAR IS NEWS TOO, and it waits like all other. MEASURED (first68 and ten more games of the same scene, steps 740 to
//! 830): player 1 went to another room in a sector with an owner, our script put their figure there in 747 and sent it off in 766,
//! and more than 40 steps later nobody else knew yet that this room is near. So in 767 each PC heard where its own figure was, in
//! every one of these games: on its way on PC 1, where it had stood on PC 2. In four of them PC 1 alone put it there anew in every
//! step from then on; in the others both did, by luck. Which room a player on foot is in all PCs know in the same step
//! (`afoot`), and who is there with them is about to be told of as well (`afoot::has_player`).
//! Not covered: somebody the owner no longer tells of, for they went out of sight on the way.
//!
//! WHO IS ON A WAY ALREADY WHEN THEIR SECTOR GETS AN OWNER, or the ship they are on comes into one that has one, was sent off while
//! nobody had to tell of them, so nothing was written down, and until the owner's first word each PC heard of its own (row 633).
//! MEASURED (r60on-crash19-0595wsp2, all three logs): player 3 stood in a ship in everybody's sector and their figure was on a walk
//! when it became theirs in 6,531. Our script asks 30 steps behind a walk whether the figure has come to its place. In 6,536 it stood
//! on PCs 1 and 2 where it had been in 6,530, 0.8 m off, so the script put it there anew in every step for 200 steps; on PC 3 it had
//! walked on. What scripts heard of people was unlike from then on (`sown_ps_asked` 100 and 66 in 60 steps), and in 18,469 the worlds
//! parted by one of the crew of that ship, who set off a step earlier on PC 3; that the one led to the other is INFERENCE. In 24
//! of 27 games what scripts hear of people is alike to the end, and in two it goes apart only behind a parting.
//! So in that step, in which they are in the same place on every PC, everybody near a player who is on a way is written down (`begins`),
//! and where they are then counts until something is told, or a script puts them somewhere. Who went on by one PC's word (`underway`) is
//! elsewhere on each, so of them it is what that PC told last, whether they walk or not. Their room need not be told as near first, for
//! all PCs saw that somebody is; but if nothing comes for `SOON` steps nobody is near them any longer, and it is as for all others.
//! `X4MP_ON_A_WAY=0`, the same on every PC: nothing is written down then, for the red twin of a test.
//!
//! In `PERF_FRESH`, the same on every PC: `sown_ps_begun`, how many were written down so, above 0 says that this stands, and
//! `sown_ps_begun_sum`, made of who, where and when: unlike on two PCs says that they were not in the same place in that step.
//! `sown_ps_begun_old`: how often a script asked about one of them behind `SOON`, when nobody had told of them: above 0 says that it
//! heard of each PC's own place then, while what they are in was still the one written down.
//!
//! In `PERF_LATEST`: `sown_ps_sent` and `sown_ps_sent_asked` are the same on every PC, how many were sent off so and how often a
//! script asked what one of them is in. `sown_ps_put_said` is each PC's own: what X4 said during a put. `sown_ps_sent_full` must be 0.
//! In `PERF_FRESH`, the same on every PC: `sown_ps_sent_stood`, how often a script heard of the place one of them had stood at;
//! above 0 says that this was needed. In `PERF_SINCE` `sown_ps_stood_room`: how many of these were in a room of which nobody had
//! said yet that it is near.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, guard, lockstep, registry};

use super::events::count;
use super::persons::Person;
use super::struck::{Kept, Times};
use super::{Decides, turns, underway};

/// X4's numbers of what it says then: somebody has come into something,
const ENTERED: u32 = 0x4b1;
/// or has left it.
const LEFT: u32 = 0x4b2;
/// Stands for the sector while nobody tells of a put (`unsaid`).
const NOBODYS: u64 = 0;
/// People on their way of whom nothing was told yet, at most.
const PEOPLE: usize = 1 << 10;

/// The switch of `begins`.
const SWITCH: &CStr = c"X4MP_ON_A_WAY";
/// So many steps behind the one they were written down in the owner has told that somebody is near them, if that is so.
pub(super) const SOON: u64 = 200;

/// Not `0`: who is on a way when their sector gets an owner is written down.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// The step in which each of these was.
static BEGAN: Times<PEOPLE> = Times::new();
/// How many were,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// and a number of who, where and when.
static BEGUN_SUM: AtomicU64 = AtomicU64::new(0);
/// See `sown_ps_begun_old`.
static BEGUN_OLD: AtomicU64 = AtomicU64::new(0);
/// What everybody was in, and where there, who was sent off and of whom nothing was told since.
static FROM: Kept<Person, PEOPLE> = Kept::new();
/// The sector of whoever is put somewhere now, as `underway::sector_of` says it.
static PUTTING: Cell<Option<u64>> = Cell::new(None);
/// See the counters above.
static SENT: AtomicU64 = AtomicU64::new(0);
/// How often a script every PC runs asked of one of them.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// How often it heard of the place one of them had stood at.
static STOOD: AtomicU64 = AtomicU64::new(0);
/// How often that place was in a room of which only the player there said that it is near.
static ROOM: AtomicU64 = AtomicU64::new(0);
/// What X4 said during a put on this PC.
static SAID: AtomicU64 = AtomicU64::new(0);
/// People there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    FROM.clear();
    BEGAN.clear();
    PUTTING.set(None);
    let counts = [&SENT, &ASKED, &STOOD, &ROOM, &SAID, &FULL, &BEGUN, &BEGUN_SUM, &BEGUN_OLD];
    counts.iter().for_each(|own| own.store(0, Relaxed));
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
}

/// Every PC in the same step: the sector `sector` gets an owner, or is nobody's again.
pub(super) fn ends(sector: u64) {
    FROM.forget(sector);
    BEGAN.forget(sector);
}

/// Every PC in the step `tick`: the person `runtime`, whom all know by `key`, comes under an owner, that of the sector `sector`, on
/// their way. `now`: how they are for everybody in this step.
pub(super) fn begins(
    [runtime, key]: [u64; 2],
    sector: u64,
    now: Person,
    tick: u64,
    is_gone: impl Fn(u64) -> bool,
) {
    if !IS_ON.load(Relaxed) || now.parent == 0 || FROM.told(runtime, sector).is_some() {
        return;
    }
    let is_kept = FROM.tell((runtime, sector, Person { state: 0, ..now }), &is_gone)
        && BEGAN.tell((runtime, sector, tick as f64), is_gone);
    if !is_kept {
        FROM.left(runtime);
        return count(&FULL);
    }
    count(&BEGUN);
    let place = now.place.iter().fold(key, |all, own| lockstep::mix(all ^ u64::from(own.to_bits())));
    BEGUN_SUM.fetch_add(lockstep::seed(0, tick, place, 0, 0, 0), Relaxed); // in no order
}

/// A script every PC runs asked about the person `runtime` in the sector `sector`, and nothing that is told of them was the answer.
pub(super) fn is_unanswered(runtime: u64, sector: u64) {
    BEGUN_OLD.fetch_add(BEGAN.told(runtime, sector).is_some().into(), Relaxed);
}

/// The person `runtime` was written down so in the sector `sector` a short time before the step `tick`.
pub(super) fn is_new(runtime: u64, sector: u64, tick: u64) -> bool {
    BEGAN.told(runtime, sector).is_some_and(|began| tick as f64 - began <= SOON as f64)
}

/// X4 does `run`, a put of somebody in the sector `sector` with an owner by a script every PC runs; None: it is none of these.
pub(super) fn while_put<R: Default>(sector: Option<u64>, run: impl FnOnce() -> R) -> R {
    if sector.is_none() {
        return run();
    }
    let before = PUTTING.get();
    PUTTING.set(sector);
    guard::finally(run, || PUTTING.set(before))
}

/// X4 does `run`, a put of somebody on some PCs, for they are elsewhere there: nobody tells of who enters and who leaves by it.
pub(super) fn unsaid<R: Default>(run: impl FnOnce() -> R) -> R {
    while_put(Some(NOBODYS), run)
}

/// Who tells of the event with X4's number `keyword`, and the sector, if X4 says so because somebody is put somewhere now.
pub(super) fn tells(keyword: impl FnOnce() -> Option<u32>) -> Option<(Decides, u64)> {
    let sector = PUTTING.get()?;
    keyword().filter(|own| [ENTERED, LEFT].contains(own))?;
    count(&SAID);
    Some(if sector == NOBODYS { (Decides::Elsewhere, 0) } else { underway::who_in(sector) })
}

/// Every PC in the same step: a script sends the person `runtime` in the sector `sector` with an owner off, of whom nothing is told.
/// `now`: how they are here. Who was sent off before that and is not told of yet keeps the first place.
pub(super) fn leaves(
    runtime: u64,
    sector: u64,
    now: impl FnOnce() -> Option<Person>,
    is_gone: impl Fn(u64) -> bool,
) {
    if FROM.told(runtime, sector).is_some() {
        return;
    }
    let Some(now) = now().filter(|own| own.parent != 0) else { return };
    // Nobody has a body or walks, for a script, of whom nothing is told.
    count(if FROM.tell((runtime, sector, Person { state: 0, ..now }), is_gone) { &SENT } else { &FULL });
}

/// Every PC in the same step: from now on something is told of the person `runtime`, or a script has put them somewhere.
pub(super) fn stands(runtime: u64) {
    FROM.left(runtime);
    BEGAN.left(runtime);
}

/// The runtime ID of what counts as that the person `runtime` in the sector `sector` is in; None: they were not sent off.
pub(super) fn from(runtime: u64, sector: u64) -> Option<u64> {
    stood(runtime, sector).map(|own| own.parent)
}

/// Where the person `runtime` in the sector `sector` stood when they were sent off; None: they were not.
pub(super) fn stood(runtime: u64, sector: u64) -> Option<Person> {
    FROM.told(runtime, sector)
}

/// A script every PC runs hears of that place. `is_near`: its owner has said that it is near.
pub(super) fn is_heard(is_near: bool) {
    count(&STOOD);
    ROOM.fetch_add(u64::from(!is_near), Relaxed);
}

/// The same, as the live thing. `is_common`: a script every PC runs asks. None: it is not there any longer, either.
pub(super) fn held_by(runtime: u64, sector: u64, is_common: bool) -> Option<Address> {
    let holder = registry::find(from(runtime, sector)?).map(Address::of)?;
    ASKED.fetch_add(u64::from(is_common), Relaxed);
    Some(holder)
}

/// The runtime ID and the sector of everybody who was sent off and is not told of yet.
pub(super) fn all() -> impl Iterator<Item = (u64, u64)> {
    FROM.all().map(|(runtime, sector, _)| (runtime, sector))
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ps_sent_stood", STOOD.load(Relaxed));
    row.u64("sown_ps_begun", BEGUN.load(Relaxed)).hex_u64("sown_ps_begun_sum", BEGUN_SUM.load(Relaxed));
    row.u64("sown_ps_begun_old", BEGUN_OLD.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ps_stood_room", ROOM.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ps_sent", &SENT),
        ("sown_ps_sent_asked", &ASKED),
        ("sown_ps_put_said", &SAID),
        ("sown_ps_sent_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
