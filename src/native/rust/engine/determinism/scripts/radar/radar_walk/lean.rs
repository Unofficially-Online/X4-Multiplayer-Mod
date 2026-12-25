//! Walk in chunks so excluded children never need their own child vectors.
//! Compute class hints only for the pinned after-filter and pinned accept filter.
//! Accept and any unknown descend questions still run in the original depth-first order.
use x4::c::Opaque;
use x4::{Address, AtomicU64, Cell, Ordering, mem};

use super::c_api;
use super::children_find::{Out, children_field, descend_after, descend_filter, push};
use super::scan_find::Scan;
use super::state::STATE;
use super::types::{FILTER_ACCEPTS_SLOT, FilterFn};
use super::x4_needs::{CONTAIN_SLOT, IS_CLASS_SLOT, RADAR_CLASS_SHIFT, RADAR_CLASS_WORD};

/// Number of children fetched together.
const CHUNK: usize = 32;
/// Stride of pointers in the published vectors.
const WORD: usize = size_of::<usize>();
/// Direct-mapped vtable cache slots (power of two; fits in L1d).
const CACHE_SIZE: usize = 512;
/// Index mask for the vtable cache.
const CACHE_MASK: usize = CACHE_SIZE - 1;
/// Direct-mapped cache of static leaf-only non-radar child arrays (32K * 24 B = 768 KB `.bss`).
const LEAF_CACHE_SIZE: usize = 32_768;
/// Index mask for the leaf-array cache.
const LEAF_CACHE_MASK: usize = LEAF_CACHE_SIZE - 1;
/// Minimum child count eligible for the leaf-array pointer-hash cache.
const LEAF_MIN: usize = 2;
/// Maximum child count eligible for the leaf-array pointer-hash cache.
const LEAF_MAX: usize = 64;
/// Multiplier of the pass in a leaf-array tag (odd: no two passes give the same word).
const LEAF_PASS: u64 = 0xd6e8_feb8_6659_fd93;
/// Multiplicative hash constant for aligned pointers.
const VT_HASH: usize = 0x9e37_79b9_7f4a_7c15_u64 as usize;
/// Second independent mixing prime for 128-bit leaf-array pointer fingerprints.
const LEAF_MIX2: u64 = 0xbf58_476d_1ce4_e5b9;
/// FNV-1a 64-bit prime for leaf-array pointer fingerprints.
const LEAF_FNV: u64 = 0x0000_0100_0000_01b3;
/// Offset of the `want` byte inside X4's pinned containment checker.
const CONTAIN_WANT: usize = 0x40;

/// Cached containment answer mask: 0 unknown, 1 answers[0], 2 answers[1].
const CONTAIN_MASK: u8 = 0x03;
/// Cached containment value matching `answers[0]`.
const CONTAIN_A0: u8 = 0x01;
/// Cached containment value matching `answers[1]`.
const CONTAIN_A1: u8 = 0x02;
/// Bit set when the child's class table proves class 0x49 is never matched.
const FLAG_NEVER_ACCEPT: u8 = 0x04;
/// Per-chunk bit set when the child's published children vector is empty.
const CHUNK_EMPTY: u8 = 0x08;
/// Per-chunk stop code: descend filter must be asked.
const STOP_ASK: u8 = 0;
/// Per-chunk stop code: known descend (do not stop).
const STOP_ENTER: u8 = 1;
/// Per-chunk stop code: known stop (do not descend).
const STOP_SKIP: u8 = 2;

