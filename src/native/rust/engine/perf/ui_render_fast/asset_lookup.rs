//! Part (a): O(1) incremental hash index for `AssetManager` type-4 name lookup (`0xfef2f0`).
//!
//! X4's function `0xfef2f0` normalizes the queried `StringView` (`'/' -> '\\'`, ASCII uppercase to lowercase),
//! hashes it with multiply-first sign-extended 64-bit FNV-1 (`0x811c9dc5`, prime `0x01000193`), and linearly
//! scans `AssetManager + 0x104220` up to `*(u32*)(AssetManager + 0x104350)` (~50k slots, stride `0x58`).
//!
//! Because type-4 slots are pre-allocated once (`0x18000`) and strictly append-only (writers publish count
//! via `xchg` under `CS(+0x104420)` and asset load/unload never modifies `hash`, `name`, or `count`), we
//! maintain a 262,144-entry open-addressing index (`TABLE`) synchronized incrementally as `count` grows.
//! We hook the 5 `call rel32` sites of `0xfef2f0` rather than its body so `texture_find`'s interior patches
//! stay untouched and original `0xfef2f0` stays directly callable for compare/off/fallback paths.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
    fence,
};

use x4::data::ui_render_fast::{
    ASSET_SLOT_HASH, ASSET_SLOT_NAME, ASSET_SLOT_STRIDE, ASSET_TYPE4_ARRAY, ASSET_TYPE4_COUNT,
    ASSET_TYPE4_LIMIT, function, global, site as facts,
};
use x4::facts::Site as Fact;
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image, os};

use super::{FAST, active_mode};

/// `0xfef2f0(unused_rcx, out_handle, name_view) -> out_handle`.
type LookupFn = extern "C" fn(usize, usize, usize) -> usize;

/// Number of `call rel32` sites targeting `0xfef2f0`.
const SITE_COUNT: usize = 5;
/// The 5 call sites in X4's `.text`.
const SITE_FACTS: [&Fact; SITE_COUNT] = [
    &facts::LOOKUP_TEXT_DTOR,
    &facts::LOOKUP_TEXT_RENDER,
    &facts::LOOKUP_MESH_A,
    &facts::LOOKUP_MESH_B1,
    &facts::LOOKUP_MESH_B2,
];

/// Open-addressing hash table size (262,144 entries = 1 MiB; load factor <= 37.5% at 98,304 limit).
const TABLE_LEN: usize = 1 << 18;
/// Index mask for `TABLE_LEN`.
const TABLE_MASK: usize = TABLE_LEN - 1;
/// Initial 64-bit FNV-1 basis (`mov edi, 0x811c9dc5`, zero-extended to `u64`).
const FNV1_BASIS: u64 = 0x811c_9dc5;
/// 64-bit FNV-1 prime used by `0xfef2f0`.
const FNV1_PRIME: u64 = 0x0100_0193;
/// Maximum normalized name length handled on the stack; longer names fall back to X4.
const MAX_NAME_LEN: usize = 512;
/// Maximum collision re-probes (`h += 1`) before falling back to X4.
const MAX_HASH_REPROBES: u32 = 64;
/// 24-bit invalid index sentinel rejected by `0xfef558`.
const INVALID_SLOT_INDEX: u32 = 0x00ff_ffff;
/// MSVC x64 `std::string` length field offset.
const STD_STRING_LEN: usize = 0x10;
/// MSVC x64 `std::string` capacity field offset (heap buffer iff `cap >= 0x10`).
const STD_STRING_CAP: usize = 0x18;
/// MSVC x64 `std::string` SSO threshold.
const STD_STRING_SSO_CAP: usize = 0x10;
/// Asset type ID written into `out_handle + 4` on hit.
const ASSET_TYPE_ID: u8 = 4;
/// Clock sampling stride (time 1 in 64 lookups and weight by 64 so `QPC` never dominates O(1) hits).
const SAMPLE_SHIFT: u32 = 6;
/// Bitmask matching every `1 << SAMPLE_SHIFT` lookup.
const SAMPLE_MASK: u64 = (1u64 << SAMPLE_SHIFT) - 1;
/// Weight applied to each sampled lookup duration.
const SAMPLE_WEIGHT: u64 = 1u64 << SAMPLE_SHIFT;

