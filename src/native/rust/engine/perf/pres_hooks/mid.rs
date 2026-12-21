//! Tier-2 and Tier-3 mid-function Client-2 `PresContext` hooks using `x4::patch::StubBytes::saving`.
//! Redirects 12 inlined `Universe::GetPlayer()` / component-parent / control-position sites across
//! 10 large renderers (`0x7d4ab0`, `0x775e70`, `0x773980`, `0x3c9410`, `0x779a00`, `0xdf2bc0`,
//! `0x6ba660`, `0x9859e0`, `0xdb6770`, `0x77b890`), covering 1,192,120 / 2,396,999 `cs1` hits (49.7%).
//! Combined with the 18 entry hooks, coverage reaches 2,363,838 / 2,396,999 (98.62%) with zero overlap
//! against `0x3db8a0` (`TransformRelativeTo`, pinned by `nav_mesh` and `region_camera`).
//! Every site fits inside one 16-byte CAS block and is verified on both X4 9.00 (`611726`) and `634655`.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, Answer, CodePage, Entry, StubBytes};
use x4::{Address, Cell, image, mem};

use super::dispatch;

/// Unary `extern "C"` helper signature called by `StubBytes::saving` (answer stored to `SavedRax`).
pub(super) type MidFn = extern "C" fn(usize) -> usize;
/// Near page holding all 16 saving stubs (`16 * 256 = 4096 <= 4096` bytes).
type Page = CodePage<4096>;
/// Maximum bytes replaced inside one 16-byte CAS block.
type PatchBytes = [u8; 16];

/// Byte stride per mid-function stub on `Page` (`StubBytes<192>` fits well within 256 bytes).
const STRIDE: u32 = 256;
/// Maximum byte room for one prepared saving stub.
const STUB_ROOM: usize = 192;
/// Number of verified mid-function sites.
pub(super) const MID_SITES: usize = 16;
/// Bitmask with every mid-function site bit set (`(1 << 16) - 1 = 0xffff`).
pub(super) const MID_ALL_MASK: u32 = (1u32 << MID_SITES) - 1;

/// Which Rust helper a mid-function stub invokes through `StubBytes::saving`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MidHelper {
    /// Returns `pk_ptr` when `current == p1_ptr` on a bound Client-2 helper, else `current`.
    PlayerOr,
    /// Returns Client 2's `parent_ptr` when `current == p1_ptr`, else reads `[current + 0x70]`.
    PlayerParentOr,
    /// Returns frozen `eax` comparator so `cmp [rcx + 0x6ab8], eax` reflects Client 2 without live P1 reads.
    StandingPosCmp,
    /// Returns Client 2's pre-captured active mission guidance record (`entry + 0x420`) on `0x775fe0`.
    ActiveGuidanceRecord,
    /// Returns `0` when Client 2 controls no ship (on foot), else `pk_ptr` when `current == p1_ptr`.
    PlayerIfControlled,
}

/// Static descriptor for one verified mid-function CAS site.
pub(super) struct MidSpec {
    /// 9.00 RVA of the patched instruction run (`634655` shifts by `+0x120` via `build_table.h`).
    pub(super) rva: u32,
    /// Number of bytes replaced (`5..=15`; must stay inside one 16-byte aligned block).
    pub(super) len: usize,
    /// Resume offset from `rva` (`0` means `len`; non-zero skips straight to a post-lookup join point).
    pub(super) resume_off: usize,
    /// Measured `cs1` hits covered by this mid-function redirect.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) cs1_hits: u32,
    /// Which Rust helper the saving stub calls.
    pub(super) helper: MidHelper,
    /// Machine-code argument load sequence run inside `StubBytes::saving` (`<= 16` bytes).
    pub(super) load: &'static [u8],
    /// Machine-code tail sequence run after register restore consuming `rax` (`<= 16` bytes).
    pub(super) tail: &'static [u8],
    /// SHA-256 digest of the enclosing 16-byte aligned block (`rva & !15`) on X4 9.00 (`611726`).
    pub(super) digest_900: &'static CStr,
    /// SHA-256 digest of the enclosing 16-byte aligned block on X4 hotfix `634655`.
    pub(super) digest_634: &'static CStr,
    /// Short engineering name for diagnostics and tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) name: &'static str,
}

