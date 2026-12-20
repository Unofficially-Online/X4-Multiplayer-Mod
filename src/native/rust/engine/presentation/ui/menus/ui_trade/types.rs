//! Our numbers of the UI trade family: the hooked exports and their indices, the wire's sizes (the UI replay's),
//! the hooks' room on the page, and the prototypes of the wrappers X4 calls at the entries.

/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;
/// The hooked FFI exports (UITRADE_HOOKS; the C table uitrade_defs names them).
pub const HOOKS: u32 = 17;
/// The most arguments an export takes (UITRADE_ARGS).
pub const ARGS: usize = 5;
/// The wrapper's jump within a hook's stride (UITRADE_STUB).
pub const STUB: u32 = 0x20;
/// The Lua globals the Lua core wraps (UITRADE_LUA_GLOBALS): a Lua event's first byte is 1..this.
pub const LUA_GLOBALS: u8 = 11;
/// The Lua globals' names this family pins (UITRADE_LUA_NAMES; the C table uitrade_lua_names).
pub const LUA_NAMES: u32 = 10;
/// The bytes of an entry's jump.
pub const ENTRY_BYTES: usize = 5;
/// The hook of SetContainerGlobalPriceFactor (UITRADE_H_PRICE_FACTOR).
pub const HOOK_PRICE_FACTOR: u32 = 9;
/// The hook of SetContainerBuildPriceFactor (UITRADE_H_BUILD_PRICE_FACTOR).
pub const HOOK_BUILD_PRICE_FACTOR: u32 = 10;

/// The UI replay's page of hooks (UIREP_PAGE).
pub const PAGE: usize = 0x2000;
/// The UI replay's room per hook on a page (UIREP_STRIDE).
pub const STRIDE: u32 = 0x40;
/// The UI replay's largest event (UIREP_EVENT_MAX).
pub const EVENT_MAX: usize = 200;
/// The UI replay's longest string in an event (UIREP_STRING_MAX).
pub const STRING_MAX: usize = 48;
/// The UI replay's bytes of an object reference (UIREP_REF).
pub const REF: usize = 12;
/// The UI replay's family bit of trade (UIREP_FAMILY_TRADE).
pub const FAMILY_TRADE: u32 = 1024;
/// The UI replay's op of a Lua-run trade event (UITRADE_OP_LUA).
pub const OP_LUA: u32 = 0x58;
/// The UI replay's op of a hooked FFI trade event (UITRADE_OP_FFI).
pub const OP_FFI: u32 = 0x59;

/// A hooked export's wrapper as X4 calls it: up to five integer or pointer arguments; every export is void.
pub type Wrapper = extern "C" fn(u64, u64, u64, u64, u64) -> u64;
/// The wrapper of an export whose second argument is a float (in xmm1).
pub type WrapperFloat = extern "C" fn(u64, f32);

/// A faction's balance as GetPlayerMoney reads the player's (C's 1 / 0 / -1 with the cents).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Balance {
    /// No faction, or its data or account unreadable (C's 0).
    Unread,
    /// No own account: none, or X4's dummy (C's -1).
    NoAccount,
    /// The balance in cents (C's 1).
    Cents(i64),
}

impl Balance {
    /// C's answer: 1, 0 or -1.
    pub fn code(self) -> i32 {
        match self {
            Balance::Unread => 0,
            Balance::NoAccount => -1,
            Balance::Cents(_) => 1,
        }
    }
}
