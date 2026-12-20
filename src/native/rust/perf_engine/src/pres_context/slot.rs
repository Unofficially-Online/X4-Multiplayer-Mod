//! Zero-allocation thread-ID keyed TLS `PresSlot` table for Client 2..N presentation isolation.
//! Allows up to 16 concurrent threads to read an immutable `PresSnapshot` without touching `slot 1`.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Cell, os};

use super::ring::ClientSnapshot;
use super::sites::{
    FieldSet, PRES_HUD_ANCHOR, PRES_PARENT, PRES_PLAYER_ROOM, PRES_POSITION, PRES_TARGET, PRES_VECTOR,
};

/// Maximum concurrent threads holding an active presentation context (zero heap).
pub(crate) const MAX_PRES_THREADS: usize = 16;

/// Image-global index `0`: player controller environment zone (`0x6b661e8`, Set 1.3).
pub(crate) const GLOBAL_ENV_ZONE: u8 = 0;
/// Image-global index `1`: input rotation state (`0x2f4b750`, Set 2.2).
pub(crate) const GLOBAL_INPUT_ROTATION: u8 = 1;
/// Image-global index `2`: flight coefficients (`0x31be630`, Set 2.3).
pub(crate) const GLOBAL_COEFFICIENTS: u8 = 2;
/// Image-global index `3`: trigger input bytes (`0x38f0728`, Set 3.0).
pub(crate) const GLOBAL_TRIGGERS: u8 = 3;
/// Image-global index `4`: input full-stop state (`0x2f4b7d0`, Set 3.1).
pub(crate) const GLOBAL_INPUT_FULL_STOP: u8 = 4;
/// Image-global index `5`: input flight-control state (`0x2f4b828`, Set 3.2).
pub(crate) const GLOBAL_INPUT_FLIGHT_CONTROL: u8 = 5;
/// Total watched image-global fields across `pilot_present/census.h`.
pub(crate) const GLOBAL_FIELD_COUNT: u8 = 6;

/// Raw snapshot of all 12 `pilot_present/census.h` fields and resolved pointers for one player slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PresFields {
    /// Address of this slot's `U::Player` object (`pslot_p1` for slot 1, `pslots[k].player` for slot k).
    pub player_ptr: u64,
    /// Resolved class `0x75` occupied ship/container pointer walked from `parent_ptr`.
    pub occupied_ship_ptr: u64,
    /// Resolved class `0x70` controlled ship pointer (`0` when on foot).
    pub controlled_ship_ptr: u64,
    /// Resolved `soft_target` component pointer from `ComponentRegistry`.
    pub soft_target_ptr: u64,
    /// Resolved class `0x49` object ancestor of `soft_target_ptr`.
    pub soft_target_obj_ptr: u64,
    /// Resolved class `0x54` ancestor pointer walked from `parent_ptr`.
    pub ancestor_54_ptr: u64,
    /// Resolved class `0x58` ancestor pointer walked from `parent_ptr`.
    pub ancestor_58_ptr: u64,
    /// Resolved class `0x6d`/`0x33` ancestor pointer walked from `parent_ptr`.
    pub ancestor_6d33_ptr: u64,
    /// Set 1.0 (`PRES_PARENT`, `0x70`): parent/room component pointer.
    pub parent_ptr: u64,
    /// Set 1.1 (`PRES_VECTOR`, `0x308`): controlled-object vector `[begin, end, capacity]`.
    pub vector_ptrs: [u64; 3],
    /// Set 1.2 (`PRES_POSITION`, `0x6ab8`): player control position tag.
    pub control_position: u32,
    /// Pre-evaluated seated predicate (`0xd7d2e0`) for this slot.
    pub is_seated: bool,
    /// Pre-evaluated exterior visibility predicate (`0x9fd770`) for this slot.
    pub show_own_exterior: bool,
    /// Pre-evaluated interior visibility predicate (`0x9fd710`) for this slot.
    pub show_own_interior: bool,
    /// Set 1.3 (image global `0x6b661e8`): environment zone pointer.
    pub env_zone_ptr: u64,
    /// Set 2.0 (`PRES_TARGET`, `0x6dd0`): player soft target runtime ID.
    pub soft_target: u64,
    /// Set 2.1 (player `0x6aa8`): player HUD anchor state word.
    pub hud_anchor: u64,
    /// Set 2.2 (image global `0x2f4b750`): input rotation state word.
    pub input_rotation: u64,
    /// Set 2.3 (image global `0x31be630`): flight coefficients state word.
    pub coefficients: u64,
    /// Set 3.0 (image global `0x38f0728`): trigger input bytes.
    pub triggers: u64,
    /// Set 3.1 (image global `0x2f4b7d0`): input full-stop state word.
    pub input_full_stop: u64,
    /// Set 3.2 (image global `0x2f4b828`): input flight-control state word.
    pub input_flight_control: u64,
    /// Set 3.3 (player `0x6c00`): player room/cockpit state word.
    pub player_room: u64,
}

