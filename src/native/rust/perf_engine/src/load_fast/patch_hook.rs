//! Live Stage-1 `PatchIndex` hook: pre-load `extensions/` directory walker + dynamic PE64 IAT hooks on
//! `KERNEL32.dll!{GetFileAttributesW, GetFileAttributesExW, CreateFileW}` (build-independent across
//! 611726, 634655, and future hotfixes).

#[cfg(windows)]
use core::ffi::c_void;
#[cfg(windows)]
use core::sync::atomic::AtomicU64;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Address, Cell, image};
#[cfg(windows)]
use x4::{os, patch};

use super::patch_index::hash_norm_path_pair;
use super::{MODE_ACTIVE, MODE_OFF, MODE_VERIFY, mode_cached};

/// Slot count for the live `extensions/` catalog (holds up to 49,152 entries at <=75% load).
pub const LIVE_PATCH_SLOTS: usize = 65_536;
/// Windows `INVALID_FILE_ATTRIBUTES` sentinel (`0xffff_ffff`).
pub const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;
/// Windows `INVALID_HANDLE_VALUE` sentinel (`usize::MAX`).
pub const INVALID_HANDLE_VALUE: usize = usize::MAX;
/// Windows `ERROR_FILE_NOT_FOUND` (`2`).
pub const ERROR_FILE_NOT_FOUND: u32 = 2;
/// Windows `FILE_ATTRIBUTE_DIRECTORY` (`0x10`).
pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
/// Windows `GetFileExInfoStandard` (`0`) info level for `GetFileAttributesExW`.
pub const GET_FILE_EX_INFO_STANDARD: u32 = 0;
/// Windows `OPEN_EXISTING` (`3`) creation disposition for `CreateFileW`.
pub const OPEN_EXISTING: u32 = 3;
/// Access bits that can mutate/delete/create metadata — any bit set bypasses read-only `CreateFileW` miss fast path.
const CREATE_WRITE_OR_DELETE_MASK: u32 = 0x520D_0116;
/// Bitmask flag for `LivePatchStatus::hooks_mask`: `GetFileAttributesW` IAT slot armed.
pub const HOOK_BIT_ATTR_W: u32 = 1 << 0;
/// Bitmask flag for `LivePatchStatus::hooks_mask`: `GetFileAttributesExW` IAT slot armed.
pub const HOOK_BIT_ATTR_EX_W: u32 = 1 << 1;
/// Bitmask flag for `LivePatchStatus::hooks_mask`: `CreateFileW` IAT slot armed.
pub const HOOK_BIT_CREATE_W: u32 = 1 << 2;
/// Maximum UTF-16 path units accepted by the fast-path hook (longer paths pass through to OS).
const MAX_WIDE_PATH: usize = 520;
/// Maximum ASCII normalized relative path length tracked under `extensions/`.
const MAX_REL_PATH: usize = 260;
/// Maximum directories queued simultaneously in the temporary heap-allocated DFS worklist.
pub const MAX_WALK_DIRS: usize = 4_096;
/// Stride in bytes per worklist frame (`MAX_REL_PATH` path bytes + `u16` length + 2 pad bytes = 264).
#[cfg(windows)]
const WALK_FRAME_STRIDE: usize = 264;

/// ELF64 header identification magic (`\x7fELF`).
const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];
/// ELF64 class identifier (`ELFCLASS64 = 2`).
const ELF_CLASS_64: u8 = 2;
/// ELF64 little-endian data encoding (`ELFDATA2LSB = 1`).
const ELF_DATA_LSB: u8 = 1;
/// ELF64 x86-64 machine identifier (`EM_X86_64 = 0x3e`).
const ELF_MACHINE_X86_64: u16 = 0x003e;
/// Minimum ELF64 header bytes needed to validate magic, class, endianness, and machine.
const ELF_HEADER_MIN: usize = 20;

/// IMAGE_DOS_SIGNATURE (`"MZ"`).
const DOS_SIGNATURE: u16 = 0x5a4d;
/// PE\0\0 signature.
const NT_SIGNATURE: u32 = 0x0000_4550;
/// PE32+ optional header magic.
const PE32PLUS_MAGIC: u16 = 0x020b;
/// Offset of `e_lfanew` inside `IMAGE_DOS_HEADER`.
const DOS_NEW_HEADER: usize = 0x3c;
/// Offset of `DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT]` from `IMAGE_NT_HEADERS64`.
const NT_IMPORT_DIRECTORY: usize = 144;
/// Size of one `IMAGE_IMPORT_DESCRIPTOR` record in bytes.
const IMPORT_DESC_BYTES: usize = 20;
/// Maximum import descriptors walked before failing closed.
const MAX_IMPORT_DLLS: usize = 256;
/// Maximum thunks walked per DLL before failing closed.
const MAX_IMPORT_THUNKS: usize = 8_192;
/// Maximum bytes compared in a PE import DLL or function name.
const MAX_IMPORT_NAME: usize = 128;

/// UTF-16 `"kernel32.dll\0"` for `x4::os::export` lookups.
#[cfg(windows)]
const KERNEL32_W: [u16; 13] = [
    b'k' as u16,
    b'e' as u16,
    b'r' as u16,
    b'n' as u16,
    b'e' as u16,
    b'l' as u16,
    b'3' as u16,
    b'2' as u16,
    b'.' as u16,
    b'd' as u16,
    b'l' as u16,
    b'l' as u16,
    0,
];

/// Cached 36-byte Windows `WIN32_FILE_ATTRIBUTE_DATA` payload for `GetFileAttributesExW` hits.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Win32FileAttrData {
    /// File attribute bitmask (`dwFileAttributes`; `0` when populated without metadata).
    pub dw_file_attributes: u32,
    /// Creation timestamp (`ftCreationTime` low, high).
    pub ft_creation_time: [u32; 2],
    /// Last access timestamp (`ftLastAccessTime` low, high).
    pub ft_last_access_time: [u32; 2],
    /// Last write timestamp (`ftLastWriteTime` low, high).
    pub ft_last_write_time: [u32; 2],
    /// High 32 bits of file size (`nFileSizeHigh`).
    pub n_file_size_high: u32,
    /// Low 32 bits of file size (`nFileSizeLow`).
    pub n_file_size_low: u32,
}

const _: () = assert!(core::mem::size_of::<Win32FileAttrData>() == 36);

impl Win32FileAttrData {
    /// Construct a zeroed attribute data block.
    pub const fn zeroed() -> Self {
        Self {
            dw_file_attributes: 0,
            ft_creation_time: [0; 2],
            ft_last_access_time: [0; 2],
            ft_last_write_time: [0; 2],
            n_file_size_high: 0,
            n_file_size_low: 0,
        }
    }

    /// Construct an attribute-only record (timestamps and size zeroed; suitable for `GetFileAttributesW` only).
    pub const fn from_attrs_only(attrs: u32) -> Self {
        Self { dw_file_attributes: attrs, ..Self::zeroed() }
    }

