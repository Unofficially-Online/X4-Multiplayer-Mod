//! Run one weapon Move with its gun context visible to nested bullet creation.
use x4::c::{Opaque, Word};
use x4::data::weapon;
use x4::guard::{self, Flow};
use x4::{gate, os, tls};

use super::c_api::{self, Gun};
use super::entries_install::in_frame;
use super::samples_find;
use super::types::Move;

/// Seed domain of a registered weapon's Move.
const DOMAIN: u64 = 0x5745_4150_4f4e_5f4d;

/// Scope the seeded draw and nested gun context to the original call, including exceptional exits.
pub fn execute(
    original: Option<Move>,
    gun: Gun,
    actor: u32,
    slot: u32,
    rng: Option<Word<u64>>,
    object: Opaque,
) {
    let saved = rng.map_or(0, Word::get);
    let restore = if c_api::SEEDED.get() != 0 { rng } else { None };
    let (outer, outer_actor, outer_slot) = c_api::context();
    guard::finally_flow(
        || {
            if let Some(word) = restore {
                word.set(c_api::seed(DOMAIN, gate::tick(), actor, slot, gun.fields().calls.get()));
            }
            c_api::set_context(gun, actor, slot);
            gun.fields().rng_before.set(rng.map_or(0, Word::get));
            original.expect("weapon Move")(object);
            gun.fields().rng_after.set(rng.map_or(0, Word::get));
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            c_api::set_context(outer, outer_actor, outer_slot);
            if let Some(word) = restore {
                word.set(saved);
            }
            if abnormal {
                c_api::count_unwind();
            }
            os::set_last_error(error);
        },
    );
}

/// Observe every chain first, then dispatch to a fixture gun, actor_all or the original Move.
pub fn apply(object: Opaque) {
    if crate::perf::fight_guns::guns::list(object) {
        return; // worked after the walk (perf/fight_guns)
    }
    let original = weapon::function::MOVE.as_c_fn::<Move>();
    let found = if in_frame() { samples_find::registered(object) } else { None };
    let Some((gun, actor, slot)) = found else {
        if in_frame() && c_api::all_on() != 0 {
            c_api::other_move(original, object);
        } else {
            original(object);
        }
        return;
    };
    if gun.fields().tick.get() != gate::tick() {
        gun.fields().tick.set(gate::tick());
        gun.fields().calls.set(0);
    }
    gun.fields().calls.bump();
    c_api::count_call();
    let rng = Word::at(tls::random_word_address());
    if rng.is_none() {
        c_api::count_missing();
    }
    execute(Some(original), gun, actor, slot, rng, object);
}
