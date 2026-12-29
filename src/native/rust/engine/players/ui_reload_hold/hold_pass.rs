//! Every pass from step 1 to the stop (C's uirh_pass): the hold in place and intact; a reload asked for is
//! counted.
use x4::CText;

use super::branch_swap::{original, patched, swap};
use super::state::STATE;

/// Not armed: nothing (true). The first pass puts the jump in, later ones check it is still ours; false with
/// `why` when either fails. A set reload flag is noted (first tick, passes) and left as X4's.
pub fn pass(tick: u64) -> bool {
    if STATE.armed.get() == 0 {
        return true;
    }
    if STATE.patched.get() != 0 {
        super::c_api::test_pass(tick);
    }
    if STATE.patched.get() == 0 {
        if !swap(original(), patched()) {
            STATE.why.set(CText::of(c"reload_hold_install"));
            return false;
        }
        STATE.patched.set(1);
    } else if STATE.site.get().read::<u64>() != Some(patched()) {
        STATE.why.set(CText::of(c"reload_hold_lost"));
        return false;
    }
    let flag = STATE.flag.get();
    if !flag.is_null() && flag.load_plain::<u8>() != 0 {
        if STATE.held.get() == 0 {
            STATE.held.set(1);
            STATE.first_tick.set(tick);
        }
        STATE.passes.set(STATE.passes.get().wrapping_add(1));
    }
    true
}
