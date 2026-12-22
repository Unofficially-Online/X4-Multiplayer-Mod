//! Pilot records, presence and arming shared with the gate and neighbouring pilot modules.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use super::{slot_resolve, x4_needs};
use core::ffi::{CStr, c_void};
use x4::CText;
use x4::c::Opaque;
use x4::c::{c_char, c_int, c_uint, flag, get, put, refer, row, slice, slice_mut};
use x4::{Address, mem};

use super::controls_apply::{self, Controls};
use super::presence_resolve as presence;
use super::proposal_read;
use super::state::STATE;
use super::types::DOMAIN;
use super::types::{
    ASSIST, BOOST, BYTES, HANDOVER_LEAD, KNOWN, Packet, Record, SLOTS, TICK_MAX, TRAVEL, UNMAPPED, VERSION,
};
use super::types::{DELAY_MAX, DELAY_MIN, SCRIPT, SUPPRESS_LEAD, WIRE};
use super::types::{LOCAL_RING, RING};
use super::types::{PilotLocal, PilotSlot, PilotStaged};
use super::window_arm::{self, Window};
use super::{entry_install, entry_restore};
use super::{handover_apply, presence_write, record_decode, record_encode, script_compute, targets_compute};
use super::{lua_export, magnet_apply, status_write, why_write};
use super::{records_apply, records_latch};
use super::{release_apply, request_apply};
use x4::c::Volatile;
use crate::win_ffi::{c_long, c_ulong};

/// Clear all wire bytes before fetching any fields from the input.
fn encode(r: *const Record, out: *mut u8) {
    let packet = &mut slice_mut(out.cast::<Packet>(), 1)[0];
    packet.fill(0);
    record_encode::encode(refer(r).expect("pilot record"), packet);
}

/// A rejected header does not require an output record.
fn decode(input: *const u8, r: *mut Record) -> bool {
    let packet = refer(input.cast::<Packet>()).expect("pilot packet");
    record_decode::valid_header(packet) && record_decode::decode_body(packet, &mut slice_mut(r, 1)[0])
}

/// The input may be null only for the empty span, which still writes a terminator.
fn hex(input: *const u8, size: u32, out: *mut c_char) {
    assert!(!input.is_null() || size == 0, "pilot hex input");
    let n = size as usize;
    record_encode::hex(slice(input, n), slice_mut(out.cast::<u8>(), n * 2 + 1));
}

/// Unhex requires exactly one record and stops on the first invalid digit.
fn unhex(text: *const c_char, length: usize, out: *mut u8) -> bool {
    !text.is_null()
        && length == 2 * BYTES
        && record_decode::unhex(slice(text.cast::<u8>(), length), slice_mut(out, BYTES)).is_some()
}

/// Leave the optional force flag alone except on a boost or travel request for forward speed.
fn target(r: *const Record, limits: *const f32, group: u32, axis: u32, forced: *mut c_int) -> f32 {
    let record = refer(r).expect("pilot record");
    let limits = refer(limits.cast::<[f32; 8]>()).expect("pilot limits");
    targets_compute::target(record, limits, group, axis, || put(forced, 1))
}

/// Join state cursor. The gate's own CRT decides which signs, whitespace and hex forms are accepted.
pub struct Saved(*const c_char);

impl Saved {
    /// Scan the version and mask without reading a null input.
    pub fn mask(&mut self) -> Option<u32> {
        let (mut mask, mut used) = (0, 0);
        if self.0.is_null() || scan_mask(self.0, &mut mask, &mut used) != 1 {
            return None;
        }
        self.0 = self.0.wrapping_add(used as usize);
        Some(mask)
    }

    /// Read a complete triple, advancing by the CRT's consumed character count.
    pub fn triple(&mut self) -> Option<[i64; 3]> {
        let (mut first, mut until, mut enrollment, mut used) = (0, 0, 0, 0);
        if scan_triple(self.0, &mut first, &mut until, &mut enrollment, &mut used) != 3 {
            return None;
        }
        self.0 = self.0.wrapping_add(used as usize);
        Some([first, until, enrollment])
    }

    /// Trailing characters, including whitespace, invalidate the whole input.
    pub fn at_end(&self) -> bool {
        get(self.0) == 0
    }
}

/// The manifest parser reads up to the first non-hex digit or separator, without measuring the whole string.
pub struct Manifest(*const c_char);

impl Manifest {
    /// A null manifest refuses at the first digit, like an empty string.
    pub fn byte(&self, offset: usize) -> u8 {
        if self.0.is_null() { 0 } else { get(self.0.wrapping_add(offset)) as u8 }
    }
}

/// Publish the number of saved ships only after the final delimiter check.
fn parse_manifest(text: *const c_char, saved: *mut u64, count: *mut c_uint) -> bool {
    let Some(n) = window_arm::parse(Manifest(text), slice_mut(saved, SLOTS as usize)) else {
        return false;
    };
    assert!(!count.is_null(), "pilot manifest count");
    put(count, n);
    true
}

/// Return a copy before making any call that could change the local ring.
pub fn local_packet(index: usize) -> Packet {
    get(local_bytes(index).cast())
}

/// Read one slot's proposal from the frame ring.
pub fn staged_packet(entry: usize, index: usize) -> Packet {
    get(staged_bytes(entry, index).cast())
}

/// Copy all 28 bytes before publishing the slot's bit.
pub fn write_packet(entry: usize, index: usize, packet: &Packet) {
    put(staged_bytes(entry, index).cast(), *packet);
}

/// A C-owned slot, including the standalone probe slots passed by native tests.
#[derive(Clone, Copy)]
pub struct Slot(*mut PilotSlot);

impl Slot {
    /// Bind a new player's hull without changing the manifest's portable key.
    pub fn made(self, runtime: u64) {
        self.bind(runtime);
        mark_renewed(self.0);
        self.reason(c"made");
        count_made();
    }

    /// Clear only this pass's fields, including the previous registry result.
    pub fn begin(self) {
        clear_flight(self.0);
        clear_resolution(self.0);
        self.found(Address::NULL);
        self.reason(c"-");
    }

    /// The ship no longer exists. Its ID is retained for diagnostics.
    pub fn dead(self) -> bool {
        slot_dead(self.0) != 0
    }

    /// This hull was built after a death.
    pub fn renewed(self) -> bool {
        slot_renewed(self.0) != 0
    }

    /// The stable ID originally named in the manifest.
    pub fn saved(self) -> u64 {
        slot_saved(self.0)
    }

    /// A reverse lookup has already been attempted, including a failed one.
    pub fn reversed(self) -> bool {
        slot_reversed(self.0) != 0
    }

    /// Store the result before marking the reverse lookup complete.
    pub fn bind(self, id: u64) {
        set_runtime(self.0, id);
        mark_reversed(self.0);
    }

    /// Current runtime ID, which a replacement hull may already have.
    pub fn runtime(self) -> u64 {
        slot_runtime(self.0)
    }

    /// Keep the raw registry answer even when its ID later fails validation.
    pub fn found(self, object: Address) {
        set_found(self.0, object);
    }

    /// A hull known to have arrived without an NPC pilot.
    pub fn is_bare(self) -> bool {
        slot_bare(self.0) != 0
    }

