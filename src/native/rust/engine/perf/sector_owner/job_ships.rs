//! Ships X4 makes for its own jobs. Such a ship waits outside the world until a yard has built it, on a list of its job,
//! which every PC has. The yard's script takes it off that list when it is finished: X4 gives it its first orders then,
//! counts it among the job's ships, and from then on a script may claim it. In a sector with an owner that script runs on
//! the owner alone, so on the other PCs the ship stayed on the list for ever, and a mission's search for a free ship found
//! two on one PC and none on the other (MEASURED at step 1,202 of a game, two ships a yard had finished).
//! So every PC lets such a ship begin in the step that ends its build (`built`), before the yard's script hears of it: X4's
//! own call, with the job's own random word, which all PCs have alike. The script finds it done and goes on. A ship whose
//! build ended while the sector was everybody's, and whose script came to it when that had an owner already, is told
//! (`records`) and begins on every PC in the step of that record.
//! A ship somebody asked a job for is kept for them from the step on it begins in (`claims`). It stands on a second list, with
//! the time that ends the asking. The yard's script sets a
//! new time for a finished one: that is told, and every PC does it. The same goes for the orders of its job that a leader
//! has a ship begin anew, when that lies in no sector of this PC, or in one whose people it has told for the last time.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, thread_state};
use x4::{Address, Row, gate, image, mem, registry, tls};

use super::commands::{Runs, lies};
use super::events::count;
use super::records::{self, Numbers};
use super::{Decides, berths, built, claims, lacks, leaders, leave, local, trade, undone, values};

/// A waiting ship begins, or a ship gets its job's orders anew: nothing it looks at, the ship.
pub(super) type BeginFn = extern "C" fn(Address, Address);
/// The job a ship was made for, as the ship keeps it, also behind a claim: null, none.
type SourceFn = extern "C" fn(Address) -> Address;
/// Nobody asks for a ship any longer: the job, the ship's runtime ID. Not 0: somebody did.
type DropFn = extern "C" fn(Address, u64) -> u8;
/// Which ship an expression of a script names: the expression, where the answer goes, the frame, whether it says so when
/// there is none.
pub(super) type AskFn = extern "C" fn(Address, Address, usize, u8) -> Address;
/// Which time an expression names: the expression, the frame.
type TimeFn = extern "C" fn(Address, usize) -> f64;

/// See `BeginFn`: it begins,
pub(super) const BEGIN: u32 = 0xf0_cb30;
/// or gets the orders. `trade::sites` stands at the two jumps of X4's action.
pub(super) const ORDER: u32 = 0xf0_cc40;
/// See `SourceFn`,
const SOURCE: u32 = 0x7d_b4a0;
/// `DropFn`,
const DROP: u32 = 0xf0_7220;
/// `AskFn`: `trade::sites` stands where X4's action that sets the time asks for its ship,
pub(super) const ASK: u32 = 0xd1_e5f0;
/// and `TimeFn`.
const TIME: u32 = 0xcc_7ac0;
/// They with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 6] = [
    (BEGIN, c"09cd23d78fe8d8bcf0d2da68640454557506aeba9f16187f6d652930ff88c2cb"),
    (ORDER, c"5a42c2b7f837e9e85ec937f4e7a63637184e1813e46e1fd4d1e2b1893dbf7d92"),
    (SOURCE, c"8f4005a12e62ea26c6f79e2806e52397dfc0f0ed8c7c56e93c84b7a1e822d1e7"),
    (DROP, c"8c8cf39622f0ba36b2f0d10b9109656db2b68496bb3d99d04f3883bb6f75bcfb"),
    (ASK, c"46f1e3ed0f8794d2b9f2468ff6428b7b97974c96bb117f0794077f8c59726442"),
    (TIME, c"8bd5ac275c494c74a6c340b4927aa81d921d897e6b3e69da9e741335c0dbf18d"),
];

/// What a ship keeps of its job: the job.
const JOB: usize = 8;
/// A job: what it has in this game, which begins with its random word.
const STATE: usize = 0x528;
/// The orders its ships get, first and end. One without any has scripts begin at the pilot.
const GIVES: usize = 0x110;
/// That: the ships that are out, by their runtime IDs, first and end,
const OUT: usize = 0x18;
/// the ships that wait, by address, first and end,
const WAIT: usize = 0x30;
/// and the tree of those somebody asked for, by runtime ID.
const ASKED: usize = 0x90;
/// An entry of that tree: when the asking ends.
const UNTIL: usize = 0x38;
/// X4's action: from the expression for the ship to the one for the time.
const TO_TIME: usize = 0x10;

