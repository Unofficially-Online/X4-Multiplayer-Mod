//! The scope around U::Region's Move: on the UI thread in admitted frames, the Move runs on a word keyed by
//! tick, saved ID and ordinal (or only observed), and the caller's word and last error are put back.
use x4::c::{Opaque, Word};
use x4::guard::{self, Flow};
use x4::own_trim::{self, REGION};
use x4::{Address, Ordering, gate, os};

use super::c_api::{self, MoveFn};
use super::fields_walk::fields;
use super::ordinals_count::ordinal;
use super::passes_record::{Move, now_update, record, roll};
use super::state::STATE;
use super::types::{DOMAIN, FIELD_CAP, Field, KEY, PHASE_ADMITTED};
use crate::perf::regions_due::{self, Look};

/// A failed scope: counted (stop 93), and the Move runs natively.
fn run_failed(original: MoveFn, object: Opaque) {
    STATE.counts.failures.fetch_add(1, Ordering::SeqCst);
    original(object);
}

/// Run X4's Move `original` of the region `object` in the scope; `rng` is the executing thread's word (C's
/// region_rng_run).
pub fn run(original: MoveFn, rng: Option<Word<u64>>, object: Opaque) {
    let counts = &STATE.counts;
    counts.calls.fetch_add(1, Ordering::SeqCst);
    if STATE.active.load(Ordering::SeqCst) == 0 || !gate::active() || gate::boot_phase() != PHASE_ADMITTED {
        counts.passed.fetch_add(1, Ordering::SeqCst);
        original(object);
        return;
    }
    // Like the script scopes: another thread runs natively and is counted.
    if !gate::on_frame_thread() {
        counts.threads.fetch_add(1, Ordering::SeqCst);
        original(object);
        return;
    }
    if STATE.depth.get() != 0 {
        counts.nested.fetch_add(1, Ordering::SeqCst);
        original(object);
        return;
    }
    let region = Address::new(object.value());
    let look = regions_due::look(region);
    if look == Look::Sleeps {
        return; // X4's Move of it would do nothing
    }
    let mut before = [Field::ZERO; FIELD_CAP];
    let mut count = 0u32;
    let Some(rng) = rng else {
        return run_failed(original, object);
    };
    let runtime = c_api::read_word(region.offset(x4::data::component::RUNTIME_ID.offset)).unwrap_or(0);
    if runtime == 0 {
        return run_failed(original, object);
    }
    // The damage fields only make the pass rows and their sums: without them `before` stays empty.
    if !own_trim::on(REGION) {
        let read = fields(region, &mut before, &mut count, true);
        if own_trim::compares(REGION) {
            own_trim::compared(REGION, read); // unread fields stop the session: the one thing the walk decides
        }
        if !read {
            return run_failed(original, object);
        }
    }
    let tick = gate::tick();
    let saved = c_api::saved_id(runtime);
    let mut move_ordinal = 0;
    let mut key = 0;
    roll(tick);
    now_update(|now| now.calls += 1);
    if count != 0 {
        counts.fields_seen.fetch_add(i64::from(count), Ordering::SeqCst);
    }
    if saved == 0 {
        counts.unmapped.fetch_add(1, Ordering::SeqCst);
    } else {
        move_ordinal = ordinal(tick, saved);
        if move_ordinal == 0 {
            counts.table_full.fetch_add(1, Ordering::SeqCst);
            return run_failed(original, object);
        }
        key = c_api::lockstep_seed(DOMAIN, tick, saved, 0, move_ordinal, 0);
        counts.scoped.fetch_add(1, Ordering::SeqCst);
    }
    let seeded = saved != 0 && STATE.mode.get() == KEY;
    let natural = rng.get();
    let mut word = natural;
    let mut exit = natural;
    let error = os::last_error();
    if seeded {
        rng.set(key);
        word = key;
        counts.keyed.fetch_add(1, Ordering::SeqCst);
        let key_mix = c_api::lockstep_mix(key);
        now_update(|now| {
            now.keyed += 1;
            now.keyset = now.keyset.wrapping_add(key_mix);
        });
    }
    os::set_last_error(error);
    STATE.depth.bump();
    guard::finally_flow(
        || {
            original(object);
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            STATE.depth.drop_one();
            exit = rng.get();
            if seeded {
                rng.set(natural);
            }
            if abnormal {
                counts.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    );
    let error = os::last_error();
    if let Look::Checked(before) = look {
        regions_due::checked(before, exit != word);
    }
    record(&Move {
        object: region,
        before: &before[..count as usize],
        tick,
        saved,
        ordinal: move_ordinal,
        key,
        word,
        exit,
        seeded,
    });
    os::set_last_error(error);
}