impl PresFields {
    /// Zeroed placeholder field pack before any live capture.
    pub(crate) const EMPTY: Self = Self {
        player_ptr: 0,
        occupied_ship_ptr: 0,
        controlled_ship_ptr: 0,
        soft_target_ptr: 0,
        soft_target_obj_ptr: 0,
        ancestor_54_ptr: 0,
        ancestor_58_ptr: 0,
        ancestor_6d33_ptr: 0,
        parent_ptr: 0,
        vector_ptrs: [0; 3],
        control_position: 0,
        is_seated: false,
        show_own_exterior: true,
        show_own_interior: true,
        env_zone_ptr: 0,
        soft_target: 0,
        hud_anchor: 0,
        input_rotation: 0,
        coefficients: 0,
        triggers: 0,
        input_full_stop: 0,
        input_flight_control: 0,
        player_room: 0,
    };
}

/// Immutable snapshot of all 12 `pilot_present/census.h` fields for one client presentation frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PresSnapshot {
    /// Client slot identifier (`1` for host, `2..N` for remote clients).
    pub slot_id: u32,
    /// Simulation step tick when this presentation snapshot was captured.
    pub tick: u64,
    /// Runtime ID of this client's player entity.
    pub player_rid: u64,
    /// Runtime ID of this client's controlled ship.
    pub ship_rid: u64,
    /// Runtime ID of this client's current sector.
    pub sector_rid: u64,
    /// Canonical `slot 1` player object pointer (`pslot_p1`) for read-hook identity matching.
    pub p1_ptr: u64,
    /// Presented client slot `k` player object pointer (`pslots[k].player`).
    pub pk_ptr: u64,
    /// Canonical `slot 1` occupied ship pointer (`0x75`) for predicate isolation.
    pub p1_occupied_ship_ptr: u64,
    /// Presented client's occupied ship pointer (`0x75`).
    pub occupied_ship_ptr: u64,
    /// Presented client's controlled ship pointer (`0x70`, `0` when walking).
    pub controlled_ship_ptr: u64,
    /// Presented client's resolved soft-target component pointer.
    pub soft_target_ptr: u64,
    /// Presented client's resolved soft-target object (`0x49`) pointer.
    pub soft_target_obj_ptr: u64,
    /// Canonical `slot 1` class `0x54` ancestor pointer for render-filter isolation.
    pub p1_ancestor_54_ptr: u64,
    /// Presented client's class `0x54` ancestor pointer.
    pub ancestor_54_ptr: u64,
    /// Presented client's class `0x58` ancestor pointer.
    pub ancestor_58_ptr: u64,
    /// Presented client's class `0x6d`/`0x33` ancestor pointer.
    pub ancestor_6d33_ptr: u64,
    /// Pre-evaluated seated predicate (`0xd7d2e0`) for the presented client.
    pub is_seated: bool,
    /// Pre-evaluated exterior visibility flag (`0x9fd770`) for the presented client.
    pub show_own_exterior: bool,
    /// Pre-evaluated interior visibility flag (`0x9fd710`) for the presented client.
    pub show_own_interior: bool,
    /// Set 1.0 (`PRES_PARENT`, `0x70`): parent/room component pointer.
    pub parent_ptr: u64,
    /// Set 1.1 (`PRES_VECTOR`, `0x308`): controlled-object vector `[begin, end, capacity]`.
    pub vector_ptrs: [u64; 3],
    /// Set 1.2 (`PRES_POSITION`, `0x6ab8`): player control position tag.
    pub control_position: u32,
    /// Set 1.3 (image global `0x6b661e8`): player controller environment zone pointer.
    pub env_zone_ptr: u64,
    /// Set 2.0 (`PRES_TARGET`, `0x6dd0`): player soft target runtime ID or pointer.
    pub soft_target: u64,
    /// Set 2.1 (player `0x6aa8`): player HUD anchor state word.
    pub hud_anchor: u64,
    /// Set 2.2 (image global `0x2f4b750`): input rotation state word.
    pub input_rotation: u64,
    /// Set 2.3 (image global `0x31be630`): flight coefficients state word.
    pub coefficients: u64,
    /// Set 3.0 (image global `0x38f0728`): trigger input bytes.
    pub triggers: u64,
    /// Set 3.1 (image global `0x2f4b7d0`): input full-stop state word.
    pub input_full_stop: u64,
    /// Set 3.2 (image global `0x2f4b828`): input flight-control state word.
    pub input_flight_control: u64,
    /// Set 3.3 (player `0x6c00`): player room/cockpit state word.
    pub player_room: u64,
    /// Camera position `[x, y, z]` in meters.
    pub camera_pos: [f64; 3],
    /// Camera orientation quaternion `[x, y, z, w]`.
    pub camera_rot: [f32; 4],
}

