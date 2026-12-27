//! The joiner's resume at T+1, R1 to R5 in order: the package's lines parsed, R5's checks, the slots' players and
//! seats rebuilt (R1) with their stores and words, the body guard parked (R2), the native layer (R3), the ring entries
//! in flight (R4), the per-slot modules' state (R5). Not covered (R6): the window's Lua state.
use x4::data;
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{
    BLOCK_MAX_BYTES, FOOT_AT_POST, FOOT_DOCKED, FOOT_WALKING, PILOT_RING_ENTRIES, PLAYERS_LINE_BYTES, SLOTS,
    STOCK_RING_ENTRIES,
};
use super::{c_api, players_decode, pointers_encode, slots_apply, tables_decode, words_apply};

/// Restore the session attention of a rebuilt slot's objects with portable identities.
pub fn attn_rebuilt(k: u32) {
    let slot = STATE.received.at(k as usize);
    for i in 0..slot.n as usize {
        if slot.created[i] != 0 {
            c_api::rebuild_attention(slot.ids[i], slot.created[i]);
        }
    }
}

/// Refuse with `why` (pjoin_resume_why) and answer 0.
fn refuse(why: &'static core::ffi::CStr) -> i32 {
    STATE.resume_why.set(CText::of(why));
    0
}

/// The text of a package line buffer up to its 0 (the buffer is 0-ended by join_package_line).
fn line_text(buffer: &[u8]) -> &[u8] {
    &buffer[..buffer.iter().position(|&c| c == 0).expect("a 0-ended package line")]
}

/// C's `!strcmp(pjoin_resume_why, "-")` (a NULL reason faults as strcmp does).
fn why_unset() -> bool {
    STATE.resume_why.get().bytes().expect("pjoin_resume_why") == b"-"
}

/// The resume: a joiner's first pass at T+1 inside a running window, after the slots' resolve and before the
/// per-slot passes; 1 resumed, 0 refused with pjoin_resume_why (pjoin_resume).
pub fn resume(tick: u64, controller: Address) -> i32 {
    let mut players = [0u8; PLAYERS_LINE_BYTES];
    let base = c_api::tick_base();
    if c_api::package_line_into(CText::of(c"pilot_players"), &mut players) == 0
        || players_decode::parse(Some(line_text(&players))) == 0
    {
        if why_unset() {
            STATE.resume_why.set(CText::of(c"no_players"));
        }
        return 0;
    }
    if c_api::package_line_into(CText::of(c"pilot_state"), STATE.state_text.bytes_mut()) == 0
        || tables_decode::parse(Some(line_text(STATE.state_text.bytes_mut()))) == 0
    {
        if why_unset() {
            STATE.resume_why.set(CText::of(c"no_state"));
        }
        return 0;
    }
    if STATE.tables_tick.get() != base || tick != base.wrapping_add(1) {
        return refuse(c"state_tick");
    }
    if STATE.session_mask.get() != c_api::slot_mask() {
        return refuse(c"slot_mask");
    }
    if c_api::m5_check() == 0 {
        return 0; // R5's refusals, before anything changes
    }
    if c_api::m5_adopt_ships() == 0 {
        return 0; // a slot whose ship was built after the load: the session's, before R1 seats in it
    }
    c_api::code_hold(1); // the session made what follows before T: its codes are in the counter already
    if slots_rebuild() == 0 || first_stores_write() == 0 {
        return 0;
    }
    // No slot rebuilt: the canonical player from the singleton, as take-2 latches it with every slot absent.
    if c_api::slot_mask() != 0 && c_api::slot_p1().is_null() {
        let universe =
            image::address_in(c_api::native_base(), data::universe::global::INSTANCE.rva).read::<usize>();
        let Some(universe) = universe.filter(|&u| u != 0) else {
            return refuse(c"p1_unknown");
        };
        let p1 = Address::new(universe).offset(data::universe::PLAYER.offset).read::<usize>();
        let Some(p1) = p1.filter(|&p| p != 0) else {
            return refuse(c"p1_unknown");
        };
        c_api::set_slot_p1(Address::new(p1));
    }
    if c_api::slot_mask() != 0 && c_api::slot_hook_install() == 0 {
        return refuse(c"slots_hook");
    }
    c_api::set_slot_update_tick(base);
    c_api::set_slot_stage(CText::of(c"live"));
    if body_park() == 0 || native_resume(tick, controller) == 0 {
        return 0;
    }
    rings_write();
    // R5
    c_api::m5_apply();
    c_api::code_hold(0);
    STATE.resume_why.set(CText::of(c"resumed"));
    1
}

