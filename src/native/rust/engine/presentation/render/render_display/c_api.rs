//! The display API exposed to C callers, including partially written table results.
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::*;
use x4::mem::Plain;
use x4::{Address, CText};

use super::types::{self, BUCKETS, Mark, Matrix, Pose, RawPose, Stat, Vector};
use super::types::{Camera, Children, Item, Pass};
use super::types::{Frame, Movement, Override, Swap, Trace};
use super::types::{Pace, Pending, WalkEye};
use super::{attachments_follow, others_follow, ship_follow};
use super::{banks_read, pins_verify, pose_compute as pose, x4_needs as x};
use super::{best_clock, clock_compute as clock, pace_measure as pace, pace_write};
use super::{blocks_apply, camera_apply, chain_compute, frame_draw, frame_sample, state};
use super::{camera_sample, items_sample as items, wide_sample, wide_write};
use super::{control_arm, lua_export, status_write};

/// Read one value through the gate's selected sample reader.
fn sample<T: Plain + Default>(at: Address) -> Option<T> {
    let mut value = T::default();
    let out = core::ptr::from_mut(&mut value).cast::<u8>();
    (sample_c(at, out, size_of::<T>()) != 0).then_some(value)
}

/// Preserve the difference between an unreadable pointer and a NULL value.
pub fn pointer(at: Address) -> Option<Address> {
    sample(at)
}

/// Read a required object pointer.
pub fn non_null(at: Address) -> Option<Address> {
    pointer(at).filter(|p| !p.is_null())
}

/// Read a 64-bit count or runtime ID.
pub fn word(at: Address) -> Option<u64> {
    sample(at)
}

/// Copy the entire requested region in a single sample.
pub fn read_bytes(at: Address, out: &mut [u8]) -> bool {
    sample_c(at, out.as_mut_ptr(), out.len()) != 0
}

/// Invoke the sampled Component::IsClass entry, testing just the return byte.
pub fn is_class(method: Address, object: Address, class: i32) -> bool {
    let check = method.as_c_fn::<x4::call::IsClassByte>().expect("IsClass");
    check(object.as_c().cast(), class) != 0
}

/// The caller's output locations, including fields of the persistent camera sample.
pub struct TableOut {
    /// Destination for the universe's current player camera.
    camera: *mut Address,
    /// Destination for the selected view bank header.
    table: *mut Address,
    /// Destination for the resolved inline or external storage.
    entries: *mut Address,
    /// Destination for the number of entries including the camera.
    count: *mut u64,
    /// Destination for the first non-camera key.
    anchor: *mut Address,
}

impl TableOut {
    /// Publish the camera even when a later validation fails.
    pub fn read_camera(&self, at: Address) -> Option<Address> {
        sample_out(at, self.camera).filter(|p| !p.is_null())
    }

    /// Publish the table before sampling capacity.
    pub fn set_table(&self, table: Address) {
        put(self.table, table);
    }

    /// Read the live count before the anchor.
    pub fn read_count(&self, at: Address) -> Option<u64> {
        sample_out(at, self.count)
    }

    /// Defer the anchor's NULL check until after selecting inline or heap storage.
    pub fn read_anchor(&self, at: Address) -> Option<Address> {
        sample_out(at, self.anchor)
    }

    /// Return the inline vector directly.
    pub fn inline(&self, storage: Address) -> Address {
        assert!(!self.entries.is_null(), "display table entries");
        put(self.entries, storage);
        storage
    }

    /// Read the vector pointer when the capacity differs from the inline size.
    pub fn read_entries(&self, at: Address) -> Option<Address> {
        sample_out(at, self.entries)
    }
}

/// Sample directly into the original destination so failures keep any partial copy.
fn sample_out<T: Plain + Default>(at: Address, out: *mut T) -> Option<T> {
    (sample_c(at, out.cast(), size_of::<T>()) != 0).then(|| get(out))
}

/// Use the same reader as the other cameras when checking a retained mark.
pub fn table_of(camera: Address, bank: u32) -> Option<(Address, u64, Address)> {
    let mut entries = Address::NULL;
    let mut count = 0;
    let mut anchor = Address::NULL;
    read_table(camera, bank, &mut entries, &mut count, &mut anchor).then_some((entries, count, anchor))
}

/// Compose rows using the same matrix routine as pilot prediction.
pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.0; 9];
    mul_c(a.as_ptr(), b.as_ptr(), out.as_mut_ptr());
    out
}

/// Take the logarithm of the relative orientation.
pub fn local_turn(b: &Matrix, a: &Matrix) -> Vector {
    let mut product = [0.0; 9];
    let mut out = [0.0; 3];
    transposed_c(b.as_ptr(), a.as_ptr(), product.as_mut_ptr());
    log_c(product.as_ptr(), out.as_mut_ptr());
    out
}

/// Exponentiate a rotation vector using the predictor's small-angle rule.
pub fn rotation(turn: Vector) -> Matrix {
    let mut out = [0.0; 9];
    exp_c(turn.as_ptr(), out.as_mut_ptr());
    out
}

/// Compare two rotation matrices in radians.
pub fn angle(now: &Matrix, guess: &Matrix) -> f64 {
    angle_c(now.as_ptr(), guess.as_ptr())
}

/// The position histogram uses the same thresholds as C.
pub fn edges() -> &'static [f64] {
    slice(edges_c(), BUCKETS - 1)
}

/// Store only an invertible transform, permitting the destination to alias the source.
fn invert(a: *const Pose, out: *mut Pose) -> c_int {
    let Some(inverse) = pose::inverse(get(a)) else {
        return 0;
    };
    put(out, inverse);
    1
}

/// Supply both components of a step to the caller's arrays.
fn motion(a: *const Pose, b: *const Pose, dp: *mut f64, w: *mut f64) {
    let (delta, turn) = pose::motion(get(a), get(b));
    put(dp.cast::<Vector>(), delta);
    put(w.cast::<Vector>(), turn);
}

/// Read one displacement or local rotation, which may be unaligned.
fn vector(at: *const f64) -> Vector {
    get(at.cast())
}

/// C passes a NULL edge pointer for an unbucketed angular measurement.
fn stat_add(stat: *mut Stat, value: f64, edges: *const f64) {
    let limits = (!edges.is_null()).then(|| slice(edges, BUCKETS - 1));
    pose::add(refer(stat).expect("stat"), value, limits);
}

/// Snapshot the live entries without touching the remaining bytes of the mark.
fn mark_set(
    mark: *mut Mark,
    camera: Address,
    entries: Address,
    anchor: Address,
    bank: u32,
    count: u32,
    bytes: *const u8,
) {
    let mark = refer(mark).expect("camera bank mark");
    mark.camera.set(camera);
    mark.entries.set(entries);
    mark.anchor.set(anchor);
    mark.bank.set(bank);
    mark.count.set(count);
    let len = count as usize * x::ENTRY;
    mark.bytes.bytes_mut()[..len].copy_from_slice(slice(bytes, len));
}

/// Compare only the occupied part of the saved camera bank.
pub fn matches(mark: &Mark, bytes: &[u8]) -> bool {
    bytes == slice(mark.bytes.as_ptr().cast::<u8>(), bytes.len())
}

/// Locate the key of an entry, using the original unsigned index multiplication.
fn entry(bytes: *const u8, i: u32) -> *const u8 {
    bytes.wrapping_add(i.wrapping_mul(x::ENTRY as u32) as usize)
}

/// Copy all 64 bytes, including the four unused lanes, from a possibly unaligned table.
fn entry_pose(bytes: *const u8, i: u32, out: *mut f32) {
    let at = entry(bytes, i).wrapping_add(x::ENTRY_POSE);
    put(out.cast::<RawPose>(), get(at.cast::<RawPose>()));
}

/// One validated camera table, kept local until the whole chain has been read.
#[derive(Default)]
pub struct Table {
    /// Owner of the table.
    pub camera: Address,
    /// View bank header.
    pub table: Address,
    /// Start of the entries.
    pub entries: Address,
    /// Entry count including the camera itself.
    pub count: u64,
    /// First non-camera key.
    pub anchor: Address,
}

/// Resolve the same table as a C caller, keeping the outputs local.
pub fn player_table(bank: u32) -> Option<Table> {
    let mut t = Table::default();
    let out = TableOut {
        camera: &mut t.camera,
        table: &mut t.table,
        entries: &mut t.entries,
        count: &mut t.count,
        anchor: &mut t.anchor,
    };
    banks_read::player(bank, out)?;
    Some(t)
}

/// The original step camera. Its fields remain individually visible to the other display layers.
pub fn camera() -> &'static Camera {
    refer(cam_data.as_ptr()).expect("rdisp_cam")
}

/// Read a key from the sampled bank, which need not be pointer-aligned.
pub fn key(i: usize) -> Address {
    get(entry(camera().bytes.as_ptr().cast(), i as u32).cast())
}

/// Copy a pose without assuming that the entry is float-aligned.
pub fn raw(i: usize) -> RawPose {
    let start = entry(camera().bytes.as_ptr().cast(), i as u32);
    get(start.wrapping_add(x::ENTRY_POSE).cast())
}

