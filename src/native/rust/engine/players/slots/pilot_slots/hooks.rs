//! The near page, X4's call sites in and out (the slots' update call, the lookup before it, the bank reset's
//! read of this client's input object, the HUD's events, a slot's controller end at a docking, room
//! attention's hooks) and the take-1 seat pass that installs them. The page, the sites' bytes and the install
//! flags stay C (c_shared.h and the *_state.h parts: the tests read and set them by name).
use x4::data::{player_controller, universe};
use x4::patch::{self, PAGE_EXECUTE_READ, PAGE_READWRITE};
use x4::{Address, CText, image};

use super::c_api;
use super::types::PLAYER_SLOTS;
use super::{hud_events, scope, scope_store};

/// The near page's size (C's PVIEW_PAGE).
const PAGE: usize = 0x1000;
/// The page's distance from the call site stays this far inside rel32's reach (C's 0x10000).
const REACH_MARGIN: i64 = 0x1_0000;
/// The page's first bytes set to int3 before its jump is written (C's memset(page, 0xcc, 64)).
const PAGE_HEAD: usize = 64;
/// int3.
const INT3: u8 = 0xcc;
/// A call's or a jump's rel32 instruction length.
const REL32: usize = 5;
/// The bytes of the page's absolute jump (`jmp [rip+0]; dq target`, C's pview_abs_jump).
const ABS_JUMP: usize = 14;
/// The slots' call site: X4's call of its own player's update in the universe's frame (C's PSLOT_CALL_SITE).
const CALL_SITE: u32 = universe::proposed::site::FRAME_UPDATE_PLAYER_CONTROLLER_UPDATE_CALL.rva;
/// X4's PlayerController update that site calls (C's PSLOT_UPDATE_RVA).
const UPDATE: u32 = player_controller::proposed::function::UPDATE.rva;

/// X4's code at `rva` of pilot native's base (C's X4B(pnat_base, rva)).
fn native_at(rva: u32) -> Address {
    Address::new(image::b(c_api::native_base().as_c(), rva).addr())
}

/// The five bytes of a site kept in a C array (the original or our patch).
fn kept(at: Address) -> [u8; REL32] {
    at.read().unwrap_or([0; REL32])
}

/// One site's bytes `expected` swapped for `value` in one compare-and-swap (C's pview_cas).
fn swap(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    debug_assert_eq!(expected.len(), value.len());
    c_api::site_cas(rva, expected.as_ptr(), value.as_ptr(), expected.len() as u32) != 0
}

/// The page's absolute jump to `target` written at `at` (C's pview_abs_jump).
fn abs_jump(at: Address, target: Address) {
    c_api::abs_jump(at, target);
}

/// The near page made `protect` (PAGE_READWRITE to write it, PAGE_EXECUTE_READ after); false when refused
/// (C's VirtualProtect of pslot_page).
fn page_protect(protect: u32) -> bool {
    c_api::page_protect(protect) != 0
}

/// The page's code written: made writable, `write(page)`, made executable and flushed; false when a
/// protection change is refused (the page then stays as it is, as C).
fn page_write(page: Address, write: impl FnOnce(Address)) -> bool {
    if !page_protect(PAGE_READWRITE) {
        return false;
    }
    write(page);
    if !page_protect(PAGE_EXECUTE_READ) {
        return false;
    }
    patch::flush_code(page, PAGE);
    true
}

/// X4's bytes at `rva` of pilot native's base are `bytes` (C's memcmp; unreadable bytes differ).
fn holds(rva: u32, bytes: &[u8]) -> bool {
    let mut now = [0u8; REL32];
    let now = &mut now[..bytes.len()];
    native_at(rva).read_into(now) && now == bytes
}

// ---- A slot's controller end: its site (the hook: controller_end.rs) ----

/// X4's controller end re-pointed through the near page: a stub to our hook, a trampoline of X4's first
/// instruction and a jump back; only on this image (pinned, its head as expected) and once.
pub fn ctl_end_install() {
    let rva = c_api::ctl_end_rva();
    let head = kept(c_api::ctl_end_head());
    if c_api::ctl_end_installed() != 0
        || c_api::slot_page().is_null()
        || c_api::ctl_end_pinned() == 0
        || !holds(rva, &head)
    {
        return;
    }
    let (page, site) = (c_api::slot_page(), native_at(rva));
    let stub = page.offset(c_api::ctl_end_stub() as usize);
    let written = page_write(page, |page| {
        abs_jump(stub, c_api::ctl_end_entry());
        let trampoline = page.offset(c_api::ctl_end_trampoline() as usize);
        trampoline.store_plain(head);
        abs_jump(trampoline.offset(REL32), site.offset(REL32));
    });
    if !written {
        return;
    }
    let patched = patch::jump_bytes(patch::rel32(site, stub));
    c_api::ctl_end_patched().store_plain(patched);
    if swap(rva, &head, &patched) {
        c_api::ctl_end_installed_set(1);
    }
}

