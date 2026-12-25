//! One bullet Move, including the join hold and the cadence and render notifications.
use x4::c::{Opaque, Word};
use x4::data::{bullet, component};
use x4::guard::{self, Flow};
use x4::{Address, gate, os, tls};

use super::super::weapon::entries_install::in_frame;
use super::super::weapon::types::Move;
use super::c_api::{self, Record, Track};
use super::types::Cadence;
use super::{events_write, identities_find};

/// Seed domain reserved for a registered bullet.
const DOMAIN: u64 = 0x4255_4c4c_4554_5f31;

/// Resolve the actor identity in the same registry as every other keyed draw.
pub fn seed(tick: u64, actor: u32, slot: u32, spawn: u64, call: u64) -> u64 {
    c_api::actor_seed_c(DOMAIN, tick, actor, slot, spawn, call)
}

/// Run X4 with the seeded word and restore it on normal return or unwind.
pub fn execute(
    original: Option<Move>,
    track: Track,
    event: Option<Record>,
    rng: Option<Word<u64>>,
    object: Opaque,
) {
    let saved = rng.map_or(0, Word::get);
    let restore = if c_api::SEEDED.get() != 0 { rng } else { None };
    guard::finally_flow(
        || {
            if let Some(word) = restore {
                let s = track.fields();
                word.set(seed(gate::tick(), s.actor.get(), s.slot.get(), s.spawn.get(), s.calls.get()));
            }
            if let Some(row) = event {
                row.fields().before.set(rng.map_or(0, Word::get));
            }
            original.expect("bullet Move")(object);
            if let Some(row) = event {
                row.fields().after.set(rng.map_or(0, Word::get));
            }
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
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

/// Number a known Move, recording its timing and hit count on either side of the original call.
fn registered(original: Move, track: Track, object: Opaque) {
    if track.fields().tick.get() != gate::tick() {
        track.fields().tick.set(gate::tick());
        track.fields().calls.set(0);
    }
    track.fields().calls.bump();
    c_api::count_call();
    let event = events_write::append(track, 0);
    let rng = Word::at(tls::random_word_address());
    if rng.is_none() {
        c_api::count_failure();
    }
    let at = Address::new(object.value());
    if let Some(row) = event {
        events_write::sample(at, &row.fields().check_before, &row.fields().hits_before);
    }
    execute(Some(original), track, event, rng, object);
    if let Some(row) = event {
        events_write::sample(at, &row.fields().check_after, &row.fields().hits_after);
    }
}

/// Hold a joining client's bullets first, then sample only the frame thread's admitted calls.
pub fn apply(object: Opaque) {
    if crate::perf::fight_guns::bullets::list(object) {
        return; // flown after the walk (perf/fight_guns)
    }
    let original = bullet::function::MOVE.as_c_fn::<Move>();
    if c_api::on_hold() != 0 {
        c_api::count_held();
        return;
    }
    if !in_frame() {
        original(object);
        return;
    }
    c_api::note(object);
    let found = identities_find::find(object, false);
    let mut cadence = Cadence::default();
    c_api::cadence_enter(object, &mut cadence);
    let known = found.filter(|track| {
        let id = Address::new(object.value()).offset(component::RUNTIME_ID.offset).read::<u64>();
        id.is_some_and(|id| track.fields().id.get() == id)
    });
    if let Some(track) = known {
        registered(original, track, object);
        c_api::cadence_leave(object, &cadence, 0);
    } else {
        c_api::count_unknown();
        original(object);
        c_api::cadence_leave(object, &cadence, 1);
    }
}
