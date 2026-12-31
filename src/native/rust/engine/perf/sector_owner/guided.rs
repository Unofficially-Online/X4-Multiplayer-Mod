//! WHERE A GUIDED MISSILE IS, AND WHAT STEERS IT, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (find42f-three, kit 0542f, three players, all three logs) why: a guided missile was made in 2,833 under one key on
//! every PC, in a sector all of them worked out. 255 steps later it was 0.1 m elsewhere on one PC, and 0.3 m in 3,200; the ship it
//! flew at gave way to it, and in 3,207 the step check found that ship otherwise. The step check has no missile, and `steered`
//! has the last `BEFORE` steps before something was found: what made the missile another one lay long behind by then.
//! So every `EVERY` steps the log has a line for each guided missile with a pilot in a sector all PCs work out: `G`, its key, the
//! step, four letters each for how it flies, what is around it, what it is to do and its flight model (`steered::numbers`), and
//! one number for when it looked along its way last (`missiles`). The first line that is otherwise on a PC says within so many
//! steps when it began, and with which of the five.
//! Not here: a missile that nobody guides, which has no pilot (`grazes`).
//! `sown_gm_lines`: the lines, and `sown_gm_sum`: one number of them all: both the same on every PC, or a missile is not.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, lockstep};

use super::onward::Pilot;
use super::{asks, leave, missiles, steered, wings};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// The letter of the lines.
const LETTER: u8 = b'G';
/// From one look to the next, in steps.
const EVERY: u64 = 16;
/// So many missiles have a line, the first by their keys.
const MOST: usize = steered::SHIPS;

/// Lines,
static LINES: AtomicU64 = AtomicU64::new(0);
/// and one number of them all, in no order.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LINES, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Both the same on every PC.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_gm_lines", LINES.load(Relaxed));
    row.hex_u64("sown_gm_sum", SUM.load(Relaxed));
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    let manager = wings::manager();
    if !tick.is_multiple_of(EVERY) || !asks::wanted() || manager.is_null() {
        return;
    }
    pipe_path::before_lock(); // a pass at work writes what is read here
    let mut keys = [0; MOST];
    wake::each_agent(manager, |agent| {
        if let Some(key) = Some(agent).filter(|agent| !agent.is_null()).and_then(steered::near)
            && here(key).is_some()
        {
            steered::put(&mut keys, key);
        }
    });
    for key in keys.into_iter().take_while(|&key| key != 0) {
        let Some(own) = here(key) else { continue };
        let Some(pilot) = Pilot::of(own) else { continue };
        let [flies, sees, does, model, ..] = steered::numbers(&pilot, &mut [[0; MOST]; 2]);
        let parts = packed([flies, sees, does, model]);
        let looked = lockstep::mix(missiles::when_looked(own)) & 0xffff_ffff;
        asks::of_ship(LETTER, key, tick as u32, parts, looked);
        LINES.fetch_add(1, Relaxed);
        SUM.fetch_add(
            [key, tick, parts, looked].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own)),
            Relaxed,
        );
    }
}

/// The missile `key`, if it is one.
fn here(key: u64) -> Option<Address> {
    leave::here(key).filter(|&own| missiles::is_one(own))
}

/// Four letters of each of `numbers`, the first ones in front.
pub(super) fn packed(numbers: [u64; 4]) -> u64 {
    numbers.into_iter().fold(0, |all, own| all << 16 | own & 0xffff)
}
