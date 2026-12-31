//! The stand-in a policy site reads (C's rc_pick): a policy thunk calls it in place of the site's rip-relative load
//! of the cutscene manager or g_Universe, on X4's pass threads (traffic, highway code), for every object they
//! place: the hot path. The answer is the page copy of the stand-in whose view point is in the object's Sector.
use x4::Address;

use super::c_api::{
    k_manager, k_shadow, page, pick_rows_ticks, picks_count, picks_two_count, site_object, site_picks_count,
    site_rva, site_slot,
};
use super::object_standin_resolve::object_k;
use super::pick_rows_log::{self, Extra};
use super::types::{SITES, slot};
use crate::perf::sector_owner::highways;

/// Highway's Move (0x5f4a40) reads its world for the player.
const HIGHWAY_PLAYER: u32 = 0x5f4a85;

/// What site `site`'s load reads for `object`: the stand-in's shadow universe (a g_Universe site) or its manager
/// copy (every other slot) on the page; NULL (as C) for a site out of range or when the page is gone.
pub fn pick(object: Address, site: u64) -> Address {
    picks_count();
    let page = page();
    if site >= SITES as u64 || page.is_null() {
        return Address::NULL;
    }
    let site = site as u32;
    let kind = site_object(site);
    let k = object_k(object, kind);
    if k != 0 {
        picks_two_count();
    }
    site_picks_count(site);
    if pick_rows_ticks() != 0 {
        pick_rows_log::note(site, object, kind, k, Extra::None);
    }
    // A super highway's player by the rule `near`: the same one on every PC, be it not view point 1.
    if site_rva(site) == HIGHWAY_PLAYER {
        let world = highways::world_for(object);
        if !world.is_null() {
            return world;
        }
    }
    if site_slot(site) == slot::UNIVERSE {
        page.offset(k_shadow(k as u32) as usize)
    } else {
        page.offset(k_manager(k as u32) as usize)
    }
}
