//! What pilot aim keeps: the arming (UI thread), X4's functions at the entries and those the rules ask (or a
//! test's), the one-call handshakes and the locks (frame thread), the counters and last values of the status row,
//! the fold since the last receipt and the edges, the scripted aim, the quiet flag and the test hooks.
use x4::c::Opaque;
use x4::{AtomicI64, CText, Cell};

use super::c_api::{AimFn, FloatFn, Functions, ManualFn, OwnSlotFn, TargetFn, TargetOverrideFn};
use super::types::{EDGES, ENTRIES, EdgeRow, GUNS, LockState, SLOTS, TrackState};

/// The counters of the status row (C's `volatile LONG64`s; interlocked).
#[repr(C, align(16))]
pub struct Counts {
    /// The dot predicate asked for one of this client's own guns (paim_dot_asks).
    pub dot_asks: AtomicI64,
    /// ... and it said yes (paim_dot_shown).
    pub dot_shown: AtomicI64,
    /// Slots 11 and 13 answered at the dot (paim_dot_distances).
    pub dot_distances: AtomicI64,
    /// The dot asked off the frame thread (paim_dot_elsewhere).
    pub dot_elsewhere: AtomicI64,
    /// Slot 16 said yes at the HUD's lead marker (paim_hud_leads).
    pub hud_leads: AtomicI64,
    /// The assist's target was out of the gun's range (paim_out_of_range).
    pub out_of_range: AtomicI64,
    /// Slot 21 calls (paim_calls).
    pub calls: AtomicI64,
    /// Manual points given (paim_aimed).
    pub aimed: AtomicI64,
    /// X4's own aim for a leased gun (paim_rest).
    pub rest: AtomicI64,
    /// Not one of our leased guns (paim_other).
    pub other: AtomicI64,
    /// One of ours asked off the frame thread (paim_foreign).
    pub foreign: AtomicI64,
    /// Samples taken (paim_samples).
    pub samples: AtomicI64,
    /// Samples not readable (paim_sample_failures).
    pub sample_failures: AtomicI64,
    /// Samples with manual aim (paim_manual_samples).
    pub manual_samples: AtomicI64,
    /// Samples refused for want of the slot's presentation scope (paim_no_scope).
    pub no_scope: AtomicI64,
    /// Slot 15 calls (paim_manual_calls).
    pub manual_calls: AtomicI64,
    /// Slot 15 answered yes (paim_manual_answers).
    pub manual_answers: AtomicI64,
    /// Slot 17 calls (paim_target_calls).
    pub target_calls: AtomicI64,
    /// Slot 17 answered the slot's target (paim_target_answers).
    pub target_answers: AtomicI64,
    /// Samples with the aim assist (paim_assist_samples).
    pub assist_samples: AtomicI64,
    /// X4's aim on the target answered true (paim_assisted).
    pub assisted: AtomicI64,
    /// ... answered false (paim_assist_missed).
    pub assist_missed: AtomicI64,
    /// Manual points inside the cone (paim_cone_hits).
    pub cone_hits: AtomicI64,
    /// ... outside (paim_cone_misses).
    pub cone_misses: AtomicI64,
    /// The cone's inputs not readable (paim_cone_unread).
    pub cone_unread: AtomicI64,
    /// The target was a person: no target of guns.
    pub persons: AtomicI64,
    /// Aims beside the cone folded without the target's angle.
    pub no_angle: AtomicI64,
    /// The target's class refused the assist (paim_class_refused).
    pub class_refused: AtomicI64,
    /// The lock refused (paim_lock_refused).
    pub lock_refused: AtomicI64,
    /// The config not readable (paim_config_unread).
    pub config_unread: AtomicI64,
    /// Slot 18 calls (paim_via_calls).
    pub via_calls: AtomicI64,
    /// Slot 18 answered the slot's target (paim_via_answers).
    pub via_answers: AtomicI64,
    /// Slot 34 calls (paim_lock_calls).
    pub lock_calls: AtomicI64,
    /// Slot 34 answered locked (paim_lock_answers).
    pub lock_answers: AtomicI64,
    /// Manual points turned by the track (paim_tracked).
    pub tracked: AtomicI64,
    /// ... left as they were: too far from the target (paim_track_far).
    pub track_far: AtomicI64,
    /// ... left as they were: a fresh track (paim_track_fresh).
    pub track_fresh: AtomicI64,
}