/// Pinned body of the radar scan's accept filter slot 3 (identical in 9.00 and hotfix builds).
const ACCEPT_ASK_BYTES: [u8; 84] = [
    0x48, 0x89, 0x5c, 0x24, 0x08, 0x57, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0xda, 0x48, 0x8b, 0xf9, 0x48,
    0x85, 0xd2, 0x74, 0x32, 0x48, 0x8b, 0x02, 0x48, 0x8b, 0xcb, 0xba, 0x49, 0x00, 0x00, 0x00, 0xff, 0x90,
    0xe8, 0x11, 0x00, 0x00, 0x84, 0xc0, 0x74, 0x1d, 0x48, 0x8b, 0x03, 0x48, 0x8b, 0xcb, 0xff, 0x90, 0x68,
    0x1f, 0x00, 0x00, 0x3a, 0x47, 0x40, 0x0f, 0x94, 0xc0, 0x48, 0x8b, 0x5c, 0x24, 0x30, 0x48, 0x83, 0xc4,
    0x20, 0x5f, 0xc3, 0x48, 0x8b, 0x5c, 0x24, 0x30, 0x32, 0xc0, 0x48, 0x83, 0xc4, 0x20, 0x5f, 0xc3,
];
/// Prefix of subclass `IsClass` before its RIP-relative table displacement.
const IS_CLASS_SUB_HEAD: [u8; 12] = [0x48, 0x63, 0xc2, 0x4c, 0x8b, 0xc9, 0x48, 0x8b, 0xd0, 0x48, 0x8d, 0x0d];
/// Suffix of subclass `IsClass` after its RIP-relative table displacement.
const IS_CLASS_SUB_TAIL: [u8; 44] = [
    0x48, 0xc1, 0xea, 0x04, 0x24, 0x0f, 0x02, 0xc0, 0x44, 0x8b, 0x04, 0x91, 0x0f, 0xb6, 0xc8, 0x41, 0xd3,
    0xe8, 0x41, 0x83, 0xe0, 0x03, 0x41, 0x83, 0xf8, 0x01, 0x75, 0x09, 0x41, 0x83, 0x79, 0x68, 0x00, 0x0f,
    0x94, 0xc0, 0xc3, 0x45, 0x85, 0xc0, 0x0f, 0x95, 0xc0, 0xc3,
];
/// Prefix of base `Component::IsClass` before its RIP-relative table displacement.
const IS_CLASS_BASE_HEAD: [u8; 6] = [0x48, 0x63, 0xc2, 0x48, 0x8d, 0x15];
/// Suffix of base `Component::IsClass` after its RIP-relative table displacement.
const IS_CLASS_BASE_TAIL: [u8; 26] = [
    0x48, 0x8b, 0xc8, 0x24, 0x0f, 0x48, 0xc1, 0xe9, 0x04, 0x02, 0xc0, 0x8b, 0x14, 0x8a, 0x0f, 0xb6, 0xc8,
    0xd3, 0xea, 0xf6, 0xc2, 0x03, 0x0f, 0x95, 0xc0, 0xc3,
];

/// Cached leaf-only non-radar child array fingerprint (every child proven leaf & non-class-0x49).
#[derive(Clone, Copy)]
struct LeafEntry {
    /// Nonzero 64-bit tag over `(component, bank, begin, count)`.
    tag: u64,
    /// First 64-bit hash over the raw child pointer sequence and non-null count.
    h1: u64,
    /// Second independent 64-bit hash over the raw child pointer sequence.
    h2: u64,
}

impl LeafEntry {
    /// Empty cache slot sentinel.
    const EMPTY: Self = Self { tag: 0, h1: 0, h2: 0 };
}

/// The radar pass the walks belong to. What a list of children holds is remembered within one pass only, while
/// nothing is created or deleted: an entry names objects by their addresses, and X4 gives a deleted object's
/// address to a new one, on one PC and not on the other.
static PASS: AtomicU64 = AtomicU64::new(0);

/// A radar pass is about to be published (frame thread).
pub fn pass_begins() {
    PASS.fetch_add(1, Ordering::Release);
}

/// Radar-thread cache of verified leaf-only non-radar child pointer arrays.
struct LeafCache {
    /// Direct-mapped array of verified leaf-only child vectors.
    entries: Cell<[LeafEntry; LEAF_CACHE_SIZE]>,
}

/// The single radar-thread leaf-array cache.
static LEAF_CACHE: LeafCache = LeafCache { entries: Cell::new([LeafEntry::EMPTY; LEAF_CACHE_SIZE]) };

