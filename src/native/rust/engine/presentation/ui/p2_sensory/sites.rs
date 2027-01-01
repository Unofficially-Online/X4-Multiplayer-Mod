//! Verified dual-pinned hook sites for P2 sensory parity (F9, A6, #23) and fail-closed `CodePage` installer.
//! Covers X4 9.00 (`611726`) and hotfix `634655` with zero overlap against existing hooks or pins.
use core::ffi::{CStr, c_void};
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::component::function::GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO;
use x4::data::event_source::function::POST_EVENT;
use x4::data::sound::proposed::function::{START, START_14E94F0};
use x4::data::sound_manager::proposed::function::AMBIENT_VOICE_ALLOWED;
use x4::data::universe_id_map::function::FIND as ID_MAP_FIND;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, image, mem};

use super::dispatch;

/// x64 calling convention for `Player::IsPilotingControllable(player) -> bool` (`0x735cf0`).
pub(super) type IsPilotingFn = extern "C" fn(usize) -> u8;
/// x64 calling convention for `Defensible::UpdateIncomingMissiles(defensible, arg)` (`0x4e7090`).
pub(super) type MissileTrackerFn = extern "C" fn(usize, usize);
/// x64 calling convention for `SoundManager::StartSound` (`0x14e8ec0`, 15 args).
pub(super) type StartSoundFn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
) -> u64;
/// x64 calling convention for `SoundManager::StartSound2` (`0x14e94f0`, 14 args).
pub(super) type StartSound2Fn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
) -> u64;
/// x64 calling convention for `Voice::CanPlay(voice) -> bool` (`0x14f0460`).
pub(super) type VoiceCanPlayFn = extern "C" fn(usize) -> u8;
/// x64 calling convention for `AutoIDMap::Find(map, id, flags) -> object` (`0xced70`).
pub(super) type IdMapFindFn = extern "C" fn(usize, u64, u32) -> usize;
/// x64 calling convention for `XIn::EnvelopeRumbleValueSource` ctor (`0xd478d0` / `0xd479f0`).
pub(super) type EffectRumbleCtorFn = extern "C" fn(usize, usize, f32, f64) -> usize;
/// x64 calling convention for X4's shake maker (`0xd7a340` / `0xd7a460`): the effect.
pub(super) type EffectShakeFn = extern "C" fn(usize);
/// x64 calling convention for `Positional::GetRelativeTransformAndVelocity` (`0x3dc690`).
pub(super) type RelXformVelFn =
    extern "C" fn(*mut c_void, *mut [f32; 16], *mut [f32; 8], f64, *mut c_void, u8, u8);

/// Near page holding each site's wrapper jump and (for entry hooks) stolen-bytes trampoline.
type Page = CodePage<4096>;
/// Saved/patched bytes buffer (`5..=7` bytes, strictly inside one 16-byte atomic CAS block).
type PatchBytes = [u8; 8];

/// Byte spacing between consecutive site slots on `Page` (`7 * 64 = 448 <= 4096`).
const STRIDE: u32 = 64;
/// Offset from an entry site's wrapper jump to its stolen-bytes trampoline.
const BACK: u32 = 16;
/// Total verified P2 sensory hook sites.
pub(super) const SITES: usize = 10;
/// Bitmask with every site bit set.
const ALL_MASK: u32 = (1u32 << SITES) - 1;

