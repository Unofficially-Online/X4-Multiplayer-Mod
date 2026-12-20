//! Fire inputs refused while live still set the record's trigger bits: the held state of the primary (0..3) and
//! secondary (4..7) fire inputs, cleared when SPACE leaves.
use x4::data::md;
use x4::image;

use super::c_api::*;
use super::types::{KIND_RANGE, KIND_STATE};

/// The fire states by latch: primary, primary at cursor, then secondary, secondary at cursor (-1: none).
const STATES: [i32; 8] = [0x18, 0x30, -1, -1, 0x19, 0x31, -1, -1];
/// The fire ranges by latch (-1: none).
const RANGES: [i32; 8] = [-1, -1, 0x11, 0x13, -1, -1, 0x12, 0x14];

/// pnat_fire_input(kind, id, held): the latch of this fire input set to held.
pub fn latch(kind: u32, id: i32, held: i32) {
    for i in 0..8 {
        let fire = if kind == KIND_STATE {
            STATES[i]
        } else if kind == KIND_RANGE {
            RANGES[i]
        } else {
            -1
        };
        if id == fire {
            let was = fire_held(i as u32) != 0;
            let next = held != 0;
            set_fire_held(i as u32, u8::from(next));
            if kind == KIND_STATE {
                source_note(i, next);
            } else if kind == KIND_RANGE && next != was {
                source_note(i & !2, next);
            }
        }
    }
}

/// The next fire source after a fire state, X4's trigger handler restated (pnat_fire_source_note): (cursor,
/// primary) from the state's latch (0, 1 primary, 4, 5 secondary; odd: AT_CURSOR), held, cursor and primary.
pub fn source_rule(latch: usize, held: bool, cursor: bool, primary: bool) -> (bool, bool) {
    // A primary state sets the trigger and, pressed, aims straight or at the cursor; FIRE_SECONDARY aims
    // straight unless the primary is held, its AT_CURSOR form pressed at the cursor unless the primary is held.
    let at_cursor = latch & 1 == 1;
    if latch < 4 {
        (if held { at_cursor } else { cursor }, held)
    } else if !primary && (!at_cursor || held) {
        (at_cursor, primary)
    } else {
        (cursor, primary)
    }
}

/// This PC's own fire source after a refused fire state by its latch (pnat_fire_source_note): nothing while
/// X4's fire lock of that trigger (primary, secondary) is set.
fn source_note(latch: usize, held: bool) {
    let base = base();
    if base.is_null() {
        return;
    }
    let Some(locks) = image::address_in(base, md::global::PLAYER_FIRE_LOCKS.rva).read::<[u8; 2]>() else {
        return;
    };
    if locks[usize::from(latch >= 4)] != 0 {
        return;
    }
    let was = fire_cursor() != 0;
    let (cursor, primary) = source_rule(latch, held, was, fire_primary() != 0);
    set_fire_cursor(u8::from(cursor));
    set_fire_primary(u8::from(primary));
    if cursor != was {
        if cursor { count_fire_at_cursor() } else { count_fire_straight() }
    }
}

/// pnat_fire_buttons: the record's trigger bits from the latches: bit 0 primary, bit 2 secondary.
pub fn buttons() -> u8 {
    let mut b = 0u8;
    for i in 0..4 {
        if fire_held(i) != 0 {
            b |= 1;
        }
    }
    for i in 4..8 {
        if fire_held(i) != 0 {
            b |= 4;
        }
    }
    b
}

#[cfg(test)]
/// The fire source, X4's trigger handler's rule.
mod tests {
    use super::source_rule;

    /// A stick or key press aims straight, a mouse press at the cursor; releases keep the source; a secondary
    /// press follows its own kind only while the primary trigger is up (latches 0, 1, 4, 5).
    #[test]
    fn stick_fire_aims_straight_mouse_fire_at_the_cursor() {
        assert_eq!(source_rule(0, true, true, false), (false, true));
        assert_eq!(source_rule(0, false, false, true), (false, false));
        assert_eq!(source_rule(1, true, false, false), (true, true));
        assert_eq!(source_rule(1, false, true, true), (true, false));
        assert_eq!(source_rule(4, true, true, false), (false, false));
        assert_eq!(source_rule(4, false, true, false), (false, false));
        assert_eq!(source_rule(4, true, true, true), (true, true));
        assert_eq!(source_rule(5, true, false, false), (true, false));
        assert_eq!(source_rule(5, false, false, false), (false, false));
        assert_eq!(source_rule(5, true, false, true), (false, true));
    }

    /// Analog fire triggers (`KIND_RANGE` 0x11..0x14, latches 2,3,6,7) map onto latches 0,1,4,5 (`i & !2`)
    /// so gamepad RT (`0x11` -> latch 2 -> 0) clears cursor aim just like key/stick primary (`0x18` -> 0).
    #[test]
    fn analog_trigger_latch_maps_to_straight_or_cursor_source() {
        assert_eq!(super::RANGES[2], 0x11);
        assert_eq!(source_rule(2 & !2, true, true, false), (false, true));
        assert_eq!(super::RANGES[3], 0x13);
        assert_eq!(source_rule(3 & !2, true, false, false), (true, true));
        assert_eq!(super::RANGES[6], 0x12);
        assert_eq!(source_rule(6 & !2, true, true, false), (false, false));
        assert_eq!(super::RANGES[7], 0x14);
        assert_eq!(source_rule(7 & !2, true, false, false), (true, false));
    }
}