/// Patch sites for the 5 `call rel32` instructions.
static SITES: [Site; SITE_COUNT] = [const { Site::new() }; SITE_COUNT];
/// Shared near jump stub page pointing to `lookup_hook` (kept across sessions).
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Cached address of original `0xfef2f0` in the running image.
static ORIG_FN: AtomicUsize = AtomicUsize::new(0);
/// Cached `AssetManager*` global slot address (`&g_AssetManager`).
static MGR_GLOBAL: AtomicUsize = AtomicUsize::new(0);
/// Cached invalid handle 8-byte sentinel value (`*(u64*)X4P(0x31beb00)`).
static INVALID_HANDLE: AtomicU64 = AtomicU64::new(0);

/// Open-addressing index storing `slot_idx + 1` (`0` = empty bucket).
static TABLE: [AtomicU32; TABLE_LEN] = [const { AtomicU32::new(0) }; TABLE_LEN];
/// Number of `AssetManager` type-4 slots currently indexed in `TABLE`.
static INDEXED_COUNT: AtomicU32 = AtomicU32::new(0);
/// `AssetManager` pointer that `TABLE` was built against (`0` = uninitialized).
static INDEXED_MGR: AtomicUsize = AtomicUsize::new(0);
/// Type-4 array base pointer that `TABLE` was built against (`0` = uninitialized).
static INDEXED_BASE: AtomicUsize = AtomicUsize::new(0);
/// Spinlock guarding incremental appends into `TABLE` (never held on steady-state lookups).
static SYNC_LOCK: AtomicBool = AtomicBool::new(false);

/// Total calls reaching Part (a).
static CALLS: AtomicU64 = AtomicU64::new(0);
/// Lookups that missed (returned X4's invalid handle sentinel).
static MISSES: AtomicU64 = AtomicU64::new(0);
/// Compare-mode differences against X4 (must stay 0).
static DIFFS: AtomicU64 = AtomicU64::new(0);
/// Fallbacks to original `0xfef2f0`.
static FALLBACKS: AtomicU64 = AtomicU64::new(0);
/// Total nanoseconds spent inside Part (a).
static TOTAL_NS: AtomicU64 = AtomicU64::new(0);

/// Normalize one byte exactly as `0xfef400..0xfef417` does (`'/' -> '\\'`, `'A'..='Z' -> 'a'..='z'`).
#[inline(always)]
const fn normalize_byte(b: u8) -> u8 {
    if b == b'/' { b'\\' } else { b.to_ascii_lowercase() }
}

/// One multiply-first sign-extended FNV-1 step (`movsx rcx, byte; imul rdi, 0x1000193; xor rdi, rcx`).
#[inline(always)]
const fn fnv1_step(hash: u64, byte: u8) -> u64 {
    hash.wrapping_mul(FNV1_PRIME) ^ (byte as i8 as i64 as u64)
}

/// Mix a 64-bit FNV-1 hash into an initial bucket index in `0..TABLE_LEN`.
#[inline(always)]
const fn table_bucket(hash: u64) -> usize {
    ((hash ^ (hash >> 18) ^ (hash >> 36)) as usize) & TABLE_MASK
}

/// Compute the 8-byte output handle from its pre-call value and lookup result.
#[inline(always)]
fn compose_handle(pre_out: u64, found: Option<u32>, invalid_handle: u64) -> u64 {
    match found {
        Some(idx) if idx != INVALID_SLOT_INDEX => {
            let masked_lo = (pre_out & 0xffff_ff00_ff00_0000) | u64::from(idx & INVALID_SLOT_INDEX);
            masked_lo | (u64::from(ASSET_TYPE_ID) << 32)
        }
        _ => invalid_handle,
    }
}

/// Read `len` bytes from `src` into `out[..len]`, normalizing in place and returning the FNV-1 hash.
fn read_and_hash_name(src: Address, len: usize, out: &mut [u8]) -> u64 {
    let mut hash = FNV1_BASIS;
    let mut i = 0usize;
    while i + 8 <= len {
        let word = src.offset(i).load_plain::<u64>().to_le_bytes();
        for (j, byte) in word.into_iter().enumerate() {
            let norm = normalize_byte(byte);
            out[i + j] = norm;
            hash = fnv1_step(hash, norm);
        }
        i += 8;
    }
    while i < len {
        let norm = normalize_byte(src.offset(i).load_plain::<u8>());
        out[i] = norm;
        hash = fnv1_step(hash, norm);
        i += 1;
    }
    hash
}

