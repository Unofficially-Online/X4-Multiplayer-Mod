//! Entering a scope: who owns it, its key, and the thread's word set to it (C's md/script_rng/scope.h, enter).
use core::ffi::c_char;
use core::sync::atomic::Ordering;

use x4::c::Opaque;
use x4::data::exec_state;
use x4::lockstep::{mix, seed};
use x4::{Address, gate, os, script_cuts};

use super::c_api;
use super::keys_compute::key;
use super::memory_read::read_word;
use super::owners_resolve::{locate, resolve};
use super::self_time_count::{count_spent, tsc};
use super::state::STATE;
use super::tallies_count::{count_ordinal, count_tick_phase};
use super::types::*;
use crate::perf::sector_owner::no_name_yet::{self, Numbered};
use crate::perf::sector_owner::{self, dice};

/// Enter frame `f` (at `at`, the caller's record) for one script entry on the thread whose word is at `rng`:
/// true when a frame was pushed (leave must run), false for an untouched pass-through.
pub fn set_scope(f: &Frame, at: Opaque, entry: &Entry, rng: Address) -> bool {
    let source = entry.source;
    if STATE.active.load(Ordering::Acquire) == 0
        || !gate::active()
        || !(SOURCE_EXEC..SOURCES).contains(&source)
    {
        return false;
    }
    let phase = gate::boot_phase();
    if phase != 3
        && !(phase == 2 && gate::boot_mode() != 0 && gate::tick() == 0 && STATE.mask.get() & MASK_BOOT != 0)
    {
        return false;
    }
    if !gate::on_frame_thread() {
        STATE.threads.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    let start = tsc();
    let parent_at = c_api::current_frame();
    let parent = c_api::frame(parent_at);
    if rng.is_null() || parent.is_some_and(|p| p.depth.get() >= DEPTH_LIMIT) {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        count_spent(start);
        return false;
    }
    let ring = STATE.draw_ring.get() != 0;
    let need_full = STATE.rows.get() != 0
        || STATE.watch.get().is_some()
        || (ring && !script_cuts::taken(script_cuts::DICE));
    f.init_fast(need_full, ring);
    f.parent.set(parent_at);
    f.depth.set(parent.map_or(1, |p| p.depth.get() + 1));
    f.source.set(source);
    f.tick.set(gate::tick());
    count_tick_phase(f.tick.get(), phase as u32);
    STATE.sources.bump_at(source as usize);
    STATE.now.entries.bump();
    STATE.now.src.bump_at(source as usize);
    if f.depth.get() > STATE.depth_max.get() {
        STATE.depth_max.set(f.depth.get());
    }
    let owner_at = parent.map_or(Opaque::NULL, |p| p.owner.get());
    let owner = c_api::frame(owner_at);
    let mut record = 0usize;
    let why = locate(source, entry.object, &f.id, &mut record);
    match owner {
        Some(owner) if why == WHY_OK && f.id.local.get() == owner.id.local.get() => set_same(f, owner, entry),
        _ => set_keyed_or_unkeyed(f, owner, why, entry, record),
    }
    let state = f.state.get();
    f.owner.set(if state == STATE_OUTER || state == STATE_CHILD { at } else { owner_at });
    if f.id.kind.get() == KIND_MD
        && GUIDANCE_PREFIX.iter().enumerate().all(|(i, &b)| f.id.name.at(i) == b as c_char)
    {
        let next = STATE.guidance_frames.load(Ordering::Relaxed).wrapping_add(1);
        STATE.guidance_frames.store(next, Ordering::Release);
    }
    if STATE.rows.get() != 0
        && STATE.options.get() & OPTION_TRACE != 0
        && (source == SOURCE_EXEC || source == SOURCE_RANGE)
        && !entry.object.is_null()
    {
        f.exec.set(entry.object.value());
        f.pc_begin.set(read_word(entry.object.offset(exec_state::PROGRAM_COUNTER)).unwrap_or(u64::MAX));
        if source == SOURCE_RANGE {
            f.range_begin.set(entry.begin);
            f.range_end.set(entry.end);
        }
    }
    f.saved.set(rng.load_plain::<u64>());
    if f.owner.get() == at && STATE.mode.get() == MODE_KEY {
        rng.store_plain::<u64>(f.key.get());
        f.seeded.set(1);
    }
    f.seed.set(rng.load_plain::<u64>());
    c_api::set_current_frame(at);
    if parent.is_none() {
        sector_owner::script_begins(
            at.value(),
            if f.id.kind.get() == KIND_AI { f.id.local.get() } else { 0 },
        );
    } else if f.id.kind.get() == KIND_AI && f.id.local.get() != 0 && f.state.get() != STATE_SAME {
        sector_owner::script_nests(at.value(), f.id.local.get());
    }
    if ring {
        dice::scope_begins(f.depth.get());
    }
    // A nested scope of the same script (STATE_SAME) is inside what its outer frame decided.
    f.mpp_slot.set(if source >= SOURCE_CUE {
        c_api::mpp_frame_enter(entry.object)
    } else if f.id.kind.get() == KIND_AI && f.id.local.get() != 0 && f.state.get() != STATE_SAME {
        c_api::mpp_ai_frame_enter(f.id.local.get())
    } else {
        0
    });
    if STATE.watch.get().is_some() {
        let error = os::last_error();
        c_api::watch(at, source, record);
        os::set_last_error(error);
    }
    count_spent(start);
    true
}

/// The same owner again inside its scope: its stream continues (a trace row names the owner's scope).
fn set_same(f: &Frame, owner: &Frame, entry: &Entry) {
    f.state.set(STATE_SAME);
    STATE.same.bump();
    let ring = STATE.draw_ring.get() != 0 && entry.source == SOURCE_RANGE;
    if ring || (STATE.rows.get() != 0 && STATE.options.get() & OPTION_TRACE != 0) {
        f.id.owner.set(owner.id.owner.get());
        f.id.stream.set(owner.id.stream.get());
        f.id.name.set(owner.id.name.get());
    }
    if ring {
        // Which handler of the script: its first instruction and the one behind its last. In the row only, no key.
        f.id.detail.set((entry.begin << 32) | (entry.end & 0xffff_ffff));
    }
}

/// How many of the same there are in this step, with this one; 0: there is no room. Who has no name yet gets their owner here.
fn ordinal_of(f: &Frame) -> u64 {
    let (stream, detail) = (f.id.stream.get(), f.id.detail.get());
    if f.why.get() != WHY_UNMAPPED || f.id.kind.get() != KIND_AI {
        return count_ordinal(f.id.owner.get(), stream, detail);
    }
    let owner = |how: Numbered| if how == Numbered::Apart { UNMAPPED_APART } else { UNMAPPED_OWNER };
    let number = |how: Numbered| count_ordinal(owner(how), stream, detail);
    let (ordinal, how) = no_name_yet::numbered(f.id.local.get(), mix(stream ^ mix(detail)), number);
    f.id.owner.set(owner(how));
    ordinal
}

/// Another owner: resolve it, key it (outer or child), or leave it unkeyed with its reason.
fn set_keyed_or_unkeyed(f: &Frame, owner: Option<&Frame>, located: u32, entry: &Entry, record: usize) {
    let source = entry.source;
    let nested = owner.is_some();
    let mut why = located;
    if why == WHY_OK {
        why = resolve(entry, record, &f.id);
    }
    if why == WHY_UNMAPPED && STATE.options.get() & OPTION_UNMAPPED != 0 {
        f.id.owner.set(UNMAPPED_OWNER);
        f.why.set(WHY_UNMAPPED);
        why = WHY_OK;
        STATE.unmapped_keyed.bump();
    }
    if why == WHY_OK {
        f.ordinal.set(ordinal_of(f));
        if f.ordinal.get() == 0 {
            STATE.table_full.bump();
            why = WHY_TABLE_FULL;
        }
    }
    if why != WHY_OK {
        // Masked kinds are transparent by configuration, not missing identity.
        if why < WHY_TABLE_FULL {
            STATE.why.with_mut(|counts| counts[why as usize] = counts[why as usize].wrapping_add(1));
        }
        f.state.set(if nested { STATE_NESTED_UNKEYED } else { STATE_UNKEYED });
        f.why.set(why);
        if why != WHY_MASKED {
            if nested {
                STATE.nested_unkeyed.bump();
            } else {
                STATE.unkeyed.bump();
                STATE.now.unkeyed.bump();
            }
        }
        // Option 1: a census join key for the natural row, in its own domain; never written.
        if f.state.get() == STATE_UNKEYED && why != WHY_MASKED && STATE.options.get() & OPTION_NATURAL != 0 {
            f.id.owner.set(UNMAPPED_OWNER);
            f.ordinal.set(count_ordinal(
                f.id.owner.get() ^ UNKEYED_DOMAIN,
                f.id.stream.get(),
                f.id.detail.get(),
            ));
            f.key.set(seed(
                UNKEYED_DOMAIN + u64::from(source),
                f.tick.get(),
                f.id.owner.get(),
                f.id.stream.get(),
                f.ordinal.get(),
                f.id.detail.get(),
            ));
        }
        return;
    }
    match owner {
        Some(owner) => {
            f.state.set(STATE_CHILD);
            f.parent_key.set(owner.key.get());
            STATE.child.bump();
        }
        None => {
            f.state.set(STATE_OUTER);
            STATE.outer.bump();
        }
    }
    if f.id.created.get() != 0 {
        STATE.created.bump();
    }
    f.key.set(key(
        source,
        f.tick.get(),
        f.id.owner.get(),
        f.id.stream.get(),
        f.ordinal.get(),
        f.id.detail.get(),
    ));
}
