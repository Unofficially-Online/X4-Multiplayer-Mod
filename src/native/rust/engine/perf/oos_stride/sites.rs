//! Verified dual-pinned OOS wake-stagger, sector-stride, AI wake-budget, and 14-bucket spike-logger sites.
//! All 15 entries are 16-byte aligned with zero RIP-relative ops in stolen prologues on 611726 and 634655.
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

/// x64 signature for `WakeTreeInsert(tree, out_iter, wake_time_ptr, ctx_slot_ptr) -> out_iter`.
pub(super) type WakeInsertFn = extern "C" fn(usize, usize, usize, usize) -> usize;
/// x64 signature for `WakeTreeErase(tree, out_iter, node) -> out_iter` (`0xb4b810`).
pub(super) type WakeEraseFn = extern "C" fn(usize, usize, usize) -> usize;
/// x64 signature for single-pointer frame-tick functions (`Sector::Move`, `Cluster::Move`, `Eco1..3`, etc.).
pub(super) type UnaryPtrFn = extern "C" fn(usize);
/// x64 signature for zero-argument frame-tick passes (`ProcessDueEvents`, `BodyPass`).
pub(super) type NullaryFn = extern "C" fn();
/// x64 signature for `PeriodicEco4(mgr, flags, flag)`.
pub(super) type Eco4Fn = extern "C" fn(usize, u32, u8);
/// x64 signature for `PhysicsScene::Step(scene, dt_or_time)`.
pub(super) type PhysStepFn = extern "C" fn(usize, f64);

/// Executable near page holding 15 LTCG-safe wrapper stubs and trampolines (`15 * 256 = 3840 <= 4096` B).
type Page = CodePage<4096>;
/// Stolen prologue bytes buffer (`5..=8` bytes, strictly within one 16-byte CAS block).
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

/// Dual-verified `WakeTreeErase` 9.00 RVA (`0xb4b810`; `0xb4b930` on `634655`), called directly in AI budget Mode 2.
pub(super) const WAKE_ERASE_RVA: u32 = 0xb4b810;
/// Dual-verified 16-byte SHA-256 digest of `WakeTreeErase` (`0xb4b810` identical on `611726` and `634655`).
pub(super) const WAKE_ERASE_DIGEST: &CStr =
    c"9a6f96a45ac29cd5fcc6361e479ca1a5ebc2a4147dc155e3a3d5b7a4511d8427";

/// Total verified hook sites in this module (`2` OOS stride + `13` spike-slot & sub-phase timers).
pub(super) const SITES: usize = 15;
/// Site index for `WakeTreeInsert` (`0x10c85d0` on `611726`, `0x10c86f0` on `634655`).
pub(super) const IDX_WAKE_TREE_INSERT: usize = 0;
/// Site index for `U::Sector::Move` (`0x784230` on `611726`, `0x784350` on `634655`).
pub(super) const IDX_SECTOR_MOVE: usize = 1;
/// Site index for `EventSystem::ProcessDueEvents` (`0x99bb50` on `611726`, `0x99bc70` on `634655`).
pub(super) const IDX_DUE_EVENTS: usize = 2;
/// Site index for `U::Cluster::Move` (`0x3b8280` on `611726`, `0x3b83a0` on `634655`).
pub(super) const IDX_CLUSTER_MOVE: usize = 3;
/// Site index for `ReleaseList` (`0x1092e80` on `611726`, `0x1092fa0` on `634655`).
pub(super) const IDX_RELEASE_LIST: usize = 4;
/// Site index for `PeriodicEco1` (`0x7a3fe0` on `611726`, `0x7a4100` on `634655`).
pub(super) const IDX_ECO1: usize = 5;
/// Site index for `PeriodicEco2` (`0x7a4750` on `611726`, `0x7a4870` on `634655`).
pub(super) const IDX_ECO2: usize = 6;
/// Site index for `PeriodicEco3` (`0x7a4ed0` on `611726`, `0x7a4ff0` on `634655`).
pub(super) const IDX_ECO3: usize = 7;
/// Site index for `PeriodicEco4` (`0x7a56c0` on `611726`, `0x7a57e0` on `634655`).
pub(super) const IDX_ECO4: usize = 8;
/// Site index for `BodyPass` (`0x83e960` on `611726`, `0x83ea80` on `634655`).
pub(super) const IDX_BODY_PASS: usize = 9;
/// Site index for `PhysicsScene::Step` (`0xba600` on both `611726` and `634655`).
pub(super) const IDX_PHYS_STEP: usize = 10;
/// Site index for `ConversationManager::Move` (`0x1177d60` on `611726`, `0x1177e80` on `634655`).
pub(super) const IDX_CONV_MOVE: usize = 11;
/// Site index for post-`PlayerController`/`WaitAndSwap` pass (`0x9fd870` on `611726`, `0x9fd990` on `634655`).
pub(super) const IDX_POST_PC: usize = 12;
/// Site index for post-`BuildCache` pass (`0x8e7c90` on `611726`, `0x8e7db0` on `634655`).
pub(super) const IDX_POST_BC: usize = 13;
/// Site index for `UniverseFrameUpdate` tail pass (`0x717ed0` on `611726`, `0x717ff0` on `634655`).
pub(super) const IDX_END_UFU: usize = 14;

