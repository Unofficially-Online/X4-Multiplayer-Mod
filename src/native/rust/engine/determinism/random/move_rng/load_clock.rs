//! A body animation already running at load ends on the same simulation step on each client.
use x4::c::Opaque;
use x4::math::{floor, llround};
use x4::{Address, Ordering, gate, image, mem};

use super::c_api::{LengthAnswer, lockstep_mix};
use super::notes_find::motion_key;
use super::sites::LENGTH_ENTRY;
use super::state::STATE;
use super::types::ask;

/// Rounded lengths are multiples of this part of a second.
const GRAIN: f64 = 4096.0;
/// Bytes of X4's length answer.
const LENGTH_BYTES: usize = 0x6c;

/// X4's answer for a motion's whole length, when its bytes are the ones we know (the asset manager's place and
/// the call's displacement left out).
fn length_find() -> Option<LengthAnswer> {
    let at = image::address(LENGTH_ENTRY.0).offset(LENGTH_ENTRY.1).read::<Address>()?;
    let mut code = [0; LENGTH_BYTES];
    if at.is_null() || !at.read_into(&mut code) {
        return None;
    }
    code[9..13].fill(0);
    code[25..29].fill(0);
    if !mem::hash_ok(&code, c"fa39748441772b189b4dc7d082a80ad494fb763b6b5aec954746b45b8847ac1e") {
        return None;
    }
    at.as_c_fn::<LengthAnswer>()
}

/// X4 starts a clip of the load at a random place of each PC's own, and `remaining` says the whole length until a
/// picture has moved the body once; from then on it is shorter by that place. So elapsed + remaining (`sum`) is
/// not the same on two PCs: the length itself is asked for. The sum when it is not known.
fn whole_length(object: Opaque, clip: u64, sum: f64) -> f64 {
    let clock = &STATE.clock;
    let length = match (clock.x4_override.get(), clock.length_x4.get()) {
        (Some(test), _) => test(ask::LENGTH, object, 0, clip),
        (None, Some(x4)) => x4(object, clip),
        (None, None) => 0.0,
    };
    if !(length > 0.0) || !length.is_finite() {
        return sum;
    }
    clock.length_taken.fetch_add(1, Ordering::SeqCst);
    if (sum - length).abs() > 2.0 / GRAIN {
        clock.length_moved.fetch_add(1, Ordering::SeqCst);
    }
    length
}

/// Clear the first ask and counters before the session starts.
pub fn reset() {
    let clock = &STATE.clock;
    clock.load_t0.set(0.0);
    clock.load_t0_set.set(0);
    clock.load_notes.store(0, Ordering::Relaxed);
    clock.load_applied.store(0, Ordering::Relaxed);
    clock.load_boot.store(0, Ordering::Relaxed);
    clock.load_digest.set(0);
    clock.load_x4_digest.set(0);
    clock.length_taken.store(0, Ordering::Relaxed);
    clock.length_moved.store(0, Ordering::Relaxed);
}

/// A mode change requires an armed observation clock and no issued step.
pub fn arm(mode: i32) -> bool {
    let clock = &STATE.clock;
    if (mode != 1 && mode != 2)
        || clock.installed.get() == 0
        || clock.clock_on.load(Ordering::SeqCst) == 0
        || clock.observe_on.load(Ordering::SeqCst) == 0
    {
        return false;
    }
    if clock.load_mode.load(Ordering::SeqCst) == mode {
        return true;
    }
    if gate::tick() != 0 {
        return false;
    }
    reset();
    clock.length_x4.set(length_find());
    clock.load_mode.swap(mode, Ordering::SeqCst);
    true
}

/// The first ask during simulation fixes the time even if it finds an existing play.
pub fn first(now: f64) {
    let clock = &STATE.clock;
    if gate::tick() != 0 && clock.load_t0_set.get() == 0 && clock.load_mode.load(Ordering::SeqCst) != 0 {
        clock.load_t0.set(now);
        clock.load_t0_set.set(1);
    }
}

/// Allow one second for the first sample; a later start is no clip of the load.
fn of_load(base: f64, start: f64) -> bool {
    start <= base + 1.0
}

/// Round a clip's length, a float or the sum of two, to 1/4096 s.
fn rounded(whole: f64) -> Option<f64> {
    let rounded = floor(whole * GRAIN + 0.5) / GRAIN;
    (rounded > 0.0).then_some(rounded)
}

/// Fold a motion and either its shared length or its original start into the ordered digest.
fn fold(digest: u64, npc: u64, motion: u32, value: u64) -> u64 {
    let detail = lockstep_mix((u64::from(motion) << 32) ^ lockstep_mix(value));
    lockstep_mix(digest ^ lockstep_mix(npc ^ detail))
}

/// In observe mode collect the same digests and let the original note stand.
pub fn note(object: Opaque, npc: u64, clip: u64, now: f64, start: f64, sum: f64) -> Option<(f64, f64)> {
    let clock = &STATE.clock;
    let mode = clock.load_mode.load(Ordering::SeqCst);
    if mode == 0 || gate::tick() == 0 {
        return None;
    }
    first(now);
    let base = clock.load_t0.get();
    if !of_load(base, start) {
        return None;
    }
    let whole = rounded(whole_length(object, clip, sum))?;
    let (motion, ms) = (motion_key(clip), llround(start * 1000.0) as u64);
    clock.load_notes.fetch_add(1, Ordering::SeqCst);
    let digest = fold(clock.load_digest.get(), npc, motion, whole.to_bits());
    clock.load_digest.set(digest);
    clock.load_x4_digest.set(fold(clock.load_x4_digest.get(), npc, motion, ms));
    if mode != 2 {
        return None;
    }
    clock.load_applied.fetch_add(1, Ordering::SeqCst);
    Some((base, whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Load-time animations use a common duration while later starts keep the native clock.
    #[test]
    fn two_clients_share_a_duration_only_for_load_animations() {
        let base = 100.0333;
        let (a, b) = (rounded(0.1667 + 2.8334), rounded(0.0333 + 2.9667));
        assert_eq!(a, Some(3.0));
        assert_eq!(a, b);
        assert_eq!(rounded(1.5), Some(1.5));
        assert_eq!(rounded(0.00001), None);
        assert!(of_load(base, base - 0.1667) && of_load(base, base + 1.0));
        assert!(!of_load(base, base + 1.001) && !of_load(base, f64::NAN));
    }
}