    /// Serialize into exact 36-byte little-endian `WIN32_FILE_ATTRIBUTE_DATA` wire layout.
    pub fn to_le_bytes(self) -> [u8; 36] {
        let mut out = [0u8; 36];
        out[0..4].copy_from_slice(&self.dw_file_attributes.to_le_bytes());
        out[4..8].copy_from_slice(&self.ft_creation_time[0].to_le_bytes());
        out[8..12].copy_from_slice(&self.ft_creation_time[1].to_le_bytes());
        out[12..16].copy_from_slice(&self.ft_last_access_time[0].to_le_bytes());
        out[16..20].copy_from_slice(&self.ft_last_access_time[1].to_le_bytes());
        out[20..24].copy_from_slice(&self.ft_last_write_time[0].to_le_bytes());
        out[24..28].copy_from_slice(&self.ft_last_write_time[1].to_le_bytes());
        out[28..32].copy_from_slice(&self.n_file_size_high.to_le_bytes());
        out[32..36].copy_from_slice(&self.n_file_size_low.to_le_bytes());
        out
    }

    /// True if full file metadata (timestamps or size) was recorded alongside `dw_file_attributes`.
    pub const fn has_full_meta(self) -> bool {
        self.dw_file_attributes != 0
            && (self.ft_last_write_time[0] != 0
                || self.ft_last_write_time[1] != 0
                || self.ft_creation_time[0] != 0
                || self.ft_creation_time[1] != 0
                || self.n_file_size_low != 0
                || self.n_file_size_high != 0)
    }
}

/// Windows `WIN32_FIND_DATAW` layout (592 bytes) used by `FindFirstFileW` / `FindNextFileW`.
#[cfg(windows)]
#[repr(C)]
struct Win32FindDataW {
    /// File attribute bitmask (`FILE_ATTRIBUTE_*`).
    dw_file_attributes: u32,
    /// Creation timestamp.
    ft_creation_time: [u32; 2],
    /// Last access timestamp.
    ft_last_access_time: [u32; 2],
    /// Last write timestamp.
    ft_last_write_time: [u32; 2],
    /// High 32 bits of file size.
    n_file_size_high: u32,
    /// Low 32 bits of file size.
    n_file_size_low: u32,
    /// Reserved / reparse tag.
    dw_reserved0: u32,
    /// Reserved.
    dw_reserved1: u32,
    /// NUL-terminated UTF-16 entry name (`MAX_PATH = 260`).
    c_file_name: [u16; 260],
    /// NUL-terminated 8.3 short name.
    c_alternate_file_name: [u16; 14],
}

#[cfg(windows)]
const _: () = assert!(core::mem::size_of::<Win32FindDataW>() == 592);

#[cfg(windows)]
impl Win32FindDataW {
    /// Return a zero-initialized `Win32FindDataW` buffer.
    const fn zeroed() -> Self {
        Self {
            dw_file_attributes: 0,
            ft_creation_time: [0; 2],
            ft_last_access_time: [0; 2],
            ft_last_write_time: [0; 2],
            n_file_size_high: 0,
            n_file_size_low: 0,
            dw_reserved0: 0,
            dw_reserved1: 0,
            c_file_name: [0; 260],
            c_alternate_file_name: [0; 14],
        }
    }

    /// Extract the 36-byte `WIN32_FILE_ATTRIBUTE_DATA` prefix from this find entry.
    const fn attr_data(&self) -> Win32FileAttrData {
        Win32FileAttrData {
            dw_file_attributes: self.dw_file_attributes,
            ft_creation_time: self.ft_creation_time,
            ft_last_access_time: self.ft_last_access_time,
            ft_last_write_time: self.ft_last_write_time,
            n_file_size_high: self.n_file_size_high,
            n_file_size_low: self.n_file_size_low,
        }
    }
}

/// One open-addressed slot in the live read-mostly `extensions/` catalog (`hash_a == 0` = empty).
#[derive(Clone, Copy)]
struct LiveSlot {
    /// Primary FNV-1a 64-bit normalized path hash (never 0 when occupied).
    hash_a: u64,
    /// Secondary independent 64-bit normalized path fingerprint.
    hash_b: u64,
    /// Cached Windows `WIN32_FILE_ATTRIBUTE_DATA` (attributes, timestamps, and size).
    meta: Win32FileAttrData,
}

impl LiveSlot {
    /// Empty unoccupied slot sentinel.
    const EMPTY: Self = Self { hash_a: 0, hash_b: 0, meta: Win32FileAttrData::zeroed() };
}

/// Live read-mostly open-addressed table populated once at pre-load before the IAT hooks are armed.
static LIVE_SLOTS: Cell<[LiveSlot; LIVE_PATCH_SLOTS]> = Cell::new([LiveSlot::EMPTY; LIVE_PATCH_SLOTS]);
/// Number of distinct entries stored in `LIVE_SLOTS`.
static LIVE_LEN: AtomicUsize = AtomicUsize::new(0);
/// True when `LIVE_SLOTS` was sealed cleanly with zero truncation or overflow.
static LIVE_SEALED: AtomicBool = AtomicBool::new(false);
/// True if `LIVE_SLOTS` hit its 75% load ceiling during population.
static LIVE_OVERFLOW: AtomicBool = AtomicBool::new(false);
/// Normalized lowercase ASCII root prefix ending in `"extensions/"` (e.g. `"c:/.../extensions/"`).
static ROOT_PREFIX: Cell<[u8; MAX_REL_PATH]> = Cell::new([0; MAX_REL_PATH]);
/// Active byte length of `ROOT_PREFIX`.
static ROOT_LEN: AtomicUsize = AtomicUsize::new(0);
/// True once `LIVE_SLOTS` and `ROOT_PREFIX` have been populated and published with `Release`.
static INDEX_READY: AtomicBool = AtomicBool::new(false);
/// True while one or more live IAT slots point to our hooks.
static HOOK_ARMED: AtomicBool = AtomicBool::new(false);
/// Bitmask of currently armed IAT hooks (`HOOK_BIT_*`).
static ARMED_HOOKS_MASK: AtomicU32 = AtomicU32::new(0);
/// Address of X4.exe's `KERNEL32.dll!GetFileAttributesW` IAT slot (`0` when unarmed).
static IAT_SLOT: AtomicUsize = AtomicUsize::new(0);
/// Address of X4.exe's `KERNEL32.dll!GetFileAttributesExW` IAT slot (`0` when unarmed).
static IAT_EX_SLOT: AtomicUsize = AtomicUsize::new(0);
/// Address of X4.exe's `KERNEL32.dll!CreateFileW` IAT slot (`0` when unarmed).
static IAT_CREATE_SLOT: AtomicUsize = AtomicUsize::new(0);
/// Original `KERNEL32.dll!GetFileAttributesW` pointer saved before swapping the IAT slot.
#[cfg(windows)]
static ORIG_FN: AtomicU64 = AtomicU64::new(0);
/// Original `KERNEL32.dll!GetFileAttributesExW` pointer saved before swapping the IAT slot.
#[cfg(windows)]
static ORIG_EX_FN: AtomicU64 = AtomicU64::new(0);
/// Original `KERNEL32.dll!CreateFileW` pointer saved before swapping the IAT slot.
#[cfg(windows)]
static ORIG_CREATE_FN: AtomicU64 = AtomicU64::new(0);
/// Number of distinct paths indexed during the last pre-load walk.
static INDEXED_ENTRIES: AtomicU32 = AtomicU32::new(0);

/// Maximum safe occupancy in `LIVE_SLOTS` (75% load ceiling).
const LIVE_MAX_ENTRIES: usize = (LIVE_PATCH_SLOTS * 3) / 4;

