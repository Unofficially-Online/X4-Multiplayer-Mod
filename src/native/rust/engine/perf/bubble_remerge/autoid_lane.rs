//! Part 1 — Dual-pinned live `AutoIDMap` transient-lane isolation for split-attention bubbles.
//! Hooks `U::Destructible::CreateBody` (`0x51b730`), `U::MassTraffic::MakeRealShip` (`0x8bfb40`),
//! `U::Bullet::OnHit` (`0xd50500`), and `U::Weapon::StartShooting` (`0x819480`) on X4 9.00 (`611726`)
//! and hotfix `634655` (all `+0x120`) with zero overlap against `runtime_ids` or any existing pin/hook.

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst},
};

use x4::data::event_source::function::POST_EVENT;
use x4::data::id_registry;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, image, mem, os};

use crate::determinism::creation::runtime_ids::{map_read, routes_resolve, state as rid_state};

/// x64 ABI for `U::Destructible::CreateBody` (`0x51b730`): 4 register + 4 stack byte flags.
pub(super) type CreateBodyFn = extern "C" fn(usize, usize, usize, usize, u8, u8, u8, u8) -> usize;
/// x64 ABI for `U::MassTraffic::MakeRealShip` (`0x8bfb40`): 3 register arguments.
pub(super) type MakeRealShipFn = extern "C" fn(usize, usize, usize) -> usize;
/// x64 ABI for `U::Bullet::OnHit` (`0xd50500`): 4 register arguments + 5th `f64` hit time.
pub(super) type BulletOnHitFn = extern "C" fn(usize, usize, usize, usize, f64) -> usize;
/// x64 ABI for `U::Weapon::StartShooting` (`0x819480`): 1 register argument (`weapon`).
pub(super) type StartShootingFn = extern "C" fn(usize) -> usize;

/// Near page holding all 4 wrapper jumps and stolen-prologue trampolines (`4 * 64 = 256 <= 4096` B).
type Page = CodePage<4096>;
/// Stolen prologue bytes buffer (`5..=7` bytes, strictly within one 16-byte CAS block).
type Head = [u8; 8];

/// Byte spacing between consecutive site slots on `Page`.
const STRIDE: u32 = 64;
/// Offset from a site's wrapper jump to its stolen-bytes trampoline.
const BACK: u32 = 16;
/// Total verified dual-pinned transient-lane isolation hooks.
pub(super) const SITES: usize = 4;
/// Bitmask with every transient-lane hook bit set (`0b1111`).
pub(super) const ALL_MASK: u32 = (1u32 << SITES) - 1;

/// Site index 0: `U::Destructible::CreateBody` (`0x51b730` on `611726`, `0x51b850` on `634655`).
pub(super) const IDX_CREATE_BODY: usize = 0;
/// Site index 1: `U::MassTraffic::MakeRealShip` (`0x8bfb40` on `611726`, `0x8bfc60` on `634655`).
pub(super) const IDX_MAKE_REAL_SHIP: usize = 1;
/// Site index 2: `U::Bullet::OnHit` (`0xd50500` on `611726`, `0xd50620` on `634655`).
pub(super) const IDX_BULLET_ON_HIT: usize = 2;
/// Site index 3: `U::Weapon::StartShooting` (`0x819480` on `611726`, `0x8195a0` on `634655`).
pub(super) const IDX_START_SHOOTING: usize = 3;

/// Strict LuaJIT IEEE-754 `double` exact integer ceiling (`2^53`).
pub(super) const LUA_EXACT_ID_LIMIT: u64 = 1u64 << 53;
/// Ceiling of vanilla X4 `AutoIDMap` IDs (`16`-bit gen `<< 25 | 25`-bit slot `< 2^41`).
pub(super) const VANILLA_ID_LIMIT: u64 = 1u64 << 41;
/// Layer 1 ephemeral namespace tag matching `perf_engine::resilient_ids::LANE_TAG_EPHEMERAL`.
pub(super) const LANE_TAG_EPHEMERAL: u64 = 1;
/// Bit shift of the 3-bit resilient ID namespace tag (`bits 52..=50`).
const TAG_SHIFT: u32 = 50;
/// Bit shift of the 8-bit sector bucket (`bits 49..=42`).
const SECTOR_SHIFT: u32 = 42;
/// Bit shift of the 4-bit transient category nibble (`bits 35..=32`).
const CATEGORY_SHIFT: u32 = 32;
/// Number of distinct transient high-attention allocation classes tracked per bubble.
pub(super) const EPHEMERAL_KINDS: usize = 5;

