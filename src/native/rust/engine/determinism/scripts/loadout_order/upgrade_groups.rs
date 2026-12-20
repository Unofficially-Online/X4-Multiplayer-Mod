//! Canonical ordering of `U::Defensible::GenerateLoadout`'s `r9` `std::vector<UpgradeGroup>` input.
//!
//! `DefensibleMacro::Init` and `ModuleMacro::Init` build `UpgradeGroup` vectors ordered by X4's `StringTable`
//! (`0x6cf1600`) sequential `u32 StringID`. Clients with different `loadouts.xml` files intern group names in
//! different orders, permuting `r9` and consuming RNG draws in a different group order. This module validates the
//! `GenerateLoadout` prologue (`0x505fb0` on 9.00 `611726`, `0x5060d0` on hotfix `634655`), emits its entry stub,
//! and sorts `r9`'s `0x28`-byte `UpgradeGroup` entries in place by `(macro_path, group_name, weight_bits)` after
//! resolving `group_StringID` through `StringTable`.
use core::cmp::Ordering;

use x4::Address;
use x4::data::{control_position_names, control_post, std_string, std_vector};
use x4::image;

use super::state::STATE;
use super::types::{Mode, StdString};

/// Bytes of one `UpgradeGroup` entry: MSVC `std::string macro_path` (+0x00), `u32 group_StringID` (+0x20),
/// `f32 weight` (+0x24).
pub const UPGRADE_GROUP_BYTES: usize = 0x28;
/// Maximum `UpgradeGroup` entries sorted in a single `GenerateLoadout` call (fail-closed above this).
pub const UPGRADE_GROUP_MAX: usize = 4096;
/// Bytes of the `GenerateLoadout` entry stub written onto `ll_page`.
pub const STUB_BYTES: usize = 0x60;
/// Offset of `u32 group_StringID` inside an `UpgradeGroup` entry.
const GROUP_ID_OFFSET: usize = 0x20;
/// Offset of `f32 weight` inside an `UpgradeGroup` entry.
const WEIGHT_OFFSET: usize = 0x24;
/// Bytes of one MSVC `std::string` entry in `StringTable + 0x40`.
const STRING_TABLE_ENTRY_BYTES: usize = 0x20;
/// Sanity bound on `StringTable` entries.
const STRING_TABLE_MAX_ENTRIES: usize = 1_000_000;
/// Sanity bound on one `std::string`'s byte length.
const MAX_STRING_BYTES: usize = 4096;
/// Chunk size used when comparing strings in place without heap allocation.
const COMPARE_CHUNK_BYTES: usize = 128;
/// Byte length of the pinned `GenerateLoadout` entry prologue (identical on 9.00 `611726` and hotfix `634655`).
const PROLOGUE_BYTES: usize = 32;
/// Offset of the `ll_upgrade_groups_entry` pointer slot inside the entry stub.
const STUB_ENTRY_SLOT: usize = 0x50;
/// Offset of the displaced-return (`GenerateLoadout + 7`) pointer slot inside the entry stub.
const STUB_BACK_SLOT: usize = 0x58;

/// Exact 32-byte entry prologue of `U::Defensible::GenerateLoadout` (`0x505fb0` in 9.00, `0x5060d0` in 634655).
/// Zero RIP-relative operands: `mov rax, rsp; mov [rax+0x20], rbx; mov [rax+0x18], r8; mov [rax+0x10], rdx;
/// mov [rax+8], rcx; push rbp..r15; lea rbp, ...`.
const PROLOGUE: [u8; PROLOGUE_BYTES] = [
    0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x20, 0x4c, 0x89, 0x40, 0x18, 0x48, 0x89, 0x50, 0x10, 0x48, 0x89,
    0x48, 0x08, 0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x8d,
];

/// Machine code of the `GenerateLoadout` entry stub (70 bytes): saves `rcx/rdx/r8/r9`, aligns stack (`sub rsp, 0x48`,
/// 32-byte shadow space), calls `ll_upgrade_groups_entry(r9)`, restores `rcx/rdx/r8/r9` and `rsp`, runs the 7
/// displaced prologue bytes (`mov rax, rsp; mov [rax+0x20], rbx`), and jumps to `GenerateLoadout + 7`.
const STUB_CODE: [u8; 70] = [
    0x48, 0x83, 0xec, 0x48, // sub rsp, 0x48
    0x48, 0x89, 0x4c, 0x24, 0x20, // mov [rsp + 0x20], rcx
    0x48, 0x89, 0x54, 0x24, 0x28, // mov [rsp + 0x28], rdx
    0x4c, 0x89, 0x44, 0x24, 0x30, // mov [rsp + 0x30], r8
    0x4c, 0x89, 0x4c, 0x24, 0x38, // mov [rsp + 0x38], r9
    0x4c, 0x89, 0xc9, // mov rcx, r9
    0xff, 0x15, 0x2f, 0x00, 0x00, 0x00, // call [rip + 0x2f] -> +0x50
    0x48, 0x8b, 0x4c, 0x24, 0x20, // mov rcx, [rsp + 0x20]
    0x48, 0x8b, 0x54, 0x24, 0x28, // mov rdx, [rsp + 0x28]
    0x4c, 0x8b, 0x44, 0x24, 0x30, // mov r8,  [rsp + 0x30]
    0x4c, 0x8b, 0x4c, 0x24, 0x38, // mov r9,  [rsp + 0x38]
    0x48, 0x83, 0xc4, 0x48, // add rsp, 0x48
    0x48, 0x8b, 0xc4, // mov rax, rsp
    0x48, 0x89, 0x58, 0x20, // mov [rax + 0x20], rbx
    0xff, 0x25, 0x12, 0x00, 0x00, 0x00, // jmp [rip + 0x12] -> +0x58
];

