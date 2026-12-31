//! OTHERS' SHIPS: that one has landed or started, and which dock it was promised, is told soon, and not with its sector's turn.
//! In a sector one PC works out for all, the scripts of every PC take of a ship and of a dock what was told (`landed`,
//! `promised`). A player's own ship is told in the step it lands. Everybody else's waited for the sector's next turn. MEASURED
//! (docks10-meet, 0510, PC 1): 51 landings and starts and 56 promises in 2,700 steps, most of them 640 to 1,280 steps late and
//! 2,202 at most. Where a player looks on, a guide may walk out for a ship that has stood there for a minute.
//!
//! So the owner looks at the ships of its sectors with a player, at each in `ROUND` steps, and tells what is otherwise in the
//! records the players' ships have for it (`records::LANDED`, `PROMISED`), one a step, in what room a step's message has left
//! behind all others. Where there is none they wait, and the turn tells it as before. What hangs on something the others hear
//! of only by what stands in the line goes there, too, and is not told again while it stands there: a line can be longer than
//! the time after which a record counts as lost, and then one ship was told once more for each 64 steps (share-audit,
//! READING).
//! SHIPS OF SECTORS NOBODY IS IN are told so, too, behind those: each is looked at once in `FAR_ROUND` steps. Nobody sees
//! them, but the scripts of every PC ask their docks. MEASURED (near12-long, 0512, 29,000 steps): an owner has 72 to 78
//! sectors, and the line was full in two of three steps, so one round of turns took 1,835 steps for the one and 2,213 for the
//! other PC. 2,065 and 2,047 landings and starts were known about 1,000 steps late on average, and one ship, which had another
//! dock whenever its sector had a turn, 6,369. With the promises that is one record in 7 steps, and there is room for one in
//! each.
//!
//! `sown_nb_landed` and `sown_nb_promised` count the records about ships in a sector with a player, `_max` is the most steps
//! from the look that found it to the step every PC does it in (up to `ROUND` more since it was so): the same on every PC.
//! `sown_nb_far_landed` and the others so named: of sectors nobody is in (up to `FAR_ROUND` more). Each PC's own:
//! `sown_nb_over`, those that found no place in the list, goal 0; `sown_nb_far_over`, the same of far ones, which are found
//! again at the next look; `sown_nb_still`, how often a record that stood in the line for long, a player's ship's too, was
//! not told again; and `sown_nb_us`, what the looks took in all.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, os, registry};

use super::delays::Delays;
use super::events::count;
use super::promised::Watched;
use super::records::{self, Numbers};
use super::{Decides, decides, landed, leave, pieces, promised, told};
use crate::determinism::attention::view_points;

/// Each of these ships is looked at once in so many steps,
const ROUND: usize = 16;
/// which are so many places of the table of all told ships in one step.
const EACH: usize = told::SHIPS / ROUND;
/// one in a sector nobody is in once in so many,
const FAR_ROUND: usize = 128;
/// which are so many places.
const FAR_EACH: usize = told::SHIPS / FAR_ROUND;
/// Ships of which one thing waits to be told, at most.
pub(super) const PLACES: usize = 1 << 6;

/// The ships of which one thing is otherwise than told.
pub(super) struct Kept([Cell<Watched>; PLACES]);

/// Which dock they stand on, those near a player and then the far ones,
static STAND: [Kept; 2] = [const { Kept::new() }; 2];
/// and which one they were promised.
static HAVE: [Kept; 2] = [const { Kept::new() }; 2];
/// How many of them are to be told.
static DUE: AtomicUsize = AtomicUsize::new(0);

/// Every PC: from the look to the step of the record; the key of the ship that waited longest. Near and far, as `STAND`.
static LANDED: [Delays<u64>; 2] = [const { Delays::new(0) }; 2];
/// The same of the docks they were promised.
static PROMISED: [Delays<u64>; 2] = [const { Delays::new(0) }; 2];
/// Ships without a place, near and far.
static OVER: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Records that were not told again, for the line had them still.
static STILL: AtomicU64 = AtomicU64::new(0);
/// Microseconds.
static US: AtomicU64 = AtomicU64::new(0);

impl Kept {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Watched::NONE) }; PLACES])
    }

    /// None any longer.
    pub(super) fn forget(&self) {
        self.0.iter().for_each(|own| own.set(Watched::NONE));
    }

    /// After step `tick`: `both` says of a ship what is so here and what is told, None: it is not to be told; `line` may put
    /// one that waits into the line. Those that are as told are none of these any longer.
    pub(super) fn again(
        &self,
        tick: u64,
        both: impl Fn(u64) -> Option<[u64; 2]>,
        line: impl Fn(Watched, u64) -> Watched,
    ) {
        for place in self.0.iter().filter(|own| own.get().runtime != 0) {
            let own = place.get();
            let next = both(own.runtime).map_or(Watched::NONE, |[here, told]| own.after(tick, here, told));
            place.set(if next.since == 0 { Watched::NONE } else { line(next, tick) });
        }
    }

    /// After step `tick`, before `again`: records of `kind` that stand in the line still are not lost.
    fn renew(&self, tick: u64, kind: u8) {
        let taken = self.0.iter().filter(|own| own.get().runtime != 0);
        taken.for_each(|place| place.set(in_wait(place.get(), tick, kind)));
    }

    /// After step `tick` the ship `runtime` is otherwise than told: `here`, and not `told`. False: there is no place for it.
    pub(super) fn add(
        &self,
        tick: u64,
        runtime: u64,
        [here, told]: [u64; 2],
        line: impl Fn(Watched, u64) -> Watched,
    ) -> bool {
        if self.0.iter().any(|own| own.get().runtime == runtime) {
            return true;
        }
        let Some(place) = self.0.iter().find(|own| own.get().runtime == 0) else {
            return false;
        };
        place.set(line(Watched { runtime, ..Watched::NONE }.after(tick, here, told), tick));
        true
    }

    /// Those that are to be told, with their places.
    pub(super) fn waiting(&self) -> impl Iterator<Item = (usize, Watched)> + '_ {
        self.0.iter().map(Cell::get).enumerate().filter(|(_, own)| own.waits())
    }

    /// The message of step `tick` has the one with the place `at`.
    pub(super) fn went(&self, at: usize, tick: u64) {
        self.0[at].set(Watched { said: tick, ..self.0[at].get() });
    }
}

