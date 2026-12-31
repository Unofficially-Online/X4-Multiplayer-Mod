//! A FAR SHIP WORKS OUT WHAT IT CAN DO ONCE IN 8 TO 10 SECONDS, by an event of its own (0x20f), whatever its sector does. While the
//! ships of a sector are told and not level yet (`missed`) that comes out otherwise on each PC: on the owner's the ship is some
//! steps further on, on the others it stands. X4 writes it into the one of its two places the next pass reads (0xea1d70, READING),
//! so the ship flies by it from there on; it is told nothing of it any more, and the first look finds it otherwise.
//! MEASURED in ten first looks of 0520's games that found many: of 414 ships 62 were otherwise in these parameters or in what the
//! autopilot goes by, and in nothing of how they flew. That it was this event is READING.
//! So what X4 worked out for such a ship is undone in the same event, behind the draw for the next one, which is the same on every
//! PC (`draw_keyed`): the place says again what the later of the other two says, and the ship can be as fast as that says. The near
//! ones have no such event; they wait by themselves (`anew::waits`).
//! ITS ENGINES ARE WORKED OUT WITH IT: X4 moves what each of them gives in a boost and in travel on to that moment and writes the
//! moment into it (0x54e110, 0x54e330, READING, found by share-sweep), and what is undone is the autopilot's alone. So behind the
//! event the engines had another time on the owner's PC until the ship's next one, which comes later than the look. MEASURED
//! (test-meets-0523 and -0524): six ships were otherwise in the engines' part and in nothing else, one of them the only one in the
//! first look of its sector, and a round was made for it; at the four first meetings of 0524 the owner's PC had undone 3 to 7 more
//! than the other. That these were among them is INFERENCE.
//! So X4 is not asked at all for such a ship (`is_spared`): the event's call goes through perf/v3_register/slots.rs, which asks
//! here first, and nothing has to be undone. The draw behind it is as before. Without that register, or for a ship that has
//! never had any, it goes on as told above, and its engines are not covered.
//! FROM WHEN: on the owner's PC from the step its ships are read for the last turn, on the others from the step the sector stands
//! for it, till all are level: some 40 to 80 steps, so a ship misses one of these at the most, and has the next as always.
//! WHAT IT COSTS: nothing while no sector is in that state, but a number that is read.
//! NOT COVERED: a ship that comes into another space works it out, too (0xea93a0), and one that has never had any keeps what it
//! got; X4 for Linux draws in another place, where nobody asks here.
//! A GAME SHOULD FIND: `sown_cu_spared` above 0 and `sown_cu_unmade` next to 0, each PC's own numbers, `sown_cu_able_since` alike on
//! every PC and next to 0, and no ship in a look's list for part 22 alone.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, navigation_controller, pathing_manager, sector};
use x4::{Address, Row, image};

use super::onward::Pilot;
use super::plan::NAMED_MAX;
use super::{PLAN, flies, kept, laid_out, leave, missed, paused, turns};

/// Where the sectors are in memory whose ships are told and not level, in rising order,
static STAND: [AtomicUsize; NAMED_MAX] = [const { AtomicUsize::new(0) }; NAMED_MAX];
/// and how many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Times this PC undid what a ship had worked out: its own number.
static UNMADE: AtomicU64 = AtomicU64::new(0);
/// Times X4 was not asked to work it out: this PC's own number, too.
static SPARED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    UNMADE.store(0, Relaxed);
    SPARED.store(0, Relaxed);
}

/// Between two steps, on every PC, behind all that changes it: which sectors these are.
pub(super) fn notes() {
    let mut all = [0; NAMED_MAX];
    let mut count = 0;
    if flies::may_close() {
        let named = |place: usize| PLAN.named(place).map(|(key, _)| (place, key));
        let told = (0..PLAN.count()).filter_map(named).filter(|&(place, key)| missed::is_told(place, key));
        let waits = |&key: &u64| !flies::has_ways(key) && flies::are_flown_on(key);
        let keys = told.map(|(_, key)| key).chain(turns::all_shut(false).filter(waits));
        for (to, own) in all.iter_mut().zip(keys.filter_map(leave::here)) {
            *to = own.value();
            count += 1;
        }
    }
    all[..count].sort_unstable();
    STAND.iter().zip(&all[..count]).for_each(|(to, &own)| to.store(own, Relaxed));
    COUNT.store(count, Relaxed);
}

/// The live `ship` is in one of these sectors.
fn waits(ship: Address) -> bool {
    let count = COUNT.load(Relaxed);
    let sectors = sector::global::VTABLE.rva;
    count != 0
        && !ship.is_null()
        && image::mapped(sectors)
        && paused::has(&STAND[..count], paused::sector_of(ship, image::address(sectors).value()))
}

/// In a step, in the event by which X4 is about to work out what the far ship of the live `controller` can do: it is left as it is
/// where the head says so.
pub(crate) fn is_spared(controller: Address) -> bool {
    if COUNT.load(Relaxed) == 0 || controller.is_null() {
        return false;
    }
    let [ship, agent] = [navigation_controller::OWNER, navigation_controller::AGENT]
        .map(|at| controller.offset(at).load_plain::<Address>());
    let is_so = waits(ship) && !agent.is_null() && kept::able_since(agent) > 0.0;
    SPARED.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// In a step, in the event by which X4 has just worked out what the far `ship` can do: undone where the head says so.
pub(crate) fn worked_out(ship: Address) {
    let index = pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva;
    if !waits(ship) || !image::mapped(index) {
        return;
    }
    let Some((pilot, _)) = Pilot::any(ship) else { return };
    let Some((_, own)) = kept::steered_by(pilot.agent) else { return };
    // One that works them out in its own Move did not do it here (0xea1d70).
    if own.offset(navigation_controller::PARAMS_ENABLED).load_plain::<u8>() != 0 {
        return;
    }
    if kept::unmade(pilot.agent, image::address(index).load_plain::<u32>() as usize & 1) {
        UNMADE.fetch_add(1, Relaxed);
        // As in `kept`: in a highway it is as fast as that says.
        if !laid_out::is_highway(ship.offset(component::PARENT.offset).load_plain::<Address>()) {
            kept::tops(ship, pilot.agent);
        }
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cu_unmade", UNMADE.load(Relaxed)).u64("sown_cu_spared", SPARED.load(Relaxed));
}