/// R1: each listed slot's player and seat rebuilt, its store (pointers back to objects), seat flags, P_k words and
/// controller words written; 0 refused (pjoin_resume's first loop).
fn slots_rebuild() -> i32 {
    for k in 2..=SLOTS as u32 {
        if (STATE.received_mask.get() >> (k - 1)) & 1 == 0 {
            continue;
        }
        if slots_apply::rebuild_slot(k) == 0 {
            return 0;
        }
        let length = STATE.store_received_bytes.at(k as usize);
        if length != 0 {
            if length as usize > BLOCK_MAX_BYTES {
                return refuse(c"store_size");
            }
            c_api::slot_store_release_pointers(k);
            let store = c_api::store_of(k);
            STATE.store_received.with_mut(|rows| {
                store[..length as usize].copy_from_slice(&rows[k as usize][..length as usize])
            });
            if !pointers_encode::store_pointers(store, STATE.store_received_bytes.at(k as usize), false) {
                return refuse(c"store_pointer");
            }
        }
        words_apply::seat_unpack(k);
        words_apply::pk_unpack(k);
        words_apply::pctl_unpack(k);
        attn_rebuilt(k);
        if c_api::slot_length(k) != STATE.store_received_bytes.at(k as usize) {
            return refuse(c"store_length");
        }
        if STATE.ofd_received_count.at(k as usize) != 0 {
            if c_api::slot_enter(k) == 0 {
                return refuse(c"ofd_scope");
            }
            words_apply::ofd_unpack(k);
            if c_api::slot_leave(k) == 0 {
                return refuse(c"ofd_leave");
            }
        }
    }
    1
}

/// The session's first stores (native_gate_pilot_first_stores), absent slots' too: a late seat or a respawn here
/// starts from the block every session client took; 0 refused (pjoin_resume's second loop).
fn first_stores_write() -> i32 {
    for k in 2..=SLOTS as u32 {
        let length = STATE.first_received_bytes.at(k as usize);
        if length == 0 {
            continue;
        }
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0 {
            return refuse(c"first_slot");
        }
        let first = c_api::first_of(k);
        STATE
            .first_received
            .with_mut(|rows| first[..length as usize].copy_from_slice(&rows[k as usize][..length as usize]));
        if !pointers_encode::store_pointers(first, STATE.first_received_bytes.at(k as usize), false) {
            return refuse(c"first_pointer");
        }
        c_api::set_slot_first_length(k, STATE.first_received_bytes.at(k as usize));
        // `first` is a template copied into `store` on reseat; it must never retain an owned/unowned pointer.
        c_api::slot_first_release_pointers(k);
    }
    1
}

/// R2: the body guard parked as the session's after its park at T (its kill stub on the slots' near page, made here
/// when no rebuild made it); 0 refused.
fn body_park() -> i32 {
    if c_api::body_armed() == 0 {
        return 1;
    }
    if c_api::slot_page().is_null() && c_api::slot_page_alloc().is_null() {
        return refuse(c"slot_page");
    }
    if c_api::body_kill_install() == 0 {
        return refuse(c"body_kill_install");
    }
    c_api::set_body_mask(0);
    c_api::set_body_parked(1);
    c_api::set_body_seated_since(0);
    c_api::body_back_clear();
    c_api::set_body_stage(CText::of(c"parked"));
    1
}

/// R3: the native layer installed (slot 1 at a secondary post or walking at T: started there, the install on the
/// stock slot's ship), the stock path's scalars and X4's own controller words written; 0 refused.
fn native_resume(tick: u64, controller: Address) -> i32 {
    let foot = c_api::m5_foot_state();
    if c_api::native_armed() != 0 && matches!(foot, FOOT_AT_POST | FOOT_WALKING | FOOT_DOCKED) {
        // ...and slot 1 on foot at T (PFOOT_WALKING): X4's player loaded walking, as take+1 starts there; or in the
        // pilot's seat of a docked ship (PFOOT_DOCKED): no PlayerController until it undocks; or where a script put
        // them, X4's position still the pilot's (pfoot_walking_start takes that one, as DOCKED)
        let stock_slot = c_api::stock_slot();
        let ship = if stock_slot != 0 && stock_slot <= c_api::pilot_slot_count() {
            c_api::pilot_slot_object(stock_slot - 1)
        } else {
            Address::NULL
        };
        let (started, why) = match foot {
            FOOT_WALKING => (c_api::walking_start(tick, controller, ship), c"walking_start"),
            FOOT_DOCKED => {
                let docked = c_api::docked_start(tick, controller, ship);
                (
                    if docked != 0 { docked } else { c_api::walking_start(tick, controller, ship) },
                    c"docked_start",
                )
            }
            _ => (c_api::post_start(tick, controller, ship), c"post_start"),
        };
        if started == 0 {
            return refuse(why);
        }
        if c_api::native_install_on_ship(ship) == 0 {
            return refuse(c"native_install");
        }
    } else if c_api::native_armed() != 0 && c_api::native_install(controller) == 0 {
        return refuse(c"native_install");
    }
    tables_decode::stock_unpack();
    words_apply::pctl_unpack(1); // X4's own controller, now pnat_controller
    c_api::set_native_stage(CText::of(c"live"));
    1
}

/// R4: the carried ring entries where the joiner's own catch-up has not staged the same tick yet.
fn rings_write() {
    for k in 0..SLOTS {
        for i in 0..STOCK_RING_ENTRIES {
            let ours = STATE.stock_ring.at2(k, i);
            if ours.present != 0
                && !(c_api::stock_ring_present(k as u32, i as u32) != 0
                    && c_api::stock_ring_tick(k as u32, i as u32) == ours.tick)
            {
                c_api::set_stock_ring_entry(k as u32, i as u32, &ours);
            }
        }
    }
    for i in 0..PILOT_RING_ENTRIES {
        let ours = STATE.pilot_ring.at(i);
        if ours.present != 0
            && !(c_api::pilot_ring_present(i as u32) != 0 && c_api::pilot_ring_tick(i as u32) == ours.tick)
        {
            c_api::set_pilot_ring_entry(i as u32, &ours);
        }
    }
}
