//! HoloMap's vtable entry 915 swapped to our hook (install), checked every tick (stop_due) and swapped back
//! (restore). One pointer-sized CAS each way (patch::swap_entry): a thread calling through the entry gets either
//! X4's function or ours, both complete.
use core::sync::atomic::Ordering::SeqCst;

use x4::hook::Code;
use x4::{Address, CText, image, net, os, patch};

use super::frame_skip::{Prepare, forget, parse_map_stride, parse_stride, prepare};
use super::state::STATE;
use super::types::{DEFAULT_MAP_STRIDE, MAP_STRIDE_AUTO, MODE_MASK, MODE_OFF};
use super::x4_needs::{HOLOMAP_VTABLE, PREPARE, PREPARE_SLOT};

/// The vtable entry in the running build.
fn entry() -> Address {
    image::address(HOLOMAP_VTABLE).offset(8 * PREPARE_SLOT)
}

/// Our hook's address.
fn ours() -> Address {
    Code::of::<Prepare>(prepare).address()
}

/// The stage named `stage`.
fn stage(stage: &'static core::ffi::CStr) {
    STATE.stage.set(CText::of(stage));
}

/// Armed with the mode in `flags` (or already): true. False with the stage naming why ("state": mode 0 or no image;
/// "entry": the entry is not X4's preparation, nothing changed; "swap": the CAS lost).
pub fn install(flags: u32) -> bool {
    if STATE.installed.load(SeqCst) != 0 {
        return true;
    }
    let mode = flags & MODE_MASK;
    if mode == MODE_OFF || image::base().is_null() {
        stage(c"state");
        return false;
    }
    if entry().read::<usize>() != Some(PREPARE.entry().value()) {
        stage(c"entry");
        return false;
    }
    STATE.per_ms.store(os::performance_frequency() / 1000, SeqCst);
    let mut buf = [0u8; 8];
    let len = net::environment_variable(c"X4MP_HOLO_HUD_STRIDE", &mut buf) as usize;
    STATE.hud_stride.store(parse_stride(&buf[..len.min(buf.len())]), SeqCst);
    let mut map_buf = [0u8; 8];
    let map_len = net::environment_variable(c"X4MP_HOLO_MAP_STRIDE", &mut map_buf) as usize;
    let map_cfg = parse_map_stride(&map_buf[..map_len.min(map_buf.len())]);
    STATE.map_stride_cfg.store(map_cfg, SeqCst);
    STATE.map_stride_now.store(
        if map_cfg == MAP_STRIDE_AUTO { DEFAULT_MAP_STRIDE } else { map_cfg },
        SeqCst,
    );
    forget();
    STATE.mode.store(mode, SeqCst);
    if !patch::swap_entry(entry(), PREPARE.entry(), ours()) {
        STATE.mode.store(MODE_OFF, SeqCst);
        stage(c"swap");
        return false;
    }
    STATE.installed.store(1, SeqCst);
    STATE.restored.store(0, SeqCst);
    stage(c"armed");
    true
}

/// Every map scene X4 draws passes our entry now.
pub(crate) fn armed() -> bool {
    STATE.installed.load(SeqCst) != 0 && STATE.mode.load(SeqCst) != MODE_OFF
}

/// The every-tick check: true (stop the gate) once the entry no longer holds our hook while installed.
pub fn stop_due() -> bool {
    if STATE.installed.load(SeqCst) == 0 {
        return false;
    }
    if entry().read::<usize>() == Some(ours().value()) {
        return false;
    }
    STATE.failures.fetch_add(1, SeqCst);
    stage(c"entry_changed");
    true
}

/// X4's entry back when it is still ours (a foreign value stays: "restore_foreign"); idempotent, safe unarmed.
pub fn restore() {
    STATE.mode.store(MODE_OFF, SeqCst);
    if STATE.installed.load(SeqCst) == 0 {
        return;
    }
    if patch::swap_entry(entry(), ours(), PREPARE.entry()) {
        STATE.installed.store(0, SeqCst);
        STATE.restored.store(1, SeqCst);
        forget();
        stage(c"restored");
    } else {
        stage(c"restore_foreign");
    }
}
