//! The arms, right before LoadGame on the UI thread: the agreed head (with Remove's patch), the local lists in two
//! blocks of the map's own, the UI element rule, the tick rows and the removal rows. A rerun after a loading-UI
//! reload is accepted.
use x4::c::Opaque;
use x4::data::{id_registry, memory};
use x4::{Address, CText, Ordering};

use super::c_api;
use super::head_apply::apply;
use super::lists_apply::link;
use super::map_read;
use super::pins_verify;
use super::state::STATE;
use super::types::{
    AllocateFn, BASE_MAX, LOCAL_UI_BLOCK, LOCAL_VIEW_BLOCK, MODE_OBSERVE, MODE_SET, ROUTE_COUNT, ROUTE_UI,
    ROUTE_VIEW,
};

/// The alignment our SMem::Allocate calls ask for.
const ALLOCATE_ALIGNMENT: u32 = 16;
/// One block as EnsureFreeSlots allocates it.
const BLOCK_BYTES: u32 = id_registry::proposed::UNIVERSE_ID_BLOCK_BYTES;

/// Refuse with `why` as the stage.
fn refuse(why: &'static core::ffi::CStr) -> bool {
    STATE.stage.set(CText::of(why));
    false
}

/// Arm at the agreed head `base` (0: observe) (C's rid_arm).
pub fn arm(base: u32) -> bool {
    if STATE.mode.get() != 0 {
        let mode = if base != 0 { MODE_SET } else { MODE_OBSERVE };
        return c_api::stats_active() != 0 && STATE.base.get() == base && STATE.mode.get() == mode;
    }
    if c_api::stats_active() == 0
        || c_api::boot_mode() == 0
        || c_api::boot_phase() != 0
        || c_api::stats_issued() != 0
        || x4::os::thread_id() != c_api::ui_thread()
    {
        return refuse(c"phase");
    }
    if c_api::world_identity_installed() == 0 || c_api::world_identities_present() == 0 {
        return refuse(c"identities");
    }
    if base > BASE_MAX {
        return refuse(c"base_range");
    }
    if !pins_verify::pins() {
        return refuse(c"pins");
    }
    let map = map_read::map();
    if map.is_null() {
        return refuse(c"map");
    }
    if base != 0 && c_api::install() == 0 {
        return false;
    }
    let ok = map_read::lock(map).plain(|| {
        STATE.before.set(map_read::counts(map));
        STATE.head_before.set(STATE.before.get().head);
        let ok = base == 0 || apply(map, base);
        if ok {
            STATE.base.set(base);
            STATE.now.set(map_read::counts(map));
            STATE.mode.set(if base != 0 { MODE_SET } else { MODE_OBSERVE });
            if base == 0 {
                STATE.stage.set(CText::of(c"observe"));
            }
            STATE.active.swap(i32::from(base != 0), Ordering::SeqCst);
        }
        ok
    });
    if !ok
        && STATE.installed.get() != 0
        && c_api::swap(STATE.patched_word.get(), STATE.original_word.get()) != 0
    {
        STATE.installed.set(0);
    }
    ok
}

/// SMem::Allocate(size, 0, 0, 0, 16), or the tests' stand-in (C's rid_allocate).
pub fn allocate(size: usize) -> Opaque {
    if let Some(native) = STATE.allocate_native.get() {
        return native(size);
    }
    let allocate: AllocateFn = memory::function::ALLOCATE.as_c_fn();
    allocate(size, 0, 0, 0, ALLOCATE_ALIGNMENT)
}

/// Whether block `block` of the map has its pointer.
fn block_exists(map: Address, block: u32) -> bool {
    !map.offset(id_registry::proposed::BANKS + block as usize * 8).load_plain::<Address>().is_null()
}

/// A block for a local list: one the last session left, or a new one.
fn block_take() -> Opaque {
    let spare = super::map_again::spare_take();
    if spare.is_null() { allocate(BLOCK_BYTES as usize) } else { Opaque::of_value(spare.value()) }
}

/// The two local lists' blocks, taken, zeroed and linked under X4's map lock (C's rid_local_build).
pub fn build(map: Address) -> bool {
    if block_exists(map, LOCAL_UI_BLOCK) || block_exists(map, LOCAL_VIEW_BLOCK) {
        return refuse(c"local_blocks");
    }
    let ui = block_take();
    let view = block_take();
    if ui.is_null() || view.is_null() {
        return refuse(c"local_allocate");
    }
    c_api::block_zero(ui, BLOCK_BYTES as usize);
    c_api::block_zero(view, BLOCK_BYTES as usize);
    map_read::lock(map).plain(|| {
        link(map, &STATE.local[ROUTE_UI as usize], LOCAL_UI_BLOCK, Address::new(ui.value()));
        link(map, &STATE.local[ROUTE_VIEW as usize], LOCAL_VIEW_BLOCK, Address::new(view.value()));
        STATE.local_built.set(1);
        for i in 0..ROUTE_COUNT {
            STATE.local_now[i].copy_from(&STATE.local[i]);
        }
    });
    super::ui_locks::install();
    true
}

/// The local lists, right after a set arm, before the load (C's rid_local_arm).
pub fn local_arm() -> bool {
    if STATE.local_on.load(Ordering::SeqCst) != 0 {
        return STATE.mode.get() == MODE_SET;
    }
    if STATE.mode.get() != MODE_SET
        || c_api::stats_active() == 0
        || STATE.sealed.get() != 0
        || x4::os::thread_id() != c_api::ui_thread()
    {
        return refuse(c"local_phase");
    }
    if c_api::created_installed() == 0 {
        return refuse(c"local_hook");
    }
    if !pins_verify::local_pins() {
        return refuse(c"local_pins");
    }
    let map = map_read::map();
    if map.is_null() {
        return refuse(c"map");
    }
    if !build(map) {
        return false;
    }
    STATE.local_on.swap(1, Ordering::SeqCst);
    true
}

/// The UI element rule, right after the local lists (C's rid_ui_elements_arm).
pub fn ui_elements_arm() -> bool {
    if STATE.local_on.load(Ordering::SeqCst) == 0 {
        return refuse(c"ui_elements_local");
    }
    if !pins_verify::ui_element_pins() {
        return refuse(c"ui_elements_pins");
    }
    STATE.ui_elements_on.set(1);
    true
}

/// The tick rows, with set mode, before the seal (C's rid_rows_arm).
pub fn rows_arm() -> bool {
    if STATE.rows_on.get() != 0 {
        return true;
    }
    if STATE.mode.get() != MODE_SET || STATE.sealed.get() != 0 {
        return false;
    }
    STATE.row_open.clear();
    STATE.rows.store(0, Ordering::SeqCst);
    STATE.rows_on.set(1);
    true
}

/// The removal rows, once Remove is patched (C's rid_removes_arm).
pub fn removes_arm() -> bool {
    if STATE.mode.get() == 0 || STATE.installed.get() == 0 {
        return false;
    }
    STATE.removes_on.swap(1, Ordering::SeqCst);
    true
}
