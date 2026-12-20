//! Mode 1 (shadow-verify) and Mode 2 (active fast-path) dispatch for `SimStore[2]` X4 detours.
//! All X4 memory reads use guarded `Address::read` in compact `O(1)` batched spans with zero inner loops.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Address, tls};

use super::sites::{self, IDX_BULLET_UPDATE_FLIGHT, IDX_POSITIONAL_MOVE, IDX_WEAPON_MOVE, MoveFn, SITES};

/// `Component` header block (`[u64; 22]` at `+0x00..+0xb0`: vtable, id, macro, state_68, parent, a0, a8).
const OFF_COMP_HEAD: usize = 0x00;
/// `Component` vtable pointer (`u64` at `+0x00`).
const OFF_VTABLE: usize = 0x00;
/// `Component::runtime_id` (`u64`, audited in `component.facts`).
const OFF_RUNTIME_ID: usize = 0x08;
/// `Component::parent` pointer (`u64`, audited in `component.facts`).
const OFF_PARENT: usize = 0x70;
/// `Component::in_universe` flag (`u8`, audited in `component.facts`).
const OFF_IN_UNIVERSE: usize = 0xd1;
/// `Component` double-buffered attention slot 0 (`i32` at `+0x118`, checked by `Destructible::Move`).
const OFF_BUF_ATT_0: usize = 0x118;
/// `Component` double-buffered attention slot 1 (`i32` at `+0x198`, checked by `Destructible::Move`).
const OFF_BUF_ATT_1: usize = 0x198;
/// `Positional` attention + movement/animations span (`[u8; 36]` at `+0x1ec..+0x210`).
const OFF_ATT_MOVE_ANIM: usize = 0x1ec;
/// `Destructible` damage-disabled state word (`u32`, checked in weapon glow getter).
const OFF_DESTRUCTIBLE_244: usize = 0x244;
/// `Destructible` primary/secondary physics pointers (`[u64; 2]` at `+0x260` and `+0x268`).
const OFF_PHYS_260: usize = 0x260;

/// `Macro` inner immutable data block pointer (`u64` at `+0x18`).
const OFF_MACRO_DATA: usize = 0x18;
/// `ModuleMacroData` walkable-interior flag byte (`u8` at `+0x9b0`).
const OFF_MODULE_NAVMESH: usize = 0x9b0;
/// `RoomMacroData` walkable-interior flag byte (`u8` at `+0x3e2`).
const OFF_ROOM_NAVMESH: usize = 0x3e2;
/// `ShipMacroData` walkable-interior flag byte (`u8` at `+0x142d`).
const OFF_SHIP_NAVMESH: usize = 0x142d;

/// `AnimRig` rested flag byte (`u8` at `+0x08`, non-zero = already at rest).
const OFF_ANIM_RIG_RESTED: usize = 0x08;

/// `Bullet::position` (`[f32; 3]`, proposed in `inventory/physics.facts`).
const OFF_BULLET_POS: usize = 0x150;
/// `Bullet` flight-length scalar (`u32` bits at `+0x264`).
const OFF_BULLET_LEN_264: usize = 0x264;
/// `Bullet::last_test_time` (`f64`, audited in `inventory/physics.facts`).
const OFF_BULLET_LAST_TEST: usize = 0x268;
/// `Bullet::next_test_time` (`f64`, audited in `inventory/physics.facts`).
const OFF_BULLET_NEXT_TEST: usize = 0x270;
/// `Bullet::start_time` (`f64`, verified in `inventory/physics.facts`).
const OFF_BULLET_START_TIME: usize = 0x278;
/// `Bullet::hits` (`u32`, verified in `inventory/physics.facts`).
const OFF_BULLET_HITS: usize = 0x280;
/// `Bullet::source_weapon` pointer (`u64`, audited in `inventory/physics.facts`).
const OFF_BULLET_SRC_WEAPON: usize = 0x2a0;

/// `Weapon` bullet/ammo macro pointer (`u64` at `+0x2e0`).
const OFF_WEAPON_BULLET_MACRO: usize = 0x2e0;
/// `Weapon` `(flags, is_firing, burst_flag, pad, last_shot_time, shoot_controller)` span (`[u8; 20]` at `+0x30c`).
const OFF_WEAPON_STATE_30C: usize = 0x30c;
/// `Weapon::shoot_controller` pointer (`u64`, verified in `inventory/physics.facts`).
const OFF_WEAPON_SHOOT_CTRL: usize = 0x318;
/// `Weapon::magazine` rounds remaining (`u32`, verified in `inventory/physics.facts`).
const OFF_WEAPON_MAGAZINE: usize = 0x350;
/// `Weapon` active-aim tracking flag byte (`u8` at `+0x354`).
const OFF_WEAPON_AIM_ACTIVE: usize = 0x354;

/// `BulletData` charge-time threshold (`f64` at `+0x450 + 0x10 = +0x460`).
const OFF_BULLET_DATA_CHARGE_460: usize = 0x460;
/// `BulletData` heat-capacity threshold (`f64` at `+0x520`, `<= -0.9999` disables heat).
const OFF_BULLET_DATA_HEAT_520: usize = 0x520;
/// Global config offset for weapon heat glow scale (`f32` at `+0x5914`).
const OFF_WEAPON_GLOW_SCALE: usize = 0x5914;

/// `ShootController` primary target component pointer (`u64` at `+0x10`).
const OFF_SC_TARGET_10: usize = 0x10;
/// `ShootController` secondary target runtime-id slot (`u64` at `+0x18`).
const OFF_SC_TARGET_18: usize = 0x18;
/// `ShootController` burst/charge timestamp (`f64` at `+0x88`).
const OFF_SC_TIMER_88: usize = 0x88;
/// `ShootController` burst-complete flag (`u8` at `+0x90`).
const OFF_SC_DONE_90: usize = 0x90;
/// `MindlessShootController` active-shoot flag (`u8` at `+0xa0`).
const OFF_SC_MINDLESS_ACTIVE: usize = 0xa0;
/// `MultipleShootController` secondary target component pointer (`u64` at `+0xc0`).
const OFF_SC_MULTI_TARGET_C0: usize = 0xc0;

/// Vtable slot for `Destructible::Move` high-attention gate (`+0x1580`).
const VT_SLOT_1580: usize = 0x1580;
/// Vtable slot for `Positional` high-attention effect check (`+0x19d8`).
const VT_SLOT_19D8: usize = 0x19d8;
/// Vtable slot for `Positional` animation glow scalar getter (`+0x1a58`).
const VT_SLOT_1A58: usize = 0x1a58;
/// Vtable slot for `Positional` walkable-interior check (`+0x1c08`).
const VT_SLOT_1C08: usize = 0x1c08;
/// Vtable slot for `Weapon` active-aim check (`+0x20b0`, simple on `Weapon`/`MissileLauncher`).
const VT_SLOT_20B0: usize = 0x20b0;

/// `ShootController` vtable slot returning aim-assist enabled flag (`+0x48`).
const SC_VT_SLOT_48: usize = 0x48;
/// `ShootController` vtable slot returning shoot-intent flag (`+0x70`).
const SC_VT_SLOT_70: usize = 0x70;
/// `ShootController` vtable slot returning primary target pointer (`+0x88`).
const SC_VT_SLOT_88: usize = 0x88;
/// `ShootController` vtable slot returning distance-check target pointer (`+0x90`).
const SC_VT_SLOT_90: usize = 0x90;
/// `ShootController` vtable slot computing aim solution (`+0xa8`).
const SC_VT_SLOT_A8: usize = 0xa8;
/// `ShootController` vtable slot returning shoot-without-target flag (`+0xe0`).
const SC_VT_SLOT_E0: usize = 0xe0;

/// X4 thread-state initialized flag (`u8`, checked before reading TLS game time).
const OFF_TLS_TIME_READY: usize = 0x10;
/// X4 thread-state current game time (`f64`, audited `thread_state::GAME_TIME`).
const OFF_TLS_GAME_TIME: usize = 0x300;

/// Attention threshold below which `Positional::Move` skips its movement controller.
const POS_LOW_ATTENTION: i32 = 5;
/// Attention threshold below which `Destructible::Move` skips physics body synchronization.
const DESTRUCTIBLE_PHYS_ATTENTION: i32 = 7;
/// Attention threshold below which `Positional::Move` skips its high-attention effect loop.
const POS_EFFECT_ATTENTION: i32 = 9;
/// Heat/timer disabled threshold (`-0.9999`) compared by X4 `Weapon::Move`.
const WEAPON_DISABLED_THRESH: f64 = -0.9999;
/// IEEE-754 bit pattern for `1.0_f32`.
const F32_ONE_BITS: u32 = 0x3f80_0000; // x4_build_table: not an RVA

