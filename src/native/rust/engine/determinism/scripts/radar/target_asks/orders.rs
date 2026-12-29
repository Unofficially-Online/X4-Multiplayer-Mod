//! Who orders the published place of a ship or of the space it is in written: a witness, it changes nothing.
//!
//! The radar and `cansee` take a target's place from the copies X4 publishes, and X4 writes those only when somebody has
//! ordered it (`AddCacheSpecification`, 0x3d5180). An order without an interval (-1) lasts for two builds, one for each
//! copy, and acts on everything below the object. A second order of the same kind goes into the one that still runs: the
//! flags add up and it lasts two builds again. So one order more on one PC, or the same a step later, leaves one copy at
//! another place. `map_specs` stands at that function, refuses a map's own (kind 8) and hands the others on. Those for
//! ships, stations, zones, sectors and what is above them get a row here when they write a place or meet an order that
//! does; the others are only counted. The rows stay in memory; a desync writes those around its first unlike step to the
//! log.
//! History: docs/native/history/target_asks.md
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, float, gate, image, os};

use super::callers::{self, CALLERS};
use super::marks;
use super::rows::Rows;
use crate::determinism::creation::world_identity;

/// X4's class of ships, stations and suits.
const CONTAINER: u32 = 0x6f;
/// X4's class of zones, sectors, clusters, highways and the galaxy; no rooms and cockpits.
const SPACE: u32 = 0x76;
/// The object's list of orders: its entries, or where they are when there is room for more than `INLINE`.
const LIST: usize = component::CACHE_SPECIFICATIONS;
/// The list's: room for so many.
const ROOM: usize = 0x80;
/// The list's: so many are in it.
const FILLED: usize = 0x88;
/// So much room is in the list itself.
const INLINE: u64 = 4;
/// Bytes of an entry: its kind, then `FLAGS` and `INTERVAL`.
const ENTRY: usize = 0x20;
/// An entry's flags.
const FLAGS: usize = 0x4;
/// An entry's interval.
const INTERVAL: usize = 0x10;
/// An object has one order of a kind; more than this in a list are none of ours to read.
const MOST: u64 = 64;
/// What has moved since each copy was written, by copy.
const MARKS: [usize; 2] = [0x11c, 0x19c];
/// The flags that write a place.
const PLACE: u32 = 0x18;

/// Orders kept.
const ROWS: u64 = 8192;
/// A row's: the step.
const TICK: usize = 0;
/// The object's number, then its key.
const OBJECT: usize = 1;
/// The same of what it hangs on.
const PARENT: usize = 2;
/// The flags, and on top those of the order that ran.
const ASKED: usize = 3;
/// From the right a byte each: the kind, how many builds the running order had left, whose picture code asks (0: the
/// simulation), whether it is the frame thread.
const HOW: usize = 4;
/// `MARKS`, the second on top.
const MOVED: usize = 5;
/// What the order is about, as `OBJECT`: what is hung on it or taken off, else the object itself.
const THING: usize = 6;
/// The object's table, which names its class, and the thing's on top.
const TABLES: usize = 7;
/// How many orders the object counts in all that hangs below it, and the thing's on top.
const BELOW: usize = 8;
/// From here on X4's callers, two a number, the nearest first; none for an order that writes a place, whose flags say it:
/// 0x18 is the end of a leg of a flight (0xea9230), 0x19 a thing hung on another (`ConnectTo`, 0x3d6e50).
const WAY: usize = 9;
/// A row's numbers.
const WORDS: usize = WAY + CALLERS / 2;

/// The orders.
static KEPT: Rows<WORDS, { ROWS as usize }> = Rows::new();
/// How many of them have their keys (frame thread).
static NAMED: AtomicU64 = AtomicU64::new(0);

/// All orders for any object, also those without a row.
const ALL: usize = 0;
/// What all of this took, in nanoseconds.
const TOOK: usize = 1;
/// Rows of objects without a key.
const PRIVATE: usize = 2;
/// Rows about a thing without a key.
const KEYLESS: usize = 3;
/// Rows of a PC's own picture code.
const PICTURE: usize = 4;
/// Orders without a place that came when one with a place had one build left, and gave it a third.
const RENEWED: usize = 5;
/// Overwritten before they had a key.
const LOST: usize = 6;
/// The counts, each PC's own: markers, effects and the picture's things are not the same on two PCs.
static OWN: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

/// A new session.
pub(super) fn forget() {
    KEPT.forget();
    OWN.iter().chain([&NAMED]).for_each(|count| count.store(0, Relaxed));
}