/// Compare the MSVC `std::string` at `slot_addr + ASSET_SLOT_NAME` against `query`.
fn slot_name_equals(slot_addr: Address, query: &[u8]) -> bool {
    let name = slot_addr.offset(ASSET_SLOT_NAME as usize);
    let len = name.offset(STD_STRING_LEN).load_plain::<usize>();
    if len != query.len() {
        return false;
    }
    if len == 0 {
        return true;
    }
    let cap = name.offset(STD_STRING_CAP).load_plain::<usize>();
    let data = if cap >= STD_STRING_SSO_CAP { name.load_plain::<Address>() } else { name };
    if data.is_null() {
        return false;
    }
    let mut i = 0usize;
    while i + 8 <= len {
        let Ok(chunk) = query[i..i + 8].try_into() else { return false };
        if data.offset(i).load_plain::<u64>() != u64::from_le_bytes(chunk) {
            return false;
        }
        i += 8;
    }
    while i < len {
        if data.offset(i).load_plain::<u8>() != query[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Incrementally insert newly appended slots `[indexed..live_count)` into `TABLE`.
/// Returns false (fail closed) if `AssetManager` or its array changed or `live_count` shrank/overflowed.
fn sync_index(mgr: Address, base: Address, live_count: u32) -> bool {
    if live_count > ASSET_TYPE4_LIMIT {
        return false;
    }
    let indexed = INDEXED_COUNT.load(Acquire);
    if live_count < indexed {
        return false;
    }
    // Fast wait-free path when steady state matches.
    if indexed == live_count
        && INDEXED_MGR.load(Relaxed) == mgr.value()
        && INDEXED_BASE.load(Relaxed) == base.value()
    {
        return true;
    }

    while SYNC_LOCK.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
        core::hint::spin_loop();
    }
    let ok = sync_index_locked(mgr, base, live_count);
    SYNC_LOCK.store(false, Release);
    ok
}

/// Locked body of `sync_index`: inserts `[indexed..live_count)` preserving first-slot order.
fn sync_index_locked(mgr: Address, base: Address, live_count: u32) -> bool {
    let indexed = INDEXED_COUNT.load(Relaxed);
    let known_mgr = INDEXED_MGR.load(Relaxed);
    let known_base = INDEXED_BASE.load(Relaxed);
    if known_mgr == 0 {
        INDEXED_MGR.store(mgr.value(), Relaxed);
        INDEXED_BASE.store(base.value(), Relaxed);
    } else if known_mgr != mgr.value() || known_base != base.value() || live_count < indexed {
        return false;
    }

    for idx in indexed..live_count {
        let slot_addr = base.offset(idx as usize * ASSET_SLOT_STRIDE as usize);
        let slot_hash = slot_addr.offset(ASSET_SLOT_HASH as usize).load_plain::<u64>();
        let mut pos = table_bucket(slot_hash);
        let mut inserted = false;
        for _ in 0..TABLE_LEN {
            let entry = TABLE[pos].load(Relaxed);
            if entry == 0 {
                TABLE[pos].store(idx + 1, Release);
                inserted = true;
                break;
            }
            let prev_idx = (entry - 1) as usize;
            let prev_hash = base
                .offset(prev_idx * ASSET_SLOT_STRIDE as usize + ASSET_SLOT_HASH as usize)
                .load_plain::<u64>();
            if prev_hash == slot_hash {
                // Keep the earliest slot for this hash, matching X4's forward scan.
                inserted = true;
                break;
            }
            pos = (pos + 1) & TABLE_MASK;
        }
        if !inserted {
            return false;
        }
    }
    INDEXED_COUNT.store(live_count, Release);
    true
}

/// Lookup `query` (already normalized) with initial `hash` in `TABLE` for slots `< live_count`.
/// Returns `Some(Some(idx))` on hit, `Some(None)` on definitive miss, or `None` to fall back to X4.
fn lookup_indexed(base: Address, live_count: u32, mut hash: u64, query: &[u8]) -> Option<Option<u32>> {
    for _ in 0..MAX_HASH_REPROBES {
        let mut pos = table_bucket(hash);
        let mut collided = false;
        for _ in 0..TABLE_LEN {
            let entry = TABLE[pos].load(Acquire);
            if entry == 0 {
                return Some(None);
            }
            let idx = entry - 1;
            if idx < live_count {
                let slot_addr = base.offset(idx as usize * ASSET_SLOT_STRIDE as usize);
                let slot_hash = slot_addr.offset(ASSET_SLOT_HASH as usize).load_plain::<u64>();
                if slot_hash == hash {
                    if slot_name_equals(slot_addr, query) {
                        return Some(if idx == INVALID_SLOT_INDEX { None } else { Some(idx) });
                    }
                    collided = true;
                    break;
                }
            }
            pos = (pos + 1) & TABLE_MASK;
        }
        if !collided {
            return None;
        }
        hash = hash.wrapping_add(1);
    }
    None
}

/// Snapshot `(mgr, base, live_count)` with acquire fence matching `AssetManager`'s `xchg` publication.
fn read_manager_state() -> Option<(Address, Address, u32)> {
    let mgr_slot = Address::new(MGR_GLOBAL.load(Relaxed));
    if mgr_slot.is_null() {
        return None;
    }
    let mgr = mgr_slot.load_plain::<Address>();
    if mgr.is_null() {
        return None;
    }
    let live_count = mgr.offset(ASSET_TYPE4_COUNT as usize).load_plain::<u32>();
    fence(Acquire);
    let base = mgr.offset(ASSET_TYPE4_ARRAY as usize).load_plain::<Address>();
    if live_count > 0 && base.is_null() {
        return None;
    }
    Some((mgr, base, live_count))
}

/// Call original `0xfef2f0`.
#[inline]
fn call_original(rcx: usize, out_handle: usize, name_view: usize) -> usize {
    let Some(orig) = Address::new(ORIG_FN.load(Relaxed)).as_c_fn::<LookupFn>() else { return out_handle };
    orig(rcx, out_handle, name_view)
}

/// Attempt our O(1) lookup without touching `out_handle`; returns `(live_count, result)`.
fn fast_probe(name_view: usize) -> Option<(u32, Option<u32>)> {
    if name_view == 0 {
        return None;
    }
    let view = Address::new(name_view);
    let src_ptr = view.load_plain::<Address>();
    let len = view.offset(8).load_plain::<usize>();
    if len > MAX_NAME_LEN || (len > 0 && src_ptr.is_null()) {
        return None;
    }
    let (mgr, base, live_count) = read_manager_state()?;
    if live_count == 0 {
        return Some((0, None));
    }
    if !sync_index(mgr, base, live_count) {
        return None;
    }
    let mut norm = [0u8; MAX_NAME_LEN];
    let hash = read_and_hash_name(src_ptr, len, &mut norm[..len]);
    let found = lookup_indexed(base, live_count, hash, &norm[..len])?;
    Some((live_count, found))
}

/// Replacement called from the 5 `call rel32` sites of `0xfef2f0`.
extern "C" fn lookup_hook(rcx: usize, out_handle: usize, name_view: usize) -> usize {
    let mode = active_mode();
    if mode == 0 || out_handle == 0 {
        return call_original(rcx, out_handle, name_view);
    }
    let seq = CALLS.fetch_add(1, Relaxed);
    let sample = (seq & SAMPLE_MASK) == 0;
    let start = if sample { os::now_ns() } else { 0 };
    let invalid = INVALID_HANDLE.load(Relaxed);
    let out = Address::new(out_handle);

    let result = if mode == FAST {
        match fast_probe(name_view) {
            Some((_, Some(idx))) => {
                let lo = out.load_plain::<u32>();
                out.store_plain((lo & 0xff00_0000) | (idx & INVALID_SLOT_INDEX));
                out.offset(4).store_plain(ASSET_TYPE_ID);
                out_handle
            }
            Some((_, None)) => {
                MISSES.fetch_add(1, Relaxed);
                out.store_plain(invalid);
                out_handle
            }
            None => {
                FALLBACKS.fetch_add(1, Relaxed);
                call_original(rcx, out_handle, name_view)
            }
        }
    } else {
        // COMPARE mode: always return X4's answer; check our answer against X4's.
        let pre_out = out.load_plain::<u64>();
        let probe = fast_probe(name_view);
        let ret = call_original(rcx, out_handle, name_view);
        let post_out = out.load_plain::<u64>();
        if post_out == invalid {
            MISSES.fetch_add(1, Relaxed);
        }
        match probe {
            Some((count_before, found)) => {
                let expected = compose_handle(pre_out, found, invalid);
                if expected != post_out {
                    // Re-check once if another thread appended a slot between `fast_probe` and `orig`.
                    let still_diff = match fast_probe(name_view) {
                        Some((count_after, found_after)) if count_after != count_before => {
                            compose_handle(pre_out, found_after, invalid) != post_out
                        }
                        _ => true,
                    };
                    if still_diff {
                        DIFFS.fetch_add(1, Relaxed);
                    }
                }
            }
            None => {
                FALLBACKS.fetch_add(1, Relaxed);
            }
        }
        ret
    };

    if sample {
        let elapsed = os::now_ns().saturating_sub(start).saturating_mul(SAMPLE_WEIGHT);
        TOTAL_NS.fetch_add(elapsed, Relaxed);
    }
    result
}

/// Install all 5 `call rel32` sites targeting `0xfef2f0`, or roll back cleanly on any refusal.
pub(super) fn arm() -> bool {
    let mapped = image::mapped(function::ASSET_LOOKUP_TYPE4.rva)
        && image::mapped(global::ASSET_MANAGER_PTR.rva)
        && image::mapped(global::ASSET_HANDLE_INVALID.rva)
        && SITE_FACTS.iter().all(|fact| image::mapped(fact.rva));
    if !mapped {
        return false;
    }
    let Some(invalid) = image::read_global::<u64>(&global::ASSET_HANDLE_INVALID) else { return false };
    ORIG_FN.store(image::address(function::ASSET_LOOKUP_TYPE4.rva).value(), Relaxed);
    MGR_GLOBAL.store(image::address(global::ASSET_MANAGER_PTR.rva).value(), Relaxed);
    INVALID_HANDLE.store(invalid, Relaxed);

    for (site, fact) in SITES.iter().zip(SITE_FACTS) {
        site.aim_call(fact, c"ui_render_fast_a", None);
    }
    let wrapper = Code::of::<LookupFn>(lookup_hook);
    let near = || Stub::near(SITE_FACTS[0], wrapper, |code| SITES.iter().all(|s| s.reaches(code)));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));

    for (site, fact) in SITES.iter().zip(SITE_FACTS) {
        site.aim_call(fact, c"ui_render_fast_a", Some(stub.code()));
        if !(site.reaches(stub.code()) && site.install()) {
            let _ = restore();
            return false;
        }
    }
    true
}