/// X4's controller end back; true when it is not installed (any more).
pub fn ctl_end_restore() -> bool {
    if c_api::ctl_end_installed() != 0
        && swap(c_api::ctl_end_rva(), &kept(c_api::ctl_end_patched()), &kept(c_api::ctl_end_head()))
    {
        c_api::ctl_end_installed_set(0);
    }
    c_api::ctl_end_installed() == 0
}

// ---- Xenon / holographic cockpit activation: its site (the hook: cockpit_active.rs) ----

/// `U::Ship::ShouldCockpitBeActive` re-pointed through its dedicated near page: stub to our hook,
/// trampoline of X4's 5-byte prologue and jump back; deterministic on every client alike.
pub fn cockpit_install() {
    let rva = c_api::cockpit_rva();
    let head = kept(c_api::cockpit_head());
    if c_api::cockpit_installed() != 0
        || c_api::native_base().is_null()
        || c_api::cockpit_pinned() == 0
        || !holds(rva, &head)
    {
        return;
    }
    if c_api::cockpit_page().is_null() {
        let page = alloc_page();
        if page.is_null() {
            return;
        }
        c_api::cockpit_page_set(page);
    }
    let (page, site) = (c_api::cockpit_page(), native_at(rva));
    let stub = page.offset(c_api::cockpit_stub() as usize);
    let dist = (stub.value() as i64).wrapping_sub(site.offset(REL32).value() as i64);
    if dist < i64::from(i32::MIN) || dist > i64::from(i32::MAX) {
        return;
    }
    if c_api::cockpit_page_protect(PAGE_READWRITE) == 0 {
        return;
    }
    page.store_plain([INT3; PAGE_HEAD]);
    abs_jump(stub, c_api::cockpit_entry());
    let trampoline = page.offset(c_api::cockpit_trampoline() as usize);
    trampoline.store_plain(head);
    abs_jump(trampoline.offset(REL32), site.offset(REL32));
    if c_api::cockpit_page_protect(PAGE_EXECUTE_READ) == 0 {
        return;
    }
    patch::flush_code(page, PAGE);
    let patched = patch::jump_bytes(dist);
    c_api::cockpit_patched().store_plain(patched);
    if swap(rva, &head, &patched) {
        c_api::cockpit_installed_set(1);
    }
}

/// `U::Ship::ShouldCockpitBeActive` back; true when it is not installed (any more).
pub fn cockpit_restore() -> bool {
    if c_api::cockpit_installed() != 0
        && swap(c_api::cockpit_rva(), &kept(c_api::cockpit_patched()), &kept(c_api::cockpit_head()))
    {
        c_api::cockpit_installed_set(0);
    }
    c_api::cockpit_installed() == 0
}

// ---- The near page ----

/// A fresh page within rel32 reach of the slots' call site (searched outward in 64 KB steps); NULL none.
pub fn alloc_page() -> Address {
    let site = native_at(CALL_SITE);
    let after_call = site.offset(REL32);
    let page = patch::alloc_near(site.as_c(), PAGE, |page| {
        let distance = (page.addr() as i64).wrapping_sub(after_call.value() as i64);
        distance > i64::from(i32::MIN) + REACH_MARGIN && distance < i64::from(i32::MAX) - REACH_MARGIN
    });
    Address::new(page.addr())
}

// ---- Call sites ----

/// The lookup before the update re-pointed to the slots' lookup through a stub (C's pres_site_install).
fn lookup_install() -> bool {
    c_api::lookup_site_install(c_api::lookup_site(), c_api::lookup_rva(), c_api::lookup_stub()) != 0
}

/// The lookup's site back (C's pres_site_uninstall).
fn lookup_uninstall() -> bool {
    c_api::lookup_site_uninstall(c_api::lookup_site(), c_api::lookup_rva()) != 0
}

/// The slots' call site re-pointed to the near page's jump to the slots' update, then the lookup before it
/// and the bank reset's flag read (this image only), the HUD's events, the controller end, room attention.
pub fn hook_install() -> bool {
    if c_api::hook_installed() != 0 {
        return true;
    }
    let site = native_at(CALL_SITE);
    let original = patch::call_bytes(patch::rel32(site, native_at(UPDATE)));
    c_api::site_original().store_plain(original);
    if !holds(CALL_SITE, &original) {
        return false;
    }
    if c_api::slot_page().is_null() {
        let page = alloc_page();
        if page.is_null() {
            return false;
        }
        c_api::page_set(page);
    }
    let page = c_api::slot_page();
    let written = page_write(page, |page| {
        page.store_plain([INT3; PAGE_HEAD]);
        abs_jump(page, c_api::update_entry());
    });
    if !written {
        return false;
    }
    let patched = patch::call_bytes(patch::rel32(site, page));
    c_api::site_patched().store_plain(patched);
    if !swap(CALL_SITE, &original, &patched) {
        return false;
    }
    c_api::hook_installed_set(1);
    // The lookup before it (update.rs): where its site is this image's; else the pass's fallback as before.
    let lookup = c_api::lookup_is_this_image() != 0 && lookup_install();
    c_api::lookup_installed_set(i32::from(lookup));
    // The bank reset's read of this client's input object: this image only (the lookup tells).
    let flag = lookup && c_api::flag_site_patch() != 0;
    c_api::flag_installed_set(i32::from(flag));
    if lookup {
        let _ = hud_events::install(); // the HUD's flight control events: this image only, pinned
        ctl_end_install(); // a slot's docking ship: this image only, pinned
        cockpit_install(); // holographic cockpit activation for seated/walking slots 2..N: deterministic, pinned
    }
    c_api::room_attention_install(); // a slot's player's room at inroom: with its option, pinned
    c_api::mine_pilot_install(); // a mine's pilot test sees a slot at its ship's controls
    true
}

