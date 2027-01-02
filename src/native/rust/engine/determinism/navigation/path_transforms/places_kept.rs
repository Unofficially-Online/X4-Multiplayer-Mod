//! Where the ships are that a ship must give way to, each worked out once in a pass (`X4MP_PLACES_KEPT`: 2 on, 1 X4's own
//! way with ours worked out beside it and compared, unset or 0 off; `0/2`: client 1's, client 2's).
//!
//! A ship near the players keeps a list of what it must give way to. In every step AvoidanceCacheRefresh (0xeaf660) brings
//! each entry's place up to date: the other ship's place and speed out of the pathing read bank, taken into the asking
//! ship's space, then into the asking ship's own frame. In a fleet of 500 ships that stand together there are 99,600 entries
//! a step, and they are the same 500 ships. MEASURED (a round of players, 1 January 2027): the pass at 25 to 45 ms instead
//! of 0.8. For each entry X4 takes and gives back the pathing manager's lock and some five references on the one space they
//! all stand in, and our composition walks up two chains of parents. Eight threads do that to the same two words, so they
//! wait for each other (READING).
//!
//! So each worker keeps what it has worked out for a ship, from when it begins to take groups of a pass until it stops. In
//! that stretch the read bank and the spaces stand still: what would move a space or hang it elsewhere waits for the pass
//! (perf/pipe_path/writers), and the pass itself writes the other bank. Only the last turn, into the asking ship's frame, is
//! made for each entry, with X4's sums in X4's order, so the entry is the same to the last bit, and one client may do it and
//! another one not.
//!
//! The door is the loop's first call (0xeaf92f, of 0xeadc70). Ours writes the entry and says "no such ship", so X4's loop
//! goes on with the next one and touches nothing. Outside a stretch of work the call is X4's. A new list (the sector's
//! radar has looked anew) is X4's own, as before.
//!
//! Row: kp= the mode, kp_site whether the call is ours, kp_told the entries written from a kept place, kp_kept the places
//! worked out; in mode 1 kp_checked the entries compared with X4's and kp_unlike those that were not alike: must be 0. Of the
//! first one that was not: kp_first its step, its ship's number in the list and how many it has, a bit for each of its 24
//! floats, 1 when its place was a kept one, its ship's runtime ID; then X4's place and ours (three floats each, as bits).
//! kp_pad those of kp_unlike that differ in the fourth float of a vector alone, which is no number of X4's but padding.
//! kp_other the entries of ANOTHER list that lay right before this list's first and were therefore not compared, and how many
//! of those were not as foretold.
use core::mem::offset_of;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::avoidance_cache;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{CodePage, Site};
use x4::tls::ThreadLocal;
use x4::{Address, Cell, OwnTable, Row, gate, image};

use super::calls_resolve::{call_from_x4_frame, compose_alone};
use super::chains_read::overlaid;
use super::state::STATE;
use super::transforms_compose::is_on;
use super::types::{Call, Mode, SITE_AVOID};
use crate::perf::ab::{self, Change};
use crate::perf::picture::tripwire;
use crate::perf::pipe_path::{reads_probe, update_marks};
use crate::perf::v3_register;
use crate::presentation::render::render_display;

/// The mode that lets X4 work and compares.
const COMPARE: u32 = 1;
/// X4's look-up of a ship's place and speed by its runtime ID.
const LOOK_UP: u32 = 0x00ea_dc70;
/// The loop's call of it.
static LOOP_CALL: facts::Site = facts::Site::new(0x00ea_f92f, &[], None, LOOK_UP, SiteKind::Call, 0);
/// `mov r9, r12`: the entry the loop is at, as a fourth argument. Then the jump to ours.
const ENTRY_TOO: [u8; 3] = [0x4d, 0x89, 0xe1];
/// Bytes of the page with that.
const PAGE: usize = 4096;