/// Radar-thread vtable classification cache, invalidated when filter addresses change.
struct VtableCache {
    /// Filter accept function address this cache was populated for.
    accept_fn: Cell<usize>,
    /// True when `accept_fn` matches the pinned radar accept filter body.
    accept_pinned: Cell<bool>,
    /// Cached descend record address for fast `answers` lookup.
    descend_addr: Cell<usize>,
    /// Cached descend filter object address.
    descend_filter: Cell<usize>,
    /// Cached descend `after` flag and checker `want` byte.
    descend_flags: Cell<u16>,
    /// Cached `c_api::answers` result bits.
    descend_bits: Cell<i32>,
    /// Cached `c_api::answers` constant function addresses.
    descend_answers: Cell<[usize; 2]>,
    /// Pinned containment answer function addresses this cache was populated for.
    answers: Cell<[usize; 2]>,
    /// Nonzero when containment classification was active when populated.
    contain_on: Cell<bool>,
    /// Cached vtable addresses (0 = empty slot).
    vts: Cell<[usize; CACHE_SIZE]>,
    /// Packed `CONTAIN_* | FLAG_NEVER_ACCEPT` per slot.
    flags: Cell<[u8; CACHE_SIZE]>,
}

/// The single radar-thread vtable cache.
static CACHE: VtableCache = VtableCache {
    accept_fn: Cell::new(0),
    accept_pinned: Cell::new(false),
    descend_addr: Cell::new(0),
    descend_filter: Cell::new(0),
    descend_flags: Cell::new(0),
    descend_bits: Cell::new(0),
    descend_answers: Cell::new([0; 2]),
    answers: Cell::new([0; 2]),
    contain_on: Cell::new(false),
    vts: Cell::new([0; CACHE_SIZE]),
    flags: Cell::new([0; CACHE_SIZE]),
};

/// Map a vtable address to a direct-mapped cache slot.
#[inline(always)]
const fn vt_slot(vt: usize) -> usize {
    (vt.wrapping_mul(VT_HASH) >> (usize::BITS - 9)) & CACHE_MASK
}

/// Map `(component, bank)` to a direct-mapped leaf-cache slot.
#[inline(always)]
const fn leaf_slot(component: usize, bank: usize) -> usize {
    let key = (component as u64).wrapping_mul(VT_HASH as u64) ^ ((bank as u64).wrapping_mul(LEAF_MIX2));
    ((key >> 49) as usize) & LEAF_CACHE_MASK
}

/// Compute a nonzero 64-bit tag for a component's published children buffer `(component, bank, begin, n)` in
/// one radar `pass`.
#[inline(always)]
const fn leaf_tag(component: usize, bank: usize, begin: usize, n: usize, pass: u64) -> u64 {
    let a = (component as u64).wrapping_mul(VT_HASH as u64);
    let b = (begin as u64).wrapping_mul(LEAF_MIX2);
    let c = ((bank as u64) << 40) ^ ((n as u64).wrapping_mul(LEAF_FNV));
    let mut x = a ^ b.rotate_left(17) ^ c ^ pass.wrapping_mul(LEAF_PASS);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x | 1
}

/// Fold one raw pointer word into a 128-bit leaf-array fingerprint `(h1, h2)`.
#[inline(always)]
const fn leaf_fold(h1: u64, h2: u64, ptr: u64) -> (u64, u64) {
    let n1 = (h1 ^ ptr).wrapping_mul(LEAF_FNV);
    let n2 = h2.rotate_left(13).wrapping_add(ptr.wrapping_mul(LEAF_MIX2));
    (n1, n2)
}

/// Hash `n` contiguous raw child pointers at `at` without dereferencing any child object.
#[inline(always)]
fn leaf_fingerprint(at: Address, n: usize) -> (i64, u64, u64) {
    let mut non_null = 0i64;
    let mut h1 = 0xcbf2_9ce4_8422_2325_u64 ^ (n as u64);
    let mut h2 = 0x243f_6a88_85a3_08d3_u64.wrapping_add(n as u64);
    for i in 0..n {
        let p = at.offset(i * WORD).load_plain::<usize>() as u64;
        non_null += i64::from(p != 0);
        let (n1, n2) = leaf_fold(h1, h2, p);
        h1 = n1;
        h2 = n2;
    }
    let (h1, h2) = leaf_fold(h1, h2, non_null as u64);
    (non_null, h1, h2)
}

