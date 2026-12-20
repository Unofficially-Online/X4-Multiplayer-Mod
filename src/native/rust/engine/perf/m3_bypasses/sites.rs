//! Verified dual-pinned M3 battle/station bypass sites and fail-closed `CodePage` installer.
//! Hooks `U::Zone::ContainsPosition` (`0x83b710`), `U::FactionClass::HasLicence` (`0x9dd220`),
//! `U::TurretManager::UpdateWeaponMode` (`0x4ef380`), and `Scripts::Value::Less` (`0xcca610`) on both
//! X4 9.00 (`611726`) and hotfix `634655` (all `+0x120`) with zero overlap against any existing pin/hook.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, image, mem};

use super::dispatch;

/// x64 calling convention for `U::Zone::ContainsPosition(zone, pos_ptr) -> bool`.
pub(super) type ZoneContainsFn = extern "C" fn(usize, usize) -> u8;
/// x64 calling convention for `U::FactionClass::HasLicence(holder, licence_type, issuer) -> bool`.
pub(super) type HasLicenceFn = extern "C" fn(usize, u32, usize) -> u8;
/// x64 calling convention for `U::TurretManager::UpdateWeaponMode(manager, turret)`.
pub(super) type TurretUpdateFn = extern "C" fn(usize, usize);
/// x64 calling convention for `Scripts::Value::Less(lhs, rhs, case_flag) -> bool`.
pub(super) type ValueLessFn = extern "C" fn(usize, usize, u8) -> u8;

/// Near page holding each site's LTCG-safe wrapper stub and leaf trampoline (`4 * 256 = 1024 <= 4096` B).
type Page = CodePage<4096>;
/// Stolen prologue bytes buffer (`5..=7` bytes, strictly within one 16-byte CAS block).
type Head = [u8; 8];

/// Byte spacing between consecutive site slots on `Page` (holds 119-byte stub + trampoline).
pub(super) const STRIDE: u32 = 256;
/// Offset from a site's LTCG-safe wrapper stub to its stolen-bytes trampoline (`119 < 128`).
pub(super) const BACK: u32 = 128;
/// Byte length of the MSVC `/LTCG`-safe wrapper stub preserving `rcx, rdx, r8..r11` and `xmm0..xmm5`.
pub(super) const LTCG_STUB_LEN: usize = 119;
/// Byte offset of the 64-bit target pointer inside `build_ltcg_stub`.
#[cfg(test)]
pub(super) const LTCG_STUB_TARGET_OFF: usize = 55;

/// `push rcx; push rdx; push r8; push r9; push r10; push r11` (6 pushes = 48 B; `rsp` stays 8 mod 16).
const SAVE_GPRS: [u8; 10] = [0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53];
/// `sub rsp, 0x88` (32 B shadow + 96 B `xmm0..xmm5` + 8 B alignment -> `rsp` is 0 mod 16 at `call rax`).
const SUB_RSP_88: [u8; 7] = [0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00];
/// `movdqu [rsp+0x20..0x70], xmm0..xmm5` (preserves all 6 volatile XMM registers across Rust hook).
const XMM_SAVE: [u8; 36] = [
    0xf3, 0x0f, 0x7f, 0x44, 0x24, 0x20, 0xf3, 0x0f, 0x7f, 0x4c, 0x24, 0x30, 0xf3, 0x0f, 0x7f, 0x54, 0x24,
    0x40, 0xf3, 0x0f, 0x7f, 0x5c, 0x24, 0x50, 0xf3, 0x0f, 0x7f, 0x64, 0x24, 0x60, 0xf3, 0x0f, 0x7f, 0x6c,
    0x24, 0x70,
];
/// `mov rax, imm64` opcode prefix.
const MOV_RAX: [u8; 2] = [0x48, 0xb8];
/// `call rax` opcode.
const CALL_RAX: [u8; 2] = [0xff, 0xd0];
/// `movdqu xmm0..xmm5, [rsp+0x20..0x70]` (restores all 6 volatile XMM registers before return).
const XMM_RESTORE: [u8; 36] = [
    0xf3, 0x0f, 0x6f, 0x44, 0x24, 0x20, 0xf3, 0x0f, 0x6f, 0x4c, 0x24, 0x30, 0xf3, 0x0f, 0x6f, 0x54, 0x24,
    0x40, 0xf3, 0x0f, 0x6f, 0x5c, 0x24, 0x50, 0xf3, 0x0f, 0x6f, 0x64, 0x24, 0x60, 0xf3, 0x0f, 0x6f, 0x6c,
    0x24, 0x70,
];
/// `add rsp, 0x88` matching `SUB_RSP_88`.
const ADD_RSP_88: [u8; 7] = [0x48, 0x81, 0xc4, 0x88, 0x00, 0x00, 0x00];
/// `pop r11; pop r10; pop r9; pop r8; pop rdx; pop rcx` (reverse of `SAVE_GPRS`, leaving `rax` intact).
const RESTORE_GPRS: [u8; 10] = [0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59];
/// `ret` opcode returning directly to X4's caller with `rax` set by the Rust hook.
const RET: u8 = 0xc3;
/// Total verified M3 bypass hooks.
pub(super) const SITES: usize = 4;
/// Bitmask covering the two `X4MP_SEARCH_BYPASS` sites (`Zone::ContainsPosition`, `HasLicence`).
pub(super) const SEARCH_MASK: u32 = (1u32 << IDX_ZONE_CONTAINS) | (1u32 << IDX_HAS_LICENCE);
/// Bitmask covering the two `X4MP_SCRIPT_BYPASS` sites (`Turret::UpdateWeaponMode`, `Value::Less`).
pub(super) const SCRIPT_MASK: u32 = (1u32 << IDX_TURRET_UPDATE_MODE) | (1u32 << IDX_VALUE_LESS);
/// Bitmask with every M3 bypass site bit set (`0b1111`).
pub(super) const ALL_MASK: u32 = (1u32 << SITES) - 1;