/// In X4's answer: the space the ship is in (a reference is held on it; null: none),
const SPACE: usize = 0x60;
/// and whether there is such a ship.
const IS_ONE: usize = 0x6c;
/// From X4's answer on, in the frame of AvoidanceCacheRefresh (its bytes are pinned whole): the asking ship's space,
const FRAME_SPACE: usize = 0xe0;
/// where its second argument points: the list (its begin and its end),
const FRAME_LIST: usize = 0x1c8;
/// and where its fourth argument points: the asking ship's matrix in that space.
const FRAME_OWN: usize = 0x1d8;
/// An entry of the list: its bytes, and where its matrix and speeds stand.
const ENTRY: usize = 0x80;
/// See `ENTRY`.
const ENTRY_PLACE: usize = 0x10;

/// Threads that can keep places at most; one more leaves it to X4.
const THREADS: usize = 32;
/// Places a thread keeps (a power of two).
const PLACES: usize = 2048;
/// Places looked at for a ship, one behind the other.
const LOOK: usize = 4;
/// A table for nobody: all are given out.
const NO_TABLE: u32 = u32::MAX;
/// The bits of a matrix and of the two speeds behind it.
type Bits = [u64; 12];

/// LookUp(manager, answer, runtime ID).
type LookUp = extern "C" fn(usize, usize, u64) -> usize;
/// Ours: the entry too.
type EntryPlace = extern "C" fn(usize, usize, u64, usize) -> usize;

/// A ship's place in a space: three cache lines.
#[repr(C)]
#[derive(Clone, Copy)]
struct Place {
    /// The stretch of work it was worked out in; 0 none.
    stretch: u64,
    /// The ship's runtime ID.
    ship: u64,
    /// The space it was taken into.
    to: usize,
    /// The space it is in, when that is another one: a question to the world, and a mark. Else null.
    from: usize,
    /// There is such a ship.
    is_one: u64,
    /// Fills the cache line (0).
    pad: [u64; 3],
    /// Its matrix and speeds.
    bits: Bits,
    /// Fills the cache line (0).
    rest: [u64; 4],
}
x4::plain_struct!(Place { stretch, ship, to, from, is_one, pad, bits, rest });

/// Mode 1: what X4 is about to write into an entry, by our reckoning.
#[repr(C)]
#[derive(Clone, Copy)]
struct Foretold {
    /// The entry; 0 none.
    entry: usize,
    /// The stretch of work it was foretold in.
    stretch: u64,
    /// 1: from a kept place.
    from_kept: u64,
    /// Fills up (0).
    pad: u64,
    /// Its matrix and speeds.
    bits: Bits,
}
x4::plain_struct!(Foretold { entry, stretch, from_kept, pad, bits });

/// A matrix and two speeds as X4 wants them.
#[repr(align(16))]
struct Aligned(Bits);

/// A counter that one thread writes, on a cache line of its own.
#[repr(align(64))]
struct Count(AtomicU64);