/// All 16 verified mid-function sites (Tier-2/3 renderers + `0x775fe0` guidance + docking bay guidance).
pub(super) const MID_SPECS: [MidSpec; MID_SITES] = [
    // M0: 0x7d4ab0+0x51 (mov rbx, [rax]; xor edi, edi) -> 570,499 hits.
    MidSpec {
        rva: 0x7d4b01,
        len: 5,
        resume_off: 0,
        cs1_hits: 570_499,
        helper: MidHelper::PlayerOr,
        load: &[0x48, 0x8b, 0x08],
        tail: &[0x48, 0x89, 0xc3, 0x33, 0xff],
        digest_900: c"1d705d60140b0562d3c8cbe0f09e466bb52adf6c33ecb2178b055601b6d4aba2",
        digest_634: c"1d705d60140b0562d3c8cbe0f09e466bb52adf6c33ecb2178b055601b6d4aba2",
        name: "t2_7d4ab0_player",
    },
    // M1: 0x775e70+0x8a (mov rbx, [r14]; test rbx, rbx) -> 399,940 hits (both 0x6ab8 & 0x70).
    MidSpec {
        rva: 0x775efa,
        len: 6,
        resume_off: 0,
        cs1_hits: 399_940,
        helper: MidHelper::PlayerOr,
        load: &[0x49, 0x8b, 0x0e],
        tail: &[0x48, 0x89, 0xc3, 0x48, 0x85, 0xdb],
        digest_900: c"b752060a0d01ddb181df4822ef7fd14f3f2515ad841b1f13b05d1eff539cc57d",
        digest_634: c"28afa30da37d8017df406085f54b7e6f6e87fc9bc6feb93c6c85913a7c9c2257",
        name: "t2_775e70_player",
    },
    // M2: 0x773980+0x45 (test r8,r8; jne +3; mov rax,r9; mov rcx,[rax]) -> 64,800 hits (0x6ab8).
    MidSpec {
        rva: 0x7739c5,
        len: 11,
        resume_off: 0,
        cs1_hits: 64_800,
        helper: MidHelper::PlayerOr,
        load: &[0x4d, 0x85, 0xc0, 0x75, 0x03, 0x49, 0x8b, 0xc1, 0x48, 0x8b, 0x08],
        tail: &[0x48, 0x89, 0xc1],
        digest_900: c"4ad91818b7d446b1fc76b45469d1cc2fdd5066688e41cce7888a894d81838648",
        digest_634: c"4ad91818b7d446b1fc76b45469d1cc2fdd5066688e41cce7888a894d81838648",
        name: "t2_773980_player_pos",
    },
    // M3: 0x773980+0x70 (test r8,r8; je +7; lea r9,[r8+0x230]; mov rdi,[r9]) -> 97,200 hits (0x70).
    MidSpec {
        rva: 0x7739f0,
        len: 15,
        resume_off: 0,
        cs1_hits: 97_200,
        helper: MidHelper::PlayerOr,
        load: &[0x4d, 0x85, 0xc0, 0x74, 0x07, 0x4d, 0x8d, 0x88, 0x30, 0x02, 0x00, 0x00, 0x49, 0x8b, 0x09],
        tail: &[0x48, 0x89, 0xc7],
        digest_900: c"f8f56c23c02c0b0df33ecad5a18bffb3906a94c597e840dc18d3738a76383427",
        digest_634: c"f8f56c23c02c0b0df33ecad5a18bffb3906a94c597e840dc18d3738a76383427",
        name: "t2_773980_player_parent",
    },
    // M4: 0x3c9410+0x55 (mov rbx, [rbx+0x70]; test rbx, rbx) -> 21,969 hits (0x70).
    MidSpec {
        rva: 0x3c9465,
        len: 7,
        resume_off: 0,
        cs1_hits: 21_969,
        helper: MidHelper::PlayerParentOr,
        load: &[0x48, 0x89, 0xd9],
        tail: &[0x48, 0x89, 0xc3, 0x48, 0x85, 0xdb],
        digest_900: c"0cae37ec71b23c60060094bb0b3204c7d671b29e5f08012a6598e730ad8b431e",
        digest_634: c"0cae37ec71b23c60060094bb0b3204c7d671b29e5f08012a6598e730ad8b431e",
        name: "t2_3c9410_player_parent",
    },
    // M5: 0x779a00+0x935 (mov eax, [rip + CONTROL_POSITION_NONE]) -> 3,600 hits (0x6ab8).
    MidSpec {
        rva: 0x77a335,
        len: 6,
        resume_off: 0,
        cs1_hits: 3_600,
        helper: MidHelper::StandingPosCmp,
        load: &[],
        tail: &[],
        digest_900: c"75426cae08ab5ce54d62ec55d19a3616f70cfa87db2de0507370506474842f03",
        digest_634: c"ca9a1ba3a623acc64877e0a9a419ee1320389cc58bf3181a4ca2a3e745060098",
        name: "t2_779a00_standing_cmp",
    },
    // M6: 0xdf2bc0+0x147 (mov rsi, [rax]; test rsi, rsi) -> 10,320 hits (0x70).
    MidSpec {
        rva: 0xdf2d07,
        len: 6,
        resume_off: 0,
        cs1_hits: 10_320,
        helper: MidHelper::PlayerOr,
        load: &[0x48, 0x8b, 0x08],
        tail: &[0x48, 0x89, 0xc6, 0x48, 0x85, 0xf6],
        digest_900: c"79e81657a63544ecb36252b2cf61df81bcbe6d5c03c3547a6a658f5da297119f",
        digest_634: c"a6e9eb7120e87ec235e88575b1ba3a5e18cb539efc4b89f1c73a6530f2b6ff19",
        name: "t3_df2bc0_player",
    },
    // M7: 0x6ba660+0x62 (mov rcx, [rax]; test rcx, rcx) -> 6,915 hits (0x70).
    MidSpec {
        rva: 0x6ba6c2,
        len: 6,
        resume_off: 0,
        cs1_hits: 6_915,
        helper: MidHelper::PlayerOr,
        load: &[0x48, 0x8b, 0x08],
        tail: &[0x48, 0x89, 0xc1, 0x48, 0x85, 0xc9],
        digest_900: c"8b4340516fb984cabc6d50688494388767e39831a3d09699ad30164c66fd9e71",
        digest_634: c"8b4340516fb984cabc6d50688494388767e39831a3d09699ad30164c66fd9e71",
        name: "t3_6ba660_player",
    },
    // M8: 0x9859e0+0x69 (Camera render target walk: mov rdi, [rdi+0x70]; xor r14d, r14d) -> 3,600 hits.
    MidSpec {
        rva: 0x985a49,
        len: 7,
        resume_off: 0,
        cs1_hits: 3_600,
        helper: MidHelper::PlayerParentOr,
        load: &[0x48, 0x89, 0xf9],
        tail: &[0x48, 0x89, 0xc7, 0x45, 0x33, 0xf6],
        digest_900: c"046afae0fcf2532465f85b0652813f988247c68b5fa08569403dc5e73f7db586",
        digest_634: c"046afae0fcf2532465f85b0652813f988247c68b5fa08569403dc5e73f7db586",
        name: "t3_9859e0_cam_parent",
    },
    // M11: 0xdb6770+0x118 (IconColour: mov rax, [r15]; mov [rsp+0x58], rsi) -> 11,849 hits (0x70).
    MidSpec {
        rva: 0xdb6888,
        len: 8,
        resume_off: 0,
        cs1_hits: 11_849,
        helper: MidHelper::PlayerOr,
        load: &[0x49, 0x8b, 0x0f],
        tail: &[0x48, 0x89, 0x74, 0x24, 0x58],
        digest_900: c"8e9949f3371c2ad0ba952e3ebdf5ba431bcc103bb4a7c46a73759b3faad6162e",
        digest_634: c"8e9949f3371c2ad0ba952e3ebdf5ba431bcc103bb4a7c46a73759b3faad6162e",
        name: "t3_db6770_icon_player",
    },
    // M12: 0x77b890+0x322 (RenderZone: mov rcx, [rsi+0x70]; xor r14d, r14d) -> 1,428 hits (0x70).
    MidSpec {
        rva: 0x77bbb2,
        len: 7,
        resume_off: 0,
        cs1_hits: 1_428,
        helper: MidHelper::PlayerParentOr,
        load: &[0x48, 0x89, 0xf1],
        tail: &[0x48, 0x89, 0xc1, 0x45, 0x33, 0xf6],
        digest_900: c"9cf7ac927d1425889d83fa75beb0ada76930e5cf685878517b808e0929d4b57c",
        digest_634: c"20de94a7ab1cf030d9d8e3ed9408bf571fce869a9df78b3945342e56e88ddd2a",
        name: "t3_77b890_zone_rsi",
    },
    // M13: 0x77b890+0x5f9 (RenderZone: mov rbx, [rbx+0x70]; test rbx, rbx) -> paired with M12.
    MidSpec {
        rva: 0x77be89,
        len: 7,
        resume_off: 0,
        cs1_hits: 0,
        helper: MidHelper::PlayerParentOr,
        load: &[0x48, 0x89, 0xd9],
        tail: &[0x48, 0x89, 0xc3, 0x48, 0x85, 0xdb],
        digest_900: c"bb37c7bae20acb231eba20f55f270f708dcdc1eed785f6ae580f38ca62e1850f",
        digest_634: c"bb37c7bae20acb231eba20f55f270f708dcdc1eed785f6ae580f38ca62e1850f",
        name: "t3_77b890_zone_rbx",
    },
    // M14: 0x775e70+0x170 (GameRender active guidance record -> 0x776016 test rax, rax; je 0x776312).
    MidSpec {
        rva: 0x775fe0,
        len: 7,
        resume_off: 0x36,
        cs1_hits: 0,
        helper: MidHelper::ActiveGuidanceRecord,
        load: &[],
        tail: &[],
        digest_900: c"b6b3896e682ddf4a1c4e1455baa9e028b27b92075bd2cd1169af585243e2ded6",
        digest_634: c"d33aaa85efcae47713875b5cde2902fcf69199cd701a0f62d4c51f5455501676",
        name: "t2_775fe0_guidance",
    },
    // M15: 0x535712 (DockingBay vfunc 693: mov rbx, [rbx+0x70]; test rbx, rbx).
    MidSpec {
        rva: 0x535712,
        len: 7,
        resume_off: 0,
        cs1_hits: 0,
        helper: MidHelper::PlayerParentOr,
        load: &[0x48, 0x89, 0xd9],
        tail: &[0x48, 0x89, 0xc3, 0x48, 0x85, 0xdb],
        digest_900: c"823c5233364c1ea13943d31db9a197ce6fde99d39cfb32df8d222455a31a3a01",
        digest_634: c"823c5233364c1ea13943d31db9a197ce6fde99d39cfb32df8d222455a31a3a01",
        name: "t4_535712_dockbay_693_parent",
    },
    // M16: 0x535d70 (DockingBay vfunc 695: mov rbx, [rbx+0x70]; test rbx, rbx).
    MidSpec {
        rva: 0x535d70,
        len: 7,
        resume_off: 0,
        cs1_hits: 0,
        helper: MidHelper::PlayerParentOr,
        load: &[0x48, 0x89, 0xd9],
        tail: &[0x48, 0x89, 0xc3, 0x48, 0x85, 0xdb],
        digest_900: c"f7cfded7d7a909bfd4b88414226edb9c3e7b6bc06beb81b7e21c96c352912136",
        digest_634: c"f7cfded7d7a909bfd4b88414226edb9c3e7b6bc06beb81b7e21c96c352912136",
        name: "t4_535d70_dockbay_695_parent",
    },
    // M17: 0x5365d5 (DockingBay::RenderDockingGuidance: mov rcx, [r14]; xor r12d, r12d; test rcx, rcx).
    MidSpec {
        rva: 0x5365d5,
        len: 9,
        resume_off: 0,
        cs1_hits: 0,
        helper: MidHelper::PlayerIfControlled,
        load: &[0x49, 0x8b, 0x0e],
        tail: &[0x48, 0x89, 0xc1, 0x45, 0x33, 0xe4, 0x48, 0x85, 0xc9],
        digest_900: c"b42a0c9ca80d3da38ecc83865a8938531b219f71efc81fbf63e534d6ce7a2c53",
        digest_634: c"605815a86bb0bdc3ca90cd31a84f3272090d0a841cc24f40ba10ae74cc5a2a40",
        name: "t4_5365d5_dockbay_guidance_player",
    },
];

