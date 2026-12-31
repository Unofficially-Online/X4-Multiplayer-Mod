//! The arms before the load on the UI thread (the created identities with AssignNewID's jump, the portable keys,
//! the load's notes, the load stacks), the seal at the first live frame and the stop (C's world_created/install.h).
use x4::data::{id_base, universe_id, universe_id_map};
use x4::require::pin_ok;
use x4::thunk::Slot;
use x4::{CText, Ordering, OwnCells, OwnTable, image, os, patch};

use super::c_api::{self, Finder};
use super::load_resolve::load_resolve_with;
use super::state::{Notes, STATE};
use super::status_write::load_stacks_flush;
use super::types::{CREATED_SLOT_OFFSET, DISPATCH_OFFSET, ENTRY_WORD, JUMP_LENGTH, JUMP_OPCODE, PENDING};

/// AssignNewID's thunk slot (C's CREATED_THUNK).
pub const CREATED_SLOT: Slot = Slot::at(CREATED_SLOT_OFFSET);

/// AssignNewID's entry (C's X4P(CREATED_ENTRY)).
fn entry() -> x4::Address {
    image::address(id_base::proposed::function::ASSIGN_NEW_ID.rva)
}

/// AssignNewID's and the universe ID map's find code are X4's (C's created_pins).
pub fn pins() -> bool {
    pin_ok(&id_base::proposed::function::ASSIGN_NEW_ID) && pin_ok(&universe_id_map::function::FIND)
}

/// Swap AssignNewID's first word from `expected` to `value` (C's created_swap: VirtualProtect, one interlocked
/// compare-and-swap, the protection back, the instruction cache flushed).
fn swap(expected: u64, value: u64) -> bool {
    patch::swap_code::<u64>(entry(), expected, value)
}

/// A frame's list: its address range, with memory for the first PENDING notes (C's created_notes_alloc).
fn notes_allocate(room: &x4::Cell<u32>) -> Option<Notes> {
    let notes = Notes::reserve()?;
    if !notes.grow(0, PENDING) {
        notes.release();
        return None;
    }
    room.set(PENDING as u32);
    Some(notes)
}

/// Allocate the tables not allocated yet, the ring only with `rows`, in C's order; whether all exist (C's
/// created_allocate).
pub fn allocate(rows: bool) -> bool {
    if STATE.pending.get().is_none() {
        STATE.pending.set(notes_allocate(&STATE.pending_room));
    }
    if STATE.batch.get().is_none() {
        STATE.batch.set(notes_allocate(&STATE.batch_room));
    }
    if STATE.live.get().is_none() {
        STATE.live.set(OwnTable::allocate());
        c_api::live_set(STATE.live.get());
    }
    if STATE.by_runtime.get().is_none() {
        STATE.by_runtime.set(OwnTable::allocate());
    }
    if STATE.by_id.get().is_none() {
        STATE.by_id.set(OwnTable::allocate());
    }
    if STATE.candidates.get().is_none() {
        STATE.candidates.set(OwnTable::allocate());
    }
    if STATE.parents.get().is_none() {
        STATE.parents.set(OwnTable::allocate());
    }
    if STATE.ordinals.get().is_none() {
        STATE.ordinals.set(OwnTable::allocate());
    }
    if rows && STATE.ring.get().is_none() {
        STATE.ring.set(OwnTable::allocate());
    }
    crate::diagnostics::mem_count::buffer(&STATE.pending);
    crate::diagnostics::mem_count::buffer(&STATE.batch);
    crate::diagnostics::mem_count::buffer(&STATE.live);
    c_api::keep_live_alias();
    crate::diagnostics::mem_count::buffer(&STATE.by_runtime);
    crate::diagnostics::mem_count::buffer(&STATE.by_id);
    crate::diagnostics::mem_count::buffer(&STATE.candidates);
    crate::diagnostics::mem_count::buffer(&STATE.parents);
    crate::diagnostics::mem_count::buffer(&STATE.ordinals);
    crate::diagnostics::mem_count::buffer(&STATE.ring);
    STATE.pending.get().is_some()
        && STATE.batch.get().is_some()
        && STATE.live.get().is_some()
        && STATE.by_runtime.get().is_some()
        && STATE.by_id.get().is_some()
        && STATE.candidates.get().is_some()
        && STATE.parents.get().is_some()
        && STATE.ordinals.get().is_some()
        && (!rows || STATE.ring.get().is_some())
}

/// The session may still arm: active, booting, not yet issued a tick, on the UI thread (the guards every arm
/// shares, in C's order).
fn arm_phase() -> bool {
    c_api::stats_active() != 0
        && c_api::boot_mode() != 0
        && c_api::boot_phase() == 0
        && c_api::stats_issued() == 0
        && os::thread_id() == c_api::ui_thread()
}