/// Transient high-attention allocation category routed away from the shared lockstep `AutoIDMap` head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum EphemeralKind {
    /// Jolt physics body record created for high-attention destructibles (`CreateBody`).
    PhysicsBody = 0,
    /// Civilian mass-traffic vehicle promoted to a real ship in high attention (`MakeRealShip`).
    MassTrafficShip = 1,
    /// Impact effect, debris, or projectile hit artifact (`Bullet::OnHit`).
    BulletImpact = 2,
    /// Weapon shoot-controller / muzzle transient state (`Weapon::StartShooting`).
    WeaponShoot = 3,
    /// Async solo-bubble `RegionManager` cell tempzone / asteroid allocation (`REGION_PASS`).
    RegionTempZone = 4,
}

/// Static descriptor for one dual-pinned X4 transient-lane hook site.
pub(super) struct Spec {
    /// Function entry 9.00 RVA (`611726`; maps by `+0x120` on `634655` via `build_table.h`).
    pub(super) rva: u32,
    /// Stolen prologue length in bytes (`5` or `7`; exact instruction boundary, zero RIP-relative ops).
    pub(super) len: usize,
    /// SHA-256 digest of the entry's first 16 bytes on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of the entry's first 16 bytes on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Short diagnostic name for tests and status reporting.
    #[allow(dead_code)]
    pub(super) name: &'static str,
}

/// Verified dual-pinned transient allocation sites (16-byte aligned, identical prologues on both builds).
pub(super) const SPECS: [Spec; SITES] = [
    Spec {
        // `mov rax, rsp; mov [rax+0x18], rbx` (7 bytes: 48 8b c4 48 89 58 18)
        rva: 0x51b730,
        len: 7,
        digest_900: c"371b75e776db097a41e13b436925885ce6817b4e390d7c411e14261493dc9e86",
        digest_634: c"371b75e776db097a41e13b436925885ce6817b4e390d7c411e14261493dc9e86",
        name: "destructible_create_body",
    },
    Spec {
        // `mov rax, rsp; mov [rax+0x10], rdx` (7 bytes: 48 8b c4 48 89 50 10)
        rva: 0x8bfb40,
        len: 7,
        digest_900: c"564e3fa9087856f9cdf18933ec44a4fc5fe005217aef774d5efd95e5abc6fbc9",
        digest_634: c"564e3fa9087856f9cdf18933ec44a4fc5fe005217aef774d5efd95e5abc6fbc9",
        name: "mass_traffic_make_real_ship",
    },
    Spec {
        // `mov [rsp+0x18], rbx` (5 bytes: 48 89 5c 24 18)
        rva: 0xd50500,
        len: 5,
        digest_900: c"233899c00964bfc69f1de9ec5460b4aee89a5d2dabf2e5edbf13e4f260a01b40",
        digest_634: c"233899c00964bfc69f1de9ec5460b4aee89a5d2dabf2e5edbf13e4f260a01b40",
        name: "bullet_on_hit",
    },
    Spec {
        // `mov [rsp+0x10], rbx` (5 bytes: 48 89 5c 24 10)
        rva: 0x819480,
        len: 5,
        digest_900: c"011ec1255b72a7c9440b3c01c84e32f75eea1d19b5d8e0cf94518b991d1168fe",
        digest_634: c"011ec1255b72a7c9440b3c01c84e32f75eea1d19b5d8e0cf94518b991d1168fe",
        name: "weapon_start_shooting",
    },
];

/// Live address and saved/patched byte sequences for one prepared transient-lane site.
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

/// Zero-allocation 53-bit LuaJIT-exact ephemeral sub-lane counter table (matching `resilient_ids`).
pub(super) struct EphemeralLaneTracker {
    /// Monotonic 1-based sequence counters indexed by `EphemeralKind as usize`.
    seq: [AtomicU32; EPHEMERAL_KINDS],
    /// Currently tracked local bubble sector bucket (`0..=255`).
    sector_bucket: AtomicU32,
}

