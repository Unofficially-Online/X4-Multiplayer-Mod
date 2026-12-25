//! One C-owned state for the tests, hooks, pilot modules and replay. Imports also cover mixed claim builds.
use core::ptr;

use crate::win_ffi::c_long;
use x4::c::{Opaque, Word, c_char, c_int, c_uint, flag, refer, refer_slice};
use x4::data::{bullet, component, event, physics, teb, thread_state};
use x4::{Address, CText, Row, gate};

use super::super::hit_claims::c_api::CSections;
use super::super::hit_claims::{
    self, CLAIMS_MAX, Claim, MUX_MAX_BYTES, Outcome, Policy, Projectile, Staged, Target, World,
};
use super::claims_apply::Report;
use super::types::*;
use super::{access_read, cast_apply, claims_apply, claims_encode, identities_find, lua_export};
use super::{sites_install, status_write, world_read, x4_needs};

/// A buffer address for the duration of an engine call.
pub fn address_of<T>(value: &T) -> Address {
    Address::new(ptr::from_ref(value) as usize)
}

/// A writable result buffer for an owner recast.
pub fn address_mut<T>(value: &mut T) -> Address {
    Address::new(ptr::from_mut(value) as usize)
}

/// The selected projectile slot, which a C test can inspect by address.
#[derive(Clone, Copy)]
pub struct ProjectileRef(*mut Entry);

impl ProjectileRef {
    /// Resolve the live entry afresh after a callback.
    pub fn fields(&self) -> &Entry {
        refer(self.0).expect("projectile table")
    }

    /// Zero the entire entry, including the tail padding.
    pub fn clear(self) {
        clear_entry(self.0);
    }
}

/// Preserve NULL for failed probes and return the actual slot on success.
fn pointer(entry: Option<ProjectileRef>) -> *mut Entry {
    entry.map_or(ptr::null_mut(), |e| e.0)
}

/// Address a slot within the fixed projectile table.
pub fn entry(i: usize) -> ProjectileRef {
    ProjectileRef(ENTRIES.as_ptr().cast::<Entry>().wrapping_add(i))
}

/// Resolve the shooter counter in the current tick's table.
pub fn ordinal(i: usize) -> &'static Ordinal {
    refer(SHOOTERS.as_ptr().cast::<Ordinal>().wrapping_add(i)).expect("shooter table")
}

/// Current view of the owner cache, shared with the reset path.
pub fn owner() -> &'static Owner {
    refer(OWNER.as_ptr()).expect("owner cache")
}

/// One candidate in the queue, including its observation tick.
pub fn candidate(i: u32) -> &'static Candidate {
    refer(CANDIDATES.as_ptr().cast::<Candidate>().wrapping_add(i as usize)).expect("claim queue")
}

/// Tests can replace the registry function even for ID zero.
pub fn override_find() -> Option<extern "C" fn(Address, u64, u32) -> Address> {
    find_override().as_c_fn()
}

/// Read the TLS array before testing the override, and slot zero only if it is needed.
pub fn random_word() -> Option<Word<u64>> {
    let slots = thread_environment().offset(teb::proposed::THREAD_LOCAL_STORAGE_POINTER);
    let slots = slots.load_plain::<Address>();
    if let Some(word) = Word::at(word_override()) {
        return Some(word);
    }
    if slots.is_null() {
        return None;
    }
    let block = slots.load_plain::<Address>();
    if block.is_null() { None } else { Word::at(block.offset(thread_state::RNG_STATE)) }
}

/// The C caller's buffer, kept opaque until the selected codec consumes it.
pub struct Input {
    /// The caller's original section pointer, including NULL for a missing section.
    data: *const u8,
    /// Number of bytes offered to the selected decoder.
    size: u32,
}

impl Input {
    /// Wrap a nonempty Lua section.
    pub fn new(payload: &[u8]) -> Self {
        Self { data: payload.as_ptr(), size: payload.len() as u32 }
    }