/// Arm the created identities: AssignNewID's entry jumps to the thunk slot; `rows` keeps the row ring. A rerun
/// after a loading-UI reload accepts the installed hook (C's created_arm).
pub fn arm(rows: bool) -> bool {
    if STATE.armed.load(Ordering::SeqCst) != 0 {
        return c_api::stats_active() != 0
            && STATE.installed.get() != 0
            && (!rows || STATE.rows_armed.load(Ordering::SeqCst) != 0);
    }
    if !arm_phase()
        || c_api::world_identity_installed() == 0
        || c_api::world_identities_present() == 0
        || c_api::thunk_present() == 0
        || !pins()
    {
        return false;
    }
    if !CREATED_SLOT.ready() {
        return false;
    }
    let dispatch = CREATED_SLOT.code().expect("thunk").address().value() + DISPATCH_OFFSET;
    let distance = (dispatch as i64).wrapping_sub((entry().value() + JUMP_LENGTH) as i64);
    if distance < i64::from(i32::MIN) || distance > i64::from(i32::MAX) || !allocate(rows) {
        return false;
    }
    let original: u64 = entry().load_plain();
    STATE.original_word.set(original);
    if original.to_le_bytes() != ENTRY_WORD {
        return false;
    }
    let mut patched = original.to_le_bytes();
    patched[0] = JUMP_OPCODE;
    patched[1..JUMP_LENGTH].copy_from_slice(&(distance as i32).to_le_bytes());
    let patched = u64::from_le_bytes(patched);
    STATE.patched_word.set(patched);
    if !swap(original, patched) {
        return false;
    }
    STATE.installed.set(1);
    STATE.stage.set(CText::of(c"armed"));
    if rows {
        STATE.rows_armed.store(1, Ordering::SeqCst);
    }
    STATE.armed.store(1, Ordering::SeqCst);
    true
}

/// Arm the load's notes, after the created identities and before the load (C's created_load_arm).
pub fn load_arm() -> bool {
    if STATE.load_armed.load(Ordering::SeqCst) != 0 {
        return c_api::stats_active() != 0
            && STATE.armed.load(Ordering::SeqCst) != 0
            && STATE.installed.get() != 0;
    }
    if !arm_phase() || STATE.armed.load(Ordering::SeqCst) == 0 || STATE.installed.get() == 0 {
        return false;
    }
    if STATE.load.get().is_none() {
        STATE.load.set(OwnCells::allocate());
        if STATE.load.get().is_none() {
            return false;
        }
    }
    crate::diagnostics::mem_count::buffer(&STATE.load);
    STATE.load_armed.store(1, Ordering::SeqCst);
    STATE.load_recording.store(1, Ordering::SeqCst);
    true
}

/// Arm the load stacks diagnostic from runtime ID `min` on (1: a ring of the last notes) (C's
/// created_load_stacks_arm).
pub fn load_stacks_arm(min: u64) -> bool {
    if min == 0 {
        return false;
    }
    if STATE.load_stack.get().is_none() {
        STATE.load_stack.set(OwnCells::allocate());
        if STATE.load_stack.get().is_none() {
            return false;
        }
    }
    crate::diagnostics::mem_count::buffer(&STATE.load_stack);
    STATE.load_stack_min.set(min);
    true
}

/// The seal (first live frame): the load's objects get their IDs first, then frames are noted; false stops the
/// gate (C's created_begin_with).
pub fn begin_with(finder: Option<&Finder>) -> bool {
    let mut ok = true;
    let armed = || STATE.armed.load(Ordering::SeqCst) != 0 && STATE.installed.get() != 0;
    if armed() && STATE.load_armed.load(Ordering::SeqCst) != 0 {
        ok = load_resolve_with(finder);
        load_stacks_flush();
    }
    if armed() {
        super::frame_resolve::removed_arm();
        STATE.recording.store(1, Ordering::SeqCst);
        if ok {
            STATE.stage.set(CText::of(c"recording"));
        }
    }
    ok
}

/// The seal with X4's find, the map only when the load's notes are armed (C's created_begin).
pub fn begin() -> bool {
    let map = if STATE.load_armed.load(Ordering::SeqCst) != 0 {
        image::load_global(&universe_id::global::MAP)
    } else {
        x4::Address::NULL
    };
    begin_with(Finder::x4(map).as_ref())
}

/// The gate boundary with X4's find and map (C's created_frame).
pub fn frame(tick: u64) -> bool {
    let map = image::load_global(&universe_id::global::MAP);
    super::frame_resolve::frame_live(tick, Finder::x4(map).as_ref())
}

/// Stop noting (C's created_stop).
pub fn stop() {
    super::frame_resolve::removed_disarm();
    STATE.recording.store(0, Ordering::SeqCst);
    STATE.load_recording.store(0, Ordering::SeqCst);
}

/// world_identity_key answers created IDs too, armed after the created identities and before the load; it stays
/// set for the session (C's portable_created_arm).
pub fn portable_arm() -> bool {
    if c_api::portable_created() != 0 {
        return c_api::stats_active() != 0
            && STATE.armed.load(Ordering::SeqCst) != 0
            && STATE.installed.get() != 0;
    }
    if !arm_phase() || STATE.armed.load(Ordering::SeqCst) == 0 || STATE.installed.get() == 0 {
        return false;
    }
    c_api::portable_created_set();
    true
}

/// The stop: noting ends and AssignNewID gets its word back. The tables stay: Lua may ask after the stop and a
/// hook in flight may still append (C's created_restore).
pub fn restore() {
    stop();
    if STATE.installed.get() == 0 {
        return;
    }
    let restored = swap(STATE.patched_word.get(), STATE.original_word.get());
    STATE.restored.set(i32::from(restored));
    if restored {
        STATE.installed.set(0);
    }
}