/// Every site back in the reverse order; false (the rest left installed) when one cannot go back.
pub fn hook_uninstall() -> bool {
    if c_api::hook_installed() == 0 {
        return true;
    }
    if !cockpit_restore()
        || c_api::room_attention_restore() == 0
        || c_api::mine_pilot_restore() == 0
        || !ctl_end_restore()
        || !hud_events::uninstall()
    {
        return false;
    }
    if c_api::flag_installed() != 0 {
        if c_api::flag_site_unpatch() == 0 {
            return false;
        }
        c_api::flag_installed_set(0);
    }
    if c_api::lookup_installed() != 0 {
        if !lookup_uninstall() {
            return false;
        }
        c_api::lookup_installed_set(0);
    }
    if !swap(CALL_SITE, &kept(c_api::site_patched()), &kept(c_api::site_original())) {
        return false;
    }
    c_api::hook_installed_set(0);
    true
}

/// Every installed site still holds our bytes, the HUD's dispatch slots our handlers and the page its jump to
/// the slots' update.
pub fn hook_intact() -> bool {
    let page = c_api::slot_page();
    if c_api::hook_installed() == 0 || page.is_null() || !holds(CALL_SITE, &kept(c_api::site_patched())) {
        return false;
    }
    if c_api::lookup_installed() != 0 && !holds(c_api::lookup_site(), &kept(c_api::lookup_patched())) {
        return false;
    }
    if c_api::flag_installed() != 0 && c_api::flag_site_holds_patch() == 0 {
        return false;
    }
    if c_api::ctl_end_installed() != 0 && !holds(c_api::ctl_end_rva(), &kept(c_api::ctl_end_patched())) {
        return false;
    }
    if c_api::cockpit_installed() != 0 && !holds(c_api::cockpit_rva(), &kept(c_api::cockpit_patched())) {
        return false;
    }
    if c_api::room_attention_intact() == 0 {
        return false;
    }
    if c_api::hud_installed() != 0 && !hud_events::ours() {
        return false;
    }
    let mut jump = [0u8; ABS_JUMP];
    abs_jump(Address::new(jump.as_mut_ptr().addr()), c_api::update_entry());
    page.read::<[u8; ABS_JUMP]>() == Some(jump)
}

// ---- The take-1 seat pass ----

/// Slot k is in the session's mask.
fn in_mask(k: u32) -> bool {
    (c_api::mask() >> (k - 1)) & 1 != 0
}

/// The throttles of the save, to the slots whose player is here: nobody is at the controls of a parked slot, and no
/// ship goes into travel mode without its player (pilot_start) (C's pslot_throttles).
fn throttles(take: u64) {
    for k in 2..=PLAYER_SLOTS {
        if c_api::start_throttled(k) != 0
            && c_api::slot_enrolled(k, take) != 0
            && c_api::slot_dropped(k, take) == 0
            && scope_store::throttle_open(k, c_api::start_throttle(k))
        {
            c_api::start_throttles_add();
        } else if c_api::start_throttled(k) != 0 && c_api::start_travels(k) != 0 {
            c_api::start_travel_clear(k);
        }
        c_api::start_throttle_clear(k);
    }
}

/// The take's seats: every present slot of the mask seated, an absent slot's first store made now as the
/// present ones', then the hooks installed (stage "seated"); false (the slots failed) on any failure.
pub fn seat_all(take: u64) -> bool {
    for k in 2..=PLAYER_SLOTS {
        if in_mask(k) && c_api::slot_enrolled(k, take) != 0 && !super::seat_settle::start(k) {
            return false;
        }
    }
    throttles(take);
    for k in 2..=PLAYER_SLOTS {
        if c_api::first_stores() == 0 {
            break;
        }
        let s = c_api::slot_record(k).cast_const();
        if !in_mask(k) || c_api::slot_enrolled(k, take) != 0 || c_api::record_first_length(s) != 0 {
            continue;
        }
        let length = scope_store::store_init(c_api::record_first(s));
        c_api::record_first_length_set(s, length);
        if length == 0 {
            return scope::fail(CText::of(c"first_store")) != 0;
        }
        c_api::first_absent_add();
    }
    if !hook_install() {
        return scope::fail(CText::of(c"hook_install")) != 0;
    }
    c_api::stage_set(CText::of(c"seated"));
    true
}
