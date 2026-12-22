//! Verified dual-pinned `SimStore[2]` bypass sites and fail-closed `CodePage` installer.
//! Hooks `U::Weapon::Move` (`0x8132d0`), `U::Bullet::UpdateFlight` (`0xd4f240`), and
//! `U::Positional::Move` (`0x748120`) on X4 9.00 (`611726`) and hotfix `634655` (all `+0x120`).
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

/// x64 calling convention shared by `Weapon::Move`, `Bullet::UpdateFlight`, and `Positional::Move`.
pub(super) type MoveFn = extern "C" fn(usize);
/// Near page holding each site's wrapper jump and leaf trampoline (`3 * 64 = 192 <= 4096` bytes).
type Page = CodePage<4096>;
/// Stolen prologue bytes buffer (7 bytes, strictly within one 16-byte CAS block).
type Head = [u8; 8];

/// Byte spacing between consecutive site slots on `Page`.
const STRIDE: u32 = 64;
/// Offset from a site's wrapper jump to its stolen-bytes trampoline.
const BACK: u32 = 16;
/// Total verified `SimStore[2]` bypass hooks.
pub(super) const SITES: usize = 3;
/// Bitmask with every bypass site bit set (`0b111`).
#[allow(dead_code)]
pub(super) const ALL_MASK: u32 = (1u32 << SITES) - 1;
/// Bitmask of live hooked sites (`Bullet::UpdateFlight` + `Positional::Move`).
/// `Weapon::Move` (`0x8132d0`) had 0 / 14.4M live skips and stays unhooked to avoid wasted detours.
pub(super) const ACTIVE_MASK: u32 = (1u32 << IDX_BULLET_UPDATE_FLIGHT) | (1u32 << IDX_POSITIONAL_MOVE);

/// Site index for `U::Weapon::Move` (`0x8132d0` on `611726`, `0x8133f0` on `634655`).
pub(super) const IDX_WEAPON_MOVE: usize = 0;
/// Site index for `U::Bullet::UpdateFlight` (`0xd4f240` on `611726`, `0xd4f360` on `634655`).
pub(super) const IDX_BULLET_UPDATE_FLIGHT: usize = 1;
/// Site index for `U::Positional::Move` (`0x748120` on `611726`, `0x748240` on `634655`).
pub(super) const IDX_POSITIONAL_MOVE: usize = 2;

/// Static descriptor for one dual-pinned X4 function-entry bypass site.
pub(super) struct Spec {
    /// Function entry 9.00 RVA (`611726`; maps by `+0x120` on `634655` via `build_table.h`).
    pub(super) rva: u32,
    /// Stolen prologue length in bytes (`7`; exact instruction boundary, zero RIP-relative ops).
    pub(super) len: usize,
    /// SHA-256 digest of the entry's first 16 bytes on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of the entry's first 16 bytes on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Short diagnostic name for tests and telemetry.
    #[allow(dead_code)]
    pub(super) name: &'static str,
}

/// Verified dual-pinned M2 bypass targets (prologues identical across `611726` and `634655`).
pub(super) const SPECS: [Spec; SITES] = [
    Spec {
        // `mov rax, rsp; mov [rax+8], rcx` (7 bytes: 48 8b c4 48 89 48 08)
        rva: 0x8132d0,
        len: 7,
        digest_900: c"1cf08f4dadefbd2e98e9c1e961041f511a40b69bc3870a6efb08b8233c6d2558",
        digest_634: c"1cf08f4dadefbd2e98e9c1e961041f511a40b69bc3870a6efb08b8233c6d2558",
        name: "weapon_move",
    },
    Spec {
        // `mov rax, rsp; push rbp; push rbx; push rsi; push rdi` (7 bytes: 48 8b c4 55 53 56 57)
        rva: 0xd4f240,
        len: 7,
        digest_900: c"fde6f3cb4e048dc491cd59585d5e025498f3857f9ed37c430758455d85f80879",
        digest_634: c"fde6f3cb4e048dc491cd59585d5e025498f3857f9ed37c430758455d85f80879",
        name: "bullet_update_flight",
    },
    Spec {
        // `mov rax, rsp; mov [rax+8], rcx` (7 bytes: 48 8b c4 48 89 48 08)
        rva: 0x748120,
        len: 7,
        digest_900: c"d274148e15e6292f1fff0c943c1b3ddd904dbe8eda6ac831d5ff2a8306e0814f",
        digest_634: c"d274148e15e6292f1fff0c943c1b3ddd904dbe8eda6ac831d5ff2a8306e0814f",
        name: "positional_move",
    },
];