/// The switch as it was read (`v3_register::read`).
static MODE: AtomicU32 = AtomicU32::new(u32::MAX);
/// The loop's call.
static SITE: Site = Site::new();
/// The page with our jump (kept across sessions).
static JUMP: Cell<Option<CodePage<PAGE>>> = Cell::new(None);
/// The threads' tables one behind the other, allocated at the first arm that wants them.
static TABLES: Cell<Option<OwnTable<Place, { THREADS * PLACES }>>> = Cell::new(None);
/// Mode 1: each thread's last entry.
static FORETOLD: Cell<Option<OwnTable<Foretold, THREADS>>> = Cell::new(None);
/// Tables given out.
static GIVEN: AtomicU32 = AtomicU32::new(0);
/// This thread's table and one (0: none yet).
static MINE: ThreadLocal<u32> = ThreadLocal::new(0);
/// The stretch of work this thread is in (0: in none, the call is X4's).
static STRETCH: ThreadLocal<u64> = ThreadLocal::new(0);
/// Stretches begun by all threads.
static STRETCHES: AtomicU64 = AtomicU64::new(0);
/// Entries written from a kept place, by table.
static TOLD: [Count; THREADS] = [const { Count(AtomicU64::new(0)) }; THREADS];
/// Places worked out, by table.
static KEPT: [Count; THREADS] = [const { Count(AtomicU64::new(0)) }; THREADS];
/// Mode 1: entries compared,
static CHECKED: AtomicU64 = AtomicU64::new(0);
/// and those that were not alike.
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// The first of them: its step, its number in the list and how many the list has, the floats, from a kept place, its ship,
/// X4's place and ours.
static FIRST: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];
/// Those unlike in the fourth float of a vector alone.
static PAD: AtomicU64 = AtomicU64::new(0);
/// The fourth floats among an entry's 24 (`floats`).
const FOURTHS: u64 = 0x0088_8888;
/// Entries of another list right before this one's first, and those of them that were not as foretold.
static OTHER: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The switch.
fn mode() -> u32 {
    v3_register::read(c"X4MP_PLACES_KEPT", &MODE)
}

/// The arm of the path pass (nothing admitted yet, no pass runs). Refused, the call stays X4's and the row says so: the
/// world is the same.
pub(crate) fn arm() {
    for count in TOLD.iter().chain(&KEPT) {
        count.0.store(0, Relaxed);
    }
    for count in [&CHECKED, &UNLIKE, &PAD].into_iter().chain(&FIRST).chain(&OTHER) {
        count.store(0, Relaxed);
    }
    if mode() == 0 || SITE.installed() || !x4::pin_ok(&avoidance_cache::proposed::pin::REFRESH_WHOLE) {
        return;
    }
    if TABLES.get().is_none() {
        TABLES.set(OwnTable::allocate());
        FORETOLD.set(OwnTable::allocate());
    }
    if TABLES.get().is_some() && FORETOLD.get().is_some() {
        let _ = take_call();
    }
}

/// The loop's call comes to us. False: X4's stays.
fn take_call() -> bool {
    SITE.aim_call(&LOOP_CALL, c"places_kept", None);
    let start = |page: CodePage<PAGE>| Code::from_c(page.as_c().cast());
    let near = || {
        CodePage::<PAGE>::near(&LOOP_CALL, |page| {
            start(page).is_some_and(|code| SITE.reaches(code))
                && page.write(|code| {
                    code.copy(0, &ENTRY_TOO)
                        && code.jump(ENTRY_TOO.len() as u32, Code::of(entry_place as EntryPlace))
                })
        })
    };
    let Some(page) = JUMP.get().or_else(near) else { return false };
    JUMP.set(Some(page));
    let Some(code) = start(page) else { return false };
    SITE.aim_call(&LOOP_CALL, c"places_kept", Some(code));
    SITE.reaches(code) && SITE.install()
}

/// At the gate's stop: X4's call back. False: someone else changed it.
pub(crate) fn restore() -> bool {
    !SITE.installed() || SITE.restore()
}

/// Not installed, or still ours (the tick check).
pub(crate) fn owned() -> bool {
    !SITE.installed() || SITE.owned()
}

/// This thread's table, given to it at its first stretch; None: there are no more.
fn table() -> Option<usize> {
    if MINE.get() == 0 {
        let next = GIVEN.fetch_add(1, Relaxed);
        MINE.set(if (next as usize) < THREADS { next + 1 } else { NO_TABLE });
    }
    Some(MINE.get()).filter(|&mine| mine != NO_TABLE).map(|mine| mine as usize - 1)
}

/// This thread begins to take groups of a pass. (Not while rows or a probe want to see every call.)
pub(crate) fn begin() {
    if SITE.installed()
        && is_on()
        && ab::on(Change::PlacesKept)
        && STATE.mode.get() != Mode::OBSERVE
        && STATE.rows.window_to.get() == 0
        && !reads_probe::open()
        && table().is_some()
    {
        STRETCH.set(STRETCHES.fetch_add(1, Relaxed) + 1);
    }
}

