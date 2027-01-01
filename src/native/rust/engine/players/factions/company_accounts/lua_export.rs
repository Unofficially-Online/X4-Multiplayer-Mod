//! The Lua methods gate.company_accounts(1), gate.company_accounts_status(), gate.company_prices(slot, part, by) and
//! gate.company_remembers(slot, list) (UI thread).
use x4::lua::Lua;
use x4::{Address, Row};

use super::accounts_arm::arm;
use super::status_write::status;
use super::{c_api, delivery, known_sum, offers_sum, refund, search_watch, yards};
use crate::determinism::creation::world_identity;
use crate::perf::sector_owner::price_memory;
use crate::players::slots::pilot_death::c_api::slot_player;

/// The status method's buffer: C's 200 bytes, whose offers the players know (`known_sum`), what their traders were told
/// (`search_watch`), what our stations offer (`offers_sum`).
const STATUS_BYTES: usize = 6144;

/// gate.company_accounts(1): arms the module before the first tick; 1 armed (lua_company_accounts).
pub fn company_accounts(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = on == 1.0 && c_api::accept_ui() != 0 && arm();
    lua.push_flag(ok);
    1
}

/// gate.company_accounts_status(): the row through srow_done, an empty text when none
/// (lua_company_accounts_status).
pub fn company_accounts_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    lua.push_status_text(c"company_accounts_status", &mut out, |row| {
        status(row);
        refund::fields(row);
        yards::fields(row);
        delivery::fields(row);
        known_sum::fields(row);
        search_watch::fields(row);
        offers_sum::fields(row);
        row.end()
    });
    1
}

/// The slot of a player from 2 on in the first argument, 0 none.
fn slot_of(lua: &Lua) -> u32 {
    Some(lua.number(1) as u32).filter(|slot| (2..=8).contains(slot)).unwrap_or(0)
}

/// gate.company_prices(slot, part, by): one part of the list of the stations whose offers that player remembers
/// (`known_sum::list`), and how many there are in all. A station goes by its number of this run, which a save made on this PC
/// has, too; with 1 by the key all PCs share (lua_company_prices).
pub fn company_prices(lua: &mut Lua) -> i32 {
    let (slot, part, is_shared) = (slot_of(lua), lua.number(2) as u32, lua.number(3) == 1.0);
    let player = if slot == 0 { Address::NULL } else { slot_player(slot) };
    let name = |runtime| if is_shared { world_identity::portable_key(runtime) } else { runtime };
    let mut out = [0u8; known_sum::PART_BYTES];
    let mut row = Row::begin(&mut out);
    let count = known_sum::list(player, part, &mut row, name);
    let length = row.len().min(known_sum::PART_BYTES - 1);
    lua.push_text(&out[..length]);
    lua.push_number(count.into());
    2
}

/// gate.company_remembers(slot, list): that player remembers these again, in its own scope, on every PC in the same step; without
/// a list every station its company knows. How many they were, -1 refused (lua_company_remembers).
pub fn company_remembers(lua: &mut Lua) -> i32 {
    let slot = slot_of(lua);
    let may = slot != 0 && c_api::accept_ui() != 0;
    let many = if may { price_memory::give_back(slot, lua.text(2)) } else { None };
    lua.push_number(many.map_or(-1.0, f64::from));
    1
}
