//! A range's mouse sensitivity from X4's ordered map in the input object, looked up as X4's sensitivity reader
//! does (a lower-bound walk of its tree), plus holding the first-person stick look sensitivities (0xd / 0xe)
//! at 1.0 during live play so `FirstPersonController::Move` (`0xd7ed80`) applies the same radial stick curve
//! on every client.
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use x4::Address;
use x4::data::{input, input_sensitivity_map, input_sensitivity_node};

use super::types::SENSITIVITY_STEPS;
use super::{input_object, read_pointer};

/// The two ranges on foot: turn, look up and down.
const FP_SENS_RANGES: [i32; 2] =
    [input::proposed::RANGE_FP_YAW as i32, input::proposed::RANGE_FP_PITCH as i32];
/// Whether the player's own value of each is kept.
static FP_SENS_SAVED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
/// The player's own values, as bits.
static FP_SENS_ORIG: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

/// The address of the float sensitivity field (`node + 0x20`) for `range`, or None when absent/unreadable.
fn sensitivity_slot(input_of: Address, range: i32) -> Option<Address> {
    let header = input_of.offset(input::proposed::SENSITIVITIES);
    let mut node = read_pointer(header.offset(input_sensitivity_map::proposed::ROOT.offset))?;
    let mut found = header;
    let mut steps = 0;
    while !node.is_null() && steps < SENSITIVITY_STEPS {
        let key = node.offset(input_sensitivity_node::proposed::RANGE.offset).read::<i32>()?;
        let next = if key < range {
            read_pointer(node.offset(input_sensitivity_node::proposed::RIGHT.offset))?
        } else {
            found = node;
            read_pointer(node.offset(input_sensitivity_node::proposed::LEFT.offset))?
        };
        node = next;
        steps += 1;
    }
    if found == header {
        return None;
    }
    let key = found.offset(input_sensitivity_node::proposed::RANGE.offset).read::<i32>()?;
    if key != range {
        return None;
    }
    Some(found.offset(input_sensitivity_node::proposed::SENSITIVITY.offset))
}

/// The mouse sensitivity of `range`; None when it is not in the map or unreadable (pfoot_sensitivity).
pub fn sensitivity(input_of: Address, range: i32) -> Option<f32> {
    sensitivity_slot(input_of, range)?.read::<f32>()
}

/// Pure state-machine step for holding FP stick sensitivity `slot_idx`: given the live value's bits,
/// saves the original value once if `!= 1.0f` and returns `Some(1.0f)` when the slot must be overwritten.
fn hold_fp_value(slot_idx: usize, val: f32) -> Option<f32> {
    if val.to_bits() != 1.0f32.to_bits() {
        if !FP_SENS_SAVED[slot_idx].swap(true, Ordering::AcqRel) {
            FP_SENS_ORIG[slot_idx].store(val.to_bits(), Ordering::Release);
        }
        return Some(1.0f32);
    }
    None
}

/// Pure state-machine step for restoring FP stick sensitivity `slot_idx`: returns the saved original
/// value once (clearing the saved flag) or `None` if never modified.
fn take_saved_fp_value(slot_idx: usize) -> Option<f32> {
    if FP_SENS_SAVED[slot_idx].swap(false, Ordering::AcqRel) {
        Some(f32::from_bits(FP_SENS_ORIG[slot_idx].load(Ordering::Acquire)))
    } else {
        None
    }
}

/// Holds `RANGE_FP_YAW` (0xd) and `RANGE_FP_PITCH` (0xe) at `1.0f` during live passes (if present in the
/// input object's sensitivity map), saving each client's original value once for restore on stop.
pub fn hold_fp_sensitivities_in(input_of: Address) {
    for (slot_idx, &range) in FP_SENS_RANGES.iter().enumerate() {
        let Some(field) = sensitivity_slot(input_of, range) else {
            continue;
        };
        let Some(val) = field.read::<f32>() else {
            continue;
        };
        if let Some(clamped) = hold_fp_value(slot_idx, val) {
            field.store_plain::<f32>(clamped);
        }
    }
}

/// Holds the running image's first-person stick look sensitivities at `1.0f` during live play.
pub fn hold_fp_sensitivities() {
    if let Some(input_of) = input_object() {
        hold_fp_sensitivities_in(input_of);
    }
}

/// Restores any first-person stick look sensitivities saved by `hold_fp_sensitivities_in`.
pub fn restore_fp_sensitivities_in(input_of: Address) {
    for (slot_idx, &range) in FP_SENS_RANGES.iter().enumerate() {
        let Some(orig) = take_saved_fp_value(slot_idx) else {
            continue;
        };
        if let Some(field) = sensitivity_slot(input_of, range) {
            field.store_plain::<f32>(orig);
        }
    }
}

/// Restores any saved first-person stick look sensitivities on session stop.
pub fn restore_fp_sensitivities() {
    if let Some(input_of) = input_object() {
        restore_fp_sensitivities_in(input_of);
    } else {
        for flag in &FP_SENS_SAVED {
            flag.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_and_restore_fp_stick_sensitivities() {
        // Reset state in case of repeated runs.
        for i in 0..2 {
            let _ = take_saved_fp_value(i);
        }
        assert_eq!(hold_fp_value(0, 1.0), None);
        assert_eq!(hold_fp_value(0, 1.75), Some(1.0));
        assert_eq!(hold_fp_value(1, 0.5), Some(1.0));
        // Mid-session menu drag to 2.25 re-clamps to 1.0 without overwriting the original 1.75.
        assert_eq!(hold_fp_value(0, 2.25), Some(1.0));
        assert_eq!(take_saved_fp_value(0), Some(1.75));
        assert_eq!(take_saved_fp_value(1), Some(0.5));
        assert_eq!(take_saved_fp_value(0), None);
    }
}
