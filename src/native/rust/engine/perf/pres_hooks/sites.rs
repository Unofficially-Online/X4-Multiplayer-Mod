//! Verified Client-2 `PresContext` function-entry hook table and fail-closed `CodePage` installer.
//! Covers 16 pure getter, predicate, and component-argument entry points from the `cs1` census (20 of 40
//! sites, 46.8% of total hits, 100% of Set 2 and Set 3) across X4 9.00 (`611726`) and hotfix `634655`.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, image, mem};

use super::dispatch;
use crate::perf::sector_owner::told;

/// Standard four-integer-register x64 calling convention (`rcx`, `rdx`, `r8`, `r9`).
pub(super) type Raw4 = extern "C" fn(usize, usize, usize, usize) -> usize;
/// Five-integer-argument x64 calling convention (used by `0x55b2d0`).
pub(super) type Raw5 = extern "C" fn(usize, usize, usize, usize, usize) -> usize;
/// `Positional::GetLocalTransform` (`0x7461c0`): its third argument is the time, in `xmm2`, which it hands on.
pub(super) type RawTimed = extern "C" fn(usize, usize, f64, usize, usize) -> usize;
/// Seven-integer-argument x64 calling convention (used by `0x3d8cd0`; the seventh is a yes/no at `[rsp + 0x38]`).
pub(super) type Raw7 = extern "C" fn(usize, usize, usize, usize, usize, usize, usize) -> usize;
/// `FirstPersonController::GetPose` x64 calling convention (`time: f64` in `xmm2`).
pub(super) type PoseFn = extern "C" fn(usize, usize, f64, u8);
/// Near page holding each site's wrapper jump and leaf trampoline (`20 * 64 = 1280 <= 4096` bytes).
type Page = CodePage<4096>;
/// Stolen prologue bytes buffer (at most 8 bytes, within a single 16-byte CAS block).
type Head = [u8; 8];

/// Byte spacing between consecutive site slots on `Page`.
const STRIDE: u32 = 64;
/// Offset from a site's wrapper jump to its stolen-bytes trampoline.
const BACK: u32 = 16;
/// Total verified function-entry hooks in the entry table (16 Tier-1 + 2 Tier-3 + FPC GetPose + docking guidance).
pub(super) const SITES: usize = 20;
/// Bitmask with every function-entry site bit set (`(1 << 20) - 1 = 0xf_ffff`).
pub(super) const ALL_MASK: u32 = (1u32 << SITES) - 1;

/// Census field-set bitmask constants for `Spec::set_mask`.
pub(super) const SET1: u8 = 1 << 0;
/// Set 2 (`PRES_TARGET 0x6dd0` / HUD anchor).
pub(super) const SET2: u8 = 1 << 1;
/// Set 3 (`0x2f4b828` flight-control / camera / player room).
pub(super) const SET3: u8 = 1 << 2;

/// Static descriptor for one verified X4 function entry hook.
pub(super) struct Spec {
    /// Function entry 9.00 RVA (`611726`; maps by `+0x120` on `634655` via `build_table.h`).
    pub(super) rva: u32,
    /// Stolen prologue length in bytes (`5` or `6`; zero RIP-relative or branch operands).
    pub(super) len: usize,
    /// Calling convention arity (`4` for `Raw4`, `5` for `Raw5` and `RawTimed`, `7` for `Raw7`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) arity: u8,
    /// Bitmask of `cs1` field sets covered (`SET1 | SET2 | SET3`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) set_mask: u8,
    /// Measured `cs1` presentation census hit count inside this function.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) cs1_hits: u32,
    /// SHA-256 digest of the entry's first 16 bytes on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of the entry's first 16 bytes on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Short engineering name for diagnostics and tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) name: &'static str,
}