/// Packed vtable flag: entry has been classified.
const VTF_VALID: u64 = 1 << 0;
/// Packed vtable flag: `vtable[+0x1c08]` unconditionally returns `false`.
const VTF_1C08_FALSE: u64 = 1 << 1;
/// Packed vtable flag: `vtable[+0x1c08]` reads `ModuleMacroData[+0x9b0]`.
const VTF_1C08_MODULE: u64 = 1 << 2;
/// Packed vtable flag: `vtable[+0x1c08]` reads `RoomMacroData[+0x3e2]`.
const VTF_1C08_ROOM: u64 = 1 << 3;
/// Packed vtable flag: `vtable[+0x1c08]` reads `ShipMacroData[+0x142d]`.
const VTF_1C08_SHIP: u64 = 1 << 4;
/// Packed vtable flag: `vtable[+0x19d8]` unconditionally returns `false`.
const VTF_19D8_FALSE: u64 = 1 << 5;
/// Packed vtable flag: `vtable[+0x19d8]` unconditionally returns `true`.
const VTF_19D8_TRUE: u64 = 1 << 6;
/// Packed vtable flag: `vtable[+0x1a58]` returns constant `1.0_f32`.
const VTF_1A58_ONE: u64 = 1 << 7;
/// Packed vtable flag: `vtable[+0x1a58]` is `Weapon` glow getter (`0x81c340` / `0x81c460`).
const VTF_1A58_WEAPON: u64 = 1 << 8;
/// Packed vtable flag: `vtable[+0x1580]` gates physics sync on `attention >= 7`.
const VTF_1580_ATT7: u64 = 1 << 9;
/// Packed vtable flag: `vtable[+0x20b0]` is pure `jmp [vtable+0x1560]` (never touches `animations`).
const VTF_20B0_SIMPLE: u64 = 1 << 10;
/// Mask matching any recognized `vtable[+0x1c08]` navmesh classification.
const VTF_1C08_ANY: u64 = VTF_1C08_FALSE | VTF_1C08_MODULE | VTF_1C08_ROOM | VTF_1C08_SHIP;
/// Bit shift separating vtable tag key from low 16-bit classification flags.
const VTF_KEY_SHIFT: u32 = 16;
/// Bitmask extracting 16-bit classification flags from a cache slot.
const VTF_FLAG_MASK: u64 = 0xffff;
/// Bitmask for canonical 48-bit aligned vtable tag `(vt >> 3)`.
const VTF_KEY_MASK: u64 = 0x1fff_ffff_ffff; // x4_build_table: not an RVA

/// Packed `ShootController` vtable flag: entry has been classified.
const SCF_VALID: u64 = 1 << 0;
/// Packed `ShootController` vtable flag: idle-checkable `MindlessShootController`.
const SCF_MINDLESS: u64 = 1 << 1;
/// Packed `ShootController` vtable flag: `BasicShootController` (`vt[+0xa8]` early-outs on null target).
const SCF_BASIC: u64 = 1 << 2;
/// Packed `ShootController` vtable flag: `LargeTargetShootController` (null-target idle when no anim rig).
const SCF_LARGE_TARGET: u64 = 1 << 3;
/// Packed `ShootController` vtable flag: `MultipleShootController` (`[+0x10] == 0 && [+0xc0] == 0`).
const SCF_MULTIPLE: u64 = 1 << 4;

/// Exact 3-byte x64 sequence `xor al, al; ret`.
const PAT_RET_FALSE: [u8; 3] = [0x32, 0xc0, 0xc3];
/// Exact 3-byte x64 sequence `mov al, 1; ret`.
const PAT_RET_TRUE: [u8; 3] = [0xb0, 0x01, 0xc3];
/// Exact 8-byte prefix of `MacroData` navmesh getter (`sub rsp, 0x28; mov rcx, [rcx+0x60]`).
const PAT_MACRO_HEAD: [u8; 8] = [0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x49, 0x60];
/// Exact 3-byte opcode for `movzx eax, byte ptr [rax + disp32]`.
const PAT_MOVZX_RAX: [u8; 3] = [0x0f, 0xb6, 0x80];
/// Exact 5-byte suffix of `MacroData` navmesh getter (`add rsp, 0x28; ret`).
const PAT_MACRO_TAIL: [u8; 5] = [0x48, 0x83, 0xc4, 0x28, 0xc3];
/// Exact 8-byte prefix of `vtable[+0x1580]` (`sub rsp, 0x28; cmp edx, 7; jl ...`).
const PAT_1580_ATT7: [u8; 8] = [0x48, 0x83, 0xec, 0x28, 0x83, 0xfa, 0x07, 0x7c];
/// Exact 10-byte `Weapon`/`MissileLauncher` `vtable[+0x20b0]` (`mov rax, [rcx]; jmp [rax+0x1560]`).
const PAT_20B0_SIMPLE: [u8; 10] = [0x48, 0x8b, 0x01, 0x48, 0xff, 0xa0, 0x60, 0x15, 0x00, 0x00];
/// Exact 18-byte prologue of `Weapon` glow getter (`0x81c340` / `0x81c460`).
const PAT_WPN_1A58_HEAD: [u8; 18] = [
    0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x83, 0xb9, 0x44, 0x02, 0x00, 0x00, 0x01, 0x48, 0x8b, 0xd9, 0x74,
    0x4f,
];
/// Exact 8-byte scale multiply inside `Weapon` glow getter (`mulss xmm0, [rax + 0x5914]`).
const PAT_WPN_1A58_MUL: [u8; 8] = [0xf3, 0x0f, 0x59, 0x80, 0x14, 0x59, 0x00, 0x00];
/// Exact 11-byte `MindlessShootController` `+0x70` body (`cmp byte [rcx+0xa0], 0; setne al; ret`).
const PAT_SC_MINDLESS_70: [u8; 11] = [0x80, 0xb9, 0xa0, 0x00, 0x00, 0x00, 0x00, 0x0f, 0x95, 0xc0, 0xc3];
/// Exact 11-byte `MindlessShootController` `+0x88` body (`mov qword [rdx], 0; mov rax, rdx; ret`).
const PAT_SC_NULL_TARGET_88: [u8; 11] = [0x48, 0xc7, 0x02, 0x00, 0x00, 0x00, 0x00, 0x48, 0x8b, 0xc2, 0xc3];
/// Exact 11-byte `Basic`/`LargeTarget`/`Multiple` `+0x88` body (`mov rax, [rcx+0x10]; mov [rdx], rax; ...`).
const PAT_SC_TARGET10_88: [u8; 11] = [0x48, 0x8b, 0x41, 0x10, 0x48, 0x89, 0x02, 0x48, 0x8b, 0xc2, 0xc3];
/// Exact 14-byte `MultipleShootController` `+0x90` body (`mov rax, [rcx+0xc0]; mov [rdx], rax; ...`).
const PAT_SC_MULTI_90: [u8; 14] =
    [0x48, 0x8b, 0x81, 0xc0, 0x00, 0x00, 0x00, 0x48, 0x89, 0x02, 0x48, 0x8b, 0xc2, 0xc3];
/// Exact 27-byte `ShootController` `+0x90` forwarder to `+0x88`.
const PAT_SC_FWD_90: [u8; 27] = [
    0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x01, 0x48, 0x8b, 0xda, 0xff, 0x90, 0x88, 0x00, 0x00,
    0x00, 0x48, 0x8b, 0xc3, 0x48, 0x83, 0xc4, 0x20, 0x5b, 0xc3,
];
/// Exact 63-byte prefix of `Basic`/`Mindless` `+0xa8` (`0x7e72b0`) through null-target early-out branch.
const PAT_SC_BASIC_A8_PREFIX: [u8; 63] = [
    0x40, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x48, 0x83, 0xec, 0x68, 0x48, 0x8b, 0x01, 0x4d, 0x8b, 0xe0,
    0x4c, 0x8b, 0x84, 0x24, 0xb0, 0x00, 0x00, 0x00, 0x4c, 0x8b, 0xea, 0x48, 0x8d, 0x94, 0x24, 0x90, 0x00,
    0x00, 0x00, 0x49, 0x8b, 0xf9, 0x48, 0x8b, 0xf1, 0xff, 0x90, 0x88, 0x00, 0x00, 0x00, 0x48, 0x83, 0xbc,
    0x24, 0x90, 0x00, 0x00, 0x00, 0x00, 0x0f, 0x84, 0x61, 0x01, 0x00, 0x00,
];

