//! Lua methods (gate.*): the arguments X4's Lua passes and the results we push, through the Lua runtime functions
//! luaopen_x4lan_gate resolved from X4's lua51_64.dll (core/gate_lua_abi.h), the same calls the C methods make.
//!
//! A method is `fn name(lua: &mut Lua) -> i32` (the count of results it pushed), registered under its C name by
//! the module's c_api.rs, so gate.c's method list stays as it is.
use core::ffi::{CStr, c_char, c_int, c_void};

use crate::bridge;
use crate::row::Row;
use crate::state::CText;

/// X4's Lua runtime by name: a function lua51_64.dll exports (C's GetProcAddress(GetModuleHandleW(L"lua51_64.dll"),
/// name), as own_throttle, player_colours and hud_boxes resolve theirs); None when the runtime is not loaded or lacks
/// it. A module resolves its whole table at once and refuses when any is missing (C's resolve-all):
/// ```ignore
/// type GetTop = extern "C" fn(LuaState) -> CInt;
/// let gettop = lua::export(c"lua_gettop")?.as_c_fn::<GetTop>()?;
/// ```
pub fn export(name: &CStr) -> Option<crate::Address> {
    /// "lua51_64.dll" in UTF-16 with its terminating 0.
    const RUNTIME: [u16; 13] = {
        let name = b"lua51_64.dll\0";
        let mut wide = [0u16; 13];
        let mut i = 0;
        while i < wide.len() {
            wide[i] = name[i] as u16;
            i += 1;
        }
        wide
    };
    crate::os::export(&RUNTIME, name)
}

/// X4's `lua_State *` as a value: the argument of a Lua C function X4 calls (a hook of type
/// `extern "C" fn(LuaState) -> CInt`) and the first argument of the runtime's functions found by `export`. Rust
/// never reads through it.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LuaState(*mut c_void);

impl LuaState {
    /// The first argument of a Lua C function, as a hook's saved registers hold it.
    pub fn from_address(at: crate::Address) -> Self {
        Self(at.value() as *mut c_void)
    }

    /// True when the raw `lua_State *` pointer is null (e.g. C unit tests invoking `lua_poll(NULL)`).
    pub fn is_null(self) -> bool {
        self.0.is_null()
    }
}

/// One call of a Lua method: X4's `lua_State`.
pub struct Lua {
    state: *mut c_void,
}

impl Lua {
    /// The state X4 passed to the method (c_api.rs only).
    pub fn from_c(state: *mut c_void) -> Self {
        Self { state }
    }

    /// The state of a Lua C function X4 called (a hook's argument), for the safe calls below.
    pub fn from_state(state: LuaState) -> Self {
        Self { state: state.0 }
    }

    /// The state as a value, for the runtime's functions a module found by `export`.
    pub fn state(&self) -> LuaState {
        LuaState(self.state)
    }

    /// Argument `index` as a number (lua_tonumber: 0 when it is not one).
    pub fn number(&self, index: i32) -> f64 {
        // SAFETY: the C wrapper calls X4's lua_tonumber on the live state of this call.
        unsafe { bridge::x4c_lua_tonumber(self.state, index) }
    }