/// Live address and saved/patched byte sequences for one prepared mid-function site.
#[derive(Clone, Copy)]
struct MidSite {
    /// 9.00 RVA of the patched instruction run inside its 16-byte CAS block.
    rva: u32,
    /// Mapped runtime address of the patched instruction run.
    at: Address,
    /// Patched byte length (`5..=15`).
    len: usize,
    /// Original X4 instruction bytes.
    original: PatchBytes,
    /// Relative `jmp rel32` padded with `nop` (`0x90`) up to `len`.
    jump: PatchBytes,
}

/// Prepared site metadata for all 8 mid-function hooks (the near page itself is never freed).
#[derive(Clone, Copy)]
struct MidHooks {
    /// Site descriptors in `MID_SPECS` order.
    sites: [MidSite; MID_SITES],
}

/// Prepared once; never rewritten after any thread can jump into it.
static MID_HOOKS: Cell<Option<MidHooks>> = Cell::new(None);
/// Bitmask of currently installed mid-function sites (`MID_ALL_MASK` when armed).
static MID_INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Refused mid-function installation attempts.
static MID_REFUSED: AtomicU64 = AtomicU64::new(0);

/// Resolve a `MidHelper` variant to its typed `Code` pointer.
pub(super) fn helper_code(helper: MidHelper) -> Code {
    match helper {
        MidHelper::PlayerOr => Code::of::<MidFn>(dispatch::mid_player_or_hook),
        MidHelper::PlayerParentOr => Code::of::<MidFn>(dispatch::mid_player_parent_or_hook),
        MidHelper::StandingPosCmp => Code::of::<MidFn>(dispatch::mid_standing_pos_cmp_hook),
        MidHelper::ActiveGuidanceRecord => Code::of::<MidFn>(dispatch::mid_active_guidance_hook),
        MidHelper::PlayerIfControlled => Code::of::<MidFn>(dispatch::mid_player_if_controlled_hook),
    }
}

