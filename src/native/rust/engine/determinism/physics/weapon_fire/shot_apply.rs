//! The hook X4 calls through both slot-998 entries: held during a joiner's load, keyed on the simulation thread
//! in an admitted frame and in the frame that ends a load, else X4's own shot (C's wfire_shot, wfire_run).
use x4::c::{Opaque, Word};
use x4::data::weapon;
use x4::guard::{self, Flow};
use x4::{Address, Component, Ordering, gate, lockstep, os, tls};

use super::state::STATE;
use super::types::*;
use super::{c_api, ordinals_count};
use crate::perf::sector_owner::fired;

/// X4's own per-shot function in the running image.
pub fn x4_make_shot() -> ShotFn {
    weapon::proposed::function::MAKE_SHOT.as_c_fn::<ShotFn>()
}

/// X4's shot with every argument as it came.
fn shot_call(original: ShotFn, weapon: Opaque, a2: Opaque, a3: Opaque, shot: u64, words: ShotWords) -> f64 {
    let [a5, a6, a7, a8, a9, a10, a11, a12] = words.0;
    original(weapon, a2, a3, shot, a5, a6, a7, a8, a9, a10, a11, a12)
}

/// This shot is every client's (C's wfire_session): an admitted frame, or the frame that ends a load (boot phase 2,
/// tick 0), in which a gun that is ready at once shoots on all of them.
fn shot_shared() -> bool {
    let phase = gate::boot_phase();
    gate::active()
        && (phase == 3 || (phase == 2 && gate::boot_mode() != 0 && gate::tick() == 0))
        && gate::on_frame_thread()
}

/// The hook (C's wfire_shot): no shot while the join hold is set (its time becomes the weapon's last shot time,
/// held counted); X4's own shot where it is not every client's; else the keyed shot.
pub fn shot_hook(weapon: Opaque, a2: Opaque, a3: Opaque, shot: u64, words: ShotWords) -> f64 {
    let original = x4_make_shot();
    // C's InterlockedCompareExchange(&wfire_hold, 0, 0) as a read.
    if STATE.hold.load(Ordering::SeqCst) != 0 {
        Address::new(weapon.value()).offset(weapon::LAST_SHOT_TIME).store_plain::<u64>(words.0[0]);
        STATE.held.fetch_add(1, Ordering::SeqCst);
        return NO_SHOT;
    }
    if !shot_shared() {
        STATE.native.bump();
        return shot_call(original, weapon, a2, a3, shot, words);
    }
    let rng = Word::<u64>::at(tls::random_word_address());
    shot_run(original, rng, weapon, a2, a3, shot, words)
}

/// One shot in the keyed scope (C's wfire_run): unkeyed weapon or no word -> X4's word (unmapped counted); else
/// the word seeded from (tick, key, shot, ordinal, class) for X4's shot, put back after it, also when X4 throws.
pub fn shot_run(
    original: ShotFn,
    rng: Option<Word<u64>>,
    weapon: Opaque,
    a2: Opaque,
    a3: Opaque,
    shot: u64,
    words: ShotWords,
) -> f64 {
    if STATE.tick.get() != gate::tick() {
        STATE.tick.set(gate::tick());
        STATE.frame_keyed.set(0);
    }
    let mut klass = c_api::world_key_none();
    let mut key = 0;
    let runtime = Address::new(weapon.value()).component().and_then(Component::runtime_id).unwrap_or(0);
    if runtime != 0 {
        key = c_api::world_identity_key(runtime, &mut klass);
    }
    let Some(word) = rng.filter(|_| key != 0) else {
        STATE.unmapped.bump();
        return shot_call(original, weapon, a2, a3, shot, words);
    };
    let ordinal = ordinals_count::ordinal_count(key);
    let saved = word.get();
    ordinals_count::shot_count(key, shot);
    fired::shot(Address::new(weapon.value()), shot);
    guard::finally_flow(
        || {
            word.set(lockstep::seed(DOMAIN, gate::tick(), key, shot, ordinal, u64::from(klass)));
            Flow::Done(shot_call(original, weapon, a2, a3, shot, words))
        },
        |abnormal| {
            let error = os::last_error();
            word.set(saved);
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    )
}
