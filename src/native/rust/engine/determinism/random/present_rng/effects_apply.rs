//! SpawnEffect's handler: in an admitted frame outside a client-local scope the call draws from its own word
//! (tick, site, owner, ordinal); during the load its view objects take this client's own runtime IDs.
use x4::guard::{self, Flow};
use x4::{Ordering, gate, image, os};

use super::c_api::{self, lockstep_seed, rng_steps, scope_none};
use super::ordinals_count::ordinal_count;
use super::owners_find::owner_find;
use super::rows_write::{row_write, traced_verify};
use super::state::STATE;
use super::types::{DOMAIN, EffectArgs, EffectFn, RowValues, which};
use super::words_set::{live_verify, word_enter_with, word_leave};
use crate::perf::fight_move;

/// The call's return address as an image offset; 0 outside the image (C's prng_site_of).
fn site_of(back: usize) -> u32 {
    let base = image::base() as usize;
    let end = image::address(x4::data::image::rva::END).value();
    if back >= base && back < end { image::rva900_of(x4::Address::new(back)) as u32 } else { 0 }
}

/// SpawnEffect called from `back` with `args` (C's prng_effect_with).
pub fn effect_apply(back: usize, args: EffectArgs) -> u64 {
    let original: EffectFn = match STATE.effect_original_test.get() {
        Some(test) => test,
        None => c_api::effect_trampoline(),
    };
    if fight_move::batch::participating() {
        return effect_in_batch(original, back, args);
    }
    let live = live_verify();
    let scope = if live { c_api::view_scope() } else { scope_none() };
    if !live && !gate::on_frame_thread() {
        STATE.foreign.fetch_add(1, Ordering::SeqCst);
    }
    let traced = live && traced_verify();
    if STATE.swap.get() & 1 != 0 && live && scope == scope_none() {
        let mut saved = 0;
        let site = site_of(back);
        let owner = owner_find(args.owner());
        let ordinal = ordinal_count(site, owner);
        let seed = lockstep_seed(DOMAIN, gate::tick(), u64::from(site), owner, u64::from(ordinal), 1);
        if let Some(word) = word_enter_with(which::EFFECT, seed, &mut saved) {
            return swapped_apply(
                original,
                args,
                Swapped { word, saved, seed, site, owner, ordinal, scope, traced },
            );
        }
    }
    if !live {
        // Outside admitted frames (the load) the effect's view objects take this client's own IDs.
        c_api::load_effect_depth_bump();
        return guard::finally_flow(|| Flow::Done(args.call(original)), |_| c_api::load_effect_depth_drop());
    }
    if !traced {
        return args.call(original);
    }
    // a traced call that keeps the word it found: what it found and what it drew from it
    let word = c_api::thread_word();
    let found = word.map_or(0, |word| word.get());
    let result = args.call(original);
    let exit = word.map_or(0, |word| word.get());
    let steps = if exit == found { 0 } else { rng_steps(found, exit) };
    row_write(&RowValues {
        tick: gate::tick(),
        owner: owner_find(args.owner()),
        first_shared: 0,
        site: site_of(back),
        ordinal: 0,
        shared: 0,
        local: 0,
        kind: 1,
        scope,
        swapped: 0,
        found: found as u32,
        draws: steps,
    });
    result
}

/// A ship's effect inside the threaded walk (perf::fight_move): in the order of the walk, on a word of its own made
/// from the ship's, which comes back: what the effect draws is no part of the ship's stream.
fn effect_in_batch(original: EffectFn, back: usize, args: EffectArgs) -> u64 {
    fight_move::effect_in_order(|| {
        let word = c_api::thread_word();
        let saved = word.map_or(0, |word| word.get());
        let seed =
            lockstep_seed(DOMAIN, gate::tick(), u64::from(site_of(back)), owner_find(args.owner()), saved, 1);
        if let Some(word) = word {
            word.set(seed);
        }
        guard::finally(
            || args.call(original),
            || {
                if let Some(word) = word {
                    word.set(saved);
                }
            },
        )
    })
}

/// What a swapped call carries into its finally.
struct Swapped {
    /// The thread's word, set to `seed`.
    word: x4::c::Word<u64>,
    /// The caller's word.
    saved: u64,
    /// The call's word.
    seed: u64,
    /// The call's site.
    site: u32,
    /// The owner's portable key.
    owner: u64,
    /// The call's ordinal.
    ordinal: u32,
    /// The view scope.
    scope: u32,
    /// The tick is in the trace window.
    traced: bool,
}

/// X4's call with the swapped word: the IDs it takes counted apart from an outer call's, the word given back,
/// its rows written, the outer counts resumed (C's __try/__finally block of prng_effect_with).
fn swapped_apply(original: EffectFn, args: EffectArgs, call: Swapped) -> u64 {
    let ids = &STATE.effect_ids;
    let outer_shared = ids.shared.get();
    let outer_local = ids.local.get();
    let outer_first = ids.first.get();
    ids.shared.set(0);
    ids.local.set(0);
    ids.first.set(0);
    ids.depth.set(ids.depth.get() + 1);
    guard::finally_flow(
        || Flow::Done(args.call(original)),
        |abnormal| {
            let error = os::last_error();
            let exit = call.word.get();
            word_leave(which::EFFECT, call.word, call.saved, call.seed);
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            ids.depth.set(ids.depth.get() - 1);
            if ids.shared.get() != 0 || ids.local.get() != 0 {
                row_write(&swapped_row(&call, 0, 0));
            }
            if call.traced {
                let steps = if exit == call.seed { 0 } else { rng_steps(call.seed, exit) };
                row_write(&swapped_row(&call, 1, steps));
            }
            ids.shared.set(ids.shared.get().wrapping_add(outer_shared));
            ids.local.set(ids.local.get().wrapping_add(outer_local));
            if outer_shared != 0 {
                ids.first.set(outer_first);
            }
            os::set_last_error(error);
        },
    )
}

/// The row of a swapped call of `kind` with `draws`, its ID counts as they are now.
fn swapped_row(call: &Swapped, kind: u32, draws: u32) -> RowValues {
    let ids = &STATE.effect_ids;
    RowValues {
        tick: gate::tick(),
        owner: call.owner,
        first_shared: ids.first.get(),
        site: call.site,
        ordinal: call.ordinal,
        shared: ids.shared.get(),
        local: ids.local.get(),
        kind,
        scope: call.scope,
        swapped: 1,
        found: call.saved as u32,
        draws,
    }
}
