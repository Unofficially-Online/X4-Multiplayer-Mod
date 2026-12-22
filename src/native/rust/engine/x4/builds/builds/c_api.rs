//! Read the immutable C build records and the live C selectors, volatile memos and counters in place.
use core::ffi::{c_int, c_uint, c_void};

use ::x4::Address;
use ::x4::c::{flag, refer, refer_slice};
use crate::win_ffi::{c_long, c_ulong};
use ::x4::state::CText;

use super::build_select;
use super::pins_find;
use super::rva_map::{self, Direction, MEMO_WORDS, NO_RVA};
use super::types::{Bytes, Pin, Segment};

/// The table record passed by pointer, checked against x4_build_info at startup.
#[repr(C)]
pub struct Build {
    /// Display name.
    name: CText,
    /// Game build number.
    number: u32,
    /// Platform build number.
    steam: u32,
    /// File length in bytes.
    size: u64,
    /// Full file hash.
    sha256: CText,
    /// PE timestamp.
    timestamp: u32,
    /// Image span.
    image_size: u32,
    /// Original-to-active translation table.
    forward: *const Segment,
    /// Active-to-original translation table.
    back: *const Segment,
    /// Length of either translation table.
    rows: u32,
    /// Moved pins ordered by location and size.
    pins: *const Pin,
    /// Indices into pins ordered by hash and size.
    pin_order: *const u16,
    /// Length of both pin arrays.
    npins: u32,
    /// Expected byte substitutions.
    bytes: *const Bytes,
    /// Length of the substitution table.
    nbytes: u32,
    /// Optional digest array for the running build.
    xrcp: *const u64,
    /// Length of the digest array.
    nxrcp: u32,
    /// Exception directory location.
    pdata_rva: u32,
    /// Exception directory size.
    pdata_size: u32,
}

/// Immutable build row selected at the start of this lookup.
fn active() -> &'static Build {
    refer(active_c()).expect("x4_builds")
}

/// Size of the current mapped image.
pub fn image_size() -> usize {
    active().image_size as usize
}

/// The lookup direction determines the ordering of the segments.
pub fn segments(direction: Direction) -> &'static [Segment] {
    let build = active();
    let rows = match direction {
        Direction::Forward => build.forward,
        Direction::Back => build.back,
    };
    refer_slice(rows, build.rows as usize)
}

/// The current build's pins in image order.
pub fn pins() -> &'static [Pin] {
    let build = active();
    refer_slice(build.pins, build.npins as usize)
}

/// Both slices must come from the same build, even when a test changes the selected index.
pub fn ordered_pins() -> (&'static [Pin], &'static [u16]) {
    let build = active();
    let n = build.npins as usize;
    (refer_slice(build.pins, n), refer_slice(build.pin_order, n))
}

/// The byte replacements in first-match order.
pub fn byte_rows() -> &'static [Bytes] {
    let build = active();
    refer_slice(build.bytes, build.nbytes as usize)
}

/// One volatile word load from the selected memo.
pub fn load(direction: Direction, slot: u32) -> u64 {
    match direction {
        Direction::Forward => forward_c(slot),
        Direction::Back => reverse_c(slot),
    }
}

/// Publish the key and result together in one volatile store.
pub fn store(direction: Direction, slot: u32, word: u64) {
    match direction {
        Direction::Forward => store_forward_c(slot, word),
        Direction::Back => store_reverse_c(slot, word),
    }
}

/// Only the increment returning one records its original RVA.
pub fn note_gap(direction: Direction, rva: u32) {
    match direction {
        Direction::Forward if missed_c() == 1 => first_c(rva),
        Direction::Back if missed_back_c() == 1 => first_back_c(rva),
        _ => {}
    }
}

/// The test file is closed before any header check.
pub fn header(path: CText, head: &mut [u8]) -> usize {
    header_c(path, head.as_mut_ptr(), head.len())
}

::x4::c_api! {
    module "x4/builds/builds" prefix x4buildmap;
    functions {
        fn x4_memo_key(rva: usize) -> u32 = rva_map::key(rva);
        fn x4_rva(rva: usize) -> usize = rva_map::map(Direction::Forward, rva);
        fn x4_rva900(rva: usize) -> usize = rva_map::map(Direction::Back, rva);
        fn x4_rel_target(end: usize, field: usize) -> usize = rva_map::relative_target(end, field);
        fn x4_pin_sha(rva: usize, length: c_ulong, expected: CText) -> CText =
            pins_find::at(rva, length, expected);
        fn x4_pin_sha_copy(length: c_ulong, expected: CText) -> CText = pins_find::copy(length, expected);
        fn x4_expect(rva: usize, expected: *const c_void, length: usize) -> *const c_void =
            pins_find::bytes(rva, Address::new(expected as usize), length).as_c().cast::<c_void>();
        fn x4_build_of(size: u64, stamp: u32) -> c_int = build_select::build_of(size, stamp);
        fn x4_select_timestamp(stamp: u32) -> c_int = flag(build_select::by_timestamp(stamp));
        fn x4_select_size(size: u64) -> c_int = flag(build_select::by_size(size));
        fn x4_select_file(path: CText) -> c_int = flag(build_select::file(path));
    }
    imports {
        fn image() -> Address = "image";
        fn current() -> c_uint = "x4_build";
        fn set_current(i: c_uint) = "(void)(x4_build = i)";
        fn active_c() -> *const Build = "&x4_builds[x4_build]";
        fn count() -> c_uint = "X4_BUILDS";
        fn file_size(i: c_uint) -> u64 = "x4_builds[i].size";
        fn timestamp(i: c_uint) -> u32 = "x4_builds[i].timestamp";
        fn forward_c(i: c_uint) -> u64 = "x4_rva_memo[i]";
        fn reverse_c(i: c_uint) -> u64 = "x4_rva900_memo[i]";
        fn store_forward_c(i: c_uint, word: u64) = "(void)(x4_rva_memo[i] = word)";
        fn store_reverse_c(i: c_uint, word: u64) = "(void)(x4_rva900_memo[i] = word)";
        fn missed_c() -> c_long = "InterlockedIncrement(&x4_unmapped)";
        fn missed_back_c() -> c_long = "InterlockedIncrement(&x4_unmapped_back)";
        fn first_c(rva: u32) = "(void)(x4_unmapped_first = rva)";
        fn first_back_c(rva: u32) = "(void)(x4_unmapped_back_first = rva)";
        fn compare(a: CText, b: CText) -> c_int = "strcmp(a, b)";
        fn equal(a: Address, b: Address, n: usize) -> c_int = "!memcmp(a, b, n)";
        fn header_c(path: CText, head: *mut u8, capacity: usize) -> usize =
            "x4_build_header(path, head, capacity)";
    }
    constants {
        X4_MEMO_WORDS = MEMO_WORDS;
        X4_NO_RVA = NO_RVA;
    }
    layouts {
        type x4_segment = Segment { start: start, end: end, delta: delta };
        type x4_pin = Pin { rva: rva, length: length, sha900: sha900, sha: sha };
        type x4_bytes = Bytes { rva: rva, length: length, bytes900: bytes900, bytes: bytes };
        type x4_build_info = Build {
            name: name, number: number, steam: steam, size: size, sha256: sha256, timestamp: timestamp,
            image_size: image_size, forward: forward, back: back, rows: rows, pins: pins,
            pin_order: pin_order, npins: npins, bytes: bytes, nbytes: nbytes, xrcp: xrcp,
            nxrcp: nxrcp, pdata_rva: pdata_rva, pdata_size: pdata_size,
        };
    }
    c_includes {
        "x4/builds/builds/c_kept_file.h";
    }
}