impl EphemeralLaneTracker {
    /// Const-initialize zeroed ephemeral lane counters in `.bss`.
    pub(super) const fn new() -> Self {
        Self { seq: [const { AtomicU32::new(1) }; EPHEMERAL_KINDS], sector_bucket: AtomicU32::new(0) }
    }

    /// Reset all per-category sequence counters back to `1`.
    pub(super) fn reset(&self) {
        for slot in &self.seq {
            slot.store(1, Relaxed);
        }
        self.sector_bucket.store(0, Relaxed);
    }

    /// Update the active local sector bucket (`0..=255`) stamped into ephemeral IDs.
    pub(super) fn set_sector_bucket(&self, sector_bucket: u8) {
        self.sector_bucket.store(u32::from(sector_bucket), Relaxed);
    }

    /// Allocate the next LuaJIT-exact 53-bit ephemeral ID (`< 2^53`, disjoint from vanilla `< 2^41`).
    pub(super) fn alloc(&self, kind: EphemeralKind) -> Option<u64> {
        let slot = &self.seq[kind as usize];
        let cur = slot.load(Relaxed);
        if cur == 0 || cur == u32::MAX {
            return None;
        }
        let seq = slot.fetch_add(1, Relaxed);
        if seq == 0 || seq == u32::MAX {
            return None;
        }
        let sector = u64::from(self.sector_bucket.load(Relaxed) & 0xff);
        let cat = u64::from(kind as u8);
        let rid = (LANE_TAG_EPHEMERAL << TAG_SHIFT)
            | (sector << SECTOR_SHIFT)
            | (cat << CATEGORY_SHIFT)
            | u64::from(seq);
        (VANILLA_ID_LIMIT..LUA_EXACT_ID_LIMIT).contains(&rid).then_some(rid)
    }
}

/// Prepared once; the near page is never rewritten once any call can enter it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// Bitmask of transient-lane sites currently patched in X4's image.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Cumulative refused installation attempts (unmapped RVA, digest mismatch, or CAS failure).
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// `true` while peers occupy disjoint split-attention bubbles and transient routing should engage.
static SPLIT_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Thread ID currently holding the outermost transient-lane isolation scope (`0` when none).
static SCOPE_OWNER_TID: AtomicU32 = AtomicU32::new(0);
/// Nesting depth of active transient calls on `SCOPE_OWNER_TID`.
static SCOPE_DEPTH: AtomicU32 = AtomicU32::new(0);
/// Cumulative transient allocations routed off the shared lockstep `AutoIDMap` head (`brm_lane_routed`).
static LANE_ROUTED: AtomicU64 = AtomicU64::new(0);
/// Calls that came while another thread held the lane (`brm_lane_missed`); must stay 0.
static LANE_MISSED: AtomicU64 = AtomicU64::new(0);
/// Cumulative shared-head shifts observed in Mode 1 (`observe`) without altering `AutoIDMap`.
static OBSERVED_SHIFTS: AtomicU64 = AtomicU64::new(0);
/// `RegionManager` thread ID currently routed to the local ephemeral `AutoIDMap` lane (`0` when idle).
static REGION_ASYNC_TID: AtomicU32 = AtomicU32::new(0);
/// Cumulative solo-async `REGION_PASS` launches protected on the local ephemeral `AutoIDMap` lane.
static REGION_ASYNC_ROUTED: AtomicU64 = AtomicU64::new(0);
/// Per-site total intercepted call counters.
static SITE_CALLS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Process-wide ephemeral sub-lane tracker issuing `< 2^53` shadow/partitioned IDs.
static EPHEMERAL_LANES: EphemeralLaneTracker = EphemeralLaneTracker::new();

