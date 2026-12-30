//! The Lua methods gate.research_per_faction(1), gate.research_known(1), gate.research_diplomacy(1), gate.research_status(),
//! gate.research_receipt() and gate.research_list(k) (UI thread).
use x4::lua::Lua;

use super::c_api;
use super::lists_read::{read, read_blueprints};
use super::receipt_write::receipt;
use super::research_arm::{arm, diplomacy_arm, known_arm};
use super::status_write::status_into;
use super::types::LAST_SLOT;

/// The status method's buffer (`char out[1024]`).
const STATUS_BYTES: usize = 1024;
/// The receipt method's buffer (`char out[1024]`).
const RECEIPT_BYTES: usize = 1024;
/// The list method's buffer (`char out[65536]`): every blueprint of the game fits, some 1,200 of about 35 bytes each.
const LIST_BYTES: usize = 65536;

/// gate.research_per_faction(1): arms the module; 1 armed (lua_research_per_faction).
pub fn research_per_faction(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = c_api::accept_ui() != 0 && on == 1.0 && arm();
    lua.push_flag(ok);
    1
}

/// gate.research_known(1) (native_gate_research_known): the researchables list goes with the library; after
/// gate.research_per_faction(1), before the first tick; 1 armed (lua_research_known).
pub fn research_known(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = c_api::accept_ui() != 0 && on == 1.0 && known_arm();
    lua.push_flag(ok);
    1
}

/// gate.research_diplomacy(1) (native_gate_diplomacy_company): influence and diplomacy agents go with the library; as
/// gate.research_known(1); 1 armed (lua_research_diplomacy).
pub fn research_diplomacy(lua: &mut Lua) -> i32 {
    let on = lua.number(1);
    let ok = c_api::accept_ui() != 0 && on == 1.0 && diplomacy_arm();
    lua.push_flag(ok);
    1
}

/// gate.research_status(): the status row, nil when none (lua_research_status).
pub fn research_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let n = if c_api::accept_ui() != 0 { status_into(&mut out) } else { 0 };
    if n != 0 {
        lua.push_text(&out[..n]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.research_receipt(): the receipt's part, nil when none (lua_research_receipt).
pub fn research_receipt(lua: &mut Lua) -> i32 {
    let mut out = [0u8; RECEIPT_BYTES];
    let n = if c_api::accept_ui() != 0 { receipt(&mut out) } else { 0 };
    if n != 0 {
        lua.push_text(&out[..n]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.research_list(k): slot k's research ware IDs and its blueprints' count; nil when unreadable
/// (lua_research_list). gate.research_list(k, 1): its blueprints' ware IDs, their count and 'blueprints'.
pub fn research_list(lua: &mut Lua) -> i32 {
    let slot = lua.number(1);
    let blueprints_asked = lua.number(2) == 1.0;
    let mut out = [0u8; LIST_BYTES];
    let mut count = 0;
    let mut hash = 0;
    if c_api::accept_ui() != 0
        && x4::math::isfinite(slot)
        && x4::float::floor(slot) == slot
        && slot >= 1.0
        && slot <= f64::from(LAST_SLOT)
        && !c_api::player(x4::float::to_u32_c(slot)).is_null()
        && if blueprints_asked {
            read_blueprints(x4::float::to_u32_c(slot), &mut count, &mut hash, &mut out)
        } else {
            read(x4::float::to_u32_c(slot), &mut count, &mut hash, &mut out)
        }
    {
        let mut blueprints = 0;
        let length = out.iter().position(|&c| c == 0).unwrap_or(LIST_BYTES);
        lua.push_text(&out[..length]);
        if blueprints_asked {
            lua.push_number(f64::from(count));
            lua.push_text(b"blueprints");
            return 3;
        }
        if read_blueprints(x4::float::to_u32_c(slot), &mut blueprints, &mut hash, &mut []) {
            lua.push_number(f64::from(blueprints));
        } else {
            lua.push_nil();
        }
        return 2;
    }
    lua.push_nil();
    1
}
