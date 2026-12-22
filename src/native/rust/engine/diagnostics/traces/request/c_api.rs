//! What the C unit sees of the request entry (the pilot inputs' pass and install, the thunk page's test), and
//! what it asks of C: the travel snapshot's hash of the agent update as before its one-byte patch.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::CText;
use x4::c::*;
use crate::win_ffi::c_ulong;
use x4::facts::Function;

use super::thunks_emit::{DISPATCH_BYTES, TRAMPOLINE_BYTES};
use super::{pins_verify, sites_find, thunks_emit};

/// Bytes of the entry the emitter compares and copies.
const ENTRY_BYTES: usize = 5;

x4::c_api! {
    module "diagnostics/traces/request" prefix x4req;
    functions {
        fn request_site(caller: usize, group: *mut c_uint, axis: *mut c_uint) -> c_int =
            match sites_find::site(caller) {
                Some((g, a)) => {
                    assert!(!group.is_null() && !axis.is_null(), "request_site: group, axis");
                    put(group, g);
                    put(axis, a);
                    1
                }
                None => 0,
            };
        fn request_pins() -> c_int = flag(pins_verify::pins());
        fn request_emit_thunks(trampoline: *mut u8, dispatch: *mut u8, entry: *const u8, target: Opaque) -> c_int =
            flag(thunks_emit::emit(
                slice_mut(trampoline, TRAMPOLINE_BYTES),
                slice_mut(dispatch, DISPATCH_BYTES),
                refer_slice(entry, ENTRY_BYTES),
                entry as usize,
                target.value(),
            ));
    }
    imports {
        fn unpatched_hash_c(rva: c_uint, length: c_ulong, expected: CText) -> c_int =
            "tsnap_unpatched_hash(rva, length, expected)";
    }
}

/// The travel snapshot's hash of `fact` as X4 has it before the snapshot's one-byte patch (tsnap_unpatched_hash).
pub fn update_unpatched(fact: &'static Function) -> bool {
    unpatched_hash_c(fact.rva, fact.size as c_ulong, CText::of(fact.sha())) != 0
}
