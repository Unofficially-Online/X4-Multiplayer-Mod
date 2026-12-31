//! A material that X4 has found by its name once is not searched for again (`X4MP_NAMES_KEPT=2`, the launcher's
//! default; `0` or unset: X4's own; `1` searches all the same, compares and takes the time; `0/2`: client 1's, client 2's).
//!
//! X4 keeps its materials in one table, each one behind the last, up to 98,304 of them. Ten of its functions ask for
//! one by name. They work out the name's number and go through the table from its start until a record has the number
//! and the name (0x68a2c0). The open map asks like that for its gates and highways in every picture: 15 % of its time
//! (a game with a function sampler, 30 Dec).
//!
//! Here the place is remembered by the number, and the record there is looked at first. When it has the number and the
//! name, that is X4's answer: the place was the first one with this number when X4 found it, and X4 writes a new
//! record behind the last one only. In every other case X4 searches as ever. A name that X4 found behind another one
//! with the same number is not remembered.
//!
//! What X4 gets is the same, so a client may do it and another one not. Many threads ask, and one word holds all that
//! is known of a name. Forgotten at the gate's stop, when the steps begin anew and with another table.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::std_string;
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, ffi, image, os};

use super::{ab, v3_register};

/// X4's search.
const SEARCH: u32 = 0x68_a2c0;
/// (the assets, the name's number, the name, the first place, the one behind the last): the place, or `NONE`. It adds
/// to the number when another name has it.
type Search = extern "C" fn(usize, usize, usize, u32, u32) -> u32;
/// No such name.
const NONE: u32 = 0xff_ffff;

/// The calls that search the whole table, one in each of the ten functions. Nine of them search what came in the
/// meantime with the table locked, and then add the name: those calls stay X4's.
static CALLS: [Fact; 10] = [
    call(0x67_8cf4),
    call(0x7a_e904),
    call(0x85_cf14),
    call(0xe6_8d74),
    call(0xe6_a1dc),
    call(0xfe_fb64),
    call(0xfe_ff24),
    call(0xff_2414),
    call(0x105_d4a4),
    call(0x12a_bc74),
];

/// One of them.
const fn call(rva: u32) -> Fact {
    Fact::new(rva, &[], None, SEARCH, SiteKind::Call, 0)
}

/// Where the assets have the table's first record.
const RECORDS: usize = 0x10_4220;
/// A record's size.
const RECORD: usize = 0x58;
/// Its name's number.
const NUMBER: usize = 0x10;
/// Its name.
const NAME: usize = 0x28;

/// Searches all the same and compares.
const COMPARE: u32 = 1;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(v3_register::UNREAD);
/// The calls were tried in this session.
static TRIED: AtomicU32 = AtomicU32::new(0);
/// Our patches of them.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// Our jump's bytes.
const PAGE: usize = 4096;
/// The jump to `asked`, for all of them (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// The last step that began.
static LAST: AtomicU64 = AtomicU64::new(0);

/// Names of one row.
const WAYS: usize = 4;
/// Rows, a power of two: a number's lowest bits.
const ROWS: usize = 4096;
/// What an entry has of the number; the rest of it is the place + 1. 0: nothing.
const OF_NUMBER: u64 = !(NONE as u64);
/// What is known.
static KEPT: [[AtomicU64; WAYS]; ROWS] = [const { [const { AtomicU64::new(0) }; WAYS] }; ROWS];
/// The table it is known of.
static TABLE: AtomicUsize = AtomicUsize::new(0);

/// How often a name was asked for.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Searches saved (compare: that would have been).
static SAVED: AtomicU64 = AtomicU64::new(0);
/// Records that were not looked at for that.
static PASSED: AtomicU64 = AtomicU64::new(0);
/// Compare: X4 found another place (must stay 0).
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// Names X4 did not have yet, and those it found behind another one with their number.
static NOT_KEPT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Names that took the place of another one.
static PUSHED: AtomicU64 = AtomicU64::new(0);
/// How often all was forgotten.
static FORGOT: AtomicU64 = AtomicU64::new(0);
/// Compare: nanoseconds, ours and those of X4's searches that would have been saved.
static TIME: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The switch, this client's part of it, read once: `COMPARE`, 2, anything else is off.
fn mode() -> u32 {
    v3_register::read(c"X4MP_NAMES_KEPT", &MODE)
}