/// It has stopped, however it ended.
pub(crate) fn end() {
    if STRETCH.get() != 0 {
        STRETCH.set(0);
    }
}

/// X4's look-up.
fn look_up(manager: usize, answer: usize, ship: u64) -> usize {
    image::address(LOOK_UP).as_c_fn::<LookUp>().map_or(answer, |own| own(manager, answer, ship))
}

/// In X4's place, for each entry of a list that is brought up to date (`answer` has room for X4's).
extern "C" fn entry_place(manager: usize, answer: usize, ship: u64, entry: usize) -> usize {
    let stretch = STRETCH.get();
    let Some(table) = (stretch != 0).then(table).flatten() else { return look_up(manager, answer, ship) };
    let (at, compares) = (Address::new(answer), MODE.load(Relaxed) == COMPARE);
    let to = at.offset(FRAME_SPACE).load_plain::<Address>();
    let own = at.offset(FRAME_OWN).load_plain::<Address>();
    let kept = find(table, stretch, ship, to);
    let place = match kept {
        Some(kept) => {
            at.offset(SPACE).store_plain(0usize);
            if compares {
                look_up(manager, answer, ship);
            } else {
                again(kept, to);
            }
            count(&TOLD, table);
            kept
        }
        None => {
            look_up(manager, answer, ship); // (X4's loop gives the space's reference back)
            let place = work_out(at, Place { stretch, ship, to: to.value(), ..NOBODY }, compares);
            keep(table, place)
        }
    };
    let is_one = place.offset(offset_of!(Place, is_one)).load_plain::<u64>() != 0;
    let bits = place.offset(offset_of!(Place, bits)).load_plain::<Bits>();
    if compares {
        let list = at.offset(FRAME_LIST).load_plain::<Address>().load_plain::<[usize; 2]>();
        compare(table, stretch, entry, list);
        if is_one {
            let from_kept = u64::from(kept.is_some());
            let bits = turned(bits, own.load_plain());
            foretell(table, Foretold { entry, stretch, from_kept, pad: 0, bits });
        }
        return answer;
    }
    if is_one {
        Address::new(entry).offset(ENTRY_PLACE).store_plain(turned(bits, own.load_plain()));
    }
    at.offset(IS_ONE).store_plain(0u8); // X4's loop has nothing left to do for it
    answer
}

/// No ship.
const NOBODY: Place =
    Place { stretch: 0, ship: 0, to: 0, from: 0, is_one: 0, pad: [0; 3], bits: [0; 12], rest: [0; 4] };

/// X4's answer at `at` taken into the space of the asking ship, as its loop does it with our call 16. `alone`: no mark and
/// no count, X4's loop does it once more.
fn work_out(at: Address, place: Place, alone: bool) -> Place {
    let mut place = place;
    if at.offset(IS_ONE).load_plain::<u8>() == 0 {
        return place;
    }
    let mut own = Aligned(at.load_plain());
    let from = at.offset(SPACE).load_plain::<Address>();
    if !from.is_null() && from.value() != place.to {
        let out = Address::new(own.0.as_mut_ptr() as usize);
        let call = Call { site: SITE_AVOID, a: from, out, b: Address::new(place.to), flag: 0 };
        let speed = out.offset(size_of::<[f32; 16]>());
        if alone {
            compose_alone(&call, speed);
        } else {
            call_from_x4_frame(&call, speed, 1);
        }
        place.from = from.value();
        own.0 = out.load_plain();
    }
    place.is_one = 1;
    place.bits = own.0;
    place
}