/// Ciura gap sequence for O(N log N) in-place Shell sort without heap allocation.
const SHELL_GAPS: [usize; 9] = [1750, 701, 301, 132, 57, 23, 10, 4, 1];

/// One validated `StringTable` vector range (`StringTable + 0x40` .. `+0x48`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StringTableView {
    /// Base address of the `std::string` array.
    begin: Address,
    /// Number of 32-byte `std::string` entries.
    count: usize,
}

/// Source of a validated MSVC `std::string`'s bytes: inline inside the 16-byte SSO buffer, or at a heap address.
#[derive(Clone, Copy)]
enum StringSource<'a> {
    /// Bytes stored inline in the string struct (`capacity <= 15`).
    Inline(&'a [u8]),
    /// Bytes stored on the heap (`capacity >= 16`) at `addr` with length `len`.
    Heap {
        /// Heap buffer address.
        addr: Address,
        /// String byte length.
        len: usize,
    },
}

/// Memory access abstraction so production uses guarded `Address` reads and unit tests use pure-Rust memory.
trait UpgradeGroupMem {
    /// Guarded read of `out.len()` bytes from `addr`; false if any byte is unreadable.
    fn read_bytes(&self, addr: Address, out: &mut [u8]) -> bool;

    /// Write one 40-byte `UpgradeGroup` entry back into the pre-validated vector.
    fn write_entry(&mut self, addr: Address, entry: [u8; UPGRADE_GROUP_BYTES]);
}

/// Production memory accessor backed by X4's guarded `read_local` and plain volatile writes.
struct X4Mem;

impl UpgradeGroupMem for X4Mem {
    fn read_bytes(&self, addr: Address, out: &mut [u8]) -> bool {
        !addr.is_null() && addr.read_into(out)
    }

    fn write_entry(&mut self, addr: Address, entry: [u8; UPGRADE_GROUP_BYTES]) {
        addr.store_plain(entry);
    }
}

/// Outcome of attempting to canonicalize an `UpgradeGroup` vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortOutcome {
    /// Vector had fewer than 2 entries or was already in canonical order (zero writes).
    AlreadyCanonical,
    /// Vector was reordered into canonical `(macro_path, group_name, weight_bits)` order.
    Sorted,
    /// Fail-closed skip: null/unreadable pointer, out-of-range count, or invalid `StringTable` / `StdString`.
    Skipped,
}

/// Writes the 5 original entry bytes of `GenerateLoadout` (`48 8b c4 48 89`) into `out`.
pub fn orig_bytes(out: &mut [u8; 5]) {
    out.copy_from_slice(&PROLOGUE[..5]);
}

/// Verifies the 32-byte `GenerateLoadout` prologue at `at` via guarded read (`patched`: bytes `0..5` hold our
/// `0xe9 rel32` jump, bytes `5..32` stay untouched; `!patched`: all 32 bytes match `PROLOGUE`).
pub fn pin_ok(at: Address, patched: bool) -> bool {
    let mut bytes = [0u8; PROLOGUE_BYTES];
    if at.is_null() || !at.read_into(&mut bytes) {
        return false;
    }
    pin_bytes_ok(&bytes, patched)
}

/// Pure-byte prologue check shared by `pin_ok` and unit tests.
fn pin_bytes_ok(bytes: &[u8; PROLOGUE_BYTES], patched: bool) -> bool {
    if patched { bytes[0] == 0xe9 && bytes[5..] == PROLOGUE[5..] } else { *bytes == PROLOGUE }
}

/// Writes the 96-byte `GenerateLoadout` entry stub into `out`, targeting `entry` and returning to `back`.
pub fn write_stub(out: &mut [u8; STUB_BYTES], entry: Address, back: Address) {
    out.fill(0xcc);
    out[..STUB_CODE.len()].copy_from_slice(&STUB_CODE);
    out[STUB_ENTRY_SLOT..STUB_ENTRY_SLOT + 8].copy_from_slice(&(entry.value() as u64).to_le_bytes());
    out[STUB_BACK_SLOT..STUB_BACK_SLOT + 8].copy_from_slice(&(back.value() as u64).to_le_bytes());
}

/// Reads an `Address` (8-byte little-endian pointer) through `mem`.
fn read_addr<M: UpgradeGroupMem>(mem: &M, at: Address) -> Option<Address> {
    let mut raw = [0u8; 8];
    mem.read_bytes(at, &mut raw).then(|| Address::new(u64::from_le_bytes(raw) as usize))
}

/// Reads a `u32` (little-endian) from a 4-byte slice at `offset`.
fn read_u32_le(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

/// Reads a `u64` (little-endian) from an 8-byte slice at `offset`.
fn read_u64_le(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ])
}

