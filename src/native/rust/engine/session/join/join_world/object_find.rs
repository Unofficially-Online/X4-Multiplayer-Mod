//! The object lookup every join part and many neighbours use: an object by its runtime ID through X4's registry,
//! or through the stand-in registry a test installs.

use x4::Address;
use x4::data::{component, universe_id};
use x4::registry::{self, FIND_MODE_COMPONENT};

use super::c_api;

/// The registry's mode for an entry of any kind: a story script's cue bears no component's mark.
const FIND_ANY: u32 = 0;

/// The component holding runtime ID `runtime`: the registry finds it and its own ID still reads `runtime` (a freed
/// slot holds another); None when it is absent, unreadable or the slot was reused.
pub fn find(runtime: u64) -> Option<Address> {
    find_of(runtime, FIND_MODE_COMPONENT)
}

/// The object of any kind holding runtime ID `runtime`, as `find`.
pub fn find_any(runtime: u64) -> Option<Address> {
    find_of(runtime, FIND_ANY)
}

/// The object holding `runtime` whose registry entry bears the marks `mode` (C's join_object_of).
fn find_of(runtime: u64, mode: u32) -> Option<Address> {
    let reader = c_api::reader();
    let candidate = match c_api::stand_in_lookup(runtime, mode) {
        Some(found) => found?,
        None => {
            let map = reader.read::<Address>(x4::image::address(universe_id::global::MAP.rva))?;
            if map.is_null() || runtime == 0 {
                return None;
            }
            Address::of(registry::find_in(map, runtime, mode)?)
        }
    };
    let id = reader.read::<u64>(candidate.offset(component::RUNTIME_ID.offset))?;
    (id == runtime).then_some(candidate)
}