/// Site 0 (F9): `Player::IsPilotingControllable` entry (`0x735cf0` / `0x735e10`).
pub(super) const IDX_PLAYER_IS_PILOTING: usize = 0;
/// Site 1 (A6): `Defensible::UpdateIncomingMissiles` entry (`0x4e7090` / `0x4e71b0`).
pub(super) const IDX_MISSILE_TRACKER: usize = 1;
/// Site 2 (A6): P1's `"incoming_missile_beep"` `call StartSound` (`0x4e73b0` / `0x4e74d0`).
pub(super) const IDX_MISSILE_BEEP_CALL: usize = 2;
/// Site 3 (#23): `Voice::UpdateSpatial`'s `call Voice::CanPlay` (`0x14f068a` / `0x14f07fa`).
pub(super) const IDX_VOICE_CAN_PLAY_CALL: usize = 3;
/// Site 4 (#23): Player control-mode 2D sound call 1 (`0x710c98` / `0x710db8`).
pub(super) const IDX_CTRL_MODE_SOUND_1: usize = 4;
/// Site 5 (#23): Player control-mode 2D sound call 2 (`0x710d41` / `0x710e61`).
pub(super) const IDX_CTRL_MODE_SOUND_2: usize = 5;
/// Site 6 (#23): `PlayRandomNoiseEvent`'s `call StartSound2` (`0x75a085` / `0x75a1a5`).
pub(super) const IDX_RANDOM_NOISE_CALL: usize = 6;
/// Site 7: `XIn::EnvelopeRumbleValueSource` ctor (`0xd478d0` / `0xd479f0`, called only by `EffectObject` impacts).
pub(super) const IDX_EFFECT_RUMBLE_CTOR: usize = 7;
/// Site 8: an effect's `call` of X4's shake maker (`0xd799f7` / `0xd79b17`, its only one).
pub(super) const IDX_EFFECT_SHAKE_CALL: usize = 8;
/// Site 9: the gate pass's `call StartSound2` (`0x5cf2f2` / `0x5cf412`), its `gate_flythrough` at the passing ship.
pub(super) const IDX_GATE_PASS_SOUND: usize = 9;

/// Dual-pinned 16-byte SHA-256 digest of `Positional::GetRelativeTransformAndVelocity` (`0x3dc690` / `0x3dc7b0`).
const DIGEST_REL_XFORM_VEL: &CStr = c"ce6d697642cf3c8f1c53668108aac07b488f39535de75b13a2def632d8e683d8";
/// Dual-pinned 16-byte SHA-256 digest of `AutoIDMap::Find` (`0xced70` on both builds).
const DIGEST_ID_MAP_FIND: &CStr = c"7c6277f173d4b127bda9a4026d78bbe54d099edfd2aed8846d4601f4a60dacfb";

/// How one site is patched in X4's image.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Function entry: 5-byte `jmp rel32` + `int3` pad to `len`, trampoline copies stolen bytes.
    Entry,
    /// Interior 5-byte `call rel32` instruction replaced in place with a call to our near-page stub.
    Call,
}

/// Static descriptor for one dual-pinned X4 hook site.
pub(super) struct Spec {
    /// 9.00 RVA (`611726`; translated to `634655` via `build_table.h`).
    pub(super) rva: u32,
    /// Patch length in bytes (`5` or `7`; strictly within one 16-byte CAS block).
    pub(super) len: usize,
    /// Entry detour or interior call replacement.
    pub(super) kind: Kind,
    /// SHA-256 digest of 16 bytes at `rva` on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of 16 bytes at the mapped RVA on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Diagnostic label for tests.
    #[allow(dead_code)]
    pub(super) name: &'static str,
}

