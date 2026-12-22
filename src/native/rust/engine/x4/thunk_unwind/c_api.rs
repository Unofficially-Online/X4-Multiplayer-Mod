//! The C-owned recipes, runtime function pointers, lock and registration callback.
use core::ffi::{c_int, c_uint};
use core::ptr;

use ::x4::c::{flag, refer};
use crate::win_ffi::c_ulong;

use super::UnwindRecipe;
use super::recipe_check::{RECIPE_COUNT, find, valid};

/// The real or substituted registration routine used while holding the page lock.
type Add = extern "C" fn(*mut RuntimeFunction, c_ulong, u64) -> u8;

/// The immutable row at a checked index, preserving C pointer identity.
pub fn recipe(i: u32) -> &'static UnwindRecipe {
    refer(recipe_c(i)).expect("thunk_unwind_recipes")
}

/// Look up the slot before checking the supplied callback. Every acquired lock reaches finish.
fn prepare(offset: u32, add: Option<Add>) -> c_int {
    let Some(i) = find(offset) else {
        return 0;
    };
    if add.is_none() {
        return 0;
    }
    let base = begin_registration();
    finish(i, base, add, flag(valid(i, offset, base)))
}

::x4::c_api! {
    module "x4/thunk_unwind" prefix x4thuw;
    functions {
        fn thunk_unwind_at(offset: c_uint) -> *const UnwindRecipe =
            find(offset).map_or(ptr::null(), |i| recipe_c(i));
        fn thunk_unwind_prepare_using(offset: c_uint,
            add: Option<extern "C" fn(*mut RuntimeFunction, c_ulong, u64) -> u8>) -> c_int =
            prepare(offset, add);
    }
    imports {
        fn recipe_c(i: c_uint) -> *const UnwindRecipe = "&thunk_unwind_recipes[i]";
        fn begin(i: c_uint) -> c_uint = "thunk_unwind_functions[i].BeginAddress";
        fn end(i: c_uint) -> c_uint = "thunk_unwind_functions[i].EndAddress";
        fn info(i: c_uint) -> c_uint = "thunk_unwind_functions[i].UnwindData";
        fn registered(i: c_uint) -> u64 = "thunk_unwind_bases[i]";
        fn begin_registration() -> u64 = "thunk_begin_registration()";
        fn finish(i: c_uint, base: u64,
            add: Option<extern "C" fn(*mut RuntimeFunction, c_ulong, u64) -> u8>, valid: c_int) -> c_int =
            "thunk_finish_registration(i, base, add, valid)";
    }
    constants {
        THUNK_UNWIND_COUNT = RECIPE_COUNT;
    }
    layouts {
        type thunk_unwind_recipe = UnwindRecipe {
            offset: offset, prefix_size: prefix_size, info_offset: info_offset,
            info_size: info_size, info: info,
        };
    }
    c_includes {
        "x4/thunk_unwind/b5.h";
    }
    opaque {
        type RUNTIME_FUNCTION = RuntimeFunction;
    }
}
