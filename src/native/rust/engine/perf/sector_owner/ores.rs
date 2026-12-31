//! WHERE A MINER'S SCRIPT FINDS ORE: a witness, it changes no answer.
//! A miner's script asks X4 for the nearest rock with ore (`NEAREST`). X4 looks at the rocks that stand there and, where a player is
//! in the sector, at the cells of the fields, whose records say what rock would lie where and how much is in it. When the nearest is a
//! record X4 makes its rock then and there, with a shared number.
//! MEASURED (s2-0552h-07-battle3, 0552h, three players): in 7,358 player 1's PC alone made a rock in this way, for the mining
//! ship 5a6a9 in the open sector 9e573. PCs 2 and 3 made none, and the worlds parted. No log says what else lay there.
//! READING: how much is in a record depends on when this PC got the cell. A cell that is there when a resource area comes to life
//! draws for each record by its place, the area and the step; one that is filled later draws by the place alone. By the rule `near` a
//! PC has the cells around its own player long before the others get them. That this is what was unlike is INFERENCE.
//!
//! So before X4 answers, all records with ore in that sector are made into one number here, in no order. The question goes to the
//! questions a desync writes down (`DESYNC_PEOPLE_ASK`, kind 5): `of` the rock found, `question` how many such records and how far
//! X4 was to look, `answer` that number, `more` the sector's level on this PC and how much is in the rock. When the first row that is
//! unlike has another `answer`, the records were; when only `of` is, it was the rocks that stand there.
//! In `PERF_YOUNG`, the same on every PC while a game is in step: `sown_oe_asked`, and `sown_oe_found`, made of the rocks.
//! `sown_oe_sum`, made of those numbers: unlike in a game that goes on it is no fault by itself, for by the rule `near` the cells may
//! be unlike; it says so before anything parts by it. `sown_oe_full`: so many times there were more cells than are looked at, and
//! nothing was noted. What this costs, each PC's own: `sown_oe_us`, the time of all these looks at the records, and `sown_oe_most`,
//! that of the longest: each question goes over every cell there is, and where a player is in the sector X4 does so, too.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, region_entry, region_store};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, lockstep, os};