/// Site index constants matching `SPECS` order.
pub(super) const IDX_IS_CAM_OR_PLAYER_SHIP: usize = 0;
/// `U::GetPlayerControlledShip` (`0x9f9250`, Set 1.0 + 1.1).
pub(super) const IDX_GET_PLAYER_CONTROLLED_SHIP: usize = 1;
/// `OwnedByPlayerFactionOrOccupied` (`0x6defa0`, Set 1.0).
pub(super) const IDX_OWNED_BY_PLAYER_OR_SHIP: usize = 2;
/// `Player::GetSoftTarget` (`0x9fccd0`, Set 2.0).
pub(super) const IDX_GET_PLAYER_SOFT_TARGET: usize = 3;
/// `Player::GetSoftTargetObject` (`0x9fcd70`, Set 2.0).
pub(super) const IDX_GET_PLAYER_SOFT_TARGET_OBJ: usize = 4;
/// `Entity::ForwardControlled` (`0x55b2d0`, Set 1.1, 5-arg).
pub(super) const IDX_ENTITY_FORWARD_CONTROLLED: usize = 5;
/// `ShouldRenderForPlayer` (`0x3c9370`, Set 1.0).
pub(super) const IDX_SHOULD_RENDER_FOR_PLAYER: usize = 6;
/// `Player::IsSeated` (`0xd7d2e0`, Set 1.2).
pub(super) const IDX_PLAYER_IS_SEATED: usize = 7;
/// `Entity::GetControlledOrParent` (`0x55b370`, Set 1.1 + 1.0).
pub(super) const IDX_ENTITY_CONTROLLED_OR_PARENT: usize = 8;
/// `Weapon::AimIndicatorWanted` (`0x81bb50`, Set 3.2).
pub(super) const IDX_WEAPON_AIM_INDICATOR: usize = 9;
/// `Entity::WalkableRoom` (`0x75b5f0`, Set 1.0).
pub(super) const IDX_WALKABLE_ROOM: usize = 10;
/// `Component::ParentVisibilityCheck` (`0x3c91e0`, Set 1.0).
pub(super) const IDX_COMP_PARENT_CHECK: usize = 11;
/// `Universe::GetPlayerAncestorClass58` (`0x9f9680`, Set 1.0).
pub(super) const IDX_GET_PLAYER_ANCESTOR_58: usize = 12;
/// `Component::GetAncestorClass75` (`0x5554b0`, Set 1.0).
pub(super) const IDX_COMP_ANCESTOR_75: usize = 13;
/// `Component::GetAncestorClass58` (`0x51a930`, Set 1.0).
pub(super) const IDX_COMP_ANCESTOR_58: usize = 14;
/// `Universe::GetPlayerAncestorClass6d33` (`0x9f7c20`, Set 1.0).
pub(super) const IDX_GET_PLAYER_ANCESTOR_6D33: usize = 15;
/// `Positional::GetLocalTransform` (`0x7461c0`, Set 1.0, 5-arg).
pub(super) const IDX_GET_LOCAL_TRANSFORM: usize = 16;
/// `Component::AncestorTransformCheck` (`0x3d8cd0`, Set 1.0, 6-arg).
pub(super) const IDX_ANCESTOR_TRANSFORM_CHECK: usize = 17;
/// `FirstPersonController::GetPose` (`0xd81ec0`, vtable-free helper `pilot_eye` live pose).
pub(super) const IDX_FPC_GET_POSE: usize = 18;
/// `Player::CanShowDockingGuidance` (`0x7304b0`, docking guidance predicate using `player + 0x70` and `0x2f4b7d8`).
pub(super) const IDX_PLAYER_CAN_SHOW_DOCKING_GUIDANCE: usize = 19;