/// Clear `LIVE_SLOTS` and associated metadata in place without passing large arrays through the stack.
fn live_clear() {
    LIVE_SLOTS.fill(LiveSlot::EMPTY);
    LIVE_LEN.store(0, Relaxed);
    LIVE_SEALED.store(false, Relaxed);
    LIVE_OVERFLOW.store(false, Relaxed);
}

/// Insert one normalized path and its Windows attribute metadata into `LIVE_SLOTS`; false on overflow.
fn live_insert_meta(path: &[u8], meta: Win32FileAttrData) -> bool {
    let (hash_a, hash_b) = hash_norm_path_pair(path);
    let start = (hash_a as usize) % LIVE_PATCH_SLOTS;
    let mut step = 0usize;
    while step < LIVE_PATCH_SLOTS {
        let pos = (start + step) % LIVE_PATCH_SLOTS;
        let slot = LIVE_SLOTS.at(pos);
        if slot.hash_a == 0 {
            let cur = LIVE_LEN.load(Relaxed);
            if cur >= LIVE_MAX_ENTRIES {
                LIVE_OVERFLOW.store(true, Relaxed);
                LIVE_SEALED.store(false, Relaxed);
                return false;
            }
            LIVE_SLOTS.set_at(pos, LiveSlot { hash_a, hash_b, meta });
            LIVE_LEN.store(cur + 1, Relaxed);
            return true;
        }
        if slot.hash_a == hash_a && slot.hash_b == hash_b {
            if meta.dw_file_attributes != 0 {
                LIVE_SLOTS.set_at(pos, LiveSlot { hash_a, hash_b, meta });
            }
            return true;
        }
        step += 1;
    }
    LIVE_OVERFLOW.store(true, Relaxed);
    LIVE_SEALED.store(false, Relaxed);
    false
}

/// Lock-free O(1) read lookup in `LIVE_SLOTS` after `INDEX_READY` is published (`None` = absent).
fn live_lookup_meta(path: &[u8]) -> Option<Win32FileAttrData> {
    if LIVE_LEN.load(Acquire) == 0 {
        return None;
    }
    let (hash_a, hash_b) = hash_norm_path_pair(path);
    let start = (hash_a as usize) % LIVE_PATCH_SLOTS;
    let mut step = 0usize;
    while step < LIVE_PATCH_SLOTS {
        let pos = (start + step) % LIVE_PATCH_SLOTS;
        let slot = LIVE_SLOTS.at(pos);
        if slot.hash_a == 0 {
            return None;
        }
        if slot.hash_a == hash_a && slot.hash_b == hash_b {
            return Some(slot.meta);
        }
        step += 1;
    }
    None
}

/// Return true when `LIVE_SLOTS` is published, sealed without overflow, and has zero verify mismatches.
pub fn live_authoritative() -> bool {
    INDEX_READY.load(Acquire)
        && LIVE_SEALED.load(Acquire)
        && !LIVE_OVERFLOW.load(Acquire)
        && super::patch_mismatches() == 0
}

/// Telemetry snapshot of the live Stage-1 `PatchIndex` hooks.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct LivePatchStatus {
    /// True if one or more Win32 file-query IAT hooks are currently installed.
    pub armed: bool,
    /// True if the `extensions/` index was built without truncation/overflow and has zero mismatches.
    pub authoritative: bool,
    /// Number of indexed paths stored in `LIVE_SLOTS`.
    pub entries: u32,
    /// Address of the hooked `GetFileAttributesW` IAT slot (`0` when unarmed).
    pub iat_slot: usize,
    /// Bitmask of armed IAT hooks (`HOOK_BIT_ATTR_W | HOOK_BIT_ATTR_EX_W | HOOK_BIT_CREATE_W`).
    pub hooks_mask: u32,
}

/// Normalize one ASCII byte (`\` -> `/`, `A..=Z` -> `a..=z`).
fn norm_ascii(b: u8) -> u8 {
    match b {
        b'\\' => b'/',
        b'A'..=b'Z' => b + 32,
        other => other,
    }
}

/// Return true for dynamic runtime extension subtrees (such as `x4_lan_lab`) that the launcher may mutate
/// while X4 is running (e.g. `join-ready.lua`, `join.x4join`, `config.lua`) and must always query the OS.
pub fn is_dynamic_ext_path(rel: &[u8]) -> bool {
    rel == b"x4_lan_lab" || rel.starts_with(b"x4_lan_lab/")
}

/// Read a little-endian `u16` at `off` through `read_u8`.
fn read_u16_with(off: usize, read_u8: &impl Fn(usize) -> Option<u8>) -> Option<u16> {
    Some(u16::from_le_bytes([read_u8(off)?, read_u8(off.checked_add(1)?)?]))
}

/// Read a little-endian `u32` at `off` through `read_u8`.
fn read_u32_with(off: usize, read_u8: &impl Fn(usize) -> Option<u8>) -> Option<u32> {
    Some(u32::from_le_bytes([
        read_u8(off)?,
        read_u8(off.checked_add(1)?)?,
        read_u8(off.checked_add(2)?)?,
        read_u8(off.checked_add(3)?)?,
    ]))
}

/// Read a little-endian `u64` at `off` through `read_u8`.
fn read_u64_with(off: usize, read_u8: &impl Fn(usize) -> Option<u8>) -> Option<u64> {
    let lo = read_u32_with(off, read_u8)?;
    let hi = read_u32_with(off.checked_add(4)?, read_u8)?;
    Some(u64::from(lo) | (u64::from(hi) << 32))
}

/// Read a NUL-terminated ASCII string at `off` and compare against `expected` (case-insensitive if `ci`).
fn match_cstr_with(off: usize, expected: &[u8], ci: bool, read_u8: &impl Fn(usize) -> Option<u8>) -> bool {
    if expected.len() >= MAX_IMPORT_NAME {
        return false;
    }
    for (i, &want) in expected.iter().enumerate() {
        let Some(actual) = off.checked_add(i).and_then(read_u8) else {
            return false;
        };
        let eq = if ci { actual.eq_ignore_ascii_case(&want) } else { actual == want };
        if !eq {
            return false;
        }
    }
    off.checked_add(expected.len()).and_then(read_u8) == Some(0)
}

