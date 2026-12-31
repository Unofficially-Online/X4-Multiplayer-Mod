//! Bit-identical Rust fast path for `cheap == 1` linear-model `navigation_agent.update` calls
//! (verified against X4.exe build 634655 `0x140e8f370` and 9.00 canonical `0xe8f250`).
//!
//! Eliminates cross-NUMA `lock xadd` refcount bounces on the shared Sector/Zone context object,
//! indirect vcalls, SEH frames, 30-slot fixture scans, `ThreadContext::clear`, RNG hashing, and
//! hint/dock FFI on solo and formation linear-model ships whose update is purely a double-buffered
//! state copy (plus X4's verified `UpdateFormationState` for formation leaders/members).
use core::ffi::c_void;
use core::sync::atomic::{AtomicU8, AtomicUsize};

use x4::data::{
    component, linear_flight_control_model, navigation_agent, pathing_manager, universe_id, universe_id_map,
    universe_id_map_bucket,
};
use x4::guard::{self, Filter};
use x4::{Address, Ordering, image, net, perf_hooks};

use super::super::agent::{FIXTURE_SLOTS, fixture_agents};
use super::c_api;
use super::state::STATE;
use crate::perf::pipe_far;

/// X4's `NavigationAgent::UpdateFormationState(agent, time)` (`0x140e954d0` / `0xe953b0`).
pub type UpdateFormationStateFn = extern "C" fn(*mut c_void, f64);

/// Number of distinct per-guard fallback buckets reported in `fc_fb=`.
pub const FAST_CHEAP_GUARDS: usize = 9;
/// Guard 0: fixture ship (`agent_update` fixture tracking).
pub const FB_FIXTURE: usize = 0;
/// Guard 1: dock-flagged task (`pdock_flag[i] != 0`).
pub const FB_DOCK: usize = 1;
/// Guard 2: null or non-`LinearFlightControlModel` flight model.
pub const FB_MODEL: usize = 2;
/// Guard 3: formation leader/member when `UpdateFormationState` is unavailable.
pub const FB_FORMATION: usize = 3;
/// Guard 4: pending write transition, `+0xf7a`, `+0x6a0`, or `+0xf48` non-zero.
pub const FB_AUX: usize = 4;
/// Guard 5: read formation-bank pending event bytes (`+0x5b..+0x5c`) non-zero.
pub const FB_FBANK: usize = 5;
/// Guard 6: `|*(f32*)(agent + 0xf34)| >= 1e-4`.
pub const FB_F34: usize = 6;
/// Guard 7: active waypoint expired or pending waypoint immediate wake.
pub const FB_WAYPOINT: usize = 7;
/// Guard 8: context ID zero, `AutoIDMap` miss, or component not live / refcount < 2.
pub const FB_CONTEXT: usize = 8;

/// Outcome of `try_fast_cheap_linear`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FastCheapOutcome {
    /// Solo linear-model ship handled fully in Rust.
    HitSolo,
    /// Formation leader/member handled in Rust + X4's verified `UpdateFormationState`.
    HitFormation,
    /// Fell back cleanly without mutating `agent`, tagged with guard index `FB_*`.
    Fallback(usize),
}

/// Direct-mapped per-worker L1 cache of validated Sector/Zone context runtime IDs (`128 * 8 = 1 KiB`).
///
/// During `PHASE_GROUPS`, world mutations are locked out (`component_view_cache::READERS` held, commands
/// deferred to `COMMAND_QUEUE`), so any context component verified live with `ref_count >= 4` stays live
/// for the entire ~1 ms pass. Caching validated IDs eliminates repeated `AutoIDMap` pointer chases and
/// MESI cache-line snoops against fallback workers executing `lock xadd` on the same Sector/Zone refcount.
pub(crate) struct ContextCache {
    /// The IDs, each in the slot its address gives.
    ids: [u64; CTX_CACHE_LEN],
}

/// Number of slots in `ContextCache` (power of two; covers ~100 active X4 sectors in 1 KiB of L1d).
const CTX_CACHE_LEN: usize = 128;
/// Index mask for `ContextCache`.
const CTX_CACHE_MASK: usize = CTX_CACHE_LEN - 1;
/// Minimum component refcount required to populate `ContextCache` (conservatively above `COMPONENT_REF_COUNT_MIN`).
const CTX_CACHE_MIN_REFCOUNT: i32 = 4;

impl ContextCache {
    /// Empty per-worker cache (zeroed once at the start of `work()`).
    #[inline]
    pub const fn new() -> Self {
        Self { ids: [0; CTX_CACHE_LEN] }
    }

    /// Direct-mapped slot index for a non-zero `UniverseID`.
    #[inline]
    fn slot(context_id: u64) -> usize {
        let lo = context_id as usize;
        (lo ^ (lo >> 7)) & CTX_CACHE_MASK
    }

    /// True if `context_id` was already validated live during this pass on this worker.
    #[inline]
    pub fn contains(&self, context_id: u64) -> bool {
        self.ids[Self::slot(context_id)] == context_id
    }

    /// Record a validated live `context_id` in this worker's L1 cache.
    #[inline]
    pub fn insert(&mut self, context_id: u64) {
        self.ids[Self::slot(context_id)] = context_id;
    }
}

/// Offset of the `cheap == 1` `UpdateFormationState` call sequence inside `navigation_agent.update`.
const UPDATE_FORM_WINDOW_OFF: usize = 0xe2f;
/// Length of the verified instruction window around `call UpdateFormationState` (`+0xe2f..+0xe4c`).
const UPDATE_FORM_WINDOW_LEN: usize = 0x1d;
/// Length of the verified `UpdateFormationState` prologue (`push rbx; sub rsp, 0x20; mov eax, [rip+W]`).
const UPDATE_FORM_PROLOGUE_LEN: usize = 12;

/// Cached verified `UpdateFormationState` address: `0` unprobed, `1` unavailable, `> 1` fn address.
static UPDATE_FORM_FN_CACHE: AtomicUsize = AtomicUsize::new(0);

/// Verify the `cheap == 1` `call UpdateFormationState` window in `navigation_agent.update` and its prologue
/// against `write_bank_addr`, returning the target address when every opcode and global reference matches.
pub(super) fn verify_update_formation_bytes(
    window: &[u8; UPDATE_FORM_WINDOW_LEN],
    window_addr: usize,
    read_target_prologue: impl FnOnce(usize) -> Option<[u8; UPDATE_FORM_PROLOGUE_LEN]>,
    write_bank_addr: usize,
) -> Option<usize> {
    // +0xe2f: mov rcx, r13; call can_cheap
    if window[0..4] != [0x49, 0x8b, 0xcd, 0xe8] {
        return None;
    }
    // +0xe37..+0xe46: test al, al; je +0x15; test bl, bl; je +0x11; movaps xmm1, xmm9; mov rcx, r13; call rel32
    const EXPECTED_MID: [u8; 16] =
        [0x84, 0xc0, 0x74, 0x15, 0x84, 0xdb, 0x74, 0x11, 0x41, 0x0f, 0x28, 0xc9, 0x49, 0x8b, 0xcd, 0xe8];
    if window[8..24] != EXPECTED_MID || window[28] != 0xe9 {
        return None;
    }
    let rel = i32::from_le_bytes([window[24], window[25], window[26], window[27]]);
    let call_end = window_addr.wrapping_add(28);
    let target = call_end.wrapping_add(rel as isize as usize);
    let prologue = read_target_prologue(target)?;
    // 40 53 48 83 ec 20 8b 05 <rel32_w>: push rbx; sub rsp, 0x20; mov eax, [rip + STATE_BUFFER_INDEX_WRITE]
    if prologue[0..8] != [0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x8b, 0x05] {
        return None;
    }
    let rel_w = i32::from_le_bytes([prologue[8], prologue[9], prologue[10], prologue[11]]);
    let resolved_w = target.wrapping_add(12).wrapping_add(rel_w as isize as usize);
    if resolved_w != write_bank_addr {
        return None;
    }
    Some(target)
}

