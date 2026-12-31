//! What a due event changes beside its own target, by kind of event (`X4MP_EVENT_TOUCH=1`; unset or 0: off). Each PC's
//! own counters: X4 does the same with them and without.
//!
//! The question: can a step's events be sorted by their target, and each target be served by one thread? So this looks,
//! before X4 delivers a due event and after, at what all targets share (`Mark`), and listens to X4's doors in between.
//! What an event sets off inside its own delivery belongs to it.
//!
//! Not seen: a script value made and let go again inside the delivery, a wake of a script that is to wake already, and a
//! write into another object that is none of these. So "with none of them" is at most, never at least.
use core::array;
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::script_value_lists::proposed::global as ends;
use x4::data::{ai_director, ai_script_context, image as x4_image};
use x4::facts::Global;
use x4::{Address, Cell, Row, gate, image, os, registry, tls};

use super::add;
use super::kinds::{self, KINDS, place};
use crate::determinism::creation::runtime_ids::map_read;
use crate::perf::{parent_door, pipe_events, switches};

/// The switch.
const SWITCH: &CStr = c"X4MP_EVENT_TOUCH";
/// The switch before it was read.
const UNREAD: u32 = u32::MAX;
/// The switch's value: 0 or 1.
static ON: AtomicU32 = AtomicU32::new(UNREAD);
/// Kinds the row names, those that took longest.
const NAMED: usize = 16;

/// What a delivery did, in the row's order. Those before `Script` reach beyond its target.
#[derive(Clone, Copy)]
enum Mark {
    /// The list of the ships' scripts that are to wake is longer.
    Wakes,
    /// An event was posted at another object.
    Posts,
    /// Events were taken back at another object, or it left the schedule.
    Cancels,
    /// An object got a number.
    Made,
    /// An object's number is free again.
    Gone,
    /// An object hangs on another one, or on none.
    Hung,
    /// A mission's script ran.
    Mission,
    /// A list of script values ends otherwise.
    Values,
    /// Another object got an event at once.
    Inner,
    /// The script of a ship or a station ran.
    Script,
    /// Events were posted or taken back at the target itself: its own queue, and the one of the world by time.
    Own,
    /// Dice were thrown; an event has dice of its own (determinism/random/event_rng).
    Dice,
}

impl Mark {
    /// Its bit.
    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// How many there are.
const MARKS: usize = Mark::Dice as usize + 1;
/// Those that reach beyond the target.
const BEYOND: u32 = Mark::Script.bit() - 1;
/// A kind's numbers before the marks': deliveries, those with nothing beyond the target, those that only woke scripts;
/// then the clock ticks of each of the three.
const FIRST: usize = 6;

/// One kind of event.
struct Kind {
    /// The event's virtual table, 0 free.
    table: AtomicU64,
    /// Its numbers: `FIRST`, then a delivery count for each `Mark`.
    sums: [AtomicU64; FIRST + MARKS],
}

/// A place nothing has come to yet.
const FREE: Kind = Kind { table: AtomicU64::new(0), sums: [const { AtomicU64::new(0) }; FIRST + MARKS] };
/// The kinds; the last place takes what finds none.
static TABLE: [Kind; KINDS] = [const { FREE }; KINDS];
/// Steps counted.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// The lists of script values.
const LISTS: usize = 15;
/// Where X4 has the last value of each.
static ENDS: [&Global; LISTS] = [
    &ends::TEXT_LAST,
    &ends::LIST_LAST,
    &ends::GROUP_LAST,
    &ends::TABLE_LAST,
    &ends::V59_LAST,
    &ends::ROOM_LAST,
    &ends::V5B_LAST,
    &ends::CUE_LAST,
    &ends::V5E_LAST,
    &ends::PLAN_LAST,
    &ends::LOADOUT_LAST,
    &ends::V61_LAST,
    &ends::POSITION_LAST,
    &ends::ROTATION_LAST,
    &ai_script_context::global::LIST_TAIL,
];
/// The same in the running build; 0: it has no known place there, and is not looked at.
static AT: [AtomicUsize; LISTS] = [const { AtomicUsize::new(0) }; LISTS];

/// What all targets share, as it stands.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    /// Bytes of the list of scripts that are to wake.
    wakes: usize,
    /// Numbers given to objects so far,
    made: u64,
    /// and those in use.
    live: u32,
    /// The dice.
    dice: u64,
    /// The last value of each list.
    values: [usize; LISTS],
}

