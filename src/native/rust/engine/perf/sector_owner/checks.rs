//! Is a sector the same on every PC after its turn? Looked at in the turn's own step, before anything else is done there: the
//! others' ships fly on along their last way (`told`), so no later step shows it.
//! The last turn before a hand-over is looked at otherwise, in portions: `proofs`.
//! The owner tells some numbers with the turn, made of the sums of what it read. In the turn's step one of the others makes
//! them of what it has once the turn is written, and answers with the sums of those objects whose number is another. The
//! owner reads its own sector anew in that step, too, and compares: that also shows whether the sector stood still from its
//! reading on. What it did meanwhile the others lack, and after the last turn before a hand-over the next steps differ.
//! What the two have otherwise is told again with the next turn. The log's row SECTOR_OWNER_CHECK says how many objects in
//! what, with the first names; `moved`: how many of them the owner has otherwise than it told.
//! Both read the whole sector in one step, about 7 microseconds an object: a game that measures speed goes without. Only the
//! last turn before a hand-over is always checked, for the sector goes when it is the same (`turns`).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, os};

use super::pieces::{self, us_since};
use super::plan::NAMED_MAX;
use super::proofs::{self, Look};
use super::records::{self, Numbers};
use super::travel;
use super::turns::{self, Doors, asked_slot};
use super::values::Reader;
use crate::determinism::attention::view_points;

/// Each so-manieth turn of this PC is checked. Unset: 1; 0: none.
const SWITCH: &CStr = c"X4MP_SECTOR_CHECK_EACH";
/// So many numbers go with a turn: as many as C makes (session/own_snap/turn.h),
pub(super) const PARTS: usize = 32;
/// So many steps the owner waits for an answer at most, some ten seconds: it only holds its own work back.
const PATIENCE: u64 = 300;
/// in so many bytes, the last ones say how many objects the sector has. All 0: this turn is not checked.
pub(super) const TOLD: usize = (PARTS + 1) * size_of::<u64>();

/// See `SWITCH`.
static EACH: AtomicU64 = AtomicU64::new(0);
/// The turn of each sector of the plan whose answer this PC, the owner, waits for (`name_of`); 0: none. Until it is here the
/// owner tells nothing else of the sector.
static WAITS: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The step it was told after, or done.
static SINCE: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];

/// Turns this PC told.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// Those of them that were checked,
static CHECKS: AtomicU64 = AtomicU64::new(0);
/// and those that left the sector the same on both PCs.
static SAME: AtomicU64 = AtomicU64::new(0);
/// Objects the two had otherwise, of all the others.
static APART: AtomicU64 = AtomicU64::new(0);
/// Checks of its own turns that say nothing: no answer, one of a PC that could not look, or one about a turn before the last.
static FAILED: AtomicU64 = AtomicU64::new(0);
/// The most microseconds one took, on either PC. It is not in `sown_tu_done_max`.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    EACH.store(turns::number(SWITCH).unwrap_or(1), Relaxed);
    TURNS.store(0, Relaxed);
    proofs::forget();
    wait_for_none();
}

/// Who was asked may have gone.
pub(super) fn wait_for_none() {
    WAITS.iter().for_each(|waits| waits.store(0, Relaxed));
}

/// The sector at `place` has another turn, is read anew, or is not this PC's any longer: an answer is about what was.
pub(super) fn begin(place: usize) {
    WAITS[place].store(0, Relaxed);
}

/// The last turn of the sector at `place` is taken in, in this step: only now can one of the others answer. On a slow line a
/// large piece is on its way for longer than `PATIENCE`.
pub(super) fn is_here(place: usize) {
    SINCE[place].store(gate::tick(), Relaxed);
}

/// The owner waits for an answer about the last turn of the sector at `place`.
pub(super) fn waits(place: usize) -> bool {
    let is_waiting = WAITS[place].load(Relaxed) != 0;
    let is_over = is_waiting && gate::tick().saturating_sub(SINCE[place].load(Relaxed)) > PATIENCE;
    if is_over {
        failed(place);
    }
    is_waiting && !is_over
}

/// The owner waits for an answer about the turn `name` of the sector at `place`.
pub(super) fn waits_for(place: usize, name: u64) -> bool {
    WAITS[place].load(Relaxed) == name && waits(place)
}

/// Whether the turn after so many is one of `each` that are checked, the first one with them; 0: none is.
pub(super) const fn is_due(turns: u64, each: u64) -> bool {
    each != 0 && turns.is_multiple_of(each)
}

/// One number for what a turn `told`; 0: it is not checked.
pub(super) fn name_of(told: &[u8]) -> u64 {
    if told.iter().all(|&byte| byte == 0) { 0 } else { pieces::digest(told).max(1) }
}