/// X4 is about to take an order for `object` (any thread, `map_specs`); `scope`: whose picture code runs here.
pub(crate) fn ordered(object: Address, kind: u32, flags: u32, scope: fn() -> u32) {
    if object.is_null() || !gate::active() || gate::boot_phase() != 3 || gate::tick() == 0 {
        return;
    }
    let from = os::now_ns();
    OWN[ALL].fetch_add(1, Relaxed);
    let met = running(object.offset(LIST).load_plain::<Address>(), kind);
    if touches_a_place(flags, met.0) && is_followed(object) {
        KEPT.keep(read(object, kind, flags, met, scope));
    }
    OWN[TOOK].fetch_add(os::now_ns().saturating_sub(from), Relaxed);
}

/// Whether an order matters to a place: it writes one, or it goes into a running order that does and may make that one
/// last longer. Half of all orders are neither.
fn touches_a_place(asked: u32, was: u32) -> bool {
    (asked | was) & PLACE != 0
}

/// Whether the orders for `object` get a row. X4's `IsClass` says 'no' of a wreck, its table does not.
fn is_followed(object: Address) -> bool {
    let table = object.load_plain::<Address>();
    let slot = table.offset(component::slot::IS_REAL_CLASS.offset()).load_plain::<Address>();
    let is = slot.as_c_fn::<extern "C" fn(Address, u32) -> u8>();
    is.is_some_and(|is| is(object, CONTAINER) != 0 || is(object, SPACE) != 0)
}

/// The order as a row, with the objects' numbers for their keys; then the flags of the one it met and how many builds that
/// one had left.
fn read(object: Address, kind: u32, flags: u32, (was, left): (u32, u8), scope: fn() -> u32) -> [u64; WORDS] {
    let parent = object.offset(component::PARENT.offset).load_plain::<Address>();
    let [first, second] = MARKS.map(|at| object.offset(at).load_plain::<u32>());
    // Three walks up the stack cost more than all the rest, so only an order without a place is asked who gives it, what
    // it is about and whose picture code runs: about one in a thousand.
    let is_walked = flags & PLACE == 0;
    let (way, scope) = if is_walked { (callers::way_here(), scope()) } else { ([0; CALLERS], 0) };
    let hung = if callers::is_change_parent(way[0]) { callers::thing_here() } else { Address::NULL };
    let thing = if hung.is_null() { object } else { hung };
    let below = |of: Address| of.offset(component::SUBTREE_SPEC_COUNT).load_plain::<u32>();
    let mut words = [0; WORDS];
    words[TICK] = gate::tick();
    words[OBJECT] = number(object);
    words[PARENT] = if parent.is_null() { 0 } else { number(parent) };
    words[ASKED] = pair(flags, was);
    words[HOW] =
        u32::from_le_bytes([kind as u8, left, scope as u8, u8::from(gate::on_frame_thread())]).into();
    words[MOVED] = pair(first, second);
    words[THING] = number(thing);
    words[TABLES] = pair(table(object), table(thing));
    words[BELOW] = pair(below(object), below(thing));
    words[WAY..].iter_mut().zip(way.chunks_exact(2)).for_each(|(word, two)| *word = pair(two[0], two[1]));
    words
}

/// An object's table (9.00), which names its class.
fn table(object: Address) -> u32 {
    image::rva900_of(object.load_plain::<Address>()) as u32
}