/// Positional state flag bit: `[obj + 0xa8]` container is null or empty.
pub(super) const PF_A8_EMPTY: u16 = 1 << 0;
/// Positional state flag bit: `[obj + 0xa0]` container is null or empty.
pub(super) const PF_A0_EMPTY: u16 = 1 << 1;
/// Positional state flag bit: `vtable[+0x1c08]` is proven to return `false` (no walkable navmesh).
pub(super) const PF_NAVMESH_NONE: u16 = 1 << 2;
/// Positional state flag bit: `vtable[+0x19d8]` unconditionally returns `false`.
pub(super) const PF_19D8_FALSE: u16 = 1 << 3;
/// Positional state flag bit: `vtable[+0x19d8]` unconditionally returns `true`.
pub(super) const PF_19D8_TRUE: u16 = 1 << 4;
/// Positional state flag bit: `animations` is null or has 3 empty vectors and idempotent glow.
pub(super) const PF_ANIM_DORMANT: u16 = 1 << 5;
/// Positional state flag bit: `animations` rig pointer (`+0x48`) is non-null.
pub(super) const PF_HAS_ANIM_RIG: u16 = 1 << 6;

/// Weapon state flag bit: `Destructible::Move` physics sync skipped (`phys` null or attention < 7).
pub(super) const WF_PHYS_SKIP: u16 = 1 << 0;
/// Weapon state flag bit: `[obj + 0xa8]` container is null or empty.
pub(super) const WF_A8_EMPTY: u16 = 1 << 1;
/// Weapon state flag bit: `[obj + 0xa0]` container is null or empty.
pub(super) const WF_A0_EMPTY: u16 = 1 << 2;
/// Weapon state flag bit: `vtable[+0x1c08]` returns `false` and `vtable[+0x19d8]` is pure.
pub(super) const WF_VTABLE_PURE: u16 = 1 << 3;
/// Weapon state flag bit: `animations` is null or dormant with empty vectors, rested rig, and idempotent glow.
pub(super) const WF_ANIM_DORMANT: u16 = 1 << 4;
/// Weapon state flag bit: non-null `shoot_controller` is a proven-idle AI controller.
pub(super) const WF_SC_IDLE_AI: u16 = 1 << 5;

/// Direct-mapped cache size for `Positional` / `Weapon` vtable classification (256 slots = 2 KB).
const VT_CACHE_LEN: usize = 256;
/// Direct-mapped cache size for `ShootController` vtable classification.
const SC_CACHE_LEN: usize = 32;

/// Lock-free cache of immutable X4 vtable classification bits.
static VTABLE_CACHE: [AtomicU64; VT_CACHE_LEN] = [const { AtomicU64::new(0) }; VT_CACHE_LEN];
/// Lock-free cache of immutable `ShootController` vtable classification bits.
static SC_VTABLE_CACHE: [AtomicU64; SC_CACHE_LEN] = [const { AtomicU64::new(0) }; SC_CACHE_LEN];
/// Address of X4's global config pointer slot decoded from `Weapon::vtable[+0x1a58]` (`0` when unread).
static WEAPON_GLOW_GLOBAL_SLOT: AtomicU64 = AtomicU64::new(0);

/// Total intercepted calls per site (`weapon`, `bullet`, `positional`).
static CALLS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Total Mode 2 fast-path bypasses per site.
static BYPASSED: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];
/// Total Mode 1 shadow-verify checks executed across all sites.
static VERIFY_CHECKED: AtomicU64 = AtomicU64::new(0);
/// Total Mode 1 shadow-verify disagreements recorded across all sites.
static VERIFY_DIFFS: AtomicU64 = AtomicU64::new(0);
/// Per-site Mode 1 shadow-verify disagreements.
static SITE_DIFFS: [AtomicU64; SITES] = [const { AtomicU64::new(0) }; SITES];

/// Live `U::Bullet` fields captured safely before/after `Bullet::UpdateFlight`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BulletSnap {
    /// Authoritative `Component::runtime_id`.
    pub(super) runtime_id: u64,
    /// Owning zone/sector parent pointer (`+0x70`).
    pub(super) parent: u64,
    /// Bullet position words `[x, y, z]` at `+0x150`.
    pub(super) pos_bits: [u32; 3],
    /// Bullet flight-length bits at `+0x264`.
    pub(super) len_264_bits: u32,
    /// Time of the last hit test (`+0x268`).
    pub(super) last_test_time: f64,
    /// Scheduled time of the next hit test (`+0x270`).
    pub(super) next_test_time: f64,
    /// Bullet spawn timestamp (`+0x278`).
    pub(super) start_time: f64,
    /// Cumulative hit count (`+0x280`).
    pub(super) hits: u32,
    /// Source weapon pointer (`+0x2a0`).
    pub(super) source_weapon: u64,
}

/// Live `U::Weapon` fields captured safely before/after `Weapon::Move`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WeaponSnap {
    /// Authoritative `Component::runtime_id`.
    pub(super) runtime_id: u64,
    /// Owning ship/turret parent pointer (`+0x70`).
    pub(super) parent: u64,
    /// Whether the weapon hangs in the universe tree (`+0xd1`).
    pub(super) in_universe: u8,
    /// Component lifecycle/wreck state (`+0x68`, `0` = operational).
    pub(super) state_68: u32,
    /// Attention level (`+0x1ec`).
    pub(super) attention: i32,
    /// Attached movement controller (`+0x200`).
    pub(super) movement_controller: u64,
    /// Attached animations block (`+0x208`).
    pub(super) animations: u64,
    /// Animation glow scalar bits (`[animations + 0x78]`, `0` when null).
    pub(super) anim_glow_bits: u32,
    /// Animation rig rested flag (`[[animations + 0x48] + 0x08]`, `1` when absent).
    pub(super) anim_rig_rested: u8,
    /// Weapon bullet/ammo macro pointer (`+0x2e0`).
    pub(super) bullet_macro: u64,
    /// Weapon flags byte (`+0x30c`).
    pub(super) flags: u8,
    /// Shot-in-progress flag (`+0x30d`).
    pub(super) is_firing: u8,
    /// Pending burst/stop flag (`+0x30e`).
    pub(super) burst_flag: u8,
    /// Last shot timestamp (`+0x310`).
    pub(super) last_shot_time: f64,
    /// Active shoot controller pointer (`+0x318`).
    pub(super) shoot_controller: u64,
    /// Attached `ShootController` primary target pointer (`+0x10`, `0` when null).
    pub(super) sc_target_10: u64,
    /// Attached `ShootController` secondary target runtime id (`+0x18`, `0` when null).
    pub(super) sc_target_18: u64,
    /// Attached `ShootController` burst/charge timer bits (`+0x88`, `0` when null).
    pub(super) sc_timer_88_bits: u64,
    /// Attached `ShootController` burst-complete flag (`+0x90`, `0` when null).
    pub(super) sc_done_90: u8,
    /// Rounds remaining in magazine (`+0x350`).
    pub(super) magazine: u32,
    /// Active aim-tracking flag (`+0x354`).
    pub(super) aim_active_354: u8,
    /// Audited bypass readiness bitmask (`WF_*`).
    pub(super) ready_bits: u16,
}

/// Live `U::Positional` fields captured safely before/after `Positional::Move`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PositionalSnap {
    /// Authoritative `Component::runtime_id`.
    pub(super) runtime_id: u64,
    /// Parent component pointer (`+0x70`).
    pub(super) parent: u64,
    /// Whether the positional hangs in the universe tree (`+0xd1`).
    pub(super) in_universe: u8,
    /// Attention level (`+0x1ec`).
    pub(super) attention: i32,
    /// Component lifecycle/wreck state (`+0x68`, `0` = operational).
    pub(super) state_68: u32,
    /// Attached movement controller (`+0x200`).
    pub(super) movement_controller: u64,
    /// Attached animations block (`+0x208`).
    pub(super) animations: u64,
    /// Animation glow scalar bits (`[animations + 0x78]`, `0` when null).
    pub(super) anim_glow_bits: u32,
    /// Child container pointer (`+0xa0`).
    pub(super) children_a0: u64,
    /// Pending container pointer (`+0xa8`).
    pub(super) pending_a8: u64,
    /// Audited bypass readiness bitmask (`PF_*`).
    pub(super) ready_bits: u16,
}

/// Single-read `O(1)` view of an `Animations` block (`+0x00..+0x80`).
#[derive(Clone, Copy)]
struct AnimState {
    /// Whether all 3 animation vectors (`vec0`, `vec1`, `vec2`) have zero elements (`begin == end`).
    vecs_empty: bool,
    /// Attached turret/rig controller pointer (`+0x48`).
    rig: u64,
    /// Current glow scalar bits (`+0x78`).
    glow: u32,
}

/// Batched single-read view of `Component`/`Positional` header fields (`+0x00..+0xb0`).
#[derive(Clone, Copy)]
struct CompHead {
    /// Component vtable pointer (`+0x00`).
    vt: u64,
    /// Authoritative `Component::runtime_id` (`+0x08`).
    runtime_id: u64,
    /// Component macro pointer (`+0x60`).
    macro_ptr: u64,
    /// Component lifecycle/wreck state (`+0x68`).
    state_68: u32,
    /// Parent component pointer (`+0x70`).
    parent: u64,
    /// Child container pointer (`+0xa0`).
    children_a0: u64,
    /// Pending container pointer (`+0xa8`).
    pending_a8: u64,
}

