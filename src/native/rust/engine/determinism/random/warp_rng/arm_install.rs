//! Arming, the gate's tick check and the stop: the pins, the constructor's jump to its thunk slot (one 8-byte
//! compare-and-swap of its prologue) and our hook in WarpEvent's Dispatch slot.
use core::ffi::CStr;

use x4::hook::Code;
use x4::mem::hash_ok_at;
use x4::thunk::Slot;
use x4::{Address, CText, Ordering, gate, image, patch};

use super::c_api;
use super::passage_note;
use super::state::STATE;
use super::types::{
    CTOR, CTOR_DISPATCH_OFFSET, CTOR_SHA, CTOR_SIZE, CTOR_TAIL_SHA, CTOR_THUNK, DIRECTION, DIRECTION_SHA,
    DIRECTION_SIZE, DISPATCH, DISPATCH_SHA, DISPATCH_SIZE, DispatchFn, ENTRY, FRAME_BLOCK, FRAME_BLOCK_SHA,
    FRAME_BLOCK_SIZE, FrameNote, GTRT, GTRT_SHA, GTRT_SIZE, JUMP_LENGTH, JUMP_OPCODE, OBSERVE, OrdinalSlot,
    PLACE, PLACE_SHA, PLACE_SIZE, Poster, SPLIT,
};

/// `size` bytes at the 9.00 RVA `rva` hold the digest `sha` (C's hash_ok of X4P).
fn pinned(rva: u32, size: u32, sha: &CStr) -> bool {
    hash_ok_at(image::p(rva), size, sha)
}

/// Dispatch, OnWarpEvent's place block, the push direction and the constructor's tail hold their pinned
/// bytes (C's wr_pins).
pub fn pins() -> bool {
    pinned(DISPATCH, DISPATCH_SIZE, DISPATCH_SHA)
        && pinned(PLACE, PLACE_SIZE, PLACE_SHA)
        && pinned(DIRECTION, DIRECTION_SIZE, DIRECTION_SHA)
        && pinned(CTOR + JUMP_LENGTH as u32, CTOR_SIZE - JUMP_LENGTH as u32, CTOR_TAIL_SHA)
}

/// Our hook's address (the C name wr_dispatch: the export itself).
fn hook() -> Address {
    Code::of::<DispatchFn>(c_api::c_functions::wr_dispatch).address()
}

/// Whether the Dispatch slot and the constructor still hold what we put there (C's wr_owned).
pub fn owned() -> bool {
    (STATE.installed.get() == 0 || image::address(ENTRY).load_plain::<Address>() == hook())
        && (STATE.ctor_installed.get() == 0
            || image::address(CTOR).load_plain::<u64>() == STATE.ctor_patched_word.get())
}

/// The constructor's first 8 bytes from `expected` to `value` (C's wr_ctor_swap).
fn ctor_swap(expected: u64, value: u64) -> bool {
    patch::swap_code::<u64>(image::address(CTOR), expected, value)
}

/// The constructor's prologue jumps to its thunk slot's dispatch jump, the whole body pinned first (C's
/// wr_ctor_install).
fn ctor_install() -> bool {
    if !pinned(CTOR, CTOR_SIZE, CTOR_SHA) {
        return false;
    }
    let slot = Slot::at(CTOR_THUNK);
    let Some(code) = slot.code() else {
        return false;
    };
    let target = code.address().value().wrapping_add(CTOR_DISPATCH_OFFSET) as i64;
    let distance = target.wrapping_sub(image::address(CTOR).value().wrapping_add(JUMP_LENGTH) as i64);
    if distance < i64::from(i32::MIN) || distance > i64::from(i32::MAX) || !slot.ready() {
        return false;
    }
    let original = image::address(CTOR).load_plain::<u64>();
    STATE.ctor_original_word.set(original);
    let mut patched = original.to_le_bytes();
    patched[0] = JUMP_OPCODE;
    patched[1..JUMP_LENGTH].copy_from_slice(&(distance as i32).to_le_bytes());
    let patched = u64::from_le_bytes(patched);
    STATE.ctor_patched_word.set(patched);
    if !ctor_swap(original, patched) {
        return false;
    }
    STATE.ctor_installed.set(1);
    true
}