/// Bitmask covering the two `X4MP_OOS_STRIDE` / `X4MP_OOS_SHARD` sites (`WakeTreeInsert`, `Sector::Move`).
pub(super) const OOS_MASK: u32 = (1u32 << IDX_WAKE_TREE_INSERT) | (1u32 << IDX_SECTOR_MOVE);
/// Bitmask covering the two `X4MP_AI_BUDGET` sites (`WakeTreeInsert`, `ReleaseList`).
pub(super) const AI_BUDGET_MASK: u32 = (1u32 << IDX_WAKE_TREE_INSERT) | (1u32 << IDX_RELEASE_LIST);
/// The site of the walk over X4's list of octrees it has taken out (`given_back`).
pub(super) const GIVEN_BACK_MASK: u32 = 1u32 << IDX_RELEASE_LIST;
/// Bitmask with every site bit set (`0x7fff`).
pub(super) const ALL_MASK: u32 = (1u32 << SITES) - 1;
/// Bitmask covering the 13 `X4MP_SPIKE_LOG` timing sites (`0x7ffc`).
pub(super) const SPIKE_MASK: u32 = ALL_MASK & !OOS_MASK;

/// The site `sector_owner::by_sector` needs beside those: the step of a physics scene. (The Moves of sectors it counts where
/// `OOS_MASK` is in, as in every game since the far sectors have their own pace.)
pub(super) const COUNTED_MASK: u32 = 1u32 << IDX_PHYS_STEP;

/// Static descriptor for one dual-pinned X4 function-entry hook site.
pub(super) struct Spec {
    /// Function entry 9.00 RVA (`611726`; mapped onto `634655` via `build_table.h`).
    pub(super) rva: u32,
    /// Stolen prologue length in bytes (`5..=8`; exact instruction boundary, zero RIP-relative ops).
    pub(super) len: usize,
    /// SHA-256 digest of the entry's first 16 bytes on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of the entry's first 16 bytes on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Short diagnostic name for tests and telemetry.
    #[allow(dead_code)]
    pub(super) name: &'static str,
}