/// Live address and saved/patched byte sequences for one prepared site.
#[derive(Clone, Copy)]
struct Site {
    /// Function entry 9.00 RVA passed to `patch::swap_block`.
    rva: u32,
    /// Mapped entry address on the running X4 build.
    at: Address,
    /// Stolen prologue length in bytes (`7`).
    len: usize,
    /// Original X4 entry bytes.
    original: Head,
    /// Relative jump to our near page, padded with `0xcc` up to `len`.
    jump: Head,
}

/// Prepared immutable near page and site metadata.
#[derive(Clone, Copy)]
struct Hooks {
    /// Executable near page holding all 3 wrapper jumps and trampolines.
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
            wrapper(i).is_some_and(|code| w.jump(offset, code))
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

/// Restore every installed site in reverse order; returns `true` when all sites are back to X4's bytes.
fn remove_all(hooks: Hooks) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| exchange(*site, 1 << i, false) && ok)
}

/// Atomically install all active sites (`ACTIVE_MASK`) under `patch::freeze()`, rolling back on any failure.
pub(super) fn install() -> bool {
    if INSTALLED.load(Acquire) == ACTIVE_MASK {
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
    let ok = hooks
        .sites
        .iter()
        .enumerate()
        .filter(|(i, _)| (ACTIVE_MASK & (1u32 << i)) != 0)
        .all(|(i, site)| exchange(*site, 1 << i, true))
        && hooks
            .sites
            .iter()
            .enumerate()
            .filter(|(i, _)| (ACTIVE_MASK & (1u32 << i)) != 0)
            .all(|(_, site)| site.at.read::<[u8; 8]>().is_some_and(|b| b[..site.len] == site.jump[..site.len]));
    if !ok {
        remove_all(hooks);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Restore all installed bypass hooks at gate stop under `patch::freeze()`.
pub(super) fn remove() -> bool {
    if INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(hooks) = HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let ok = remove_all(hooks);
    frozen.thaw();
    ok
}

/// Return X4's original `MoveFn` routine through site `i`'s trampoline.
pub(super) fn original(i: usize) -> MoveFn {
    let hooks = HOOKS.get().expect("m2_bypasses page");
    hooks
        .page
        .address_at(i as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<MoveFn>())
        .expect("m2_bypasses trampoline")
}

/// Return the mapped live entry address of `U::Positional::Move` (`0` before `prepare()`).
#[inline]
pub(super) fn positional_entry_addr() -> u64 {
    HOOKS.get().map_or(0, |h| h.sites[IDX_POSITIONAL_MOVE].at.value() as u64)
}

/// Return the bitmask of currently installed bypass sites (`ALL_MASK` when fully armed).
pub(super) fn installed_mask() -> u32 {
    INSTALLED.load(Acquire)
}

/// Return `true` only when all active bypass sites (`ACTIVE_MASK`) are currently installed.
pub(super) fn all_installed() -> bool {
    INSTALLED.load(Acquire) == ACTIVE_MASK
}

/// Return the cumulative count of refused hook installations.
pub(super) fn refused_count() -> u64 {
    REFUSED.load(Relaxed)
}

/// Return the typed wrapper entry `Code` pointer for site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    dispatch::wrapper(i)
}