/// Verified dual-pinned P2 sensory sites across both `611726` and `634655`.
pub(super) const SPECS: [Spec; SITES] = [
    Spec {
        rva: 0x735cf0,
        len: 5,
        kind: Kind::Entry,
        digest_900: c"9045d29ddfe1975bd1672a2d9d6ec46f89453f1c52e6b0e8ed6aae1e3be71595",
        digest_634: c"9045d29ddfe1975bd1672a2d9d6ec46f89453f1c52e6b0e8ed6aae1e3be71595",
        name: "f9_player_is_piloting",
    },
    Spec {
        rva: 0x4e7090,
        len: 7,
        kind: Kind::Entry,
        digest_900: c"e49713c764474278a5da9e1f11580a8b597442eeace33908347f143db7e1c03b",
        digest_634: c"e49713c764474278a5da9e1f11580a8b597442eeace33908347f143db7e1c03b",
        name: "a6_missile_tracker_update",
    },
    Spec {
        rva: 0x4e73b0,
        len: 5,
        kind: Kind::Call,
        digest_900: c"c385cfeb615900d4f1e7357b6a036ca7a0839d4ab6ef0db247f8f693d5738071",
        digest_634: c"1bc96d9157b35c69805c9734b72186174d293296edc39c9e45a1f85c401b6a28",
        name: "a6_missile_beep_call",
    },
    Spec {
        rva: 0x14f068a,
        len: 5,
        kind: Kind::Call,
        digest_900: c"06a7170d8fe9089eb840514943633bbb0c588233cbdfbed1adba322bacd0f433",
        digest_634: c"06a7170d8fe9089eb840514943633bbb0c588233cbdfbed1adba322bacd0f433",
        name: "i23_voice_can_play_call",
    },
    Spec {
        rva: 0x710c98,
        len: 5,
        kind: Kind::Call,
        digest_900: c"31d3c06875d452e67f82e29eecbe4b182860605218441e4791c96cb35cc97b0c",
        digest_634: c"92c054218816feb2289200d2a9679f773a92fe6d24e9674f5bb76f4541c49b07",
        name: "i23_ctrl_mode_sound_1",
    },
    Spec {
        rva: 0x710d41,
        len: 5,
        kind: Kind::Call,
        digest_900: c"11831fd5a16f18f71a7dbc2b6394a40b5c58e995d6cae8e5929c5e1f1ac2bd3b",
        digest_634: c"82e4991e4051c7ac9e4f47129946d8fff4db621da4306fb2a139e135a0bcf89c",
        name: "i23_ctrl_mode_sound_2",
    },
    Spec {
        rva: 0x75a085,
        len: 5,
        kind: Kind::Call,
        digest_900: c"7cf66cd19be15d3879c13154089e53721f9f1f1fa31f8c80527fedc08965f225",
        digest_634: c"24abef8a29ee4ecfbf66d1fff7064b50b17df22b5e7fc1a6a3175fe8f19ce886",
        name: "i23_random_noise_call",
    },
    Spec {
        rva: 0xd478d0,
        len: 5,
        kind: Kind::Entry,
        digest_900: c"f3bf9a2325339a1cb39d5f9572a5498431857de5b69363ee4f4eaf715caf777e",
        digest_634: c"f3bf9a2325339a1cb39d5f9572a5498431857de5b69363ee4f4eaf715caf777e",
        name: "effect_rumble_ctor",
    },
    Spec {
        rva: 0xd799f7,
        len: 5,
        kind: Kind::Call,
        digest_900: c"957c4ae4572651dc94e9be3c1e5f6641f9571c86e2f15a8123a646c3fd8cf7b8",
        digest_634: c"957c4ae4572651dc94e9be3c1e5f6641f9571c86e2f15a8123a646c3fd8cf7b8",
        name: "effect_shake_call",
    },
    Spec {
        rva: 0x5cf2f2,
        len: 5,
        kind: Kind::Call,
        digest_900: c"1b85acb70edf22990d6b75d6ac4da4abb167d9cd213df23da006576f378ff513",
        digest_634: c"72307de563792c2fb8d68e277d0efe5102d2ae114b68e5de32412a5c47a38f70",
        name: "gate_pass_sound_call",
    },
];

/// Live address and saved/patched byte sequences for one prepared site.
#[derive(Clone, Copy)]
struct Site {
    /// 9.00 RVA passed to `patch::swap_block`.
    rva: u32,
    /// Mapped address in the running X4 build.
    at: Address,
    /// Patched byte count (`5` or `7`).
    len: usize,
    /// Entry jump or interior call replacement.
    kind: Kind,
    /// Original X4 bytes.
    original: PatchBytes,
    /// Replacement bytes (`jmp rel32` or `call rel32`, padded with `0xcc` to `len`).
    patched: PatchBytes,
}