    /// Call through the selected codec with the original pointer and byte count.
    pub fn decode(&self, claims: &mut [Claim; CLAIMS_MAX], count: &mut u32) -> bool {
        decode_c(self.data, self.size, claims.as_mut_ptr(), count) != 0
    }
}

/// Proposal output and its separate length word, written even for empty sections.
pub struct Output {
    /// Destination provided by the multiplexer.
    data: *mut u8,
    /// Maximum size in bytes.
    pub capacity: usize,
    /// Required result word, reset before examining the queue.
    written: *mut usize,
}

impl Output {
    /// Wrap the caller's budgeted payload.
    pub fn new(data: &mut [u8], written: &mut usize) -> Self {
        Self { data: data.as_mut_ptr(), capacity: data.len(), written }
    }

    /// Store the result immediately in the caller's required length word.
    pub fn length(&self, value: usize) {
        Address::new(self.written as usize).store_plain(value);
    }

    /// Payload encoding can fail without consuming the queued candidates.
    pub fn encode(&self, claims: &[Claim]) -> usize {
        encode_c(claims.as_ptr(), claims.len() as u32, self.data, self.capacity)
    }
}

/// Pass the actual accepted claims to the selected staging table.
pub fn stage_claims(slot: u32, claims: &[Claim], tick: u64) -> u32 {
    stage_c(slot, claims.as_ptr(), claims.len() as u32, tick, delay(), lookahead())
}

/// The callback table is used synchronously by hit_resolve.
fn context<'a>(opaque: Opaque) -> &'a Context {
    refer(opaque.value() as *const Context).expect("hit world context")
}

/// Test the projectile against the active registry and fill its motion.
extern "C" fn projectile(ctx: Opaque, key: u64, out: &mut Projectile) -> i32 {
    flag(world_read::projectile(context(ctx), key, out).is_some())
}

/// Read the target's shared simulation pose.
extern "C" fn target(ctx: Opaque, id: u64, out: &mut Target) -> i32 {
    flag(world_read::target(context(ctx), id, out).is_some())
}

/// Resolve a live slot to its saved ship.
extern "C" fn slot_ship(_: Opaque, slot: u32) -> u64 {
    access_read::saved(slot)
}

/// Apply the staged point in ship space. The world point is only for validation.
extern "C" fn apply(ctx: Opaque, staged: &Staged, _: &[i64; 3]) -> i32 {
    flag(claims_apply::apply(context(ctx), staged))
}

/// Give the claim module access only to this resolution's state.
pub fn world(context: &Context) -> World {
    World {
        context: Opaque::of_value(address_of(context).value()),
        projectile: Some(projectile),
        target: Some(target),
        slot_ship: Some(slot_ship),
        apply: Some(apply),
    }
}

/// Read the live timing and policy after entering the application scope.
pub fn resolve(world: &World, tick: u64, report: &mut Report) -> u32 {
    resolve_c(
        world,
        tick,
        slot_count(),
        delay(),
        lookahead(),
        POLICY.get(),
        report.outcomes.as_mut_ptr(),
        report.outcomes.len() as u32,
        &mut report.receipt,
    )
}

/// Supply all optional mux sections as absent until populated by the caller or decoder.
fn empty_sections() -> CSections {
    CSections {
        pilot: ptr::null(),
        hits: ptr::null(),
        orders: ptr::null(),
        octree: ptr::null(),
        stock: ptr::null(),
        ui: ptr::null(),
        ffi: ptr::null(),
        hybrid: ptr::null(),
        join: ptr::null(),
        chat: ptr::null(),
        navmesh: ptr::null(),
        save: ptr::null(),
        mapview: ptr::null(),
        ids: ptr::null(),
        pilot_len: 0,
        hits_len: 0,
        orders_len: 0,
        octree_len: 0,
        stock_len: 0,
        ui_len: 0,
        ffi_len: 0,
        hybrid_len: 0,
        join_len: 0,
        chat_len: 0,
        navmesh_len: 0,
        save_len: 0,
        mapview_len: 0,
        ids_len: 0,
    }
}

