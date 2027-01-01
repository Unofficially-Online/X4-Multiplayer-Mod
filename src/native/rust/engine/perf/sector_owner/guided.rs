//! WHERE A GUIDED MISSILE IS, AND WHAT STEERS IT, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (find42f-three, kit 0542f, three players, all three logs) why: a guided missile was made in 2,833 under one key on
//! every PC, in a sector all of them worked out. 255 steps later it was 0.1 m elsewhere on one PC, and 0.3 m in 3,200; the ship it
//! flew at gave way to it, and in 3,207 the step check found that ship otherwise. The step check has no missile, and `steered`
//! has the last `BEFORE` steps before something was found: what made the missile another one lay long behind by then.
//! So every `EVERY` steps the log has a line for each guided missile with a pilot in a sector all PCs work out: `G`, its key, the
//! step, four letters each for how it flies, what is around it, what it is to do and its flight model (`steered::numbers`), and
//! one number for when it looked along its way last (`missiles`). The first line that is otherwise on a PC says within so many
//! steps when it began, and with which of the five.
//! Not here: a missile that nobody guides, which has no pilot (`grazes`); and one in a sector that was handed over and flies until
//! it opens (`flies`): that has its owner still, and what is otherwise there parts nothing. MEASURED (7 games, 1,440 to 2,096):
//! 45 missiles had one line each from there, unlike in how they fly, and each ended in the same step on both PCs.
//! WHAT IT IS TO DO AND ITS FLIGHT MODEL ARE EACH PC'S OWN, whatever the missile does. MEASURED (45 games with such lines, kits 0565
//! to 0595v, two PCs each): the third number was unlike in all 45, in 34 of them in every line, the fourth in 43. In 33 of them how
//! they flew and what was around them was alike in every line. Which of the words make the two so is not known.
//! `sown_gm_lines`: the lines, and `sown_gm_sum`: one number of them all but for these two (`counts`): both the same on every PC, or
//! a missile is not.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, lockstep};

use super::onward::Pilot;
use super::{asks, leave, local, missiles, owner_now, steered, wings};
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

/// Every guided missile with a pilot in a sector without an owner, and its key, in the order of these.
pub(super) fn all() -> impl Iterator<Item = (u64, Address)> {
    let (manager, mut keys) = (wings::manager(), [0; MOST]);
    if !manager.is_null() {
        pipe_path::before_lock(); // a pass at work writes what is read here
        wake::each_agent(manager, |agent| {
            if let Some(key) = Some(agent).filter(|agent| !agent.is_null()).and_then(steered::near)
                && here(key).is_some()
            {
                steered::put(&mut keys, key);
            }
        });
    }
    let is_nobodys = |own: Address| owner_now(local::sector_key(own.value())) == 0;
    let there =
        keys.into_iter().take_while(|&key| key != 0).filter_map(|key| here(key).map(|own| (key, own)));
    there.filter(move |own| is_nobodys(own.1))
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !tick.is_multiple_of(EVERY) || !asks::wanted() {
        return;
    }
    for (key, own) in all() {
        let Some(pilot) = Pilot::of(own) else { continue };
        let [flies, sees, does, model, ..] = steered::numbers(&pilot, &mut [[0; MOST]; 2]);
        let parts = packed([flies, sees, does, model]);
        let looked = lockstep::mix(missiles::when_looked(own)) & 0xffff_ffff;
        asks::of_ship(LETTER, key, tick as u32, parts, looked);
        LINES.fetch_add(1, Relaxed);
        SUM.fetch_add(
            [key, tick, counts(parts), looked].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own)),
            Relaxed,
        );
    }
}

/// The missile `key`, if it is one.
fn here(key: u64) -> Option<Address> {
    leave::here(key).filter(|&own| missiles::is_one(own))
}

/// What is the same on every PC of the numbers `packed` has: how it flies and what is around it.
pub(super) const fn counts(packed: u64) -> u64 {
    packed >> 32
}

/// Four letters of each of `numbers`, the first ones in front.
pub(super) fn packed(numbers: [u64; 4]) -> u64 {
    numbers.into_iter().fold(0, |all, own| all << 16 | own & 0xffff)
}
