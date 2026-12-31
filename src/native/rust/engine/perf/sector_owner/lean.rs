//! Who gets the sectors nobody is near, when one player's PC has more to do than the others' (`X4MP_SECTOR_LEAN=2:40`, the
//! host's, a test's; unset: as before).
//! Such sectors are dealt out by the number of their objects, so that each PC has as many (`travel::deal`). But a step waits for
//! the slowest PC, and what is around a player costs far more an object than what is far away. MEASURED on kit 0506 (busy
//! save, two idle players far apart, two games): the step takes 28 ms on one PC and 35 on the other, with 71 and 66 sectors.
//! With the switch the player in slot 2 is counted as if they had 40 of every 100 objects of the galaxy more, so others get those
//! sectors. What a player is alone near stays theirs. It is a fixed number, to MEASURE what another share is worth; a rule
//! for real games would need the time each PC takes, told to all in the same step.
//! Every PC deals alike: the switch is the host's, and the plan is the same.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, net};

use super::PLAN;
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_LEAN";

/// The player's slot (0: the switch is off).
static SLOT: AtomicU64 = AtomicU64::new(0);
/// So many of a hundred objects they are counted to have more.
static PERCENT: AtomicU64 = AtomicU64::new(0);

/// `text`: a slot, a colon, and one or two digits. Anything else is off.
pub(super) fn parse(text: &[u8]) -> Option<(u64, u64)> {
    let (&[slot @ b'1'..=b'8', b':'], digits) = text.split_first_chunk::<2>()? else { return None };
    let percent = super::plan::number(digits).filter(|_| digits.len() <= 2)?;
    Some((u64::from(slot - b'0'), percent))
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let (slot, percent) = text.get(..length).and_then(parse).unwrap_or((0, 0));
    SLOT.store(slot, Relaxed);
    PERCENT.store(percent, Relaxed);
}

/// The player in `slot` is counted to have `percent` of `all` more in `loads`, which begin with slot 1.
pub(super) fn add(loads: &mut [u64; PLAYERS_MAX], (slot, percent): (u64, u64), all: u64) {
    if let Some(load) = (slot as usize).checked_sub(1).and_then(|at| loads.get_mut(at)) {
        *load += all * percent / 100;
    }
}

/// The sectors are dealt out now, on every PC alike.
pub(super) fn add_to(loads: &mut [u64; PLAYERS_MAX]) {
    if SLOT.load(Relaxed) != 0 {
        let all = (0..PLAN.count()).map(|at| PLAN.objects(at)).sum();
        add(loads, (SLOT.load(Relaxed), PERCENT.load(Relaxed)), all);
    }
}

/// The part of the `PERF_NEWER` row: the switch, and the objects in each player's sectors, `slot:objects`; the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ln", SLOT.load(Relaxed)).u64("sown_ln_percent", PERCENT.load(Relaxed));
    row.key("sown_ln_objects");
    for slot in 1..=PLAYERS_MAX as u32 {
        let load = PLAN.load_of(slot);
        if load != 0 {
            row.append_uint(slot).append_char(b':').append_u64(load).append_char(b',');
        }
    }
}
