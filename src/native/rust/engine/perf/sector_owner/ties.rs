//! A SHIP THAT LIES IN A DOCK HAS THAT DOCK PROMISED ON EVERY PC, OR ON NONE (row 423, its second half). X4 ties a ship to the
//! dock it was promised, and the tie stays while the ship lies there, until it has flown out far enough. In an owned sector the
//! others put a ship that landed into its dock without one. MEASURED (the saves of ring25-dock-0586, step 15,700): of the ships
//! that lay in a dock of an owned sector, 91 of player 1's sectors and 46 of player 2's had that tie on their owner's PC alone,
//! and none on another PC alone.
//! Where the books of the docks are closed (`books`) a dock in which nobody lies is promised to nobody any longer, but one in
//! which a ship lies was left as it was. So the difference went on in the sector that was everybody's. There X4 frees a dock
//! without a tie as soon as its ship has left, and one with it when the ship is far enough away (READING, 0x5343b0), and a script
//! gets the ship's dock on one PC and none on the other. MEASURED (ring25-dock-0586): dock 1c214, with a ship in it as its sector
//! opened in 7,787, let go by the distance in 8,303 on the old owner's PC alone; three others did on both. That the tie was
//! missing on the other PC is INFERENCE from the saves. Nothing parted there; a station that gives the dock away meanwhile does
//! so on one PC alone.
//!
//! So in the step a sector is handed over, and in the one it opens where the two are one, each ship that lies in a dock is
//! compared with what its owner told of it (`told::dock`), and where that is the dock it lies in and it has no tie here, X4 makes
//! one. The tie alone: no event, no door, no word to a script, and with numbers of this PC's own (`granted::unheard`).
//! In `PERF_NOW`. The same on every PC: `sown_lq_asked`, ships in docks something was told of, above 0 says that this stands;
//! `sown_lq_sum`, made of them and of whether they have their dock; `sown_lq_lies`, those told to have the one they lie in;
//! `sown_lq_untold`, those nothing was told of. MEASURED (ring25-dock-0588): 292 were asked, none was tied, and the log did not
//! say whether there was none to tie or all had theirs. Each PC's own: `sown_lq_had`, ships that have the dock they lie in here
//! before anything is made; where `_lies` is above it, ties were missing. `sown_lq_tied`, ties made here, unlike says that
//! this was needed; `sown_lq_last` names them, `step:ship:dock`. Must stay 0: `sown_lq_left`, ships whose tie is another than was
//! told, or that X4 made none for; `sown_lq_left_last` names them, `step:ship:the dock told:the one it has here`, 0: none.
//! Not covered: a tie the owner did not have and this PC has. It is counted (`_left`), and no save showed one. A ship in a store
//! of many has none on any PC: `books` cuts it.
//! `X4MP_TEST_STORE_TIE` (test only, on one PC): in each of these steps every store is made the own of a ship that lies in it,
//! with `1` before the books are closed, which cuts that, and with `2` behind it: then it stays, and if the reading in `books`
//! is right the game parts when that ship wants out. `sown_lq_test`: the ties made so.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, image, lockstep, mem, net, registry};

use super::attention::runtime_of;
use super::berths::{self, DEFAULTS, DefaultsFn};
use super::events::count;
use super::lasts::Lasts;
use super::{books, granted, hangs, landed, leave, pilot, promised, told};

/// X4 ties two objects: one, its end of the tie, the other one's end, the other one. Null: it did not.
type TieFn = extern "C" fn(Address, Address, Address, Address) -> Address;
/// See `TieFn`.
const TIE: u32 = 0x3d_87e0;
/// It with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 1] =
    [(TIE, c"629e9c3f0e9fb642c395d0383b2dc974a06c2315bc6d19262f5987f09cb2924b")];
/// The end of the tie in what X4 knows of a ship's macro,
const SHIPS_END: usize = 0x1268;
/// and in what it knows of a dock's.
const DOCKS_END: usize = 0x598;

