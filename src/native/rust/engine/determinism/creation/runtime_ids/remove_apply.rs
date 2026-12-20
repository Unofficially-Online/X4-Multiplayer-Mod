//! Remove's entry (X4 jumps here through thunk slot 192 on every free): a local slot goes back on its list; a
//! freed shared slot comes off the tail again, so nothing recycles. X4's map lock is recursive.
use x4::c::Opaque;
use x4::data::id_registry;
use x4::{Address, Ordering};

use super::lists_apply::{self, fail, slot_of};
use super::map_read::{self, prev_of};
use super::state::STATE;
use super::types::RemoveFn;
use super::{c_api, removes_log, routes_resolve};

/// The link word's low half: the previous slot.
const PREV_MASK: u64 = 0xffff_ffff;

/// Whether X4's Remove removed (the low byte of its answer).
fn removed_any(removed: u64) -> bool {
    removed & u64::from(id_registry::proposed::REMOVE_RESULT) != 0
}

/// Whether `map` is X4's ID map.
fn is_ours(map: Opaque) -> bool {
    Address::new(map.value()) == map_read::map()
}

/// X4's Remove of `id` with the list corrected around it (C's rid_remove_call).
pub fn remove_call(original: RemoveFn, map: Opaque, id: u64) -> u64 {
    let slot = slot_of(id);
    if STATE.removes_on.load(Ordering::SeqCst) != 0 && STATE.sealed.get() != 0 && slot != 0 && is_ours(map) {
        // C passes its own return address; once sealed the note walks the whole stack instead.
        removes_log::note(id, Address::new(0));
    }
    if STATE.active.load(Ordering::SeqCst) == 0 || slot == 0 || !is_ours(map) {
        return original(map, id);
    }
    let at = Address::new(map.value());
    super::ui_locks::plain(map_read::lock(at), || match routes_resolve::local_of(slot) {
        Some(list) => {
            let shared = lists_apply::list_in(at, list);
            let removed = original(map, id);
            lists_apply::list_out(at, list, &shared);
            if removed_any(removed) {
                list.frees.set(list.frees.get().wrapping_add(1));
            }
            removed
        }
        None => {
            let removed = original(map, id);
            if removed_any(removed) && map_read::field(at, id_registry::proposed::TAIL) == slot {
                let prev = map_read::slot(at, slot).map_or(0, |p| prev_of(p.load_plain::<u64>()));
                let before = if prev != 0 { map_read::slot(at, prev) } else { None };
                if let Some(q) = before {
                    q.store_plain::<u64>(q.load_plain::<u64>() & PREV_MASK);
                    map_read::set_field(at, id_registry::proposed::TAIL, prev);
                    let free = map_read::field(at, id_registry::proposed::FREE);
                    map_read::set_field(at, id_registry::proposed::FREE, free.wrapping_sub(1));
                    STATE.dropped.fetch_add(1, Ordering::SeqCst);
                    super::usage::note(at, slot);
                    super::c_api::recycle_note(at, slot);
                } else {
                    fail(c"remove_tail");
                }
            } else if removed_any(removed) {
                fail(c"remove_not_tail");
            }
            removed
        }
    })
}

/// The hook at Remove's entry: X4's Remove through its thunk slot, or the tests' stand-in (C's rid_remove).
pub fn remove(map: Opaque, id: u64) -> u64 {
    let original = match STATE.remove_native.get() {
        Some(native) => native,
        None => c_api::REMOVE_SLOT.original::<RemoveFn>().expect("Remove's thunk slot"),
    };
    let result = remove_call(original, map, id);
    if removed_any(result) {
        crate::presentation::render::cache_prefetch::cache_verify::removed(id);
        if is_ours(map) {
            crate::determinism::creation::world_created::note_remove(id);
        }
    }
    result
}