/// Nothing looked at.
const NOTHING: Look = Look { wakes: 0, made: 0, live: 0, dice: 0, values: [0; LISTS] };

/// The due event X4 delivers next; 0: none.
static DUE: AtomicUsize = AtomicUsize::new(0);
/// Whom the due event that X4 delivers now goes to; 0: it delivers none.
static TARGET: AtomicUsize = AtomicUsize::new(0);
/// Deliveries inside it that are not over.
static INNER: AtomicU32 = AtomicU32::new(0);
/// What it did so far, as the doors heard it: `Mark`'s bits.
static HEARD: AtomicU32 = AtomicU32::new(0);
/// Its kind's place, what stood before it, and the clock when it began.
static BEGAN: Cell<(usize, Look, u64)> = Cell::new((0, NOTHING, 0));

/// Whether due events are looked at.
#[inline(always)]
pub(super) fn is_on() -> bool {
    ON.load(Relaxed) == 1
}

/// The switch, read once.
fn wanted() -> bool {
    if ON.load(Relaxed) == UNREAD {
        let mut text = [0u8; 4];
        let used = switches::setting(SWITCH, &mut text) as usize;
        ON.store(u32::from(text.get(..used) == Some(b"1")), Relaxed);
    }
    is_on()
}

/// A step begins (frame thread): no event is under way.
pub(super) fn step_begin() {
    if !wanted() {
        return;
    }
    if STEPS.load(Relaxed) == 0 {
        for (at, end) in AT.iter().zip(ENDS) {
            at.store(if image::mapped(end.rva) { image::address(end.rva).value() } else { 0 }, Relaxed);
        }
        parent_door::ensure();
    }
    kinds::step_begin();
    [&DUE, &TARGET].into_iter().for_each(|own| own.store(0, Relaxed));
    INNER.store(0, Relaxed);
    add(&STEPS, 1);
}

/// What all targets share, now (frame thread).
fn look() -> Look {
    let dice = tls::random_word_address();
    let (made, live) = registry::map().map_or((0, 0), |map| {
        let counts = map_read::counts(map);
        (counts.inserts, counts.live)
    });
    Look {
        wakes: wakes(),
        made,
        live,
        dice: if dice.is_null() { 0 } else { dice.load_plain::<u64>() },
        values: array::from_fn(|list| match AT[list].load(Relaxed) {
            0 => 0,
            at => Address::new(at).load_plain::<usize>(),
        }),
    }
}

/// Bytes of the list of scripts that are to wake: the one of two that X4 adds to now.
fn wakes() -> usize {
    /// A list's three addresses: its begin, its end and that of its room.
    const LIST: usize = 3 * size_of::<usize>();
    let director = image::load_global(&ai_director::global::INSTANCE);
    if director.is_null() {
        return 0;
    }
    let which = director.offset(ai_director::WAKE_VECTOR_INDEX).load_plain::<u32>() as usize & 1;
    let [begin, end] = director.offset(ai_director::WAKE_VECTORS + which * LIST).load_plain::<[usize; 2]>();
    end.wrapping_sub(begin)
}

/// What differs, as `Mark`'s bits.
fn changes(before: &Look, after: &Look) -> u32 {
    let made = after.made.wrapping_sub(before.made);
    let gone = u64::from(before.live).wrapping_add(made) != u64::from(after.live);
    [
        (Mark::Wakes, before.wakes != after.wakes),
        (Mark::Made, made != 0),
        (Mark::Gone, gone),
        (Mark::Values, before.values != after.values),
        (Mark::Dice, before.dice != after.dice),
    ]
    .iter()
    .filter(|(_, is_so)| *is_so)
    .fold(0, |marks, (mark, _)| marks | mark.bit())
}

/// X4 delivers the due `event` next (frame thread).
#[inline(always)]
pub(super) fn comes(event: Address) {
    if is_on() {
        DUE.store(event.value(), Relaxed);
    }
}