/// Walk a PE64 Import Directory using `read_u8` and return the IAT slot RVA for `dll_name!func_name`.
fn find_iat_slot_with(
    image_size: usize,
    dll_name: &[u8],
    func_name: &[u8],
    read_u8: impl Fn(usize) -> Option<u8>,
) -> Option<usize> {
    if image_size < 0x100 {
        return None;
    }
    if read_u16_with(0, &read_u8)? != DOS_SIGNATURE {
        return None;
    }
    let e_lfanew = read_u32_with(DOS_NEW_HEADER, &read_u8)? as usize;
    if e_lfanew > image_size.checked_sub(NT_IMPORT_DIRECTORY + 8)? {
        return None;
    }
    if read_u32_with(e_lfanew, &read_u8)? != NT_SIGNATURE {
        return None;
    }
    if read_u16_with(e_lfanew + 24, &read_u8)? != PE32PLUS_MAGIC {
        return None;
    }
    let imp_rva = read_u32_with(e_lfanew + NT_IMPORT_DIRECTORY, &read_u8)? as usize;
    let imp_size = read_u32_with(e_lfanew + NT_IMPORT_DIRECTORY + 4, &read_u8)? as usize;
    if imp_rva == 0 || imp_size < IMPORT_DESC_BYTES || imp_rva > image_size.checked_sub(IMPORT_DESC_BYTES)? {
        return None;
    }

    let mut desc_idx = 0usize;
    while desc_idx < MAX_IMPORT_DLLS {
        let desc_off = imp_rva.checked_add(desc_idx.checked_mul(IMPORT_DESC_BYTES)?)?;
        if desc_off > image_size.checked_sub(IMPORT_DESC_BYTES)? {
            break;
        }
        let orig_first = read_u32_with(desc_off, &read_u8)? as usize;
        let name_rva = read_u32_with(desc_off + 12, &read_u8)? as usize;
        let first_thunk = read_u32_with(desc_off + 16, &read_u8)? as usize;
        if orig_first == 0 && name_rva == 0 && first_thunk == 0 {
            break;
        }
        if name_rva != 0
            && name_rva < image_size
            && first_thunk != 0
            && first_thunk < image_size
            && match_cstr_with(name_rva, dll_name, true, &read_u8)
        {
            let lookup_rva = if orig_first != 0 { orig_first } else { first_thunk };
            let mut thunk_idx = 0usize;
            while thunk_idx < MAX_IMPORT_THUNKS {
                let entry_off = lookup_rva.checked_add(thunk_idx.checked_mul(8)?)?;
                let slot_off = first_thunk.checked_add(thunk_idx.checked_mul(8)?)?;
                if entry_off > image_size.checked_sub(8)? || slot_off > image_size.checked_sub(8)? {
                    break;
                }
                let thunk_val = read_u64_with(entry_off, &read_u8)?;
                if thunk_val == 0 {
                    break;
                }
                // Skip ordinal-only imports (bit 63 set).
                if (thunk_val & (1u64 << 63)) == 0 {
                    let name_entry = (thunk_val as u32 as usize).checked_add(2)?;
                    if name_entry < image_size && match_cstr_with(name_entry, func_name, false, &read_u8) {
                        return Some(slot_off);
                    }
                }
                thunk_idx += 1;
            }
        }
        desc_idx += 1;
    }
    None
}

/// Walk the PE64 Import Directory inside an in-memory slice and return the IAT slot RVA (pure/unit-testable).
pub fn find_iat_slot_in_slice(image: &[u8], dll_name: &[u8], func_name: &[u8]) -> Option<usize> {
    find_iat_slot_with(image.len(), dll_name, func_name, |off| image.get(off).copied())
}

/// Validate an ELF64 little-endian x86-64 header using `read_u8` (prep for Linux `.got.plt` `newfstatat` hooks).
fn has_elf64_x86_64_header_with(image_size: usize, read_u8: impl Fn(usize) -> Option<u8>) -> bool {
    if image_size < ELF_HEADER_MIN {
        return false;
    }
    let magic = [read_u8(0), read_u8(1), read_u8(2), read_u8(3)];
    if magic != [Some(ELF_MAGIC[0]), Some(ELF_MAGIC[1]), Some(ELF_MAGIC[2]), Some(ELF_MAGIC[3])] {
        return false;
    }
    read_u8(4) == Some(ELF_CLASS_64)
        && read_u8(5) == Some(ELF_DATA_LSB)
        && read_u16_with(18, &read_u8) == Some(ELF_MACHINE_X86_64)
}

/// Return true when `image` begins with a valid ELF64 little-endian x86-64 header (pure/unit-testable).
pub fn has_elf64_x86_64_header_in_slice(image: &[u8]) -> bool {
    has_elf64_x86_64_header_with(image.len(), |off| image.get(off).copied())
}

/// Walk the live PE64 Import Directory at `image_base` to find the IAT slot for `dll_name!func_name`.
/// Uses guarded `Address::read` calls and works across 611726, 634655, and future builds with zero RVAs.
pub fn find_iat_slot(
    image_base: Address,
    image_size: usize,
    dll_name: &[u8],
    func_name: &[u8],
) -> Option<Address> {
    if image_base.is_null() {
        return None;
    }
    let slot_rva =
        find_iat_slot_with(image_size, dll_name, func_name, |off| image_base.offset(off).read::<u8>())?;
    Some(image_base.offset(slot_rva))
}