impl PresSnapshot {
    /// Zeroed immutable placeholder snapshot before any client enters presentation scope.
    pub(crate) const EMPTY: Self = Self {
        slot_id: 0,
        tick: 0,
        player_rid: 0,
        ship_rid: 0,
        sector_rid: 0,
        p1_ptr: 0,
        pk_ptr: 0,
        p1_occupied_ship_ptr: 0,
        occupied_ship_ptr: 0,
        controlled_ship_ptr: 0,
        soft_target_ptr: 0,
        soft_target_obj_ptr: 0,
        p1_ancestor_54_ptr: 0,
        ancestor_54_ptr: 0,
        ancestor_58_ptr: 0,
        ancestor_6d33_ptr: 0,
        is_seated: false,
        show_own_exterior: true,
        show_own_interior: true,
        parent_ptr: 0,
        vector_ptrs: [0; 3],
        control_position: 0,
        env_zone_ptr: 0,
        soft_target: 0,
        hud_anchor: 0,
        input_rotation: 0,
        coefficients: 0,
        triggers: 0,
        input_full_stop: 0,
        input_flight_control: 0,
        player_room: 0,
        camera_pos: [0.0; 3],
        camera_rot: [0.0, 0.0, 0.0, 1.0],
    };

    /// Build a `PresSnapshot` seeded with identity, target, and camera pose from a `ClientSnapshot`.
    pub(crate) const fn from_client_snapshot(snap: &ClientSnapshot) -> Self {
        Self {
            slot_id: snap.slot_id,
            tick: snap.tick,
            player_rid: snap.player_rid,
            ship_rid: snap.ship_rid,
            sector_rid: snap.sector_rid,
            soft_target: snap.target_rid,
            camera_pos: snap.camera_pos,
            camera_rot: snap.camera_rot,
            ..Self::EMPTY
        }
    }

    /// Capture an immutable presentation snapshot from `(p1_fields, pk_fields)` without mutating `slot 1`.
    pub(crate) const fn capture_from_pair(
        slot_id: u32,
        tick: u64,
        p1_fields: &PresFields,
        pk_fields: &PresFields,
    ) -> Self {
        let src = if slot_id <= 1 { p1_fields } else { pk_fields };
        Self {
            slot_id,
            tick,
            p1_ptr: p1_fields.player_ptr,
            pk_ptr: src.player_ptr,
            p1_occupied_ship_ptr: p1_fields.occupied_ship_ptr,
            occupied_ship_ptr: src.occupied_ship_ptr,
            controlled_ship_ptr: src.controlled_ship_ptr,
            soft_target_ptr: src.soft_target_ptr,
            soft_target_obj_ptr: src.soft_target_obj_ptr,
            p1_ancestor_54_ptr: p1_fields.ancestor_54_ptr,
            ancestor_54_ptr: src.ancestor_54_ptr,
            ancestor_58_ptr: src.ancestor_58_ptr,
            ancestor_6d33_ptr: src.ancestor_6d33_ptr,
            is_seated: src.is_seated,
            show_own_exterior: src.show_own_exterior,
            show_own_interior: src.show_own_interior,
            parent_ptr: src.parent_ptr,
            vector_ptrs: src.vector_ptrs,
            control_position: src.control_position,
            env_zone_ptr: src.env_zone_ptr,
            soft_target: src.soft_target,
            hud_anchor: src.hud_anchor,
            input_rotation: src.input_rotation,
            coefficients: src.coefficients,
            triggers: src.triggers,
            input_full_stop: src.input_full_stop,
            input_flight_control: src.input_flight_control,
            player_room: src.player_room,
            ..Self::EMPTY
        }
    }