/// This pass's note on the `n` children at `begin`: `Ok` with their number when the list was found to hold
/// nothing for the radar earlier in the same pass, else the place and the entry that would say so.
#[inline(always)]
fn leaf_note(
    component: usize,
    bank: usize,
    begin: Address,
    n: usize,
    pass: u64,
) -> Result<i64, (usize, LeafEntry)> {
    let (non_null, h1, h2) = leaf_fingerprint(begin, n);
    let tag = leaf_tag(component, bank, begin.value(), n, pass);
    let slot = leaf_slot(component, bank);
    let entry = LEAF_CACHE.entries.at(slot);
    if entry.tag == tag && entry.h1 == h1 && entry.h2 == h2 {
        Ok(non_null)
    } else {
        Err((slot, LeafEntry { tag, h1, h2 }))
    }
}

/// Check whether an 84-byte slice matches the pinned radar accept filter body.
fn accept_bytes_match(code: &[u8; 84]) -> bool {
    *code == ACCEPT_ASK_BYTES
}

/// Verify that `accept_fn` matches the exact pinned radar accept filter bytes.
fn accept_code_matches(accept_fn: Address) -> bool {
    let mut code = [0u8; 84];
    accept_fn.read_slice(&mut code) && accept_bytes_match(&code)
}

/// Decode the static class table address from a pinned `IsClass` byte slice, if recognized.
fn is_class_table_from_bytes(fn_addr: usize, code: &[u8]) -> Option<Address> {
    if code.len() >= 60 && code[..12] == IS_CLASS_SUB_HEAD && code[16..60] == IS_CLASS_SUB_TAIL {
        let disp = i32::from_le_bytes([code[12], code[13], code[14], code[15]]);
        return Some(Address::new(fn_addr.wrapping_add(16).wrapping_add(disp as isize as usize)));
    }
    if code.len() >= 36 && code[..6] == IS_CLASS_BASE_HEAD && code[10..36] == IS_CLASS_BASE_TAIL {
        let disp = i32::from_le_bytes([code[6], code[7], code[8], code[9]]);
        return Some(Address::new(fn_addr.wrapping_add(10).wrapping_add(disp as isize as usize)));
    }
    None
}

/// Extract the static class table address from a pinned `IsClass` body, if recognized.
fn is_class_table(fn_addr: Address) -> Option<Address> {
    let mut code = [0u8; 60];
    if fn_addr.read_slice(&mut code) {
        return is_class_table_from_bytes(fn_addr.value(), &code);
    }
    let mut base = [0u8; 36];
    if fn_addr.read_slice(&mut base) {
        return is_class_table_from_bytes(fn_addr.value(), &base);
    }
    None
}

/// Return true only when `vtable`'s pinned `IsClass` table proves class 0x49 is never matched.
fn is_class_never_radar(vtable: Address) -> bool {
    let Some(fn_addr) = vtable.offset(IS_CLASS_SLOT * WORD).read::<usize>() else {
        return false;
    };
    if fn_addr == 0 {
        return false;
    }
    let Some(table) = is_class_table(Address::new(fn_addr)) else {
        return false;
    };
    let Some(word) = table.offset(RADAR_CLASS_WORD).read::<u32>() else {
        return false;
    };
    ((word >> RADAR_CLASS_SHIFT) & 3) == 0
}

/// Load a filter's slot-3 virtual function pointer.
fn filter_entry(filter: Address) -> (Address, FilterFn) {
    let vtable = filter.load_plain::<Address>();
    let accepts = vtable.offset(FILTER_ACCEPTS_SLOT * WORD).load_plain::<Address>();
    let call = accepts.as_c_fn::<FilterFn>().expect("component filter's accepts entry");
    (accepts, call)
}

/// Hoisted descend filter state for one depth-first walk.
#[derive(Clone, Copy)]
enum DescendMode {
    /// No descend filter: descend into every child.
    None,
    /// Descend filter runs before accept and skips the child when nonzero.
    Before(Opaque, FilterFn),
    /// Descend filter runs after accept and skips only the child's subtree when nonzero.
    After(Opaque, FilterFn),
}

