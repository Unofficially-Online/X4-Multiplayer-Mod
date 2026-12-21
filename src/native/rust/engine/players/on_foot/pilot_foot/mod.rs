//! Foot: slot 1 gets up and walks with X4's own first-person path, the same on every PC. Its walking input,
//! context edge and Get Up are replayed inputs run through X4's own handlers on every PC; each client's input
//! contexts, key contexts and UI follow its own slot (K1); mouse look no longer depends on one PC's devices (K3).
//! Turn on: native_gate_pilot_foot (on by default; needs stock piloting and the UI guard). Stop reason 185.
//! Limits: K3's code patch (compare-and-swap of an X4 code word) stays C (c_kept.h) until the core has one.
//! History: docs/native/history/pilot_foot.md
pub(crate) mod bank_compute;
mod c_api;
mod check_resolve;
mod clock_apply;
mod context_apply;
mod entries_install;
mod foot_arm;
mod ids_resolve;
mod keys_apply;
mod look_resolve;
mod look_swap;
mod lua_export;
mod pass_apply;
mod pins_verify;
mod posts_resolve;
mod reconcile_apply;
mod requests_read;
mod rows_write;
mod sensitivities_read;
mod spaces_resolve;
mod starts_latch;
mod state;
mod status_write;
mod types;

use x4::data::{input, universe};
use x4::{Address, CText};

use state::STATE;

/// Stop reason 185 with this why: stage "failed"; always false (pfoot_fail).
fn fail(why: &'static core::ffi::CStr) -> bool {
    STATE.why.set(CText::of(why));
    STATE.stage.set(CText::of(c"failed"));
    STATE.failed.set(true);
    false
}

/// As `fail`, and the native pass told at once (pfoot_fail_async).
fn fail_async(why: &'static core::ffi::CStr) {
    fail(why);
    c_api::async_fail(CText::of(why));
}

/// pilot_native's image base (pnat_base: the image, or a test's stand-in region; null before arming).
fn base() -> Address {
    c_api::image_base()
}

/// The address of a 9.00 RVA at pilot_native's base (C's X4B(pnat_base, rva)).
fn at(rva: u32) -> Address {
    x4::image::address_in(base(), rva)
}

/// A pointer read where C reads 8 bytes with read_local; None when unreadable.
fn read_pointer(address: Address) -> Option<Address> {
    address.read::<usize>().map(Address::new)
}

/// A pointer read that must also be non-null (C's `read_local(p, &q, 8) && q`).
fn read_object(address: Address) -> Option<Address> {
    read_pointer(address).filter(|object| !object.is_null())
}

/// X4's input object, or None (pfoot_input).
fn input_object() -> Option<Address> {
    if base().is_null() {
        return None;
    }
    read_pointer(at(input::global::MANAGER.rva)).filter(|input| !input.is_null())
}

/// X4's own player: the universe's player as X4 holds it, both reads guarded and non-null.
fn canonical_player() -> Option<Address> {
    let universe = read_object(at(universe::global::INSTANCE.rva))?;
    read_object(universe.offset(universe::PLAYER.offset))
}