/// Effective resume byte offset from `spec.rva` (`spec.len` unless an explicit join offset is configured).
pub(super) const fn resume_offset(spec: &MidSpec) -> usize {
    if spec.resume_off != 0 { spec.resume_off } else { spec.len }
}

/// Build the `StubBytes` saving stub for `spec` returning to `resume`.
pub(super) fn build_stub(spec: &MidSpec, resume: Address) -> Option<StubBytes<STUB_ROOM>> {
    StubBytes::<STUB_ROOM>::saving(
        spec.load,
        helper_code(spec.helper),
        Answer::SavedRax,
        Entry::Body,
        spec.tail,
        resume,
    )
}

/// Build site `i`'s `jmp rel32` padded with `nop` up to `len`, if displacement fits `i32`.
fn build_jump(at: Address, page: Page, i: usize, len: usize) -> Option<PatchBytes> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut patched = [0u8; 16];
    if !patch::write_jump(&mut patched[..len], rel) {
        return None;
    }
    Some(patched)
}

/// Verify the 16-byte aligned block matches either `611726` or `634655`.
fn block_digest_ok(bytes: &[u8; 16], spec: &MidSpec) -> bool {
    mem::hash_ok(bytes, spec.digest_900) || mem::hash_ok(bytes, spec.digest_634)
}