/// The 20 verified Client-2 presentation entry hooks (9.00 RVAs; mapped via `build_table.h`).
pub(super) const SPECS: [Spec; SITES] = [
    Spec {
        rva: 0x7d4900,
        len: 6,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 605_610,
        digest_900: c"ae81a412cf94e853cfd79ee1069eb93b1259d1ab4ccbb7aa0f726f3e49e24370",
        digest_634: c"ae81a412cf94e853cfd79ee1069eb93b1259d1ab4ccbb7aa0f726f3e49e24370",
        name: "is_camera_or_player_ship",
    },
    Spec {
        rva: 0x9f9250,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 270_352,
        digest_900: c"ba4a7d395ff696dc288ffe1cb8602d4f09e374c55a25adfe08fd9190fef5f73e",
        digest_634: c"1dd02a53d31645ba076e04446e0c88772af69866e7069803ab362e2fa9698432",
        name: "get_player_controlled_ship",
    },
    Spec {
        rva: 0x6defa0,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 122_350,
        digest_900: c"5f7266678e24b6e49f42073038cc6ebd49ef68bc613e48cccd93c39cb9c067cb",
        digest_634: c"e5aaa44e7fd80a217b1b3b01878ac4b77a336bf21d38fad03ef8e7f3037eb0c2",
        name: "owned_by_player_or_ship",
    },
    Spec {
        rva: 0x9fccd0,
        len: 5,
        arity: 4,
        set_mask: SET2,
        cs1_hits: 31_770,
        digest_900: c"ee739f6a7212fa1cf1fb3159fd85a084000505f4e1f6ae23f5d195ea8043816a",
        digest_634: c"92fe886da2c81e0bd55bbb7adb5f6b890bbc01b380a659724c14d4611d3243cf",
        name: "get_player_soft_target",
    },
    Spec {
        rva: 0x9fcd70,
        len: 5,
        arity: 4,
        set_mask: SET2,
        cs1_hits: 21_020,
        digest_900: c"4963da540d366f1ba6a94ff1dba28b2eb0610a39c0c8aed054f239a214c92fd2",
        digest_634: c"89ab215dc2a99e9a6c4242d6d238463018a84cd1cfc6bfe8477298f0ece7f65a",
        name: "get_player_soft_target_obj",
    },
    Spec {
        rva: 0x55b2d0,
        len: 5,
        arity: 5,
        set_mask: SET1,
        cs1_hits: 13_156,
        digest_900: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
        digest_634: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
        name: "entity_forward_controlled",
    },
    Spec {
        rva: 0x3c9370,
        len: 6,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 13_142,
        digest_900: c"5723b7e76f47f12ba839c8251e974c87e883c12b14217a004329d880e1e858ac",
        digest_634: c"5723b7e76f47f12ba839c8251e974c87e883c12b14217a004329d880e1e858ac",
        name: "should_render_for_player",
    },
    Spec {
        rva: 0xd7d2e0,
        len: 6,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 12_745,
        digest_900: c"f3275e26ce7804c6b7fe6b820a30b22b1f578a1e484d9f69a6db1226be05530a",
        digest_634: c"f3275e26ce7804c6b7fe6b820a30b22b1f578a1e484d9f69a6db1226be05530a",
        name: "player_is_seated",
    },
    Spec {
        rva: 0x55b370,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 10_802,
        digest_900: c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9",
        digest_634: c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9",
        name: "entity_controlled_or_parent",
    },
    Spec {
        rva: 0x81bb50,
        len: 6,
        arity: 4,
        set_mask: SET3,
        cs1_hits: 9_910,
        digest_900: c"e363d747b655be52559c11b7ea61da69afb0a1793bc4ac09051d5c1d3fca95b7",
        digest_634: c"e363d747b655be52559c11b7ea61da69afb0a1793bc4ac09051d5c1d3fca95b7",
        name: "weapon_aim_indicator",
    },
    Spec {
        rva: 0x75b5f0,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 3_600,
        digest_900: c"a4728bd4217fe5471ebf2d6103ca32719ee02d5f30de149ab0a7ef23fd040537",
        digest_634: c"a4728bd4217fe5471ebf2d6103ca32719ee02d5f30de149ab0a7ef23fd040537",
        name: "walkable_room",
    },
    Spec {
        rva: 0x3c91e0,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 3_614,
        digest_900: c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9",
        digest_634: c"cc42c0bc351fedeea108f928801f827376f07b4839781d742e1666b043fdbed9",
        name: "comp_parent_check",
    },
    Spec {
        rva: 0x9f9680,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 979,
        digest_900: c"adf4cd237f15f691407038045e628e250e2a306c2c41459522cba16802376b33",
        digest_634: c"536b23a7438b3ae60d8fcbd91beaa2f52305f5ecd82f384f79f7460044b8b6a8",
        name: "get_player_ancestor_58",
    },
    Spec {
        rva: 0x5554b0,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 979,
        digest_900: c"753ac03a058721548c0bee34a8ac443985cdceec72820a368427836c21552f6d",
        digest_634: c"753ac03a058721548c0bee34a8ac443985cdceec72820a368427836c21552f6d",
        name: "comp_ancestor_75",
    },
    Spec {
        rva: 0x51a930,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 979,
        digest_900: c"753ac03a058721548c0bee34a8ac443985cdceec72820a368427836c21552f6d",
        digest_634: c"753ac03a058721548c0bee34a8ac443985cdceec72820a368427836c21552f6d",
        name: "comp_ancestor_58",
    },
    Spec {
        rva: 0x9f7c20,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 979,
        digest_900: c"09cd23d78fe8d8bcf0d2da68640454557506aeba9f16187f6d652930ff88c2cb",
        digest_634: c"09cd23d78fe8d8bcf0d2da68640454557506aeba9f16187f6d652930ff88c2cb",
        name: "get_player_ancestor_6d33",
    },
    Spec {
        rva: 0x7461c0,
        len: 5,
        arity: 5,
        set_mask: SET1,
        cs1_hits: 33_154,
        digest_900: c"19973529224b0e50cf3eab5e8bdd1b38462fbbae53f84a933afefb32a027babb",
        digest_634: c"19973529224b0e50cf3eab5e8bdd1b38462fbbae53f84a933afefb32a027babb",
        name: "get_local_transform",
    },
    Spec {
        rva: 0x3d8cd0,
        len: 5,
        arity: 7,
        set_mask: SET1,
        cs1_hits: 16_577,
        digest_900: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
        digest_634: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
        name: "ancestor_transform_check",
    },
    Spec {
        rva: 0xd81ec0,
        len: 5,
        arity: 4,
        set_mask: SET1,
        cs1_hits: 0,
        digest_900: c"e069ac706f3e3c40be0ebbfe5a7b66ea6e4e2fbbab6e757afce5f656428d1ef4",
        digest_634: c"e069ac706f3e3c40be0ebbfe5a7b66ea6e4e2fbbab6e757afce5f656428d1ef4",
        name: "fpc_get_pose",
    },
    Spec {
        rva: 0x7304b0,
        len: 5,
        arity: 4,
        set_mask: SET1 | SET3,
        cs1_hits: 0,
        digest_900: c"178a4ec681b3d6d77d436a8184395e4357d111f97a093393616e9f2c6bdb8683",
        digest_634: c"178a4ec681b3d6d77d436a8184395e4357d111f97a093393616e9f2c6bdb8683",
        name: "player_can_show_docking_guidance",
    },
];