/// Parses an MSVC x64 `std::string` from 32 raw bytes (`head[16]`, `size`, `capacity`) into a `StringSource`.
fn parse_std_string(raw: &[u8; 32]) -> Option<StringSource<'_>> {
    let size = read_u64_le(raw, 16);
    let capacity = read_u64_le(raw, 24);
    if capacity < size || size > MAX_STRING_BYTES as u64 {
        return None;
    }
    let len = size as usize;
    if len == 0 {
        return Some(StringSource::Inline(&raw[..0]));
    }
    if capacity <= u64::from(std_string::proposed::INLINE_CAPACITY) {
        if len > std_string::proposed::INLINE_CAPACITY as usize {
            return None;
        }
        Some(StringSource::Inline(&raw[..len]))
    } else {
        let addr = Address::new(read_u64_le(raw, 0) as usize);
        if addr.is_null() {
            return None;
        }
        Some(StringSource::Heap { addr, len })
    }
}

/// Reads a validated chunk `[offset..offset+len]` from `src` into `out`; false on guarded-read failure.
fn read_string_chunk<M: UpgradeGroupMem>(
    mem: &M,
    src: StringSource<'_>,
    offset: usize,
    out: &mut [u8],
) -> bool {
    match src {
        StringSource::Inline(bytes) => {
            out.copy_from_slice(&bytes[offset..offset + out.len()]);
            true
        }
        StringSource::Heap { addr, .. } => mem.read_bytes(addr.offset(offset), out),
    }
}

/// Length in bytes of a `StringSource`.
fn string_source_len(src: StringSource<'_>) -> usize {
    match src {
        StringSource::Inline(bytes) => bytes.len(),
        StringSource::Heap { len, .. } => len,
    }
}

/// Verifies every byte of `src` is readable through `mem`.
fn validate_string_source<M: UpgradeGroupMem>(mem: &M, src: StringSource<'_>) -> bool {
    let StringSource::Heap { addr, len } = src else {
        return true;
    };
    let mut buf = [0u8; COMPARE_CHUNK_BYTES];
    let mut off = 0;
    while off < len {
        let chunk = (len - off).min(COMPARE_CHUNK_BYTES);
        if !mem.read_bytes(addr.offset(off), &mut buf[..chunk]) {
            return false;
        }
        off += chunk;
    }
    true
}

/// Lexicographically compares two `StringSource` values by unsigned bytes in fixed-size chunks.
fn compare_string_sources<M: UpgradeGroupMem>(
    mem: &M,
    a: StringSource<'_>,
    b: StringSource<'_>,
) -> Option<Ordering> {
    let a_len = string_source_len(a);
    let b_len = string_source_len(b);
    let common = a_len.min(b_len);
    let mut a_buf = [0u8; COMPARE_CHUNK_BYTES];
    let mut b_buf = [0u8; COMPARE_CHUNK_BYTES];
    let mut off = 0;
    while off < common {
        let chunk = (common - off).min(COMPARE_CHUNK_BYTES);
        if !read_string_chunk(mem, a, off, &mut a_buf[..chunk])
            || !read_string_chunk(mem, b, off, &mut b_buf[..chunk])
        {
            return None;
        }
        let ord = a_buf[..chunk].cmp(&b_buf[..chunk]);
        if ord != Ordering::Equal {
            return Some(ord);
        }
        off += chunk;
    }
    Some(a_len.cmp(&b_len))
}

/// Reads and validates X4's `StringTable` vector header (`+0x40` begin, `+0x48` end) at `table_ptr`.
fn read_string_table_at<M: UpgradeGroupMem>(mem: &M, table_ptr: Address) -> Option<StringTableView> {
    if table_ptr.is_null() {
        return None;
    }
    let begin = read_addr(mem, table_ptr.offset(control_position_names::proposed::BEGIN))?;
    let end = read_addr(mem, table_ptr.offset(control_position_names::proposed::END))?;
    if begin.is_null() || end.value() < begin.value() {
        return None;
    }
    let span = end.value() - begin.value();
    if span % STRING_TABLE_ENTRY_BYTES != 0 {
        return None;
    }
    let count = span / STRING_TABLE_ENTRY_BYTES;
    (count > 0 && count <= STRING_TABLE_MAX_ENTRIES).then_some(StringTableView { begin, count })
}

/// Reads the live X4 `StringTable` pointer from global `0x6cf1600` (`control_post::global::POSITION_NAMES`).
fn read_live_string_table(mem: &X4Mem) -> Option<StringTableView> {
    let global_addr = image::address(control_post::global::POSITION_NAMES.rva);
    let table_ptr = read_addr(mem, global_addr)?;
    read_string_table_at(mem, table_ptr)
}

/// Reads the 32-byte MSVC `std::string` of `group_id` from `table`.
fn read_group_string_raw<M: UpgradeGroupMem>(
    mem: &M,
    table: StringTableView,
    group_id: u32,
) -> Option<[u8; 32]> {
    let idx = group_id as usize;
    if idx >= table.count {
        return None;
    }
    let mut raw = [0u8; 32];
    mem.read_bytes(table.begin.offset(idx * STRING_TABLE_ENTRY_BYTES), &mut raw).then_some(raw)
}