    /// Read a player-object census field in O(1) by its `U::Player` byte offset (`0x70`, `0x308`, ...).
    pub(crate) const fn player_field(&self, offset: u32) -> Option<u64> {
        match offset {
            PRES_PARENT => Some(self.parent_ptr),
            PRES_VECTOR => Some(self.vector_ptrs[0]),
            0x310 => Some(self.vector_ptrs[1]),
            0x318 => Some(self.vector_ptrs[2]),
            PRES_HUD_ANCHOR => Some(self.hud_anchor),
            PRES_POSITION => Some(self.control_position as u64),
            PRES_PLAYER_ROOM => Some(self.player_room),
            PRES_TARGET => Some(self.soft_target),
            _ => None,
        }
    }

    /// Read an image-global census field in O(1) by its logical global index (`0..6`).
    pub(crate) const fn global_field(&self, global_idx: u8) -> Option<u64> {
        match global_idx {
            GLOBAL_ENV_ZONE => Some(self.env_zone_ptr),
            GLOBAL_INPUT_ROTATION => Some(self.input_rotation),
            GLOBAL_COEFFICIENTS => Some(self.coefficients),
            GLOBAL_TRIGGERS => Some(self.triggers),
            GLOBAL_INPUT_FULL_STOP => Some(self.input_full_stop),
            GLOBAL_INPUT_FLIGHT_CONTROL => Some(self.input_flight_control),
            _ => None,
        }
    }

    /// Count disagreements across all 12 watched census fields against a shadow `PresFields` capture.
    pub(crate) const fn diff_fields(&self, shadow: &PresFields) -> u32 {
        let mut diffs = 0u32;
        if self.parent_ptr != shadow.parent_ptr {
            diffs += 1;
        }
        if self.vector_ptrs[0] != shadow.vector_ptrs[0]
            || self.vector_ptrs[1] != shadow.vector_ptrs[1]
            || self.vector_ptrs[2] != shadow.vector_ptrs[2]
        {
            diffs += 1;
        }
        if self.control_position != shadow.control_position {
            diffs += 1;
        }
        if self.env_zone_ptr != shadow.env_zone_ptr {
            diffs += 1;
        }
        if self.soft_target != shadow.soft_target {
            diffs += 1;
        }
        if self.hud_anchor != shadow.hud_anchor {
            diffs += 1;
        }
        if self.input_rotation != shadow.input_rotation {
            diffs += 1;
        }
        if self.coefficients != shadow.coefficients {
            diffs += 1;
        }
        if self.triggers != shadow.triggers {
            diffs += 1;
        }
        if self.input_full_stop != shadow.input_full_stop {
            diffs += 1;
        }
        if self.input_flight_control != shadow.input_flight_control {
            diffs += 1;
        }
        if self.player_room != shadow.player_room {
            diffs += 1;
        }
        diffs
    }

    /// Read the primary 64-bit word for one `(set, index)` field in `CENSUS_SETS`.
    pub(crate) const fn read_field(&self, set: FieldSet, index: u8) -> Option<u64> {
        match (set, index) {
            (FieldSet::Set1ParentVectorPosition, 0) => Some(self.parent_ptr),
            (FieldSet::Set1ParentVectorPosition, 1) => Some(self.vector_ptrs[0]),
            (FieldSet::Set1ParentVectorPosition, 2) => Some(self.control_position as u64),
            (FieldSet::Set1ParentVectorPosition, 3) => Some(self.env_zone_ptr),
            (FieldSet::Set2TargetHudAnchor, 0) => Some(self.soft_target),
            (FieldSet::Set2TargetHudAnchor, 1) => Some(self.hud_anchor),
            (FieldSet::Set2TargetHudAnchor, 2) => Some(self.input_rotation),
            (FieldSet::Set2TargetHudAnchor, 3) => Some(self.coefficients),
            (FieldSet::Set3CameraPlayerRoom, 0) => Some(self.triggers),
            (FieldSet::Set3CameraPlayerRoom, 1) => Some(self.input_full_stop),
            (FieldSet::Set3CameraPlayerRoom, 2) => Some(self.input_flight_control),
            (FieldSet::Set3CameraPlayerRoom, 3) => Some(self.player_room),
            _ => None,
        }
    }
}

