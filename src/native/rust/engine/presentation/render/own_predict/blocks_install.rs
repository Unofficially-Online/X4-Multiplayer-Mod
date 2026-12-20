//! Slot 10's present mode (C's opred_present_enter_as), on the MoveWorker inside the render RNG split's wrapper:
//! each predicted slot ship's published pose block is swapped for ours holding the displayed pose. hud = 1: the
//! UI's projections in slot 6 (presentation/ui/own_predict_hud.h), the same swap at offset 0, provisional before
//! this tick's frame ran (the previous tick's display advanced one step).
use core::ffi::{c_int, c_uint};
use core::sync::atomic::Ordering;

use x4::guard::{self, Filter};
use x4::{Address, CText, Cell, math, os};

use super::c_api::{self, PILOT_SLOTS};
use super::displays_compute;
use super::slot::Slot;
use super::state::STATE;
use super::types::{BLOCK_BYTES, BLOCK_MIN, MODE_PRESENT, MODE_SWAP, SPEED_RESUME};
use super::{poses_compute, views_read};
use crate::perf::background::window::{self, Refusal};

/// What slot 10 reads of a slot before it swaps (C reads them through `p` as it goes; nothing writes them on
/// this thread meanwhile).
#[derive(Clone, Copy)]
struct Seen {
    /// Predicted, ready and with a ship.
    on: bool,
    /// The ship.
    object: Address,
    /// Its parent at the step.
    parent: Address,
    /// The step of the display pose.
    display_tick: u64,
    /// The sampled block's floats at the step.
    sim_floats: [f32; 12],
    /// The previous step's floats are kept.
    prev_valid: bool,
    /// The previous step's sampled floats.
    prev_floats: [f32; 12],
    /// The own ship.
    own: bool,
}

/// Slot `i`'s fields slot 10 reads.
fn seen(i: usize) -> Seen {
    STATE.slots.with_mut(|slots| {
        let p = &slots[i];
        Seen {
            on: p.enabled != 0 && p.ready != 0 && !p.object.is_null(),
            object: p.object,
            parent: p.parent,
            display_tick: p.display_tick,
            sim_floats: p.sim_floats,
            prev_valid: p.prev_valid != 0,
            prev_floats: p.prev_floats,
            own: p.own != 0,
        }
    })
}

/// The block's sampled floats (16) compared with a slot's 12 (C's opred_same).
fn same(now: &[f32; 16], floats: &[f32; 12]) -> bool {
    poses_compute::same(now, floats)
}

/// C's `++*(hud ? &hud_counter : &present_counter)`.
fn count(hud: bool, hud_counter: &Cell<u64>, present_counter: &Cell<u64>) {
    if hud { hud_counter.bump() } else { present_counter.bump() }
}

/// Slot 10's present (not the HUD's) refused a slot: counted by reason (X4MP_PICTURE_WINDOW's rows).
fn refusal(hud: bool, why: Refusal) {
    if !hud {
        window::refused(why);
    }
}

/// Copies X4's pose block into our block of slot `i` (0x60 bytes, else PosRot with the rest zeroed); false when
/// even PosRot is unreadable.
fn block_copy(i: usize, block: Address) -> bool {
    STATE.blocks.with_mut(|blocks| {
        let mine = &mut blocks[i];
        if block.read_slice(&mut mine[..BLOCK_BYTES / 4]) {
            return true;
        }
        if !block.read_slice(&mut mine[..BLOCK_MIN / 4]) {
            return false;
        }
        mine[BLOCK_MIN / 4..].fill(0.0);
        true
    })
}

/// Writes the shown pose's rows into our block of slot `i` (the w lanes stay the engine's).
fn block_write(i: usize, shown: &[f32; 12]) {
    STATE.blocks.with_mut(|blocks| {
        for r in 0..4 {
            blocks[i][4 * r..4 * r + 3].copy_from_slice(&shown[3 * r..3 * r + 3]);
        }
    });
}

/// The drawn step since the previous frame of the own ship (a choppy view: frames standing still at speed) and
/// the turn's jerk.
fn frame_note(p: &mut Slot, shown: &[f32; 12]) {
    let rates = [p.end_rates[0], p.end_rates[1], p.end_rates[2]];
    let step = math::sqrt(c_api::dot3(&rates, &rates)) * c_api::tick_dt();
    if p.frame_parent == p.parent {
        let mut d = [0.0; 3];
        for c in 0..3 {
            d[c] = f64::from(shown[c]) - p.frame_last[c];
        }
        let moved = math::sqrt(c_api::dot3(&d, &d));
        if moved.is_finite() {
            p.frame_n += 1;
            p.frame_sum += moved;
            if moved > p.frame_max {
                p.frame_max = moved;
            }
            // At travel and highway speeds.
            if step > SPEED_RESUME * c_api::tick_dt() && moved < 0.05 * step {
                p.frame_still += 1;
            }
        }
    }
    let mut rot = [0.0; 9];
    for c in 0..9 {
        rot[c] = f64::from(shown[3 + c]);
    }
    if p.frame_parent == p.parent && p.frame_rot_valid != 0 {
        let turn = c_api::angle(&p.frame_rot, &rot);
        if turn.is_finite() && p.frame_rot_valid > 1 && turn > 1e-3 && p.frame_turn > 1e-3 {
            let jerk = math::fabs(turn - p.frame_turn);
            p.frame_jerk_n += 1;
            p.frame_jerk_sq += jerk * jerk;
            if jerk > p.frame_jerk_max {
                p.frame_jerk_max = jerk;
            }
        }
        p.frame_turn = if turn.is_finite() { turn } else { 0.0 };
        p.frame_rot_valid = 2;
    } else {
        p.frame_rot_valid = 1;
    }
    p.frame_rot = rot;
    for c in 0..3 {
        p.frame_last[c] = f64::from(shown[c]);
    }
    p.frame_parent = p.parent;
}

