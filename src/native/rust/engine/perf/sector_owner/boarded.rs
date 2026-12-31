//! Where somebody boards a ship or a station. X4 runs a boarding by one mission script, on every PC: it throws dice, counts
//! marines, and asks each time how much hull the target has, who is aboard, and from where a ship lets its pods go. In a
//! sector one PC works out for all, each PC would answer that from its own copy, and marines who win on one PC lose on the
//! other. (READING: X4's script Boarding; no game has shown it.)
//! So the sector a boarded ship is in counts as one with a player in it as soon as its pods have landed: its cluster is nobody's,
//! every PC works it out in full, and it is handed over before all others (`awaited`). The clusters next to it stay whose they
//! are. The marines cut through the hull meanwhile, and the fight inside waits for the hand-over (`boarding_pods`). When the
//! boarding is over the sector gets an owner again as after a player's leaving (`travel`). Until it is handed over a ship's word
//! to that script goes with the events (`values`).
//! It was so from the order on, and whoever boards waited for the hand-over: 209 and 402 steps to the pods (MEASURED,
//! board50-ways). What X4 does until the pods have landed its owner can work out: ships fly, pods fly, and who speaks to the
//! script is heard by all.
//! A boarding that starts while its sector is being opened for somebody else waits for that (`boarding_waits`).
//! NOT COVERED: a target that flies on into another owned sector is asked there until that one is handed over, too.
//! The sector of an abandoned ship somebody found is wanted in the same way (`found`).
//! X4 has a list of its boardings. A click makes one and a mission script ends it: the same on every PC in the same step.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{boarding_operation, operations_manager, order_registry};
use x4::{Address, Cell, Row, image, registry};

use super::{Decides, boarding_pods, decides, found, local, newer, order_lists};

/// Boardings looked at, at most; more stay as they are, on every PC the same ones.
pub(super) const MOST: usize = 8;

/// X4's phases of a boarding: from this one on all pods have landed,
const LANDED: u32 = 4;
/// in this one the marines cut through the hull; the fight inside comes behind it.
const INFILTRATION: u32 = 5;

/// The sectors of those that are boarded and whose pods have landed, by the last look.
static SECTORS: [Cell<u64>; MOST] = [const { Cell::new(0) }; MOST];
/// How many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// Steps with one of these, times the boardings: the same on every PC,
static STEPS: AtomicU64 = AtomicU64::new(0);
/// and the most at one time.
static LARGEST: AtomicU64 = AtomicU64::new(0);

/// X4's look into its registry: the registry, the number, 0: of any kind.
type FindFn = extern "C" fn(Address, u64, u32) -> Address;

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
}

/// The numbers in the vector at `list`.
pub(super) fn all_numbers(list: Address) -> impl Iterator<Item = u64> {
    let [first, last] = list.load_plain::<[usize; 2]>();
    let count = last.saturating_sub(first) / size_of::<u64>();
    (0..count).map(move |i| Address::new(first).offset(i * size_of::<u64>()).load_plain::<u64>())
}

/// The first `MOST` of them.
pub(super) fn numbers(list: Address) -> impl Iterator<Item = u64> {
    all_numbers(list).take(MOST)
}

/// X4's boarding `number`; None: it is over.
fn boarding(number: u64) -> Option<Address> {
    let all = Some(image::load_global(&order_registry::global::INSTANCE)).filter(|all| !all.is_null())?;
    let find = order_registry::proposed::function::LOOKUP.as_c_fn::<FindFn>();
    Some(find(all, number, 0)).filter(|own| !own.is_null())
}

/// The key of the sector in which the target of the boarding at `own` is, 0: it is between two; None: its target is gone.
fn place_of(own: Address) -> Option<u64> {
    let target = own.offset(boarding_operation::proposed::TARGET).load_plain::<u64>();
    registry::find(target).map(|target| local::sector_key(Address::of(target).value()))
}

/// See `place_of`; None: it is over, too.
pub(super) fn place(number: u64) -> Option<u64> {
    boarding(number).and_then(place_of)
}

/// A boarding in the phase `phase` whose target is in the sector `sector`: whether that is to be opened, and whether the fight
/// inside must wait for it.
pub(super) fn wants(phase: u32, sector: u64, decides: impl FnOnce(u64) -> Decides) -> [bool; 2] {
    let is_wanted = phase >= LANDED && sector != 0;
    [is_wanted, is_wanted && phase <= INFILTRATION && decides(sector) != Decides::Everyone]
}

/// Boarding `number` is one of those `look` sees.
pub(super) fn is_looked_at(number: u64) -> bool {
    let manager = image::load_global(&operations_manager::proposed::global::INSTANCE);
    !manager.is_null()
        && numbers(manager.offset(operations_manager::proposed::BOARDINGS)).any(|own| own == number)
}

/// Every PC after each step: where ships are being boarded now, and where one was found. And what `newer` and `order_lists` have
/// to tell.
pub(super) fn look() {
    newer::look();
    order_lists::look();
    found::look();
    let (mut used, mut fight) = (0, false);
    let manager = image::load_global(&operations_manager::proposed::global::INSTANCE);
    let list = || manager.offset(operations_manager::proposed::BOARDINGS);
    if !manager.is_null() {
        for own in numbers(list()).filter_map(boarding) {
            let phase = own.offset(boarding_operation::proposed::PHASE.offset).load_plain::<u32>();
            let Some(sector) = place_of(own) else { continue };
            let [is_wanted, waits] = wants(phase, sector, decides);
            if is_wanted {
                SECTORS[used].set(sector);
                used += 1;
            }
            fight |= waits;
        }
    }
    let flies_for = |pod: u64| {
        let has = |own: Address| {
            all_numbers(own.offset(boarding_operation::proposed::PODS)).any(|number| number == pod)
        };
        let mut all =
            Some(manager).filter(|own| !own.is_null()).into_iter().flat_map(|_| all_numbers(list()));
        all.find(|&number| boarding(number).is_some_and(has))
    };
    boarding_pods::look(flies_for, |number| boarding(number).is_some(), fight);
    USED.store(used, Relaxed);
    STEPS.fetch_add(used as u64, Relaxed);
    LARGEST.fetch_max(used as u64, Relaxed);
}

/// The sectors by the last look, one for each boarding whose pods have landed and each found ship.
pub(super) fn sectors() -> impl Iterator<Item = u64> {
    SECTORS[..USED.load(Relaxed)].iter().map(Cell::get).chain(found::sectors())
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bo_now", USED.load(Relaxed) as u64);
    row.u64("sown_bo_steps", STEPS.load(Relaxed));
    row.u64("sown_bo_most", LARGEST.load(Relaxed));
}