/// Live address and saved/patched byte sequences for one prepared site.
#[derive(Clone, Copy)]
struct Site {
    /// Function entry 9.00 RVA passed to `patch::swap_block`.
    rva: u32,
    /// Mapped entry address on the running X4 build.
    at: Address,
    /// Stolen prologue length (`5` or `6`).
    len: usize,
    /// Original X4 entry bytes.
    original: Head,
    /// Relative jump to our page, padded with `0xcc` up to `len`.
    jump: Head,
}

/// Prepared immutable near page and site metadata.
#[derive(Clone, Copy)]
struct Hooks {
    /// Executable near page holding all 16 wrapper jumps and trampolines.
    page: Page,
    /// Site descriptors in `SPECS` order.
    sites: [Site; SITES],
}

/// Prepared once; the near page is never rewritten once any call can enter it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// Bitmask of sites whose entry jump is currently installed in X4's image.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Cumulative refused installation attempts (unmapped RVA, digest mismatch, or CAS contention).
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// With owners of sectors one of the places has a jump already, for the scripts (`told`): our hook there stands behind it
/// (`told::hands_on`) and not in X4's code.
static IS_BEHIND: AtomicBool = AtomicBool::new(false);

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

/// Verify every site is mapped and matches its digest, allocate the near page, and emit all trampolines.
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
        let mut bytes = entry.read::<[u8; 16]>()?;
        if let Some(stood) = told::stood(spec.rva) {
            bytes[..stood.len()].copy_from_slice(&stood);
        }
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