    /// Whether any prior resolution succeeded.
    pub fn seen(self) -> bool {
        slot_seen(self.0) != 0
    }

    /// Only a real member of the stock slot table gets these fallbacks.
    pub fn stock_number(self) -> Option<u32> {
        let i = slot_index(self.0);
        (i < SLOTS && stock.get() & (1 << i) != 0).then_some(i + 1)
    }

    /// Record the first reason once for a stock hull without its own flight chain.
    pub fn mark_bare(self, why: &'static CStr) {
        mark_bare_slot(self.0);
        set_bare_reason(self.0, CText::of(why));
        count_bare();
    }

    /// Set the resolution diagnostic without changing its outcome.
    pub fn reason(self, why: &'static CStr) {
        set_reason(self.0, CText::of(why));
    }

    /// Stop resolution with a diagnostic.
    pub fn refuse(self, why: &'static CStr) -> bool {
        self.reason(why);
        false
    }

    /// Publish the validated object, its optional normal flight chain and the player match.
    pub fn accept(self, object: Address, player: Address, chain: Option<(Address, Address)>) -> bool {
        set_object(self.0, object);
        if let Some((agent, solver)) = chain {
            set_agent(self.0, agent);
            set_solver(self.0, solver);
        }
        mark_resolved(self.0);
        mark_seen(self.0);
        set_player(self.0, u32::from(!player.is_null() && object == player));
        true
    }
}

/// The registry and the caller's native lookup override.
#[derive(Clone, Copy)]
pub struct Registry(Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>, Opaque);

impl Registry {
    /// A missing registry differs from a lookup that runs and returns null.
    pub fn lookup(self, slot: Slot) -> Option<Address> {
        let find = self.0?;
        if self.1.is_null() {
            return None;
        }
        Some(Address::new(find(self.1, slot.runtime(), 4).value()))
    }
}

/// Read into the caller's own word for fallbacks that inspect it after a failed read.
pub fn read_pointer(at: Address, out: &mut Address) -> bool {
    mem::read_into(at.as_c(), out)
}

/// Refresh the PlayerController's input contexts.
pub type Refresh = extern "C" fn(c_char);

/// The authority callback and its controller may be supplied independently.
#[derive(Clone, Copy)]
pub struct Authority(Option<extern "C" fn(Opaque) -> u8>, Opaque);

impl Authority {
    /// The caller supplied a controller, whether or not the predicate is installed.
    pub fn present(self) -> bool {
        !self.1.is_null()
    }

    /// Query authority only when both arguments are present.
    pub fn call(self) -> Option<bool> {
        let predicate = self.0?;
        self.present().then(|| predicate(self.1) != 0)
    }
}

/// Keep raw C pointers at the boundary and pass only addresses to the window logic.
fn controls(refresh: Option<Refresh>, count: *mut u32, contexts: *const u8, present: i32) -> Controls {
    Controls {
        counter: Address::new(count as usize),
        contexts: Address::new(contexts as usize),
        refresh,
        present,
    }
}

/// Retain a failed count read's original bytes in the join sample.
pub fn read_count(at: Address, count: &mut u32) {
    mem::read_into(at.as_c(), count);
}

/// Retain the default request or control byte on a failed join read.
pub fn read_flag(at: Address, flag: &mut u8) {
    mem::read_into(at.as_c(), flag);
}

/// Both join sides write the same status buffer owned by the gate.
pub fn controls_row() -> x4::Row<'static> {
    x4::Row::begin_c(join_controls.as_ptr().cast(), 192)
}

/// The slot table entry for a frame-thread resolve.
pub fn slot(index: u32) -> Slot {
    Slot(slot_at(index))
}

/// The worker holds this record only for the duration of the pure target calculation.
pub fn slot_record(i: usize) -> &'static Record {
    refer(record_at(i)).expect("pilot slot record")
}

/// All pass inputs, from the game's pinned entries or the caller's native test doubles.
pub struct Pass {
    /// Saved-to-runtime lookup for this pass.
    pub registry: Registry,
    /// Local player object.
    pub player: Address,
    /// Checks who owns the current controls.
    pub authority: Authority,
    /// Control state to park or release.
    pub controls: Controls,
    /// Address of the current flight flag.
    pub flight: Address,
}

impl Pass {
    /// Use the typed callbacks at the running image addresses supplied by the module facts.
    #[allow(clippy::too_many_arguments)]
    pub fn from_image(
        find: Address,
        map: Address,
        player: Address,
        controller: Address,
        refresh: Address,
        authority: Address,
        counter: Address,
        contexts: Address,
        flight: Address,
    ) -> Self {
        Self {
            registry: Registry(find.as_c_fn(), Opaque::of_value(map.value())),
            player,
            authority: Authority(authority.as_c_fn(), Opaque::of_value(controller.value())),
            controls: Controls {
                counter,
                contexts,
                refresh: refresh.as_c_fn(),
                present: i32::from(!controller.is_null()),
            },
            flight,
        }
    }

    /// The controller is also the receiver of the authority callback.
    pub fn controller(&self) -> Address {
        Address::new(self.authority.1.value())
    }

    /// The death pass needs this frame's lookup function, registry and player object.
    pub fn publish_registry(&self) {
        set_death_find(self.registry.0);
        set_death_map(self.registry.1);
        set_death_player(self.player);
    }

    /// Stock handling uses the same callbacks and addresses as the non-stock control checks.
    pub fn native(&self, tick: u64) -> bool {
        native_pass(
            tick,
            self.controller(),
            self.controls.refresh,
            self.controls.counter,
            self.controls.contexts,
            self.flight,
            self.authority.0,
        ) != 0
    }
}

/// One velocity request. Native ownership can redirect it before the ordinary worker checks.
pub struct Request {
    /// The original request entry.
    original: Option<extern "C" fn(Opaque, f64, c_int, f64) -> usize>,
    /// Object receiving the velocity request.
    receiver: Opaque,
    /// Requested velocity or rotation.
    pub value: f64,
    /// Axis supplied to the original request.
    pub axis: i32,
    /// Tolerance supplied by the caller.
    epsilon: f64,
}

impl Request {
    /// The receiver lies inside the motion solver.
    pub fn object(&self) -> Address {
        Address::new(self.receiver.value())
    }

    /// A native controller takes the complete call, including its original function.
    pub fn native(&self) -> Option<usize> {
        let owner = native_owner(self.receiver);
        if owner.is_null() {
            return None;
        }
        Some(native_request(self.original, self.receiver, self.value, self.axis, self.epsilon, owner))
    }

    /// Only the requested value may differ from the incoming call.
    pub fn call(&self, value: f64) -> usize {
        self.original.expect("pilot request original")(self.receiver, value, self.axis, self.epsilon)
    }
}

/// The original word is already in the C variable. Change only the opcode and its displacement.
pub fn write_jump(bytes: [u8; 5]) {
    let destination = slice_mut(patched_word.as_ptr().cast::<u8>(), bytes.len());
    destination[0] = bytes[0];
    destination[1..].copy_from_slice(&bytes[1..]);
}

/// Pin a range at an existing function fact when the generated entry has no hash for that extent.
pub fn hash_range(at: Address, length: u32, sha: &'static CStr) -> bool {
    mem::hash_ok_at(at.as_c(), length, sha)
}

