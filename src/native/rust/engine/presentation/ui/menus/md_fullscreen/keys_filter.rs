//! The scene's keys on this client (pilot_stock asks): which ids are the record's, this client's dispatch of one
//! (the other handlers run here, X4's cutscene handler goes into the stock record), and the UI event of another
//! slot's key, not raised here.
use core::sync::atomic::Ordering::SeqCst;

use x4::data::input_action;
use x4::{Address, gate};

use super::c_api;
use super::state::STATE;
use super::types::{KEY_IDS, is_client_key};

/// One of the cutscene handler's ids while the module runs: the same answer on every client, the record's verdict
/// (C: mfs_key_replayed).
pub fn replayed(kind: u32, id: i32) -> bool {
    if STATE.armed.get() == 0 || kind != c_api::STOCK_ACTION {
        return false;
    }
    KEY_IDS.iter().any(|&key| i64::from(key) == i64::from(id))
}

/// True when this client presents a full-screen cutscene: MFS_ENTER unconditionally registers MFS_KEY under
/// LETTERBOX (0x164) and MFS_LEAVE removes it (C: mfs_key_presented).
fn presented(map: Address) -> bool {
    let key = c_api::key_entry();
    if map.is_null() || key.is_null() {
        return false;
    }
    let mut upper = Address::NULL;
    let mut node = c_api::map_first(map, input_action::proposed::LETTERBOX as i32, &mut upper);
    while !node.is_null() && node != upper {
        if c_api::node_handler(node) == key {
            return true;
        }
        node = c_api::map_next(node);
    }
    false
}

/// This client's dispatch of `id` in the actions' multimap `map`: the other handlers run here; X4's handler
/// goes into the record when this client presents the scene (C: mfs_key_local, always 1).
pub fn local(map: Address, id: i32, scripted: bool) {
    let mut upper = Address::NULL;
    let mut node = if map.is_null() { Address::NULL } else { c_api::map_first(map, id, &mut upper) };
    let is_client = is_client_key(id);
    let mut ours = false;
    let mut client_seen = false;
    if !scripted && !c_api::focused() {
        STATE.key_unfocused.fetch_add(1, SeqCst);
        return; // the focus rule: an action engages
    }
    c_api::local_note(c_api::STOCK_ACTION, id, i32::from(scripted));
    if c_api::present_slot() != 0 && c_api::present_slot_dead() && !c_api::has_seat() {
        STATE.key_dropped.fetch_add(1, SeqCst);
        return;
    }
    let target = if is_client { c_api::client_key_entry() } else { c_api::key_entry() };
    let is_presented = c_api::local_enter();
    c_api::dispatch_depth_up();
    while !node.is_null() && node != upper {
        let next = c_api::map_next(node);
        let handler = c_api::node_handler(node);
        if !target.is_null() && handler == target {
            if is_client {
                client_seen = true;
            } else {
                ours = true;
            }
        } else {
            c_api::stock_call(handler, c_api::STOCK_ACTION, id);
        }
        node = next;
    }
    c_api::dispatch_depth_down();
    c_api::local_leave(is_presented);
    if is_client && client_seen {
        ours = presented(map);
    }
    if !ours {
        STATE.key_unpresented.fetch_add(1, SeqCst);
        return; // no scene of this client's takes it
    }
    if !c_api::capturing() {
        STATE.key_dropped.fetch_add(1, SeqCst);
        return;
    }
    // C's (unsigned)id.
    if c_api::record_event(c_api::STOCK_ACTION, id as u32) {
        STATE.key_recorded.fetch_add(1, SeqCst);
    }
}

/// deactivate_cinematic_camera's call of the UI's event, through its stub: not raised here for another slot's key
/// (C: mfs_raise).
pub fn raise(sink: Address, name: Address) {
    if STATE.key_foreign_now.get() != 0 && gate::on_frame_thread() {
        STATE.key_raises.fetch_add(1, SeqCst);
        return;
    }
    c_api::raise(sink, name);
}
