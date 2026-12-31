//! The hook's notes: a frame's creation (under the pending lock), the load's (lock-free) and its call stack
//! (diagnostic); the hook's work around X4's AssignNewID (C's world_created/hook.h, notes.h, load_stacks.h).
use core::sync::atomic::fence;

use x4::{Address, Ordering, os};

use super::c_api;
use super::reads_guard::thread_class;
use super::state::STATE;
use super::types::{LOAD_FRAMES, LOAD_NOTES, LOAD_STACKS, NOTES, PENDING};

/// The object's runtime ID (at +8), counted unreadable when it cannot be read or is 0.
fn runtime_of_object(object: Address) -> Option<u64> {
    let runtime =
        (!object.is_null()).then(|| object.offset(8).read::<u64>()).flatten().filter(|&runtime| runtime != 0);
    if runtime.is_none() {
        STATE.unreadable.fetch_add(1, Ordering::SeqCst);
    }
    runtime
}

/// The pending list is full: memory for PENDING notes more, inside the range reserved at arming (pending lock held).
/// False: the range is used up, or Windows has no memory (C's created_pending_grow).
fn pending_grow() -> bool {
    let room = STATE.pending_room.get() as usize;
    if room + PENDING > NOTES || !STATE.pending.get().is_some_and(|pending| pending.grow(room, PENDING)) {
        return false;
    }
    STATE.pending_room.set((room + PENDING) as u32);
    STATE.grown.set(STATE.grown.get() + 1);
    true
}

/// Note a frame's creation from thread class `thread` (C's created_note_with).
pub fn note_with(object: Address, thread: u32) {
    let Some(runtime) = runtime_of_object(object) else {
        return;
    };
    crate::perf::sector_owner::let_fall::made(runtime);
    STATE.pending_lock.with_exclusive(|| {
        let count = STATE.pending_count.get();
        match STATE.pending.get() {
            Some(pending) if count < STATE.pending_room.get() || pending_grow() => {
                let note = &pending.rows(STATE.pending_room.get() as usize)[count as usize];
                note.runtime.set(runtime);
                note.thread.set(thread);
                STATE.pending_count.set(count + 1);
                STATE.noted.fetch_add(1, Ordering::SeqCst);
            }
            _ => {
                STATE.pending_overflow.fetch_add(1, Ordering::SeqCst);
            }
        }
    });
}

/// Note the load's creation: lock-free append, the runtime ID published last (C's created_load_note).
pub fn load_note(object: Address) {
    let Some(runtime) = runtime_of_object(object) else {
        return;
    };
    let index = STATE.load_noted.fetch_add(1, Ordering::Relaxed);
    let load = STATE.load.get();
    let Some(load) = load.filter(|_| index < LOAD_NOTES as i64) else {
        STATE.load_overflow.fetch_add(1, Ordering::Relaxed);
        return;
    };
    let note = &load.rows()[index as usize];
    note.thread.set(os::thread_id());
    note.reserved.set(0);
    fence(Ordering::Release);
    note.runtime.set(runtime);
    let min = STATE.load_stack_min.get();
    if min != 0 && runtime >= min && STATE.load_stack.get().is_some() {
        load_stack_note(runtime);
    }
}

/// Record the call stack of a load note (C's created_load_stack_note; 1 as the minimum keeps a ring).
fn load_stack_note(runtime: u64) {
    let mut i = STATE.load_stack_n.fetch_add(1, Ordering::SeqCst);
    if STATE.load_stack_min.get() == 1 {
        i = (i as u32 % LOAD_STACKS as u32) as i32;
    }
    if i < 0 || i >= LOAD_STACKS as i32 {
        return;
    }
    let mut frames = [0u64; LOAD_FRAMES];
    let n = c_api::capture_frames(&mut frames);
    let Some(stacks) = STATE.load_stack.get() else {
        return;
    };
    let stack = &stacks.rows()[i as usize];
    stack.thread.set(os::thread_id());
    stack.n.set(n);
    stack.frame.set(frames);
    fence(Ordering::SeqCst);
    stack.runtime.set(runtime);
}

/// The hook's work: X4's AssignNewID exactly once (same argument, same answer), then the note of a recording
/// frame or of the load, with the thread's last error kept (C's created_assign_execute).
pub fn assign_execute(object: Address, original: impl FnOnce() -> u64) -> u64 {
    let result = original();
    STATE.calls.fetch_add(1, Ordering::Relaxed);
    if STATE.recording.load(Ordering::Acquire) != 0 {
        let error = os::last_error();
        note_with(object, thread_class());
        os::set_last_error(error);
    } else if STATE.load_recording.load(Ordering::Acquire) != 0 {
        let error = os::last_error();
        load_note(object);
        os::set_last_error(error);
    }
    result
}