/// Report a failure through the caller's output pointer. Success leaves that pointer untouched.
fn capture_result(result: Result<(), &'static CStr>, why: *mut CText) -> i32 {
    if let Err(reason) = result {
        assert!(!why.is_null(), "pilot capture reason");
        put(why, CText::of(reason));
        return 0;
    }
    1
}

/// The caller's packet isn't needed until the proposal is ready to publish.
fn capture(tick: u64, out: *mut u8, why: *mut CText) -> i32 {
    let result = proposal_read::capture(tick, |packet| {
        assert!(!out.is_null(), "pilot capture output");
        put(out.cast(), packet);
    });
    capture_result(result, why)
}

/// Preserve a null manifest so the parser can reject it in the normal order.
pub fn manifest_text(text: CText) -> Manifest {
    Manifest(text.as_ptr())
}

/// Carry the Lua string through the join state parser without recoding it.
pub fn saved_text(text: CText) -> Saved {
    Saved(text.as_ptr())
}

/// A zero-length native status invalidates the combined row.
pub fn native_row(out: &mut [u8]) -> i32 {
    let n = native_status_c(out.as_mut_ptr().cast(), out.len());
    if n == 0 { -1 } else { n }
}

/// The slot pass can legitimately have no refusal to add.
pub fn refusal_row(out: &mut [u8]) -> i32 {
    refusal_text_c(out.as_mut_ptr().cast(), out.len())
}

/// The setter prefix is shared with C's native image test.
pub fn setter_head() -> [u8; 18] {
    get(setter_bytes().cast())
}

/// The replay branch prefix is the one the C test plants in its mock image.
pub fn case_head() -> [u8; 6] {
    get(case_bytes().cast())
}

/// C's PILOT_SLOTS by its C name (an array length).
const PILOT_SLOTS: usize = SLOTS as usize;
/// C's PILOT_RING by its C name (an array length).
const PILOT_RING: usize = RING as usize;
/// C's PILOT_LOCAL_RING by its C name (an array length).
const PILOT_LOCAL_RING: usize = LOCAL_RING;