/// Route `RegionManager` thread `AssignNewID` calls to the local ephemeral lane while solo-async `REGION_PASS` runs.
/// Fails closed (`false`) if `region_tid == 0`, `runtime_ids` local routing is off, or another thread holds `scope_thread`.
pub(crate) fn begin_region_async(region_tid: u32) -> bool {
    if region_tid == 0 || rid_state::STATE.local_on.load(SeqCst) == 0 {
        return false;
    }
    if REGION_ASYNC_TID.load(Acquire) == region_tid
        && rid_state::STATE.scope_thread.load(SeqCst) == region_tid
    {
        return true;
    }
    if SCOPE_OWNER_TID.load(Acquire) != 0 {
        return false;
    }
    if rid_state::STATE.scope_thread.compare_exchange(0, region_tid, SeqCst, SeqCst).is_err() {
        return false;
    }
    REGION_ASYNC_TID.store(region_tid, Release);
    let _ = EPHEMERAL_LANES.alloc(EphemeralKind::RegionTempZone);
    REGION_ASYNC_ROUTED.fetch_add(1, Relaxed);
    LANE_ROUTED.fetch_add(1, Relaxed);
    true
}

/// Disarm solo-async `RegionManager` `AssignNewID` routing after the region pass has been confirmed idle.
/// Only clears `runtime_ids::STATE.scope_thread` when it still matches our recorded `RegionManager` thread ID.
pub(crate) fn end_region_async() {
    let tid = REGION_ASYNC_TID.swap(0, AcqRel);
    if tid != 0 {
        let _ = rid_state::STATE.scope_thread.compare_exchange(tid, 0, SeqCst, SeqCst);
    }
}

/// Return the `RegionManager` thread ID currently armed for local ephemeral `AutoIDMap` routing (`0` when disarmed).
pub(crate) fn region_async_tid() -> u32 {
    REGION_ASYNC_TID.load(Acquire)
}

/// Return cumulative solo-async `REGION_PASS` activations routed to the local ephemeral `AutoIDMap` lane.
#[allow(dead_code)]
pub(crate) fn region_async_routed() -> u64 {
    REGION_ASYNC_ROUTED.load(Relaxed)
}

/// Set whether the session is currently split across disjoint high-attention bubbles.
pub(super) fn set_split_active(active: bool) {
    SPLIT_ACTIVE.store(active, Release);
}

/// Return `true` when peers occupy disjoint bubbles and transient-lane routing is armed.
pub(super) fn split_active() -> bool {
    SPLIT_ACTIVE.load(Acquire)
}

/// Update the local sector bucket stamped into ephemeral lane IDs.
pub(super) fn set_sector_bucket(sector_bucket: u8) {
    EPHEMERAL_LANES.set_sector_bucket(sector_bucket);
}

/// Allocate one 53-bit LuaJIT-exact ephemeral ID from the static lane tracker.
#[allow(dead_code)]
pub(super) fn alloc_ephemeral_rid(kind: EphemeralKind) -> Option<u64> {
    EPHEMERAL_LANES.alloc(kind)
}

/// Read X4's shared `AutoIDMap` free-list `HEAD` safely (`0` when map is not yet constructed).
fn read_shared_head() -> u32 {
    let map = map_read::map();
    if map.is_null() {
        return 0;
    }
    map_read::field(map, id_registry::proposed::HEAD)
}

/// Thread `tid` asks for the lane: whether it took it, and whether it is in it (also from an outer call). When another
/// thread has it, this call's IDs come from X4's shared list, on this PC only: counted, never silent.
fn take_lane(tid: u32) -> (bool, bool) {
    let owner = SCOPE_OWNER_TID.load(Acquire);
    let holder = rid_state::STATE.scope_thread.load(SeqCst);
    if owner == tid {
        SCOPE_DEPTH.fetch_add(1, AcqRel);
        (false, true)
    } else if owner == 0 && holder == 0 && SCOPE_OWNER_TID.compare_exchange(0, tid, SeqCst, Relaxed).is_ok() {
        SCOPE_DEPTH.store(1, Release);
        routes_resolve::scope(true);
        (true, true)
    } else {
        if holder != tid {
            LANE_MISSED.fetch_add(1, Relaxed);
        }
        (false, false)
    }
}

/// Nest-safe RAII guard that routes `AssignNewID` off the shared lockstep list during split-bubble transients.
struct TransientScopeGuard {
    /// `true` when this guard acquired `runtime_ids::routes_resolve::scope(true)` and must release it.
    owns_scope: bool,
    /// `true` when this guard incremented `SCOPE_DEPTH` on the current thread.
    counted_depth: bool,
    /// Shared `AutoIDMap` head captured before invoking the X4 trampoline.
    head_before: u32,
    /// Transient category for telemetry and ephemeral lane tracking.
    kind: EphemeralKind,
    /// Active `X4MP_BUBBLE_REMERGE` mode snapshot (`1` observe, `2` active).
    mode: u32,
}