/// Verify all 8 mid-function 16-byte blocks, allocate the near page, and emit all saving stubs.
fn prepare() -> Option<MidHooks> {
    if !image::mapped(POST_EVENT.rva) {
        return None;
    }
    let mut originals = [[0u8; 16]; MID_SITES];
    for (i, spec) in MID_SPECS.iter().enumerate() {
        let off = (spec.rva & 15) as usize;
        if !image::mapped(spec.rva) || spec.len < 5 || off + spec.len > 16 {
            return None;
        }
        let block = image::address(spec.rva & !15);
        let bytes = block.read::<[u8; 16]>()?;
        if block.value() & 15 != 0 || !block_digest_ok(&bytes, spec) {
            return None;
        }
        originals[i][..spec.len].copy_from_slice(bytes.get(off..off + spec.len)?);
    }
    let address = |i: usize| image::address(MID_SPECS[i].rva);
    let page = Page::near(&POST_EVENT, |page| {
        (0..MID_SITES).all(|i| build_jump(address(i), page, i, MID_SPECS[i].len).is_some())
    })?;
    let mut sites =
        [MidSite { rva: 0, at: Address::NULL, len: 0, original: [0; 16], jump: [0; 16] }; MID_SITES];
    for i in 0..MID_SITES {
        let at = address(i);
        let len = MID_SPECS[i].len;
        sites[i] = MidSite {
            rva: MID_SPECS[i].rva,
            at,
            len,
            original: originals[i],
            jump: build_jump(at, page, i, len)?,
        };
    }
    if !page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let resume = site.at.offset(resume_offset(&MID_SPECS[i]));
            let Some(stub) = build_stub(&MID_SPECS[i], resume) else {
                return false;
            };
            w.copy(i as u32 * STRIDE, stub.bytes())
        })
    }) {
        return None;
    }
    Some(MidHooks { sites })
}

