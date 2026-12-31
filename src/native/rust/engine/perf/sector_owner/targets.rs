//! What a station of an owned sector is to have, worked out anew by every PC before X4 asks what it lacks.
//!
//! X4 keeps two lists of how much of each ware a container is to have, and a mark that they are still right. Whatever changes what
//! they are made of takes the mark away and leaves the lists; who asks for them next works them out. But the look at what a
//! station lacks (READING, 0x43ed20) asks for nothing: it takes the first list as it stands, right or not, or none. A ware for the
//! station's own drones and missiles that has a place there, and of which there is less than that, is noted with the second of the
//! look; one that has none is forgotten.
//!
//! In a sector with an owner the mark goes on one PC alone, where a hit or a drone changes something (`stock`). At a look all PCs
//! share, one had worked the lists out a moment ago and the other had old ones. MEASURED (row 13): what one PC had forgotten and
//! noted anew with the second of the next renewal, while the other kept that of the world's beginning or of the save, is what the
//! station's drones and missiles are made of, all in this one list. The short numbers in the log's rows, taken apart, say so: all
//! five wares (advanced composites, drone components, energy cells, missile components, smart chips) at two stations of
//! meet42-wrecks (0542), two of starts43-st and six of starts43-long-st (0543); the Terrans' three (energy cells, metallic
//! microlattice, silicon carbide) at 7bd48 of starts43-st; three at 24bbf of recorded game F and one at 29546 of C (0539). Prices
//! hang on that second to the end of the game: X4 forgets such a ware nearly never (once in 11,239 renewals), so nothing puts it
//! right again. That an old list is why is INFERENCE: no row says what stood in it.
//!
//! So before such a look every PC works the lists out, in the same step and from the same things (`anew`). It goes for a station
//! every PC has. Where every PC works the sector out it is done when the mark is gone, for the sector may have had an owner a
//! moment ago; X4 would do it a little later in the same look.
//!
//! `sown_ne_all`, how often in owned sectors, and `sown_ne_sum`, made of the steps, the stations and what came out: the same on
//! every PC. `sown_ne_old`: how often that was not what had stood there, and `sown_ne_none`: how often nothing had stood there,
//! where X4 would have forgotten all; `sown_ne_last`: the last such station. These are each PC's own; above 0 this was needed.
//! `sown_ne_ships`, the same on every PC: how many of `_all` were supply ships (`missing::passes_supplier`).
//! `sown_ne_us`, the time all of it took, and `sown_ne_most_us`, the most in one step: every common look with a newer time does
//! it, not only a renewal, and a script all PCs run may look at many stations in one step. Above 5,000 in a step it is too dear.
//! The money a station wants is made of these lists, so it is forgotten with them: a PC would else keep the sum of its old ones.
//! `X4MP_SECTOR_TARGETS=0` leaves it out, for the red game. Not covered: a list that is otherwise because what it is made of is
//! otherwise on the two PCs; then the sum tells.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, container, game_parameters};
use x4::{Address, Row, gate, image, lockstep, net, os};

use super::events::count;
use super::{insides, leave, local, missing, pilot, stock};
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// X4 works out how much of each ware a container is to have: the container, for how many seconds ahead, 1, 0.
type WorkOutFn = extern "C" fn(Address, f64, u8, i32) -> Address;

/// The switch.
const SWITCH: &core::ffi::CStr = c"X4MP_SECTOR_TARGETS";
/// Its 0: X4 takes the lists as they stand.
static IS_OFF: AtomicBool = AtomicBool::new(false);

