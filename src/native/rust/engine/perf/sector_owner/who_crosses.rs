//! WHO IS ABOARD A SHIP THAT CROSSES OUT OF A SECTOR WITH AN OWNER, for the log of a test. Nothing is done about it.
//! MEASURED why (shipped95v-touch0 and heard495-0595v-touch0, both PCs' logs to the end): `sown_ki_aboard_sum` was unlike from the
//! row of 1,340 on, in one game with 83 and 82 lists put in order, in the other with 84 on both. 21 and 17 small ships had crossed
//! in those 60 steps, each with as many objects on both PCs, and no crossing of the 2,100 behind them made it unlike again. No row
//! said which ship it was, nor whose room.
//!
//! THE ROWS: `SECTOR_OWNER_PEOPLE` with `crosses` in place of `age`, in a full log, one for each such ship. `sector` is the key of
//! the sector it left, `crosses` its own, `at` the step, `lists` how many of its lists were put in order and `sum` what
//! `sown_ki_aboard_sum` has of it (`kids::crosses`). `all` is how many people are aboard, `words` how many of them go by one
//! PC's word (`persons::goes_by_a_word`), `lost` how many ships and people had no room so far, to be 0. Then the people as in a
//! look (`people_list::write`), as many as there is room for. Their state has `CROSSES`, and `WORD` for those of `words`.
//!
//! `PERF_NEXT` has `sown_wq_ships` and `_people`, the same on every PC whose log is full, and `_words` and `_lost`.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, registry};

use super::events::count;
use super::people_list::{self, Stands};
use super::{attention, leave, persons};

/// Ships that wait for the log, at most,
const SHIPS: usize = 128;
/// and people in them.
const PEOPLE: usize = 1 << 10;
/// So many people fit into a row.
const SHOWN: usize = 60;
/// A mark beside those of `people_list`: in a ship that crosses. With it a piece says what they are in.
pub(super) const CROSSES: u32 = 0x40;
/// Their place goes by one PC's word.
pub(super) const WORD: u32 = 0x80;

/// A ship that crossed.
#[derive(Clone, Copy, Default)]
pub(super) struct Crossed {
    /// The step, the keys of the ship and of the sector it left,
    pub(super) at: u64,
    pub(super) ship: u64,
    pub(super) sector: u64,
    /// its lists that were put in order, and one number of them,
    pub(super) lists: u64,
    pub(super) sum: u64,
    /// how many people are aboard, and how many of them go by a word;
    pub(super) all: u64,
    pub(super) words: u64,
    /// where they stand in `ABOARD`, and how many of them.
    pub(super) first: usize,
    pub(super) used: usize,
}

/// The ships,
static ALL: [Cell<Crossed>; SHIPS] = [const {
    Cell::new(Crossed { at: 0, ship: 0, sector: 0, lists: 0, sum: 0, all: 0, words: 0, first: 0, used: 0 })
}; SHIPS];
/// how many, and how many of them stand in the log.
static MADE: AtomicUsize = AtomicUsize::new(0);
/// See `MADE`.
static WRITTEN: AtomicUsize = AtomicUsize::new(0);
/// The people of these ships,
static ABOARD: [Cell<Stands>; PEOPLE] = [const { Cell::new(Stands::NONE) }; PEOPLE];
/// how many.
static USED: AtomicUsize = AtomicUsize::new(0);

/// Ships of this game,
static COUNT: AtomicU64 = AtomicU64::new(0);
/// the people in them,
static MANY: AtomicU64 = AtomicU64::new(0);
/// those who go by a word,
static WORDS: AtomicU64 = AtomicU64::new(0);
/// and ships and people there was no room for.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&MADE, &WRITTEN, &USED].into_iter().for_each(|own| own.store(0, Relaxed));
    [&COUNT, &MANY, &WORDS, &LOST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the live `ship`, which is or has in it the `objects`, has left `sector`, and `lists` of its lists were
/// put in order, with the number `sum`. Only a full log is told.
pub(super) fn crossed(ship: Address, sector: u64, objects: &[Cell<u64>], [lists, sum]: [u64; 2]) {
    if !people_list::is_full_log() {
        return;
    }
    if WRITTEN.load(Relaxed) == MADE.load(Relaxed) {
        [&MADE, &WRITTEN, &USED].into_iter().for_each(|own| own.store(0, Relaxed)); // all of them are in the log
    }
    let first = USED.load(Relaxed);
    let key = leave::key_by_all(attention::runtime_of(ship)).unwrap_or(0);
    let mut own = Crossed { at: gate::tick(), ship: key, sector, lists, sum, first, ..Crossed::default() };
    let live = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for person in live.filter(|&own| persons::is_person(own)) {
        own.all += 1;
        let by_word = persons::goes_by_a_word(person, sector);
        own.words += u64::from(by_word);
        let Some(to) = ABOARD.get(first + own.used).filter(|_| own.used < SHOWN) else {
            count(&LOST);
            continue;
        };
        let key = leave::key_by_all(attention::runtime_of(person)).unwrap_or(0);
        let mut stands = people_list::stands(person, key);
        stands.state |= CROSSES | if by_word { WORD } else { 0 };
        to.set(stands);
        own.used += 1;
    }
    count(&COUNT);
    MANY.fetch_add(own.all, Relaxed);
    WORDS.fetch_add(own.words, Relaxed);
    let made = MADE.load(Relaxed);
    match ALL.get(made) {
        Some(to) => {
            to.set(own);
            USED.store(first + own.used, Relaxed);
            MADE.store(made + 1, Relaxed);
        }
        None => count(&LOST),
    }
}

/// The row's beginning, about `own`.
pub(super) fn head(row: &mut Row<'_>, own: &Crossed, lost: u64) {
    row.key("sector").append_hex_u64(own.sector);
    row.key("crosses").append_hex_u64(own.ship);
    row.u64("at", own.at).u64("lists", own.lists).hex_u64("sum", own.sum);
    row.u64("all", own.all).u64("words", own.words).u64("lost", lost);
}

/// The next row for a full log: one ship. Nothing: there is none.
pub(super) fn next(row: &mut Row<'_>) {
    let at = WRITTEN.load(Relaxed);
    if at >= MADE.load(Relaxed) {
        return;
    }
    let own = ALL[at].get();
    head(row, &own, LOST.load(Relaxed));
    for person in &ABOARD[own.first..own.first + own.used] {
        people_list::write(row, person.get());
    }
    WRITTEN.store(at + 1, Relaxed);
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wq_ships", COUNT.load(Relaxed));
    row.u64("sown_wq_people", MANY.load(Relaxed));
    row.u64("sown_wq_words", WORDS.load(Relaxed));
    row.u64("sown_wq_lost", LOST.load(Relaxed));
}