/// Encode the three Lua sections through the same codec as the pilot input adapter.
pub fn mux(parts: &[[u8; MUX_MAX_BYTES]; 3], lengths: [usize; 3], out: &mut [u8]) -> usize {
    let sections = CSections {
        pilot: parts[0].as_ptr(),
        hits: parts[1].as_ptr(),
        orders: parts[2].as_ptr(),
        pilot_len: lengths[0] as u32,
        hits_len: lengths[1] as u32,
        orders_len: lengths[2] as u32,
        ..empty_sections()
    };
    mux_c(&sections, out.as_mut_ptr(), out.len())
}

/// Decoded sections refer into the supplied blob. Failure reasons are static strings.
pub fn split(blob: &[u8]) -> Result<[&[u8]; 3], &'static [u8]> {
    let mut out = empty_sections();
    let mut why = CText::of(c"encoding");
    if split_c(blob.as_ptr(), blob.len(), &mut out, &mut why) == 0 {
        return Err(why.bytes().expect("mux error"));
    }
    Ok([
        refer_slice(out.pilot, out.pilot_len as usize),
        refer_slice(out.hits, out.hits_len as usize),
        refer_slice(out.orders, out.orders_len as usize),
    ])
}

/// The pilot fire frame receipt.
pub fn frame_text(out: &mut [u8]) -> i32 {
    frame_c(out.as_mut_ptr().cast(), out.len())
}

/// The current pilot gun list.
pub fn guns_text(out: &mut [u8]) -> i32 {
    guns_c(out.as_mut_ptr().cast(), out.len())
}

/// Finalize the neighboring pilot fire row in its original buffer.
pub fn fire_status(out: &mut [u8]) -> i32 {
    out[0] = 0;
    let at = out.as_mut_ptr().cast();
    let n = if gate::accept_frame_thread() { fire_status_c(at, out.len()) } else { 0 };
    status_done(CText::of(c"pilot_fire_status"), at, out.len(), n)
}