/// The second number of a record: the ship begins,
pub(super) const BEGINS: u64 = 1;
/// the asking for it ends at another time, the third number,
pub(super) const ENDS: u64 = 2;
/// or it gets the orders of its job anew.
pub(super) const ORDERS: u64 = 3;
/// What the book notes beside them: who leads a ship that has begun.
const LED: u64 = 4;

/// What this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Ships that began when their build was over, on every PC the same;
static BUILT: AtomicU64 = AtomicU64::new(0);
/// ships that began by a record, on every PC the same.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Times set by a record, on every PC the same.
static TIMES: AtomicU64 = AtomicU64::new(0);
/// Ships given the orders of their jobs by a record, on every PC the same.
static ORDERED: AtomicU64 = AtomicU64::new(0);
/// Records with nothing left to do, on every PC the same.
static VOID: AtomicU64 = AtomicU64::new(0);
/// What a PC has done with ships of jobs, as two numbers: the same on every PC.
pub(super) struct Book {
    /// The ships, and what was done with them.
    ships: AtomicU64,
    /// Their jobs then: the random word, and how many ships are out and wait.
    jobs: AtomicU64,
}

impl Book {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self { ships: AtomicU64::new(0), jobs: AtomicU64::new(0) }
    }

    /// The two numbers.
    pub(super) fn numbers(&self) -> [u64; 2] {
        [&self.ships, &self.jobs].map(|number| number.load(Relaxed))
    }

    /// `what` was done with the ship `key`, and `how`.
    pub(super) fn note(&self, key: u64, what: u64, how: u64) {
        self.ships.store(built::more(self.ships.load(Relaxed), key, what, how), Relaxed);
    }

    /// The ship at `ship` with the key `key` begins, if it waits on the list of the job that has `state`. X4 does it in
    /// `run`, which answers with the key of who leads the ship then, 0: nobody. X4 picks a leader with the job's random
    /// word, out of a list of ships: where that list differs, the word stands alike afterwards and the leader is another.
    /// False: the ship did not wait, whoever told it, and nothing is done.
    pub(super) fn begin(&self, state: Address, ship: Address, key: u64, run: impl FnOnce() -> u64) -> bool {
        if !waits(state, ship) {
            return false;
        }
        let leader = run();
        self.jobs.store(with_job(self.jobs.load(Relaxed), state), Relaxed);
        self.note(key, BEGINS, u64::from(!waits(state, ship)));
        self.note(key, LED, leader);
        true
    }

    /// Nothing any longer.
    fn clear(&self) {
        [&self.ships, &self.jobs].into_iter().for_each(|number| number.store(0, Relaxed));
    }
}

/// This PC's.
static BOOK: Book = Book::new();
/// Ships an owner's script found to have begun, on this PC.
static FOUND: AtomicU64 = AtomicU64::new(0);
/// Ships only this PC has: X4 does it at once, and nobody is told.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Told ships that are gone, on every PC the same.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Told ships only one PC lacks. More than 0: out of step.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// The records about a ship this PC has done last.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    MISSING.store(0, Relaxed);
    BOOK.clear();
    DID.clear();
}

/// X4's functions are the known ones. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// X4's function at the 9.00 address `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("job_ships: X4's own function")
}

/// The portable key of `ship`; None: it has none, or only this PC has it.
fn key_of(ship: Address) -> Option<u64> {
    ship.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_of)
}

/// What the live ship `ship` was made for: the job and what that has in this game. None: no job.
fn job_of(ship: Address) -> Option<(Address, Address)> {
    let some = |own: Address| Some(own).filter(|own| !own.is_null());
    let source = some(function::<SourceFn>(SOURCE)(ship))?;
    let job = some(source.offset(JOB).load_plain::<Address>())?;
    Some((job, some(job.offset(STATE).load_plain::<Address>())?))
}

/// The list at `at`: where it begins and how many it has.
pub(super) fn list(at: Address) -> (Address, usize) {
    let [first, end] = [at, at.offset(size_of::<usize>())].map(|own| own.load_plain::<usize>());
    (Address::new(first), end.saturating_sub(first) / size_of::<usize>())
}

