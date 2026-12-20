//! Published-bank-only Client-2 view scope for the Presentation Window helper thread.
//! Establishes `p1`'s published `VIEW_CACHE[bank]` parent, `pres_room`'s published view attention,
//! `pilot_eye` (single published bank + TID-gated live pose), and `pilot_walk_camera` while
//! serialized by `window::SCOPE`, never touching `MoveWorker`'s live SIM fields or back bank (`1 - bank`).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, guard, image};

use crate::players::camera::{pilot_eye, pilot_walk_camera};

use super::PresBinding;

/// Offset of published view-bank attention inside a `Component` (`PRES_VIEW_ATTENTION`, `+0x118`).
const VIEW_ATTENTION: usize = 0x118;
/// High-attention level applied to the presented client's cockpit/walk room (`PRES_ROOM_ATTENTION`).
const ROOM_ATTENTION: i32 = 11;

/// Helper view scopes entered across Client 2 Presentation Window draws.
static VIEW_SCOPES: AtomicU64 = AtomicU64::new(0);
/// CAS restore mismatches observed while restoring the published view-bank parent pointer.
static VIEW_SCOPE_LOST: AtomicU64 = AtomicU64::new(0);

/// Saved published-bank state restored on unwind after a Client-2 helper draw.
struct SavedView {
    /// Address of `p1 + VIEW_CACHE + bank * VIEW_CACHE_STRIDE` when swapped, else `Address::NULL`.
    parent_slot: Address,
    /// Original published parent pointer saved from `parent_slot`.
    parent_saved: u64,
    /// Client 2's room pointer written into `parent_slot`.
    parent_written: u64,
    /// Address of `pres_room + VIEW_ATTENTION + bank * VIEW_CACHE_STRIDE` when swapped, else `Address::NULL`.
    attention_slot: Address,
    /// Original published view-bank attention saved from `attention_slot`.
    attention_saved: i32,
    /// Vtable-free single-bank `pilot_eye` guard to restore on leave.
    eye_guard: Option<pilot_eye::HelperEyeGuard>,
    /// Whether `pilot_walk_camera::helper_enter` ran and must be paired with `helper_leave`.
    walk_cam_entered: bool,
}

impl SavedView {
    /// Enter the published-bank-only Client-2 view scope for `binding` on `bank`, failing closed (`None`)
    /// if frame-thread `pres_enter()` is already open or the published bank flipped.
    fn enter(binding: &PresBinding, bank: u32) -> Option<Self> {
        let mut saved = Self {
            parent_slot: Address::NULL,
            parent_saved: 0,
            parent_written: 0,
            attention_slot: Address::NULL,
            attention_saved: 0,
            eye_guard: None,
            walk_cam_entered: false,
        };
        if bank > 1 || binding.p1_ptr == 0 || binding.parent_ptr == 0 {
            return None;
        }
        // Fail closed if frame-thread pres_enter() is already open or the published bank flipped so we never
        // draw an un-scoped helper frame with Player 1's view/eye pose.
        if pilot_eye::c_api::present_open() != 0
            || image::read_global::<u32>(&component::global::VIEW_CACHE_LATEST_INDEX) != Some(bank)
        {
            return None;
        }
        let bank_off = bank as usize * component::VIEW_CACHE_STRIDE;
        let p1 = Address::new(binding.p1_ptr as usize);
        let room = Address::new(binding.parent_ptr as usize);

        // 1. Swap ONLY the published view bank's parent slot on p1 (never live +0x70 or back bank 1 - bank).
        let parent_slot = p1.offset(component::VIEW_CACHE + bank_off);
        if let Some(old_parent) = parent_slot.read::<u64>()
            && old_parent != binding.parent_ptr
            && parent_slot.compare_exchange_u64(old_parent, binding.parent_ptr) == old_parent
        {
            saved.parent_slot = parent_slot;
            saved.parent_saved = old_parent;
            saved.parent_written = binding.parent_ptr;
        }

        // 2. Lift ONLY the published view-bank attention of Client 2's room (never live SIM +0x1ec).
        if binding.room_is {
            let attn_slot = room.offset(VIEW_ATTENTION + bank_off);
            if let Some(old_attn) = attn_slot.read::<i32>()
                && old_attn != ROOM_ATTENTION
            {
                attn_slot.store_plain(ROOM_ATTENTION);
                saved.attention_slot = attn_slot;
                saved.attention_saved = old_attn;
            }
        }

        // 3. Establish Client 2's seat/walk eye pose in the published bank + 0xd81ec0 hook (zero vtable swap).
        let camera = Address::new(binding.camera_ptr as usize);
        saved.eye_guard = Some(pilot_eye::helper_enter(
            p1,
            bank,
            Address::new(binding.ship_ptr as usize),
            room,
            Address::new(binding.p1_room_ptr as usize),
            camera,
        ));

        // 4. Take slot 1's head-movement chain off the local camera for this draw via CAS.
        if !camera.is_null() {
            pilot_walk_camera::helper_enter(camera, binding.slot_walking);
            saved.walk_cam_entered = true;
        }

        VIEW_SCOPES.fetch_add(1, Relaxed);
        Some(saved)
    }

    /// Restore every published-bank pointer in strict reverse order of `enter`.
    fn leave(self) {
        if self.walk_cam_entered {
            pilot_walk_camera::helper_leave();
        }
        if let Some(eye) = self.eye_guard {
            eye.leave();
        }
        if !self.attention_slot.is_null() {
            self.attention_slot.store_plain(self.attention_saved);
        }
        if !self.parent_slot.is_null()
            && self.parent_slot.compare_exchange_u64(self.parent_written, self.parent_saved)
                != self.parent_written
        {
            VIEW_SCOPE_LOST.fetch_add(1, Relaxed);
        }
    }
}

/// Execute `body` with Client 2's TLS `PresBinding` plus published-bank `pilot_eye`/`pwcam` view scope.
pub(crate) fn with_helper_scope<R: Default>(
    binding: PresBinding,
    bank: u32,
    body: impl FnOnce() -> R,
) -> Option<R> {
    if !super::enter_helper(binding) {
        return None;
    }
    let Some(saved) = SavedView::enter(&binding, bank) else {
        super::exit_helper();
        return None;
    };
    let result = guard::finally(body, || {
        saved.leave();
        super::exit_helper();
    });
    Some(result)
}

/// Return cumulative Client-2 helper view scopes entered (`prh_vscope`).
pub(super) fn view_scopes_total() -> u64 {
    VIEW_SCOPES.load(Relaxed)
}

/// Return cumulative CAS restore mismatches in the helper view scope (`prh_vscope_lost`).
pub(super) fn view_scope_lost_total() -> u64 {
    VIEW_SCOPE_LOST.load(Relaxed)
}

/// Reset helper view-scope telemetry counters at gate stop.
pub(super) fn reset() {
    VIEW_SCOPES.store(0, Relaxed);
    VIEW_SCOPE_LOST.store(0, Relaxed);
}