impl TransientScopeGuard {
    /// Enter a transient allocation bracket, engaging `runtime_ids` local routing only in Mode 2 + split.
    fn enter(kind: EphemeralKind) -> Self {
        let mode = super::mode_now();
        let head_before = if mode != 0 { read_shared_head() } else { 0 };
        let mut owns_scope = false;
        let mut counted_depth = false;

        if mode == super::MODE_ACTIVE && split_active() && rid_state::STATE.local_on.load(SeqCst) != 0 {
            let tid = os::thread_id();
            if tid != 0 {
                (owns_scope, counted_depth) = take_lane(tid);
            }
        }

        Self { owns_scope, counted_depth, head_before, kind, mode }
    }
}

impl Drop for TransientScopeGuard {
    /// Close the outermost local routing scope and record shared-head preservation or Mode 1 shifts.
    fn drop(&mut self) {
        if self.counted_depth {
            let prev = SCOPE_DEPTH.fetch_sub(1, SeqCst);
            if self.owns_scope && prev == 1 {
                routes_resolve::scope(false);
                SCOPE_OWNER_TID.store(0, Release);
            }
        }
        if self.owns_scope {
            let _ = EPHEMERAL_LANES.alloc(self.kind);
            LANE_ROUTED.fetch_add(1, Relaxed);
        } else if self.mode == super::MODE_OBSERVE && self.head_before != 0 {
            let head_after = read_shared_head();
            if head_after != 0 && head_after != self.head_before {
                OBSERVED_SHIFTS.fetch_add(1, Relaxed);
            }
        }
    }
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
pub(super) fn entry_digest_ok(bytes: &[u8; 16], spec: &Spec) -> bool {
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

/// Restore every installed site in `mask` in reverse order; returns `true` when all are restored.
fn remove_mask(hooks: Hooks, mask: u32) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| {
        let bit = 1u32 << i;
        if mask & bit == 0 { ok } else { exchange(*site, bit, false) && ok }
    })
}

/// The checked sites and their page, made once: at the session's arm, before the load (`prepared`).
fn hooks() -> Option<Hooks> {
    if HOOKS.get().is_none() {
        HOOKS.set(prepare());
    }
    HOOKS.get()
}

/// X4's code at the sites is as we know it and the page is there, so that the first step can put the hooks in.
pub(super) fn prepared() -> bool {
    hooks().is_some()
}