/// A kept place is asked for once more: what our call 16 leaves behind beside its answer.
fn again(kept: Address, to: Address) {
    let from = kept.offset(offset_of!(Place, from)).load_plain::<Address>();
    if from.is_null() {
        return;
    }
    if tripwire::armed() {
        tripwire::pass_call(render_display::window_open(), || overlaid(from) || overlaid(to));
    }
    update_marks::read(SITE_AVOID, from, to, kept.offset(offset_of!(Place, bits)));
}

/// A matrix (and the speeds behind it, untouched) out of a space into the frame of the matrix `own` in that space: X4's
/// sums, in X4's order (0xeaface to 0xeafbb4). Each fourth float is X4's too, whatever it means.
fn turned(bits: Bits, own: [f32; 16]) -> Bits {
    let mut floats = bits.map(|two| [two as u32, (two >> 32) as u32].map(f32::from_bits));
    let across = |n: usize| [own[4 + n], own[8 + n], own[12 + n], own[15]];
    let [a, b, c] = [across(0), across(1), across(2)];
    let sum = |x: [f32; 4], y: [f32; 4], z: [f32; 4]| -> [f32; 4] {
        core::array::from_fn(|i| (a[i] * x[i] + b[i] * y[i]) + c[i] * z[i])
    };
    for row in 0..4 {
        let [[x, y], [z, w]] = [floats[2 * row], floats[2 * row + 1]];
        let [x, y, z, w] = if row == 0 {
            let [x, y, z, w] = [x - own[0], y - own[1], z - own[2], w - own[3]];
            sum([x, x, x, w], [y, y, y, w], [z, z, z, w])
        } else {
            sum([x; 4], [y; 4], [z; 4])
        };
        [floats[2 * row], floats[2 * row + 1]] = [[x, y], [z, w]];
    }
    floats.map(|[low, high]| u64::from(low.to_bits()) | u64::from(high.to_bits()) << 32)
}