/// Our hook at `site` stands behind the one of `told`.
fn is_behind(site: Site) -> bool {
    IS_BEHIND.load(Relaxed) && site.rva == SPECS[IDX_GET_LOCAL_TRANSFORM].rva
}

/// It does so in this session: how many hooks of ours stand so.
pub(super) fn behind() -> u64 {
    (IS_BEHIND.load(Relaxed) && all_installed()).into()
}

/// Atomically CAS one site between X4's original bytes and our near-page jump.
fn exchange(site: Site, bit: u32, install: bool) -> bool {
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    let is_done = if is_behind(site) {
        let hook = wrapper(bit.trailing_zeros() as usize).map(|code| code.address());
        (hook.is_some() || !install) && told::hands_on(hook.filter(|_| install))
    } else {
        patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
    };
    if !is_done {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Restore every installed site in reverse order; returns `true` when all sites are back to X4's bytes.
fn remove_all(hooks: Hooks) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| exchange(*site, 1 << i, false) && ok)
}

/// Atomically install all 16 sites under `patch::freeze()`, rolling back completely on any failure.
pub(super) fn install() -> bool {
    if INSTALLED.load(Acquire) == ALL_MASK {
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
    if INSTALLED.load(Acquire) == 0 {
        IS_BEHIND.store(told::stood(SPECS[IDX_GET_LOCAL_TRANSFORM].rva).is_some(), Relaxed);
    }
    let stands = |site: &Site| {
        is_behind(*site) || site.at.read::<[u8; 8]>().is_some_and(|b| b[..site.len] == site.jump[..site.len])
    };
    let ok = hooks.sites.iter().enumerate().all(|(i, site)| exchange(*site, 1 << i, true))
        && hooks.sites.iter().all(stands);
    if !ok {
        remove_all(hooks);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Restore all installed hooks at gate stop under `patch::freeze()`.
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

/// Return X4's original 4-argument routine through site `i`'s trampoline.
pub(super) fn original4(i: usize) -> Raw4 {
    let hooks = HOOKS.get().expect("pres_hooks page");
    hooks
        .page
        .address_at(i as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<Raw4>())
        .expect("pres_hooks trampoline4")
}

/// Return X4's original 5-argument routine through site `i`'s trampoline.
pub(super) fn original5(i: usize) -> Raw5 {
    let hooks = HOOKS.get().expect("pres_hooks page");
    hooks
        .page
        .address_at(i as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<Raw5>())
        .expect("pres_hooks trampoline5")
}

/// Return X4's original timed routine (`0x7461c0`) through site `i`'s trampoline.
pub(super) fn original_timed(i: usize) -> RawTimed {
    let hooks = HOOKS.get().expect("pres_hooks page");
    hooks
        .page
        .address_at(i as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<RawTimed>())
        .expect("pres_hooks trampoline_timed")
}

/// Return X4's original 7-argument routine through site `i`'s trampoline.
pub(super) fn original7(i: usize) -> Raw7 {
    let hooks = HOOKS.get().expect("pres_hooks page");
    hooks
        .page
        .address_at(i as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<Raw7>())
        .expect("pres_hooks trampoline7")
}

/// Return X4's original `FirstPersonController::GetPose` (`0xd81ec0`) through its trampoline.
pub(super) fn original_fpc_pose() -> PoseFn {
    let hooks = HOOKS.get().expect("pres_hooks page");
    hooks
        .page
        .address_at(IDX_FPC_GET_POSE as u32 * STRIDE + BACK)
        .and_then(|a| a.as_c_fn::<PoseFn>())
        .expect("pres_hooks fpc_pose trampoline")
}

/// Return the bitmask of currently installed sites (`ALL_MASK` when fully armed).
pub(super) fn installed_mask() -> u32 {
    INSTALLED.load(Acquire)
}

/// Return `true` only when every Tier-1 site is currently installed.
pub(super) fn all_installed() -> bool {
    INSTALLED.load(Acquire) == ALL_MASK
}

/// Return the cumulative count of refused hook installations.
pub(super) fn refused_count() -> u64 {
    REFUSED.load(Relaxed)
}

/// Return the wrapper entry `Code` pointer for site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    dispatch::wrapper(i)
}
