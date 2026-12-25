//! The hook and the pass: slot 703 of the room classes answers inroom for a room a slot's player is in
//! (prat_room_attention, any thread computing attention); the slots' pass has X4 recompute each seated slot's room
//! below inroom once (prat_pass, frame thread, live window, no scope open).
use x4::{Address, Ordering, data, image};

use super::c_api::{self, ComputeFn, PLAYER_SLOTS, SetFn};
use super::holder_find;
use super::state::STATE;

/// X4's attention level 'inroom' (11).
const INROOM: i32 = data::attention_level::proposed::INROOM as i32;

/// X4's answer for `room` (the tests' compute or X4's slot 703), raised to inroom when a slot's player is in it.
pub fn room_attention(room: Address) -> i32 {
    let original = STATE.compute_override.get().unwrap_or_else(|| {
        image::address_in(c_api::image_base(), data::room::function::COMPUTE_ATTENTION.rva)
            .as_c_fn::<ComputeFn>()
            .expect("the room compute")
    });
    let level = original(room.as_c().cast());
    STATE.asked.fetch_add(1, Ordering::SeqCst);
    if level < INROOM {
        let holder = holder_find::holder(room);
        if holder != 0 {
            STATE.raised.fetch_add(1, Ordering::SeqCst);
            if holder == 1 {
                STATE.raised_first.fetch_add(1, Ordering::SeqCst);
            }
            if is_bay(room) {
                STATE.raised_bays.fetch_add(1, Ordering::SeqCst);
            }
            return INROOM;
        }
    }
    level
}

/// `room` is a landing pad (by its vtable).
fn is_bay(room: Address) -> bool {
    room.read::<usize>()
        == Some(image::address_in(c_api::image_base(), c_api::vtable_rva(c_api::BAY)).value())
}

/// `component` is one of the hooked room classes (by its vtable).
fn is_room(component: Address) -> bool {
    if component.is_null() {
        return false;
    }
    let Some(vtable) = component.read::<usize>() else { return false };
    (0..c_api::VTABLES as u32)
        .any(|i| vtable == image::address_in(c_api::image_base(), c_api::vtable_rva(i)).value())
}

/// Only recompute live rooms whose current attention is below inroom.
fn room_to_raise(room: Address) -> Option<Address> {
    if !is_room(room) {
        return None;
    }
    let level = room.offset(data::component::ATTENTION.offset).read::<i32>()?;
    if level >= INROOM {
        return None;
    }
    let live = room.offset(data::component::IN_UNIVERSE.offset).read::<u8>()?;
    if live == 0 { None } else { Some(room) }
}

/// Resolve SetAttention before entering a player scope, or use the synthetic test's stand-in.
pub fn setter() -> SetFn {
    STATE.set_override.get().unwrap_or_else(|| {
        image::address_in(c_api::image_base(), data::component::function::SET_ATTENTION.rva)
            .as_c_fn::<SetFn>()
            .expect("SetAttention")
    })
}

/// Collect the parent chain first, then raise outer rooms before their children.
fn raise_chain(mut at: Address) {
    let mut chain = [Address::NULL; holder_find::DEPTH as usize];
    let mut length = 0;
    while !at.is_null() && length < chain.len() {
        chain[length] = at;
        length += 1;
        let Some(parent) = holder_find::parent_of(at) else { break };
        at = parent;
    }
    for &component in chain[..length].iter().rev() {
        let Some(room) = room_to_raise(component) else { continue };
        let set = setter();
        set(room.as_c().cast(), 1);
        STATE.recomputed.fetch_add(1, Ordering::SeqCst);
    }
}

/// Recompute the occupied room chains in slot order, including the optional first player.
pub fn pass() {
    if !c_api::installed() {
        return;
    }
    raise_chain(holder_find::first_parent());
    for k in 2..=PLAYER_SLOTS as u32 {
        let player = holder_find::seated_player(k);
        if !player.is_null()
            && let Some(room) = holder_find::parent_of(player)
        {
            raise_chain(room);
        }
    }
}