/// The module's state (C's statics of players/input/pilot_aim.h).
#[repr(C, align(16))]
pub struct State {
    /// Which vtable entries are ours (paim_entry_installed; UI thread).
    pub entry_installed: Cell<[i32; ENTRIES]>,
    /// The pins checked once a session: 1 held, -1 failed, 0 not yet (paim_pins_checked).
    pub pins_checked: Cell<i32>,
    /// The aim assist armed with the aim (paim_assist_on).
    pub assist_on: Cell<i32>,
    /// Why arming refused, "armed" or "-" (paim_why).
    pub why: Cell<CText>,
    /// X4's aim at the Mindless slot 21 (paim_original; set at arming, tests put stand-ins).
    pub original: Cell<Option<AimFn>>,
    /// X4's slot 15 answer (paim_manual_original).
    pub manual_original: Cell<Option<ManualFn>>,
    /// X4's slot 34 answer (paim_lock_original).
    pub lock_original: Cell<Option<ManualFn>>,
    /// X4's slot 16 answer (paim_player_original).
    pub player_original: Cell<Option<ManualFn>>,
    /// X4's dot predicate (paim_dot_original).
    pub dot_original: Cell<Option<ManualFn>>,
    /// X4's slot 17 answer (paim_target_original).
    pub target_original: Cell<Option<TargetFn>>,
    /// X4's slot 18 answer (paim_via_original).
    pub via_original: Cell<Option<TargetFn>>,
    /// X4's slot 11 answer (paim_reach_original).
    pub reach_original: Cell<Option<FloatFn>>,
    /// X4's slot 13 answer (paim_distance_original).
    pub distance_original: Cell<Option<FloatFn>>,
    /// X4's functions the range gate, the cone and the lock ask (paim_fn).
    pub functions: Cell<Functions>,
    /// The assist's one aim call: the slot's target (paim_target; frame thread).
    pub target: Cell<Opaque>,
    /// ... for that controller (paim_target_for).
    pub target_for: Cell<Opaque>,
    /// The gimbal's turn after one of our aims: that controller (paim_turn_for).
    pub turn_for: Cell<Opaque>,
    /// ... and the slot's target (paim_turn_target).
    pub turn_target: Cell<Opaque>,
    /// The controller whose gun's dot X4's predicate is asked for right now (paim_dot_for).
    pub dot_for: Cell<Opaque>,
    /// Each leased gun's last aim by slot and gun index (paim_locks; frame thread).
    pub locks: Cell<[[LockState; GUNS]; SLOTS]>,
    /// The status row's counters.
    pub counts: Counts,
    /// The last range gate's squared distance (paim_last_distance2).
    pub last_distance2: Cell<f32>,
    /// The last range gate's reach (paim_last_reach).
    pub last_reach: Cell<f32>,
    /// The last cone test's cosine, -2 none (paim_last_cosine).
    pub last_cosine: Cell<f32>,
    /// The config's cone cosine last read (paim_last_cone).
    pub last_cone: Cell<f32>,
    /// The config's minimum distance last read (paim_last_min_distance).
    pub last_min_distance: Cell<f32>,
    /// The last cone test's origin (paim_last_origin).
    pub last_origin: Cell<[f32; 3]>,
    /// The last cone test's aim point (paim_last_at).
    pub last_at: Cell<[f32; 3]>,
    /// What all cone tests worked with, summed apart: the ship's place, the target's, the point on the target. When a
    /// test differs between clients, the first row says by which of them.
    pub cone_parts: Cell<[u64; 3]>,
    /// Per slot: manual points given (paim_slot_points).
    pub slot_points: Cell<[u64; SLOTS]>,
    /// Per slot: cone hits (paim_slot_cones).
    pub slot_cones: Cell<[u64; SLOTS]>,
    /// Per slot: X4's aims on the target that answered true (paim_slot_locks).
    pub slot_locks: Cell<[u64; SLOTS]>,
    /// The scripted aim's mode, 0 off (paim_script_on; UI thread).
    pub script_on: Cell<i32>,
    /// The scripted aim's point (paim_script_point).
    pub script_point: Cell<[f32; 3]>,
    /// 1 while pilot_aim_present asks the rules: counters and last values untouched (paim_quiet).
    pub quiet: Cell<i32>,
    /// The track's last sample (paim_track_last).
    pub track_last: Cell<TrackState>,
    /// The last cone tests near the edge (paim_edges).
    pub edges: Cell<[EdgeRow; EDGES]>,
    /// Edges noted, ever (paim_edge_count; the ring's next is this modulo EDGES).
    pub edge_count: Cell<u32>,
    /// The fold since the last receipt (paim_fold; frame thread).
    pub fold: Cell<u64>,
    /// Aims folded since the last receipt (paim_fold_count).
    pub fold_count: Cell<u32>,
    /// Aims folded this session (paim_fold_total).
    pub fold_total: Cell<i64>,
    /// Test: this client's slot (paim_own_slot_override).
    pub own_slot_override: Cell<Option<OwnSlotFn>>,
    /// Test: a gun's range (paim_gun_range_override).
    pub gun_range_override: Cell<Option<FloatFn>>,
    /// Test: X4's manual aim predicate (paim_manual_override).
    pub manual_override: Cell<Option<ManualFn>>,
    /// Test: 1 the assist wanted, -1 not (paim_assist_override).
    pub assist_override: Cell<i32>,
    /// Test: a slot's target (paim_target_override).
    pub target_override: Cell<Option<TargetOverrideFn>>,
    /// Test: 1 in range, -1 out (paim_range_override).
    pub range_override: Cell<i32>,
}

