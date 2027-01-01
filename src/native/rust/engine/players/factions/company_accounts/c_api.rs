//! What the C unit sees of company accounts while C code still reads it (tools/dev/rust_shell.py), and its C
//! neighbours: pilot_native's image base, ui_trade's owner and player faction cell, faction_present's own-faction
//! test, the regions' and sites' bytes the C tests read too (c_shared.h).
use x4::c::*;
use x4::data::container;
use x4::hook::Code;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{accounts_arm, lua_export, owner_resolve, status_write};

/// A container's owner, and the owner answer X4's sites call: (container) -> owner (cacc_owner_test's type).
pub type OwnerFn = extern "C" fn(*mut void) -> *mut void;
/// X4's player faction cell (cacc_cell_test's type: `void *volatile *(*)(void)`).
pub type CellFn = extern "C" fn() -> *mut Volatile<*mut void>;
/// A faction is a player's own (cacc_pool_test's type).
pub type PoolFn = extern "C" fn(*const u8) -> c_int;

/// An address C hands over, as ours.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// A container's owner: the C test's, else ui_trade's.
pub fn owner_of(container: Address) -> Address {
    match STATE.owner_test.get() {
        Some(owner) => at(owner(container.as_c().cast())),
        None => trade_owner(container),
    }
}

/// X4's player faction now: the cell's value (the C test's cell, else ui_trade's), none without a cell.
pub fn player_faction_now() -> Address {
    let cell = match STATE.cell_test.get() {
        Some(cell) => at(cell()),
        None => player_faction_cell(),
    };
    if cell.is_null() { Address::NULL } else { Address::new(cell.load_plain::<usize>()) }
}

/// X4's player faction is this one from now on (`yards`: for the length of one question).
pub fn set_player_faction_now(company: Address) {
    let cell = match STATE.cell_test.get() {
        Some(cell) => at(cell()),
        None => player_faction_cell(),
    };
    if !cell.is_null() {
        cell.store_plain::<usize>(company.value());
    }
}

/// The faction is a player's own: the C test's answer, else faction_present's.
pub fn is_players_faction(faction: Address) -> bool {
    let answer = match STATE.pool_test.get() {
        Some(pool) => pool(faction.as_c().cast_const()),
        None => pool_faction(faction),
    };
    answer != 0
}

/// Where the destination cell lives (`&cacc_dest`): the stubs load it from there.
pub fn dest_cell() -> Address {
    Address::new(field_pointer::<Address, _>(&STATE.dest) as usize)
}

/// The owner answer the page's first jump reaches.
pub fn owner_code() -> Code {
    Code::of::<OwnerFn>(c_functions::cacc_owner)
}

/// The real-owner answer the page's second jump reaches.
pub fn owner_real_code() -> Code {
    Code::of::<OwnerFn>(c_functions::cacc_owner_real)
}

x4::c_api! {
    module "players/factions/company_accounts" prefix x4cacc;
    state {
        cacc_armed: c_int = STATE.armed;
        cacc_installed: c_int = STATE.installed;
        cacc_why: CText = STATE.why;
        cacc_dest: Volatile<*mut void> = STATE.dest;
        cacc_company: Volatile<i64> = STATE.company;
        cacc_same: Volatile<i64> = STATE.same;
        cacc_asked: Volatile<i64> = STATE.asked;
        cacc_owner_test: Option<extern "C" fn(*mut void) -> *mut void> = STATE.owner_test;
        cacc_cell_test: Option<extern "C" fn() -> *mut Volatile<*mut void>> = STATE.cell_test;
        cacc_pool_test: Option<extern "C" fn(*const u8) -> c_int> = STATE.pool_test;
    }
    functions {
        #[hook] fn cacc_owner(container: *mut void) -> *mut void =
            owner_resolve::owner(at(container)).as_c().cast();
        #[hook] fn cacc_owner_real(container: *mut void) -> *mut void =
            owner_resolve::owner_real(at(container)).as_c().cast();
        fn cacc_arm() -> c_int = flag(accounts_arm::arm());
        fn cacc_restore() = accounts_arm::restore();
        fn cacc_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_company_accounts = lua_export::company_accounts;
        lua_company_accounts_status = lua_export::company_accounts_status;
        lua_company_prices = lua_export::company_prices;
        lua_company_remembers = lua_export::company_remembers;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn trade_owner(container: Address) -> Address = "(unsigned char *)uitrade_owner(container)";
        fn player_faction_cell() -> Address = "(unsigned char *)(uintptr_t)uitrade_player_faction()";
        fn pool_faction(faction: Address) -> c_int = "fpres_pool_faction(faction)";
        fn region_a_bytes(out: &mut [u8; 75]) = "memcpy(*out, cacc_a_bytes, sizeof(cacc_a_bytes))";
        fn region_b_bytes(out: &mut [u8; 30]) = "memcpy(*out, cacc_b_bytes, sizeof(cacc_b_bytes))";
        fn region_c_bytes(out: &mut [u8; 24]) = "memcpy(*out, cacc_c_bytes, sizeof(cacc_c_bytes))";
        fn owner_call_bytes(out: &mut [u8; 6]) = "memcpy(*out, cacc_owner_call, 6)";
        fn c_owner_call_bytes(out: &mut [u8; 6]) = "memcpy(*out, cacc_c_owner_call, 6)";
        fn a_dest_bytes(out: &mut [u8; 7]) = "memcpy(*out, cacc_a_dest_bytes, 7)";
        fn b_dest_bytes(out: &mut [u8; 8]) = "memcpy(*out, cacc_b_dest_bytes, 8)";
        fn c_dest_bytes(out: &mut [u8; 7]) = "memcpy(*out, cacc_c_dest_bytes, 7)";
    }
    constants {
        CACC_A = container::proposed::pin::OWNER_UPDATE_PLAYER_OWNER_TEST.rva;
        CACC_A_OWNER = container::proposed::site::OWNER_UPDATE_OWNER_CALL.rva;
        CACC_A_DEST = container::site::OWNER_UPDATE_DESTINATION.rva;
        CACC_B = container::proposed::pin::ACCOUNT_HANDOVER_PLAYER_OWNER_TEST.rva;
        CACC_B_OWNER = container::proposed::site::ACCOUNT_HANDOVER_OWNER_CALL.rva;
        CACC_B_DEST = container::proposed::site::ACCOUNT_HANDOVER_DESTINATION.rva;
        CACC_C = container::proposed::pin::SURPLUS_HANDOVER_PLAYER_OWNER_TEST.rva;
        CACC_C_OWNER = container::proposed::site::SURPLUS_HANDOVER_OWNER_CALL.rva;
        CACC_C_DEST = container::site::SURPLUS_HANDOVER_DESTINATION.rva;
        CACC_STUB_DEST_RDX = STUB_DEST_RDX;
        CACC_STUB_DEST_RBX = STUB_DEST_RBX;
        CACC_STUB_OWNER_REAL = STUB_OWNER_REAL;
        CACC_STUB_DEST_RCX = STUB_DEST_RCX;
    }
}