/// X4 delivers `event` to `target` from now on.
pub(crate) fn begins(event: usize, target: usize) {
    if !is_on() || !gate::on_frame_thread() {
        return;
    }
    let own = TARGET.load(Relaxed);
    if own != 0 {
        INNER.store(INNER.load(Relaxed) + 1, Relaxed);
        if target != own {
            hears(Mark::Inner);
        }
        return;
    }
    if event == 0 || target == 0 || DUE.swap(0, Relaxed) != event {
        return; // no due event: a script's, or the picture's
    }
    let table = Address::new(event).load_plain::<u64>();
    let kind = place(KINDS, table, |i| TABLE[i].table.load(Relaxed));
    TABLE[kind].table.store(table, Relaxed);
    HEARD.store(0, Relaxed);
    TARGET.store(target, Relaxed);
    BEGAN.set((kind, look(), os::timestamp_counter()));
}

/// That delivery is over, also when X4 threw in it.
pub(crate) fn over() {
    if TARGET.load(Relaxed) == 0 || !gate::on_frame_thread() {
        return;
    }
    let inner = INNER.load(Relaxed);
    if inner != 0 {
        return INNER.store(inner - 1, Relaxed);
    }
    let now = os::timestamp_counter();
    let (kind, before, began) = BEGAN.get();
    TARGET.store(0, Relaxed);
    let marks = HEARD.load(Relaxed) | changes(&before, &look());
    count(&TABLE[kind].sums, marks, now.wrapping_sub(began));
}

/// A delivery with `marks` took `ticks`.
fn count(sums: &[AtomicU64; FIRST + MARKS], marks: u32, ticks: u64) {
    let (first, by_mark) = sums.split_at(FIRST);
    let beyond = marks & BEYOND;
    let is_of = [true, beyond == 0, beyond == Mark::Wakes.bit()];
    for (own, _) in is_of.iter().enumerate().filter(|(_, is_so)| **is_so) {
        add(&first[own], 1);
        add(&first[own + is_of.len()], ticks);
    }
    for (mark, number) in by_mark.iter().enumerate() {
        add(number, u64::from(marks >> mark & 1));
    }
}

/// The due event under way did this.
fn hears(mark: Mark) {
    HEARD.store(HEARD.load(Relaxed) | mark.bit(), Relaxed);
}

/// A due event is under way, and this is its thread.
#[inline(always)]
fn is_under_way() -> bool {
    TARGET.load(Relaxed) != 0 && gate::on_frame_thread()
}

/// X4 posts an event at `source`.
#[inline(always)]
pub(crate) fn posts(source: usize) {
    if is_under_way() {
        hears(if source == TARGET.load(Relaxed) { Mark::Own } else { Mark::Posts });
    }
}

/// X4 takes events back at `source`, or `source` leaves the schedule.
#[inline(always)]
pub(crate) fn cancels(source: usize) {
    if is_under_way() {
        hears(if source == TARGET.load(Relaxed) { Mark::Own } else { Mark::Cancels });
    }
}

/// X4 hangs an object on another one, or takes it off.
#[inline(always)]
pub(crate) fn hangs() {
    if is_under_way() {
        hears(Mark::Hung);
    }
}

/// A script begins: `context` is that of a ship or a station, 0 for a mission's.
#[inline(always)]
pub(crate) fn script_begins(context: usize) {
    if is_under_way() {
        hears(if context == 0 { Mark::Mission } else { Mark::Script });
    }
}

/// The row's part: the steps, which doors listen (1: objects hung, 2: events posted and taken back) and how many lists of
/// values are looked at, then the kinds that took longest as `address:` and `write_sums`, then all others together.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !is_on() {
        return;
    }
    let per_ms = kinds::ticks_per_ms();
    let doors = u32::from(!parent_door::refused()) | u32::from(pipe_events::owns()) << 1;
    let lists = AT.iter().filter(|at| at.load(Relaxed) != 0).count();
    row.u64("et_steps", STEPS.load(Relaxed)).uint("et_doors", doors).u64("et_lists", lists as u64);
    let number = |kind: usize, own: usize| TABLE[kind].sums[own].load(Relaxed);
    let took = |kind: usize| number(kind, FIRST / 2);
    let mut order: [usize; KINDS] = array::from_fn(|kind| kind);
    order.sort_unstable_by_key(|&kind| core::cmp::Reverse(took(kind)));
    let mut rest = [0u64; FIRST + MARKS];
    for (rank, &kind) in order.iter().enumerate().filter(|(_, kind)| number(**kind, 0) != 0) {
        if rank >= NAMED {
            rest.iter_mut().enumerate().for_each(|(own, sum)| *sum += number(kind, own));
            continue;
        }
        let table = TABLE[kind].table.load(Relaxed);
        row.append_text(if rank == 0 { " et_kinds=" } else { "," });
        row.append_hex_digits(image::rva900_in(table, x4_image::rva::END).unwrap_or(0), 1);
        write_sums(row, &array::from_fn(|own| number(kind, own)), per_ms);
    }
    row.append_text(" et_rest=0");
    write_sums(row, &rest, per_ms);
}

