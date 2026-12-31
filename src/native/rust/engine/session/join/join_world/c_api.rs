//! What the C unit sees of join world while C code still reads it (tools/dev/rust_shell.py): the package's shape
//! checks (session/join/join/package_read.h and the net lane's Rust call them by their C names) and the record
//! orders the captures sort by; the JOIN status row's join world texts (session/join/join/status.h); and what join
//! world takes from its C parts: the steering tables, the capture's timings, the admission's counts.
use core::ffi::CStr;

use crate::win_ffi::{c_long, c_ulong};
use x4::Address;
use x4::Row;
use x4::c::*;

// admit/ (cx-scripts)
use super::admit::world;

// admit/ (cx-join3)
use super::admit::anit;

use super::admit::views as av;

use super::admit::attention;
// admit/ (cx-join2)
use super::admit::grav;

// admit/ (cx-join)
use super::admit::steering_splines as ss;

use super::admit::flight_routes as fr;

use super::admit::records::{Extra, ExtraGroup, IdRecord, PathNode};
use super::admit::{self, created_paths as cp, highways_navigation as hn};

use super::agent_state::{self, T1Item};
use super::animation_capture;
use super::avoidance_refresh as avdc;
use super::connections_warps;
use super::deferred_posts;
use super::events_capture::{self, Census};
use super::flight_read::{self, AGENT_WAYPOINT};
use super::health_read::{self, ShieldRead};
use super::listener_key;
use super::listener_order;
use super::listener_sources;
use super::native_calls as native;
use super::nav_capture;
use super::object_find;
use super::objects_reset;
use super::omega_switched;
use super::path_capture::{self, Batch};
use super::poses_restore::{self, GravdKeep, GravpSettled, settled_order};
use super::radar_capture;
use super::radar_units;
use super::radar_views;
use super::records::*;
use super::route_capture::{self, Entry, PARAM_OBJECT, PARAM_SPAN, ROUTE_SUBSIZE};
use super::shapes_census::{self, bullet_order, evqt_order, gravd_order, gravn_order, gravp_order};
use super::shapes_flight::{
    self, FLIGHT_BEZIER_AT, FLIGHT_LINEAR, PATH_BATCHES_MAX, PATH_LIST_MAX, STEER_VTABLE,
};
use super::solver_capture;
use super::state;
use super::static_movement;
use super::status_write;
use super::steer_capture;
use super::steers_carry::{STEER_LIST, STEER_NCLASSES, STEER_NRANGES, class_index, steer_bytes};
use super::views_weapons::{self, SpecEntry, ViewkCand};
use super::x4_needs;
use super::zone_tables;

// admit/ (cx-scripts)
/// Run admission with the same stack-local join_tables as the C caller.
extern "C" fn world_with_ids(s: *mut JoinTables, mine: *mut JoinTables, strict: c_int) -> c_int {
    world::apply(Tables(s), Tables(mine), is(strict))
}

/// Report the first strict mismatch through the join's own failure path.
pub fn world_mismatch(detail: &CStr) -> c_int {
    world_mismatch_c(detail.as_ptr())
}

// admit/ (cx-join3)
/// Increment the caller's count only on an equal group, including those beyond the output limit.
fn anit_equal_out(equal: *mut u64) {
    let count = Word::from_c(equal).expect("ANIT equal count");
    count.set(count.get().wrapping_add(1));
}

/// The joiner's temporary event list. JOIN_PUSH owns its growth policy and failure behavior.
#[derive(Default)]
pub struct LocalEvents {
    /// C heap array, null until the first successful push.
    rows: *mut EvqtRecord,
    /// Number of initialized records.
    len: u32,
    /// Allocated space in records.
    cap: u32,
}

impl LocalEvents {
    /// Try the same allocation and append as the diagnostic, up to its record limit.
    pub fn push(&mut self, r: &EvqtRecord) -> bool {
        self.len < anit::DIFF_CAP && is(local_event_push_c(&mut self.rows, &mut self.len, &mut self.cap, r))
    }

    /// Sort the initialized prefix by the capture's comparator.
    pub fn sorted(&mut self) -> &[EvqtRecord] {
        let rows = slice_mut(self.rows, self.len as usize);
        x4::crt::sort(rows, evqt_order);
        rows
    }
}

impl Drop for LocalEvents {
    /// Release the list after the last diagnostic write.
    fn drop(&mut self) {
        scratch_free_c(self.rows.cast());
    }
}

/// Send one complete or truncated EVQT line to the replaceable crash note writer.
pub fn evqt_diff_write(bytes: &[u8]) {
    let (text, n) = (bytes.as_ptr().cast(), bytes.len() as c_int);
    match state::JOIN_EVQT_DIFF_WRITE.get() {
        Some(write) => write(text, n),
        None => crash_note_write_c(text, n),
    }
}

/// SetAttention's PostEvent sites to the thunk (1) and back (0): the installed swap, else the join's own.
pub fn attn_post_swap(on: c_int) -> c_int {
    match state::JOIN_ATTN_POST_SWAP.get() {
        Some(swap) => swap(on),
        None => attn_post_swap_native_c(on),
    }
}

/// Read the whole child list into the original shared array with a single call.
pub fn read_view_children(begin: usize, n: usize) -> bool {
    let bytes = slice_mut(grav_ids_c().cast::<u8>(), n * size_of::<u64>());
    reader().read_into(Address::new(begin), bytes)
}

/// Send one diagnostic with its exact byte count to the crash note.
pub fn admission_note(bytes: &[u8]) {
    admission_note_c(bytes.as_ptr().cast(), bytes.len() as c_int);
}

/// Compare the session's bullets against a fresh zeroed C table on the stack.
extern "C" fn compare_bullets(s: *mut JoinTables, own: *mut JoinTables) {
    av::admit_bullets(Tables(s), Tables(own));
}

/// Write a C caller's bullet line, leaving all other arguments unread if the limit was reached.
fn bullet_line_out(
    lines: &mut c_uint,
    side: *const c_char,
    why: *const c_char,
    r: *const BulletRecord,
    more: *const c_char,
) {
    if *lines < av::BULLET_LINES {
        av::bullet_line(
            lines,
            x4::CText::from_c(side),
            x4::CText::from_c(why),
            refer(r).expect("bullet record"),
            cstr_bounded(more, 639),
        );
    }
}

/// Reserve a sample row before writing it, as in the admission's inline snprintf calls.
pub fn next_attn_row() -> Row<'static> {
    Row::begin_c(next_attn_row_c(), admission_capacity_c())
}

// admit/ (cx-join2)
/// The prefix of the admission's C scratch holding contacts, sources or neighbouring group indices.
pub fn radar_output(n: usize) -> &'static mut [u64] {
    assert!(n <= radar_capture::GRAV_CONTACTS_MAX as usize);
    slice_mut(radar_output_c(), n)
}

/// Order the indices as C does, including the joiner's private comparison copy.
pub fn sort_radar_ids(ids: &mut [u64]) {
    if ids.len() > 1 {
        sort_radar_ids_c(ids.as_mut_ptr(), ids.len());
    }
}

/// Read one prefix of an array of 64-bit indices through the join's replaceable reader.
pub fn read_radar_ids(at: Address, ids: &mut [u64]) -> bool {
    ids.is_empty() || reader().read_into(at, slice_mut(ids.as_mut_ptr().cast(), size_of_val(ids)))
}

/// Write the populated part of the admission's output array in one guarded call.
pub fn poke_radar_ids(at: Address, n: usize) -> bool {
    is(poke_bytes(at.value(), radar_output_c().cast(), n * size_of::<u64>()))
}

/// Compare every byte, including the two explicit padding bytes in the package.
pub fn same_shot(own: &ShootRecord, want: &ShootRecord) -> bool {
    is(same_shot_c(own, want))
}

/// Replace one complete cache specification entry.
pub fn poke_spec(at: Address, entry: &SpecEntry) -> bool {
    is(poke_spec_c(at.value(), entry))
}

// admit/ (cx-join)
/// Main-thread solver buffers for the bytes to install and a snapshot of the joiner's block.
pub fn solver_buffers() -> (&'static mut [u8], &'static mut [u8]) {
    (
        slice_mut(solver_buffer_c(), SOLVER_BYTES),
        slice_mut(state::JOIN_SOLVER_OWN.as_ptr().cast(), SOLVER_BYTES),
    )
}

/// The shared SPLM scratch areas, limited to this spline's sizes.
pub fn splm_buffers(segments: u32, pairs: u32) -> (&'static mut [u8], &'static mut [u8]) {
    let segs = slice_mut(splm_segments_c(), segments as usize * FLIGHT_SEGMENT);
    let pairs = slice_mut(splm_pairs_c(), pairs as usize * 8);
    (segs, pairs)
}

/// Read one route deque with the capture helper, preserving its count even on refusal.
pub fn splm_deque(at: Address, n: &mut u32) -> bool {
    let mut blocks = [0usize; SPLM_ENTRIES as usize];
    is(splm_deque_c(at, blocks.as_mut_ptr(), SPLM_ENTRIES, n))
}

/// Storage for the sources and types to remove before reposting the session's timed events.
pub fn evqt_buffers() -> (&'static mut [usize], &'static mut [u32]) {
    (
        slice_mut(ss::EVQT_SOURCES.as_ptr().cast(), ss::PAIRS),
        slice_mut(ss::EVQT_TYPES.as_ptr().cast(), ss::PAIRS),
    )
}

/// Reuse the capture's scratch arrays for the joiner's rebased segments and pair blocks.
pub fn flight_buffers(segments: usize, pairs: usize) -> (&'static mut [u8], &'static mut [u8]) {
    (slice_mut(flight_segments_c(), segments * FLIGHT_SEGMENT), slice_mut(flight_pairs_c(), pairs * 8))
}

/// The AGENT field names (C's join_agent_field_names): the values, the flags, then the waypoints, the pending
/// state, the group's members, the formation, the updates since the last flag was set and the limits of its making.
pub const AGENT_FIELD_NAMES: [&CStr; 43] = [
    c"a340",
    c"a344",
    c"a348",
    c"a34c",
    c"a358",
    c"a35c",
    c"a360",
    c"a364",
    c"a36c",
    c"a38c",
    c"a390",
    c"a4c8",
    c"a4d8",
    c"a504",
    c"a518",
    c"a51c",
    c"a520",
    c"af34",
    c"b4d0",
    c"b4d1",
    c"b4d2",
    c"b4d3",
    c"bf33",
    c"bf5e",
    c"bf5f",
    c"bf77",
    c"bf79",
    c"bf7a",
    c"waypoints",
    c"pending",
    c"members",
    c"formation",
    c"af6c",
    c"a4e0",
    c"a4e4",
    c"a4e8",
    c"a4ec",
    c"a510",
    c"a514",
    c"a4f8",
    c"a4fc",
    c"a500",
    c"a50c",
];

/// The PARAM slot roles (C's join_param_roles).
const PARAM_ROLE_NAMES: [&CStr; PARAM_ROLES] = [c"read", c"write", c"own"];

/// The original Agent field name in a diagnostic.
pub fn agent_name(field: u32) -> x4::CText {
    x4::CText::of(AGENT_FIELD_NAMES[field as usize])
}

/// The original parameter role name in a diagnostic.
pub fn param_role(role: u32) -> x4::CText {
    x4::CText::of(PARAM_ROLE_NAMES[role as usize])
}

/// Give the C caller the same sticky flags when either vector changes.
fn flight_put_out(
    place: Address,
    element: u32,
    data: *const u8,
    n: u32,
    allocated: &mut c_int,
    changed: &mut c_int,
) -> c_int {
    let mut update = fr::Update::default();
    let bytes = slice(data, n as usize * element as usize);
    let result = update.put(place, element as usize, bytes);
    if update.allocated {
        *allocated = 1;
    }
    if update.changed {
        *changed = 1;
    }
    match result {
        Ok(()) => 1,
        Err(fr::PutError::Shape) => 0,
        Err(fr::PutError::Alloc) => -1,
    }
}

/// A temporary C allocation. The zero-length representation is a null pointer.
pub struct Scratch<T: x4::mem::Plain> {
    /// Owned by the admission until the C free.
    at: *mut T,
    /// Number of allocated entries.
    count: usize,
}

impl<T: x4::mem::Plain> Scratch<T> {
    /// A null pointer with no entries.
    pub fn empty() -> Self {
        Self { at: core::ptr::null_mut(), count: 0 }
    }

    /// Zeroed scratch space, distinguishing an empty list from an allocation failure.
    pub fn zeroed(count: usize) -> Option<Self> {
        if count == 0 {
            return Some(Self::empty());
        }
        let at = scratch_calloc_c(count, size_of::<T>()).cast::<T>();
        (!at.is_null()).then_some(Self { at, count })
    }

    /// Grow a record list without losing the previous allocation on failure.
    pub fn grow(&mut self, count: usize) -> bool {
        let at = scratch_grow_c(self.at.cast(), count * size_of::<T>()).cast::<T>();
        if at.is_null() {
            return false;
        }
        self.at = at;
        self.count = count;
        true
    }

    /// Store a new entry in uninitialized or zeroed space.
    pub fn put(&mut self, index: usize, value: T) {
        assert!(index < self.count);
        Address::new(self.at as usize).offset(index * size_of::<T>()).store_plain(value);
    }

    /// The initialized prefix.
    pub fn prefix(&mut self, len: usize) -> &mut [T] {
        assert!(len <= self.count);
        slice_mut(self.at, len)
    }

    /// Entries of a fully initialized scratch array.
    pub fn entries(&mut self) -> &mut [T] {
        self.prefix(self.count)
    }
}

impl<T: x4::mem::Plain> Drop for Scratch<T> {
    /// Release the temporary C block.
    fn drop(&mut self) {
        scratch_free_c(self.at.cast());
    }
}

/// The pending ring in its original order, with the capture reader's checks and failure notes.
pub fn pending_ring(sentinel: usize, count: u64) -> Option<Scratch<usize>> {
    let ring = path_capture::ring(sentinel, count, c"pending".as_ptr())?;
    Some(Scratch { at: ring.into_c(), count: count as usize })
}

/// The last join fault, retained even on a failed read preceding the pending ring check.
pub fn join_fault() -> x4::CText {
    x4::CText::from_c(join_fault_c())
}

/// The path prime's refusal as its text.
fn prime_refusal(row: &mut Row<'_>, refusal: native::PrimeRefusal) {
    match refusal {
        native::PrimeRefusal::Busy { state, waited } => {
            row.append_text("state=").append_int(state);
            row.append_text(",waited=").append_uint(u32::from(waited));
        }
        native::PrimeRefusal::Wake => {
            row.append_text("wake");
        }
        native::PrimeRefusal::WakePrior(prior) => {
            row.append_text("wake_prior=").append_int(prior);
        }
        native::PrimeRefusal::Done => {
            row.append_text("done");
        }
        native::PrimeRefusal::Stale { skip, time, game } => {
            row.append_text("skip=").append_uint(u32::from(skip));
            row.append_text(",time=").append_general(time, 17).append_text("/").append_general(game, 17);
        }
    }
}

/// Release one count of a Windows semaphore: the count it held before, None when the release failed.
pub fn release_one(semaphore: Address) -> Option<i32> {
    let mut prior: c_long = -1;
    is(release_semaphore_c(semaphore, &mut prior)).then_some(prior)
}

/// Wait up to `ms` milliseconds for a Windows event or semaphore: true when it was signalled.
pub fn wait_signalled(object: Address, ms: u32) -> bool {
    is(wait_signalled_c(object, ms))
}

/// Wake the path thread with its skip flag, or call the installed test double.
pub fn prime(manager: Address, why: &mut [u8]) -> bool {
    is(prime_c(manager, why.as_mut_ptr().cast(), why.len()))
}

/// Batch vector `v`'s begin and count; None with the check text when it is unreadable or malformed (the count C
/// prints there was never set: it reads 0 here, FOUND-BUGS).
pub fn path_vector(manager: Address, v: u32, r: &PathRecord, check: &mut [u8; 160]) -> Option<(usize, u32)> {
    let found = path_capture::vector(manager, v);
    if found.is_none() {
        let mut row = Row::begin(check);
        row.append_text("batches,vector=").append_uint(v);
        row.append_text(",joiner=").append_uint(0).append_text(",session=").append_uint(r.batch);
    }
    found
}

/// A complete manager batch, or None with the check text of the short read (the fields as far as they were read,
/// 0 past that: C's were indeterminate, FOUND-BUGS).
pub fn path_batch(at: usize, v: u32, b: u32, r: &PathRecord, check: &mut [u8; 160]) -> Option<Batch> {
    let mut batch = Batch::default();
    if path_capture::batch_read_into(at, &mut batch) {
        return Some(batch);
    }
    let mut row = Row::begin(check);
    row.append_text("batch,vector=").append_uint(v).append_text(",batch=").append_uint(b);
    row.append_text(",flag=").append_uint(u32::from(batch.flag)).append_text("/").append_uint(r.flags);
    row.append_text(",count=").append_u64(batch.count);
    None
}

/// Address of the parked list sentinel inspected by the C tests.
pub fn parked() -> Address {
    Address::new(parked_c())
}

/// Pass the test's extra identity array through the private record layout checked by the shell.
fn extra_rows_out(x: *mut void, n: u32) {
    assert!(n == 0 || !x.is_null());
    cp::extra_rows(slice_mut(x.cast::<Extra>(), n as usize));
}

/// Apply HWCF with the temporary C table, including cleanup after a failed ID capture.
extern "C" fn hwcf_with_ids(s: *mut JoinTables, mine: *mut JoinTables) {
    hn::apply_highways(Tables(s), Tables(mine));
}

/// Publish the highway admission result.
pub fn hwcf_why(why: &'static CStr) {
    hwcf_why_c(why.as_ptr());
}

/// Destroy a point that the session did not have.
pub fn hwcf_destroy(point: Address) {
    hwcf_destroy_c(point);
}

/// Construct a point in the vector's existing storage.
pub fn hwcf_construct(end: Address, fraction: f32, highway: Address) {
    hwcf_construct_c(end, fraction, highway);
}

/// Append to a full vector, letting the game move the storage.
pub fn hwcf_insert(vector: Address, end: Address, fraction: f32, highway: Address) {
    hwcf_insert_c(vector, end, fraction, highway);
}

/// The list reader sets the count last and leaves any successfully read prefix on failure.
fn hwcf_read_out(highway: Address, frac: *mut u32, n: &mut c_uint) -> c_int {
    *n = 0;
    let out = Address::new(frac as usize);
    let Some(count) = hn::fractions(highway, |i, f| out.offset(i * size_of::<u32>()).store_plain(f)) else {
        return 0;
    };
    *n = count as u32;
    1
}

/// Clear the caller's flag only for an unmapped nonzero navigation reference.
fn nav_runtime_out(mine: Tables, portable: u64, ok: *mut c_int) -> u64 {
    admit::nav_runtime(mine, portable).unwrap_or_else(|| {
        *optional(ok).expect("navigation reference flag") = 0;
        0
    })
}

/// The joiner's controller snapshot, retaining the admission's default reason on failure.
pub fn nav_snapshot(object: Address, controller: Address, runtime: u64) -> Result<NavLinks, x4::CText> {
    let mut n = NavSnapshot::ZERO;
    let mut why = c"controller".as_ptr();
    if is(nav_take_c(object, controller, runtime, &mut n, &mut why)) {
        Ok(n.links)
    } else {
        Err(x4::CText::from_c(why))
    }
}

/// NAV's field groups (C's join_navf_names), in JOIN_NAVF_* order.
const NAV_FIELD_NAMES: [&CStr; 10] =
    [c"cursor", c"refresh", c"params", c"probe", c"vectors", c"refs", c"mode", c"eta", c"layer", c"pending"];

/// The field group name used in the first NAV correction sample.
pub fn nav_name(field: u32) -> x4::CText {
    x4::CText::of(NAV_FIELD_NAMES[field as usize])
}

/// Increment the join's existing per-field correction count.
pub fn count_nav_field(field: u32) {
    count_nav_field_c(field);
}

/// The next free admission row, with its C buffer capacity.
pub fn admission_row() -> Row<'static> {
    Row::begin_c(admission_row_c(), admission_capacity_c())
}
// capture/ (cx-join2)
use super::capture::{
    self, containers_apply, containers_restore, economy_apply, flight_models, records::*, ship_state,
    views_grav,
};

/// A C table of `n` records. C reads a NULL table with records as a fault: so does this (the process ends).
fn table<'a, T>(at: *const T, n: u32) -> &'a [T] {
    assert!(!at.is_null() || n == 0, "join world: a NULL table of {n} records");
    slice(at, n as usize)
}

/// One record behind a qsort / bsearch argument (C reads a NULL one as a fault: so does this).
fn record<'a, T>(at: *const void) -> &'a T {
    refer(at.cast::<T>()).expect("join world: a NULL record")
}

/// A status text into a C buffer of `cap` bytes (C's `char *out, size_t cap`).
fn text(out: *mut c_char, cap: usize, write: fn(&mut [u8])) {
    write(slice_mut(out.cast::<u8>(), cap));
}

/// A comparator for C: the order of the two records behind the arguments.
fn order<T>(a: *const void, b: *const void, by: fn(&T, &T) -> i32) -> c_int {
    by(record(a), record(b))
}

/// An X4 address C passes as `const unsigned char *`.
fn at(pointer: *const u8) -> Address {
    Address::new(pointer as usize)
}

/// A vector's begin and count into C's out-values when found (left alone otherwise): 1 found, else 0.
fn found(vector: Option<(usize, u32)>, begin: &mut usize, count: &mut u32) -> c_int {
    let Some((at, n)) = vector else {
        return 0;
    };
    *begin = at;
    *count = n;
    1
}

/// The join's reader (C's join_read: the guarded copy unless a test set another).
pub fn reader() -> Reader {
    Reader(reader_c())
}

/// C's pslot_canonical_vtable: a player slot's private vtable copy mapped to X4's own.
pub fn canonical_vtable(vtable: usize) -> usize {
    canonical_vtable_c(vtable)
}

/// C's shield_full_at (determinism/physics/shield_state): the maximum when the group reads as completely
/// recharged at `now`, else None.
#[allow(clippy::too_many_arguments)] // C's own argument list, passed on as it is
pub fn shield_full_at(
    value: f64,
    changed: f64,
    maximum: f64,
    delay: f64,
    rate: f32,
    factor: f32,
    count: u64,
    mods: &[f32; 3],
    now: f64,
) -> Option<f64> {
    let mut full = 0.0;
    is(shield_full_at_c(value, changed, maximum, delay, rate, factor, count, mods.as_ptr(), now, &mut full))
        .then_some(full)
}

/// C's join_ctx_key (the join's script context key): owner and script into the caller's values when it has one.
pub fn context_key(engine: *const JoinEngine, context: Address, owner: &mut u64, script: &mut u64) {
    context_key_c(engine, context.value(), owner, script);
}

/// An object by runtime ID through X4's registry (or a test's stand-in), NULL when absent or reused.
pub fn object(runtime: u64) -> Address {
    object_find::find(runtime).unwrap_or(Address::NULL)
}

/// A test's stand-in registry: Some(its answer for `runtime` and `mode`, None for a NULL map or ID) when a test
/// installed one; None in the game, where X4's own registry answers.
pub fn stand_in_lookup(runtime: u64, mode: u32) -> Option<Option<Address>> {
    let find = world_find_c()?;
    let map = world_map_c();
    if map.is_null() || runtime == 0 {
        return Some(None);
    }
    let found = Address::new(find(map, runtime, mode) as usize);
    Some((!found.is_null()).then_some(found))
}

/// C's join_key: the portable key of a runtime ID.
pub fn portable_key(runtime: u64) -> u64 {
    let mut klass = 0;
    portable_key_c(runtime, &mut klass)
}

/// C's join_key with its class: the portable key, None when the class says none (WORLD_KEY_NONE).
pub fn keyed(runtime: u64) -> Option<u64> {
    let mut klass = KEY_NONE;
    let key = portable_key_c(runtime, &mut klass);
    (klass != KEY_NONE).then_some(key)
}

/// world_identity's WORLD_KEY_NONE: a runtime ID without a portable key.
pub const KEY_NONE: c_uint = 2;
/// The gate's actor slots (C's ACTOR_CAPACITY).
pub const ACTORS: u32 = 30;
/// attention's all-objects first-call table's slots (C's ATTENTION_ALL_TABLE).
pub const ATTENTION_ALL: usize = 262_144;
/// nav_cadence's probe and parameter first-call tables' slots (C's NAV_PROBE_TABLE).
pub const NAV_TABLE: usize = 65_536;

/// join_sjob_sites for C: the lock, the list and the release into C's pointers; 0 when the step's bytes are not
/// those (and nothing written).
fn sjob_sites_c(lock: *mut *mut void, list: *mut Address, release: *mut *mut void) -> c_int {
    let Some((l, li, r)) = avdc::sjob_sites() else { return 0 };
    slice_mut(lock, 1)[0] = l.as_c().cast();
    slice_mut(list, 1)[0] = li;
    slice_mut(release, 1)[0] = r.as_c().cast();
    1
}

/// A record pointer C may pass as NULL.
fn optional<'a, T>(pointer: *mut T) -> Option<&'a mut T> {
    if pointer.is_null() { None } else { slice_mut(pointer, 1).first_mut() }
}

/// join_gravp_class for C: the class, and whether the live attention classed it into `*stale`.
fn class_out(s: Tables, portable: u64, equal: c_int, stale: &mut c_int) -> c_int {
    let (klass, by_live) = poses_restore::class(s, portable, is(equal));
    *stale = flag(by_live);
    klass
}

/// The saver's tables C hands over (C's join_tables *).
#[derive(Clone, Copy)]
pub struct Tables(*mut JoinTables);

impl Tables {
    // admit/ (cx-scripts)
    /// Create the zeroed local table only after accepting the package version.
    pub fn with_world_ids(self, strict: bool) -> c_int {
        with_world_ids_c(self.0, flag(strict), Some(world_with_ids))
    }

    /// The waiting docks diagnostic from these local IDs (C's join_dq_start, both builds; dock_queues off: none).
    pub fn dock_queues_start(self, tick: u64) {
        dq_start_c(tick, self.0);
    }

    /// Apply a section with both the session and the local IDs, through its C entry.
    pub fn admit<T>(self, mine: Self, call: extern "C" fn(*const JoinTables, *const JoinTables) -> T) -> T {
        call(self.0, mine.0)
    }

    /// Recheck the session version at each admission boundary.
    pub fn admit_since<T>(
        self,
        version: u32,
        mine: Self,
        call: extern "C" fn(*const JoinTables, *const JoinTables) -> T,
    ) {
        if self.version() >= version {
            self.admit(mine, call);
        }
    }

    /// Apply a section which needs no local ID mapping.
    pub fn admit_session<T>(self, section: extern "C" fn(*const JoinTables) -> T) -> T {
        section(self.0)
    }

    /// PATH alone needs the strict flag before the final refusal checks.
    pub fn admit_path(self, strict: bool) {
        c_functions::join_admit_path(self.0, flag(strict));
    }

    /// One watch entry, resolved again on each side of the view admission.
    pub fn watch_runtime(self, mine: Tables, i: u32) {
        world_watch_runtime_c(self.0, mine.0, i);
    }

    /// Number of HEALTH records, including objects which share a shield group.
    pub fn health_count(self) -> u32 {
        world_health_count_c(self.0)
    }

    /// One HEALTH record from the session.
    pub fn health(self, i: u32) -> HealthRecord {
        *refer(world_health_c(self.0, i)).expect("HEALTH record")
    }

    /// Number of saved poses.
    pub fn pose_count(self) -> u32 {
        world_pose_count_c(self.0)
    }

    /// One POSE record from the session.
    pub fn pose(self, i: u32) -> PoseRecord {
        *refer(world_pose_c(self.0, i)).expect("POSE record")
    }

    /// Number of VIEWK records, without touching the child arrays.
    pub fn viewk_count(self) -> u32 {
        viewk_count_c(self.0)
    }

    /// Number of VIEWF records, independent of the write switches.
    pub fn viewf_count(self) -> u32 {
        viewf_count_c(self.0)
    }

    /// Write the attention word directly from the session's view.
    pub fn publish_attention(self, at: Address, i: u32, rel: usize) -> bool {
        is(world_attention_c(at.value(), self.0, i, rel))
    }

    /// Whether the session supplied a job engine schedule.
    pub fn has_jobe(self) -> bool {
        world_jobe_count_c(self.0) != 0
    }

    /// First JOBE record, after verifying the local engine.
    pub fn jobe(self) -> JobeRecord {
        *refer(world_jobe_c(self.0)).expect("JOBE record")
    }

    /// Pass the actual cursor in the session record to the replaceable assign callback.
    pub fn assign_cursor(self, at: Address) -> bool {
        is(world_assign_c(at, self.0))
    }

    /// Number of build update times.
    pub fn bupd_count(self) -> u32 {
        world_bupd_count_c(self.0)
    }

    /// One BUPD record from the session.
    pub fn bupd(self, i: u32) -> BupdRecord {
        *refer(world_bupd_c(self.0, i)).expect("BUPD record")
    }

    // admit/ (cx-join3)
    /// Pending events, including the payload rows paired with them.
    pub fn evqt(self) -> &'static [EvqtRecord] {
        table(anit_evqt_c(self.0), self.evqt_count())
    }

    /// Portable ID at one place in the flattened list of view children.
    pub fn view_child(self, i: usize) -> u64 {
        view_child_c(self.0, i)
    }

    /// Ticks per second in the session's gate.
    pub fn stamp_hz(self) -> u32 {
        stamp_hz_c(self.0)
    }

    /// Last admitted tick before the navigation stamp hold.
    pub fn stamp_tick(self) -> u64 {
        stamp_tick_c(self.0)
    }

    /// Count before starting the joiner's bullet capture.
    pub fn bullet_count(self) -> u32 {
        bullet_count_c(self.0)
    }

    /// Captured bullet records in registry order.
    pub fn bullets(self) -> &'static [BulletRecord] {
        table(bullets_c(self.0), self.bullet_count())
    }

    /// Release just the temporary capture's bullet array.
    pub fn free_bullets(self) {
        free_bullets_c(self.0);
    }

    /// Current number of attention records in the session table.
    pub fn attn_count(self) -> u32 {
        attn_count_c(self.0)
    }

    // admit/ (cx-join2)
    /// Whether admission would have any units or sources to apply without a worker.
    pub fn has_radar(self) -> bool {
        radar_unit_count_c(self.0) != 0 || radar_source_count_c(self.0) != 0
    }

    /// Defer reading the published pose array until the current view is known.
    pub fn has_published_poses(self) -> bool {
        gravp_count_c(self.0) != 0
    }

    /// Test for commands without touching their records before taking the ready lock.
    pub fn has_radar_posts(self) -> bool {
        radar_post_count_c(self.0) != 0
    }

    /// Contact in the run described by the current unit's four counts.
    pub fn radar_contact(self, i: u32) -> GravcRecord {
        *refer(radar_contact_c(self.0, i)).expect("GRAVC record")
    }

    /// Apply the jobs first, then their optional generator state.
    pub fn admit_radar_jobs(self) {
        radar_jobs_c(self.0);
        radar_generators_c(self.0);
    }

    /// Units, each followed logically by its four contact runs.
    pub fn radar_units(self) -> &'static [GravRecord] {
        table(radar_unit_c(self.0), radar_unit_count_c(self.0))
    }

    /// Active sources, sector deadlines and the round-robin cursor.
    pub fn radar_sources(self) -> &'static [GravsRecord] {
        table(radar_source_c(self.0), radar_source_count_c(self.0))
    }

    /// The session's neighbours, grouped by sector and zone.
    pub fn radar_neighbours(self) -> &'static [GravnRecord] {
        table(gravn_c(self.0), gravn_count_c(self.0))
    }

    /// The pending scan posts in session order.
    pub fn radar_posts(self) -> &'static [GravqRecord] {
        table(radar_post_c(self.0), radar_post_count_c(self.0))
    }

    /// Weapon and controller records.
    pub fn radar_shots(self) -> &'static [ShootRecord] {
        table(radar_shot_c(self.0), shoot_count_c(self.0))
    }

    /// Cached navigation transforms and velocities.
    pub fn radar_caches(self) -> &'static [NavcRecord] {
        table(radar_cache_c(self.0), navc_count_c(self.0))
    }

    /// The published live flags to set and clear.
    pub fn radar_flags(self) -> &'static [LivefRecord] {
        table(radar_flags_c(self.0), livef_count_c(self.0))
    }

    /// The three attack times for each destructible.
    pub fn radar_attacks(self) -> &'static [AttkRecord] {
        table(radar_attack_c(self.0), attk_count_c(self.0))
    }

    // admit/ (cx-join)
    /// Steering models and behaviours.
    pub fn steer(self) -> &'static [SteerRecord] {
        table(steer_c(self.0), steer_count_c(self.0))
    }

    /// Steering path points in portable order.
    pub fn steerpt(self) -> &'static [RouteRecord] {
        table(steerpt_c(self.0), steerpt_count_c(self.0))
    }

    /// Agent solver snapshots.
    pub fn solver(self) -> &'static [SolverRecord] {
        table(solver_c(self.0), solver_count_c(self.0))
    }

    /// Player controller solver snapshots.
    pub fn pcsv(self) -> &'static [SolverRecord] {
        table(pcsv_c(self.0), pcsv_count_c(self.0))
    }

    /// Spline flight models.
    pub fn splm(self) -> &'static [SplmRecord] {
        table(splm_c(self.0), splm_count_c(self.0))
    }

    /// Route entries for spline models.
    pub fn splme(self) -> &'static [SplmeRecord] {
        table(splme_c(self.0), splme_count_c(self.0))
    }

    /// Spline model segments and pair blocks.
    pub fn splmseg(self) -> &'static [SplineRecord] {
        table(splmseg_c(self.0), splmseg_count_c(self.0))
    }

    /// Flight models in portable key order.
    pub fn flight(self) -> &'static [FlightRecord] {
        table(flight_c(self.0), flight_count_c(self.0))
    }

    /// Bezier segments and pair blocks for the linear models.
    pub fn spline(self) -> &'static [SplineRecord] {
        table(spline_c(self.0), spline_count_c(self.0))
    }

    /// Carried Agent inputs and group counts.
    pub fn agent(self) -> &'static [AgentRecord] {
        table(agent_c(self.0), agent_count_c(self.0))
    }

    /// Route heads interleaved with their points.
    pub fn route(self) -> &'static [RouteRecord] {
        table(route_c(self.0), route_count_c(self.0))
    }

    /// Parameter blocks in role order.
    pub fn param(self) -> &'static [ParamRecord] {
        table(param_c(self.0), param_count_c(self.0))
    }

    /// Dock and undock controllers.
    pub fn dock(self) -> &'static [DockRecord] {
        table(dock_c(self.0), dock_count_c(self.0))
    }

    /// One identity, including its class.
    pub fn identity(self, i: u32) -> IdRecord {
        *refer(identity_c(self.0, i)).expect("IDS record")
    }

    /// First-call keys to restore.
    pub fn keys(self) -> &'static [KeyRecord] {
        table(keys_c(self.0), key_count_c(self.0))
    }

    /// The number of shield parameter records.
    pub fn shield_count(self) -> u32 {
        shield_count_c(self.0)
    }

    /// Copy one shield record before resolving its group.
    pub fn shield(self, i: u32) -> ShieldRecord {
        *refer(shield_c(self.0, i)).expect("SHIELD record")
    }

    /// The number of region damage fields.
    pub fn region_count(self) -> u32 {
        region_count_c(self.0)
    }

    /// Copy a region's damage times before looking up the region.
    pub fn region(self, i: u32) -> RegionRecord {
        *refer(region_c(self.0, i)).expect("REGION record")
    }

    /// Number of path records, including the two vector headers.
    pub fn path_count(self) -> u32 {
        path_count_c(self.0)
    }

    /// Package version.
    pub fn version(self) -> u32 {
        version_c(self.0)
    }

    /// The package's flags word (bit 0 unsupported, JOIN_FLAG_FENCE_TICKS, JOIN_FLAG_STORAGE_TICKS).
    pub fn flags(self) -> u32 {
        package_flags_c(self.0)
    }

    /// Portable key at position i of the IDS table.
    pub fn portable(self, i: u32) -> u64 {
        id_portable_c(self.0, i)
    }

    /// Runtime ID at position i of the IDS table.
    pub fn runtime(self, i: u32) -> u64 {
        id_runtime_c(self.0, i)
    }

    /// Capture the joiner's own identities through the testable lookup.
    pub fn world_ids(self) -> bool {
        is(match state::JOIN_WORLD_IDS.get() {
            Some(ids) => ids(self.0),
            None => capture_ids_c(self.0),
        })
    }

    /// Sort the identities with the same order for equal keys as C.
    pub fn sort_ids(self) {
        sort_ids_c(self.0);
    }

    /// Release a temporary set of tables.
    pub fn free(self) {
        tables_free_c(self.0);
    }

    /// Append a highway point to the capture.
    pub fn push_hwcf(self, cap: &mut u32, point: &HwcfRecord) -> bool {
        is(push_hwcf_c(self.0, cap, point))
    }

    /// Order the capture by highway and point index.
    pub fn sort_hwcf(self) {
        sort_hwcf_c(self.0);
    }

    /// Number of HWCF records, including empty highways.
    pub fn hwcf_count(self) -> u32 {
        hwcf_count_c(self.0)
    }

    /// A highway point in the validated package, copied before calling into X4.
    pub fn hwcf(self, i: u32) -> HwcfRecord {
        *refer(hwcf_c(self.0, i)).expect("HWCF record")
    }

    /// Start with a zeroed, stack-local join_tables as in the C admission.
    pub fn apply_highways(self) {
        with_ids_c(self.0, Some(hwcf_with_ids));
    }

    /// Number of controller records to apply.
    pub fn nav_count(self) -> u32 {
        nav_count_c(self.0)
    }

    /// Copy one controller record before resolving the object.
    pub fn nav(self, i: u32) -> NavRecord {
        *refer(nav_c(self.0, i)).expect("NAV record")
    }

    /// A copy of the matching tail, using C's search order.
    pub fn nav_tail(self, portable: u64) -> Option<NavtRecord> {
        let records = table(navt_c(self.0), navt_count_c(self.0));
        x4::crt::search(&portable, records, |key, r| key.cmp(&r.portable) as i32).map(|i| records[i])
    }

    /// JOIN_PUSH of `r` on t's KEYS records with the caller's `cap`: false when it cannot grow.
    pub fn push_key(self, cap: &mut u32, r: &KeyRecord) -> bool {
        is(push_key_c(self.0, cap, r))
    }

    /// t's KEYS records, to sort in place.
    pub fn keys_mut(self) -> &'static mut [KeyRecord] {
        let keys = keys_c(self.0);
        if keys.is_null() { &mut [] } else { slice_mut(keys, key_count_c(self.0) as usize) }
    }

    /// JOIN_PUSH of `r` on t's PATH records.
    pub fn push_path(self, cap: &mut u32, r: &PathRecord) -> bool {
        is(push_path_c(self.0, cap, r))
    }

    /// t's PATH records.
    pub fn path(self) -> &'static [PathRecord] {
        table(path_c(self.0), path_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's REGION records.
    pub fn push_region(self, cap: &mut u32, r: &RegionRecord) -> bool {
        is(push_region_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's ROUTE records.
    pub fn push_route(self, cap: &mut u32, r: &RouteRecord) -> bool {
        is(push_route_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's PARAM records.
    pub fn push_param(self, cap: &mut u32, r: &ParamRecord) -> bool {
        is(push_param_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's STEER records.
    pub fn push_steer(self, cap: &mut u32, r: &SteerRecord) -> bool {
        is(push_steer_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's STEERPT records.
    pub fn push_steerpt(self, cap: &mut u32, r: &RouteRecord) -> bool {
        is(push_steerpt_c(self.0, cap, r))
    }

    /// Number of undock behaviours still in the session table.
    pub fn undk_count(self) -> u32 {
        undk_count_c(self.0)
    }

    /// Fetch one session record before the behaviour lookup.
    pub fn undk(self, i: u32) -> UndkRecord {
        *refer(undk_c(self.0, i)).expect("UNDK record")
    }

    /// JOIN_PUSH of `r` on t's UNDK records with C's own capacity join_undk_capn.
    pub fn push_undk(self, r: &UndkRecord) -> bool {
        is(push_undk_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's AGCB records with C's own capacity join_agcb_capn.
    pub fn push_agcb(self, r: &AgcbRecord) -> bool {
        is(push_agcb_c(self.0, r))
    }

    /// The package's flags word gains `bits` (t->flags |= bits).
    pub fn add_flags(self, bits: u32) {
        add_flags_c(self.0, bits);
    }

    /// JOIN_PUSH of `r` on t's AGTT records with C's own capacity join_agtt_capn.
    pub fn push_agtt(self, r: &AgttRecord) -> bool {
        is(push_agtt_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's ARES records with C's own capacity join_ares_capn.
    pub fn push_ares(self, r: &AresRecord) -> bool {
        is(push_ares_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's PEND records with C's own capacity join_pend_capn.
    pub fn push_pend(self, r: &PendRecord) -> bool {
        is(push_pend_c(self.0, r))
    }

    /// t's identities (C's t->nids).
    pub fn id_count(self) -> u32 {
        id_count_c(self.0)
    }

    /// Identity i: (runtime ID, portable ID).
    pub fn id(self, i: u32) -> (u64, u64) {
        (id_runtime_c(self.0, i), id_portable_c(self.0, i))
    }

    /// t's PEND records.
    pub fn pend(self) -> &'static [PendRecord] {
        table(pend_c(self.0), pend_count_c(self.0))
    }

    /// t's PEND records, to change in place.
    pub fn pend_mut(self) -> &'static mut [PendRecord] {
        let pend = pend_c(self.0);
        if pend.is_null() { &mut [] } else { slice_mut(pend, pend_count_c(self.0) as usize) }
    }

    /// t's PEND records sorted by C's qsort with join_pend_cmp (C's order of equal keys).
    pub fn sort_pend(self) {
        sort_pend_c(self.0);
    }

    /// t's PEND count set to n (the first n records kept).
    pub fn set_pend_count(self, n: u32) {
        set_pend_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's SOLVER records with the caller's `cap`: false when it cannot grow.
    pub fn push_solver(self, cap: &mut u32, r: &SolverRecord) -> bool {
        is(push_solver_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's PCSV records with C's own capacity join_pcsv_capn.
    pub fn push_pcsv(self, r: &SolverRecord) -> bool {
        is(push_pcsv_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's BULLET records with the caller's `cap`.
    pub fn push_bullet(self, cap: &mut u32, r: &BulletRecord) -> bool {
        is(push_bullet_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's GRAVC records with C's own capacity join_grav_ccap.
    pub fn push_gravc(self, r: &GravcRecord) -> bool {
        is(push_gravc_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's GRAVP records with C's own capacity join_gravp_cap.
    pub fn push_gravp(self, r: &GravpRecord) -> bool {
        is(push_gravp_c(self.0, r))
    }

    /// t's GRAVP records, to change in place.
    pub fn gravp_mut(self) -> &'static mut [GravpRecord] {
        let gravp = gravp_c(self.0);
        if gravp.is_null() { &mut [] } else { slice_mut(gravp, gravp_count_c(self.0) as usize) }
    }

    /// t's GRAVP records sorted by C's qsort with join_gravp_cmp (C's order of equal keys).
    pub fn sort_gravp(self) {
        sort_gravp_c(self.0);
    }

    /// t's GRAVP count set to n (the first n records kept).
    pub fn set_gravp_count(self, n: u32) {
        set_gravp_count_c(self.0, n);
    }

    /// t's GRAVP records.
    pub fn gravp(self) -> &'static [GravpRecord] {
        table(gravp_c(self.0), gravp_count_c(self.0))
    }

    /// t's VIEWF records.
    pub fn viewf(self) -> &'static [ViewfRecord] {
        table(viewf_c(self.0), viewf_count_c(self.0))
    }

    /// t's VIEWP records.
    pub fn viewp(self) -> &'static [ViewpRecord] {
        table(viewp_c(self.0), viewp_count_c(self.0))
    }

    /// t's VIEWM records.
    pub fn viewm(self) -> &'static [ViewmRecord] {
        table(viewm_c(self.0), viewm_count_c(self.0))
    }

    /// t's ATTN records.
    pub fn attn(self) -> &'static [AttnRecord] {
        table(attn_c(self.0), attn_count_c(self.0))
    }

    /// t's SPEC records.
    pub fn spec(self) -> &'static [SpecRecord] {
        table(spec_c(self.0), spec_count_c(self.0))
    }

    /// t's GRAVD records.
    pub fn gravd(self) -> &'static [GravdRecord] {
        table(gravd_c(self.0), gravd_count_c(self.0))
    }

    /// t's VIEWK records.
    pub fn viewk(self) -> &'static [ViewkRecord] {
        table(viewk_c(self.0), viewk_count_c(self.0))
    }

    /// t's game time at T (GATE's, the bits of a double).
    pub fn game(self) -> u64 {
        gate_game_c(self.0)
    }

    /// JOIN_PUSH of `r` on t's GRAV records with C's own capacity join_grav_cap_units.
    pub fn push_grav(self, r: &GravRecord) -> bool {
        is(push_grav_c(self.0, r))
    }

    /// t's GRAVC count.
    pub fn gravc_count(self) -> u32 {
        gravc_count_c(self.0)
    }

    /// t's GRAVC count set to n (the first n records kept).
    pub fn set_gravc_count(self, n: u32) {
        set_gravc_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's GRAVN records with C's own capacity join_gravn_cap.
    pub fn push_gravn(self, r: &GravnRecord) -> bool {
        is(push_gravn_c(self.0, r))
    }

    /// t's GRAVN count.
    pub fn gravn_count(self) -> u32 {
        gravn_count_c(self.0)
    }

    /// t's GRAVN records, to change in place.
    pub fn gravn_mut(self) -> &'static mut [GravnRecord] {
        let gravn = gravn_c(self.0);
        if gravn.is_null() { &mut [] } else { slice_mut(gravn, gravn_count_c(self.0) as usize) }
    }

    /// t's GRAVN records sorted by C's qsort with join_gravn_cmp.
    pub fn sort_gravn(self) {
        sort_gravn_c(self.0);
    }

    /// t's GRAVN count set to n (the first n records kept).
    pub fn set_gravn_count(self, n: u32) {
        set_gravn_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's GRAVQ records with C's own capacity join_gravq_cap.
    pub fn push_gravq(self, r: &GravqRecord) -> bool {
        is(push_gravq_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's GRAVD records with the caller's `cap`.
    pub fn push_gravd(self, cap: &mut u32, r: &GravdRecord) -> bool {
        is(push_gravd_c(self.0, cap, r))
    }

    /// t's GRAVD count.
    pub fn gravd_count(self) -> u32 {
        gravd_count_c(self.0)
    }

    /// t's GRAVD records sorted by C's qsort with join_gravd_cmp.
    pub fn sort_gravd(self) {
        sort_gravd_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's GRAVB records with the caller's `cap`.
    pub fn push_gravb(self, cap: &mut u32, r: &GravbRecord) -> bool {
        is(push_gravb_c(self.0, cap, r))
    }

    /// t's GRAVB records.
    pub fn gravb(self) -> &'static [GravbRecord] {
        table(gravb_c(self.0), gravb_count_c(self.0))
    }

    /// t's GRAVB count.
    pub fn gravb_count(self) -> u32 {
        gravb_count_c(self.0)
    }

    /// t's GRAVB records, to change in place.
    pub fn gravb_mut(self) -> &'static mut [GravbRecord] {
        let gravb = gravb_c(self.0);
        if gravb.is_null() { &mut [] } else { slice_mut(gravb, gravb_count_c(self.0) as usize) }
    }

    /// t's GRAVB records sorted by C's qsort with join_gravb_cmp.
    pub fn sort_gravb(self) {
        sort_gravb_c(self.0);
    }

    /// t's GRAVB count set to n (the first n records kept).
    pub fn set_gravb_count(self, n: u32) {
        set_gravb_count_c(self.0, n);
    }

    /// t's one JOBE record set to `r` (C's `t->jobe = malloc(sizeof r)`, t->njobe = 1); false when it cannot.
    pub fn set_jobe(self, r: &JobeRecord) -> bool {
        is(set_jobe_c(self.0, r))
    }

    /// JOIN_PUSH of `r` on t's EVQT records with the caller's `cap`.
    pub fn push_evqt(self, cap: &mut u32, r: &EvqtRecord) -> bool {
        is(push_evqt_c(self.0, cap, r))
    }

    /// t's EVQT count.
    pub fn evqt_count(self) -> u32 {
        evqt_count_c(self.0)
    }

    /// t's EVQT records sorted by C's qsort with join_evqt_cmp.
    pub fn sort_evqt(self) {
        sort_evqt_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's VIEWL records with the caller's `cap`.
    pub fn push_viewl(self, cap: &mut u32, r: &ViewlRecord) -> bool {
        is(push_viewl_c(self.0, cap, r))
    }

    /// t's VIEWL records.
    pub fn viewl(self) -> &'static [ViewlRecord] {
        table(viewl_c(self.0), viewl_count_c(self.0))
    }

    /// t's VIEWL count.
    pub fn viewl_count(self) -> u32 {
        viewl_count_c(self.0)
    }

    /// t's VIEWL records sorted by C's qsort with join_viewl_cmp.
    pub fn sort_viewl(self) {
        sort_viewl_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's IKV records with the caller's `cap`.
    pub fn push_ikv(self, cap: &mut u32, r: &IkvRecord) -> bool {
        is(push_ikv_c(self.0, cap, r))
    }

    /// t's IKV count.
    pub fn ikv_count(self) -> u32 {
        ikv_count_c(self.0)
    }

    /// t's IKV records sorted by C's qsort with join_ikv_cmp.
    pub fn sort_ikv(self) {
        sort_ikv_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's ANIS records with the caller's `cap`.
    pub fn push_anis(self, cap: &mut u32, r: &AnisRecord) -> bool {
        is(push_anis_c(self.0, cap, r))
    }

    /// t's ANIS count.
    pub fn anis_count(self) -> u32 {
        anis_count_c(self.0)
    }

    /// t's ANIS records sorted by C's qsort with join_anis_cmp.
    pub fn sort_anis(self) {
        sort_anis_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's ANIL records with the caller's `cap`.
    pub fn push_anil(self, cap: &mut u32, r: &AnilRecord) -> bool {
        is(push_anil_c(self.0, cap, r))
    }

    /// t's ANIL count.
    pub fn anil_count(self) -> u32 {
        anil_count_c(self.0)
    }

    /// t's ANIL records sorted by C's qsort with join_anil_cmp.
    pub fn sort_anil(self) {
        sort_anil_c(self.0);
    }

    /// t's IKV records.
    pub fn ikv(self) -> &'static [IkvRecord] {
        table(ikv_c(self.0), ikv_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's RCNT records with the caller's `cap`.
    pub fn push_rcnt(self, cap: &mut u32, r: &RcntRecord) -> bool {
        is(push_rcnt_c(self.0, cap, r))
    }

    /// t's RCNT count.
    pub fn rcnt_count(self) -> u32 {
        rcnt_count_c(self.0)
    }

    /// t's RCNT records sorted by C's qsort with join_rcnt_cmp.
    pub fn sort_rcnt(self) {
        sort_rcnt_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's ECOS records with the caller's `cap`.
    pub fn push_ecos(self, cap: &mut u32, r: &EcosRecord) -> bool {
        is(push_ecos_c(self.0, cap, r))
    }

    /// t's ECOS count.
    pub fn ecos_count(self) -> u32 {
        ecos_count_c(self.0)
    }

    /// t's ECOS records sorted by C's qsort with join_ecos_cmp.
    pub fn sort_ecos(self) {
        sort_ecos_c(self.0);
    }

    /// t's ECOS records.
    pub fn ecos(self) -> &'static [EcosRecord] {
        table(ecos_c(self.0), ecos_count_c(self.0))
    }

    /// t's ECOS records, to change in place.
    pub fn ecos_mut(self) -> &'static mut [EcosRecord] {
        let records = ecos_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, ecos_count_c(self.0) as usize) }
    }

    /// t's ECOS count set to n (the first n records kept).
    pub fn set_ecos_count(self, n: u32) {
        set_ecos_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's TRDN records with the caller's `cap`.
    pub fn push_trdn(self, cap: &mut u32, r: &TrdnRecord) -> bool {
        is(push_trdn_c(self.0, cap, r))
    }

    /// t's TRDN count.
    pub fn trdn_count(self) -> u32 {
        trdn_count_c(self.0)
    }

    /// t's TRDN records sorted by C's qsort with join_trdn_cmp.
    pub fn sort_trdn(self) {
        sort_trdn_c(self.0);
    }

    /// t's TRDN records.
    pub fn trdn(self) -> &'static [TrdnRecord] {
        table(trdn_c(self.0), trdn_count_c(self.0))
    }

    /// t's TRDN records, to change in place.
    pub fn trdn_mut(self) -> &'static mut [TrdnRecord] {
        let records = trdn_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, trdn_count_c(self.0) as usize) }
    }

    /// t's TRDN count set to n (the first n records kept).
    pub fn set_trdn_count(self, n: u32) {
        set_trdn_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's NPCA records with the caller's `cap`.
    pub fn push_npca(self, cap: &mut u32, r: &NpcaRecord) -> bool {
        is(push_npca_c(self.0, cap, r))
    }

    /// t's NPCA count.
    pub fn npca_count(self) -> u32 {
        npca_count_c(self.0)
    }

    /// t's NPCA records sorted by C's qsort with join_npca_cmp.
    pub fn sort_npca(self) {
        sort_npca_c(self.0);
    }

    /// t's NPCA records.
    pub fn npca(self) -> &'static [NpcaRecord] {
        table(npca_c(self.0), npca_count_c(self.0))
    }

    /// t's NPCA records, to change in place.
    pub fn npca_mut(self) -> &'static mut [NpcaRecord] {
        let records = npca_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, npca_count_c(self.0) as usize) }
    }

    /// t's NPCA count set to n (the first n records kept).
    pub fn set_npca_count(self, n: u32) {
        set_npca_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's CODE records with the caller's `cap`.
    pub fn push_code(self, cap: &mut u32, r: &CodeRecord) -> bool {
        is(push_code_c(self.0, cap, r))
    }

    /// t's CODE records.
    pub fn code(self) -> &'static [CodeRecord] {
        table(code_c(self.0), code_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's ENGR records with the caller's `cap`.
    pub fn push_engr(self, cap: &mut u32, r: &EngrRecord) -> bool {
        is(push_engr_c(self.0, cap, r))
    }

    /// t's ENGR count.
    pub fn engr_count(self) -> u32 {
        engr_count_c(self.0)
    }

    /// t's ENGR records sorted by C's qsort with join_engr_cmp.
    pub fn sort_engr(self) {
        sort_engr_c(self.0);
    }

    /// t's ENGR records.
    pub fn engr(self) -> &'static [EngrRecord] {
        table(engr_c(self.0), engr_count_c(self.0))
    }

    /// t's ENGR records, to change in place.
    pub fn engr_mut(self) -> &'static mut [EngrRecord] {
        let records = engr_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, engr_count_c(self.0) as usize) }
    }

    /// t's ENGR count set to n (the first n records kept).
    pub fn set_engr_count(self, n: u32) {
        set_engr_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's TURT records with the caller's `cap`.
    pub fn push_turt(self, cap: &mut u32, r: &TurtRecord) -> bool {
        is(push_turt_c(self.0, cap, r))
    }

    /// t's TURT count.
    pub fn turt_count(self) -> u32 {
        turt_count_c(self.0)
    }

    /// t's TURT records sorted by C's qsort with join_turt_cmp.
    pub fn sort_turt(self) {
        sort_turt_c(self.0);
    }

    /// t's TURT records.
    pub fn turt(self) -> &'static [TurtRecord] {
        table(turt_c(self.0), turt_count_c(self.0))
    }

    /// t's TURT records, to change in place.
    pub fn turt_mut(self) -> &'static mut [TurtRecord] {
        let records = turt_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, turt_count_c(self.0) as usize) }
    }

    /// t's TURT count set to n (the first n records kept).
    pub fn set_turt_count(self, n: u32) {
        set_turt_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's BAYF records with the caller's `cap`.
    pub fn push_bayf(self, cap: &mut u32, r: &BayfRecord) -> bool {
        is(push_bayf_c(self.0, cap, r))
    }

    /// t's BAYF count.
    pub fn bayf_count(self) -> u32 {
        bayf_count_c(self.0)
    }

    /// t's BAYF records sorted by C's qsort with join_turt_cmp (the portable key leads both records).
    pub fn sort_bayf(self) {
        sort_bayf_c(self.0);
    }

    /// t's BAYF records.
    pub fn bayf(self) -> &'static [BayfRecord] {
        table(bayf_c(self.0), bayf_count_c(self.0))
    }

    /// t's BAYF records, to change in place.
    pub fn bayf_mut(self) -> &'static mut [BayfRecord] {
        let records = bayf_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, bayf_count_c(self.0) as usize) }
    }

    /// t's BAYF count set to n (the first n records kept).
    pub fn set_bayf_count(self, n: u32) {
        set_bayf_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's SMOV records with the caller's `cap`.
    pub fn push_smov(self, cap: &mut u32, r: &SmovRecord) -> bool {
        is(push_smov_c(self.0, cap, r))
    }

    /// t's SMOV count.
    pub fn smov_count(self) -> u32 {
        smov_count_c(self.0)
    }

    /// t's SMOV records sorted by C's qsort with join_smov_cmp.
    pub fn sort_smov(self) {
        sort_smov_c(self.0);
    }

    /// t's SMOV records.
    pub fn smov(self) -> &'static [SmovRecord] {
        table(smov_c(self.0), smov_count_c(self.0))
    }

    /// t's SMOV records, to change in place.
    pub fn smov_mut(self) -> &'static mut [SmovRecord] {
        let records = smov_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, smov_count_c(self.0) as usize) }
    }

    /// t's SMOV count set to n (the first n records kept).
    pub fn set_smov_count(self, n: u32) {
        set_smov_count_c(self.0, n);
    }

    /// t holds an OMGS table (t->omgs not null).
    pub fn has_omgs(self) -> bool {
        !omgs_c(self.0).is_null()
    }

    /// JOIN_PUSH of `r` on t's OMGS records with the caller's `cap`.
    pub fn push_omgs(self, cap: &mut u32, r: &OmgsRecord) -> bool {
        is(push_omgs_c(self.0, cap, r))
    }

    /// t's OMGS count.
    pub fn omgs_count(self) -> u32 {
        omgs_count_c(self.0)
    }

    /// t's OMGS records sorted by C's qsort with join_omgs_cmp.
    pub fn sort_omgs(self) {
        sort_omgs_c(self.0);
    }

    /// t's OMGS records.
    pub fn omgs(self) -> &'static [OmgsRecord] {
        table(omgs_c(self.0), omgs_count_c(self.0))
    }

    /// t's OMGS records, to change in place.
    pub fn omgs_mut(self) -> &'static mut [OmgsRecord] {
        let records = omgs_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, omgs_count_c(self.0) as usize) }
    }

    /// t's OMGS count set to n (the first n records kept).
    pub fn set_omgs_count(self, n: u32) {
        set_omgs_count_c(self.0, n);
    }
    /// JOIN_PUSH of `r` on t's RESV records with the caller's `cap`.
    pub fn push_resv(self, cap: &mut u32, r: &ResvRecord) -> bool {
        is(push_resv_c(self.0, cap, r))
    }

    /// t's RESV count.
    pub fn resv_count(self) -> u32 {
        resv_count_c(self.0)
    }

    /// t's RESV records sorted by C's qsort with join_resv_cmp (C's order of equal keys).
    pub fn sort_resv(self) {
        sort_resv_c(self.0);
    }

    /// t's RESV records.
    pub fn resv(self) -> &'static [ResvRecord] {
        table(resv_c(self.0), resv_count_c(self.0))
    }

    /// t's RESV records, to change in place.
    pub fn resv_mut(self) -> &'static mut [ResvRecord] {
        let records = resv_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, resv_count_c(self.0) as usize) }
    }

    /// t's RESV count set to n (the first n records kept).
    pub fn set_resv_count(self, n: u32) {
        set_resv_count_c(self.0, n);
    }
    /// JOIN_PUSH of `r` on t's ZREF records with the caller's `cap`.
    pub fn push_zref(self, cap: &mut u32, r: &ZrefRecord) -> bool {
        is(push_zref_c(self.0, cap, r))
    }

    /// t's ZREF count.
    pub fn zref_count(self) -> u32 {
        zref_count_c(self.0)
    }

    /// t's ZREF records sorted by C's qsort with join_zref_cmp (C's order of equal keys).
    pub fn sort_zref(self) {
        sort_zref_c(self.0);
    }

    /// t's ZREF records.
    pub fn zref(self) -> &'static [ZrefRecord] {
        table(zref_c(self.0), zref_count_c(self.0))
    }

    /// t's ZREF records, to change in place.
    pub fn zref_mut(self) -> &'static mut [ZrefRecord] {
        let records = zref_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, zref_count_c(self.0) as usize) }
    }

    /// t's ZREF count set to n (the first n records kept).
    pub fn set_zref_count(self, n: u32) {
        set_zref_count_c(self.0, n);
    }
    /// JOIN_PUSH of `r` on t's CONN records with the caller's `cap`.
    pub fn push_conn(self, cap: &mut u32, r: &ConnRecord) -> bool {
        is(push_conn_c(self.0, cap, r))
    }

    /// t's CONN count.
    pub fn conn_count(self) -> u32 {
        conn_count_c(self.0)
    }

    /// t's CONN records sorted by C's qsort with join_conn_cmp (C's order of equal keys).
    pub fn sort_conn(self) {
        sort_conn_c(self.0);
    }

    /// t's CONN records.
    pub fn conn(self) -> &'static [ConnRecord] {
        table(conn_c(self.0), conn_count_c(self.0))
    }

    /// t's CONN records, to change in place.
    pub fn conn_mut(self) -> &'static mut [ConnRecord] {
        let records = conn_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, conn_count_c(self.0) as usize) }
    }

    /// t's CONN count set to n (the first n records kept).
    pub fn set_conn_count(self, n: u32) {
        set_conn_count_c(self.0, n);
    }
    /// JOIN_PUSH of `r` on t's WARP records with the caller's `cap`.
    pub fn push_warp(self, cap: &mut u32, r: &WarpRecord) -> bool {
        is(push_warp_c(self.0, cap, r))
    }

    /// t's WARP count.
    pub fn warp_count(self) -> u32 {
        warp_count_c(self.0)
    }

    /// t's WARP records sorted by C's qsort with join_warp_cmp (C's order of equal keys).
    pub fn sort_warp(self) {
        sort_warp_c(self.0);
    }

    /// t's WARP records.
    pub fn warp(self) -> &'static [WarpRecord] {
        table(warp_c(self.0), warp_count_c(self.0))
    }

    /// t's WARP records, to change in place.
    pub fn warp_mut(self) -> &'static mut [WarpRecord] {
        let records = warp_c(self.0);
        if records.is_null() { &mut [] } else { slice_mut(records, warp_count_c(self.0) as usize) }
    }

    /// t's WARP count set to n (the first n records kept).
    pub fn set_warp_count(self, n: u32) {
        set_warp_count_c(self.0, n);
    }

    /// JOIN_PUSH of `r` on t's LSTN records with the caller's `cap`.
    pub fn push_lstn(self, cap: &mut u32, r: &LstnRecord) -> bool {
        is(push_lstn_c(self.0, cap, r))
    }

    /// t's LSTN count.
    pub fn lstn_count(self) -> u32 {
        lstn_count_c(self.0)
    }

    /// t's LSTN records sorted by C's qsort with join_lstn_cmp (C's order of equal keys).
    pub fn sort_lstn(self) {
        sort_lstn_c(self.0);
    }

    /// The runtime IDs of t's CUEI records.
    pub fn cue_runtimes(self) -> impl Iterator<Item = u64> {
        (0..cuei_count_c(self.0)).map(move |i| cuei_runtime_c(self.0, i))
    }

    /// t's LSTN records.
    pub fn lstn(self) -> &'static [LstnRecord] {
        table(lstn_c(self.0), lstn_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's SRCS records with C's join_srcs_capn: false when it cannot grow.
    pub fn push_srcs(self, r: &SrcsRecord) -> bool {
        is(push_srcs_c(self.0, r))
    }

    /// t's SRCS records.
    pub fn srcs(self) -> &'static [SrcsRecord] {
        table(srcs_c(self.0), srcs_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's BCLK records with the caller's `cap`: false when it cannot grow.
    pub fn push_bclk(self, cap: &mut u32, r: &BclkRecord) -> bool {
        is(push_bclk_c(self.0, cap, r))
    }

    /// t's BCLK records.
    pub fn bclk(self) -> &'static [BclkRecord] {
        table(bclk_c(self.0), bclk_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's DEFR records with the caller's `cap`: false when it cannot grow.
    pub fn push_defr(self, cap: &mut u32, r: &DefrRecord) -> bool {
        is(push_defr_c(self.0, cap, r))
    }

    /// t's DEFR count.
    pub fn defr_count(self) -> u32 {
        defr_count_c(self.0)
    }

    /// t's DEFR records.
    pub fn defr(self) -> &'static [DefrRecord] {
        table(defr_c(self.0), defr_count_c(self.0))
    }

    /// t's ANIS records.
    pub fn anis(self) -> &'static [AnisRecord] {
        table(anis_c(self.0), anis_count_c(self.0))
    }

    /// t's ANIL records.
    pub fn anil(self) -> &'static [AnilRecord] {
        table(anil_c(self.0), anil_count_c(self.0))
    }

    /// JOIN_PUSH of `r` on t's VIEWK records with the caller's `cap`.
    pub fn push_viewk(self, cap: &mut u32, r: &ViewkRecord) -> bool {
        is(push_viewk_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's VIEWKC records with the caller's `cap`.
    pub fn push_viewkc(self, cap: &mut u32, r: &ViewkcRecord) -> bool {
        is(push_viewkc_c(self.0, cap, r))
    }

    /// JOIN_PUSH of `r` on t's SHOOT records with the caller's `cap`.
    pub fn push_shoot(self, cap: &mut u32, r: &ShootRecord) -> bool {
        is(push_shoot_c(self.0, cap, r))
    }

    /// t's SHOOT count.
    pub fn shoot_count(self) -> u32 {
        shoot_count_c(self.0)
    }

    /// t's SHOOT records sorted by C's qsort with join_shoot_cmp.
    pub fn sort_shoot(self) {
        sort_shoot_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's ATTK records with the caller's `cap`.
    pub fn push_attk(self, cap: &mut u32, r: &AttkRecord) -> bool {
        is(push_attk_c(self.0, cap, r))
    }

    /// t's ATTK count.
    pub fn attk_count(self) -> u32 {
        attk_count_c(self.0)
    }

    /// t's ATTK records sorted by C's qsort with join_attk_cmp.
    pub fn sort_attk(self) {
        sort_attk_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's LIVEF records with the caller's `cap`.
    pub fn push_livef(self, cap: &mut u32, r: &LivefRecord) -> bool {
        is(push_livef_c(self.0, cap, r))
    }

    /// t's LIVEF count.
    pub fn livef_count(self) -> u32 {
        livef_count_c(self.0)
    }

    /// t's LIVEF records sorted by C's qsort with join_livef_cmp.
    pub fn sort_livef(self) {
        sort_livef_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's SPEC records with the caller's `cap`.
    pub fn push_spec(self, cap: &mut u32, r: &SpecRecord) -> bool {
        is(push_spec_c(self.0, cap, r))
    }

    /// t's SPEC count.
    pub fn spec_count(self) -> u32 {
        spec_count_c(self.0)
    }

    /// t's SPEC records sorted by C's qsort with join_spec_cmp.
    pub fn sort_spec(self) {
        sort_spec_c(self.0);
    }

    /// JOIN_PUSH of `r` on t's NAVC records with the caller's `cap`.
    pub fn push_navc(self, cap: &mut u32, r: &NavcRecord) -> bool {
        is(push_navc_c(self.0, cap, r))
    }

    /// t's NAVC count.
    pub fn navc_count(self) -> u32 {
        navc_count_c(self.0)
    }

    /// t's NAVC records sorted by C's qsort with join_navc_cmp.
    pub fn sort_navc(self) {
        sort_navc_c(self.0);
    }

    // capture/ (cx-join2)
    /// Append one ACCT record with the caller's capacity.
    pub fn push_acct(self, cap: &mut u32, r: &AcctRecord) -> bool {
        is(push_acct_c(self.0, cap, r))
    }

    /// The ACCT records in package order.
    pub fn acct(self) -> &'static [AcctRecord] {
        table(acct_c(self.0), acct_count_c(self.0))
    }

    /// Sort ACCT with C's qsort and keep the first record for each key.
    pub fn finish_acct(self) {
        let count = acct_count_c(self.0);
        if count > 1 {
            sort_acct_c(self.0);
        }
        let records = acct_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_apply::acct_order);
        set_acct_count_c(self.0, keep);
    }

    /// Append one KIDS record with the caller's capacity.
    pub fn push_kids(self, cap: &mut u32, r: &KidsRecord) -> bool {
        is(push_kids_c(self.0, cap, r))
    }

    /// The KIDS records in package order.
    pub fn kids(self) -> &'static [KidsRecord] {
        table(kids_c(self.0), kids_count_c(self.0))
    }

    /// Sort KIDS with C's qsort and keep the first record for each key.
    pub fn finish_kids(self) {
        let count = kids_count_c(self.0);
        if count > 1 {
            sort_kids_c(self.0);
        }
        let records = kids_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_apply::kids_order);
        set_kids_count_c(self.0, keep);
    }

    /// Append one DOOR record with the caller's capacity.
    pub fn push_door(self, cap: &mut u32, r: &DoorRecord) -> bool {
        is(push_door_c(self.0, cap, r))
    }

    /// The DOOR records in package order.
    pub fn door(self) -> &'static [DoorRecord] {
        table(door_c(self.0), door_count_c(self.0))
    }

    /// Sort DOOR with C's qsort and keep the first record for each key.
    pub fn finish_door(self) {
        let count = door_count_c(self.0);
        if count > 1 {
            sort_door_c(self.0);
        }
        let records = door_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_apply::door_order);
        set_door_count_c(self.0, keep);
    }

    /// Append one DKEY record with the caller's capacity.
    pub fn push_dkey(self, cap: &mut u32, r: &DkeyRecord) -> bool {
        is(push_dkey_c(self.0, cap, r))
    }

    /// The DKEY records in package order.
    pub fn dkey(self) -> &'static [DkeyRecord] {
        table(dkey_c(self.0), dkey_count_c(self.0))
    }

    /// Sort DKEY with C's qsort and keep the first record for each key.
    pub fn finish_dkey(self) {
        let count = dkey_count_c(self.0);
        if count > 1 {
            sort_dkey_c(self.0);
        }
        let records = dkey_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_restore::dkey_order);
        set_dkey_count_c(self.0, keep);
    }

    /// Append one DRON record with the caller's capacity.
    pub fn push_dron(self, cap: &mut u32, r: &DronRecord) -> bool {
        is(push_dron_c(self.0, cap, r))
    }

    /// The DRON records in package order.
    pub fn dron(self) -> &'static [DronRecord] {
        table(dron_c(self.0), dron_count_c(self.0))
    }

    /// Sort DRON with C's qsort and keep the first record for each key.
    pub fn finish_dron(self) {
        let count = dron_count_c(self.0);
        if count > 1 {
            sort_dron_c(self.0);
        }
        let records = dron_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_restore::dron_order);
        set_dron_count_c(self.0, keep);
    }

    /// Append one REFP record with the caller's capacity.
    pub fn push_refp(self, cap: &mut u32, r: &RefpRecord) -> bool {
        is(push_refp_c(self.0, cap, r))
    }

    /// The REFP records in package order.
    pub fn refp(self) -> &'static [RefpRecord] {
        table(refp_c(self.0), refp_count_c(self.0))
    }

    /// Sort REFP with C's qsort and keep the first record for each key.
    pub fn finish_refp(self) {
        let count = refp_count_c(self.0);
        if count > 1 {
            sort_refp_c(self.0);
        }
        let records = refp_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_restore::refp_order);
        set_refp_count_c(self.0, keep);
    }

    /// Spawn records accumulated so far, checked before each append.
    pub fn spwn_count(self) -> u32 {
        spwn_count_c(self.0)
    }

    /// Append one SPWN record with the caller's capacity.
    pub fn push_spwn(self, cap: &mut u32, r: &SpwnRecord) -> bool {
        is(push_spwn_c(self.0, cap, r))
    }

    /// The SPWN records in package order.
    pub fn spwn(self) -> &'static [SpwnRecord] {
        table(spwn_c(self.0), spwn_count_c(self.0))
    }

    /// Sort SPWN with C's qsort and keep the first record for each key.
    pub fn finish_spwn(self) {
        let count = spwn_count_c(self.0);
        if count > 1 {
            sort_spwn_c(self.0);
        }
        let records = spwn_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_restore::spwn_order);
        set_spwn_count_c(self.0, keep);
    }

    /// Append one BNDS record with the caller's capacity.
    pub fn push_bnds(self, cap: &mut u32, r: &BndsRecord) -> bool {
        is(push_bnds_c(self.0, cap, r))
    }

    /// The BNDS records in package order.
    pub fn bnds(self) -> &'static [BndsRecord] {
        table(bnds_c(self.0), bnds_count_c(self.0))
    }

    /// Sort BNDS with C's qsort and keep the first record for each key.
    pub fn finish_bnds(self) {
        let count = bnds_count_c(self.0);
        if count > 1 {
            sort_bnds_c(self.0);
        }
        let records = bnds_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), containers_restore::bnds_order);
        set_bnds_count_c(self.0, keep);
    }

    /// Append one FOBJ record with the caller's capacity.
    pub fn push_fobj(self, cap: &mut u32, r: &FobjRecord) -> bool {
        is(push_fobj_c(self.0, cap, r))
    }

    /// The FOBJ records in package order.
    pub fn fobj(self) -> &'static [FobjRecord] {
        table(fobj_c(self.0), fobj_count_c(self.0))
    }

    /// Sort the complete field lists without dropping duplicate places.
    pub fn finish_fobj(self) {
        let count = fobj_count_c(self.0);
        if count > 1 {
            sort_fobj_c(self.0);
        }
    }

    /// Append one PMOD record with the caller's capacity.
    pub fn push_pmod(self, cap: &mut u32, r: &PmodRecord) -> bool {
        is(push_pmod_c(self.0, cap, r))
    }

    /// The PMOD records in package order.
    pub fn pmod(self) -> &'static [PmodRecord] {
        table(pmod_c(self.0), pmod_count_c(self.0))
    }

    /// Sort PMOD with C's qsort and keep the first record for each key.
    pub fn finish_pmod(self) {
        let count = pmod_count_c(self.0);
        if count > 1 {
            sort_pmod_c(self.0);
        }
        let records = pmod_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), economy_apply::pmod_order);
        set_pmod_count_c(self.0, keep);
    }

    /// The first record of a container whose capture can still be rolled back.
    pub fn need_count(self) -> u32 {
        need_count_c(self.0)
    }

    /// Discard the current container's records after a failed read.
    pub fn truncate_need(self, first: u32) {
        set_need_count_c(self.0, first);
    }

    /// Append one NEED record with the caller's capacity.
    pub fn push_need(self, cap: &mut u32, r: &NeedRecord) -> bool {
        is(push_need_c(self.0, cap, r))
    }

    /// The NEED records in package order.
    pub fn need(self) -> &'static [NeedRecord] {
        table(need_c(self.0), need_count_c(self.0))
    }

    /// Sort NEED with C's qsort and keep the first record for each key.
    pub fn finish_need(self) {
        let count = need_count_c(self.0);
        if count > 1 {
            sort_need_c(self.0);
        }
        let records = need_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), economy_apply::need_order);
        set_need_count_c(self.0, keep);
    }

    /// Append one SHGR record with the caller's capacity.
    pub fn push_shgr(self, cap: &mut u32, r: &ShgrRecord) -> bool {
        is(push_shgr_c(self.0, cap, r))
    }

    /// The SHGR records in package order.
    pub fn shgr(self) -> &'static [ShgrRecord] {
        table(shgr_c(self.0), shgr_count_c(self.0))
    }

    /// Sort SHGR with C's qsort and keep the first record for each key.
    pub fn finish_shgr(self) {
        let count = shgr_count_c(self.0);
        if count > 1 {
            sort_shgr_c(self.0);
        }
        let records = shgr_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), ship_state::shgr_order);
        set_shgr_count_c(self.0, keep);
    }

    /// Append one SHPW record with the caller's capacity.
    pub fn push_shpw(self, cap: &mut u32, r: &ShpwRecord) -> bool {
        is(push_shpw_c(self.0, cap, r))
    }

    /// The SHPW records in package order.
    pub fn shpw(self) -> &'static [ShpwRecord] {
        table(shpw_c(self.0), shpw_count_c(self.0))
    }

    /// Sort SHPW with C's qsort and keep the first record for each key.
    pub fn finish_shpw(self) {
        let count = shpw_count_c(self.0);
        if count > 1 {
            sort_shpw_c(self.0);
        }
        let records = shpw_c(self.0);
        assert!(!records.is_null() || count == 0);
        let keep = capture::unique(slice_mut(records, count as usize), ship_state::shpw_order);
        set_shpw_count_c(self.0, keep);
    }

    /// Reference counts in session order.
    pub fn rcnt(self) -> &'static [RcntRecord] {
        table(rcnt_c(self.0), self.rcnt_count())
    }

    /// Append a settled pose with the capture's current capacity.
    pub fn push_viewp(self, cap: &mut u32, r: &ViewpRecord) -> bool {
        is(push_viewp_c(self.0, cap, r))
    }

    /// Append both views' flags and attention with the capture's current capacity.
    pub fn push_viewf(self, cap: &mut u32, r: &ViewfRecord) -> bool {
        is(push_viewf_c(self.0, cap, r))
    }

    /// Sort settled poses using C's ordering of ties.
    pub fn sort_viewp(self) {
        if viewp_count_c(self.0) > 1 {
            sort_viewp_c(self.0);
        }
    }

    /// Append one VIEWM record with the capture's current capacity.
    pub fn push_viewm(self, cap: &mut u32, r: &ViewmRecord) -> bool {
        is(push_viewm_c(self.0, cap, r))
    }

    /// Sort VIEWM records using C's ordering of ties.
    pub fn sort_viewm(self) {
        if viewm_count_c(self.0) > 1 {
            sort_viewm_c(self.0);
        }
    }

    /// Sort flag records using C's ordering of ties.
    pub fn sort_viewf(self) {
        if viewf_count_c(self.0) > 1 {
            sort_viewf_c(self.0);
        }
    }

    /// Append an active source, sector deadline or scheduler cursor.
    pub fn push_gravs(self, cap: &mut u32, r: &GravsRecord) -> bool {
        is(push_gravs_c(self.0, cap, r))
    }

    /// Sort both tables before dropping duplicate owners and their contacts.
    pub fn sorted_radar(self) -> (&'static mut [GravRecord], &'static mut [GravcRecord]) {
        let units = grav_count_c(self.0);
        let contacts = self.gravc_count();
        if units != 0 {
            sort_grav_c(self.0);
        }
        if contacts != 0 {
            sort_gravc_c(self.0);
        }
        (slice_mut(grav_c(self.0), units as usize), slice_mut(gravc_c(self.0), contacts as usize))
    }

    /// Publish both compacted lengths only after filtering the contacts.
    pub fn set_radar_counts(self, units: u32, contacts: u32) {
        set_grav_count_c(self.0, units);
        self.set_gravc_count(contacts);
    }

    /// Append one SPLM row using the capture's capacity.
    pub fn push_splm(self, r: &SplmRecord) -> bool {
        is(push_splm_c(self.0, r))
    }

    /// Append one SPLME row using the capture's capacity.
    pub fn push_splme(self, r: &SplmeRecord) -> bool {
        is(push_splme_c(self.0, r))
    }

    /// Append one SPLMSEG row using the capture's capacity.
    pub fn push_splmseg(self, r: &SplineRecord) -> bool {
        is(push_splmseg_c(self.0, r))
    }

    /// Append one FLIGHT row using the capture's capacity.
    pub fn push_flight(self, cap: &mut u32, r: &FlightRecord) -> bool {
        is(push_flight_c(self.0, cap, r))
    }

    /// Append one AGENT row using the capture's capacity.
    pub fn push_agent(self, cap: &mut u32, r: &AgentRecord) -> bool {
        is(push_agent_c(self.0, cap, r))
    }

    /// Append one SPLINE row using the capture's capacity.
    pub fn push_spline(self, cap: &mut u32, r: &SplineRecord) -> bool {
        is(push_spline_c(self.0, cap, r))
    }

    /// Append one LDC row using the capture's capacity.
    pub fn push_ldc(self, cap: &mut u32, r: &LdcRecord) -> bool {
        is(push_ldc_c(self.0, cap, r))
    }

    /// PBNK records in session order.
    pub fn pbnk(self) -> &'static [PbnkRecord] {
        table(pbnk_c(self.0), pbnk_count_c(self.0))
    }

    /// AGCB records in session order.
    pub fn agcb(self) -> &'static [AgcbRecord] {
        table(agcb_c(self.0), agcb_count_c(self.0))
    }

    /// ARES records in session order.
    pub fn ares(self) -> &'static [AresRecord] {
        table(ares_c(self.0), ares_count_c(self.0))
    }

    /// AGTT records in session order.
    pub fn agtt(self) -> &'static [AgttRecord] {
        table(agtt_c(self.0), agtt_count_c(self.0))
    }

    /// LDC records in session order.
    pub fn ldc(self) -> &'static [LdcRecord] {
        table(ldc_c(self.0), ldc_count_c(self.0))
    }

    /// Entry and segment counts before trying a route that may have to be discarded.
    pub fn spline_counts(self) -> (u32, u32) {
        (splme_count_c(self.0), splmseg_count_c(self.0))
    }

    /// Discard just this route, keeping both allocations and earlier routes.
    pub fn discard_route(self, before: (u32, u32)) {
        set_splme_count_c(self.0, before.0);
        set_splmseg_count_c(self.0, before.1);
    }

    /// Sort drift controllers by portable key, without discarding ties.
    pub fn sort_ldc(self) {
        if ldc_count_c(self.0) > 1 {
            sort_ldc_c(self.0);
        }
    }

    /// The number of pathing bank records, also used when the selectors are unreadable.
    pub fn pbnk_count(self) -> u32 {
        pbnk_count_c(self.0)
    }

    /// The number of result records before testing the read selector.
    pub fn ares_count(self) -> u32 {
        ares_count_c(self.0)
    }

    /// The number of drift controllers before testing the layout pin.
    pub fn ldc_count(self) -> u32 {
        ldc_count_c(self.0)
    }

    // part 39
    /// Capture both possible body slots through the owner of the body table.
    pub fn capture_body(self, object: Address, portable: u64, cap: &mut u32) -> bool {
        is(capture_body_c(self.0, object, portable, cap))
    }

    /// Sort and validate the body section before sorting the build updates.
    pub fn sort_body(self) -> bool {
        is(sort_body_c(self.0))
    }

    /// Append a complete pair of pilot banks with the shared PBNK capacity.
    pub fn push_pbnk(self, r: &PbnkRecord) -> bool {
        is(push_pbnk_c(self.0, r))
    }

    /// Publish the batch pointer before waking any workers.
    pub fn publish_batch(self) {
        publish_batch_c(self.0);
    }

    /// Invoke the separate diagnostic module after the OMGS sort.
    pub fn watch_session(self) {
        watch_session_c(self.0);
    }

    /// Only the main thread, after all workers have returned, numbers the sorted bullets.
    pub fn bullets_mut(self) -> &'static mut [BulletRecord] {
        let rows = bullets_mut_c(self.0);
        let n = self.bullet_count();
        assert!(!rows.is_null() || n == 0);
        slice_mut(rows, n as usize)
    }

    /// Append a HEALTH record with its local walk capacity.
    pub fn push_health(self, cap: &mut u32, r: &HealthRecord) -> bool {
        is(push_health_c(self.0, cap, r))
    }

    /// Order HEALTH with the saver's comparator.
    pub fn sort_health(self) {
        if health_count_c(self.0) != 0 {
            sort_health_c(self.0);
        }
    }

    /// Sorted HEALTH records for duplicate detection.
    pub fn health_rows(self) -> &'static [HealthRecord] {
        table(walk_health_c(self.0), health_count_c(self.0))
    }

    /// Append a BUPD record with its local walk capacity.
    pub fn push_bupd(self, cap: &mut u32, r: &BupdRecord) -> bool {
        is(push_bupd_c(self.0, cap, r))
    }

    /// Order BUPD with the saver's comparator.
    pub fn sort_bupd(self) {
        if bupd_count_c(self.0) != 0 {
            sort_bupd_c(self.0);
        }
    }

    /// Sorted BUPD records for duplicate detection.
    pub fn builds(self) -> &'static [BupdRecord] {
        table(walk_bupd_c(self.0), bupd_count_c(self.0))
    }

    /// Append a NAVT record with its local walk capacity.
    pub fn push_navt(self, cap: &mut u32, r: &NavtRecord) -> bool {
        is(push_navt_c(self.0, cap, r))
    }

    /// Order NAVT with the saver's comparator.
    pub fn sort_navt(self) {
        if navt_count_c(self.0) > 1 {
            sort_navt_c(self.0);
        }
    }

    /// NAVT duplicate candidates. Neither the sort nor the comparison touches a lone row.
    pub fn nav_tails(self) -> &'static [NavtRecord] {
        let n = navt_count_c(self.0);
        if n > 1 { table(navt_c(self.0), n) } else { &[] }
    }

    /// Append a POSE record with its local walk capacity.
    pub fn push_pose(self, cap: &mut u32, r: &PoseRecord) -> bool {
        is(push_pose_c(self.0, cap, r))
    }

    /// Order POSE with the saver's comparator.
    pub fn sort_pose(self) {
        if pose_count_c(self.0) != 0 {
            sort_pose_c(self.0);
        }
    }

    /// Sorted POSE records for duplicate detection.
    pub fn poses(self) -> &'static [PoseRecord] {
        table(walk_pose_c(self.0), pose_count_c(self.0))
    }

    /// Append a SHIELD record with its local walk capacity.
    pub fn push_shield(self, cap: &mut u32, r: &ShieldRecord) -> bool {
        is(push_shield_c(self.0, cap, r))
    }

    /// Order SHIELD with the saver's comparator.
    pub fn sort_shield(self) {
        if shield_count_c(self.0) != 0 {
            sort_shield_c(self.0);
        }
    }

    /// Append a NAV record with its local walk capacity.
    pub fn push_nav(self, cap: &mut u32, r: &NavRecord) -> bool {
        is(push_nav_c(self.0, cap, r))
    }

    /// Order NAV with the saver's comparator.
    pub fn sort_nav(self) {
        if nav_count_c(self.0) != 0 {
            sort_nav_c(self.0);
        }
    }

    /// Sorted NAV records for duplicate detection.
    pub fn nav_rows(self) -> &'static [NavRecord] {
        table(walk_nav_c(self.0), nav_count_c(self.0))
    }

    /// Append a ATTN record with its local walk capacity.
    pub fn push_attn(self, cap: &mut u32, r: &AttnRecord) -> bool {
        is(push_attn_c(self.0, cap, r))
    }

    /// Order ATTN with the saver's comparator.
    pub fn sort_attn(self) {
        if attn_count_c(self.0) != 0 {
            sort_attn_c(self.0);
        }
    }

    /// Order REGION with the saver's comparator.
    pub fn sort_region(self) {
        if region_count_c(self.0) != 0 {
            sort_region_c(self.0);
        }
    }

    /// Sorted REGION records for duplicate detection.
    pub fn regions(self) -> &'static [RegionRecord] {
        table(walk_region_c(self.0), region_count_c(self.0))
    }

    /// Order FLIGHT with the saver's comparator.
    pub fn sort_flight(self) {
        if flight_count_c(self.0) != 0 {
            sort_flight_c(self.0);
        }
    }

    /// Order SPLINE with the saver's comparator.
    pub fn sort_spline(self) {
        if spline_count_c(self.0) != 0 {
            sort_spline_c(self.0);
        }
    }

    /// Order AGENT with the saver's comparator.
    pub fn sort_agent(self) {
        if agent_count_c(self.0) != 0 {
            sort_agent_c(self.0);
        }
    }

    /// Order AGCB with the saver's comparator.
    pub fn sort_agcb(self) {
        if agcb_count_c(self.0) > 1 {
            sort_agcb_c(self.0);
        }
    }

    /// Order PBNK with the saver's comparator.
    pub fn sort_pbnk(self) {
        if pbnk_count_c(self.0) > 1 {
            sort_pbnk_c(self.0);
        }
    }

    /// Order ARES with the saver's comparator.
    pub fn sort_ares(self) {
        if ares_count_c(self.0) > 1 {
            sort_ares_c(self.0);
        }
    }

    /// Order UNDK with the saver's comparator.
    pub fn sort_undk(self) {
        if undk_count_c(self.0) > 1 {
            sort_undk_c(self.0);
        }
    }

    /// Order AGTT with the saver's comparator.
    pub fn sort_agtt(self) {
        if agtt_count_c(self.0) != 0 {
            sort_agtt_c(self.0);
        }
    }

    /// Order ROUTE with the saver's comparator.
    pub fn sort_route(self) {
        if route_count_c(self.0) != 0 {
            sort_route_c(self.0);
        }
    }

    /// Order PARAM with the saver's comparator.
    pub fn sort_param(self) {
        if param_count_c(self.0) != 0 {
            sort_param_c(self.0);
        }
    }

    /// Append a DOCK record with its local walk capacity.
    pub fn push_dock(self, cap: &mut u32, r: &DockRecord) -> bool {
        is(push_dock_c(self.0, cap, r))
    }

    /// Order DOCK with the saver's comparator.
    pub fn sort_dock(self) {
        if dock_count_c(self.0) != 0 {
            sort_dock_c(self.0);
        }
    }

    /// Order STEER with the saver's comparator.
    pub fn sort_steer(self) {
        if steer_count_c(self.0) != 0 {
            sort_steer_c(self.0);
        }
    }

    /// Order STEERPT with the saver's comparator.
    pub fn sort_steerpt(self) {
        if steerpt_count_c(self.0) != 0 {
            sort_steerpt_c(self.0);
        }
    }

    /// Order SOLVER with the saver's comparator.
    pub fn sort_solver(self) {
        if solver_count_c(self.0) != 0 {
            sort_solver_c(self.0);
        }
    }

    /// Order PCSV with the saver's comparator.
    pub fn sort_pcsv(self) {
        if pcsv_count_c(self.0) > 1 {
            sort_pcsv_c(self.0);
        }
    }

    /// PCSV duplicate candidates. Neither the sort nor the comparison touches a lone row.
    pub fn pilot_solvers(self) -> &'static [SolverRecord] {
        let n = pcsv_count_c(self.0);
        if n > 1 { table(pcsv_c(self.0), n) } else { &[] }
    }

    /// Order SPLM with the saver's comparator.
    pub fn sort_splm(self) {
        if splm_count_c(self.0) != 0 {
            sort_splm_c(self.0);
        }
    }

    /// Order SPLME with the saver's comparator.
    pub fn sort_splme(self) {
        if splme_count_c(self.0) != 0 {
            sort_splme_c(self.0);
        }
    }

    /// Order SPLMSEG with the saver's comparator.
    pub fn sort_splmseg(self) {
        if splmseg_count_c(self.0) != 0 {
            sort_splmseg_c(self.0);
        }
    }

    /// Order BULLET with the saver's comparator.
    pub fn sort_bullet(self) {
        if bullet_count_c(self.0) != 0 {
            sort_bullet_c(self.0);
        }
    }
}

/// C's join_gravb_insert (the map's operator[]; tests replace it): the entry's value block for `key`, NULL when
/// none.
pub fn gravb_insert(map: Address, key: &mut u64) -> Address {
    gravb_insert_c(map.value(), key)
}

/// An object's view handler called as X4 calls it: (object, object, game time).
pub fn view_handler_call(handler: Address, object: Address, time: f64) {
    view_handler_call_c(handler.value(), object.value(), time);
}

/// ++join_cap.grav_passive.
pub fn count_grav_passive() {
    count_grav_passive_c();
}

/// C's join_grav_lock (a unit's or the list's critical section; tests replace it): entered or left.
pub fn grav_lock(at: Address, enter: bool) {
    selected(&lock_unit)(at.as_c().cast(), flag(enter));
}

/// C's join_gravq_cs (the worker's ready lock; tests replace it): entered or left.
pub fn gravq_cs(at: Address, enter: bool) {
    selected(&lock_queue)(at.as_c().cast(), flag(enter));
}

/// The worker's ready byte, read as X4's own code reads it (C's `*(volatile unsigned char *)`).
pub fn ready_byte(at: Address) -> u8 {
    ready_byte_c(at.value())
}

/// gravidar_deadlines' gdl_armed: the first-Move table in use.
pub fn gdl_armed() -> bool {
    is(gdl_armed_c())
}

/// gravidar_deadlines' first-Move table slot `h` (gdl_seen[h]).
pub fn gdl_seen(h: usize) -> u64 {
    gdl_seen_c(h)
}

/// C's join_gravn_cap = 0: a fresh GRAVN table.
pub fn gravn_capacity_reset() {
    gravn_capacity_reset_c();
}

/// C's join_gravq_cap = 0: a fresh GRAVQ table.
pub fn gravq_capacity_reset() {
    gravq_capacity_reset_c();
}

/// join_cap.gravq_busy = 0.
pub fn gravq_busy_reset() {
    gravq_busy_reset_c();
}

/// ++join_cap.gravq_busy.
pub fn gravq_busy_add() {
    gravq_busy_add_c();
}

/// join_cap.gravq_global = n: the event queue's size at T.
pub fn gravq_global_set(n: u32) {
    gravq_global_set_c(n);
}

/// C's restore set join_gravp_set (join_gravp_nset entries), changed in place.
pub fn settled() -> &'static mut [GravpSettled] {
    let set = settled_c();
    if set.is_null() { &mut [] } else { slice_mut(set, settled_count_c() as usize) }
}

/// C's join_gravp_nset.
pub fn settled_count() -> u32 {
    settled_count_c()
}

/// C's restore set sorted by C's qsort with join_gravp_set_cmp (C's order of equal keys).
pub fn settled_sort() {
    settled_sort_c();
}

/// C's restore set freed and emptied.
pub fn settled_drop() {
    settled_drop_c();
}

/// JOIN_PUSH of `e` on C's restore set: false when it cannot grow.
pub fn settled_push(e: &GravpSettled) -> bool {
    is(settled_push_c(e))
}

/// C's join_gravp_first[] set to 0.
pub fn gravp_first_reset() {
    gravp_first_reset_c();
}

/// ++join_gravp_first[k] (k < 5).
pub fn gravp_first_add(k: u32) {
    gravp_first_add_c(k);
}

/// C's keep list join_gravd_keep (join_gravd_nkeep entries), changed in place.
pub fn keep() -> &'static mut [GravdKeep] {
    let keep = keep_c();
    if keep.is_null() { &mut [] } else { slice_mut(keep, keep_count_c() as usize) }
}

/// C's keep list freed and emptied.
pub fn keep_drop() {
    keep_drop_c();
}

/// JOIN_PUSH of `e` on C's keep list: false when it cannot grow.
pub fn keep_push(e: &GravdKeep) -> bool {
    is(keep_push_c(e))
}

/// C's join_mapped_lo / hi and join_private_lo / hi set to 0: a fresh solver's region cache.
pub fn mapped_reset() {
    mapped_reset_c();
}

/// C's join_mapped (tests replace it): q an address of committed memory of this process.
pub fn mapped(q: u64) -> bool {
    is(mapped_c(q))
}

/// C's join_mapped_low (tests replace it): q an address of committed private memory below 4 GiB.
pub fn mapped_low(q: u64) -> bool {
    is(mapped_low_c(q))
}

/// ++join_cap.solver_mapped.
pub fn count_solver_mapped() {
    count_solver_mapped_c();
}

/// ++join_cap.solver_unknown.
pub fn count_solver_unknown() {
    count_solver_unknown_c();
}

/// ++join_cap.solver_over.
pub fn count_solver_over() {
    count_solver_over_c();
}

/// ++join_cap.bullet_fault.
pub fn count_bullet_fault() {
    count_bullet_fault_c();
}

/// ++join_cap.bullet_unkeyed.
pub fn count_bullet_unkeyed() {
    count_bullet_unkeyed_c();
}

/// ++join_cap.bullet_blocks.
pub fn count_bullet_blocks() {
    count_bullet_blocks_c();
}

/// ++join_cap.bullet_live.
pub fn count_bullet_live() {
    count_bullet_live_c();
}

/// ++join_cap.grav_dead.
pub fn count_grav_dead() {
    count_grav_dead_c();
}

/// ++join_cap.grav_unmapped.
pub fn count_grav_unmapped() {
    count_grav_unmapped_c();
}

/// ++join_cap.grav_fault.
pub fn count_grav_fault() {
    count_grav_fault_c();
}

/// ++join_cap.evq_fault.
pub fn count_evq_fault() {
    count_evq_fault_c();
}

pub use events_capture::{evq_at, jobe_switch};

/// The tests' synthetic job engine (C's join_jobe_engine_test), NULL outside the tests.
pub fn jobe_engine_test() -> Address {
    jobe_engine_test_c()
}

/// join_rx.jobe_held += n, interlocked as C's.
pub fn jobe_held_add(n: i64) {
    jobe_held_add_c(n);
}

/// C's join_evqt_type: an event class's type ID (tests replace the function).
pub fn evqt_type(cls: u32) -> u32 {
    evqt_type_c(cls)
}

/// An object's listener table bounds into `v` (listener_order's); false without one.
pub fn lstn_table(object: Address, v: &mut [usize; 2]) -> bool {
    let Some(table) = listener_order::lstn_table(object) else {
        return false;
    };
    *v = table;
    true
}

/// A listener table entry's type and its listener vector bounds into `lv` (listener_order's); false when unread.
pub fn lstn_entry(entry: usize, kind: &mut u32, lv: &mut [usize; 2]) -> bool {
    let Some((event, list)) = listener_order::lstn_entry(entry) else {
        return false;
    };
    (*kind, *lv) = (event, list);
    true
}

/// LSTN's scratch arrays for the admission (static in C as C's own: worker stacks are small), JOIN_LSTN_MAX long.
pub struct LstnScratch {
    /// The joiner's listeners' keys (kind, owner, script).
    pub keys: &'static mut [LstnRecord],
    /// Each listener's place among the session's records, -1 for none.
    pub at: &'static mut [c_int],
    /// The common listeners' slots.
    pub slots: &'static mut [u32],
}

/// LSTN's scratch arrays for the admission.
pub fn lstn_scratch() -> LstnScratch {
    let n = listener_order::LSTN_MAX as usize;
    LstnScratch {
        keys: slice_mut(lstn_keys_c(), n),
        at: slice_mut(lstn_at_c(), n),
        slots: slice_mut(lstn_slots_c(), n),
    }
}

/// LSTN's scratch of one vector's records for the capture (a C static).
pub fn lstn_records() -> &'static mut [LstnRecord] {
    slice_mut(lstn_records_c(), listener_order::LSTN_MAX as usize)
}

/// `n` listener pointers at `at` read through the join's reader into LSTN's C scratch; None on a failure.
pub fn lstn_listeners(at: usize, n: usize) -> Option<&'static [Address]> {
    let read = lstn_read_c(at, n as u32);
    (!read.is_null()).then(|| table(read.cast_const(), n as u32))
}

/// `n` waiting cues at `at` read through the join's reader into LSTN's C scratch: the cues, and the pairs as
/// words (cue, event ID in the low half); None on a failure.
pub fn lstn_waiting(at: usize, n: usize) -> Option<(&'static [Address], &'static [u64])> {
    let read = lstn_wait_read_c(at, n as u32);
    if read.is_null() {
        return None;
    }
    let pairs = table(read.cast_const(), 2 * n as u32);
    let cues = slice_mut(lstn_wait_cues_c(), n);
    for (cue, pair) in cues.iter_mut().zip(pairs.chunks_exact(2)) {
        *cue = Address::new(pair[0] as usize);
    }
    Some((cues, pairs))
}

/// The join's engine as LSTN sees it (C's join_lstn_engine, session/join), in a C static copy made per call.
pub fn lstn_engine() -> *const JoinEngine {
    lstn_engine_c()
}

/// SRCS's scratch arrays (static in C as C's own: worker stacks are small), JOIN_SRCS_MAX long.
pub struct SrcsScratch {
    /// The capture's sources of one listener.
    pub src: &'static mut [Address],
    /// The admission's session sources on the joiner.
    pub want: &'static mut [Address],
    /// The admission's joiner sources.
    pub have: &'static mut [Address],
    /// The admission's joiner sources' entries.
    pub have_at: &'static mut [usize],
}

/// SRCS's scratch arrays.
pub fn srcs_scratch() -> SrcsScratch {
    let n = listener_sources::SRCS_MAX as usize;
    SrcsScratch {
        src: slice_mut(srcs_src_c(), n),
        want: slice_mut(srcs_want_c(), n),
        have: slice_mut(srcs_have_c(), n),
        have_at: slice_mut(srcs_have_at_c(), n),
    }
}

/// Allocate the new listener slots with the same C allocator used by the caller.
pub fn new_srcs_set(cap: u32, n: u32) -> Option<SrcsSet> {
    let slot = scratch_calloc_c(cap as usize, size_of::<usize>());
    (!slot.is_null()).then_some(SrcsSet { slot: slot as usize, cap, n })
}

/// Borrow only the initialized slots of the caller's set.
pub fn srcs_slots(set: &mut SrcsSet) -> &mut [usize] {
    slice_mut(set.slot as *mut usize, set.cap as usize)
}

/// The set's slots freed (C's free(set.slot)).
pub fn srcs_set_free(set: &mut SrcsSet) {
    srcs_set_free_c(set);
}

/// `listener` registered on `source` for event type `kind` (C's join_srcs_register: X4's calls, a pointer the
/// tests replace): C's result.
pub fn srcs_register(source: Address, kind: u32, listener: Address) -> c_int {
    srcs_register_c(source.value(), kind, listener.value())
}

/// `listener` dropped from `source` (C's join_srcs_drop: X4's call, a pointer the tests replace).
pub fn srcs_drop(source: Address, listener: Address) {
    srcs_drop_c(source.value(), listener.value());
}

/// The gate's body clock table (C's bclk_entries, determinism/random/move_rng: a C static), BCLK_ENTRIES long.
pub fn bclk_entries() -> &'static mut [BclkEntry] {
    slice_mut(bclk_entries_c(), bclk_slots_c() as usize)
}

/// DEFR's test vtable `k` (C's join_defr_vt_test[k]; 0 when unset).
pub fn defr_vt_test(k: u32) -> usize {
    defr_vt_test_c(k)
}

/// DEFR's test registry (C's join_defr_registry_test; 0 when unset).
pub fn defr_registry_test() -> usize {
    defr_registry_test_c()
}

/// DEFR's test list header (C's join_defr_list_test; 0 when unset).
pub fn defr_list_test() -> usize {
    defr_list_test_c()
}

/// `event` posted to `listener` at `time` (C's join_defr_post: X4's call, a pointer the tests replace).
pub fn defr_post(listener: Address, event: Address, time: f64) {
    selected(&defer_event)(listener.as_c().cast(), event.as_c().cast(), time);
}

/// `bytes` of X4's heap for an event (C's join_flight_alloc: a pointer the tests replace); NULL when refused.
pub fn flight_alloc(bytes: usize) -> Address {
    Address::new(flight_alloc_c(bytes))
}

/// PORD: join_pord_saver = the session's queued Path orders at T (C's join_pord_walk, counted only).
pub fn pord_capture() {
    pord_capture_c();
}

/// C's scratch SOLVER record (join_watch reads it by name).
pub fn solver_scratch() -> *mut SolverRecord {
    solver_scratch_c()
}

/// C's scratch BULLET record.
pub fn bullet_scratch() -> *mut BulletRecord {
    bullet_scratch_c()
}

/// C's join_solver_dormant: the dormant solvers captured so far.
pub fn solver_dormant() -> u32 {
    solver_dormant_c()
}

/// ++join_solver_dormant.
pub fn solver_dormant_add() {
    solver_dormant_add_c();
}

pub use agent_state::{reset_probe, t1x_add};

/// C's note "solver,id=<portable>,check=<check>" (0: the save fails).
pub fn note_solver(portable: u64, check: &CStr) -> bool {
    is(note_solver_c(portable, check.as_ptr()))
}

/// C's note "pcsv,id=<portable>,check=data".
pub fn note_pcsv_data(portable: u64) -> bool {
    is(note_pcsv_data_c(portable))
}

/// C's join_bullet_registry: a test's synthetic registry, 0 for the engine's.
pub fn bullet_registry() -> usize {
    bullet_registry_c()
}

/// C's join_bullet_block_slots (tests shrink it).
pub fn bullet_block_slots() -> u32 {
    bullet_block_slots_c()
}

/// C's join_grav_worker_test: a test's synthetic worker, 0 for the engine's.
pub fn grav_worker_test() -> usize {
    grav_worker_test_c()
}

/// C's contact ID buffer join_grav_ids (GRAV_CONTACTS_MAX entries).
pub fn grav_ids() -> *mut u64 {
    grav_ids_c()
}

/// C's IKV refusal text join_ikv_refused (the JOIN status row reads it by name), all its bytes.
pub fn ikv_refused() -> &'static mut [u8] {
    slice_mut(ikv_refused_c().cast::<u8>(), ikv_refused_size_c())
}

/// C's ANIS refusal text join_anis_refused (the JOIN status row reads it by name), all its bytes.
pub fn anis_refused() -> &'static mut [u8] {
    slice_mut(anis_refused_c().cast::<u8>(), anis_refused_size_c())
}

/// C's join_anis_kind: the ANIS kinds of difference (another count, first key, signature, first index, state).
pub fn anis_kind() -> &'static mut [u64] {
    slice_mut(anis_kind_c(), 5)
}

/// C's join_anis_why: why a unit could not take the session's state (no owner or too many stages, a state the
/// session has not, the state, the next state, a stage not in the template).
pub fn anis_why() -> &'static mut [u64] {
    slice_mut(anis_why_c(), 5)
}

/// The session's state entered on the joiner's unit (C's join_anis_set: X4's two calls, or a test's).
pub fn anis_set(owner: Address, unit: Address, state: Address) {
    selected(&set_animation)(owner, unit, state);
}

/// A template stage appended to a sequence's queue (C's join_anis_push: X4's append, or a test's).
pub fn anis_push(seq: Address, stage: usize) {
    selected(&push_stage)(seq, stage);
}

/// A waiting listener of class `cls` made on `unit` for `target` (C's join_anil_make: X4's constructor and
/// append, or a test's); false when it could not be made.
pub fn anil_make(unit: Address, cls: u32, target: Address, flag: u8) -> bool {
    is(selected(&attach_listener)(unit, cls, target, c_uint::from(flag)))
}

/// A shooter that is not in a player's list yet (C's join_noticed_add: X4's own way, or a test's).
pub fn noticed_add(map: Address, shooter: u64, until: u64) {
    selected(&put_shooter)(map, shooter, until);
}

/// `load` run as a load of the admission's (C's join_ids_admit_load set around it): its answer and the runtime
/// IDs it took from the join's list (C's RID_JOIN_ALLOCS before and after).
pub fn admit_loaded<R>(load: impl FnOnce() -> R) -> (R, u64) {
    let before = join_allocs_c();
    admit_load_c(1);
    let answer = load();
    admit_load_c(0);
    (answer, join_allocs_c().wrapping_sub(before))
}

/// An NPC's animation state made from its character (C's join_npca_start: X4's call, or a test's).
pub fn npca_start(npc: Address) {
    selected(&start_animation)(npc.as_c().cast());
}

/// A block for a static movement controller from X4's allocator (or a test's); null: no memory.
pub fn smov_alloc() -> Address {
    smov_alloc_c()
}

/// X4's setter `set` called on `o` with the made controller `made` (C's call in join_admit_smov).
pub fn smov_set(set: usize, o: Address, made: Address) {
    smov_set_c(set, o, made);
}

/// The SMOV refusal's reason for the JOIN status row (join_smov_why).
pub fn smov_why(why: &'static CStr) {
    smov_why_c(why.as_ptr());
}

/// The refusal "not_set:d0=..:run=.." with the part's flag and the running byte (join_smov_why_text).
pub fn smov_not_set(flag: u8, running: u8) {
    smov_not_set_c(flag, running);
}

/// OMGS mask `k` of C's table (join_omgs_mask[k]): object offset and length.
pub fn omgs_mask(k: c_uint) -> (usize, usize) {
    (usize::from(omgs_mask_at_c(k)), usize::from(omgs_mask_len_c(k)))
}

/// OMGS mask `k` of C's table set to `at`, `len`.
pub fn omgs_set_mask(k: c_uint, at: u16, len: u16) {
    omgs_set_mask_c(k, at, len);
}

/// The object offset of OMGS vector `v` (join_omgs_vec[v]).
pub fn omgs_vector(v: c_uint) -> usize {
    usize::from(omgs_vec_c(v))
}

/// The object offset of OMGS vector `v` set to `at`.
pub fn omgs_set_vector(v: c_uint, at: u16) {
    omgs_set_vec_c(v, at);
}

/// The tests' zone reference table header (C's join_zref_head_test), NULL when they set none.
pub fn zref_head_test() -> Address {
    zref_head_test_c()
}

/// X4's lock of the zone reference table entered (true) or left (C's join_zref_lock: the tests replace it).
pub fn zref_lock(enter: bool) {
    selected(&lock_zone)(flag(enter));
}

/// X4's own entry add for `zone` (C's join_zref_add: the tests replace it).
pub fn zref_add(zone: Address) {
    selected(&add_zone)(zone);
}

/// The boot event hold's `place`-th kept warp event of `source` and their count into `n` (C's
/// join_bootev_warp, session/join).
pub fn bootev_warp(source: Address, place: u32, n: Option<&mut u32>) -> Address {
    bootev_warp_c(source, place, n.map_or(core::ptr::null_mut(), |n| n as *mut u32))
}

/// A C-allocated array of u64 (C's malloc'd scratch array, here zeroed), freed when dropped.
pub struct U64s {
    /// The array.
    at: *mut u64,
    /// Its length.
    n: usize,
}

impl U64s {
    /// An array of `n` (n > 0); None when C cannot allocate it.
    pub fn new(n: u32) -> Option<Self> {
        let at = u64s_alloc_c(n);
        (!at.is_null()).then_some(Self { at, n: n as usize })
    }

    /// The array's entries.
    pub fn entries(&mut self) -> &mut [u64] {
        slice_mut(self.at, self.n)
    }
}

impl Drop for U64s {
    fn drop(&mut self) {
        u64s_free_c(self.at);
    }
}

/// C's visitor of the RESV and ZREF walks (`int (*)(unsigned char *node, void *ctx)`).
type NodeVisit = Option<extern "C" fn(*mut u8, *mut void) -> c_int>;

/// C's walk visitor `visit(node, ctx)` (join_resv_walk, join_zref_walk): a NULL one goes on, as C's
/// `visit && !visit(node, ctx)`.
fn node_visit(visit: NodeVisit, ctx: *mut void, node: Address) -> bool {
    visit.is_none_or(|f| f(node.as_c(), ctx) != 0)
}

/// C's join_ikv_visit: a joint visitor of the IKV walk (C's callers pass their own).
type IkvVisit = Option<extern "C" fn(*mut void, u16, u16, *mut u8)>;

/// C's join_anis_visit: a sequence visitor of the ANIS walk.
type AnisVisit = Option<extern "C" fn(*mut void, u32, *mut u8)>;

/// C's `visit(ctx, group, joint, at)` of the IKV walk (C calls a NULL one as a fault: so does this).
fn ikv_visit(visit: IkvVisit, ctx: *mut void, g: u16, j: u16, at: Address) {
    visit.expect("join world: a NULL IKV visit")(ctx, g, j, at.as_c());
}

/// C's `visit(ctx, part, seq)` of the ANIS walk (C calls a NULL one as a fault: so does this).
fn anis_visit(visit: AnisVisit, ctx: *mut void, part: u32, seq: Address) {
    visit.expect("join world: a NULL ANIS visit")(ctx, part, seq.as_c());
}

/// The weapon classes SHOOT carries, by primary vtable RVA (C's join_shoot_weapon_vt).
pub fn shoot_weapon_vt() -> [u32; 5] {
    use x4::data::{bomb_launcher, missile_launcher, missile_turret, turret, weapon};
    [
        weapon::global::VTABLE.rva,
        turret::global::VTABLE.rva,
        missile_turret::global::VTABLE.rva,
        missile_launcher::global::VTABLE.rva,
        bomb_launcher::global::VTABLE.rva,
    ]
}

/// The two turret classes among them, the ones with a time for the next weapon-mode update.
pub fn turret_vt() -> [u32; 2] {
    use x4::data::{missile_turret, turret};
    [turret::global::VTABLE.rva, missile_turret::global::VTABLE.rva]
}

/// The shoot controller's state words SHOOT carries (C's join_shoot_ctl_off).
pub fn shoot_ctl_off() -> [u32; 5] {
    x4::data::shoot_controller::proposed::STATE_WORDS
}

/// C's late controller list's length (join_shoot_nlate).
pub fn shoot_late_count() -> u32 {
    shoot_late_count_c()
}

/// Entry i of C's late controller list: (runtime ID, controller class).
pub fn shoot_late(i: u32) -> (u64, u32) {
    (shoot_late_runtime_c(i), shoot_late_vt_c(i))
}

/// ++join_rx.shoot_late[at] (at < 2).
pub fn shoot_late_add(at: u32) {
    shoot_late_add_c(at);
}

/// VIEWK's candidates as C's capture keeps them: a JOIN_PUSH array in C's heap, freed when dropped.
pub struct ViewkCands {
    /// The array (NULL while empty).
    at: *mut ViewkCand,
    /// Its candidates.
    n: u32,
    /// Its room (JOIN_PUSH's capacity).
    cap: u32,
}

impl Default for ViewkCands {
    /// An empty list.
    fn default() -> Self {
        ViewkCands { at: core::ptr::null_mut(), n: 0, cap: 0 }
    }
}

impl ViewkCands {
    /// The candidates.
    pub fn count(&self) -> u32 {
        self.n
    }

    /// JOIN_PUSH of `c`: false when the list cannot grow.
    pub fn push(&mut self, c: &ViewkCand) -> bool {
        is(viewk_cand_push_c(&mut self.at, &mut self.n, &mut self.cap, c))
    }

    /// The list sorted by C's qsort with join_viewk_cand_cmp (C's order of equal keys).
    pub fn sort(&mut self) {
        viewk_cand_sort_c(self.at, self.n);
    }

    /// The candidates in order.
    pub fn records(&self) -> &[ViewkCand] {
        table(self.at, self.n)
    }
}

impl Drop for ViewkCands {
    fn drop(&mut self) {
        viewk_cand_free_c(self.at);
    }
}

/// C's GRAVP object list (join_gravp_objects, join_gravp_nobjects), to sort in place.
pub fn gravp_objects() -> &'static mut [usize] {
    let objects = gravp_objects_c();
    if objects.is_null() { &mut [] } else { slice_mut(objects, gravp_object_count_c() as usize) }
}

/// C's GRAVP object list freed and emptied.
pub fn gravp_objects_drop() {
    gravp_objects_drop_c();
}

/// C's join_gravp_cap = 0: a fresh GRAVP table.
pub fn gravp_capacity_reset() {
    gravp_capacity_reset_c();
}

/// JOIN_PUSH of `object` on C's GRAVP object list: false when it cannot grow.
pub fn gravp_note_push(object: Address) -> bool {
    is(gravp_note_push_c(object.value()))
}

/// C's join_grav_vector out-values: 1 with *begin and *n, else 0 (left alone).
fn vector_out(vector: Option<(usize, u64)>, begin: &mut usize, n: &mut u64) -> c_int {
    let Some((at, count)) = vector else {
        return 0;
    };
    *begin = at;
    *n = count;
    1
}

/// C's join_pend_capn = 0: a fresh PEND capture.
pub fn pend_capacity_reset() {
    pend_capn_reset_c();
}

/// C's join_pend_on (native_gate_join_pend).
pub fn pend_on() -> bool {
    is(pend_on_c())
}

/// C's PEND admission counts set.
pub fn pend_counts(written: u64, equal: u64, unposed: u64, missing: u64) {
    pend_counts_c(written, equal, unposed, missing);
}

/// C's join_read_selector(): the pathing state read buffer's index (tests replace the function).
pub fn read_selector() -> u32 {
    read_selector_c()
}

/// C's join_agtt_at[k]: AGTT field k's offset in the Agent, 0 none.
pub fn agtt_at(k: u32) -> u32 {
    use x4::data::agent::proposed::{LOAD_TIME, TRAVEL_DECISION_TIME, TRAVEL_POST_TIME};
    [LOAD_TIME, TRAVEL_DECISION_TIME, TRAVEL_POST_TIME][k as usize] as u32
}

/// C's JOIN_AGTT_FLY_AT: where the Agent has the kind of flight behaviour it falls back to.
pub const AGTT_FLY_AT: usize = x4::data::agent::proposed::FLIES_BY_DEFAULT;

/// C's join_agtt_flag_at[k]: an AGTT flag byte's offset in the Agent.
pub fn agtt_flag_at(k: usize) -> usize {
    x4::data::agent::proposed::WAY_FLAG_BYTES[k] as usize
}

/// C's join_t1.armed.
pub fn t1_armed() -> bool {
    is(t1_armed_c())
}

/// C's join_t1.tick: the step T the probe was armed at.
pub fn t1_tick() -> u64 {
    t1_tick_c()
}

/// C's join_t1.n: the listed linear models.
pub fn t1_count() -> u32 {
    t1_count_c()
}

/// C's join_t1.items[i].runtime.
pub fn t1_runtime(i: u32) -> u64 {
    t1_runtime_c(i)
}

/// C's join_t1.items[i].target: its `n` target bytes at T.
pub fn t1_target(i: u32, n: usize) -> &'static [u8] {
    slice(t1_target_c(i), n)
}

/// The probe's counts added to C's join_t1.
pub fn t1_add_counts(n: &agent_state::T1Counts) {
    t1_add_counts_c(n.probed, n.stepped, n.newleg, n.pending, n.retarget, n.missing);
}

/// C's list of linear models freed and the probe disarmed.
pub fn t1_drop() {
    t1_drop_c();
}

/// C's join_t1x.n: the listed steering / spline Agents.
pub fn t1x_count() -> u32 {
    t1x_count_c()
}

/// C's join_t1x.runtime[i].
pub fn t1x_runtime(i: u32) -> u64 {
    t1x_runtime_c(i)
}

/// C's join_t1x.portable[i].
pub fn t1x_portable(i: u32) -> u64 {
    t1x_portable_c(i)
}

/// C's next T+1 row (join_t1x.rows[join_t1x.nrows++]).
pub fn t1x_next_row() -> *mut c_char {
    t1x_next_row_c()
}

/// C's join_steer_points: the STEER saver's scratch for one model's points (JOIN_ROUTE_POINTS records).
pub fn steer_points() -> &'static mut [RouteRecord] {
    slice_mut(steer_points_c(), ROUTE_POINTS as usize)
}

/// The joiner's write of `want` at `at` (C's join_poke): 1 when a byte differed (then all of `want` is written).
pub fn poke(at: Address, want: &[u8]) -> c_int {
    poke_bytes(at.value(), want.as_ptr(), want.len())
}

/// C's join_poke(at, want, n): memcmp of the `n` bytes at `at` with `want`, memcpy where they differ; 1 written.
/// A NULL pointer with bytes to compare ends the process (C's memcmp faults there).
fn poke_bytes(at: usize, want: *const u8, n: usize) -> c_int {
    assert!(n == 0 || (at != 0 && !want.is_null()), "join_poke: NULL with {n} bytes");
    let here = slice_mut(at as *mut u8, n);
    let want = slice(want, n);
    if here == want {
        return 0;
    }
    here.copy_from_slice(want);
    1
}

/// The runtime ID these tables give a portable ID (C's join_runtime_of), 0 when none.
pub fn runtime_of(mine: Tables, portable: u64) -> u64 {
    runtime_of_c(mine.0.cast_const(), portable)
}

/// C's `(uintptr_t)X4P(rva)` for a 64-bit RVA a record carries (no 32-bit cut, as C's).
pub fn image_at(rva: u64) -> usize {
    image_at_c(rva)
}

/// "steer,id=..,check=<check>".
pub fn note_steer(portable: u64, check: &CStr) -> bool {
    is(note_steer_c(portable, check.as_ptr()))
}

/// "steer,id=..,check=<check>,slot=..".
pub fn note_steer_slot(portable: u64, check: &CStr, slot: u32) -> bool {
    is(note_steer_slot_c(portable, check.as_ptr(), slot))
}

/// "steer,id=..,check=point,index=..".
pub fn note_steer_point(portable: u64, index: u64) -> bool {
    is(note_steer_point_c(portable, index))
}

/// C's join_route_ids_at[i]: an Agent's ROUTE reference ID offset (admit/route.h writes them back).
pub fn route_id_at(i: usize) -> usize {
    x4::data::agent::proposed::ROUTE_ID_WORDS[i] as usize
}

/// C's join_route_bytes_at[i]: an Agent's carried ROUTE byte offset.
pub fn route_byte_at(i: usize) -> usize {
    x4::data::agent::proposed::ROUTE_STATE_BYTES[i] as usize
}

/// C's join_route_points: the ROUTE saver's scratch for one Agent's points (2 * JOIN_ROUTE_POINTS records).
pub fn route_points() -> &'static mut [RouteRecord] {
    slice_mut(route_points_c(), 2 * ROUTE_POINTS as usize)
}

/// "route,id=..,check=<check>".
pub fn note_route(portable: u64, check: &CStr) -> bool {
    is(note_route_c(portable, check.as_ptr()))
}

/// "route,id=..,check=entry,list=..,index=..".
pub fn note_route_entry(portable: u64, list: u32, index: u64) -> bool {
    is(note_route_entry_c(portable, list, index))
}

/// "param,id=..,check=selectors".
pub fn note_param_selectors(portable: u64) -> bool {
    is(note_param_selectors_c(portable))
}

/// "param,id=..,role=<join_param_roles[role]>".
pub fn note_param_role(portable: u64, role: u32) -> bool {
    is(note_param_role_c(portable, PARAM_ROLE_NAMES[role as usize].as_ptr()))
}

/// A C buffer of `n` bytes C may pass as NULL.
fn bytes_or_null<'a>(at: *const u8, n: usize) -> Option<&'a [u8]> {
    (!at.is_null()).then(|| slice(at, n))
}

/// The armed gate modules' first-call tables KEYS carries (attention's and nav_cadence's, read in place).
pub struct FirstCallTables {
    /// attention's all-objects table is armed.
    pub attention_armed: bool,
    /// attention_all_table.
    pub attention: &'static [u64],
    /// nav_cadence's probe table is armed.
    pub probe_armed: bool,
    /// nav_probe_table.
    pub probe: &'static [u64],
    /// nav_cadence's parameter table is armed.
    pub params_armed: bool,
    /// nav_params_table.
    pub params: &'static [u64],
}

/// The first-call tables as C holds them.
pub fn first_call_tables() -> FirstCallTables {
    FirstCallTables {
        attention_armed: is(attention_all_armed_c()),
        attention: slice(attention_all_table_c(), ATTENTION_ALL),
        probe_armed: is(nav_probe_armed_c()),
        probe: slice(nav_probe_table_c(), NAV_TABLE),
        params_armed: is(nav_params_armed_c()),
        params: slice(nav_params_table_c(), NAV_TABLE),
    }
}

/// attention has started actor slot `a` (C's attention_initialized[a]).
pub fn attention_initialized(a: u32) -> bool {
    attention_initialized_c(a) != 0
}

/// navigation has started actor slot `a` (C's nav_initialized[a]).
pub fn nav_initialized(a: u32) -> bool {
    nav_initialized_c(a) != 0
}

/// Actor slot `a`'s runtime ID (C's actor_ids[a]).
pub fn actor_id(a: u32) -> u64 {
    actor_id_c(a)
}

/// world_nav_take over the join's reader: Err with world_nav's why when it refuses.
pub fn nav_take(
    object: Address,
    controller: Address,
    runtime: u64,
    n: &mut NavSnapshot,
) -> Result<(), *const c_char> {
    let mut why = c"nav".as_ptr();
    if is(nav_take_c(object, controller, runtime, n, &mut why)) { Ok(()) } else { Err(why) }
}

/// world_nav_resolve with join_nav_key: the snapshot's references as portable keys.
pub fn nav_resolve(n: &mut NavSnapshot) {
    nav_resolve_c(n);
}

/// C's join_flight_ranges: the linear flight model's carried ranges {offset, bytes} (admit/flight.h writes them).
pub fn flight_ranges() -> impl Iterator<Item = (usize, usize)> {
    x4::data::linear_flight_control_model::proposed::STEP_STATE
        .iter()
        .map(|&(at, len)| (at as usize, len as usize))
}

/// C's join_agent_value_at[i]: an AGENT input word's offset in the Agent.
pub fn agent_value_at(i: usize) -> usize {
    x4::data::agent::proposed::FLIGHT_INPUTS[i] as usize
}

/// C's join_agent_made_at[i]: a limit of its making's offset in the Agent.
pub fn agent_made_at(i: usize) -> usize {
    x4::data::agent::proposed::FLIGHT_MADE_LIMITS[i] as usize
}

/// C's join_agent_flag_at[i]: an AGENT flag byte's offset in the Agent.
pub fn agent_flag_at(i: usize) -> usize {
    x4::data::agent::proposed::FLIGHT_FLAG_BYTES[i] as usize
}

/// The refusal note `text` as it is (join_note("%s")): false.
pub fn note_text(text: &CStr) -> bool {
    is(note_text_c(text.as_ptr()))
}

/// Refusal notes of NAV, KEYS, PATH and REGION, each C's own format (join_note): false.
pub fn note_nav_why(portable: u64, why: *const c_char) -> bool {
    is(note_nav_why_c(portable, why))
}

/// "nav,id=..,why=cursor,cursor=..".
pub fn note_nav_cursor(portable: u64, cursor: u32) -> bool {
    is(note_nav_cursor_c(portable, cursor))
}

/// "nav,id=..,why=probe".
pub fn note_nav_probe(portable: u64) -> bool {
    is(note_nav_probe_c(portable))
}

/// "keys,actor=..,why=nav|attention".
pub fn note_keys_actor(actor: u32, nav: bool) -> bool {
    is(note_keys_actor_c(actor, flag(nav)))
}

/// "keys_duplicate,table=..,key=..".
pub fn note_keys_duplicate(table: u32, key: u64) -> bool {
    is(note_keys_duplicate_c(table, key))
}

/// "path,check=<what>,sentinel=..,count=..".
pub fn note_ring(what: *const c_char, sentinel: usize, count: u64) {
    note_ring_c(what, sentinel, count);
}

/// "path,check=<what>_head".
pub fn note_ring_head(what: *const c_char) {
    note_ring_head_c(what);
}

/// "path,check=<what>_link,index=..,node=..".
pub fn note_ring_link(what: *const c_char, index: u64, node: usize) {
    note_ring_link_c(what, index, node);
}

/// "path,check=<what>_close,count=..,end=..".
pub fn note_ring_close(what: *const c_char, count: u64, end: usize) {
    note_ring_close_c(what, count, end);
}

/// "path,check=vector,vector=..,next=..".
pub fn note_path_vector(v: u32, next: u64) -> bool {
    is(note_path_vector_c(v, next))
}

/// "path,check=batch,vector=..,batch=..".
pub fn note_path_batch(v: u32, b: u32) -> bool {
    is(note_path_batch_c(v, b))
}

/// ",vector=..,batch=.." after the note (join_note_more).
pub fn note_more_vector_batch(v: u32, b: u32) {
    note_more_vector_batch_c(v, b);
}

/// "path,check=cursor,vector=..,batch=..,cursor=..".
pub fn note_path_cursor(v: u32, b: u32, cursor: usize) -> bool {
    is(note_path_cursor_c(v, b, cursor))
}

/// "region,id=..,check=fields".
pub fn note_region_fields(portable: u64) -> bool {
    is(note_region_fields_c(portable))
}

/// "region,id=..,field=..,check=times".
pub fn note_region_times(portable: u64, field: u32) -> bool {
    is(note_region_times_c(portable, field))
}

// capture/ (cx-join2)
/// Whether the need-map reader recognises a container.
pub fn is_container(o: Address) -> bool {
    economy_apply::container(o, &mut 0)
}

/// Test the handle through the account callback that tests can replace.
pub fn acct_known(handle: u64) -> bool {
    is(acct_known_c(handle))
}

/// Release a door allocation through the current C callback.
pub fn door_free(p: Address, bytes: usize) {
    door_free_c(p, bytes);
}

/// Replace the whole bucket in one copy, as in join_admit_kids.
pub fn children_copy(at: Address, children: &[Address]) {
    children_copy_c(at, children.as_ptr().cast(), core::mem::size_of_val(children));
}

/// Pass X4 a temporary component header with the key in the runtime ID word.
fn remove_native(container: Address, key: u64) {
    let mut header = [0u64, key];
    let remove: extern "C" fn(Address, *mut void) =
        x4::data::container::proposed::function::DOCK_DOOR_MAP_REMOVE.as_c_fn();
    remove(container, header.as_mut_ptr().cast());
}

/// Remove one key using the callback that C tests replace.
pub fn remove_key(o: Address, key: u64) {
    dkey_remove_c(o, key);
}

/// Keep successful output words even if the walk later fails. An empty tree does not touch the buffer.
fn door_keys_out(o: Address, keys: *mut u64, cap: c_uint) -> c_int {
    containers_restore::door_keys(o, cap as usize, |i, key| {
        assert!(!keys.is_null());
        put(keys.wrapping_add(i), key);
    })
    .map_or(-1, |n| n as c_int)
}

/// The portable key of a ware by its name.
pub fn need_ware(ware: Address) -> u64 {
    economy_apply::ware_key(ware)
}

/// A region's validated vector of field pointers.
pub fn fobj_fields(region: Address) -> Option<[usize; 2]> {
    economy_apply::fields(region)
}

/// Resolve a region or sector, falling back to the session's ID table.
pub fn fobj_region(s: Tables, mine: Tables, portable: u64) -> Address {
    economy_apply::region(s, mine, portable)
}

/// Use the replacement registry if installed, or X4's own lookup in resource-area mode.
pub fn area_lookup(runtime: u64) -> Option<Address> {
    let map = world_map_c();
    if let Some(find) = world_find_c() {
        if map.is_null() || runtime == 0 {
            return None;
        }
        return Some(at(find(map, runtime, 0).cast()));
    }
    let map = reader().read::<Address>(x4::image::address(x4::data::universe_id::global::MAP.rva))?;
    if map.is_null() || runtime == 0 {
        return None;
    }
    x4::registry::find_in(map, runtime, 0).map(Address::of)
}

/// The original table's order of station bounds, including the obstacle box last.
pub fn bounds_offset(k: usize) -> usize {
    x4::data::station::proposed::BOUNDS_STRUCTS[k] as usize
}

/// Writable representation of the bounds buffer, retaining partial reads on failure.
fn bounds_out<'a>(word: *mut u32) -> &'a mut [u8] {
    assert!(!word.is_null());
    slice_mut(word.cast(), BNDS_WORDS * 4)
}

/// The bytes of the station's words in package order.
pub fn bounds_bytes(words: &[u32; BNDS_WORDS]) -> &[u8] {
    slice(words.as_ptr().cast(), BNDS_WORDS * 4)
}

/// Read a station directly into the words of its record.
pub fn read_station(o: Address, words: &mut [u32; BNDS_WORDS]) -> bool {
    containers_restore::read_bounds(o, bounds_out(words.as_mut_ptr()))
}

/// Allocate a field list node through the replaceable allocator.
pub fn fobj_alloc(n: usize) -> Address {
    at(fobj_alloc_c(n).cast())
}

/// An object from the C scratch buffer of the last field walk.
pub fn field_object(k: u32) -> Address {
    fobj_obj_c(k)
}

/// Record an object in the field walk's C scratch buffer.
pub fn set_field_object(k: u32, o: Address) {
    set_fobj_obj_c(k, o);
}

/// The joiner's object wanted at this place.
pub fn wanted_object(k: u32) -> Address {
    fobj_want_c(k)
}

/// Remember a resolved object for the field admission.
pub fn set_wanted_object(k: u32, o: Address) {
    set_fobj_want_c(k, o);
}

/// Starting address of this build's image for the vtable range check.
pub fn image_start() -> usize {
    x4::image::base() as usize
}

/// Fill the container's maps through the callback that C tests replace.
pub fn fill_needs(o: Address) {
    need_fill_c(o);
}

/// Copy one entry of the C-owned shield queue before looking up the child.
pub fn pending_group(i: u32) -> ShgrWait {
    get(shgr_wait_c(i))
}

/// What stands for the name X4 gave this number here on every PC (C's slotw_number_key).
pub fn shgr_key(number: u32) -> Option<u32> {
    let mut key = 0;
    is(shgr_key_c(number, &mut key)).then_some(key)
}

/// A shield group's name has another number here than on the session's PC.
pub fn shgr_unlike() {
    shgr_unlike_c();
}

/// A shield group without a readable name: it is in no package.
pub fn shgr_unread() {
    shgr_unread_c();
}

/// Append or compact a shield group in the same C queue.
pub fn set_pending_group(i: u32, record: ShgrWait) {
    put(shgr_wait_c(i), record);
}

/// Offset of one of C's six ship words.
pub fn ship_offset(k: usize) -> usize {
    x4::data::ship::proposed::LOAD_DEFAULT_WORDS[k] as usize
}

/// Vtable of one of C's five ship classes.
pub fn ship_vtable(i: u32) -> u32 {
    use x4::data::{ship_extra_large, ship_extra_small, ship_large, ship_medium, ship_small};
    [
        ship_extra_small::global::VTABLE.rva,
        ship_small::global::VTABLE.rva,
        ship_medium::global::VTABLE.rva,
        ship_large::global::VTABLE.rva,
        ship_extra_large::global::VTABLE.rva,
    ][i as usize]
}

/// First references retained by boot events that the session did not have due.
pub fn kept_refs(o: Address, now: f64) -> u32 {
    kept_refs_c(o, now)
}

/// Use the capture's own counters and output buffer throughout the event walk.
pub fn capture_census(now: f64) {
    let out = Census {
        sources: &mut slice_mut(cap_sources_c(), 1)[0],
        events: &mut slice_mut(cap_events_c(), 1)[0],
        due: &mut slice_mut(cap_due_c(), 1)[0],
        fault: &mut slice_mut(cap_fault_c(), 1)[0],
    };
    events_capture::evq_census(now, out, &mut Row::begin_c(cap_top_c(), cap_top_len_c()));
}

/// Clear the two capacities, status counts and temporary object vector before testing the worker.
pub fn reset_radar() {
    reset_grav_caps_c();
    reset_grav_status_c();
    gravp_objects_drop();
}

/// Count every discarded unit in a group with the same owner.
pub fn dropped_units(n: u32) {
    dropped_units_c(n);
}

/// Return the scheduler's length and the cursor expected on the next frame.
pub fn next_cursor() -> Option<(u32, u64)> {
    if !is(sched_armed_c()) || !is(sched_admitted_c()) || sched_count_c() == 0 {
        return None;
    }
    let index = sched_count_c() as u32;
    let value = if is(sched_pending_c()) { sched_advance_c() } else { sched_cursor_c() };
    Some((index, value))
}

/// The keys of the sectors the radar goes round, in the order of the last pass; none before the first one.
pub fn round_keys() -> impl Iterator<Item = u64> {
    (0..round_count_c()).map(|i| round_key_c(i))
}

/// Read the two shared buffers used by the spline capture and admission.
pub fn spline_buffers(model: bool) -> (&'static mut [u8], &'static mut [u8]) {
    let (segments, pairs) =
        if model { (splm_segments_c(), splm_pairs_c()) } else { (flight_segments_c(), flight_pairs_c()) };
    let segments = slice_mut(segments, FLIGHT_SEGMENTS as usize * FLIGHT_SEGMENT);
    (segments, slice_mut(pairs, FLIGHT_PAIRS as usize * 8))
}

/// Ranges of the model image reserved for local pointers, padding and the avoidance cache.
pub fn spline_skips() -> impl Iterator<Item = (usize, usize)> {
    x4::data::spline_flight_control_model::proposed::UNSET_RANGES
        .iter()
        .map(|&(at, len)| (at as usize, len as usize))
}

/// The five fields of a controller that slows down, packed in C table order.
pub fn drift_fields() -> impl Iterator<Item = (usize, usize)> {
    x4::data::linear_deceleration_controller::proposed::MOTION
        .iter()
        .map(|&(at, len)| (at as usize, len as usize))
}

/// Read the build parent bit from the world's own class table.
pub fn build_parent(vtable: usize) -> bool {
    let mut words = [0; 8];
    is(class_words_c(vtable, words.as_mut_ptr())) && is(class_has_c(words.as_ptr(), x4_needs::BUPD_CLASS))
}

/// Report which flight model check failed to the shared join fault record.
pub fn note_flight(portable: u64, check: &CStr) -> bool {
    is(note_flight_c(portable, check.as_ptr()))
}

/// Report an unreadable Agent after the model was identified.
pub fn note_agent(portable: u64) -> bool {
    is(note_agent_c(portable))
}

/// The diagnostic list may run out of space without failing the capture.
pub fn list_flight(runtime: u64, target: &[u8; FLIGHT_STATE]) {
    agent_state::t1_add(runtime, target);
}

/// OMGS uses the capacity that the C walk resets for every table.
pub fn capture_omega(t: Tables, agent: Address, portable: u64) -> bool {
    omega_switched::capture_omgs(t, agent, portable, &mut slice_mut(omgs_cap_c(), 1)[0])
}

/// A deque refuses a bad block after publishing any earlier blocks, leaving the count at zero.
fn deque_out(place: *const u8, out: *mut usize, cap: u32, count: &mut u32) -> c_int {
    *count = 0;
    let Some(n) = flight_models::deque(at(place), cap, |i, p| {
        assert!(!out.is_null(), "SPLM deque output");
        put(out.wrapping_add(i), p);
    }) else {
        return 0;
    };
    *count = n;
    1
}

// part 39
use super::capture::{pool, walk};
use super::keep_stamps;
use x4::CText;

// NAV and PBNK share the WORLD_NAV_SAVED check against C.
const _: () = assert!(hn::NAV_SAVED == flight_models::NAV_SAVED);

/// Record a walk refusal with the same lowercase hexadecimal portable ID as the saver.
pub fn note_object(what: &CStr, portable: u64) -> bool {
    is(note_object_c(what.as_ptr(), portable))
}

/// The temporary pilot banks use C's zeroed allocation. Missing scratch skips the record.
pub fn with_pilot_banks(fill: impl FnOnce(&mut PbnkRecord) -> bool) -> bool {
    let p = scratch_calloc_c(1, size_of::<PbnkRecord>());
    let ok = optional(p.cast::<PbnkRecord>()).is_none_or(fill);
    scratch_free_c(p);
    ok
}

/// Only the bullet task owns this capacity during a batch.
fn batch_bullets(t: Tables) {
    let cap = optional(bullet_capacity_c()).expect("bullet capacity");
    *cap = 0;
    solver_capture::capture_bullets(t, cap);
}

/// The table caches the address of each shared slot, never the function installed there.
#[inline]
fn selected<F: Copy>(slot: &CVar<Option<F>>) -> F {
    refer(slot.as_ptr()).copied().flatten().expect("join callback")
}

/// Make a pending tick listener through the installed constructor.
pub fn anit_make_c(class: u32, target: Address, flags: u32) -> Address {
    selected(&make_tick_listener)(class, target, flags)
}

/// Read the pending listener's state key.
pub fn anit_key_c(listener: Address) -> u64 {
    selected(&tick_listener_key)(listener)
}

/// Drop a tick listener that could not be registered.
pub fn anit_delete_c(listener: Address) {
    selected(&delete_tick_listener)(listener);
}

/// Populate the restored tick event's name.
pub fn anit_name_c(sequence: Address, event: Address) {
    selected(&name_tick)(sequence, event);
}

/// The ancestor predicate may also answer unavailable.
pub fn ks_isa_c(object: Address, class: u32) -> c_int {
    selected(&is_class)(object, class)
}

/// Read the current or required attention flag.
pub fn attn_flag_c(object: Address, level: u32, need: c_int) -> u8 {
    selected(&attention_flag)(object, level, need)
}

/// Ask the component to compute its attention.
pub fn attn_compute_c(object: Address) -> u32 {
    selected(&compute_attention)(object)
}

/// Apply the requested attention level.
pub fn set_attention_c(object: Address, level: u32) {
    selected(&set_attention)(object, level);
}

/// Find a unit through the worker's lookup callback.
pub fn radar_lookup_c(worker: Address, id: u64) -> Address {
    at(selected(&find_unit)(worker.as_c().cast(), id).cast())
}

/// Allocate a passive radar unit through the worker.
pub fn radar_passive_c(worker: Address, object: Address) -> Address {
    at(selected(&passive_unit)(worker.as_c().cast(), object.as_c().cast()).cast())
}

/// Verify a component before passing it to the specification callback.
pub fn spec_engine_c(object: Address) -> c_int {
    flag(native::engine_component(object))
}

/// Keep the original record pointer when the harness intercepts the add.
pub fn spec_add_c(object: Address, record: &SpecRecord) {
    selected(&add_spec)(object, record);
}

/// The native add needs the specification values only, copied before entering X4.
fn add_specification(object: Address, record: *const SpecRecord) {
    let r = refer(record).expect("cache specification");
    native::add_spec(object, r.kind, r.flags, r.klass);
}

x4::c_api! {
    module "session/join/join_world" prefix x4jwd;
    hubs {
        join_anit_on: c_int = state::JOIN_ANIT_ON;
        join_anit_dropped: u64 = state::JOIN_ANIT_DROPPED;
        join_anit_equal: u64 = state::JOIN_ANIT_EQUAL;
        join_anit_made: u64 = state::JOIN_ANIT_MADE;
        join_anit_other: u64 = state::JOIN_ANIT_OTHER;
        join_anit_removed: u64 = state::JOIN_ANIT_REMOVED;
        join_anit_sources: u64 = state::JOIN_ANIT_SOURCES;
        join_attn_high: u64 = state::JOIN_ATTN_HIGH;
        join_attn_high_n: c_uint = state::JOIN_ATTN_HIGH_N;
        join_attn_view_levels: u64 = state::JOIN_ATTN_VIEW_LEVELS;
        join_attn_view_parents: u64 = state::JOIN_ATTN_VIEW_PARENTS;
        join_attn_set_on: c_int = state::JOIN_ATTN_SET_ON;
        join_attn_post_on: Volatile<c_long> = state::JOIN_ATTN_POST_ON;
        join_attn_set_posted: Volatile<i64> = state::JOIN_ATTN_SET_POSTED;
        join_attn_set_calls: u64 = state::JOIN_ATTN_SET_CALLS;
        join_attn_set_dropped: u64 = state::JOIN_ATTN_SET_DROPPED;
        join_attn_set_due: [u64; 2] = state::JOIN_ATTN_SET_DUE;
        join_attn_set_kept: u64 = state::JOIN_ATTN_SET_KEPT;
        join_attn_set_loaded: u64 = state::JOIN_ATTN_SET_LOADED;
        join_attn_set_refused: u64 = state::JOIN_ATTN_SET_REFUSED;
        join_attn_states_apart: u64 = state::JOIN_ATTN_STATES_APART;
        join_attn_states_calls: u64 = state::JOIN_ATTN_STATES_CALLS;
        join_attn_states_computed: u64 = state::JOIN_ATTN_STATES_COMPUTED;
        join_attn_states_drift: u64 = state::JOIN_ATTN_STATES_DRIFT;
        join_attn_states_loaded: u64 = state::JOIN_ATTN_STATES_LOADED;
        join_attn_states_unsettled: u64 = state::JOIN_ATTN_STATES_UNSETTLED;
        join_attn_leave_on: c_int = state::JOIN_ATTN_LEAVE_ON;
        join_attn_leave_calls: u64 = state::JOIN_ATTN_LEAVE_CALLS;
        join_attn_leave_drift: u64 = state::JOIN_ATTN_LEAVE_DRIFT;
        join_attn_leave_loaded: u64 = state::JOIN_ATTN_LEAVE_LOADED;
        join_attn_arrive_on: c_int = state::JOIN_ATTN_ARRIVE_ON;
        join_attn_arrive_calls: u64 = state::JOIN_ATTN_ARRIVE_CALLS;
        join_attn_arrive_drift: u64 = state::JOIN_ATTN_ARRIVE_DRIFT;
        join_attn_arrive_loaded: u64 = state::JOIN_ATTN_ARRIVE_LOADED;
        join_grav_out: [u64; 65536] = state::JOIN_GRAV_OUT;
        join_hwcf_on: c_int = state::JOIN_HWCF_ON;
        join_hwcf_built: u64 = state::JOIN_HWCF_BUILT;
        join_hwcf_destroyed: u64 = state::JOIN_HWCF_DESTROYED;
        join_hwcf_equal: u64 = state::JOIN_HWCF_EQUAL;
        join_hwcf_highways: u64 = state::JOIN_HWCF_HIGHWAYS;
        join_hwcf_missing: u64 = state::JOIN_HWCF_MISSING;
        join_hwcf_rewritten: u64 = state::JOIN_HWCF_REWRITTEN;
        join_hwcf_unread: u32 = state::JOIN_HWCF_UNREAD;
        join_path_parked: [usize; 3] = state::JOIN_PATH_PARKED;
        join_solver_buffer: [u8; 102240] = state::JOIN_SOLVER_BUFFER;
        join_viewf_keep: *mut Address = state::JOIN_VIEWF_KEEP;
        join_viewf_keep_cap: u32 = state::JOIN_VIEWF_KEEP_CAP;
        join_viewf_nkeep: u32 = state::JOIN_VIEWF_NKEEP;
        join_viewf_hist_n: c_uint = state::JOIN_VIEWF_HIST_N;
        join_viewf_hist_other: u64 = state::JOIN_VIEWF_HIST_OTHER;
        join_viewk_want: [usize; 65536] = state::JOIN_VIEWK_WANT;
        join_noticed_written: u64 = state::JOIN_NOTICED_WRITTEN;
        join_noticed_missing: u64 = state::JOIN_NOTICED_MISSING;
        join_noticed_unkeyed: u64 = state::JOIN_NOTICED_UNKEYED;
        join_gun_target: u64 = state::JOIN_GUN_TARGET;
        join_gun_target_missing: u64 = state::JOIN_GUN_TARGET_MISSING;
        join_gun_aim: u64 = state::JOIN_GUN_AIM;
        join_gun_aim_missing: u64 = state::JOIN_GUN_AIM_MISSING;
        join_gun_unkeyed: u64 = state::JOIN_GUN_UNKEYED;
        join_barrel_written: u64 = state::JOIN_BARREL_WRITTEN;
        join_barrel_missing: u64 = state::JOIN_BARREL_MISSING;
        join_barrel_refused: u64 = state::JOIN_BARREL_REFUSED;
        join_bul_apart: u64 = state::JOIN_BUL_APART;
        join_bul_clock: u64 = state::JOIN_BUL_CLOCK;
        join_bul_clock_missing: u64 = state::JOIN_BUL_CLOCK_MISSING;
        join_bul_flight: u64 = state::JOIN_BUL_FLIGHT;
        join_bul_flight_missing: u64 = state::JOIN_BUL_FLIGHT_MISSING;
        join_bul_extra: u64 = state::JOIN_BUL_EXTRA;
        join_bul_missing: u64 = state::JOIN_BUL_MISSING;
        join_bul_own: u64 = state::JOIN_BUL_OWN;
        join_bul_paired: u64 = state::JOIN_BUL_PAIRED;
        join_bul_session: u64 = state::JOIN_BUL_SESSION;
        join_agtt_equal: u64 = state::JOIN_AGTT_EQUAL;
        join_agtt_missing: u64 = state::JOIN_AGTT_MISSING;
        join_agtt_written: u64 = state::JOIN_AGTT_WRITTEN;
        join_agtt_capn: u32 = state::JOIN_AGTT_CAPN;
        join_agcb_equal: u64 = state::JOIN_AGCB_EQUAL;
        join_agcb_missing: u64 = state::JOIN_AGCB_MISSING;
        join_agcb_written: u64 = state::JOIN_AGCB_WRITTEN;
        join_agcb_capn: u32 = state::JOIN_AGCB_CAPN;
        join_agcb_nav_on: c_int = state::JOIN_AGCB_NAV_ON;
        join_probe_roles_on: c_int = state::JOIN_PROBE_ROLES_ON;
        join_probe_trace: c_int = state::JOIN_PROBE_TRACE;
        join_pbnk_equal: u64 = state::JOIN_PBNK_EQUAL;
        join_pbnk_missing: u64 = state::JOIN_PBNK_MISSING;
        join_pbnk_unmapped: u64 = state::JOIN_PBNK_UNMAPPED;
        join_pbnk_written: u64 = state::JOIN_PBNK_WRITTEN;
        join_pbnk_capn: u32 = state::JOIN_PBNK_CAPN;
        join_pend_on: c_int = state::JOIN_PEND_ON;
        join_pend_equal: u64 = state::JOIN_PEND_EQUAL;
        join_pend_missing: u64 = state::JOIN_PEND_MISSING;
        join_pend_unposed: u64 = state::JOIN_PEND_UNPOSED;
        join_pend_written: u64 = state::JOIN_PEND_WRITTEN;
        join_pend_capn: u32 = state::JOIN_PEND_CAPN;
        join_ares_on: c_int = state::JOIN_ARES_ON;
        join_ares_equal: u64 = state::JOIN_ARES_EQUAL;
        join_ares_missing: u64 = state::JOIN_ARES_MISSING;
        join_ares_unmapped: u64 = state::JOIN_ARES_UNMAPPED;
        join_ares_written: u64 = state::JOIN_ARES_WRITTEN;
        join_ares_capn: u32 = state::JOIN_ARES_CAPN;
        join_ikv_equal: u64 = state::JOIN_IKV_EQUAL;
        join_ikv_missing: u64 = state::JOIN_IKV_MISSING;
        join_ikv_shape: u64 = state::JOIN_IKV_SHAPE;
        join_ikv_written: u64 = state::JOIN_IKV_WRITTEN;
        join_ikv_why: c_uint = state::JOIN_IKV_WHY;
        join_ikv_seen: usize = state::JOIN_IKV_SEEN;
        join_ikv_refused: [c_char; 320] = state::JOIN_IKV_REFUSED;
        join_anis_on: c_int = state::JOIN_ANIS_ON;
        join_anis_absent: u64 = state::JOIN_ANIS_ABSENT;
        join_anis_apart: u64 = state::JOIN_ANIS_APART;
        join_anis_equal: u64 = state::JOIN_ANIS_EQUAL;
        join_anis_kind: [u64; 5] = state::JOIN_ANIS_KIND;
        join_anis_missing: u64 = state::JOIN_ANIS_MISSING;
        join_anis_shape: u64 = state::JOIN_ANIS_SHAPE;
        join_anis_written: u64 = state::JOIN_ANIS_WRITTEN;
        join_anis_refused: [c_char; 448] = state::JOIN_ANIS_REFUSED;
        join_anis_state_on: c_int = state::JOIN_ANIS_STATE_ON;
        join_anil_conflict: u64 = state::JOIN_ANIL_CONFLICT;
        join_anil_equal: u64 = state::JOIN_ANIL_EQUAL;
        join_anil_made: u64 = state::JOIN_ANIL_MADE;
        join_anil_unknown: u64 = state::JOIN_ANIL_UNKNOWN;
        join_anis_drift: u64 = state::JOIN_ANIS_DRIFT;
        join_anis_ids: u64 = state::JOIN_ANIS_IDS;
        join_anis_requeued: u64 = state::JOIN_ANIS_REQUEUED;
        join_anis_restated: u64 = state::JOIN_ANIS_RESTATED;
        join_anis_unplaced: u64 = state::JOIN_ANIS_UNPLACED;
        join_anis_why: [u64; 5] = state::JOIN_ANIS_WHY;
        join_bupd_equal: u64 = state::JOIN_BUPD_EQUAL;
        join_bupd_missing: u64 = state::JOIN_BUPD_MISSING;
        join_bupd_shape: u64 = state::JOIN_BUPD_SHAPE;
        join_bupd_written: u64 = state::JOIN_BUPD_WRITTEN;
        join_ldc_equal: u64 = state::JOIN_LDC_EQUAL;
        join_ldc_missing: u64 = state::JOIN_LDC_MISSING;
        join_ldc_shape: u64 = state::JOIN_LDC_SHAPE;
        join_ldc_written: u64 = state::JOIN_LDC_WRITTEN;
        join_acct_on: c_int = state::JOIN_ACCT_ON;
        join_acct_equal: u64 = state::JOIN_ACCT_EQUAL;
        join_acct_missing: u64 = state::JOIN_ACCT_MISSING;
        join_acct_unknown: u64 = state::JOIN_ACCT_UNKNOWN;
        join_acct_written: u64 = state::JOIN_ACCT_WRITTEN;
        join_kids_on: c_int = state::JOIN_KIDS_ON;
        join_kids_apart: u64 = state::JOIN_KIDS_APART;
        join_kids_equal: u64 = state::JOIN_KIDS_EQUAL;
        join_kids_missing: u64 = state::JOIN_KIDS_MISSING;
        join_kids_written: u64 = state::JOIN_KIDS_WRITTEN;
        join_door_on: c_int = state::JOIN_DOOR_ON;
        join_door_equal: u64 = state::JOIN_DOOR_EQUAL;
        join_door_missing: u64 = state::JOIN_DOOR_MISSING;
        join_door_written: u64 = state::JOIN_DOOR_WRITTEN;
        join_dkey_equal: u64 = state::JOIN_DKEY_EQUAL;
        join_dkey_lacking: u64 = state::JOIN_DKEY_LACKING;
        join_dkey_missing: u64 = state::JOIN_DKEY_MISSING;
        join_dkey_removed: u64 = state::JOIN_DKEY_REMOVED;
        join_dron_on: c_int = state::JOIN_DRON_ON;
        join_dron_equal: u64 = state::JOIN_DRON_EQUAL;
        join_dron_missing: u64 = state::JOIN_DRON_MISSING;
        join_dron_written: u64 = state::JOIN_DRON_WRITTEN;
        join_refp_on: c_int = state::JOIN_REFP_ON;
        join_refp_apart: u64 = state::JOIN_REFP_APART;
        join_refp_equal: u64 = state::JOIN_REFP_EQUAL;
        join_refp_missing: u64 = state::JOIN_REFP_MISSING;
        join_refp_written: u64 = state::JOIN_REFP_WRITTEN;
        join_spwn_area_vt: usize = state::JOIN_SPWN_AREA_VT;
        join_spwn_vt: usize = state::JOIN_SPWN_VT;
        join_spwn_on: c_int = state::JOIN_SPWN_ON;
        join_spwn_apart: u64 = state::JOIN_SPWN_APART;
        join_spwn_equal: u64 = state::JOIN_SPWN_EQUAL;
        join_spwn_missing: u64 = state::JOIN_SPWN_MISSING;
        join_spwn_written: u64 = state::JOIN_SPWN_WRITTEN;
        join_bnds_on: c_int = state::JOIN_BNDS_ON;
        join_bnds_equal: u64 = state::JOIN_BNDS_EQUAL;
        join_bnds_missing: u64 = state::JOIN_BNDS_MISSING;
        join_bnds_written: u64 = state::JOIN_BNDS_WRITTEN;
        join_bclk_on: c_int = state::JOIN_BCLK_ON;
        join_bclk_own: u64 = state::JOIN_BCLK_OWN;
        join_bclk_written: u64 = state::JOIN_BCLK_WRITTEN;
        join_defr_on: c_int = state::JOIN_DEFR_ON;
        join_defr_alloc: u64 = state::JOIN_DEFR_ALLOC;
        join_defr_missing: u64 = state::JOIN_DEFR_MISSING;
        join_defr_posted: u64 = state::JOIN_DEFR_POSTED;
        join_defr_unmatched: u64 = state::JOIN_DEFR_UNMATCHED;
        join_defr_cap_class: u32 = state::JOIN_DEFR_CAP_CLASS;
        join_defr_cap_other: u32 = state::JOIN_DEFR_CAP_OTHER;
        join_defr_cap_unkeyed: u32 = state::JOIN_DEFR_CAP_UNKEYED;
        join_defr_list_test: Address = state::JOIN_DEFR_LIST_TEST;
        join_defr_registry_test: Address = state::JOIN_DEFR_REGISTRY_TEST;
        join_defr_vt_test: [usize; 3] = state::JOIN_DEFR_VT_TEST;
        join_fobj_on: c_int = state::JOIN_FOBJ_ON;
        join_fobj_conflict: u64 = state::JOIN_FOBJ_CONFLICT;
        join_fobj_equal: u64 = state::JOIN_FOBJ_EQUAL;
        join_fobj_groups: u64 = state::JOIN_FOBJ_GROUPS;
        join_fobj_inserted: u64 = state::JOIN_FOBJ_INSERTED;
        join_fobj_missing: u64 = state::JOIN_FOBJ_MISSING;
        join_fobj_written: u64 = state::JOIN_FOBJ_WRITTEN;
        join_fobj_region_vt: usize = state::JOIN_FOBJ_REGION_VT;
        join_fobj_objs: [Address; 4096] = state::JOIN_FOBJ_OBJS;
        join_fobj_want: [Address; 4096] = state::JOIN_FOBJ_WANT;
        join_pmod_on: c_int = state::JOIN_PMOD_ON;
        join_pmod_equal: u64 = state::JOIN_PMOD_EQUAL;
        join_pmod_missing: u64 = state::JOIN_PMOD_MISSING;
        join_pmod_written: u64 = state::JOIN_PMOD_WRITTEN;
        join_pmod_vt: usize = state::JOIN_PMOD_VT;
        join_need_on: c_int = state::JOIN_NEED_ON;
        join_need_apart: u64 = state::JOIN_NEED_APART;
        join_need_equal: u64 = state::JOIN_NEED_EQUAL;
        join_need_filled: u64 = state::JOIN_NEED_FILLED;
        join_need_missing: u64 = state::JOIN_NEED_MISSING;
        join_need_patched: u64 = state::JOIN_NEED_PATCHED;
        join_need_seen: u64 = state::JOIN_NEED_SEEN;
        join_need_vt: usize = state::JOIN_NEED_VT;
        join_splm_segs: [u8; 10240] = state::JOIN_SPLM_SEGS;
        join_splm_pairs: [u64; 128] = state::JOIN_SPLM_PAIRS;
        join_splm_ecap: u32 = state::JOIN_SPLM_ECAP;
        join_splm_mcap: u32 = state::JOIN_SPLM_MCAP;
        join_splm_scap: u32 = state::JOIN_SPLM_SCAP;
        join_conn_on: c_int = state::JOIN_CONN_ON;
        join_conn_conflict: u64 = state::JOIN_CONN_CONFLICT;
        join_conn_equal: u64 = state::JOIN_CONN_EQUAL;
        join_conn_left: u64 = state::JOIN_CONN_LEFT;
        join_conn_missing: u64 = state::JOIN_CONN_MISSING;
        join_conn_written: u64 = state::JOIN_CONN_WRITTEN;
        join_warp_on: c_int = state::JOIN_WARP_ON;
        join_warp_equal: u64 = state::JOIN_WARP_EQUAL;
        join_warp_extra: u64 = state::JOIN_WARP_EXTRA;
        join_warp_missing: u64 = state::JOIN_WARP_MISSING;
        join_warp_written: u64 = state::JOIN_WARP_WRITTEN;
        join_lstn_on: c_int = state::JOIN_LSTN_ON;
        join_lstn_dup: u64 = state::JOIN_LSTN_DUP;
        join_lstn_equal: u64 = state::JOIN_LSTN_EQUAL;
        join_lstn_groups: u64 = state::JOIN_LSTN_GROUPS;
        join_lstn_missing: u64 = state::JOIN_LSTN_MISSING;
        join_lstn_partial: u64 = state::JOIN_LSTN_PARTIAL;
        join_lstn_written: u64 = state::JOIN_LSTN_WRITTEN;
        join_lstn_cues: u64 = state::JOIN_LSTN_CUES;
        join_lstn_over: u64 = state::JOIN_LSTN_OVER;
        join_srcs_on: c_int = state::JOIN_SRCS_ON;
        join_srcs_added: u64 = state::JOIN_SRCS_ADDED;
        join_srcs_contexts: u64 = state::JOIN_SRCS_CONTEXTS;
        join_srcs_dup: u64 = state::JOIN_SRCS_DUP;
        join_srcs_equal: u64 = state::JOIN_SRCS_EQUAL;
        join_srcs_missing: u64 = state::JOIN_SRCS_MISSING;
        join_srcs_removed: u64 = state::JOIN_SRCS_REMOVED;
        join_srcs_unmapped: u64 = state::JOIN_SRCS_UNMAPPED;
        join_srcs_values: u64 = state::JOIN_SRCS_VALUES;
        join_srcs_valueless: u64 = state::JOIN_SRCS_VALUELESS;
        join_srcs_capn: u32 = state::JOIN_SRCS_CAPN;
        join_rcnt_on: c_int = state::JOIN_RCNT_ON;
        join_rcnt_equal: u64 = state::JOIN_RCNT_EQUAL;
        join_rcnt_kept: u64 = state::JOIN_RCNT_KEPT;
        join_rcnt_higher: u64 = state::JOIN_RCNT_HIGHER;
        join_rcnt_missing: u64 = state::JOIN_RCNT_MISSING;
        join_ecos_on: c_int = state::JOIN_ECOS_ON;
        join_ecos_equal: u64 = state::JOIN_ECOS_EQUAL;
        join_ecos_missing: u64 = state::JOIN_ECOS_MISSING;
        join_ecos_written: u64 = state::JOIN_ECOS_WRITTEN;
        join_trdn_on: c_int = state::JOIN_TRDN_ON;
        join_trdn_equal: u64 = state::JOIN_TRDN_EQUAL;
        join_trdn_missing: u64 = state::JOIN_TRDN_MISSING;
        join_trdn_written: u64 = state::JOIN_TRDN_WRITTEN;
        join_npca_on: c_int = state::JOIN_NPCA_ON;
        join_npca_equal: u64 = state::JOIN_NPCA_EQUAL;
        join_npca_failed: u64 = state::JOIN_NPCA_FAILED;
        join_npca_index_differs: u64 = state::JOIN_NPCA_INDEX_DIFFERS;
        join_npca_missing: u64 = state::JOIN_NPCA_MISSING;
        join_npca_started: u64 = state::JOIN_NPCA_STARTED;
        join_npca_written: u64 = state::JOIN_NPCA_WRITTEN;
        join_code_on: c_int = state::JOIN_CODE_ON;
        join_code_own_counter: u32 = state::JOIN_CODE_OWN_COUNTER;
        join_code_own_seed: u32 = state::JOIN_CODE_OWN_SEED;
        join_code_session_counter: u32 = state::JOIN_CODE_SESSION_COUNTER;
        join_code_session_seed: u32 = state::JOIN_CODE_SESSION_SEED;
        join_code_written: u32 = state::JOIN_CODE_WRITTEN;
        join_code_resume_draws: u32 = state::JOIN_CODE_RESUME_DRAWS;
        join_code_resume_held: u32 = state::JOIN_CODE_RESUME_HELD;
        join_code_resume_open: c_int = state::JOIN_CODE_RESUME_OPEN;
        join_engr_on: c_int = state::JOIN_ENGR_ON;
        join_engr_equal: u64 = state::JOIN_ENGR_EQUAL;
        join_engr_missing: u64 = state::JOIN_ENGR_MISSING;
        join_engr_written: u64 = state::JOIN_ENGR_WRITTEN;
        join_turt_equal: u64 = state::JOIN_TURT_EQUAL;
        join_turt_missing: u64 = state::JOIN_TURT_MISSING;
        join_turt_written: u64 = state::JOIN_TURT_WRITTEN;
        join_bayf_equal: u64 = state::JOIN_BAYF_EQUAL;
        join_bayf_missing: u64 = state::JOIN_BAYF_MISSING;
        join_bayf_written: u64 = state::JOIN_BAYF_WRITTEN;
        join_smov_created: u64 = state::JOIN_SMOV_CREATED;
        join_smov_equal: u64 = state::JOIN_SMOV_EQUAL;
        join_smov_missing: u64 = state::JOIN_SMOV_MISSING;
        join_smov_other: u64 = state::JOIN_SMOV_OTHER;
        join_smov_written: u64 = state::JOIN_SMOV_WRITTEN;
        join_smov_why_text: [c_char; 48] = state::JOIN_SMOV_WHY_TEXT;
        join_omgs_nmask: c_uint = state::JOIN_OMGS_NMASK;
        join_omgs_vec: [u16; 6] = state::JOIN_OMGS_VEC;
        join_omgs_vec_cleared: u64 = state::JOIN_OMGS_VEC_CLEARED;
        join_omgs_vec_differs: u64 = state::JOIN_OMGS_VEC_DIFFERS;
        join_omgs_vec_equal: u64 = state::JOIN_OMGS_VEC_EQUAL;
        join_omgs_vec_kept: u64 = state::JOIN_OMGS_VEC_KEPT;
        join_omgs_on: c_int = state::JOIN_OMGS_ON;
        join_omgs_equal: u64 = state::JOIN_OMGS_EQUAL;
        join_omgs_missing: u64 = state::JOIN_OMGS_MISSING;
        join_omgs_written: u64 = state::JOIN_OMGS_WRITTEN;
        join_omgs_cap: u32 = state::JOIN_OMGS_CAP;
        jcw_now: f64 = state::JCW_NOW;
        jcw_bullet_cap: u32 = state::JCW_BULLET_CAP;
        jcw_pool_n: c_uint = state::JCW_POOL_N;
        jcw_next: Volatile<c_long> = state::JCW_NEXT;
        jcw_out: Volatile<c_long> = state::JCW_OUT;
        join_shgr_on: c_int = state::JOIN_SHGR_ON;
        join_shgr_equal: u64 = state::JOIN_SHGR_EQUAL;
        join_shgr_expired: u64 = state::JOIN_SHGR_EXPIRED;
        join_shgr_late_left: u64 = state::JOIN_SHGR_LATE_LEFT;
        join_shgr_late_written: u64 = state::JOIN_SHGR_LATE_WRITTEN;
        join_shgr_missing: u64 = state::JOIN_SHGR_MISSING;
        join_shgr_written: u64 = state::JOIN_SHGR_WRITTEN;
        join_shgr_nwait: u32 = state::JOIN_SHGR_NWAIT;
        join_shgr_wait_until: u64 = state::JOIN_SHGR_WAIT_UNTIL;
        join_shpw_on: c_int = state::JOIN_SHPW_ON;
        join_shpw_equal: u64 = state::JOIN_SHPW_EQUAL;
        join_shpw_missing: u64 = state::JOIN_SHPW_MISSING;
        join_shpw_written: u64 = state::JOIN_SHPW_WRITTEN;
        join_stnw_written: u64 = state::JOIN_STNW_WRITTEN;
        join_stnw_equal: u64 = state::JOIN_STNW_EQUAL;
        join_stnw_missing: u64 = state::JOIN_STNW_MISSING;
        join_viewm_written: u64 = state::JOIN_VIEWM_WRITTEN;
        join_viewm_equal: u64 = state::JOIN_VIEWM_EQUAL;
        join_viewm_zeroed: u64 = state::JOIN_VIEWM_ZEROED;
        join_viewm_missing: u64 = state::JOIN_VIEWM_MISSING;
        join_rcnt_held_objects: u64 = state::JOIN_RCNT_HELD_OBJECTS;
        join_rcnt_held_refs: u64 = state::JOIN_RCNT_HELD_REFS;
        join_rcnt_event_objects: u64 = state::JOIN_RCNT_EVENT_OBJECTS;
        join_rcnt_event_refs: u64 = state::JOIN_RCNT_EVENT_REFS;
        join_rcnt_event_alone: u64 = state::JOIN_RCNT_EVENT_ALONE;
        join_shoot_far_on: c_int = state::JOIN_SHOOT_FAR_ON;
        join_shoot_far_written: u64 = state::JOIN_SHOOT_FAR_WRITTEN;
        join_shoot_latecap: u32 = state::JOIN_SHOOT_LATECAP;
        join_shoot_nlate: u32 = state::JOIN_SHOOT_NLATE;
        jcw_us: [u64; 96] = state::JCW_US;
        jcw_n: c_uint = state::JCW_N;
        join_bupd_seen_n: c_uint = state::JOIN_BUPD_SEEN_N;
        join_resv_on: c_int = state::JOIN_RESV_ON;
        join_resv_equal: u64 = state::JOIN_RESV_EQUAL;
        join_resv_extra: u64 = state::JOIN_RESV_EXTRA;
        join_resv_missing: u64 = state::JOIN_RESV_MISSING;
        join_resv_written: u64 = state::JOIN_RESV_WRITTEN;
        join_zref_on: c_int = state::JOIN_ZREF_ON;
        join_zref_equal: u64 = state::JOIN_ZREF_EQUAL;
        join_zref_extra: u64 = state::JOIN_ZREF_EXTRA;
        join_zref_higher: u64 = state::JOIN_ZREF_HIGHER;
        join_zref_made: u64 = state::JOIN_ZREF_MADE;
        join_zref_missing: u64 = state::JOIN_ZREF_MISSING;
        join_zref_written: u64 = state::JOIN_ZREF_WRITTEN;
        join_zref_head_test: Address = state::JOIN_ZREF_HEAD_TEST;
        join_jobe_switch_test: Address = state::JOIN_JOBE_SWITCH_TEST;
        join_jobe_engine_test: Address = state::JOIN_JOBE_ENGINE_TEST;
        join_evq_head_test: Address = state::JOIN_EVQ_HEAD_TEST;
        join_pord_saver: i64 = state::JOIN_PORD_SAVER;
        join_pord_svt: [u32; 4] = state::JOIN_PORD_SVT;
        join_pord_svtn: [u32; 4] = state::JOIN_PORD_SVTN;
        join_attn_states_on: c_int = state::JOIN_ATTN_STATES_ON;
        join_ks_on: c_int = state::JOIN_KS_ON;
        join_ks_controller: [Address; 1024] = state::JOIN_KS_CONTROLLER;
        join_ks_n: u32 = state::JOIN_KS_N;
        join_ks_kept: Volatile<i64> = state::JOIN_KS_KEPT;
        join_ks_seen: Volatile<i64> = state::JOIN_KS_SEEN;
        join_ks_tick: Volatile<i64> = state::JOIN_KS_TICK;
        join_ks_listed: u64 = state::JOIN_KS_LISTED;
        join_ks_missing: u64 = state::JOIN_KS_MISSING;
        join_ks_over: u64 = state::JOIN_KS_OVER;
        join_ks_pending: u64 = state::JOIN_KS_PENDING;
        join_ks_spec: u64 = state::JOIN_KS_SPEC;
        join_pcf_calls: Volatile<i64> = state::JOIN_PCF_CALLS;
        join_pcf_dropped: Volatile<i64> = state::JOIN_PCF_DROPPED;
        join_navt_equal: u64 = state::JOIN_NAVT_EQUAL;
        join_navt_missing: u64 = state::JOIN_NAVT_MISSING;
        join_navt_written: u64 = state::JOIN_NAVT_WRITTEN;
        join_flight_segments: [u8; 10240] = state::JOIN_FLIGHT_SEGMENTS;
        join_flight_pairs: [u8; 1024] = state::JOIN_FLIGHT_PAIRS;
        join_gravp_nset: u32 = state::JOIN_GRAVP_NSET;
        join_gravp_setcap: u32 = state::JOIN_GRAVP_SETCAP;
        join_gravp_checked: u64 = state::JOIN_GRAVP_CHECKED;
        join_gravp_gone: u64 = state::JOIN_GRAVP_GONE;
        join_gravp_moved: u64 = state::JOIN_GRAVP_MOVED;
        join_gravp_moved_pose: u64 = state::JOIN_GRAVP_MOVED_POSE;
        join_gravp_restored: u64 = state::JOIN_GRAVP_RESTORED;
        join_gravp_first: [u64; 5] = state::JOIN_GRAVP_FIRST;
        join_gravp_step: u32 = state::JOIN_GRAVP_STEP;
        join_gravp_late: u64 = state::JOIN_GRAVP_LATE;
        join_gravp_settled_on: c_int = state::JOIN_GRAVP_SETTLED_ON;
        join_gravp_settled_extra: u64 = state::JOIN_GRAVP_SETTLED_EXTRA;
        join_gravp_stale: u64 = state::JOIN_GRAVP_STALE;
        join_gravp_progress: u64 = state::JOIN_GRAVP_PROGRESS;
        join_view_skip: c_uint = state::JOIN_VIEW_SKIP;
        join_viewf_write: c_int = state::JOIN_VIEWF_WRITE;
        join_viewf_bits: u32 = state::JOIN_VIEWF_BITS;
        join_parent_last: u64 = state::JOIN_PARENT_LAST;
        join_viewk_given: u64 = state::JOIN_VIEWK_GIVEN;
        join_viewk_last: u64 = state::JOIN_VIEWK_LAST;
        join_gravd_keepcap: u32 = state::JOIN_GRAVD_KEEPCAP;
        join_gravd_nkeep: u32 = state::JOIN_GRAVD_NKEEP;
        join_gravd_keep_dropped: u64 = state::JOIN_GRAVD_KEEP_DROPPED;
        join_gravd_kept: u64 = state::JOIN_GRAVD_KEPT;
        join_grav_worker_test: Address = state::JOIN_GRAV_WORKER_TEST;
        join_grav_dead_on: c_int = state::JOIN_GRAV_DEAD_ON;
        join_grav_ids: [u64; 65536] = state::JOIN_GRAV_IDS;
        join_grav_ccap: u32 = state::JOIN_GRAV_CCAP;
        join_grav_cap_units: u32 = state::JOIN_GRAV_CAP_UNITS;
        join_gravp_objects: *mut Address = state::JOIN_GRAVP_OBJECTS;
        join_gravp_cap: u32 = state::JOIN_GRAVP_CAP;
        join_gravp_nobjects: u32 = state::JOIN_GRAVP_NOBJECTS;
        join_gravp_ocap: u32 = state::JOIN_GRAVP_OCAP;
        join_gravn_cap: u32 = state::JOIN_GRAVN_CAP;
        join_gravn_extra_on: c_int = state::JOIN_GRAVN_EXTRA_ON;
        join_gravn_kept: u64 = state::JOIN_GRAVN_KEPT;
        join_gravq_cap: u32 = state::JOIN_GRAVQ_CAP;
        join_gravb_equal: u64 = state::JOIN_GRAVB_EQUAL;
        join_gravb_missing: u64 = state::JOIN_GRAVB_MISSING;
        join_gravb_unmapped: u64 = state::JOIN_GRAVB_UNMAPPED;
        join_gravb_written: u64 = state::JOIN_GRAVB_WRITTEN;
        join_viewl_on: c_int = state::JOIN_VIEWL_ON;
        join_viewl_entered: u64 = state::JOIN_VIEWL_ENTERED;
        join_viewl_equal: u64 = state::JOIN_VIEWL_EQUAL;
        join_viewl_left: u64 = state::JOIN_VIEWL_LEFT;
        join_viewl_missing: u64 = state::JOIN_VIEWL_MISSING;
        join_viewl_other: u64 = state::JOIN_VIEWL_OTHER;
        join_solver_dormant: u32 = state::JOIN_SOLVER_DORMANT;
        join_mapped_hi: u64 = state::JOIN_MAPPED_HI;
        join_mapped_lo: u64 = state::JOIN_MAPPED_LO;
        join_low_heap: c_int = state::JOIN_LOW_HEAP;
        join_private_hi: u64 = state::JOIN_PRIVATE_HI;
        join_private_lo: u64 = state::JOIN_PRIVATE_LO;
        join_pcsv_on: c_int = state::JOIN_PCSV_ON;
        join_pcsv_capn: u32 = state::JOIN_PCSV_CAPN;
        join_pcsv_equal: u64 = state::JOIN_PCSV_EQUAL;
        join_pcsv_missing: u64 = state::JOIN_PCSV_MISSING;
        join_pcsv_shape: u64 = state::JOIN_PCSV_SHAPE;
        join_pcsv_written: u64 = state::JOIN_PCSV_WRITTEN;
        join_bullet_registry: Address = state::JOIN_BULLET_REGISTRY;
        join_bullet_block_slots: u32 = state::JOIN_BULLET_BLOCK_SLOTS;
        join_undk_on: c_int = state::JOIN_UNDK_ON;
        join_forced_ref_on: c_int = state::JOIN_FORCED_REF_ON;
        join_fence_ticks_on: c_int = state::JOIN_FENCE_TICKS_ON;
        join_storage_ticks_on: c_int = state::JOIN_STORAGE_TICKS_ON;
        join_world_walk_only: c_int = state::JOIN_WORLD_WALK_ONLY;
        join_world_skip_path: c_int = state::JOIN_WORLD_SKIP_PATH;
        join_world_narrow: c_int = state::JOIN_WORLD_NARROW;
        join_undk_equal: u64 = state::JOIN_UNDK_EQUAL;
        join_undk_missing: u64 = state::JOIN_UNDK_MISSING;
        join_undk_unmapped: u64 = state::JOIN_UNDK_UNMAPPED;
        join_undk_written: u64 = state::JOIN_UNDK_WRITTEN;
        join_undk_capn: u32 = state::JOIN_UNDK_CAPN;
        #[c_typedef = "join_anit_make_fn"]
        join_anit_make: Option<extern "C" fn(u32, Address, c_uint) -> Address> = state::JOIN_ANIT_MAKE;
        #[c_typedef = "join_anit_delete_fn"]
        join_anit_delete: Option<extern "C" fn(Address)> = state::JOIN_ANIT_DELETE;
        #[c_typedef = "join_anit_key_fn"]
        join_anit_key: Option<extern "C" fn(Address) -> u64> = state::JOIN_ANIT_KEY;
        #[c_typedef = "join_anit_name_fn"]
        join_anit_name: Option<extern "C" fn(Address, Address)> = state::JOIN_ANIT_NAME;
        join_event_destroy: Option<extern "C" fn(Address)> = state::JOIN_EVENT_DESTROY;
        #[c_typedef = "join_attn_flag_fn"]
        join_attn_flag: Option<extern "C" fn(Address, u32, c_int) -> u8> = state::JOIN_ATTN_FLAG;
        #[c_typedef = "join_set_attention_fn"]
        join_set_attention: Option<extern "C" fn(Address, u32)> = state::JOIN_SET_ATTENTION;
        #[c_typedef = "join_attn_compute_fn"]
        join_attn_compute: Option<extern "C" fn(Address) -> u32> = state::JOIN_ATTN_COMPUTE;
        join_flight_alloc: Option<extern "C" fn(usize) -> *mut void> = state::JOIN_FLIGHT_ALLOC;
        #[c_typedef = "join_grav_passive_new_fn"]
        join_grav_passive_new: Option<extern "C" fn(*mut void, *mut void) -> *mut void> = state::JOIN_GRAV_PASSIVE_NEW;
        join_path_prime: Option<extern "C" fn(Address, *mut c_char, usize) -> c_int> = state::JOIN_PATH_PRIME;
        #[c_typedef = "join_route_clear_fn"]
        join_route_clear: Option<extern "C" fn(*mut void)> = state::JOIN_ROUTE_CLEAR;
        #[c_typedef = "join_route_push_fn"]
        join_route_push: Option<extern "C" fn(*mut void, *const void)> = state::JOIN_ROUTE_PUSH;
        #[c_typedef = "join_solver_prepare_fn"]
        join_solver_prepare: Option<extern "C" fn(*mut void) -> *mut void> = state::JOIN_SOLVER_PREPARE;
        #[c_typedef = "join_ks_isa_fn"]
        join_ks_isa: Option<extern "C" fn(Address, u32) -> c_int> = state::JOIN_KS_ISA;
        join_read_selector: Option<extern "C" fn() -> u32> = state::JOIN_READ_SELECTOR;
        #[c_typedef = "join_anis_set_fn"]
        join_anis_set: Option<extern "C" fn(Address, Address, Address)> = state::JOIN_ANIS_SET;
        #[c_typedef = "join_anis_push_fn"]
        join_anis_push: Option<extern "C" fn(Address, usize)> = state::JOIN_ANIS_PUSH;
        #[c_typedef = "join_anil_make_fn"]
        join_anil_make: Option<extern "C" fn(Address, u32, Address, c_uint) -> c_int> = state::JOIN_ANIL_MAKE;
        #[c_typedef = "join_noticed_add_fn"]
        join_noticed_add: Option<extern "C" fn(Address, u64, u64)> = state::JOIN_NOTICED_ADD;
        join_acct_known: Option<extern "C" fn(u64) -> c_int> = state::JOIN_ACCT_KNOWN;
        join_door_free: Option<extern "C" fn(*mut void, usize)> = state::JOIN_DOOR_FREE;
        join_dkey_remove: Option<extern "C" fn(*mut u8, u64)> = state::JOIN_DKEY_REMOVE;
        #[c_typedef = "join_defr_post_fn"]
        join_defr_post: Option<extern "C" fn(*mut void, *mut void, f64)> = state::JOIN_DEFR_POST;
        join_fobj_alloc: Option<extern "C" fn(usize) -> *mut void> = state::JOIN_FOBJ_ALLOC;
        #[c_typedef = "join_need_fill_fn"]
        join_need_fill: Option<extern "C" fn(*mut void)> = state::JOIN_NEED_FILL;
        join_srcs_register: Option<extern "C" fn(Address, u32, Address) -> c_int> = state::JOIN_SRCS_REGISTER;
        join_srcs_drop: Option<extern "C" fn(Address, Address)> = state::JOIN_SRCS_DROP;
        #[c_typedef = "join_npca_start_fn"]
        join_npca_start: Option<extern "C" fn(*mut void)> = state::JOIN_NPCA_START;
        #[c_typedef = "join_spec_add_fn"]
        join_spec_add: Option<extern "C" fn(Address, *const SpecRecord)> = state::JOIN_SPEC_ADD;
        #[c_typedef = "join_zref_lock_fn"]
        join_zref_lock: Option<extern "C" fn(c_int)> = state::JOIN_ZREF_LOCK;
        #[c_typedef = "join_zref_add_fn"]
        join_zref_add: Option<extern "C" fn(Address)> = state::JOIN_ZREF_ADD;
        join_jobe_assign: Option<extern "C" fn(*mut void, *const c_char, usize) -> *mut void> = state::JOIN_JOBE_ASSIGN;
        join_evqt_type: Option<extern "C" fn(u32) -> u32> = state::JOIN_EVQT_TYPE;
        join_evqt_post: Option<extern "C" fn(*mut void, *mut void, f64, c_char)> = state::JOIN_EVQT_POST;
        join_evqt_remove: Option<extern "C" fn(*mut void, c_int, f64)> = state::JOIN_EVQT_REMOVE;
        #[c_typedef = "join_find_fn"]
        join_world_find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void> = state::JOIN_WORLD_FIND;
        join_pcf_call: Option<extern "C" fn(*mut void, u32, *const u32)> = state::JOIN_PCF_CALL;
        #[c_typedef = "join_grav_lock_fn"]
        join_grav_lock: Option<extern "C" fn(*mut void, c_int)> = state::JOIN_GRAV_LOCK;
        #[c_typedef = "join_grav_lookup_fn"]
        join_grav_lookup: Option<extern "C" fn(*mut void, u64) -> *mut void> = state::JOIN_GRAV_LOOKUP;
        #[c_typedef = "join_gravq_cs_fn"]
        join_gravq_cs: Option<extern "C" fn(*mut void, c_int)> = state::JOIN_GRAVQ_CS;
        join_gravb_insert: Option<extern "C" fn(*mut void, *mut u64) -> *mut void> = state::JOIN_GRAVB_INSERT;
        join_mapped: Option<extern "C" fn(u64) -> c_int> = state::JOIN_MAPPED;
        join_mapped_low: Option<extern "C" fn(u64) -> c_int> = state::JOIN_MAPPED_LOW;
        join_srcs_kinds: c_uint = state::JOIN_SRCS_KINDS;
        jcw_pool_want: c_uint = state::JCW_POOL_WANT;
        join_shpw_mask: c_uint = state::JOIN_SHPW_MASK;
        join_stnw_mask: c_uint = state::JOIN_STNW_MASK;
        join_viewm_on: c_int = state::JOIN_VIEWM_ON;
        jcw_go: [*mut void; 8] = state::JCW_GO;
        jcw_done: *mut void = state::JCW_DONE;
        join_world_map: *mut void = state::JOIN_WORLD_MAP;
        jcw_t: *mut JoinTables = state::JCW_T;
        jcw_task_us: [u64; 50] = state::JCW_TASK_US;
        jcw_last: LargeInteger = state::JCW_LAST;
        join_solver_scratch: SolverRecord = state::JOIN_SOLVER_SCRATCH;
        join_bullet_scratch: BulletRecord = state::JOIN_BULLET_SCRATCH;
        join_route_points: [RouteRecord; 512] = state::JOIN_ROUTE_POINTS;
        join_steer_points: [RouteRecord; 256] = state::JOIN_STEER_POINTS;
        join_shgr_wait: [ShgrWait; 4096] = state::JOIN_SHGR_WAIT;
        join_gravp_set: *mut GravpSettled = state::JOIN_GRAVP_SET;
        join_gravd_keep: *mut GravdKeep = state::JOIN_GRAVD_KEEP;
        join_attn_high_ids: [AttnHighId; 8] = state::JOIN_ATTN_HIGH_IDS;
        join_viewf_hist: [ViewfHist; 32] = state::JOIN_VIEWF_HIST;
        join_t1: T1Probe = state::JOIN_T1;
        join_t1x: T1Rows = state::JOIN_T1X;
        join_hwcf_fn: HwcfCalls = state::JOIN_HWCF_FN;
        join_hwcf_why: *const c_char = state::JOIN_HWCF_WHY;
        join_smov_fn: SmovCalls = state::JOIN_SMOV_FN;
        join_smov_why: *const c_char = state::JOIN_SMOV_WHY;
        join_omgs_mask: [OmgsMask; 64] = state::JOIN_OMGS_MASK;
        join_bupd_seen: [BupdSeen; 512] = state::JOIN_BUPD_SEEN;
        join_shoot_late: *mut ShootLate = state::JOIN_SHOOT_LATE;
        jcw_name: [*const c_char; 96] = state::JCW_NAME;
        join_evqt_diff_write: Option<extern "C" fn(*const c_char, c_int)> = state::JOIN_EVQT_DIFF_WRITE;
        join_attn_post_swap: Option<extern "C" fn(c_int) -> c_int> = state::JOIN_ATTN_POST_SWAP;
        join_world_ids: Option<extern "C" fn(*mut JoinTables) -> c_int> = state::JOIN_WORLD_IDS;
    }
    functions {
        // Bind the shared callback slots directly to Rust entry points, including harness restores.
        #[hook] fn join_anis_set_native(owner: Address, unit: Address, state: Address) =
            native::set_state(owner, unit, state);
        #[hook] fn join_anis_push_native(seq: Address, stage: usize) = native::push_stage(seq, stage);
        #[hook] fn join_anil_make_native(unit: Address, cls: u32, target: Address, flags: c_uint) -> c_int =
            flag(native::attach_listener(unit, cls, target, flags));
        #[hook] fn join_noticed_add_native(map: Address, shooter: u64, until: u64) =
            native::noticed_add(map, shooter, until);
        #[hook] fn join_spec_add_native(object: Address, r: *const SpecRecord) = add_specification(object, r);
        #[hook] fn join_event_destroy_native(event: Address) = native::destroy(event, x4::data::event::slot::DELETE);
        #[hook] fn join_attn_flag_native(o: Address, level: u32, need: c_int) -> u8 =
            native::attention_flag(o, level, is(need));
        #[hook] fn join_set_attention_native(o: Address, level: u32) = native::set_attention(o, level);
        #[hook] fn join_attn_compute_native(o: Address) -> u32 = native::compute_attention(o);
        #[hook] fn join_anit_make_native(cls: u32, target: Address, flags: c_uint) -> Address =
            native::tick_listener(cls, target, flags);
        #[hook] fn join_anit_delete_native(p: Address) = native::destroy(p, x4_needs::DELETE_LISTENER);
        #[hook] fn join_anit_key_native(p: Address) -> u64 = native::listener_key(p);
        #[hook] fn join_anit_name_native(seq: Address, event: Address) = native::name_tick(seq, event);
        #[hook] fn join_zref_lock_native(enter: c_int) = native::zone_lock(is(enter));
        #[hook] fn join_zref_add_native(zone: Address) = native::add_zone(zone);
        #[hook] fn join_npca_start_native(npc: *mut void) = native::start_animation(at(npc.cast()));
        #[hook] fn join_grav_lock_native(cs: *mut void, enter: c_int) = native::radar_lock(at(cs.cast()), is(enter));
        #[hook] fn join_grav_lookup_native(w: *mut void, runtime: u64) -> *mut void =
            native::radar_lookup(at(w.cast()), runtime).as_c().cast();
        #[hook] fn join_grav_passive_native(w: *mut void, o: *mut void) -> *mut void =
            native::radar_passive(at(w.cast()), at(o.cast())).as_c().cast();
        #[hook] fn join_ks_isa_native(o: Address, klass: u32) -> c_int = native::is_class(o, klass);
        #[hook] fn join_defr_post_native(listener: *mut void, event: *mut void, time: f64) =
            native::defer(at(listener.cast()), at(event.cast()), time);
        #[hook] fn join_gravq_cs_native(cs: *mut void, enter: c_int) = native::radar_lock(at(cs.cast()), is(enter));
        // admit/ (cx-scripts)
        fn join_admit_world() -> c_int = world::admit(Tables(world_session_c()));
        // admit/ (cx-join3)
        fn join_anit_plan(s: *const EvqtRecord, ns: u32, j: *const EvqtRecord, nj: u32,
                          out: *mut u64, cap: u32, equal: *mut u64) -> u32 =
            anit::plan(table(s, ns), table(j, nj), cap as usize,
                       |i, key| slice_mut(out, i + 1)[i] = key, || anit_equal_out(equal)) as u32;
        fn join_anit_partner(s: *const JoinTables, portable: u64, time: u64) -> *const EvqtRecord =
            anit::partner(Tables(s.cast_mut()).evqt(), portable, time)
                .map_or(core::ptr::null(), core::ptr::from_ref);
        fn join_anit_fence_prefix(s: *const JoinTables, ticks: *const EvqtRecord, n: u32, own: u32,
                                  listeners: u32) -> c_int =
            flag(anit::fence_prefix(Tables(s.cast_mut()), table(ticks, n), own as usize, listeners));
        fn join_anit_first_fence(event: Address, listener: Address, cls: u32, ticks: u32, heard: u32) -> c_int =
            flag(events_capture::anit_first_fence(event, listener, cls, ticks as usize, heard as usize));
        fn join_anit_storage_layout(cls: u32, base: usize) -> c_int =
            flag(events_capture::anit_storage_layout(cls, Address::new(base)));
        fn join_anit_inspect(source: Address, list: &mut AnitList) = events_capture::anit_inspect(source, list);
        fn join_anit_storage_payload(s: *const JoinTables, tick: &EvqtRecord, key: u64, ordinal: u32,
                                     ls: &AnitList, out: &mut EvqtRecord) -> c_int =
            flag(events_capture::anit_storage_payload(Tables(s.cast_mut()), tick, key, ordinal as usize, ls)
                .map(|p| *out = p)
                .is_some());
        fn join_anit_storage_plan(s: *const JoinTables, ticks: *const EvqtRecord, n: u32, own: u32, prefix: c_int,
                                  ls: &AnitList) -> *const EvqtRecord =
            anit::storage_plan(Tables(s.cast_mut()), table(ticks, n), own as usize, prefix != 0, ls)
                .map_or(core::ptr::null(), core::ptr::from_ref);
        fn join_anit_resolve(s: *const JoinTables, mine: *const JoinTables, p: &EvqtRecord,
                             ids: &mut AnitRefs) -> c_int =
            flag(anit::resolve(Tables(s.cast_mut()), Tables(mine.cast_mut()), p, ids));
        fn join_anit_storage_init(l: Address, cls: u32, ids: &AnitRefs) = anit::storage_init(l, cls, ids);
        fn join_admit_anit(s: *const JoinTables, mine: *const JoinTables) =
            anit::admit(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_evqt_diff_note(s: *const JoinTables) = anit::diff_note(Tables(s.cast_mut()));
        fn join_viewf_ptr_cmp(a: *const void, b: *const void) -> c_int = order(a, b, av::pointer_order);
        fn join_viewf_keep_build(s: *const JoinTables, mine: *const JoinTables) =
            av::build_keep(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_viewf_kept(o: *mut u8) -> c_int = flag(av::kept(at(o)));
        fn join_viewf_hist_add(rel: u32, have: u32, want: u32) = av::hist_add(rel, have, want);
        fn join_viewf_hist_note() = av::hist_note();
        fn join_admit_viewk(s: *const JoinTables, mine: *const JoinTables) =
            av::admit_viewk(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_ks_ptr_cmp(a: *const void, b: *const void) -> c_int = order(a, b, av::pointer_order);
        fn join_ks_session_pending(s: *const JoinTables, portable: u64) -> c_int =
            flag(av::pending(Tables(s.cast_mut()), portable));
        fn join_ks_session_spec(s: *const JoinTables, portable: u64) -> u32 =
            av::first_spec(Tables(s.cast_mut()), portable);
        fn join_ks_under_spec(s: *const JoinTables, object: *mut u8, step_time: f64) -> c_int =
            flag(av::under_spec(Tables(s.cast_mut()), at(object), step_time));
        fn join_admit_keep_stamps(s: *const JoinTables, mine: *const JoinTables) =
            av::keep_stamps(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_bullet_line(lines: &mut c_uint, side: *const c_char, why: *const c_char,
                            r: *const BulletRecord, more: *const c_char) =
            bullet_line_out(lines, side, why, r, more);
        fn join_bullet_same(a: &BulletRecord, b: &BulletRecord, shooter: c_int) -> c_int =
            flag(av::same(a, b, is(shooter)));
        fn join_admit_bullets(s: *const JoinTables) = with_bullets_c(s.cast_mut(), Some(compare_bullets));
        fn join_attn_note(portable: u64, from: u32, to: u32) = attention::note(portable, from, to);
        fn join_attn_settled(object: *mut u8, level: u32) -> c_int = flag(attention::settled(at(object), level));
        fn join_attn_reconcile(object: *mut u8, was: u32, level: u32, flags: u32) -> c_int =
            attention::reconcile(at(object), was, level, flags);
        fn join_attn_publish(object: *mut u8, level: u32) = attention::publish(at(object), level);
        fn join_attn_rebuilt(runtime: u64, created: u64) -> c_int =
            attention::rebuilt(runtime, created, Tables(world_session_c()));
        fn join_admit_attn(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            attention::admit(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        // admit/ (cx-join2)
        fn join_admit_grav(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            grav::admit(Tables(s.cast_mut()), Tables(mine.cast_mut()));

        // admit/ (cx-join)
        fn join_admit_steer(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            ss::admit_steer(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_solver(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            ss::admit_solver(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_pcsv(s: *const JoinTables, mine: *const JoinTables) =
            ss::admit_pcsv(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_splm(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            ss::admit_splm(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_evqt(s: *const JoinTables, mine: *const JoinTables) =
            ss::admit_evqt(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_flight_put(place: *mut u8, element: c_uint, data: *const u8, n: u32, allocated: &mut c_int,
                           changed: &mut c_int) -> c_int =
            flight_put_out(at(place), element, data, n, allocated, changed);
        fn join_route_runtime(mine: *const JoinTables, portable: u64, flags: u32, slot: c_uint, ok: &mut c_int)
            -> u64 = fr::route_runtime(Tables(mine.cast_mut()), portable, flags, slot, ok);
        fn join_route_equal(place: usize, p: *const RouteRecord, id: u64, sub: u64) -> c_int =
            flag(fr::route_equal(place, record(p.cast::<void>()), [id, sub]));
        fn join_admit_flight(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            fr::admit_flight(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_agent(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            fr::admit_agent(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_route(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            fr::admit_route(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_param(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            fr::admit_param(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_dock(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            fr::admit_dock(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_keys(s: *const JoinTables) -> c_int = cp::admit_keys(Tables(s.cast_mut()));
        fn join_admit_shield(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            cp::admit_shield(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_extra_rows(records: *mut void, n: u32) = extra_rows_out(records, n);
        fn join_admit_created(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            cp::admit_created(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_region(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            cp::admit_region(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_path_append(sentinel: usize, node: usize) = cp::append(sentinel, node);
        fn join_admit_path(s: *const JoinTables, strict: c_int) -> c_int =
            cp::admit_path(Tables(s.cast_mut()), is(strict));
        fn join_id_portable_cmp(a: *const void, b: *const void) -> c_int = order(a, b, admit::id_order);
        fn join_runtime_of(mine: *const JoinTables, portable: u64) -> u64 =
            admit::runtime_of(Tables(mine.cast_mut()), portable);
        fn join_hwcf_cmp(a: *const void, b: *const void) -> c_int = order(a, b, hn::hwcf_order);
        fn join_hwcf_read(highway: *const u8, frac: *mut u32, n: &mut c_uint) -> c_int =
            hwcf_read_out(at(highway), frac, n);
        fn join_capture_hwcf(t: *mut JoinTables) = hn::capture_hwcf(Tables(t));
        fn join_admit_hwcf(s: *const JoinTables) = hn::admit_hwcf(Tables(s.cast_mut()));
        fn join_u64_cmp(a: *const void, b: *const void) -> c_int = order(a, b, admit::u64_order);
        fn join_nav_runtime(mine: *const JoinTables, portable: u64, ok: *mut c_int) -> u64 =
            nav_runtime_out(Tables(mine.cast_mut()), portable, ok);
        fn join_admit_nav(s: *const JoinTables, mine: *const JoinTables) -> c_int =
            hn::admit_nav(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_path_shape(r: *const PathRecord, n: u32) -> c_int = flag(shapes_flight::path(table(r, n)));
        fn join_flight_shape(f: *const FlightRecord, nf: u32, sp: *const SplineRecord, ns: u32) -> c_int =
            flag(shapes_flight::flight(table(f, nf), table(sp, ns)));
        fn join_agent_shape(f: *const FlightRecord, nf: u32, a: *const AgentRecord, na: u32) -> c_int =
            flag(shapes_flight::agent(table(f, nf), table(a, na)));
        fn join_route_shape(a: *const AgentRecord, na: u32, r: *const RouteRecord, nr: u32) -> c_int =
            flag(shapes_flight::route(table(a, na), table(r, nr)));
        fn join_param_shape(a: *const AgentRecord, na: u32, p: *const ParamRecord, np: u32) -> c_int =
            flag(shapes_flight::param(table(a, na), table(p, np)));
        fn join_dock_shape(d: *const DockRecord, n: u32) -> c_int = flag(shapes_flight::dock(table(d, n)));
        fn join_steer_shape(f: *const FlightRecord, nf: u32, s: *const SteerRecord, ns: u32, p: *const RouteRecord,
                            np: u32) -> c_int =
            flag(shapes_flight::steer(table(f, nf), table(s, ns), table(p, np)));
        fn join_splm_shape(m: *const SplmRecord, nm: u32, e: *const SplmeRecord, ne: u32, g: *const SplineRecord,
                           ng: u32) -> c_int =
            flag(shapes_flight::splm(table(m, nm), table(e, ne), table(g, ng)));
        fn join_solver_shape(s: *const SolverRecord, n: u32) -> c_int = flag(shapes_census::solver(table(s, n)));
        fn join_bullet_shape(s: *const BulletRecord, n: u32) -> c_int = flag(shapes_census::bullet(table(s, n)));
        fn join_grav_shape(g: *const GravRecord, ng: u32, c: *const GravcRecord, nc: u32, s: *const GravsRecord,
                           ns: u32) -> c_int =
            flag(shapes_census::grav(table(g, ng), table(c, nc), table(s, ns)));
        fn join_gravn_shape(g: *const GravnRecord, n: u32) -> c_int = flag(shapes_census::gravn(table(g, n)));
        fn join_gravp_shape(g: *const GravpRecord, n: u32) -> c_int = flag(shapes_census::gravp(table(g, n)));
        fn join_gravq_shape(g: *const GravqRecord, n: u32) -> c_int = flag(shapes_census::gravq(table(g, n)));
        fn join_jobe_shape(j: *const JobeRecord, n: u32) -> c_int = flag(shapes_census::jobe(table(j, n)));
        fn join_evqt_shape(v: *const EvqtRecord, n: u32) -> c_int = flag(shapes_census::evqt(table(v, n)));
        fn join_gravd_shape(g: *const GravdRecord, n: u32) -> c_int = flag(shapes_census::gravd(table(g, n)));
        fn join_viewk_shape(k: *const ViewkRecord, nk: u32, c: *const ViewkcRecord, nc: u32) -> c_int =
            flag(shapes_census::viewk(table(k, nk), table(c, nc)));
        fn join_hwcf_shape(r: *const HwcfRecord, n: u32) -> c_int = flag(shapes_census::hwcf(table(r, n)));
        fn join_bullet_cmp(a: *const void, b: *const void) -> c_int = order(a, b, bullet_order);
        fn join_gravn_cmp(a: *const void, b: *const void) -> c_int = order(a, b, gravn_order);
        fn join_gravp_cmp(a: *const void, b: *const void) -> c_int = order(a, b, gravp_order);
        fn join_gravd_cmp(a: *const void, b: *const void) -> c_int = order(a, b, gravd_order);
        fn join_evqt_cmp(a: *const void, b: *const void) -> c_int = order(a, b, evqt_order);
        fn jcw_text(out: *mut c_char, cap: usize) = text(out, cap, status_write::capture_world);
        fn join_nav_fields_text(out: *mut c_char, cap: usize) = text(out, cap, status_write::nav_fields);
        fn join_agent_fields_text(out: *mut c_char, cap: usize) = text(out, cap, status_write::agent_fields);
        fn join_attn_high_text(out: *mut c_char, cap: usize) = text(out, cap, status_write::attn_high);
        fn join_agent_field(r: *const AgentRecord, f: c_uint) -> u32 =
            status_write::agent_field(record(r.cast::<void>()), f);
        fn join_object(runtime: u64) -> Address = object(runtime);
        fn join_shield_read(object: *const u8, group: &mut Address, value: &mut u64, changed: &mut u64,
                            maximum: &mut u64, count: &mut u32, now: *const f64, full: &mut c_int) -> c_int = {
            let found = ShieldRead { group, value, changed, maximum, count, full };
            flag(health_read::shield_read(at(object), found, refer(now).copied()))
        };
        fn join_pose_form(controller: *const u8, kind: &mut u32) -> c_int =
            health_read::pose_form(at(controller), kind);
        fn join_pose_near(mine: *const u32, theirs: *const u32) -> c_int =
            flag(health_read::pose_near(slice(mine, 12), slice(theirs, 12)));
        fn join_pose_lanes(controller: *const u8, form: c_uint, xyz: *mut u32) -> c_int =
            flag(health_read::pose_lanes(at(controller), form, slice_mut(xyz, 12)));
        fn join_health_cmp(a: *const void, b: *const void) -> c_int = order(a, b, health_read::health_order);
        fn join_pose_cmp(a: *const void, b: *const void) -> c_int = order(a, b, health_read::pose_order);
        fn join_shield_params(group: *const u8, r: &mut ShieldRecord) -> c_int =
            flag(health_read::shield_params(at(group), r));
        fn join_lstn_key(e: *const JoinEngine, l: Address, owner: &mut u64, script: &mut u64) -> c_uint =
            listener_key::listener_key(e, l, owner, script);
        fn join_nav_key(runtime: u64) -> u64 = nav_capture::nav_key(runtime);
        fn join_navt_cmp(a: *const void, b: *const void) -> c_int = order(a, b, nav_capture::navt_order);
        fn join_nav_capture(object: Address, controller: Address, runtime: u64, portable: u64, r: &mut NavRecord,
                            tail: *mut NavtRecord) -> c_int =
            flag(nav_capture::nav_capture(object, controller, runtime, portable, r, optional(tail)));
        fn join_key_cmp(a: *const void, b: *const void) -> c_int = order(a, b, nav_capture::key_order);
        fn join_capture_keys(t: *mut JoinTables) -> c_int = flag(nav_capture::capture_keys(Tables(t)));
        fn join_shield_cmp(a: *const void, b: *const void) -> c_int = order(a, b, nav_capture::shield_order);
        fn join_nav_cmp(a: *const void, b: *const void) -> c_int = order(a, b, nav_capture::nav_order);
        fn join_attn_cmp(a: *const void, b: *const void) -> c_int = order(a, b, nav_capture::attn_order);
        fn join_path_ring(sentinel: usize, count: u64, out: &mut *mut usize, what: *const c_char) -> c_int = {
            *out = core::ptr::null_mut();
            match path_capture::ring(sentinel, count, what) {
                Some(ring) => {
                    *out = ring.into_c();
                    1
                }
                None => 0,
            }
        };
        fn join_path_owner(node: usize) -> u64 = path_capture::owner(node);
        fn join_path_manager() -> Address = path_capture::manager();
        fn join_path_vector(manager: *const u8, v: c_uint, begin: &mut usize, count: &mut u32) -> c_int =
            found(path_capture::vector(at(manager), v), begin, count);
        fn join_avdc_walk(forget: c_int, nitems: *mut c_uint) -> c_uint =
            avdc::walk(forget, optional(nitems));
        fn join_avdc_boundary(completed: u64) = avdc::boundary(completed);
        fn join_avdc_admit(tick: u64) = avdc::admit(tick);
        fn join_avdc_joiner_t1(completed: u64, phase: *const c_char) = avdc::joiner_t1(completed, phase);
        fn join_avdc_t2_rows(completed: u64) = avdc::t2_rows(completed);
        fn join_sjob_count() -> c_uint = avdc::sjob_count();
        fn join_sjob_sites(lock: *mut *mut void, list: *mut Address, release: *mut *mut void) -> c_int =
            sjob_sites_c(lock, list, release);
        fn join_capture_path(t: *mut JoinTables) -> c_int = flag(path_capture::capture_path(Tables(t)));
        fn join_region_cmp(a: *const void, b: *const void) -> c_int = order(a, b, path_capture::region_order);
        fn join_region_fields(region: *const u8, begin: &mut usize, count: &mut u32) -> c_int =
            found(path_capture::region_fields(at(region)), begin, count);
        fn join_region_damage(begin: usize, i: u32) -> Address = path_capture::region_damage(begin, i);
        fn join_capture_region(t: *mut JoinTables, region: *const u8, portable: u64, cap: &mut u32) -> c_int =
            flag(path_capture::capture_region(Tables(t), at(region), portable, cap));
        fn join_flight_vector(place: *const u8, element: c_uint, v: *mut usize, n: &mut u64,
                              capacity: &mut u64) -> c_int =
            flag(flight_read::flight_vector(at(place), element as usize, slice_mut(v, 3), n, capacity));
        fn join_flight_state_read(model: *const u8, state: *mut u8) -> c_int =
            flag(flight_read::flight_state_read(at(model), slice_mut(state, FLIGHT_STATE)));
        fn join_agent_read(agent: *const u8, r: &mut AgentRecord) -> c_int =
            flag(flight_read::agent_read(at(agent), r));
        fn join_agent_cmp(a: *const void, b: *const void) -> c_int = order(a, b, flight_read::agent_order);
        fn join_route_pack(entry: *const u8, sub: *const u8, data: *mut u8) =
            route_capture::route_pack(slice(entry, AGENT_WAYPOINT), bytes_or_null(sub, ROUTE_SUBSIZE),
                                      slice_mut(data, ROUTE_DATA));
        fn join_route_count(h: *const RouteRecord, list: c_uint) -> u16 =
            shapes_flight::route_count(record(h.cast::<void>()), list as usize);
        fn join_route_cmp(a: *const void, b: *const void) -> c_int = order(a, b, route_capture::route_order);
        fn join_route_portable(runtime: u64, flags: &mut u32, slot: c_uint) -> u64 =
            route_capture::route_portable(runtime, flags, slot);
        fn join_route_entry(at: usize, entry: *mut u8, sub: *mut u8, subp: &mut usize) -> c_int =
            match route_capture::route_entry(at, slice_mut(entry, AGENT_WAYPOINT), slice_mut(sub, ROUTE_SUBSIZE),
                                             subp) {
                Entry::Unreadable => 0,
                Entry::Other => -1,
                Entry::Point => 1,
            };
        fn join_capture_route(t: *mut JoinTables, agent: *const u8, portable: u64, linear: c_int, word: u64,
                              cap: &mut u32) -> c_int =
            flag(route_capture::capture_route(Tables(t), at(agent), portable, is(linear), word, cap));
        fn join_param_selectors(read: &mut c_uint, write: &mut c_uint) -> c_int =
            match route_capture::param_selectors() {
                Some((r, w)) => {
                    *read = r;
                    *write = w;
                    1
                }
                None => 0,
            };
        fn join_param_offset(role: c_uint, read: c_uint, write: c_uint) -> c_uint =
            route_capture::param_offset(role, read, write);
        fn join_param_pad_copy(to: *mut u8, from: *const u8) =
            route_capture::param_pad_copy(slice_mut(to, PARAM_OBJECT), bytes_or_null(from, PARAM_OBJECT));
        fn join_param_pack(slot: *const u8, id: u64, block: *mut u8) =
            route_capture::param_pack(slice(slot, PARAM_SPAN), id, slice_mut(block, PARAM_SLOT));
        fn join_param_cmp(a: *const void, b: *const void) -> c_int = order(a, b, route_capture::param_order);
        fn join_capture_param(t: *mut JoinTables, agent: *const u8, portable: u64, cap: &mut u32) -> c_int =
            flag(route_capture::capture_param(Tables(t), at(agent), portable, cap));
        fn join_dock_kind(kind: u32) -> c_int = flag(route_capture::dock_kind(kind));
        fn join_dock_at(k: c_uint) -> c_uint = route_capture::dock_at(k);
        fn join_dock_read(controller: *const u8, object: *const u8, kind: u32, r: &mut DockRecord) -> c_int =
            flag(route_capture::dock_read(at(controller), at(object), kind, r));
        fn join_dock_cmp(a: *const void, b: *const void) -> c_int = order(a, b, route_capture::dock_order);
        fn join_steer_write(at: Address, r: *const SteerRange, n: c_uint, input: *const u8) -> c_int = {
            let ranges = table(r, n);
            steer_capture::steer_write(at, ranges, slice(input, steer_bytes(ranges) as usize))
        };
        fn join_steer_packed_at(at: c_uint) -> c_int = steer_capture::steer_packed_at(at);
        fn join_steer_cmp(a: *const void, b: *const void) -> c_int = order(a, b, steer_capture::steer_order);
        fn join_undk_cmp(a: *const void, b: *const void) -> c_int = order(a, b, steer_capture::undk_order);
        fn join_undk_push(t: *mut JoinTables, behaviour: *const u8, portable: u64, dock: c_int) -> c_int =
            flag(steer_capture::undk_push(Tables(t), at(behaviour), portable, is(dock)));
        fn join_steer_other_note(vtable: u32) = steer_capture::note_class(vtable);
        fn join_steer_other_text(out: *mut c_char, cap: usize) = text(out, cap, status_write::steer_classes);
        fn join_undk_write(behaviour: Address, r: *const UndkRecord, mine: *const JoinTables) -> c_int =
            steer_capture::undk_write(behaviour, record(r.cast::<void>()), Tables(mine.cast_mut()));
        fn join_capture_steer(t: *mut JoinTables, agent: *const u8, model: *const u8, portable: u64,
                              scap: &mut u32, pcap: &mut u32) -> c_int =
            flag(steer_capture::capture_steer(Tables(t), at(agent), at(model), portable, scap, pcap));
        fn join_nav_agent(object: *const u8) -> Address = agent_state::nav_agent(at(object));
        fn join_capture_agcb(t: *mut JoinTables, controller: *const u8, portable: u64) -> c_int =
            flag(agent_state::capture_agcb(Tables(t), at(controller), portable));
        fn join_capture_pend(t: *mut JoinTables) = agent_state::capture_pend(Tables(t));
        fn join_admit_pend(s: *const JoinTables, mine: *const JoinTables) =
            agent_state::admit_pend(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_pend_cmp(a: *const void, b: *const void) -> c_int = order(a, b, agent_state::pend_order);
        fn join_pbnk_cmp(a: *const void, b: *const void) -> c_int = order(a, b, agent_state::pbnk_order);
        fn join_agcb_cmp(a: *const void, b: *const void) -> c_int = order(a, b, agent_state::agcb_order);
        fn join_agtt_cmp(a: *const void, b: *const void) -> c_int = order(a, b, agent_state::agtt_order);
        fn join_ares_cmp(a: *const void, b: *const void) -> c_int = order(a, b, agent_state::ares_order);
        fn join_ares_push(t: *mut JoinTables, agent: *const u8, portable: u64) -> c_int =
            flag(agent_state::ares_push(Tables(t), at(agent), portable));
        fn join_agtt_push(t: *mut JoinTables, agent: *const u8, portable: u64) -> c_int =
            flag(agent_state::agtt_push(Tables(t), at(agent), portable));
        fn join_t1_probe(completed: u64, now: f64) = agent_state::t1_probe(completed, now);
        fn join_solver_cmp(a: *const void, b: *const void) -> c_int = order(a, b, solver_capture::solver_order);
        fn join_solver_fill(r: *mut SolverRecord, solver: *const u8) -> c_int =
            flag(solver_capture::solver_fill(&mut slice_mut(r, 1)[0], at(solver)));
        fn join_capture_solver(t: *mut JoinTables, agent: *const u8, runtime: u64, portable: u64, kind: u32,
                               cap: &mut u32) -> c_int =
            flag(solver_capture::capture_solver(Tables(t), at(agent), runtime, portable, kind, cap));
        fn join_capture_pcsv(t: *mut JoinTables, controller: *const u8, portable: u64) -> c_int =
            flag(solver_capture::capture_pcsv(Tables(t), at(controller), portable));
        fn join_pcsv_controller(object: *const u8) -> Address = solver_capture::pcsv_controller(at(object));
        fn join_bullet_macro(bullet: *const u8, out: *mut c_char) -> c_int =
            flag(solver_capture::bullet_macro(at(bullet), slice_mut(out.cast::<u8>(), BULLET_MACRO)));
        fn join_capture_bullets(t: *mut JoinTables, cap: &mut u32) = solver_capture::capture_bullets(Tables(t), cap);
        fn join_grav_worker() -> Address = radar_capture::grav_worker();
        fn join_grav_cmp(a: *const void, b: *const void) -> c_int = order(a, b, radar_capture::grav_order);
        fn join_gravc_cmp(a: *const void, b: *const void) -> c_int = order(a, b, radar_capture::gravc_order);
        fn join_grav_vector(vector: *const u8, begin: &mut usize, n: &mut u64) -> c_int =
            vector_out(radar_capture::grav_vector(at(vector)), begin, n);
        fn join_grav_list(t: *mut JoinTables, r: *mut GravRecord, list: c_uint, vector: *const u8) -> c_int =
            flag(radar_capture::grav_list(Tables(t), &mut slice_mut(r, 1)[0], list, at(vector)));
        fn join_view_index() -> u32 = radar_capture::view_index();
        fn join_capture_gravp(t: *mut JoinTables) = radar_capture::capture_gravp(Tables(t));
        fn join_gravp_note(object: *mut u8) = radar_capture::gravp_note(at(object));
        fn join_gravp_set_cmp(a: *const void, b: *const void) -> c_int = order(a, b, settled_order);
        fn join_gravp_set_heads() = poses_restore::set_heads();
        fn join_gravp_views_equal(s: *const JoinTables, i: u32) -> c_int =
            flag(poses_restore::views_equal(Tables(s.cast_mut()), i));
        fn join_gravp_live_attention(s: *const JoinTables, portable: u64) -> u32 =
            poses_restore::live_attention(Tables(s.cast_mut()), portable);
        fn join_spec_in_progress(s: *const JoinTables, portable: u64) -> c_int =
            flag(poses_restore::spec_in_progress(Tables(s.cast_mut()), portable));
        fn join_gravp_class(s: *const JoinTables, portable: u64, equal: c_int, stale: &mut c_int) -> c_int =
            class_out(Tables(s.cast_mut()), portable, equal, stale);
        fn join_gravp_settled_build(s: *const JoinTables, mine: *const JoinTables) =
            poses_restore::settled_build(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_view_parent_set(slot: *mut u8, want: *mut u8) -> c_int =
            flag(poses_restore::view_parent_set(at(slot), at(want)));
        fn join_gravd_keep_build(s: *const JoinTables, mine: *const JoinTables) =
            poses_restore::gravd_keep_build(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_gravd_keep_apply() = poses_restore::gravd_keep_apply();
        fn join_gravp_settled_parents() = poses_restore::settled_parents();
        fn join_gravp_restore() = poses_restore::restore();
        fn join_grav_unit(t: *mut JoinTables, unit: *mut u8) -> c_int =
            flag(radar_units::grav_unit(Tables(t), at(unit)));
        fn join_grav_tree(t: *mut JoinTables, head: *const u8) -> c_int =
            flag(radar_units::grav_tree(Tables(t), at(head)));
        fn join_gdl_seen(runtime: u64) -> c_int = flag(radar_units::gdl_seen(runtime));
        fn join_gravn_groups(entry: usize, sector: &mut Address, begin: &mut usize, n: &mut u64) -> c_int =
            flag(radar_units::gravn_groups(entry, sector, begin, n));
        fn join_gravn_key(component: *const u8) -> u64 = radar_units::gravn_key(at(component));
        fn join_capture_gravn(t: *mut JoinTables, w: *mut u8) = radar_units::capture_gravn(Tables(t), at(w));
        fn join_capture_gravq(t: *mut JoinTables, w: *mut u8) = radar_units::capture_gravq(Tables(t), at(w));
        fn join_capture_gravd(t: *mut JoinTables) = radar_views::capture_gravd(Tables(t));
        fn join_gravb_next(head: *mut u8, node: *mut u8) -> Address = radar_views::gravb_next(at(head), at(node));
        fn join_gravb_cmp(a: *const void, b: *const void) -> c_int = order(a, b, radar_views::gravb_order);
        fn join_capture_gravb(t: *mut JoinTables) = radar_views::capture_gravb(Tables(t));
        fn join_admit_gravb(s: *const JoinTables, mine: *const JoinTables) =
            radar_views::admit_gravb(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_viewl_cmp(a: *const void, b: *const void) -> c_int = order(a, b, radar_views::viewl_order);
        fn join_capture_viewl(t: *mut JoinTables) = radar_views::capture_viewl(Tables(t));
        fn join_admit_viewl(s: *const JoinTables, mine: *const JoinTables) =
            radar_views::admit_viewl(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_jobe_hold() = events_capture::jobe_hold();
        fn join_jobe_engine() -> Address = events_capture::jobe_engine();
        fn join_jobe_read(e: *mut u8, r: *mut JobeRecord) -> c_int =
            flag(events_capture::jobe_read(at(e), &mut slice_mut(r, 1)[0]));
        fn join_capture_jobe(t: *mut JoinTables) = events_capture::capture_jobe(Tables(t));
        fn join_evq_next(node: *mut u8) -> Address = events_capture::evq_next(at(node));
        fn join_evq_census(now: f64, sources: &mut u32, events: &mut u32, due: &mut u32, fault: &mut u32,
                           top: *mut c_char, cap: usize) =
            events_capture::evq_census(now, Census { sources, events, due, fault }, &mut Row::begin_c(top, cap));
        fn join_evqt_source_is_object(source: *mut u8) -> c_int =
            flag(events_capture::evqt_source_is_object(at(source)));
        fn join_evqt_is_rebuilt(cls: u32) -> c_int = flag(events_capture::evqt_is_rebuilt(cls));
        fn join_anit_class(rva: u32) -> c_int = flag(events_capture::anit_class(rva));
        fn join_anit_listeners(source: *mut u8, out: *mut *mut u8, cap: u32) -> u32 =
            events_capture::anit_listeners(at(source), slice_mut(out.cast::<Address>(), cap as usize));
        fn join_capture_evqt(t: *mut JoinTables) = events_capture::capture_evqt(Tables(t));
        fn join_viewk_cand_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, views_weapons::viewk_cand_order);
        fn join_capture_viewk(t: *mut JoinTables) = views_weapons::capture_viewk(Tables(t));
        fn join_viewf_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_weapons::viewf_order);
        fn join_shoot_rva(p: *const u8, set: *const u32, n: c_uint) -> u32 =
            views_weapons::shoot_rva(at(p), table(set, n));
        fn join_shoot_read(weapon: *mut u8, r: *mut ShootRecord, ctlp: &mut Address) -> c_int =
            flag(views_weapons::shoot_read(at(weapon), &mut slice_mut(r, 1)[0], ctlp));
        fn join_save_rounded(mine: u64, want: u64) -> c_int = flag(views_weapons::save_rounded(mine, want));
        fn join_save_exact(bits: u64) -> c_int = flag(views_weapons::save_exact(bits));
        fn join_shoot_time_kind(own: u64, want: u64) -> c_int = views_weapons::shoot_time_kind(own, want);
        fn join_shoot_late_probe(at: c_uint) = views_weapons::shoot_late_probe(at);
        fn join_attk_read(object: *mut u8, r: *mut AttkRecord) -> c_int =
            flag(views_weapons::attk_read(at(object), &mut slice_mut(r, 1)[0]));
        fn join_livef_read(object: *mut u8, fresh: &mut u32, live: &mut u32) -> c_int =
            flag(views_weapons::livef_read(at(object), fresh, live));
        fn join_livef_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_weapons::livef_order);
        fn join_capture_livef(t: *mut JoinTables) = views_weapons::capture_livef(Tables(t));
        fn join_spec_read(object: *mut u8, out: *mut SpecEntry, entries: &mut Address) -> c_int =
            views_weapons::spec_read(at(object), slice_mut(out, views_weapons::SPEC_MAX), entries);
        fn join_spec_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_weapons::spec_order);
        fn join_capture_spec(t: *mut JoinTables) = views_weapons::capture_spec(Tables(t));
        fn join_navc_controller(object: *mut u8) -> Address = views_weapons::navc_controller(at(object));
        fn join_navc_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_weapons::navc_order);
        fn join_capture_navc(t: *mut JoinTables) = views_weapons::capture_navc(Tables(t));
        fn join_attk_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_weapons::attk_order);
        fn join_capture_attk(t: *mut JoinTables) = views_weapons::capture_attk(Tables(t));
        fn join_shoot_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_weapons::shoot_order);
        fn join_capture_shoot(t: *mut JoinTables) = views_weapons::capture_shoot(Tables(t));
        fn join_ikv_walk(object: *mut u8, visit: Option<extern "C" fn(*mut void, u16, u16, *mut u8)>,
                         ctx: *mut void) -> c_int =
            animation_capture::ikv_walk(at(object), &mut |g, j, a| ikv_visit(visit, ctx, g, j, a));
        fn join_ikv_cmp(a: *const void, b: *const void) -> c_int = order(a, b, animation_capture::ikv_order);
        fn join_capture_ikv(t: *mut JoinTables) = animation_capture::capture_ikv(Tables(t));
        fn join_admit_ikv(s: *const JoinTables, mine: *const JoinTables) =
            animation_capture::admit_ikv(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_anis_read_unit(seq: *mut u8, r: *mut AnisRecord, unit_out: *mut Address) -> c_int =
            flag(animation_capture::anis_read_unit(at(seq), &mut slice_mut(r, 1)[0], optional(unit_out)));
        fn join_anis_read(seq: *mut u8, r: *mut AnisRecord) -> c_int =
            flag(animation_capture::anis_read_unit(at(seq), &mut slice_mut(r, 1)[0], None));
        fn join_anis_walk(object: *mut u8, visit: Option<extern "C" fn(*mut void, u32, *mut u8)>,
                          ctx: *mut void) -> c_int =
            animation_capture::anis_walk(at(object), &mut |part, seq| anis_visit(visit, ctx, part, seq));
        fn join_anis_cmp(a: *const void, b: *const void) -> c_int = order(a, b, animation_capture::anis_order);
        fn join_anil_cmp(a: *const void, b: *const void) -> c_int = order(a, b, animation_capture::anil_order);
        fn join_capture_anis(t: *mut JoinTables) = animation_capture::capture_anis(Tables(t));
        fn join_anis_state_of(unit: Address, key: u64) -> Address = animation_capture::anis_state_of(unit, key);
        fn join_anis_stage_of(seq: Address, key: u64) -> usize = animation_capture::anis_stage_of(seq, key);
        fn join_anis_write_times(seq: Address, r: *const AnisRecord) =
            animation_capture::anis_write_times(seq, &table(r, 1)[0]);
        fn join_anis_restate(owner: Address, seq: Address, unit: Address, own: *const AnisRecord,
                             r: *const AnisRecord) -> c_int =
            flag(animation_capture::anis_restate(owner, seq, unit, &table(own, 1)[0], &table(r, 1)[0]));
        fn join_admit_anis(s: *const JoinTables, mine: *const JoinTables) =
            animation_capture::admit_anis(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_rcnt_type(o: Address) -> c_int = flag(objects_reset::rcnt_type(o));
        fn join_rcnt_cmp(a: *const void, b: *const void) -> c_int = order(a, b, objects_reset::rcnt_order);
        fn join_capture_rcnt(t: *mut JoinTables) = objects_reset::capture_rcnt(Tables(t));
        fn join_ecos_cmp(a: *const void, b: *const void) -> c_int = order(a, b, objects_reset::ecos_order);
        fn join_capture_ecos(t: *mut JoinTables) = objects_reset::capture_ecos(Tables(t));
        fn join_admit_ecos(s: *const JoinTables, mine: *const JoinTables) =
            objects_reset::admit_ecos(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_trdn_cmp(a: *const void, b: *const void) -> c_int = order(a, b, objects_reset::trdn_order);
        fn join_capture_trdn(t: *mut JoinTables) = objects_reset::capture_trdn(Tables(t));
        fn join_admit_trdn(s: *const JoinTables, mine: *const JoinTables) =
            objects_reset::admit_trdn(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_npca_cmp(a: *const void, b: *const void) -> c_int = order(a, b, objects_reset::npca_order);
        fn join_capture_npca(t: *mut JoinTables) = objects_reset::capture_npca(Tables(t));
        fn join_admit_npca(s: *const JoinTables, mine: *const JoinTables) =
            objects_reset::admit_npca(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_capture_code(t: *mut JoinTables) = objects_reset::capture_code(Tables(t));
        fn join_admit_code(s: *const JoinTables) = objects_reset::admit_code(Tables(s.cast_mut()));
        fn join_code_hold(begin: c_int) = objects_reset::code_hold(begin != 0);
        fn join_engr_type(o: Address) -> c_int = flag(objects_reset::engr_type(o));
        fn join_engr_cmp(a: *const void, b: *const void) -> c_int = order(a, b, objects_reset::engr_order);
        fn join_capture_engr(t: *mut JoinTables) = objects_reset::capture_engr(Tables(t));
        fn join_admit_engr(s: *const JoinTables, mine: *const JoinTables) =
            objects_reset::admit_engr(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_turt_is(o: Address) -> c_int = flag(objects_reset::turt_type(o));
        fn join_turt_cmp(a: *const void, b: *const void) -> c_int = order(a, b, objects_reset::turt_order);
        fn join_capture_turt(t: *mut JoinTables) = objects_reset::capture_turt(Tables(t));
        fn join_admit_turt(s: *const JoinTables, mine: *const JoinTables) =
            objects_reset::admit_turt(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_capture_bayf(t: *mut JoinTables) = objects_reset::capture_bayf(Tables(t));
        fn join_admit_bayf(s: *const JoinTables, mine: *const JoinTables) =
            objects_reset::admit_bayf(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_smov_cmp(a: *const void, b: *const void) -> c_int = order(a, b, static_movement::smov_order);
        fn join_smov_kind(o: *const u8, rva: u32) -> c_int = flag(static_movement::smov_kind(at(o), rva));
        fn join_capture_smov(t: *mut JoinTables) = static_movement::capture_smov(Tables(t));
        fn join_smov_make(xf: *const u8) -> Address = static_movement::smov_make(&at(xf).load_plain::<[u8; 64]>());
        fn join_admit_smov(s: *const JoinTables, mine: *const JoinTables) =
            static_movement::admit_smov(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_omgs_masks() = omega_switched::omgs_masks();
        fn join_capture_omgs(t: *mut JoinTables, agent: *const u8, portable: u64, cap: &mut u32) -> c_int =
            flag(omega_switched::capture_omgs(Tables(t), at(agent), portable, cap));
        fn join_omgs_cmp(a: *const void, b: *const void) -> c_int = order(a, b, omega_switched::omgs_order);
        fn join_sort_omgs(t: *mut JoinTables) = omega_switched::sort_omgs(Tables(t));
        fn join_omgs_write(o: *mut u8, r: &OmgsRecord) -> c_int = omega_switched::omgs_write(at(o), r);
        fn join_admit_omgs(s: *const JoinTables, mine: *const JoinTables) =
            omega_switched::admit_omgs(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_resv_zone(o: *mut u8) -> c_int = flag(zone_tables::resv_zone(at(o)));
        fn join_resv_walk(zone: *mut u8, visit: Option<extern "C" fn(*mut u8, *mut void) -> c_int>,
                          ctx: *mut void) -> c_long =
            zone_tables::resv_walk(at(zone), &mut |node| node_visit(visit, ctx, node));
        fn join_resv_cmp(a: *const void, b: *const void) -> c_int = order(a, b, zone_tables::resv_order);
        fn join_capture_resv(t: *mut JoinTables) = zone_tables::capture_resv(Tables(t));
        fn join_admit_resv(s: *const JoinTables, mine: *const JoinTables) =
            zone_tables::admit_resv(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_zref_walk(visit: Option<extern "C" fn(*mut u8, *mut void) -> c_int>,
                          ctx: *mut void) -> c_long =
            zone_tables::zref_walk(&mut |node| node_visit(visit, ctx, node));
        fn join_zref_find(runtime: u64) -> Address = zone_tables::zref_find(runtime);
        fn join_zref_cmp(a: *const void, b: *const void) -> c_int = order(a, b, zone_tables::zref_order);
        fn join_capture_zref(t: *mut JoinTables) = zone_tables::capture_zref(Tables(t));
        fn join_admit_zref(s: *const JoinTables, mine: *const JoinTables) =
            zone_tables::admit_zref(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_conn_is(c: *const u8) -> c_int = flag(connections_warps::conn_is(at(c)));
        fn join_conn_npc(o: *const u8) -> c_int = flag(connections_warps::conn_npc(at(o)));
        fn join_conn_walk(component: *const u8, visit: Option<extern "C" fn(*mut u8, *mut void) -> c_int>,
                          ctx: *mut void) -> c_long =
            connections_warps::conn_walk(at(component), &mut |conn| node_visit(visit, ctx, conn));
        fn join_conn_cmp(a: *const void, b: *const void) -> c_int = order(a, b, connections_warps::conn_order);
        fn join_capture_conn(t: *mut JoinTables) = connections_warps::capture_conn(Tables(t));
        fn join_admit_conn(s: *const JoinTables, mine: *const JoinTables) =
            connections_warps::admit_conn(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_warp_cmp(a: *const void, b: *const void) -> c_int = order(a, b, connections_warps::warp_order);
        fn join_warp_event(source: *mut u8, place: u32, n: *mut u32, time: *mut u64) -> Address =
            connections_warps::warp_event(at(source), place, optional(n), optional(time));
        fn join_capture_warp(t: *mut JoinTables) = connections_warps::capture_warp(Tables(t));
        fn join_admit_warp(s: *const JoinTables, mine: *const JoinTables) =
            connections_warps::admit_warp(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_lstn_cmp(a: *const void, b: *const void) -> c_int = order(a, b, listener_order::lstn_order);
        fn join_capture_lstn(t: *mut JoinTables) = listener_order::capture_lstn(Tables(t));
        fn join_admit_lstn(s: *const JoinTables, mine: *const JoinTables) =
            listener_order::admit_lstn(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_srcs_portable(x: *mut u8) -> u64 = listener_sources::portable(at(x));
        fn join_capture_srcs(t: *mut JoinTables) = listener_sources::capture_srcs(Tables(t));
        fn join_admit_srcs(s: *const JoinTables, mine: *const JoinTables) =
            listener_sources::admit_srcs(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        // capture/ (cx-join2)
        fn join_acct_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_apply::acct_order);
        fn join_capture_acct(t: *mut JoinTables) = containers_apply::capture_acct(Tables(t));
        fn join_admit_acct(s: *const JoinTables, mine: *const JoinTables) =
            containers_apply::admit_acct(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_kids_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_apply::kids_order);
        fn join_capture_kids(t: *mut JoinTables) = containers_apply::capture_kids(Tables(t));
        fn join_admit_kids(s: *const JoinTables, mine: *const JoinTables) =
            containers_apply::admit_kids(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_door_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_apply::door_order);
        fn join_capture_door(t: *mut JoinTables) = containers_apply::capture_door(Tables(t));
        fn join_admit_door(s: *const JoinTables, mine: *const JoinTables) =
            containers_apply::admit_door(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_acct_known_native(handle: u64) -> c_int = flag(containers_apply::account_known(handle));
        fn join_door_free_native(p: *mut void, bytes: usize) =
            containers_apply::free_doors(at(p.cast()), bytes);
        fn join_capture_bclk(t: *mut JoinTables) = deferred_posts::capture_bclk(Tables(t));
        fn join_admit_bclk(s: *const JoinTables) = deferred_posts::admit_bclk(Tables(s.cast_mut()));
        fn join_capture_defr(t: *mut JoinTables) = deferred_posts::capture_defr(Tables(t));
        fn join_admit_defr(s: *const JoinTables, mine: *const JoinTables) =
            deferred_posts::admit_defr(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_dkey_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_restore::dkey_order);
        fn join_capture_dkey(t: *mut JoinTables) = containers_restore::capture_dkey(Tables(t));
        fn join_admit_dkey(s: *const JoinTables, mine: *const JoinTables) =
            containers_restore::admit_dkey(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_dron_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_restore::dron_order);
        fn join_capture_dron(t: *mut JoinTables) = containers_restore::capture_dron(Tables(t));
        fn join_admit_dron(s: *const JoinTables, mine: *const JoinTables) =
            containers_restore::admit_dron(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_refp_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_restore::refp_order);
        fn join_capture_refp(t: *mut JoinTables) = containers_restore::capture_refp(Tables(t));
        fn join_admit_refp(s: *const JoinTables, mine: *const JoinTables) =
            containers_restore::admit_refp(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_spwn_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_restore::spwn_order);
        fn join_capture_spwn(t: *mut JoinTables) = containers_restore::capture_spwn(Tables(t));
        fn join_admit_spwn(s: *const JoinTables, mine: *const JoinTables) =
            containers_restore::admit_spwn(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_bnds_cmp(a: *const void, b: *const void) -> c_int = order(a, b, containers_restore::bnds_order);
        fn join_capture_bnds(t: *mut JoinTables) = containers_restore::capture_bnds(Tables(t));
        fn join_admit_bnds(s: *const JoinTables, mine: *const JoinTables) =
            containers_restore::admit_bnds(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_dkey_remove_native(container: *mut u8, key: u64) = remove_native(at(container), key);
        fn join_dkey_keys(o: *const u8, keys: *mut u64, cap: c_uint) -> c_int =
            door_keys_out(at(o), keys, cap);
        fn join_bnds_read(o: *mut u8, word: *mut u32) -> c_int =
            flag(containers_restore::read_bounds(at(o), bounds_out(word)));
        fn join_fobj_cmp(a: *const void, b: *const void) -> c_int = order(a, b, economy_apply::fobj_order);
        fn join_capture_fobj(t: *mut JoinTables) = economy_apply::capture_fobj(Tables(t));
        fn join_admit_fobj(s: *const JoinTables, mine: *const JoinTables) =
            economy_apply::admit_fobj(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_pmod_cmp(a: *const void, b: *const void) -> c_int = order(a, b, economy_apply::pmod_order);
        fn join_capture_pmod(t: *mut JoinTables) = economy_apply::capture_pmod(Tables(t));
        fn join_admit_pmod(s: *const JoinTables, mine: *const JoinTables) =
            economy_apply::admit_pmod(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_need_cmp(a: *const void, b: *const void) -> c_int = order(a, b, economy_apply::need_order);
        fn join_capture_need(t: *mut JoinTables) = economy_apply::capture_need(Tables(t));
        fn join_admit_need(s: *const JoinTables, mine: *const JoinTables) =
            economy_apply::admit_need(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_fobj_alloc_native(n: usize) -> *mut void = economy_apply::allocate(n).as_c().cast();
        fn join_need_fill_native(container: *mut void) = economy_apply::fill(at(container.cast()));
        #[hook] fn join_srcs_register_native(source: Address, kind: u32, listener: Address) -> c_int =
            flag(native::register_source(source, kind, listener));
        #[hook] fn join_srcs_drop_native(source: Address, listener: Address) =
            native::drop_source(source, listener);
        #[hook] fn join_read_selector_native() -> u32 = native::read_selector();
        #[hook] fn join_jobe_assign_native(s: *mut void, text: *const c_char, n: usize) -> *mut void =
            native::assign_text(at(s.cast()), at(text.cast()), n).as_c().cast();
        #[hook] fn join_flight_alloc_native(bytes: usize) -> *mut void =
            native::engine_allocate(bytes).as_c().cast();
        #[hook] fn join_route_clear_native(vector: *mut void) = native::clear_route(at(vector.cast()));
        #[hook] fn join_route_push_native(vector: *mut void, point: *const void) =
            native::push_route(at(vector.cast()), at(point.cast()));
        #[hook] fn join_solver_prepare_native(agent: *mut void) -> *mut void =
            native::prepare_solver(at(agent.cast())).as_c().cast();
        #[hook] fn join_evqt_type_native(class: u32) -> u32 = native::event_type(class);
        #[hook] fn join_evqt_post_native(source: *mut void, event: *mut void, time: f64, immediate: c_char) =
            native::post_event(at(source.cast()), at(event.cast()), time, immediate);
        #[hook] fn join_evqt_remove_native(source: *mut void, kind: c_int, before: f64) =
            native::cancel_events(at(source.cast()), kind, before);
        #[hook] fn join_pcf_native(object: *mut void, view: u32, flags: *const u32) =
            native::propagate_cache_flags(at(object.cast()), view, at(flags.cast()));
        #[hook] fn join_gravb_insert_native(map: *mut void, key: *mut u64) -> *mut void =
            native::insert_bounds(at(map.cast()), at(key.cast())).as_c().cast();
        #[hook] fn join_path_prime_native(manager: Address, why: *mut c_char, cap: usize) -> c_int =
            match native::prime_path(manager) {
                Ok(()) => 1,
                Err(refusal) => {
                    prime_refusal(&mut Row::begin_c(why, cap), refusal);
                    0
                }
            };
        fn join_need_is(o: *const u8, kind: &mut u32) -> c_int =
            flag(economy_apply::container(at(o), kind));
        fn join_need_ware(ware: *const u8) -> u64 = economy_apply::ware_key(at(ware));
        fn join_need_entry(entry: *mut u8, ware: &mut u64, amount: &mut i32) -> c_int =
            flag(economy_apply::read_entry(at(entry), ware, amount));
        fn join_shgr_cmp(a: *const void, b: *const void) -> c_int = order(a, b, ship_state::shgr_order);
        fn join_stnw_kind(o: Address) -> c_int = ship_state::stnw_kind(o) as c_int;
        fn join_capture_shgr(t: *mut JoinTables) = ship_state::capture_shgr(Tables(t));
        fn join_admit_shgr(s: *const JoinTables, mine: *const JoinTables) =
            ship_state::admit_shgr(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_shpw_cmp(a: *const void, b: *const void) -> c_int = order(a, b, ship_state::shpw_order);
        fn join_capture_shpw(t: *mut JoinTables) = ship_state::capture_shpw(Tables(t));
        fn join_admit_shpw(s: *const JoinTables, mine: *const JoinTables) =
            ship_state::admit_shpw(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_stnw(s: *const JoinTables, mine: *const JoinTables) =
            ship_state::admit_stnw(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_shgr_late(completed: u64) = ship_state::shgr_late(completed);
        fn join_admit_rcnt(s: *const JoinTables, mine: *const JoinTables) =
            ship_state::admit_rcnt(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_viewp_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_grav::viewp_order);
        fn join_capture_viewp(t: *mut JoinTables) = views_grav::capture_viewp(Tables(t));
        fn join_viewm_cmp(a: *const void, b: *const void) -> c_int = order(a, b, views_grav::viewm_order);
        fn join_capture_viewm(t: *mut JoinTables) = views_grav::capture_viewm(Tables(t));
        fn join_admit_viewm(s: *const JoinTables, mine: *const JoinTables) =
            views_grav::admit_viewm(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_capture_viewf(t: *mut JoinTables) = views_grav::capture_viewf(Tables(t));
        fn join_capture_evq_census(now: f64) = capture_census(now);
        fn join_capture_grav(t: *mut JoinTables) = views_grav::capture_grav(Tables(t));
        fn join_admit_pbnk(s: *const JoinTables, mine: *const JoinTables) =
            flight_models::admit_pbnk(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_agcb(s: *const JoinTables, mine: *const JoinTables) =
            flight_models::admit_agcb(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_ares(s: *const JoinTables, mine: *const JoinTables) =
            flight_models::admit_ares(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_agtt(s: *const JoinTables, mine: *const JoinTables) =
            flight_models::admit_agtt(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_admit_ldc(s: *const JoinTables, mine: *const JoinTables) =
            flight_models::admit_ldc(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_splme_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::entry_order);
        fn join_splm_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::model_order);
        fn join_splmseg_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::spline_order);
        fn join_flight_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::flight_order);
        fn join_spline_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::spline_order);
        fn join_bupd_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::build_order);
        fn join_ldc_cmp(a: *const void, b: *const void) -> c_int =
            order(a, b, flight_models::drift_order);
        fn join_splm_deque(place: *const u8, out: *mut usize, cap: u32, n: &mut u32) -> c_int =
            deque_out(place, out, cap, n);
        fn join_capture_splm(t: *mut JoinTables, model: *const u8, portable: u64) -> c_int =
            flag(flight_models::capture_splm(Tables(t), at(model), portable));
        fn join_capture_flight(t: *mut JoinTables, controller: *const u8, runtime: u64, portable: u64,
                fcap: &mut u32, scap: &mut u32, acap: &mut u32, rcap: &mut u32, pcap: &mut u32,
                stcap: &mut u32, stpcap: &mut u32, socap: &mut u32) -> c_int =
            flag(flight_models::capture_flight(Tables(t), at(controller), runtime, portable,
                flight_models::Caps { flight: fcap, spline: scap, agent: acap, route: rcap, param: pcap,
                                      steer: stcap, points: stpcap, solver: socap }));
        fn join_bupd_class(vtable: usize) -> c_int = flag(build_parent(vtable));
        fn join_capture_ldc(t: *mut JoinTables) = flight_models::capture_ldc(Tables(t));
        fn join_ares_write(agent: Address, r: &AresRecord, mine: *const JoinTables, sel: u32) -> c_int =
            flight_models::write_results(agent, r, Tables(mine.cast_mut()), sel);
        // part 39
        fn join_ks_has(controller: *const u8) -> c_int = flag(keep_stamps::listed(at(controller)));
        #[hook] fn join_pcf_hook(object: *mut void, view: u32, flags: *const u32) =
            keep_stamps::propagate(at(object.cast()), view, at(flags.cast()));
        fn jcw_begin() = pool::begin();
        fn jcw_mark(name: CText) = pool::mark_name(name);
        fn join_bupd_class_once(vtable: usize) -> c_int = flag(walk::build_class(vtable));
        fn join_capture_objects(t: *mut JoinTables, now: f64) -> c_int = flag(walk::objects(Tables(t), now));
        fn jcw_bullets(t: *mut JoinTables) = batch_bullets(Tables(t));
        fn jcw_evq_census(t: *mut JoinTables) = { let _ = t; capture_census(capture_now.get()); };
        fn jcw_drain() = pool::drain();
        fn jcw_thread(arg: *mut void) -> c_ulong = { pool::worker(at(arg.cast())); 0 };
        fn jcw_pool_make() = pool::make();
        fn jcw_start(t: *mut JoinTables) = pool::start(Tables(t));
        fn jcw_finish() = pool::finish();
        fn join_capture_world(t: *mut JoinTables, now: f64) -> c_int = flag(pool::world(Tables(t), now));
        // Steering helpers and undock admission.
        fn join_steer_bytes(r: *const SteerRange, n: c_uint) -> c_uint = steer_bytes(table(r, n));
        fn join_steer_class_of(vtable: u32) -> c_int = class_index(vtable).map_or(-1, |i| i as c_int);
        fn join_steer_zero(p: *const u8, n: usize) -> c_int = flag(shapes_flight::zero(slice(p, n)));
        fn join_admit_undk(s: *const JoinTables, mine: *const JoinTables) =
            ss::admit_undk(Tables(s.cast_mut()), Tables(mine.cast_mut()));
        fn join_srcs_hash(p: usize, cap: u32) -> u32 = listener_sources::listener_hash(p, cap);
        fn join_srcs_set_add(s: &mut SrcsSet, p: usize) -> c_int = listener_sources::set_add(s, p).map_or(-1, flag);
        fn join_srcs_revalue(kind: c_uint, l: Address, from: Address, to: Address) -> c_uint =
            listener_sources::revalue(kind, l, from, to);
        fn join_t1x_add(runtime: u64, portable: u64) = agent_state::t1x_add(runtime, portable);
        fn join_t1x_row(i: c_uint) -> CText = agent_state::t1x_row(i);
        fn join_t1_reset() = agent_state::reset_probe();
        fn join_t1_add(runtime: u64, target: *const u8) -> c_int =
            agent_state::t1_add(runtime, slice(target, agent_state::TARGET_BYTES));
        fn join_t1_arm(tick: u64) = agent_state::arm_probe(tick);
        fn join_mapped_os(q: u64) -> c_int = flag(solver_capture::mapped(q, false));
        fn join_mapped_private_os(q: u64) -> c_int = flag(solver_capture::mapped(q, true));
        fn join_low_heap_on() -> c_int = solver_capture::low_heap_on();
        fn join_jobe_switch() -> *mut Volatile<u8> = jobe_switch().as_c().cast();
        fn join_evq_at(at: u32) -> Address = evq_at(at);
        fn join_hwcf_pins() -> c_int = flag(hn::highway_pins());
        fn join_smov_pins() -> c_int = flag(static_movement::movement_pins());
        fn join_world_begin_row(rows: &mut c_uint) -> c_int = flag(admit::begin_row(rows));
        // admit/nav.h: the byte writer every admission section and the job admission (join/jobs.h) use
        fn join_poke(at: usize, want: *const void, n: usize) -> c_int = poke_bytes(at, want.cast(), n);
    }
    imports {
        fn avdc_store_c(i: c_uint, key: u64, time: u64, hash: u64, contacts: u32, kind: u32) =
            "join_avdc_store(i, key, time, hash, contacts, kind)";
        // the JOIN_AVDC_DOCK / _CONT rows (avoidance.h, both builds)
        fn avdc_contact_note_c(c: u32, named: u64, entry: *const u8) = "join_avdc_contact_note(c, named, entry)";
        fn avdc_dock_sample_c(model: Address, key: u64, contacts: u32) =
            "join_avdc_dock_sample(model, key, contacts)";
        fn avdc_docks_clear_c() = "join_avdc_ndocks = 0";
        fn dq_start_c(tick: u64, mine: *const JoinTables) = "join_dq_start(tick, mine)";
        fn avdc_report_c(tick: u64, phase: *const c_char, items: c_uint, models: c_uint) =
            "join_avdc_report(tick, phase, items, models)";
        fn sjob_test_sites_c(lock: &mut Address, list: &mut Address, release: &mut Address) -> c_int =
            "(join_sjob_release_test ? (*lock = (unsigned char *)join_sjob_lock_test, *list = join_sjob_list_test, *release = (unsigned char *)(void *)join_sjob_release_test, 1) : 0)";
        // admit/ (cx-scripts)
        fn world_session_c() -> *mut JoinTables = "&join_rx.t";
        fn pk_attn_on_c() -> c_int = "pjoin_pk_attn_on";
        fn pk_attn_based_c() -> c_int = "join_rx.based";
        fn count_pk_attn_c(index: u32) = "++pjoin_pk_attn_count[index]";
        fn world_strict_c() -> c_int = "join_rx.mode == JOIN_STRICT";
        fn with_world_ids_c(s: *mut JoinTables, strict: c_int,
            apply: Option<extern "C" fn(*mut JoinTables, *mut JoinTables, c_int) -> c_int>) -> c_int =
            "apply(s, &(join_tables){0}, strict)";
        fn world_ids_failed_c() -> c_int = "join_fail_rx(JOIN_WHY_CAPTURE, \"world:ids\")";
        fn world_mismatch_c(detail: *const c_char) -> c_int = "join_fail_rx(JOIN_WHY_MISMATCH, detail)";
        fn world_health_count_c(t: *mut JoinTables) -> u32 = "t->nhealth";
        fn world_health_c(t: *mut JoinTables, i: u32) -> *const HealthRecord = "&t->health[i]";
        fn world_pose_count_c(t: *mut JoinTables) -> u32 = "t->npose";
        fn world_pose_c(t: *mut JoinTables, i: u32) -> *const PoseRecord = "&t->pose[i]";
        fn world_flight_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_flight(s, mine)";
        fn world_agent_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_agent(s, mine)";
        fn world_route_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_route(s, mine)";
        fn world_param_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_param(s, mine)";
        fn world_dock_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_dock(s, mine)";
        fn world_steer_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_steer(s, mine)";
        fn world_solver_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_solver(s, mine)";
        fn world_pcsv_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_pcsv(s, mine)";
        fn world_splm_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_splm(s, mine)";
        fn world_evqt_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_evqt(s, mine)";
        fn world_undk_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_undk_in_line(s, mine)";
        fn world_grav_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_grav(s, mine)";
        fn world_has_anit_c() -> c_int = "JOIN_WORLD_HAS_ANIT";
        fn world_watch_n_c() -> c_uint = "join_watch.n";
        fn world_watch_runtime_c(s: *mut JoinTables, mine: *mut JoinTables, i: c_uint) =
            "join_watch.runtime[i] = join_watch_runtime(s, mine, join_watch.portable[i])";
        fn world_watch_dump_c(side: c_int, tick: u64) = "join_watch_dump((char)side, tick)";
        fn world_attention_c(at: usize, s: *mut JoinTables, i: u32, rel: usize) -> c_int =
            "join_poke(at, &s->viewf[i].attention[rel], 4)";
        fn world_census_c(now: f64) =
            "join_evq_census(now, &join_rx.evq_sources, &join_rx.evq_events, &join_rx.evq_due, &join_rx.evq_fault, join_rx.evq_top, sizeof(join_rx.evq_top))";
        fn world_jobe_count_c(t: *mut JoinTables) -> u32 = "t->njobe";
        fn world_jobe_c(t: *mut JoinTables) -> *const JobeRecord = "&t->jobe[0]";
        fn world_job_last_c(last: u64) = "join_rx.jobe_prev_last = last";
        fn world_job_len_c(len: u32) = "join_rx.jobe_prev_len = len";
        fn world_assign_c(at: Address, s: *mut JoinTables) -> c_int =
            "join_jobe_assign(at, s->jobe[0].cursor, s->jobe[0].len) != NULL";
        fn world_noct_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_noct(s, mine)";
        fn world_motion_keep_c(s: *const JoinTables, mine: *const JoinTables) = "join_motion_keep(s, mine)";
        fn world_body_place_c(s: *const JoinTables, mine: *const JoinTables) = "join_body_place(s, mine)";
        fn world_shape_hold_c(s: *const JoinTables) = "join_shape_hold_admit(s)";
        fn world_body_c(s: *const JoinTables, mine: *const JoinTables) = "join_admit_body(s, mine)";
        fn world_bupd_count_c(t: *mut JoinTables) -> u32 = "t->nbupd";
        fn world_bupd_c(t: *mut JoinTables, i: u32) -> *const BupdRecord = "&t->bupd[i]";
        fn count_health_missing_c() = "++join_rx.health_missing";
        fn count_health_shape_c() = "++join_rx.health_shape";
        fn count_health_hull_fixed_c() = "++join_rx.health_hull_fixed";
        fn count_health_shield_fixed_c() = "++join_rx.health_shield_fixed";
        fn count_health_applied_c() = "++join_rx.health_applied";
        fn count_health_conflict_c() = "++join_rx.health_conflict";
        fn count_pose_missing_c() = "++join_rx.pose_missing";
        fn count_pose_shape_c() = "++join_rx.pose_shape";
        fn count_pose_fixed_c() = "++join_rx.pose_fixed";
        fn count_pose_applied_c() = "++join_rx.pose_applied";
        fn count_gravd_missing_c() = "++join_rx.gravd_missing";
        fn count_gravd_unmapped_c() = "++join_rx.gravd_unmapped";
        fn count_gravd_equal_c() = "++join_rx.gravd_equal";
        fn count_gravd_fixed_c() = "++join_rx.gravd_fixed";
        fn count_viewf_missing_c() = "++join_rx.viewf_missing";
        fn count_viewf_inflight_c() = "++join_rx.viewf_inflight";
        fn count_viewf_attention_c() = "++join_rx.viewf_attention";
        fn count_viewf_equal_c() = "++join_rx.viewf_equal";
        fn count_viewf_written_c() = "++join_rx.viewf_written";
        fn count_jobe_missing_c() = "++join_rx.jobe_missing";
        fn count_jobe_applied_c() = "++join_rx.jobe_applied";

        // The strict checks sample these in section order after releasing the local tables.
        fn rx_health_missing() -> u64 = "join_rx.health_missing";
        fn rx_health_shape() -> u64 = "join_rx.health_shape";
        fn rx_health_conflict() -> u64 = "join_rx.health_conflict";
        fn rx_pose_missing() -> u64 = "join_rx.pose_missing";
        fn rx_pose_shape() -> u64 = "join_rx.pose_shape";
        fn rx_shield_missing() -> u64 = "join_rx.shield_missing";
        fn rx_shield_shape() -> u64 = "join_rx.shield_shape";
        fn rx_shield_conflict() -> u64 = "join_rx.shield_conflict";
        fn rx_shield_mods() -> u64 = "join_rx.shield_mods";
        fn rx_nav_missing() -> u64 = "join_rx.nav_missing";
        fn rx_nav_shape() -> u64 = "join_rx.nav_shape";
        fn rx_nav_unmapped() -> u64 = "join_rx.nav_unmapped";
        fn rx_attn_missing() -> u64 = "join_rx.attn_missing";
        fn rx_attn_shape() -> u64 = "join_rx.attn_shape";
        fn rx_keys_unarmed() -> u64 = "join_rx.keys_unarmed";
        fn rx_keys_actor() -> u64 = "join_rx.keys_actor";
        fn rx_keys_full() -> u64 = "join_rx.keys_full";
        fn rx_created_extra() -> u64 = "join_rx.created_extra";
        fn rx_region_missing() -> u64 = "join_rx.region_missing";
        fn rx_region_shape() -> u64 = "join_rx.region_shape";
        fn rx_path_missing() -> u64 = "join_rx.path_missing";
        fn rx_path_local() -> u64 = "join_rx.path_local";
        fn rx_path_extra() -> u64 = "join_rx.path_extra";
        fn rx_path_shape() -> u64 = "join_rx.path_shape";
        fn rx_flight_missing() -> u64 = "join_rx.flight_missing";
        fn rx_flight_kind() -> u64 = "join_rx.flight_kind";
        fn rx_flight_other() -> u64 = "join_rx.flight_other";
        fn rx_flight_shape() -> u64 = "join_rx.flight_shape";
        fn rx_flight_alloc() -> u64 = "join_rx.flight_alloc";
        fn rx_flight_word() -> u64 = "join_rx.flight_word";
        fn rx_agent_missing() -> u64 = "join_rx.agent_missing";
        fn rx_agent_shape() -> u64 = "join_rx.agent_shape";
        fn rx_agent_state() -> u64 = "join_rx.agent_state";
        fn rx_route_missing() -> u64 = "join_rx.route_missing";
        fn rx_route_other() -> u64 = "join_rx.route_other";
        fn rx_route_unmapped() -> u64 = "join_rx.route_unmapped";
        fn rx_route_shape() -> u64 = "join_rx.route_shape";
        fn rx_param_missing() -> u64 = "join_rx.param_missing";
        fn rx_param_shape() -> u64 = "join_rx.param_shape";
        fn rx_param_unmapped() -> u64 = "join_rx.param_unmapped";
        fn rx_dock_missing() -> u64 = "join_rx.dock_missing";
        fn rx_dock_kind() -> u64 = "join_rx.dock_kind";
        fn rx_dock_shape() -> u64 = "join_rx.dock_shape";
        fn rx_steer_missing() -> u64 = "join_rx.steer_missing";
        fn rx_steer_kind() -> u64 = "join_rx.steer_kind";
        fn rx_steer_shape() -> u64 = "join_rx.steer_shape";
        fn rx_steer_unmapped() -> u64 = "join_rx.steer_unmapped";
        fn rx_steer_other() -> u64 = "join_rx.steer_other";
        fn rx_steer_job() -> u64 = "join_rx.steer_job";
        fn rx_solver_missing() -> u64 = "join_rx.solver_missing";
        fn rx_solver_shape() -> u64 = "join_rx.solver_shape";
        fn rx_solver_kind() -> u64 = "join_rx.solver_kind";
        fn rx_grav_missing() -> u64 = "join_rx.grav_missing";
        fn rx_grav_kind() -> u64 = "join_rx.grav_kind";
        fn rx_grav_shape() -> u64 = "join_rx.grav_shape";
        fn rx_gravs_missing() -> u64 = "join_rx.gravs_missing";
        fn rx_splm_missing() -> u64 = "join_rx.splm_missing";
        fn rx_splm_kind() -> u64 = "join_rx.splm_kind";
        fn rx_splm_shape() -> u64 = "join_rx.splm_shape";
        fn rx_splm_alloc() -> u64 = "join_rx.splm_alloc";
        fn rx_splm_other() -> u64 = "join_rx.splm_other";
        fn rx_gravq_busy() -> u64 = "join_rx.gravq_busy";
        fn rx_gravq_alloc() -> u64 = "join_rx.gravq_alloc";
        fn rx_gravq_unmapped() -> u64 = "join_rx.gravq_unmapped";
        fn rx_gravq_other() -> u64 = "join_rx.gravq_other";
        // admit/ (cx-join3)
        fn anit_evqt_c(t: *mut JoinTables) -> *const EvqtRecord = "t->evqt";
        fn anit_portable_c(source: Address) -> u64 = "join_srcs_portable(source)";
        fn anit_remove_c(source: Address, kind: c_int, before: f64) = "join_evqt_remove(source, kind, before)";
        fn anit_drop_c(source: Address, listener: Address) = "join_srcs_drop(source, listener)";
        fn anit_register_c(source: Address, kind: u32, listener: Address) -> c_int =
            "join_srcs_register(source, kind, listener)";
        fn anit_alloc_c(bytes: usize) -> Address = "join_fobj_alloc(bytes)";
        fn anit_post_c(source: Address, event: Address, time: f64) = "join_evqt_post(source, event, time, 1)";
        fn local_event_push_c(list: &mut *mut EvqtRecord, n: &mut u32, cap: &mut u32, r: &EvqtRecord) -> c_int =
            "JOIN_PUSH(*list, *n, *cap, *r)";
        fn crash_note_write_c(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
        fn viewf_free_c() = "free(join_viewf_keep)";
        fn viewf_clear_c() = "join_viewf_keep = NULL";
        fn viewf_push_c(o: Address) -> c_int =
            "JOIN_PUSH(join_viewf_keep, join_viewf_nkeep, join_viewf_keep_cap, o)";
        fn viewf_sort_c() = "qsort(join_viewf_keep, join_viewf_nkeep, sizeof(*join_viewf_keep), join_viewf_ptr_cmp)";
        fn viewf_at_c(i: u32) -> Address = "join_viewf_keep[i]";
        fn watch_live_c(o: Address) -> Address = "join_watch_live(o)";
        fn hist_rel_c(i: c_uint) -> u32 = "join_viewf_hist[i].rel";
        fn hist_have_c(i: c_uint) -> u32 = "join_viewf_hist[i].have";
        fn hist_want_c(i: c_uint) -> u32 = "join_viewf_hist[i].want";
        fn hist_n_c(i: c_uint) -> u64 = "join_viewf_hist[i].n";
        fn hist_add_c(i: c_uint) = "++join_viewf_hist[i].n";
        fn hist_set_rel_c(i: c_uint, rel: u32) = "join_viewf_hist[i].rel = rel";
        fn hist_set_have_c(i: c_uint, have: u32) = "join_viewf_hist[i].have = have";
        fn hist_set_want_c(i: c_uint, want: u32) = "join_viewf_hist[i].want = want";
        fn hist_first_c() = "join_viewf_hist[join_viewf_hist_n++].n = 1";
        fn admission_note_c(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
        fn view_child_c(t: *mut JoinTables, i: usize) -> u64 = "t->viewkc[i].child";
        fn view_child_at_c(i: usize) -> u64 = "join_grav_ids[i]";
        fn view_want_c(i: u32, want: usize) = "join_viewk_want[i] = want";
        fn view_poke_c(dst: usize, i: u32) = "join_poke(dst, &join_viewk_want[i], 8)";
        fn stamp_hz_c(t: *mut JoinTables) -> u32 = "t->gate.tick_hz";
        fn stamp_tick_c(t: *mut JoinTables) -> u64 = "t->gate.tick";
        fn ks_tick_c(tick: i64) = "InterlockedExchange64(&join_ks_tick, tick)";
        fn ks_reset_seen_c() = "InterlockedExchange64(&join_ks_seen, 0)";
        fn ks_reset_kept_c() = "InterlockedExchange64(&join_ks_kept, 0)";
        fn ks_append_c(controller: Address) = "join_ks_controller[join_ks_n++] = controller";
        fn ks_sort_c() = "qsort(join_ks_controller, join_ks_n, sizeof(join_ks_controller[0]), join_ks_ptr_cmp)";
        fn ks_install_c() -> c_int = "join_pcf_install()";
        fn with_bullets_c(s: *mut JoinTables, apply: Option<extern "C" fn(*mut JoinTables, *mut JoinTables)>) =
            "apply(s, &(join_tables){0})";
        fn bullet_count_c(t: *mut JoinTables) -> u32 = "t->nbullet";
        fn bullets_c(t: *mut JoinTables) -> *const BulletRecord = "t->bullet";
        fn free_unused_c() = "free(NULL)";
        fn free_bullets_c(t: *mut JoinTables) = "free(t->bullet)";
        fn count_viewk_missing_c() = "++join_rx.viewk_missing";
        fn count_viewk_unmapped_c() = "++join_rx.viewk_unmapped";
        fn count_viewk_superset_c() = "++join_rx.viewk_superset";
        fn count_viewk_equal_c() = "++join_rx.viewk_equal";
        fn count_viewk_children_c() = "++join_rx.viewk_children";
        fn count_viewk_flags_c() = "++join_rx.viewk_flags";
        fn attn_high_id_c(i: c_uint, key: u64) = "join_attn_high_ids[i].portable = key";
        fn attn_high_was_c(i: c_uint, level: u32) = "join_attn_high_ids[i].from = level";
        fn attn_high_now_c(i: c_uint, level: u32) = "join_attn_high_ids[i].to = level";
        fn attn_post_c() -> c_long = "InterlockedCompareExchange(&join_attn_post_on, 0, 0)";
        fn attn_post_swap_native_c(on: c_int) -> c_int = "join_attn_post_swap_native(on)";
        fn attn_post_set_c(on: c_long) = "InterlockedExchange(&join_attn_post_on, on)";
        fn attn_posted_reset_c() = "InterlockedExchange64(&join_attn_set_posted, 0)";
        fn attn_due_count_c() -> u64 = "join_attn_events_drop(1, NULL)";
        fn attn_drop_c() -> u64 = "join_attn_events_drop(0, &join_attn_set_kept)";
        fn attn_due_c(i: c_uint, n: u64) = "join_attn_set_due[i] = n";
        fn attn_classes_c(vt: usize) -> c_uint = "world_class_flags(vt)";
        fn next_attn_row_c() -> *mut c_char = "join_rx.rows[join_rx.nrows++]";
        fn count_attn_missing_c() = "++join_rx.attn_missing";
        fn count_attn_shape_c() = "++join_rx.attn_shape";
        fn count_attn_level_fixed_c() = "++join_rx.attn_level_fixed";
        fn count_attn_due_fixed_c() = "++join_rx.attn_due_fixed";
        fn count_attn_applied_c() = "++join_rx.attn_applied";
        // admit/ (cx-join2)
        fn radar_contact_c(t: *mut JoinTables, i: u32) -> *const GravcRecord = "&t->gravc[i]";
        fn radar_jobs_c(t: *mut JoinTables) = "join_admit_jobs(t)";
        fn radar_generators_c(t: *mut JoinTables) = "join_admit_jobg(t)";
        fn radar_unit_c(t: *mut JoinTables) -> *const GravRecord = "t->grav";
        fn radar_unit_count_c(t: *mut JoinTables) -> u32 = "t->ngrav";
        fn radar_source_c(t: *mut JoinTables) -> *const GravsRecord = "t->gravs";
        fn radar_source_count_c(t: *mut JoinTables) -> u32 = "t->ngravs";
        fn radar_post_c(t: *mut JoinTables) -> *const GravqRecord = "t->gravq";
        fn radar_post_count_c(t: *mut JoinTables) -> u32 = "t->ngravq";
        fn radar_shot_c(t: *mut JoinTables) -> *const ShootRecord = "t->shoot";
        fn radar_cache_c(t: *mut JoinTables) -> *const NavcRecord = "t->navc";
        fn radar_flags_c(t: *mut JoinTables) -> *const LivefRecord = "t->livef";
        fn radar_attack_c(t: *mut JoinTables) -> *const AttkRecord = "t->attk";
        fn radar_output_c() -> *mut u64 = "join_grav_out";
        fn sort_radar_ids_c(ids: *mut u64, n: usize) = "qsort(ids, n, sizeof(*ids), join_u64_cmp)";
        fn radar_alloc_c(bytes: usize) -> Address = "join_flight_alloc(bytes)";
        fn first_move_c(id: u64) -> c_int = "gdl_first_move(id)";
        fn radar_worker_c() -> Address = "ai_sched_worker";
        fn radar_armed_c() -> c_int = "ai_sched_armed";
        fn radar_admitted_c() -> c_int = "ai_sched_admitted";
        fn radar_slot_c() -> c_int = "ai_sched_slot != NULL";
        fn radar_enter_c(lock: Address) = "EnterCriticalSection((CRITICAL_SECTION *)lock)";
        fn radar_leave_c(lock: Address) = "LeaveCriticalSection((CRITICAL_SECTION *)lock)";
        fn radar_frame_ok_c() -> c_int = "ai_sched_frame_ok()";
        fn radar_read_slot_c(now: &mut u64) -> c_int = "read_local((const void *)ai_sched_slot, now, 8)";
        fn radar_list_c(w: Address, n: &mut u64) -> c_int = "ai_sched_list(w, n)";
        fn radar_leave_out_c(n: u32) -> c_int = "ai_sched_leave_out(join_grav_out, n)";
        fn radar_set_slot_c(cursor: u64) = "*ai_sched_slot = cursor";
        fn radar_cursor_c(cursor: u64) = "ai_sched_cursor = cursor";
        fn radar_count_set_c(n: u64) = "ai_sched_count = n";
        fn radar_count_c() -> u64 = "ai_sched_count";
        fn radar_pending_clear_c() = "ai_sched_pending = 0";
        fn radar_latched_c(on: c_int) = "ai_sched_latched = on";
        fn same_shot_c(own: &ShootRecord, want: &ShootRecord) -> c_int = "!memcmp(own, want, sizeof(*own))";
        fn shoot_late_push_c(id: u64, vt: u32) =
            "(void)JOIN_PUSH(join_shoot_late, join_shoot_nlate, join_shoot_latecap, ((join_shoot_late_rec){id, vt}))";
        fn poke_spec_c(at: usize, entry: &SpecEntry) -> c_int = "join_poke(at, entry, sizeof(*entry))";
        fn grav_contacts_c(n: u64) = "join_rx.grav_contacts += n";
        fn gravs_cursor_c(status: u64) = "join_rx.gravs_cursor = status";
        fn gravq_had_c(n: u64) = "join_rx.gravq_had = n";
        fn grav_shape_c() = "++join_rx.grav_shape";
        fn grav_missing_c() = "++join_rx.grav_missing";
        fn grav_created_c() = "++join_rx.grav_created";
        fn grav_kind_c() = "++join_rx.grav_kind";
        fn grav_unmapped_c() = "++join_rx.grav_unmapped";
        fn grav_dead_c() = "++join_rx.grav_dead";
        fn grav_buffers_c() = "++join_rx.grav_buffers";
        fn grav_applied_c() = "++join_rx.grav_applied";
        fn grav_fixed_c() = "++join_rx.grav_fixed";
        fn gravs_missing_c() = "++join_rx.gravs_missing";
        fn gravs_lists_c() = "++join_rx.gravs_lists";
        fn gravs_sectors_c() = "++join_rx.gravs_sectors";
        fn gravn_missing_c() = "++join_rx.gravn_missing";
        fn gravn_unfound_c() = "++join_rx.gravn_unfound";
        fn gravn_groups_c() = "++join_rx.gravn_groups";
        fn gravn_fixed_c() = "++join_rx.gravn_fixed";
        fn viewp_missing_c() = "++join_rx.viewp_missing";
        fn viewp_equal_c() = "++join_rx.viewp_equal";
        fn viewp_written_c() = "++join_rx.viewp_written";
        fn shoot_missing_c() = "++join_rx.shoot_missing";
        fn shoot_time_c() = "++join_rx.shoot_time";
        fn shoot_far_c() = "++join_rx.shoot_far";
        fn shoot_class_c() = "++join_rx.shoot_class";
        fn shoot_equal_c() = "++join_rx.shoot_equal";
        fn shoot_written_c() = "++join_rx.shoot_written";
        fn navc_missing_c() = "++join_rx.navc_missing";
        fn navc_written_c() = "++join_rx.navc_written";
        fn navc_equal_c() = "++join_rx.navc_equal";
        fn spec_added_c() = "++join_rx.spec_added";
        fn spec_missing_c() = "++join_rx.spec_missing";
        fn spec_conflict_c() = "++join_rx.spec_conflict";
        fn spec_written_c() = "++join_rx.spec_written";
        fn spec_equal_c() = "++join_rx.spec_equal";
        fn spec_extra_c() = "++join_rx.spec_extra";
        fn livef_missing_c() = "++join_rx.livef_missing";
        fn livef_equal_c() = "++join_rx.livef_equal";
        fn livef_written_c() = "++join_rx.livef_written";
        fn attk_missing_c() = "++join_rx.attk_missing";
        fn attk_conflict_c() = "++join_rx.attk_conflict";
        fn attk_far_c() = "++join_rx.attk_far";
        fn attk_written_c() = "++join_rx.attk_written";
        fn attk_equal_c() = "++join_rx.attk_equal";
        fn gravp_missing_c() = "++join_rx.gravp_missing";
        fn gravp_extra_c() = "++join_rx.gravp_extra";
        fn gravp_absent_c() = "++join_rx.gravp_absent";
        fn gravp_equal_c() = "++join_rx.gravp_equal";
        fn gravp_fixed_c() = "++join_rx.gravp_fixed";
        fn gravq_busy_c() = "++join_rx.gravq_busy";
        fn gravq_other_c() = "++join_rx.gravq_other";
        fn gravq_unmapped_c() = "++join_rx.gravq_unmapped";
        fn gravq_alloc_c() = "++join_rx.gravq_alloc";
        fn gravq_posted_c() = "++join_rx.gravq_posted";

        // admit/ (cx-join)
        fn solver_prepare_c(agent: Address) -> Address = "join_solver_prepare(agent)";
        fn solver_buffer_c() -> *mut u8 = "join_solver_buffer";
        fn pcsv_reset_c() = "join_pcsv_written = join_pcsv_equal = join_pcsv_missing = join_pcsv_shape = 0";
        fn pcsv_on_c() -> c_int = "join_pcsv_on";
        fn pcsv_missing_c() = "++join_pcsv_missing";
        fn pcsv_shape_c() = "++join_pcsv_shape";
        fn pcsv_written_c() = "++join_pcsv_written";
        fn pcsv_equal_c() = "++join_pcsv_equal";
        fn splm_deque_c(place: Address, blocks: *mut usize, cap: u32, n: &mut u32) -> c_int =
            "join_splm_deque(place, blocks, cap, n)";
        fn evqt_remove_c(source: Address, id: c_int, before: f64) = "join_evqt_remove(source, id, before)";
        fn evqt_post_c(source: Address, event: Address, time: f64, immediate: c_char) =
            "join_evqt_post(source, event, time, immediate)";
        fn evqt_alloc_c() = "++join_rx.evqt_alloc";
        fn evqt_missing_c() = "++join_rx.evqt_missing";
        fn evqt_other_c() = "++join_rx.evqt_other";
        fn evqt_posted_c() = "++join_rx.evqt_posted";
        fn evqt_removed_c() = "++join_rx.evqt_removed";
        fn solver_applied_c() = "++join_rx.solver_applied";
        fn solver_created_c() = "++join_rx.solver_created";
        fn solver_fixed_c() = "++join_rx.solver_fixed";
        fn solver_heap_c() = "++join_rx.solver_heap";
        fn solver_kind_c() = "++join_rx.solver_kind";
        fn solver_missing_c() = "++join_rx.solver_missing";
        fn solver_shape_c() = "++join_rx.solver_shape";
        fn solver_unknown_c() = "++join_rx.solver_unknown";
        fn splm_alloc_c() = "++join_rx.splm_alloc";
        fn splm_applied_c() = "++join_rx.splm_applied";
        fn splm_entries_c() = "++join_rx.splm_entries";
        fn splm_fixed_c() = "++join_rx.splm_fixed";
        fn splm_kind_c() = "++join_rx.splm_kind";
        fn splm_missing_c() = "++join_rx.splm_missing";
        fn splm_other_c() = "++join_rx.splm_other";
        fn splm_shape_c() = "++join_rx.splm_shape";
        fn steer_applied_c() = "++join_rx.steer_applied";
        fn steer_fixed_c() = "++join_rx.steer_fixed";
        fn steer_job_c() = "++join_rx.steer_job";
        fn steer_kind_c() = "++join_rx.steer_kind";
        fn steer_missing_c() = "++join_rx.steer_missing";
        fn steer_other_c() = "++join_rx.steer_other";
        fn steer_class_reset_c() = "memset(join_steer_other_cls, 0, sizeof(join_steer_other_cls))";
        fn steer_class_key_c(i: u32) -> u32 = "join_steer_other_cls[i].vtable";
        fn steer_class_n_c(i: u32) -> u32 = "join_steer_other_cls[i].n";
        fn steer_class_inc_c(i: u32) = "++join_steer_other_cls[i].n";
        fn steer_class_start_c(i: u32, key: u32) =
            "(join_steer_other_cls[i].vtable = key, join_steer_other_cls[i].n = 1)";
        fn steer_rebuilt_c() = "++join_rx.steer_rebuilt";
        fn steer_shape_c() = "++join_rx.steer_shape";
        fn steer_unmapped_c() = "++join_rx.steer_unmapped";
        fn steer_count_c(t: *mut JoinTables) -> u32 = "t->nsteer";
        fn steer_c(t: *mut JoinTables) -> *const SteerRecord = "t->steer";
        fn steerpt_count_c(t: *mut JoinTables) -> u32 = "t->nsteerpt";
        fn steerpt_c(t: *mut JoinTables) -> *const RouteRecord = "t->steerpt";
        fn solver_count_c(t: *mut JoinTables) -> u32 = "t->nsolver";
        fn solver_c(t: *mut JoinTables) -> *const SolverRecord = "t->solver";
        fn pcsv_count_c(t: *mut JoinTables) -> u32 = "t->npcsv";
        fn pcsv_c(t: *mut JoinTables) -> *const SolverRecord = "t->pcsv";
        fn splm_count_c(t: *mut JoinTables) -> u32 = "t->nsplm";
        fn splm_c(t: *mut JoinTables) -> *const SplmRecord = "t->splm";
        fn splme_c(t: *mut JoinTables) -> *const SplmeRecord = "t->splme";
        fn splmseg_c(t: *mut JoinTables) -> *const SplineRecord = "t->splmseg";
        fn count_agent_field_c(f: u32) = "++join_rx.agent_field[f]";
        fn route_clear_c(vector: Address) = "join_route_clear(vector)";
        fn route_push_c(vector: Address, point: *const u8) = "join_route_push(vector, point)";
        fn param_read_c() = "++join_rx.param_read";
        fn param_write_c() = "++join_rx.param_write";
        fn param_own_c() = "++join_rx.param_own";
        fn agent_applied_c() = "++join_rx.agent_applied";
        fn agent_fixed_c() = "++join_rx.agent_fixed";
        fn agent_missing_c() = "++join_rx.agent_missing";
        fn agent_shape_c() = "++join_rx.agent_shape";
        fn agent_state_c() = "++join_rx.agent_state";
        fn dock_applied_c() = "++join_rx.dock_applied";
        fn dock_fixed_c() = "++join_rx.dock_fixed";
        fn dock_kind_c() = "++join_rx.dock_kind";
        fn dock_missing_c() = "++join_rx.dock_missing";
        fn dock_shape_c() = "++join_rx.dock_shape";
        fn flight_alloc_failure_c() = "++join_rx.flight_alloc";
        fn flight_applied_c() = "++join_rx.flight_applied";
        fn flight_fixed_c() = "++join_rx.flight_fixed";
        fn flight_kind_c() = "++join_rx.flight_kind";
        fn flight_missing_c() = "++join_rx.flight_missing";
        fn flight_other_c() = "++join_rx.flight_other";
        fn flight_shape_c() = "++join_rx.flight_shape";
        fn flight_spline_c() = "++join_rx.flight_spline";
        fn flight_word_c() = "++join_rx.flight_word";
        fn param_applied_c() = "++join_rx.param_applied";
        fn param_fixed_c() = "++join_rx.param_fixed";
        fn param_missing_c() = "++join_rx.param_missing";
        fn param_shape_c() = "++join_rx.param_shape";
        fn param_turn_c() = "++join_rx.param_turn";
        fn param_unmapped_c() = "++join_rx.param_unmapped";
        fn route_applied_c() = "++join_rx.route_applied";
        fn route_fixed_c() = "++join_rx.route_fixed";
        fn route_missing_c() = "++join_rx.route_missing";
        fn route_other_c() = "++join_rx.route_other";
        fn route_rebuilt_c() = "++join_rx.route_rebuilt";
        fn route_shape_c() = "++join_rx.route_shape";
        fn route_unmapped_c() = "++join_rx.route_unmapped";
        fn flight_count_c(t: *mut JoinTables) -> u32 = "t->nflight";
        fn flight_c(t: *mut JoinTables) -> *const FlightRecord = "t->flight";
        fn spline_count_c(t: *mut JoinTables) -> u32 = "t->nspline";
        fn spline_c(t: *mut JoinTables) -> *const SplineRecord = "t->spline";
        fn agent_count_c(t: *mut JoinTables) -> u32 = "t->nagent";
        fn agent_c(t: *mut JoinTables) -> *const AgentRecord = "t->agent";
        fn route_count_c(t: *mut JoinTables) -> u32 = "t->nroute";
        fn route_c(t: *mut JoinTables) -> *const RouteRecord = "t->route";
        fn param_count_c(t: *mut JoinTables) -> u32 = "t->nparam";
        fn param_c(t: *mut JoinTables) -> *const ParamRecord = "t->param";
        fn dock_count_c(t: *mut JoinTables) -> u32 = "t->ndock";
        fn dock_c(t: *mut JoinTables) -> *const DockRecord = "t->dock";
        fn identity_c(t: *mut JoinTables, i: u32) -> *const IdRecord = "&t->ids[i]";
        fn scratch_calloc_c(n: usize, size: usize) -> *mut void = "calloc(n, size)";
        fn scratch_grow_c(at: *mut void, bytes: usize) -> *mut void = "realloc(at, bytes)";
        fn scratch_free_c(at: *mut void) = "free(at)";
        fn fail_memory_c() -> c_int = "join_fail_rx(JOIN_WHY_CAPTURE, \"memory\")";
        fn attention_first_c(key: u64) -> c_int = "attention_all_first_call(key)";
        fn probe_first_c(key: u64) -> c_int = "nav_first_call(nav_probe_table, &nav_probe_count, key)";
        fn params_first_c(key: u64) -> c_int = "nav_first_call(nav_params_table, &nav_params_count, key)";
        fn fixture_configured_c() -> c_uint = "snapshot_configured";
        fn fixture_saved_c(a: c_uint) -> u64 = "snapshot_actors[a].saved";
        fn mark_nav_c(a: c_uint) = "nav_initialized[a] = 1";
        fn mark_attention_c(a: c_uint) = "attention_initialized[a] = 1";
        fn keys_applied_c(table: u32) = "++join_rx.keys_applied[table]";
        fn shield_count_c(t: *mut JoinTables) -> u32 = "t->nshield";
        fn shield_c(t: *mut JoinTables, i: u32) -> *const ShieldRecord = "&t->shield[i]";
        fn count_shield_shape_c() = "++join_rx.shield_shape";
        fn unmapped_c(runtime: u64) -> c_int = "join_unmapped_has(runtime)";
        fn extra_loaded_c(loaded: c_int) = "join_rx.created_extra_loaded += (uint64_t)loaded";
        fn region_count_c(t: *mut JoinTables) -> u32 = "t->nregion";
        fn region_c(t: *mut JoinTables, i: u32) -> *const RegionRecord = "&t->region[i]";
        fn parked_c() -> usize = "(uintptr_t)join_path_parked";
        fn join_fault_c() -> *const c_char = "join_fault";
        fn prime_c(manager: Address, why: *mut c_char, cap: usize) -> c_int = "join_path_prime(manager, why, cap)";
        fn release_semaphore_c(semaphore: Address, prior: &mut c_long) -> c_int =
            "ReleaseSemaphore(semaphore, 1, prior)";
        fn wait_signalled_c(object: Address, ms: u32) -> c_int =
            "WaitForSingleObject(object, ms) == WAIT_OBJECT_0";
        fn pending_sub_c(at: usize, n: u64) = "*(volatile uint64_t *)at -= n";
        fn path_shape_count_c() -> u64 = "join_rx.path_shape";
        fn path_strict_c() -> c_int = "join_rx.path_missing || join_rx.path_local || join_rx.path_extra";
        fn keys_actor_c() = "++join_rx.keys_actor";
        fn keys_unarmed_c() = "++join_rx.keys_unarmed";
        fn keys_full_c() = "++join_rx.keys_full";
        fn keys_known_c() = "++join_rx.keys_known";
        fn shield_missing_c() = "++join_rx.shield_missing";
        fn shield_fixed_c() = "++join_rx.shield_fixed";
        fn shield_mods_c() = "++join_rx.shield_mods";
        fn shield_applied_c() = "++join_rx.shield_applied";
        fn shield_conflict_c() = "++join_rx.shield_conflict";
        fn created_extra_c() = "++join_rx.created_extra";
        fn region_missing_c() = "++join_rx.region_missing";
        fn region_shape_c() = "++join_rx.region_shape";
        fn region_fixed_c() = "++join_rx.region_fixed";
        fn region_applied_c() = "++join_rx.region_applied";
        fn path_shape_c() = "++join_rx.path_shape";
        fn path_local_c() = "++join_rx.path_local";
        fn path_missing_c() = "++join_rx.path_missing";
        fn path_extra_c() = "++join_rx.path_extra";
        fn path_members_c() = "++join_rx.path_members";
        fn path_pending_c() = "++join_rx.path_pending";
        fn path_primed_c() = "++join_rx.path_primed";
        fn nrows_c() -> c_uint = "join_rx.nrows";
        fn add_row_c() = "++join_rx.nrows";
        fn nav_missing_c() = "++join_rx.nav_missing";
        fn nav_shape_c() = "++join_rx.nav_shape";
        fn nav_unmapped_c() = "++join_rx.nav_unmapped";
        fn nav_applied_c() = "++join_rx.nav_applied";
        fn nav_fixed_c() = "++join_rx.nav_fixed";
        fn version_c(t: *mut JoinTables) -> u32 = "t->version";
        fn package_flags_c(t: *mut JoinTables) -> u32 = "t->flags";
        fn capture_ids_c(t: *mut JoinTables) -> c_int = "join_capture_ids(t)";
        fn sort_ids_c(t: *mut JoinTables) = "qsort(t->ids, t->nids, sizeof(*t->ids), join_id_portable_cmp)";
        fn tables_free_c(t: *mut JoinTables) = "join_tables_free(t)";
        fn with_ids_c(s: *mut JoinTables, apply: Option<extern "C" fn(*mut JoinTables, *mut JoinTables)>) =
            "apply(s, &(join_tables){0})";
        fn push_hwcf_c(t: *mut JoinTables, cap: &mut u32, r: &HwcfRecord) -> c_int =
            "JOIN_PUSH(t->hwcf, t->nhwcf, *cap, *r)";
        fn sort_hwcf_c(t: *mut JoinTables) = "qsort(t->hwcf, t->nhwcf, sizeof(*t->hwcf), join_hwcf_cmp)";
        fn hwcf_count_c(t: *mut JoinTables) -> u32 = "t->nhwcf";
        fn hwcf_c(t: *mut JoinTables, i: u32) -> *const HwcfRecord = "&t->hwcf[i]";
        fn hwcf_why_c(why: *const c_char) = "(void)(join_hwcf_why = why)";
        fn hwcf_destroy_c(point: Address) = "(void)join_hwcf_fn.dtor(point, 0)";
        fn hwcf_construct_c(end: Address, fraction: f32, highway: Address) =
            "(void)join_hwcf_fn.ctor(end, fraction, highway)";
        fn hwcf_insert_c(vector: Address, end: Address, fraction: f32, highway: Address) =
            "(void)join_hwcf_fn.insert(vector, end, &fraction, &(void *){highway})";
        fn nav_c(t: *mut JoinTables, i: u32) -> *const NavRecord = "&t->nav[i]";
        fn nav_count_c(t: *mut JoinTables) -> u32 = "t->nnav";
        fn navt_c(t: *mut JoinTables) -> *const NavtRecord = "t->navt";
        fn navt_count_c(t: *mut JoinTables) -> u32 = "t->nnavt";
        fn count_nav_field_c(f: u32) = "++join_rx.nav_field[f]";
        fn admission_row_c() -> *mut c_char = "join_rx.rows[join_rx.nrows]";
        fn admission_capacity_c() -> usize = "sizeof(join_rx.rows[0])";
        fn reader_c() -> Option<extern "C" fn(*const void, *mut void, usize) -> c_int> = "join_read";
        fn canonical_vtable_c(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn shield_full_at_c(value: f64, changed: f64, maximum: f64, delay: f64, rate: f32, factor: f32, count: u64,
                            mods: *const f32, now: f64, full: &mut f64) -> c_int =
            "shield_full_at(value, changed, maximum, delay, rate, factor, count, mods, now, full)";
        fn context_key_c(e: *const JoinEngine, ctx: usize, owner: &mut u64, script: &mut u64) -> c_int =
            "({ join_ctx_rec k; unsigned f = 0; const int found = join_ctx_key(e, ctx, &k, &f); if (found) { *owner = k.owner; *script = k.script; } found; })";
        fn portable_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "join_key(runtime, klass)";
        fn jcw_count_c() -> c_uint = "jcw_n";
        fn jcw_us_c(i: c_uint) -> u64 = "jcw_us[i]";
        fn jcw_name_c(i: c_uint) -> *const c_char = "jcw_name[i]";
        fn nav_field_c(f: c_uint) -> u64 = "join_rx.nav_field[f]";
        fn agent_field_c(i: c_uint) -> u64 = "join_rx.agent_field[i]";
        fn attn_high_count_c() -> c_uint = "join_attn_high_n";
        fn attn_high_portable_c(i: c_uint) -> u64 = "join_attn_high_ids[i].portable";
        fn attn_high_from_c(i: c_uint) -> u32 = "join_attn_high_ids[i].from";
        fn attn_high_to_c(i: c_uint) -> u32 = "join_attn_high_ids[i].to";
        fn nav_take_c(object: Address, controller: Address, runtime: u64, n: &mut NavSnapshot,
                      why: &mut *const c_char) -> c_int =
            "world_nav_take(join_read, (uintptr_t)image, (uintptr_t)object, (uintptr_t)controller, runtime, n, why)";
        fn nav_resolve_c(n: &mut NavSnapshot) = "world_nav_resolve(n, join_nav_key)";
        fn keys_c(t: *mut JoinTables) -> *mut KeyRecord = "t->keys";
        fn key_count_c(t: *mut JoinTables) -> u32 = "t->nkeys";
        fn push_key_c(t: *mut JoinTables, cap: &mut u32, r: &KeyRecord) -> c_int =
            "JOIN_PUSH(t->keys, t->nkeys, *cap, *r)";
        fn path_c(t: *mut JoinTables) -> *const PathRecord = "t->path";
        fn path_count_c(t: *mut JoinTables) -> u32 = "t->npath";
        fn push_path_c(t: *mut JoinTables, cap: &mut u32, r: &PathRecord) -> c_int =
            "JOIN_PUSH(t->path, t->npath, *cap, *r)";
        fn push_region_c(t: *mut JoinTables, cap: &mut u32, r: &RegionRecord) -> c_int =
            "JOIN_PUSH(t->region, t->nregion, *cap, *r)";
        fn attention_all_armed_c() -> c_int = "attention_all_armed";
        fn attention_all_table_c() -> *const u64 = "attention_all_table";
        fn nav_probe_armed_c() -> c_int = "nav_probe_armed";
        fn nav_probe_table_c() -> *const u64 = "nav_probe_table";
        fn nav_params_armed_c() -> c_int = "nav_params_armed";
        fn nav_params_table_c() -> *const u64 = "nav_params_table";
        fn attention_initialized_c(a: u32) -> c_uint = "attention_initialized[a]";
        fn nav_initialized_c(a: u32) -> c_uint = "nav_initialized[a]";
        fn actor_id_c(a: u32) -> u64 = "actor_ids[a]";
        fn note_text_c(text: *const c_char) -> c_int = "join_note(\"%s\", text)";
        fn note_nav_why_c(portable: u64, why: *const c_char) -> c_int =
            "join_note(\"nav,id=%llx,why=%s\", (unsigned long long)portable, why)";
        fn note_nav_cursor_c(portable: u64, cursor: u32) -> c_int =
            "join_note(\"nav,id=%llx,why=cursor,cursor=%u\", (unsigned long long)portable, cursor)";
        fn note_nav_probe_c(portable: u64) -> c_int =
            "join_note(\"nav,id=%llx,why=probe\", (unsigned long long)portable)";
        fn note_keys_actor_c(actor: u32, nav: c_int) -> c_int =
            "join_note(\"keys,actor=%u,why=%s\", actor, nav ? \"nav\" : \"attention\")";
        fn note_keys_duplicate_c(table: u32, key: u64) -> c_int =
            "join_note(\"keys_duplicate,table=%u,key=%llx\", table, (unsigned long long)key)";
        fn note_ring_c(what: *const c_char, sentinel: usize, count: u64) -> c_int =
            "join_note(\"path,check=%s,sentinel=%llx,count=%llu\", what, JOIN_P(sentinel), (unsigned long long)count)";
        fn note_ring_head_c(what: *const c_char) -> c_int = "join_note(\"path,check=%s_head\", what)";
        fn note_ring_link_c(what: *const c_char, index: u64, node: usize) -> c_int =
            "join_note(\"path,check=%s_link,index=%llu,node=%llx\", what, (unsigned long long)index, JOIN_P(node))";
        fn note_ring_close_c(what: *const c_char, count: u64, end: usize) -> c_int =
            "join_note(\"path,check=%s_close,count=%llu,end=%llx\", what, (unsigned long long)count, JOIN_P(end))";
        fn note_path_vector_c(v: u32, next: u64) -> c_int =
            "join_note(\"path,check=vector,vector=%u,next=%llu\", v, (unsigned long long)next)";
        fn note_path_batch_c(v: u32, b: u32) -> c_int = "join_note(\"path,check=batch,vector=%u,batch=%u\", v, b)";
        fn note_more_vector_batch_c(v: u32, b: u32) = "join_note_more(\",vector=%u,batch=%u\", v, b)";
        fn note_path_cursor_c(v: u32, b: u32, cursor: usize) -> c_int =
            "join_note(\"path,check=cursor,vector=%u,batch=%u,cursor=%llx\", v, b, JOIN_P(cursor))";
        fn note_region_fields_c(portable: u64) -> c_int =
            "join_note(\"region,id=%llx,check=fields\", (unsigned long long)portable)";
        fn note_region_times_c(portable: u64, field: u32) -> c_int =
            "join_note(\"region,id=%llx,field=%u,check=times\", (unsigned long long)portable, field)";
        fn push_route_c(t: *mut JoinTables, cap: &mut u32, r: &RouteRecord) -> c_int =
            "JOIN_PUSH(t->route, t->nroute, *cap, *r)";
        fn push_param_c(t: *mut JoinTables, cap: &mut u32, r: &ParamRecord) -> c_int =
            "JOIN_PUSH(t->param, t->nparam, *cap, *r)";
        fn route_points_c() -> *mut RouteRecord = "join_route_points";
        fn push_steer_c(t: *mut JoinTables, cap: &mut u32, r: &SteerRecord) -> c_int =
            "JOIN_PUSH(t->steer, t->nsteer, *cap, *r)";
        fn push_steerpt_c(t: *mut JoinTables, cap: &mut u32, r: &RouteRecord) -> c_int =
            "JOIN_PUSH(t->steerpt, t->nsteerpt, *cap, *r)";
        fn push_undk_c(t: *mut JoinTables, r: &UndkRecord) -> c_int = "JOIN_PUSH(t->undk, t->nundk, join_undk_capn, *r)";
        fn steer_points_c() -> *mut RouteRecord = "join_steer_points";
        fn push_agcb_c(t: *mut JoinTables, r: &AgcbRecord) -> c_int = "JOIN_PUSH(t->agcb, t->nagcb, join_agcb_capn, *r)";
        fn add_flags_c(t: *mut JoinTables, bits: u32) = "t->flags |= bits";
        fn push_agtt_c(t: *mut JoinTables, r: &AgttRecord) -> c_int = "JOIN_PUSH(t->agtt, t->nagtt, join_agtt_capn, *r)";
        fn push_ares_c(t: *mut JoinTables, r: &AresRecord) -> c_int = "JOIN_PUSH(t->ares, t->nares, join_ares_capn, *r)";
        fn push_pend_c(t: *mut JoinTables, r: &PendRecord) -> c_int = "JOIN_PUSH(t->pend, t->npend, join_pend_capn, *r)";
        fn id_count_c(t: *mut JoinTables) -> u32 = "t->nids";
        fn id_runtime_c(t: *mut JoinTables, i: u32) -> u64 = "t->ids[i].runtime";
        fn id_portable_c(t: *mut JoinTables, i: u32) -> u64 = "t->ids[i].portable";
        fn pend_c(t: *mut JoinTables) -> *mut PendRecord = "t->pend";
        fn pend_count_c(t: *mut JoinTables) -> u32 = "t->npend";
        fn set_pend_count_c(t: *mut JoinTables, n: u32) = "t->npend = n";
        fn sort_pend_c(t: *mut JoinTables) = "qsort(t->pend, t->npend, sizeof(*t->pend), join_pend_cmp)";
        fn pend_capn_reset_c() = "join_pend_capn = 0";
        fn pend_on_c() -> c_int = "join_pend_on";
        fn pend_counts_c(written: u64, equal: u64, unposed: u64, missing: u64) =
            "(join_pend_written = written, join_pend_equal = equal, join_pend_unposed = unposed, join_pend_missing = missing)";
        fn read_selector_c() -> u32 = "join_read_selector()";
        fn t1_armed_c() -> c_int = "join_t1.armed";
        fn t1_tick_c() -> u64 = "join_t1.tick";
        fn t1_count_c() -> u32 = "join_t1.n";
        fn t1_runtime_c(i: u32) -> u64 = "join_t1.items[i].runtime";
        fn t1_target_c(i: u32) -> *const u8 = "join_t1.items[i].target";
        fn t1_add_counts_c(probed: u64, stepped: u64, newleg: u64, pending: u64, retarget: u64, missing: u64) =
            "(join_t1.probed += probed, join_t1.stepped += stepped, join_t1.newleg += newleg, join_t1.pending += pending, join_t1.retarget += retarget, join_t1.missing += missing)";
        fn t1_drop_c() = "(free(join_t1.items), join_t1.items = NULL, join_t1.n = join_t1.cap = 0, join_t1.armed = 0)";
        fn t1x_count_c() -> u32 = "join_t1x.n";
        fn t1x_runtime_c(i: u32) -> u64 = "join_t1x.runtime[i]";
        fn t1x_portable_c(i: u32) -> u64 = "join_t1x.portable[i]";
        fn t1x_next_row_c() -> *mut c_char = "join_t1x.rows[join_t1x.nrows++]";
        fn runtime_of_c(mine: *const JoinTables, portable: u64) -> u64 = "join_runtime_of(mine, portable)";
        fn image_at_c(rva: u64) -> usize = "(uintptr_t)X4P((uintptr_t)rva)";
        fn note_steer_c(portable: u64, check: *const c_char) -> c_int =
            "join_note(\"steer,id=%llx,check=%s\", (unsigned long long)portable, check)";
        fn note_steer_slot_c(portable: u64, check: *const c_char, slot: u32) -> c_int =
            "join_note(\"steer,id=%llx,check=%s,slot=%u\", (unsigned long long)portable, check, slot)";
        fn note_steer_point_c(portable: u64, index: u64) -> c_int =
            "join_note(\"steer,id=%llx,check=point,index=%llu\", (unsigned long long)portable, (unsigned long long)index)";
        fn note_route_c(portable: u64, check: *const c_char) -> c_int =
            "join_note(\"route,id=%llx,check=%s\", (unsigned long long)portable, check)";
        fn note_route_entry_c(portable: u64, list: u32, index: u64) -> c_int =
            "join_note(\"route,id=%llx,check=entry,list=%u,index=%llu\", (unsigned long long)portable, list, (unsigned long long)index)";
        fn note_param_selectors_c(portable: u64) -> c_int =
            "join_note(\"param,id=%llx,check=selectors\", (unsigned long long)portable)";
        fn note_param_role_c(portable: u64, role: *const c_char) -> c_int =
            "join_note(\"param,id=%llx,role=%s\", (unsigned long long)portable, role)";
        fn solver_scratch_c() -> *mut SolverRecord = "&join_solver_scratch";
        fn bullet_scratch_c() -> *mut BulletRecord = "&join_bullet_scratch";
        fn mapped_c(q: u64) -> c_int = "join_mapped(q)";
        fn mapped_low_c(q: u64) -> c_int = "join_mapped_low(q)";
        fn mapped_reset_c() = "(join_mapped_lo = join_mapped_hi = join_private_lo = join_private_hi = 0)";
        fn count_solver_mapped_c() = "++join_cap.solver_mapped";
        fn count_solver_unknown_c() = "++join_cap.solver_unknown";
        fn count_solver_over_c() = "++join_cap.solver_over";
        fn count_bullet_fault_c() = "++join_cap.bullet_fault";
        fn count_bullet_unkeyed_c() = "++join_cap.bullet_unkeyed";
        fn count_bullet_blocks_c() = "++join_cap.bullet_blocks";
        fn count_bullet_live_c() = "++join_cap.bullet_live";
        fn count_grav_dead_c() = "++join_cap.grav_dead";
        fn count_grav_unmapped_c() = "++join_cap.grav_unmapped";
        fn count_grav_fault_c() = "++join_cap.grav_fault";
        fn count_evq_fault_c() = "++join_cap.evq_fault";
        fn jobe_engine_test_c() -> Address = "join_jobe_engine_test";
        fn jobe_held_add_c(n: i64) = "InterlockedAdd64((volatile LONG64 *)&join_rx.jobe_held, n)";
        fn evqt_type_c(cls: u32) -> u32 = "join_evqt_type(cls)";
        fn pord_capture_c() = "join_pord_saver = join_pord_walk(0, join_pord_svt, join_pord_svtn)";
        fn solver_dormant_c() -> u32 = "join_solver_dormant";
        fn solver_dormant_add_c() = "++join_solver_dormant";
        fn push_solver_c(t: *mut JoinTables, cap: &mut u32, r: &SolverRecord) -> c_int =
            "JOIN_PUSH(t->solver, t->nsolver, *cap, *r)";
        fn push_pcsv_c(t: *mut JoinTables, r: &SolverRecord) -> c_int = "JOIN_PUSH(t->pcsv, t->npcsv, join_pcsv_capn, *r)";
        fn push_bullet_c(t: *mut JoinTables, cap: &mut u32, r: &BulletRecord) -> c_int =
            "JOIN_PUSH(t->bullet, t->nbullet, *cap, *r)";
        fn bullet_registry_c() -> usize = "(uintptr_t)join_bullet_registry";
        fn bullet_block_slots_c() -> u32 = "join_bullet_block_slots";
        fn note_solver_c(portable: u64, check: *const c_char) -> c_int =
            "join_note(\"solver,id=%llx,check=%s\", (unsigned long long)portable, check)";
        fn note_pcsv_data_c(portable: u64) -> c_int =
            "join_note(\"pcsv,id=%llx,check=data\", (unsigned long long)portable)";
        fn grav_worker_test_c() -> usize = "(uintptr_t)join_grav_worker_test";
        fn grav_ids_c() -> *mut u64 = "join_grav_ids";
        fn push_gravc_c(t: *mut JoinTables, r: &GravcRecord) -> c_int = "JOIN_PUSH(t->gravc, t->ngravc, join_grav_ccap, *r)";
        fn push_gravp_c(t: *mut JoinTables, r: &GravpRecord) -> c_int =
            "JOIN_PUSH(t->gravp, t->ngravp, join_gravp_cap, *r)";
        fn gravp_c(t: *mut JoinTables) -> *mut GravpRecord = "t->gravp";
        fn gravp_count_c(t: *mut JoinTables) -> u32 = "t->ngravp";
        fn set_gravp_count_c(t: *mut JoinTables, n: u32) = "t->ngravp = n";
        fn sort_gravp_c(t: *mut JoinTables) = "qsort(t->gravp, t->ngravp, sizeof(*t->gravp), join_gravp_cmp)";
        fn gravp_objects_c() -> *mut usize = "(uintptr_t *)join_gravp_objects";
        fn gravp_object_count_c() -> u32 = "join_gravp_nobjects";
        fn gravp_objects_drop_c() =
            "(free(join_gravp_objects), join_gravp_objects = NULL, join_gravp_nobjects = join_gravp_ocap = 0)";
        fn gravp_capacity_reset_c() = "join_gravp_cap = 0";
        fn gravp_note_push_c(object: usize) -> c_int =
            "JOIN_PUSH(join_gravp_objects, join_gravp_nobjects, join_gravp_ocap, (unsigned char *)object)";
        fn viewf_c(t: *mut JoinTables) -> *const ViewfRecord = "t->viewf";
        fn viewf_count_c(t: *mut JoinTables) -> u32 = "t->nviewf";
        fn viewp_c(t: *mut JoinTables) -> *const ViewpRecord = "t->viewp";
        fn viewp_count_c(t: *mut JoinTables) -> u32 = "t->nviewp";
        fn viewm_c(t: *mut JoinTables) -> *const ViewmRecord = "t->viewm";
        fn viewm_count_c(t: *mut JoinTables) -> u32 = "t->nviewm";
        fn attn_c(t: *mut JoinTables) -> *const AttnRecord = "t->attn";
        fn attn_count_c(t: *mut JoinTables) -> u32 = "t->nattn";
        fn spec_c(t: *mut JoinTables) -> *const SpecRecord = "t->spec";
        fn spec_count_c(t: *mut JoinTables) -> u32 = "t->nspec";
        fn gravd_c(t: *mut JoinTables) -> *const GravdRecord = "t->gravd";
        fn gravd_count_c(t: *mut JoinTables) -> u32 = "t->ngravd";
        fn viewk_c(t: *mut JoinTables) -> *const ViewkRecord = "t->viewk";
        fn viewk_count_c(t: *mut JoinTables) -> u32 = "t->nviewk";
        fn gate_game_c(t: *mut JoinTables) -> u64 = "t->gate.game";
        fn settled_c() -> *mut GravpSettled = "join_gravp_set";
        fn settled_count_c() -> u32 = "join_gravp_nset";
        fn settled_sort_c() =
            "qsort(join_gravp_set, join_gravp_nset, sizeof(*join_gravp_set), join_gravp_set_cmp)";
        fn settled_drop_c() = "(free(join_gravp_set), join_gravp_set = NULL, join_gravp_nset = join_gravp_setcap = 0)";
        fn settled_push_c(e: &GravpSettled) -> c_int = "JOIN_PUSH(join_gravp_set, join_gravp_nset, join_gravp_setcap, *e)";
        fn gravp_first_reset_c() = "memset(join_gravp_first, 0, sizeof(join_gravp_first))";
        fn gravp_first_add_c(k: u32) = "++join_gravp_first[k]";
        fn keep_c() -> *mut GravdKeep = "join_gravd_keep";
        fn keep_count_c() -> u32 = "join_gravd_nkeep";
        fn keep_drop_c() = "(free(join_gravd_keep), join_gravd_keep = NULL, join_gravd_nkeep = join_gravd_keepcap = 0)";
        fn keep_push_c(e: &GravdKeep) -> c_int = "JOIN_PUSH(join_gravd_keep, join_gravd_nkeep, join_gravd_keepcap, *e)";
        fn push_grav_c(t: *mut JoinTables, r: &GravRecord) -> c_int =
            "JOIN_PUSH(t->grav, t->ngrav, join_grav_cap_units, *r)";
        fn gravc_count_c(t: *mut JoinTables) -> u32 = "t->ngravc";
        fn set_gravc_count_c(t: *mut JoinTables, n: u32) = "t->ngravc = n";
        fn push_gravn_c(t: *mut JoinTables, r: &GravnRecord) -> c_int =
            "JOIN_PUSH(t->gravn, t->ngravn, join_gravn_cap, *r)";
        fn gravn_c(t: *mut JoinTables) -> *mut GravnRecord = "t->gravn";
        fn gravn_count_c(t: *mut JoinTables) -> u32 = "t->ngravn";
        fn set_gravn_count_c(t: *mut JoinTables, n: u32) = "t->ngravn = n";
        fn sort_gravn_c(t: *mut JoinTables) = "qsort(t->gravn, t->ngravn, sizeof(*t->gravn), join_gravn_cmp)";
        fn push_gravq_c(t: *mut JoinTables, r: &GravqRecord) -> c_int =
            "JOIN_PUSH(t->gravq, t->ngravq, join_gravq_cap, *r)";
        fn count_grav_passive_c() = "++join_cap.grav_passive";
        fn ready_byte_c(at: usize) -> u8 = "*(volatile unsigned char *)at";
        fn gdl_armed_c() -> c_int = "gdl_armed";
        fn gdl_seen_c(h: usize) -> u64 = "gdl_seen[h]";
        fn gravn_capacity_reset_c() = "join_gravn_cap = 0";
        fn gravq_capacity_reset_c() = "join_gravq_cap = 0";
        fn gravq_busy_reset_c() = "join_cap.gravq_busy = 0";
        fn gravq_busy_add_c() = "++join_cap.gravq_busy";
        fn gravq_global_set_c(n: u32) = "join_cap.gravq_global = n";
        fn push_gravd_c(t: *mut JoinTables, cap: &mut u32, r: &GravdRecord) -> c_int =
            "JOIN_PUSH(t->gravd, t->ngravd, *cap, *r)";
        fn sort_gravd_c(t: *mut JoinTables) = "qsort(t->gravd, t->ngravd, sizeof(*t->gravd), join_gravd_cmp)";
        fn set_jobe_c(t: *mut JoinTables, r: &JobeRecord) -> c_int =
            "(t->jobe = malloc(sizeof(*r))) ? (t->jobe[0] = *r, t->njobe = 1, 1) : 0";
        fn push_evqt_c(t: *mut JoinTables, cap: &mut u32, r: &EvqtRecord) -> c_int =
            "JOIN_PUSH(t->evqt, t->nevqt, *cap, *r)";
        fn evqt_count_c(t: *mut JoinTables) -> u32 = "t->nevqt";
        fn sort_evqt_c(t: *mut JoinTables) = "qsort(t->evqt, t->nevqt, sizeof(*t->evqt), join_evqt_cmp)";
        fn push_gravb_c(t: *mut JoinTables, cap: &mut u32, r: &GravbRecord) -> c_int =
            "JOIN_PUSH(t->gravb, t->ngravb, *cap, *r)";
        fn gravb_c(t: *mut JoinTables) -> *mut GravbRecord = "t->gravb";
        fn gravb_count_c(t: *mut JoinTables) -> u32 = "t->ngravb";
        fn set_gravb_count_c(t: *mut JoinTables, n: u32) = "t->ngravb = n";
        fn sort_gravb_c(t: *mut JoinTables) = "qsort(t->gravb, t->ngravb, sizeof(*t->gravb), join_gravb_cmp)";
        fn push_viewl_c(t: *mut JoinTables, cap: &mut u32, r: &ViewlRecord) -> c_int =
            "JOIN_PUSH(t->viewl, t->nviewl, *cap, *r)";
        fn viewl_c(t: *mut JoinTables) -> *const ViewlRecord = "t->viewl";
        fn viewl_count_c(t: *mut JoinTables) -> u32 = "t->nviewl";
        fn sort_viewl_c(t: *mut JoinTables) = "qsort(t->viewl, t->nviewl, sizeof(*t->viewl), join_viewl_cmp)";
        fn gravb_insert_c(map: usize, key: &mut u64) -> Address = "join_gravb_insert((void *)map, key)";
        fn view_handler_call_c(handler: usize, object: usize, time: f64) =
            "((void (*)(void *, void *, double))(void *)handler)((void *)object, (void *)object, time)";
        fn shoot_late_count_c() -> u32 = "join_shoot_nlate";
        fn shoot_late_runtime_c(i: u32) -> u64 = "join_shoot_late[i].runtime";
        fn shoot_late_vt_c(i: u32) -> u32 = "join_shoot_late[i].ctl_vt";
        fn shoot_late_add_c(at: u32) = "++join_rx.shoot_late[at]";
        fn viewk_cand_push_c(list: &mut *mut ViewkCand, n: &mut u32, cap: &mut u32, c: &ViewkCand) -> c_int =
            "JOIN_PUSH(*list, *n, *cap, *c)";
        fn viewk_cand_sort_c(list: *mut ViewkCand, n: u32) = "qsort(list, n, sizeof(*list), join_viewk_cand_cmp)";
        fn viewk_cand_free_c(list: *mut ViewkCand) = "free(list)";
        fn ikv_refused_c() -> *mut c_char = "join_ikv_refused";
        fn ikv_refused_size_c() -> usize = "sizeof(join_ikv_refused)";
        fn ikv_c(t: *mut JoinTables) -> *const IkvRecord = "t->ikv";
        fn push_ikv_c(t: *mut JoinTables, cap: &mut u32, r: &IkvRecord) -> c_int =
            "JOIN_PUSH(t->ikv, t->nikv, *cap, *r)";
        fn ikv_count_c(t: *mut JoinTables) -> u32 = "t->nikv";
        fn sort_ikv_c(t: *mut JoinTables) = "qsort(t->ikv, t->nikv, sizeof(*t->ikv), join_ikv_cmp)";
        fn push_anis_c(t: *mut JoinTables, cap: &mut u32, r: &AnisRecord) -> c_int =
            "JOIN_PUSH(t->anis, t->nanis, *cap, *r)";
        fn anis_count_c(t: *mut JoinTables) -> u32 = "t->nanis";
        fn sort_anis_c(t: *mut JoinTables) = "qsort(t->anis, t->nanis, sizeof(*t->anis), join_anis_cmp)";
        fn push_anil_c(t: *mut JoinTables, cap: &mut u32, r: &AnilRecord) -> c_int =
            "JOIN_PUSH(t->anil, t->nanil, *cap, *r)";
        fn anil_count_c(t: *mut JoinTables) -> u32 = "t->nanil";
        fn anis_c(t: *mut JoinTables) -> *const AnisRecord = "t->anis";
        fn anil_c(t: *mut JoinTables) -> *const AnilRecord = "t->anil";
        fn anis_refused_c() -> *mut c_char = "join_anis_refused";
        fn anis_refused_size_c() -> usize = "sizeof(join_anis_refused)";
        fn anis_kind_c() -> *mut u64 = "join_anis_kind";
        fn anis_why_c() -> *mut u64 = "join_anis_why";
        fn join_allocs_c() -> u64 = "RID_JOIN_ALLOCS";
        fn push_rcnt_c(t: *mut JoinTables, cap: &mut u32, r: &RcntRecord) -> c_int =
            "JOIN_PUSH(t->rcnt, t->nrcnt, *cap, *r)";
        fn rcnt_count_c(t: *mut JoinTables) -> u32 = "t->nrcnt";
        fn sort_rcnt_c(t: *mut JoinTables) = "qsort(t->rcnt, t->nrcnt, sizeof(*t->rcnt), join_rcnt_cmp)";
        fn push_ecos_c(t: *mut JoinTables, cap: &mut u32, r: &EcosRecord) -> c_int =
            "JOIN_PUSH(t->ecos, t->necos, *cap, *r)";
        fn ecos_count_c(t: *mut JoinTables) -> u32 = "t->necos";
        fn sort_ecos_c(t: *mut JoinTables) = "qsort(t->ecos, t->necos, sizeof(*t->ecos), join_ecos_cmp)";
        fn ecos_c(t: *mut JoinTables) -> *mut EcosRecord = "t->ecos";
        fn set_ecos_count_c(t: *mut JoinTables, n: u32) = "t->necos = n";
        fn push_trdn_c(t: *mut JoinTables, cap: &mut u32, r: &TrdnRecord) -> c_int =
            "JOIN_PUSH(t->trdn, t->ntrdn, *cap, *r)";
        fn trdn_count_c(t: *mut JoinTables) -> u32 = "t->ntrdn";
        fn sort_trdn_c(t: *mut JoinTables) = "qsort(t->trdn, t->ntrdn, sizeof(*t->trdn), join_trdn_cmp)";
        fn trdn_c(t: *mut JoinTables) -> *mut TrdnRecord = "t->trdn";
        fn set_trdn_count_c(t: *mut JoinTables, n: u32) = "t->ntrdn = n";
        fn push_npca_c(t: *mut JoinTables, cap: &mut u32, r: &NpcaRecord) -> c_int =
            "JOIN_PUSH(t->npca, t->nnpca, *cap, *r)";
        fn npca_count_c(t: *mut JoinTables) -> u32 = "t->nnpca";
        fn sort_npca_c(t: *mut JoinTables) = "qsort(t->npca, t->nnpca, sizeof(*t->npca), join_npca_cmp)";
        fn npca_c(t: *mut JoinTables) -> *mut NpcaRecord = "t->npca";
        fn set_npca_count_c(t: *mut JoinTables, n: u32) = "t->nnpca = n";
        fn push_code_c(t: *mut JoinTables, cap: &mut u32, r: &CodeRecord) -> c_int =
            "JOIN_PUSH(t->code, t->ncode, *cap, *r)";
        fn codes_canonical() = "uicode_canon_set()";
        fn code_count_c(t: *mut JoinTables) -> u32 = "t->ncode";
        fn code_c(t: *mut JoinTables) -> *mut CodeRecord = "t->code";
        fn push_engr_c(t: *mut JoinTables, cap: &mut u32, r: &EngrRecord) -> c_int =
            "JOIN_PUSH(t->engr, t->nengr, *cap, *r)";
        fn engr_count_c(t: *mut JoinTables) -> u32 = "t->nengr";
        fn sort_engr_c(t: *mut JoinTables) = "qsort(t->engr, t->nengr, sizeof(*t->engr), join_engr_cmp)";
        fn engr_c(t: *mut JoinTables) -> *mut EngrRecord = "t->engr";
        fn set_engr_count_c(t: *mut JoinTables, n: u32) = "t->nengr = n";
        fn push_turt_c(t: *mut JoinTables, cap: &mut u32, r: &TurtRecord) -> c_int =
            "JOIN_PUSH(t->turt, t->nturt, *cap, *r)";
        fn turt_count_c(t: *mut JoinTables) -> u32 = "t->nturt";
        fn sort_turt_c(t: *mut JoinTables) = "qsort(t->turt, t->nturt, sizeof(*t->turt), join_turt_cmp)";
        fn turt_c(t: *mut JoinTables) -> *mut TurtRecord = "t->turt";
        fn set_turt_count_c(t: *mut JoinTables, n: u32) = "t->nturt = n";
        fn push_bayf_c(t: *mut JoinTables, cap: &mut u32, r: &BayfRecord) -> c_int =
            "JOIN_PUSH(t->bayf, t->nbayf, *cap, *r)";
        fn bayf_count_c(t: *mut JoinTables) -> u32 = "t->nbayf";
        fn sort_bayf_c(t: *mut JoinTables) = "qsort(t->bayf, t->nbayf, sizeof(*t->bayf), join_turt_cmp)";
        fn bayf_c(t: *mut JoinTables) -> *mut BayfRecord = "t->bayf";
        fn set_bayf_count_c(t: *mut JoinTables, n: u32) = "t->nbayf = n";
        fn push_smov_c(t: *mut JoinTables, cap: &mut u32, r: &SmovRecord) -> c_int =
            "JOIN_PUSH(t->smov, t->nsmov, *cap, *r)";
        fn smov_count_c(t: *mut JoinTables) -> u32 = "t->nsmov";
        fn sort_smov_c(t: *mut JoinTables) = "qsort(t->smov, t->nsmov, sizeof(*t->smov), join_smov_cmp)";
        fn smov_c(t: *mut JoinTables) -> *mut SmovRecord = "t->smov";
        fn set_smov_count_c(t: *mut JoinTables, n: u32) = "t->nsmov = n";
        fn smov_alloc_c() -> Address = "join_smov_fn.alloc ? join_smov_fn.alloc(0x60, 0, 0, 0, 0x10) : NULL";
        fn smov_set_c(set: usize, o: Address, made: Address) =
            "((void (*)(void *, void *, char, void *))(void *)set)(o, made, 1, NULL)";
        fn smov_why_c(why: *const c_char) = "(void)(join_smov_why = why)";
        fn smov_not_set_c(flag: u8, running: u8) =
            "(void)snprintf(join_smov_why_text, sizeof(join_smov_why_text), \"not_set:d0=%02x:run=%02x\", flag, running), (void)(join_smov_why = join_smov_why_text)";
        fn push_omgs_c(t: *mut JoinTables, cap: &mut u32, r: &OmgsRecord) -> c_int =
            "JOIN_PUSH(t->omgs, t->nomgs, *cap, *r)";
        fn omgs_count_c(t: *mut JoinTables) -> u32 = "t->nomgs";
        fn sort_omgs_c(t: *mut JoinTables) = "qsort(t->omgs, t->nomgs, sizeof(*t->omgs), join_omgs_cmp)";
        fn omgs_c(t: *mut JoinTables) -> *mut OmgsRecord = "t->omgs";
        fn set_omgs_count_c(t: *mut JoinTables, n: u32) = "t->nomgs = n";
        fn omgs_mask_at_c(k: c_uint) -> u16 = "join_omgs_mask[k].at";
        fn omgs_mask_len_c(k: c_uint) -> u16 = "join_omgs_mask[k].len";
        fn omgs_set_mask_c(k: c_uint, at: u16, len: u16) = "join_omgs_mask[k] = (join_omgs_mask_t){at, len}";
        fn omgs_vec_c(v: c_uint) -> u16 = "join_omgs_vec[v]";
        fn omgs_set_vec_c(v: c_uint, at: u16) = "join_omgs_vec[v] = at";
        fn push_resv_c(t: *mut JoinTables, cap: &mut u32, r: &ResvRecord) -> c_int =
            "JOIN_PUSH(t->resv, t->nresv, *cap, *r)";
        fn resv_count_c(t: *mut JoinTables) -> u32 = "t->nresv";
        fn sort_resv_c(t: *mut JoinTables) = "qsort(t->resv, t->nresv, sizeof(*t->resv), join_resv_cmp)";
        fn resv_c(t: *mut JoinTables) -> *mut ResvRecord = "t->resv";
        fn set_resv_count_c(t: *mut JoinTables, n: u32) = "t->nresv = n";
        fn push_zref_c(t: *mut JoinTables, cap: &mut u32, r: &ZrefRecord) -> c_int =
            "JOIN_PUSH(t->zref, t->nzref, *cap, *r)";
        fn zref_count_c(t: *mut JoinTables) -> u32 = "t->nzref";
        fn sort_zref_c(t: *mut JoinTables) = "qsort(t->zref, t->nzref, sizeof(*t->zref), join_zref_cmp)";
        fn zref_c(t: *mut JoinTables) -> *mut ZrefRecord = "t->zref";
        fn set_zref_count_c(t: *mut JoinTables, n: u32) = "t->nzref = n";
        fn zref_head_test_c() -> Address = "join_zref_head_test";
        fn u64s_alloc_c(n: u32) -> *mut u64 = "calloc(n, 8u)";
        fn u64s_free_c(at: *mut u64) = "free(at)";
        fn push_conn_c(t: *mut JoinTables, cap: &mut u32, r: &ConnRecord) -> c_int =
            "JOIN_PUSH(t->conn, t->nconn, *cap, *r)";
        fn conn_count_c(t: *mut JoinTables) -> u32 = "t->nconn";
        fn sort_conn_c(t: *mut JoinTables) = "qsort(t->conn, t->nconn, sizeof(*t->conn), join_conn_cmp)";
        fn conn_c(t: *mut JoinTables) -> *mut ConnRecord = "t->conn";
        fn set_conn_count_c(t: *mut JoinTables, n: u32) = "t->nconn = n";
        fn push_warp_c(t: *mut JoinTables, cap: &mut u32, r: &WarpRecord) -> c_int =
            "JOIN_PUSH(t->warp, t->nwarp, *cap, *r)";
        fn warp_count_c(t: *mut JoinTables) -> u32 = "t->nwarp";
        fn sort_warp_c(t: *mut JoinTables) = "qsort(t->warp, t->nwarp, sizeof(*t->warp), join_warp_cmp)";
        fn warp_c(t: *mut JoinTables) -> *mut WarpRecord = "t->warp";
        fn set_warp_count_c(t: *mut JoinTables, n: u32) = "t->nwarp = n";
        fn bootev_warp_c(source: Address, place: u32, n: *mut u32) -> Address =
            "join_bootev_warp(source, place, n)";
        fn push_lstn_c(t: *mut JoinTables, cap: &mut u32, r: &LstnRecord) -> c_int =
            "JOIN_PUSH(t->lstn, t->nlstn, *cap, *r)";
        fn lstn_count_c(t: *mut JoinTables) -> u32 = "t->nlstn";
        fn sort_lstn_c(t: *mut JoinTables) = "qsort(t->lstn, t->nlstn, sizeof(*t->lstn), join_lstn_cmp)";
        fn lstn_c(t: *mut JoinTables) -> *mut LstnRecord = "t->lstn";
        fn cuei_count_c(t: *mut JoinTables) -> u32 = "t->ncuei";
        fn cuei_runtime_c(t: *mut JoinTables, i: u32) -> u64 = "t->cuei[i].runtime";
        fn lstn_engine_c() -> *const JoinEngine = "({ static join_engine e; e = join_lstn_engine(); &e; })";
        fn lstn_read_c(at: usize, n: u32) -> *mut Address =
            "({ static unsigned char *b[JOIN_LSTN_MAX]; join_read((void *)at, b, (size_t)n * 8u) ? b : NULL; })";
        fn lstn_wait_read_c(at: usize, n: u32) -> *mut u64 =
            "({ static uint64_t p[2u * JOIN_LSTN_MAX]; join_read((void *)at, p, (size_t)n * 16u) ? p : NULL; })";
        fn lstn_wait_cues_c() -> *mut Address = "({ static unsigned char *c[JOIN_LSTN_MAX]; c; })";
        fn lstn_records_c() -> *mut LstnRecord = "({ static join_lstn_rec r[JOIN_LSTN_MAX]; r; })";
        fn lstn_keys_c() -> *mut LstnRecord = "({ static join_lstn_rec k[JOIN_LSTN_MAX]; k; })";
        fn lstn_at_c() -> *mut c_int = "({ static int a[JOIN_LSTN_MAX]; a; })";
        fn lstn_slots_c() -> *mut u32 = "({ static uint32_t s[JOIN_LSTN_MAX]; s; })";
        fn push_srcs_c(t: *mut JoinTables, r: &SrcsRecord) -> c_int = "JOIN_PUSH(t->srcs, t->nsrcs, join_srcs_capn, *r)";
        fn srcs_count_c(t: *mut JoinTables) -> u32 = "t->nsrcs";
        fn srcs_c(t: *mut JoinTables) -> *mut SrcsRecord = "t->srcs";
        fn srcs_src_c() -> *mut Address = "({ static unsigned char *b[JOIN_SRCS_MAX]; b; })";
        fn srcs_want_c() -> *mut Address = "({ static unsigned char *w[JOIN_SRCS_MAX]; w; })";
        fn srcs_have_c() -> *mut Address = "({ static unsigned char *h[JOIN_SRCS_MAX]; h; })";
        fn srcs_have_at_c() -> *mut usize = "({ static uintptr_t a[JOIN_SRCS_MAX]; a; })";
        fn srcs_set_free_c(s: &mut SrcsSet) = "free(s->slot)";
        fn srcs_register_c(source: usize, kind: u32, listener: usize) -> c_int =
            "join_srcs_register((unsigned char *)source, kind, (unsigned char *)listener)";
        fn srcs_drop_c(source: usize, listener: usize) =
            "join_srcs_drop((unsigned char *)source, (unsigned char *)listener)";
        fn push_bclk_c(t: *mut JoinTables, cap: &mut u32, r: &BclkRecord) -> c_int =
            "JOIN_PUSH(t->bclk, t->nbclk, *cap, *r)";
        fn bclk_count_c(t: *mut JoinTables) -> u32 = "t->nbclk";
        fn bclk_c(t: *mut JoinTables) -> *mut BclkRecord = "t->bclk";
        fn push_defr_c(t: *mut JoinTables, cap: &mut u32, r: &DefrRecord) -> c_int =
            "JOIN_PUSH(t->defr, t->ndefr, *cap, *r)";
        fn defr_count_c(t: *mut JoinTables) -> u32 = "t->ndefr";
        fn defr_c(t: *mut JoinTables) -> *mut DefrRecord = "t->defr";
        fn bclk_entries_c() -> *mut BclkEntry = "bclk_entries";
        fn bclk_slots_c() -> u32 = "BCLK_ENTRIES";
        fn defr_vt_test_c(k: u32) -> usize = "join_defr_vt_test[k]";
        fn defr_registry_test_c() -> usize = "(uintptr_t)join_defr_registry_test";
        fn defr_list_test_c() -> usize = "(uintptr_t)join_defr_list_test";
        fn flight_alloc_c(bytes: usize) -> usize = "(uintptr_t)join_flight_alloc(bytes)";
        fn admit_load_c(on: c_int) = "(void)(join_ids_admit_load = on)";
        fn sort_anil_c(t: *mut JoinTables) = "qsort(t->anil, t->nanil, sizeof(*t->anil), join_anil_cmp)";
        fn push_viewk_c(t: *mut JoinTables, cap: &mut u32, r: &ViewkRecord) -> c_int =
            "JOIN_PUSH(t->viewk, t->nviewk, *cap, *r)";
        fn push_viewkc_c(t: *mut JoinTables, cap: &mut u32, r: &ViewkcRecord) -> c_int =
            "JOIN_PUSH(t->viewkc, t->nviewkc, *cap, *r)";
        fn push_shoot_c(t: *mut JoinTables, cap: &mut u32, r: &ShootRecord) -> c_int =
            "JOIN_PUSH(t->shoot, t->nshoot, *cap, *r)";
        fn shoot_count_c(t: *mut JoinTables) -> u32 = "t->nshoot";
        fn sort_shoot_c(t: *mut JoinTables) = "qsort(t->shoot, t->nshoot, sizeof(*t->shoot), join_shoot_cmp)";
        fn push_attk_c(t: *mut JoinTables, cap: &mut u32, r: &AttkRecord) -> c_int =
            "JOIN_PUSH(t->attk, t->nattk, *cap, *r)";
        fn attk_count_c(t: *mut JoinTables) -> u32 = "t->nattk";
        fn sort_attk_c(t: *mut JoinTables) = "qsort(t->attk, t->nattk, sizeof(*t->attk), join_attk_cmp)";
        fn push_livef_c(t: *mut JoinTables, cap: &mut u32, r: &LivefRecord) -> c_int =
            "JOIN_PUSH(t->livef, t->nlivef, *cap, *r)";
        fn livef_count_c(t: *mut JoinTables) -> u32 = "t->nlivef";
        fn sort_livef_c(t: *mut JoinTables) = "qsort(t->livef, t->nlivef, sizeof(*t->livef), join_livef_cmp)";
        fn push_spec_c(t: *mut JoinTables, cap: &mut u32, r: &SpecRecord) -> c_int =
            "JOIN_PUSH(t->spec, t->nspec, *cap, *r)";
        fn sort_spec_c(t: *mut JoinTables) = "qsort(t->spec, t->nspec, sizeof(*t->spec), join_spec_cmp)";
        fn push_navc_c(t: *mut JoinTables, cap: &mut u32, r: &NavcRecord) -> c_int =
            "JOIN_PUSH(t->navc, t->nnavc, *cap, *r)";
        fn navc_count_c(t: *mut JoinTables) -> u32 = "t->nnavc";
        fn sort_navc_c(t: *mut JoinTables) = "qsort(t->navc, t->nnavc, sizeof(*t->navc), join_navc_cmp)";
        // capture/ (cx-join2)
        fn push_acct_c(t: *mut JoinTables, cap: &mut u32, r: &AcctRecord) -> c_int =
            "JOIN_PUSH(t->acct, t->nacct, *cap, *r)";
        fn acct_count_c(t: *mut JoinTables) -> u32 = "t->nacct";
        fn acct_c(t: *mut JoinTables) -> *mut AcctRecord = "t->acct";
        fn sort_acct_c(t: *mut JoinTables) = "qsort(t->acct, t->nacct, sizeof(*t->acct), join_acct_cmp)";
        fn set_acct_count_c(t: *mut JoinTables, n: u32) = "t->nacct = n";
        fn push_kids_c(t: *mut JoinTables, cap: &mut u32, r: &KidsRecord) -> c_int =
            "JOIN_PUSH(t->kids, t->nkids, *cap, *r)";
        fn kids_count_c(t: *mut JoinTables) -> u32 = "t->nkids";
        fn kids_c(t: *mut JoinTables) -> *mut KidsRecord = "t->kids";
        fn sort_kids_c(t: *mut JoinTables) = "qsort(t->kids, t->nkids, sizeof(*t->kids), join_kids_cmp)";
        fn set_kids_count_c(t: *mut JoinTables, n: u32) = "t->nkids = n";
        fn push_door_c(t: *mut JoinTables, cap: &mut u32, r: &DoorRecord) -> c_int =
            "JOIN_PUSH(t->door, t->ndoor, *cap, *r)";
        fn door_count_c(t: *mut JoinTables) -> u32 = "t->ndoor";
        fn door_c(t: *mut JoinTables) -> *mut DoorRecord = "t->door";
        fn sort_door_c(t: *mut JoinTables) = "qsort(t->door, t->ndoor, sizeof(*t->door), join_door_cmp)";
        fn set_door_count_c(t: *mut JoinTables, n: u32) = "t->ndoor = n";
        fn acct_known_c(handle: u64) -> c_int = "join_acct_known(handle)";
        fn door_free_c(p: Address, bytes: usize) = "join_door_free(p, bytes)";
        fn ref_outside_c(portable: u64) -> u64 = "join_ref_find(portable)";
        fn children_copy_c(at: Address, src: *const void, bytes: usize) = "memcpy(at, src, bytes)";
        fn push_dkey_c(t: *mut JoinTables, cap: &mut u32, r: &DkeyRecord) -> c_int =
            "JOIN_PUSH(t->dkey, t->ndkey, *cap, *r)";
        fn dkey_count_c(t: *mut JoinTables) -> u32 = "t->ndkey";
        fn dkey_c(t: *mut JoinTables) -> *mut DkeyRecord = "t->dkey";
        fn sort_dkey_c(t: *mut JoinTables) = "qsort(t->dkey, t->ndkey, sizeof(*t->dkey), join_dkey_cmp)";
        fn set_dkey_count_c(t: *mut JoinTables, n: u32) = "t->ndkey = n";
        fn push_dron_c(t: *mut JoinTables, cap: &mut u32, r: &DronRecord) -> c_int =
            "JOIN_PUSH(t->dron, t->ndron, *cap, *r)";
        fn dron_count_c(t: *mut JoinTables) -> u32 = "t->ndron";
        fn dron_c(t: *mut JoinTables) -> *mut DronRecord = "t->dron";
        fn sort_dron_c(t: *mut JoinTables) = "qsort(t->dron, t->ndron, sizeof(*t->dron), join_dron_cmp)";
        fn set_dron_count_c(t: *mut JoinTables, n: u32) = "t->ndron = n";
        fn push_refp_c(t: *mut JoinTables, cap: &mut u32, r: &RefpRecord) -> c_int =
            "JOIN_PUSH(t->refp, t->nrefp, *cap, *r)";
        fn refp_count_c(t: *mut JoinTables) -> u32 = "t->nrefp";
        fn refp_c(t: *mut JoinTables) -> *mut RefpRecord = "t->refp";
        fn sort_refp_c(t: *mut JoinTables) = "qsort(t->refp, t->nrefp, sizeof(*t->refp), join_refp_cmp)";
        fn set_refp_count_c(t: *mut JoinTables, n: u32) = "t->nrefp = n";
        fn push_spwn_c(t: *mut JoinTables, cap: &mut u32, r: &SpwnRecord) -> c_int =
            "JOIN_PUSH(t->spwn, t->nspwn, *cap, *r)";
        fn spwn_count_c(t: *mut JoinTables) -> u32 = "t->nspwn";
        fn spwn_c(t: *mut JoinTables) -> *mut SpwnRecord = "t->spwn";
        fn sort_spwn_c(t: *mut JoinTables) = "qsort(t->spwn, t->nspwn, sizeof(*t->spwn), join_spwn_cmp)";
        fn set_spwn_count_c(t: *mut JoinTables, n: u32) = "t->nspwn = n";
        fn push_bnds_c(t: *mut JoinTables, cap: &mut u32, r: &BndsRecord) -> c_int =
            "JOIN_PUSH(t->bnds, t->nbnds, *cap, *r)";
        fn bnds_count_c(t: *mut JoinTables) -> u32 = "t->nbnds";
        fn bnds_c(t: *mut JoinTables) -> *mut BndsRecord = "t->bnds";
        fn sort_bnds_c(t: *mut JoinTables) = "qsort(t->bnds, t->nbnds, sizeof(*t->bnds), join_bnds_cmp)";
        fn set_bnds_count_c(t: *mut JoinTables, n: u32) = "t->nbnds = n";
        fn dkey_remove_c(o: Address, key: u64) = "join_dkey_remove(o, key)";
        fn world_map_c() -> *mut void = "join_world_map";
        fn world_find_c() -> Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void> = "join_world_find";
        fn push_fobj_c(t: *mut JoinTables, cap: &mut u32, r: &FobjRecord) -> c_int =
            "JOIN_PUSH(t->fobj, t->nfobj, *cap, *r)";
        fn fobj_count_c(t: *mut JoinTables) -> u32 = "t->nfobj";
        fn fobj_c(t: *mut JoinTables) -> *mut FobjRecord = "t->fobj";
        fn sort_fobj_c(t: *mut JoinTables) = "qsort(t->fobj, t->nfobj, sizeof(*t->fobj), join_fobj_cmp)";
        fn push_pmod_c(t: *mut JoinTables, cap: &mut u32, r: &PmodRecord) -> c_int =
            "JOIN_PUSH(t->pmod, t->npmod, *cap, *r)";
        fn pmod_count_c(t: *mut JoinTables) -> u32 = "t->npmod";
        fn pmod_c(t: *mut JoinTables) -> *mut PmodRecord = "t->pmod";
        fn sort_pmod_c(t: *mut JoinTables) = "qsort(t->pmod, t->npmod, sizeof(*t->pmod), join_pmod_cmp)";
        fn set_pmod_count_c(t: *mut JoinTables, n: u32) = "t->npmod = n";
        fn push_need_c(t: *mut JoinTables, cap: &mut u32, r: &NeedRecord) -> c_int =
            "JOIN_PUSH(t->need, t->nneed, *cap, *r)";
        fn need_count_c(t: *mut JoinTables) -> u32 = "t->nneed";
        fn need_c(t: *mut JoinTables) -> *mut NeedRecord = "t->need";
        fn sort_need_c(t: *mut JoinTables) = "qsort(t->need, t->nneed, sizeof(*t->need), join_need_cmp)";
        fn set_need_count_c(t: *mut JoinTables, n: u32) = "t->nneed = n";
        fn fobj_alloc_c(n: usize) -> *mut void = "join_fobj_alloc(n)";
        // native_gate_join_storage_ticks: the joiner's private load list gives a restored listener its ID
        fn anit_ids_ready_c() -> c_int = "join_ids_built && join_ids_list.free >= RID_LOCAL_MIN && rid_map()";
        fn anit_ids_assign_c(object: Address) -> u64 = "rid_local_assign(&join_ids_list, object)";
        fn fobj_obj_c(k: u32) -> Address = "join_fobj_objs[k]";
        fn set_fobj_obj_c(k: u32, o: Address) = "join_fobj_objs[k] = o";
        fn fobj_want_c(k: u32) -> Address = "join_fobj_want[k]";
        fn set_fobj_want_c(k: u32, o: Address) = "join_fobj_want[k] = o";
        fn need_fill_c(o: Address) = "join_need_fill(o)";
        fn push_shgr_c(t: *mut JoinTables, cap: &mut u32, r: &ShgrRecord) -> c_int =
            "JOIN_PUSH(t->shgr, t->nshgr, *cap, *r)";
        fn shgr_count_c(t: *mut JoinTables) -> u32 = "t->nshgr";
        fn shgr_c(t: *mut JoinTables) -> *mut ShgrRecord = "t->shgr";
        fn sort_shgr_c(t: *mut JoinTables) = "qsort(t->shgr, t->nshgr, sizeof(*t->shgr), join_shgr_cmp)";
        fn set_shgr_count_c(t: *mut JoinTables, n: u32) = "t->nshgr = n";
        fn push_shpw_c(t: *mut JoinTables, cap: &mut u32, r: &ShpwRecord) -> c_int =
            "JOIN_PUSH(t->shpw, t->nshpw, *cap, *r)";
        fn shpw_count_c(t: *mut JoinTables) -> u32 = "t->nshpw";
        fn shpw_c(t: *mut JoinTables) -> *mut ShpwRecord = "t->shpw";
        fn sort_shpw_c(t: *mut JoinTables) = "qsort(t->shpw, t->nshpw, sizeof(*t->shpw), join_shpw_cmp)";
        fn set_shpw_count_c(t: *mut JoinTables, n: u32) = "t->nshpw = n";
        fn shgr_wait_c(i: u32) -> *mut ShgrWait = "&join_shgr_wait[i]";
        fn shgr_key_c(number: u32, key: &mut u32) -> c_int = "slotw_number_key(number, key)";
        fn shgr_unlike_c() = "InterlockedIncrement64(&slotw.keys_unlike)";
        fn shgr_unread_c() = "InterlockedIncrement64(&slotw.keys_unread)";
        fn rcnt_c(t: *mut JoinTables) -> *const RcntRecord = "t->rcnt";
        fn kept_refs_c(o: Address, now: f64) -> u32 = "join_rcnt_kept_refs(o, now)";
        fn push_viewp_c(t: *mut JoinTables, cap: &mut u32, r: &ViewpRecord) -> c_int =
            "JOIN_PUSH(t->viewp, t->nviewp, *cap, *r)";
        fn push_viewf_c(t: *mut JoinTables, cap: &mut u32, r: &ViewfRecord) -> c_int =
            "JOIN_PUSH(t->viewf, t->nviewf, *cap, *r)";
        fn sort_viewp_c(t: *mut JoinTables) = "qsort(t->viewp, t->nviewp, sizeof(*t->viewp), join_viewp_cmp)";
        fn push_viewm_c(t: *mut JoinTables, cap: &mut u32, r: &ViewmRecord) -> c_int =
            "JOIN_PUSH(t->viewm, t->nviewm, *cap, *r)";
        fn sort_viewm_c(t: *mut JoinTables) = "qsort(t->viewm, t->nviewm, sizeof(*t->viewm), join_viewm_cmp)";
        fn sort_viewf_c(t: *mut JoinTables) = "qsort(t->viewf, t->nviewf, sizeof(*t->viewf), join_viewf_cmp)";
        fn cap_sources_c() -> *mut u32 = "&join_cap.evq_sources";
        fn cap_events_c() -> *mut u32 = "&join_cap.evq_events";
        fn cap_due_c() -> *mut u32 = "&join_cap.evq_due";
        fn cap_fault_c() -> *mut u32 = "&join_cap.evq_fault";
        fn cap_top_c() -> *mut c_char = "join_cap.evq_top";
        fn cap_top_len_c() -> usize = "sizeof(join_cap.evq_top)";
        fn reset_grav_caps_c() = "join_grav_cap_units = join_grav_ccap = 0";
        fn reset_grav_status_c() =
            "join_cap.grav_unmapped = join_cap.grav_fault = join_cap.grav_passive = join_cap.grav_dead = 0";
        fn dropped_units_c(n: u32) = "join_cap.grav_fault += n";
        fn sched_armed_c() -> c_int = "ai_sched_armed";
        fn sched_admitted_c() -> c_int = "ai_sched_admitted";
        fn sched_count_c() -> u64 = "ai_sched_count";
        fn sched_pending_c() -> c_int = "ai_sched_pending";
        fn sched_advance_c() -> u64 = "ai_sched_advance(ai_sched_cursor, ai_sched_count)";
        fn sched_cursor_c() -> u64 = "ai_sched_cursor";
        fn round_count_c() -> u32 = "ai_sched_orders && ai_sched_order_count > ai_sched_left ? ai_sched_order_count - ai_sched_left : 0";
        fn round_key_c(i: u32) -> u64 = "ai_sched_keys[ai_sched_perm[i]]";
        fn push_gravs_c(t: *mut JoinTables, cap: &mut u32, r: &GravsRecord) -> c_int =
            "JOIN_PUSH(t->gravs, t->ngravs, *cap, *r)";
        fn grav_count_c(t: *mut JoinTables) -> u32 = "t->ngrav";
        fn grav_c(t: *mut JoinTables) -> *mut GravRecord = "t->grav";
        fn gravc_c(t: *mut JoinTables) -> *mut GravcRecord = "t->gravc";
        fn sort_grav_c(t: *mut JoinTables) = "qsort(t->grav, t->ngrav, sizeof(*t->grav), join_grav_cmp)";
        fn sort_gravc_c(t: *mut JoinTables) = "qsort(t->gravc, t->ngravc, sizeof(*t->gravc), join_gravc_cmp)";
        fn set_grav_count_c(t: *mut JoinTables, n: u32) = "t->ngrav = n";
        fn push_splm_c(t: *mut JoinTables, r: &SplmRecord) -> c_int =
            "JOIN_PUSH(t->splm, t->nsplm, join_splm_mcap, *r)";
        fn push_splme_c(t: *mut JoinTables, r: &SplmeRecord) -> c_int =
            "JOIN_PUSH(t->splme, t->nsplme, join_splm_ecap, *r)";
        fn push_splmseg_c(t: *mut JoinTables, r: &SplineRecord) -> c_int =
            "JOIN_PUSH(t->splmseg, t->nsplmseg, join_splm_scap, *r)";
        fn push_flight_c(t: *mut JoinTables, cap: &mut u32, r: &FlightRecord) -> c_int =
            "JOIN_PUSH(t->flight, t->nflight, *cap, *r)";
        fn push_agent_c(t: *mut JoinTables, cap: &mut u32, r: &AgentRecord) -> c_int =
            "JOIN_PUSH(t->agent, t->nagent, *cap, *r)";
        fn push_spline_c(t: *mut JoinTables, cap: &mut u32, r: &SplineRecord) -> c_int =
            "JOIN_PUSH(t->spline, t->nspline, *cap, *r)";
        fn push_ldc_c(t: *mut JoinTables, cap: &mut u32, r: &LdcRecord) -> c_int =
            "JOIN_PUSH(t->ldc, t->nldc, *cap, *r)";
        fn pbnk_c(t: *mut JoinTables) -> *const PbnkRecord = "t->pbnk";
        fn pbnk_count_c(t: *mut JoinTables) -> u32 = "t->npbnk";
        fn agcb_c(t: *mut JoinTables) -> *const AgcbRecord = "t->agcb";
        fn agcb_count_c(t: *mut JoinTables) -> u32 = "t->nagcb";
        fn ares_c(t: *mut JoinTables) -> *const AresRecord = "t->ares";
        fn ares_count_c(t: *mut JoinTables) -> u32 = "t->nares";
        fn agtt_c(t: *mut JoinTables) -> *const AgttRecord = "t->agtt";
        fn agtt_count_c(t: *mut JoinTables) -> u32 = "t->nagtt";
        fn ldc_c(t: *mut JoinTables) -> *const LdcRecord = "t->ldc";
        fn ldc_count_c(t: *mut JoinTables) -> u32 = "t->nldc";
        fn splme_count_c(t: *mut JoinTables) -> u32 = "t->nsplme";
        fn splmseg_count_c(t: *mut JoinTables) -> u32 = "t->nsplmseg";
        fn set_splme_count_c(t: *mut JoinTables, n: u32) = "t->nsplme = n";
        fn set_splmseg_count_c(t: *mut JoinTables, n: u32) = "t->nsplmseg = n";
        fn sort_ldc_c(t: *mut JoinTables) = "qsort(t->ldc, t->nldc, sizeof(*t->ldc), join_ldc_cmp)";
        fn splm_segments_c() -> *mut u8 = "join_splm_segs";
        fn splm_pairs_c() -> *mut u8 = "(unsigned char *)join_splm_pairs";
        fn flight_segments_c() -> *mut u8 = "join_flight_segments";
        fn flight_pairs_c() -> *mut u8 = "join_flight_pairs";
        fn class_words_c(vtable: usize, words: *mut u32) -> c_int = "world_class_words(vtable, words)";
        fn class_has_c(words: *const u32, class_id: u32) -> c_int = "world_class_has(words, class_id)";
        fn note_flight_c(portable: u64, check: *const c_char) -> c_int =
            "join_note(\"flight,id=%llx,check=%s\", (unsigned long long)portable, check)";
        fn note_agent_c(portable: u64) -> c_int = "join_note(\"agent,id=%llx\", (unsigned long long)portable)";
        fn omgs_cap_c() -> *mut u32 = "&join_omgs_cap";
        // part 39
        fn ks_at_c(i: u32) -> Address = "join_ks_controller[i]";
        fn ks_step_c() -> u64 = "(uint64_t)InterlockedCompareExchange64(&join_ks_tick, 0, 0)";
        fn issued_step_c() -> u64 = "stats.issued";
        fn ks_seen_c() = "InterlockedIncrement64(&join_ks_seen)";
        fn ks_kept_c() = "InterlockedIncrement64(&join_ks_kept)";
        fn pcf_called_c() = "InterlockedIncrement64(&join_pcf_calls)";
        fn pcf_call_c(object: Address, view: u32, flags: Address) =
            "join_pcf_call(object, view, (const uint32_t *)flags)";
        fn seen_limit_c() -> c_uint = "sizeof(join_bupd_seen) / sizeof(join_bupd_seen[0])";
        fn seen_vtable_c(i: c_uint) -> usize = "join_bupd_seen[i].vtable";
        fn seen_build_c(i: c_uint) -> c_int = "join_bupd_seen[i].bupd";
        fn remember_build_c(vt: usize, build: c_int) =
            "(join_bupd_seen[join_bupd_seen_n].vtable = vt, join_bupd_seen[join_bupd_seen_n++].bupd = build)";
        fn reset_walk_caps_c() =
            "(join_agtt_capn = 0, join_ares_capn = 0, join_undk_capn = 0, join_agcb_capn = 0, join_pbnk_capn = 0, join_pcsv_capn = 0)";
        fn reset_splines_c() = "join_splm_mcap = join_splm_ecap = join_splm_scap = 0";
        fn reset_solvers_c() =
            "(join_solver_dormant = 0, join_cap.solver_over = join_cap.solver_mapped = join_cap.solver_unknown = 0)";
        fn note_object_c(what: *const c_char, id: u64) -> c_int =
            "join_note(\"%s,id=%llx\", what, (unsigned long long)id)";
        fn region_duplicate_c(id: u64, field: u32) -> c_int =
            "join_note(\"region_duplicate,id=%llx,field=%u\", (unsigned long long)id, field)";
        fn capture_body_c(t: *mut JoinTables, object: Address, id: u64, cap: &mut u32) -> c_int =
            "join_capture_body(t, object, id, cap)";
        fn sort_body_c(t: *mut JoinTables) -> c_int = "join_body_sort(t)";
        fn push_pbnk_c(t: *mut JoinTables, r: &PbnkRecord) -> c_int =
            "JOIN_PUSH(t->pbnk, t->npbnk, join_pbnk_capn, *r)";
        fn last_c() -> i64 = "jcw_last.QuadPart";
        fn set_last_c(value: i64) = "jcw_last.QuadPart = value";
        fn add_timing_c(name: CText, us: u64) = "(jcw_name[jcw_n] = name, jcw_us[jcw_n++] = us)";
        fn next_task_c() -> c_long = "InterlockedIncrement(&jcw_next)";
        fn capture_jobs_c(t: *mut JoinTables) = "join_capture_jobs(t)";
        fn capture_jobg_c(t: *mut JoinTables) = "join_capture_jobg(t)";
        fn capture_sref_c(t: *mut JoinTables) = "join_capture_sref(t)";
        fn capture_nmesh_c(t: *mut JoinTables) = "join_capture_nmesh(t)";
        fn capture_noct_c(t: *mut JoinTables) = "join_capture_noct(t)";
        fn set_task_time_c(k: usize, us: u64) = "jcw_task_us[k] = us";
        fn wait_go_c(go: Address) -> c_int = "WaitForSingleObject(go, INFINITE) == WAIT_OBJECT_0";
        fn worker_back_c() -> c_long = "InterlockedDecrement(&jcw_out)";
        fn signal_done_c() = "SetEvent(jcw_done)";
        fn publish_batch_c(t: *mut JoinTables) = "jcw_t = t";
        fn clear_task_times_c() = "memset(jcw_task_us, 0, sizeof(jcw_task_us))";
        fn reset_next_c() = "InterlockedExchange(&jcw_next, 0)";
        fn set_out_c(n: c_uint) = "InterlockedExchange(&jcw_out, (LONG)n)";
        fn reset_done_c() = "ResetEvent(jcw_done)";
        fn wake_worker_c(i: c_uint) = "SetEvent(jcw_go[i])";
        fn wait_done_c() = "WaitForSingleObject(jcw_done, INFINITE)";
        fn reset_bullets_c() =
            "(join_cap.bullet_fault = 0, join_cap.bullet_blocks = 0, join_cap.bullet_live = 0, join_cap.bullet_unkeyed = 0)";
        fn bullet_capacity_c() -> *mut u32 = "&jcw_bullet_cap";
        fn watch_session_c(t: *mut JoinTables) = "join_watch_session(t, t->gate.tick)";
        fn bullets_mut_c(t: *mut JoinTables) -> *mut BulletRecord = "t->bullet";
        fn push_health_c(t: *mut JoinTables, cap: &mut u32, r: &HealthRecord) -> c_int =
            "JOIN_PUSH(t->health, t->nhealth, *cap, *r)";
        fn health_count_c(t: *mut JoinTables) -> u32 = "t->nhealth";
        fn sort_health_c(t: *mut JoinTables) =
            "qsort(t->health, t->nhealth, sizeof(*t->health), join_health_cmp)";
        fn walk_health_c(t: *mut JoinTables) -> *const HealthRecord = "t->health";
        fn push_bupd_c(t: *mut JoinTables, cap: &mut u32, r: &BupdRecord) -> c_int =
            "JOIN_PUSH(t->bupd, t->nbupd, *cap, *r)";
        fn bupd_count_c(t: *mut JoinTables) -> u32 = "t->nbupd";
        fn sort_bupd_c(t: *mut JoinTables) =
            "qsort(t->bupd, t->nbupd, sizeof(*t->bupd), join_bupd_cmp)";
        fn walk_bupd_c(t: *mut JoinTables) -> *const BupdRecord = "t->bupd";
        fn push_navt_c(t: *mut JoinTables, cap: &mut u32, r: &NavtRecord) -> c_int =
            "JOIN_PUSH(t->navt, t->nnavt, *cap, *r)";
        fn sort_navt_c(t: *mut JoinTables) =
            "qsort(t->navt, t->nnavt, sizeof(*t->navt), join_navt_cmp)";
        fn push_pose_c(t: *mut JoinTables, cap: &mut u32, r: &PoseRecord) -> c_int =
            "JOIN_PUSH(t->pose, t->npose, *cap, *r)";
        fn pose_count_c(t: *mut JoinTables) -> u32 = "t->npose";
        fn sort_pose_c(t: *mut JoinTables) =
            "qsort(t->pose, t->npose, sizeof(*t->pose), join_pose_cmp)";
        fn walk_pose_c(t: *mut JoinTables) -> *const PoseRecord = "t->pose";
        fn push_shield_c(t: *mut JoinTables, cap: &mut u32, r: &ShieldRecord) -> c_int =
            "JOIN_PUSH(t->shield, t->nshield, *cap, *r)";
        fn sort_shield_c(t: *mut JoinTables) =
            "qsort(t->shield, t->nshield, sizeof(*t->shield), join_shield_cmp)";
        fn push_nav_c(t: *mut JoinTables, cap: &mut u32, r: &NavRecord) -> c_int =
            "JOIN_PUSH(t->nav, t->nnav, *cap, *r)";
        fn sort_nav_c(t: *mut JoinTables) =
            "qsort(t->nav, t->nnav, sizeof(*t->nav), join_nav_cmp)";
        fn walk_nav_c(t: *mut JoinTables) -> *const NavRecord = "t->nav";
        fn push_attn_c(t: *mut JoinTables, cap: &mut u32, r: &AttnRecord) -> c_int =
            "JOIN_PUSH(t->attn, t->nattn, *cap, *r)";
        fn sort_attn_c(t: *mut JoinTables) =
            "qsort(t->attn, t->nattn, sizeof(*t->attn), join_attn_cmp)";
        fn sort_region_c(t: *mut JoinTables) =
            "qsort(t->region, t->nregion, sizeof(*t->region), join_region_cmp)";
        fn walk_region_c(t: *mut JoinTables) -> *const RegionRecord = "t->region";
        fn sort_flight_c(t: *mut JoinTables) =
            "qsort(t->flight, t->nflight, sizeof(*t->flight), join_flight_cmp)";
        fn sort_spline_c(t: *mut JoinTables) =
            "qsort(t->spline, t->nspline, sizeof(*t->spline), join_spline_cmp)";
        fn sort_agent_c(t: *mut JoinTables) =
            "qsort(t->agent, t->nagent, sizeof(*t->agent), join_agent_cmp)";
        fn sort_agcb_c(t: *mut JoinTables) =
            "qsort(t->agcb, t->nagcb, sizeof(*t->agcb), join_agcb_cmp)";
        fn sort_pbnk_c(t: *mut JoinTables) =
            "qsort(t->pbnk, t->npbnk, sizeof(*t->pbnk), join_pbnk_cmp)";
        fn sort_ares_c(t: *mut JoinTables) =
            "qsort(t->ares, t->nares, sizeof(*t->ares), join_ares_cmp)";
        fn undk_count_c(t: *mut JoinTables) -> u32 = "t->nundk";
        fn sort_undk_c(t: *mut JoinTables) =
            "qsort(t->undk, t->nundk, sizeof(*t->undk), join_undk_cmp)";
        fn sort_agtt_c(t: *mut JoinTables) =
            "qsort(t->agtt, t->nagtt, sizeof(*t->agtt), join_agtt_cmp)";
        fn sort_route_c(t: *mut JoinTables) =
            "qsort(t->route, t->nroute, sizeof(*t->route), join_route_cmp)";
        fn sort_param_c(t: *mut JoinTables) =
            "qsort(t->param, t->nparam, sizeof(*t->param), join_param_cmp)";
        fn push_dock_c(t: *mut JoinTables, cap: &mut u32, r: &DockRecord) -> c_int =
            "JOIN_PUSH(t->dock, t->ndock, *cap, *r)";
        fn sort_dock_c(t: *mut JoinTables) =
            "qsort(t->dock, t->ndock, sizeof(*t->dock), join_dock_cmp)";
        fn sort_steer_c(t: *mut JoinTables) =
            "qsort(t->steer, t->nsteer, sizeof(*t->steer), join_steer_cmp)";
        fn sort_steerpt_c(t: *mut JoinTables) =
            "qsort(t->steerpt, t->nsteerpt, sizeof(*t->steerpt), join_route_cmp)";
        fn sort_solver_c(t: *mut JoinTables) =
            "qsort(t->solver, t->nsolver, sizeof(*t->solver), join_solver_cmp)";
        fn sort_pcsv_c(t: *mut JoinTables) =
            "qsort(t->pcsv, t->npcsv, sizeof(*t->pcsv), join_solver_cmp)";
        fn sort_splm_c(t: *mut JoinTables) =
            "qsort(t->splm, t->nsplm, sizeof(*t->splm), join_splm_cmp)";
        fn sort_splme_c(t: *mut JoinTables) =
            "qsort(t->splme, t->nsplme, sizeof(*t->splme), join_splme_cmp)";
        fn sort_splmseg_c(t: *mut JoinTables) =
            "qsort(t->splmseg, t->nsplmseg, sizeof(*t->splmseg), join_splmseg_cmp)";
        fn sort_bullet_c(t: *mut JoinTables) =
            "qsort(t->bullet, t->nbullet, sizeof(*t->bullet), join_bullet_cmp)";
        fn undk_c(t: *mut JoinTables, i: u32) -> *const UndkRecord = "&t->undk[i]";
        // The shared C handles and Win32 thread entry are also used by mixed builds.
        fn pool_done_c() -> Address = "jcw_done";
        fn set_pool_done_c(event: Address) = "jcw_done = event";
        fn pool_event_c() -> Address = "CreateEventW(NULL, FALSE, FALSE, NULL)";
        fn pool_spawn_c(go: Address) -> Address =
            "CreateThread(NULL, 4u << 20, jcw_thread, go, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL)";
        fn pool_close_c(handle: Address) = "CloseHandle(handle)";
        fn pool_publish_c(go: Address) = "jcw_go[jcw_pool_n++] = go";
        fn t1x_set_runtime_c(i: c_uint, runtime: u64) = "join_t1x.runtime[i] = runtime";
        fn t1x_set_portable_c(i: c_uint, portable: u64) = "join_t1x.portable[i] = portable";
        fn t1x_publish_c(n: c_uint) = "join_t1x.n = n";
        fn t1x_rows_c() -> c_uint = "join_t1x.nrows";
        fn t1x_row_c(i: c_uint) -> CText = "join_t1x.rows[i]";
        fn t1_free_c() = "free(join_t1.items)";
        fn t1_clear_c() = "memset(&join_t1, 0, sizeof(join_t1))";
        fn t1x_clear_c() = "memset(&join_t1x, 0, sizeof(join_t1x))";
        fn push_t1_c(item: &T1Item) -> c_int = "JOIN_PUSH(join_t1.items, join_t1.n, join_t1.cap, *item)";
        fn t1_set_tick_c(tick: u64) = "join_t1.tick = tick";
        fn t1_set_listed_c(n: u32) = "join_t1.listed = n";
        fn t1_set_armed_c(armed: c_int) = "join_t1.armed = armed";
        fn query_region_c(q: u64, base: &mut usize, size: &mut usize, state: &mut c_ulong,
                          kind: &mut c_ulong, protect: &mut c_ulong) -> c_int =
            "({ MEMORY_BASIC_INFORMATION m; int ok = VirtualQuery((const void *)(uintptr_t)q, &m, sizeof(m)) != 0; if (ok) { *base = (uintptr_t)m.BaseAddress; *size = m.RegionSize; *state = m.State; *kind = m.Type; *protect = m.Protect; } ok; })";
        fn jobe_switch_test_c() -> Address = "join_jobe_switch_test";
        fn evq_head_test_c() -> Address = "join_evq_head_test";
        fn hwcf_pinned_c() -> c_int = "join_hwcf_fn.pinned";
        fn bind_junction_ctor_c() = "join_hwcf_fn.ctor = (join_hwcf_ctor_fn)(void *)X4P(JOIN_HWCF_CTOR)";
        fn bind_junction_insert_c() = "join_hwcf_fn.insert = (join_hwcf_insert_fn)(void *)X4P(JOIN_HWCF_INSERT)";
        fn bind_junction_dtor_c() = "join_hwcf_fn.dtor = (join_hwcf_dtor_fn)(void *)X4P(JOIN_HWCF_DTOR)";
        fn smov_pinned_c() -> c_int = "join_smov_fn.pinned";
        fn bind_smov_allocator_c() = "join_smov_fn.alloc = (join_smov_alloc_fn)(void *)X4P(JOIN_SMOV_ALLOC)";
    }
    c_vars {
        // Native callback table. The C tests install and restore individual slots by their original names.
        set_animation: Option<extern "C" fn(Address, Address, Address)> = "join_anis_set";
        push_stage: Option<extern "C" fn(Address, usize)> = "join_anis_push";
        attach_listener: Option<extern "C" fn(Address, u32, Address, c_uint) -> c_int> = "join_anil_make";
        put_shooter: Option<extern "C" fn(Address, u64, u64)> = "join_noticed_add";
        add_spec: Option<extern "C" fn(Address, *const SpecRecord)> = "join_spec_add";
        attention_flag: Option<extern "C" fn(Address, u32, c_int) -> u8> = "join_attn_flag";
        set_attention: Option<extern "C" fn(Address, u32)> = "join_set_attention";
        compute_attention: Option<extern "C" fn(Address) -> u32> = "join_attn_compute";
        make_tick_listener: Option<extern "C" fn(u32, Address, c_uint) -> Address> = "join_anit_make";
        delete_tick_listener: Option<extern "C" fn(Address)> = "join_anit_delete";
        tick_listener_key: Option<extern "C" fn(Address) -> u64> = "join_anit_key";
        name_tick: Option<extern "C" fn(Address, Address)> = "join_anit_name";
        lock_zone: Option<extern "C" fn(c_int)> = "join_zref_lock";
        add_zone: Option<extern "C" fn(Address)> = "join_zref_add";
        start_animation: Option<extern "C" fn(*mut void)> = "join_npca_start";
        lock_unit: Option<extern "C" fn(*mut void, c_int)> = "join_grav_lock";
        find_unit: Option<extern "C" fn(*mut void, u64) -> *mut void> = "join_grav_lookup";
        passive_unit: Option<extern "C" fn(*mut void, *mut void) -> *mut void> = "join_grav_passive_new";
        is_class: Option<extern "C" fn(Address, u32) -> c_int> = "join_ks_isa";
        defer_event: Option<extern "C" fn(*mut void, *mut void, f64)> = "join_defr_post";
        lock_queue: Option<extern "C" fn(*mut void, c_int)> = "join_gravq_cs";
        avdc_on: c_int = "join_avdc_on";
        avdc_at: u64 = "join_avdc_at";
        avdc_forgot: u64 = "join_avdc_forgot";
        avdc_models_seen: u64 = "join_avdc_models_seen";
        avdc_t2: u64 = "join_avdc_t2";
        sjob_on: c_int = "join_sjob_on";
        sjob_dropped: u64 = "join_sjob_dropped";
        sjob_running: u64 = "join_sjob_running";
        sjob_refused: u64 = "join_sjob_refused";
        sjob_pending: c_uint = "join_sjob_pending";
        dockp_on: c_int = "join_dockp_on";
        dockp_written: u64 = "join_dockp_written";
        dockp_equal: u64 = "join_dockp_equal";
        dockp_missing: u64 = "join_dockp_missing";
        dockp_unmapped: u64 = "join_dockp_unmapped";
        // admit/ (cx-scripts)
        viewf_write: c_int = "join_viewf_write";
        viewf_bits: u32 = "join_viewf_bits";
        bupd_missing: u64 = "join_bupd_missing";
        bupd_shape: u64 = "join_bupd_shape";
        bupd_equal: u64 = "join_bupd_equal";
        bupd_written: u64 = "join_bupd_written";
        // admit/ (cx-join3)
        anit_on: c_int = "join_anit_on";
        anit_sources: u64 = "join_anit_sources";
        anit_equal: u64 = "join_anit_equal";
        anit_removed: u64 = "join_anit_removed";
        anit_dropped: u64 = "join_anit_dropped";
        anit_made: u64 = "join_anit_made";
        anit_other: u64 = "join_anit_other";
        viewf_nkeep: u32 = "join_viewf_nkeep";
        viewf_keep_cap: u32 = "join_viewf_keep_cap";
        ks_n: u32 = "join_ks_n";
        viewf_hist_n: c_uint = "join_viewf_hist_n";
        ks_on: c_int = "join_ks_on";
        viewf_hist_other: u64 = "join_viewf_hist_other";
        ks_listed: u64 = "join_ks_listed";
        ks_pending: u64 = "join_ks_pending";
        ks_spec: u64 = "join_ks_spec";
        ks_missing: u64 = "join_ks_missing";
        ks_over: u64 = "join_ks_over";
        bul_session: u64 = "join_bul_session";
        bul_own: u64 = "join_bul_own";
        bul_paired: u64 = "join_bul_paired";
        bul_missing: u64 = "join_bul_missing";
        bul_extra: u64 = "join_bul_extra";
        bul_apart: u64 = "join_bul_apart";
        bul_clock: u64 = "join_bul_clock";
        bul_clock_missing: u64 = "join_bul_clock_missing";
        bul_flight: u64 = "join_bul_flight";
        bul_flight_missing: u64 = "join_bul_flight_missing";
        noticed_written: u64 = "join_noticed_written";
        noticed_missing: u64 = "join_noticed_missing";
        noticed_unkeyed: u64 = "join_noticed_unkeyed";
        gun_target: u64 = "join_gun_target";
        gun_target_missing: u64 = "join_gun_target_missing";
        gun_aim: u64 = "join_gun_aim";
        gun_aim_missing: u64 = "join_gun_aim_missing";
        gun_unkeyed: u64 = "join_gun_unkeyed";
        barrel_written: u64 = "join_barrel_written";
        barrel_missing: u64 = "join_barrel_missing";
        barrel_refused: u64 = "join_barrel_refused";
        attn_set_on: c_int = "join_attn_set_on";
        attn_states_on: c_int = "join_attn_states_on";
        attn_leave_on: c_int = "join_attn_leave_on";
        attn_arrive_on: c_int = "join_attn_arrive_on";
        attn_high_n: c_uint = "join_attn_high_n";
        attn_high: u64 = "join_attn_high";
        attn_view_levels: u64 = "join_attn_view_levels";
        attn_view_parents: u64 = "join_attn_view_parents";
        attn_set_calls: u64 = "join_attn_set_calls";
        attn_set_dropped: u64 = "join_attn_set_dropped";
        attn_set_kept: u64 = "join_attn_set_kept";
        attn_set_refused: u64 = "join_attn_set_refused";
        attn_set_loaded: u64 = "join_attn_set_loaded";
        attn_states_apart: u64 = "join_attn_states_apart";
        attn_states_unsettled: u64 = "join_attn_states_unsettled";
        attn_states_computed: u64 = "join_attn_states_computed";
        attn_states_calls: u64 = "join_attn_states_calls";
        attn_states_loaded: u64 = "join_attn_states_loaded";
        attn_states_drift: u64 = "join_attn_states_drift";
        attn_leave_calls: u64 = "join_attn_leave_calls";
        attn_leave_loaded: u64 = "join_attn_leave_loaded";
        attn_leave_drift: u64 = "join_attn_leave_drift";
        attn_arrive_calls: u64 = "join_attn_arrive_calls";
        attn_arrive_loaded: u64 = "join_attn_arrive_loaded";
        attn_arrive_drift: u64 = "join_attn_arrive_drift";
        // admit/ (cx-join2)
        grav_dead_on: c_int = "join_grav_dead_on";
        gravn_extra_on: c_int = "join_gravn_extra_on";
        gravn_kept: u64 = "join_gravn_kept";
        shoot_far_on: c_int = "join_shoot_far_on";
        shoot_far_written: u64 = "join_shoot_far_written";

        // admit/ (cx-join)
        hwcf_on: c_int = "join_hwcf_on";
        hwcf_unread: u32 = "join_hwcf_unread";
        hwcf_highways: u64 = "join_hwcf_highways";
        hwcf_equal: u64 = "join_hwcf_equal";
        hwcf_rewritten: u64 = "join_hwcf_rewritten";
        hwcf_built: u64 = "join_hwcf_built";
        hwcf_destroyed: u64 = "join_hwcf_destroyed";
        hwcf_missing: u64 = "join_hwcf_missing";
        navt_missing: u64 = "join_navt_missing";
        navt_written: u64 = "join_navt_written";
        navt_equal: u64 = "join_navt_equal";
        gravp_restored: u64 = "join_gravp_restored";
        gravp_checked: u64 = "join_gravp_checked";
        gravp_gone: u64 = "join_gravp_gone";
        gravp_moved: u64 = "join_gravp_moved";
        gravp_moved_pose: u64 = "join_gravp_moved_pose";
        gravp_late: u64 = "join_gravp_late";
        gravp_settled_extra: u64 = "join_gravp_settled_extra";
        gravp_stale: u64 = "join_gravp_stale";
        gravp_progress: u64 = "join_gravp_progress";
        gravp_step: u32 = "join_gravp_step";
        gravp_settled_on: c_int = "join_gravp_settled_on";
        view_skip: c_uint = "join_view_skip";
        parent_last: u64 = "join_parent_last";
        viewk_given: u64 = "join_viewk_given";
        viewk_last: u64 = "join_viewk_last";
        gravd_kept: u64 = "join_gravd_kept";
        gravd_keep_dropped: u64 = "join_gravd_keep_dropped";
        gravb_written: u64 = "join_gravb_written";
        gravb_equal: u64 = "join_gravb_equal";
        gravb_missing: u64 = "join_gravb_missing";
        gravb_unmapped: u64 = "join_gravb_unmapped";
        viewl_on: c_int = "join_viewl_on";
        viewl_entered: u64 = "join_viewl_entered";
        viewl_left: u64 = "join_viewl_left";
        viewl_equal: u64 = "join_viewl_equal";
        viewl_other: u64 = "join_viewl_other";
        viewl_missing: u64 = "join_viewl_missing";
        ikv_why: c_uint = "join_ikv_why";
        ikv_seen: usize = "join_ikv_seen";
        ikv_written: u64 = "join_ikv_written";
        ikv_equal: u64 = "join_ikv_equal";
        ikv_missing: u64 = "join_ikv_missing";
        ikv_shape: u64 = "join_ikv_shape";
        anis_on: c_int = "join_anis_on";
        anis_apart: u64 = "join_anis_apart";
        anis_written: u64 = "join_anis_written";
        anis_equal: u64 = "join_anis_equal";
        anis_missing: u64 = "join_anis_missing";
        anis_shape: u64 = "join_anis_shape";
        anis_absent: u64 = "join_anis_absent";
        anis_state_on: c_int = "join_anis_state_on";
        anis_restated: u64 = "join_anis_restated";
        anis_requeued: u64 = "join_anis_requeued";
        anis_unplaced: u64 = "join_anis_unplaced";
        anis_drift: u64 = "join_anis_drift";
        anis_ids: u64 = "join_anis_ids";
        anil_made: u64 = "join_anil_made";
        anil_equal: u64 = "join_anil_equal";
        anil_unknown: u64 = "join_anil_unknown";
        anil_conflict: u64 = "join_anil_conflict";
        ecos_on: c_int = "join_ecos_on";
        ecos_written: u64 = "join_ecos_written";
        ecos_equal: u64 = "join_ecos_equal";
        ecos_missing: u64 = "join_ecos_missing";
        trdn_on: c_int = "join_trdn_on";
        trdn_written: u64 = "join_trdn_written";
        trdn_equal: u64 = "join_trdn_equal";
        trdn_missing: u64 = "join_trdn_missing";
        npca_on: c_int = "join_npca_on";
        npca_started: u64 = "join_npca_started";
        npca_written: u64 = "join_npca_written";
        npca_equal: u64 = "join_npca_equal";
        npca_missing: u64 = "join_npca_missing";
        npca_failed: u64 = "join_npca_failed";
        npca_index_differs: u64 = "join_npca_index_differs";
        code_on: c_int = "join_code_on";
        code_written: u32 = "join_code_written";
        code_session_counter: u32 = "join_code_session_counter";
        code_own_counter: u32 = "join_code_own_counter";
        code_session_seed: u32 = "join_code_session_seed";
        code_own_seed: u32 = "join_code_own_seed";
        code_resume_draws: u32 = "join_code_resume_draws";
        code_resume_held: u32 = "join_code_resume_held";
        code_resume_open: c_int = "join_code_resume_open";
        engr_on: c_int = "join_engr_on";
        engr_written: u64 = "join_engr_written";
        engr_equal: u64 = "join_engr_equal";
        engr_missing: u64 = "join_engr_missing";
        turt_written: u64 = "join_turt_written";
        turt_equal: u64 = "join_turt_equal";
        turt_missing: u64 = "join_turt_missing";
        bayf_written: u64 = "join_bayf_written";
        bayf_equal: u64 = "join_bayf_equal";
        bayf_missing: u64 = "join_bayf_missing";
        smov_created: u64 = "join_smov_created";
        smov_written: u64 = "join_smov_written";
        smov_equal: u64 = "join_smov_equal";
        smov_other: u64 = "join_smov_other";
        smov_missing: u64 = "join_smov_missing";
        omgs_nmask: c_uint = "join_omgs_nmask";
        omgs_on: c_int = "join_omgs_on";
        omgs_written: u64 = "join_omgs_written";
        omgs_equal: u64 = "join_omgs_equal";
        omgs_missing: u64 = "join_omgs_missing";
        omgs_vec_cleared: u64 = "join_omgs_vec_cleared";
        omgs_vec_equal: u64 = "join_omgs_vec_equal";
        omgs_vec_kept: u64 = "join_omgs_vec_kept";
        omgs_vec_differs: u64 = "join_omgs_vec_differs";
        resv_on: c_int = "join_resv_on";
        resv_written: u64 = "join_resv_written";
        resv_equal: u64 = "join_resv_equal";
        resv_missing: u64 = "join_resv_missing";
        resv_extra: u64 = "join_resv_extra";
        zref_on: c_int = "join_zref_on";
        zref_written: u64 = "join_zref_written";
        zref_equal: u64 = "join_zref_equal";
        zref_made: u64 = "join_zref_made";
        zref_missing: u64 = "join_zref_missing";
        zref_extra: u64 = "join_zref_extra";
        zref_higher: u64 = "join_zref_higher";
        conn_on: c_int = "join_conn_on";
        conn_written: u64 = "join_conn_written";
        conn_equal: u64 = "join_conn_equal";
        conn_missing: u64 = "join_conn_missing";
        conn_conflict: u64 = "join_conn_conflict";
        conn_left: u64 = "join_conn_left";
        warp_on: c_int = "join_warp_on";
        warp_written: u64 = "join_warp_written";
        warp_equal: u64 = "join_warp_equal";
        warp_missing: u64 = "join_warp_missing";
        warp_extra: u64 = "join_warp_extra";
        lstn_on: c_int = "join_lstn_on";
        lstn_groups: u64 = "join_lstn_groups";
        lstn_written: u64 = "join_lstn_written";
        lstn_equal: u64 = "join_lstn_equal";
        lstn_missing: u64 = "join_lstn_missing";
        lstn_partial: u64 = "join_lstn_partial";
        lstn_dup: u64 = "join_lstn_dup";
        lstn_cues: u64 = "join_lstn_cues";
        lstn_over: u64 = "join_lstn_over";
        srcs_on: c_int = "join_srcs_on";
        srcs_kinds: c_uint = "join_srcs_kinds";
        srcs_capn: u32 = "join_srcs_capn";
        srcs_contexts: u64 = "join_srcs_contexts";
        srcs_added: u64 = "join_srcs_added";
        srcs_removed: u64 = "join_srcs_removed";
        srcs_equal: u64 = "join_srcs_equal";
        srcs_missing: u64 = "join_srcs_missing";
        srcs_dup: u64 = "join_srcs_dup";
        srcs_unmapped: u64 = "join_srcs_unmapped";
        srcs_values: u64 = "join_srcs_values";
        srcs_valueless: u64 = "join_srcs_valueless";
        // capture/ (cx-join2)
        acct_on: c_int = "join_acct_on";
        acct_written: u64 = "join_acct_written";
        acct_equal: u64 = "join_acct_equal";
        acct_missing: u64 = "join_acct_missing";
        acct_unknown: u64 = "join_acct_unknown";
        kids_on: c_int = "join_kids_on";
        kids_written: u64 = "join_kids_written";
        kids_equal: u64 = "join_kids_equal";
        kids_apart: u64 = "join_kids_apart";
        kids_missing: u64 = "join_kids_missing";
        door_on: c_int = "join_door_on";
        door_written: u64 = "join_door_written";
        door_equal: u64 = "join_door_equal";
        door_missing: u64 = "join_door_missing";
        bclk_on: c_int = "join_bclk_on";
        bclk_written: u64 = "join_bclk_written";
        bclk_own: u64 = "join_bclk_own";
        bclk_carried_left: c_int = "bclk_carried_left";
        defr_on: c_int = "join_defr_on";
        defr_posted: u64 = "join_defr_posted";
        defr_unmatched: u64 = "join_defr_unmatched";
        defr_missing: u64 = "join_defr_missing";
        defr_alloc: u64 = "join_defr_alloc";
        defr_cap_other: u32 = "join_defr_cap_other";
        defr_cap_unkeyed: u32 = "join_defr_cap_unkeyed";
        defr_cap_class: u32 = "join_defr_cap_class";
        dkey_removed: u64 = "join_dkey_removed";
        dkey_equal: u64 = "join_dkey_equal";
        dkey_lacking: u64 = "join_dkey_lacking";
        dkey_missing: u64 = "join_dkey_missing";
        dron_on: c_int = "join_dron_on";
        dron_written: u64 = "join_dron_written";
        dron_equal: u64 = "join_dron_equal";
        dron_missing: u64 = "join_dron_missing";
        refp_on: c_int = "join_refp_on";
        refp_written: u64 = "join_refp_written";
        refp_equal: u64 = "join_refp_equal";
        refp_apart: u64 = "join_refp_apart";
        refp_missing: u64 = "join_refp_missing";
        spwn_on: c_int = "join_spwn_on";
        spwn_written: u64 = "join_spwn_written";
        spwn_equal: u64 = "join_spwn_equal";
        spwn_apart: u64 = "join_spwn_apart";
        spwn_missing: u64 = "join_spwn_missing";
        bnds_on: c_int = "join_bnds_on";
        bnds_written: u64 = "join_bnds_written";
        bnds_equal: u64 = "join_bnds_equal";
        bnds_missing: u64 = "join_bnds_missing";
        spwn_vt: usize = "join_spwn_vt";
        spwn_area_vt: usize = "join_spwn_area_vt";
        fobj_on: c_int = "join_fobj_on";
        fobj_groups: u64 = "join_fobj_groups";
        fobj_written: u64 = "join_fobj_written";
        fobj_equal: u64 = "join_fobj_equal";
        fobj_missing: u64 = "join_fobj_missing";
        fobj_conflict: u64 = "join_fobj_conflict";
        fobj_inserted: u64 = "join_fobj_inserted";
        pmod_on: c_int = "join_pmod_on";
        pmod_written: u64 = "join_pmod_written";
        pmod_equal: u64 = "join_pmod_equal";
        pmod_missing: u64 = "join_pmod_missing";
        need_on: c_int = "join_need_on";
        need_seen: u64 = "join_need_seen";
        need_filled: u64 = "join_need_filled";
        need_equal: u64 = "join_need_equal";
        need_patched: u64 = "join_need_patched";
        need_apart: u64 = "join_need_apart";
        need_missing: u64 = "join_need_missing";
        fobj_region_vt: usize = "join_fobj_region_vt";
        pmod_vt: usize = "join_pmod_vt";
        need_vt: usize = "join_need_vt";
        shgr_on: c_int = "join_shgr_on";
        shpw_on: c_int = "join_shpw_on";
        rcnt_on: c_int = "join_rcnt_on";
        shgr_nwait: u32 = "join_shgr_nwait";
        shpw_mask: c_uint = "join_shpw_mask";
        shgr_wait_until: u64 = "join_shgr_wait_until";
        shgr_written: u64 = "join_shgr_written";
        shgr_equal: u64 = "join_shgr_equal";
        shgr_missing: u64 = "join_shgr_missing";
        shgr_late_written: u64 = "join_shgr_late_written";
        shgr_late_left: u64 = "join_shgr_late_left";
        shgr_expired: u64 = "join_shgr_expired";
        shpw_written: u64 = "join_shpw_written";
        shpw_equal: u64 = "join_shpw_equal";
        shpw_missing: u64 = "join_shpw_missing";
        stnw_mask: c_uint = "join_stnw_mask";
        stnw_written: u64 = "join_stnw_written";
        stnw_equal: u64 = "join_stnw_equal";
        stnw_missing: u64 = "join_stnw_missing";
        viewm_on: c_int = "join_viewm_on";
        viewm_written: u64 = "join_viewm_written";
        viewm_equal: u64 = "join_viewm_equal";
        viewm_zeroed: u64 = "join_viewm_zeroed";
        viewm_missing: u64 = "join_viewm_missing";
        rcnt_higher: u64 = "join_rcnt_higher";
        rcnt_equal: u64 = "join_rcnt_equal";
        rcnt_kept: u64 = "join_rcnt_kept";
        rcnt_missing: u64 = "join_rcnt_missing";
        rcnt_held_objects: u64 = "join_rcnt_held_objects";
        rcnt_held_refs: u64 = "join_rcnt_held_refs";
        rcnt_event_objects: u64 = "join_rcnt_event_objects";
        rcnt_event_refs: u64 = "join_rcnt_event_refs";
        rcnt_event_alone: u64 = "join_rcnt_event_alone";
        agcb_nav_on: c_int = "join_agcb_nav_on";
        probe_roles_on: c_int = "join_probe_roles_on";
        ares_on: c_int = "join_ares_on";
        ldc_written: u64 = "join_ldc_written";
        ldc_equal: u64 = "join_ldc_equal";
        ldc_missing: u64 = "join_ldc_missing";
        ldc_shape: u64 = "join_ldc_shape";
        pbnk_written: u64 = "join_pbnk_written";
        pbnk_equal: u64 = "join_pbnk_equal";
        pbnk_missing: u64 = "join_pbnk_missing";
        pbnk_unmapped: u64 = "join_pbnk_unmapped";
        agcb_written: u64 = "join_agcb_written";
        agcb_equal: u64 = "join_agcb_equal";
        agcb_missing: u64 = "join_agcb_missing";
        ares_written: u64 = "join_ares_written";
        ares_equal: u64 = "join_ares_equal";
        ares_missing: u64 = "join_ares_missing";
        ares_unmapped: u64 = "join_ares_unmapped";
        agtt_written: u64 = "join_agtt_written";
        agtt_equal: u64 = "join_agtt_equal";
        agtt_missing: u64 = "join_agtt_missing";
        // part 39
        seen_count: c_uint = "join_bupd_seen_n";
        timing_count: c_uint = "jcw_n";
        capture_now: f64 = "jcw_now";
        pool_count: c_uint = "jcw_pool_n";
        pool_want: c_uint = "jcw_pool_want";
        undk_on: c_int = "join_undk_on";
        forced_ref_on: c_int = "join_forced_ref_on";
        fence_ticks_on: c_int = "join_fence_ticks_on";
        storage_ticks_on: c_int = "join_storage_ticks_on";
        undk_written: u64 = "join_undk_written";
        undk_equal: u64 = "join_undk_equal";
        undk_missing: u64 = "join_undk_missing";
        undk_unmapped: u64 = "join_undk_unmapped";
        mapped_lo: u64 = "join_mapped_lo";
        mapped_hi: u64 = "join_mapped_hi";
        private_lo: u64 = "join_private_lo";
        private_hi: u64 = "join_private_hi";
        low_heap: c_int = "join_low_heap";
    }
    constants {
        #[c_define] JOIN_ANIS_STATE_SET = x4::data::animation_controller::proposed::function::SET_STATE.rva;
        #[c_define] JOIN_ANIS_LISTENERS_OFF = x4::data::event_source::proposed::function::DROP_LISTENER.rva;
        #[c_define] JOIN_ANIS_QUEUE_PUSH = x4::data::small_vector::proposed::function::PUSH_BACK.rva;
        #[c_define] JOIN_ANIL_PUSH = x4::data::sequence_control_unit::proposed::function::ADD_LISTENER.rva;
        #[c_define] JOIN_ANIL_COCKPIT_CTOR = x4::data::cockpit_state_listener::proposed::function::CONSTRUCT.rva;
        #[c_define] JOIN_ANIL_FENCE_CTOR = x4::data::docking_bay_fence_state_listener::proposed::function::CONSTRUCT.rva;
        #[c_define = "0x28u"] JOIN_ANIL_SIZE = x4::data::state_listener::proposed::SIZE;
        #[c_define] JOIN_SPEC_ADD = x4::data::component::function::ADD_CACHE_SPECIFICATION.rva;
        #[c_define] JOIN_SET_ATTENTION = x4::data::component::function::SET_ATTENTION.rva;
        #[c_define = "(0x1580u / 8u)"] JOIN_ATTN_NEED_SLOT = x4::data::component::slot::ATTENTION_STATE_NEEDED.0;
        #[c_define = "(0x1588u / 8u)"] JOIN_ATTN_STATE_SLOT = x4::data::component::slot::ATTENTION_STATE.0;
        #[c_define = "(0x15f8u / 8u)"] JOIN_ATTN_COMPUTE_SLOT = x4::data::component::slot::COMPUTE_ATTENTION.0;
        #[c_define] JOIN_ANIT_DEFAULT_NAME = x4::data::animation_ticked_event::global::DEFAULT_NAME.rva;
        #[c_define] JOIN_ANIT_STRING_COPY = x4::data::std_string::proposed::function::COPY_CONSTRUCT.rva;
        #[c_define = "0x11b0u"] JOIN_ANIT_STATE_KEY = x4::data::state_listener::proposed::slot::STATE_KEY.offset();
        #[c_define] JOIN_ZREF_LOCK = x4::data::zone::global::REFERENCE_LOCK.rva;
        #[c_define] JOIN_ZREF_ENTER = x4::data::image::global::IMPORT_ENTER_CRITICAL_SECTION.rva;
        #[c_define] JOIN_ZREF_LEAVE = x4::data::pathing_manager::global::ORDER_UNLOCK_IMPORT.rva;
        #[c_define] JOIN_ZREF_ADD = x4::data::zone::proposed::function::REFERENCE_ADD.rva;
        #[c_define] JOIN_NPCA_START = x4::data::npc::proposed::function::START_ANIMATION.rva;
        #[c_define] JOIN_GRAV_LOOKUP = x4::data::gravidar::function::FIND_UNIT.rva;
        #[c_define] JOIN_GRAV_PASSIVE_NEW = x4::data::gravidar::proposed::function::NEW_PASSIVE_UNIT.rva;
        #[c_define = "0x11e8u"] JOIN_KS_ISA = x4::data::component::slot::IS_CLASS.offset();
        JOIN_AVDC_STEER_TIME = avdc::STEER_TIME;
        JOIN_AVDC_STEER_CONTACTS = avdc::STEER_CONTACTS;
        JOIN_AVDC_SPLINE_TIME = avdc::SPLINE_TIME;
        JOIN_AVDC_SPLINE_CONTACTS = avdc::SPLINE_CONTACTS;
        JOIN_AVDC_CONTACT = avdc::CONTACT;
        JOIN_AVDC_CONTACTS_MAX = avdc::CONTACTS_MAX;
        JOIN_AVDC_ITEMS = avdc::ITEMS;
        #[c_define = "0x388u"] JOIN_SJOB_AT = avdc::SJOB_AT;
        #[c_define = "0x58u"] JOIN_SJOB_DONE = avdc::SJOB_DONE;
        #[c_define = "0xec7200u"] JOIN_SJOB_STEP = avdc::SJOB_STEP;
        #[c_define = "0xa14u"] JOIN_STNW_FLOAT = ship_state::STNW_FLOAT;
        #[c_define = "2u"] JOIN_SHPW_TRAFFIC = ship_state::SHPW_TRAFFIC;
        #[c_define = "1"] JOIN_STNW_STATION = ship_state::STNW_STATION;
        #[c_define = "2"] JOIN_STNW_SHIP = ship_state::STNW_SHIP;
        #[c_define = "0x50u"] JOIN_VIEWM_AT = views_grav::VIEWM_AT;
        #[c_define = "0x20u"] JOIN_VIEWM_BYTES = views_grav::VIEWM_BYTES;
        // admit/ (cx-scripts)
        #[c_define = "0x280u"] JOIN_HULL = x4_needs::HULL;
        #[c_define = "0xa58u"] JOIN_BUPD_FIELD = x4_needs::BUPD_FIELD;
        // admit/ (cx-join3)
        #[c_define = "48u"] JOIN_EVQT_ODD = anit::ODD;
        JOIN_WATCH_PARENT = x4_needs::WATCH_PARENT;
        #[c_define = "32u"] JOIN_VIEWF_HIST = av::HIST;
        #[c_define = "0x79u"] JOIN_KS_ANY = x4_needs::KS_ANY;
        #[c_define = "1024u"] JOIN_KS_MAX = av::KS_MAX;
        #[c_define = "48u"] JOIN_BULLET_LINES = av::BULLET_LINES;
        #[c_define = "0x1ecu"] JOIN_ATTENTION = x4_needs::ATTENTION;
        #[c_define = "0x2e0u"] JOIN_ATTENTION_DUE = x4_needs::ATTENTION_DUE;
        #[c_define = "0xd1u"] JOIN_ATTN_OWN = x4_needs::ATTN_OWN;
        #[c_define = "0x118u"] JOIN_ATTN_VIEW = x4_needs::ATTN_VIEW;
        #[c_define = "0x80u"] JOIN_ATTN_VIEW_STRIDE = x4_needs::ATTN_VIEW_STRIDE;
        #[c_define = "7u"] JOIN_ATTN_HIGH = attention::HIGH;
        #[c_define = "6u"] JOIN_ATTN_VISIBLE = attention::VISIBLE;
        #[c_define = "9u"] JOIN_ATTN_NEAR = attention::NEAR;
        JOIN_ATTN_SETTLED = attention::SETTLED;
        JOIN_ATTN_DUE = attention::DUE;
        // admit/ (cx-join2)
        #[c_define = "256u"] JOIN_GRAVN_EXTRA_MAX = grav::EXTRA_MAX;

        // admit/ (cx-join)
        WORLD_KEY_CREATED = cp::KEY_CREATED;
        #[c_define = "0x2b2ad60u"] JOIN_REGION_VTABLE = x4_needs::REGION_VTABLE;
        #[c_define = "2u"] JOIN_WORLD_ROWS = admit::WORLD_ROWS;
        JOIN_ROWS = admit::ROWS;
        #[c_define = "0x2b091e0u"] JOIN_HIGHWAY_VTABLE = x4_needs::HIGHWAY_VTABLE;
        #[c_define = "0x650u"] JOIN_HWCF_LIST = x4_needs::HWCF_LIST;
        #[c_define = "0x2b181b0u"] JOIN_HWCF_JUNCTION_VT = x4_needs::HWCF_JUNCTION_VT;
        #[c_define = "0x20u"] JOIN_HWCF_STRIDE = x4_needs::HWCF_STRIDE;
        #[c_define = "0xc8u"] JOIN_NAV_CURSOR = x4_needs::NAV_CURSOR;
        #[c_define = "0xc0u"] JOIN_NAV_REFRESH = x4_needs::NAV_REFRESH;
        #[c_define = "0xd0u"] JOIN_NAV_PARAMS_DUE = x4_needs::NAV_PARAMS_DUE;
        #[c_define = "0xd8u"] JOIN_NAV_PARAMS_ON = x4_needs::NAV_PARAMS_ON;
        WORLD_NAV_SAVED = hn::NAV_SAVED;
        #[c_define = "0"] JOIN_NAVF_CURSOR = hn::CURSOR;
        #[c_define = "1"] JOIN_NAVF_REFRESH = hn::REFRESH;
        #[c_define = "2"] JOIN_NAVF_PARAMS = hn::PARAMS;
        #[c_define = "3"] JOIN_NAVF_PROBE = hn::PROBE;
        #[c_define = "4"] JOIN_NAVF_VECTORS = hn::VECTORS;
        #[c_define = "5"] JOIN_NAVF_REFS = hn::REFS;
        #[c_define = "6"] JOIN_NAVF_MODE = hn::MODE;
        #[c_define = "7"] JOIN_NAVF_ETA = hn::ETA;
        #[c_define = "8"] JOIN_NAVF_LAYER = hn::LAYER;
        #[c_define = "9"] JOIN_NAVF_PENDING = hn::PENDING;
        JOIN_GRAVD_NONE = GRAVD_NONE;
        JOIN_GRAVD_UNMAPPED = GRAVD_UNMAPPED;
        JOIN_VIEWF_INFLIGHT = VIEWF_INFLIGHT;
        JOIN_VIEWF_KEEP = VIEWF_KEEP;
        #[c_define = "6u"] JOIN_GRAVP_SETTLED_KEEP = poses_restore::SETTLED_KEEP;
        #[c_define = "1u"] JOIN_GRAVP_SETTLED_STEPS = poses_restore::SETTLED_STEPS;
        #[c_define = "2u"] JOIN_GRAVP_LOAD_STEPS = poses_restore::LOAD_STEPS;
        #[c_define = "7u"] JOIN_SPEC_ONE_SHOT = poses_restore::SPEC_ONE_SHOT;
        #[c_define = "0x40u"] JOIN_REF_COUNT = poses_restore::REF_COUNT;
        #[c_define = "0x44u"] JOIN_REF_STATE = poses_restore::REF_STATE;
        #[c_define = "0x70u"] JOIN_KEEP_LIVE_PARENT = poses_restore::KEEP_LIVE_PARENT;
        #[c_define = "0x3cu"] JOIN_KEEP_VIEW_WORD = poses_restore::KEEP_VIEW_WORD;
        JOIN_PATH_KIND_MANAGER = PATH_KIND_MANAGER;
        JOIN_PATH_KIND_BATCH = PATH_KIND_BATCH;
        JOIN_PATH_KIND_MEMBER = PATH_KIND_MEMBER;
        JOIN_PATH_KIND_PENDING = PATH_KIND_PENDING;
        JOIN_PATH_LOCAL = PATH_LOCAL;
        #[c_define = "4096u"] JOIN_PATH_BATCHES_MAX = PATH_BATCHES_MAX;
        #[c_define = "1000000u"] JOIN_PATH_LIST_MAX = PATH_LIST_MAX;
        JOIN_FLIGHT_STATE = FLIGHT_STATE;
        JOIN_FLIGHT_SEGMENTS = FLIGHT_SEGMENTS;
        JOIN_FLIGHT_PAIRS = FLIGHT_PAIRS;
        JOIN_FLIGHT_SEGMENT = FLIGHT_SEGMENT;
        JOIN_FLIGHT_PAIRS_PER = FLIGHT_PAIRS_PER;
        JOIN_FLIGHT_OTHER = FLIGHT_OTHER;
        JOIN_FLIGHT_UNCARRIED = FLIGHT_UNCARRIED;
        #[c_define = "0x10u"] JOIN_FLIGHT_BEZIER_AT = FLIGHT_BEZIER_AT;
        #[c_define = "0x2c4f610u"] JOIN_FLIGHT_LINEAR = FLIGHT_LINEAR;
        #[c_define = "0x6fa9000u"] JOIN_FLIGHT_IMAGE = x4::image::IMAGE_SPAN;
        JOIN_AGENT_VALUES = AGENT_VALUES;
        JOIN_AGENT_MADE = AGENT_MADE;
        JOIN_AGENT_FLAGS = AGENT_FLAGS;
        #[c_define = "10u"] JOIN_AGENT_FLAG_COUNT = AGENT_FLAG_COUNT;
        JOIN_ROUTE_REFS = ROUTE_REFS;
        JOIN_ROUTE_DATA = ROUTE_DATA;
        JOIN_ROUTE_POINTS = ROUTE_POINTS;
        JOIN_ROUTE_HEAD = ROUTE_HEAD;
        JOIN_ROUTE_POINT = ROUTE_POINT;
        JOIN_ROUTE_UNMAPPED = ROUTE_UNMAPPED;
        JOIN_ROUTE_SUB = ROUTE_SUB;
        JOIN_ROUTE_CONN = ROUTE_CONN;
        JOIN_ROUTE_SUB_CONN = ROUTE_SUB_CONN;
        JOIN_ROUTE_OTHER = ROUTE_OTHER;
        JOIN_ROUTE_LINEAR = ROUTE_LINEAR;
        JOIN_ROUTE_FORCED = ROUTE_FORCED;
        JOIN_ROUTE_FORCE_BIT = ROUTE_FORCE_BIT;
        JOIN_ROUTE_FORCE_UNMAPPED = ROUTE_FORCE_UNMAPPED;
        #[c_define = "16u"] JOIN_ROUTE_FORCE_AT = ROUTE_FORCE_AT;
        #[c_define = "0xf50u"] JOIN_AGENT_FORCED_REF = route_capture::AGENT_FORCED_REF;
        JOIN_PARAM_ROLES = PARAM_ROLES;
        JOIN_PARAM_SLOT = PARAM_SLOT;
        JOIN_DOCK_VECTORS = DOCK_VECTORS;
        DOCK_CONTROLLER_VTABLE = shapes_flight::DOCK_VTABLE;
        UNDOCK_CONTROLLER_VTABLE = shapes_flight::UNDOCK_VTABLE;
        JOIN_STEER_MODEL = STEER_MODEL;
        JOIN_STEER_STATE = STEER_STATE;
        JOIN_STEER_UNCARRIED0 = STEER_UNCARRIED0;
        JOIN_STEER_POINTS = STEER_POINTS;
        #[c_define = "0x2c4e9c8u"] JOIN_STEER_VTABLE = STEER_VTABLE;
        #[c_define = "2u"] JOIN_STEER_LIST = STEER_LIST;
        #[c_define = "14u"] JOIN_STEER_NRANGES = STEER_NRANGES;
        #[c_define = "47u"] JOIN_STEER_NCLASSES = STEER_NCLASSES;
        JOIN_SOLVER_BYTES = SOLVER_BYTES;
        JOIN_SOLVER_POINTERS = SOLVER_POINTERS;
        JOIN_SOLVER_OVERFLOW = SOLVER_OVERFLOW;
        JOIN_SOLVER_UNKNOWN = SOLVER_UNKNOWN;
        JOIN_BULLET_BYTES = BULLET_BYTES;
        JOIN_BULLET_MOTION = BULLET_MOTION;
        JOIN_BULLET_MACRO = BULLET_MACRO;
        JOIN_BULLET_NO_SHOOTER = BULLET_NO_SHOOTER;
        JOIN_BULLET_NO_MACRO = BULLET_NO_MACRO;
        JOIN_BULLET_NO_MOTION = BULLET_NO_MOTION;
        JOIN_BULLET_BEAM = BULLET_BEAM;
        JOIN_GRAV_BYTES = GRAV_BYTES;
        JOIN_GRAV_LISTS = GRAV_LISTS;
        JOIN_GRAV_ACTIVE = GRAV_ACTIVE;
        JOIN_GRAV_UNCARRIED = GRAV_UNCARRIED;
        JOIN_GRAVC_UNMAPPED = GRAVC_UNMAPPED;
        JOIN_GRAVS_SECTOR = GRAVS_SECTOR;
        JOIN_GRAVS_CURSOR = GRAVS_CURSOR;
        JOIN_GRAVS_LISTED = GRAVS_LISTED;
        JOIN_GRAVS_UNMAPPED = GRAVS_UNMAPPED;
        JOIN_GRAVS_SEEN = GRAVS_SEEN;
        #[c_define = "0x2c67610u"] JOIN_GRAV_ACTIVE_VT = shapes_census::GRAV_ACTIVE_VT;
        #[c_define = "0x2c67660u"] JOIN_GRAV_PASSIVE_VT = shapes_census::GRAV_PASSIVE_VT;
        JOIN_SPLM_BYTES = SPLM_BYTES;
        JOIN_SPLM_ENTRIES = SPLM_ENTRIES;
        JOIN_SPLM_REQUESTS = SPLM_REQUESTS;
        JOIN_SPLM_UNCARRIED = SPLM_UNCARRIED;
        JOIN_SPLME_SPLINE = SPLME_SPLINE;
        JOIN_GRAVN_NONE = GRAVN_NONE;
        JOIN_GRAVP_PRESENT = GRAVP_PRESENT;
        JOIN_GRAVQ_UNMAPPED = GRAVQ_UNMAPPED;
        JOIN_JOBE_CURSOR = JOBE_CURSOR;
        JOIN_EVQT_UNMAPPED = EVQT_UNMAPPED;
        JOIN_EVQT_RUNTIME = EVQT_RUNTIME;
        JOIN_EVQT_PAYLOAD = EVQT_PAYLOAD;
        JOIN_VIEWK_CHILDREN = VIEWK_CHILDREN;
        JOIN_VIEWK_UNMAPPED = VIEWK_UNMAPPED;
        JOIN_VIEWK_UNREAD = VIEWK_UNREAD;
        JOIN_HWCF_MAX = HWCF_MAX;
        #[c_define = "96u"] JCW_MAX = status_write::JCW_MAX;
        #[c_define = "10"] JOIN_NAVF_COUNT = status_write::NAVF_COUNT;
        #[c_define = "(JOIN_AGENT_VALUES + JOIN_AGENT_FLAG_COUNT + 5u + JOIN_AGENT_MADE)"]
        JOIN_AGENT_FIELDS = status_write::AGENT_FIELDS;
        #[c_define = "8u"] JOIN_ATTN_HIGH_IDS = status_write::ATTN_IDS;
        JOIN_HEALTH_SHIELD = HEALTH_SHIELD;
        JOIN_HEALTH_FULL = HEALTH_FULL;
        JOIN_SHIELD_MODS_PRESENT = SHIELD_MODS_PRESENT;
        #[c_define = "0x290u"] JOIN_SHIELD_GROUP = health_read::SHIELD_GROUP;
        #[c_define = "0x10u"] JOIN_SHIELD_BEGIN = health_read::SHIELD_BEGIN;
        #[c_define = "0x28u"] JOIN_SHIELD_RATE = health_read::SHIELD_RATE;
        #[c_define = "0x40u"] JOIN_SHIELD_MAX = health_read::SHIELD_MAX;
        #[c_define = "0x48u"] JOIN_SHIELD_DELAY = health_read::SHIELD_DELAY;
        #[c_define = "0x50u"] JOIN_SHIELD_FACTOR = health_read::SHIELD_FACTOR;
        #[c_define = "0x68u"] JOIN_SHIELD_VALUE = health_read::SHIELD_VALUE;
        #[c_define = "0x70u"] JOIN_SHIELD_CHANGED = health_read::SHIELD_CHANGED;
        #[c_define = "0x90u"] JOIN_SHIELD_SOURCE = health_read::SHIELD_SOURCE;
        #[c_define = "0xa0u"] JOIN_SHIELD_MODS = health_read::SHIELD_MODS;
        #[c_define = "0x18u"] JOIN_SHIELD_MOD_FACTORS = health_read::SHIELD_MOD_FACTORS;
        #[c_define = "0x2b19700u"] JOIN_SHIELD_SOURCE_VT = health_read::SHIELD_SOURCE_VT;
        #[c_define = "0x2c51158u"] JOIN_NAV_VTABLE = health_read::NAV_VTABLE;
        #[c_define = "0x10ba20u"] JOIN_POSE_GETTER_10 = health_read::POSE_GETTER_10;
        #[c_define = "0x46ff70u"] JOIN_POSE_GETTER_20 = health_read::POSE_GETTER_20;
        #[c_define = "0xe247a0u"] JOIN_POSE_GETTER_LINEAR = health_read::POSE_GETTER_LINEAR;
        #[c_define = "0xe237c0u"] JOIN_POSE_GETTER_LINEARV = health_read::POSE_GETTER_LINEARV;
        #[c_define = "0xe27580u"] JOIN_POSE_GETTER_LINEARD = health_read::POSE_GETTER_LINEARD;
        #[c_define = "0xe25cd0u"] JOIN_POSE_GETTER_TSPEED = health_read::POSE_GETTER_TSPEED;
        #[c_define = "0x2c6a270u"] JOIN_LSTN_AI_VT = listener_key::LSTN_AI_VT;
        #[c_define = "0x2c690b8u"] JOIN_LSTN_STACK_VT = listener_key::LSTN_STACK_VT;
        #[c_define = "0x2c75170u"] JOIN_LSTN_CUE_VT = listener_key::LSTN_CUE_VT;
        #[c_define = "4u"] JOIN_LSTN_CUE = listener_key::LSTN_CUE;
        #[c_define = "0x3e0u"] JOIN_NAV_PROBE_DUE = nav_capture::NAV_PROBE_DUE;
        #[c_define = "0x3e8u"] JOIN_NAV_PROBE_ON = nav_capture::NAV_PROBE_ON;
        #[c_define = "0x60u"] JOIN_NAVT_FROM = nav_capture::NAVT_FROM;
        JOIN_NAVT_VECTORS = NAVT_VECTORS;
        WORLD_NAV_BANK_BYTES = NAV_BANK_BYTES;
        WORLD_NAV_UNKNOWN = NAV_UNKNOWN;
        WORLD_KEY_NONE = KEY_NONE;
        JOIN_KEYS_ATTENTION_ALL = KEYS_ATTENTION_ALL;
        JOIN_KEYS_NAV_PROBE = KEYS_NAV_PROBE;
        JOIN_KEYS_NAV_PARAMS = KEYS_NAV_PARAMS;
        JOIN_KEYS_ATTENTION_ACTOR = KEYS_ATTENTION_ACTOR;
        JOIN_KEYS_NAV_ACTOR = KEYS_NAV_ACTOR;
        ACTOR_CAPACITY = ACTORS;
        ATTENTION_ALL_TABLE = ATTENTION_ALL;
        NAV_PROBE_TABLE = NAV_TABLE;
        #[c_define = "PATH_DET_MANAGER"] JOIN_PATH_MANAGER = path_capture::PATH_MANAGER;
        #[c_define = "0x170u"] JOIN_PATH_PENDING = path_capture::PATH_PENDING;
        #[c_define = "0x180u"] JOIN_PATH_VECTORS = path_capture::PATH_VECTORS;
        #[c_define = "0x1b8u"] JOIN_PATH_NEXT = path_capture::PATH_NEXT;
        #[c_define = "0x20u"] JOIN_PATH_BATCH = path_capture::PATH_BATCH;
        PATH_DET_AGENT_OWNER = path_capture::AGENT_OWNER;
        REGION_RNG_FIELDS = path_capture::REGION_FIELDS;
        REGION_RNG_FIELD_MAX = path_capture::REGION_FIELD_MAX;
        REGION_RNG_FIELD_VTABLE = path_capture::DAMAGE_FIELD_VTABLE;
        REGION_RNG_LAST = path_capture::DAMAGE_LAST;
        REGION_RNG_DUE = path_capture::DAMAGE_DUE;
        #[c_define = "0x6a8u"] JOIN_AGENT_WAYPOINTS = flight_read::AGENT_WAYPOINTS;
        #[c_define = "0x6c0u"] JOIN_AGENT_PENDING = flight_read::AGENT_PENDING;
        #[c_define = "0x90u"] JOIN_AGENT_WAYPOINT = flight_read::AGENT_WAYPOINT;
        #[c_define = "0xf18u"] JOIN_AGENT_GROUP = flight_read::AGENT_GROUP;
        #[c_define = "0xf20u"] JOIN_AGENT_FORMATION = flight_read::AGENT_FORMATION;
        #[c_define = "0xf6cu"] JOIN_AGENT_WAITED = flight_read::AGENT_WAITED;
        #[c_define = "0x2c4f578u"] JOIN_ROUTE_POINT_VT = route_capture::ROUTE_POINT_VT;
        #[c_define = "0x2ae9380u"] JOIN_ROUTE_NAV_VT = route_capture::ROUTE_NAV_VT;
        #[c_define = "0x68u"] JOIN_ROUTE_SUBPOINT = route_capture::ROUTE_SUBPOINT;
        #[c_define = "0x60u"] JOIN_ROUTE_SUBSIZE = ROUTE_SUBSIZE;
        #[c_define = "0xf70u"] JOIN_ROUTE_F70 = route_capture::ROUTE_F70;
        #[c_define = "0x1a0u"] JOIN_PARAM_STRIDE = route_capture::PARAM_STRIDE;
        #[c_define = "0x340u"] JOIN_PARAM_OWN = route_capture::PARAM_OWN;
        #[c_define = "0x19cu"] JOIN_PARAM_SPAN = PARAM_SPAN;
        #[c_define = "0x140u"] JOIN_PARAM_OBJECT = PARAM_OBJECT;
        #[c_define = "0x160u"] JOIN_PARAM_VECTOR = route_capture::PARAM_VECTOR;
        #[c_define = "0x170u"] JOIN_PARAM_ID = route_capture::PARAM_ID;
        #[c_define = "0x178u"] JOIN_PARAM_TIME = route_capture::PARAM_TIME;
        #[c_define = "0x180u"] JOIN_PARAM_TAIL = route_capture::PARAM_TAIL;
        #[c_define = "0x1cu"] JOIN_PARAM_TAIL_LEN = route_capture::PARAM_TAIL_LEN;
        #[c_define = "0x38f4ee4u"] JOIN_PARAM_READ_INDEX = route_capture::PARAM_READ_INDEX;
        #[c_define = "0x2f4b6f4u"] JOIN_PARAM_WRITE_INDEX = route_capture::PARAM_WRITE_INDEX;
        #[c_define = "0x140u"] JOIN_PARAMB_VECTOR = route_capture::PARAMB_VECTOR;
        #[c_define = "0x150u"] JOIN_PARAMB_ID = route_capture::PARAMB_ID;
        #[c_define = "0x158u"] JOIN_PARAMB_TIME = route_capture::PARAMB_TIME;
        #[c_define = "0x160u"] JOIN_PARAMB_TAIL = route_capture::PARAMB_TAIL;
        #[c_define = "0x17cu"] JOIN_PARAMB_PAD = route_capture::PARAMB_PAD;
        #[c_define = "0x10u"] JOIN_FLIGHT_OWNER = steer_capture::FLIGHT_OWNER;
        #[c_define = "0x60u"] JOIN_STEER_IDS_AT0 = steer_capture::STEER_IDS_AT0;
        #[c_define = "0x80u"] JOIN_STEER_IDS_AT1 = steer_capture::STEER_IDS_AT1;
        #[c_define = "0x70u"] JOIN_STEER_BEHAVIOURS = steer_capture::STEER_BEHAVIOURS;
        #[c_define = "0x90u"] JOIN_STEER_CONTACTS = steer_capture::STEER_CONTACTS;
        #[c_define = "0x80u"] JOIN_STEER_CONTACT = steer_capture::STEER_CONTACT;
        #[c_define = "0x360u"] JOIN_STEER_PATH = steer_capture::STEER_PATH;
        #[c_define = "0x388u"] JOIN_STEER_JOB_AT = steer_capture::STEER_JOB_AT;
        #[c_define = "0x33cu"] JOIN_STEER_LOCAL = steer_capture::STEER_LOCAL;
        #[c_define = "8u"] JOIN_STEER_LOCAL_LEN = steer_capture::STEER_LOCAL_LEN;
        JOIN_STEER_JOB = steer_capture::STEER_JOB;
        #[c_define = "0x2c4e0b0u"] JOIN_UNDK_VTABLE = steer_capture::UNDK_VTABLE;
        #[c_define = "0x10u"] JOIN_UNDK_FROM = steer_capture::UNDK_FROM;
        JOIN_UNDK_BYTES = UNDK_BYTES;
        #[c_define = "2"] JOIN_UNDK_RAW = steer_capture::UNDK_RAW;
        #[c_define = "8"] JOIN_UNDK_HEAP = steer_capture::UNDK_HEAP;
        #[c_define = "0x20"] JOIN_UNDK_DOCK = steer_capture::UNDK_DOCK;
        #[c_define = "0x2c4d850u"] JOIN_DOCKP_VTABLE = x4_needs::DOCKP_VTABLE;
        #[c_define = "0xc0u"] JOIN_DOCKP_BYTES = x4_needs::DOCKP_BYTES;
        JOIN_STEER_OTHER_CLASSES = steer_capture::OTHER_CLASSES;
        #[c_define = "0x200u"] JOIN_CONTROLLER = agent_state::CONTROLLER;
        PSLOT_VTABLE = agent_state::PSLOT_VTABLE;
        #[c_define = "0xf10u"] JOIN_AGENT_MODEL = agent_state::AGENT_MODEL;
        #[c_define = "0xf80u"] JOIN_AGENT_SOLVER = agent_state::AGENT_SOLVER;
        JOIN_AGCB_AT = agent_state::AGCB_AT;
        JOIN_AGCB_BYTES = AGCB_BYTES;
        #[c_define = "18u"] JOIN_PROBE_COUNT = agent_state::PROBE_COUNT;
        #[c_define = "0x120u"] JOIN_PROBE_BANK = agent_state::PROBE_BANK;
        #[c_define = "0x50u"] JOIN_PROBE_VECTORS = agent_state::PROBE_VECTORS;
        #[c_define = "0x3b0u"] JOIN_PROBE_TARGET = agent_state::PROBE_TARGET;
        #[c_define = "0x3c0u"] JOIN_PROBE_POINT = agent_state::PROBE_POINT;
        #[c_define = "0x3f0u"] JOIN_PROBE_BYTES = agent_state::PROBE_BYTES;
        JOIN_PEND_AT = agent_state::PEND_AT;
        #[c_define = "0x108u"] JOIN_PEND_VIEW_POSE = agent_state::PEND_VIEW_POSE;
        #[c_define = "0xe10u"] JOIN_ARES_AT = agent_state::ARES_AT;
        #[c_define = "0x60u"] JOIN_ARES_BANK = ARES_BANK;
        #[c_define = "0x2c4f480u"] JOIN_SPLINE_VTABLE = agent_state::SPLINE_VTABLE;
        #[c_define = "0x218u"] JOIN_SPLINE_STATE = agent_state::SPLINE_STATE;
        JOIN_AGTT_FIELDS = AGTT_FIELDS;
        JOIN_AGTT_FLAGS = AGTT_FLAGS;
        JOIN_AGTT_WAY = AGTT_WAY;
        #[c_define = "0x8000000000000007ull"] JOIN_SOLVER_HEAP = solver_capture::SOLVER_HEAP;
        JOIN_SOLVER_ACTIVE = solver_capture::SOLVER_ACTIVE;
        JOIN_SOLVER_DORMANT = solver_capture::SOLVER_DORMANT;
        #[c_define = "0x3b0u"] JOIN_PCSV_AT = solver_capture::PCSV_AT;
        JOIN_BULLET_ZONE_RUNTIME = solver_capture::BULLET_ZONE_RUNTIME;
        #[c_define = "0x2c42ac8u"] JOIN_BULLET_VTABLE = solver_capture::BULLET_VTABLE;
        #[c_define = "0x2a0u"] JOIN_BULLET_SHOOTER = solver_capture::BULLET_SHOOTER;
        #[c_define = "0x2c3f7c0u"] JOIN_BULLET_LINEAR = solver_capture::BULLET_LINEAR;
        #[c_define = "0x2a34b38u"] JOIN_BULLET_STATIC = solver_capture::BULLET_STATIC;
        #[c_define = "0x2c3f258u"] JOIN_BULLET_SCALE = solver_capture::BULLET_SCALE;
        #[c_define = "0x2ab0ea0u"] JOIN_BULLET_SWEEP = solver_capture::BULLET_SWEEP;
        #[c_define = "0x80u"] JOIN_BULLET_INNER = solver_capture::BULLET_INNER;
        #[c_define = "0x2ba5430u"] JOIN_MACRO_VTABLE = solver_capture::MACRO_VTABLE;
        #[c_define = "0x70u"] JOIN_PARENT = solver_capture::PARENT;
        #[c_define = "0x6cf1500u"] JOIN_REGISTRY = solver_capture::REGISTRY;
        #[c_define = "0x58u"] JOIN_REGISTRY_BLOCKS = solver_capture::REGISTRY_BLOCKS;
        #[c_define = "0x6cf1650u"] JOIN_GRAV_WORKER = radar_capture::GRAV_WORKER;
        #[c_define = "0x2c68860u"] JOIN_GRAV_WORKER_VT = radar_capture::GRAV_WORKER_VT;
        #[c_define = "65536u"] JOIN_GRAV_CONTACTS_MAX = radar_capture::GRAV_CONTACTS_MAX;
        #[c_define = "0x2b1ea48u"] JOIN_GRAV_SECTOR_VT = radar_capture::GRAV_SECTOR_VT;
        JOIN_GRAVC_DEAD = radar_capture::GRAVC_DEAD;
        #[c_define = "0x38f4eb4u"] JOIN_VIEW_INDEX = radar_capture::VIEW_INDEX;
        #[c_define = "0xe0u"] JOIN_VIEW_SLOTS = radar_capture::VIEW_SLOTS;
        #[c_define = "0x28u"] JOIN_VIEW_POSE = radar_capture::VIEW_POSE;
        #[c_define = "0x68u"] JOIN_GRAV_PASSIVE_BYTES = radar_units::GRAV_PASSIVE_BYTES;
        #[c_define = "400000u"] JOIN_GRAV_NODES = radar_units::GRAV_NODES;
        #[c_define = "0x58u"] JOIN_GRAVN_GROUP = radar_units::GRAVN_GROUP;
        #[c_define = "0x69b0u"] JOIN_GRAVQ_LIST = radar_units::GRAVQ_LIST;
        #[c_define = "0x2baf7d8u"] JOIN_GRAVQ_EVENT_VT = radar_units::GRAVQ_EVENT_VT;
        #[c_define = "0x39943a8u"] JOIN_GRAVQ_QUEUE = radar_units::GRAVQ_QUEUE;
        #[c_define = "65536u"] JOIN_GRAVQ_MAX = radar_units::GRAVQ_MAX;
        JOIN_GRAVQ_OTHER = radar_units::GRAVQ_OTHER;
        GDL_TABLE = radar_units::GDL_TABLE;
        AI_SCHED_W_READY_LOCK = radar_units::READY_LOCK;
        AI_SCHED_W_READY = radar_units::READY;
        #[c_define = "0x6e10u"] JOIN_GRAVB_MAPS = radar_views::GRAVB_MAPS;
        #[c_define = "0x6e90u"] JOIN_GRAVB_BASE = radar_views::GRAVB_BASE;
        #[c_define = "0x10beb90u"] JOIN_GRAVB_INSERT = radar_views::GRAVB_INSERT;
        #[c_define = "4096u"] JOIN_GRAVB_MAX = radar_views::GRAVB_MAX;
        #[c_define = "0x38f5260u"] JOIN_GRAVB_READ = radar_views::GRAVB_READ;
        #[c_define = "0x2f4b99cu"] JOIN_GRAVB_WRITE = radar_views::GRAVB_WRITE;
        JOIN_GRAVB_ROLES = GRAVB_ROLES;
        #[c_define = "0x3c8u"] JOIN_VIEWL_FLAGS = radar_views::VIEWL_FLAGS;
        #[c_define = "0xbb8u"] JOIN_VIEWL_SLOT = radar_views::VIEWL_SLOT;
        #[c_define = "0x6d1020u"] JOIN_VIEWL_BASE = radar_views::VIEWL_BASE;
        JOIN_JOBE_ENABLED = events_capture::JOBE_ENABLED;
        JOIN_JOBE_RUNNING = events_capture::JOBE_RUNNING;
        JOIN_JOBE_GATE = events_capture::JOBE_GATE;
        #[c_define = "0x6cf2300u"] JOIN_JOBE_ENGINE = events_capture::JOBE_ENGINE;
        #[c_define = "0x2c49ae0u"] JOIN_JOBE_VT = events_capture::JOBE_VT;
        #[c_define = "0x2f6a9c8u"] JOIN_EVQ_ROOT = events_capture::EVQ_ROOT;
        #[c_define = "0x2f6a9e0u"] JOIN_EVQ_LEFT = events_capture::EVQ_LEFT;
        #[c_define = "0x2f6a9e8u"] JOIN_EVQ_COUNT = events_capture::EVQ_COUNT;
        #[c_define = "400000u"] JOIN_EVQT_MAX = events_capture::EVQT_MAX;
        #[c_define = "0x2a36518u"] JOIN_EVQT_KILLCHECK = events_capture::EVQT_KILLCHECK;
        #[c_define = "0x2baa930u"] JOIN_NPC_CREATED_EVENT = events_capture::NPC_CREATED_EVENT;
        #[c_define = "0x18u"] JOIN_NPC_CREATED_NPC = events_capture::NPC_CREATED_NPC;
        #[c_define = "0x2ba69f8u"] JOIN_TURRET_OFF_EVENT = events_capture::TURRET_OFF_EVENT;
        #[c_define = "0x18u"] JOIN_TURRET_OFF_TURRET = events_capture::TURRET_OFF_TURRET;
        #[c_define = "0x2c80470u"] JOIN_ANIT_EVENT = events_capture::ANIT_EVENT;
        #[c_define = "19u"] JOIN_ANIT_TYPE = events_capture::ANIT_TYPE;
        #[c_define = "0x48u"] JOIN_ANIT_SIZE = events_capture::ANIT_SIZE;
        #[c_define = "0x20u"] JOIN_ANIT_LISTENER_FLAG = events_capture::ANIT_LISTENER_FLAG;
        #[c_define = "0x2c7a628u"] JOIN_ANIT_FENCE_VT = events_capture::ANIT_FENCE_VT;
        #[c_define = "0x2c78290u"] JOIN_ANIT_COCKPIT_VT = events_capture::ANIT_COCKPIT_VT;
        #[c_define = "0x100u"] JOIN_ANIT_MATCHED_FENCE = events_capture::ANIT_MATCHED_FENCE;
        JOIN_FLAG_PROBE_ROLES = FLAG_PROBE_ROLES;
        JOIN_FLAG_FENCE_TICKS = FLAG_FENCE_TICKS;
        #[c_define = "0x2c7dbe8u"] JOIN_ANIT_STORE_VT = events_capture::ANIT_STORE_VT;
        #[c_define = "0x2c7edd0u"] JOIN_ANIT_RETRIEVE_VT = events_capture::ANIT_RETRIEVE_VT;
        #[c_define = "8u"] JOIN_ANIT_LIMIT = ANIT_LIMIT;
        JOIN_FLAG_STORAGE_TICKS = FLAG_STORAGE_TICKS;
        JOIN_VIEWK_PENDING = VIEWK_PENDING;
        JOIN_VIEWK_MAX = VIEWK_MAX;
        JOIN_LIVEF_BITS = LIVEF_BITS;
        #[c_define = "0x3cu"] JOIN_VIEW_FLAGS = views_weapons::VIEW_FLAGS;
        #[c_define = "0x38u"] JOIN_VIEW_ATTENTION = views_weapons::VIEW_ATTENTION;
        #[c_define = "0x10u"] JOIN_VIEW_CHILDREN = views_weapons::VIEW_CHILDREN;
        #[c_define = "0x2b764d8u"] JOIN_VIEWF_STATION_VT = views_weapons::VIEWF_STATION_VT;
        #[c_define = "0x2b66080u"] JOIN_VIEWF_ZONE_VT = views_weapons::VIEWF_ZONE_VT;
        #[c_define = "0x310u"] JOIN_SHOOT_LASTSHOT = views_weapons::SHOOT_LASTSHOT;
        #[c_define = "0x30cu"] JOIN_SHOOT_WFLAGS = views_weapons::SHOOT_WFLAGS;
        #[c_define = "0x318u"] JOIN_SHOOT_CTL = views_weapons::SHOOT_CTL;
        #[c_define = "0x60u"] JOIN_SHOOT_AIM = views_weapons::SHOOT_AIM;
        #[c_define = "0x80u"] JOIN_SHOOT_TOL = views_weapons::SHOOT_TOL;
        #[c_define = "0x84u"] JOIN_SHOOT_CFLAGS = views_weapons::SHOOT_CFLAGS;
        #[c_define = "0.00006"] JOIN_SAVE_ROUNDING = views_weapons::SAVE_ROUNDING;
        #[c_define = "0x298u"] JOIN_ATTK_ATTACKER = views_weapons::ATTK_ATTACKER;
        #[c_define = "0x2a8u"] JOIN_ATTK_METHOD = views_weapons::ATTK_METHOD;
        #[c_define = "0x2b0u"] JOIN_ATTK_TIMES = views_weapons::ATTK_TIMES;
        #[c_define = "0xafcu"] JOIN_EVADE_VALUE = views_weapons::EVADE_VALUE;
        #[c_define = "0xb00u"] JOIN_EVADE_AT = views_weapons::EVADE_AT;
        JOIN_ATTK_EVASION = views_weapons::ATTK_EVASION;
        JOIN_ATTK_TARGET = views_weapons::ATTK_TARGET;
        JOIN_ATTK_AIM = views_weapons::ATTK_AIM;
        JOIN_ATTK_NOTICED = views_weapons::ATTK_NOTICED;
        JOIN_ATTK_BARREL = views_weapons::ATTK_BARREL;
        JOIN_GUN_BARRELS = views_weapons::GUN_BARRELS;
        #[c_define = "0x2b329a8u"] JOIN_PLAYER_VT = views_weapons::PLAYER_VT;
        #[c_define = "0x73c0u"] JOIN_NOTICED = views_weapons::NOTICED;
        #[c_define = "0x20u"] JOIN_NOTICED_KEY = views_weapons::NOTICED_KEY;
        #[c_define = "0x40u"] JOIN_NOTICED_CLEANED = views_weapons::NOTICED_CLEANED;
        #[c_define = "4096u"] JOIN_NOTICED_MAX = views_weapons::NOTICED_MAX;
        #[c_define = "0xc0u"] JOIN_GUN_CHOSEN = views_weapons::GUN_CHOSEN;
        #[c_define = "0xa0u"] JOIN_GUN_AIM = views_weapons::GUN_AIM;
        #[c_define = "0x2e8u"] JOIN_GUN_BARREL = views_weapons::GUN_BARREL;
        #[c_define = "0x354u"] JOIN_GUN_AIMING = views_weapons::GUN_AIMING;
        #[c_define = "0x1e4u"] JOIN_LIVEF_FLAGS = views_weapons::LIVEF_FLAGS;
        #[c_define = "0xd8u"] JOIN_SPEC_LIST = views_weapons::SPEC_LIST;
        #[c_define = "32u"] JOIN_SPEC_MAX = views_weapons::SPEC_MAX;
        #[c_define = "0x60u"] JOIN_NAVC_CACHE = views_weapons::NAVC_CACHE;
        JOIN_IKV_STATE = IKV_STATE;
        JOIN_IKV_GROUPS = IKV_GROUPS;
        JOIN_IKV_JOINTS = IKV_JOINTS;
        JOIN_ANIS_KEYS = ANIS_KEYS;
        #[c_define = "0x208u"] JOIN_IKV_CONTAINER = animation_capture::IKV_CONTAINER;
        #[c_define = "0x48u"] JOIN_IKV_SKELETON = animation_capture::IKV_SKELETON;
        #[c_define = "0x10u"] JOIN_IKV_GROUP_VEC = animation_capture::IKV_GROUP_VEC;
        #[c_define = "0x680u"] JOIN_IKV_JOINT = animation_capture::IKV_JOINT;
        #[c_define = "0x2c450c0u"] JOIN_IKV_VBT = animation_capture::IKV_VBT;
        #[c_define = "0x08u"] JOIN_IKV_AT = animation_capture::IKV_AT;
        #[c_define = "0x208u"] JOIN_ANIS_CONTAINER = animation_capture::IKV_CONTAINER;
        #[c_define = "0x90u"] JOIN_ANIS_SEQ = animation_capture::ANIS_SEQ;
        #[c_define = "0x2c80090u"] JOIN_ANIS_UNIT_VT = animation_capture::ANIS_UNIT_VT;
        #[c_define = "4096u"] JOIN_ANIS_PARTS = animation_capture::ANIS_PARTS;
        #[c_define = "64u"] JOIN_ANIS_STAGES = animation_capture::ANIS_STAGES;
        #[c_define = "16u"] JOIN_ANIS_LISTENERS = animation_capture::ANIS_LISTENERS;
        #[c_define = "0x2c78290u"] JOIN_ANIL_COCKPIT_VT = animation_capture::ANIL_COCKPIT_VT;
        #[c_define = "0x2c7a628u"] JOIN_ANIL_FENCE_VT = animation_capture::ANIL_FENCE_VT;
        JOIN_NPCA_BYTES = NPCA_BYTES;
        #[c_define = "0x2b38a48u"] JOIN_NPC_VT = objects_reset::NPC_VT;
        #[c_define = "0x5a0u"] JOIN_NPC_SLOT = objects_reset::NPC_SLOT;
        #[c_define = "0x370u"] JOIN_NPCA_ACTIVE = objects_reset::NPCA_ACTIVE;
        #[c_define = "0x5b0u"] JOIN_NPCA_STAMPS = objects_reset::NPCA_STAMPS;
        #[c_define = "0x1f0u"] JOIN_NPCA_INDEX = objects_reset::NPCA_INDEX;
        #[c_define = "0x38f0ae8u"] JOIN_CODE_COUNTER = objects_reset::CODE_COUNTER;
        #[c_define = "0x3d19860u"] JOIN_CODE_SEED = objects_reset::CODE_SEED;
        #[c_define = "0x2ad58f8u"] JOIN_ENGR_VTABLE = objects_reset::ENGR_VTABLE;
        #[c_define = "0x360u"] JOIN_TURT_NEXT = objects_reset::TURT_NEXT;
        #[c_define = "0x36cu"] JOIN_BAYF_FLAG = objects_reset::BAYF_FLAG;
        #[c_define = "0x2ad9ca0u"] JOIN_BAYS_VT = objects_reset::BAYS_VT;
        #[c_define = "0x200u"] JOIN_SMOV_CTL = static_movement::SMOV_CTL;
        #[c_define = "0x10u"] JOIN_SMOV_XF = static_movement::SMOV_XF;
        #[c_define = "0x2a34b38u"] JOIN_SMOV_STATIC_VT = static_movement::SMOV_STATIC_VT;
        #[c_define = "0x2c3f5f0u"] JOIN_SMOV_LINDEC_VT = static_movement::SMOV_LINDEC_VT;
        #[c_define = "0x2a34cf8u"] JOIN_SMOV_VBTABLE = static_movement::SMOV_VBTABLE;
        #[c_define = "0x2a34938u"] JOIN_SMOV_VB0 = static_movement::SMOV_VB0;
        #[c_define = "0x2a34970u"] JOIN_SMOV_VT0 = static_movement::SMOV_VT0;
        #[c_define = "0x2a34b00u"] JOIN_SMOV_VB1 = static_movement::SMOV_VB1;
        #[c_define = "0x2a34cc8u"] JOIN_SMOV_VB2 = static_movement::SMOV_VB2;
        #[c_define = "0x19e8u"] JOIN_SMOV_SETTER = static_movement::SMOV_SETTER;
        #[c_define = "0xd0u"] JOIN_SMOV_PART_FLAG = static_movement::SMOV_PART_FLAG;
        #[c_define = "0x2f4b9bcu"] JOIN_SMOV_RUNNING = static_movement::SMOV_RUNNING;
        #[c_define = "0x2a24338u"] JOIN_OMGS_VTABLE = omega_switched::OMGS_VTABLE;
        #[c_define = "0xf80u"] JOIN_OMGS_HOLDER = omega_switched::OMGS_HOLDER;
        #[c_define = "6u"] JOIN_OMGS_VECTORS = omega_switched::OMGS_VECTORS;
        #[c_define = "0x168u"] JOIN_OMGS_VECTOR_AT = omega_switched::OMGS_VECTOR_AT;
        JOIN_OMGS_FROM = OMGS_FROM;
        JOIN_OMGS_SIZE = OMGS_SIZE;
        JOIN_OMGS_BYTES = OMGS_BYTES;
        #[c_define = "0x2b66080u"] JOIN_ZONE_VTABLE = zone_tables::ZONE_VTABLE;
        #[c_define = "0x3b0u"] JOIN_RESV_TREE = zone_tables::RESV_TREE;
        #[c_define = "0x3d0u"] JOIN_RESV_BEGIN = zone_tables::RESV_BEGIN;
        #[c_define = "0x3d8u"] JOIN_RESV_COUNT = zone_tables::RESV_COUNT;
        #[c_define = "0x20u"] JOIN_RESV_OWNER = zone_tables::RESV_OWNER;
        #[c_define = "0x28u"] JOIN_RESV_INDEX = zone_tables::RESV_INDEX;
        #[c_define = "0x30u"] JOIN_RESV_BOX = zone_tables::RESV_BOX;
        #[c_define = "0xa0u"] JOIN_RESV_EXPIRY = zone_tables::RESV_EXPIRY;
        #[c_define = "100000u"] JOIN_RESV_MAX = zone_tables::RESV_MAX;
        JOIN_RESV_BOX_BYTES = RESV_BOX_BYTES;
        #[c_define = "0x2f5e400u"] JOIN_ZREF_HEAD = zone_tables::ZREF_HEAD;
        #[c_define = "0x20u"] JOIN_ZREF_BEGIN = zone_tables::ZREF_BEGIN;
        #[c_define = "0x28u"] JOIN_ZREF_SIZE = zone_tables::ZREF_SIZE;
        #[c_define = "0x20u"] JOIN_ZREF_KEY = zone_tables::ZREF_KEY;
        #[c_define = "0x28u"] JOIN_ZREF_COUNT = zone_tables::ZREF_COUNT;
        #[c_define = "0x30u"] JOIN_ZREF_TIME = zone_tables::ZREF_TIME;
        #[c_define = "1000000u"] JOIN_ZREF_MAX = zone_tables::ZREF_MAX;
        #[c_define = "0x2bab2e0u"] JOIN_CONN_VTABLE = x4_needs::CONN_VTABLE;
        #[c_define = "0x2b38a48u"] JOIN_CONN_NPC_VTABLE = x4_needs::CONN_NPC_VTABLE;
        #[c_define = "0xc0u"] JOIN_CONN_CONTAINER = x4_needs::CONN_CONTAINER;
        #[c_define = "0x18u"] JOIN_CONN_BUCKET = x4_needs::CONN_BUCKET;
        #[c_define = "64u"] JOIN_CONN_BUCKETS = x4_needs::CONN_BUCKETS;
        #[c_define = "4096u"] JOIN_CONN_LIST_MAX = x4_needs::CONN_LIST_MAX;
        #[c_define = "0x10u"] JOIN_CONN_NODE = x4_needs::CONN_NODE;
        #[c_define = "0x08u"] JOIN_CONN_ID = x4_needs::CONN_ID;
        #[c_define = "0x10u"] JOIN_CONN_PEER = x4_needs::CONN_PEER;
        #[c_define = "0x18u"] JOIN_CONN_OWNER = x4_needs::CONN_OWNER;
        #[c_define = "0x2baa8c0u"] JOIN_WARP_VTABLE = x4_needs::WARP_VTABLE;
        #[c_define = "0x20u"] JOIN_WARP_XFORM = x4_needs::WARP_XFORM;
        #[c_define = "0x28u"] JOIN_LSTN_TABLE = x4_needs::LSTN_TABLE;
        #[c_define = "0x28u"] JOIN_LSTN_ENTRY = x4_needs::LSTN_ENTRY;
        #[c_define = "1024u"] JOIN_LSTN_MAX = listener_order::LSTN_MAX;
        #[c_define = "1"] JOIN_LSTN_UNMAPPED = listener_order::LSTN_UNMAPPED;
        #[c_define = "0xffffffffu"] JOIN_LSTN_WAITING = listener_order::LSTN_WAITING;
        #[c_define = "0x280u"] JOIN_LSTN_WAIT_AT = x4_needs::LSTN_WAIT_AT;
        #[c_define = "0x10u"] JOIN_LSTN_WAIT_PAIR = x4_needs::LSTN_WAIT_PAIR;
        #[c_define = "0x10u"] JOIN_SRCS_BOOK = x4_needs::SRCS_BOOK;
        #[c_define = "0x50u"] JOIN_SRCS_ENTRY = x4_needs::SRCS_ENTRY;
        #[c_define = "0x232u"] JOIN_SRCS_TYPES = x4_needs::SRCS_TYPES;
        #[c_define = "0x138u"] JOIN_SRCS_STACK = x4_needs::SRCS_STACK;
        #[c_define = "0xd8u"] JOIN_SRCS_SCRIPT = x4_needs::SRCS_SCRIPT;
        #[c_define = "0x140u"] JOIN_SRCS_BASE = x4_needs::SRCS_BASE;
        #[c_define = "0x250u"] JOIN_SRCS_HANDLERS = x4_needs::SRCS_HANDLERS;
        #[c_define = "0xa0u"] JOIN_SRCS_VALUES = x4_needs::SRCS_VALUES;
        #[c_define = "0xc8u"] JOIN_SRCS_TOP = x4_needs::SRCS_TOP;
        #[c_define = "0x10u"] JOIN_SRCS_VALUE = x4_needs::SRCS_VALUE;
        #[c_define = "10u"] JOIN_SRCS_COMPONENT = x4_needs::SRCS_COMPONENT;
        #[c_define = "256u"] JOIN_SRCS_MAX = listener_sources::SRCS_MAX;
        #[c_define = "1"] JOIN_SRCS_UNMAPPED = listener_sources::SRCS_UNMAPPED;
        // capture/ (cx-join2)
        #[c_define = "0x700u"] JOIN_ACCT_HANDLE = x4_needs::ACCT_HANDLE;
        #[c_define = "0x708u"] JOIN_ACCT_OWNED = x4_needs::ACCT_OWNED;
        #[c_define = "0x6cf1760u"] JOIN_ACCT_TABLE = x4_needs::ACCT_TABLE;
        #[c_define = "0xa8u"] JOIN_KIDS_TABLE = x4_needs::KIDS_TABLE;
        #[c_define = "0xf0u"] JOIN_KIDS_LIST_A = x4_needs::KIDS_LIST_A;
        #[c_define = "0x170u"] JOIN_KIDS_LIST_B = x4_needs::KIDS_LIST_B;
        #[c_define = "64u"] JOIN_KIDS_MAX = x4_needs::KIDS_MAX;
        #[c_define = "128u"] JOIN_KIDS_BUCKETS = x4_needs::KIDS_BUCKETS;
        #[c_define = "2048u"] JOIN_KIDS_LIST_MAX = x4_needs::KIDS_LIST_MAX;
        #[c_define = "0x9c9u"] JOIN_DOOR_READY = x4_needs::DOOR_READY;
        #[c_define = "0x9d0u"] JOIN_DOOR_MAP = x4_needs::DOOR_MAP;
        #[c_define = "0x174f74cu"] JOIN_DOOR_FREE = x4_needs::DOOR_FREE;
        #[c_define = "0x70u"] JOIN_DOOR_ENTRY = x4_needs::DOOR_ENTRY;
        #[c_define = "4096u"] JOIN_DOOR_MAX = x4_needs::DOOR_MAX;
        #[c_define = "0x80000000u"] JOIN_BCLK_OBSERVED = deferred_posts::BCLK_OBSERVED;
        #[c_define = "0x39943a8u"] JOIN_DEFR_LIST = x4_needs::DEFR_LIST;
        #[c_define = "0x6cf1750u"] JOIN_DEFR_REGISTRY = x4_needs::DEFR_REGISTRY;
        #[c_define = "0x2b97240u"] JOIN_DEFR_TRADE_VT = x4_needs::DEFR_TRADE_VTABLE;
        JOIN_DEFR_ARRIVED = x4_needs::DEFR_ARRIVED_VTABLE;
        JOIN_DEFR_RETURN = x4_needs::DEFR_RETURN_VTABLE;
        #[c_define = "4096u"] JOIN_DEFR_MAX = deferred_posts::DEFR_MAX;
        #[c_define = "262144u"] JOIN_DEFR_TRADES_MAX = deferred_posts::DEFR_TRADES_MAX;
        JOIN_DEFR_TRADE = deferred_posts::DEFR_TRADE;
        JOIN_DEFR_UNIT = deferred_posts::DEFR_UNIT;
        #[c_define = "0x42de30u"] JOIN_DKEY_REMOVE = x4_needs::DKEY_REMOVE;
        #[c_define = "64u"] JOIN_DKEY_MAX = x4_needs::DKEY_MAX;
        #[c_define = "0x688u"] JOIN_DRON_MODES = x4_needs::DRON_MODES;
        #[c_define = "0x798u"] JOIN_REFP_OVERRIDE = x4_needs::REFP_OVERRIDE;
        #[c_define = "0x808u"] JOIN_REFP_REFERENCE = x4_needs::REFP_REFERENCE;
        #[c_define = "1024u"] JOIN_REFP_MAX = x4_needs::REFP_MAX;
        #[c_define = "0x3e0u"] JOIN_SPWN_ORIGIN = x4_needs::SPWN_ORIGIN;
        #[c_define = "0x2c4d4c8u"] JOIN_SPWN_VTABLE = x4_needs::SPWN_VTABLE;
        #[c_define = "0x2b1d870u"] JOIN_SPWN_AREA_VTABLE = x4_needs::SPWN_AREA_VTABLE;
        #[c_define = "0x38u"] JOIN_SPWN_AREA_SECTOR = x4_needs::SPWN_AREA_SECTOR;
        #[c_define = "0x3f8u"] JOIN_SPWN_SECTOR_AREAS = x4_needs::SPWN_SECTOR_AREAS;
        #[c_define = "1u"] JOIN_SPWN_FIELD = x4_needs::SPWN_FIELD;
        #[c_define = "2u"] JOIN_SPWN_AREA = x4_needs::SPWN_AREA;
        #[c_define = "4096u"] JOIN_SPWN_MAX = x4_needs::SPWN_MAX;
        JOIN_BNDS_STRUCTS = x4_needs::BNDS_STRUCTS;
        JOIN_BNDS_TAIL_WORDS = x4_needs::BNDS_TAIL_WORDS;
        #[c_define = "0x7eb460u"] JOIN_BNDS_GETTER = x4_needs::BNDS_GETTER;
        #[c_define = "0x24u"] JOIN_BNDS_BYTES = x4_needs::BNDS_BYTES;
        #[c_define = "0xd50u"] JOIN_BNDS_TAIL = x4_needs::BNDS_TAIL;
        JOIN_BNDS_WORDS = BNDS_WORDS;
        #[c_define = "0x2b2ad60u"] JOIN_RGN_VTABLE = x4_needs::RGN_VTABLE;
        #[c_define = "0x288u"] JOIN_FOBJ_FIELDS = x4_needs::FOBJ_FIELDS;
        #[c_define = "0x90u"] JOIN_FOBJ_LIST = x4_needs::FOBJ_LIST;
        #[c_define = "0x98u"] JOIN_FOBJ_SIZE = x4_needs::FOBJ_SIZE;
        #[c_define = "0x14b7140u"] JOIN_FOBJ_ALLOC = x4_needs::FOBJ_ALLOC;
        #[c_define = "4096u"] JOIN_FOBJ_MAX = x4_needs::FOBJ_MAX;
        #[c_define = "1"] JOIN_FOBJ_UNMAPPED = x4_needs::FOBJ_UNMAPPED;
        #[c_define = "0x2acec88u"] JOIN_PMOD_VTABLE = x4_needs::PMOD_VTABLE;
        #[c_define = "0x390u"] JOIN_PMOD_NEXT = x4_needs::PMOD_NEXT;
        #[c_define = "0x3c0u"] JOIN_PMOD_SINCE = x4_needs::PMOD_SINCE;
        #[c_define = "0x420aa0u"] JOIN_NEED_FILL = x4_needs::NEED_FILL;
        #[c_define = "0x931u"] JOIN_NEED_VALID = x4_needs::NEED_VALID;
        #[c_define = "0x940u"] JOIN_NEED_MAP = x4_needs::NEED_MAP;
        #[c_define = "0x948u"] JOIN_NEED_MAP2 = x4_needs::NEED_MAP2;
        #[c_define = "1103u"] JOIN_NEED_SLOT = x4_needs::NEED_SLOT;
        #[c_define = "0x41a260u"] JOIN_NEED_SLOT_FN = x4_needs::NEED_SLOT_FN;
        #[c_define = "4096u"] JOIN_NEED_MAX = x4_needs::NEED_MAX;
        #[c_define = "0x5d8u"] JOIN_SHGR_LIST = x4_needs::SHGR_LIST;
        #[c_define = "0x2b19700u"] JOIN_SHGR_SOURCE_VT = x4_needs::SHGR_SOURCE_VT;
        #[c_define = "216000u"] JOIN_SHGR_WAIT = ship_state::SHGR_WAIT;
        #[c_define = "1u"] JOIN_SHGR_RUNTIME = ship_state::SHGR_RUNTIME;
        #[c_define = "4096u"] JOIN_SHGR_PENDING = ship_state::SHGR_PENDING;
        JOIN_SHPW_WORDS = SHPW_WORDS;
        #[c_define = "256u"] JOIN_GRAV_BUCKETS = x4_needs::GRAV_BUCKETS;
        #[c_define = "0x70u"] JOIN_SPLM_DEQUE0 = x4_needs::SPLM_DEQUE0;
        #[c_define = "0x158u"] JOIN_SPLM_EMB0 = x4_needs::SPLM_EMB0;
        #[c_define = "0x448u"] JOIN_SPLM_REQ_COUNT = x4_needs::SPLM_REQ_COUNT;
        #[c_define = "0x50u"] JOIN_SPLM_CS = x4_needs::SPLM_CS;
        #[c_define = "0x60u"] JOIN_FLIGHT_WORD_AT = x4_needs::FLIGHT_WORD_AT;
        #[c_define = "0xe0u"] JOIN_FLIGHT_SPLINE = x4_needs::FLIGHT_SPLINE;
        #[c_define = "0x2b6c6d0u"] JOIN_FLIGHT_SPLINE_VT = x4_needs::FLIGHT_SPLINE_VT;
        #[c_define = "0xf0u"] JOIN_FLIGHT_SEGMENTS_AT = x4_needs::FLIGHT_SEGMENTS_AT;
        #[c_define = "0x108u"] JOIN_FLIGHT_PAIRS_AT = x4_needs::FLIGHT_PAIRS_AT;
        #[c_define = "0x2a84ef8u"] JOIN_FLIGHT_BEZIER_VT = x4_needs::FLIGHT_BEZIER_VT;
        #[c_define = "0x6fu"] JOIN_BUPD_CLASS = x4_needs::BUPD_CLASS;
        #[c_define = "0x2c3f5f0u"] JOIN_LDC_VTABLE = x4_needs::LDC_VTABLE;
        #[c_define = "0x2b96cc8u"] JOIN_TOW_VTABLE = x4_needs::TOW_VTABLE;
        #[c_define = "0x2c3eb28u"] JOIN_ACCEL_VTABLE = x4_needs::ACCEL_VTABLE;
        JOIN_FLIGHT_WORD = flight_models::FLIGHT_WORD;
        #[c_define = "1u"] JOIN_FLIGHT_NOMODEL = flight_models::FLIGHT_NOMODEL;
        JOIN_LDC_STATE = LDC_STATE;
        JOIN_LDC_SLOWING = LDC_SLOWING;
        JOIN_LDC_STEADY = LDC_STEADY;
        JOIN_LDC_ACCEL = LDC_ACCEL;
        #[c_define = "0xe288e0u"] JOIN_LDC_LAYOUT = x4_needs::LDC_LAYOUT;
        #[c_define = "0x11eu"] JOIN_LDC_LAYOUT_SIZE = x4_needs::LDC_LAYOUT_SIZE;
        // part 39
        #[c_define = "0xc8u"] JOIN_KS_CURSOR = x4_needs::NAV_CURSOR;
        #[c_define = "0x38f4ee4u"] JOIN_KS_SELECTOR = x4_needs::KS_SELECTOR;
        WORLD_NAV_NULL = walk::NAV_NULL;
        #[c_define = "8u"] JCW_POOL_MAX = pool::MAX_WORKERS;
        #[c_define = "2u"] JCW_CHAIN = pool::CHAIN;
        #[c_define = "32u"] JOIN_T1X = agent_state::T1X;
        MEM_COMMIT = solver_capture::COMMITTED;
        MEM_PRIVATE = solver_capture::PRIVATE;
        PAGE_NOACCESS = solver_capture::NO_ACCESS;
        PAGE_GUARD = solver_capture::GUARD;
        #[c_define] JOIN_JOBE_SWITCH = x4::data::job_engine::global::JOBS_ENABLED.rva;
        // the C names only C neighbours, tests and import texts read (#[c_define], part E)
        #[c_define] JOIN_ACCT_RESOLVE = x4::data::account::proposed::pin::FROM_HANDLE.rva;
        #[c_define] JOIN_HWCF_CTOR = x4::data::junction::proposed::function::CONSTRUCT_FINGERPRINT.rva;
        #[c_define] JOIN_HWCF_DTOR = x4::data::junction::proposed::function::DESTROY_FINGERPRINT.rva;
        #[c_define] JOIN_HWCF_INSERT = x4::data::junction::proposed::function::VECTOR_EMPLACE_FINGERPRINT.rva;
        #[c_define = "0x38u"] JOIN_PARAM_TURN = x4_needs::PARAM_TURN;
        #[c_define = "0x10u"] JOIN_PATH_DONE = x4::data::pathing_manager::DONE_SEMAPHORE;
        #[c_define = "0x208u"] JOIN_PATH_SKIP = x4::data::pathing_manager::SKIP_PASS;
        #[c_define = "0x84u"] JOIN_PATH_STATE = x4::data::pathing_manager::WORKER_THREAD_STATE;
        #[c_define = "0x200u"] JOIN_PATH_TIME = x4::data::pathing_manager::PASS_TIME;
        #[c_define = "0x88u"] JOIN_PATH_WAITED = x4::data::pathing_manager::WAITED;
        #[c_define = "0x18u"] JOIN_PATH_WAKE = x4::data::pathing_manager::START_SEMAPHORE;
        #[c_define] JOIN_PCF_FN = x4::data::component::function::PROPAGATE_CACHE_FLAGS.rva;
        #[c_define] JOIN_SMOV_ALLOC = x4::data::memory::function::ALLOCATE.rva;
    }
    layouts {
        // admit/ (cx-join)
        #[c_typedef] type join_extra_rec = Extra { runtime: runtime, portable: portable, root: root, object: object,
                                      attach: attach, vtable: vtable };
        #[c_typedef] type join_extra_group = ExtraGroup { root: root, n: n, at: at };
        #[c_typedef] type join_path_node = PathNode { key: key, node: node as uintptr_t, order: order, used: used, pad: pad };
        type join_id_rec = IdRecord { runtime: runtime, portable: portable, klass: klass, pad: pad };
        type join_path_rec = PathRecord { portable: portable, kind: kind, vector: vector, batch: batch,
                                          position: position, value: value, flags: flags };
        type join_flight_rec = FlightRecord { portable: portable, kind: kind, flags: flags, segments: segments,
                                              pairs: pairs, state: state, reserved: reserved };
        type join_spline_rec = SplineRecord { portable: portable, part: part, index: index, data: data };
        type join_agent_rec = AgentRecord { portable: portable, value: value, flag: flag, waypoints: waypoints,
                                            pending: pending, members: members, formation: formation,
                                            waited: waited, made: made };
        type join_route_rec = RouteRecord { portable: portable, kind: kind, list: list, index: index, flags: flags,
                                            reserved: reserved, ref: refs, data: data };
        type join_param_rec = ParamRecord { portable: portable, flags: flags, reserved: reserved, slot: slot };
        type join_dock_rec = DockRecord { portable: portable, kind: kind, flags: flags, time: time,
                                          animation: animation, option: option, reserved: reserved, xyz: xyz };
        type join_agtt_rec = AgttRecord { portable: portable, v: v, fly: fly, flag: flag };
        type join_agcb_rec = AgcbRecord { portable: portable, block: block };
        type join_pbnk_rec = PbnkRecord { portable: portable, flags: flags, pad: pad, bank: bank, tail: tail };
        type join_pend_rec = PendRecord { portable: portable, word: word, pad: pad };
        type join_ares_rec = AresRecord { portable: portable, ref: refs, flags: flags, reserved: reserved, bank: bank };
        type join_undk_rec = UndkRecord { portable: portable, ref: reference, flags: flags, reserved: reserved,
                                          state: state };
        type join_steer_rec = SteerRecord { portable: portable, flags: flags, kind: kind, ref: refs,
                                            behaviour: behaviour, points: points, contacts: contacts,
                                            reserved: reserved, model: model, state: state };
        type join_solver_rec = SolverRecord { portable: portable, flags: flags, kind: kind, pointers: pointers,
                                              reserved: reserved, pointer: pointer, data: data };
        type join_bullet_rec = BulletRecord { zone: zone, shooter: shooter, position: position, index: index,
                                              flags: flags, motion_kind: motion_kind, macro: macro_name,
                                              bullet: bullet, motion: motion };
        type join_grav_rec = GravRecord { portable: portable, kind: kind, flags: flags, count: count, unit: unit };
        type join_gravc_rec = GravcRecord { portable: portable, list: list, index: index, contact: contact,
                                            flags: flags, reserved: reserved };
        type join_gravs_rec = GravsRecord { portable: portable, value: value, kind: kind, index: index,
                                            flags: flags, reserved: reserved };
        type join_splm_rec = SplmRecord { portable: portable, flags: flags, entries: entries, requests: requests,
                                          segments: segments, pairs: pairs, reserved: reserved, model: model };
        type join_splme_rec = SplmeRecord { portable: portable, list: list, index: index, flags: flags,
                                            segments: segments, pairs: pairs, reserved: reserved, entry: entry,
                                            spline: spline };
        type join_gravn_rec = GravnRecord { sector: sector, zone: zone, neighbour: neighbour, flags: flags,
                                            reserved: reserved };
        type join_gravp_rec = GravpRecord { portable: portable, rel: rel, flags: flags, pose: pose };
        type join_gravq_rec = GravqRecord { portable: portable, index: index, kind: kind, flags: flags,
                                            event: event, time: time, q: q };
        type join_jobe_rec = JobeRecord { last: last, flags: flags, len: len, cursor: cursor };
        type join_evqt_rec = EvqtRecord { portable: portable, cls: cls, type: event_type, index: index,
                                          flags: flags, time: time };
        type join_gravd_rec = GravdRecord { portable: portable, parent: parent, rel: rel, flags: flags };
        type join_gravb_rec = GravbRecord { portable: portable, role: role, v: v };
        type join_viewl_rec = ViewlRecord { portable: portable, live: live, player: player, pad: pad };
        type join_viewk_rec = ViewkRecord { portable: portable, rel: rel, flags: flags, vflags: vflags,
                                            count: count };
        type join_viewkc_rec = ViewkcRecord { portable: portable, child: child, rel: rel, index: index };
        type join_hwcf_rec = HwcfRecord { portable: portable, index: index, count: count, frac: frac };
        type join_health_rec = HealthRecord { portable: portable, hull: hull, value: value, changed: changed,
                                              maximum: maximum, flags: flags, count: count };
        type join_pose_rec = PoseRecord { portable: portable, kind: kind, form: form, xyz: xyz };
        type join_shield_rec = ShieldRecord { portable: portable, delay: delay, rate: rate, factor: factor,
                                              mods: mods, flags: flags };
        #[c_typedef] type join_steer_range = SteerRange { at: at, len: len, vectors: vectors };
        type join_nav_bank = NavBank { xyz: xyz, ref: refs, eta: eta, pending_ref: pending_ref,
                                       pending_count: pending_count, mode: mode, arrived: arrived,
                                       notified: notified, layer: layer, pending_state: pending_state };
        type join_nav_rec = NavRecord { portable: portable, refresh: refresh, params_due: params_due,
                                        probe_due: probe_due, relation: relation, params_on: params_on,
                                        probe_on: probe_on, flags: flags, pad: pad, bank: bank };
        type join_navt_rec = NavtRecord { portable: portable, xyz: xyz };
        type join_attn_rec = AttnRecord { portable: portable, due: due, level: level, flags: flags };
        type join_viewf_rec = ViewfRecord { portable: portable, flags: flags, attention: attention };
        type join_viewp_rec = ViewpRecord { portable: portable, pose: pose };
        type join_viewm_rec = ViewmRecord { portable: portable, motion: motion };
        type join_spec_rec = SpecRecord { portable: portable, kind: kind, flags: flags, klass: klass, trunc: trunc,
                                          interval: interval, last: last };
        type join_shoot_rec = ShootRecord { portable: portable, lastshot: lastshot, ctl: ctl, aim: aim, ctl_vt: ctl_vt,
                                            wflags: wflags, cflags: cflags, has_ctl: has_ctl, pad: pad, tol: tol };
        type join_attk_rec = AttkRecord { portable: portable, attacker: attacker, times: times, method: method,
                                          pad: pad };
        type join_livef_rec = LivefRecord { portable: portable, set: set, clear: clear };
        type join_navc_rec = NavcRecord { portable: portable, cache: cache };
        #[c_typedef] type join_viewk_cand = ViewkCand { portable: portable, object: object };
        type join_ikv_rec = IkvRecord { portable: portable, group: group, joint: joint, pad: pad, state: state };
        type join_anis_rec = AnisRecord { portable: portable, part: part, stages: stages, flags: flags,
                                          pending: pending, first: first, sig: sig, start: start, w70: w70,
                                          w78: w78, w80: w80, keys: keys, state: state, next: next };
        type join_rcnt_rec = RcntRecord { portable: portable, count: count, pad: pad };
        type join_ecos_rec = EcosRecord { portable: portable, next: next, last: last };
        type join_trdn_rec = TrdnRecord { portable: portable, next: next };
        type join_npca_rec = NpcaRecord { portable: portable, flags: flags, index: index, stamps: stamps };
        type join_code_rec = CodeRecord { counter: counter, seed: seed };
        type join_engr_rec = EngrRecord { portable: portable, ramp_time: ramp_time, ramp_word: ramp_word,
                                          travel_time: travel_time, travel_factor: travel_factor, pad: pad };
        type join_turt_rec = TurtRecord { portable: portable, next: next };
        type join_bayf_rec = BayfRecord { portable: portable, flag: flag, pad: pad };
        type join_smov_rec = SmovRecord { portable: portable, xf: xf };
        type join_omgs_rec = OmgsRecord { portable: portable, which: which, pad: pad, data: data };
        type join_resv_rec = ResvRecord { zone: zone, owner: owner, index: index, box: space, expiry: expiry };
        type join_zref_rec = ZrefRecord { zone: zone, count: count, pad: pad, time: time };
        type join_conn_rec = ConnRecord { owner: owner, id: id, peer_owner: peer_owner, peer_id: peer_id };
        type join_warp_rec = WarpRecord { portable: portable, time: time, index: index, flags: flags,
                                          xform: xform };
        type join_lstn_rec = LstnRecord { source: source, owner: owner, script: script, type: event, index: index,
                                          kind: kind, flags: flags };
        type join_srcs_rec = SrcsRecord { owner: owner, script: script, source: source, kind: kind, index: index,
                                          flags: flags, reserved: reserved };
        #[c_typedef] type join_srcs_set = SrcsSet { slot: slot as *mut uintptr_t, cap: cap, n: n };
        type bclk_entry_t = BclkEntry { id: id, over_tick: over_tick, motion: motion, used: used, start: start,
                                        whole: whole, observed: observed, carried: carried, seen: seen };
        type join_bclk_rec = BclkRecord { id: id, over_tick: over_tick, motion: motion, slot: slot, start: start,
                                          whole: whole };
        type join_defr_rec = DefrRecord { portable: portable, cls: cls, index: index, time: time, stamp: stamp,
                                          word: word, seller: seller, buyer: buyer, partner: partner, amount: amount,
                                          flags: flags };
        type join_anil_rec = AnilRecord { portable: portable, part: part, place: place, flag: flag,
                                          reserved: reserved, cls: cls, pad: pad, target: target };
        #[c_typedef] type join_spec_entry = SpecEntry { kind: kind, flags: flags, klass: klass, trunc: trunc, interval: interval,
                                           last: last };
        #[c_typedef] type join_gravp_settled = GravpSettled {
            runtime: runtime, slot: slot, dropped: dropped, pose: pose as *const c_uchar, parent: parent as Address,
            own0: own0, seen: seen, extra: extra, head: head
        };
        #[c_typedef] type join_gravd_keep_rec = GravdKeep { runtime: runtime, want: want, live: live, slot: slot, word: word,
                                               has_word: has_word, dropped: dropped };
        type join_key_rec = KeyRecord { key: key, table: table, actor: actor };
        type join_region_rec = RegionRecord { region: region, last: last, due: due, field: field, flags: flags };
        type world_nav_links = NavLinks { object: object, object_vtable: object_vtable, controller: controller,
                                          vtable: vtable, owner: owner, slots: slots, params: params, agent: agent,
                                          commands: commands, pending: pending, agent_owner: agent_owner,
                                          runtime: runtime, attention: attention, read: read, write: write };
        type world_nav_snapshot = NavSnapshot { links: links, nav: nav, banks: banks, pending: pending,
                                                saved: saved, bank_saved: bank_saved, states: states };
        // capture/ (cx-join2)
        type join_acct_rec = AcctRecord { portable: portable, account: account };
        type join_kids_rec = KidsRecord { parent: parent, child: child, bucket: bucket, index: index };
        type join_door_rec = DoorRecord { portable: portable, flags: flags };
        type join_dkey_rec = DkeyRecord { portable: portable, key: key };
        type join_dron_rec = DronRecord { portable: portable, pending: pending, user: user };
        type join_refp_rec = RefpRecord {
            portable: portable, ware: ware, buy: buy, sell: sell, which: which, pad: pad };
        type join_spwn_rec = SpwnRecord {
            portable: portable, region: region, sector: sector, field: field, area: area, flags: flags, pad: pad };
        type join_bnds_rec = BndsRecord { portable: portable, word: word, pad: pad };
        type join_fobj_rec = FobjRecord {
            region: region, object: object, field: field, index: index, flags: flags, reserved: reserved };
        type join_pmod_rec = PmodRecord { portable: portable, next: next, since: since };
        type join_need_rec = NeedRecord {
            portable: portable, ware: ware, amount: amount, which: which, flags: flags, pad: pad };
        type join_shgr_rec = ShgrRecord {
            container: container, ship: ship, key: key, pad: pad, value: value, changed: changed };
        type join_shpw_rec = ShpwRecord { portable: portable, word: word };
        #[c_typedef] type join_shgr_wait_rec = ShgrWait {
            container: container, child: child, key: key, pad: pad, value: value, changed: changed };
        type join_bupd_rec = BupdRecord { portable: portable, last: last };
        type join_ldc_rec = LdcRecord { portable: portable, state: state, kind: kind, pad: pad };
        #[c_typedef] type join_t1_item = T1Item { runtime: runtime, target: target };
        #[c_typedef] type join_attn_high_id = AttnHighId { portable: portable, from: from, to: to };
        #[c_typedef] type join_viewf_hist_rec = ViewfHist { rel: rel, have: have, want: want, n: n };
        #[c_typedef] type join_t1_state = T1Probe { items: items, n: n, cap: cap, listed: listed, armed: armed, tick: tick,
                                       probed: probed, stepped: stepped, newleg: newleg, pending: pending,
                                       retarget: retarget, missing: missing };
        #[c_typedef] type join_t1x_rows = T1Rows { runtime: runtime, portable: portable, n: n, nrows: nrows, rows: rows };
        #[c_typedef] type join_hwcf_calls = HwcfCalls {
            #[c_typedef = "join_hwcf_ctor_fn"] ctor: ctor, #[c_typedef = "join_hwcf_insert_fn"] insert: insert,
            #[c_typedef = "join_hwcf_dtor_fn"] dtor: dtor, pinned: pinned
        };
        #[c_typedef] type join_smov_calls = SmovCalls {
            #[c_typedef = "join_smov_alloc_fn"] alloc: alloc, pinned: pinned
        };
        #[c_typedef] type join_omgs_mask_t = OmgsMask { at: at, len: len };
        #[c_typedef] type join_bupd_seen_rec = BupdSeen { vtable: vtable, bupd: bupd };
        #[c_typedef] type join_shoot_late_rec = ShootLate { runtime: runtime, ctl_vt: ctl_vt };
        #[c_typedef] type join_anit_listener = AnitListener { key: key, target: target, storage: storage, bay: bay,
                                                              ship_id: ship_id, storage_id: storage_id, cls: cls,
                                                              missing: missing };
        #[c_typedef] type join_anit_list = AnitList { item: item, count: count, partial: partial, bay_state: bay_state };
        #[c_typedef] type join_anit_refs = AnitRefs { ship: ship, storage: storage, bay: bay };
    }
    opaque {
        type join_engine = JoinEngine;
        type join_tables = JoinTables;
    }
}
