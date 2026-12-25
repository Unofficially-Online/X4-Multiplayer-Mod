//! The load's creations at the seal: the dominant thread's notes get created IDs with tick 0 (C's
//! world_created/load.h).
use x4::Ordering;

use super::c_api::{self, Finder};
use super::frame_resolve::{classify, resolve, type_of};
use super::live_find::find_runtime;
use super::reads_guard::read_bytes;
use super::state::STATE;
use super::types::{KIND_COMPONENT, LOAD_MAX, LOAD_NOTES, LOAD_THREADS, THREAD_MOVEWORKER};

/// A load note that would become a created ID: present, a Component not excluded, neither imported nor named (C's
/// created_load_candidate), nor an object the session has without an ID (counted): on a joining PC a region cell's zone
/// of the join save, made on X4's region thread. A key here would stand in this PC's step check alone.
fn load_candidate(finder: &Finder, runtime: u64) -> bool {
    // Reject imported/already-named IDs before calling UniverseIDMap::Find and guarded object reads:
    // world_identity is already sealed before created_load_resolve runs, so lookup is lock-free.
    if runtime == 0 || c_api::world_identity_lookup(runtime) != 0 || find_runtime(runtime) != 0 {
        return false;
    }
    let object = finder.find(runtime);
    if object.is_null() {
        return false;
    }
    let mut head = [0u8; 16];
    if !read_bytes(object, &mut head) {
        return false;
    }
    let vtable = usize::from_le_bytes(head[0..8].try_into().expect("vtable"));
    let id = u64::from_le_bytes(head[8..16].try_into().expect("runtime"));
    if id != runtime || classify(vtable) != KIND_COMPONENT {
        return false;
    }
    if c_api::session_unkeyed(runtime) != 0 {
        let class = type_of(vtable);
        let mut by = STATE.load_unkeyed_by.get();
        if let Some(entry) = by.iter_mut().find(|entry| entry.1 == 0 || entry.0 == class) {
            *entry = (class, entry.1 + 1);
        }
        STATE.load_unkeyed_by.set(by);
        STATE.load_unkeyed.set(STATE.load_unkeyed.get() + 1);
        return false;
    }
    true
}

/// The seal: the load-created objects of the dominant thread get IDs (tick 0). True also when the set is skipped;
/// false only when the shared assignment failed (C's created_load_resolve_with).
pub fn load_resolve_with(finder: Option<&Finder>) -> bool {
    STATE.load_recording.store(0, Ordering::SeqCst);
    core::sync::atomic::fence(Ordering::SeqCst);
    if STATE.load_done.get() != 0 {
        return true;
    }
    STATE.load_done.set(1);
    let noted = STATE.load_noted.load(Ordering::SeqCst);
    let load = STATE.load.get();
    let (Some(load), Some(finder)) = (load, finder) else {
        STATE.load_skipped.set(1);
        return true;
    };
    if STATE.load_overflow.load(Ordering::SeqCst) != 0 || noted > LOAD_NOTES as i64 {
        STATE.load_skipped.set(1);
        return true;
    }
    let notes = load.rows();
    let count = noted as usize;
    let mut ids = [0u32; LOAD_THREADS];
    let mut per = [0u64; LOAD_THREADS];
    let mut threads = 0usize;
    STATE.load_threads.set(0);
    STATE.load_candidates.set(0);
    STATE.load_unkeyed.set(0);
    STATE.load_unkeyed_by.set([(0, 0); 4]);
    for note in &notes[..count] {
        note.reserved.set(0);
        if !load_candidate(finder, note.runtime.get()) {
            continue;
        }
        let thread = note.thread.get();
        let mut t = 0;
        while t < threads && ids[t] != thread {
            t += 1;
        }
        if t == threads {
            if threads == LOAD_THREADS {
                STATE.load_candidates.set(STATE.load_candidates.get() + 1);
                continue;
            }
            ids[threads] = thread;
            threads += 1;
            STATE.load_threads.set(threads as u32);
        }
        per[t] += 1;
        STATE.load_candidates.set(STATE.load_candidates.get() + 1);
        note.reserved.set(t as u32 + 1);
    }
    let mut dominant = 0;
    for t in 1..threads {
        if per[t] > per[dominant] {
            dominant = t;
        }
    }
    let chosen = if threads != 0 { per[dominant] } else { 0 };
    STATE.load_foreign.set(STATE.load_candidates.get() - chosen);
    if chosen > LOAD_MAX {
        STATE.load_skipped.set(1);
        return true;
    }
    // Compact the chosen thread's notes in place, in creation order.
    let mut n = 0;
    for i in 0..count {
        if notes[i].reserved.get() == dominant as u32 + 1 {
            notes[n].runtime.set(notes[i].runtime.get());
            notes[n].thread.set(THREAD_MOVEWORKER);
            notes[n].reserved.set(0);
            n += 1;
        }
    }
    let ok = STATE.lock.with_exclusive(|| {
        let before = STATE.assigned.get();
        let ok = resolve(0, n, |i| (notes[i].runtime.get(), notes[i].thread.get()), finder);
        STATE.load_chosen.set(n as u32);
        STATE.load_assigned.set(STATE.assigned.get() - before);
        if STATE.load_assigned.get() != 0 {
            c_api::generation_bump();
        }
        ok
    });
    if ok {
        STATE.stage.set(x4::CText::of(c"load"));
    }
    ok
}
