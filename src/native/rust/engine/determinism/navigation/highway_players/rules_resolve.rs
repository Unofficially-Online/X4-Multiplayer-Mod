//! The fifteen sites' rules: X4's answer first, then, when it asked about a highway, the highway's player in its
//! place (out kinds), or the asking player 2..N ship's own ID (the ID kind). Every input is the simulation's.
use core::sync::atomic::Ordering;

use x4::Address;
use x4::data::{component, movement_controller};

use super::c_api::{PLAYER_SLOTS, id_native, out_native, seated_ship, site_context, site_kind};
use super::records_find::find_player;
use super::records_set::{clear_record, set_record};
use super::ships_read::{find_highway, find_slot, is_in_highway, read_id};
use super::state::STATE;
use super::types::{SCENE_LEVEL, SITE_IN_SCENE, context, kind};
use crate::perf::sector_owner;

/// The highway of a site's context: the object's, or for a controller its owner's; None none or unreadable.
fn resolve_context_highway(context_kind: u32, ctx: Address) -> Option<Address> {
    let mut object = ctx;
    if context_kind == context::CONTROLLER && !ctx.is_null() {
        object = ctx.offset(movement_controller::OWNER).read::<Address>()?;
    }
    find_highway(object)
}

/// A rider only while the ship is in this highway.
fn rider(ship: Address, highway: Address) -> Address {
    if !ship.is_null() && is_in_highway(ship, highway) { ship } else { Address::NULL }
}

/// Record the camera difference without letting it choose the rider.
fn note_local(i: u32, highway: Address, native: Address, player: Address) {
    let seen = rider(native, highway);
    if seen != player {
        STATE.camera_local.fetch_add(1, Ordering::SeqCst);
        STATE.local_mask.fetch_or(1 << i, Ordering::SeqCst);
        STATE.last_local_ids[0].set(read_id(highway));
        STATE.last_local_ids[1].set(read_id(seen));
        STATE.last_local_ids[2].set(read_id(player));
        STATE.last_local_site.swap(i as i32, Ordering::SeqCst);
        STATE.last_local_tick.swap(super::c_api::issued() as i64, Ordering::SeqCst);
    }
}

/// X4 takes the scene of the live `highway` down: its level is below 8 already, and every ship is let out of the scene first. Each
/// asks at once whether the scene's player is in the highway, and would go back into the scene if so. X4's one player never is by
/// then. But where sectors are shared out a PC no longer looks at a player whose sector another PC works out, and that one flies in
/// the highway still. MEASURED (hl40-loop, kit 0540, 2,735): a ship hung in a scene that had no highway any more, was not to be put
/// where its owner told it, and X4's scripts did not hear on that PC that it left.
fn scene_ends(i: u32, highway: Address) -> bool {
    i == SITE_IN_SCENE
        && highway.offset(component::ATTENTION.offset).read::<i32>().is_some_and(|level| level < SCENE_LEVEL)
}

/// The first slot backs up a missing rider, with X4's answer used until the slot is resolved.
fn fallback(first: Address, native: Address) -> Address {
    if first.is_null() { native } else { first }
}

/// The camera and ship kinds of site `i`: X4's call (rcx `unused`, out in rdx) answered, then `*out` replaced by
/// the context's highway player, or at an add / remove by the entering / leaving slot ship. Returns X4's result.
pub fn resolve_out(i: u32, unused: Address, out: Address, ctx: Address, highway_object: Address) -> Address {
    let site = site_kind(i);
    let answer = out_native(site, unused, out);
    STATE.calls[site as usize].fetch_add(1, Ordering::SeqCst);
    if !STATE.installed.is_set() || out.is_null() {
        return answer;
    }
    let native = out.load_plain::<Address>();
    let first = if super::c_api::first_ship().is_null() { native } else { super::c_api::first_ship() };
    let context_kind = site_context(i);
    if context_kind == context::OBJECT || context_kind == context::CONTROLLER {
        let Some(at) = resolve_context_highway(context_kind, ctx) else {
            STATE.no_highway.fetch_add(1, Ordering::SeqCst);
            out.store_plain(first);
            return answer;
        };
        let player = find_player(at);
        if scene_ends(i, at) {
            sector_owner::scene_ends(!player.is_null());
            out.store_plain(Address::NULL);
            return answer;
        }
        note_local(i, at, native, player);
        if !player.is_null() && player != native {
            STATE.follow.fetch_add(1, Ordering::SeqCst);
        }
        out.store_plain(fallback(player, first));
        return answer;
    }
    // A ship entering or leaving: every slot ship that enters (never the scene's traffic), recorded when its
    // highway has no player yet; a leaving one that was the recorded player.
    if !highway_object.is_null() {
        note_local(i, highway_object, rider(native, highway_object), rider(first, highway_object));
    }
    out.store_plain(first);
    if ctx.is_null() || ctx == first || highway_object.is_null() || find_slot(ctx) == 0 {
        return answer;
    }
    if context_kind == context::ADD {
        let beside_first = !first.is_null() && is_in_highway(first, highway_object);
        if !beside_first && set_record(highway_object, ctx) {
            STATE.players.fetch_add(1, Ordering::SeqCst);
        } else {
            // Beside X4's own player or another slot's recorded one (or the table full).
            STATE.shared.fetch_add(1, Ordering::SeqCst);
        }
        out.store_plain(ctx);
    } else if clear_record(highway_object, ctx) {
        out.store_plain(ctx);
        STATE.players.fetch_add(1, Ordering::SeqCst);
    }
    answer
}

/// The ID kind (rcx X4's, the ship's runtime ID in rdx): that ID when its ship is a seated slot 2..N ship in a
/// highway, else X4's answer.
pub fn resolve_id(_i: u32, rcx: Address, id: u64) -> u64 {
    let answer = id_native(rcx);
    STATE.calls[kind::ID as usize].fetch_add(1, Ordering::SeqCst);
    if !STATE.installed.is_set() || id == 0 || id == answer {
        return answer;
    }
    for k in 2..=PLAYER_SLOTS {
        let ship = seated_ship(k);
        if ship.is_null() || read_id(ship) != id {
            continue;
        }
        if let Some(highway_object) = find_highway(ship)
            && is_in_highway(ship, highway_object)
        {
            STATE.ids.fetch_add(1, Ordering::SeqCst);
            return id;
        }
        return answer;
    }
    answer
}

#[cfg(test)]
mod rider_tests {
    use super::{Address, fallback};

    /// Use slot order when the local camera follows a different rider.
    #[test]
    fn a_resolved_first_ship_wins_over_a_local_camera() {
        let first = Address::new(1);
        assert!(fallback(first, Address::new(2)) == first);
        assert!(fallback(Address::NULL, first) == first);
    }
}