/// Normalize `raw` into `out` (lowercase ASCII, `\` -> `/`, collapsed slashes) and return its length.
fn normalize_into(raw: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut len = 0usize;
    let mut prev_slash = false;
    for &b in raw {
        if b == 0 {
            break;
        }
        let ch = norm_ascii(b);
        if ch == b'/' {
            if prev_slash {
                continue;
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
        if len >= out.len() {
            return None;
        }
        out[len] = ch;
        len += 1;
    }
    Some(len)
}

/// Extract a normalized relative path under `extensions/` from a UTF-16 Windows path (`None` if outside scope).
/// Strips optional `\\?\` or `\??\`, matches `root_norm` or relative `extensions/`, excludes dynamic
/// `x4_lan_lab/` runtime paths, and rejects non-ASCII or `.` / `..` segments.
pub fn extract_ext_rel_path(wide: &[u16], root_norm: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut start = 0usize;
    if wide.len() >= 4
        && ((wide[0] == b'\\' as u16
            && wide[1] == b'\\' as u16
            && wide[2] == b'?' as u16
            && wide[3] == b'\\' as u16)
            || (wide[0] == b'\\' as u16
                && wide[1] == b'?' as u16
                && wide[2] == b'?' as u16
                && wide[3] == b'\\' as u16))
    {
        start = 4;
    }

    let mut norm = [0u8; MAX_WIDE_PATH];
    let mut nlen = 0usize;
    let mut prev_slash = false;
    for &unit in &wide[start..] {
        if unit == 0 {
            break;
        }
        if unit > 0x7f {
            return None;
        }
        let ch = norm_ascii(unit as u8);
        if ch == b'/' {
            if prev_slash {
                continue;
            }
            prev_slash = true;
        } else {
            prev_slash = false;
        }
        if nlen >= norm.len() {
            return None;
        }
        norm[nlen] = ch;
        nlen += 1;
    }
    while nlen > 0 && norm[nlen - 1] == b'/' {
        nlen -= 1;
    }
    let path = &norm[..nlen];

    let rel = if !root_norm.is_empty() && path.len() > root_norm.len() && path.starts_with(root_norm) {
        &path[root_norm.len()..]
    } else if let Some(rest) = path.strip_prefix(b"./extensions/") {
        rest
    } else if let Some(rest) = path.strip_prefix(b"extensions/") {
        rest
    } else {
        return None;
    };

    if rel.is_empty() || rel.len() > out.len() || is_dynamic_ext_path(rel) {
        return None;
    }
    // Fail closed on any parent traversal segment (`..`) so OS handles canonicalization.
    for seg in rel.split(|&b| b == b'/') {
        if seg == b".." || seg == b"." {
            return None;
        }
    }
    out[..rel.len()].copy_from_slice(rel);
    Some(rel.len())
}

/// Populate `LIVE_SLOTS` directly from a normalized `root_prefix` and `(rel_path, attrs)` pairs (for tests/loaders).
pub fn populate_live_catalog(root_prefix: &[u8], entries: &[(&[u8], u32)]) -> usize {
    INDEX_READY.store(false, Release);
    let mut root_buf = [0u8; MAX_REL_PATH];
    let mut rlen = normalize_into(root_prefix, &mut root_buf).unwrap_or(0);
    if rlen > 0 && root_buf[rlen - 1] != b'/' && rlen < MAX_REL_PATH {
        root_buf[rlen] = b'/';
        rlen += 1;
    }
    ROOT_PREFIX.store(root_buf);
    ROOT_LEN.store(rlen, Release);

    live_clear();
    for &(path, attrs) in entries {
        let _ = live_insert_meta(path, Win32FileAttrData::from_attrs_only(attrs));
    }
    if !LIVE_OVERFLOW.load(Relaxed) {
        LIVE_SEALED.store(true, Release);
    }
    let count = LIVE_LEN.load(Relaxed);
    INDEXED_ENTRIES.store(count as u32, Release);
    INDEX_READY.store(true, Release);
    count
}

/// Populate `LIVE_SLOTS` with full `Win32FileAttrData` records (used by `GetFileAttributesExW` tests and loaders).
pub fn populate_live_catalog_meta(root_prefix: &[u8], entries: &[(&[u8], Win32FileAttrData)]) -> usize {
    INDEX_READY.store(false, Release);
    let mut root_buf = [0u8; MAX_REL_PATH];
    let mut rlen = normalize_into(root_prefix, &mut root_buf).unwrap_or(0);
    if rlen > 0 && root_buf[rlen - 1] != b'/' && rlen < MAX_REL_PATH {
        root_buf[rlen] = b'/';
        rlen += 1;
    }
    ROOT_PREFIX.store(root_buf);
    ROOT_LEN.store(rlen, Release);

    live_clear();
    for &(path, meta) in entries {
        let _ = live_insert_meta(path, meta);
    }
    if !LIVE_OVERFLOW.load(Relaxed) {
        LIVE_SEALED.store(true, Release);
    }
    let count = LIVE_LEN.load(Relaxed);
    INDEXED_ENTRIES.store(count as u32, Release);
    INDEX_READY.store(true, Release);
    count
}

/// Reset `LIVE_SLOTS` and root prefix state (used by tests and cleanup).
pub fn clear_live_catalog() {
    INDEX_READY.store(false, Release);
    ROOT_LEN.store(0, Release);
    INDEXED_ENTRIES.store(0, Release);
    live_clear();
}

/// Format an ASCII base + relative path + suffix into a NUL-terminated UTF-16 buffer for Win32 FindFirstFileW.
#[cfg(windows)]
fn build_wide_glob(base: &[u8], rel: &[u8], out: &mut [u16; MAX_WIDE_PATH]) -> Option<usize> {
    let mut pos = 0usize;
    for &b in base {
        if pos + 4 >= MAX_WIDE_PATH {
            return None;
        }
        out[pos] = if b == b'/' { b'\\' as u16 } else { u16::from(b) };
        pos += 1;
    }
    for &b in rel {
        if pos + 4 >= MAX_WIDE_PATH {
            return None;
        }
        out[pos] = if b == b'/' { b'\\' as u16 } else { u16::from(b) };
        pos += 1;
    }
    if pos > 0 && out[pos - 1] != b'\\' as u16 {
        out[pos] = b'\\' as u16;
        pos += 1;
    }
    out[pos] = b'*' as u16;
    out[pos + 1] = 0;
    Some(pos + 2)
}

/// Temporary heap-backed DFS directory worklist holding up to `MAX_WALK_DIRS` relative paths.
#[cfg(windows)]
struct DirWorklist {
    /// Base address returned by `x4::os::alloc`.
    base: Address,
    /// Active stack depth (`0..=MAX_WALK_DIRS`).
    sp: usize,
}

#[cfg(windows)]
impl DirWorklist {
    /// Allocate a `MAX_WALK_DIRS` worklist via `os::alloc` and push the empty root frame (`extensions/`).
    fn new() -> Option<Self> {
        let base = os::alloc(MAX_WALK_DIRS * WALK_FRAME_STRIDE)?;
        let mut list = Self { base, sp: 0 };
        let _ = list.push(&[]);
        Some(list)
    }

    /// Push one normalized relative directory path; returns `false` if `MAX_WALK_DIRS` is exceeded.
    fn push(&mut self, rel: &[u8]) -> bool {
        if self.sp >= MAX_WALK_DIRS || rel.len() > MAX_REL_PATH {
            return false;
        }
        let frame = self.base.offset(self.sp * WALK_FRAME_STRIDE);
        if !rel.is_empty() && !frame.write_bytes(rel) {
            return false;
        }
        if !frame.offset(MAX_REL_PATH).write::<u16>(rel.len() as u16) {
            return false;
        }
        self.sp += 1;
        true
    }

    /// Pop the top relative directory path into `out`; returns `None` when the worklist is empty.
    fn pop(&mut self, out: &mut [u8; MAX_REL_PATH]) -> Option<usize> {
        if self.sp == 0 {
            return None;
        }
        self.sp -= 1;
        let frame = self.base.offset(self.sp * WALK_FRAME_STRIDE);
        let len = usize::from(frame.offset(MAX_REL_PATH).read::<u16>()?).min(MAX_REL_PATH);
        if len > 0 && !frame.read_into(&mut out[..len]) {
            return None;
        }
        Some(len)
    }
}

#[cfg(windows)]
impl Drop for DirWorklist {
    /// Release the temporary worklist pages immediately once the pre-load walk finishes.
    fn drop(&mut self) {
        if !self.base.is_null() {
            let _ = os::release(self.base.as_c());
        }
    }
}

/// Walk the running X4 installation's `extensions\` directory tree iteratively and populate `LIVE_SLOTS`.
/// Uses a temporary heap-backed 4096-entry DFS worklist (released on exit) and `FindFirstFileW` / `FindNextFileW`.
#[cfg(windows)]
pub fn populate_from_extensions_dir() -> usize {
    type FindFirstW = extern "C" fn(*const u16, *mut c_void) -> usize;
    type FindNextW = extern "C" fn(usize, *mut c_void) -> i32;
    type FindCloseFn = extern "C" fn(usize) -> i32;

    let base_ptr = image::base();
    if base_ptr.is_null() {
        return 0;
    }
    let Some(find_first) = os::export(&KERNEL32_W, c"FindFirstFileW").and_then(|a| a.as_c_fn::<FindFirstW>())
    else {
        return 0;
    };
    let Some(find_next) = os::export(&KERNEL32_W, c"FindNextFileW").and_then(|a| a.as_c_fn::<FindNextW>())
    else {
        return 0;
    };
    let Some(find_close) = os::export(&KERNEL32_W, c"FindClose").and_then(|a| a.as_c_fn::<FindCloseFn>())
    else {
        return 0;
    };

    let mut exe_wide = [0u16; MAX_WIDE_PATH];
    let exe_len = os::module_file_name(Address::new(base_ptr as usize), &mut exe_wide);
    if exe_len == 0 || exe_len >= MAX_WIDE_PATH {
        return 0;
    }

    // Strip the executable filename to reach the X4 game root, then append "extensions/".
    let mut dir_end = exe_len;
    while dir_end > 0 && exe_wide[dir_end - 1] != b'\\' as u16 && exe_wide[dir_end - 1] != b'/' as u16 {
        dir_end -= 1;
    }
    if dir_end == 0 {
        return 0;
    }
    let mut root_raw = [0u8; MAX_REL_PATH];
    let mut rpos = 0usize;
    for &unit in &exe_wide[..dir_end] {
        if unit > 0x7f || rpos + 12 >= MAX_REL_PATH {
            return 0;
        }
        root_raw[rpos] = norm_ascii(unit as u8);
        rpos += 1;
    }
    for &b in b"extensions/" {
        root_raw[rpos] = b;
        rpos += 1;
    }
    let mut root_norm = [0u8; MAX_REL_PATH];
    let Some(root_len) = normalize_into(&root_raw[..rpos], &mut root_norm) else {
        return 0;
    };

    let Some(mut worklist) = DirWorklist::new() else {
        return 0;
    };

    INDEX_READY.store(false, Release);
    ROOT_PREFIX.store(root_norm);
    ROOT_LEN.store(root_len, Release);

    let mut cur_rel = [0u8; MAX_REL_PATH];
    let mut find_data = Win32FindDataW::zeroed();
    let mut glob_buf = [0u16; MAX_WIDE_PATH];
    let mut child_buf = [0u8; MAX_REL_PATH];
    let mut truncated = false;

    live_clear();
    while let Some(cur_len) = worklist.pop(&mut cur_rel) {
        if build_wide_glob(&root_norm[..root_len], &cur_rel[..cur_len], &mut glob_buf).is_none() {
            truncated = true;
            continue;
        }
        let handle = find_first(glob_buf.as_ptr(), (&raw mut find_data).cast::<c_void>());
        if handle == 0 || handle == usize::MAX {
            continue;
        }
        loop {
            let mut name_len = 0usize;
            let mut ascii_ok = true;
            while name_len < find_data.c_file_name.len() && find_data.c_file_name[name_len] != 0 {
                if find_data.c_file_name[name_len] > 0x7f {
                    ascii_ok = false;
                }
                name_len += 1;
            }
            let is_dot = name_len == 1 && find_data.c_file_name[0] == b'.' as u16;
            let is_dotdot = name_len == 2
                && find_data.c_file_name[0] == b'.' as u16
                && find_data.c_file_name[1] == b'.' as u16;
            if !is_dot && !is_dotdot && name_len > 0 && ascii_ok {
                // Non-ASCII names and paths > MAX_REL_PATH are intentionally skipped WITHOUT setting
                // `truncated = true`, because `extract_ext_rel_path` always returns `None` (passes through
                // to the live OS) for every non-ASCII or > MAX_REL_PATH query.
                let sep = usize::from(cur_len > 0);
                let total = cur_len + sep + name_len;
                if total <= MAX_REL_PATH {
                    child_buf[..cur_len].copy_from_slice(&cur_rel[..cur_len]);
                    if sep == 1 {
                        child_buf[cur_len] = b'/';
                    }
                    for i in 0..name_len {
                        child_buf[cur_len + sep + i] = norm_ascii(find_data.c_file_name[i] as u8);
                    }
                    let rel_slice = &child_buf[..total];
                    if !is_dynamic_ext_path(rel_slice) {
                        let meta = find_data.attr_data();
                        if !live_insert_meta(rel_slice, meta) {
                            truncated = true;
                        }
                        if (meta.dw_file_attributes & FILE_ATTRIBUTE_DIRECTORY) != 0
                            && !worklist.push(rel_slice)
                        {
                            truncated = true;
                        }
                    }
                }
            }
            if find_next(handle, (&raw mut find_data).cast::<c_void>()) == 0 {
                break;
            }
        }
        let _ = find_close(handle);
    }
    if !truncated && !LIVE_OVERFLOW.load(Relaxed) {
        LIVE_SEALED.store(true, Release);
    }

    let count = LIVE_LEN.load(Relaxed);
    INDEXED_ENTRIES.store(count as u32, Release);
    INDEX_READY.store(true, Release);
    count
}

/// Populate `LIVE_SLOTS` from the host `extensions/` directory on non-Windows targets (stub until POSIX walker lands).
#[cfg(not(windows))]
pub fn populate_from_extensions_dir() -> usize {
    0
}

/// Core dispatch logic for `GetFileAttributesW` (pure & unit-testable with mock OS callbacks).
/// Verify mode (`=1`) compares against OS (`lf_patch_mismatches`); active mode (`=2`) short-circuits O(1).
pub fn dispatch_file_attributes(
    wide: &[u16],
    os_query: impl FnOnce(&[u16]) -> Option<u32>,
    set_err: impl FnOnce(u32),
) -> u32 {
    let cur_mode = mode_cached();
    if cur_mode == MODE_OFF || !INDEX_READY.load(Acquire) {
        return os_query(wide).unwrap_or(INVALID_FILE_ATTRIBUTES);
    }

    let rlen = ROOT_LEN.load(Acquire).min(MAX_REL_PATH);
    let root_copy = ROOT_PREFIX.load();
    let mut rel_buf = [0u8; MAX_REL_PATH];
    let Some(rel_len) = extract_ext_rel_path(wide, &root_copy[..rlen], &mut rel_buf) else {
        return os_query(wide).unwrap_or(INVALID_FILE_ATTRIBUTES);
    };
    let rel = &rel_buf[..rel_len];

    if cur_mode == MODE_VERIFY {
        let os_res = os_query(wide);
        let indexed = live_lookup_meta(rel);
        let exists_match = indexed.is_some() == os_res.is_some();
        let dir_match = match (indexed, os_res) {
            (Some(im), Some(oa)) if im.dw_file_attributes != 0 => {
                (im.dw_file_attributes & FILE_ATTRIBUTE_DIRECTORY) == (oa & FILE_ATTRIBUTE_DIRECTORY)
            }
            _ => true,
        };
        let mismatch = !(exists_match && dir_match);
        super::record_live_patch_probe(indexed.is_some(), false, mismatch);
        return os_res.unwrap_or(INVALID_FILE_ATTRIBUTES);
    }

    if cur_mode == MODE_ACTIVE && live_authoritative() {
        match live_lookup_meta(rel) {
            None => {
                super::record_live_patch_probe(false, true, false);
                set_err(ERROR_FILE_NOT_FOUND);
                return INVALID_FILE_ATTRIBUTES;
            }
            Some(meta) if meta.dw_file_attributes != 0 => {
                super::record_live_patch_probe(true, true, false);
                return meta.dw_file_attributes;
            }
            Some(_) => {
                super::record_live_patch_probe(true, false, false);
                return os_query(wide).unwrap_or(INVALID_FILE_ATTRIBUTES);
            }
        }
    }

    os_query(wide).unwrap_or(INVALID_FILE_ATTRIBUTES)
}

/// Core dispatch logic for `GetFileAttributesExW` (pure & unit-testable with mock OS callbacks).
/// Serves misses with 0 OS calls and serves `GetFileExInfoStandard` hits from cached 36-byte metadata.
pub fn dispatch_file_attributes_ex(
    wide: &[u16],
    info_level: u32,
    write_meta: impl FnOnce(&[u8; 36]) -> bool,
    os_query: impl FnOnce() -> Option<u32>,
    set_err: impl FnOnce(u32),
) -> i32 {
    let cur_mode = mode_cached();
    if cur_mode == MODE_OFF || info_level != GET_FILE_EX_INFO_STANDARD || !INDEX_READY.load(Acquire) {
        return i32::from(os_query().is_some());
    }

    let rlen = ROOT_LEN.load(Acquire).min(MAX_REL_PATH);
    let root_copy = ROOT_PREFIX.load();
    let mut rel_buf = [0u8; MAX_REL_PATH];
    let Some(rel_len) = extract_ext_rel_path(wide, &root_copy[..rlen], &mut rel_buf) else {
        return i32::from(os_query().is_some());
    };
    let rel = &rel_buf[..rel_len];

    if cur_mode == MODE_VERIFY {
        let os_res = os_query();
        let indexed = live_lookup_meta(rel);
        let exists_match = indexed.is_some() == os_res.is_some();
        let dir_match = match (indexed, os_res) {
            (Some(im), Some(oa)) if im.dw_file_attributes != 0 => {
                (im.dw_file_attributes & FILE_ATTRIBUTE_DIRECTORY) == (oa & FILE_ATTRIBUTE_DIRECTORY)
            }
            _ => true,
        };
        let mismatch = !(exists_match && dir_match);
        super::record_live_patch_probe(indexed.is_some(), false, mismatch);
        return i32::from(os_res.is_some());
    }

    if cur_mode == MODE_ACTIVE && live_authoritative() {
        match live_lookup_meta(rel) {
            None => {
                super::record_live_patch_probe(false, true, false);
                set_err(ERROR_FILE_NOT_FOUND);
                return 0;
            }
            Some(meta) if meta.has_full_meta() => {
                let bytes = meta.to_le_bytes();
                if write_meta(&bytes) {
                    super::record_live_patch_probe(true, true, false);
                    return 1;
                }
                return i32::from(os_query().is_some());
            }
            Some(_) => {
                super::record_live_patch_probe(true, false, false);
                return i32::from(os_query().is_some());
            }
        }
    }

    i32::from(os_query().is_some())
}

/// Core dispatch logic for read-only `OPEN_EXISTING` `CreateFileW` negative-existence short-circuit.
/// Never intercepts writes, creates, deletes, or hits — only proven misses under static `extensions/` trees.
pub fn dispatch_create_file_read(
    wide: &[u16],
    desired_access: u32,
    creation_disposition: u32,
    os_open: impl FnOnce() -> usize,
    set_err: impl FnOnce(u32),
) -> usize {
    let cur_mode = mode_cached();
    if cur_mode == MODE_OFF
        || creation_disposition != OPEN_EXISTING
        || (desired_access & CREATE_WRITE_OR_DELETE_MASK) != 0
        || !INDEX_READY.load(Acquire)
    {
        return os_open();
    }

    let rlen = ROOT_LEN.load(Acquire).min(MAX_REL_PATH);
    let root_copy = ROOT_PREFIX.load();
    let mut rel_buf = [0u8; MAX_REL_PATH];
    let Some(rel_len) = extract_ext_rel_path(wide, &root_copy[..rlen], &mut rel_buf) else {
        return os_open();
    };
    let rel = &rel_buf[..rel_len];

    if cur_mode == MODE_VERIFY {
        let handle = os_open();
        let indexed = live_lookup_meta(rel);
        let opened = handle != INVALID_HANDLE_VALUE && handle != 0;
        // An existing directory or locked file may fail CreateFileW legitimately, so only a false negative
        // (catalog said absent, yet OS opened it) is a true catalog mismatch.
        let mismatch = indexed.is_none() && opened;
        super::record_live_patch_probe(indexed.is_some(), false, mismatch);
        return handle;
    }

    if cur_mode == MODE_ACTIVE && live_authoritative() {
        match live_lookup_meta(rel) {
            None => {
                super::record_live_patch_probe(false, true, false);
                set_err(ERROR_FILE_NOT_FOUND);
                return INVALID_HANDLE_VALUE;
            }
            Some(_) => {
                super::record_live_patch_probe(true, false, false);
                return os_open();
            }
        }
    }

    os_open()
}

/// Read a NUL-terminated UTF-16 string from raw memory into `wide`; returns `Some(len_incl_nul)` if it fits.
#[cfg(windows)]
fn read_wide_path(path: *const u16, wide: &mut [u16; MAX_WIDE_PATH]) -> Option<usize> {
    if path.is_null() {
        return None;
    }
    let base = Address::new(path as usize);
    let mut len = 0usize;
    while len + 1 < MAX_WIDE_PATH {
        let unit = base.offset(len * 2).read::<u16>()?;
        wide[len] = unit;
        if unit == 0 {
            return Some(len + 1);
        }
        len += 1;
    }
    None
}

/// Live IAT hook replacing `X4.exe`'s `KERNEL32.dll!GetFileAttributesW` import while `X4MP_LOAD_FAST` is active.
#[cfg(windows)]
extern "C" fn get_file_attributes_w_hook(path: *const u16) -> u32 {
    type GetFileAttrW = extern "C" fn(*const u16) -> u32;
    let call_orig = || -> u32 {
        let orig = ORIG_FN.load(Acquire) as usize;
        if let Some(f) = Address::new(orig).as_c_fn::<GetFileAttrW>() {
            f(path)
        } else {
            INVALID_FILE_ATTRIBUTES
        }
    };
    let mut wide = [0u16; MAX_WIDE_PATH];
    let Some(len) = read_wide_path(path, &mut wide) else {
        return call_orig();
    };
    dispatch_file_attributes(
        &wide[..len],
        |_| {
            let res = call_orig();
            (res != INVALID_FILE_ATTRIBUTES).then_some(res)
        },
        os::set_last_error,
    )
}

/// Live IAT hook replacing `X4.exe`'s `KERNEL32.dll!GetFileAttributesExW` import while `X4MP_LOAD_FAST` is active.
#[cfg(windows)]
extern "C" fn get_file_attributes_ex_w_hook(
    path: *const u16,
    info_level: u32,
    lp_file_information: *mut c_void,
) -> i32 {
    type GetFileAttrExW = extern "C" fn(*const u16, u32, *mut c_void) -> i32;
    let call_orig = || -> i32 {
        let orig = ORIG_EX_FN.load(Acquire) as usize;
        if let Some(f) = Address::new(orig).as_c_fn::<GetFileAttrExW>() {
            f(path, info_level, lp_file_information)
        } else {
            0
        }
    };
    if lp_file_information.is_null() {
        return call_orig();
    }
    let mut wide = [0u16; MAX_WIDE_PATH];
    let Some(len) = read_wide_path(path, &mut wide) else {
        return call_orig();
    };
    let out_addr = Address::new(lp_file_information as usize);
    dispatch_file_attributes_ex(
        &wide[..len],
        info_level,
        |bytes| out_addr.write_bytes(bytes),
        || {
            if call_orig() != 0 {
                out_addr.read::<u32>()
            } else {
                None
            }
        },
        os::set_last_error,
    )
}

/// Live IAT hook replacing `X4.exe`'s `KERNEL32.dll!CreateFileW` import for read-only `OPEN_EXISTING` misses.
#[cfg(windows)]
extern "C" fn create_file_w_hook(
    path: *const u16,
    desired_access: u32,
    share_mode: u32,
    security: *mut c_void,
    creation_disposition: u32,
    flags_and_attrs: u32,
    template: *mut c_void,
) -> *mut c_void {
    type CreateFileWFn =
        extern "C" fn(*const u16, u32, u32, *mut c_void, u32, u32, *mut c_void) -> *mut c_void;
    let call_orig = || -> usize {
        let orig = ORIG_CREATE_FN.load(Acquire) as usize;
        if let Some(f) = Address::new(orig).as_c_fn::<CreateFileWFn>() {
            f(path, desired_access, share_mode, security, creation_disposition, flags_and_attrs, template)
                as usize
        } else {
            INVALID_HANDLE_VALUE
        }
    };
    let mut wide = [0u16; MAX_WIDE_PATH];
    let Some(len) = read_wide_path(path, &mut wide) else {
        return core::ptr::without_provenance_mut(call_orig());
    };
    let handle = dispatch_create_file_read(
        &wide[..len],
        desired_access,
        creation_disposition,
        call_orig,
        os::set_last_error,
    );
    core::ptr::without_provenance_mut(handle)
}

/// Swap one verified `KERNEL32.dll!<func_name>` PE64 IAT slot to `hook_addr`, recording original and slot.
#[cfg(windows)]
fn arm_single_iat(
    image_base: Address,
    image_size: usize,
    func_name: &[u8],
    export_name: &core::ffi::CStr,
    hook_addr: u64,
    slot_cell: &AtomicUsize,
    orig_cell: &AtomicU64,
) -> bool {
    let Some(slot) = find_iat_slot(image_base, image_size, b"kernel32.dll", func_name) else {
        return false;
    };
    let Some(expected_fn) = os::export(&KERNEL32_W, export_name) else {
        return false;
    };
    let Some(current_fn) = slot.read::<u64>() else {
        return false;
    };
    let expected = expected_fn.value() as u64;
    if current_fn != expected && current_fn != hook_addr {
        return false;
    }
    orig_cell.store(expected, Release);
    slot_cell.store(slot.value(), Release);
    if current_fn != hook_addr && !patch::swap_code::<u64>(slot, expected, hook_addr) {
        slot_cell.store(0, Release);
        return false;
    }
    true
}

/// Restore one armed PE64 IAT slot back to its saved original `KERNEL32.dll` function pointer.
#[cfg(windows)]
fn restore_single_iat(hook_addr: u64, slot_cell: &AtomicUsize, orig_cell: &AtomicU64) -> bool {
    let slot_val = slot_cell.load(Acquire);
    let orig = orig_cell.load(Acquire);
    if slot_val == 0 || orig == 0 {
        slot_cell.store(0, Release);
        return true;
    }
    let slot = Address::new(slot_val);
    let current = slot.read::<u64>().unwrap_or(0);
    if current == orig || patch::swap_code::<u64>(slot, hook_addr, orig) {
        slot_cell.store(0, Release);
        return true;
    }
    false
}

/// Populate the `extensions/` index (if not already populated) and install the Win32 file-query IAT hooks.
/// Fails closed (returns false without modifying X4) if `X4MP_LOAD_FAST == 0` or no IAT slot can be verified.
#[cfg(windows)]
pub fn arm_patch_hook() -> bool {
    if super::mode() == MODE_OFF {
        return false;
    }
    if HOOK_ARMED.load(Acquire) {
        return true;
    }
    let base_ptr = image::base();
    if base_ptr.is_null() {
        return false;
    }
    let image_base = Address::new(base_ptr as usize);
    let image_size = image::IMAGE_SPAN as usize;

    if !INDEX_READY.load(Acquire) {
        let _ = populate_from_extensions_dir();
    }

    let mut mask = 0u32;
    if arm_single_iat(
        image_base,
        image_size,
        b"GetFileAttributesW",
        c"GetFileAttributesW",
        get_file_attributes_w_hook as *const () as usize as u64,
        &IAT_SLOT,
        &ORIG_FN,
    ) {
        mask |= HOOK_BIT_ATTR_W;
    }
    if arm_single_iat(
        image_base,
        image_size,
        b"GetFileAttributesExW",
        c"GetFileAttributesExW",
        get_file_attributes_ex_w_hook as *const () as usize as u64,
        &IAT_EX_SLOT,
        &ORIG_EX_FN,
    ) {
        mask |= HOOK_BIT_ATTR_EX_W;
    }
    if arm_single_iat(
        image_base,
        image_size,
        b"CreateFileW",
        c"CreateFileW",
        create_file_w_hook as *const () as usize as u64,
        &IAT_CREATE_SLOT,
        &ORIG_CREATE_FN,
    ) {
        mask |= HOOK_BIT_CREATE_W;
    }

    if mask == 0 {
        return false;
    }
    ARMED_HOOKS_MASK.store(mask, Release);
    HOOK_ARMED.store(true, Release);
    true
}

/// Validate ELF64 image header on non-Windows targets and fail closed until `.got.plt` `newfstatat` hook is wired.
#[cfg(not(windows))]
pub fn arm_patch_hook() -> bool {
    if super::mode() == MODE_OFF {
        return false;
    }
    let base_ptr = image::base();
    if base_ptr.is_null() {
        return false;
    }
    let image_base = Address::new(base_ptr as usize);
    let _elf_ok = has_elf64_x86_64_header_with(ELF_HEADER_MIN, |off| image_base.offset(off).read::<u8>());
    false
}

/// Restore all armed `X4.exe` IAT slots back to `KERNEL32.dll` at gate stop.
#[cfg(windows)]
pub fn restore_patch_hook() -> bool {
    if !HOOK_ARMED.load(Acquire) {
        return true;
    }
    let mut ok = true;
    ok &= restore_single_iat(get_file_attributes_w_hook as *const () as usize as u64, &IAT_SLOT, &ORIG_FN);
    ok &= restore_single_iat(
        get_file_attributes_ex_w_hook as *const () as usize as u64,
        &IAT_EX_SLOT,
        &ORIG_EX_FN,
    );
    ok &= restore_single_iat(
        create_file_w_hook as *const () as usize as u64,
        &IAT_CREATE_SLOT,
        &ORIG_CREATE_FN,
    );
    if ok {
        HOOK_ARMED.store(false, Release);
        ARMED_HOOKS_MASK.store(0, Release);
        clear_live_catalog();
    }
    ok
}

/// Clear live patch hook state at gate stop on non-Windows targets (no `.got.plt` slot modified yet).
#[cfg(not(windows))]
pub fn restore_patch_hook() -> bool {
    HOOK_ARMED.store(false, Release);
    ARMED_HOOKS_MASK.store(0, Release);
    IAT_SLOT.store(0, Release);
    IAT_EX_SLOT.store(0, Release);
    IAT_CREATE_SLOT.store(0, Release);
    true
}

/// Return current live `PatchIndex` hook status for diagnostics and status rows.
pub fn status() -> LivePatchStatus {
    LivePatchStatus {
        armed: HOOK_ARMED.load(Acquire),
        authoritative: live_authoritative(),
        entries: INDEXED_ENTRIES.load(Relaxed),
        iat_slot: IAT_SLOT.load(Relaxed),
        hooks_mask: ARMED_HOOKS_MASK.load(Relaxed),
    }
}
