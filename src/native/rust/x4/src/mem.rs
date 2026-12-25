//! Reads of X4's memory: the gate's one guarded read (read_local in the C unit (core/gate.c)), never a plain dereference.
//!
//! X4 frees objects under us; a read of freed or decommitted memory fails (false / None) instead of faulting. The
//! read also counts, honours the fast-read switch and shows other modules' patched code as X4's original bytes,
//! so a pin hashed from Rust sees what a pin hashed from C sees.
use core::ffi::c_void;
use core::mem::MaybeUninit;

use crate::{bridge, guard_small};

/// Types any byte pattern is a valid value of (integers, floats, raw pointers, arrays of them).
///
/// # Safety
/// Implement only for plain-old-data types: no padding that matters, every bit pattern valid.
pub unsafe trait Plain: Copy {}

// SAFETY: integers, floats and raw pointers accept every bit pattern.
unsafe impl Plain for u8 {}
// SAFETY: as above.
unsafe impl Plain for i8 {}
// SAFETY: as above.
unsafe impl Plain for u16 {}
// SAFETY: as above.
unsafe impl Plain for i16 {}
// SAFETY: as above.
unsafe impl Plain for u32 {}
// SAFETY: as above.
unsafe impl Plain for i32 {}
// SAFETY: as above.
unsafe impl Plain for u64 {}
// SAFETY: as above.
unsafe impl Plain for i64 {}
// SAFETY: as above.
unsafe impl Plain for usize {}
// SAFETY: as above.
unsafe impl Plain for f32 {}
// SAFETY: as above.
unsafe impl Plain for f64 {}
// SAFETY: as above.
unsafe impl<T> Plain for *mut T {}
// SAFETY: as above.
unsafe impl<T> Plain for *const T {}
// SAFETY: arrays of plain values are plain.
unsafe impl<T: Plain, const N: usize> Plain for [T; N] {}

/// T at any alignment: a volatile access through it is one plain `mov` as C's `*(volatile T *)p` compiles to on x64,
/// and a debug build does not refuse an address that is not aligned for T (C's code does not either).
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Unaligned<T: Copy>(T);

/// C's `*(volatile T *)p` at any alignment.
///
/// # Safety
/// `p` is readable for `size_of::<T>()` bytes (the C's own contract at that place).
#[inline(always)]
pub(crate) unsafe fn load_volatile<T: Plain>(p: *const T) -> T {
    // SAFETY: the caller's contract; Unaligned<T> has alignment 1 and T's size, any bytes are a valid T (Plain).
    unsafe { p.cast::<Unaligned<T>>().read_volatile().0 }
}

/// C's `*(volatile T *)p = value` at any alignment.
///
/// # Safety
/// `p` is writable for `size_of::<T>()` bytes (the C's own contract at that place).
#[inline(always)]
pub(crate) unsafe fn store_volatile<T: Plain>(p: *mut T, value: T) {
    // SAFETY: the caller's contract; Unaligned<T> has alignment 1 and T's size.
    unsafe { p.cast::<Unaligned<T>>().write_volatile(Unaligned(value)) }
}

/// `n` bytes at `source` into `dest`: a small read directly when that is on (guard_small), else the gate's read.
///
/// # Safety
/// `dest` is writable for `n` bytes.
#[inline(always)]
unsafe fn read_raw(source: *const u8, dest: *mut u8, n: usize) -> bool {
    let mode = guard_small::mode_for(source, n);
    if mode == 2 {
        // SAFETY: the caller's contract; mode_for allowed the read.
        return unsafe { guard_small::copy(dest, source, n) };
    }
    // SAFETY: the C read is guarded (a fault fails the read) and writes at most n bytes into dest.
    let ok = unsafe { bridge::x4c_read(source.cast(), dest.cast(), n) != 0 };
    if mode == 1 {
        // SAFETY: a read that answered yes wrote the n bytes at dest.
        guard_small::compare(source, n, ok.then(|| unsafe { core::slice::from_raw_parts(dest, n) }));
    }
    ok
}

/// The bytes at `source` into `dest`; false when any of them is unreadable (then `dest` may be partly written).
#[inline]
pub fn read_bytes(source: *const u8, dest: &mut [u8]) -> bool {
    // SAFETY: dest is a live slice of dest.len() bytes.
    unsafe { read_raw(source, dest.as_mut_ptr(), dest.len()) }
}