/// The ship at `ship` waits on the list of the job that has `state`.
pub(super) fn waits(state: Address, ship: Address) -> bool {
    let (first, count) = list(state.offset(WAIT));
    (0..count).any(|i| first.offset(i * size_of::<usize>()).load_plain::<usize>() == ship.value())
}

/// `sum` with what a job has in `state`.
pub(super) fn with_job(sum: u64, state: Address) -> u64 {
    let [out, wait] = [OUT, WAIT].map(|at| list(state.offset(at)).1 as u64);
    built::more(sum, state.load_plain::<u64>(), out, wait)
}

/// Somebody asks the job that has `state` for the ship with this runtime ID.
pub(super) fn is_asked_for(state: Address, runtime: u64) -> bool {
    values::entry(state.offset(ASKED), runtime).is_some()
}

/// Somebody asks the job that has `state` for the ship with this runtime ID, and does so up to `until` now. False: nobody.
pub(super) fn set_end(state: Address, runtime: u64, until: f64) -> bool {
    let own = values::entry(state.offset(ASKED), runtime);
    if let Some(own) = own {
        own.offset(UNTIL).store_plain::<f64>(until);
    }
    own.is_some()
}

/// The time of the game.
fn now() -> Option<f64> {
    let block = tls::x4_block();
    (!block.is_null()).then(|| block.offset(thread_state::GAME_TIME).load_plain::<f64>())
}

/// What becomes of a script's call to let a ship begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Call {
    /// X4 does it: every PC's script calls, or only this PC has the ship.
    X4s,
    /// The owner tells it.
    Told,
    /// The ship has begun already, on every PC.
    Done,
}

/// See `Call`: of a script that is this PC's alone or not (`is_own`), for a ship that still waits here (`waits`) and that
/// every PC has or not (`has_key`).
pub(super) fn call(is_own: bool, waits: bool, has_key: bool) -> Call {
    match (is_own, waits, has_key) {
        (false, ..) | (true, true, false) => Call::X4s,
        (true, true, true) => Call::Told,
        (true, false, _) => Call::Done,
    }
}