/// One depth-first scan, shared across all recursive calls.
struct Walk<'a> {
    /// Accept filter object pointer.
    accept_obj: Opaque,
    /// Hoisted accept filter slot-3 function.
    accept_fn: FilterFn,
    /// True when `accept_fn` matches the pinned radar accept filter body.
    accept_pinned: bool,
    /// Hoisted descend filter mode and callable.
    descend: DescendMode,
    /// Bank selected by the radar thread.
    bank: usize,
    /// The radar pass this walk belongs to (`PASS`).
    pass: u64,
    /// The two known constant containment functions.
    answers: [usize; 2],
    /// Bit zero enables classification, bits one and two exclude yes and no.
    bits: i32,
    /// Answered by the class table.
    known: i64,
    /// Answered by the after-filter itself.
    asked: i64,
    /// Visited and accepted objects.
    counts: &'a mut (i64, i64),
}

/// Convert cached containment classification and exclusion bits to a stop decision.
#[inline(always)]
fn stop_from_contain(bits: i32, contain: u8) -> u8 {
    match contain {
        CONTAIN_A0 => {
            if bits & 2 != 0 {
                STOP_SKIP
            } else {
                STOP_ENTER
            }
        }
        CONTAIN_A1 => {
            if bits & 4 != 0 {
                STOP_SKIP
            } else {
                STOP_ENTER
            }
        }
        _ => STOP_ASK,
    }
}

/// Only pinned answers can replace a call to the filter.
#[cfg(test)]
fn stop_hint(bits: i32, answers: [usize; 2], answer: usize) -> Option<bool> {
    let contain = if answer == answers[0] {
        CONTAIN_A0
    } else if answer == answers[1] {
        CONTAIN_A1
    } else {
        0
    };
    match stop_from_contain(bits, contain) {
        STOP_SKIP => Some(true),
        STOP_ENTER => Some(false),
        _ => None,
    }
}

/// Ensure the radar-thread vtable and leaf caches match the current walk's filter and answer addresses.
fn prepare_cache(accept_addr: Address, bits: i32, answers: [usize; 2]) -> bool {
    let contain_on = bits != 0;
    let cached_accept = CACHE.accept_fn.get();
    let cached_answers = CACHE.answers.get();
    let cached_contain = CACHE.contain_on.get();
    if cached_accept == accept_addr.value() && cached_answers == answers && cached_contain == contain_on {
        return CACHE.accept_pinned.get();
    }
    let pinned = accept_code_matches(accept_addr);
    CACHE.accept_fn.set(accept_addr.value());
    CACHE.accept_pinned.set(pinned);
    CACHE.answers.set(answers);
    CACHE.contain_on.set(contain_on);
    CACHE.vts.fill(0);
    CACHE.flags.fill(0);
    LEAF_CACHE.entries.fill(LeafEntry::EMPTY);
    pinned
}

/// Resolve pinned containment answers with a radar-thread fast path to avoid 1,300+ FFI calls/tick.
#[inline(always)]
fn resolve_answers(descend: Address, answers: &mut [usize; 2]) -> i32 {
    if !descend.is_null() && STATE.lean_pinned.get() != 0 {
        let filter = descend_filter(descend);
        let after = u16::from(descend_after(descend));
        if !filter.is_null() && after != 0 {
            let want = u16::from(filter.offset(CONTAIN_WANT).load_plain::<u8>());
            let key_flags = (after << 8) | want;
            if CACHE.descend_bits.get() != 0
                && CACHE.descend_addr.get() == descend.value()
                && CACHE.descend_filter.get() == filter.value()
                && CACHE.descend_flags.get() == key_flags
            {
                *answers = CACHE.descend_answers.get();
                return CACHE.descend_bits.get();
            }
            let bits = c_api::answers(descend, answers);
            if bits != 0 {
                CACHE.descend_addr.set(descend.value());
                CACHE.descend_filter.set(filter.value());
                CACHE.descend_flags.set(key_flags);
                CACHE.descend_bits.set(bits);
                CACHE.descend_answers.set(*answers);
            }
            return bits;
        }
    }
    c_api::answers(descend, answers)
}