/// A value at `source`, None when unreadable.
#[inline]
pub fn read<T: Plain>(source: *const u8) -> Option<T> {
    let mut value = MaybeUninit::<T>::uninit();
    // SAFETY: the guarded read writes size_of::<T>() bytes or fails; T accepts any bytes (Plain).
    let ok = unsafe { read_raw(source, value.as_mut_ptr().cast::<u8>(), size_of::<T>()) };
    // SAFETY: on success every byte of value was written, and any bytes are a valid T.
    if ok { Some(unsafe { value.assume_init() }) } else { None }
}

/// A value at `base + offset`, None when unreadable.
#[inline]
pub fn read_at<T: Plain>(base: *const u8, offset: usize) -> Option<T> {
    read(base.wrapping_add(offset))
}

/// C's `read_local(source,&x,size)` into an existing value: on failure the value may be partly written, as in C.
#[inline]
pub fn read_into<T: Plain>(source: *const u8, value: &mut T) -> bool {
    // SAFETY: the guarded read writes at most size_of::<T>() bytes into value; T accepts any bytes (Plain).
    unsafe { read_raw(source, (value as *mut T).cast(), size_of::<T>()) }
}

#[cfg(windows)]
unsafe extern "system" {
    fn WriteProcessMemory(
        process: *mut c_void,
        address: *mut c_void,
        data: *const c_void,
        length: usize,
        written: *mut usize,
    ) -> i32;
}
#[cfg(not(windows))]
use crate::platform::win32::WriteProcessMemory;

/// `bytes` written at `dest` as the modules' C writes X4's memory (predict_write, hitn_write, pfire_write_byte):
/// `WriteProcessMemory(GetCurrentProcess(), dest, bytes, n, &done) && done == n`. Windows checks the range: a
/// write to unmapped, reserved or read-only memory fails (false) instead of faulting, and Windows itself lifts and
/// restores the protection of code (execute-read) pages and flushes them. NULL is passed on as C passes it (the
/// call fails); a C caller that tests `destination &&` first keeps that test in the module.
#[inline]
pub fn write_bytes(dest: *mut u8, bytes: &[u8]) -> bool {
    let mut done = 0usize;
    // SAFETY: Windows checks the destination range and answers failure; `bytes` is a live slice read for its length.
    let ok = unsafe {
        WriteProcessMemory(
            crate::os::GetCurrentProcess(),
            dest.cast(),
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut done,
        ) != 0
    };
    ok && done == bytes.len()
}

/// A pin: the SHA-256 of `bytes` (already copied out of X4) against the 64-hex `expected`, mapped to the running
/// build and cached by the address of `bytes` exactly as the C gate's hash_ok does. `expected` ends with a NUL.
#[inline]
pub fn hash_ok(bytes: &[u8], expected: &core::ffi::CStr) -> bool {
    // SAFETY: the C function reads bytes.len() bytes from a live slice and a NUL-terminated string.
    unsafe { bridge::x4c_hash_ok(bytes.as_ptr().cast(), bytes.len() as u32, expected.as_ptr()) != 0 }
}

/// A pin over memory in place (image bytes): C's hash_ok(X4P(rva), size, sha).
#[inline]
pub fn hash_ok_at(data: *const u8, length: u32, expected: &core::ffi::CStr) -> bool {
    // SAFETY: the C function hashes [data, data+length) through the original-byte view; the caller names image
    // bytes the gate already verified as mapped (as every C caller of hash_ok does).
    unsafe { bridge::x4c_hash_ok(data.cast(), length, expected.as_ptr()) != 0 }
}

/// Our own memory (a page this crate allocated, or a C test's buffer standing in for it): a plain store.
///
/// The page pointer comes from the module's own state; X4 reads these words concurrently, so each is one aligned
/// 8-byte store (volatile: the compiler may not merge or drop it).
#[inline]
pub fn own_store_u64(page: *mut u8, offset: usize, value: u64) {
    // SAFETY: `page` is the module's own page (allocated by patch::alloc_near or a test's stand-in) of at least
    // offset+8 bytes, 8-aligned at offset.
    unsafe { page.add(offset).cast::<u64>().write_volatile(value) }
}

/// A word of our own page (see `own_store_u64`).
#[inline]
pub fn own_load_u64(page: *const u8, offset: usize) -> u64 {
    // SAFETY: as own_store_u64.
    unsafe { page.add(offset).cast::<u64>().read_volatile() }
}

