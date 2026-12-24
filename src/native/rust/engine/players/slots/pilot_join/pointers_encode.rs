//! A seat's store holds X4's control banks (pslot_store_init: the image-base regions of PSLOT_CLASSES, in table
//! order); a region marked pointer (environment_zone) is a process address, which travels as the zone's portable ID.
use x4::Address;
use x4::data;

use super::c_api;
use super::types::CREATED_MARK;

/// The pointer regions of `store`'s first `length` bytes made portable (the saver) or back to the joiner's objects;
/// false on a pointer that cannot travel or come back, or a length not the regions' (pjoin_store_pointers).
pub fn store_pointers(store: &mut [u8], length: u32, to_portable: bool) -> bool {
    let mut n: u32 = 0;
    for i in 0..c_api::region_count() {
        if c_api::region_in_store(i) == 0 {
            continue;
        }
        if n.wrapping_add(c_api::region_size(i)) > length {
            return false;
        }
        if c_api::region_pointer(i) != 0 && c_api::region_size(i) == 8 {
            let at = n as usize;
            let mut v = u64::from_le_bytes(store[at..at + 8].try_into().expect("8 bytes"));
            if v != 0 {
                if to_portable {
                    let Some(runtime) =
                        Address::new(v as usize).offset(data::component::RUNTIME_ID.offset).read::<u64>()
                    else {
                        return false;
                    };
                    v = c_api::world_identity_portable(runtime);
                    if v == 0 {
                        return false;
                    }
                } else {
                    let runtime = if v & CREATED_MARK != 0 {
                        c_api::created_runtime_of(v)
                    } else {
                        c_api::pilot_reverse(v)
                    };
                    let object = if runtime != 0 && c_api::death_find_set() != 0 {
                        c_api::death_find(runtime)
                    } else {
                        Address::NULL
                    };
                    if object.is_null() {
                        return false;
                    }
                    // environment_zone is an XLib::SharedPtr<U::Zone>; acquire an owned reference for the
                    // joiner's store and refuse to resurrect a component already queued on ReleaseList (state 3).
                    if let Some(state) = object.offset(data::component::REFERENCE_STATE).read::<i32>() {
                        if state == 3 {
                            return false;
                        }
                        if state == 1 || state == 2 {
                            object.offset(data::component::REFERENCE_STATE).compare_exchange_i32(1, 2);
                            object.offset(data::component::REFERENCE_COUNT).increment_i32();
                        }
                    }
                    v = object.value() as u64;
                }
            }
            store[at..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        n = n.wrapping_add(c_api::region_size(i));
    }
    n == length
}