/// Resolved helper function pointers verified during `prepare()`.
#[derive(Clone, Copy)]
pub(super) struct Helpers {
    /// `SoundManager::StartSound` (`0x14e8ec0` / `0x14e9030`).
    pub(super) start_sound: StartSoundFn,
    /// `SoundManager::StartSound2` (`0x14e94f0` / `0x14e9660`).
    pub(super) start_sound_2: StartSound2Fn,
    /// `Voice::CanPlay` (`0x14f0460` / `0x14f05d0`).
    pub(super) voice_can_play: VoiceCanPlayFn,
    /// `AutoIDMap::Find` (`0xced70`).
    pub(super) id_map_find: IdMapFindFn,
    /// `Positional::GetRelativeTransformAndVelocity` (`0x3dc690` / `0x3dc7b0`).
    pub(super) rel_xform_vel: RelXformVelFn,
}

/// Prepared immutable near page, site metadata, and verified helpers.
#[derive(Clone, Copy)]
struct Hooks {
    /// Executable near page holding wrapper jumps and entry trampolines.
    page: Page,
    /// Prepared descriptors in `SPECS` order.
    sites: [Site; SITES],
    /// Verified X4 helper functions.
    helpers: Helpers,
}

/// Prepared once; the near page stays immutable while any call can enter it.
static HOOKS: Cell<Option<Hooks>> = Cell::new(None);
/// Bitmask of sites currently patched in X4's image.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Cumulative refused installation attempts.
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Whether `[rva, rva + len)` lies inside a single aligned 16-byte atomic CAS block.
fn fits_one_block(rva: u32, len: usize) -> bool {
    (5..=8).contains(&len) && (rva.wrapping_add(len as u32).wrapping_sub(1) & !15) == (rva & !15)
}

/// Build site `i`'s replacement instruction bytes (`jmp` for entry, `call` for call site).
fn build_patch(at: Address, page: Page, i: usize, spec: &Spec, original: &PatchBytes) -> Option<PatchBytes> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut bytes = *original;
    let insn = match spec.kind {
        Kind::Entry => patch::jump_bytes(rel),
        Kind::Call => patch::call_bytes(rel),
    };
    bytes[..5].copy_from_slice(&insn);
    bytes[5..spec.len].fill(0xcc);
    Some(bytes)
}

/// Check that 16 bytes match either the verified `611726` or `634655` SHA-256 digest.
fn digest_ok(bytes: &[u8; 16], d900: &CStr, d634: &CStr) -> bool {
    mem::hash_ok(bytes, d900) || mem::hash_ok(bytes, d634)
}

/// Wrapper function entry point for site index `i`.
fn wrapper(i: usize) -> Option<Code> {
    let ptr = match i {
        IDX_PLAYER_IS_PILOTING => dispatch::player_is_piloting_hook as IsPilotingFn as usize,
        IDX_MISSILE_TRACKER => dispatch::missile_tracker_hook as MissileTrackerFn as usize,
        IDX_MISSILE_BEEP_CALL => dispatch::missile_beep_call_hook as StartSoundFn as usize,
        IDX_VOICE_CAN_PLAY_CALL => dispatch::voice_can_play_hook as VoiceCanPlayFn as usize,
        IDX_CTRL_MODE_SOUND_1 | IDX_CTRL_MODE_SOUND_2 => {
            dispatch::ctrl_mode_sound_hook as StartSoundFn as usize
        }
        IDX_RANDOM_NOISE_CALL => dispatch::random_noise_hook as StartSound2Fn as usize,
        IDX_EFFECT_RUMBLE_CTOR => dispatch::effect_rumble_ctor_hook as EffectRumbleCtorFn as usize,
        IDX_EFFECT_SHAKE_CALL => dispatch::effect_shake_hook as EffectShakeFn as usize,
        IDX_GATE_PASS_SOUND => dispatch::gate_pass_sound_hook as StartSound2Fn as usize,
        _ => return None,
    };
    Code::from_c(ptr as *const c_void)
}

