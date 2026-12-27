//! Install and restore: pins checked, the wrapper's jump and the trampoline on pilot_slots' near page, then the
//! entry's jump (one 16-byte compare-and-swap); off: X4's first instruction back.
use x4::data::{entity, player, trigger};
use x4::image;
use x4::patch::{self, CodeWriter};

use super::c_api::{self, FilterFn, PresentFn, RoomFn};
use super::state::STATE;
use super::types::{HEAD_BYTES, PAGE_BYTES, STUB, TRAMPOLINE};
use super::walkers_find::{slot_near, walker};

/// The presence test's entry: the site the jump replaces.
const ENTRY: u32 = player::proposed::site::TRIGGER_ENTITY_PRESENT_ENTRY.rva;

/// The page's bytes: the wrapper's jump, then X4's first instruction and the jump back into the test.
fn page_write(code: &mut CodeWriter<PAGE_BYTES>, head: &[u8; HEAD_BYTES]) -> bool {
    let resume = image::address_in(c_api::pnat_base(), ENTRY).offset(HEAD_BYTES);
    code.jump(STUB, c_api::present_code())
        && code.copy(TRAMPOLINE, head)
        && code.jump_back(TRAMPOLINE + HEAD_BYTES as u32, resume)
}

/// The four pins of X4's code the wrapper relies on, and the entry's first instruction as studied.
fn pinned(head: &[u8; HEAD_BYTES]) -> bool {
    c_api::transport_installed() != 0
        && c_api::pin_holds(&player::proposed::pin::TRIGGER_ENTITY_PRESENT)
        && c_api::pin_holds(&player::proposed::function::UPDATE_TRIGGERS)
        && c_api::pin_holds(&entity::proposed::pin::WALKABLE_ROOM)
        && c_api::pin_holds(&trigger::proposed::function::FILTER_ACCEPTS)
        && image::bytes_are_in(c_api::pnat_base(), ENTRY, head)
}

/// on: the wrapper installed (needs the transporter part); off: X4's entry back (pfdoor_install).
pub fn install(on: bool) {
    if !on {
        c_api::install_locks(0);
        c_api::install_nobody(0);
        c_api::install_place(0);
    }
    let head = c_api::entry_head();
    if on && c_api::installed() == 0 {
        let base = c_api::pnat_base();
        if base.is_null() || (c_api::slots_page().is_null() && c_api::slots_page_alloc().is_null()) {
            return;
        }
        if !pinned(&head) {
            return;
        }
        STATE.room.set(Some(entity::proposed::function::WALKABLE_ROOM_75B5F0.as_c_fn::<RoomFn>()));
        STATE.filter.set(Some(trigger::proposed::function::FILTER_ACCEPTS.as_c_fn::<FilterFn>()));
        STATE.slot_at.set(Some(slot_near));
        let page = c_api::slots_code_page().expect("pslot_page");
        if !page.write(|code| page_write(code, &head)) {
            return;
        }
        let trampoline = page.address_at(TRAMPOLINE).expect("pslot_page trampoline");
        STATE.native.set(trampoline.as_c_fn::<PresentFn>());
        STATE.walker_of.set(Some(walker));
        STATE.last.clear();
        c_api::counters_clear();
        c_api::why_reset();
        c_api::entry_arm();
        let stub = page.address_at(STUB).expect("pslot_page stub");
        let patched = patch::jump_bytes(patch::rel32(image::address_in(base, ENTRY), stub));
        STATE.patched.set(patched);
        if !patch::swap_block(base, ENTRY, &head, &patched) {
            return;
        }
        c_api::set_installed(1);
        c_api::install_locks(1);
        c_api::install_nobody(1);
        c_api::install_place(1);
    } else if !on
        && c_api::installed() != 0
        && patch::swap_block(c_api::pnat_base(), ENTRY, &STATE.patched.get(), &head)
    {
        c_api::set_installed(0);
    }
}