/// `:` and each number: deliveries, with nothing beyond the target, with wakes alone, the microseconds of the three, and
/// the deliveries with each `Mark`.
fn write_sums(row: &mut Row<'_>, sums: &[u64; FIRST + MARKS], per_ms: u64) {
    for (own, &sum) in sums.iter().enumerate() {
        let is_time = (FIRST / 2..FIRST).contains(&own);
        row.append_text(":").append_u64(if is_time { sum.saturating_mul(1000) / per_ms } else { sum });
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// The marks of `after` against a world with 10 objects, 7 numbers given and lists that end somewhere.
    fn against(after: impl FnOnce(&mut Look)) -> u32 {
        let before = Look { wakes: 16, made: 7, live: 10, dice: 5, values: [64; LISTS] };
        let mut now = before;
        after(&mut now);
        changes(&before, &now)
    }

    /// Each thing all targets share is seen, and nothing when nothing changed.
    #[test]
    fn what_all_share_is_seen() {
        assert_eq!(against(|_| {}), 0);
        assert_eq!(against(|now| now.wakes = 24), Mark::Wakes.bit());
        assert_eq!(against(|now| now.dice = 6), Mark::Dice.bit());
        assert_eq!(against(|now| now.values[LISTS - 1] = 72), Mark::Values.bit());
        assert_eq!(against(|now| (now.made, now.live) = (9, 12)), Mark::Made.bit());
        assert_eq!(against(|now| now.live = 9), Mark::Gone.bit());
        // One came and one went: as many as before.
        assert_eq!(against(|now| now.made = 8), Mark::Made.bit() | Mark::Gone.bit());
    }

    /// A delivery is counted once in all, in "nothing beyond" or "wakes alone" when it is so, and under each mark.
    #[test]
    fn deliveries_are_sorted() {
        let sums = [const { AtomicU64::new(0) }; FIRST + MARKS];
        // Its own queue, its own dice and a ship's script stay with the target.
        count(&sums, Mark::Own.bit() | Mark::Dice.bit() | Mark::Script.bit(), 5);
        count(&sums, Mark::Wakes.bit() | Mark::Dice.bit(), 30);
        count(&sums, Mark::Wakes.bit() | Mark::Posts.bit(), 200);
        count(&sums, 0, 1000);
        let numbers = sums.each_ref().map(|number| number.load(Relaxed));
        assert_eq!(numbers[..FIRST], [4, 2, 1, 1235, 1005, 30]);
        assert_eq!(numbers[FIRST..], [2, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2]);
    }

    /// Off, nothing is taken for an event under way.
    #[test]
    fn off_nothing_is_heard() {
        comes(Address::new(64));
        begins(64, 128);
        posts(1);
        hangs();
        over();
        assert_eq!((TARGET.load(Relaxed), DUE.load(Relaxed), HEARD.load(Relaxed)), (0, 0, 0));
    }

    /// The row: times in microseconds, everything else as counted.
    #[test]
    fn the_row_has_microseconds() {
        let mut out = [0u8; 256];
        let mut sums = [0u64; FIRST + MARKS];
        (sums[0], sums[FIRST / 2], sums[FIRST]) = (4, 6_000, 2);
        write_sums(&mut Row::begin(&mut out), &sums, 3_000_000);
        assert!(out.starts_with(b":4:0:0:2:0:0:2:0"), "{:?}", std::string::String::from_utf8_lossy(&out));
    }
}