/// Site index for `U::Zone::ContainsPosition` (`0x83b710` on `611726`, `0x83b830` on `634655`).
pub(super) const IDX_ZONE_CONTAINS: usize = 0;
/// Site index for `U::FactionClass::HasLicence` (`0x9dd220` on `611726`, `0x9dd340` on `634655`).
pub(super) const IDX_HAS_LICENCE: usize = 1;
/// Site index for `U::TurretManager::UpdateWeaponMode` (`0x4ef380` on `611726`, `0x4ef4a0` on `634655`).
pub(super) const IDX_TURRET_UPDATE_MODE: usize = 2;
/// Site index for `Scripts::Value::Less` (`0xcca610` on `611726`, `0xcca730` on `634655`).
pub(super) const IDX_VALUE_LESS: usize = 3;

/// Static descriptor for one dual-pinned X4 function-entry bypass site.
pub(super) struct Spec {
    /// Function entry 9.00 RVA (`611726`; maps by `+0x120` on `634655` via `build_table.h`).
    pub(super) rva: u32,
    /// Stolen prologue length in bytes (`5` or `7`; exact instruction boundary, zero RIP-relative ops).
    pub(super) len: usize,
    /// SHA-256 digest of the entry's first 16 bytes on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of the entry's first 16 bytes on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Short diagnostic name for tests and telemetry.
    #[allow(dead_code)]
    pub(super) name: &'static str,
}

/// Verified dual-pinned M3 bypass targets (all 16-byte aligned, identical prologues across both builds).
pub(super) const SPECS: [Spec; SITES] = [
    Spec {
        rva: 0x83b710,
        len: 7,
        digest_900: c"5b9b29870ce509c64837d92b8c6a7b272e5c945bf117612186959417f78d535b",
        digest_634: c"5b9b29870ce509c64837d92b8c6a7b272e5c945bf117612186959417f78d535b",
        name: "zone_contains_position",
    },
    Spec {
        rva: 0x9dd220,
        len: 5,
        digest_900: c"9ab71621b0a4d871eb424843a644f624d0f0a84ff8508b696fdb9857b070123d",
        digest_634: c"9ab71621b0a4d871eb424843a644f624d0f0a84ff8508b696fdb9857b070123d",
        name: "faction_has_licence",
    },
    Spec {
        rva: 0x4ef380,
        len: 7,
        digest_900: c"2e52715e4f144f15571e8fc949b80dbf473957e1bcdc7188e8089de01e91b08f",
        digest_634: c"2e52715e4f144f15571e8fc949b80dbf473957e1bcdc7188e8089de01e91b08f",
        name: "turret_update_weapon_mode",
    },
    Spec {
        rva: 0xcca610,
        len: 5,
        digest_900: c"810de74d4e8336d0b6d7b6a89ca861cd2548cca2c6ea45e3580450cb84d41c28",
        digest_634: c"810de74d4e8336d0b6d7b6a89ca861cd2548cca2c6ea45e3580450cb84d41c28",
        name: "script_value_less",
    },
];

