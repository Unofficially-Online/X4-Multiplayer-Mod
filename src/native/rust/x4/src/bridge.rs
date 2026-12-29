//! The C gate's side of the boundary (src/native/engine/x4/rust_bridge.h, compiled with -DX4_RUST_BRIDGE).
//!
//! The C unit keeps the one implementation of every gate-wide policy: the guarded read with its fast-read switch,
//! counters and original-byte view; the RVA map of the running X4 build; the pin check with its cache; the stack
//! walk through the gate's stubs; the gate's tick and threads. Rust calls these thin external wrappers and never
//! re-implements them.
use core::ffi::{c_char, c_int, c_void};

use crate::c::CVar;

unsafe extern "C" {
    pub(crate) fn x4c_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int;
    pub(crate) fn x4c_virtual_alloc(
        address: *mut c_void,
        size: usize,
        kind: u32,
        protect: u32,
    ) -> *mut c_void;
    pub(crate) fn x4c_virtual_free(address: *mut c_void, size: usize, kind: u32) -> c_int;
    pub(crate) fn x4c_malloc(size: usize) -> *mut c_void;
    pub(crate) fn x4c_realloc(block: *mut c_void, size: usize) -> *mut c_void;
    pub(crate) fn x4c_free(block: *mut c_void);
    pub(crate) fn x4c_rva(rva: usize) -> usize;
    pub(crate) fn x4c_rva900(rva: usize) -> usize;
    pub(crate) fn x4c_rva_mapped(rva: usize) -> c_int;
    pub(crate) fn x4c_image() -> *mut u8;
    pub(crate) fn x4c_rva900_in_image(pointer: u64, end900: u32) -> u64;
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn x4c_cprot_enter();
    pub(crate) fn x4c_cprot_try_enter() -> c_int;
    pub(crate) fn x4c_cprot_leave();
    pub(crate) fn x4c_expect(rva900: usize, expected: *const u8, length: usize) -> *const u8;
    pub(crate) fn x4c_hash_ok(data: *const c_void, length: u32, expected: *const c_char) -> c_int;
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn x4c_call_locked(
        lock: *mut c_void,
        body: extern "C" fn(*mut c_void) -> c_int,
        context: *mut c_void,
    ) -> c_int;
    pub(crate) fn x4c_unwind_capture(skip: u32, capacity: u32, frames: *mut *mut c_void) -> u16;
    pub(crate) fn x4c_try(
        guard: *mut crate::guard::CGuard,
        body: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) -> c_int;
    pub(crate) fn x4c_try_finally(
        body: extern "C" fn(*mut c_void),
        cleanup: extern "C" fn(*mut c_void),
        context: *mut c_void,
    );
    pub(crate) fn x4c_try_finally_flow(
        body: extern "C" fn(*mut c_void),
        cleanup: extern "C" fn(*mut c_void, c_int),
        context: *mut c_void,
    );
    pub(crate) fn x4c_row_widest() -> c_int;
    pub(crate) fn x4c_format_f64(out: *mut c_char, room: usize, format: *const c_char, value: f64) -> c_int;
    pub(crate) fn x4c_format_f64_precision(
        out: *mut c_char,
        room: usize,
        format: *const c_char,
        precision: c_int,
        value: f64,
    ) -> c_int;
    pub(crate) fn x4c_format_u32(out: *mut c_char, room: usize, format: *const c_char, value: u32) -> c_int;
    pub(crate) fn x4c_format_i32(out: *mut c_char, room: usize, format: *const c_char, value: i32) -> c_int;
    pub(crate) fn x4c_format_u64(out: *mut c_char, room: usize, format: *const c_char, value: u64) -> c_int;
    pub(crate) fn x4c_format_i64(out: *mut c_char, room: usize, format: *const c_char, value: i64) -> c_int;
    pub(crate) fn x4c_format_text(
        out: *mut c_char,
        room: usize,
        format: *const c_char,
        text: *const c_char,
    ) -> c_int;
    pub(crate) fn x4c_format_text_precision(
        out: *mut c_char,
        room: usize,
        format: *const c_char,
        precision: c_int,
        text: *const c_char,
    ) -> c_int;
    pub(crate) fn x4c_srow_done(name: *const c_char, out: *mut c_char, capacity: usize, n: c_int) -> c_int;
    pub(crate) fn x4c_lua_tonumber(lua: *mut c_void, index: c_int) -> f64;
    pub(crate) fn x4c_lua_tolstring(lua: *mut c_void, index: c_int, length: *mut usize) -> *const c_char;
    pub(crate) fn x4c_lua_touserdata(lua: *mut c_void, index: c_int) -> *mut c_void;
    pub(crate) fn x4c_lua_has_touserdata() -> c_int;
    pub(crate) fn x4c_lua_pushnumber(lua: *mut c_void, value: f64);
    pub(crate) fn x4c_lua_pushnil(lua: *mut c_void);
    pub(crate) fn x4c_lua_pushlstring(lua: *mut c_void, text: *const c_char, length: usize);
    pub(crate) fn x4c_lua_createtable(lua: *mut c_void, array: c_int, hash: c_int);
    pub(crate) fn x4c_lua_setfield(lua: *mut c_void, index: c_int, key: *const c_char);
    pub(crate) fn x4c_lua_has_rawseti() -> c_int;
    pub(crate) fn x4c_lua_rawseti(lua: *mut c_void, index: c_int, n: c_int);
    pub(crate) fn x4c_require(
        needs: *const *const crate::facts::Function,
        count: u32,
        copy: *mut u8,
        capacity: usize,
    ) -> c_int;
    safe fn x4c_gate_tick_at() -> *mut u64;
    safe fn x4c_gate_active_at() -> *mut u32;
    safe fn x4c_gate_boot_mode_at() -> *mut c_int;
    safe fn x4c_gate_boot_phase_at() -> *mut c_int;
    safe fn x4c_gate_ui_thread_at() -> *mut u32;
    safe fn x4c_gate_hud_thread_at() -> *mut u32;
    safe fn x4c_fight_guns() -> *mut c_void;
    safe fn x4c_accept_ui() -> c_int;
    safe fn x4c_tls_index() -> u32;
    fn x4c_copy_guarded(dest: *mut c_void, source: *const c_void, n: usize) -> c_int;
}

