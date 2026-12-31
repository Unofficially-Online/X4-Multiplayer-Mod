//! Patch sites: the one way the gate's Rust writes X4's code (docs/NATIVE-SOURCE-LAYOUT.md 5b).
//!
//! A `Site` is one place we write: the C library's `x4_patch_site` (x4/patch.h), byte for byte. A module keeps its
//! sites in its state, aims each from its fact (`aim_load`, `aim_call`, `aim_call_through`, `aim_entry`) at our code or our
//! pointer slot, and then says `install()`, `state()`, `owned()`, `restore()`. Each of those IS the C library's
//! function, reached through the bridge below: the same checks, the same refusals, the same bytes written in the
//! same order, and one list of installed sites for C and Rust, so every fingerprint still reads X4's bytes.
//! `Set` installs, checks and restores a run of sites by a policy. `OwnPage` (with its `Word`s, the pointer slots
//! rewritten loads and calls read) and `Stub` (a jump to our code) are our pages within rel32 reach of X4's code;
//! `CodeRegion` is a region of our code whose size is known only at run time (near the image, or above it).
//! Not offered until a module needs one, so refused by the compiler: the kinds jump, slot and bytes, the
//! write ways other than the block compare-and-swap, and a site written into a test's own image.
use core::ffi::{c_char, c_int};

use crate::facts;

mod block;
mod code;
mod doors;
mod freeze;
mod near_selftest;
mod page;
mod protection;
mod region;
mod saving;
mod selftest;
mod set;
mod site;
mod unwind;

pub use block::{
    CodeWord, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, call_bytes, cas_block, cas_bytes,
    flush_code, jump_bytes, protect_code, rel32, swap_block, swap_code, swap_code_flushing, swap_entry,
    swap_entry_unprotected, write_code, write_code_checked, write_jump,
};
pub(crate) use code::absolute_jump;
pub use code::{CodePage, CodeWriter};
pub use doors::{Door, Doors};
pub use freeze::{Frozen, MAX_THREADS, freeze, stops};
pub use page::{Anchor, OwnPage, Reach, Stub, Word, alloc_near, disp_fits, disp_to, make_jump_stub};
pub use region::{CodeRegion, RegionWriter};
pub use saving::{Answer, Entry, StubBytes, saving_stub_into};
pub use set::{Policy, Set};
pub use site::{Site, SiteState};
pub use unwind::{UnwindOp, add_unwind};

// The C library itself (src/native/engine/x4/rust_bridge.h, "Patch sites (B4)"): x4/patch.h's functions on a
// `Site`'s record, and the gate's code_protect.
unsafe extern "C" {
    fn x4c_patch_aim_load(
        site: *mut site::Record,
        fact: *const facts::Site,
        owner: *const c_char,
        slot: *const u8,
    );
    fn x4c_patch_aim_call(
        site: *mut site::Record,
        fact: *const facts::Site,
        owner: *const c_char,
        code: *const u8,
    );
    fn x4c_patch_aim_call_through(
        site: *mut site::Record,
        fact: *const facts::Site,
        owner: *const c_char,
        slot: *const u8,
    );
    fn x4c_patch_aim_jump_over(
        site: *mut site::Record,
        fact: *const facts::Site,
        owner: *const c_char,
        stub: *const u8,
    );
    fn x4c_patch_running_disp(fact: *const facts::Site, disp: *mut i32) -> c_int;
    fn x4c_patch_reaches(site: *const site::Record, target: *const u8) -> c_int;
    fn x4c_patch_install(site: *mut site::Record) -> c_int;
    fn x4c_patch_state(site: *const site::Record) -> c_int;
    fn x4c_patch_owned(site: *const site::Record) -> c_int;
    fn x4c_patch_restore(site: *mut site::Record) -> c_int;
    fn x4c_patch_swap(site: *const site::Record, expected: *const u8, value: *const u8) -> c_int;
    fn x4c_code_protect(address: *mut u8, size: usize, protect: u32, old: *mut u32) -> c_int;
    fn x4c_code_cas(rva: u32, expected: *const u8, value: *const u8, n: u32) -> c_int;
}
