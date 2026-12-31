//! The CONTACT_ORIENT status row: armed, the mode, calls and flips per place, the keyed and ownerless pairs, the
//! last runtime-keyed owner, the agree digest, the stage (C: corient_status), and the pairs of two ownerless bodies with why they
//! are (`why_ownerless`; not in C).
use x4::{Ordering, Row};

use super::state::STATE;
use super::types::{OBSERVE, ON, REVERSE, SITES};

/// The mode's name.
fn mode_name() -> &'static str {
    match STATE.mode.get() {
        ON => "on",
        OBSERVE => "observe",
        REVERSE => "reverse",
        _ => "off",
    }
}

/// The row into `row` (begun and ended by the caller).
pub fn write_status(row: &mut Row<'_>) {
    let calls: [u64; SITES] = core::array::from_fn(|i| STATE.calls[i].load(Ordering::SeqCst) as u64);
    let flips: [u64; SITES] = core::array::from_fn(|i| STATE.flips[i].load(Ordering::SeqCst) as u64);
    row.int("installed", STATE.installed.raw());
    row.text("mode", mode_name());
    for (key, values) in [("calls", &calls), ("flips", &flips)] {
        row.key(key);
        for (i, value) in values.iter().enumerate() {
            if i != 0 {
                row.append_text("/");
            }
            row.append_u64(*value);
        }
    }
    row.u64("unkeyed", STATE.unkeyed.load(Ordering::SeqCst) as u64);
    row.u64("bodyid", STATE.bodyid.load(Ordering::SeqCst) as u64);
    row.key("last");
    row.append_hex_u64(STATE.last_owner.load(Ordering::SeqCst) as u64);
    row.append_text("/");
    row.append_hex_u64(STATE.last_vtable.load(Ordering::SeqCst) as u64);
    row.hex64("agree", STATE.agree.load(Ordering::SeqCst) as u64);
    row.int("restored", STATE.restored.raw());
    row.ctext("stage", STATE.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::SeqCst));
    row.u64("nobodys", STATE.nobodys.load(Ordering::SeqCst) as u64);
    row.u64("nobodys_why", STATE.nobodys_why.load(Ordering::SeqCst) as u64);
}