/// Read `CompHead` (`+0x00..+0xb0`) in one guarded `Address::read` call.
#[inline]
fn read_comp_head(base: Address) -> Option<CompHead> {
    let w = base.offset(OFF_COMP_HEAD).read::<[u64; 22]>()?;
    Some(CompHead {
        vt: w[0],
        runtime_id: w[1],
        macro_ptr: w[12],
        state_68: w[13] as u32,
        parent: w[14],
        children_a0: w[20],
        pending_a8: w[21],
    })
}

/// Read `(attention, movement_controller, animations)` (`+0x1ec..+0x210`) in one guarded `Address::read`.
#[inline]
fn read_att_move_anim(base: Address) -> Option<(i32, u64, u64)> {
    let b = base.offset(OFF_ATT_MOVE_ANIM).read::<[u8; 36]>()?;
    let att = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let mov = u64::from_le_bytes([b[20], b[21], b[22], b[23], b[24], b[25], b[26], b[27]]);
    let anim = u64::from_le_bytes([b[28], b[29], b[30], b[31], b[32], b[33], b[34], b[35]]);
    Some((att, mov, anim))
}

/// Read `Weapon` `(flags, is_firing, burst_flag, last_shot_time, shoot_controller)` in one guarded read.
#[inline]
fn read_weapon_state_30c(base: Address) -> Option<(u8, u8, u8, f64, u64)> {
    let b = base.offset(OFF_WEAPON_STATE_30C).read::<[u8; 20]>()?;
    let last_shot = f64::from_le_bytes([b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11]]);
    let ctrl = u64::from_le_bytes([b[12], b[13], b[14], b[15], b[16], b[17], b[18], b[19]]);
    Some((b[0], b[1], b[2], last_shot, ctrl))
}

/// Hash a 64-bit aligned vtable pointer into a direct-mapped cache index of size `len` (power of 2).
#[inline]
fn vtable_slot(vt: u64, len: usize) -> usize {
    let mixed = (vt >> 3).wrapping_mul(0x9e37_79b9); // x4_build_table: not an RVA
    (mixed as usize) & (len - 1)
}

/// Classify a `vtable[+0x1c08]` entry's first 25 bytes into `VTF_1C08_*` flags.
pub(super) fn classify_f1c08_bytes(code: &[u8; 25]) -> u64 {
    if code[..3] == PAT_RET_FALSE {
        return VTF_1C08_FALSE;
    }
    if code[..8] == PAT_MACRO_HEAD
        && code[8] == 0xe8
        && code[13..16] == PAT_MOVZX_RAX
        && code[20..25] == PAT_MACRO_TAIL
    {
        let disp = u32::from_le_bytes([code[16], code[17], code[18], code[19]]) as usize;
        return match disp {
            OFF_MODULE_NAVMESH => VTF_1C08_MODULE,
            OFF_ROOM_NAVMESH => VTF_1C08_ROOM,
            OFF_SHIP_NAVMESH => VTF_1C08_SHIP,
            _ => 0,
        };
    }
    0
}

/// Classify a `vtable[+0x19d8]` entry's first 3 bytes into `VTF_19D8_*` flags.
pub(super) fn classify_f19d8_bytes(code: &[u8; 3]) -> u64 {
    if *code == PAT_RET_FALSE {
        VTF_19D8_FALSE
    } else if *code == PAT_RET_TRUE {
        VTF_19D8_TRUE
    } else {
        0
    }
}

/// Decode the global config slot address from `Weapon` glow getter (`0x81c340` / `0x81c460`) bytes.
pub(super) fn decode_weapon_1a58_global_slot(fn_addr: u64, code: &[u8; 77]) -> Option<u64> {
    if code[..18] != PAT_WPN_1A58_HEAD
        || code[0x3e..0x41] != [0x48, 0x8b, 0x05]
        || code[0x45..0x4d] != PAT_WPN_1A58_MUL
    {
        return None;
    }
    let disp = i32::from_le_bytes([code[0x41], code[0x42], code[0x43], code[0x44]]) as i64;
    let slot = (fn_addr as i64).wrapping_add(0x45).wrapping_add(disp) as u64;
    (slot != 0).then_some(slot)
}

/// Inspect `vtable[+0x1a58]` for either constant `1.0f` (`0x1538d0`) or `Weapon` glow getter (`0x81c340`).
fn probe_f1a58_flags(fn_addr: u64) -> u64 {
    if fn_addr == 0 {
        return 0;
    }
    let addr = Address::new(fn_addr as usize);
    if let Some(short) = addr.read::<[u8; 9]>()
        && short[..4] == [0xf3, 0x0f, 0x10, 0x05]
        && short[8] == 0xc3
    {
        let disp = i32::from_le_bytes([short[4], short[5], short[6], short[7]]) as i64;
        let target = (fn_addr as i64).wrapping_add(8).wrapping_add(disp) as usize;
        if Address::new(target).read::<u32>() == Some(F32_ONE_BITS) {
            return VTF_1A58_ONE;
        }
        return 0;
    }
    if let Some(code) = addr.read::<[u8; 77]>()
        && let Some(slot) = decode_weapon_1a58_global_slot(fn_addr, &code)
    {
        WEAPON_GLOW_GLOBAL_SLOT.store(slot, Relaxed);
        return VTF_1A58_WEAPON;
    }
    0
}

/// Classify an immutable X4 component vtable and memoize the result in `VTABLE_CACHE`.
fn classify_vtable(vt: u64) -> u64 {
    if vt == 0 || (vt & 7) != 0 {
        return 0;
    }
    let key = (vt >> 3) & VTF_KEY_MASK;
    let idx = vtable_slot(vt, VT_CACHE_LEN);
    let cached = VTABLE_CACHE[idx].load(Relaxed);
    if (cached & VTF_VALID) != 0 && (cached >> VTF_KEY_SHIFT) == key {
        return cached & VTF_FLAG_MASK;
    }
    let vbase = Address::new(vt as usize);
    let mut flags = VTF_VALID;
    if let Some(f1c08) = vbase.offset(VT_SLOT_1C08).read::<u64>()
        && f1c08 != 0
        && let Some(code) = Address::new(f1c08 as usize).read::<[u8; 25]>()
    {
        flags |= classify_f1c08_bytes(&code);
    }
    if let Some(f19d8) = vbase.offset(VT_SLOT_19D8).read::<u64>()
        && f19d8 != 0
        && let Some(code) = Address::new(f19d8 as usize).read::<[u8; 3]>()
    {
        flags |= classify_f19d8_bytes(&code);
    }
    if let Some(f1a58) = vbase.offset(VT_SLOT_1A58).read::<u64>() {
        flags |= probe_f1a58_flags(f1a58);
    }
    if let Some(f1580) = vbase.offset(VT_SLOT_1580).read::<u64>()
        && f1580 != 0
        && Address::new(f1580 as usize).read::<[u8; 8]>() == Some(PAT_1580_ATT7)
    {
        flags |= VTF_1580_ATT7;
    }
    if let Some(f20b0) = vbase.offset(VT_SLOT_20B0).read::<u64>()
        && f20b0 != 0
        && Address::new(f20b0 as usize).read::<[u8; 10]>() == Some(PAT_20B0_SIMPLE)
    {
        flags |= VTF_20B0_SIMPLE;
    }
    VTABLE_CACHE[idx].store((key << VTF_KEY_SHIFT) | flags, Relaxed);
    flags
}

/// Classify `ShootController` vtable stub bytes into `SCF_*` flags (pure helper for unit testing).
pub(super) fn classify_shoot_ctrl_bytes(
    f48: &[u8; 3],
    fe0: &[u8; 3],
    f70: &[u8; 11],
    f88: &[u8; 11],
    f90: &[u8; 27],
    fa8: &[u8; 63],
) -> u64 {
    if *f48 != PAT_RET_FALSE || *fe0 != PAT_RET_FALSE {
        return 0;
    }
    let a8_basic = *fa8 == PAT_SC_BASIC_A8_PREFIX;
    if *f70 == PAT_SC_MINDLESS_70 && *f88 == PAT_SC_NULL_TARGET_88 && *f90 == PAT_SC_FWD_90 && a8_basic {
        return SCF_MINDLESS;
    }
    if f70[..3] == PAT_RET_TRUE && *f88 == PAT_SC_TARGET10_88 {
        if *f90 == PAT_SC_FWD_90 {
            return if a8_basic { SCF_BASIC } else { SCF_LARGE_TARGET };
        }
        if f90[..14] == PAT_SC_MULTI_90 {
            return SCF_MULTIPLE;
        }
    }
    0
}