/// Verified dual-pinned OOS stride, AI budget, and spike-logger targets (all 16-byte aligned on both builds).
pub(super) const SPECS: [Spec; SITES] = [
    Spec {
        rva: 0x10c85d0,
        len: 5,
        digest_900: c"8f57b7777e0f84c538be31ca2a30f7de49e9175ce87062afc814946a64c9cbef",
        digest_634: c"8f57b7777e0f84c538be31ca2a30f7de49e9175ce87062afc814946a64c9cbef",
        name: "wake_tree_insert",
    },
    Spec {
        rva: 0x784230,
        len: 8,
        digest_900: c"e899c5a69ad361c8524b987fdf3359705a16420c35b2176457ae2d5e51b8e315",
        digest_634: c"e899c5a69ad361c8524b987fdf3359705a16420c35b2176457ae2d5e51b8e315",
        name: "sector_move",
    },
    Spec {
        rva: 0x99bb50,
        len: 5,
        digest_900: c"ed1c98bec13aea4bafaa823fa2a21b07ed9530c4998eaf7e6e609621c60b1cca",
        digest_634: c"ed1c98bec13aea4bafaa823fa2a21b07ed9530c4998eaf7e6e609621c60b1cca",
        name: "due_events",
    },
    Spec {
        rva: 0x3b8280,
        len: 6,
        digest_900: c"810ad52bcd404da488a3ca247ddc77c461640359fe5dc482e4f930a81694f18e",
        digest_634: c"810ad52bcd404da488a3ca247ddc77c461640359fe5dc482e4f930a81694f18e",
        name: "cluster_move",
    },
    Spec {
        rva: 0x1092e80,
        len: 5,
        digest_900: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
        digest_634: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
        name: "release_list",
    },
    Spec {
        rva: 0x7a3fe0,
        len: 5,
        digest_900: c"b8ace8ab159513533936bcfc61ccd6cb460c892d664678bc294df44db0a0adc1",
        digest_634: c"b8ace8ab159513533936bcfc61ccd6cb460c892d664678bc294df44db0a0adc1",
        name: "periodic_eco1",
    },
    Spec {
        rva: 0x7a4750,
        len: 6,
        digest_900: c"1f9418425d00e1cdb7d29d71578ceb1a617e13416e12595c2d53d6c6cf9d0153",
        digest_634: c"1f9418425d00e1cdb7d29d71578ceb1a617e13416e12595c2d53d6c6cf9d0153",
        name: "periodic_eco2",
    },
    Spec {
        rva: 0x7a4ed0,
        len: 5,
        digest_900: c"afb6cb55c040fd1d7a7adc267fd237f141db4104b52016b449035a8791e6a634",
        digest_634: c"afb6cb55c040fd1d7a7adc267fd237f141db4104b52016b449035a8791e6a634",
        name: "periodic_eco3",
    },
    Spec {
        rva: 0x7a56c0,
        len: 5,
        digest_900: c"c9c719f01dcf7c1ae4d767c85dc9b7938532d15de8a86e4a6ad0455b16325b98",
        digest_634: c"c9c719f01dcf7c1ae4d767c85dc9b7938532d15de8a86e4a6ad0455b16325b98",
        name: "periodic_eco4",
    },
    Spec {
        rva: 0x83e960,
        len: 5,
        digest_900: c"ed1c98bec13aea4bafaa823fa2a21b07ed9530c4998eaf7e6e609621c60b1cca",
        digest_634: c"ed1c98bec13aea4bafaa823fa2a21b07ed9530c4998eaf7e6e609621c60b1cca",
        name: "body_pass",
    },
    Spec {
        rva: 0xba600,
        len: 7,
        digest_900: c"7df71b3fcc24580cadb07ebfd6d609ccd6cc5a5e4c4e59693121c237a125c065",
        digest_634: c"7df71b3fcc24580cadb07ebfd6d609ccd6cc5a5e4c4e59693121c237a125c065",
        name: "physics_step",
    },
    Spec {
        rva: 0x1177d60,
        len: 5,
        digest_900: c"caef2d3956a8699716b9e44838fc2091d7ae242da353948fce0a575b0b1350a6",
        digest_634: c"caef2d3956a8699716b9e44838fc2091d7ae242da353948fce0a575b0b1350a6",
        name: "conversation_move",
    },
    Spec {
        rva: 0x9fd870,
        len: 7,
        digest_900: c"bc9cdecd0d8ed319d5bfdba166651dfe997c0ec8221a6f6374e4c330039f7576",
        digest_634: c"bc9cdecd0d8ed319d5bfdba166651dfe997c0ec8221a6f6374e4c330039f7576",
        name: "post_pc_pass",
    },
    Spec {
        rva: 0x8e7c90,
        len: 5,
        digest_900: c"4f6438967e29de8cbd4d554658d94179336132a3dafc19694b0a7c112c59db0e",
        digest_634: c"4f6438967e29de8cbd4d554658d94179336132a3dafc19694b0a7c112c59db0e",
        name: "post_build_cache",
    },
    Spec {
        rva: 0x717ed0,
        len: 7,
        digest_900: c"2e52715e4f144f15571e8fc949b80dbf473957e1bcdc7188e8089de01e91b08f",
        digest_634: c"2e52715e4f144f15571e8fc949b80dbf473957e1bcdc7188e8089de01e91b08f",
        name: "end_universe_update",
    },
];

/// Live address and saved/patched byte sequences for one prepared site.
#[derive(Clone, Copy)]
struct Site {
    /// Function entry 9.00 RVA passed to `patch::swap_block`.
    rva: u32,
    /// Mapped entry address on the running X4 build.
    at: Address,
    /// Stolen prologue length in bytes (`5..=8`).
    len: usize,
    /// Original X4 entry bytes.
    original: Head,
    /// Relative jump to our near page, padded with `0xcc` up to `len`.
    jump: Head,
}

