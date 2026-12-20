//! X4's image: 9.00 RVAs (what the facts and the sources name) and their addresses in the running build.
//!
//! The map itself is the C gate's (x4/builds.h with the generated build table): one implementation, reached
//! through the bridge. These are the Rust spellings of X4P, X4B, X4R, X4RB and X4REL.
use core::ffi::CStr;

use crate::address::Address;
use crate::bridge;
use crate::facts::Global;
use crate::mem::{self, Plain};

/// The image's size in X4 9.00 (end of the last section); addresses at or past it are not X4's code or data.
pub const IMAGE_SPAN: u32 = crate::generated::image::rva::END;

/// The image base (or a test's stand-in for it); null before the gate verified X4.
#[inline]
pub fn base() -> *mut u8 {
    // SAFETY: a plain getter of a C static.
    unsafe { bridge::x4c_image() }
}

/// The running build's RVA of a 9.00 RVA.
#[inline]
pub fn rva(rva900: u32) -> usize {
    // SAFETY: a pure function of the build table.
    unsafe { bridge::x4c_rva(rva900 as usize) }
}

/// Whether the running build's table maps a 9.00 RVA (always on 9.00): `rva` answers an unmapped one with itself,
/// so a module checks its RVAs here and refuses to arm instead of reading another build's memory there.
#[inline]
pub fn mapped(rva900: u32) -> bool {
    // SAFETY: a pure function of the build table.
    unsafe { bridge::x4c_rva_mapped(rva900 as usize) != 0 }
}

/// The 9.00 RVA of a running build's RVA (X4_NO_RVA when the 9.00 image has no counterpart).
#[inline]
pub fn rva900(rva_now: usize) -> usize {
    // SAFETY: a pure function of the build table.
    unsafe { bridge::x4c_rva900(rva_now) }
}

/// X4P: the address of a 9.00 RVA in the running image.
#[inline]
pub fn p(rva900: u32) -> *mut u8 {
    base().wrapping_add(rva(rva900))
}

/// X4B: the address of a 9.00 RVA in an image stand-in at `base`.
#[inline]
pub fn b(base: *const u8, rva900: u32) -> *const u8 {
    base.wrapping_add(rva(rva900))
}

/// X4R: the 9.00 RVA of an address in the image (as C, the difference is taken whatever the pointer).
#[inline]
pub fn r(pointer: *const u8) -> u32 {
    rva900((pointer as usize).wrapping_sub(base() as usize)) as u32
}

/// X4REL: the 9.00 RVA a rel32 reaches, `end` the 9.00 RVA of the instruction's end.
#[inline]
pub fn rel(end900: u32, rel32: i32) -> u32 {
    rva900((rva(end900) as i64).wrapping_add(i64::from(rel32)) as usize) as u32
}

/// The 9.00 RVA of `pointer` when the image is known and image <= pointer < X4B(image, end900), cut to 32 bits as
/// C's `(uint32_t)X4RB(image, pointer)`; None otherwise. ONE call into C (a hot path's vtable RVA, C's
/// event_rng_rva), where `base`, `b` and `rva900` make three to six.
#[inline]
pub fn rva900_in(pointer: u64, end900: u32) -> Option<u32> {
    // SAFETY: a pure function of the image base and the build table.
    let answer = unsafe { bridge::x4c_rva900_in_image(pointer, end900) };
    (answer != u64::MAX).then_some(answer as u32)
}

/// C's X4EXPECT(rva900, bytes, len): the running build's bytes for these 9.00 code bytes at that RVA when the build
/// table has a row for them (a moved rel32 or RIP-relative field), else `bytes` themselves.
pub fn expect_bytes(rva900: u32, bytes: &[u8]) -> &[u8] {
    // SAFETY: x4_expect answers `bytes` or a row of the generated build table (static, `bytes.len()` long).
    unsafe {
        let at = bridge::x4c_expect(rva900 as usize, bytes.as_ptr(), bytes.len());
        if at.is_null() { bytes } else { core::slice::from_raw_parts(at, bytes.len()) }
    }
}

/// Inside the image: base <= pointer < X4P(IMAGE_SPAN).
#[inline]
pub fn contains(pointer: *const u8) -> bool {
    pointer >= base().cast_const() && pointer < p(IMAGE_SPAN).cast_const()
}

/// An X4 global (a fact) read through the gate's guarded read; None when unreadable.
#[inline]
pub fn read_global<T: Plain>(global: &Global) -> Option<T> {
    mem::read::<T>(p(global.rva))
}

/// A pointer-sized X4 global read as X4's own code reads it (a plain load, no guard): g_Universe and the like,
/// which live as long as the image. NULL before X4 made it.
#[inline]
pub fn load_global(global: &Global) -> Address {
    Address::new(mem::image_load_ptr(p(global.rva)) as usize)
}

/// C's X4B(base, rva): the address of a 9.00 RVA in an image stand-in at `base` (tests) or the image.
#[inline]
pub fn address_in(base: Address, rva900: u32) -> Address {
    base.offset(rva(rva900))
}

/// An X4 image global read as X4's own code reads it (a plain volatile load, no guard), for globals that live as
/// long as the image (C's `*(volatile T *)X4P(rva)`).
#[inline]
pub fn load_value<T: Plain>(global: &Global) -> T {
    // SAFETY: a fact's global of the running image (mapped for the process); any bytes are a valid T (Plain).
    unsafe { crate::mem::load_volatile(p(global.rva).cast::<T>()) }
}