/// The owner: the piece of the sector `key` at `place` is written, and `told` is room in it for the numbers. The others in the
/// slots `there`. `closes`: it is the sector's last turn. Nobody looks while all sectors go at once: such a turn does not make
/// them the same.
pub(super) fn tell(doors: &Doors, told: &mut [u8; TOLD], place: usize, key: u64, there: u32, closes: bool) {
    let mut parts = [0u64; PARTS + 1];
    if (is_due(TURNS.fetch_add(1, Relaxed), EACH.load(Relaxed)) || closes) && !travel::hurries() {
        (doors.parts)(key, parts.as_mut_ptr());
    }
    for (bytes, part) in told.chunks_exact_mut(size_of::<u64>()).zip(parts) {
        bytes.copy_from_slice(&part.to_le_bytes());
    }
    let name = name_of(told);
    let is_asked = name != 0 && asked_slot(view_points::local_slot_now(), name, there).is_some();
    WAITS[place].store(if is_asked { name } else { 0 }, Relaxed);
    SINCE[place].store(gate::tick(), Relaxed);
}

/// In the step of a turn of the `owner`'s, once it is written here: look at the sector `key`. When this PC is asked, the name
/// of the turn: the owner waits for an `answer`, also when nothing could be read. `is_last`: the sector is handed over
/// next, and every PC notes that two of them look at it from this step on (`proofs`).
pub(super) fn look(
    doors: &Doors,
    owner: u32,
    key: u64,
    told: &[u8],
    there: u32,
    is_last: bool,
) -> Option<u64> {
    let (name, slot) = (name_of(told), view_points::local_slot_now());
    // Who plays alone has nobody to ask.
    let asked = asked_slot(owner, name, there).filter(|_| name != 0)?;
    let is_asked = asked == slot;
    let mut parts = [0u64; PARTS + 1];
    let mut numbers = Reader(told);
    parts.iter_mut().for_each(|part| *part = numbers.long().unwrap_or(0));
    let objects = parts[PARTS] as u32;
    let is_quick = || super::PLAN.place_of(key).is_some_and(travel::is_awaited);
    let is_noted = is_last && proofs::add(Look { key, owner, asked, name, objects, is_quick: is_quick() });
    if is_noted || slot != owner && !is_asked {
        return None;
    }
    let from = os::performance_counter();
    let parts = if is_asked { parts.as_ptr() } else { core::ptr::null() };
    (doors.now)(key, gate::tick(), parts);
    MAX_US.fetch_max(us_since(from), Relaxed);
    is_asked.then_some(name)
}

/// The owner waits from this step on for an answer about the look `name` at its sector at `place`; 0: for none.
pub(super) fn expect(place: usize, name: u64) {
    WAITS[place].store(name, Relaxed);
    is_here(place);
}

/// The steps since the last turn of the sector at `place` was told, or is here.
pub(super) fn steps_since(place: usize) -> u64 {
    gate::tick().saturating_sub(SINCE[place].load(Relaxed))
}

/// The owner's look at the sector at `place` failed: it does not wait for an answer any longer.
pub(super) fn failed(place: usize) {
    begin(place);
    FAILED.fetch_add(1, Relaxed);
}

/// Tell the `owner` what `look` found in the sector `key` after its turn `name`.
pub(super) fn answer(doors: &Doors, owner: u32, key: u64, name: u64) {
    pieces::post_part(records::SUMS, gate::tick(), [key, name, owner.into()], |room| {
        usize::try_from((doors.answer)(room.as_mut_ptr(), room.len())).ok()
    });
}

/// A record of `slot` with sums is an answer: the turn it is about. 0: it is none.
pub(super) const fn answers(numbers: &Numbers) -> u64 {
    numbers[pieces::MORE]
}

/// Every PC: the answer of `slot` about the sector `key` at `place` is here. The owner compares: the sector's place, how many
/// objects the two have otherwise, and how many of them a turn more would mend.
pub(super) fn know(
    doors: &Doors,
    slot: u32,
    key: u64,
    place: Option<usize>,
    numbers: &Numbers,
) -> Option<(usize, [u64; 2])> {
    if numbers[pieces::PART] != u64::from(view_points::local_slot_now()) {
        return None;
    }
    let sums = pieces::fetch(slot, numbers);
    let waits = place.filter(|&place| WAITS[place].load(Relaxed) == answers(numbers));
    let apart = sums.zip(waits).and_then(|(sums, place)| {
        begin(place);
        u64::try_from((doors.check)(key, sums.as_ptr(), sums.len())).ok()
    });
    let Some(apart) = apart else {
        FAILED.fetch_add(1, Relaxed);
        return None;
    };
    let [apart, mends] = two_of(apart);
    CHECKS.fetch_add(1, Relaxed);
    SAME.fetch_add((apart == 0).into(), Relaxed);
    APART.fetch_add(apart, Relaxed);
    (doors.checked)(key, slot);
    waits.map(|place| (place, [apart, mends]))
}

/// The two counts C makes one number of (own_snap_turn_check): all, and those above it.
pub(super) const fn two_of(both: u64) -> [u64; 2] {
    [both & u32::MAX as u64, both >> u32::BITS]
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tu_checks", CHECKS.load(Relaxed));
    row.u64("sown_tu_same", SAME.load(Relaxed));
    row.u64("sown_tu_apart", APART.load(Relaxed));
    row.u64("sown_tu_unsure", FAILED.load(Relaxed));
    row.u64("sown_tu_check_max", MAX_US.load(Relaxed));
}
