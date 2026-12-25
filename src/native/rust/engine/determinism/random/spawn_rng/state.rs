//! What spawn RNG keeps: arming and stop on the UI thread; the scope's counters and the ring cursor are atomic
//! (Generate runs on any thread); the ring's rows are written by the thread that closes a scope.
use x4::{AtomicI32, AtomicI64, Cell};

use super::c_api::{JobFn, WordFn};
use super::types::{CallRow, RING};

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// 1 while scopes open (set at the arming, cleared at the stop).
    pub active: AtomicI32,
    /// 1 once armed (never cleared).
    pub armed: Cell<i32>,
    /// 1 while Generate's entry holds our jump.
    pub installed: Cell<i32>,
    /// 1 while StationGenerator::Generate and StationGenerator::ApplyLoadout hold our jumps.
    pub station_installed: Cell<i32>,
    /// 1 while U::ResourceArea::ResourceArea's entry holds our jump.
    pub resarea_installed: Cell<i32>,
    /// 1 while both MakeRealShip call sites hold our call rel32.
    pub mt_installed: Cell<i32>,
    /// 1 once the stop put X4's entry back.
    pub restored: Cell<i32>,
    /// KEY or OBSERVE.
    pub mode: Cell<i32>,
    /// X4's entry word.
    pub original_word: Cell<u64>,
    /// The entry word with our jump.
    pub patched_word: Cell<u64>,
    /// X4's StationGenerator::Generate entry word.
    pub station_original_word: Cell<u64>,
    /// StationGenerator::Generate entry word with our jump.
    pub station_patched_word: Cell<u64>,
    /// X4's StationGenerator::ApplyLoadout entry word.
    pub station_loadout_original_word: Cell<u64>,
    /// StationGenerator::ApplyLoadout entry word with our jump.
    pub station_loadout_patched_word: Cell<u64>,
    /// X4's GodProductionEntry::Spawn entry word.
    pub god_prod_original_word: Cell<u64>,
    /// GodProductionEntry::Spawn entry word with our jump.
    pub god_prod_patched_word: Cell<u64>,
    /// X4's GodStationEntry::Spawn entry word.
    pub god_station_original_word: Cell<u64>,
    /// GodStationEntry::Spawn entry word with our jump.
    pub god_station_patched_word: Cell<u64>,
    /// X4's ResourceArea constructor entry word.
    pub resarea_original_word: Cell<u64>,
    /// ResourceArea constructor entry word with our jump.
    pub resarea_patched_word: Cell<u64>,
    /// X4's MakeRealShip call site 1 (Zone::Move) original 8 bytes.
    pub mt_move_original_word: Cell<u64>,
    /// MakeRealShip call site 1 patched 8 bytes.
    pub mt_move_patched_word: Cell<u64>,
    /// X4's MakeRealShip call site 2 (direct helper) original 8 bytes.
    pub mt_direct_original_word: Cell<u64>,
    /// MakeRealShip call site 2 patched 8 bytes.
    pub mt_direct_patched_word: Cell<u64>,
    /// Scopes asked for while active.
    pub calls: AtomicI64,
    /// Scopes that wrote the key.
    pub keyed: AtomicI64,
    /// Calls without an explicit state.
    pub null: AtomicI64,
    /// Calls whose state could not be read.
    pub unreadable: AtomicI64,
    /// Unwound Generates and threads without a word (stop 110).
    pub failures: AtomicI64,
    /// Rows written (the next row's absolute index).
    pub cursor: AtomicI64,
    /// Calls before the admitted boot phase.
    pub boot_calls: AtomicI64,
    /// ResourceArea yield scopes asked for while active.
    pub resarea_calls: AtomicI64,
    /// MassTraffic MakeRealShip scopes asked for while active.
    pub mt_calls: AtomicI64,
    /// The last RING rows.
    pub ring: Cell<[CallRow; RING]>,
    /// The job lookup the rows print (set by gate.spawn_rng_row).
    pub job: Cell<Option<JobFn>>,
    /// Tests: the thread's word (None: X4's own).
    pub word_test: Cell<Option<WordFn>>,
}

/// The one state.
pub static STATE: State = State {
    active: AtomicI32::new(0),
    armed: Cell::new(0),
    installed: Cell::new(0),
    station_installed: Cell::new(0),
    resarea_installed: Cell::new(0),
    mt_installed: Cell::new(0),
    restored: Cell::new(0),
    mode: Cell::new(0),
    original_word: Cell::new(0),
    patched_word: Cell::new(0),
    station_original_word: Cell::new(0),
    station_patched_word: Cell::new(0),
    station_loadout_original_word: Cell::new(0),
    station_loadout_patched_word: Cell::new(0),
    god_prod_original_word: Cell::new(0),
    god_prod_patched_word: Cell::new(0),
    god_station_original_word: Cell::new(0),
    god_station_patched_word: Cell::new(0),
    resarea_original_word: Cell::new(0),
    resarea_patched_word: Cell::new(0),
    mt_move_original_word: Cell::new(0),
    mt_move_patched_word: Cell::new(0),
    mt_direct_original_word: Cell::new(0),
    mt_direct_patched_word: Cell::new(0),
    calls: AtomicI64::new(0),
    keyed: AtomicI64::new(0),
    null: AtomicI64::new(0),
    unreadable: AtomicI64::new(0),
    failures: AtomicI64::new(0),
    cursor: AtomicI64::new(0),
    boot_calls: AtomicI64::new(0),
    resarea_calls: AtomicI64::new(0),
    mt_calls: AtomicI64::new(0),
    ring: Cell::new([CallRow::ZERO; RING]),
    job: Cell::new(None),
    word_test: Cell::new(None),
};