/// Live address and saved/patched byte sequences for one prepared site.
#[derive(Clone, Copy)]
struct Site {
    /// Function entry 9.00 RVA passed to `patch::swap_block`.
    rva: u32,
    /// Mapped entry address on the running X4 build.
    at: Address,
    /// Stolen prologue length in bytes (`5` or `7`).
    len: usize,
    /// Original X4 entry bytes.
    original: Head,
    /// Relative jump to our near page, padded with `0xcc` up to `len`.
    jump: Head,
}

/// Prepared immutable near page and site metadata.
#[derive(Clone, Copy)]
struct Hooks {
    /// Executable near page holding all 4 wrapper jumps and trampolines.
    page: Page,
    /// Site descriptors in `SPECS` order.
    sites: [Site; SITES],
}

/// Prepared once; the near page is never rewritten once any call can enter it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// Bitmask of sites whose entry jump is currently installed in X4's image.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Cumulative refused installation attempts (unmapped RVA, digest mismatch, or CAS failure).
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Build the 119-byte MSVC `/LTCG`-safe wrapper stub preserving `rcx, rdx, r8..r11` and `xmm0..xmm5`.
pub(super) fn build_ltcg_stub(code: Code) -> [u8; LTCG_STUB_LEN] {
    let mut stub = [0u8; LTCG_STUB_LEN];
    let mut n = 0usize;
    let mut put = |bytes: &[u8]| {
        stub[n..n + bytes.len()].copy_from_slice(bytes);
        n += bytes.len();
    };
    put(&SAVE_GPRS);
    put(&SUB_RSP_88);
    put(&XMM_SAVE);
    put(&MOV_RAX);
    put(&(code.address().value() as u64).to_le_bytes());
    put(&CALL_RAX);
    put(&XMM_RESTORE);
    put(&ADD_RSP_88);
    put(&RESTORE_GPRS);
    stub[n] = RET;
    stub
}

/// Build site `i`'s 5-byte relative jump padded with `int3` up to `len`, if displacement fits `i32`.
fn build_jump(at: Address, page: Page, i: usize, len: usize, original: &Head) -> Option<Head> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut head = *original;
    head[..5].copy_from_slice(&patch::jump_bytes(rel));
    head[5..len].fill(0xcc);
    Some(head)
}

/// Verify entry bytes match either the verified `611726` (9.00) or `634655` 16-byte SHA-256 digest.
fn entry_digest_ok(bytes: &[u8; 16], spec: &Spec) -> bool {
    mem::hash_ok(bytes, spec.digest_900) || mem::hash_ok(bytes, spec.digest_634)
}

/// Verify every site is mapped and matches its dual digest, allocate the near page, and emit trampolines.
fn prepare() -> Option<Hooks> {
    if !image::mapped(POST_EVENT.rva) {
        return None;
    }
    let mut originals = [[0u8; 8]; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        if !image::mapped(spec.rva) || spec.rva & 15 != 0 || spec.len < 5 || spec.len > 8 {
            return None;
        }
        let entry = image::address(spec.rva);
        let bytes = entry.read::<[u8; 16]>()?;
        if entry.value() & 15 != 0 || !entry_digest_ok(&bytes, spec) {
            return None;
        }
        originals[i][..spec.len].copy_from_slice(bytes.get(..spec.len)?);
    }
    let address = |i: usize| image::address(SPECS[i].rva);
    let page = Page::near(&POST_EVENT, |page| {
        (0..SITES).all(|i| build_jump(address(i), page, i, SPECS[i].len, &originals[i]).is_some())
    })?;
    let mut sites = [Site { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] }; SITES];
    for i in 0..SITES {
        let at = address(i);
        let len = SPECS[i].len;
        sites[i] = Site {
            rva: SPECS[i].rva,
            at,
            len,
            original: originals[i],
            jump: build_jump(at, page, i, len, &originals[i])?,
        };
    }
    if !page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let offset = i as u32 * STRIDE;
            w.fill_int3(offset, STRIDE)
                && wrapper(i).is_some_and(|code| w.copy(offset, &build_ltcg_stub(code)))
                && w.trampoline(offset + BACK, &site.original[..site.len], site.at.offset(site.len))
        })
    }) {
        return None;
    }
    Some(Hooks { page, sites })
}