/// Classify an immutable `ShootController` vtable and memoize the result in `SC_VTABLE_CACHE`.
fn classify_shoot_ctrl_vtable(vt: u64) -> u64 {
    if vt == 0 || (vt & 7) != 0 {
        return 0;
    }
    let key = (vt >> 3) & VTF_KEY_MASK;
    let idx = vtable_slot(vt, SC_CACHE_LEN);
    let cached = SC_VTABLE_CACHE[idx].load(Relaxed);
    if (cached & SCF_VALID) != 0 && (cached >> VTF_KEY_SHIFT) == key {
        return cached & VTF_FLAG_MASK;
    }
    let vbase = Address::new(vt as usize);
    let mut flags = SCF_VALID;
    let probed = (|| {
        let f48 = vbase.offset(SC_VT_SLOT_48).read::<u64>()?;
        let fe0 = vbase.offset(SC_VT_SLOT_E0).read::<u64>()?;
        let f70 = vbase.offset(SC_VT_SLOT_70).read::<u64>()?;
        let f88 = vbase.offset(SC_VT_SLOT_88).read::<u64>()?;
        let f90 = vbase.offset(SC_VT_SLOT_90).read::<u64>()?;
        let fa8 = vbase.offset(SC_VT_SLOT_A8).read::<u64>()?;
        let b48 = Address::new(f48 as usize).read::<[u8; 3]>()?;
        let be0 = Address::new(fe0 as usize).read::<[u8; 3]>()?;
        let b70 = Address::new(f70 as usize).read::<[u8; 11]>()?;
        let b88 = Address::new(f88 as usize).read::<[u8; 11]>()?;
        let b90 = Address::new(f90 as usize).read::<[u8; 27]>()?;
        let ba8 = Address::new(fa8 as usize).read::<[u8; 63]>()?;
        Some(classify_shoot_ctrl_bytes(&b48, &be0, &b70, &b88, &b90, &ba8))
    })();
    if let Some(kind) = probed {
        flags |= kind;
    }
    SC_VTABLE_CACHE[idx].store((key << VTF_KEY_SHIFT) | flags, Relaxed);
    flags
}

/// Return `true` when `Positional`'s `ListIter` container (`+0xa0` / `+0xa8`) is null or empty.
#[inline]
fn container_is_empty(ptr: u64) -> Option<bool> {
    if ptr == 0 {
        return Some(true);
    }
    let buf = Address::new(ptr as usize).offset(0x08).read::<[u8; 28]>()?;
    let begin = u64::from_le_bytes([buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7]]);
    let end = u64::from_le_bytes([buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15]]);
    let count = u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]);
    Some(count == 0 || begin == end)
}

/// Return `true` when `vtable[+0x1c08]` is proven to return `false` for `macro_ptr` (no walkable navmesh).
#[inline]
fn navmesh_is_absent(vt_flags: u64, macro_ptr: u64) -> bool {
    if (vt_flags & VTF_1C08_FALSE) != 0 {
        return true;
    }
    let data_off = if (vt_flags & VTF_1C08_MODULE) != 0 {
        OFF_MODULE_NAVMESH
    } else if (vt_flags & VTF_1C08_ROOM) != 0 {
        OFF_ROOM_NAVMESH
    } else if (vt_flags & VTF_1C08_SHIP) != 0 {
        OFF_SHIP_NAVMESH
    } else {
        return false;
    };
    if macro_ptr == 0 {
        return false;
    }
    let Some(macro_data) = Address::new(macro_ptr as usize).offset(OFF_MACRO_DATA).read::<u64>() else {
        return false;
    };
    if macro_data == 0 {
        return false;
    }
    Address::new(macro_data as usize).offset(data_off).read::<u8>() == Some(0)
}

/// Read an `Animations` block (`+0x00..+0x80`) in one guarded `Address::read` with zero loops.
#[inline]
fn read_anim_state(anim: u64) -> Option<AnimState> {
    let w = Address::new(anim as usize).read::<[u64; 16]>()?;
    let vecs_empty = w[0] == w[1] && w[3] == w[4] && w[6] == w[7];
    Some(AnimState { vecs_empty, rig: w[9], glow: w[15] as u32 })
}

/// Read `BulletData` `(charge_time, heat_threshold)` safely from `bullet_macro (+0x2e0)`.
fn read_bullet_data_limits(bullet_macro: u64) -> Option<(f64, f64)> {
    if bullet_macro == 0 {
        return None;
    }
    let data = Address::new(bullet_macro as usize).offset(OFF_MACRO_DATA).read::<u64>()?;
    if data == 0 {
        return None;
    }
    let db = Address::new(data as usize);
    let charge = db.offset(OFF_BULLET_DATA_CHARGE_460).read::<f64>()?;
    let heat = db.offset(OFF_BULLET_DATA_HEAT_520).read::<f64>()?;
    Some((charge, heat))
}

/// Read X4's global weapon-glow heat multiplier (`f32` at `[global_config + 0x5914]`).
fn read_weapon_glow_scale() -> Option<f32> {
    let slot = WEAPON_GLOW_GLOBAL_SLOT.load(Relaxed);
    if slot == 0 {
        return None;
    }
    let cfg = Address::new(slot as usize).read::<u64>()?;
    if cfg == 0 {
        return None;
    }
    let scale = Address::new(cfg as usize).offset(OFF_WEAPON_GLOW_SCALE).read::<f32>()?;
    scale.is_finite().then_some(scale)
}

/// Compute the exact `f32` bit pattern `Weapon::vtable[+0x1a58]` (`0x81c340`) writes to `[anim + 0x78]`.
fn weapon_expected_glow_bits(
    state_68: u32,
    destructible_244: u32,
    bullet_macro: u64,
    shoot_controller: u64,
    sc_timer_88: Option<f64>,
) -> Option<u32> {
    if state_68 != 0 || destructible_244 == 1 {
        return Some(0);
    }
    let (_, heat_520) = read_bullet_data_limits(bullet_macro)?;
    if heat_520.is_finite() && heat_520 <= WEAPON_DISABLED_THRESH {
        return Some(F32_ONE_BITS);
    }
    let scale = read_weapon_glow_scale()?;
    if shoot_controller == 0 {
        return Some((1.0_f32 * scale).to_bits());
    }
    let timer = sc_timer_88?;
    if timer.is_finite() && timer <= WEAPON_DISABLED_THRESH {
        return Some((0.0_f32 * scale).to_bits());
    }
    None
}

/// Return `true` when `Destructible::Move` (`0x516910`) skips physics sync for `obj`.
#[inline]
fn destructible_phys_skipped(base: Address, vt_flags: u64, phys: [u64; 2]) -> bool {
    if phys[0] == 0 || phys[1] == 0 {
        return true;
    }
    if (vt_flags & VTF_1580_ATT7) == 0 {
        return false;
    }
    let Some(att0) = base.offset(OFF_BUF_ATT_0).read::<i32>() else {
        return false;
    };
    if att0 >= DESTRUCTIBLE_PHYS_ATTENTION {
        return false;
    }
    base.offset(OFF_BUF_ATT_1).read::<i32>().is_some_and(|att1| att1 < DESTRUCTIBLE_PHYS_ATTENTION)
}

/// Return `true` when non-null `ctrl` is a proven-idle AI `ShootController` with zero side effects.
fn shoot_ctrl_is_idle_ai(
    ctrl: u64,
    bullet_macro: u64,
    vt_flags: u64,
    animations: u64,
    anim: Option<AnimState>,
) -> bool {
    // When shoot_controller != 0 and animations != 0, Turret::vtable[+0x20b0] requires vec0 empty (implied by vecs_empty).
    if animations != 0 && (vt_flags & VTF_20B0_SIMPLE) == 0 && !anim.is_some_and(|a| a.vecs_empty) {
        return false;
    }
    let cb = Address::new(ctrl as usize);
    let Some(vt) = cb.offset(OFF_VTABLE).read::<u64>() else {
        return false;
    };
    let sc_flags = classify_shoot_ctrl_vtable(vt);
    let kind = sc_flags & (SCF_MINDLESS | SCF_BASIC | SCF_LARGE_TARGET | SCF_MULTIPLE);
    if kind == 0 {
        return false;
    }
    let has_rig = anim.is_some_and(|a| a.rig != 0);
    if has_rig && (kind & (SCF_MINDLESS | SCF_BASIC)) == 0 {
        return false;
    }
    if cb.offset(OFF_SC_TARGET_18).read::<u64>() != Some(0) {
        return false;
    }
    let Some(done_90) = cb.offset(OFF_SC_DONE_90).read::<u8>() else {
        return false;
    };
    let Some(timer_88) = cb.offset(OFF_SC_TIMER_88).read::<f64>() else {
        return false;
    };
    if done_90 == 0 && !(timer_88.is_finite() && timer_88 <= WEAPON_DISABLED_THRESH) {
        return false;
    }
    let Some((charge, _heat)) = read_bullet_data_limits(bullet_macro) else {
        return false;
    };
    // Non-charging ammo guarantees ShootController charge-update exits before writing [ctrl + 0x38].
    if !(charge.is_finite() && charge <= 0.0) {
        return false;
    }
    if (kind & SCF_MINDLESS) != 0 {
        return cb.offset(OFF_SC_MINDLESS_ACTIVE).read::<u8>() == Some(0);
    }
    if cb.offset(OFF_SC_TARGET_10).read::<u64>() != Some(0) {
        return false;
    }
    if (kind & SCF_MULTIPLE) != 0 {
        return cb.offset(OFF_SC_MULTI_TARGET_C0).read::<u64>() == Some(0);
    }
    true
}

