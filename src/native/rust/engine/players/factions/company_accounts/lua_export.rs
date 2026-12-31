//! The Lua methods gate.company_accounts(1) and gate.company_accounts_status() (UI thread).
use x4::lua::Lua;

use super::accounts_arm::arm;
use super::status_write::status;
use super::{c_api, delivery, known_sum, offers_sum, refund, search_watch, yards};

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