/// Resolve and cache X4's `UpdateFormationState(agent, time)` from `navigation_agent.update` (Windows x64 only).
fn resolve_update_formation_state() -> Option<UpdateFormationStateFn> {
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        None
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let cached = UPDATE_FORM_FN_CACHE.load(Ordering::Relaxed);
        if cached != 0 {
            return (cached > 1).then(|| Address::new(cached).as_c_fn::<UpdateFormationStateFn>()).flatten();
        }
        let update_entry = navigation_agent::function::UPDATE.entry();
        let write_bank_addr = image::address(pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva).value();
        let window_addr = update_entry.offset(UPDATE_FORM_WINDOW_OFF);
        let mut window = [0u8; UPDATE_FORM_WINDOW_LEN];
        let resolved = if !update_entry.is_null() && window_addr.read_slice(&mut window) {
            verify_update_formation_bytes(
                &window,
                window_addr.value(),
                |target| {
                    let mut prologue = [0u8; UPDATE_FORM_PROLOGUE_LEN];
                    Address::new(target).read_slice(&mut prologue).then_some(prologue)
                },
                write_bank_addr,
            )
        } else {
            None
        };
        let store_val = resolved.filter(|&a| a > 1).unwrap_or(1);
        UPDATE_FORM_FN_CACHE.store(store_val, Ordering::Relaxed);
        (store_val > 1).then(|| Address::new(store_val).as_c_fn::<UpdateFormationStateFn>()).flatten()
    }
}

/// Bytes per `NavigationAgent` pathing-state bank (`0x1a0`).
const STATE_BANK_SIZE: usize = navigation_agent::proposed::STATE_BANK_SIZE as usize;
/// Bytes per `NavigationAgent` formation-state bank (`0x60`).
const FORMATION_BANK_SIZE: usize = 0x60;
/// Bytes per `NavigationAgent` transition bank (`0x10`).
const TRANSITION_BANK_SIZE: usize = 0x10;

/// Agent field checked zero before entering the fast path (`+0x6a0`).
pub(crate) const AGENT_FIELD_6A0: usize = 0x6a0;
/// Agent active path vector end pointer (`+0x6b0`).
const AGENT_PATH_FIRST_END: usize = navigation_agent::PATH_FIRST + size_of::<usize>();
/// Agent pending path vector end pointer (`+0x6c8`).
const AGENT_PATH_PENDING_END: usize = navigation_agent::PATH_PENDING + size_of::<usize>();
/// Waypoint expiry timestamp (`f64` at waypoint `+0x80`).
const WAYPOINT_EXPIRY_OFF: usize = 0x80;
/// Pending waypoint immediate-wake flag (`u8` at pending waypoint `+0x79`).
const PENDING_WP_FLAG_OFF: usize = 0x79;
/// Agent current context runtime ID (`u64` at `+0xef8`).
pub(crate) const AGENT_CONTEXT_ID: usize = 0xef8;
/// Agent formation parent pointer (`usize` at `+0xf18`).
pub(crate) const AGENT_FORMATION_PARENT: usize = 0xf18;
/// Agent pending formation event bytes (`u16` at `+0xf30`).
pub(crate) const AGENT_PENDING_EVENTS: usize = 0xf30;
/// Agent float checked against `1e-4` (`f32` at `+0xf34`).
const AGENT_FIELD_F34: usize = 0xf34;
/// Agent field checked zero before entering the fast path (`u64` at `+0xf48`).
const AGENT_FIELD_F48: usize = 0xf48;
/// Agent field checked zero when pending waypoints are non-empty (`u64` at `+0xf60`).
const AGENT_FIELD_F60: usize = 0xf60;
/// Agent byte flag checked zero before entering the fast path (`u8` at `+0xf7a`).
pub(crate) const AGENT_FLAG_F7A: usize = 0xf7a;

/// Pathing-state bank offset for context runtime ID (`+0xb0`).
pub(crate) const STATE_CONTEXT_ID_OFF: usize = 0xb0;
/// Pathing-state bank offset for target/state flag (`+0xb8`).
pub(crate) const STATE_TARGET_FLAG_OFF: usize = 0xb8;
/// Pathing-state bank offset for status word (`+0xc8`, `+0xb98` in bank 0).
pub(crate) const STATE_STATUS_OFF: usize = 0xc8;
/// Pathing-state bank offset for validity word (`+0xcc`, `+0xb9c` in bank 0).
pub(crate) const STATE_VALID_OFF: usize = 0xcc;
/// Pathing-state bank offset for paired byte flags (`+0x159`, `+0xc29` in bank 0).
pub(crate) const STATE_PAIR_C29_OFF: usize = 0x159;

/// Formation-bank offset for flag cleared on cheap update (`+0x5a`).
pub(crate) const FBANK_FLAG_5A_OFF: usize = 0x5a;
/// Formation-bank offset for pending event byte pair (`+0x5b`, `+0xe6b..+0xe6c` in bank 0).
pub(crate) const FBANK_EVENTS_5B_OFF: usize = 0x5b;

/// Live component reference state expected in `Component + 0x44`.
const COMPONENT_REF_STATE_LIVE: u32 = 2;
/// Minimum component refcount (`Component + 0x40`) required to skip `lock xadd` safely.
const COMPONENT_REF_COUNT_MIN: i32 = 2;
/// Threshold matched against `|*(f32*)(agent + 0xf34)|` (`comiss` + `jb`).
const SPEED_THRESHOLD: f32 = 1e-4;
/// Sentinel above which a waypoint expiry timestamp is compared against pass `time`.
const EXPIRY_SENTINEL: f64 = -0.9999;

/// Cached `X4MP_FAST_CHEAP_LINEAR` switch: `0` unread, `1` disabled (default on stable), `2` enabled (`"1"`).
static FAST_CHEAP_ENV: AtomicU8 = AtomicU8::new(0);

/// Return `false` only when `X4MP_FAST_CHEAP_LINEAR=0` is explicitly set in the process environment (experimental default ON).
#[inline]
fn fast_cheap_env_enabled() -> bool {
    let cached = FAST_CHEAP_ENV.load(Ordering::Relaxed);
    if cached != 0 {
        return cached == 2;
    }
    let mut buf = [0u8; 4];
    let len = net::environment_variable(c"X4MP_FAST_CHEAP_LINEAR", &mut buf);
    let disabled = len == 1 && buf[0] == b'0';
    let val = if disabled { 1 } else { 2 };
    FAST_CHEAP_ENV.store(val, Ordering::Relaxed);
    val == 2
}