/// Lists worked out for a station of an owned sector,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and what they, their stations and the steps come to, in any order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those that were not what had stood there,
static OLD: AtomicU64 = AtomicU64::new(0);
/// those of them where nothing had stood,
static NOTHING: AtomicU64 = AtomicU64::new(0);
/// and the last station with such a one.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Those worked out for a supply ship.
static SUPPLIERS: AtomicU64 = AtomicU64::new(0);
/// The time all of it took, in ticks of the clock,
static TICKS: AtomicU64 = AtomicU64::new(0);
/// that of the last step with any, and which step that was,
static NOW: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// and the most one step took.
static MOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &OLD, &NOTHING, &LAST, &SUPPLIERS, &TICKS, &NOW[0], &NOW[1], &MOST]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_OFF.store(text.get(..length) == Some(b"0"), Relaxed);
}

/// Whether the lists of a station are worked out before a look all PCs share: `is_owned`, its sector has an owner; `is_right`, X4
/// has its mark that they are right.
pub(super) const fn is_due(is_owned: bool, is_right: bool) -> bool {
    is_owned || !is_right
}

/// The first list of the live `station` as one short number; 0: there is none, or nothing in it.
fn stands(station: Address) -> u16 {
    insides::list_sum(0, station.offset(container::NEEDS).load_plain::<Address>())
}

/// Every PC, in the same step: X4 is about to look what the live `station`, which every PC has, lacks.
pub(super) fn anew(station: Address) {
    let mark = station.offset(container::NEEDS_CURRENT);
    let is_owned = local::owned(station.value());
    if IS_OFF.load(Relaxed) || !is_due(is_owned, mark.load_plain::<u8>() != 0) {
        return;
    }
    let settings = image::load_global(&game_parameters::global::INSTANCE);
    if settings.is_null() {
        return;
    }
    let ahead = settings.offset(game_parameters::proposed::NEEDS_HORIZON).load_plain::<f64>();
    let from = os::performance_counter();
    let before = stands(station);
    stock::forgets_targets(station);
    // It asks what the station has, and that would begin the look this is done for.
    missing::before_the_look(|| {
        container::proposed::function::FILL_RESOURCE_NEEDS.as_c_fn::<WorkOutFn>()(station, ahead, 1, 0);
    });
    took(gate::tick(), os::performance_counter().wrapping_sub(from) as u64);
    if !is_owned {
        return;
    }
    let runtime = station.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let (key, now) = (leave::key_of(runtime).unwrap_or(0), stands(station));
    count(&ALL);
    SUPPLIERS.fetch_add(pilot::is_ship(station).into(), Relaxed);
    SUM.fetch_add(lockstep::seed(0, gate::tick(), key, now.into(), 0, 0), Relaxed);
    if now != before {
        count(&OLD);
        NOTHING.fetch_add((before == 0).into(), Relaxed);
        LAST.store(key, Relaxed);
    }
}

/// Step `tick` spent so many `ticks` more on it.
fn took(tick: u64, ticks: u64) {
    let [sum, step] = &NOW;
    let before = [step.swap(tick, Relaxed), sum.load(Relaxed)];
    let all = in_step(before, tick, ticks);
    sum.store(all, Relaxed);
    TICKS.fetch_add(ticks, Relaxed);
    MOST.fetch_max(all, Relaxed);
}

/// What step `tick` has spent with `ticks` more, when `before` is the last step that spent any, and how much.
pub(super) const fn in_step([step, spent]: [u64; 2], tick: u64, ticks: u64) -> u64 {
    if step == tick { spent + ticks } else { ticks }
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ne_all", ALL.load(Relaxed));
    row.hex_u64("sown_ne_sum", SUM.load(Relaxed));
    row.u64("sown_ne_old", OLD.load(Relaxed));
    row.u64("sown_ne_none", NOTHING.load(Relaxed));
    row.hex_u64("sown_ne_last", LAST.load(Relaxed));
    row.u64("sown_ne_ships", SUPPLIERS.load(Relaxed));
    row.u64("sown_ne_us", qpc_to_us(TICKS.load(Relaxed), qpc_freq()));
    row.u64("sown_ne_most_us", qpc_to_us(MOST.load(Relaxed), qpc_freq()));
}