/// The part is asked for.
pub(super) fn requested() -> bool {
    mode() != 0
}

/// Frame thread, a step begins: X4's calls are ours from the first one on.
pub(super) fn step_begin(tick: u64) {
    if !requested() {
        return;
    }
    if tick <= LAST.swap(tick, Relaxed) {
        forget();
    }
    if TRIED.swap(1, Relaxed) == 0 {
        for (site, fact) in SITES.iter().zip(&CALLS) {
            take_over(site, fact);
        }
    }
}

/// X4's call goes to `asked`; one that is not as we know it stays X4's.
fn take_over(site: &'static Site, fact: &'static Fact) {
    if site.installed() || !image::mapped(fact.rva) || !image::mapped(SEARCH) {
        return;
    }
    site.aim_call(fact, c"names_kept", None);
    let near = || Stub::near(fact, Code::of::<Search>(asked), |code| site.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return };
    STUB.set(Some(stub));
    site.aim_call(fact, c"names_kept", Some(stub.code()));
    let _ = site.reaches(stub.code()) && site.install();
}

/// At the gate's stop: X4's calls back, what is known forgotten; false: one did not go back.
pub(super) fn restore() -> bool {
    TRIED.store(0, Relaxed);
    let back = SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back);
    forget();
    back
}

/// Nothing is known.
fn forget() {
    KEPT.iter().flatten().for_each(|entry| entry.store(0, Relaxed));
    FORGOT.fetch_add(1, Relaxed);
}

/// The row of a number.
fn row_of(number: u64) -> &'static [AtomicU64; WAYS] {
    &KEPT[number as usize & (ROWS - 1)]
}

/// Where the name with this number was; None: not known.
fn known(number: u64) -> Option<u32> {
    let entries = row_of(number).iter().map(|entry| entry.load(Relaxed));
    let own = entries.into_iter().find(|entry| *entry != 0 && (entry ^ number) & OF_NUMBER == 0)?;
    (own as u32 & NONE).checked_sub(1)
}

/// It is there: in its own entry or a free one, else in place of another name.
fn keep(number: u64, place: u32) {
    let row = row_of(number);
    let is_ours = |entry: &AtomicU64| {
        let entry = entry.load(Relaxed);
        entry == 0 || (entry ^ number) & OF_NUMBER == 0
    };
    let at = row.iter().position(is_ours).unwrap_or_else(|| {
        PUSHED.fetch_add(1, Relaxed);
        (number >> 24) as usize & (WAYS - 1)
    });
    row[at].store((number & OF_NUMBER) | u64::from(place + 1), Relaxed);
}

/// The letters of X4's string at `text`.
fn letters<'a>(text: Address) -> &'a [u8] {
    let is_here = text.offset(std_string::CAPACITY).load_plain::<usize>()
        <= std_string::proposed::INLINE_CAPACITY as usize;
    let first = if is_here { text } else { text.load_plain::<Address>() };
    ffi::slice(first.as_c().cast_const(), text.offset(std_string::SIZE).load_plain())
}

/// The record at `place` has this number and this name.
fn holds(table: Address, place: u32, number: u64, name: Address) -> bool {
    let record = table.offset(place as usize * RECORD);
    record.offset(NUMBER).load_plain::<u64>() == number && letters(record.offset(NAME)) == letters(name)
}