x4::c_api! {
    module "determinism/physics/hit_native" prefix x4hitn;
    functions {
        fn hitn_runtime_of(portable: u64) -> u64 = access_read::runtime_of(portable);
        fn hitn_lookup(object: Address, runtime: u64, insert: c_int, tick: u64) -> *mut Entry =
            pointer(identities_find::lookup(object, runtime, insert != 0, tick));
        fn hitn_by_key(key: u64) -> *mut Entry = pointer(identities_find::by_key(key));
        fn hitn_candidate_add(kind: c_uint, bullet: Address, key: u64, target: u64,
            point: *const i16, tick: u64) =
            claims_encode::add(kind, bullet, key, target, || Address::new(point as usize).load_plain(), tick);
        fn hitn_cast(system: Opaque, result: Address, origin: *const f32, ray: *const f32,
            a5: usize, a6: usize, a7: usize, a8: usize, a9: usize, a10: usize,
            a11: usize, a12: usize, a13: usize, a14: usize, a15: usize) -> usize =
            cast_apply::Cast {
                original: x4_needs::original(),
                system: Address::new(system.value()),
                origin: Address::new(origin as usize),
                ray: Address::new(ray as usize),
                tail: [a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15],
            }.execute(result);
        fn hitn_stub(code: Address, data: Address, out: Address) -> c_int = {
            if let Some(bytes) = sites_install::stub(code, data) {
                out.store_plain(bytes);
                1
            } else {
                0
            }
        };
        fn hitn_swap(expected: *const u8, value: *const u8) -> c_int =
            flag(sites_install::swap(Address::new(expected as usize), Address::new(value as usize)));
        fn hitn_stub_intact() -> c_int = flag(sites_install::intact());
        fn hitn_owned() -> c_int = flag(sites_install::owned());
        fn hitn_check() -> c_int = flag(sites_install::check());
        fn hitn_restore() = sites_install::restore();
        fn hitn_arm(policy: c_int) -> c_int = flag(sites_install::arm(policy));
        fn hitn_proposal(tick: u64, out: *mut u8, capacity: usize, length: *mut usize) -> c_int =
            flag(claims_encode::proposal(tick, Output { data: out, capacity, written: length }));
        fn hitn_admit(slot: c_uint, payload: *const u8, length: c_uint, tick: u64) -> c_int =
            flag(claims_encode::admit(slot, Input { data: payload, size: length }, tick));
        fn hitn_resolve(tick: u64, out: *mut c_char, capacity: usize) -> c_int =
            claims_apply::resolve(tick).map_or(0, |report| {
                status_write::receipt(&mut Row::begin_c(out, capacity), tick, &report)
            });
        fn hitn_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_hit_claims = lua_export::arm;
        lua_hit_claims_admit = lua_export::admit;
        lua_hit_claims_resolve = lua_export::resolve;
        lua_hit_claims_proposal = lua_export::propose;
        lua_hit_claims_status = lua_export::status;
        lua_pilot_fire = lua_export::fire;
        lua_pilot_fire_stock = lua_export::stock;
        lua_pilot_fire_frame = lua_export::frame;
        lua_pilot_fire_guns = lua_export::guns;
        lua_pilot_fire_status = lua_export::fire_status;
        lua_input_mux = lua_export::mux;
        lua_input_split = lua_export::split;
    }
    imports {
        fn find_override() -> Address = "(unsigned char *)hitn_find_override";
        fn thread_environment() -> Address = "(unsigned char *)NtCurrentTeb()";
        fn word_override() -> Address = "(unsigned char *)hitn_word_override";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn local_slot() -> c_uint = "stats.slot";
        fn renewed(i: c_uint) -> c_int = "pilot_slots[i].renewed";
        fn saved(i: c_uint) -> u64 = "pilot_slots[i].saved";
        fn slot_runtime(i: c_uint) -> u64 = "pilot_slots[i].runtime";
        fn slot_object(i: c_uint) -> Address = "pilot_slots[i].object";
        fn resolved(i: c_uint) -> c_int = "pilot_slots[i].resolved";
        fn ship_given(slot: c_uint, ship: Address) -> c_int = "uitrade_ship_given(slot, ship)";
        fn present(slot: c_uint, tick: u64) -> c_int = "pilot_slot_present(slot, tick)";
        fn created_runtime(id: u64) -> u64 = "created_runtime_of(id)";
        fn reverse(id: u64) -> u64 = "pilot_reverse(id)";
        fn portable(id: u64) -> u64 = "world_identity_portable(id)";
        fn canonical(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn predict_armed() -> c_int = "predict_armed";
        fn prediction(i: c_uint) -> c_int = "predict_slots[i].enabled";
        fn display_tick(i: c_uint) -> u64 = "predict_slots[i].display_tick";
        fn read_display(i: c_uint, pose: &mut Pose) = "*pose = predict_slots[i].display";
        fn dt() -> f64 = "PREDICT_DT";
        fn delay() -> c_uint = "pilot_delay";
        fn lookahead() -> c_uint = "wire_lookahead";
        fn pilot_armed() -> c_int = "pilot_armed";
        fn source() -> c_uint = "pilot_source";
        fn identities_installed() -> c_int = "world_identity_installed";
        fn fire_arm(mode: c_int) -> c_int = "pfire_arm(mode)";
        fn fire_armed() -> c_int = "pfire_armed";
        fn set_script(mask: c_uint) = "pfire_script_mask = mask";
        fn set_both(on: c_int) = "pfire_both_on = on";
        fn set_stock(mask: c_uint) = "pfire_stock_mask = mask";
        fn frame_c(out: *mut c_char, cap: usize) -> c_int = "pfire_frame_text(out, cap)";
        fn guns_c(out: *mut c_char, cap: usize) -> c_int = "pfire_guns_text(out, cap)";
        fn fire_status_c(out: *mut c_char, cap: usize) -> c_int = "pfire_status(out, cap)";
        fn status_done(name: CText, out: *mut c_char, cap: usize, n: c_int) -> c_int =
            "srow_done(name, out, cap, n)";
        fn projectile_key(tick: u64, id: u64, ordinal: c_uint) -> u64 =
            "hit_projectile_key(tick, id, 0, ordinal)";
        fn encode_c(claims: *const Claim, n: c_uint, out: *mut u8, cap: usize) -> usize =
            "hit_payload_encode(claims, n, out, cap)";
        fn decode_c(payload: *const u8, len: c_uint, claims: *mut Claim, count: *mut c_uint) -> c_int =
            "hit_payload_decode(payload, len, claims, count)";
        fn stage_c(slot: c_uint, claims: *const Claim, n: c_uint, tick: u64, d: c_uint, k: c_uint) -> c_uint =
            "hit_stage(slot, claims, n, tick, d, k)";
        fn resolve_c(world: &World, tick: u64, slots: c_uint, d: c_uint, k: c_uint, policy: c_int,
            out: *mut Outcome, cap: c_uint, receipt: &mut u64) -> c_uint =
            "hit_resolve(world, tick, slots, d, k, policy, out, cap, receipt)";
        fn reset_claims() = "hit_reset()";
        fn overflow() -> u64 = "hit_stage_overflow";
        fn result_name(i: c_uint) -> CText = "hit_result_names[i]";
        fn result_count(i: c_uint) -> u64 = "hit_counts[i]";
        fn mux_c(input: &CSections, out: *mut u8, cap: usize) -> usize = "input_mux_encode(input, out, cap)";
        fn split_c(blob: *const u8, n: usize, out: &mut CSections, why: &mut CText) -> c_int =
            "input_mux_decode(blob, n, out, why)";
        fn clear_entry(entry: *mut Entry) = "memset(entry, 0, sizeof(*entry))";
        fn clear_table() = "memset(hitn_table, 0, sizeof(hitn_table)); hitn_far = 0";
        fn clear_ordinals() = "memset(hitn_ordinals, 0, sizeof(hitn_ordinals))";
        fn clear_owner() = "memset(&hitn_owner, 0, sizeof(hitn_owner))";
        fn clear_candidate(i: c_uint) = "memset(&hitn_queue[i], 0, sizeof(*hitn_queue))";
        fn copy_candidate(to: c_uint, from: c_uint) = "hitn_queue[to] = hitn_queue[from]";
        fn move_tail(n: c_uint) =
            "memmove(hitn_queue, hitn_queue + n, (hitn_queue_count - n) * sizeof(*hitn_queue))";
        fn pin_count() -> usize = "sizeof(hitn_pins_list) / sizeof(*hitn_pins_list)";
        fn pin_ok(i: usize) -> c_int =
            "hash_ok(X4P(hitn_pins_list[i].rva), hitn_pins_list[i].size, hitn_pins_list[i].sha)";
        fn install() -> c_int = "hitn_install()";
        fn original_block() -> Address = "(unsigned char *)hitn_block_original";
        fn patched_block() -> Address = "hitn_block_patched";
        fn handler() -> Address = "(unsigned char *)hitn_cast";
        fn stage() -> CText = "hitn_stage";
        fn set_stage(stage: CText) = "hitn_stage = stage";
        fn live() -> c_long = "InterlockedCompareExchange(&hitn_live, 0, 0)";
        fn live_value() -> c_long = "hitn_live";
        fn publish(value: c_long) = "InterlockedExchange(&hitn_live, value)";
        fn failures() -> i64 = "hitn_failures";
        fn read_failures() -> i64 = "InterlockedCompareExchange64(&hitn_failures, 0, 0)";
        fn count_failure() = "InterlockedIncrement64(&hitn_failures)";
        fn begin_apply() = "InterlockedIncrement(&hitn_apply_depth)";
        fn finish_apply() = "InterlockedDecrement(&hitn_apply_depth)";
        fn admitted(n: c_uint) = "hitn_admitted += n";
        fn add_resolved(n: c_uint) = "hitn_resolved += n";
        fn add_receipt(value: u64) = "hitn_receipt += value";
        fn count_casts() = "++*(stats.issued ? &hitn_casts : &hitn_casts_early)";
        fn count_foreign() = "++hitn_foreign";
        fn count_keyed() = "++hitn_keyed";
        fn count_unkeyed() = "++*(stats.issued ? &hitn_unkeyed : &hitn_unkeyed_early)";
        fn count_full() = "++hitn_full";
        fn count_suppressed_in() = "++hitn_suppressed_in";
        fn count_native_out() = "++hitn_native_out";
        fn count_eval_in() = "++hitn_eval_in";
        fn count_eval_out() = "++hitn_eval_out";
        fn count_claims_in() = "++hitn_claims_in";
        fn count_claims_out() = "++hitn_claims_out";
        fn count_dropped() = "++hitn_candidates_dropped";
        fn count_proposals() = "++hitn_proposals";
        fn count_admit_refused() = "++hitn_admit_refused";
        fn count_applied() = "++hitn_applied";
        fn count_frames() = "++hitn_frames";
        fn count_expired() = "++hitn_queue_expired";
    }
    c_vars {
        ENTRIES: [Entry; 131072] = "hitn_table";
        FAR: c_uint = "hitn_far";
        SHOOTERS: [Ordinal; 1024] = "hitn_ordinals";
        ORDINAL_TICK: u64 = "hitn_ordinal_tick";
        OWNER: Owner = "hitn_owner";
        CANDIDATES: [Candidate; 256] = "hitn_queue";
        QUEUED: c_uint = "hitn_queue_count";
        QUEUED_MAX: c_uint = "hitn_queue_max";
        PAGE: Address = "hitn_page";
        PATCHED: [u8; 16] = "hitn_block_patched";
        ARMED: c_int = "hitn_armed";
        INSTALLED: c_int = "hitn_installed";
        RESTORED: c_int = "hitn_restored";
        POLICY: c_int = "hitn_policy";
        PINS: c_int = "hitn_pins_checked";
        NOW_OVERRIDE: f64 = "hitn_now_override";
        CASTS: u64 = "hitn_casts";
        FOREIGN: u64 = "hitn_foreign";
        KEYED_COUNT: u64 = "hitn_keyed";
        UNKEYED: u64 = "hitn_unkeyed";
        CASTS_EARLY: u64 = "hitn_casts_early";
        UNKEYED_EARLY: u64 = "hitn_unkeyed_early";
        FULL: u64 = "hitn_full";
        SUPPRESSED_IN: u64 = "hitn_suppressed_in";
        NATIVE_OUT: u64 = "hitn_native_out";
        EVAL_IN: u64 = "hitn_eval_in";
        EVAL_OUT: u64 = "hitn_eval_out";
        CLAIMS_IN: u64 = "hitn_claims_in";
        CLAIMS_OUT: u64 = "hitn_claims_out";
        DROPPED: u64 = "hitn_candidates_dropped";
        PROPOSALS: u64 = "hitn_proposals";
        ADMIT_REFUSED: u64 = "hitn_admit_refused";
        APPLIED: u64 = "hitn_applied";
        FRAMES: u64 = "hitn_frames";
        EXPIRED: u64 = "hitn_queue_expired";
        ADMITTED: u64 = "hitn_admitted";
        RESOLVED: u64 = "hitn_resolved";
        RECEIPT: u64 = "hitn_receipt";
        LAST_TICK: u64 = "hitn_last_tick";
        APPLY_STOCK: u64 = "hitn_apply_stock";
    }
    constants {
        HITN_TABLE = TABLE;
        HITN_PROBES = PROBES;
        HITN_ORDINALS = ORDINALS;
        HITN_EVICT_TICKS = EVICT_TICKS;
        HITN_QUEUE = QUEUE;
        HITN_RECEIPT_BYTES = RECEIPT_BYTES;
        HITN_DEPTH = DEPTH;
        HITN_RADIUS_MM = RADIUS_MM;
        HITN_RANGE = RANGE;
        HITN_KEYED = KEYED;
        HITN_BEAM = BEAM;
        HITN_PIERCE = PIERCE;
        HITN_UNMAPPED = UNMAPPED;
        HITN_CLAIMED = CLAIMED;
        HITN_PAGE = sites_install::DATA * 2;
        HITN_BLOCK = bullet::proposed::site::UPDATE_FLIGHT_NEAREST_CAST_BLOCK.rva;
        HITN_CAST = physics::proposed::function::CAST_RAY_CLOSEST.rva;
        HITN_ONHIT = bullet::proposed::function::ON_HIT.rva;
        HITN_CANCEL = event::proposed::function::COMPONENT_CANCEL_EVENTS.rva;
        HITN_DEFAULTS = bullet::proposed::function::GET_DEFAULTS.rva;
        HITN_KILL = component::function::KILL.rva;
        HITN_KILL_SLOT = component::slot::KILL.offset();
        HITN_BULLET_VTABLE = bullet::global::VTABLE.rva;
        HITN_LINEAR_VTABLE = x4::data::linear_velocity_controller::global::VTABLE.rva;
        HITN_NAV_VTABLE = x4::data::navigation_controller::global::VTABLE.rva;
        HITN_PLAYER_VTABLE = x4::data::player_controller::global::VTABLE.rva;
        HITN_MAP = x4::data::universe_id::global::MAP.rva;
        HITN_FIND = x4::data::universe_id_map::function::FIND.rva;
        HIT_CLAIM_BYTES = hit_claims::CLAIM_BYTES;
        HIT_CLAIMS_MAX = CLAIMS_MAX;
        HIT_INCOMING = hit_claims::INCOMING;
        HIT_OUTGOING = hit_claims::OUTGOING;
        HIT_WINDOW = hit_claims::WINDOW_TICKS;
        HIT_DOMAIN = hit_claims::DOMAIN;
        HIT_STAGED_MAX = hit_claims::STAGED_MAX;
        HIT_RESULTS = hit_claims::RESULTS;
        HIT_POLICY_SHOOTER = Policy::SHOOTER.0;
        HIT_POLICY_VICTIM = Policy::VICTIM.0;
        HIT_POLICY_FIRST = Policy::FIRST.0;
        PILOT_SLOTS = PILOTS;
        PILOT_SOURCE_WIRE = WIRE;
        INPUT_MUX_MAX = MUX_MAX_BYTES;
        PFIRE_OFF = 0;
        PFIRE_RECORD = lua_export::RECORD;
        PFIRE_SCRIPT = lua_export::SCRIPT;
    }
    layouts {
        type hitn_projectile = Entry {
            object: object, runtime: runtime, key: key, shooter: shooter, tick: tick, ordinal: ordinal,
            flags: flags, shooter_slot: shooter_slot,
        };
        type hitn_ordinal = Ordinal { shooter: shooter, count: count };
        type predict_pose = Pose { p: p, r: r };
        type hitn_owner_view = Owner {
            tick: tick, valid: valid, moved: moved, own: own, body: body, display: display,
        };
        type hitn_candidate = Candidate { claim: claim, bullet: bullet, observe: observe };
        type hit_claim = Claim {
            kind: kind, flags: flags, observe16: observe16, projectile: projectile, target: target,
            point: point,
        };
        type hit_staged = Staged { claim: claim, observe: observe, apply: apply, slot: slot, index: index };
        type hit_projectile = Projectile { shooter: shooter, position: position, velocity: velocity };
        type hit_target = Target { position: position, velocity: velocity, radius: radius, rows: rows };
        type hit_world = World {
            context: context, projectile: projectile, target: target, slot_ship: slot_ship, apply: apply,
        };
        type hit_outcome = Outcome {
            projectile: projectile, target: target, receipt: receipt, slot: slot, index: index,
            result: result,
        };
        type input_sections = CSections {
            pilot: pilot, hits: hits, orders: orders, pilot_len: pilot_len, hits_len: hits_len,
            orders_len: orders_len,
        };
    }
    c_includes {
        "determinism/physics/hit_native/c_kept.h";
        "determinism/physics/hit_native/forget.h";
    }
}