/// Read the calling thread's `(time_ready, game_time)` safely from X4's TLS block.
fn read_tls_game_time() -> Option<(u8, f64)> {
    let block = tls::x4_block();
    if block.is_null() {
        return None;
    }
    let ready = block.offset(OFF_TLS_TIME_READY).read::<u8>()?;
    let now = block.offset(OFF_TLS_GAME_TIME).read::<f64>()?;
    Some((ready, now))
}

/// Read a guarded `BulletSnap` from X4 `U::Bullet` pointer `obj`.
fn read_bullet_snap(obj: usize) -> Option<BulletSnap> {
    if obj == 0 {
        return None;
    }
    let base = Address::new(obj);
    Some(BulletSnap {
        runtime_id: base.offset(OFF_RUNTIME_ID).read::<u64>()?,
        parent: base.offset(OFF_PARENT).read::<u64>()?,
        pos_bits: base.offset(OFF_BULLET_POS).read::<[u32; 3]>()?,
        len_264_bits: base.offset(OFF_BULLET_LEN_264).read::<u32>()?,
        last_test_time: base.offset(OFF_BULLET_LAST_TEST).read::<f64>()?,
        next_test_time: base.offset(OFF_BULLET_NEXT_TEST).read::<f64>()?,
        start_time: base.offset(OFF_BULLET_START_TIME).read::<f64>()?,
        hits: base.offset(OFF_BULLET_HITS).read::<u32>()?,
        source_weapon: base.offset(OFF_BULLET_SRC_WEAPON).read::<u64>()?,
    })
}

/// Read a guarded `WeaponSnap` from X4 `U::Weapon` pointer `obj`.
fn read_weapon_snap(obj: usize) -> Option<WeaponSnap> {
    if obj == 0 {
        return None;
    }
    let base = Address::new(obj);
    let head = read_comp_head(base)?;
    let in_universe = base.offset(OFF_IN_UNIVERSE).read::<u8>()?;
    let (attention, movement_controller, animations) = read_att_move_anim(base)?;
    let destructible_244 = base.offset(OFF_DESTRUCTIBLE_244).read::<u32>()?;
    let phys = base.offset(OFF_PHYS_260).read::<[u64; 2]>()?;
    let bullet_macro = base.offset(OFF_WEAPON_BULLET_MACRO).read::<u64>()?;
    let (flags, is_firing, burst_flag, last_shot_time, shoot_controller) = read_weapon_state_30c(base)?;
    let magazine = base.offset(OFF_WEAPON_MAGAZINE).read::<u32>()?;
    let aim_active_354 = base.offset(OFF_WEAPON_AIM_ACTIVE).read::<u8>()?;

    let (sc_target_10, sc_target_18, sc_timer_88, sc_done_90) = if shoot_controller != 0 {
        let cb = Address::new(shoot_controller as usize);
        (
            cb.offset(OFF_SC_TARGET_10).read::<u64>().unwrap_or(0),
            cb.offset(OFF_SC_TARGET_18).read::<u64>().unwrap_or(0),
            cb.offset(OFF_SC_TIMER_88).read::<f64>(),
            cb.offset(OFF_SC_DONE_90).read::<u8>().unwrap_or(0),
        )
    } else {
        (0, 0, None, 0)
    };

    let vt_flags = classify_vtable(head.vt);
    let mut ready_bits = 0u16;
    if destructible_phys_skipped(base, vt_flags, phys) {
        ready_bits |= WF_PHYS_SKIP;
    }
    if container_is_empty(head.pending_a8) == Some(true) {
        ready_bits |= WF_A8_EMPTY;
    }
    if container_is_empty(head.children_a0) == Some(true) {
        ready_bits |= WF_A0_EMPTY;
    }
    if (vt_flags & VTF_1C08_FALSE) != 0 && (vt_flags & (VTF_19D8_FALSE | VTF_19D8_TRUE)) != 0 {
        ready_bits |= WF_VTABLE_PURE;
    }

    let anim_state = if animations != 0 { read_anim_state(animations) } else { None };
    let mut anim_glow_bits = 0u32;
    let mut anim_rig_rested = 1u8;
    if animations == 0 {
        ready_bits |= WF_ANIM_DORMANT;
    } else if let Some(ast) = anim_state {
        anim_glow_bits = ast.glow;
        let rig_rested = if ast.rig == 0 {
            1u8
        } else {
            Address::new(ast.rig as usize).offset(OFF_ANIM_RIG_RESTED).read::<u8>().unwrap_or(0)
        };
        anim_rig_rested = rig_rested;
        let expected_glow = if (vt_flags & VTF_1A58_WEAPON) != 0 {
            weapon_expected_glow_bits(
                head.state_68,
                destructible_244,
                bullet_macro,
                shoot_controller,
                sc_timer_88,
            )
        } else if (vt_flags & VTF_1A58_ONE) != 0 {
            Some(F32_ONE_BITS)
        } else {
            None
        };
        let effect_skip = head.state_68 != 0
            || (vt_flags & VTF_19D8_FALSE) != 0
            || ast.rig == 0
            || attention < POS_EFFECT_ATTENTION;
        if ast.vecs_empty
            && rig_rested != 0
            && aim_active_354 == 0
            && expected_glow == Some(ast.glow)
            && effect_skip
        {
            ready_bits |= WF_ANIM_DORMANT;
        }
    }

    if shoot_controller != 0
        && is_firing == 0
        && burst_flag == 0
        && shoot_ctrl_is_idle_ai(shoot_controller, bullet_macro, vt_flags, animations, anim_state)
    {
        ready_bits |= WF_SC_IDLE_AI;
    }

    Some(WeaponSnap {
        runtime_id: head.runtime_id,
        parent: head.parent,
        in_universe,
        state_68: head.state_68,
        attention,
        movement_controller,
        animations,
        anim_glow_bits,
        anim_rig_rested,
        bullet_macro,
        flags,
        is_firing,
        burst_flag,
        last_shot_time,
        shoot_controller,
        sc_target_10,
        sc_target_18,
        sc_timer_88_bits: sc_timer_88.map_or(0, f64::to_bits),
        sc_done_90,
        magazine,
        aim_active_354,
        ready_bits,
    })
}

/// Compute the exact `f32` bit pattern `vtable[+0x1a58]` writes for a `Positional` with `animations != 0`.
fn positional_expected_glow_bits(base: Address, vt_flags: u64, state_68: u32) -> Option<u32> {
    if (vt_flags & VTF_1A58_ONE) != 0 {
        return Some(F32_ONE_BITS);
    }
    if (vt_flags & VTF_1A58_WEAPON) != 0 {
        let d244 = base.offset(OFF_DESTRUCTIBLE_244).read::<u32>()?;
        let bullet_macro = base.offset(OFF_WEAPON_BULLET_MACRO).read::<u64>()?;
        let ctrl = base.offset(OFF_WEAPON_SHOOT_CTRL).read::<u64>()?;
        let timer =
            if ctrl != 0 { Address::new(ctrl as usize).offset(OFF_SC_TIMER_88).read::<f64>() } else { None };
        return weapon_expected_glow_bits(state_68, d244, bullet_macro, ctrl, timer);
    }
    None
}

/// Read a guarded `PositionalSnap` from X4 `U::Positional` pointer `obj`.
fn read_positional_snap(obj: usize) -> Option<PositionalSnap> {
    if obj == 0 {
        return None;
    }
    let base = Address::new(obj);
    let head = read_comp_head(base)?;
    let in_universe = base.offset(OFF_IN_UNIVERSE).read::<u8>()?;
    let (attention, movement_controller, animations) = read_att_move_anim(base)?;

    let mut ready_bits = 0u16;
    if container_is_empty(head.pending_a8) == Some(true) {
        ready_bits |= PF_A8_EMPTY;
    }
    if container_is_empty(head.children_a0) == Some(true) {
        ready_bits |= PF_A0_EMPTY;
    }
    let vt_flags = classify_vtable(head.vt);
    if navmesh_is_absent(vt_flags, head.macro_ptr) {
        ready_bits |= PF_NAVMESH_NONE;
    }
    if (vt_flags & VTF_19D8_FALSE) != 0 {
        ready_bits |= PF_19D8_FALSE;
    } else if (vt_flags & VTF_19D8_TRUE) != 0 {
        ready_bits |= PF_19D8_TRUE;
    }

    let mut anim_glow_bits = 0u32;
    if animations == 0 {
        ready_bits |= PF_ANIM_DORMANT;
    } else if let Some(ast) = read_anim_state(animations) {
        anim_glow_bits = ast.glow;
        if ast.rig != 0 {
            ready_bits |= PF_HAS_ANIM_RIG;
        }
        if ast.vecs_empty && positional_expected_glow_bits(base, vt_flags, head.state_68) == Some(ast.glow) {
            ready_bits |= PF_ANIM_DORMANT;
        }
    }

    Some(PositionalSnap {
        runtime_id: head.runtime_id,
        parent: head.parent,
        in_universe,
        attention,
        state_68: head.state_68,
        movement_controller,
        animations,
        anim_glow_bits,
        children_a0: head.children_a0,
        pending_a8: head.pending_a8,
        ready_bits,
    })
}