/// The records a ship may stand in.
fn records(table: usize, ship: u64, to: Address) -> impl Iterator<Item = Address> {
    let mixed = (ship ^ (to.value() as u64).rotate_left(21)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let first = (mixed >> (64 - PLACES.trailing_zeros())) as usize;
    let start = TABLES.get().map_or(Address::NULL, |all| Address::new(all.as_ptr() as usize));
    (0..LOOK).map(move |n| start.offset((table * PLACES + (first + n) % PLACES) * size_of::<Place>()))
}

/// The ship's place in the space `to`, when this stretch has worked it out.
fn find(table: usize, stretch: u64, ship: u64, to: Address) -> Option<Address> {
    records(table, ship, to).find(|at| {
        at.offset(offset_of!(Place, ship)).load_plain::<u64>() == ship
            && at.offset(offset_of!(Place, stretch)).load_plain::<u64>() == stretch
            && at.offset(offset_of!(Place, to)).load_plain::<Address>() == to
    })
}

/// It stands in the table now: in a record of an older stretch, else in the first place of this ship's.
fn keep(table: usize, place: Place) -> Address {
    let records = || records(table, place.ship, Address::new(place.to));
    let is_old =
        |at: &Address| at.offset(offset_of!(Place, stretch)).load_plain::<u64>() != place.stretch;
    let at = records().find(is_old).or_else(|| records().next()).expect("a place has records");
    at.store_plain(place);
    count(&KEPT, table);
    at
}

/// One more for a counter of this thread's.
fn count(counts: &[Count; THREADS], table: usize) {
    let count = &counts[table].0;
    count.store(count.load(Relaxed) + 1, Relaxed);
}

/// The entry foretold last is the one before `entry` in the same turn of the loop: X4 has written it since, and nobody else
/// could. The first entry of a `list` has none before it: what lies there is another list's last, and its ship may have gone
/// on with it since, in this step or a later one.
fn is_next(last: &Foretold, stretch: u64, entry: usize, list: [usize; 2]) -> bool {
    last.entry != 0 && last.stretch == stretch && last.entry + ENTRY == entry && entry != list[0]
}

/// A bit for each float that is not the same.
fn floats(x4: &Bits, ours: &Bits) -> u64 {
    x4.iter().zip(ours).enumerate().fold(0, |mask, (n, (x4, ours))| {
        let apart = x4 ^ ours;
        mask | u64::from(apart as u32 != 0) << (2 * n) | u64::from(apart >> 32 != 0) << (2 * n + 1)
    })
}

/// Mode 1: X4 has written the entry before `entry` since: is it as foretold?
fn compare(table: usize, stretch: u64, entry: usize, list: [usize; 2]) {
    let Some(all) = FORETOLD.get() else { return };
    let last = all.at(table);
    if is_next(&last, stretch, entry, list) {
        let now = Address::new(last.entry).offset(ENTRY_PLACE).load_plain::<Bits>();
        CHECKED.fetch_add(1, Relaxed);
        let floats = floats(&now, &last.bits);
        PAD.fetch_add(u64::from(floats != 0 && floats & !FOURTHS == 0), Relaxed);
        if floats != 0 && UNLIKE.fetch_add(1, Relaxed) == 0 {
            let ship = Address::new(last.entry).load_plain::<u64>() & 0xffff_ffff;
            let number = |at: usize| at.wrapping_sub(list[0]) as u64 / ENTRY as u64;
            let place = |bits: &Bits| [bits[0] & 0xffff_ffff, bits[0] >> 32, bits[1] & 0xffff_ffff];
            let head =
                [gate::tick(), number(last.entry), number(list[1]), floats, last.from_kept, ship];
            let all = head.into_iter().chain(place(&now)).chain(place(&last.bits));
            FIRST.iter().zip(all).for_each(|(kept, word)| kept.store(word, Relaxed));
        }
    } else if last.entry != 0 && last.entry + ENTRY == entry {
        let now = Address::new(last.entry).offset(ENTRY_PLACE).load_plain::<Bits>();
        OTHER[0].fetch_add(1, Relaxed);
        OTHER[1].fetch_add(u64::from(now != last.bits), Relaxed);
    }
    all.set_at(table, Foretold { entry: 0, ..last });
}

/// Mode 1: what X4 will write into the entry.
fn foretell(table: usize, entry: Foretold) {
    if let Some(all) = FORETOLD.get() {
        all.set_at(table, entry);
    }
}

/// The row's fields, only with the switch on.
pub(crate) fn fields(row: &mut Row<'_>) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    let all = |counts: &[Count; THREADS]| counts.iter().map(|count| count.0.load(Relaxed)).sum::<u64>();
    row.uint("kp", mode);
    row.uint("kp_site", u32::from(SITE.installed()));
    row.u64("kp_told", all(&TOLD));
    row.u64("kp_kept", all(&KEPT));
    if mode == COMPARE {
        row.u64("kp_checked", CHECKED.load(Relaxed));
        row.u64("kp_unlike", UNLIKE.load(Relaxed));
        row.u64("kp_pad", PAD.load(Relaxed));
        row.key("kp_other").append_u64(OTHER[0].load(Relaxed)).append_text("/");
        row.append_u64(OTHER[1].load(Relaxed));
        if UNLIKE.load(Relaxed) != 0 {
            row.key("kp_first");
            for word in &FIRST {
                row.append_hex(word.load(Relaxed) as u32).append_text(":");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table no worker of a test gets to.
    const LAST: usize = THREADS - 1;

    /// A matrix's and two speeds' bits.
    fn bits(floats: [f32; 24]) -> Bits {
        core::array::from_fn(|n| {
            u64::from(floats[2 * n].to_bits()) | u64::from(floats[2 * n + 1].to_bits()) << 32
        })
    }

    /// What is kept is found for the same ship, space and stretch of work alone, and a full row gives its first place away.
    #[test]
    fn a_place_is_found_for_its_ship_space_and_stretch() {
        if TABLES.get().is_none() {
            TABLES.set(OwnTable::allocate());
        }
        let (to, other) = (Address::new(0x7000), Address::new(0x7100));
        let at = keep(LAST, Place { stretch: 5, ship: 77, to: 0x7000, is_one: 1, bits: [9; 12], ..NOBODY });
        assert_eq!(find(LAST, 5, 77, to), Some(at));
        assert_eq!(at.offset(offset_of!(Place, bits)).load_plain::<Bits>(), [9; 12]);
        assert_eq!([find(LAST, 6, 77, to), find(LAST, 5, 78, to), find(LAST, 5, 77, other)], [None; 3]);
        for _ in 0..LOOK {
            keep(LAST, Place { stretch: 5, ship: 77, to: 0x7000, ..NOBODY });
        }
        assert!(records(LAST, 77, to).all(|at| at.offset(offset_of!(Place, ship)).load_plain::<u64>() == 77));
        assert_eq!(at.offset(offset_of!(Place, bits)).load_plain::<Bits>(), [0; 12]);
    }

    /// A ship's own frame: what stands 10 m in front of it (its z) stands at z = 10, whatever way it looks; speeds stay.
    #[test]
    fn a_place_is_turned_into_the_asking_ships_frame() {
        // the asking ship at (100, 0, 0), looking along x: its x axis is -z, its z axis is x
        #[rustfmt::skip]
        let own = [
            100.0, 0.0, 0.0, 0.0,
            0.0, 0.0, -1.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            1.0, 0.0, 0.0, 0.0,
        ];
        let mut other = [0.0f32; 24];
        other[..3].copy_from_slice(&[110.0, 3.0, -2.0]);
        (other[4], other[9], other[14]) = (1.0, 1.0, 1.0);
        other[16..].copy_from_slice(&[7.0, 8.0, 9.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        let now = turned(bits(other), own).map(|two| [two as u32, (two >> 32) as u32].map(f32::from_bits));
        let now: [f32; 24] = core::array::from_fn(|n| now[n / 2][n % 2]);
        assert_eq!(now[..3], [2.0, 3.0, 10.0]);
        assert_eq!([now[4], now[5], now[6]], [0.0, 0.0, 1.0]);
        assert_eq!(now[16..], other[16..]);
    }

    /// An entry is compared only from inside its own list and stretch: a list that begins right behind another one's end is
    /// another ship's.
    #[test]
    fn a_list_that_begins_behind_another_is_not_compared() {
        let last = Foretold { entry: 0x1000, stretch: 7, from_kept: 1, pad: 0, bits: [0; 12] };
        assert!(is_next(&last, 7, 0x1080, [0xf80, 0x1200]));
        assert!(!is_next(&last, 7, 0x1080, [0x1080, 0x1200]));
        assert!(!is_next(&last, 8, 0x1080, [0xf80, 0x1200]));
        assert!(!is_next(&last, 7, 0x1100, [0xf80, 0x1200]));
        assert!(!is_next(&Foretold { entry: 0, ..last }, 7, 0x80, [0, 0x1200]));
    }

    /// Each float of an entry has its bit.
    #[test]
    fn the_floats_that_are_unlike_are_named() {
        let (mut x4, ours) = ([0; 12], [0; 12]);
        assert_eq!(floats(&x4, &ours), 0);
        (x4[0], x4[11]) = (1 << 32, 1);
        assert_eq!(floats(&x4, &ours), 1 << 1 | 1 << 22);
        x4 = [0; 12];
        (x4[1], x4[9]) = (1 << 32, 1 << 63);
        assert_eq!(floats(&x4, &ours) & !FOURTHS, 0);
    }

    /// Outside a stretch of work the call is X4's.
    #[test]
    fn nothing_is_kept_outside_a_stretch() {
        end();
        assert_eq!(STRETCH.get(), 0);
    }
}