/// Swaps the word at `at` from X4's `block` to ours (`mine`); false when X4's pointer was not there or the word
/// faulted.
fn swap_in(at: Address, block: Address, mine: Address) -> bool {
    let expected = block.value() as u64;
    guard::catch(Filter::AccessViolation, || at.compare_exchange_u64(expected, mine.value() as u64))
        .is_ok_and(|previous| previous == expected)
}

/// One slot's swap; true when it is open.
fn slot_enter(i: usize, hud: bool, offset: f64) -> bool {
    let present = &STATE.present;
    let counts = &STATE.hud;
    c_api::open_at_set(i as c_uint, Address::NULL);
    let p = seen(i);
    if !p.on {
        return false;
    }
    let provisional =
        hud && c_api::stats_issued() != 0 && p.display_tick.wrapping_add(1) == c_api::stats_issued();
    if (p.display_tick != c_api::stats_issued() && !provisional)
        || c_api::slot_object(i as c_uint) != p.object
    {
        count(hud, &counts.stale, &present.stale);
        return false;
    }
    let mut now = [0.0f32; 16];
    let Some(view) = views_read::read(p.object, &mut now).filter(|view| view.parent == p.parent) else {
        count(hud, &counts.refused, &present.refused);
        refusal(hud, Refusal::OwnView);
        return false;
    };
    if !provisional && !same(&now, &p.sim_floats) {
        if hud || !p.prev_valid || !same(&now, &p.prev_floats) {
            count(hud, &counts.refused, &present.refused);
            refusal(hud, Refusal::OwnPose);
            return false;
        }
        // A render-only frame on the other bank.
        present.previous.bump();
    }
    if !block_copy(i, view.block) {
        present.refused.bump();
        refusal(hud, Refusal::OwnSwap);
        return false;
    }
    let mut shown = [0.0f32; 12];
    if STATE.arming.mode.get() == MODE_SWAP {
        // The block's own pose.
        for r in 0..4 {
            shown[3 * r..3 * r + 3].copy_from_slice(&now[4 * r..4 * r + 3]);
        }
    } else {
        let slot = i as c_uint + 1;
        let drawn = if provisional {
            displays_compute::pose_of(
                slot,
                1.0 + offset,
                &mut shown,
                c_api::stats_issued().wrapping_sub(1),
                2.0,
            )
        } else {
            displays_compute::pose(slot, offset, &mut shown)
        };
        if !drawn {
            count(hud, &counts.stale, &present.stale);
            return false;
        }
    }
    block_write(i, &shown);
    if !hud && p.own {
        STATE.slots.with_mut(|slots| frame_note(&mut slots[i], &shown));
    }
    if !swap_in(view.at, view.block, c_api::block_at(i as c_uint)) {
        present.refused.bump();
        refusal(hud, Refusal::OwnSwap);
        return false;
    }
    c_api::open_at_set(i as c_uint, view.at);
    STATE.open.saved.set_at(i, view.block);
    STATE.open.object.set_at(i, p.object);
    if !hud {
        present.applied.bump();
    } else if provisional {
        counts.provisional.bump();
    } else {
        counts.exact.bump();
    }
    true
}

/// Slot 10's swaps (hud = false) or the HUD's (true): whether any is open (C's opred_present_enter_as).
pub fn enter_as(hud: bool) -> bool {
    let arming = &STATE.arming;
    if arming.armed.get() == 0
        || (arming.mode.get() != MODE_PRESENT && arming.mode.get() != MODE_SWAP)
        || c_api::stats_active() == 0
    {
        return false;
    }
    if c_api::join_catching_up() != 0 {
        // A joiner before its handover draws the plain steps.
        STATE.present.catchup.bump();
        return false;
    }
    if !hud {
        STATE.present.calls.bump();
    }
    if STATE.open.count.get() != 0 {
        arming.failures.fetch_add(1, Ordering::SeqCst);
        arming.stage.set(if hud { CText::of(c"hud_nested") } else { CText::of(c"present_nested") });
        return false;
    }
    if os::thread_id() != c_api::ui_thread() {
        STATE.present.thread.bump();
        return false;
    }
    let offset = if hud {
        displays_compute::hud_offset()
    } else {
        STATE.joins.display_offset.get().map_or(0.0, |display_offset| display_offset())
    };
    if !hud {
        displays_compute::offset_note(offset);
    }
    let mut opened: c_uint = 0;
    let mut i = 0;
    while (i as c_uint) < c_api::slot_count() && i < PILOT_SLOTS {
        if slot_enter(i, hud, offset) {
            opened += 1;
        }
        i += 1;
    }
    STATE.open.count.set(c_int::from(opened != 0));
    STATE.open.count.get() != 0
}
