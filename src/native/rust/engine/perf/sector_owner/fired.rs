//! A SHOT IN EVERYBODY'S SECTOR IS SHOT ON EVERY PC, in the same step and by the same gun (a witness for row 478). Where a sector
//! has an owner his guns shoot on his PC alone, and that is right. Where it has none a shot on one PC alone is a fault, and until now
//! nothing said so: the looks compare ships and guns, `held` and the others compare hits, and a beam that drills a rock moves
//! nothing that is compared.
//! MEASURED (row 478, vm2-day0593-1, a new world, both logs): from 36,020 to 37,400 no gun shot on one PC alone. From 37,407 on one
//! did on player 1's PC, three beams every 81 steps, and drilled a rock the other PC never hit. The game parted by the shared
//! number of the first beam. Both players were in a36, which had been everybody's since 36,190, and places, turning and the
//! random word were alike. Neither the gun, its ship nor what it was to drill stood in any row.
//!
//! Nothing is changed by this. In `PERF_NEXT`, all of it THE SAME ON EVERY PC: `sown_vq_shots`, shots in sectors that are
//! everybody's, and `sown_vq_sum`, made of the step, the gun and which shot of its volley it was; `sown_vq_began`, those of guns
//! that had been silent for `SILENT` seconds or longer, and `sown_vq_last`, the last of these: `step:ship or station:target`, 0
//! for what has no name here. UNLIKE WHILE THE SECTOR HAS NO OWNER IS RED, and the last ones say who. `sown_vq_nameless` counts
//! shots of guns that not every PC knows by name; they are in `_shots` and not in the sum.
//! Not covered: shots without a keyed word (`WEAPON_FIRE_RNG unmapped=`), and what lies in no sector, as on a super highway.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state, weapon};
use x4::{Address, Row, gate, lockstep, registry, tls};

use super::attention::runtime_of;
use super::events::count;
use super::lasts::Lasts;
use super::{Decides, decides, forts, leave, local};

/// In a gun: what aims and pulls the trigger for it, null: nothing;
const CONTROLLER: usize = 0x318;
/// in that, whom it aims at (own_snap/aims_of.h).
const TARGET: usize = 0x10;
/// A gun that has not shot for so many seconds begins anew.
const SILENT: f64 = 10.0;

/// See the head.
static SHOTS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static BEGAN: AtomicU64 = AtomicU64::new(0);
static NAMELESS: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<3, 6> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&SHOTS, &SUM, &BEGAN, &NAMELESS].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vq_shots", SHOTS.load(Relaxed)).hex_u64("sown_vq_sum", SUM.load(Relaxed));
    row.u64("sown_vq_began", BEGAN.load(Relaxed)).u64("sown_vq_nameless", NAMELESS.load(Relaxed));
    LAST.field(row, "sown_vq_last");
}

/// One number of the step `tick`: the gun with the key `gun` made the shot `shot` of its volley. Added up they are in no order.
pub(super) fn mark(tick: u64, gun: u64, shot: u64) -> u64 {
    lockstep::seed(0, tick, gun, shot, 0, 0)
}

/// A gun that shot at the game time `before`, below 0: never, and shoots `now` has been silent so long that this is a beginning.
pub(super) fn begins(before: f64, now: f64) -> bool {
    !(before >= 0.0 && now - before < SILENT)
}

/// The name of what the live `gun` aims at; None: nothing, nothing alive, or it has none.
fn target_of(gun: Address) -> Option<u64> {
    let held = |at: Address| at.read::<usize>().map(Address::new).filter(|own| !own.is_null());
    let target = held(held(gun.offset(CONTROLLER))?.offset(TARGET))?;
    // A player's trigger may have something else there: it counts only if X4 has that object under its number.
    let runtime = target.offset(component::RUNTIME_ID.offset).read::<u64>()?;
    registry::find(runtime).map(Address::of).filter(|&own| own == target)?;
    leave::key_by_all(runtime)
}

/// X4 is about to make the shot `shot` of the live `gun`, on the frame thread in a step all PCs run.
pub(crate) fn shot(gun: Address, shot: u64) {
    if !super::requested() {
        return;
    }
    let sector = local::sector_key(gun.value());
    if sector == 0 || decides(sector) != Decides::Everyone {
        return;
    }
    count(&SHOTS);
    let tick = gate::tick();
    match leave::key_by_all(runtime_of(gun)) {
        Some(key) => SUM.fetch_add(mark(tick, key, shot), Relaxed),
        None => NAMELESS.fetch_add(1, Relaxed),
    };
    let before = gun.offset(weapon::LAST_SHOT_TIME).load_plain::<f64>();
    if tls::block_load::<f64>(thread_state::GAME_TIME).is_some_and(|now| begins(before, now)) {
        count(&BEGAN);
        let ship = forts::holder_of(gun).and_then(|own| leave::key_by_all(runtime_of(own)));
        LAST.add([tick, ship.unwrap_or(0), target_of(gun).unwrap_or(0)]);
    }
}