/// Preserve partial chain reads in the C record, including the first unreadable element.
pub fn sample_link(cam: &Camera, i: usize, cache: Address) -> bool {
    let parent = cam.chain_parent.as_ptr().cast::<Address>().wrapping_add(i);
    let block = cam.chain_block.as_ptr().cast::<Address>().wrapping_add(i);
    let raw = cam.chain_pose.as_ptr().cast::<RawPose>().wrapping_add(i);
    !cache.is_null()
        && sample_c(cache, parent.cast(), size_of::<Address>()) != 0
        && sample_c(cache.offset(x::BLOCK), block.cast(), size_of::<Address>()) != 0
        && !cam.chain_block.at(i).is_null()
        && sample_c(cam.chain_block.at(i), raw.cast(), size_of::<RawPose>()) != 0
}

/// The own-foot predictor consumes a missing sample as well as a walking sample.
pub fn foot_sample(walking: bool, anchor: Address, room: Address, pose: Pose, landed: i32) {
    if walking {
        predict_foot(anchor, room, &pose, landed, air());
    } else {
        predict_foot(Address::NULL, room, core::ptr::null(), landed, -1);
    }
}

/// Select the matching position error accumulator.
pub fn metres(for_camera: bool) -> &'static Stat {
    let stat = if for_camera { &cam_err_m } else { &err_m };
    refer(stat.as_ptr()).expect("position statistics")
}

/// Select the matching orientation error accumulator.
pub fn radians(for_camera: bool) -> &'static Stat {
    let stat = if for_camera { &cam_err_rad } else { &err_rad };
    refer(stat.as_ptr()).expect("rotation statistics")
}

/// Address one item in a generation, including the uncommitted slot being filled.
pub fn item(g: u32, i: u32) -> &'static Item {
    refer(item_ptr(g, i)).expect("rdisp_items")
}

/// Index slots remain in C storage across the generation flip.
pub fn hash_table(g: u32) -> &'static x4::Cell<[u32; types::HASH]> {
    refer(hash_ptr(g).cast::<x4::Cell<[u32; types::HASH]>>()).expect("rdisp_hash")
}

/// Read the cached parent in place before checking that it matches.
pub fn read_parent(item: &Item, at: Address) -> bool {
    sample_c(at, item.parent.as_ptr().cast(), size_of::<Address>()) != 0
}

/// Read the block pointer directly into the pending item.
pub fn read_block(item: &Item, at: Address) -> bool {
    sample_c(at, item.block.as_ptr().cast(), size_of::<Address>()) != 0
}

/// Take the complete block pose before sampling the runtime ID.
pub fn read_pose(item: &Item) -> bool {
    sample_c(item.block.get(), item.pose.as_ptr().cast(), size_of::<RawPose>()) != 0
}

/// The final guarded read of one candidate.
pub fn read_id(item: &Item, at: Address) -> bool {
    sample_c(at, item.id.as_ptr().cast(), size_of::<u64>()) != 0
}

/// Sample one zone transform in a single read.
pub fn sample_pose(at: Address) -> Option<RawPose> {
    sample(at)
}

/// Read the first child pointer before reading the end pointer.
pub fn read_begin(at: Address, begin: &mut Address) -> bool {
    sample_c(at, core::ptr::from_mut(begin).cast(), size_of::<Address>()) != 0
}

/// Store the zone before publishing its transform to the shot layer.
pub fn save_zone(slot: u32, zone: Address, transform: &Pose) {
    set_zone(slot, zone);
    set_transform(slot, transform);
}

/// Return a pointer to the original retained zone transform, including NULL on a miss.
fn far_zone(zone: *const u8) -> *const Pose {
    let mut i = 0;
    while i < far_count.get() {
        if zone_at(i) == Address::new(zone as usize) {
            return transform_at(i);
        }
        i += 1;
    }
    core::ptr::null()
}

/// Zero both outputs initially and preserve the first read if the second fails.
fn children_of(object: Address, bank: u32, begin: *mut Address, count: *mut u64) -> c_int {
    put(begin, Address::NULL);
    put(count, 0);
    let mut list = Children::default();
    let ok = wide_sample::children(object, bank, &mut list);
    put(begin, list.begin);
    put(count, list.count);
    flag(ok)
}

/// Select a queue slot only while holding the presentation lock.
pub fn pending(index: u32) -> &'static Pending {
    refer(pending_ptr(index)).expect("rpace_queue")
}

/// Statistics since the start of the run.
pub fn run() -> &'static Pace {
    refer(whole_run.as_ptr()).expect("rpace_all")
}

/// Statistics since the last status read.
pub fn window() -> &'static Pace {
    refer(recent.as_ptr()).expect("rpace_win")
}

/// Keep the entire status read, including a failed write and the reset, under the original lock.
fn pace_status(out: *mut c_char, capacity: usize) -> c_int {
    pace_lock();
    let mut row = x4::Row::begin_c(out, capacity);
    let written = pace_write::status(&mut row);
    clear_window();
    pace_unlock();
    written
}

/// Supply both clock samples to the caller while returning only the selected offset.
fn draw_best(present: i64, n: u64, step: i64, gap: f64, alt: *mut f64) -> f64 {
    let (s, times) = best_clock::draw(present, n, step, gap);
    assert!(!alt.is_null(), "rdisp_best output");
    put(alt.cast::<[f64; 2]>(), times);
    s
}

/// Reject unknown lengths before asking the caller for any bytes.
fn clock_of(text: *const c_char, length: usize) -> c_int {
    if text.is_null() || !matches!(length, 3 | 4 | 6) {
        return -1;
    }
    clock::mode(slice(text.cast(), length))
}

/// Read the published view index, keeping bank two as the failure sentinel.
pub fn bank_at(at: Address) -> Option<u32> {
    let mut index = 2;
    sample_out(at, &mut index)
}

/// Read each lane only as far as the first non-finite value.
fn compact(at: *const f32) -> Option<[f32; 12]> {
    if at.is_null() {
        return None;
    }
    for i in 0..12 {
        let lane = get(at.wrapping_add(i));
        if !lane.is_finite() {
            return None;
        }
    }
    Some(get(at.cast()))
}

/// The original override table also inspected by the radar and foot layers.
pub fn replacement(i: u32) -> &'static Override {
    refer(override_at(i)).expect("rdisp_overrides")
}

/// The private pool stays aligned and owned by C.
pub fn copy_block(engine: Address, mine: Address) -> bool {
    sample_c(engine, mine.as_c(), x::BLOCK_BYTES) != 0
}

/// One of the swaps to release in reverse order.
pub fn swap(i: u32) -> &'static Swap {
    refer(swap_at(i)).expect("rdisp_swaps")
}

/// Ask for a ship's predicted pose using its one-based index.
pub fn ahead(place: u32, steps: f64) -> Option<Pose> {
    let mut out = Pose::default();
    (shown_c(place, steps, &mut out) != 0).then_some(out)
}

/// Pick the own player's prediction if it leads this frame.
pub fn foot_pose() -> Option<Pose> {
    let mut out = Pose::default();
    (foot_c(&mut out) != 0).then_some(out)
}

/// Obtain the precise system time before converting to milliseconds.
pub fn file_time() -> u64 {
    let mut ticks = 0;
    precise_time(&mut ticks);
    ticks
}

/// Select one row of the shared diagnostics ring.
pub fn trace(i: u32) -> &'static Trace {
    refer(trace_at(i)).expect("rdisp_rows")
}

/// Read a displaced object's pose from any of the presenting layers.
pub fn drawn(key: Address, bank: u32) -> Option<RawPose> {
    attachments_follow::drawn(key, bank).filter(pose::finite)
}

/// A borrowed view-bank entry array supplied either by the camera or a C caller.
pub struct Entries(*const u8);

impl Entries {
    /// Borrow an attached camera's snapshot for this draw.
    pub fn of(bytes: &[u8; types::BANK_BYTES]) -> Self {
        Self(bytes.as_ptr())
    }

    /// Preserve the padding lanes when moving a pose.
    pub fn raw(&self, i: usize) -> RawPose {
        let start = entry(self.0, i as u32).wrapping_add(x::ENTRY_POSE);
        get(start.cast())
    }

    /// Parent key with no alignment requirement.
    pub fn key(&self, i: usize) -> Address {
        get(entry(self.0, i as u32).cast())
    }

    /// Transform of an entry in the sampled space.
    pub fn pose(&self, i: usize) -> Pose {
        pose::decode(&self.raw(i))
    }
}

/// View the entries from the original step.
pub fn sampled_entries() -> Entries {
    Entries(camera().bytes.as_ptr().cast())
}

/// Copy the initial pose before writing, since it may itself be part of the output.
fn chain_above(bytes: *const u8, n: u32, k: u32, next: *const Pose, bank: u32, out: *mut Pose) -> i32 {
    assert!(!next.is_null(), "rdisp_chain_above input");
    chain_compute::above(&Entries(bytes), n as usize, k as usize, get(next), bank, |i, value| {
        assert!(!out.is_null(), "rdisp_chain_above output");
        put(out.wrapping_add(i), value);
    })
    .unwrap_or(-1)
}