/// Pass-invariant state hoisted once per worker `work()` for the `cheap == 1` linear-model fast path.
#[derive(Clone, Copy)]
pub(crate) struct FastCheapCtx {
    /// Whether all pass-level guards passed and the fast path may execute.
    pub enabled: bool,
    /// Offset of the read pathing-state bank (`0xad0 + R * 0x1a0`).
    pub read_state_off: usize,
    /// Offset of the write pathing-state bank (`0xad0 + W * 0x1a0`).
    pub write_state_off: usize,
    /// Offset of the read formation bank (`0xe10 + R * 0x60`).
    pub read_fbank_off: usize,
    /// Offset of the write formation bank (`0xe10 + W * 0x60`).
    pub write_fbank_off: usize,
    /// Offset of the write transition slot (`0xed0 + W * 0x10`).
    pub write_trans_off: usize,
    /// X4's `AutoIDMap<UniverseID>` instance (`universe_id::global::MAP`).
    pub id_map: Address,
    /// Address of `U::Path::LinearFlightControlModel`'s vftable in the running image.
    pub linear_vtable: usize,
    /// Compacted list of non-null fixture ship `NavigationAgent` addresses.
    pub fixture_agents: [usize; FIXTURE_SLOTS],
    /// Number of valid entries in `fixture_agents`.
    pub fixture_count: usize,
    /// Runtime-verified X4 `NavigationAgent::UpdateFormationState(agent, time)` for formation ships.
    pub update_formation_state: Option<UpdateFormationStateFn>,
    /// X4MP_PIPE_FAR: what a formation update wrote is remembered (`perf::pipe_far::memo`, by the ship's Agent).
    pub remember: bool,
}

impl FastCheapCtx {
    /// Disabled fast-path context (all tasks fall back to `(ctx.update)(...)`).
    pub const DISABLED: Self = Self {
        enabled: false,
        read_state_off: 0,
        write_state_off: 0,
        read_fbank_off: 0,
        write_fbank_off: 0,
        write_trans_off: 0,
        id_map: Address::NULL,
        linear_vtable: 0,
        fixture_agents: [0; FIXTURE_SLOTS],
        fixture_count: 0,
        update_formation_state: None,
        remember: false,
    };

    /// Capture all pass-level guards once per worker before claiming groups.
    pub fn capture() -> Self {
        if STATE.tests.agent.get().is_some()
            || perf_hooks::m2_own_path_mode() != 2
            || !fast_cheap_env_enabled()
            || c_api::lean_mode() == 2
        {
            return Self::DISABLED;
        }
        if image::base().is_null()
            || !image::mapped(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva)
            || !image::mapped(pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva)
            || !image::mapped(universe_id::global::MAP.rva)
            || !image::mapped(linear_flight_control_model::global::VTABLE.rva)
        {
            return Self::DISABLED;
        }
        let bank_read = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ);
        let bank_write = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_WRITE);
        let id_map = image::load_global(&universe_id::global::MAP);
        let linear_vtable = image::address(linear_flight_control_model::global::VTABLE.rva).value();
        let mut fixtures = [0usize; FIXTURE_SLOTS];
        let fixture_count = fixture_agents(&mut fixtures);
        let mut ctx = Self::from_parts(bank_read, bank_write, id_map, linear_vtable, fixtures, fixture_count);
        if ctx.enabled {
            ctx.update_formation_state = resolve_update_formation_state();
            ctx.remember = pipe_far::pass_mode() != 0;
        }
        ctx
    }

    /// Construct a `FastCheapCtx` from explicit bank indices, globals, and fixture agents.
    pub fn from_parts(
        bank_read: u32,
        bank_write: u32,
        id_map: Address,
        linear_vtable: usize,
        fixtures: [usize; FIXTURE_SLOTS],
        fixture_count: usize,
    ) -> Self {
        if bank_read > 1
            || bank_write > 1
            || bank_read == bank_write
            || id_map.is_null()
            || linear_vtable == 0
        {
            return Self::DISABLED;
        }
        let r = bank_read as usize;
        let w = bank_write as usize;
        Self {
            enabled: true,
            read_state_off: navigation_agent::STATE_BANKS + r * STATE_BANK_SIZE,
            write_state_off: navigation_agent::STATE_BANKS + w * STATE_BANK_SIZE,
            read_fbank_off: navigation_agent::FORMATION_BANKS + r * FORMATION_BANK_SIZE,
            write_fbank_off: navigation_agent::FORMATION_BANKS + w * FORMATION_BANK_SIZE,
            write_trans_off: navigation_agent::TRANSITIONS + w * TRANSITION_BANK_SIZE,
            id_map,
            linear_vtable,
            fixture_agents: fixtures,
            fixture_count: fixture_count.min(FIXTURE_SLOTS),
            update_formation_state: None,
            remember: false,
        }
    }
}

/// Pure read-only mirror of X4's `AutoIDMap::Find` (`0x1400ced70`) without locks or refcount atomics.
#[inline]
pub(super) fn id_map_lookup_readonly(id_map: Address, id: u64, required_flags: u32) -> Option<Address> {
    if id_map.is_null() || id == 0 || (id >> universe_id::proposed::BITS) != 0 {
        return None;
    }
    let slot = (id as u32) & universe_id::INDEX_MASK;
    if slot == 0 {
        return None;
    }
    let index = slot - 1;
    let block_idx = index >> universe_id_map::proposed::BLOCK_SHIFT;
    if block_idx >= universe_id_map::proposed::BLOCK_COUNT {
        return None;
    }
    let block = id_map
        .offset(universe_id_map::proposed::BLOCKS + block_idx as usize * size_of::<Address>())
        .load_plain::<Address>();
    if block.is_null() {
        return None;
    }
    let local = index & universe_id_map::proposed::BLOCK_SLOT_MASK;
    let bucket_idx = local / universe_id_map::proposed::ENTRIES_PER_BUCKET;
    let entry = local % universe_id_map::proposed::ENTRIES_PER_BUCKET;
    let bucket = block.offset(bucket_idx as usize * universe_id_map_bucket::proposed::SIZE as usize);
    let flags = bucket.offset(universe_id_map_bucket::proposed::FLAGS).load_plain::<u32>();
    let shift = universe_id_map_bucket::proposed::FLAGS_FIRST_BIT
        + universe_id_map_bucket::proposed::FLAG_BITS * entry;
    let nibble = (flags >> shift) & 0xf;
    let want = 1u32 | required_flags;
    if (nibble & want) != want {
        return None;
    }
    let gen_stored = bucket
        .offset(universe_id_map_bucket::proposed::GENERATIONS + entry as usize * size_of::<u16>())
        .load_plain::<u16>();
    let gen_wanted =
        (((id >> universe_id::proposed::GENERATION_SHIFT) as u32) & universe_id_map::GENERATION_MASK) as u16;
    if gen_stored != gen_wanted {
        return None;
    }
    let obj = bucket.offset(entry as usize * size_of::<Address>()).load_plain::<Address>();
    if obj.is_null() { None } else { Some(obj) }
}

/// The references of the live context `id` names, None when it is not live or has too few. While the pass runs
/// beside Move (X4MP_PIPE_PATH) the object may be freed under this look-up without locks: a fault is None, and X4's
/// own update, which locks, answers.
fn context_references(id_map: Address, id: u64) -> Option<i32> {
    let read = || {
        let obj = id_map_lookup_readonly(id_map, id, universe_id_map::proposed::FIND_COMPONENT_FLAG)?;
        if obj.offset(component::REFERENCE_STATE).load_plain::<u32>() != COMPONENT_REF_STATE_LIVE {
            return None;
        }
        let references = obj.offset(component::REFERENCE_COUNT).load_plain::<i32>();
        (references >= COMPONENT_REF_COUNT_MIN).then_some(references)
    };
    if crate::perf::pipe_path::due() { guard::catch(Filter::Any, read).ok().flatten() } else { read() }
}