/// Fast `O(1)` Mode 2 check for `U::Positional::Move` (2 batched reads on fast-reject/leaf paths, zero loops).
fn positional_fast_eligible(obj: usize) -> bool {
    if obj == 0 {
        return false;
    }
    let base = Address::new(obj);
    let Some((attention, movement_controller, animations)) = read_att_move_anim(base) else {
        return false;
    };
    if movement_controller != 0 && attention >= POS_LOW_ATTENTION {
        return false;
    }
    let Some(head) = read_comp_head(base) else {
        return false;
    };
    if head.runtime_id == 0 {
        return false;
    }
    let vt_flags = classify_vtable(head.vt);
    if (vt_flags & VTF_1C08_ANY) == 0 {
        return false;
    }
    if animations != 0 && (vt_flags & (VTF_1A58_ONE | VTF_1A58_WEAPON)) == 0 {
        return false;
    }
    if head.state_68 == 0 && (vt_flags & (VTF_19D8_FALSE | VTF_19D8_TRUE)) == 0 {
        return false;
    }
    if container_is_empty(head.pending_a8) != Some(true) || container_is_empty(head.children_a0) != Some(true)
    {
        return false;
    }
    if !navmesh_is_absent(vt_flags, head.macro_ptr) {
        return false;
    }
    if animations == 0 {
        return true;
    }
    let Some(ast) = read_anim_state(animations) else {
        return false;
    };
    if !ast.vecs_empty {
        return false;
    }
    if positional_expected_glow_bits(base, vt_flags, head.state_68) != Some(ast.glow) {
        return false;
    }
    head.state_68 != 0 || (vt_flags & VTF_19D8_FALSE) != 0 || ast.rig == 0 || attention < POS_EFFECT_ATTENTION
}

/// Fast `O(1)` Mode 2 check for `U::Weapon::Move`: bails in 2 reads on high-attention physics-synced weapons.
fn weapon_fast_eligible(obj: usize) -> bool {
    if obj == 0 {
        return false;
    }
    let base = Address::new(obj);
    // High-attention weapons/turrets hold live Jolt physics sync records (+0x260/+0x268) checked by Destructible::Move.
    let Some(phys) = base.offset(OFF_PHYS_260).read::<[u64; 2]>() else {
        return false;
    };
    if phys[0] != 0 && phys[1] != 0 {
        let Some(att0) = base.offset(OFF_BUF_ATT_0).read::<i32>() else {
            return false;
        };
        if att0 >= DESTRUCTIBLE_PHYS_ATTENTION {
            return false;
        }
        let Some(att1) = base.offset(OFF_BUF_ATT_1).read::<i32>() else {
            return false;
        };
        if att1 >= DESTRUCTIBLE_PHYS_ATTENTION {
            return false;
        }
    }
    let Some((_flags, is_firing, burst_flag, _last_shot, shoot_controller)) = read_weapon_state_30c(base)
    else {
        return false;
    };
    if is_firing != 0 || burst_flag != 0 {
        return false;
    }
    let Some((attention, movement_controller, animations)) = read_att_move_anim(base) else {
        return false;
    };
    if movement_controller != 0 && attention >= POS_LOW_ATTENTION {
        return false;
    }
    let Some(head) = read_comp_head(base) else {
        return false;
    };
    if head.runtime_id == 0 {
        return false;
    }
    let vt_flags = classify_vtable(head.vt);
    if (vt_flags & VTF_1C08_FALSE) == 0 || (vt_flags & (VTF_19D8_FALSE | VTF_19D8_TRUE)) == 0 {
        return false;
    }
    if phys[0] != 0 && phys[1] != 0 && (vt_flags & VTF_1580_ATT7) == 0 {
        return false;
    }
    if container_is_empty(head.pending_a8) != Some(true) || container_is_empty(head.children_a0) != Some(true)
    {
        return false;
    }
    let anim = if animations != 0 {
        let Some(ast) = read_anim_state(animations) else {
            return false;
        };
        if !ast.vecs_empty {
            return false;
        }
        Some(ast)
    } else {
        None
    };
    let mut bullet_macro = 0u64;
    let mut have_bullet = false;
    if shoot_controller != 0 {
        let Some(bm) = base.offset(OFF_WEAPON_BULLET_MACRO).read::<u64>() else {
            return false;
        };
        bullet_macro = bm;
        have_bullet = true;
        if !shoot_ctrl_is_idle_ai(shoot_controller, bullet_macro, vt_flags, animations, anim) {
            return false;
        }
    }
    let Some(ast) = anim else {
        return true;
    };
    if base.offset(OFF_WEAPON_AIM_ACTIVE).read::<u8>() != Some(0) {
        return false;
    }
    if ast.rig != 0
        && Address::new(ast.rig as usize).offset(OFF_ANIM_RIG_RESTED).read::<u8>().unwrap_or(0) == 0
    {
        return false;
    }
    if head.state_68 == 0
        && (vt_flags & VTF_19D8_FALSE) == 0
        && ast.rig != 0
        && attention >= POS_EFFECT_ATTENTION
    {
        return false;
    }
    if (vt_flags & VTF_1A58_ONE) != 0 {
        return ast.glow == F32_ONE_BITS;
    }
    if (vt_flags & VTF_1A58_WEAPON) == 0 {
        return false;
    }
    let Some(d244) = base.offset(OFF_DESTRUCTIBLE_244).read::<u32>() else {
        return false;
    };
    if !have_bullet && head.state_68 == 0 && d244 != 1 {
        let Some(bm) = base.offset(OFF_WEAPON_BULLET_MACRO).read::<u64>() else {
            return false;
        };
        bullet_macro = bm;
    }
    let sc_timer = if shoot_controller != 0 {
        Address::new(shoot_controller as usize).offset(OFF_SC_TIMER_88).read::<f64>()
    } else {
        None
    };
    weapon_expected_glow_bits(head.state_68, d244, bullet_macro, shoot_controller, sc_timer) == Some(ast.glow)
}

/// Return `true` when `U::Bullet::UpdateFlight` takes X4's exact pure early-out (`next_test_time > now` or null parent).
#[inline]
pub(super) fn bullet_bypass_eligible(snap: &BulletSnap, time_ready: u8, game_time: f64) -> bool {
    if snap.runtime_id == 0 || time_ready == 0 || !game_time.is_finite() || game_time <= 0.0 {
        return false;
    }
    (snap.next_test_time.is_finite() && snap.next_test_time > game_time) || snap.parent == 0
}

/// Return `true` when `U::Weapon::Move` (including in-universe operational weapons/turrets) is a proven pure no-op.
#[inline]
pub(super) fn weapon_bypass_eligible(snap: &WeaponSnap) -> bool {
    let required = WF_PHYS_SKIP | WF_A8_EMPTY | WF_A0_EMPTY | WF_VTABLE_PURE | WF_ANIM_DORMANT;
    let ctrl_idle = snap.shoot_controller == 0 || (snap.ready_bits & WF_SC_IDLE_AI) != 0;
    snap.runtime_id != 0
        && snap.is_firing == 0
        && snap.burst_flag == 0
        && ctrl_idle
        && (snap.movement_controller == 0 || snap.attention < POS_LOW_ATTENTION)
        && (snap.ready_bits & required) == required
}

/// Return `true` when `U::Positional::Move` (including in-universe operational positionals) is a proven pure no-op.
#[inline]
pub(super) fn positional_bypass_eligible(snap: &PositionalSnap) -> bool {
    let required = PF_A8_EMPTY | PF_A0_EMPTY | PF_NAVMESH_NONE | PF_ANIM_DORMANT;
    let effect_skip = snap.state_68 != 0
        || (snap.ready_bits & PF_19D8_FALSE) != 0
        || ((snap.ready_bits & PF_19D8_TRUE) != 0
            && ((snap.ready_bits & PF_HAS_ANIM_RIG) == 0 || snap.attention < POS_EFFECT_ATTENTION));
    snap.runtime_id != 0
        && (snap.movement_controller == 0 || snap.attention < POS_LOW_ATTENTION)
        && (snap.ready_bits & required) == required
        && effect_skip
}