/// See `sown_lq_asked`,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// `sown_lq_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_lq_lies`,
static LIES: AtomicU64 = AtomicU64::new(0);
/// `sown_lq_had`,
static HAD: AtomicU64 = AtomicU64::new(0);
/// `sown_lq_untold`,
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_lq_tied`,
static TIED: AtomicU64 = AtomicU64::new(0);
/// `sown_lq_last`
static LAST: Lasts<3, 6> = Lasts::new();
/// `sown_lq_left`
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and `sown_lq_left_last`.
static LEFT_LAST: Lasts<4, 2> = Lasts::new();
/// See the head: the switch,
const TEST: &CStr = c"X4MP_TEST_STORE_TIE";
/// what it says, 0: nothing,
static TESTS: AtomicU64 = AtomicU64::new(0);
/// and `sown_lq_test`.
static TEST_MADE: AtomicU64 = AtomicU64::new(0);

/// What becomes of the tie of a ship that lies in a dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// Nothing is told of the ship: it stays as it is.
    Untold,
    /// It is as told.
    Right,
    /// It is missing here.
    Missing,
    /// It is another one than was told.
    Other,
}

/// See `Fate`. The ship lies in the dock `lies`, was `told` to have one promised, and has the dock `here`; 0: none.
pub(super) const fn fate(lies: u64, told: Option<u64>, here: u64) -> Fate {
    match told {
        None => Fate::Untold,
        Some(told) if told == lies && here == 0 => Fate::Missing,
        Some(told) if told == here || told != lies && here == 0 => Fate::Right,
        Some(_) => Fate::Other,
    }
}

/// One number of the step `tick`, the `ship`, the `dock` it lies in, and whether that one `is_its`. Added up they are in no order.
pub(super) fn mark(tick: u64, ship: u64, dock: u64, is_its: bool) -> u64 {
    lockstep::seed(0, tick, ship, dock, is_its as u64, 1)
}

/// X4's function is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM, &LIES, &HAD, &UNTOLD, &TIED, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    LEFT_LAST.clear();
    let mut text = [0; 4];
    let is_one = net::environment_variable(TEST, &mut text) == 1;
    TESTS.store(if is_one { u64::from(text[0].wrapping_sub(b'0')) } else { 0 }, Relaxed);
    TEST_MADE.store(0, Relaxed);
}

/// The live `ship` lies in the live `dock`: it is that ship's now. False: X4 did not, or one of the two has a tie already, as a
/// ship has that was promised a dock the others have no name for: it would have two.
fn tie(ship: Address, dock: Address) -> bool {
    let macro_of = |own: Address| own.offset(component::MACRO).load_plain::<Address>();
    let from = berths::function::<DefaultsFn>(DEFAULTS)(macro_of(ship)).offset(SHIPS_END);
    let to = berths::function::<landed::KindFn>(landed::KIND)(macro_of(dock)).offset(DOCKS_END);
    let (from, to) = (from.load_plain::<Address>(), to.load_plain::<Address>());
    let is_tied = promised::is_tied(ship) || !berths::of(landed::PROMISED, dock).is_null();
    if from.is_null() || to.is_null() || is_tied {
        return false;
    }
    let mut made = Address::NULL;
    granted::unheard(|| made = berths::function::<TieFn>(TIE)(ship, from, to, dock));
    !made.is_null()
}

/// Every PC, behind the books of the docks in the sector `key`, in the step it is handed over: the ships among `all`, runtime
/// IDs of what is there, that lie in a dock have the one that was told.
pub(super) fn as_told(all: &[Cell<u64>], key: u64) {
    let there = all.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for ship in there.filter(|&own| pilot::is_ship(own)) {
        let dock = hangs::parent_of(ship);
        if dock.is_null() || !berths::is_dock(dock) || books::is_store(dock) || berths::is_built_in(dock) {
            continue;
        }
        let (told, lies) = (told::dock(ship, key), runtime_of(dock));
        let here = promised::here(ship);
        let fate = fate(lies, told, here);
        if fate == Fate::Untold {
            count(&UNTOLD);
            continue;
        }
        count(&ASKED);
        LIES.fetch_add(u64::from(told == Some(lies)), Relaxed);
        HAD.fetch_add(u64::from(here == lies), Relaxed);
        let name = |own: Address| leave::key_by_all(runtime_of(own)).unwrap_or(0);
        let (tick, names) = (gate::tick(), [name(ship), name(dock)]);
        SUM.fetch_add(mark(tick, names[0], names[1], told == Some(lies)), Relaxed);
        match fate {
            Fate::Missing if tie(ship, dock) => {
                count(&TIED);
                LAST.add([tick, names[0], names[1]]);
            }
            Fate::Missing | Fate::Other => {
                count(&LEFT);
                let key = |runtime: u64| leave::key_by_all(runtime).unwrap_or(0);
                LEFT_LAST.add([tick, names[0], key(told.unwrap_or(0)), key(here)]);
            }
            Fate::Untold | Fate::Right => {}
        }
    }
}

/// For a test on one PC, `when` as the switch says it (see the head): the stores that ships among `all` lie in are theirs.
pub(super) fn test_stores(all: &[Cell<u64>], when: u64) {
    if TESTS.load(Relaxed) != when {
        return;
    }
    let there = all.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    for ship in there.filter(|&own| pilot::is_ship(own)) {
        let dock = hangs::parent_of(ship);
        if !dock.is_null() && berths::is_dock(dock) && books::is_store(dock) && tie(ship, dock) {
            count(&TEST_MADE);
        }
    }
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lq_asked", ASKED.load(Relaxed)).hex_u64("sown_lq_sum", SUM.load(Relaxed));
    row.u64("sown_lq_lies", LIES.load(Relaxed)).u64("sown_lq_had", HAD.load(Relaxed));
    row.u64("sown_lq_untold", UNTOLD.load(Relaxed)).u64("sown_lq_tied", TIED.load(Relaxed));
    LAST.field(row, "sown_lq_last");
    row.u64("sown_lq_left", LEFT.load(Relaxed));
    LEFT_LAST.field(row, "sown_lq_left_last");
    row.u64("sown_lq_test", TEST_MADE.load(Relaxed));
}