/// Keep the original rotation and displacement outputs untouched on early exits.
pub struct MotionOut {
    /// Destination for the camera's angular displacement in radians.
    radians: *mut f64,
    /// Destination for the camera's linear displacement in metres.
    metres: *mut f64,
}

impl MotionOut {
    /// Use the same update order for frame-local and C-supplied outputs.
    pub fn new(movement: &mut Movement) -> Self {
        Self { radians: &mut movement.radians, metres: &mut movement.metres }
    }

    /// Publish the anchor motion before deciding whether to use a predicted walk.
    pub fn record(&self, steps: f64) {
        self.record_moved(steps.abs() * pose::norm(cam_dp.get()), steps.abs() * pose::norm(cam_w.get()));
    }

    /// The same for a shake, which is not moved on along the last step.
    pub fn record_moved(&self, distance: f64, angle: f64) {
        assert!(!self.radians.is_null(), "rdisp_cam_apply angle");
        put(self.radians, angle);
        assert!(!self.metres.is_null(), "rdisp_cam_apply distance");
        put(self.metres, distance);
        state::largest(&cam_rad_max, get(self.radians));
        state::largest(&cam_m_max, get(self.metres));
    }

    /// Enlarge each output independently when walking motion dominates.
    pub fn include(&self, distance: f64, angle: f64) {
        assert!(!self.metres.is_null(), "rdisp_cam_apply distance");
        if get(self.metres) < distance {
            put(self.metres, distance);
        }
        assert!(!self.radians.is_null(), "rdisp_cam_apply angle");
        if get(self.radians) < angle {
            put(self.radians, angle);
        }
    }
}

/// Require all bytes of the live bank to match the step sample.
pub fn unchanged(live: &[u8]) -> bool {
    live == slice(camera().bytes.as_ptr().cast::<u8>(), live.len())
}

/// Save the render-only eye into the same buffer used at restore.
pub fn save_eye(camera: Address) -> bool {
    sample_c(camera.offset(x::EYE), saved_eye(), x::EYE_BYTES) != 0
}

/// Restore the eye only after verifying and restoring its bank.
pub fn restore_eye(camera: Address) {
    camera.offset(x::EYE).store_plain(get(saved_eye().cast::<RawPose>()));
}

/// Preserve the pose bytes before encoding the presented transform.
pub fn save_camera(i: usize, value: RawPose) {
    put(saved_pose(i as u32).cast(), value);
}

/// Store the exact single-precision rows used for the mark and for the engine.
pub fn write_camera(i: usize, value: RawPose) {
    put(written_pose(i as u32).cast(), value);
}

/// The same mark guards both the camera and its optional eye.
pub fn camera_mark() -> &'static Mark {
    refer(cam_mark.as_ptr()).expect("rdisp_cam_mark")
}

/// Finish the expected bank before changing the first live byte.
pub fn mark_camera(table: &Table) {
    mark_set(
        cam_mark.as_ptr(),
        table.camera,
        table.entries,
        table.anchor,
        selected_bank.get(),
        table.count as u32,
        camera().bytes.as_ptr().cast(),
    );
    for i in 0..table.count as usize {
        banks_read::mark_pose(camera_mark(), i, slice(written_pose(i as u32), size_of::<RawPose>()));
    }
}

/// Copy one complete camera row from the staged bank.
pub fn publish_camera(entries: Address, i: usize) {
    x::entry_pose(entries, i).store_plain(get(written_pose(i as u32).cast::<RawPose>()));
}

/// Restore the engine row, preserving its unused lanes.
pub fn restore_camera(entries: Address, i: usize) {
    x::entry_pose(entries, i).store_plain(get(saved_pose(i as u32).cast::<RawPose>()));
}

/// Increment the caller's counter only when the corresponding event occurs.
fn increment(counter: *mut u32) {
    let value = &mut slice_mut(counter, 1)[0];
    *value = value.wrapping_add(1);
}

/// Write each item result immediately, including before calls to the ownership callbacks.
pub struct ItemOut {
    /// Moving or predicted components visited.
    moved: *mut u32,
    /// Successful block exchanges.
    swapped: *mut u32,
    /// Replaced samples or failed exchanges.
    stale: *mut u32,
    /// Largest observed translation.
    distance: *mut f64,
}

impl ItemOut {
    /// Accumulate directly into the frame being drawn.
    pub fn for_frame(frame: &mut Frame) -> Self {
        Self {
            moved: &mut frame.moved,
            swapped: &mut frame.swapped,
            stale: &mut frame.stale,
            distance: &mut frame.distance,
        }
    }

    /// Count the item before checking for a claim.
    pub fn moved(&self) {
        increment(self.moved);
    }

    /// Record one successful exchange.
    pub fn swapped(&self) {
        increment(self.swapped);
    }

    /// Record one stale item.
    pub fn stale(&self) {
        increment(self.stale);
    }

    /// Leave the output untouched on ties and unordered comparisons.
    pub fn observe(&self, distance: f64) {
        let peak = &mut slice_mut(self.distance, 1)[0];
        if distance > *peak {
            *peak = distance;
        }
    }
}

/// Read only the three active lanes per row, after the original block has been copied.
fn swap_in(view: Address, engine: Address, rows: *const f32) -> bool {
    blocks_apply::install(view, engine, |i| {
        assert!(!rows.is_null(), "rdisp_swap_in pose");
        get(rows.wrapping_add(i * 4).cast())
    })
}

/// Read a bank on a camera other than the player's, preserving partial outputs on failure.
fn read_table(
    camera: Address,
    bank: u32,
    entries: *mut Address,
    count: *mut u64,
    anchor: *mut Address,
) -> bool {
    let out =
        TableOut { camera: core::ptr::null_mut(), table: core::ptr::null_mut(), entries, count, anchor };
    banks_read::read_table(x::table(camera, bank), &out).is_some()
}

/// Return a complete non-player bank or discard its partial results.
pub fn other_table(camera: Address, bank: u32) -> Option<Table> {
    let mut t = Table { camera, ..Table::default() };
    read_table(camera, bank, &mut t.entries, &mut t.count, &mut t.anchor).then_some(t)
}

/// A predicted ship block has four more rows that are deliberately ignored here.
pub fn predicted_pose(slot: u32) -> RawPose {
    get(predictor_block(slot).cast())
}

/// Copy even a non-finite pose before returning zero to the C caller.
fn drawn_pose(object: Address, bank: u32, out: *mut f32) -> c_int {
    let Some(raw) = attachments_follow::drawn(object, bank) else {
        return 0;
    };
    assert!(!out.is_null(), "rdisp_drawn_pose output");
    put(out.cast(), raw);
    flag(pose::finite(&raw))
}

/// The only two kinds of storage holding a root and its displaced ancestors.
#[derive(Clone, Copy)]
pub enum Attachment {
    /// The predicted local ship's camera.
    Player,
    /// An entry in the non-player restore list.
    Other(u32),
}

impl Attachment {
    /// Keep the selected camera and range even if its eye cannot be sampled.
    pub fn other(index: u32, table: &Table, first: usize) -> Self {
        set_other_camera(index, table.camera);
        set_other_entries(index, table.entries);
        set_other_first(index, first as u32);
        set_other_count(index, table.count as u32);
        Self::Other(index)
    }

    /// The two endpoints controlling which entries to restore.
    pub fn range(self) -> (usize, usize) {
        match self {
            Self::Player => (follow_first.get() as usize, follow_count.get() as usize),
            Self::Other(n) => (other_first(n) as usize, other_count(n) as usize),
        }
    }

    /// Address of a complete saved pose, including unused float lanes.
    fn original(self, i: usize) -> *mut u8 {
        match self {
            Self::Player => follow_saved(i as u32),
            Self::Other(n) => other_saved(n, i as u32),
        }
    }

    /// Address of a staged pose in the expected bank.
    fn written(self, i: usize) -> *mut u8 {
        match self {
            Self::Player => follow_staged(i as u32),
            Self::Other(n) => other_staged(n, i as u32),
        }
    }

    /// Retain the original bytes until leave.
    pub fn save(self, i: usize, raw: RawPose) {
        put(self.original(i).cast(), raw);
    }

    /// Store the new single-precision rows without writing the engine bank yet.
    pub fn stage(self, i: usize, raw: RawPose) {
        put(self.written(i).cast(), raw);
    }

    /// Buffer for the optional render-only eye.
    fn eye_bytes(self) -> *mut u8 {
        match self {
            Self::Player => follow_eye_bytes(),
            Self::Other(n) => other_eye_bytes(n),
        }
    }

    /// Keep an eye read failure independent of the successful bank change.
    pub fn eye(self, render: bool, camera: Address) {
        let ok = flag(render && sample_c(camera.offset(x::EYE), self.eye_bytes(), x::EYE_BYTES) != 0);
        match self {
            Self::Player => follow_eye_open.set(ok),
            Self::Other(n) => set_other_eye(n, ok),
        }
    }

