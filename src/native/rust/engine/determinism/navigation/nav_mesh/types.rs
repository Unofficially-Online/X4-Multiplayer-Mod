//! The worker's shared records and the limits checked by the C shell.

/// Only measure native builds.
pub const OBSERVE: i32 = 1;
/// Finish each build at the join that takes it.
pub const SYNC: i32 = 2;
/// Allow background work before a later release.
pub const ASYNC: i32 = 3;
/// A new mesh, as opposed to a rebuild.
pub const GENERATE: u8 = 0;
/// The worker entered the gate itself.
pub const ARRIVED: i32 = 1;
/// The join forced the gate closed.
pub const FORCED: i32 = 2;
/// Number of recent build rows retained.
pub const RING: u64 = 4096;
/// Size of a single ready report before hexadecimal encoding.
pub const REPORT_BYTES: usize = 4;
/// Maximum number of clients on the wire.
pub const CLIENTS: u32 = 8;
/// The initial class passed to the world's identity lookup.
pub const KEY_NONE: u32 = 2;

/// One completed mesh build, copied under the cache worker's lock.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BuildRow {
    /// Tick of this row.
    pub tick: u64,
    /// Runtime object ID, resolved when the row is printed.
    pub id: u64,
    /// Time spent building in microseconds.
    pub micros: u64,
    /// Game time as bits.
    pub time: u64,
    /// Tick at which the worker took this request.
    pub take: u64,
    /// Time gathering inputs.
    pub gather_us: u64,
    /// Time preparing tiles.
    pub prep_us: u64,
    /// Time waiting for release.
    pub wait_us: u64,
    /// Time for which the join waited for the build.
    pub stall_us: u64,
    /// Total tiles in the rebuild.
    pub tiles: u64,
    /// Retained tiles.
    pub kept: u64,
    /// Skipped tiles.
    pub skipped: u64,
    /// Geometry count.
    pub geoms: u64,
    /// Estimated cost in microseconds.
    pub est_us: u64,
    /// Modeled delay in ticks.
    pub k: u64,
    /// Number of merged boxes.
    pub merged: u64,
    /// Snapshot hash.
    pub snap: u64,
    /// Generate or regenerate.
    pub kind: u8,
    /// Whether this build ran during a join.
    pub joined: u8,
    /// Whether this build ran in the background.
    pub background: u8,
    /// Keep the tail deterministic when copying the full row to the C ring.
    pub pad: [u8; 5],
}

/// Shared release estimate, in microseconds except for the percentage, tick bounds and merge switch.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// Fixed cost.
    pub base_us: u32,
    /// Cost per geometry.
    pub geom_us: u32,
    /// Cost per tile.
    pub tile_us: u32,
    /// Scale the estimate before rounding to ticks.
    pub safety_pct: u32,
    /// Minimum release delay.
    pub kmin: u32,
    /// Maximum release delay.
    pub kmax: u32,
    /// Complete builds at or below this estimate inside the join.
    pub sync_us: u32,
    /// Allow rebuild requests for the same mesh to merge.
    pub coalesce: u32,
    /// Cost per geometry and tile pair.
    pub pair_us: u32,
}

x4::plain_struct!(Model { base_us, geom_us, tile_us, safety_pct, kmin, kmax, sync_us, coalesce, pair_us });

/// A rebuild of an existing mesh.
pub const REGENERATE: u32 = 1;
/// Additional joins in the hot-join window after the save.
pub const JOIN_WINDOW: u64 = 10;

/// The cache worker has yet to arrive at its first semaphore wait.
pub const GATE_WAIT: i32 = 0;
/// Poll the run flag this often while parked behind the gate.
pub const POLL_MS: u32 = 50;
/// The worker is free to inspect the request queue.
pub const RUN: i32 = 1;
/// No request signalled the worker on the first attempt.
pub const PARKED: i32 = 2;
/// A take is waiting for an open join.
pub const TAKE_WAIT: i32 = 3;
/// The build has finished and awaits its release join.
pub const RELEASE_WAIT: i32 = 8;
/// The worker has left its release wait.
pub const RELEASING: i32 = 9;

/// Maximum observations per gather.
pub const OWNERS: usize = 512;
/// Maximum animated part notes per gather.
pub const PARTS: usize = 2048;
/// Retained rebuild requests.
pub const REQUEST_ROWS: u64 = 4096;
/// Retained gathered geometries.
pub const GEOMETRY_ROWS: u64 = 16384;
/// Maximum geometry name size including its terminator.
pub const NAME: usize = 40;
/// Size of the shared executable stub page.
pub const STUB_BYTES: usize = 4096;
/// Jump to the request entry on the shared page.
pub const REQUEST_STUB: usize = 0x400;
/// Jump to the bounds entry on the shared page.
pub const BOUNDS_STUB: usize = 0x420;