    /// Argument `index` as text (lua_tolstring); None when it is not a string or a number.
    pub fn text(&self, index: i32) -> Option<&[u8]> {
        let mut length = 0usize;
        // SAFETY: as number; the string lives on Lua's stack for the rest of this call.
        let text = unsafe { bridge::x4c_lua_tolstring(self.state, index, &mut length) };
        if text.is_null() {
            return None;
        }
        // SAFETY: Lua's string of `length` bytes, alive while the method runs (the borrow of self).
        Some(unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) })
    }

    /// Argument `index` as the C string Lua holds (for C code that keeps the pointer during the call); NULL when it
    /// is not a string or a number.
    pub fn text_c(&self, index: i32) -> CText {
        // SAFETY: as number; NULL for a length pointer is allowed by lua_tolstring.
        CText::from_c(unsafe { bridge::x4c_lua_tolstring(self.state, index, core::ptr::null_mut()) })
    }

    /// The runtime offered lua_touserdata (it is optional: C checks `p_lua_touserdata`).
    pub fn has_userdata() -> bool {
        // SAFETY: a plain getter.
        unsafe { bridge::x4c_lua_has_touserdata() != 0 }
    }

    /// Argument `index` as a userdata's address (lua_touserdata); NULL when it is none or the runtime lacks it.
    pub fn userdata(&self, index: i32) -> crate::Address {
        // SAFETY: as number.
        crate::Address::new(unsafe { bridge::x4c_lua_touserdata(self.state, index) } as usize)
    }

    /// lua_pushnumber
    pub fn push_number(&mut self, value: f64) {
        // SAFETY: as number.
        unsafe { bridge::x4c_lua_pushnumber(self.state, value) }
    }

    /// C's `p_lua_pushnumber(L, ok)` of a condition: 1 or 0.
    pub fn push_flag(&mut self, condition: bool) {
        self.push_number(f64::from(u8::from(condition)));
    }

    /// lua_pushnil
    pub fn push_nil(&mut self) {
        // SAFETY: as number.
        unsafe { bridge::x4c_lua_pushnil(self.state) }
    }

    /// lua_pushlstring of our bytes.
    pub fn push_text(&mut self, text: &[u8]) {
        // SAFETY: as number; Lua copies the bytes.
        unsafe { bridge::x4c_lua_pushlstring(self.state, text.as_ptr().cast::<c_char>(), text.len()) }
    }

    /// lua_createtable
    pub fn new_table(&mut self, array: i32, hash: i32) {
        // SAFETY: as number.
        unsafe { bridge::x4c_lua_createtable(self.state, array, hash) }
    }

    /// lua_setfield
    pub fn set_field(&mut self, index: i32, key: &CStr) {
        // SAFETY: as number; the key is a NUL-terminated string Lua copies.
        unsafe { bridge::x4c_lua_setfield(self.state, index, key.as_ptr()) }
    }

    /// The runtime offered lua_rawseti (it is optional: C checks `p_lua_rawseti`).
    pub fn has_set_index() -> bool {
        // SAFETY: a plain getter.
        unsafe { bridge::x4c_lua_has_rawseti() != 0 }
    }

    /// lua_rawseti; only after `has_set_index()` answered true, as C checks first.
    pub fn set_index(&mut self, index: i32, n: i32) {
        if !Self::has_set_index() {
            return;
        }
        // SAFETY: as number; the function exists (checked above).
        unsafe { bridge::x4c_lua_rawseti(self.state, index, n) }
    }

    /// A status method's whole body: `out[0] = 0`, build the row with `build` (which answers what the C status
    /// function answered: `row.end()` or another end), then srow_done, then push the row or nil. As C's
    /// `int n = srow_done(name, out, sizeof(out), status(out, sizeof(out))); n ? pushlstring : pushnil`.
    pub fn push_status_row(
        &mut self,
        name: &CStr,
        out: &mut [u8],
        build: impl FnOnce(&mut Row<'_>) -> c_int,
    ) {
        if out.is_empty() {
            self.push_nil();
            return;
        }
        let n = Self::status_done(name, out, build);
        if n != 0 {
            self.push_text(&out[..n as usize]);
        } else {
            self.push_nil();
        }
    }

    /// As push_status_row, but the C status methods that push text always: `lua_pushlstring(L, out, n > 0 ? n :
    /// 0)` (an empty string where push_status_row pushes nil).
    pub fn push_status_text(
        &mut self,
        name: &CStr,
        out: &mut [u8],
        build: impl FnOnce(&mut Row<'_>) -> c_int,
    ) {
        if out.is_empty() {
            self.push_text(&[]);
            return;
        }
        let n = Self::status_done(name, out, build).max(0) as usize;
        self.push_text(&out[..n.min(out.len())]);
    }

    /// `out[0] = 0`, the row built, then srow_done's answer (the row's length or 0).
    fn status_done(name: &CStr, out: &mut [u8], build: impl FnOnce(&mut Row<'_>) -> c_int) -> c_int {
        out[0] = 0;
        let answer = {
            let mut row = Row::begin(out);
            build(&mut row)
        };
        // SAFETY: the C function reads the name and reads/writes `out` within its capacity.
        unsafe { bridge::x4c_srow_done(name.as_ptr(), out.as_mut_ptr().cast::<c_char>(), out.len(), answer) }
    }
}