impl Walk<'_> {
    /// Return packed `(stop_code | FLAG_NEVER_ACCEPT)` for `child` using the L1 vtable cache.
    #[inline(always)]
    fn classify_flags(&self, child: Address) -> u8 {
        if self.bits == 0 && !self.accept_pinned {
            return STOP_ASK;
        }
        let vt = child.load_plain::<usize>();
        if vt == 0 {
            return STOP_ASK;
        }
        let slot = vt_slot(vt);
        let raw = if CACHE.vts.at(slot) == vt { CACHE.flags.at(slot) } else { self.populate_slot(slot, vt) };
        let stop = if self.bits != 0 { stop_from_contain(self.bits, raw & CONTAIN_MASK) } else { STOP_ASK };
        stop | (raw & FLAG_NEVER_ACCEPT)
    }

    /// Cold path: inspect a vtable once and store its containment and class-0x49 bits.
    #[cold]
    fn populate_slot(&self, slot: usize, vt: usize) -> u8 {
        let table = Address::new(vt);
        let mut raw = 0u8;
        if self.bits != 0 {
            let answer = table.offset(CONTAIN_SLOT * WORD).load_plain::<usize>();
            if answer == self.answers[0] {
                raw |= CONTAIN_A0;
            } else if answer == self.answers[1] {
                raw |= CONTAIN_A1;
            }
        }
        if self.accept_pinned && is_class_never_radar(table) {
            raw |= FLAG_NEVER_ACCEPT;
        }
        CACHE.vts.set_at(slot, vt);
        CACHE.flags.set_at(slot, raw);
        raw
    }

    /// Prefetch the chunk before visiting children in their original order.
    fn visit(&mut self, component: Address, out: &mut Out) {
        let field = children_field(component, self.bank);
        let begin = field.load_plain::<Address>();
        let end = field.offset(WORD).load_plain::<Address>();
        if begin.value() >= end.value() {
            return;
        }
        let total = (end.value() - begin.value()) / WORD;
        let can_leaf_cache = self.accept_pinned
            && self.bits != 0
            && matches!(self.descend, DescendMode::After(_, _))
            && (LEAF_MIN..=LEAF_MAX).contains(&total);
        let mut leaf_meta = None;
        if can_leaf_cache {
            match leaf_note(component.value(), self.bank, begin, total, self.pass) {
                Ok(non_null) => {
                    self.counts.0 += non_null;
                    self.known += non_null;
                    return;
                }
                Err(note) => leaf_meta = Some(note),
            }
        }
        let mut all_leaf_skip = can_leaf_cache;
        let mut at = begin;
        while at.value() < end.value() {
            let n = ((end.value() - at.value()) / WORD).min(CHUNK);
            if n == 0 {
                break;
            }
            let mut kids = [Address::NULL; CHUNK];
            let mut flags = [0u8; CHUNK];
            for (i, slot) in kids[..n].iter_mut().enumerate() {
                let child = at.offset(i * WORD).load_plain::<Address>();
                *slot = child;
                if !child.is_null() {
                    mem::prefetch(child);
                }
            }
            let mut any_enter = false;
            let mut any_may_accept = false;
            let mut non_null = 0i64;
            for (&child, flag) in kids[..n].iter().zip(flags[..n].iter_mut()) {
                if !child.is_null() {
                    non_null += 1;
                    let f = self.classify_flags(child);
                    *flag = f;
                    if (f & CONTAIN_MASK) != STOP_SKIP {
                        any_enter = true;
                        mem::prefetch(children_field(child, self.bank));
                    }
                    if (f & FLAG_NEVER_ACCEPT) == 0 {
                        any_may_accept = true;
                    }
                }
            }
            if !any_enter && !any_may_accept && matches!(self.descend, DescendMode::After(_, _)) {
                self.counts.0 += non_null;
                self.known += non_null;
                at = at.offset(n * WORD);
                continue;
            }
            all_leaf_skip = false;
            if any_enter {
                for (&child, flag) in kids[..n].iter().zip(flags[..n].iter_mut()) {
                    let f = *flag;
                    if !child.is_null() && (f & CONTAIN_MASK) != STOP_SKIP {
                        let vector = children_field(child, self.bank);
                        let first = vector.load_plain::<Address>();
                        let last = vector.offset(WORD).load_plain::<usize>();
                        if first.value() != last {
                            mem::prefetch(first);
                            if last.wrapping_sub(first.value()) > 64 {
                                mem::prefetch(first.offset(64));
                            }
                        } else {
                            *flag = f | CHUNK_EMPTY;
                        }
                    }
                }
            }
            match self.descend {
                DescendMode::After(descend_obj, descend_fn) => {
                    for (&child, &f) in kids[..n].iter().zip(flags[..n].iter()) {
                        if child.is_null() {
                            continue;
                        }
                        self.counts.0 += 1;
                        if (f & FLAG_NEVER_ACCEPT) == 0
                            && (self.accept_fn)(self.accept_obj, Opaque::of_value(child.value())) != 0
                        {
                            push(out, child);
                            self.counts.1 += 1;
                        }
                        let stop = f & CONTAIN_MASK;
                        if stop == STOP_SKIP {
                            self.known += 1;
                            continue;
                        }
                        if stop == STOP_ENTER {
                            self.known += 1;
                        } else {
                            self.asked += 1;
                            if descend_fn(descend_obj, Opaque::of_value(child.value())) != 0 {
                                continue;
                            }
                        }
                        if (f & CHUNK_EMPTY) == 0 {
                            self.visit(child, out);
                        }
                    }
                }
                DescendMode::Before(descend_obj, descend_fn) => {
                    for (&child, &f) in kids[..n].iter().zip(flags[..n].iter()) {
                        if child.is_null() {
                            continue;
                        }
                        self.counts.0 += 1;
                        if descend_fn(descend_obj, Opaque::of_value(child.value())) != 0 {
                            continue;
                        }
                        if (f & FLAG_NEVER_ACCEPT) == 0
                            && (self.accept_fn)(self.accept_obj, Opaque::of_value(child.value())) != 0
                        {
                            push(out, child);
                            self.counts.1 += 1;
                        }
                        if (f & CHUNK_EMPTY) == 0 {
                            self.visit(child, out);
                        }
                    }
                }
                DescendMode::None => {
                    for (&child, &f) in kids[..n].iter().zip(flags[..n].iter()) {
                        if child.is_null() {
                            continue;
                        }
                        self.counts.0 += 1;
                        if (f & FLAG_NEVER_ACCEPT) == 0
                            && (self.accept_fn)(self.accept_obj, Opaque::of_value(child.value())) != 0
                        {
                            push(out, child);
                            self.counts.1 += 1;
                        }
                        if (f & CHUNK_EMPTY) == 0 {
                            self.visit(child, out);
                        }
                    }
                }
            }
            at = at.offset(n * WORD);
        }
        if all_leaf_skip && let Some((slot, entry)) = leaf_meta {
            LEAF_CACHE.entries.set_at(slot, entry);
        }
    }
}