/// A rebuild request with its source listener, caller frames and X/Z box.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Request {
    /// Tick when the request arrived.
    pub tick: u64,
    /// Mesh owner ID.
    pub owner: u64,
    /// Listener's component ID.
    pub listener_id: u64,
    /// Center X and Z, then half extents X and Z.
    pub area: [f32; 4],
    /// Whether this was a UI, join or other thread.
    pub thread: u32,
    /// Active UI scope or cache build.
    pub scope: u32,
    /// First return site inside the game image.
    pub site: u32,
    /// Listener vtable RVA.
    pub listener_class: u32,
    /// First eight game frames.
    pub frames: [u32; 8],
}

/// The component behind a contiguous run of gathered parts.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Owner {
    /// Component passed to the bounds call.
    pub component: x4::c::Opaque,
    /// The first entry it can contribute.
    pub start: u32,
    /// Difference between gathered and reference link poses.
    pub link_diff: f32,
}

/// Diagnostic pose difference observed while gathering a part.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Part {
    /// Published bank or the part's own pose.
    pub source: u8,
    /// Pose difference.
    pub diff: f32,
}

/// A single gathered geometry, recorded before its owning component can change.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Geometry {
    /// Tick of the build's take.
    pub take: u64,
    /// Object ID of the build.
    pub id: u64,
    /// Owning component ID.
    pub owner: u64,
    /// Hash of the transform's XYZ lanes.
    pub hash: u64,
    /// Part index in gather order.
    pub index: u32,
    /// Number of parts in the gather.
    pub count: u32,
    /// Owner vtable RVA.
    pub owner_class: u32,
    /// Kind byte of the part.
    pub kind: u32,
    /// Source of the stock pose.
    pub source: u32,
    /// Cached children on the selected bank.
    pub children: u32,
    /// Live children or the unreadable sentinel.
    pub live_children: u32,
    /// Animated part pose difference or minus one.
    pub pose_diff: f32,
    /// Component link difference or minus two.
    pub link_diff: f32,
    /// NUL-terminated printable name.
    pub name: [x4::c::c_char; NAME],
    /// Generate or regenerate.
    pub build_kind: u8,
    /// The writer clears the entire row, including these final three bytes.
    pub pad: [u8; 3],
}

/// No gather in flight.
pub const IDLE: i32 = 0;
/// The worker posted a gather the join has yet to claim.
pub const PENDING: i32 = 1;
/// Only the join can complete a running gather.
pub const RUNNING: i32 = 2;
/// The join returned the buffers.
pub const DONE: i32 = 3;
/// The join replaces this marker with its thread ID.
pub const WATCH_JOIN: u32 = u32::MAX;
/// The stock part pose came from the published bank.
pub const BANK: u8 = 1;
/// The stock part pose was embedded in the part itself.
pub const OWN: u8 = 2;
/// The cache worker is gathering inputs.
pub const SNAPSHOT: i32 = 6;
/// The cache worker can run outside the join.
pub const BACKGROUND: i32 = 7;
/// Latest release when no earlier agreement arrives, unless the estimate itself is larger; a client that is not done stands
/// there until it is. Eight minutes at 75 steps a second: at 900 (30 s) one slow disk made everybody stand.
pub const AGREE_CAP: u64 = 36000;

/// Maximum number of individual boxes retained for one rebuild.
pub const MEMBERS: u32 = 32;
/// Capacity of the join's parallel ID and kind arrays.
pub const JOIN_MAX: u32 = 1024;
/// Waiting to begin a build in an open join.
pub const BUILD_WAIT: i32 = 4;
/// The held ID belongs to a busy set and must wait for another join.
pub const DEFERRED: i32 = 5;

/// The worker has not yet entered the semaphore hook.
pub const NATIVE: i32 = 0;
/// Additional time allowed for a stalled background release, in milliseconds.
pub const RELEASE_MS: u64 = 600000;

/// No installed mode after a failed claim.
pub const OFF: i32 = 0;
/// The worker, builder, publisher, pose and floor plan event call sites, in installation order.
pub const SITES: u32 = 17;
/// A saved term this joiner's catch-up built again; its floor plan's event stays unsent.
pub const SKIP_BUILT: u8 = 2;
/// The semaphore wait is an import call through a pointer cell.
pub const WAIT_SITE: u32 = 2;