/// Atomically CAS one mid-function site between X4's original bytes and our jump.
fn exchange(site: MidSite, bit: u32, install: bool) -> bool {
    let mask = MID_INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    if !patch::swap_block(Address::new(image::base() as usize), site.rva, &old[..site.len], &new[..site.len])
    {
        return false;
    }
    MID_INSTALLED.store(mask ^ bit, Release);
    true
}

/// Restore every installed mid-function site in reverse order.
fn remove_all(hooks: MidHooks) -> bool {
    hooks.sites.iter().enumerate().rev().fold(true, |ok, (i, site)| exchange(*site, 1 << i, false) && ok)
}

/// Atomically install all 8 mid-function hooks under `patch::freeze()`, rolling back on any failure.
pub(super) fn install() -> bool {
    if MID_INSTALLED.load(Acquire) == MID_ALL_MASK {
        return true;
    }
    let hooks = match MID_HOOKS.get() {
        Some(hooks) => hooks,
        None => {
            let Some(hooks) = prepare() else {
                MID_REFUSED.fetch_add(1, Relaxed);
                return false;
            };
            MID_HOOKS.set(Some(hooks));
            hooks
        }
    };
    let Some(frozen) = patch::freeze() else {
        MID_REFUSED.fetch_add(1, Relaxed);
        return false;
    };
    let ok = hooks.sites.iter().enumerate().all(|(i, site)| exchange(*site, 1 << i, true))
        && hooks
            .sites
            .iter()
            .all(|site| site.at.read::<[u8; 16]>().is_some_and(|b| b[..site.len] == site.jump[..site.len]));
    if !ok {
        remove_all(hooks);
        MID_REFUSED.fetch_add(1, Relaxed);
    }
    frozen.thaw();
    ok
}

/// Restore all installed mid-function hooks at gate stop under `patch::freeze()`.
pub(super) fn remove() -> bool {
    if MID_INSTALLED.load(Acquire) == 0 {
        return true;
    }
    let Some(hooks) = MID_HOOKS.get() else { return false };
    let Some(frozen) = patch::freeze() else { return false };
    let ok = remove_all(hooks);
    frozen.thaw();
    ok
}

/// Return the bitmask of currently installed mid-function sites (`0xff` when armed).
pub(super) fn installed_mask() -> u32 {
    MID_INSTALLED.load(Acquire)
}

/// Return `true` only when every mid-function site is installed.
pub(super) fn all_installed() -> bool {
    MID_INSTALLED.load(Acquire) == MID_ALL_MASK
}

/// Return the cumulative count of refused mid-function installations.
pub(super) fn refused_count() -> u64 {
    MID_REFUSED.load(Relaxed)
}