/// Every read-only guard of the fast path: `Ok((in a formation, context runtime ID))`, or the guard (`FB_*`) that sends
/// the ship to X4's own update. Nothing is written; `perf::pipe_far` asks the same question in the key stage.
#[inline]
#[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x >= y)` keeps a NaN on the refusing side
pub(crate) fn cheap_guards(
    ctx: &FastCheapCtx,
    ctx_cache: &mut ContextCache,
    time: f64,
    dock_flagged: impl FnOnce() -> bool,
    agent: usize,
) -> Result<(bool, u64), usize> {
    if !ctx.enabled || agent == 0 {
        return Err(FB_MODEL);
    }

    // 1. Fixture agents always take the full `agent_update` wrapper for deterministic fixture tracking.
    for &fixture in &ctx.fixture_agents[..ctx.fixture_count] {
        if fixture == agent {
            return Err(FB_FIXTURE);
        }
    }

    // 2. Dock-flagged tasks must run through `pdock_enter`/`pdock_leave` and X4's steering path.
    if dock_flagged() {
        return Err(FB_DOCK);
    }

    let a = Address::new(agent);

    // 3. Flight model must be `U::Path::LinearFlightControlModel`.
    let model = a.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    if model.is_null() || model.load_plain::<usize>() != ctx.linear_vtable {
        return Err(FB_MODEL);
    }

    // 4. Formation ships require verified `UpdateFormationState(agent, time)`.
    let has_formation = a.offset(AGENT_FORMATION_PARENT).load_plain::<usize>() != 0
        || a.offset(navigation_agent::FORMATION).load_plain::<usize>() != 0;
    if has_formation && ctx.update_formation_state.is_none() {
        return Err(FB_FORMATION);
    }

    // 5. No pending write transition, flag `+0xf7a`, or active aux state at `+0x6a0` / `+0xf48`.
    if a.offset(ctx.write_trans_off).load_plain::<u64>() != 0
        || a.offset(AGENT_FLAG_F7A).load_plain::<u8>() != 0
        || a.offset(AGENT_FIELD_6A0).load_plain::<u64>() != 0
        || a.offset(AGENT_FIELD_F48).load_plain::<u64>() != 0
    {
        return Err(FB_AUX);
    }

    // 6. Formation-bank pending event bytes (`+0xe6b` and `+0xe6c` for bank 0) both zero.
    let r_fbank = a.offset(ctx.read_fbank_off);
    if r_fbank.offset(FBANK_EVENTS_5B_OFF).load_plain::<u16>() != 0 {
        return Err(FB_FBANK);
    }

    // 7. NaN-safe match of x86 `comiss |f|, 1e-4` + `jb`: reject when `|f| >= 1e-4`.
    let abs_f34 = f32::from_bits(a.offset(AGENT_FIELD_F34).load_plain::<u32>() & 0x7fff_ffff);
    if abs_f34 >= SPEED_THRESHOLD {
        return Err(FB_F34);
    }

    // 8. Waypoint / pending-waypoint expiry and wake checks.
    let wp_begin = a.offset(navigation_agent::PATH_FIRST).load_plain::<usize>();
    let wp_end = a.offset(AGENT_PATH_FIRST_END).load_plain::<usize>();
    if wp_begin != wp_end {
        if wp_begin == 0 {
            return Err(FB_WAYPOINT);
        }
        let exp = Address::new(wp_begin).offset(WAYPOINT_EXPIRY_OFF).load_plain::<f64>();
        if exp > EXPIRY_SENTINEL && !(exp >= time) {
            return Err(FB_WAYPOINT);
        }
    } else {
        let pend_begin = a.offset(navigation_agent::PATH_PENDING).load_plain::<usize>();
        let pend_end = a.offset(AGENT_PATH_PENDING_END).load_plain::<usize>();
        if pend_begin != pend_end
            && (pend_begin == 0
                || Address::new(pend_begin).offset(PENDING_WP_FLAG_OFF).load_plain::<u8>() != 0
                || a.offset(AGENT_FIELD_F60).load_plain::<u64>() != 0)
        {
            return Err(FB_WAYPOINT);
        }
    }

    // 9. Context component must be live in `AutoIDMap` with refcount >= 2 (cached per worker in L1d).
    let context_id = a.offset(AGENT_CONTEXT_ID).load_plain::<u64>();
    if context_id == 0 {
        return Err(FB_CONTEXT);
    }
    if !ctx_cache.contains(context_id) {
        let Some(ref_count) = context_references(ctx.id_map, context_id) else {
            return Err(FB_CONTEXT);
        };
        if ref_count >= CTX_CACHE_MIN_REFCOUNT {
            ctx_cache.insert(context_id);
        }
    }
    Ok((has_formation, context_id))
}