/// The constructor's bytes back; a foreign value stays (C's wr_ctor_restore).
fn ctor_restore() {
    let (patched, original) = (STATE.ctor_patched_word.get(), STATE.ctor_original_word.get());
    if STATE.ctor_installed.get() != 0 && ctor_swap(patched, original) {
        STATE.ctor_installed.set(0);
    }
}

/// A refusal with its stage.
fn refuse(stage: &'static core::ffi::CStr) -> bool {
    STATE.stage.set(CText::of(stage));
    false
}

/// Before the first admitted frame, on the MoveWorker, with the world identities (C's wr_arm).
pub fn arm(mode: i32) -> bool {
    if STATE.installed.get() != 0 {
        // An identical rerun after a loading-UI reload.
        return gate::active() && mode == STATE.mode.get();
    }
    if (mode != SPLIT && mode != OBSERVE)
        || !gate::active()
        || (gate::boot_mode() != 0 && gate::boot_phase() != 0)
        || gate::tick() != 0
        || !gate::on_frame_thread()
    {
        return false;
    }
    if !c_api::world_identity_installed() {
        return refuse(c"needs");
    }
    if !pins() {
        return refuse(c"pins");
    }
    for counter in [&STATE.calls, &STATE.failures, &STATE.rows, &STATE.constructed] {
        counter.store(0, Ordering::SeqCst);
    }
    for counter in [
        &STATE.admitted,
        &STATE.keyed,
        &STATE.unmapped,
        &STATE.foreign,
        &STATE.outside,
        &STATE.full,
        &STATE.drew,
        &STATE.draws,
        &STATE.unknown,
        &STATE.attributed,
    ] {
        counter.set(0);
    }
    STATE.tick.set(u64::MAX);
    STATE.slots.fill(OrdinalSlot::ZERO);
    STATE.posters.fill(Poster::ZERO);
    STATE.framed.store(0, Ordering::SeqCst);
    STATE.frames.fill(FrameNote::ZERO);
    passage_note::arm();
    STATE.frame_ok.set(i32::from(pinned(FRAME_BLOCK, FRAME_BLOCK_SIZE, FRAME_BLOCK_SHA)));
    STATE.gtrt_ok.set(i32::from(pinned(GTRT, GTRT_SIZE, GTRT_SHA)));
    if !ctor_install() {
        return refuse(c"ctor");
    }
    STATE.mode.set(mode);
    STATE.active.store(1, Ordering::SeqCst);
    if !c_api::slot_swap(image::address(DISPATCH), hook()) {
        STATE.active.store(0, Ordering::SeqCst);
        ctor_restore();
        return refuse(c"entry");
    }
    STATE.installed.set(1);
    STATE.restored.set(0);
    STATE.stage.set(CText::of(c"armed"));
    true
}

/// The gate's tick check: false stops the gate with 143 (C's wr_check).
pub fn check() -> bool {
    if STATE.failures.load(Ordering::SeqCst) != 0 {
        return refuse(c"exception");
    }
    let why = if !owned() {
        c"entry_changed"
    } else if !pins() {
        c"block_changed"
    } else {
        return true;
    };
    STATE.stage.set(CText::of(why));
    STATE.failures.fetch_add(1, Ordering::SeqCst);
    false
}

/// At the stop: the constructor and the Dispatch slot back; a foreign value stays (C's wr_restore).
pub fn restore() {
    STATE.active.store(0, Ordering::SeqCst);
    ctor_restore();
    if STATE.installed.get() == 0 {
        return;
    }
    if !c_api::slot_swap(hook(), image::address(DISPATCH)) {
        return;
    }
    STATE.installed.set(0);
    STATE.restored.set(i32::from(STATE.ctor_installed.get() == 0));
}