    /// Reapply the old eye after the original bank has been restored.
    pub fn restore_eye(self) {
        let camera = match self {
            Self::Player => follow_camera.get(),
            Self::Other(n) => other_camera(n),
        };
        camera.offset(x::EYE).store_plain(get(self.eye_bytes().cast::<RawPose>()));
    }

    /// The original C record used to detect a replacement.
    fn marker(self) -> *mut Mark {
        match self {
            Self::Player => follow_mark.as_ptr(),
            Self::Other(n) => other_mark(n),
        }
    }

    /// Borrow the mark for comparison or updating the expected bytes.
    pub fn saved_mark(self) -> &'static Mark {
        refer(self.marker()).expect("attached camera mark")
    }

    /// Start with the complete original bank.
    pub fn mark(self, table: &Table, bank: u32, bytes: &[u8]) {
        let count = self.range().1 as u32;
        mark_set(self.marker(), table.camera, table.entries, table.anchor, bank, count, bytes.as_ptr());
    }

    /// Mark each changed pose before touching the first live entry.
    pub fn mark_pose(self, i: usize) {
        banks_read::mark_pose(self.saved_mark(), i, slice(self.written(i), size_of::<RawPose>()));
    }

    /// Copy the staged rows into the selected bank.
    pub fn publish(self, entries: Address, i: usize) {
        x::entry_pose(entries, i).store_plain(get(self.written(i).cast::<RawPose>()));
    }

    /// Restore the saved bytes to precisely the same entry.
    pub fn restore(self, i: usize) {
        let entries = match self {
            Self::Player => follow_entries.get(),
            Self::Other(n) => other_entries(n),
        };
        x::entry_pose(entries, i).store_plain(get(self.original(i).cast::<RawPose>()));
    }
}

/// Do not inspect the pointer when the length cannot name either display mode.
fn mode_of(text: *const c_char, length: usize) -> c_int {
    if length != 11 || text.is_null() {
        return types::OFF;
    }
    control_arm::mode(slice(text.cast(), length))
}

/// Both callbacks must have the addresses visible to the C callers.
fn join(mode: i32, others: i32, tau: u32, cap: u32, why: *mut CText) -> bool {
    if arm_prediction(mode, others, tau, cap, why) == 0 {
        return false;
    }
    use_display_time();
    use_owner();
    true
}

/// Leave both outputs untouched on a miss and advance the cursor even if the buffer was too small.
pub fn detail(seq: u64, out: *mut c_char, capacity: usize, next: *mut u64) -> c_int {
    let Some(index) = status_write::retained(seq) else {
        return 0;
    };
    let mut row = x4::Row::begin_c(out, capacity);
    status_write::detail(&mut row, index);
    slice_mut(next, 1)[0] = index.wrapping_add(1);
    row.end()
}