/// Attempt the bit-identical `cheap == 1` linear-model update in Rust (for both solo ships and, when
/// `ctx.update_formation_state` is verified, formation leaders and members).
///
/// Performs every read-only guard before writing a single byte to `agent`; returns `Fallback(guard)` on any
/// mismatch so the caller records the exact guard reason and falls back cleanly to `(ctx.update)(...)`.
#[inline]
pub(crate) fn try_fast_cheap_linear(
    ctx: &FastCheapCtx,
    ctx_cache: &mut ContextCache,
    time: f64,
    dock_flagged: impl FnOnce() -> bool,
    agent: usize,
) -> FastCheapOutcome {
    let (has_formation, context_id) = match cheap_guards(ctx, ctx_cache, time, dock_flagged, agent) {
        Ok(ship) => ship,
        Err(guard) => return FastCheapOutcome::Fallback(guard),
    };
    let a = Address::new(agent);

    // ---- All read-only guards passed: apply bit-identical writes ----
    let r_state = a.offset(ctx.read_state_off);
    let w_state = a.offset(ctx.write_state_off);

    w_state.offset(STATE_STATUS_OFF).store_plain::<u32>(3);
    w_state.offset(STATE_VALID_OFF).store_plain::<u32>(1);

    if r_state.offset(STATE_TARGET_FLAG_OFF).load_plain::<u64>() == 0 {
        for off in [0x00usize, 0x10, 0x20, 0x30, 0x40, 0x50] {
            let v = r_state.offset(off).load_plain::<[u64; 2]>();
            w_state.offset(off).store_plain::<[u64; 2]>(v);
        }
        for off in [0x90usize, 0xa0] {
            let v = r_state.offset(off).load_plain::<[u64; 2]>();
            w_state.offset(off).store_plain::<[u64; 2]>(v);
        }
        w_state.offset(STATE_TARGET_FLAG_OFF).store_plain::<u64>(0);
        w_state.offset(STATE_CONTEXT_ID_OFF).store_plain::<u64>(context_id);
    }

    let c29 = w_state.offset(STATE_PAIR_C29_OFF).load_plain::<u16>();
    if (c29 & 0xff) != 0 && (c29 >> 8) != 0 {
        w_state.offset(STATE_PAIR_C29_OFF).store_plain::<u16>(0);
    }

    if has_formation && let Some(update_fbank) = ctx.update_formation_state {
        update_fbank(agent as *mut c_void, time);
        if ctx.remember {
            pipe_far::memo::remember(a, a.offset(ctx.write_fbank_off));
        }
        return FastCheapOutcome::HitFormation;
    }

    let w_fbank = a.offset(ctx.write_fbank_off);
    w_fbank.store_plain::<u64>(0);
    w_fbank.offset(FBANK_FLAG_5A_OFF).store_plain::<u8>(0);
    let f30 = a.offset(AGENT_PENDING_EVENTS).load_plain::<u16>();
    w_fbank.offset(FBANK_EVENTS_5B_OFF).store_plain::<u16>(f30);
    if f30 != 0 {
        a.offset(AGENT_PENDING_EVENTS).store_plain::<u16>(0);
    }

    FastCheapOutcome::HitSolo
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic canary byte for verifying untouched memory stays unmodified.
    fn canary(i: usize) -> u8 {
        ((i.wrapping_mul(37).wrapping_add(0xa5)) & 0xff) as u8
    }

    /// Fake `AutoIDMap` + one block of 4 buckets + one live component object + model + waypoints.
    struct Harness {
        /// Mock `NavigationAgent` memory (`0x1000` bytes).
        agent: [u8; 0x1000],
        /// Mock `LinearFlightControlModel` object (only vtable pointer at `+0x0`).
        model: [usize; 2],
        /// Mock `AutoIDMap` header (`+0x58` holds 32 block pointers).
        id_map: [u8; 0x160],
        /// Mock registry block holding 4 buckets (12 slots: 1..=12).
        block0: [u8; 4 * 0x20],
        /// Mock second registry block for non-zero block index tests.
        block1: [u8; 2 * 0x20],
        /// Mock context `Component` object (`+0x40` refcount, `+0x44` ref state).
        context_obj: [u8; 0x80],
        /// Mock active waypoint (`0x90` bytes, expiry `f64` at `+0x80`).
        waypoint: [u8; 0x90],
        /// Mock pending waypoint (`0x90` bytes, flag `u8` at `+0x79`).
        pending_wp: [u8; 0x90],
        /// Expected linear model vtable sentinel value.
        linear_vtable: usize,
        /// Registered context runtime ID (`generation << 25 | slot`).
        context_id: u64,
    }

    impl Harness {
        /// Build a fully populated harness where all 9 guards pass by default (`R = bank_read`, `W = bank_write`).
        fn new(bank_read: u32, bank_write: u32) -> Self {
            let mut h = Self {
                agent: [0u8; 0x1000],
                model: [0; 2],
                id_map: [0u8; 0x160],
                block0: [0u8; 4 * 0x20],
                block1: [0u8; 2 * 0x20],
                context_obj: [0u8; 0x80],
                waypoint: [0u8; 0x90],
                pending_wp: [0u8; 0x90],
                linear_vtable: 0x142c4_f610,
                context_id: (0x1234u64 << universe_id::proposed::GENERATION_SHIFT) | 5u64, // slot 5 -> bucket 1, entry 1
            };
            for (i, b) in h.agent.iter_mut().enumerate() {
                *b = canary(i);
            }
            h.model[0] = h.linear_vtable;
            // Context component: live ref_state = 2, ref_count = 3.
            h.context_obj[component::REFERENCE_COUNT..component::REFERENCE_COUNT + 4]
                .copy_from_slice(&3i32.to_le_bytes());
            h.context_obj[component::REFERENCE_STATE..component::REFERENCE_STATE + 4]
                .copy_from_slice(&2u32.to_le_bytes());
            // Active waypoint: expiry = -1.0 (sentinel, no expiry).
            h.waypoint[WAYPOINT_EXPIRY_OFF..WAYPOINT_EXPIRY_OFF + 8]
                .copy_from_slice(&(-1.0f64).to_le_bytes());
            // Pending waypoint: flag = 0.
            h.pending_wp[PENDING_WP_FLAG_OFF] = 0;

            // Zero the guarded fields of `agent`.
            let w_trans = navigation_agent::TRANSITIONS + bank_write as usize * TRANSITION_BANK_SIZE;
            let r_fbank = navigation_agent::FORMATION_BANKS + bank_read as usize * FORMATION_BANK_SIZE;
            let r_state = navigation_agent::STATE_BANKS + bank_read as usize * STATE_BANK_SIZE;
            h.write_u64(w_trans, 0);
            h.write_u8(AGENT_FLAG_F7A, 0);
            h.write_u64(AGENT_FIELD_6A0, 0);
            h.write_u64(AGENT_FIELD_F48, 0);
            h.write_u64(AGENT_FIELD_F60, 0);
            h.write_usize(AGENT_FORMATION_PARENT, 0);
            h.write_usize(navigation_agent::FORMATION, 0);
            h.write_u16(r_fbank + FBANK_EVENTS_5B_OFF, 0);
            h.write_u32(AGENT_FIELD_F34, 0.0f32.to_bits());
            h.write_u64(AGENT_CONTEXT_ID, h.context_id);
            h.write_u16(AGENT_PENDING_EVENTS, 0);
            // Default: r_state + 0xb8 == 0 so full copy path runs.
            h.write_u64(r_state + STATE_TARGET_FLAG_OFF, 0);
            h
        }

        /// Wire self-referential pointers (`id_map -> blocks`, `agent -> model/waypoints`) once `self` is in place.
        fn bind(&mut self) {
            let block0_addr = self.block0.as_ptr() as usize;
            let block1_addr = self.block1.as_ptr() as usize;
            let ctx_addr = self.context_obj.as_ptr() as usize;
            let model_addr = self.model.as_ptr() as usize;
            let wp_addr = self.waypoint.as_ptr() as usize;

            self.id_map[universe_id_map::proposed::BLOCKS..universe_id_map::proposed::BLOCKS + 8]
                .copy_from_slice(&block0_addr.to_le_bytes());
            self.id_map[universe_id_map::proposed::BLOCKS + 8..universe_id_map::proposed::BLOCKS + 16]
                .copy_from_slice(&block1_addr.to_le_bytes());

            // Register `context_id` (slot 5 => index 4 => bucket 1, entry 1, gen 0x1234, flags 0x5).
            Self::put_entry(&mut self.block0, 1, 1, ctx_addr, 0x1234, 0x5);

            self.write_usize(navigation_agent::FLIGHT_MODEL, model_addr);
            self.write_usize(navigation_agent::PATH_FIRST, wp_addr);
            self.write_usize(AGENT_PATH_FIRST_END, wp_addr + 0x90);
            self.write_usize(navigation_agent::PATH_PENDING, 0);
            self.write_usize(AGENT_PATH_PENDING_END, 0);
        }

        /// Populate bucket `bucket_idx`, entry `entry` (`0..3`) in a mock registry block.
        fn put_entry(
            block: &mut [u8],
            bucket_idx: usize,
            entry: usize,
            obj: usize,
            generation: u16,
            nibble: u32,
        ) {
            let base = bucket_idx * 0x20;
            block[base + entry * 8..base + entry * 8 + 8].copy_from_slice(&obj.to_le_bytes());
            let gen_off = base + universe_id_map_bucket::proposed::GENERATIONS + entry * 2;
            block[gen_off..gen_off + 2].copy_from_slice(&generation.to_le_bytes());
            let flags_off = base + universe_id_map_bucket::proposed::FLAGS;
            let mut flags = u32::from_le_bytes(block[flags_off..flags_off + 4].try_into().unwrap());
            let shift = universe_id_map_bucket::proposed::FLAGS_FIRST_BIT
                + universe_id_map_bucket::proposed::FLAG_BITS * (entry as u32);
            flags = (flags & !(0xf << shift)) | ((nibble & 0xf) << shift);
            block[flags_off..flags_off + 4].copy_from_slice(&flags.to_le_bytes());
        }

        /// Build a `FastCheapCtx` pointing at this harness.
        fn ctx(&self, bank_read: u32, bank_write: u32) -> FastCheapCtx {
            FastCheapCtx::from_parts(
                bank_read,
                bank_write,
                Address::new(self.id_map.as_ptr() as usize),
                self.linear_vtable,
                [0; FIXTURE_SLOTS],
                0,
            )
        }

        /// Agent base address.
        fn agent_addr(&self) -> usize {
            self.agent.as_ptr() as usize
        }

        /// Write a `u8` into `self.agent`.
        fn write_u8(&mut self, off: usize, v: u8) {
            self.agent[off] = v;
        }

        /// Write a `u16` into `self.agent`.
        fn write_u16(&mut self, off: usize, v: u16) {
            self.agent[off..off + 2].copy_from_slice(&v.to_le_bytes());
        }

        /// Write a `u32` into `self.agent`.
        fn write_u32(&mut self, off: usize, v: u32) {
            self.agent[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }

        /// Write a `u64` into `self.agent`.
        fn write_u64(&mut self, off: usize, v: u64) {
            self.agent[off..off + 8].copy_from_slice(&v.to_le_bytes());
        }

        /// Write a `usize` into `self.agent`.
        fn write_usize(&mut self, off: usize, v: usize) {
            self.agent[off..off + size_of::<usize>()].copy_from_slice(&v.to_le_bytes());
        }
    }

    /// Pass-level `from_parts` validates bank indices, `id_map`, and `linear_vtable`.
    #[test]
    fn from_parts_enforces_pass_level_guards() {
        let valid_map = Address::new(0x1000);
        let vt = 0x2000;
        let empty = [0; FIXTURE_SLOTS];

        assert!(!FastCheapCtx::from_parts(0, 0, valid_map, vt, empty, 0).enabled);
        assert!(!FastCheapCtx::from_parts(1, 1, valid_map, vt, empty, 0).enabled);
        assert!(!FastCheapCtx::from_parts(2, 0, valid_map, vt, empty, 0).enabled);
        assert!(!FastCheapCtx::from_parts(0, 2, valid_map, vt, empty, 0).enabled);
        assert!(!FastCheapCtx::from_parts(0, 1, Address::NULL, vt, empty, 0).enabled);
        assert!(!FastCheapCtx::from_parts(0, 1, valid_map, 0, empty, 0).enabled);

        let c01 = FastCheapCtx::from_parts(0, 1, valid_map, vt, empty, 0);
        assert!(c01.enabled);
        assert_eq!(c01.read_state_off, 0xad0);
        assert_eq!(c01.write_state_off, 0xc70);
        assert_eq!(c01.read_fbank_off, 0xe10);
        assert_eq!(c01.write_fbank_off, 0xe70);
        assert_eq!(c01.write_trans_off, 0xee0);

        let c10 = FastCheapCtx::from_parts(1, 0, valid_map, vt, empty, 0);
        assert!(c10.enabled);
        assert_eq!(c10.read_state_off, 0xc70);
        assert_eq!(c10.write_state_off, 0xad0);
        assert_eq!(c10.read_fbank_off, 0xe70);
        assert_eq!(c10.write_fbank_off, 0xe10);
        assert_eq!(c10.write_trans_off, 0xed0);
    }

    /// Read-only `AutoIDMap` lookup decodes entries 0, 1, 2 across blocks and rejects invalid slots/flags/gens.
    #[test]
    fn id_map_lookup_readonly_decodes_all_entries_and_rejects_invalid() {
        let mut h = Harness::new(0, 1);
        h.bind();
        // Bucket 0: entry 0 (slot 1), entry 1 (slot 2), entry 2 (slot 3).
        Harness::put_entry(&mut h.block0, 0, 0, 0x1111_0000, 0x0001, 0x5);
        Harness::put_entry(&mut h.block0, 0, 1, 0x2222_0000, 0xabcd, 0x5);
        Harness::put_entry(&mut h.block0, 0, 2, 0x3333_0000, 0xffff, 0x7); // extra flag bit still satisfies 0x5
        // Block 1, bucket 1, entry 2 => index = (1 << 20) + 5 => slot = (1 << 20) + 6.
        Harness::put_entry(&mut h.block1, 1, 2, 0x4444_0000, 0x4242, 0x5);

        let map = Address::new(h.id_map.as_ptr() as usize);
        let mk = |generation: u64, slot: u64| (generation << 25) | slot;

        assert_eq!(id_map_lookup_readonly(map, mk(0x0001, 1), 4), Some(Address::new(0x1111_0000)));
        assert_eq!(id_map_lookup_readonly(map, mk(0xabcd, 2), 4), Some(Address::new(0x2222_0000)));
        assert_eq!(id_map_lookup_readonly(map, mk(0xffff, 3), 4), Some(Address::new(0x3333_0000)));
        assert_eq!(
            id_map_lookup_readonly(map, mk(0x4242, (1 << 20) + 6), 4),
            Some(Address::new(0x4444_0000))
        );

        // Reject: null map, id 0, slot 0, wrong gen, upper tag bits, missing component flag, missing occupied bit,
        // unmapped block, null object pointer.
        assert_eq!(id_map_lookup_readonly(Address::NULL, mk(0x0001, 1), 4), None);
        assert_eq!(id_map_lookup_readonly(map, 0, 4), None);
        assert_eq!(id_map_lookup_readonly(map, mk(0x0001, 0), 4), None);
        assert_eq!(id_map_lookup_readonly(map, mk(0x0002, 1), 4), None);
        assert_eq!(id_map_lookup_readonly(map, mk(0x0001, 1) | (1u64 << 41), 4), None);
        assert_eq!(id_map_lookup_readonly(map, mk(0x0001, (2 << 20) + 1), 4), None); // block 2 is NULL

        Harness::put_entry(&mut h.block0, 2, 0, 0x5555_0000, 0x0010, 0x1); // occupied, missing flag 4
        assert_eq!(id_map_lookup_readonly(map, mk(0x0010, 7), 4), None);
        Harness::put_entry(&mut h.block0, 2, 1, 0x6666_0000, 0x0010, 0x4); // flag 4, missing occupied bit 1
        assert_eq!(id_map_lookup_readonly(map, mk(0x0010, 8), 4), None);
        Harness::put_entry(&mut h.block0, 2, 2, 0, 0x0010, 0x5); // NULL object pointer
        assert_eq!(id_map_lookup_readonly(map, mk(0x0010, 9), 4), None);
    }

    /// Helper: assert `try_fast_cheap_linear` falls back with `expected_guard` and leaves `agent` untouched.
    fn assert_fallback_untouched(
        h: &Harness,
        ctx: &FastCheapCtx,
        time: f64,
        dock_flagged: bool,
        expected_guard: usize,
    ) {
        let before = h.agent;
        let mut cache = ContextCache::new();
        assert_eq!(
            try_fast_cheap_linear(ctx, &mut cache, time, || dock_flagged, h.agent_addr()),
            FastCheapOutcome::Fallback(expected_guard)
        );
        assert_eq!(h.agent, before, "fallback must not modify any byte of agent");
    }

    /// Every single per-task read-only guard falls back cleanly with the exact guard code and without mutating `agent`.
    #[test]
    fn every_guard_falls_back_without_mutating_agent() {
        // 0. Disabled context & null agent.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            assert_fallback_untouched(&h, &FastCheapCtx::DISABLED, 100.0, false, FB_MODEL);
            let ctx = h.ctx(0, 1);
            let mut cache = ContextCache::new();
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, 0),
                FastCheapOutcome::Fallback(FB_MODEL)
            );
        }

        // 1. Fixture agent match.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let mut fixtures = [0usize; FIXTURE_SLOTS];
            fixtures[0] = 0xdead_beef;
            fixtures[1] = h.agent_addr();
            let ctx = FastCheapCtx::from_parts(
                0,
                1,
                Address::new(h.id_map.as_ptr() as usize),
                h.linear_vtable,
                fixtures,
                2,
            );
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_FIXTURE);
        }

        // 2. Dock flag set.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            assert_fallback_untouched(&h, &ctx, 100.0, true, FB_DOCK);
        }

        // 3. Null model & wrong model vtable.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            h.write_usize(navigation_agent::FLIGHT_MODEL, 0);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_MODEL);

            h.bind();
            h.model[0] = 0x142c4_e9c8; // SteeringFlightControlModel
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_MODEL);
        }

        // 4. Formation pointers (+0xf18, +0xf20) fall back when UpdateFormationState is unavailable.
        for off in [AGENT_FORMATION_PARENT, navigation_agent::FORMATION] {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            h.write_usize(off, 0x1234_5678);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_FORMATION);
        }

        // 5. write_trans_off, +0xf7a, +0x6a0, +0xf48.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            h.write_u64(ctx.write_trans_off, 1);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_AUX);
            h.write_u64(ctx.write_trans_off, 0);

            h.write_u8(AGENT_FLAG_F7A, 1);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_AUX);
            h.write_u8(AGENT_FLAG_F7A, 0);

            h.write_u64(AGENT_FIELD_6A0, 1);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_AUX);
            h.write_u64(AGENT_FIELD_6A0, 0);

            h.write_u64(AGENT_FIELD_F48, 1);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_AUX);
        }

        // 6. Formation-bank pending events (+0x5b low byte and +0x5c high byte).
        for val in [0x0001u16, 0x0100u16, 0x0101u16] {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            h.write_u16(ctx.read_fbank_off + FBANK_EVENTS_5B_OFF, val);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_FBANK);
        }

        // 7. Float threshold at +0xf34 (`|f| >= 1e-4` falls back; `< 1e-4` and NaN pass).
        for reject in [1e-4f32, -1e-4f32, 0.25f32, -0.25f32, f32::INFINITY, f32::NEG_INFINITY] {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            h.write_u32(AGENT_FIELD_F34, reject.to_bits());
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_F34);
        }
        for accept in [0.0f32, -0.0f32, 9.999e-5f32, -9.999e-5f32, f32::NAN, -f32::NAN] {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            let mut cache = ContextCache::new();
            h.write_u32(AGENT_FIELD_F34, accept.to_bits());
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
        }

        // 8a. Active waypoint expiry checks.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            // Expired: exp > -0.9999 && exp < time.
            h.waypoint[WAYPOINT_EXPIRY_OFF..WAYPOINT_EXPIRY_OFF + 8]
                .copy_from_slice(&99.999f64.to_le_bytes());
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_WAYPOINT);
            // Null wp_begin with wp_begin != wp_end.
            h.write_usize(navigation_agent::PATH_FIRST, 0);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_WAYPOINT);
            // Exact boundary exp == time passes; exp == NaN passes.
            h.bind();
            let mut cache = ContextCache::new();
            h.waypoint[WAYPOINT_EXPIRY_OFF..WAYPOINT_EXPIRY_OFF + 8].copy_from_slice(&100.0f64.to_le_bytes());
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
            h.waypoint[WAYPOINT_EXPIRY_OFF..WAYPOINT_EXPIRY_OFF + 8].copy_from_slice(&f64::NAN.to_le_bytes());
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
        }

        // 8b. Empty active path + pending waypoint checks.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);
            let pend_addr = h.pending_wp.as_ptr() as usize;
            h.write_usize(navigation_agent::PATH_FIRST, 0);
            h.write_usize(AGENT_PATH_FIRST_END, 0);
            h.write_usize(navigation_agent::PATH_PENDING, pend_addr);
            h.write_usize(AGENT_PATH_PENDING_END, pend_addr + 0x90);

            // Pending flag != 0 falls back.
            h.pending_wp[PENDING_WP_FLAG_OFF] = 1;
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_WAYPOINT);
            h.pending_wp[PENDING_WP_FLAG_OFF] = 0;

            // +0xf60 != 0 falls back.
            h.write_u64(AGENT_FIELD_F60, 42);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_WAYPOINT);
            h.write_u64(AGENT_FIELD_F60, 0);

            // Both zero passes.
            let mut cache = ContextCache::new();
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
        }

        // 9. Context ID / AutoIDMap / component ref_state & ref_count checks.
        {
            let mut h = Harness::new(0, 1);
            h.bind();
            let ctx = h.ctx(0, 1);

            h.write_u64(AGENT_CONTEXT_ID, 0);
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_CONTEXT);

            h.write_u64(AGENT_CONTEXT_ID, h.context_id ^ (1 << 25)); // wrong generation
            assert_fallback_untouched(&h, &ctx, 100.0, false, FB_CONTEXT);
            h.write_u64(AGENT_CONTEXT_ID, h.context_id);

            // ref_state != 2
            for bad_state in [0u32, 1, 3] {
                h.context_obj[component::REFERENCE_STATE..component::REFERENCE_STATE + 4]
                    .copy_from_slice(&bad_state.to_le_bytes());
                assert_fallback_untouched(&h, &ctx, 100.0, false, FB_CONTEXT);
            }
            h.context_obj[component::REFERENCE_STATE..component::REFERENCE_STATE + 4]
                .copy_from_slice(&2u32.to_le_bytes());

            // ref_count < 2
            for bad_rc in [-1i32, 0, 1] {
                h.context_obj[component::REFERENCE_COUNT..component::REFERENCE_COUNT + 4]
                    .copy_from_slice(&bad_rc.to_le_bytes());
                assert_fallback_untouched(&h, &ctx, 100.0, false, FB_CONTEXT);
            }
            // Exact boundary ref_count == 2 passes uncached; ref_count >= 4 populates ContextCache.
            let mut cache = ContextCache::new();
            h.context_obj[component::REFERENCE_COUNT..component::REFERENCE_COUNT + 4]
                .copy_from_slice(&2i32.to_le_bytes());
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
            assert!(!cache.contains(h.context_id));

            h.context_obj[component::REFERENCE_COUNT..component::REFERENCE_COUNT + 4]
                .copy_from_slice(&4i32.to_le_bytes());
            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
            assert!(cache.contains(h.context_id));
        }
    }

    /// Exact byte-for-byte verification of all writes and untouched canary regions for both bank directions.
    #[test]
    fn writes_are_bit_identical_and_preserve_untouched_bytes() {
        for (bank_read, bank_write) in [(0u32, 1u32), (1u32, 0u32)] {
            let mut h = Harness::new(bank_read, bank_write);
            h.bind();
            let ctx = h.ctx(bank_read, bank_write);
            let mut cache = ContextCache::new();

            // Set non-zero c29 pair (both bytes non-zero -> must be cleared) and non-zero +0xf30.
            h.write_u16(ctx.write_state_off + STATE_PAIR_C29_OFF, 0x0201);
            h.write_u16(AGENT_PENDING_EVENTS, 0x0403);

            let mut expected = h.agent;
            // Expected writes on `expected`:
            let r = ctx.read_state_off;
            let w = ctx.write_state_off;
            let wf = ctx.write_fbank_off;

            expected[w + STATE_STATUS_OFF..w + STATE_STATUS_OFF + 4].copy_from_slice(&3u32.to_le_bytes());
            expected[w + STATE_VALID_OFF..w + STATE_VALID_OFF + 4].copy_from_slice(&1u32.to_le_bytes());
            // Copy [0x00..0x60] and [0x90..0xb0] from read bank to write bank; [0x60..0x90] untouched!
            let copy_head: [u8; 0x60] = h.agent[r..r + 0x60].try_into().unwrap();
            expected[w..w + 0x60].copy_from_slice(&copy_head);
            let copy_tail: [u8; 0x20] = h.agent[r + 0x90..r + 0xb0].try_into().unwrap();
            expected[w + 0x90..w + 0xb0].copy_from_slice(&copy_tail);
            expected[w + STATE_TARGET_FLAG_OFF..w + STATE_TARGET_FLAG_OFF + 8]
                .copy_from_slice(&0u64.to_le_bytes());
            expected[w + STATE_CONTEXT_ID_OFF..w + STATE_CONTEXT_ID_OFF + 8]
                .copy_from_slice(&h.context_id.to_le_bytes());
            expected[w + STATE_PAIR_C29_OFF..w + STATE_PAIR_C29_OFF + 2].copy_from_slice(&0u16.to_le_bytes());
            expected[wf..wf + 8].copy_from_slice(&0u64.to_le_bytes());
            expected[wf + FBANK_FLAG_5A_OFF] = 0;
            expected[wf + FBANK_EVENTS_5B_OFF..wf + FBANK_EVENTS_5B_OFF + 2]
                .copy_from_slice(&0x0403u16.to_le_bytes());
            expected[AGENT_PENDING_EVENTS..AGENT_PENDING_EVENTS + 2].copy_from_slice(&0u16.to_le_bytes());

            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
                FastCheapOutcome::HitSolo
            );
            assert_eq!(h.agent, expected, "byte mismatch for bank_read={bank_read}, bank_write={bank_write}");
        }
    }

    /// Conditional branches: `r_state + 0xb8 != 0` skips bank copy; `c29` clears only when both bytes non-zero;
    /// `f30 == 0` leaves `+0xf30` untouched.
    #[test]
    fn conditional_write_branches_match_spec_exactly() {
        let mut h = Harness::new(0, 1);
        h.bind();
        let ctx = h.ctx(0, 1);
        let mut cache = ContextCache::new();

        // Non-zero r_state + 0xb8 skips the 0x00..0x60, 0x90..0xb0, +0xb0, +0xb8 copy.
        h.write_u64(ctx.read_state_off + STATE_TARGET_FLAG_OFF, 0x99);
        // Only low byte of c29 non-zero -> must stay untouched!
        h.write_u16(ctx.write_state_off + STATE_PAIR_C29_OFF, 0x0001);
        // f30 == 0 -> w_fbank + 0x5b written 0, +0xf30 stays 0.
        h.write_u16(AGENT_PENDING_EVENTS, 0);

        let mut expected = h.agent;
        let w = ctx.write_state_off;
        let wf = ctx.write_fbank_off;
        expected[w + STATE_STATUS_OFF..w + STATE_STATUS_OFF + 4].copy_from_slice(&3u32.to_le_bytes());
        expected[w + STATE_VALID_OFF..w + STATE_VALID_OFF + 4].copy_from_slice(&1u32.to_le_bytes());
        expected[wf..wf + 8].copy_from_slice(&0u64.to_le_bytes());
        expected[wf + FBANK_FLAG_5A_OFF] = 0;
        expected[wf + FBANK_EVENTS_5B_OFF..wf + FBANK_EVENTS_5B_OFF + 2].copy_from_slice(&0u16.to_le_bytes());

        assert_eq!(
            try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
            FastCheapOutcome::HitSolo
        );
        assert_eq!(h.agent, expected);

        // Also test only high byte of c29 non-zero -> must stay untouched!
        h.write_u16(ctx.write_state_off + STATE_PAIR_C29_OFF, 0x0100);
        expected[w + STATE_PAIR_C29_OFF..w + STATE_PAIR_C29_OFF + 2]
            .copy_from_slice(&0x0100u16.to_le_bytes());
        assert_eq!(
            try_fast_cheap_linear(&ctx, &mut cache, 100.0, || false, h.agent_addr()),
            FastCheapOutcome::HitSolo
        );
        assert_eq!(h.agent, expected);
    }

    /// Formation leaders and members invoke `update_formation_state(agent, time)` after applying `w_state` writes.
    #[test]
    fn formation_ships_use_verified_formation_updater() {
        use core::sync::atomic::{AtomicU64, AtomicUsize};

        static LAST_AGENT: AtomicUsize = AtomicUsize::new(0);
        static LAST_TIME_BITS: AtomicU64 = AtomicU64::new(0);

        extern "C" fn mock_update_formation(agent: *mut c_void, time: f64) {
            LAST_AGENT.store(agent as usize, Ordering::Relaxed);
            LAST_TIME_BITS.store(time.to_bits(), Ordering::Relaxed);
            // Stamp a sentinel in write formation bank 1 (+0xe70) to prove callback ran and solo path didn't overwrite it.
            Address::new(agent as usize).offset(0xe70).store_plain::<u64>(0xfeed_face_cafe_beef);
        }

        for off in [AGENT_FORMATION_PARENT, navigation_agent::FORMATION] {
            let mut h = Harness::new(0, 1);
            h.bind();
            h.write_usize(off, 0x1234_5678);
            let mut ctx = h.ctx(0, 1);
            ctx.update_formation_state = Some(mock_update_formation);
            let mut cache = ContextCache::new();

            LAST_AGENT.store(0, Ordering::Relaxed);
            LAST_TIME_BITS.store(0, Ordering::Relaxed);

            assert_eq!(
                try_fast_cheap_linear(&ctx, &mut cache, 42.5, || false, h.agent_addr()),
                FastCheapOutcome::HitFormation
            );
            assert_eq!(LAST_AGENT.load(Ordering::Relaxed), h.agent_addr());
            assert_eq!(f64::from_bits(LAST_TIME_BITS.load(Ordering::Relaxed)), 42.5);
            let wf = u64::from_le_bytes(h.agent[0xe70..0xe78].try_into().unwrap());
            assert_eq!(wf, 0xfeed_face_cafe_beef);
            // State bank writes must also have applied.
            let status = u32::from_le_bytes(
                h.agent[ctx.write_state_off + STATE_STATUS_OFF..ctx.write_state_off + STATE_STATUS_OFF + 4]
                    .try_into()
                    .unwrap(),
            );
            assert_eq!(status, 3);
        }
    }

    /// `verify_update_formation_bytes` accepts exact X4 634655 / 9.00 opcodes and rejects any mismatch.
    #[test]
    fn verify_update_formation_bytes_validates_opcodes_and_write_bank() {
        let window_addr = 0x140e9_019fusize;
        let target_addr = 0x140e9_54d0usize;
        let write_bank_addr = 0x142f4_b6f4usize;

        let mut window = [0u8; UPDATE_FORM_WINDOW_LEN];
        window[0..4].copy_from_slice(&[0x49, 0x8b, 0xcd, 0xe8]);
        window[4..8].copy_from_slice(&0xffff_4839u32.to_le_bytes());
        window[8..24].copy_from_slice(&[
            0x84, 0xc0, 0x74, 0x15, 0x84, 0xdb, 0x74, 0x11, 0x41, 0x0f, 0x28, 0xc9, 0x49, 0x8b, 0xcd, 0xe8,
        ]);
        let rel = (target_addr as isize - (window_addr + 28) as isize) as i32;
        window[24..28].copy_from_slice(&rel.to_le_bytes());
        window[28] = 0xe9;

        let mut prologue = [0u8; UPDATE_FORM_PROLOGUE_LEN];
        prologue[0..8].copy_from_slice(&[0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x8b, 0x05]);
        let rel_w = (write_bank_addr as isize - (target_addr + 12) as isize) as i32;
        prologue[8..12].copy_from_slice(&rel_w.to_le_bytes());

        assert_eq!(
            verify_update_formation_bytes(&window, window_addr, |_| Some(prologue), write_bank_addr),
            Some(target_addr)
        );
        // Wrong write-bank global address -> rejected.
        assert_eq!(
            verify_update_formation_bytes(&window, window_addr, |_| Some(prologue), write_bank_addr + 4),
            None
        );
        // Mutated opcode -> rejected.
        let mut bad = window;
        bad[10] ^= 1;
        assert_eq!(
            verify_update_formation_bytes(&bad, window_addr, |_| Some(prologue), write_bank_addr),
            None
        );
    }
}
