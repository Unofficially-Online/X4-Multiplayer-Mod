//! X4MP_V3_SCRIPTS=1 compares: what do the scripts change that the pass reads? There the pass is over before they
//! start, so whatever differs behind them is theirs, whether or not a wait would have caught it beside the pass.
//! Kept before and compared after, for 1,024 ships a step, the next ones in the next step: the agent (its two banks are
//! in it), its flight model, the front of its component and its weapon groups (a dogfight's start reads the active
//! ones; a missile has none, its words there mean nothing). And every pose the pass composed, by pipe_path's read
//! probe (rdp_*: rdp_parent under other parents, which waits beside the pass; rdp_pose under the same ones, which
//! nothing would have caught).
//! PATH_STAMP row: v3c_ships looked at, v3c_gone ships whose agent went away (waited for beside the pass), then per
//! part the changed words, offset:times:first step. A word the pass reads or writes has to be cured before 2 is used.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::navigation_agent;
use x4::{Address, Row, gate};

use crate::determinism::navigation::path_parallel::writes_probe;
use crate::perf::pipe_path::inputs_probe::{AGENT, AGENT_MODEL, MODEL, Part, SHIP, SHIPS, at};

/// Where a ship's weapon groups begin.
const GROUPS_AT: usize = 0x638;
/// Their words, up to the active ones.
const GROUPS: usize = (0x670 - GROUPS_AT) / 8;

/// The agents.
static AGENTS: Part<AGENT> = Part::new();
/// Their flight models.
static MODELS: Part<MODEL> = Part::new();
/// Their components' fronts.
static OBJECTS: Part<SHIP> = Part::new();
/// Their weapon groups: the two lists and which of each is active.
static GUNS: Part<GROUPS> = Part::new();
/// Ships looked at.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// Of those, the ones whose agent went away meanwhile.
static GONE: AtomicU64 = AtomicU64::new(0);

/// The place of ship `i` of `count` among the ones step `tick` looks at.
fn place(i: usize, count: usize, tick: u64) -> Option<usize> {
    if count <= SHIPS {
        return Some(i);
    }
    let first = (tick % count as u64) as usize * SHIPS % count;
    let place = (i + count - first) % count;
    (place < SHIPS).then_some(place)
}

/// This step's ships, by place.
fn each(mut see: impl FnMut(usize, Address)) {
    let (mut count, mut i) = (0, 0);
    writes_probe::each_agent(|_| count += 1);
    let tick = gate::tick();
    writes_probe::each_agent(|agent| {
        if let Some(place) = place(i, count, tick) {
            see(place, agent);
        }
        i += 1;
    });
}

/// The pass over, the scripts about to run (frame thread).
pub(super) fn before() {
    each(|place, agent| {
        AGENTS.keep(place, agent);
        MODELS.keep(place, at(agent, AGENT_MODEL));
        let ship = at(agent, navigation_agent::COMPONENT);
        OBJECTS.keep(place, ship);
        GUNS.keep(place, ship.offset(GROUPS_AT));
    });
}

/// The scripts have run.
pub(super) fn after() {
    let tick = gate::tick();
    each(|place, agent| {
        LOOKED.fetch_add(1, Relaxed);
        if AGENTS.replaced(place, agent) {
            GONE.fetch_add(1, Relaxed);
            return;
        }
        AGENTS.compare(place, agent, tick);
        MODELS.compare(place, at(agent, AGENT_MODEL), tick);
        let ship = at(agent, navigation_agent::COMPONENT);
        OBJECTS.compare(place, ship, tick);
        GUNS.compare(place, ship.offset(GROUPS_AT), tick);
    });
}

/// The lists.
pub(super) fn status(row: &mut Row<'_>) {
    row.u64("v3c_ships", LOOKED.load(Relaxed));
    row.u64("v3c_gone", GONE.load(Relaxed));
    AGENTS.list(row, "v3c_agent");
    MODELS.list(row, "v3c_model");
    OBJECTS.list(row, "v3c_ship");
    GUNS.list(row, "v3c_guns");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Few ships: all of them; many: as many as there is room for, each at its own place, all in turn.
    #[test]
    fn every_ship_has_its_turn() {
        assert_eq!((place(0, 3, 9), place(2, 3, 9)), (Some(0), Some(2)));
        const COUNT: usize = 2 * SHIPS + 100;
        let mut seen = [false; COUNT];
        for tick in 0..3 {
            let mut places = [false; SHIPS];
            for (i, seen) in seen.iter_mut().enumerate() {
                if let Some(at) = place(i, COUNT, tick) {
                    assert!(!core::mem::replace(&mut places[at], true));
                    *seen = true;
                }
            }
            assert!(places.iter().all(|&taken| taken));
        }
        assert!(seen.iter().all(|&seen| seen));
    }
}