/// Preserve the initial empty buffer and report a refused UI read to the row checker.
pub fn status_done(name: CText, out: &mut [u8], write: impl FnOnce(&mut x4::Row<'_>)) -> usize {
    out[0] = 0;
    let ptr = out.as_mut_ptr().cast::<c_char>();
    let n = if accept_ui() != 0 { row(ptr, out.len(), write) } else { 0 };
    usize::try_from(srow_done(name, ptr, out.len(), n)).unwrap_or(0)
}

x4::c_api! {
    module "presentation/render/render_display" prefix x4rdisp;
    functions {
        fn rdisp_mode_of(text: *const c_char, length: usize) -> c_int = mode_of(text, length);
        fn rdisp_arm(camera: c_int, mode: c_int, started: c_int) -> c_int =
            flag(control_arm::arm(camera != 0, mode, started != 0));
        fn rdisp_check() -> c_int = flag(control_arm::check());
        fn rdisp_restore() = control_arm::restore();
        fn rdisp_mode_name(mode: c_int) -> CText = control_arm::name(mode);
        fn rdisp_mean(stat: *const Stat) -> f64 = status_write::mean(refer(stat).expect("rdisp_stat"));
        fn rdisp_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
        fn rdisp_row_text(seq: u64, out: *mut c_char, capacity: usize, next: *mut u64) -> c_int =
            detail(seq, out, capacity, next);
        fn opred_arm_joined(mode: c_int, others: c_int, tau_ms: c_uint, cap: c_uint,
            why: *mut CText) -> c_int = flag(join(mode, others, tau_ms, cap, why));
        fn rfol_written_entry(i: c_uint) -> c_int = flag(ship_follow::written(i));
        fn rdisp_follow_enter(displayed: c_int) -> c_int = flag(ship_follow::enter(displayed != 0));
        fn rdisp_follow_leave(entered: c_int) = ship_follow::leave(entered != 0);
        fn rdisp_table_of(camera: Address, bank: c_uint, entries: *mut Address, count: *mut u64,
            anchor: *mut Address) -> c_int = flag(read_table(camera, bank, entries, count, anchor));
        fn rdisp_drawn_pose(object: Address, bank: c_uint, out: *mut f32) -> c_int =
            drawn_pose(object, bank, out);
        fn rdisp_others_enter() -> c_int = flag(others_follow::enter());
        fn rdisp_others_leave(entered: c_int) = others_follow::leave(entered != 0);
        fn rdisp_display_offset() -> f64 = frame_sample::offset();
        fn rdisp_sample() = frame_sample::sample();
        fn rdisp_override(object: *mut c_void, rows: *const f32) -> c_int =
            flag(blocks_apply::replace(Address::new(object as usize), || compact(rows)));
        fn rdisp_is_overridden(object: *const c_void) -> c_int =
            flag(blocks_apply::find(Address::new(object as usize)).is_some());
        fn rdisp_swap_in(view: Address, engine: Address, rows: *const f32) -> c_int =
            flag(swap_in(view, engine, rows));
        fn rdisp_apply_items(s: f64, moved: *mut c_uint, swapped: *mut c_uint,
            stale: *mut c_uint, disp: *mut f64) =
            blocks_apply::items(s, &ItemOut { moved, swapped, stale, distance: disp });
        fn rdisp_apply_overrides(swapped: *mut c_uint) =
            blocks_apply::overrides(|| increment(swapped));
        fn rdisp_chain_above(bytes: *const u8, count: c_uint, k: c_uint, next: *const Pose,
            bank: c_uint, out: *mut Pose) -> c_int = chain_above(bytes, count, k, next, bank, out);
        fn rdisp_cam_apply(s: f64, moves: c_int, radians: *mut f64, metres: *mut f64) -> c_int =
            flag(camera_apply::apply(s, moves != 0, &MotionOut { radians, metres }));
        fn rdisp_cam_leave() = camera_apply::leave();
        fn rdisp_swaps_leave() = blocks_apply::restore();
        fn rdisp_row_add(moved: c_uint, swapped: c_uint, stale: c_uint, table: c_uint, offset: f64,
            radians: f64, metres: f64, distance: f64) = frame_draw::trace(&Frame { moved, swapped,
                stale, table, offset, camera: Movement { radians, metres }, distance });
        fn rdisp_enter() -> c_int = flag(frame_draw::enter());
        fn rdisp_leave(entered: c_int) = frame_draw::leave(entered != 0);
        fn rdisp_unit_of(step: i64, unit: i64) -> i64 = clock::unit_of(step, unit);
        fn rdisp_unit(step: i64) -> i64 = clock::unit(step);
        fn rdisp_unit_gap(step: i64) -> i64 = clock::unit_gap(step);
        fn rdisp_time_offset() -> f64 = clock::offset();
        fn rdisp_present_at() -> i64 = clock::present(false);
        fn rdisp_present_smooth() -> i64 = clock::present(true);
        fn rdisp_steady(present: i64, n: u64, step: i64) -> f64 = clock::steady(present, n, step);
        fn rdisp_smooth(present: i64, n: u64, step: i64, period: i64) -> f64 =
            clock::smooth(present, n, step, period);
        fn rdisp_auto_is_behind(mean: u64, hz: c_uint) -> c_int = clock::behind(mean, hz);
        fn rdisp_smooth_follow(present: i64, n: u64, s: f64) = clock::follow(present, n, s);
        fn rdisp_judder_note(present: i64, n: u64, s: f64, step: i64) = clock::judder(present, n, s, step);
        fn rpace_late_of(kind: c_int) -> i64 = pace::late(kind);
        fn rdisp_best(present: i64, n: u64, step: i64, gap: f64, alt: *mut f64) -> f64 =
            draw_best(present, n, step, gap, alt);
        fn rbest_reset() = best_clock::reset();
        fn rpace_drawn_alt(d: f64, kind: c_int, est: i64, alt: *const f64) =
            pace::drawn(d, kind, est, (!alt.is_null()).then(|| get(alt.cast::<[f64; 2]>())));
        fn rpace_drawn(d: f64, kind: c_int, est: i64) = pace::drawn(d, kind, est, None);
        fn rpace_bin(x: f64) -> c_uint = pace::bin(x) as u32;
        fn rpace_add(stat: *mut Pace, a: f64, i: f64) = pace::add(refer(stat).expect("rpace_stat"), a, i);
        fn rpace_present(mid: c_int, now: i64) = pace::present(mid != 0, now);
        fn rpace_pct(h: *const u64, n: u64, permille: c_uint) -> c_uint =
            pace_write::percentile(slice(h, types::BINS + 1), n, permille);
        fn rpace_stat_text(stat: *const Pace, prefix: CText, out: *mut c_char, capacity: usize) -> c_int =
            pace_write::part(refer(stat).expect("rpace_stat"), prefix, slice_mut(out.cast(), capacity));
        fn rpace_status(out: *mut c_char, capacity: usize) -> c_int = pace_status(out, capacity);
        fn rdisp_clock_of(text: *const c_char, length: usize) -> c_int = clock_of(text, length);
        fn rdisp_clock_arm(mode: c_int, started: c_int) -> c_int = flag(clock::arm(mode, started != 0));
        fn rdisp_walk_own() -> c_int = flag(camera_sample::walking());
        fn rdisp_cam_reset() = camera_sample::reset();
        fn rdisp_items_reset() = items::reset();
        fn rdisp_reach_of(vt: u32) -> f64 = items::reach(vt);
        fn rdisp_clear_of(zone: *const u8, own: *const c_void, at: *const f64, lead: f64) -> c_int =
            items::clear(Address::new(zone as usize), Address::new(own as usize), slice(at, 3), lead);
        fn rdisp_sample_camera(bank: c_uint) -> c_int = flag(camera_sample::sample(bank));
        fn rdisp_slot_of(p: *const c_void) -> u32 = items::slot(Address::new(p as usize)) as u32;
        fn rdisp_lookup(g: c_uint, object: *const c_void) -> c_int =
            items::lookup(g, Address::new(object as usize)).map_or(-1, |i| i as i32);
        fn rdisp_insert(g: c_uint, index: c_uint) = items::insert(g, index);
        fn rdisp_wide_arm(on: c_int, started: c_int) -> c_int = flag(wide_sample::arm(on, started != 0));
        fn rdisp_far_within(zone: *const Pose, raw: *const f32, reach: f64) -> c_int =
            flag(wide_sample::within(get(zone), slice(raw, 3), reach));
        fn rdisp_far_zone(zone: *const u8) -> *const Pose = far_zone(zone);
        fn rdisp_sample_child(next: c_uint, count: *mut c_uint, object: Address, parent: Address,
            bank: c_uint, zxf: *const Pose) -> c_int =
            flag(items::child(Pass { bank, next }, &mut slice_mut(count, 1)[0], object, parent,
                refer(zxf).copied()));
        fn rdisp_children_of(object: Address, bank: c_uint, begin: *mut Address, count: *mut u64) -> c_int =
            children_of(object, bank, begin, count);
        fn rdisp_sample_far(bank: c_uint, next: c_uint, count: *mut c_uint, zi: c_uint) =
            wide_sample::far(Pass { bank, next }, &mut slice_mut(count, 1)[0], zi as usize);
        fn rdisp_sample_near(bank: c_uint, next: c_uint, count: *mut c_uint, zi: c_uint) =
            wide_sample::near(Pass { bank, next }, &mut slice_mut(count, 1)[0], zi as usize);
        fn rdisp_sample_items(bank: c_uint) -> c_int = flag(wide_sample::sample(bank));
        fn rdisp_wide_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, wide_write::status);
        fn rdisp_pins() -> c_int = flag(pins_verify::pins());
        fn rdisp_fail(why: CText) -> c_int = pins_verify::fail(why);
        fn rdisp_finite(f: *const f32) -> c_int = flag(pose::finite(&get(f.cast::<RawPose>())));
        fn rdisp_xf_from(f: *const f32, out: *mut Pose) = put(out, pose::decode(&get(f.cast::<RawPose>())));
        fn rdisp_xf_to(a: *const Pose, out: *mut f32) = pose::encode(get(a), slice_mut(out, 16));
        fn rdisp_identity(out: *mut Pose) = put(out, pose::IDENTITY);
        fn rdisp_compose(a: *const Pose, b: *const Pose, out: *mut Pose) =
            put(out, pose::compose(get(a), get(b)));
        fn rdisp_inverse(a: *const Pose, out: *mut Pose) -> c_int = invert(a, out);
        fn rdisp_motion_of(a: *const Pose, b: *const Pose, dp: *mut f64, w: *mut f64) =
            motion(a, b, dp, w);
        fn rdisp_advance(b: *const Pose, dp: *const f64, w: *const f64, s: f64, out: *mut Pose) =
            put(out, pose::advance(get(b), vector(dp), vector(w), s));
        fn rdisp_norm3(v: *const f64) -> f64 = pose::norm(vector(v));
        fn rdisp_is_identity(a: *const Pose) -> c_int = flag(pose::is_identity(get(a)));
        fn rdisp_stat_add(stat: *mut Stat, value: f64, edges: *const f64) = stat_add(stat, value, edges);
        fn rdisp_error(prev: *const Pose, dp: *const f64, w: *const f64, now: *const Pose,
            m: *mut Stat, rad: *mut Stat) = pose::error(get(prev), vector(dp), vector(w), get(now),
                refer(m).expect("metres"), refer(rad).expect("radians"));
        fn rdisp_is_zone(object: Address) -> c_int = banks_read::is_zone(object);
        fn rdisp_vc(object: Address, bank: c_uint) -> Address = x::cache(object, bank);
        fn rdisp_table(bank: c_uint, camera: *mut Address, table: *mut Address, entries: *mut Address,
            count: *mut u64, anchor: *mut Address) -> c_int =
            flag(banks_read::player(bank, TableOut { camera, table, entries, count, anchor }).is_some());
        fn rdisp_entry_key(bytes: *const u8, i: c_uint) -> Address = get(entry(bytes, i).cast());
        fn rdisp_entry_pose(bytes: *const u8, i: c_uint, out: *mut f32) = entry_pose(bytes, i, out);
        fn rdisp_mark_set(m: *mut Mark, camera: Address, entries: Address, anchor: Address, bank: c_uint,
            count: c_uint, bytes: *const u8) = mark_set(m, camera, entries, anchor, bank, count, bytes);
        fn rdisp_mark_pose(m: *mut Mark, i: c_uint, p: *const u8) =
            banks_read::mark_pose(refer(m).expect("mark"), i as usize, slice(p, size_of::<RawPose>()));
        fn rdisp_mark_kept(m: *const Mark) -> c_int = flag(banks_read::kept(refer(m).expect("mark")));
    }
    lua {
        lua_render_camera = lua_export::camera;
        lua_render_motion = lua_export::motion;
        lua_render_display_rows = lua_export::rows;
        lua_render_display_status = lua_export::display_status;
        lua_render_display_row = lua_export::display_row;
        lua_render_clock = lua_export::clock;
        lua_render_wide = lua_export::wide;
        lua_render_wide_status = lua_export::wide_status;
    }
    imports {
        fn stage() -> CText = "rdisp_stage";
        fn why() -> CText = "rdisp_why";
        fn failed() -> c_int = "strcmp(rdisp_stage, \"failed\") == 0";
        fn active_value() -> c_long = "rdisp_active";
        fn exchange_active(value: c_long) = "(void)InterlockedExchange(&rdisp_active, value)";
        fn clear_failures() = "(void)(rdisp_failures = 0)";
        fn failures() -> i64 = "rdisp_failures";
        fn failure_count() -> i64 = "InterlockedCompareExchange64(&rdisp_failures, 0, 0)";
        fn open_thread() -> u32 = "rdisp_open_thread";
        fn arm_prediction(mode: c_int, others: c_int, tau: c_uint, cap: c_uint, why: *mut CText) -> c_int =
            "opred_arm(mode, others, tau, cap, why)";
        fn use_display_time() = "(void)(opred_display_offset = rdisp_display_offset)";
        fn use_owner() = "(void)(rdisp_owns = opred_owns)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn used() -> c_int = "used";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn predictor_open() -> c_int = "opred_open";
        fn predicts(i: c_uint, key: Address) -> c_int = "opred_open_at[i] && opred_open_object[i] == key";
        fn predictor_block(i: c_uint) -> *const f32 = "opred_blocks[i]";
        fn follow_failure() = "(void)InterlockedIncrement64(&opred_failures)";
        fn prediction_stage(value: CText) = "(void)(opred_stage = value)";
        fn follow_display() = "(void)++opred_follow_rdisp";
        fn follow_bad_table() = "(void)++opred_follow_table";
        fn follow_outside() = "(void)++opred_follow_outside";
        fn follow_bad_parent() = "(void)++opred_follow_parent";
        fn follow_cached() = "(void)++opred_follow_cached";
        fn follow_written() = "(void)++opred_follow_written";
        fn follow_restored() = "(void)++opred_follow_restored";
        fn follow_eye() = "(void)++opred_follow_eye";
        fn follow_replaced() = "(void)++opred_follow_replaced";
        fn follow_saved(i: c_uint) -> *mut u8 = "rfol_saved[i]";
        fn follow_staged(i: c_uint) -> *mut u8 = "rfol_written[i]";
        fn follow_eye_bytes() -> *mut u8 = "rfol_eye";
        fn other_saved(n: c_uint, i: c_uint) -> *mut u8 = "rdisp_others[n].saved[i]";
        fn other_staged(n: c_uint, i: c_uint) -> *mut u8 = "rdisp_others[n].written[i]";
        fn other_eye_bytes(n: c_uint) -> *mut u8 = "rdisp_others[n].eye_bytes";
        fn other_mark(n: c_uint) -> *mut Mark = "&rdisp_others[n].mark";
        fn other_camera(n: c_uint) -> Address = "rdisp_others[n].camera";
        fn other_entries(n: c_uint) -> Address = "rdisp_others[n].entries";
        fn other_first(n: c_uint) -> c_uint = "rdisp_others[n].first";
        fn other_count(n: c_uint) -> c_uint = "rdisp_others[n].count";
        fn other_eye_open(n: c_uint) -> c_int = "rdisp_others[n].eye";
        fn set_other_camera(n: c_uint, a: Address) = "(void)(rdisp_others[n].camera = a)";
        fn set_other_entries(n: c_uint, a: Address) = "(void)(rdisp_others[n].entries = a)";
        fn set_other_first(n: c_uint, i: c_uint) = "(void)(rdisp_others[n].first = i)";
        fn set_other_count(n: c_uint, i: c_uint) = "(void)(rdisp_others[n].count = i)";
        fn set_other_eye(n: c_uint, open: c_int) = "(void)(rdisp_others[n].eye = open)";
        fn running() -> c_int = "stats.active";
        fn issued() -> u64 = "stats.issued";
        fn fps() -> c_uint = "rf_fps";
        fn frame_open() -> c_long = "InterlockedCompareExchange(&rf_frame_open, 0, 0)";
        fn period() -> i64 = "InterlockedCompareExchange64(&rmid_period, 0, 0)";
        fn mean_us() -> i64 = "InterlockedCompareExchange64(&rmid_window_mean_us, 0, 0)";
        fn mid_offset() -> f64 = "rmid_s";
        fn active() -> c_long = "InterlockedCompareExchange(&rdisp_active, 0, 0)";
        fn ready() -> c_long = "InterlockedCompareExchange(&rf_ready_flag, 0, 0)";
        fn ahead_step() = "rahead_step()";
        fn ahead_count() -> c_uint = "rahead_count";
        fn shown_c(place: c_uint, s: f64, out: &mut Pose) -> c_int = "rahead_shown(place, s, out)";
        fn us(ticks: i64) -> u64 = "rf_us(ticks)";
        fn open() -> c_int = "rdisp_open";
        fn set_open(value: c_int) = "(void)(rdisp_open = value)";
        fn set_open_thread(value: u32) = "(void)(rdisp_open_thread = value)";
        fn override_at(i: c_uint) -> *mut Override = "&rdisp_overrides[i]";
        fn private_block(i: c_uint) -> Address = "rdisp_blocks[i]";
        fn swap_at(i: c_uint) -> *mut Swap = "&rdisp_swaps[i]";
        fn owns(object: Address) -> c_int = "rdisp_owns && rdisp_owns(object)";
        fn claimed(id: u64) -> c_int = "rdisp_claimed && rdisp_claimed(id)";
        fn foot_c(out: &mut Pose) -> c_int = "fpred_pose(out)";
        fn shake_sampled() -> c_int = "pwcam_shake_sampled()";
        fn shake_off(eye: &mut Pose) = "pwcam_shake_off((unsigned char *)eye)";
        fn shake_on(eye: &mut Pose, s: f64) = "pwcam_shake_on((unsigned char *)eye, s)";
        fn shake_row(row: &mut Pose, s: f64) = "pwcam_shake_row((unsigned char *)row, s)";
        fn shake_drawn(row: &mut Pose) = "pwcam_shake_drawn((unsigned char *)row)";
        fn foot_frame(camera: f64, time: f64) = "fpred_frame(camera, time)";
        fn walk_armed() -> c_int = "wsm_armed";
        fn walk_clock(n: u64, s: f64, at: i64, unit: i64) = "wsm_clock(n, s, at, unit)";
        fn walk_shift() -> f64 = "wsm_shift()";
        fn foot_shift() -> f64 = "fpred_shift";
        fn set_foot_shift(shift: f64) = "(void)(fpred_shift = shift)";
        fn record_yaw(value: f64) = "(void)(pflook.sim_yaw = value)";
        fn record_pitch(value: f64) = "(void)(pflook.sim_pitch = value)";
        fn record_view_tick(tick: u64) = "(void)(pflook.sim_tick = tick)";
        fn walk_pose() = "wsm_item_pose()";
        fn walk_open(index: c_uint, kind: c_int) = "wsm_item_open(&rpace_queue[index].eye, kind)";
        fn walk_present(index: c_uint, d: f64, tick: u64, now: i64, step: i64) =
            "wsm_present(&rpace_queue[index].eye, d, tick, now, step)";
        fn foot_leads() -> c_int = "fpred_leads()";
        fn saved_pose(i: c_uint) -> *mut u8 = "rdisp_cam_saved[i]";
        fn written_pose(i: c_uint) -> *mut u8 = "rdisp_cam_written[i]";
        fn saved_eye() -> *mut u8 = "rdisp_eye_saved";
        fn precise_time(ticks: &mut u64) = "GetSystemTimePreciseAsFileTime((FILETIME *)ticks)";
        fn trace_at(i: c_uint) -> *mut Trace = "&rdisp_rows[i]";
        fn pacing() -> c_int = "rf_pacing";
        fn measured_unit() -> i64 = "InterlockedCompareExchange64(&rmid_unit, 0, 0)";
        fn measured_gap() -> i64 = "InterlockedCompareExchange64(&rmid_unit_gap, 0, 0)";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn freq() -> i64 = "rf_freq()";
        fn gap_first() -> i64 = "rf_gap_first";
        fn estimate_present() -> i64 = "rf_present_estimate()";
        fn mid_open() -> c_long = "InterlockedCompareExchange(&rmid_open, 0, 0)";
        fn mid_present() -> i64 = "rmid_present";
        fn last_start() -> i64 = "rf_last_start";
        fn interval() -> i64 = "rf_interval";
        fn estimate() -> i64 = "rf_estimate";
        fn qpc() -> i64 = "rf_qpc()";
        fn peek(now: i64, freq: i64, hz: c_uint) -> i64 = "gate_pace_peek(&gate_pace, now, freq, hz)";
        fn clock_name(mode: c_int) -> CText = "rdisp_clock_names[mode]";
        fn pace_lock() = "AcquireSRWLockExclusive(&rpace_lock)";
        fn pace_unlock() = "ReleaseSRWLockExclusive(&rpace_lock)";
        fn best_pick() -> c_int = "(int)InterlockedCompareExchange(&rdisp_best_pick, 0, 0)";
        fn best_exchange_rebase(value: c_int) -> c_int = "(int)InterlockedExchange(&rdisp_best_rebase, value)";
        fn best_select(value: c_int) = "(void)InterlockedExchange(&rdisp_best_pick, value)";
        fn count_best_frame(pick: c_uint) = "(void)++rdisp_best_frames[pick]";
        fn late_read(kind: c_int) -> i64 = "InterlockedCompareExchange64(&rpace_late[kind], 0, 0)";
        fn take_late_count(kind: c_int) -> u64 = "rpace_late_n[kind]++";
        fn late_exchange(kind: c_int, value: i64) = "(void)InterlockedExchange64(&rpace_late[kind], value)";
        fn pending_ptr(index: c_uint) -> *mut Pending = "&rpace_queue[index]";
        fn clear_window() = "(void)memset(&rpace_win, 0, sizeof(rpace_win))";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn path_pass_open() -> c_long = "InterlockedCompareExchange(&path_pass_open, 0, 0)";
        fn synced_pass_running() -> c_int = "rf_pass_running()";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn presenting() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn slots_armed() -> c_int = "pfslot_armed";
        fn slot_walking(i: c_uint) -> c_int = "pfslots[i].walking";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn foot_walking() -> c_int = "pfoot_state == PFOOT_WALKING";
        fn prediction() -> c_int = "fpred_armed";
        fn landing() -> c_int = "rfoot_own_landing()";
        fn air() -> c_int = "rfoot_own_air()";
        fn predict_foot(anchor: Address, key: Address, pose: *const Pose, landed: c_int, air: c_int) =
            "fpred_sample(anchor, key, pose, landed, air)";
        fn drop_vertical() = "(void)(rdisp_walk_dp[1] = 0)";
        fn item_ptr(g: c_uint, i: c_uint) -> *mut Item = "&rdisp_items[g][i]";
        fn hash_ptr(g: c_uint) -> *mut u32 = "rdisp_hash[g]";
        fn count_at(g: c_uint) -> c_uint = "rdisp_item_count[g]";
        fn set_count(g: c_uint, n: c_uint) = "(void)(rdisp_item_count[g] = n)";
        fn eye_at(i: c_uint) -> f64 = "rdisp_far_eye[i]";
        fn set_eye(i: c_uint, v: f64) = "(void)(rdisp_far_eye[i] = v)";
        fn zone_at(i: c_uint) -> Address = "rdisp_far_list[i].zone";
        fn transform_at(i: c_uint) -> *const Pose = "&rdisp_far_list[i].xf";
        fn set_zone(i: c_uint, zone: Address) = "(void)(rdisp_far_list[i].zone = zone)";
        fn set_transform(i: c_uint, pose: &Pose) = "(void)(rdisp_far_list[i].xf = *pose)";
        fn base() -> Address = "image";
        fn hash(i: c_uint, at: Address) -> c_int =
            "hash_ok(at, rdisp_pin_table[i].size, rdisp_pin_table[i].sha)";
        fn no_reason() -> c_int = "strcmp(rdisp_why, \"-\") == 0";
        fn set_why(value: CText) = "(void)(rdisp_why = value)";
        fn set_stage(value: CText) = "(void)(rdisp_stage = value)";
        fn count_failure() = "(void)InterlockedIncrement64(&rdisp_failures)";
        fn sample_c(at: Address, out: *mut u8, bytes: usize) -> c_int = "sample_read(at, out, bytes)";
        fn has_override() -> c_int = "rdisp_is_a_override != NULL";
        fn class_override(object: Address, cls: c_int) -> c_int = "rdisp_is_a_override(object, cls)";
        fn mul_c(a: *const f64, b: *const f64, out: *mut f64) = "predict_mul(a, b, out)";
        fn transposed_c(a: *const f64, b: *const f64, out: *mut f64) = "predict_mul_transposed(a, b, out)";
        fn log_c(matrix: *const f64, turn: *mut f64) = "predict_log(matrix, turn)";
        fn exp_c(turn: *const f64, matrix: *mut f64) = "predict_exp(turn, matrix)";
        fn angle_c(a: *const f64, b: *const f64) -> f64 = "predict_angle(a, b)";
        fn edges_c() -> *const f64 = "rdisp_pos_edges";
    }
    c_vars {
        pending_arm: c_int = "rdisp_pending";
        restored: c_int = "rdisp_restored";
        follow_open: c_int = "rfol_open";
        follow_eye_open: c_int = "rfol_eye_open";
        follow_first: c_uint = "rfol_first";
        follow_count: c_uint = "rfol_count";
        follow_mark: Mark = "rfol_mark";
        follow_camera: Address = "rfol_camera";
        follow_entries: Address = "rfol_entries";
        other_open: c_uint = "rdisp_other_open";
        oth_cameras: u64 = "rdisp_oth_cameras";
        oth_written: u64 = "rdisp_oth_written";
        oth_restored: u64 = "rdisp_oth_restored";
        oth_eye: u64 = "rdisp_oth_eye";
        oth_foreign: u64 = "rdisp_oth_foreign";
        oth_table: u64 = "rdisp_oth_table";
        oth_parent: u64 = "rdisp_oth_parent";
        oth_full: u64 = "rdisp_oth_full";
        in_window: c_int = "rdisp_window";
        armed: c_int = "rdisp_armed";
        motion_mode: c_int = "rdisp_motion_mode";
        camera_mode: c_int = "rdisp_camera_mode";
        eye_open: c_int = "rdisp_eye_open";
        rows_on: c_int = "rdisp_rows_on";
        selected_bank: c_uint = "rdisp_bank";
        swap_count: c_uint = "rdisp_swap_count";
        override_count: c_uint = "rdisp_override_count";
        cam_open_count: c_uint = "rdisp_cam_open_count";
        samples: u64 = "rdisp_samples";
        sample_fail: u64 = "rdisp_sample_fail";
        sample_us: u64 = "rdisp_sample_us";
        sample_us_sum: u64 = "rdisp_sample_us_sum";
        sample_us_max: u64 = "rdisp_sample_us_max";
        last_tick: u64 = "rdisp_last_tick";
        swapped_total: u64 = "rdisp_swapped";
        restores: u64 = "rdisp_restores";
        owned: u64 = "rdisp_owned";
        overridden: u64 = "rdisp_overridden";
        override_refused: u64 = "rdisp_override_refused";
        stale_total: u64 = "rdisp_stale";
        foreign: u64 = "rdisp_foreign";
        cam_written_n: u64 = "rdisp_cam_written_n";
        cam_restored: u64 = "rdisp_cam_restored";
        cam_identity: u64 = "rdisp_cam_identity";
        cam_stale: u64 = "rdisp_cam_stale";
        cam_cached: u64 = "rdisp_cam_cached";
        chain: u64 = "rdisp_chain";
        chain_parent: u64 = "rdisp_chain_parent";
        chain_carried: u64 = "rdisp_chain_carried";
        eye_restored: u64 = "rdisp_eye_restored";
        nested: u64 = "rdisp_nested";
        row_seq: u64 = "rdisp_row_seq";
        moved_last: u64 = "rdisp_moved_last";
        frames: u64 = "rdisp_frames";
        render_frames: u64 = "rdisp_render_frames";
        step_frames: u64 = "rdisp_step_frames";
        walk_frames: u64 = "rdisp_walk_frames";
        apply_us: u64 = "rdisp_apply_us";
        apply_us_sum: u64 = "rdisp_apply_us_sum";
        apply_us_max: u64 = "rdisp_apply_us_max";
        s_world: f64 = "rdisp_s_world";
        s_camera: f64 = "rdisp_s_camera";
        s_time: f64 = "rdisp_s_time";
        s_last: f64 = "rdisp_s_last";
        s_max: f64 = "rdisp_s_max";
        disp_m: f64 = "rdisp_disp_m";
        disp_rad: f64 = "rdisp_disp_rad";
        cam_rad_max: f64 = "rdisp_cam_rad_max";
        cam_m_max: f64 = "rdisp_cam_m_max";
        walk_m_max: f64 = "rdisp_walk_m_max";
        cam_mark: Mark = "rdisp_cam_mark";
        render_frame: c_int = "rdisp_render_frame";
        clock_mode: c_int = "rdisp_clock_mode";
        clock_valid: c_int = "rdisp_clock_valid";
        judder_valid: c_int = "rdisp_judder_valid";
        auto_behind: c_int = "rdisp_auto_behind";
        clock_base: i64 = "rdisp_clock_base";
        judder_last_p: i64 = "rdisp_judder_last_p";
        smooth_p: i64 = "rdisp_smooth_p";
        clock_n: u64 = "rdisp_clock_n";
        clock_resets: u64 = "rdisp_clock_resets";
        judder_last_n: u64 = "rdisp_judder_last_n";
        judder_n: u64 = "rdisp_judder_n";
        judder_stalls: u64 = "rdisp_judder_stalls";
        judder_skips: u64 = "rdisp_judder_skips";
        auto_switches: u64 = "rdisp_auto_switches";
        auto_smooth_frames: u64 = "rdisp_auto_smooth_frames";
        auto_frames: u64 = "rdisp_auto_frames";
        best_frames: [u64; 2] = "rdisp_best_frames";
        best_ms: [f64; 2] = "rbest_ms";
        best_last_d: [f64; 2] = "rbest_last_d";
        best_last_p: i64 = "rbest_last_p";
        best_have: c_int = "rbest_have";
        best_since: u64 = "rbest_since";
        best_switches: u64 = "rbest_switches";
        best_n: u64 = "rbest_n";
        judder_last_d: f64 = "rdisp_judder_last_d";
        judder_sum2: f64 = "rdisp_judder_sum2";
        judder_max: f64 = "rdisp_judder_max";
        smooth_d: f64 = "rdisp_smooth_d";
        queue_head: c_uint = "rpace_head";
        queue_count: c_uint = "rpace_count";
        last_d: f64 = "rpace_last_d";
        last_p: i64 = "rpace_last_p";
        have_last: c_int = "rpace_have_last";
        dropped: u64 = "rpace_dropped";
        unpaired: u64 = "rpace_unpaired";
        gaps: u64 = "rpace_gaps";
        overflow: u64 = "rpace_overflow";
        whole_run: Pace = "rpace_all";
        recent: Pace = "rpace_win";
        cam_data: Camera = "rdisp_cam";
        walk_on: c_int = "rdisp_walk_on";
        walk_motion: c_int = "rdisp_walk_motion";
        shaken: c_int = "rdisp_shaken";
        walk_shaken: c_int = "rdisp_walk_shaken";
        walk_rest: Pose = "rdisp_walk_rest";
        walk_last_valid: c_int = "rdisp_walk_last_valid";
        cam_last_valid: c_int = "rdisp_cam_last_valid";
        cam_motion: c_int = "rdisp_cam_motion";
        cam_last_motion: c_int = "rdisp_cam_last_motion";
        items_valid: c_int = "rdisp_items_valid";
        items_partial: c_int = "rdisp_items_partial";
        wide_on: c_int = "rdisp_wide_on";
        walk_last: Pose = "rdisp_walk_last";
        cam_last: Pose = "rdisp_cam_last";
        walk_last_key: Address = "rdisp_walk_last_key";
        walk_last_anchor: Address = "rdisp_walk_last_anchor";
        cam_last_anchor: Address = "rdisp_cam_last_anchor";
        zone_ptr: Address = "rdisp_zone";
        walk_dp: [f64; 3] = "rdisp_walk_dp";
        walk_w: [f64; 3] = "rdisp_walk_w";
        cam_dp: [f64; 3] = "rdisp_cam_dp";
        cam_w: [f64; 3] = "rdisp_cam_w";
        walk_resets: u64 = "rdisp_walk_resets";
        walk_snaps: u64 = "rdisp_walk_snaps";
        walk_steps: u64 = "rdisp_walk_steps";
        cam_snaps: u64 = "rdisp_cam_snaps";
        cam_resets: u64 = "rdisp_cam_resets";
        far_beyond: u64 = "rdisp_far_beyond";
        far_capped: u64 = "rdisp_far_capped";
        far_no_sector: u64 = "rdisp_far_no_sector";
        far_samples: u64 = "rdisp_far_samples";
        far_walked: u64 = "rdisp_far_walked";
        far_zones_max: u64 = "rdisp_far_zones_max";
        far_items_max: u64 = "rdisp_far_items_max";
        near_capped: u64 = "rdisp_near_capped";
        near_items_max: u64 = "rdisp_near_items_max";
        items_max: u64 = "rdisp_items_max";
        reparented: u64 = "rdisp_reparented";
        snaps: u64 = "rdisp_snaps";
        claimed_n: u64 = "rdisp_claimed_n";
        capped: u64 = "rdisp_capped";
        zone_missing: u64 = "rdisp_zone_missing";
        far_shots: u64 = "rdisp_far_shots";
        generation: c_uint = "rdisp_gen";
        far_count: c_uint = "rdisp_far_count";
        far_items: c_uint = "rdisp_far_items";
        near_items: c_uint = "rdisp_near_items";
        cam_err_m: Stat = "rdisp_cam_err_m";
        cam_err_rad: Stat = "rdisp_cam_err_rad";
        err_m: Stat = "rdisp_err_m";
        err_rad: Stat = "rdisp_err_rad";
        pins_checked: c_int = "rdisp_pins_checked";
    }
    constants {
        RDISP_OFF = types::OFF;
        RDISP_EXTRAPOLATE = types::EXTRAPOLATE;
        RDISP_OTHERS = types::OTHERS;
        RDISP_INTERPOLATE = types::INTERPOLATE;
        RDISP_OVERRIDES = types::OVERRIDES;
        RDISP_ROWS = types::ROWS;
        RDISP_VIEW_INDEX = x::VIEW_INDEX;
        RDISP_BLOCK_BYTES = x::BLOCK_BYTES;
        RDISP_CAMERA_BLOCKS = x::BLOCKS;
        RDISP_EYE = x::EYE;
        RDISP_EYE_BYTES = x::EYE_BYTES;
        RF_PERIOD_TICKS = clock::PERIOD_TICKS;
        RF_PACING_CLASSIC = clock::CLASSIC;
        RDISP_CLOCK_GAP = types::GAP;
        RDISP_CLOCK_STEADY = types::STEADY;
        RDISP_CLOCK_SMOOTH = types::SMOOTH;
        RDISP_CLOCK_AUTO = types::AUTO;
        RDISP_CLOCK_BEST = types::BEST;
        RBEST_WEIGHT = best_clock::WEIGHT;
        RBEST_MARGIN = best_clock::MARGIN;
        RBEST_DWELL = best_clock::DWELL;
        RDISP_CLOCK_TARGET = clock::TARGET;
        RDISP_CLOCK_GAIN = clock::GAIN;
        RDISP_SMOOTH_GAIN = clock::SMOOTH_GAIN;
        RPACE_BINS = types::BINS;
        RPACE_QUEUE = types::QUEUE;
        RPACE_GAP_MS = types::GAP_MS;
        RPACE_KIND_STEP = types::STEP;
        RPACE_KIND_RENDER = types::RENDER;
        RPACE_KIND_MID = types::MID;
        RPACE_KINDS = types::KINDS;
        PILOT_SLOTS = types::SLOTS;
        RDISP_ITEMS = types::ITEMS;
        RDISP_HASH_BITS = types::HASH_BITS;
        RDISP_HASH = types::HASH;
        RDISP_SNAP_POSITION = types::SNAP_POSITION;
        RDISP_SNAP_ANGLE = types::SNAP_ANGLE;
        RDISP_WALK_SNAP_M = types::WALK_SNAP;
        RDISP_FAR_M = types::FAR;
        RDISP_FAR_ZONE_M = types::FAR_ZONE;
        RDISP_FAR_ZONES = types::FAR_ZONES;
        RDISP_FAR_WALK = types::FAR_WALK;
        RDISP_NEAR_PER = types::NEAR_PER;
        RDISP_REACH_STATION = items::STATION;
        RDISP_REACH_STORAGE = items::STORAGE;
        RDISP_REACH_XL = items::XL;
        RDISP_REACH_L = items::LARGE;
        RDISP_VC_BLOCK = x::BLOCK;
        RDISP_VC_CHILDREN = x::CHILDREN;
        RDISP_ID = x::ID;
        RDISP_BUCKETS = types::BUCKETS;
        RDISP_CHAIN_MAX = types::CHAIN;
        RDISP_UNIVERSE = x::UNIVERSE;
        RDISP_CAMERA = x::PLAYER;
        RDISP_CAMERA_LIST = x::CAMERAS;
        RDISP_CAMERA_LIST_COUNT = x::CAMERA_COUNT;
        RDISP_CAMERA_LIST_MAX = x::CAMERAS_MAX;
        RDISP_TABLE = x::TABLE;
        RDISP_TABLE_STRIDE = x::TABLE_STRIDE;
        RDISP_TABLE_ENTRIES = x::ENTRIES;
        RDISP_TABLE_CAPACITY = x::CAPACITY;
        RDISP_TABLE_COUNT = x::COUNT;
        RDISP_TABLE_INLINE = x::INLINE;
        RDISP_ENTRY = x::ENTRY;
        RDISP_ENTRY_POSE = x::ENTRY_POSE;
        RDISP_VC = x::CACHE;
        RDISP_VC_STRIDE = x::STRIDE;
        RDISP_CLASS_SLOT = x::IS_CLASS;
        RDISP_ZONE_CLASS = x::ZONE;
    }
    layouts {
        type rdisp_swap = Swap { slot: slot, engine: engine, mine: mine };
        type rdisp_override_entry = Override { object: object, pose: pose };
        type rdisp_row = Trace { seq: seq, tick: tick, wall_ms: wall_ms, s: s, cam_rad: cam_rad,
            cam_m: cam_m, disp_m: disp_m, kind: kind, moved: moved, swapped: swapped, stale: stale,
            table: table };
        type wsm_item = WalkEye { has: has, pick: pick, pose: pose, live: live, raw: raw,
            kind: kind, shift_us: shift_us, seq: seq, d: d, t: t, yaw: yaw, pitch: pitch,
            sim_tick: sim_tick, look: look, sim_yaw: sim_yaw, sim_pitch: sim_pitch };
        type rpace_item = Pending { d: d, est: est, kind: kind, has_alt: has_alt, alt: alt,
            tick: tick, eye: eye };
        type rpace_stat = Pace { n: n, stalls: stalls, hist_a: hist_a, hist_r: hist_r, sum_a: sum_a,
            sum_a2: sum_a2, sum_i: sum_i, sum_j2: sum_j2 };
        type rdisp_item = Item { object: object, block: block, parent: parent, id: id, pose: pose,
            dp: dp, w: w, motion: motion, moved: moved, snap: snap, other: other, fresh: fresh,
            ahead: ahead };
        type rdisp_camera_sample = Camera { valid: valid, camera: camera, table: table, entries: entries,
            anchor: anchor, count: count, bytes: bytes, chain_block: chain_block, chain_parent: chain_parent,
            chain_pose: chain_pose, chain_ok: chain_ok, anchor_pose: anchor_pose };
        type rdisp_xf = Pose { r: r, t: t };
        type rdisp_stat = Stat { n: n, sum: sum, max: max, bucket: bucket };
        type rdisp_mark = Mark { camera: camera, entries: entries, anchor: anchor, bank: bank, count: count,
            bytes: bytes };
    }
    c_includes {
        "presentation/render/render_display/c_shared_sample.h";
        "presentation/render/render_display/c_shared_wide.h";
        "presentation/render/render_display/c_shared_clock.h";
        "presentation/render/render_display/c_shared_pace.h";
        "presentation/render/render_display/c_shared_camera.h";
        "presentation/render/render_display/c_shared_follow.h";
        "presentation/render/render_display/c_shared_others.h";
    }
}