/// Extracts the 32-byte `macro_path` prefix of an `UpgradeGroup` entry.
fn macro_path_raw(entry: &[u8; UPGRADE_GROUP_BYTES]) -> &[u8; 32] {
    // Compile-time verified slice length: `StdString` sits at offset 0..32 of `UpgradeGroup`.
    const _: () = assert!(size_of::<StdString>() == 32);
    entry[..32].try_into().expect("32-byte slice")
}

/// Validates that one raw 40-byte `UpgradeGroup` has a readable `macro_path` and valid `group_StringID` name.
fn validate_entry<M: UpgradeGroupMem>(
    mem: &M,
    entry: &[u8; UPGRADE_GROUP_BYTES],
    table: StringTableView,
) -> bool {
    let Some(macro_src) = parse_std_string(macro_path_raw(entry)) else {
        return false;
    };
    if !validate_string_source(mem, macro_src) {
        return false;
    }
    let group_id = read_u32_le(entry, GROUP_ID_OFFSET);
    let Some(group_raw) = read_group_string_raw(mem, table, group_id) else {
        return false;
    };
    let Some(group_src) = parse_std_string(&group_raw) else {
        return false;
    };
    validate_string_source(mem, group_src)
}

/// Compares two raw 40-byte `UpgradeGroup` entries by `(macro_path, group_name, weight_bits)`.
fn compare_entries<M: UpgradeGroupMem>(
    mem: &M,
    a: &[u8; UPGRADE_GROUP_BYTES],
    b: &[u8; UPGRADE_GROUP_BYTES],
    table: StringTableView,
) -> Option<Ordering> {
    let a_macro = parse_std_string(macro_path_raw(a))?;
    let b_macro = parse_std_string(macro_path_raw(b))?;
    let macro_ord = compare_string_sources(mem, a_macro, b_macro)?;
    if macro_ord != Ordering::Equal {
        return Some(macro_ord);
    }

    let a_group_id = read_u32_le(a, GROUP_ID_OFFSET);
    let b_group_id = read_u32_le(b, GROUP_ID_OFFSET);
    if a_group_id != b_group_id {
        let a_group_raw = read_group_string_raw(mem, table, a_group_id)?;
        let b_group_raw = read_group_string_raw(mem, table, b_group_id)?;
        let a_group = parse_std_string(&a_group_raw)?;
        let b_group = parse_std_string(&b_group_raw)?;
        let group_ord = compare_string_sources(mem, a_group, b_group)?;
        if group_ord != Ordering::Equal {
            return Some(group_ord);
        }
    }

    let a_weight = read_u32_le(a, WEIGHT_OFFSET);
    let b_weight = read_u32_le(b, WEIGHT_OFFSET);
    Some(a_weight.cmp(&b_weight))
}

/// Reads one 40-byte `UpgradeGroup` entry at index `i` from `begin`.
fn read_entry<M: UpgradeGroupMem>(mem: &M, begin: Address, i: usize) -> Option<[u8; UPGRADE_GROUP_BYTES]> {
    let mut entry = [0u8; UPGRADE_GROUP_BYTES];
    mem.read_bytes(begin.offset(i * UPGRADE_GROUP_BYTES), &mut entry).then_some(entry)
}

/// Canonicalizes `vector`'s `UpgradeGroup` array in place using `mem` and `table`.
///
/// Pre-validates every entry before performing any write (fail-closed: returns `Skipped` with zero mutations if any
/// pointer, count, `StdString`, or `StringID` is invalid). Uses zero heap allocation: insertion sort for small
/// vectors (`<= 32`) and Ciura-gap Shell sort for larger vectors (`33..=4096`).
fn canonicalize_upgrade_groups_with_mem<M: UpgradeGroupMem>(
    mem: &mut M,
    vector: Address,
    table: Option<StringTableView>,
) -> SortOutcome {
    if vector.is_null() {
        return SortOutcome::Skipped;
    }
    let Some(begin) = read_addr(mem, vector.offset(std_vector::proposed::BEGIN)) else {
        return SortOutcome::Skipped;
    };
    let Some(end) = read_addr(mem, vector.offset(std_vector::proposed::END)) else {
        return SortOutcome::Skipped;
    };
    if begin.is_null() || end.value() < begin.value() {
        return SortOutcome::Skipped;
    }
    let span = end.value() - begin.value();
    if span % UPGRADE_GROUP_BYTES != 0 {
        return SortOutcome::Skipped;
    }
    let count = span / UPGRADE_GROUP_BYTES;
    if count < 2 {
        return SortOutcome::AlreadyCanonical;
    }
    if count > UPGRADE_GROUP_MAX {
        return SortOutcome::Skipped;
    }
    let Some(table) = table else {
        return SortOutcome::Skipped;
    };

    // Fail-closed validation pass + already-sorted check before any mutation.
    let mut prev = [0u8; UPGRADE_GROUP_BYTES];
    let mut already_sorted = true;
    for i in 0..count {
        let Some(cur) = read_entry(mem, begin, i) else {
            return SortOutcome::Skipped;
        };
        if !validate_entry(mem, &cur, table) {
            return SortOutcome::Skipped;
        }
        if i > 0 && already_sorted {
            let Some(ord) = compare_entries(mem, &prev, &cur, table) else {
                return SortOutcome::Skipped;
            };
            if ord == Ordering::Greater {
                already_sorted = false;
            }
        }
        prev = cur;
    }
    if already_sorted {
        return SortOutcome::AlreadyCanonical;
    }

    // All entries validated readable; sort in place.
    // MSVC x64 std::string has zero self-pointers (inline buffer [0..16] when capacity < 16, heap ptr when >= 16),
    // so raw 40-byte element relocation is sound and zero-allocation.
    if count <= 32 {
        gap_insertion_sort(mem, begin, count, 1, table);
    } else {
        for &gap in &SHELL_GAPS {
            if gap < count {
                gap_insertion_sort(mem, begin, count, gap, table);
            }
        }
    }
    SortOutcome::Sorted
}