/// C's `stats.issued`, read in place.
static TICK: CVar<u64> = CVar::new(x4c_gate_tick_at);
/// C's `stats.active`, read in place.
static ACTIVE: CVar<u32> = CVar::new(x4c_gate_active_at);
/// C's `boot_mode`, read in place.
static BOOT_MODE: CVar<c_int> = CVar::new(x4c_gate_boot_mode_at);
/// C's `boot_phase`, read in place.
static BOOT_PHASE: CVar<c_int> = CVar::new(x4c_gate_boot_phase_at);
/// C's `ui_thread`, read in place.
static UI_THREAD: CVar<u32> = CVar::new(x4c_gate_ui_thread_at);
/// C's `hud_thread` (core/gate/hud_thread.h), read and written in place.
static HUD_THREAD: CVar<u32> = CVar::new(x4c_gate_hud_thread_at);

/// The gate's tick: the last admitted frame (`stats.issued`).
#[inline(always)]
pub fn tick() -> u64 {
    TICK.get()
}

/// The gate runs a session (`stats.active`).
#[inline(always)]
pub fn active() -> u32 {
    ACTIVE.get()
}

/// The gate's boot mode (`boot_mode`): loading a snapshot.
#[inline(always)]
pub fn boot_mode() -> c_int {
    BOOT_MODE.get()
}

/// The boot phase (`boot_phase`); 3 = the session's frames are admitted.
#[inline(always)]
pub fn boot_phase() -> c_int {
    BOOT_PHASE.get()
}

/// X4's frame thread, the MoveWorker (`ui_thread`).
#[inline(always)]
pub fn ui_thread() -> u32 {
    UI_THREAD.get()
}

/// The HUD helper's ID while X4's UI move runs on it, else 0 (`hud_thread`).
#[inline(always)]
pub fn hud_thread() -> u32 {
    HUD_THREAD.get()
}

/// Lend the UI move to the thread `id`, or take it back (0).
pub fn set_hud_thread(id: u32) {
    HUD_THREAD.set(id);
}

/// Where C's hooks look for perf::fight_guns (core/gate/fight_guns.h): the struct's address.
pub fn fight_guns() -> *mut c_void {
    x4c_fight_guns()
}

/// Write `ui_thread` (gate::lend_frame_thread).
pub(crate) fn set_ui_thread(id: u32) {
    UI_THREAD.set(id);
}

/// Loading evaluations are not compared: rows start with the first admitted frame.
#[inline(always)]
pub fn loading() -> bool {
    boot_mode() != 0 && boot_phase() != 3
}

/// C's `accept_ui()` itself (the frame thread's adoption while a snapshot's first frames run).
#[cold]
#[inline(never)]
pub fn accept_ui() -> c_int {
    x4c_accept_ui()
}

/// The gate's TLS index (C's `_tls_index`).
#[cold]
#[inline(never)]
pub fn tls_index() -> u32 {
    x4c_tls_index()
}

/// C's guarded plain copy (x4c_copy_guarded): `source`'s bytes into `dest` under an access-violation __try.
#[inline]
pub fn copy_guarded(dest: &mut [u8], source: crate::Address) -> bool {
    if crate::guard_small::mode_for(source.as_c().cast_const(), dest.len()) == 2 {
        // SAFETY: dest is a live slice; mode_for allowed the read.
        return unsafe {
            crate::guard_small::copy(dest.as_mut_ptr(), source.as_c().cast_const(), dest.len())
        };
    }
    // SAFETY: dest is a live slice of ours; a fault reading source is taken by the C function's __except.
    unsafe { x4c_copy_guarded(dest.as_mut_ptr().cast(), source.as_c().cast_const().cast(), dest.len()) != 0 }
}