x4::c_api! {
    module "players/input/pilot_inputs" prefix x4pinput;
    state {
        pilot_slots: [PilotSlot; PILOT_SLOTS] = STATE.slots;
        pilot_ring: [PilotStaged; PILOT_RING] = STATE.ring;
        pilot_locals: [PilotLocal; PILOT_LOCAL_RING] = STATE.locals;
        pilot_slot_count: c_uint = STATE.window.slot_count;
        pilot_source: c_uint = STATE.window.source;
        pilot_delay: c_uint = STATE.window.delay;
        pilot_suppress: c_uint = STATE.window.suppress;
        pilot_delay_of: Option<extern "C" fn(u64) -> c_uint> = STATE.window.delay_of;
        pilot_quiet_of: Option<extern "C" fn(u64) -> c_int> = STATE.window.quiet_of;
        pilot_held: c_int = STATE.window.held;
        pilot_start: u64 = STATE.window.start;
        pilot_stop: u64 = STATE.window.stop;
        pilot_frames: u64 = STATE.window.frames;
        pilot_frame_tick: u64 = STATE.window.frame_tick;
        pilot_original_word: u64 = STATE.window.original_word;
        pilot_patched_word: u64 = STATE.window.patched_word;
        pilot_armed: c_int = STATE.window.armed;
        pilot_installed: c_int = STATE.window.installed;
        pilot_restored: c_int = STATE.window.restored;
        pilot_controls_owned: c_int = STATE.parking.owned;
        pilot_capture_checked: c_int = STATE.window.capture_checked;
        pilot_suppress_checked: c_int = STATE.window.suppress_checked;
        pilot_controls_base: u32 = STATE.parking.base;
        pilot_controls_seen: u32 = STATE.parking.seen;
        pilot_controls_contexts: c_uint = STATE.parking.contexts;
        pilot_controls_flight: c_uint = STATE.parking.flight;
        pilot_controls_authority: c_uint = STATE.parking.authority;
        pilot_controls_retakes: i64 = STATE.parking.retakes;
        pilot_controls_ui_passes: i64 = STATE.parking.ui_passes;
        pilot_controls_refreshes: i64 = STATE.parking.refreshes;
        pilot_neutral: i64 = STATE.parking.neutral;
        pilot_controls_counter_ptr: *mut u32 = STATE.parking.counter;
        pilot_controls_present: c_int = STATE.parking.present;
        pilot_live: Volatile<c_long> = STATE.window.live;
        pilot_failures: Volatile<i64> = STATE.counters.failures;
        pilot_open: Volatile<i64> = STATE.counters.open;
        pilot_restore_open: Volatile<i64> = STATE.counters.restore_open;
        pilot_calls: Volatile<i64> = STATE.counters.calls;
        pilot_frame_applied: Volatile<i64> = STATE.counters.frame_applied;
        pilot_frame_receipt: Volatile<i64> = STATE.counters.frame_receipt;
        pilot_applied: Volatile<i64> = STATE.counters.applied;
        pilot_receipt: Volatile<i64> = STATE.counters.receipt;
        pilot_missing: Volatile<i64> = STATE.counters.missing;
        pilot_late: Volatile<i64> = STATE.counters.late;
        pilot_unresolved: Volatile<i64> = STATE.counters.unresolved;
        pilot_no_solver: Volatile<i64> = STATE.counters.no_solver;
        pilot_bad_limits: Volatile<i64> = STATE.counters.bad_limits;
        pilot_forced: Volatile<i64> = STATE.counters.forced;
        pilot_staged_count: Volatile<i64> = STATE.counters.staged;
        pilot_captures: Volatile<i64> = STATE.counters.captures;
        pilot_stage: *const c_char = STATE.window.stage;
        pilot_stock_slots: c_uint = STATE.window.stock_slots;
        pslot_failed: c_int = STATE.neighbours.slots_failed;
        pres_failed: c_int = STATE.neighbours.present_failed;
        pchair_failed: c_int = STATE.neighbours.chair_failed;
        phelm_failed: c_int = STATE.neighbours.helm_failed;
        ptele_failed: c_int = STATE.neighbours.teleport_failed;
        pdeath_armed: c_int = STATE.neighbours.death_armed;
        pdeath_failed: c_int = STATE.neighbours.death_failed;
        pdeath_dead: c_uint = STATE.neighbours.death_dead;
        #[c_typedef = "pilot_find_fn"]
        pdeath_find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque> = STATE.neighbours.death_find;
        pdeath_map: *mut c_void = STATE.neighbours.death_map;
        pdeath_player: *const c_void = STATE.neighbours.death_player;
        uirep_armed: c_int = STATE.neighbours.replay_armed;
        uirep_failed: c_int = STATE.neighbours.replay_failed;
        uirep_families: c_uint = STATE.neighbours.replay_families;
        uirep_ui_depth: Volatile<c_long> = STATE.neighbours.replay_ui_depth;
        pilot_absent: c_uint = STATE.presence.absent;
        pilot_rejoin: c_uint = STATE.presence.rejoin;
        pilot_from: [u64; PILOT_SLOTS] = STATE.presence.from;
        pilot_until: [u64; PILOT_SLOTS] = STATE.presence.until;
        pilot_enroll: [u64; PILOT_SLOTS] = STATE.presence.enroll;
        pilot_absent_skips: Volatile<i64> = STATE.presence.absent_skips;
        pilot_dropped: c_uint = STATE.presence.dropped;
        pilot_drop_from: [u64; PILOT_SLOTS] = STATE.presence.drop_from;
        pilot_drop_skips: Volatile<i64> = STATE.presence.drop_skips;
        pilot_view_present: c_int = STATE.presence.view_present;
        pjoin_park_tick: u64 = STATE.join.park_tick;
        pjoin_last_park: u64 = STATE.join.last_park;
        pjoin_parks: Volatile<i64> = STATE.join.parks;
        pjoin_controls: [c_char; 192] = STATE.join.controls;
        pjoin_in_window_diag: c_int = STATE.join.in_window_diag;
        pjoin_resume_pending: c_int = STATE.join.resume_pending;
        pjoin_resume_done: c_int = STATE.join.resume_done;
        pjoin_slotk_quats: c_int = STATE.join.slotk_quats;
        pjoin_slotk_mask: c_uint = STATE.join.slotk_mask;
        pilot_early: c_int = STATE.window.early;
        pilot_highway_ticks: Volatile<i64> = STATE.counters.highway_ticks;
        pilot_highway_first: u64 = STATE.highway.first;
        pilot_highway_slot: c_uint = STATE.highway.slot;
        pilot_slots_made: Volatile<i64> = STATE.counters.made;
        pilot_bare: Volatile<i64> = STATE.counters.bare;
        pmag_feedback_test: Option<extern "C" fn(c_int)> = STATE.magnet.feedback_test;
        pmag_own: Volatile<i64> = STATE.magnet.own;
        pmag_kept: Volatile<i64> = STATE.magnet.kept;
        pmag_plain: Volatile<i64> = STATE.magnet.plain;
        pmag_pins_state: c_int = STATE.magnet.pins_state;
    }
    functions {
        fn pmag_text(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, magnet_apply::report);
        fn pmag_call_target(site: c_uint) -> u32 = x4_needs::magnet_target(site);
        fn pmag_pins() -> c_int = flag(magnet_apply::pins());
        fn pmag_key_walk(handler: Opaque, kind: c_uint, id: c_int, value: u32) -> c_int =
            flag(magnet_apply::replay(Address::new(handler.value()), kind, id, value));
        fn pilot_stop_reason() -> c_uint = why_write::reason();
        fn pilot_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn pilot_pending(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::pending);
        fn pilot_frame_text(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::frame);
        fn pilot_why_text(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, why_write::write);
        fn pilot_capture_native(tick: u64, r: *mut Record, why: *mut CText) -> c_int =
            capture_result(proposal_read::native(tick, &mut slice_mut(r, 1)[0]), why);
        fn pilot_capture(tick: u64, out: *mut u8, why: *mut CText) -> c_int = capture(tick, out, why);
        fn pilot_pins() -> c_int = flag(x4_needs::registry_matches());
        fn pilot_capture_pins() -> c_int = flag(entry_install::capture_pins());
        fn pilot_suppress_pins() -> c_int = flag(entry_install::suppress_pins());
        fn pilot_install() -> c_int = flag(entry_install::install());
        fn pilot_owned() -> c_int = flag(entry_install::owned());
        fn pilot_restore_using(refresh: Option<extern "C" fn(c_char)>, count: *mut u32, present: c_int) =
            entry_restore::restore_using(controls(refresh, count, core::ptr::null(), present));
        fn pilot_restore() = entry_restore::restore();
        fn pilot_before_release_using(find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
            map: Opaque, player: *const c_void, controller: Opaque, refresh: Option<extern "C" fn(c_char)>,
            authority: Option<extern "C" fn(Opaque) -> u8>, count: *mut u32, contexts: *const u8,
            flight: *const u8) -> c_int = flag(release_apply::before_release(Pass {
                registry: Registry(find, map),
                player: Address::new(player as usize),
                authority: Authority(authority, controller),
                controls: controls(refresh, count, contexts, flag(!controller.is_null())),
                flight: Address::new(flight as usize),
            }));
        fn pilot_request(original: Option<extern "C" fn(Opaque, f64, c_int, f64) -> usize>,
            receiver: Opaque, value: f64, axis: c_int, epsilon: f64, caller: usize) -> usize =
            request_apply::dispatch(Request { original, receiver, value, axis, epsilon }, caller);
        fn pilot_player_controller() -> *mut u8 = x4_needs::player_controller().as_c();
        fn pilot_before_release() -> c_int = flag(release_apply::before_release(x4_needs::pass()));
        fn pilot_controls_withdraw(refresh: Option<extern "C" fn(c_char)>, contexts: *const u8,
            present: c_int) = controls(refresh, core::ptr::null_mut(), contexts, present).withdraw();
        fn pilot_controls_take(refresh: Option<extern "C" fn(c_char)>, count: *mut u32,
            contexts: *const u8, present: c_int) -> c_int =
            flag(controls(refresh, count, contexts, present).take());
        fn pilot_controls_check(refresh: Option<extern "C" fn(c_char)>, count: *mut u32,
            contexts: *const u8, flight: *const u8, authority: Option<extern "C" fn(Opaque) -> u8>,
            controller: Opaque, present: c_int) -> c_int =
            flag(controls(refresh, count, contexts, present)
                .check(Address::new(flight as usize), Authority(authority, controller)));
        fn pilot_controls_release(refresh: Option<extern "C" fn(c_char)>, count: *mut u32, present: c_int) =
            controls(refresh, count, core::ptr::null(), present).release();
        fn pilot_controls_ui_hold() -> c_int = flag(controls_apply::ui_hold());
        fn pjoin_note_controls(side: CText, tick: u64, count: *mut u32, contexts: *const u8, flight: *const u8,
            authority: Option<extern "C" fn(Opaque) -> u8>, controller: Opaque) =
            controls_apply::note(side, tick, Address::new(count as usize), Address::new(contexts as usize),
                Address::new(flight as usize), Authority(authority, controller));
        fn pilot_reverse(id: u64) -> u64 = reverse(id);
        fn pilot_slot_made(k: c_uint, runtime: u64) -> c_int = flag(slot_resolve::made(k, runtime));
        fn pilot_resolve(s: *mut PilotSlot, find: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>,
            map: Opaque, player: *const c_void) -> c_int =
            flag(slot_resolve::resolve(Slot(s), Registry(find, map), Address::new(player as usize)));
        fn pilot_stage_record(slot: c_uint, bytes: *const u8, now: u64) -> c_int =
            flag(records_latch::stage(slot, || *refer(bytes.cast::<Packet>()).expect("pilot packet"), now));
        fn pilot_frame_records(tick: u64) -> c_int = flag(records_apply::frame(tick));
        fn pilot_locals_pending(tick: u64) -> c_uint = records_latch::pending(tick);
        fn pilot_parse_manifest(text: *const c_char, ships: *mut u64, count: *mut c_uint) -> c_int =
            flag(parse_manifest(text, ships, count));
        fn pilot_config_valid(n: c_uint, kind: c_uint, lag: c_uint, begin: u64, end: u64,
            park: c_uint) -> c_int =
            flag(Window { source: kind, delay: lag, start: begin, stop: end, suppress: park }.valid(n));
        fn pilot_delay_covers(kind: c_uint, lag: c_uint, ahead: c_uint) -> c_int =
            flag(window_arm::covers(kind, lag, ahead));
        fn pilot_arm(text: *const c_char, kind: c_uint, lag: c_uint, begin: u64, end: u64,
            park: c_uint) -> c_int =
            flag(Window { source: kind, delay: lag, start: begin, stop: end, suppress: park }.arm(Manifest(text)));
        fn pilot_absent_arm2(mask: c_uint, rejoin: c_uint) -> c_int = flag(handover_apply::arm(mask, rejoin));
        fn pilot_handover_apply(slot: c_uint, first_tick: u64, now: u64) -> c_int =
            flag(handover_apply::handover(slot, first_tick, now));
        fn pilot_abort_apply(slot: c_uint, now: u64, lookahead: c_uint) -> c_int =
            flag(handover_apply::abort(slot, now, lookahead));
        fn pilot_absent_state(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, presence_write::state);
        fn pilot_absent_restore(text: *const c_char) -> c_int = flag(handover_apply::restore(Saved(text)));
        fn pilot_absent_text(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, presence_write::status);
        fn pilot_delay_for(capture: u64) -> c_uint = presence::delay_for(capture);
        fn pilot_slot_absent(slot: c_uint) -> c_int = flag(presence::absent(slot));
        fn pilot_slot_dropped(slot: c_uint, tick: u64) -> c_int = flag(presence::dropped(slot, tick));
        fn pilot_drop_note(mask: c_uint, capture: u64) = presence::note_drops(mask, capture);
        fn pilot_slot_present(slot: c_uint, tick: u64) -> c_int = flag(presence::present(slot, tick));
        fn pilot_slot_silent(slot: c_uint, tick: u64, delay_ticks: c_uint) -> c_int =
            flag(presence::silent(slot, tick, delay_ticks));
        fn pilot_slot_enrolled(slot: c_uint, tick: u64) -> c_int = flag(presence::enrolled(slot, tick));
        fn pilot_slot_someone(slot: c_uint, tick: u64) -> c_int = flag(presence::someone(slot, tick));
        fn pilot_quantize(value: f32) -> i16 = record_encode::quantize(value);
        fn pilot_axis(q: i16) -> f32 = targets_compute::axis(q);
        fn pilot_encode(r: *const Record, out: *mut u8) = encode(r, out);
        fn pilot_decode(input: *const u8, r: *mut Record) -> c_int = flag(decode(input, r));
        fn pilot_hex(input: *const u8, size: c_uint, out: *mut c_char) = hex(input, size, out);
        fn pilot_unhex(text: *const c_char, length: usize, out: *mut u8) -> c_int =
            flag(unhex(text, length, out));
        fn pilot_script(slot: c_uint, tick: u64, first_tick: u64, r: *mut Record) = {
            assert!(!r.is_null(), "pilot script record");
            put(r, script_compute::script(slot, tick, first_tick));
        };
        fn pilot_limits_valid(limits: *const f32) -> c_int =
            flag(targets_compute::limits_valid(refer(limits.cast::<[f32; 8]>()).expect("pilot limits")));
        fn pilot_target(r: *const Record, limits: *const f32, group: c_uint, axis: c_uint,
            forced: *mut c_int) -> f32 = target(r, limits, group, axis, forced);
    }
    lua {
        lua_pilot_magnet = magnet_apply::magnet;
        lua_pilot_inputs = lua_export::inputs;
        lua_pilot_absent = lua_export::absent;
        lua_pilot_handover = lua_export::handover;
        lua_pilot_abort = lua_export::abort;
        lua_pilot_absent_state = lua_export::absent_state;
        lua_pilot_absent_restore = lua_export::absent_restore;
        lua_pilot_inputs_status = lua_export::status;
        lua_pilot_inputs_frame = lua_export::frame;
        lua_pilot_capture = lua_export::capture;
        lua_pilot_apply = lua_export::apply;
        lua_pilot_pending = lua_export::pending;
        lua_pilot_ship = lua_export::ship;
        lua_pilot_slots_max = lua_export::slots_max;
        lua_pilot_native_capture = lua_export::native_capture;
        lua_pilot_why = lua_export::why;
        lua_arm_early = lua_export::arm_early;
    }
    imports {
        fn native_base() -> Address = "pnat_base";
        fn setter_bytes() -> *const u8 = "pmag_set_head";
        fn case_bytes() -> *const u8 = "pmag_case_head";
        fn host_player() -> Address = "pslot_p1";
        fn guest_player(k: c_uint) -> Address = "pslots[k].player";
        fn has_feedback_test() -> c_int = "pmag_feedback_test != NULL";
        fn feedback_test(value: c_int) = "pmag_feedback_test(value)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn count_own() = "InterlockedIncrement64(&pmag_own)";
        fn count_kept() = "InterlockedIncrement64(&pmag_kept)";
        fn count_plain() = "InterlockedIncrement64(&pmag_plain)";
        fn own_count() -> i64 = "pmag_own";
        fn kept_count() -> i64 = "pmag_kept";
        fn plain_count() -> i64 = "pmag_plain";
        fn accept_ui() -> c_int = "accept_ui()";
        fn count_failure() = "InterlockedIncrement64(&pilot_failures)";
        fn read_frame_applied() -> i64 = "InterlockedCompareExchange64(&pilot_frame_applied, 0, 0)";
        fn read_frame_receipt() -> i64 = "InterlockedCompareExchange64(&pilot_frame_receipt, 0, 0)";
        fn live_value() -> c_long = "pilot_live";
        fn applied_now() -> i64 = "pilot_frame_applied";
        fn receipt_now() -> i64 = "pilot_frame_receipt";
        fn applied_total() -> i64 = "pilot_applied";
        fn receipt_total() -> i64 = "pilot_receipt";
        fn calls_total() -> i64 = "pilot_calls";
        fn missing_total() -> i64 = "pilot_missing";
        fn late_total() -> i64 = "pilot_late";
        fn unresolved_total() -> i64 = "pilot_unresolved";
        fn no_solver_total() -> i64 = "pilot_no_solver";
        fn bad_limits_total() -> i64 = "pilot_bad_limits";
        fn forced_total() -> i64 = "pilot_forced";
        fn staged_total() -> i64 = "pilot_staged_count";
        fn capture_total() -> i64 = "pilot_captures";
        fn retakes_total() -> i64 = "pilot_controls_retakes";
        fn refreshes_total() -> i64 = "pilot_controls_refreshes";
        fn ui_passes_total() -> i64 = "pilot_controls_ui_passes";
        fn neutral_total() -> i64 = "pilot_neutral";
        fn open_value() -> i64 = "pilot_open";
        fn stage_text() -> CText = "pilot_stage";
        fn failure_total() -> i64 = "pilot_failures";
        fn slot_count_for(i: usize, group: c_uint) -> i64 = "pilot_slots[i].applied[group]";
        fn join_has_text() -> c_int = "pjoin_controls[0]";
        fn join_text() -> CText = "pjoin_controls";
        fn resume_why() -> CText = "pjoin_resume_why";
        fn drop_skips() -> i64 = "pilot_drop_skips";
        fn native_status_c(out: *mut c_char, capacity: usize) -> c_int = "pnat_status(out, capacity)";
        fn refusal_text_c(out: *mut c_char, capacity: usize) -> c_int = "pslot_refusal_text(out, capacity)";
        fn native_failed() -> c_int = "pnat_failed";
        fn stock_mode() -> c_int = "pnat_mode == PNAT_MODE_STOCK";
        fn replay_failed() -> c_int = "uirep_failed";
        fn chair_failed() -> c_int = "pchair_failed";
        fn helm_failed() -> c_int = "phelm_failed";
        fn tele_failed() -> c_int = "ptele_failed";
        fn foot_failed() -> c_int = "pfoot_failed";
        fn present_failed() -> c_int = "pres_failed";
        fn slots_failed() -> c_int = "pslot_failed";
        fn death_failed() -> c_int = "pdeath_failed";
        fn native_stage() -> CText = "pnat_stage";
        fn native_fail_stage() -> CText = "pnat_fail_stage";
        fn has_arm_why() -> c_int = "pstk_arm_why[0]";
        fn arm_why() -> CText = "pstk_arm_why";
        fn has_changes() -> c_int = "pnat_changed[0]";
        fn changes() -> CText = "pnat_changed";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn foot_stage() -> CText = "pfoot_stage";
        fn foot_why() -> CText = "pfoot_why";
        fn foot_state() -> c_uint = "pfoot_state";
        fn foot_entries() -> c_uint = "pfoot_entries";
        fn foot_late() -> i64 = "pfoot_entries_late";
        fn bodies_armed() -> c_int = "pfbody_armed";
        fn bodies_stage() -> CText = "pfbody_stage";
        fn bodies_why() -> CText = "pfbody_why";
        fn bodies_mask() -> c_uint = "pfbody_mask";
        fn foot_slots_armed() -> c_int = "pfslot_armed";
        fn foot_slots_stage() -> CText = "pfslot_stage";
        fn foot_slots_why() -> CText = "pfslot_why";
        fn slots_mask() -> c_uint = "pslot_mask";
        fn walking(slot: c_uint) -> c_int = "pfslots[slot].walking";
        fn tele_armed() -> c_int = "ptele_armed";
        fn tele_stage() -> CText = "ptele_stage";
        fn tele_why() -> CText = "ptele_why";
        fn failed_slot() -> c_uint = "ptele_failed_slot";
        fn slots_armed() -> c_int = "pslot_armed";
        fn slots_stage() -> CText = "pslot_stage";
        fn slots_why() -> CText = "pslot_why";
        fn leave_last() -> CText = "pslot_leave_last";
        fn death_armed() -> c_int = "pdeath_armed";
        fn death_stage() -> CText = "pdeath_stage";
        fn death_why() -> CText = "pdeath_why";
        fn present_armed() -> c_int = "pres_armed";
        fn present_stage() -> CText = "pres_stage";
        fn present_why() -> CText = "pres_why";
        fn sound_armed() -> c_int = "psctx_armed_any()";
        fn sound_why() -> CText = "psctx_check_why";
        fn replay_armed() -> c_int = "uirep_armed";
        fn replay_stage() -> CText = "uirep_stage_name";
        fn replay_why() -> CText = "uirep_why";
        fn native_mode() -> c_int = "pnat_mode == PNAT_MODE_NATIVE";
        fn native_hold() -> c_int = "pnat_ui_hold()";
        fn fire_buttons() -> u8 = "pnat_fire_buttons()";
        fn capture_requests() -> c_int = "pnat_capture_requests";
        fn is_player(i: usize) -> c_uint = "pilot_slots[i].player";
        fn requests(tick: u64, limits: &[f32; 8], r: &mut Record) =
            "pnat_request_record(tick, *limits, r)";
        fn count_neutral() = "InterlockedIncrement64(&pilot_neutral)";
        fn count_capture() = "InterlockedIncrement64(&pilot_captures)";
        fn set_capture(i: usize, tick: u64) = "(pilot_locals[i].capture = tick)";
        fn set_apply(i: usize, tick: u64) = "(pilot_locals[i].apply = tick)";
        fn use_local(i: usize) = "(pilot_locals[i].used = 1)";
        fn save_local(i: usize, packet: &[u8; 28]) = "memcpy(pilot_locals[i].bytes, *packet, PILOT_RECORD_BYTES)";
        fn request_pins() -> c_int = "request_pins()";
        fn swap_request(expected: u64, next: u64) -> c_int = "request_swap(expected, next)";
        fn set_entry_owner(value: c_long) = "InterlockedExchange(&pilot_entry_owner, value)";
        fn restore_native() = "pnat_restore()";
        fn native_restored() -> c_int = "pnat_restored";
        fn open_calls() -> i64 = "InterlockedCompareExchange64(&pilot_open, 0, 0)";
        fn join_base() -> u64 = "join_tick_base()";
        fn resume(tick: u64, controller: Address) -> c_int = "pjoin_resume(tick, controller)";
        fn native_armed() -> c_int = "pnat_armed";
        fn native_pass(tick: u64, controller: Address, refresh: Option<extern "C" fn(c_char)>,
            count: Address, contexts: Address, flight: Address,
            authority: Option<extern "C" fn(Opaque) -> u8>) -> c_int =
            "pnat_pass(tick, controller, refresh, (uint32_t *)count, contexts, flight, authority)";
        fn publish_live(value: c_long) = "InterlockedExchange(&pilot_live, value)";
        fn clear_applied() = "InterlockedExchange64(&pilot_frame_applied, 0)";
        fn clear_receipt() = "InterlockedExchange64(&pilot_frame_receipt, 0)";
        fn set_death_find(f: Option<extern "C" fn(Opaque, u64, c_uint) -> Opaque>) = "(pdeath_find = f)";
        fn set_death_map(map: Opaque) = "(pdeath_map = map)";
        fn set_death_player(p: Address) = "(pdeath_player = p)";
        fn slot_at(i: c_uint) -> *mut PilotSlot = "&pilot_slots[i]";
        fn record_at(i: usize) -> *const Record = "&pilot_slots[i].record";
        fn native_owner(obj: Opaque) -> Address = "pnat_request_owner(obj)";
        fn native_request(original: Option<extern "C" fn(Opaque, f64, c_int, f64) -> usize>,
            obj: Opaque, value: f64, axis: c_int, epsilon: f64, controller: Address) -> usize =
            "pnat_request(original, obj, value, axis, epsilon, controller)";
        fn live() -> c_long = "InterlockedCompareExchange(&pilot_live, 0, 0)";
        fn site(caller: usize, group: &mut c_uint, axis: &mut c_uint) -> c_int =
            "request_site(caller, group, axis)";
        fn enter_request() = "InterlockedIncrement64(&pilot_open)";
        fn leave_request() = "InterlockedDecrement64(&pilot_open)";
        fn count_request() = "InterlockedIncrement64(&pilot_calls)";
        fn driving(i: usize) -> c_uint = "pilot_slots[i].driving";
        fn slot_solver(i: usize) -> Address = "pilot_slots[i].solver";
        fn slot_agent(i: usize) -> Address = "pilot_slots[i].agent";
        fn count_bad_limits() = "InterlockedIncrement64(&pilot_bad_limits)";
        fn slot_applied(i: usize, group: c_uint) = "InterlockedIncrement64(&pilot_slots[i].applied[group])";
        fn frame_applied() = "InterlockedIncrement64(&pilot_frame_applied)";
        fn count_applied() = "InterlockedIncrement64(&pilot_applied)";
        fn frame_mix(value: i64) = "InterlockedExchangeAdd64(&pilot_frame_receipt, value)";
        fn add_mix(value: i64) = "InterlockedExchangeAdd64(&pilot_receipt, value)";
        fn count_forced() = "InterlockedIncrement64(&pilot_forced)";
        fn keep_counter(p: Address) = "(pilot_controls_counter_ptr = (uint32_t *)p)";
        fn counter() -> Address = "(unsigned char *)pilot_controls_counter_ptr";
        fn read_seen(p: Address) -> c_int = "read_local(p, &pilot_controls_seen, 4)";
        fn count_retake() = "InterlockedIncrement64(&pilot_controls_retakes)";
        fn count_refresh() = "InterlockedIncrement64(&pilot_controls_refreshes)";
        fn count_ui_pass() = "InterlockedIncrement64(&pilot_controls_ui_passes)";
        fn reverse(id: u64) -> u64 = "world_identity_reverse(id)";
        fn mark_renewed(s: *mut PilotSlot) = "(s->renewed = 1)";
        fn count_made() = "InterlockedIncrement64(&pilot_slots_made)";
        fn identity(id: u64) -> u64 = "world_identity_lookup(id)";
        fn clear_flight(s: *mut PilotSlot) = "(s->object = s->agent = s->solver = NULL)";
        fn clear_resolution(s: *mut PilotSlot) = "(s->resolved = s->player = 0)";
        fn set_found(s: *mut PilotSlot, object: Address) = "(s->found = object)";
        fn set_reason(s: *mut PilotSlot, why: CText) = "(s->why = why)";
        fn slot_dead(s: *mut PilotSlot) -> c_uint = "s->dead";
        fn slot_reversed(s: *mut PilotSlot) -> c_uint = "s->reversed";
        fn slot_saved(s: *mut PilotSlot) -> u64 = "s->saved";
        fn slot_runtime(s: *mut PilotSlot) -> u64 = "s->runtime";
        fn set_runtime(s: *mut PilotSlot, id: u64) = "(s->runtime = id)";
        fn mark_reversed(s: *mut PilotSlot) = "(s->reversed = 1)";
        fn slot_renewed(s: *mut PilotSlot) -> c_uint = "s->renewed";
        fn slot_bare(s: *mut PilotSlot) -> c_uint = "s->bare";
        fn slot_seen(s: *mut PilotSlot) -> c_uint = "s->seen";
        fn slot_index(s: *mut PilotSlot) -> c_uint =
            "s >= pilot_slots && s < pilot_slots + PILOT_SLOTS ? (unsigned)(s - pilot_slots) : PILOT_SLOTS";
        fn mark_bare_slot(s: *mut PilotSlot) = "(s->bare = 1)";
        fn set_bare_reason(s: *mut PilotSlot, why: CText) = "(s->bare_why = why)";
        fn count_bare() = "InterlockedIncrement64(&pilot_bare)";
        fn count_highway() = "InterlockedIncrement64(&pilot_highway_ticks)";
        fn set_object(s: *mut PilotSlot, object: Address) = "(s->object = object)";
        fn set_agent(s: *mut PilotSlot, agent: Address) = "(s->agent = agent)";
        fn set_solver(s: *mut PilotSlot, solver: Address) = "(s->solver = solver)";
        fn mark_resolved(s: *mut PilotSlot) = "(s->resolved = 1)";
        fn mark_seen(s: *mut PilotSlot) = "(s->seen = 1)";
        fn set_player(s: *mut PilotSlot, player: c_uint) = "(s->player = player)";
        fn own_slot() -> c_uint = "stats.slot";
        fn local_used(i: usize) -> c_uint = "pilot_locals[i].used";
        fn local_apply(i: usize) -> u64 = "pilot_locals[i].apply";
        fn local_capture(i: usize) -> u64 = "pilot_locals[i].capture";
        fn local_bytes(i: usize) -> *const u8 = "pilot_locals[i].bytes";
        fn free_local(i: usize) = "(pilot_locals[i].used = 0)";
        fn staged_bytes(i: usize, j: usize) -> *mut u8 = "pilot_ring[i].bytes[j]";
        fn staged_tick(i: usize) -> u64 = "pilot_ring[i].tick";
        fn staged_mask(i: usize) -> c_uint = "pilot_ring[i].present";
        fn clear_entry(i: usize) = "memset(&pilot_ring[i], 0, sizeof(pilot_ring[i]))";
        fn set_staged_tick(i: usize, tick: u64) = "(pilot_ring[i].tick = tick)";
        fn add_staged(i: usize, bit: c_uint) = "(pilot_ring[i].present |= bit)";
        fn save_record(i: usize, r: &Record) = "(pilot_slots[i].record = *r)";
        fn resolved(i: usize) -> c_uint = "pilot_slots[i].resolved";
        fn has_solver(i: usize) -> c_int = "pilot_slots[i].solver != NULL";
        fn set_driving(i: usize, value: c_uint) = "(pilot_slots[i].driving = value)";
        fn count_staged() = "InterlockedIncrement64(&pilot_staged_count)";
        fn count_late() = "InterlockedIncrement64(&pilot_late)";
        fn count_dropped() = "InterlockedIncrement64(&pilot_drop_skips)";
        fn count_absent() = "InterlockedIncrement64(&pilot_absent_skips)";
        fn count_missing() = "InterlockedIncrement64(&pilot_missing)";
        fn count_no_solver() = "InterlockedIncrement64(&pilot_no_solver)";
        fn count_unresolved() = "InterlockedIncrement64(&pilot_unresolved)";
        fn early() -> c_int = "pilot_early";
        fn lookahead() -> c_uint = "wire_lookahead";
        fn running() -> c_int = "stats.active";
        fn boot_mode() -> c_int = "boot_mode";
        fn phase() -> c_int = "boot_phase";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn has_thunk() -> c_int = "thunk != NULL";
        fn path_installed() -> c_int = "path_installed";
        fn path_options() -> c_uint = "path_options";
        fn identity_installed() -> c_int = "world_identity_installed";
        fn request_enabled() -> c_int = "!!(boot_options & REQUEST_OPTION)";
        fn entry_owner() -> c_long = "InterlockedCompareExchange(&pilot_entry_owner, 0, 0)";
        fn saved_id(i: usize) -> u64 = "pilot_slots[i].saved";
        fn set_saved_id(i: usize, id: u64) = "(pilot_slots[i].saved = id)";
        fn clear_slots() = "memset(pilot_slots, 0, sizeof(pilot_slots))";
        fn clear_staged() = "memset(pilot_ring, 0, sizeof(pilot_ring))";
        fn clear_locals() = "memset(pilot_locals, 0, sizeof(pilot_locals))";
        fn clear_drop_ticks() = "memset(pilot_drop_from, 0, sizeof(pilot_drop_from))";
        fn clear_drop_skips() = "(pilot_drop_skips = 0)";
        fn clear_highway_ticks() = "(pilot_highway_ticks = 0)";
        fn clear_provider() = "(void)(pilot_delay_of = NULL, pilot_quiet_of = NULL)";
        fn set_stage(value: CText) = "(pilot_stage = value)";
        fn issued() -> u64 = "stats.issued";
        fn clear_skips() = "(pilot_absent_skips = 0)";
        fn skips() -> i64 = "pilot_absent_skips";
        fn set_first(i: usize, tick: u64) = "(pilot_from[i] = tick)";
        fn set_until(i: usize, tick: u64) = "(pilot_until[i] = tick)";
        fn set_enrollment(i: usize, tick: u64) = "(pilot_enroll[i] = tick)";
        fn scan_mask(text: *const c_char, mask: &mut c_uint, used: &mut c_int) -> c_int =
            "sscanf(text, \"1|%x%n\", mask, used)";
        fn scan_triple(text: *const c_char, a: &mut i64, b: &mut i64, c: &mut i64, used: &mut c_int) -> c_int =
            "sscanf(text, \"|%lld,%lld,%lld%n\", (long long *)a, (long long *)b, (long long *)c, used)";
        fn has_delay_provider() -> c_int = "pilot_delay_of != NULL";
        fn capture_delay(tick: u64) -> c_uint = "pilot_delay_of(tick)";
        fn drop_from(i: usize) -> u64 = "pilot_drop_from[i]";
        fn set_drop_from(i: usize, tick: u64) = "(pilot_drop_from[i] = tick)";
        fn first(i: usize) -> u64 = "pilot_from[i]";
        fn until(i: usize) -> u64 = "pilot_until[i]";
        fn enrollment(i: usize) -> u64 = "pilot_enroll[i]";
    }
    c_vars {
        pins_state: c_int = "pmag_pins_state";
        restored: c_int = "pilot_restored";
        capture_checked: c_int = "pilot_capture_checked";
        suppress_checked: c_int = "pilot_suppress_checked";
        original_word: u64 = "pilot_original_word";
        patched_word: u64 = "pilot_patched_word";
        restore_open: Volatile<i64> = "pilot_restore_open";
        installed: c_int = "pilot_installed";
        resume_done: c_int = "pjoin_resume_done";
        resume_pending: c_int = "pjoin_resume_pending";
        resume_enabled: c_int = "pjoin_in_window_diag";
        park_tick: u64 = "pjoin_park_tick";
        frame_tick: u64 = "pilot_frame_tick";
        frames: u64 = "pilot_frames";
        controls_owned: c_int = "pilot_controls_owned";
        controls_base: u32 = "pilot_controls_base";
        controls_seen: u32 = "pilot_controls_seen";
        controls_contexts: c_uint = "pilot_controls_contexts";
        controls_flight: c_uint = "pilot_controls_flight";
        controls_present: c_int = "pilot_controls_present";
        controls_authority: c_uint = "pilot_controls_authority";
        join_controls: [c_char; 192] = "pjoin_controls";
        stock: c_uint = "pilot_stock_slots";
        replay: c_int = "adapt_replay";
        slot_count: c_uint = "pilot_slot_count";
        source: c_uint = "pilot_source";
        start: u64 = "pilot_start";
        stop: u64 = "pilot_stop";
        suppress: c_uint = "pilot_suppress";
        held: c_int = "pilot_held";
        armed: c_int = "pilot_armed";
        highway_first: u64 = "pilot_highway_first";
        highway_slot: c_uint = "pilot_highway_slot";
        rejoin_mask: c_uint = "pilot_rejoin";
        delay: c_uint = "pilot_delay";
        absent: c_uint = "pilot_absent";
        dropped: c_uint = "pilot_dropped";
        view_present: c_int = "pilot_view_present";
    }
    constants {
        PSTK_STATE = magnet_apply::STATE_EVENT;
        PMAG_SET = x4_needs::SET_MAGNET;
        PMAG_FLAG = x4_needs::MAGNET_FLAG;
        PMAG_SOUND = x4_needs::MAGNET_SOUND;
        PMAG_HANDLER = x4_needs::MAGNET_HANDLER;
        PMAG_STATE = x4_needs::MAGNET_STATE;
        PMAG_CASE = x4_needs::MAGNET_CASE;
        PMAG_CASE_CALL = x4_needs::MAGNET_SET_CALL;
        PMAG_FEEDBACK_CALL = x4_needs::MAGNET_FEEDBACK_CALL;
        PMAG_FEEDBACK = x4_needs::FEEDBACK;
        PMAG_MANAGER = x4_needs::MANAGER;
        VPL_UNIVERSE = x4_needs::UNIVERSE;
        VPS_SINGLETON = x4_needs::SINGLETON;
        PNAT_STOP_REASON = why_write::NATIVE_STOP;
        PSTK_STOP_REASON = why_write::STOCK_STOP;
        PFOOT_STOP_REASON = why_write::FOOT_STOP;
        REQUEST_RVA = x4_needs::REQUEST;
        REQUEST_TRAMPOLINE = x4_needs::TRAMPOLINE;
        REQUEST_DISPATCH = x4_needs::DISPATCH;
        PILOT_DOMAIN = DOMAIN;
        PILOT_LIMITS = x4_needs::LIMITS;
        DOCK_CONTROLLER_VTABLE = x4_needs::DOCK;
        UNDOCK_CONTROLLER_VTABLE = x4_needs::UNDOCK;
        HIGHWAY_SHIP_CONTROLLER_VTABLE = x4_needs::HIGHWAY;
        PILOT_RING = RING;
        PILOT_LOCAL_RING = LOCAL_RING;
        PILOT_SOURCE_SCRIPT = SCRIPT;
        PILOT_SOURCE_WIRE = WIRE;
        PILOT_DELAY_MIN = DELAY_MIN;
        PILOT_DELAY_MAX = DELAY_MAX;
        PILOT_SUPPRESS_LEAD = SUPPRESS_LEAD;
        PILOT_TICK_MAX = TICK_MAX;
        PILOT_SLOTS = SLOTS;
        PILOT_HANDOVER_LEAD = HANDOVER_LEAD;
        PILOT_RECORD_BYTES = BYTES;
        PILOT_RECORD_VERSION = VERSION;
        PILOT_MODE_ASSIST = ASSIST;
        PILOT_MODE_BOOST = BOOST;
        PILOT_MODE_TRAVEL = TRAVEL;
        PILOT_MODE_TARGET_UNMAPPED = UNMAPPED;
        PILOT_MODE_KNOWN = KNOWN;
    }
    layouts {
        #[c_typedef] type pilot_record = Record {
            mode: mode, buttons: buttons, capture16: capture16, q: q, pad: pad, target: target
        };
        #[c_typedef] type pilot_slot = PilotSlot {
            saved: saved, runtime: runtime, object: object, agent: agent, solver: solver, record: record,
            resolved: resolved, driving: driving, player: player, reversed: reversed, seen: seen, dead: dead,
            renewed: renewed, bare: bare, why: why, bare_why: bare_why, found: found, applied: applied
        };
        #[c_typedef] type pilot_staged = PilotStaged { tick: tick, present: present, bytes: bytes };
        #[c_typedef] type pilot_local = PilotLocal { capture: capture, apply: apply, used: used, bytes: bytes };
    }
}