/// One gapped insertion-sort pass over `[begin .. begin + count * 0x28)` with step `gap`.
fn gap_insertion_sort<M: UpgradeGroupMem>(
    mem: &mut M,
    begin: Address,
    count: usize,
    gap: usize,
    table: StringTableView,
) {
    for i in gap..count {
        let Some(key) = read_entry(mem, begin, i) else {
            return;
        };
        let mut j = i;
        while j >= gap {
            let Some(prev) = read_entry(mem, begin, j - gap) else {
                break;
            };
            if compare_entries(mem, &prev, &key, table) != Some(Ordering::Greater) {
                break;
            }
            mem.write_entry(begin.offset(j * UPGRADE_GROUP_BYTES), prev);
            j -= gap;
        }
        if j != i {
            mem.write_entry(begin.offset(j * UPGRADE_GROUP_BYTES), key);
        }
    }
}

/// Entry called by the `GenerateLoadout` stub on `ll_page` with `r9` (`std::vector<UpgradeGroup>*`).
/// In `Mode::CANONICAL`, canonicalizes `vector` in place; in `Mode::OBSERVE` / `Mode::OFF`, leaves it untouched.
pub fn apply_upgrade_groups(vector: Address) {
    if STATE.mode.get() != Mode::CANONICAL {
        return;
    }
    let mut mem = X4Mem;
    let table = read_live_string_table(&mem);
    let _ = canonicalize_upgrade_groups_with_mem(&mut mem, vector, table);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pure-Rust flat mock memory (64 KiB) for deterministic `#![no_std]` unit testing without touching C stubs.
    struct MockMem {
        /// Virtual base address represented by `buf[0]`.
        base: usize,
        /// Mapped bytes.
        buf: [u8; 65536],
        /// Next free byte offset inside `buf` for synthetic allocations.
        bump: usize,
        /// Number of `write_entry` calls observed (verifies zero-write fast path & fail-closed skips).
        writes: usize,
    }

    impl MockMem {
        /// Creates a zero-initialized mock address space rooted at a non-null synthetic base.
        fn new() -> Self {
            Self { base: 0x1000_0000, buf: [0u8; 65536], bump: 0x100, writes: 0 }
        }

        /// Allocates `len` 8-byte-aligned bytes inside mock memory and returns their synthetic `Address`.
        fn alloc(&mut self, len: usize) -> Address {
            self.bump = (self.bump + 7) & !7;
            let off = self.bump;
            assert!(off + len <= self.buf.len(), "MockMem exhausted");
            self.bump += len;
            Address::new(self.base + off)
        }

        /// Writes arbitrary bytes into mock memory at `addr`.
        fn put(&mut self, addr: Address, data: &[u8]) {
            let off = addr.value().checked_sub(self.base).expect("addr below base");
            self.buf[off..off + data.len()].copy_from_slice(data);
        }

        /// Writes a 64-bit little-endian integer into mock memory at `addr`.
        fn put_u64(&mut self, addr: Address, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        /// Builds a 32-byte MSVC `std::string` (inline SSO if `text.len() < 16`, heap-allocated if `>= 16`).
        fn make_std_string(&mut self, text: &[u8]) -> [u8; 32] {
            let mut raw = [0u8; 32];
            let len = text.len();
            raw[16..24].copy_from_slice(&(len as u64).to_le_bytes());
            if len < 16 {
                raw[..len].copy_from_slice(text);
                raw[24..32].copy_from_slice(&15u64.to_le_bytes());
            } else {
                let heap = self.alloc(len + 1);
                self.put(heap, text);
                self.put(heap.offset(len), &[0]);
                raw[0..8].copy_from_slice(&(heap.value() as u64).to_le_bytes());
                raw[24..32].copy_from_slice(&((len | 15) as u64).to_le_bytes());
            }
            raw
        }

        /// Builds a synthetic `StringTable` object (`+0x40` begin, `+0x48` end) containing `names` by index.
        fn make_string_table(&mut self, names: &[&[u8]]) -> Address {
            let table_obj = self.alloc(0x60);
            let entries = self.alloc(names.len() * STRING_TABLE_ENTRY_BYTES);
            for (i, &name) in names.iter().enumerate() {
                let s = self.make_std_string(name);
                self.put(entries.offset(i * STRING_TABLE_ENTRY_BYTES), &s);
            }
            self.put_u64(table_obj.offset(control_position_names::proposed::BEGIN), entries.value() as u64);
            self.put_u64(
                table_obj.offset(control_position_names::proposed::END),
                entries.offset(names.len() * STRING_TABLE_ENTRY_BYTES).value() as u64,
            );
            table_obj
        }

        /// Builds a synthetic `std::vector<UpgradeGroup>` containing `(macro_path, group_id, weight)` tuples.
        fn make_upgrade_vec(&mut self, items: &[(&[u8], u32, f32)]) -> Address {
            let vec_hdr = self.alloc(0x18);
            let data = self.alloc(items.len().max(1) * UPGRADE_GROUP_BYTES);
            for (i, &(macro_path, group_id, weight)) in items.iter().enumerate() {
                let mut entry = [0u8; UPGRADE_GROUP_BYTES];
                let s = self.make_std_string(macro_path);
                entry[..32].copy_from_slice(&s);
                entry[GROUP_ID_OFFSET..GROUP_ID_OFFSET + 4].copy_from_slice(&group_id.to_le_bytes());
                entry[WEIGHT_OFFSET..WEIGHT_OFFSET + 4].copy_from_slice(&weight.to_bits().to_le_bytes());
                self.put(data.offset(i * UPGRADE_GROUP_BYTES), &entry);
            }
            self.put_u64(vec_hdr.offset(std_vector::proposed::BEGIN), data.value() as u64);
            self.put_u64(
                vec_hdr.offset(std_vector::proposed::END),
                data.offset(items.len() * UPGRADE_GROUP_BYTES).value() as u64,
            );
            vec_hdr
        }

        /// Reads back `(macro_path, group_name, weight_bits)` of entry `i` for assertions.
        fn read_logical_entry(
            &self,
            vec_hdr: Address,
            table: StringTableView,
            i: usize,
            macro_out: &mut [u8; 256],
            group_out: &mut [u8; 256],
        ) -> (usize, usize, u32) {
            let begin = read_addr(self, vec_hdr).unwrap();
            let entry = read_entry(self, begin, i).unwrap();
            let msrc = parse_std_string(macro_path_raw(&entry)).unwrap();
            let mlen = string_source_len(msrc);
            assert!(read_string_chunk(self, msrc, 0, &mut macro_out[..mlen]));
            let gid = read_u32_le(&entry, GROUP_ID_OFFSET);
            let graw = read_group_string_raw(self, table, gid).unwrap();
            let gsrc = parse_std_string(&graw).unwrap();
            let glen = string_source_len(gsrc);
            assert!(read_string_chunk(self, gsrc, 0, &mut group_out[..glen]));
            (mlen, glen, read_u32_le(&entry, WEIGHT_OFFSET))
        }
    }

    impl UpgradeGroupMem for MockMem {
        fn read_bytes(&self, addr: Address, out: &mut [u8]) -> bool {
            let Some(off) = addr.value().checked_sub(self.base) else {
                return false;
            };
            let Some(end) = off.checked_add(out.len()) else {
                return false;
            };
            if end > self.buf.len() {
                return false;
            }
            out.copy_from_slice(&self.buf[off..end]);
            true
        }

        fn write_entry(&mut self, addr: Address, entry: [u8; UPGRADE_GROUP_BYTES]) {
            self.writes += 1;
            self.put(addr, &entry);
        }
    }

    /// Simulates Slot 1 (3 loadouts -> low sequential StringIDs) vs Slot 2 (563 loadouts -> high, permuted StringIDs)
    /// and verifies both canonicalize to the exact same `(macro_path, group_name, weight)` sequence.
    #[test]
    fn permuted_string_table_ids_canonicalize_identically() {
        // Slot 1: small loadouts.xml (3 loadouts) interns group names in order A, B, C, D, E, F.
        let mut mem1 = MockMem::new();
        let st1_names: [&[u8]; 7] = [
            b"",
            b"turret_m_top_front",
            b"shield_l_main_group",
            b"turret_l_left_broadside",
            b"grp_short",
            b"turret_m_rear_defense_long_name_exceeds_sso",
            b"shield_m_side_aux",
        ];
        let st1_ptr = mem1.make_string_table(&st1_names);
        let st1 = read_string_table_at(&mem1, st1_ptr).unwrap();
        // Vector ordered by Slot 1's ascending group_StringID (0..6):
        let vec1 = mem1.make_upgrade_vec(&[
            (b"", 0, 1.0),
            (b"ship_arg_l_destroyer_01_a_macro", 1, 0.8),
            (b"ship_arg_l_destroyer_01_a_macro", 2, 1.0),
            (b"short_macro", 3, 0.5),
            (b"short_macro", 4, 0.9),
            (b"ship_arg_l_destroyer_01_a_macro", 5, 0.7),
            (b"ship_arg_l_destroyer_01_a_macro", 6, 0.6),
            (b"short_macro", 4, 0.2), // same (macro, group) with lower weight
        ]);

        // Slot 2: huge loadouts.xml (563 loadouts) interns 560 unrelated strings first, then the same group names in
        // completely reversed/permuted order!
        let mut mem2 = MockMem::new();
        let mut st2_names: [&[u8]; 570] = [b"filler_loadout_group"; 570];
        st2_names[0] = b"";
        st2_names[561] = b"shield_m_side_aux";
        st2_names[562] = b"turret_m_rear_defense_long_name_exceeds_sso";
        st2_names[563] = b"grp_short";
        st2_names[564] = b"turret_l_left_broadside";
        st2_names[565] = b"shield_l_main_group";
        st2_names[566] = b"turret_m_top_front";
        let st2_ptr = mem2.make_string_table(&st2_names);
        let st2 = read_string_table_at(&mem2, st2_ptr).unwrap();
        // Vector ordered by Slot 2's ascending group_StringID (different order from Slot 1!):
        let vec2 = mem2.make_upgrade_vec(&[
            (b"", 0, 1.0),
            (b"ship_arg_l_destroyer_01_a_macro", 561, 0.6),
            (b"ship_arg_l_destroyer_01_a_macro", 562, 0.7),
            (b"short_macro", 563, 0.9),
            (b"short_macro", 563, 0.2),
            (b"short_macro", 564, 0.5),
            (b"ship_arg_l_destroyer_01_a_macro", 565, 1.0),
            (b"ship_arg_l_destroyer_01_a_macro", 566, 0.8),
        ]);

        assert_eq!(canonicalize_upgrade_groups_with_mem(&mut mem1, vec1, Some(st1)), SortOutcome::Sorted);
        assert_eq!(canonicalize_upgrade_groups_with_mem(&mut mem2, vec2, Some(st2)), SortOutcome::Sorted);

        // Second call must hit the zero-write fast path!
        let writes1 = mem1.writes;
        assert_eq!(
            canonicalize_upgrade_groups_with_mem(&mut mem1, vec1, Some(st1)),
            SortOutcome::AlreadyCanonical
        );
        assert_eq!(mem1.writes, writes1);

        let expected: [(&[u8], &[u8], f32); 8] = [
            (b"", b"", 1.0),
            (b"ship_arg_l_destroyer_01_a_macro", b"shield_l_main_group", 1.0),
            (b"ship_arg_l_destroyer_01_a_macro", b"shield_m_side_aux", 0.6),
            (b"ship_arg_l_destroyer_01_a_macro", b"turret_m_rear_defense_long_name_exceeds_sso", 0.7),
            (b"ship_arg_l_destroyer_01_a_macro", b"turret_m_top_front", 0.8),
            (b"short_macro", b"grp_short", 0.2),
            (b"short_macro", b"grp_short", 0.9),
            (b"short_macro", b"turret_l_left_broadside", 0.5),
        ];
        for (i, &(exp_m, exp_g, exp_w)) in expected.iter().enumerate() {
            let mut m1 = [0u8; 256];
            let mut g1 = [0u8; 256];
            let mut m2 = [0u8; 256];
            let mut g2 = [0u8; 256];
            let (ml1, gl1, w1) = mem1.read_logical_entry(vec1, st1, i, &mut m1, &mut g1);
            let (ml2, gl2, w2) = mem2.read_logical_entry(vec2, st2, i, &mut m2, &mut g2);
            assert_eq!(&m1[..ml1], exp_m);
            assert_eq!(&g1[..gl1], exp_g);
            assert_eq!(w1, exp_w.to_bits());
            assert_eq!(&m2[..ml2], exp_m);
            assert_eq!(&g2[..gl2], exp_g);
            assert_eq!(w2, exp_w.to_bits());
        }
    }

    /// Exercises the Shell-sort path (`count > 32`, here 60 entries) and verifies full permutation invariance.
    #[test]
    fn shell_sort_path_handles_large_vectors_and_long_strings() {
        let mut mem = MockMem::new();
        // Build 60 distinct group names (each 20 bytes -> heap-allocated std::string) in reverse order.
        let mut labels = [[b'0'; 20]; 60];
        for (i, label) in labels.iter_mut().enumerate() {
            label[..14].copy_from_slice(b"group_station_");
            label[14] = b'0' + ((i / 10) as u8);
            label[15] = b'0' + ((i % 10) as u8);
            label[16..20].copy_from_slice(b"_tur");
        }
        let mut table_slices: [&[u8]; 60] = [b""; 60];
        for i in 0..60 {
            // Reverse index mapping: ID i gets label (59 - i).
            table_slices[i] = &labels[59 - i];
        }
        let st_ptr = mem.make_string_table(&table_slices);
        let st = read_string_table_at(&mem, st_ptr).unwrap();

        // Construct a >128-byte macro path to also exercise multi-chunk comparison.
        let long_macro_a = [b'a'; 150];
        let mut long_macro_b = [b'a'; 150];
        long_macro_b[149] = b'b';

        let mut items: [(&[u8], u32, f32); 60] = [(&long_macro_a, 0, 1.0); 60];
        for i in 0..60 {
            let m: &[u8] = if i % 2 == 0 { &long_macro_b } else { &long_macro_a };
            items[i] = (m, i as u32, 1.0);
        }
        let vec = mem.make_upgrade_vec(&items);
        assert_eq!(canonicalize_upgrade_groups_with_mem(&mut mem, vec, Some(st)), SortOutcome::Sorted);

        // First 30 must be long_macro_a with ascending group names; next 30 must be long_macro_b with ascending names.
        for block in 0..2 {
            let exp_m: &[u8] = if block == 0 { &long_macro_a } else { &long_macro_b };
            let mut prev_g = [0u8; 256];
            let mut prev_glen = 0usize;
            for k in 0..30 {
                let mut m = [0u8; 256];
                let mut g = [0u8; 256];
                let (ml, gl, _) = mem.read_logical_entry(vec, st, block * 30 + k, &mut m, &mut g);
                assert_eq!(&m[..ml], exp_m);
                if k > 0 {
                    assert!(prev_g[..prev_glen] < g[..gl]);
                }
                prev_g[..gl].copy_from_slice(&g[..gl]);
                prev_glen = gl;
            }
        }
    }

    /// Verifies fail-closed behavior: invalid StringID, unreadable heap pointer, unaligned range, or missing table
    /// leaves the vector completely untouched (zero writes).
    #[test]
    fn fail_closed_leaves_vector_untouched_on_invalid_inputs() {
        let mut mem = MockMem::new();
        let st_ptr = mem.make_string_table(&[b"", b"beta", b"alpha"]);
        let st = read_string_table_at(&mem, st_ptr).unwrap();

        // Out-of-bounds group_StringID (99 >= 3) on second element -> must not mutate!
        let bad_id_vec = mem.make_upgrade_vec(&[(b"z_macro", 1, 1.0), (b"a_macro", 99, 1.0)]);
        assert_eq!(
            canonicalize_upgrade_groups_with_mem(&mut mem, bad_id_vec, Some(st)),
            SortOutcome::Skipped
        );
        assert_eq!(mem.writes, 0);

        // Missing StringTable -> must not mutate!
        let ok_vec = mem.make_upgrade_vec(&[(b"z_macro", 1, 1.0), (b"a_macro", 2, 1.0)]);
        assert_eq!(canonicalize_upgrade_groups_with_mem(&mut mem, ok_vec, None), SortOutcome::Skipped);
        assert_eq!(mem.writes, 0);

        // Corrupt heap pointer in macro_path -> must not mutate!
        let bad_heap_vec = mem.make_upgrade_vec(&[(b"macro_long_enough_for_heap_1", 1, 1.0), (b"a", 2, 1.0)]);
        let begin = read_addr(&mem, bad_heap_vec).unwrap();
        mem.put_u64(begin, 0xdead_beef_0000); // unmapped heap pointer
        assert_eq!(
            canonicalize_upgrade_groups_with_mem(&mut mem, bad_heap_vec, Some(st)),
            SortOutcome::Skipped
        );
        assert_eq!(mem.writes, 0);

        // Unaligned end - begin (not a multiple of 0x28) -> must not mutate!
        let unaligned_vec = mem.alloc(0x18);
        let data = mem.alloc(0x60);
        mem.put_u64(unaligned_vec, data.value() as u64);
        mem.put_u64(unaligned_vec.offset(8), data.offset(0x28 + 3).value() as u64);
        assert_eq!(
            canonicalize_upgrade_groups_with_mem(&mut mem, unaligned_vec, Some(st)),
            SortOutcome::Skipped
        );
        assert_eq!(mem.writes, 0);

        // Count > UPGRADE_GROUP_MAX -> must not mutate!
        let huge_vec = mem.alloc(0x18);
        mem.put_u64(huge_vec, data.value() as u64);
        mem.put_u64(
            huge_vec.offset(8),
            data.offset((UPGRADE_GROUP_MAX + 1) * UPGRADE_GROUP_BYTES).value() as u64,
        );
        assert_eq!(canonicalize_upgrade_groups_with_mem(&mut mem, huge_vec, Some(st)), SortOutcome::Skipped);
        assert_eq!(mem.writes, 0);
    }

    /// Verifies `orig_bytes`, `pin_bytes_ok` (unpatched and patched), and `write_stub` encoding.
    #[test]
    fn prologue_pin_and_stub_encoding_match_verified_x4_bytes() {
        let mut orig = [0u8; 5];
        orig_bytes(&mut orig);
        assert_eq!(orig, [0x48, 0x8b, 0xc4, 0x48, 0x89]);

        assert!(pin_bytes_ok(&PROLOGUE, false));
        assert!(!pin_bytes_ok(&PROLOGUE, true));

        let mut patched = PROLOGUE;
        patched[0] = 0xe9;
        patched[1..5].copy_from_slice(&0x1234_5678i32.to_le_bytes());
        assert!(pin_bytes_ok(&patched, true));
        assert!(!pin_bytes_ok(&patched, false));

        // Any single-byte tamper after byte 5 fails both states.
        patched[7] ^= 1;
        assert!(!pin_bytes_ok(&patched, true));
        let mut tampered = PROLOGUE;
        tampered[20] ^= 1;
        assert!(!pin_bytes_ok(&tampered, false));

        // Stub encoding: exact code prefix + qword slots at +0x50 and +0x58.
        let mut stub = [0u8; STUB_BYTES];
        let entry = Address::new(0x0000_7ff7_1122_3344);
        let back = Address::new(0x0000_0001_4050_5fb7);
        write_stub(&mut stub, entry, back);
        assert_eq!(&stub[..STUB_CODE.len()], &STUB_CODE);
        assert_eq!(&stub[STUB_CODE.len()..STUB_ENTRY_SLOT], &[0xcc; STUB_ENTRY_SLOT - STUB_CODE.len()]);
        assert_eq!(read_u64_le(&stub, STUB_ENTRY_SLOT), entry.value() as u64);
        assert_eq!(read_u64_le(&stub, STUB_BACK_SLOT), back.value() as u64);
    }
}