/// A zero counter (a static's initial value).
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The one state.
pub static STATE: State = State {
    entry_installed: Cell::new([0; ENTRIES]),
    pins_checked: Cell::new(0),
    assist_on: Cell::new(0),
    why: Cell::new(CText::of(c"-")),
    original: Cell::new(None),
    manual_original: Cell::new(None),
    lock_original: Cell::new(None),
    player_original: Cell::new(None),
    dot_original: Cell::new(None),
    target_original: Cell::new(None),
    via_original: Cell::new(None),
    reach_original: Cell::new(None),
    distance_original: Cell::new(None),
    functions: Cell::new(Functions::NONE),
    target: Cell::new(Opaque::NULL),
    target_for: Cell::new(Opaque::NULL),
    turn_for: Cell::new(Opaque::NULL),
    turn_target: Cell::new(Opaque::NULL),
    dot_for: Cell::new(Opaque::NULL),
    locks: Cell::new([[LockState::ZERO; GUNS]; SLOTS]),
    counts: Counts {
        dot_asks: ZERO,
        dot_shown: ZERO,
        dot_distances: ZERO,
        dot_elsewhere: ZERO,
        hud_leads: ZERO,
        out_of_range: ZERO,
        calls: ZERO,
        aimed: ZERO,
        rest: ZERO,
        other: ZERO,
        foreign: ZERO,
        samples: ZERO,
        sample_failures: ZERO,
        manual_samples: ZERO,
        no_scope: ZERO,
        manual_calls: ZERO,
        manual_answers: ZERO,
        target_calls: ZERO,
        target_answers: ZERO,
        assist_samples: ZERO,
        assisted: ZERO,
        assist_missed: ZERO,
        cone_hits: ZERO,
        cone_misses: ZERO,
        cone_unread: ZERO,
        persons: ZERO,
        no_angle: ZERO,
        class_refused: ZERO,
        lock_refused: ZERO,
        config_unread: ZERO,
        via_calls: ZERO,
        via_answers: ZERO,
        lock_calls: ZERO,
        lock_answers: ZERO,
        tracked: ZERO,
        track_far: ZERO,
        track_fresh: ZERO,
    },
    last_distance2: Cell::new(0.0),
    last_reach: Cell::new(0.0),
    last_cosine: Cell::new(-2.0),
    last_cone: Cell::new(0.0),
    last_min_distance: Cell::new(0.0),
    last_origin: Cell::new([0.0; 3]),
    last_at: Cell::new([0.0; 3]),
    cone_parts: Cell::new([0; 3]),
    slot_points: Cell::new([0; SLOTS]),
    slot_cones: Cell::new([0; SLOTS]),
    slot_locks: Cell::new([0; SLOTS]),
    script_on: Cell::new(0),
    script_point: Cell::new([0.0; 3]),
    quiet: Cell::new(0),
    track_last: Cell::new(TrackState::ZERO),
    edges: Cell::new([EdgeRow::ZERO; EDGES]),
    edge_count: Cell::new(0),
    fold: Cell::new(0),
    fold_count: Cell::new(0),
    fold_total: Cell::new(0),
    own_slot_override: Cell::new(None),
    gun_range_override: Cell::new(None),
    manual_override: Cell::new(None),
    assist_override: Cell::new(0),
    target_override: Cell::new(None),
    range_override: Cell::new(0),
};

/// C's InterlockedIncrement64 on a counter (the new value unused).
pub fn count(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}

/// C's `if (!paim_quiet) InterlockedIncrement64(counter)`: the simulation's counters stay the same on every client.
pub fn count_loud(counter: &AtomicI64) {
    if STATE.quiet.get() == 0 {
        count(counter);
    }
}

/// `++per_slot[slot - 1]` of a per-slot count (slot 1..SLOTS, checked by the caller).
pub fn bump_slot(per_slot: &Cell<[u64; SLOTS]>, slot: u32) {
    let i = slot as usize - 1;
    per_slot.set_at(i, per_slot.at(i).wrapping_add(1));
}