/// Atomically install all 4 dual-pinned transient-lane hooks under `patch::freeze()`.
pub(super) fn install() -> bool {
    if INSTALLED.load(Acquire) == ALL_MASK {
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
    let before = INSTALLED.load(Acquire);
    let added = ALL_MASK & !before;
    let ok = hooks
        .sites
        .iter()
        .enumerate()
        .all(|(i, site)| (added & (1u32 << i)) == 0 || exchange(*site, 1u32 << i, true))
        && hooks
            .sites
            .iter()
            .all(|site| site.at.read::<[u8; 8]>().is_some_and(|b| b[..site.len] == site.jump[..site.len]));
    if !ok {
        let _ = remove_mask(hooks, added);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Restore all installed transient-lane hooks under `patch::freeze()` and reset state cleanly.
pub(super) fn remove() -> bool {
    end_region_async();
    SPLIT_ACTIVE.store(false, Release);
    SCOPE_OWNER_TID.store(0, Release);
    SCOPE_DEPTH.store(0, Release);
    EPHEMERAL_LANES.reset();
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

/// Reset all transient-lane telemetry counters to zero.
pub(super) fn reset_stats() {
    LANE_ROUTED.store(0, Relaxed);
    LANE_MISSED.store(0, Relaxed);
    OBSERVED_SHIFTS.store(0, Relaxed);
    REGION_ASYNC_ROUTED.store(0, Relaxed);
    REFUSED.store(0, Relaxed);
    for slot in &SITE_CALLS {
        slot.store(0, Relaxed);
    }
    EPHEMERAL_LANES.reset();
}

/// Resolve site `i`'s trampoline address on the immutable near page.
fn trampoline_addr(i: usize) -> Address {
    let hooks = HOOKS.get().expect("bubble_remerge page");
    hooks.page.address_at(i as u32 * STRIDE + BACK).expect("bubble_remerge trampoline")
}

/// Wrapper for `U::Destructible::CreateBody` (`0x51b730`): isolates high-attention physics body IDs.
extern "C" fn wrap_create_body(
    a0: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    f0: u8,
    f1: u8,
    f2: u8,
    f3: u8,
) -> usize {
    SITE_CALLS[IDX_CREATE_BODY].fetch_add(1, Relaxed);
    let _guard = TransientScopeGuard::enter(EphemeralKind::PhysicsBody);
    let orig = trampoline_addr(IDX_CREATE_BODY).as_c_fn::<CreateBodyFn>().expect("create_body orig");
    orig(a0, a1, a2, a3, f0, f1, f2, f3)
}

/// Wrapper for `U::MassTraffic::MakeRealShip` (`0x8bfb40`): isolates high-attention traffic promotions.
extern "C" fn wrap_make_real_ship(a0: usize, a1: usize, a2: usize) -> usize {
    SITE_CALLS[IDX_MAKE_REAL_SHIP].fetch_add(1, Relaxed);
    let _guard = TransientScopeGuard::enter(EphemeralKind::MassTrafficShip);
    let orig = trampoline_addr(IDX_MAKE_REAL_SHIP).as_c_fn::<MakeRealShipFn>().expect("make_real_ship orig");
    orig(a0, a1, a2)
}

/// Wrapper for `U::Bullet::OnHit` (`0xd50500`): isolates high-attention projectile impact spawns.
extern "C" fn wrap_bullet_on_hit(a0: usize, a1: usize, a2: usize, a3: usize, hit_time: f64) -> usize {
    SITE_CALLS[IDX_BULLET_ON_HIT].fetch_add(1, Relaxed);
    let _guard = TransientScopeGuard::enter(EphemeralKind::BulletImpact);
    let orig = trampoline_addr(IDX_BULLET_ON_HIT).as_c_fn::<BulletOnHitFn>().expect("bullet_on_hit orig");
    orig(a0, a1, a2, a3, hit_time)
}

/// Wrapper for `U::Weapon::StartShooting` (`0x819480`): isolates high-attention shoot controller spawns.
extern "C" fn wrap_start_shooting(weapon: usize) -> usize {
    SITE_CALLS[IDX_START_SHOOTING].fetch_add(1, Relaxed);
    let _guard = TransientScopeGuard::enter(EphemeralKind::WeaponShoot);
    let orig = trampoline_addr(IDX_START_SHOOTING).as_c_fn::<StartShootingFn>().expect("start_shooting orig");
    orig(weapon)
}

/// Return the typed wrapper entry `Code` pointer for site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    match i {
        IDX_CREATE_BODY => Some(Code::of::<CreateBodyFn>(wrap_create_body)),
        IDX_MAKE_REAL_SHIP => Some(Code::of::<MakeRealShipFn>(wrap_make_real_ship)),
        IDX_BULLET_ON_HIT => Some(Code::of::<BulletOnHitFn>(wrap_bullet_on_hit)),
        IDX_START_SHOOTING => Some(Code::of::<StartShootingFn>(wrap_start_shooting)),
        _ => None,
    }
}

/// Return the bitmask of currently installed transient-lane hooks.
pub(super) fn installed_mask() -> u32 {
    INSTALLED.load(Acquire)
}

/// Return cumulative transient allocations routed off the shared lockstep `AutoIDMap` head.
pub(super) fn lane_routed() -> u64 {
    LANE_ROUTED.load(Relaxed)
}

/// Calls that found the lane held by another thread.
pub(super) fn lane_missed() -> u64 {
    LANE_MISSED.load(Relaxed)
}

/// Return cumulative shared-head shifts observed in Mode 1 (`observe`).
#[allow(dead_code)]
pub(super) fn observed_shifts() -> u64 {
    OBSERVED_SHIFTS.load(Relaxed)
}

/// Return cumulative refused hook installations.
pub(super) fn refused_count() -> u64 {
    REFUSED.load(Relaxed)
}

/// Record one synthetic routed transient allocation (used by unit tests and offline drivers).
#[cfg(test)]
pub(super) fn record_test_routed(count: u64) {
    LANE_ROUTED.fetch_add(count, Relaxed);
}

#[cfg(test)]
mod region_async_tests {
    use core::sync::atomic::Ordering::SeqCst;

    use super::{
        EphemeralKind, LUA_EXACT_ID_LIMIT, SCOPE_DEPTH, SCOPE_OWNER_TID, VANILLA_ID_LIMIT,
        alloc_ephemeral_rid, begin_region_async, end_region_async, lane_missed, region_async_routed,
        region_async_tid, reset_stats, rid_state, take_lane,
    };

    /// Verify solo-async `RegionManager` `AutoIDMap` protection arms `scope_thread`, fails closed when local
    /// lists are off or contended, stays idempotent while in flight, and disarms cleanly without clobbering.
    #[test]
    fn region_async_routes_thread_to_ephemeral_lane_and_fails_closed() {
        end_region_async();
        reset_stats();
        let prev_local_on = rid_state::STATE.local_on.swap(0, SeqCst);
        let prev_scope = rid_state::STATE.scope_thread.swap(0, SeqCst);

        // Fails closed when `region_tid == 0` or `local_on == 0`.
        assert!(!begin_region_async(0));
        assert!(!begin_region_async(4242));
        assert_eq!(region_async_tid(), 0);
        assert_eq!(rid_state::STATE.scope_thread.load(SeqCst), 0);

        // With `local_on == 1`, fails closed if another thread already owns `scope_thread`.
        rid_state::STATE.local_on.store(1, SeqCst);
        rid_state::STATE.scope_thread.store(9999, SeqCst);
        assert!(!begin_region_async(4242));
        assert_eq!(region_async_tid(), 0);
        assert_eq!(rid_state::STATE.scope_thread.load(SeqCst), 9999);

        // Once free, arms `scope_thread = 4242`, stays idempotent across frames, and disarms cleanly.
        rid_state::STATE.scope_thread.store(0, SeqCst);
        assert!(begin_region_async(4242));
        assert_eq!(region_async_tid(), 4242);
        assert_eq!(rid_state::STATE.scope_thread.load(SeqCst), 4242);
        assert_eq!(region_async_routed(), 1);
        assert!(begin_region_async(4242));
        assert_eq!(region_async_routed(), 1);

        // A different thread cannot steal while `4242` is active.
        assert!(!begin_region_async(7777));
        assert_eq!(region_async_tid(), 4242);
        assert_eq!(rid_state::STATE.scope_thread.load(SeqCst), 4242);

        // Disarm clears both `REGION_ASYNC_TID` and `scope_thread`.
        end_region_async();
        assert_eq!(region_async_tid(), 0);
        assert_eq!(rid_state::STATE.scope_thread.load(SeqCst), 0);

        // `RegionTempZone` ephemeral IDs remain LuaJIT-exact (< 2^53) and disjoint from vanilla (< 2^41).
        let rid = alloc_ephemeral_rid(EphemeralKind::RegionTempZone).expect("region ephemeral rid");
        assert!((VANILLA_ID_LIMIT..LUA_EXACT_ID_LIMIT).contains(&rid));
        assert_eq!((rid as f64) as u64, rid);

        // A call that comes while another thread holds the lane is counted; one of the holder's own is not.
        rid_state::STATE.scope_thread.store(9999, SeqCst);
        assert_eq!(take_lane(4242), (false, false));
        assert_eq!(lane_missed(), 1);
        assert_eq!(take_lane(9999), (false, false));
        assert_eq!(lane_missed(), 1);
        rid_state::STATE.scope_thread.store(0, SeqCst);
        assert_eq!(take_lane(4242), (true, true));
        assert_eq!(take_lane(4242), (false, true));
        assert_eq!(lane_missed(), 1);
        SCOPE_OWNER_TID.store(0, SeqCst);
        SCOPE_DEPTH.store(0, SeqCst);

        rid_state::STATE.scope_thread.store(prev_scope, SeqCst);
        rid_state::STATE.local_on.store(prev_local_on, SeqCst);
    }
}