/// Verify all 7 sites and helper functions against both builds, allocate `Page`, and emit stubs.
fn prepare() -> Option<Hooks> {
    if !image::mapped(POST_EVENT.rva)
        || !image::mapped(START.rva)
        || !image::mapped(START_14E94F0.rva)
        || !image::mapped(AMBIENT_VOICE_ALLOWED.rva)
        || !image::mapped(ID_MAP_FIND.rva)
        || !image::mapped(GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.rva)
    {
        return None;
    }
    let rel_bytes = image::address(GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.rva).read::<[u8; 16]>()?;
    let find_bytes = image::address(ID_MAP_FIND.rva).read::<[u8; 16]>()?;
    if !digest_ok(&rel_bytes, DIGEST_REL_XFORM_VEL, DIGEST_REL_XFORM_VEL)
        || !digest_ok(&find_bytes, DIGEST_ID_MAP_FIND, DIGEST_ID_MAP_FIND)
    {
        return None;
    }
    let mut originals = [[0u8; 8]; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        if !image::mapped(spec.rva) || !fits_one_block(spec.rva, spec.len) {
            return None;
        }
        if spec.kind == Kind::Entry && spec.rva & 15 != 0 {
            return None;
        }
        let at = image::address(spec.rva);
        let bytes = at.read::<[u8; 16]>()?;
        if spec.kind == Kind::Call && bytes[0] != 0xe8 {
            return None;
        }
        if !digest_ok(&bytes, spec.digest_900, spec.digest_634) {
            return None;
        }
        originals[i][..spec.len].copy_from_slice(bytes.get(..spec.len)?);
    }
    let address = |i: usize| image::address(SPECS[i].rva);
    let page = Page::near(&POST_EVENT, |page| {
        (0..SITES).all(|i| build_patch(address(i), page, i, &SPECS[i], &originals[i]).is_some())
    })?;
    let empty =
        Site { rva: 0, at: Address::NULL, len: 0, kind: Kind::Call, original: [0; 8], patched: [0; 8] };
    let mut sites = [empty; SITES];
    for i in 0..SITES {
        let at = address(i);
        let spec = &SPECS[i];
        sites[i] = Site {
            rva: spec.rva,
            at,
            len: spec.len,
            kind: spec.kind,
            original: originals[i],
            patched: build_patch(at, page, i, spec, &originals[i])?,
        };
    }
    if !page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let offset = i as u32 * STRIDE;
            let jump_ok = wrapper(i).is_some_and(|code| w.jump(offset, code));
            match site.kind {
                Kind::Entry => {
                    jump_ok
                        && w.trampoline(offset + BACK, &site.original[..site.len], site.at.offset(site.len))
                }
                Kind::Call => jump_ok,
            }
        })
    }) {
        return None;
    }
    let helpers = Helpers {
        start_sound: START.as_c_fn(),
        start_sound_2: START_14E94F0.as_c_fn(),
        voice_can_play: AMBIENT_VOICE_ALLOWED.as_c_fn(),
        id_map_find: ID_MAP_FIND.as_c_fn(),
        rel_xform_vel: GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.as_c_fn(),
    };
    Some(Hooks { page, sites, helpers })
}

/// Atomically CAS one site between X4's original bytes and our replacement bytes.
fn exchange(site: Site, bit: u32, install: bool) -> bool {
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.patched) } else { (site.patched, site.original) };
    if !patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
    {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// Restore every site present in `mask` in reverse order.
fn remove_mask(hooks: Hooks, mask: u32) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| {
        let bit = 1u32 << i;
        if mask & bit == 0 { ok } else { exchange(*site, bit, false) && ok }
    })
}