/// Emit to either the native vector or check mode's comparison buffer.
pub fn walk(scan: &Scan, out: &mut Out, bank: usize, counts: &mut (i64, i64)) {
    let mut answers = [0; 2];
    let bits = resolve_answers(scan.descend, &mut answers);
    let (accept_addr, accept_fn) = filter_entry(scan.accept);
    let accept_pinned = prepare_cache(accept_addr, bits, answers);
    let descend = if scan.descend.is_null() {
        DescendMode::None
    } else {
        let filter = descend_filter(scan.descend);
        let (_, descend_fn) = filter_entry(filter);
        let obj = Opaque::of_value(filter.value());
        if descend_after(scan.descend) {
            DescendMode::After(obj, descend_fn)
        } else {
            DescendMode::Before(obj, descend_fn)
        }
    };
    let mut walk = Walk {
        accept_obj: Opaque::of_value(scan.accept.value()),
        accept_fn,
        accept_pinned,
        descend,
        bank,
        pass: PASS.load(Ordering::Acquire),
        answers,
        bits,
        known: 0,
        asked: 0,
        counts,
    };
    walk.visit(scan.component, out);
    if walk.known != 0 {
        let prev = STATE.known.load(Ordering::Relaxed);
        STATE.known.store(prev.wrapping_add(walk.known), Ordering::Relaxed);
    }
    if walk.asked != 0 {
        let prev = STATE.asked.load(Ordering::Relaxed);
        STATE.asked.store(prev.wrapping_add(walk.asked), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACCEPT_ASK_BYTES, IS_CLASS_BASE_HEAD, IS_CLASS_BASE_TAIL, IS_CLASS_SUB_HEAD, IS_CLASS_SUB_TAIL,
        accept_bytes_match, is_class_table_from_bytes, stop_hint, vt_slot,
    };
    use x4::Address;

    /// Unrecognized classes still ask X4, and each known answer uses its own exclusion bit.
    #[test]
    fn pinned_answers_and_unknown_classes() {
        let answers = [11, 22];
        assert_eq!(stop_hint(3, answers, 11), Some(true));
        assert_eq!(stop_hint(3, answers, 22), Some(false));
        assert_eq!(stop_hint(5, answers, 22), Some(true));
        assert_eq!(stop_hint(7, answers, 33), None);
    }

    /// Exact accept-filter bytes match, while a single flipped byte rejects the shortcut.
    #[test]
    fn accept_pin_checks_exact_bytes() {
        let mut copy = ACCEPT_ASK_BYTES;
        assert!(accept_bytes_match(&copy));
        copy[26] ^= 1;
        assert!(!accept_bytes_match(&copy));
    }

    /// Both subclass and base IsClass bodies resolve their static class table address.
    #[test]
    fn is_class_patterns_decode_table_address() {
        let mut sub = [0u8; 60];
        sub[..12].copy_from_slice(&IS_CLASS_SUB_HEAD);
        sub[12..16].copy_from_slice(&0x1234i32.to_le_bytes());
        sub[16..60].copy_from_slice(&IS_CLASS_SUB_TAIL);
        let sub_addr = 0x14035_4a90usize;
        assert_eq!(is_class_table_from_bytes(sub_addr, &sub), Some(Address::new(sub_addr + 16 + 0x1234)));

        let mut base = [0u8; 36];
        base[..6].copy_from_slice(&IS_CLASS_BASE_HEAD);
        base[6..10].copy_from_slice(&(-0x80i32).to_le_bytes());
        base[10..36].copy_from_slice(&IS_CLASS_BASE_TAIL);
        let base_addr = 0x14034_e4e0usize;
        assert_eq!(
            is_class_table_from_bytes(base_addr, &base),
            Some(Address::new(base_addr.wrapping_add(10).wrapping_sub(0x80)))
        );

        base[0] ^= 1;
        assert_eq!(is_class_table_from_bytes(base_addr, &base), None);
        assert!(vt_slot(0x142b7_64d8) < 512);
    }

    /// Leaf-array tags are nonzero and distinguish bank, buffer pointer, and count; folds detect any change.
    #[test]
    fn leaf_cache_tag_and_fingerprint_detect_changes() {
        use super::{LEAF_CACHE_SIZE, leaf_fold, leaf_slot, leaf_tag as tag_in};
        let leaf_tag = |component, bank, begin, n| tag_in(component, bank, begin, n, 7);
        let t0 = leaf_tag(0x1000, 0, 0x2000, 8);
        assert_ne!(t0, 0);
        assert_ne!(t0, leaf_tag(0x1000, 128, 0x2000, 8));
        assert_ne!(t0, leaf_tag(0x1000, 0, 0x2040, 8));
        assert_ne!(t0, leaf_tag(0x1000, 0, 0x2000, 9));
        assert!(leaf_slot(0x1000, 128) < LEAF_CACHE_SIZE);
        let a = leaf_fold(1, 2, 0x3000);
        let b = leaf_fold(1, 2, 0x3008);
        assert_ne!(a, b);
    }

    /// A list found to hold nothing is passed over in the same radar pass and looked at anew in the next one: by
    /// then a new object may have a deleted one's address.
    #[test]
    fn a_list_is_remembered_within_one_radar_pass_only() {
        use super::{LEAF_CACHE, PASS, leaf_note, pass_begins};
        use x4::Ordering;
        let kids = [0x1000usize, 0x2000, 0, 0x3000];
        let at = Address::new(kids.as_ptr() as usize);
        let note = |pass| leaf_note(0x7700, 0, at, kids.len(), pass);
        pass_begins();
        let pass = PASS.load(Ordering::Acquire);
        let Err((slot, entry)) = note(pass) else { panic!("nobody looked at this list yet") };
        LEAF_CACHE.entries.set_at(slot, entry);
        assert!(matches!(note(pass), Ok(3)), "known in the same pass, with its three objects");
        pass_begins();
        assert!(note(PASS.load(Ordering::Acquire)).is_err(), "the next pass looks at it again");
    }
}