/// Active thread-local presentation binding returned by `current_pres_context()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PresActive {
    /// Bound client slot (`1` for host, `2..N` for remote clients).
    pub slot: u32,
    /// Immutable presentation snapshot owned by this thread for the current frame.
    pub snapshot: PresSnapshot,
}

/// One lock-free thread-keyed slot storing an immutable `PresSnapshot` for a single OS thread.
pub(crate) struct PresSlot {
    /// Owning OS thread ID (`0` when free; claimed atomically via CAS).
    owner_tid: AtomicU32,
    /// `true` once `client_slot` and `snapshot` are published for `owner_tid`.
    active: AtomicBool,
    /// Client slot bound on `owner_tid`.
    client_slot: AtomicU32,
    /// Snapshot written exclusively by `owner_tid` after claiming `owner_tid`.
    snapshot: Cell<PresSnapshot>,
}

impl PresSlot {
    /// Construct an unoccupied thread-keyed presentation slot at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            owner_tid: AtomicU32::new(0),
            active: AtomicBool::new(false),
            client_slot: AtomicU32::new(0),
            snapshot: Cell::new(PresSnapshot::EMPTY),
        }
    }

    /// Clear this slot's state and release ownership back to the free pool; returns `true` if it was active.
    fn clear(&self) -> bool {
        let was_active = self.active.swap(false, AcqRel);
        self.client_slot.store(0, Relaxed);
        self.snapshot.set(PresSnapshot::EMPTY);
        self.owner_tid.store(0, Release);
        was_active
    }
}

/// Lock-free fixed table mapping up to `N` concurrent thread IDs to immutable `PresSnapshot`s.
pub(crate) struct PresSlotTable<const N: usize = MAX_PRES_THREADS> {
    /// Fixed array of thread-keyed presentation slots (zero heap allocation).
    slots: [PresSlot; N],
    /// Count of currently active slots; enables an O(1) zero-scan fast path when no thread is bound.
    active_count: AtomicU32,
    /// Cumulative successful context entries across all threads.
    enters: AtomicU64,
    /// Count of failed entries when all `N` thread slots were simultaneously occupied.
    full_rejects: AtomicU64,
}