/// Atomically CAS one site between X4's original bytes and our near-page jump.
fn exchange(site: Site, bit: u32, install: bool) -> bool {
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    if !patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
    {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Restore every site present in `mask` in reverse order; returns `true` when all are back to X4's bytes.
fn remove_mask(hooks: Hooks, mask: u32) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| {
        let bit = 1u32 << i;
        if mask & bit == 0 { ok } else { exchange(*site, bit, false) && ok }
    })
}

/// Atomically install all sites in `want_mask` under `patch::freeze()`, rolling back newly patched sites on failure.
pub(super) fn install_mask(want_mask: u32) -> bool {
    let target = want_mask & ALL_MASK;
    if target == 0 {
        return true;
    }
    let before = INSTALLED.load(Acquire);
    if before & target == target {
        return true;
    }
    let hooks = match HOOKS.get() {
        Some(hooks) => hooks,
        None => {
            let Some(hooks) = prepare() else {
                REFUSED.fetch_add(1, Relaxed);
                return false;
            };
            HOOKS.set(Some(hooks));
            hooks
        }
    };
    let Some(frozen) = patch::freeze() else {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    };
    let added = target & !before;
    let ok = hooks
        .sites
        .iter()
        .enumerate()
        .all(|(i, site)| (added & (1u32 << i)) == 0 || exchange(*site, 1u32 << i, true))
        && hooks.sites.iter().enumerate().all(|(i, site)| {
            (target & (1u32 << i)) == 0
                || site.at.read::<[u8; 8]>().is_some_and(|b| b[..site.len] == site.jump[..site.len])
        });
    if !ok {
        let _ = remove_mask(hooks, added);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Restore all installed M3 bypass hooks at gate stop under `patch::freeze()`.
pub(super) fn remove() -> bool {
    let mask = INSTALLED.load(Acquire);
    if mask == 0 {
        return true;
    }
    let Some(hooks) = HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let ok = remove_mask(hooks, mask);
    frozen.thaw();
    ok
}

/// Resolve site `i`'s trampoline address on the immutable near page.
fn trampoline_addr(i: usize) -> Address {
    let hooks = HOOKS.get().expect("m3_bypasses page");
    hooks.page.address_at(i as u32 * STRIDE + BACK).expect("m3_bypasses trampoline")
}

/// Return X4's original `U::Zone::ContainsPosition` trampoline.
pub(super) fn original_zone_contains() -> ZoneContainsFn {
    trampoline_addr(IDX_ZONE_CONTAINS).as_c_fn::<ZoneContainsFn>().expect("m3_bypasses zone_contains")
}

/// Return X4's original `U::FactionClass::HasLicence` trampoline.
pub(super) fn original_has_licence() -> HasLicenceFn {
    trampoline_addr(IDX_HAS_LICENCE).as_c_fn::<HasLicenceFn>().expect("m3_bypasses has_licence")
}

/// Return X4's original `U::TurretManager::UpdateWeaponMode` trampoline.
pub(super) fn original_turret_update() -> TurretUpdateFn {
    trampoline_addr(IDX_TURRET_UPDATE_MODE).as_c_fn::<TurretUpdateFn>().expect("m3_bypasses turret_update")
}

/// Return X4's original `Scripts::Value::Less` trampoline.
pub(super) fn original_value_less() -> ValueLessFn {
    trampoline_addr(IDX_VALUE_LESS).as_c_fn::<ValueLessFn>().expect("m3_bypasses value_less")
}

/// Return the bitmask of currently installed M3 bypass sites.
pub(super) fn installed_mask() -> u32 {
    INSTALLED.load(Acquire)
}

/// Return `true` when every site bit in `want_mask` is currently installed.
pub(super) fn mask_installed(want_mask: u32) -> bool {
    let target = want_mask & ALL_MASK;
    INSTALLED.load(Acquire) & target == target
}

/// Return the cumulative count of refused hook installations.
pub(super) fn refused_count() -> u64 {
    REFUSED.load(Relaxed)
}

/// Return the typed wrapper entry `Code` pointer for site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    dispatch::wrapper(i)
}
