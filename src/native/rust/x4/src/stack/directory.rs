//! Probe only the two headers the C walk reads. The engine selects the active exception directory.
use core::sync::atomic::{Ordering, fence};

use crate::{image, mem, os};

use super::runtime::{
    Region, Runtime, x4uw_unwind_image_table, x4uw_unwind_pdata_rva_now, x4uw_unwind_pdata_size_now,
};

/// One guarded DOS header read. The NT offset is a signed LONG.
fn nt_address(base: *const u8) -> Option<*const u8> {
    let mut dos = [0; 64];
    if !mem::read_bytes(base, &mut dos) || &dos[..2] != b"MZ" {
        return None;
    }
    let offset = i32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]);
    Some(base.wrapping_offset(offset as isize))
}

/// One guarded IMAGE_NT_HEADERS64 read, including the file header and the whole optional header.
fn nt_header(address: *const u8) -> Option<[u8; 264]> {
    let mut nt = [0; 264];
    (mem::read_bytes(address, &mut nt) && &nt[..4] == b"PE\0\0").then_some(nt)
}

/// A DWORD in the optional header, after the signature and the file header.
fn field(nt: &[u8; 264], offset: usize) -> u32 {
    let at = 24 + offset;
    u32::from_le_bytes([nt[at], nt[at + 1], nt[at + 2], nt[at + 3]])
}

/// A missing DOS header permits a mapped copy. A present header requires an exact directory match.
#[unsafe(no_mangle)]
extern "C" fn unwind_headers_match(base: *const u8) -> i32 {
    const EXCEPTION: usize = 3;
    const DIRECTORY: usize = 112 + 8 * EXCEPTION;
    let Some(at) = nt_address(base) else {
        return 1;
    };
    let Some(nt) = nt_header(at) else {
        return 0;
    };
    i32::from(
        u16::from_le_bytes([nt[24], nt[25]]) == 0x20b
            && field(&nt, 108) > EXCEPTION as u32
            && field(&nt, DIRECTORY) == x4uw_unwind_pdata_rva_now()
            && field(&nt, DIRECTORY + 4) == x4uw_unwind_pdata_size_now(),
    )
}

/// The separate presence check deliberately probes the DOS header again.
#[unsafe(no_mangle)]
extern "C" fn unwind_has_dos(base: *const u8) -> i32 {
    i32::from(nt_address(base).is_some())
}

/// The cache probes require a signature and a live base before reading SizeOfImage.
pub(super) fn image_size(base: *const u8) -> Option<u64> {
    if base.is_null() {
        return None;
    }
    let nt = nt_header(nt_address(base)?)?;
    Some(field(&nt, 56).into())
}

/// Write all four cache fields before changing the state to ready.
fn prepare(state: &Runtime) -> Option<()> {
    let base = image::base();
    let span = image_size(base)?;
    let mut count = 0;
    // SAFETY: the engine checks its table with guarded reads and returns a count into our local word.
    let table = unsafe { x4uw_unwind_image_table(base, &mut count) };
    if table.is_null() || count == 0 {
        return None;
    }
    // SAFETY: only the thread that changed 0 to 3 writes the cache, before publication.
    unsafe {
        state.table.write(table);
        state.table_count.write(count);
        state.image_base.write(base as u64);
        state.image_span.write(span);
    }
    Some(())
}

/// A single preparer. Other callers can immediately take the Windows fallback.
fn prepare_once(word: &crate::AtomicI32, body: impl FnOnce() -> Option<()>) {
    if word.compare_exchange(0, 3, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let next = if body().is_some() {
        fence(Ordering::SeqCst);
        1
    } else {
        2
    };
    word.swap(next, Ordering::SeqCst);
}

/// The first Windows lookup in the active image prepares the engine's cache.
#[unsafe(no_mangle)]
extern "C" fn x4b5_prepare_image(state: &Runtime) {
    prepare_once(state.image_state, || prepare(state));
}

/// Use this function's own allocation for the gate module, never the game's image.
pub(super) fn prepare_own(state: &Runtime) {
    prepare_once(state.own_state, || {
        let (_, m) = os::query_region(prepare_own as *const () as usize)?;
        let span = image_size(m.allocation_base as *const u8)?;
        // SAFETY: this is the sole preparer of the two permanent gate cache words.
        unsafe {
            state.own_base.write(m.allocation_base as u64);
            state.own_span.write(span);
        }
        Some(())
    });
}

/// The audit accepts any nonzero query result. The engine decides which regions to keep.
#[unsafe(no_mangle)]
extern "C" fn unwind_region_at(
    at: usize,
    base: *mut usize,
    size: *mut usize,
    state: *mut u32,
    kind: *mut u32,
    protect: *mut u32,
) -> i32 {
    let Some((_, m)) = os::query_region(at) else {
        return 0;
    };
    // SAFETY: the five fields are caller-owned local outputs.
    unsafe {
        base.write(m.base);
        size.write(m.region);
        state.write(m.state);
        kind.write(m.kind);
        protect.write(m.protect);
    }
    1
}

/// Publish a scanned region before incrementing the C-visible count.
#[unsafe(no_mangle)]
extern "C" fn x4b5_save_region(state: &Runtime, i: u32, base: usize, size: usize, protect: u32) {
    // SAFETY: the engine's audit scan checked the fixed array bound and is its only writer.
    unsafe {
        state.regions.add(i as usize).write(Region { base, size, protect });
        state.region_count.write(state.region_count.read().wrapping_add(1));
    }
}
