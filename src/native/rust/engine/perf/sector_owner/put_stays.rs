//! WHOM A SCRIPT HAS PUT SOMEWHERE SINCE A TURN WAS READ STAYS THERE. An owner reads its sector (`turns`) and some steps later the
//! others write down what it read: of each thing that has changed its place, too, and so of people. A script every PC runs may put
//! somebody somewhere, or send them off, in between. It does so on every PC in the same step. The record then set them back to where
//! they had been before that, on all PCs but the owner's, until the next turn told them anew. As long as somebody is near them scripts
//! go by what is told of people (`persons`); in the first steps after a sector gets its owner nothing is told yet, and each PC asks
//! its own person.
//! MEASURED (canopy414-0585, row 427): the sector got its owner in 855. Our own script put the figure that stands for player 1 into
//! his cockpit in 856, and 11.5 m from there in 862. In 874 a script heard on PC 2, not the owner's, the place of 856 once more, to
//! the last bit, and put it anew there alone. The owner's next word of the figure was older than that put and counted for nothing on
//! PC 2 (`sown_ps_old` one higher there). So at the opening in 2,756 the figure was held on one PC and not on the other, X4 took
//! it into the crowd there, gave it a script more, and the games parted in 2,758. That a turn read between 856 and 862 brought the old
//! place was INFERENCE, and it was wrong. MEASURED (canopy427-0587, with this for turns alone): the same came again. The sector got
//! its owner in 883, the puts were in 884 and 890, and in 899 the figure stood on PC 2 where the first had left it. The owner had told
//! no turn in that time, and there was nothing to put back here (`sown_ps_put_stays` 0 on both).
//! IT WAS A CLICK'S PIECE (`quick`): the few things a click is about, told by themselves, with all that is in them, people too.
//! MEASURED in both games: PC 2 took such pieces in that name the place of that very figure (`sown_qk_rest_first`), and of those done
//! between 860 and 920 only the last can have come in 899: it was read behind 860 and lay 10 steps or more, the others had come
//! by 897. That it was read between the two puts, in 884 to 889, is INFERENCE from these numbers.
//!
//! So a PC that writes down a record of a turn puts those back whom a script every PC runs has put somewhere or sent off in the last
//! `READ_IN` steps before the record was written, and since. On the owner's PC they stand there anyhow, so the next turn tells the
//! new place. A turn that closes a sector is left as it is: every PC takes that one in, the owner's too, and all have the same. Where
//! one of the others looks whether a turn has made the sector the same (`checks`), it puts them back behind that look.
//! A click's piece is read in one step (`quick::take_in`): whoever was put behind that step stays, and nobody else (`keeps`).
//! All are each PC's own. `sown_ps_put_case`: how often the case came, somebody who stood where a script had put them since the record
//! was read, or may have been; 0 at the end of a game says that it shows nothing about this. `sown_ps_put_stays`: how often a
//! record would have set them back, above 0 on a PC that is not the owner says that this stands; `sown_ps_put_quick`, those of them
//! by a click's piece. `sown_ps_put_moving`: those left out, for something moved them. `sown_ps_put_gone`: those a record put into
//! something else, or made move; and `sown_ps_put_over`, those there was no room for: the goal of both is 0.
//! Not covered: things that are no people. A script every PC runs that moves one of these between the reading and the record is undone
//! on the others until the next turn, as `turns` says. The piece of a ship that crosses (`pieces`) has people aboard, too, and is not
//! held against this.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, registry};

use super::attention::{parent_of, runtime_of};
use super::events::count;
use super::records::Numbers;
use super::who_moved::{self, Seen};
use super::{local, persons, pieces, turns, unseen};

/// A turn is read and on its way in fewer steps than this. Who was put before it was read stands where it says, on every PC.
const READ_IN: f64 = 400.0;
/// People put somewhere in so many steps in one sector, at most.
const ROOM: usize = 256;

/// The place and the three turned rows of somebody who stands, as X4 keeps them, bit by bit.
pub(super) type Pose = [u32; 16];

/// Somebody a script has put somewhere: the runtime IDs of them and of what they are in, and where they stand there.
type Put = (u64, u64, Pose);

/// Those of the record that is written now,
static ALL: [Cell<Put>; ROOM] = [const { Cell::new((0, 0, [0; 16])) }; ROOM];
/// and how many.
static MANY: AtomicUsize = AtomicUsize::new(0);

