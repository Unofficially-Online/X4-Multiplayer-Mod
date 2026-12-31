//! X4's own refresh of a place (a sector or highway), as its map asks for it, run at the apply tick on every client.
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;
use x4::guard::{self, Filter};

use super::c_api;
use super::state::STATE;

/// X4's class that ends no request: all below what it is made for is written anew.
const ALL_BELOW: u32 = 0x79;
/// X4's flag for the list of what hangs on a thing.
const CHILDREN: u32 = 2;

/// The object with the runtime ID `runtime`; NULL when it is not here.
fn find(runtime: u64) -> Address {
    if runtime == 0 {
        return Address::NULL;
    }
    c_api::object_test(runtime).unwrap_or_else(|| c_api::join_object(runtime))
}

/// The place's object when it is here and is a sector or a highway; NULL otherwise (mfresh_resolve).
pub fn resolve(runtime: u64) -> Address {
    let object = find(runtime);
    if !object.is_null() && c_api::map_class(object) != 0 { object } else { Address::NULL }
}

/// X4's refresh of place `id`, as its map asks for it: true added, false no such place here (both counted) (mfresh_add).
pub fn add(id: u64) -> bool {
    publish(id, c_api::MAP_FLAGS)
}

/// The same with X4's flags for what is to be written anew. Every client in the same step, between two steps.
pub fn publish(id: u64, flags: u32) -> bool {
    ask(|| resolve(id), c_api::KIND_VIEW, flags, c_api::MAP_TRUNCATION)
}

/// The same for all that hangs on the object `id`, a dock: so X4's map asks for a ship that lies in it.
pub fn publish_below(id: u64, flags: u32) -> bool {
    ask(|| find(id), c_api::KIND_VIEW, flags, ALL_BELOW)
}

/// X4 lists anew what hangs on the object `id`, as it does where something came to it or left it. It goes by the lists it wrote
/// last: what is not in them yet is not reached by `publish_below`.
pub fn list_anew(id: u64) -> bool {
    ask(|| find(id), c_api::KIND_CHANGED, CHILDREN, ALL_BELOW)
}

/// X4 writes anew what `flags` say of the object `id` itself, as it does of one that came to another place. What it hangs on must
/// list it (`list_anew`).
pub fn write_anew(id: u64, flags: u32) -> bool {
    ask(|| find(id), c_api::KIND_CHANGED, flags, ALL_BELOW)
}

/// X4's refresh of the object `find` gives, down to what is of the class `truncation`; NULL: it is not here.
fn ask(find: impl FnOnce() -> Address, kind: u32, flags: u32, truncation: u32) -> bool {
    if c_api::original_test() == 0 && (c_api::installed() == 0 || c_api::page_set() == 0) {
        return false;
    }
    let refreshed = guard::catch(Filter::Any, || {
        let object = find();
        if object.is_null() {
            return false;
        }
        c_api::map_refresh(object, kind, &flags, truncation, -1.0);
        true
    });
    let ok = refreshed.unwrap_or_else(|_| {
        STATE.faults.fetch_add(1, SeqCst);
        false
    });
    if ok {
        STATE.added.fetch_add(1, SeqCst);
    } else {
        STATE.missing.fetch_add(1, SeqCst);
    }
    ok
}