/// Every PC, in the same step: the ship at `ship` with the key `key` begins, if it waits. X4 does it in `run`.
fn begin(ship: Address, key: u64, run: impl FnOnce()) -> bool {
    job_of(ship).is_some_and(|(_, state)| {
        let is_asked = is_asked_for(state, ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
        let begins = BOOK.begin(state, ship, key, || {
            run();
            leave::key_of(leaders::leader_id(ship)).unwrap_or(0)
        });
        if begins && is_asked {
            claims::keep(key);
        }
        begins
    })
}

/// Every PC, in the step of the record after which `slot` has done a stage for the object with this runtime ID, 0: a new
/// one. If that is a ship of a job, and finished, it begins, as the yard's script has it do.
pub(super) fn is_built(slot: Address, runtime: u64) {
    let is_ship = |own: &Address| {
        let is = own.component().and_then(|own| own.is_class(class_id::proposed::SHIP as i32));
        is == Some(true) && built::stands(*own)
    };
    let object = if runtime == 0 { None } else { registry::find(runtime).map(Address::of) };
    let Some((ship, key)) = object.filter(is_ship).and_then(|ship| Some((ship, key_of(ship)?))) else {
        return;
    };
    let has_begun = begin(ship, key, || {
        berths::as_its_script(slot, key, || {
            function::<BeginFn>(BEGIN)(Address::NULL, ship);
            0
        });
    });
    BUILT.fetch_add(u64::from(has_begun), Relaxed);
}

/// The owner tells what its script does with the ship `key`.
fn tell(key: u64, what: u64, until: u64) {
    if records::tell(records::JOB_SHIP, &[key, what, until, 0, 0, 0, 0, gate::tick()]) {
        count(&TOLD);
    }
}

/// A script lets the waiting ship at `ship` begin.
pub(super) extern "C" fn on_begin(engine: Address, ship: Address) {
    if trade::muted() {
        return; // the owner's script does it, and tells
    }
    let is_own = trade::script().is_some();
    let waits = !is_own || job_of(ship).is_some_and(|(_, state)| waits(state, ship));
    let key = if is_own { key_of(ship) } else { None };
    match (call(is_own, waits, key.is_some()), key) {
        (Call::Done, _) => count(&FOUND),
        (Call::Told, Some(key)) => tell(key, BEGINS, 0),
        _ => {
            STRANGERS.fetch_add(u64::from(is_own), Relaxed);
            function::<BeginFn>(BEGIN)(engine, ship);
        }
    }
}

/// A script gives the ship at `ship` the orders of its job anew.
pub(super) extern "C" fn on_order(engine: Address, ship: Address) {
    if trade::muted() {
        return; // as above
    }
    // What a ship in this PC's own sector does is told as everything there (`turns`).
    let is_far =
        trade::script().is_some() && lies(Runs::Here, local::sector_key(ship.value())) != Decides::Here;
    match key_of(ship).filter(|_| is_far) {
        Some(key) => tell(key, ORDERS, 0),
        None => {
            STRANGERS.fetch_add(u64::from(is_far), Relaxed);
            function::<BeginFn>(ORDER)(engine, ship);
        }
    }
}

/// X4's action that sets the time asks which ship the expression at `expression` names.
pub(super) extern "C" fn on_ask(expression: Address, to: Address, frame: usize, says: u8) -> Address {
    let answer = function::<AskFn>(ASK)(expression, to, frame, says);
    let ship = to.load_plain::<Address>();
    let (is_muted, is_own) = (trade::muted(), trade::script().is_some());
    if ship.is_null() || !is_muted && !is_own {
        return answer;
    }
    if !is_muted {
        let Some(key) = key_of(ship) else {
            count(&STRANGERS);
            return answer;
        };
        let until = function::<TimeFn>(TIME)(expression.offset(TO_TIME), frame);
        tell(key, ENDS, until.to_bits());
    }
    to.store_plain::<Address>(Address::NULL); // X4 does nothing without a ship
    answer
}

/// Every PC, in the record's step.
pub(super) fn go(teller: u32, kind: u8, numbers: &Numbers) {
    let [key, what, until, ..] = *numbers;
    let Some(ship) = lacks::object(&DID, (teller, kind, numbers), [&GONE, &MISSING]) else {
        return;
    };
    let x4s = |how: u32| {
        built::with_word(key, what, || {
            function::<BeginFn>(how)(Address::NULL, ship);
            0
        });
    };
    let is_done = match what {
        BEGINS => begin(ship, key, || x4s(BEGIN)),
        ENDS => ends(ship, f64::from_bits(until)),
        _ => job_of(ship).map(|(job, _)| orders(key, ship, job, || x4s(ORDER))).is_some(),
    };
    if what != BEGINS {
        BOOK.note(key, what ^ until, u64::from(is_done));
    }
    count(match what {
        _ if !is_done => &VOID,
        BEGINS => &LATE,
        ENDS => &TIMES,
        _ => &ORDERED,
    });
}

/// X4 gives the ship at `ship`, whose key is `key`, the orders of its `job` anew in `run`.
fn orders(key: u64, ship: Address, job: Address, run: impl FnOnce()) {
    run();
    let [first, end] = job.offset(GIVES).load_plain::<[usize; 2]>();
    if first != end {
        undone::ordered(key, ship);
    }
}

/// The asking for the ship at `ship` ends at `until`, as X4's action does it: at once, when that is over.
fn ends(ship: Address, until: f64) -> bool {
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    job_of(ship).is_some_and(|(job, state)| {
        if now().is_some_and(|now| until <= now) {
            function::<DropFn>(DROP)(job, runtime) != 0
        } else {
            set_end(state, runtime, until)
        }
    })
}

/// The part of the PERF_REST row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_js_built", BUILT.load(Relaxed));
    row.u64("sown_js_late", LATE.load(Relaxed));
    row.u64("sown_js_times", TIMES.load(Relaxed));
    row.u64("sown_js_orders", ORDERED.load(Relaxed));
    row.u64("sown_js_void", VOID.load(Relaxed));
    let [ships, jobs] = BOOK.numbers();
    row.hex64("sown_js_sum", ships);
    row.hex64("sown_js_jobs", jobs);
    row.u64("sown_js_told", TOLD.load(Relaxed));
    row.u64("sown_js_found", FOUND.load(Relaxed));
    row.u64("sown_js_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_js_gone", GONE.load(Relaxed));
    row.u64("sown_js_missing", MISSING.load(Relaxed));
}