/// Zero `[offset, offset+length)` of our own page (see `own_store_u64`).
#[inline]
pub fn own_zero(page: *mut u8, offset: usize, length: usize) {
    // SAFETY: as own_store_u64, for the whole range.
    unsafe { core::ptr::write_bytes(page.add(offset), 0, length) }
}

/// Copy bytes into our own page or a C caller's output buffer of at least `bytes.len()` bytes.
#[inline]
pub fn own_copy(dest: *mut u8, bytes: &[u8]) {
    // SAFETY: dest is our own memory or a C out-parameter sized by the C prototype (e.g. `unsigned char out[6]`).
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, bytes.len()) }
}

/// Bytes of our own memory or of a C caller's input buffer of `length` bytes (C's `const unsigned char *`).
#[inline]
pub fn own_slice<'a>(source: *const u8, length: usize) -> &'a [u8] {
    if length == 0 {
        return &[];
    }
    // SAFETY: source is a C in-parameter of `length` bytes (the C prototype's contract), live for the call.
    unsafe { core::slice::from_raw_parts(source, length) }
}

/// Bytes of the image read in place without the guard: only for image ranges the gate verified (pins passed), as
/// C's memcmp(X4P(rva), ...) does.
#[inline]
pub fn image_slice<'a>(at: *const u8, length: usize) -> &'a [u8] {
    // SAFETY: the caller names a verified range of the mapped image (or a test's stand-in), live for the process.
    unsafe { core::slice::from_raw_parts(at, length) }
}

/// hash_ok with the expected hash as C keeps it in its pin tables (`const char *`, 64 hex digits and a NUL, from
/// the facts).
#[inline]
pub fn hash_ok_c(bytes: &[u8], expected: *const core::ffi::c_char) -> bool {
    // SAFETY: bytes is a live slice; expected is a fact's 'static NUL-terminated string.
    unsafe { bridge::x4c_hash_ok(bytes.as_ptr().cast(), bytes.len() as u32, expected) != 0 }
}

/// A pointer-sized global of X4's image read as X4's own code reads it (a plain load, no guard): g_Universe and
/// the like, which live as long as the image (C: *(unsigned char*volatile*)X4P(rva)).
#[inline]
pub fn image_load_ptr(at: *const u8) -> *mut u8 {
    // SAFETY: `at` is the running image's address of a pointer global named by a fact (or a test's stand-in).
    unsafe { at.cast::<*mut u8>().read_volatile() }
}

/// The size of one field, named by a non-capturing accessor (for `plain_struct!`'s padding check).
#[doc(hidden)]
pub const fn field_size<S, F>(_field: fn(&S) -> &F) -> usize {
    size_of::<F>()
}

/// Declare a `#[repr(C)]` record of ours `Plain` (any bytes are a valid value: integers, floats, pointers and arrays
/// of them), so it can live in an `x4::OwnTable` or be read from memory: `x4::plain_struct!(Pair { from, to, count });`.
/// Every field must be listed and Plain, and the fields must fill the struct (padding written as explicit pad fields).
#[macro_export]
macro_rules! plain_struct {
    ($name:ident { $( $field:ident ),* $(,)? }) => {
        const _: () = {
            #[allow(dead_code)]
            fn every_field_is_plain(value: &$name) {
                fn plain<T: $crate::mem::Plain>(_: &T) {}
                let $name { $( $field ),* } = value;
                $( plain($field); )*
            }
            assert!(
                ::core::mem::size_of::<$name>() == 0 $( + $crate::mem::field_size(|record: &$name| &record.$field) )*,
                "plain_struct!: implicit padding; add explicit pad fields"
            );
        };
        // SAFETY: every field is listed (the destructuring names them all), each is Plain (checked above), and they
        // fill the struct without padding (checked above), so every byte pattern is a valid value.
        unsafe impl $crate::mem::Plain for $name {}
    };
}

/// C's `__builtin_prefetch(p)`: prefetcht0, a hint with no effect on what any load sees.
#[inline(always)]
pub fn prefetch(address: crate::Address) {
    // SAFETY: a prefetch never faults and changes no memory.
    unsafe {
        core::arch::x86_64::_mm_prefetch::<{ core::arch::x86_64::_MM_HINT_T0 }>(address.as_c() as *const i8)
    }
}