use super::events::count;
use super::wanted::x4s;
use super::{answers, attention, leave, local, looks, region_things, told};
use crate::determinism::attention::region_camera::{all_records, global_store};
use crate::determinism::scripts::radar::target_asks::people;
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// X4 looks for the nearest rock or wreck with ore: the sector; what it finds; the place; what that is measured from; how far, two
/// angles, three marks, of which class and ware. Where it put what it found.
pub(super) type NearestFn = extern "C" fn(
    Address,
    Address,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> Address;
/// Where that stands (9.00).
pub(super) const NEAREST: u32 = 0x78_80c0;
/// In a record: how much is in it.
const ORE: usize = 0x68;
/// Cells on X4's list, at most.
const MOST: usize = 1 << 13;
/// The random word's domain, "X4LORESN".
const DOMAIN: u64 = 0x5834_4c4f_5245_534e;

/// X4's list of cells, as it stands at a question; the frame thread's.
static CELLS: [Cell<usize>; MOST] = [const { Cell::new(0) }; MOST];
/// See the head.
static ASKED: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static FOUND: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static TICKS: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM, &FOUND, &FULL, &TICKS, &LONGEST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Records with ore: how many, and one number of where each lies and how much is in it, whatever order they come in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Lies {
    pub(super) many: u32,
    pub(super) sum: u64,
}

impl Lies {
    /// One more record, at `place` as it was laid, with `ore` in it.
    pub(super) fn sees(&mut self, place: [u32; 3], ore: u32) {
        if ore != 0 {
            let [x, y, z] = place.map(u64::from);
            self.many += 1;
            self.sum =
                self.sum.wrapping_add(lockstep::seed(DOMAIN, x << 32 | y, z << 32 | u64::from(ore), 0, 0, 0));
        }
    }
}

/// Those in the cells of `sector` on the list of X4's `store`. None: there are more cells than are looked at.
pub(super) fn lies(store: Address, is_there: impl Fn(Address) -> bool) -> Option<Lies> {
    let many = X4Lock::at(store.offset(region_store::proposed::LOCK)).plain(|| {
        let word = |at: usize| store.offset(at).load_plain::<usize>();
        let begin = word(region_store::proposed::ACTIVE_BEGIN);
        let many = word(region_store::proposed::ACTIVE_END).saturating_sub(begin) / size_of::<usize>();
        let all = CELLS.get(..many)?;
        let own = |i: usize| Address::new(begin).offset(i * size_of::<usize>()).load_plain::<usize>();
        all.iter().zip(0..).for_each(|(to, i)| to.set(own(i)));
        Some(many)
    })?;
    let mut lies = Lies::default();
    for cell in CELLS[..many].iter().map(|own| Address::new(own.get())) {
        // Under the cell's own lock, as X4's search: it may be emptied by then.
        all_records(cell, &is_there, |record| {
            lies.sees(record.load_plain::<[u32; 3]>(), record.offset(ORE).load_plain::<u32>());
        });
    }
    Some(lies)
}

/// A script asks for the nearest rock with ore in `sector`.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_nearest(
    sector: Address,
    found: Address,
    place: usize,
    space: usize,
    far: usize,
    up: usize,
    along: usize,
    first: usize,
    second: usize,
    third: usize,
    class: usize,
    ware: usize,
) -> Address {
    let looks = || {
        x4s::<NearestFn>(NEAREST)(
            sector, found, place, space, far, up, along, first, second, third, class, ware,
        )
    };
    let is_all = super::is_shared() && gate::on_frame_thread() && told::is_common();
    let store = global_store();
    if !is_all || answers::asking() || looks::is_checking() || sector.is_null() || store.is_null() {
        return looks();
    }
    let from = os::performance_counter();
    let lies = lies(store, |zone| local::sector_of(zone.value()) == Some(sector));
    took(os::performance_counter().wrapping_sub(from) as u64);
    let answer = looks();
    match lies {
        Some(lies) => note(sector, found, far as u32, lies),
        None => count(&FULL),
    }
    answer
}

/// One look at the records took so many `ticks`.
fn took(ticks: u64) {
    TICKS.fetch_add(ticks, Relaxed);
    LONGEST.fetch_max(ticks, Relaxed);
}

/// X4 has answered in `found`.
fn note(sector: Address, found: Address, far: u32, lies: Lies) {
    let rock = found.load_plain::<Address>();
    let (key, ore) = if rock.is_null() {
        (0, 0)
    } else {
        (leave::key_by_all(attention::runtime_of(rock)).unwrap_or(1), region_things::much_in(rock))
    };
    count(&ASKED);
    let tick = gate::tick();
    SUM.store(lockstep::seed(SUM.load(Relaxed), tick, lies.sum, lies.many.into(), 0, 0), Relaxed);
    FOUND.store(lockstep::seed(FOUND.load(Relaxed), tick, key, ore.into(), 0, 0), Relaxed);
    let level = sector.offset(component::ATTENTION.offset).load_plain::<u32>();
    let pair = |high: u32, low: u32| u64::from(high) << 32 | u64::from(low);
    people::asked(people::ORE, key, pair(lies.many, far), lies.sum, pair(level, ore));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_oe_asked", ASKED.load(Relaxed));
    row.hex_u64("sown_oe_sum", SUM.load(Relaxed));
    row.hex_u64("sown_oe_found", FOUND.load(Relaxed));
    row.u64("sown_oe_full", FULL.load(Relaxed));
    row.u64("sown_oe_us", qpc_to_us(TICKS.load(Relaxed), qpc_freq()));
    row.u64("sown_oe_most", qpc_to_us(LONGEST.load(Relaxed), qpc_freq()));
}
