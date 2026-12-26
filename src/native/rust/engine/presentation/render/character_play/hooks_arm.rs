//! Install the manager play hook and its optional lookup and activation companions before the first frame.
use x4::Address;
use x4::c::CVar;
use x4::image::address;
use x4::patch;

use super::c_api as c;
use super::state::{fail, on_worker, stage};
use super::types::{OBSERVE, OFF, SYNC};
use super::{idle_install as looks, x4_needs as facts};

/// Check all eight image regions in the order of the shared C table.
pub fn pins() -> bool {
    facts::pins().into_iter().enumerate().all(|(i, rva)| c::pin_matches(i as u32, address(rva)) != 0)
}

/// The manager object itself holds the expected vtable.
pub fn object() -> bool {
    address(facts::MANAGER).read::<Address>() == Some(address(facts::TABLE))
}

/// Exchange the play entry only if it still holds the expected pointer.
pub fn swap(expected: Address, value: Address) -> bool {
    patch::swap_entry(address(facts::PLAY_SLOT), expected, value)
}

/// Publish the install flag after a successful exchange and before restoring the old protection.
fn toggle(entry: Address, native: Address, hook: Address, installed: &CVar<i32>, on: bool) {
    let (from, to) = if on { (native, hook) } else { (hook, native) };
    if i32::from(on) == installed.get() {
        return;
    }
    let Some(old) = patch::protect_code(entry, size_of::<Address>(), patch::PAGE_READWRITE) else {
        return;
    };
    if patch::swap_entry_unprotected(entry, from, to) {
        installed.set(i32::from(on));
    }
    let _ = patch::protect_code(entry, size_of::<Address>(), old);
}

/// Watch the NPC activation that supplies the near rule's asking body.
pub fn activation(on: bool) {
    toggle(
        facts::activation_entry(),
        address(facts::ACTIVATE),
        c::activation_hook(),
        &c::activate_installed,
        on,
    );
}

/// A busy lookup slot leaves the play hook usable.
fn lookup(on: bool) {
    toggle(address(facts::LOOKUP_SLOT), address(facts::LOOKUP), c::lookup_hook(), &c::lookup_installed, on);
}

/// The lookup's entry is ours.
pub fn lookup_ours() -> bool {
    c::lookup_installed.get() != 0
}

/// Reset exactly the play counters cleared on a fresh arm. Keep lists and near statistics survive.
fn reset(mode: i32) {
    c::foreign.set(0);
    c::rows.set(0);
    c::failures.set(0);
    c::unloaded.set(0);
    c::loads.set(0);
    c::invalid.set(0);
    c::absent.set(0);
    c::resident.set(0);
    c::native.set(0);
    c::frame_calls.set(0);
    c::calls.set(0);
    c::overflow.set(0);
    c::uncounted.set(0);
    c::draws.set(0);
    c::declined.set(0);
    c::keyed.set(0);
    c::load_max_us.set(0);
    c::load_us.set(0);
    c::tick.set(u64::MAX);
    c::pair_count.set(0);
    c::caller_count.set(0);
    c::mode.set(mode);
    c::restored.set(0);
}

/// Preserve the first refusal stage. The looks patches are installed before resetting any counters.
fn preflight(mode: i32) -> Result<(), &'static core::ffi::CStr> {
    if !matches!(mode, OBSERVE | SYNC)
        || c::session_active() == 0
        || c::boot_mode() == 0
        || c::phase() != 0
        || c::issued() != 0
        || !on_worker()
    {
        return Err(c"guard");
    }
    if !pins() {
        return Err(c"pins");
    }
    if !object() {
        return Err(c"object");
    }
    if address(facts::PLAY_SLOT).load_plain::<Address>() != address(facts::PLAY) {
        return Err(c"slot");
    }
    if mode == SYNC && !looks::install() {
        return Err(c"apart");
    }
    Ok(())
}

/// A failed activation hook disables the near rule but leaves the session armed.
pub fn arm(mode: i32) -> bool {
    if c::installed.get() != 0 {
        return c::session_active() != 0 && c::mode.get() == mode;
    }
    if let Err(why) = preflight(mode) {
        stage(why);
        return false;
    }
    reset(mode);
    if !swap(address(facts::PLAY), c::play_hook()) {
        looks::restore();
        stage(c"swap");
        c::mode.set(OFF);
        return false;
    }
    c::installed.set(1);
    stage(c"armed");
    c::lookup_loaded.set(0);
    c::lookup_absent.set(0);
    c::lookup_late.set(0);
    c::lookup_missed_tick.set(u64::MAX);
    if mode == SYNC {
        lookup(true);
        if c::near.get() > 0 {
            activation(true);
            if c::activate_installed.get() == 0 {
                c::near.set(0);
            }
        }
    }
    true
}

/// The original ownership check omits the optional instance lookup entry.
pub fn owned() -> bool {
    if c::activate_installed.get() != 0
        && facts::activation_entry().load_plain::<Address>() != c::activation_hook()
    {
        return false;
    }
    looks::owned()
        && (c::installed.get() == 0 || address(facts::PLAY_SLOT).load_plain::<Address>() == c::play_hook())
}

/// Stop at the first changed site, object or code block.
pub fn check() -> bool {
    if c::failure_count() != 0 {
        return false;
    }
    if !owned() {
        fail(c"slot_changed");
    } else if !object() {
        fail(c"object_changed");
    } else if !pins() || (c::apart.get() != 0 && !looks::pins()) {
        fail(c"block_changed");
    } else {
        return true;
    }
    false
}

/// Always attempt the play exchange after restoring the companions, even if a looks patch failed.
pub fn restore() {
    activation(false);
    lookup(false);
    let apart = looks::restore();
    if c::installed.get() != 0 && swap(c::play_hook(), address(facts::PLAY)) && apart {
        c::installed.set(0);
        c::restored.set(1);
    }
}