/// The place of the name in the first `to` records: the remembered one, else `search`'s.
fn answer(assets: Address, number: Address, name: Address, to: u32, search: impl FnOnce() -> u32) -> u32 {
    let compares = mode() == COMPARE;
    let time = || if compares { os::now_ns() } else { 0 };
    let start = time();
    ASKED.fetch_add(1, Relaxed);
    let table: Address = assets.offset(RECORDS).load_plain();
    if TABLE.load(Relaxed) != table.value() {
        TABLE.store(table.value(), Relaxed);
        forget();
    }
    let own: u64 = number.load_plain();
    let there = known(own).filter(|&place| place < to && holds(table, place, own, name));
    if let Some(place) = there {
        SAVED.fetch_add(1, Relaxed);
        PASSED.fetch_add(u64::from(place), Relaxed);
        if !compares {
            return place;
        }
    }
    let between = time();
    let found = search();
    let is_first = number.load_plain::<u64>() == own;
    match there {
        Some(place) => {
            TIME[0].fetch_add(between.saturating_sub(start), Relaxed);
            TIME[1].fetch_add(time().saturating_sub(between), Relaxed);
            UNLIKE.fetch_add(u64::from(found != place || !is_first), Relaxed);
        }
        None if found != NONE && is_first => keep(own, found),
        None => _ = NOT_KEPT[usize::from(found != NONE)].fetch_add(1, Relaxed),
    }
    found
}

/// In the place of X4's calls.
extern "C" fn asked(assets: usize, number: usize, name: usize, from: u32, to: u32) -> u32 {
    let search = || {
        let own = image::address(SEARCH).as_c_fn::<Search>();
        own.map_or(NONE, |own| own(assets, number, name, from, to))
    };
    if from != 0 || !ab::on(ab::Change::NamesKept) {
        return search();
    }
    answer(Address::new(assets), Address::new(number), Address::new(name), to, search)
}