/// Another session begins.
pub(super) fn forget() {
    STAND.iter().chain(&HAVE).for_each(Kept::forget);
    DUE.store(0, Relaxed);
}

/// `own` after step `tick`, whose record of `kind` is not lost while the line has it still.
pub(super) fn in_wait(own: Watched, tick: u64, kind: u8) -> Watched {
    let has_it = || leave::key_told(own.runtime).is_some_and(|key| records::waits_here(kind, key));
    let renewed = own.renewed(tick, has_it);
    STILL.fetch_add((renewed != own).into(), Relaxed);
    renewed
}

/// `both`, of a ship that is no player's: those are told by themselves.
fn of_others(both: fn(u64) -> Option<[u64; 2]>) -> impl Fn(u64) -> Option<[u64; 2]> {
    move |runtime| {
        let is_theirs = || registry::find(runtime).map(Address::of).is_none_or(promised::is_theirs);
        both(runtime).filter(|[here, told]| here == told || !is_theirs())
    }
}

/// Every PC in the same step: where the records of `kind` about ships in the `sector` are counted.
pub(super) fn delays(kind: u8, sector: u64) -> &'static Delays<u64> {
    let all = if kind == records::LANDED { &LANDED } else { &PROMISED };
    &all[usize::from(!view_points::is_player_sector_key(sector))]
}

/// The owner, after step `tick` and before the message for its next input: what is otherwise than told of the ships in its
/// sectors.
pub(super) fn look(tick: u64) {
    if !super::is_shared() || !told::is_on() {
        return DUE.store(0, Relaxed);
    }
    let from = os::performance_counter();
    let (stand, have) = (of_others(landed::stands), of_others(promised::has));
    let mut due = 0;
    for (far, each) in [EACH, FAR_EACH].into_iter().enumerate() {
        let (stands_on, was_promised) = (&STAND[far], &HAVE[far]);
        stands_on.renew(tick, records::LANDED);
        was_promised.renew(tick, records::PROMISED);
        stands_on.again(tick, &stand, landed::in_line);
        was_promised.again(tick, &have, promised::in_line);
        let is_one = |sector| {
            view_points::is_player_sector_key(sector) == (far == 0) && decides(sector) == Decides::Here
        };
        for runtime in told::some_in((tick as usize).wrapping_mul(each), each, is_one) {
            let is_other = |both: &[u64; 2]| both[0] != both[1];
            let stands = stand(runtime).filter(is_other);
            let has = have(runtime).filter(is_other);
            let is_kept = stands.is_none_or(|both| stands_on.add(tick, runtime, both, landed::in_line));
            let is_kept =
                has.is_none_or(|both| was_promised.add(tick, runtime, both, promised::in_line)) && is_kept;
            OVER[far].fetch_add((!is_kept).into(), Relaxed);
        }
        due += stands_on.waiting().count() + was_promised.waiting().count();
    }
    DUE.store(due, Relaxed);
    US.fetch_add(pieces::us_since(from), Relaxed);
}

/// The next record a message with room left may say, the one that waits longest, and a far one behind all that are near: its
/// kind, and its ship's place for `went`.
pub(super) fn due() -> Option<(u8, Numbers, usize)> {
    if DUE.load(Relaxed) == 0 {
        return None;
    }
    let numbers = |own: &Watched, kind| {
        if kind == records::LANDED { landed::numbers_of(own) } else { promised::numbers_of(own) }
    };
    (0..2).find_map(|far| {
        let stand = STAND[far].waiting().map(|(at, own)| (own, records::LANDED, at));
        let all = stand.chain(HAVE[far].waiting().map(|(at, own)| (own, records::PROMISED, at)));
        let place = |at: usize| far * PLACES + at;
        let named =
            all.filter_map(|(own, kind, at)| Some((own.since, (kind, numbers(&own, kind)?, place(at)))));
        named.min_by_key(|(since, _)| *since).map(|(_, next)| next)
    })
}

/// The message of step `tick` says that of the ship with the place `at`.
pub(super) fn went(kind: u8, at: usize, tick: u64) {
    let all = if kind == records::LANDED { &STAND } else { &HAVE };
    all[at / PLACES].went(at % PLACES, tick);
    DUE.fetch_sub(1, Relaxed);
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    let mut both = |own: &Delays<u64>, [all, longest]: [&'static str; 2]| {
        let ([many, _, _, most], _) = own.all();
        row.u64(all, many);
        row.u64(longest, most);
    };
    both(&LANDED[0], ["sown_nb_landed", "sown_nb_landed_max"]);
    both(&PROMISED[0], ["sown_nb_promised", "sown_nb_promised_max"]);
    both(&LANDED[1], ["sown_nb_far_landed", "sown_nb_far_landed_max"]);
    both(&PROMISED[1], ["sown_nb_far_promised", "sown_nb_far_promised_max"]);
    row.u64("sown_nb_over", OVER[0].load(Relaxed));
    row.u64("sown_nb_far_over", OVER[1].load(Relaxed));
    row.u64("sown_nb_still", STILL.load(Relaxed));
    row.u64("sown_nb_us", US.load(Relaxed));
}