/// See the top of the file.
static STAYS: AtomicU64 = AtomicU64::new(0);
/// See `STAYS`.
static GONE: AtomicU64 = AtomicU64::new(0);
/// See `STAYS`.
static OVER: AtomicU64 = AtomicU64::new(0);
/// See `STAYS`.
static CASES: AtomicU64 = AtomicU64::new(0);
/// See `STAYS`.
static QUICK: AtomicU64 = AtomicU64::new(0);
/// See `STAYS`.
static MOVING: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    MANY.store(0, Relaxed);
    [&STAYS, &GONE, &OVER, &CASES, &QUICK, &MOVING].iter().for_each(|own| own.store(0, Relaxed));
}

/// Somebody put somewhere in the step `put` may have been read before that for a record `written` after that step.
pub(super) fn may_be_older(written: u64, put: f64) -> bool {
    put + READ_IN > written as f64
}

/// The two stand otherwise. The fourth number of each row is no part of it.
pub(super) fn are_apart(one: &Pose, other: &Pose) -> bool {
    one.iter().zip(other).enumerate().any(|(i, (one, other))| i % 4 != 3 && one != other)
}

/// Somebody put somewhere in the step `put` was put there behind all that a piece has which was read after the step `read`.
pub(super) fn is_newer(read: u64, put: f64) -> bool {
    put > read as f64
}

/// This PC is about to write down a record of a turn, with these numbers.
pub(super) fn begins(numbers: &Numbers) {
    MANY.store(0, Relaxed);
    if turns::shuts(numbers[pieces::MORE]) {
        return who_moved::look(Seen::Record);
    }
    let written = numbers[pieces::WRITTEN_AT];
    notes(numbers[pieces::KEY], |put| may_be_older(written, put));
}

/// Those in the sector `sector` a script has put somewhere in a step that `counts`, or sent off then, and how they stand now.
fn notes(sector: u64, counts: impl Fn(f64) -> bool) {
    who_moved::look(Seen::Record);
    let all = persons::put_lately().chain(unseen::sent_lately());
    for runtime in all.filter(|own| counts(own.1)).map(|own| own.0) {
        let Some(person) = registry::find(runtime).map(Address::of) else { continue };
        if local::sector_key(person.value()) != sector {
            continue;
        }
        let Some(at) = persons::still(person) else {
            count(&MOVING);
            continue;
        };
        count(&CASES);
        let many = MANY.load(Relaxed);
        match ALL.get(many) {
            Some(place) => {
                place.set((runtime, holder(person), at.load_plain::<Pose>()));
                MANY.store(many + 1, Relaxed);
            }
            None => count(&OVER),
        }
    }
}

/// `run` takes a click's piece about the sector `sector` in, which was read after the step `read`: whom a script has put somewhere
/// behind that step stays there.
pub(super) fn keeps<R>(sector: u64, read: u64, run: impl FnOnce() -> R) -> R {
    MANY.store(0, Relaxed);
    notes(sector, |put| is_newer(read, put));
    let done = run();
    let before = STAYS.load(Relaxed);
    ends();
    QUICK.fetch_add(STAYS.load(Relaxed) - before, Relaxed);
    done
}

/// The runtime ID of what the live `person` is in; 0: nothing.
fn holder(person: Address) -> u64 {
    parent_of(person).map_or(0, runtime_of)
}

/// It has written the record down.
pub(super) fn ends() {
    let many = MANY.swap(0, Relaxed);
    for (runtime, parent, pose) in ALL.iter().take(many).map(Cell::get) {
        let Some(person) = registry::find(runtime).map(Address::of) else { continue };
        let Some(at) = persons::still(person).filter(|_| holder(person) == parent) else {
            count(&GONE);
            continue;
        };
        if are_apart(&pose, &at.load_plain::<Pose>()) {
            at.store_plain::<Pose>(pose);
            count(&STAYS);
        }
    }
    who_moved::look(Seen::Written);
}

/// Its part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ps_put_stays", STAYS.load(Relaxed));
    row.u64("sown_ps_put_gone", GONE.load(Relaxed));
    row.u64("sown_ps_put_over", OVER.load(Relaxed));
    row.u64("sown_ps_put_case", CASES.load(Relaxed));
    row.u64("sown_ps_put_quick", QUICK.load(Relaxed));
    row.u64("sown_ps_put_moving", MOVING.load(Relaxed));
}