/// Prepared immutable near page, site metadata, and verified `WakeTreeErase` pointer.
#[derive(Clone, Copy)]
struct Hooks {
    /// Executable near page holding all 15 wrapper stubs and trampolines.
    page: Page,
    /// Site descriptors in `SPECS` order.
    sites: [Site; SITES],
    /// Verified direct `WakeTreeErase` (`0xb4b810`) pointer, `None` if unmapped or digest mismatch.
    wake_erase: Option<WakeEraseFn>,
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

/// Verify `WakeTreeErase` (`0xb4b810`) on the running X4 image and return its typed function pointer.
fn resolve_wake_erase() -> Option<WakeEraseFn> {
    if !image::mapped(WAKE_ERASE_RVA) || WAKE_ERASE_RVA & 15 != 0 {
        return None;
    }
    let entry = image::address(WAKE_ERASE_RVA);
    let bytes = entry.read::<[u8; 16]>()?;
    if entry.value() & 15 != 0 || !mem::hash_ok(&bytes, WAKE_ERASE_DIGEST) {
        return None;
    }
    entry.as_c_fn::<WakeEraseFn>()
}

/// Verify every site is mapped and matches its dual digest, allocate the near page, and emit trampolines.
fn prepare() -> Option<Hooks> {
    if !image::mapped(POST_EVENT.rva) {
        return None;
    }
    let mut originals = [[0u8; 8]; SITES];
    for (orig, spec) in originals.iter_mut().zip(SPECS.iter()) {
        if !image::mapped(spec.rva) || spec.rva & 15 != 0 || spec.len < 5 || spec.len > 8 {
            return None;
        }
        let entry = image::address(spec.rva);
        let bytes = entry.read::<[u8; 16]>()?;
        if entry.value() & 15 != 0 || !entry_digest_ok(&bytes, spec) {
            return None;
        }
        orig[..spec.len].copy_from_slice(bytes.get(..spec.len)?);
    }
    let address = |i: usize| image::address(SPECS[i].rva);
    let page = Page::near(&POST_EVENT, |page| {
        (0..SITES).all(|i| build_jump(address(i), page, i, SPECS[i].len, &originals[i]).is_some())
    })?;
    let mut sites = [Site { rva: 0, at: Address::NULL, len: 0, original: [0; 8], jump: [0; 8] }; SITES];
    for (i, (site, spec)) in sites.iter_mut().zip(SPECS.iter()).enumerate() {
        let at = address(i);
        *site = Site {
            rva: spec.rva,
            at,
            len: spec.len,
            original: originals[i],
            jump: build_jump(at, page, i, spec.len, &originals[i])?,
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
    let wake_erase = resolve_wake_erase();
    Some(Hooks { page, sites, wake_erase })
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

/// The checked sites and their page, made once: at the session's arm, before the load (`prepared`). None in a unit test.
fn hooks() -> Option<Hooks> {
    if HOOKS.get().is_none() && !cfg!(test) {
        HOOKS.set(prepare());
    }
    HOOKS.get()
}

/// X4's code at the sites is as we know it and the page is there, so that the first step can put the hooks in.
pub(super) fn prepared() -> bool {
    hooks().is_some()
}

/// Atomically install all sites in `want_mask` under `patch::freeze()`, rolling back on any failure.
pub(super) fn install_mask(want_mask: u32) -> bool {
    let target = want_mask & ALL_MASK;
    if target == 0 {
        return true;
    }
    let before = INSTALLED.load(Acquire);
    if before & target == target {
        return true;
    }
    let Some(hooks) = hooks() else {
        REFUSED.fetch_add(1, Relaxed);
        return false;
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

/// Restore all installed OOS stride, AI budget, and spike-logger hooks at gate stop under `patch::freeze()`.
pub(super) fn remove() -> bool {
    REFUSED.store(0, Relaxed);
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
    let hooks = HOOKS.get().expect("oos_stride page");
    hooks.page.address_at(i as u32 * STRIDE + BACK).expect("oos_stride trampoline")
}

/// Return X4's original `WakeTreeInsert` trampoline.
pub(super) fn original_wake_insert() -> WakeInsertFn {
    trampoline_addr(IDX_WAKE_TREE_INSERT).as_c_fn::<WakeInsertFn>().expect("oos_stride wake_insert")
}

/// Return X4's verified `WakeTreeErase` (`0xb4b810`) entry pointer, if verified at `prepare()`.
pub(super) fn wake_tree_erase() -> Option<WakeEraseFn> {
    HOOKS.get().and_then(|h| h.wake_erase)
}

/// Return X4's original unary-pointer trampoline for site `i`.
pub(super) fn original_unary(i: usize) -> UnaryPtrFn {
    trampoline_addr(i).as_c_fn::<UnaryPtrFn>().expect("oos_stride unary")
}

/// Return X4's original nullary trampoline for site `i`.
pub(super) fn original_nullary(i: usize) -> NullaryFn {
    trampoline_addr(i).as_c_fn::<NullaryFn>().expect("oos_stride nullary")
}

/// Return X4's original `PeriodicEco4` trampoline.
pub(super) fn original_eco4() -> Eco4Fn {
    trampoline_addr(IDX_ECO4).as_c_fn::<Eco4Fn>().expect("oos_stride eco4")
}

/// Return X4's original `PhysicsScene::Step` trampoline.
pub(super) fn original_phys_step() -> PhysStepFn {
    trampoline_addr(IDX_PHYS_STEP).as_c_fn::<PhysStepFn>().expect("oos_stride phys_step")
}

/// Return the bitmask of currently installed sites.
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