/// Restore every installed Part (a) call site without short-circuiting.
pub(super) fn restore() -> bool {
    let mut ok = true;
    for site in &SITES {
        if site.installed() {
            ok &= site.restore();
        }
    }
    ok
}

/// Emit Part (a) counters into `PERF_ENGINE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("uir_a_n", CALLS.load(Relaxed));
    row.u64("uir_a_miss", MISSES.load(Relaxed));
    row.u64("uir_a_diff", DIFFS.load(Relaxed));
    row.u64("uir_a_fb", FALLBACKS.load(Relaxed));
    row.u64("uir_a_ns", TOTAL_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Normalization maps `'/' -> '\\'` and ASCII `'A'..='Z' -> 'a'..='z'` only.
    #[test]
    fn normalization_matches_x4() {
        assert_eq!(normalize_byte(b'/'), b'\\');
        assert_eq!(normalize_byte(b'A'), b'a');
        assert_eq!(normalize_byte(b'Z'), b'z');
        assert_eq!(normalize_byte(b'@'), b'@');
        assert_eq!(normalize_byte(b'['), b'[');
        assert_eq!(normalize_byte(b'0'), b'0');
        assert_eq!(normalize_byte(0xff), 0xff);
    }

    /// FNV-1 is multiply-first and sign-extends each normalized byte (`movsx`).
    #[test]
    fn fnv1_is_multiply_first_and_sign_extended() {
        let mut h = FNV1_BASIS;
        for &b in b"UI/Font/Test" {
            h = fnv1_step(h, normalize_byte(b));
        }
        let mut expected = 0x811c_9dc5u64;
        for &b in b"ui\\font\\test" {
            expected = expected.wrapping_mul(0x0100_0193) ^ u64::from(b);
        }
        assert_eq!(h, expected);

        // Non-ASCII byte >= 0x80 must sign-extend to 64 bits before XOR.
        let hi = fnv1_step(FNV1_BASIS, 0x80);
        let expected_hi = FNV1_BASIS.wrapping_mul(FNV1_PRIME) ^ 0xffff_ffff_ffff_ff80u64;
        assert_eq!(hi, expected_hi);
    }

    /// Handle composition preserves bytes 3 and 5..7 on hit and returns sentinel on miss/0xffffff.
    #[test]
    fn compose_handle_matches_x4_bit_layout() {
        let pre = 0xaa_bb_cc_dd_ee_11_22_33u64;
        let invalid = 0x0000_00ff_0000_0000u64;
        assert_eq!(compose_handle(pre, Some(0x12345), invalid), 0xaa_bb_cc_04_ee_01_23_45u64);
        assert_eq!(compose_handle(pre, Some(INVALID_SLOT_INDEX), invalid), invalid);
        assert_eq!(compose_handle(pre, None, invalid), invalid);
    }
}