/// Verify bit-exact equality of all tracked `BulletSnap` fields before and after `original`.
#[inline]
pub(super) fn bullet_verify_unchanged(before: &BulletSnap, after: &BulletSnap) -> bool {
    before.runtime_id == after.runtime_id
        && before.parent == after.parent
        && before.pos_bits == after.pos_bits
        && before.len_264_bits == after.len_264_bits
        && before.last_test_time.to_bits() == after.last_test_time.to_bits()
        && before.next_test_time.to_bits() == after.next_test_time.to_bits()
        && before.start_time.to_bits() == after.start_time.to_bits()
        && before.hits == after.hits
        && before.source_weapon == after.source_weapon
}

/// Verify bit-exact equality of all tracked `WeaponSnap` fields before and after `original`.
#[inline]
pub(super) fn weapon_verify_unchanged(before: &WeaponSnap, after: &WeaponSnap) -> bool {
    before.runtime_id == after.runtime_id
        && before.parent == after.parent
        && before.state_68 == after.state_68
        && before.attention == after.attention
        && before.movement_controller == after.movement_controller
        && before.animations == after.animations
        && before.anim_glow_bits == after.anim_glow_bits
        && before.anim_rig_rested == after.anim_rig_rested
        && before.bullet_macro == after.bullet_macro
        && before.flags == after.flags
        && before.is_firing == after.is_firing
        && before.burst_flag == after.burst_flag
        && before.last_shot_time.to_bits() == after.last_shot_time.to_bits()
        && before.shoot_controller == after.shoot_controller
        && before.sc_target_10 == after.sc_target_10
        && before.sc_target_18 == after.sc_target_18
        && before.sc_timer_88_bits == after.sc_timer_88_bits
        && before.sc_done_90 == after.sc_done_90
        && before.magazine == after.magazine
        && before.aim_active_354 == after.aim_active_354
}

/// Verify bit-exact equality of all tracked `PositionalSnap` fields before and after `original`.
#[inline]
pub(super) fn positional_verify_unchanged(before: &PositionalSnap, after: &PositionalSnap) -> bool {
    before.runtime_id == after.runtime_id
        && before.parent == after.parent
        && before.state_68 == after.state_68
        && before.attention == after.attention
        && before.movement_controller == after.movement_controller
        && before.animations == after.animations
        && before.anim_glow_bits == after.anim_glow_bits
        && before.children_a0 == after.children_a0
        && before.pending_a8 == after.pending_a8
}

/// Record one Mode 1 shadow-verify comparison for site `i`.
pub(super) fn record_verify(i: usize, matched: bool) {
    VERIFY_CHECKED.fetch_add(1, Relaxed);
    if !matched {
        VERIFY_DIFFS.fetch_add(1, Relaxed);
        if let Some(slot) = SITE_DIFFS.get(i) {
            slot.fetch_add(1, Relaxed);
        }
    }
}

/// Hook entry for `U::Weapon::Move` (`0x8132d0` / `0x8133f0`).
extern "C" fn weapon_move_hook(obj: usize) {
    let original = sites::original(IDX_WEAPON_MOVE);
    let mode = super::mode_now();
    if mode == 0 {
        original(obj);
        return;
    }
    CALLS[IDX_WEAPON_MOVE].fetch_add(1, Relaxed);
    if mode == 2 {
        if weapon_fast_eligible(obj) {
            BYPASSED[IDX_WEAPON_MOVE].fetch_add(1, Relaxed);
            return;
        }
        original(obj);
        return;
    }
    let Some(before) = read_weapon_snap(obj) else {
        original(obj);
        return;
    };
    let eligible = weapon_bypass_eligible(&before);
    original(obj);
    if mode == 1
        && eligible
        && let Some(after) = read_weapon_snap(obj)
    {
        record_verify(IDX_WEAPON_MOVE, weapon_verify_unchanged(&before, &after));
    }
}

/// Hook entry for `U::Bullet::UpdateFlight` (`0xd4f240` / `0xd4f360`).
extern "C" fn bullet_update_flight_hook(obj: usize) {
    let original = sites::original(IDX_BULLET_UPDATE_FLIGHT);
    let mode = super::mode_now();
    if mode == 0 {
        original(obj);
        return;
    }
    CALLS[IDX_BULLET_UPDATE_FLIGHT].fetch_add(1, Relaxed);
    let Some((ready, now)) = read_tls_game_time() else {
        original(obj);
        return;
    };
    if mode == 2 {
        if obj != 0 && ready != 0 && now.is_finite() && now > 0.0 {
            let base = Address::new(obj);
            let skip = base.offset(OFF_RUNTIME_ID).read::<u64>().is_some_and(|id| id != 0)
                && (base
                    .offset(OFF_BULLET_NEXT_TEST)
                    .read::<f64>()
                    .is_some_and(|t| t.is_finite() && t > now)
                    || base.offset(OFF_PARENT).read::<u64>() == Some(0));
            if skip {
                BYPASSED[IDX_BULLET_UPDATE_FLIGHT].fetch_add(1, Relaxed);
                return;
            }
        }
        original(obj);
        return;
    }
    let Some(before) = read_bullet_snap(obj) else {
        original(obj);
        return;
    };
    let eligible = bullet_bypass_eligible(&before, ready, now);
    original(obj);
    if mode == 1
        && eligible
        && let Some(after) = read_bullet_snap(obj)
    {
        record_verify(IDX_BULLET_UPDATE_FLIGHT, bullet_verify_unchanged(&before, &after));
    }
}

/// Hook entry for `U::Positional::Move` (`0x748120` / `0x748240`).
extern "C" fn positional_move_hook(obj: usize) {
    let original = sites::original(IDX_POSITIONAL_MOVE);
    let mode = super::mode_now();
    if mode == 0 {
        original(obj);
        return;
    }
    CALLS[IDX_POSITIONAL_MOVE].fetch_add(1, Relaxed);
    if mode == 2 {
        if positional_fast_eligible(obj) {
            BYPASSED[IDX_POSITIONAL_MOVE].fetch_add(1, Relaxed);
            return;
        }
        original(obj);
        return;
    }
    let Some(before) = read_positional_snap(obj) else {
        original(obj);
        return;
    };
    let eligible = positional_bypass_eligible(&before);
    original(obj);
    if mode == 1
        && eligible
        && let Some(after) = read_positional_snap(obj)
    {
        record_verify(IDX_POSITIONAL_MOVE, positional_verify_unchanged(&before, &after));
    }
}

/// Return the typed `Code` pointer for bypass site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    match i {
        IDX_WEAPON_MOVE => Some(Code::of::<MoveFn>(weapon_move_hook)),
        IDX_BULLET_UPDATE_FLIGHT => Some(Code::of::<MoveFn>(bullet_update_flight_hook)),
        IDX_POSITIONAL_MOVE => Some(Code::of::<MoveFn>(positional_move_hook)),
        _ => None,
    }
}

/// Reset all bypass, shadow-verify, and vtable-classification caches at gate stop or test teardown.
pub(super) fn reset() {
    for c in &CALLS {
        c.store(0, Relaxed);
    }
    for b in &BYPASSED {
        b.store(0, Relaxed);
    }
    VERIFY_CHECKED.store(0, Relaxed);
    VERIFY_DIFFS.store(0, Relaxed);
    for d in &SITE_DIFFS {
        d.store(0, Relaxed);
    }
    for v in &VTABLE_CACHE {
        v.store(0, Relaxed);
    }
    for s in &SC_VTABLE_CACHE {
        s.store(0, Relaxed);
    }
    WEAPON_GLOW_GLOBAL_SLOT.store(0, Relaxed);
}

/// Return intercepted call count for site `i`.
pub(super) fn site_calls(i: usize) -> u64 {
    CALLS.get(i).map_or(0, |c| c.load(Relaxed))
}

/// Return Mode 2 fast-path bypass count for site `i`.
pub(super) fn site_bypassed(i: usize) -> u64 {
    BYPASSED.get(i).map_or(0, |c| c.load(Relaxed))
}

/// Return cumulative Mode 2 fast-path bypasses across all 3 sites.
pub(super) fn bypassed_total() -> u64 {
    BYPASSED.iter().map(|c| c.load(Relaxed)).sum()
}

/// Return cumulative Mode 1 shadow-verify comparisons executed (`m2b_v_checked`).
pub(super) fn verify_checked() -> u64 {
    VERIFY_CHECKED.load(Relaxed)
}

/// Return cumulative Mode 1 shadow-verify disagreements recorded (`m2b_v_diffs`).
pub(super) fn verify_diffs() -> u64 {
    VERIFY_DIFFS.load(Relaxed)
}
