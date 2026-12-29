//! Restore this module's instructions in a copy before verifying each pinned code range.
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, image, mem};

use super::super::c_api;
use super::super::types::{CALLS, JUMPS, PIN_COUNT, SITES};
use super::super::x4_needs::{CALL_SITES, JUMP_SITES, LOADS, PINS};
use super::forms_read;

/// Shared work area for the serial arm and check turns, with the original pin size limit.
static COPY: Cell<[u8; 0x700]> = Cell::new([0; 0x700]);
/// First pin-check failure diagnostic (`kind`: 0=none, 1=oversize, 2=read, 3=original, 4=hash).
static FAIL_KIND: AtomicU32 = AtomicU32::new(0);
/// The pin's place in its list.
static FAIL_IDX: AtomicU32 = AtomicU32::new(0);
/// The pin's address, from the start of the image.
static FAIL_RVA: AtomicU32 = AtomicU32::new(0);
/// The pin's group.
static FAIL_GROUP: AtomicU32 = AtomicU32::new(0);
/// The pin's size.
static FAIL_SIZE: AtomicU32 = AtomicU32::new(0);
/// The first bytes found there.
static FAIL_HEAD: AtomicU64 = AtomicU64::new(0);

/// Record the first pin verification failure so `REGION_CAMERA_STOP` names the exact pin and bytes.
fn note_fail(idx: usize, rva: u32, group: u8, size: u32, kind: u32, bytes: &[u8]) {
    let mut head = [0u8; 8];
    let n = bytes.len().min(8);
    head[..n].copy_from_slice(&bytes[..n]);
    FAIL_IDX.store(idx as u32, Relaxed);
    FAIL_RVA.store(rva, Relaxed);
    FAIL_GROUP.store(u32::from(group), Relaxed);
    FAIL_SIZE.store(size, Relaxed);
    FAIL_HEAD.store(u64::from_le_bytes(head), Relaxed);
    FAIL_KIND.store(kind, Release);
}

/// Append `pin_fail=<idx>:<rva>:<group>:<size>:<kind>:<head>` to the status row only when a pin check failed.
pub fn fail_status(row: &mut Row<'_>) {
    let kind = FAIL_KIND.load(Acquire);
    if kind == 0 {
        return;
    }
    row.key("pin_fail").append_uint(FAIL_IDX.load(Relaxed));
    row.append_text(":").append_hex(FAIL_RVA.load(Relaxed));
    row.append_text(":").append_uint(FAIL_GROUP.load(Relaxed));
    row.append_text(":").append_uint(FAIL_SIZE.load(Relaxed));
    row.append_text(":").append_uint(kind);
    row.append_text(":").append_hex64(FAIL_HEAD.load(Relaxed));
}

/// The pin must contain the whole instruction, including its opcode.
fn offset(rva: u32, size: u32, at: u32, width: u32) -> Option<usize> {
    if at < rva || at.wrapping_add(width) > rva.wrapping_add(size) {
        return None;
    }
    Some((at - rva) as usize)
}

/// Restore in place, leaving earlier changes visible if a later instruction is foreign.
pub fn original(rva: u32, copy: &mut [u8]) -> bool {
    let size = copy.len() as u32;
    for i in 0..SITES as u32 {
        let site = LOADS.at(i as usize);
        if let Some(start) = offset(rva, size, site.rva, 7) {
            if forms_read::site_state(i) < 0 {
                return false;
            }
            copy[start..start + 7].copy_from_slice(&forms_read::original(i));
        }
    }
    for i in 0..CALLS {
        let call = CALL_SITES.at(i as usize);
        if let Some(start) = offset(rva, size, call.rva, 5) {
            if forms_read::call_state(i) < 0 {
                return false;
            }
            let distance = forms_read::rel_to(call.rva, image::address(call.target));
            copy[start + 1..start + 5].copy_from_slice(&distance.to_ne_bytes());
        }
    }
    for i in 0..JUMPS {
        let jump = JUMP_SITES.at(i as usize);
        if let Some(start) = offset(rva, size, jump.rva, 7) {
            if forms_read::jump_state(i) < 0 {
                return false;
            }
            copy[start..start + 7].copy_from_slice(&forms_read::jump_original(i));
        }
    }
    // X4MP_LOAD_TRAFFIC_ONCE's word.
    super::super::load_traffic::original(rva, copy)
}

/// Read, restore both the camera and highway player instructions, then check the exact digest.
fn verify(groups: u32, work: &mut [u8]) -> bool {
    for i in 0..PIN_COUNT {
        let pin = PINS.at(i);
        if groups & (1 << pin.group) == 0 {
            continue;
        }
        let Some(bytes) = work.get_mut(..pin.size as usize) else {
            note_fail(i, pin.rva, pin.group, pin.size, 1, &[]);
            return false;
        };
        if !image::address(pin.rva).read_into(bytes) {
            note_fail(i, pin.rva, pin.group, pin.size, 2, &[]);
            return false;
        }
        if !original(pin.rva, bytes) {
            note_fail(i, pin.rva, pin.group, pin.size, 3, bytes);
            return false;
        }
        c_api::restore_highway(pin.rva, bytes);
        crate::perf::camera_guard::restore_in_copy(pin.rva, bytes);
        if !mem::hash_ok_c(bytes, pin.sha.as_ptr()) {
            note_fail(i, pin.rva, pin.group, pin.size, 4, bytes);
            return false;
        }
    }
    true
}

/// Stop at the first pin that fails for the selected groups.
pub fn pins_ok(groups: u32) -> i32 {
    i32::from(COPY.with_mut(|work| verify(groups, work)))
}