impl<const N: usize> PresSlotTable<N> {
    /// Construct an empty lock-free thread-keyed presentation slot table at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            slots: [const { PresSlot::new() }; N],
            active_count: AtomicU32::new(0),
            enters: AtomicU64::new(0),
            full_rejects: AtomicU64::new(0),
        }
    }

    /// Clear every slot and diagnostic counter (session stop or restore).
    pub(crate) fn reset(&self) {
        for slot in &self.slots {
            let _ = slot.clear();
        }
        self.active_count.store(0, Release);
        self.enters.store(0, Relaxed);
        self.full_rejects.store(0, Relaxed);
    }

    /// Bind `(client_slot, snapshot)` for explicit thread ID `tid`; returns `false` if `tid == 0` or full.
    pub(crate) fn enter_for_tid(&self, tid: u32, client_slot: u32, snapshot: PresSnapshot) -> bool {
        if tid == 0 {
            return false;
        }
        // Fast path: reuse or update the slot already owned by this thread.
        for entry in &self.slots {
            if entry.owner_tid.load(Acquire) == tid {
                let was_active = entry.active.swap(false, AcqRel);
                entry.snapshot.set(snapshot);
                entry.client_slot.store(client_slot, Relaxed);
                entry.active.store(true, Release);
                if !was_active {
                    self.active_count.fetch_add(1, AcqRel);
                }
                self.enters.fetch_add(1, Relaxed);
                return true;
            }
        }
        // Slow path: atomically claim a free slot (`owner_tid == 0`) via CAS.
        for entry in &self.slots {
            if entry.owner_tid.compare_exchange(0, tid, AcqRel, Acquire).is_ok() {
                entry.snapshot.set(snapshot);
                entry.client_slot.store(client_slot, Relaxed);
                entry.active.store(true, Release);
                self.active_count.fetch_add(1, AcqRel);
                self.enters.fetch_add(1, Relaxed);
                return true;
            }
        }
        self.full_rejects.fetch_add(1, Relaxed);
        false
    }

    /// Release the active presentation context owned by explicit thread ID `tid`.
    pub(crate) fn exit_for_tid(&self, tid: u32) -> bool {
        if tid == 0 {
            return false;
        }
        for entry in &self.slots {
            if entry.owner_tid.load(Acquire) == tid {
                if entry.clear() {
                    self.active_count.fetch_sub(1, AcqRel);
                }
                return true;
            }
        }
        false
    }

    /// Read the immutable presentation context currently bound for explicit thread ID `tid`.
    pub(crate) fn current_for_tid(&self, tid: u32) -> Option<PresActive> {
        if tid == 0 || self.active_count.load(Acquire) == 0 {
            return None;
        }
        for entry in &self.slots {
            if entry.owner_tid.load(Acquire) == tid {
                if entry.active.load(Acquire) {
                    return Some(PresActive {
                        slot: entry.client_slot.load(Relaxed),
                        snapshot: entry.snapshot.get(),
                    });
                }
                return None;
            }
        }
        None
    }

    /// Fast O(1) lookup of one player-object field by offset for explicit thread ID `tid`.
    pub(crate) fn active_player_field_for_tid(&self, tid: u32, offset: u32) -> Option<u64> {
        self.current_for_tid(tid).and_then(|active| active.snapshot.player_field(offset))
    }

    /// Fast O(1) lookup of one image-global field by logical index (`0..6`) for explicit thread ID `tid`.
    pub(crate) fn active_global_field_for_tid(&self, tid: u32, global_idx: u8) -> Option<u64> {
        self.current_for_tid(tid).and_then(|active| active.snapshot.global_field(global_idx))
    }

    /// Bind `(client_slot, snapshot)` for the calling OS thread (`x4::os::thread_id()`).
    pub(crate) fn enter(&self, client_slot: u32, snapshot: PresSnapshot) -> bool {
        self.enter_for_tid(os::thread_id(), client_slot, snapshot)
    }

    /// Release the calling OS thread's active presentation context.
    pub(crate) fn exit(&self) -> bool {
        self.exit_for_tid(os::thread_id())
    }

    /// Read the calling OS thread's active immutable presentation context, if entered.
    pub(crate) fn current(&self) -> Option<PresActive> {
        if self.active_count.load(Acquire) == 0 {
            return None;
        }
        self.current_for_tid(os::thread_id())
    }

    /// Fast O(1) lookup of one player-object field for the calling OS thread (`None` when unbound).
    pub(crate) fn active_player_field(&self, offset: u32) -> Option<u64> {
        if self.active_count.load(Acquire) == 0 {
            return None;
        }
        self.active_player_field_for_tid(os::thread_id(), offset)
    }

    /// Fast O(1) lookup of one image-global field (`0..6`) for the calling OS thread (`None` when unbound).
    pub(crate) fn active_global_field(&self, global_idx: u8) -> Option<u64> {
        if self.active_count.load(Acquire) == 0 {
            return None;
        }
        self.active_global_field_for_tid(os::thread_id(), global_idx)
    }

    /// Return `true` when at least one thread currently holds an active presentation binding.
    pub(crate) fn any_active(&self) -> bool {
        self.active_count.load(Acquire) != 0
    }

    /// Count of slots currently occupied by active threads.
    pub(crate) fn active_threads(&self) -> usize {
        self.slots.iter().filter(|s| s.owner_tid.load(Acquire) != 0 && s.active.load(Acquire)).count()
    }

    /// Total successful context entries recorded in this table.
    pub(crate) fn enter_count(&self) -> u64 {
        self.enters.load(Relaxed)
    }

    /// Total context entries rejected because all `N` thread slots were busy.
    pub(crate) fn full_reject_count(&self) -> u64 {
        self.full_rejects.load(Relaxed)
    }
}
