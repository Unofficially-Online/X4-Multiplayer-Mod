//! The scanned sectors marked for gravidar_wide's zone sort (C's gscan_marks, gscan_arm): the pass reads the zone
//! groups only for the players' entries and the turn's sectors from the cursor.
use x4::data::gravidar;
use x4::{Address, gate};

use super::super::gravidar_turn;
use super::c_api::{
    run_pin_ok, scan_marks_install, schedule_cursor, schedule_divisor, schedule_ready, schedule_slot,
    schedule_step,
};
use super::sectors_find::find_indices;
use super::state::STATE;
use super::types::MAX;

/// Resolve the active radar turn divisor (`10`, `20`, or `40`), verifying that `gravidar_turn`'s live shift
/// divisor, `ai_sched_divisor`, and `ai_sched_step(count)` all agree. Returns `None` on any mismatch so the
/// caller fails closed to sorting every sector.
pub(super) fn verified_divisor(
    count: u64,
    turn_divisor: u32,
    sched_divisor: u64,
    sched_step: u64,
) -> Option<u32> {
    if turn_divisor == 0 || u64::from(turn_divisor) != sched_divisor {
        return None;
    }
    if gravidar_turn::step_for(count, turn_divisor) != sched_step {
        return None;
    }
    Some(turn_divisor)
}

/// Mark the sectors scanned in one pass at `divisor` (`10`, `20`, or `40`) starting from `cursor`, plus
/// player 1's sector `own` and any extra players' sectors `others`. Returns the number of marked sectors.
pub(super) fn mark_turn(marks: &mut [u8], mut cursor: u64, divisor: u32, own: u64, others: &[u64]) -> u64 {
    let count = marks.len() as u64;
    marks.fill(0);
    // Run's turn: an entry past the list is skipped.
    let mut left = gravidar_turn::step_for(count, divisor);
    while left != 0 {
        if cursor < count {
            marks[cursor as usize] = 1;
        }
        cursor = if cursor + 1 < count { cursor + 1 } else { 0 };
        left -= 1;
    }
    if own < count {
        marks[own as usize] = 1;
    }
    for &other in others {
        if other < count {
            marks[other as usize] = 1;
        }
    }
    marks.iter().map(|&mark| u64::from(mark)).sum()
}

/// The sectors this step's pass scans marked 1 in `marks` (one byte per sector of the worker's list): 1 when marked,
/// 0 when the zone sort keeps X4's whole order (not armed, or the AI schedule's sample is not this step's, or the
/// active turn divisor disagrees with the round-robin model).
pub fn write_marks(worker: Address, marks: &mut [u8]) -> i32 {
    let count = marks.len();
    if !STATE.scan_on.is_set() {
        return 0;
    }
    let slot = schedule_slot();
    let cursor_read =
        if count != 0 && schedule_ready(worker) && !slot.is_null() { slot.read::<u64>() } else { None };
    let Some(cursor) = cursor_read.filter(|&cursor| cursor == schedule_cursor()) else {
        STATE.scan_all.bump();
        return 0;
    };
    let count_u64 = count as u64;
    let Some(divisor) = verified_divisor(
        count_u64,
        gravidar_turn::active_divisor(),
        schedule_divisor(),
        schedule_step(count_u64),
    ) else {
        STATE.scan_all.bump();
        return 0;
    };
    let mut others = [0u64; MAX];
    let n = if STATE.installed.is_set() { find_indices(worker, &mut others, false).0 } else { 0 };
    let own = worker.offset(gravidar::PLAYER_SECTOR_INDEX).load_plain::<u64>();
    let sorted = mark_turn(marks, cursor, divisor, own, &others[..n]);
    STATE.scan_steps.bump();
    STATE.scan_sorted.set(STATE.scan_sorted.get().wrapping_add(sorted));
    1
}

/// gate.gravidar_scanned(): on the UI thread before the first frame, Run pinned: the marks handed to gravidar_wide.
pub fn write_marks_armed() -> bool {
    if !gate::active() || gate::tick() != 0 || !gate::on_frame_thread() || !run_pin_ok() {
        return false;
    }
    STATE.scan_on.set(true);
    scan_marks_install();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exact simulation of `Gravidar::Run` (`0x10aefd5..0x10af119`): sectors visited by the turn loop
    /// using X4's `mul 0xcccccccccccccccd; shr rsi, shift; max(1)` step count, plus `own` and `others`.
    fn run_expected_marks(expected: &mut [u8], mut cursor: u64, shift: u8, own: u64, others: &[u64]) {
        expected.fill(0);
        let count_u64 = expected.len() as u64;
        let high = ((u128::from(count_u64) * 0xcccc_cccc_cccc_cccd_u128) >> 64) as u64;
        let step = (high >> shift).max(1);
        for _ in 0..step {
            if cursor < count_u64 {
                expected[cursor as usize] = 1;
            }
            cursor = if cursor + 1 < count_u64 { cursor + 1 } else { 0 };
        }
        if own < count_u64 {
            expected[own as usize] = 1;
        }
        for &other in others {
            if other < count_u64 {
                expected[other as usize] = 1;
            }
        }
    }

    #[test]
    fn gravidar_scanned_and_turn_agree_identically_at_divisors_10_20_and_40() {
        let mut marks_buf = [0u8; 300];
        let mut expected_buf = [0u8; 300];
        for &(divisor, shift) in &[(10u32, 3u8), (20, 4), (40, 5)] {
            assert_eq!(gravidar_turn::divisor_of(shift), divisor);
            for &count in &[1usize, 9, 10, 19, 20, 25, 39, 40, 41, 152, 153, 300] {
                let step = gravidar_turn::step_for(count as u64, divisor);
                assert_eq!(verified_divisor(count as u64, divisor, u64::from(divisor), step), Some(divisor));
                for &cursor in
                    &[0u64, 1, (count / 2) as u64, count.saturating_sub(1) as u64, count as u64 + 5]
                {
                    let own = (count / 3) as u64;
                    let others = [(count * 2 / 3) as u64, u64::MAX];
                    let marks = &mut marks_buf[..count];
                    marks.fill(0xaa);
                    let expected = &mut expected_buf[..count];
                    let sorted = mark_turn(marks, cursor, divisor, own, &others);
                    run_expected_marks(expected, cursor, shift, own, &others);
                    assert_eq!(
                        marks, expected,
                        "marks mismatch for divisor={divisor} count={count} cursor={cursor}"
                    );
                    let expected_sum: u64 = expected.iter().map(|&b| u64::from(b)).sum();
                    assert_eq!(sorted, expected_sum);
                }
            }
        }
    }

    #[test]
    fn verified_divisor_fails_closed_on_turn_schedule_mismatch() {
        // Active turn divisor 20 vs stale schedule divisor 10 must fail closed (sort all).
        assert_eq!(verified_divisor(152, 20, 10, 15), None);
        // Active turn divisor 40 vs stale schedule divisor 20 must fail closed.
        assert_eq!(verified_divisor(152, 40, 20, 7), None);
        // Unknown/zero turn divisor must fail closed.
        assert_eq!(verified_divisor(152, 0, 10, 15), None);
        // Step arithmetic disagreement must fail closed.
        assert_eq!(verified_divisor(152, 20, 20, 15), None);
        // Exact agreement succeeds for all three valid divisors.
        assert_eq!(verified_divisor(152, 10, 10, 15), Some(10));
        assert_eq!(verified_divisor(152, 20, 20, 7), Some(20));
        assert_eq!(verified_divisor(152, 40, 40, 3), Some(40));
    }
}