/// The `PERF_ENGINE` row's fields (cumulative); `nk`: how many of the ten calls are ours.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("nk", SITES.iter().filter(|site| site.installed()).count() as u32);
    row.uint("nk_mode", mode());
    for (name, value) in [
        ("nk_asked", &ASKED),
        ("nk_saved", &SAVED),
        ("nk_passed", &PASSED),
        ("nk_unlike", &UNLIKE),
        ("nk_new", &NOT_KEPT[0]),
        ("nk_behind", &NOT_KEPT[1]),
        ("nk_pushed", &PUSHED),
        ("nk_forgot", &FORGOT),
        ("nk_own_ns", &TIME[0]),
        ("nk_x4_ns", &TIME[1]),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec;
    use std::vec::Vec;

    use super::*;

    /// X4's string: its letters here (at most 15) or elsewhere.
    fn string(text: &'static [u8]) -> [u8; 32] {
        let mut own = [0; 32];
        if text.len() > 15 {
            own[..8].copy_from_slice(&(text.as_ptr() as usize).to_le_bytes());
        } else {
            own[..text.len()].copy_from_slice(text);
        }
        own[16..24].copy_from_slice(&text.len().to_le_bytes());
        own[24..].copy_from_slice(&text.len().max(15).to_le_bytes());
        own
    }

    /// X4's assets with these names and numbers, as far as the search reads them.
    struct Assets {
        /// The records.
        records: Vec<u8>,
        /// The assets, with the word that says where the records are.
        all: Vec<u8>,
    }

    impl Assets {
        fn new(names: &[(u64, &'static [u8])]) -> Self {
            let mut records = vec![0; names.len() * RECORD];
            for ((number, name), record) in names.iter().zip(records.chunks_mut(RECORD)) {
                record[NUMBER..NUMBER + 8].copy_from_slice(&number.to_le_bytes());
                record[NAME..NAME + 32].copy_from_slice(&string(name));
            }
            let mut all = vec![0; RECORDS];
            all.extend((records.as_ptr() as usize).to_le_bytes());
            Self { records, all }
        }

        /// X4's search in the first `to` records.
        fn search(&self, number: &mut u64, name: &[u8], to: u32) -> u32 {
            let table = Address::new(self.records.as_ptr() as usize);
            loop {
                let has = |at: &u32| {
                    table.offset(*at as usize * RECORD + NUMBER).load_plain::<u64>() == *number
                };
                let Some(at) = (0..to).find(has) else { return NONE };
                if letters(table.offset(at as usize * RECORD + NAME)) == name {
                    return at;
                }
                *number += 1;
            }
        }

        /// Asked as X4 does it: the place, the number behind it, and whether X4's search ran.
        fn ask(&self, number: u64, name: &'static [u8], to: u32) -> (u32, u64, bool) {
            let own = core::cell::Cell::new(number);
            let text = string(name);
            let mut searched = false;
            let at = |of: usize| Address::new(of);
            let place = answer(
                at(self.all.as_ptr() as usize),
                at(own.as_ptr() as usize),
                at(text.as_ptr() as usize),
                to,
                || {
                    searched = true;
                    let mut now = own.get();
                    let place = self.search(&mut now, name, to);
                    own.set(now);
                    place
                },
            );
            (place, own.get(), searched)
        }
    }

    /// One test, for what is known is one table: every answer is X4's, and the second question for a name is not
    /// searched for.
    #[test]
    fn what_was_found_is_not_searched_for_again() {
        const LONG: &[u8] = b"gateconnection_cluster_07_map_order";
        let row = ROWS as u64;
        let far = 1 << 40;
        let names: [(u64, &[u8]); 7] = [
            (far + 7, b"short"),
            (2 * far + 7, LONG),
            (3 * far + 7, b"other"),
            (3 * far + 8, b"same number"),
            (4 * far + 7, b"four"),
            (5 * far + 7, b"five"),
            (6 * far + 7, b"six"),
        ];
        assert!(names.iter().all(|(number, _)| number % row == 7 || number % row == 8));
        let assets = Assets::new(&names);
        let all = names.len() as u32;
        // Not there yet, then added: the search is X4's until it has found it.
        assert_eq!(assets.ask(2 * far + 7, LONG, 1), (NONE, 2 * far + 7, true));
        assert_eq!(assets.ask(2 * far + 7, LONG, all), (1, 2 * far + 7, true));
        assert_eq!(assets.ask(2 * far + 7, LONG, all), (1, 2 * far + 7, false));
        // A place behind the records that count is not looked at.
        assert_eq!(assets.ask(2 * far + 7, LONG, 1), (NONE, 2 * far + 7, true));
        // Another name with the number of one that is known: X4's way, and its number, every time.
        assert_eq!(assets.ask(3 * far + 7, b"other", all), (2, 3 * far + 7, true));
        assert_eq!(assets.ask(3 * far + 7, b"other", all), (2, 3 * far + 7, false));
        for _ in 0..2 {
            assert_eq!(assets.ask(3 * far + 7, b"same number", all), (3, 3 * far + 8, true));
        }
        // More names than a row has places: every answer stays X4's.
        for _ in 0..2 {
            for (place, &(number, name)) in names.iter().enumerate().filter(|(at, _)| *at != 3) {
                assert_eq!(assets.ask(number, name, all).0, place as u32);
            }
        }
        assert!(PUSHED.load(Relaxed) > 0);
        // Another table: nothing is known, and nothing of the old one is looked at.
        let next = Assets::new(&names[..2]);
        assert_eq!(next.ask(2 * far + 7, LONG, 2), (1, 2 * far + 7, true));
        assert_eq!(next.ask(2 * far + 7, LONG, 2), (1, 2 * far + 7, false));
        forget();
        assert_eq!(next.ask(2 * far + 7, LONG, 2), (1, 2 * far + 7, true));
        assert_eq!(UNLIKE.load(Relaxed), 0);
    }

    /// Off, nothing is taken over.
    #[test]
    fn off_nothing_is_taken_over() {
        assert!(!requested());
        step_begin(5);
        assert_eq!((TRIED.load(Relaxed), LAST.load(Relaxed)), (0, 0));
    }
}