/// An X4 global read as `load_value` reads it, at the fact's RVA in the running build relative to `base` instead
/// of the running image (C's `*(volatile T *)X4B(base, rva)`, relocated per build like `address_in`, where a C test
/// points the base at a stand-in region).
#[inline]
pub fn load_value_in<T: Plain>(base: Address, global: &Global) -> T {
    // SAFETY: C's contract for X4B: `base` is the image or a stand-in region the C test maps over the fact's RVA;
    // any bytes are a valid T (Plain).
    unsafe { crate::mem::load_volatile(address_in(base, global.rva).as_c().cast::<T>()) }
}

/// An X4 global stored as `store_value` stores it, at the fact's RVA in the running build relative to `base` (C's
/// `*(volatile T *)X4B(base, rva) = v`).
#[inline]
pub fn store_value_in<T: Plain>(base: Address, global: &Global, value: T) {
    // SAFETY: as load_value_in; the region is writable there, as C writes it.
    unsafe { crate::mem::store_volatile(address_in(base, global.rva).as_c().cast::<T>(), value) }
}

/// Store an X4 image global as X4's own code stores it (a plain volatile store, C's `*(volatile T *)X4P(rva) = v`):
/// the module writes X4's state there, as the C does.
#[inline]
pub fn store_value<T: Plain>(global: &Global, value: T) {
    // SAFETY: a fact's writable global of the running image (its .data), stored as C stores it.
    unsafe { crate::mem::store_volatile(p(global.rva).cast::<T>(), value) }
}

/// X4P as an Address: the running image's address of a 9.00 RVA.
#[inline]
pub fn address(rva900: u32) -> Address {
    Address::new(p(rva900) as usize)
}

/// C's X4R as size_t: the 9.00 RVA of any address (not cut to 32 bits; outside the image a large number, as C's).
#[inline]
pub fn rva900_of(address: Address) -> usize {
    rva900((address.value() as isize).wrapping_sub(base() as isize) as usize)
}

/// C's `!memcmp(X4P(rva900), text, strlen(text) + 1)`: whether the running image holds `text` and its NUL at a 9.00
/// RVA (plain reads of the image, no guard and no patch-aware view; a fault there faults as C's).
#[inline]
pub fn text_is(rva900: u32, text: &CStr) -> bool {
    holds_bytes(address(rva900), text.to_bytes_with_nul())
}

/// C's `!memcmp(X4B(base, rva900), text, strlen(text) + 1)`: `text_is` in the image or a C test's stand-in at `base`.
#[inline]
pub fn text_is_in(base: Address, rva900: u32, text: &CStr) -> bool {
    holds_bytes(address_in(base, rva900), text.to_bytes_with_nul())
}

/// C's `!memcmp(X4P(rva900), bytes, n)`: the running image holds `bytes` at a 9.00 RVA (plain reads, no guard; a
/// fault there faults as C's).
#[inline]
pub fn bytes_are(rva900: u32, bytes: &[u8]) -> bool {
    holds_bytes(address(rva900), bytes)
}

/// C's `!memcmp(X4B(base, rva900), bytes, n)`: the image or a C test's stand-in at `base` holds `bytes` there.
#[inline]
pub fn bytes_are_in(base: Address, rva900: u32, bytes: &[u8]) -> bool {
    holds_bytes(address_in(base, rva900), bytes)
}

/// C's `memcpy(out, X4B(base, rva900), N)`: N bytes of the image or a C test's stand-in at `base` (plain reads).
#[inline]
pub fn bytes_in<const N: usize>(base: Address, rva900: u32) -> [u8; N] {
    // SAFETY: as bytes_are: C's contract for its plain memcpy of the image.
    unsafe { address_in(base, rva900).as_c().cast::<[u8; N]>().read_unaligned() }
}

/// Whether the bytes at `at` are `bytes` (C's memcmp answering 0; plain reads).
#[inline]
fn holds_bytes(at: Address, bytes: &[u8]) -> bool {
    // SAFETY: C's contract for its memcmp of the image: `at` is in the image (or a C test's stand-in mapped over the
    // RVA) with bytes.len() readable bytes there, which nobody writes; a fault there faults as C's memcmp.
    let image_bytes = unsafe { core::slice::from_raw_parts(at.as_c().cast_const(), bytes.len()) };
    image_bytes == bytes
}

/// The bytes of `call rel32` (an x86 instruction, not an X4 number).
const CALL_REL32_BYTES: usize = 5;
/// The opcode of `call rel32`.
const CALL_REL32_OPCODE: u8 = 0xe8;

/// The 9.00 RVA a `call rel32` ending at `return_rva` calls (a stack frame's caller); None when the 5 bytes before
/// it are unreadable or not such a call.
pub fn call_target_before(return_rva: u32) -> Option<u32> {
    let at = Address::new((p(return_rva) as usize).wrapping_sub(CALL_REL32_BYTES));
    let call = at.read::<[u8; CALL_REL32_BYTES]>()?;
    if call[0] != CALL_REL32_OPCODE {
        return None;
    }
    Some(rel(return_rva, i32::from_le_bytes([call[1], call[2], call[3], call[4]])))
}