/// Install all 7 P2 sensory sites atomically under `patch::freeze()`, rolling back on failure.
pub(super) fn install() -> bool {
    let before = INSTALLED.load(Acquire);
    if before & ALL_MASK == ALL_MASK {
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
    let added = ALL_MASK & !before;
    let ok = hooks
        .sites
        .iter()
        .enumerate()
        .all(|(i, site)| (added & (1u32 << i)) == 0 || exchange(*site, 1u32 << i, true))
        && hooks
            .sites
            .iter()
            .all(|site| site.at.read::<[u8; 8]>().is_some_and(|b| b[..site.len] == site.patched[..site.len]));
    if !ok {
        remove_mask(hooks, INSTALLED.load(Acquire) & added);
        REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Restore all installed P2 sensory sites atomically under `patch::freeze()`.
pub(super) fn restore() -> bool {
    let mask = INSTALLED.load(Acquire);
    if mask == 0 {
        return true;
    }
    let Some(hooks) = HOOKS.get() else {
        return false;
    };
    let Some(frozen) = patch::freeze() else {
        return false;
    };
    let ok = remove_mask(hooks, mask);
    frozen.thaw();
    ok
}

/// The mask of the sites that stand and the refused attempts so far.
pub(super) fn standing() -> (u32, u64) {
    (INSTALLED.load(Acquire), REFUSED.load(Relaxed))
}

/// Whether site `i` is ours now.
pub(super) fn stands(i: usize) -> bool {
    INSTALLED.load(Acquire) & (1 << i) != 0
}

/// Return the prepared entry trampoline for `IDX_PLAYER_IS_PILOTING`.
#[inline]
pub(super) fn is_piloting_trampoline() -> Option<IsPilotingFn> {
    let addr = HOOKS.get()?.page.address_at(IDX_PLAYER_IS_PILOTING as u32 * STRIDE + BACK)?;
    addr.as_c_fn()
}

/// Return the prepared entry trampoline for `IDX_MISSILE_TRACKER`.
#[inline]
pub(super) fn missile_tracker_trampoline() -> Option<MissileTrackerFn> {
    let addr = HOOKS.get()?.page.address_at(IDX_MISSILE_TRACKER as u32 * STRIDE + BACK)?;
    addr.as_c_fn()
}

/// Return the prepared entry trampoline for `IDX_EFFECT_RUMBLE_CTOR`.
#[inline]
pub(super) fn effect_rumble_trampoline() -> Option<EffectRumbleCtorFn> {
    let addr = HOOKS.get()?.page.address_at(IDX_EFFECT_RUMBLE_CTOR as u32 * STRIDE + BACK)?;
    addr.as_c_fn()
}

/// Return the verified helper function table.
#[inline]
pub(super) fn helpers() -> Option<Helpers> {
    HOOKS.get().map(|h| h.helpers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check every site fits inside one 16-byte CAS block, has valid digests, and entry sites are aligned.
    #[test]
    fn specs_are_well_formed_and_single_block() {
        for (i, spec) in SPECS.iter().enumerate() {
            assert!(fits_one_block(spec.rva, spec.len), "site {i} ({}) crosses 16B block", spec.name);
            if spec.kind == Kind::Entry {
                assert_eq!(spec.rva & 15, 0, "entry site {i} ({}) not 16B aligned", spec.name);
            } else {
                assert_eq!(spec.len, 5, "call site {i} ({}) must be 5 bytes", spec.name);
            }
            assert_eq!(spec.digest_900.to_bytes().len(), 64);
            assert_eq!(spec.digest_634.to_bytes().len(), 64);
        }
        assert_eq!(DIGEST_REL_XFORM_VEL.to_bytes().len(), 64);
        assert_eq!(DIGEST_ID_MAP_FIND.to_bytes().len(), 64);
    }

    /// Check that all 7 site RVAs are strictly distinct.
    #[test]
    fn site_rvas_are_unique() {
        for (i, a) in SPECS.iter().enumerate() {
            for (j, b) in SPECS.iter().enumerate().skip(i + 1) {
                assert_ne!(a.rva, b.rva, "duplicate RVA at {i} and {j}");
            }
        }
    }
}