/// An object's number.
fn number(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// `low`, and `high` on top.
fn pair(low: u32, high: u32) -> u64 {
    u64::from(high) << 32 | u64::from(low)
}

/// The two of a `pair`.
fn halves(pair: u64) -> (u32, u32) {
    (pair as u32, (pair >> 32) as u32)
}

/// The flags of the order of `kind` that runs in `list`, and how many builds it has left (0: it has an interval).
fn running(list: Address, kind: u32) -> (u32, u8) {
    if list.is_null() {
        return (0, 0);
    }
    let is_inline = list.offset(ROOM).load_plain::<u64>() == INLINE;
    let first = if is_inline { list } else { list.load_plain::<Address>() };
    let filled = list.offset(FILLED).load_plain::<u64>().min(MOST) as usize;
    let mut entries = (0..filled).map(|n| first.offset(n * ENTRY));
    entries.find(|entry| entry.load_plain::<u32>() == kind).map_or((0, 0), |entry| {
        let interval = entry.offset(INTERVAL).load_plain::<f64>();
        let left = if interval >= 0.0 { 0 } else { float::to_u32_c((interval * -2.0).min(255.0)) as u8 };
        (entry.offset(FLAGS).load_plain::<u32>(), left)
    })
}

/// A step begins (frame thread): the orders since the last one get their keys and are counted. Later the object may be
/// gone, and its key with it.
pub(super) fn step_begin() {
    if KEPT.given() == NAMED.load(Relaxed) {
        return;
    }
    let from = os::now_ns();
    name_by(world_identity::portable_key);
    OWN[TOOK].fetch_add(os::now_ns().saturating_sub(from), Relaxed);
}

/// The rows without their keys get those of `key_of`.
fn name_by(key_of: fn(u64) -> u64) {
    let given = KEPT.given();
    let mut n = NAMED.load(Relaxed);
    let kept_from = given.saturating_sub(ROWS).max(n);
    OWN[LOST].fetch_add(kept_from - n, Relaxed);
    n = kept_from;
    while n < given {
        let Some(words) = KEPT.words(n + 1) else { break }; // another thread still writes it
        let [object, parent, thing] = [OBJECT, PARENT, THING].map(|at| words[at].load(Relaxed));
        let key = key_of(object);
        words[OBJECT].store(key, Relaxed);
        words[PARENT].store(key_of(parent), Relaxed);
        words[THING].store(if thing == object { key } else { key_of(thing) }, Relaxed);
        count(words.each_ref().map(|word| word.load(Relaxed)));
        n += 1;
    }
    NAMED.store(n, Relaxed);
}

/// A row that has its keys is counted. One of the simulation for an object with a key, about a thing with one, goes into
/// the sum, with what it met: the same on every PC until one PC's own order went into one that ran.
fn count(words: [u64; WORDS]) {
    let (flags, was) = halves(words[ASKED]);
    let [_, left, scope, _] = (words[HOW] as u32).to_le_bytes();
    let is_ones_own = [
        (PRIVATE, words[OBJECT] == 0),
        (KEYLESS, words[OBJECT] != 0 && words[THING] == 0),
        (PICTURE, scope != 0),
    ];
    for (name, _) in is_ones_own.into_iter().filter(|&(_, is)| is) {
        OWN[name].fetch_add(1, Relaxed);
    }
    if left == 1 && flags & PLACE == 0 && was & PLACE != 0 {
        OWN[RENEWED].fetch_add(1, Relaxed);
    }
    if is_ones_own.iter().all(|&(_, is)| !is) {
        let how = words[HOW] & 0xffff; // whether it is the frame thread is no matter
        marks::add(
            marks::ORDERS,
            words[TICK],
            &[words[OBJECT], words[PARENT], words[THING], words[ASKED], how],
        );
    }
}

/// Order number `n` (from 1) as text; false: there is none, it is no longer kept, or it has no key yet.
pub(super) fn write(n: u64, row: &mut Row<'_>) -> bool {
    if n > NAMED.load(Relaxed) {
        return false;
    }
    let Some(words) = KEPT.read(n) else { return false };
    let (flags, was) = halves(words[ASKED]);
    let (first, second) = halves(words[MOVED]);
    let [kind, left, scope, is_frame] = (words[HOW] as u32).to_le_bytes();
    row.u64("tick", words[TICK]).uint("kind", kind.into()).hex("flags", flags);
    row.hex("was", was).uint("left", left.into()).uint("scope", scope.into()).uint("frame", is_frame.into());
    row.hex64("object", words[OBJECT]).hex64("in", words[PARENT]);
    row.hex("moved_0", first).hex("moved_1", second);
    let ((table, thing_table), (below, thing_below)) = (halves(words[TABLES]), halves(words[BELOW]));
    row.hex("table", table).uint("below", below);
    row.hex64("thing", words[THING]).hex("thing_table", thing_table).uint("thing_below", thing_below);
    let callers =
        words[WAY..].iter().flat_map(|&two| <[u32; 2]>::from(halves(two))).take_while(|&at| at != 0);
    callers.enumerate().for_each(|(n, at)| {
        row.append_text(if n == 0 { " by=" } else { "," }).append_hex(at);
    });
    true
}

/// The line's fields: `ta_orders_rows` the newest order `write` has, and `ta_own=`: `OWN`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("ta_orders_rows", NAMED.load(Relaxed)).key("ta_own");
    for (n, count) in OWN.iter().enumerate() {
        row.append_text(if n == 0 { "" } else { "/" }).append_u64(count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list as X4 keeps it: `entries` of (kind, flags, interval), in itself or elsewhere.
    fn list(entries: &[(u32, u32, f64)], elsewhere: Option<&mut [u64; 32]>) -> [u64; 18] {
        let mut list = [0u64; 18];
        let mut words = [0u64; 32];
        for (n, &(kind, flags, interval)) in entries.iter().enumerate() {
            words[n * ENTRY / 8] = pair(kind, flags);
            words[(n * ENTRY + INTERVAL) / 8] = interval.to_bits();
        }
        list[ROOM / 8] = INLINE;
        list[..ROOM / 8].copy_from_slice(&words[..ROOM / 8]);
        if let Some(place) = elsewhere {
            *place = words;
            list[0] = place.as_ptr() as u64;
            list[ROOM / 8] = 8;
        }
        list[FILLED / 8] = entries.len() as u64;
        list
    }

    /// The order of the same kind is found, wherever the entries are, and how far it has come.
    #[test]
    fn a_running_order_is_read() {
        let entries = [(2, 0x20, 1.5), (7, 0x19, -1.0), (3, 0x4, -0.5)];
        let of = |list: &[u64; 18], kind| running(Address::new(list.as_ptr() as usize), kind);
        let inside = list(&entries, None);
        let mut place = [0u64; 32];
        let outside = list(&entries, Some(&mut place));
        for list in [&inside, &outside] {
            assert_eq!(of(list, 7), (0x19, 2)); // both builds to come
            assert_eq!(of(list, 3), (0x4, 1)); // one done
            assert_eq!(of(list, 2), (0x20, 0)); // one with an interval
            assert_eq!(of(list, 8), (0, 0));
        }
        assert_eq!(running(Address::NULL, 7), (0, 0));
    }

    /// An order without a place counts only when the one it meets has one.
    #[test]
    fn orders_that_touch_no_place_have_no_row() {
        let rows = [(0x19, 0), (0x18, 0x19), (0x2, 0x18), (0x2, 0x19), (0x2, 0), (0x2, 0x2), (0x4, 0)];
        let is_kept = rows.map(|(asked, was)| touches_a_place(asked, was));
        assert_eq!(is_kept, [true, true, true, true, false, false, false]);
    }

    /// Asked by its table a wreck stays what it was; parts, effects and rooms are none of ours.
    #[test]
    fn ships_and_their_space_are_followed() {
        /// One of the containers.
        extern "C" fn ship(_: Address, class: u32) -> u8 {
            u8::from(class == CONTAINER)
        }
        /// One of the spaces.
        extern "C" fn zone(_: Address, class: u32) -> u8 {
            u8::from(class == SPACE)
        }
        /// Neither.
        extern "C" fn room(_: Address, class: u32) -> u8 {
            u8::from(class == 0x57)
        }
        type Is = extern "C" fn(Address, u32) -> u8;
        for (is, is_ours) in [(ship as Is, true), (zone, true), (room, false)] {
            let mut table = [0u64; 573];
            table[component::slot::IS_REAL_CLASS.offset() / 8] = is as usize as u64;
            let object = [table.as_ptr() as u64];
            assert_eq!(is_followed(Address::new(object.as_ptr() as usize)), is_ours);
        }
    }

    /// An order in step `tick` for object 1 about `thing`: `flags` met `was`, which had `left` builds to come.
    fn order(tick: u64, thing: u64, flags: u32, was: u32, left: u8, scope: u8) -> [u64; WORDS] {
        let mut words = [0; WORDS];
        [words[TICK], words[OBJECT], words[PARENT], words[THING]] = [tick, 1, 2, thing];
        words[ASKED] = pair(flags, was);
        words[HOW] = u32::from_le_bytes([7, left, scope, 1]).into();
        words[TABLES] = pair(0xaa, 0xbb);
        words[WAY] = pair(0x11, 0x22);
        words[WAY + 1] = pair(0x33, 0);
        words
    }

    /// The counts tell objects and things without a key, picture code and a place written longer; a row is written while
    /// it is kept and has its key.
    #[test]
    fn orders_are_counted_and_written() {
        let connected = order(5, 1, 0x19, 0, 0, 0);
        let mut private = connected;
        private[OBJECT] = 99;
        let marker = order(6, 99, 0x4, 0x19, 1, 0);
        let marker_in_time = order(6, 99, 0x4, 0x19, 2, 0);
        let by_picture = order(6, 3, 0x2, 0x19, 1, 1);
        forget();
        [connected, private, marker, marker_in_time, by_picture]
            .into_iter()
            .for_each(|words| KEPT.keep(words));
        let mut out = [0u8; 512];
        assert!(!write(1, &mut Row::begin(&mut out)));
        name_by(|number| if number == 99 { 0 } else { number });
        let own = |name: usize| OWN[name].load(Relaxed);
        assert_eq!([PRIVATE, KEYLESS, PICTURE, RENEWED, LOST].map(own), [1, 2, 1, 2, 0]);

        assert!(write(3, &mut Row::begin(&mut out)));
        let has = |part: &[u8]| out.windows(part.len()).any(|at| at == part);
        assert!(has(b" object=0000000000000001 "));
        assert!(has(b" thing=0000000000000000 "));
        assert!(has(b" by=11,22,33"));
        assert!(!write(0, &mut Row::begin(&mut out)));
        assert!(!write(6, &mut Row::begin(&mut out)));
        (0..=ROWS).for_each(|_| KEPT.keep(connected));
        name_by(|number| number);
        assert_eq!(own(LOST), 1);
        assert!(!write(5, &mut Row::begin(&mut out)));
        assert!(write(ROWS + 6, &mut Row::begin(&mut out)));
        forget();
    }
}
