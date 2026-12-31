//! What the C unit sees of player colours while C code still reads it (tools/dev/rust_shell.py), and the module's
//! C neighbours: pilot_native's image base, pilot_slots' near page, the C-owned page and Lua API (c_shared.h,
//! c_kept.h), hud_boxes, the CRT's number parse, the status registry.
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::{anark, ffi, map_palette, universe_map_behavior as map};
use x4::facts::Function;
use x4::hook::Code;
use x4::lua::LuaState;
use x4::patch::CodePage;
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{
    CHUNK_BYTES, CODES, ELAPSED_HEAD, ELAPSED_STUB, ELAPSED_TRAMPOLINE, ICON_HEAD, ICON_STUB,
    ICON_TRAMPOLINE, LUA_TNUMBER, LUA_TTABLE, LuaDebug, MAX_OBJECTS, PAGE_BYTES, PAGE_USED, RELATION_HEAD,
    RELATION_STUB, RELATION_TRAMPOLINE, Relation, STATUS_BASE,
};
use super::{
    codes_find, environment_verify, hooks_install, hooks_restore, icons_resolve, lua_export, patched_filter,
    pins_verify, relations_resolve, set_decode, status_write,
};

/// The Lua status method's buffer (`char out[320]`).
pub const STATUS_BYTES: usize = 320;
/// `lea rdx,[rip+rel32]`: getElapsedTime's registration hands over the function.
pub const LEA_RDX: [u8; 3] = [0x48, 0x8d, 0x15];
/// `lea r8,[rip+rel32]`: the registration hands over the name.
pub const LEA_R8: [u8; 3] = [0x4c, 0x8d, 0x05];

/// X4's relation answer as the hook replaces it (pcol_rel4_fn): (out, component, connection) -> out.
pub type RelationAnswer = extern "C" fn(*mut Relation, u64, *const c_char) -> *mut Relation;
/// getElapsedTime as the hook replaces it (pcol_cfn): a lua_CFunction.
pub type ElapsedTime = extern "C" fn(*mut lua_State) -> c_int;
/// X4's icon colour as the hook replaces it (pcol_map_fn): (behavior, out, object, palette) -> X4's answer.
pub type IconColour = extern "C" fn(*mut c_void, *mut u64, *mut u8, *const u8) -> u64;

/// pilot_native's base of X4's image (or a C test's stand-in): where every RVA of this module is read and written.
pub fn image_base() -> Address {
    pnat_base()
}

/// The near page (pcol_page, C-owned: tests set and free it), None before the first arming.
pub fn page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(page_c().as_c())
}

/// Keeps `page` as the near page (C's `pcol_page = ...`).
pub fn page_set(page: Option<CodePage<PAGE_BYTES>>) {
    page_c_set(Address::new(page.map_or(0, |page| page.as_c() as usize)));
}

/// A page within rel32 of X4's code from pilot_slots (pslot_alloc_page), None when there is none.
pub fn page_alloc() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(alloc_page().as_c())
}

/// C's hash_ok(X4B(base, pin's RVA), pin's size, pin's SHA): the pinned bytes in the image at `base`.
pub fn pin_holds_in(base: Address, pin: &'static Function) -> bool {
    x4::mem::hash_ok_at(image::address_in(base, pin.rva).as_c(), pin.size, pin.sha())
}

/// The relation answer's first N bytes as X4 has them (pcol_rel4_head, the C tests' copy).
pub fn relation_head<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| relation_head_byte(i as c_uint))
}

/// getElapsedTime's first N bytes as X4 has them (pcol_elapsed_head).
pub fn elapsed_head<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| elapsed_head_byte(i as c_uint))
}

/// The icon colour's first N bytes as X4 has them (pcol_map_head).
pub fn icon_head<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| icon_head_byte(i as c_uint))
}

/// strtoull(text + at, &end, 10) on a NUL-ended `text`: the value and the offset where it stopped.
pub fn decimal_at(text: &[u8], at: usize) -> (u64, usize) {
    let start = CText::from_c(text.as_ptr().wrapping_add(at).cast::<c_char>());
    let mut end = start;
    let value = decimal_parse(start, &mut end);
    (value, at + (end.as_ptr() as usize - start.as_ptr() as usize))
}

/// strtoul(text + at, &end, 16) on a NUL-ended `text`: the value (C's unsigned long) and where it stopped.
pub fn hex_at(text: &[u8], at: usize) -> (c_ulong, usize) {
    let start = CText::from_c(text.as_ptr().wrapping_add(at).cast::<c_char>());
    let mut end = start;
    let value = hex_parse(start, &mut end);
    (value, at + (end.as_ptr() as usize - start.as_ptr() as usize))
}

/// The byte offset of `at` from `source` (C's `at - s`; `at` lies in the copy).
pub fn index_in(source: Address, at: Address) -> usize {
    at.value() - source.value()
}

/// The faction text the relation hook answers: the state's own "" (pcol_no_faction; tests compare its address).
pub fn no_faction() -> CText {
    CText::from_c(STATE.no_faction.as_ptr().cast::<c_char>())
}

/// The marker our chunk leaves in an environment (PCOL_MARKER).
pub fn marker() -> CText {
    marker_text()
}

/// luaL_loadbuffer of our chunk under its chunk name (C's call with pcol_chunk and pcol_chunk_size).
pub fn chunk_load(state: Opaque) -> c_int {
    let chunk = STATE.chunk.as_ptr().cast::<c_char>().cast_const();
    lua_loadbuffer(state, chunk, STATE.chunk_size.get(), CText::of(c"=x4lan_player_colours"))
}

/// The error message on top of Lua's stack and its length (C: tolstring when resolved, else NULL and 0).
pub fn lua_message<'a>(state: Opaque) -> (Option<&'a [u8]>, usize) {
    let mut length = 0usize;
    if lua_tolstring_ready() == 0 {
        return (None, 0);
    }
    let text = lua_tolstring(state, -1, &mut length);
    (cstr_bounded(text.as_ptr(), length.min(super::types::ERROR_KEPT)), length)
}

/// The Lua status method's text: `out[0] = 0`, the row, srow_done; the length kept, 0 when none.
pub fn status_done(out: &mut [u8; STATUS_BYTES]) -> usize {
    out[0] = 0;
    let pointer = out.as_mut_ptr().cast::<c_char>();
    let answer = row(pointer, STATUS_BYTES, status_write::status);
    let n = srow_done(CText::of(c"player_colours_status"), pointer, STATUS_BYTES, answer);
    usize::try_from(n).unwrap_or(0)
}

/// The page's byte at `offset` as code (a trampoline), for the hook's call of X4's own.
fn trampoline(offset: u32) -> Address {
    page().expect("pcol_page").address_at(offset).expect("pcol_page trampoline")
}

/// X4's relation answer: a C test's stand-in, else the trampoline.
fn relation_original() -> RelationAnswer {
    STATE.relation_original.get().unwrap_or_else(|| {
        trampoline(RELATION_TRAMPOLINE).as_c_fn::<RelationAnswer>().expect("pcol_page trampoline")
    })
}

/// X4's getElapsedTime: a C test's stand-in, else the trampoline.
fn elapsed_original() -> ElapsedTime {
    STATE.elapsed_original.get().unwrap_or_else(|| {
        trampoline(ELAPSED_TRAMPOLINE).as_c_fn::<ElapsedTime>().expect("pcol_page trampoline")
    })
}

/// X4's icon colour: a C test's stand-in, else the trampoline.
fn icon_original() -> IconColour {
    STATE
        .icon_original
        .get()
        .unwrap_or_else(|| trampoline(ICON_TRAMPOLINE).as_c_fn::<IconColour>().expect("pcol_page trampoline"))
}

/// The relation hook under its C name: the code the page's stub jumps to.
pub fn relation_hook_code() -> Code {
    Code::of::<RelationAnswer>(c_functions::pcol_rel4_hook)
}

/// The getElapsedTime hook under its C name.
pub fn elapsed_hook_code() -> Code {
    Code::of::<ElapsedTime>(c_functions::pcol_elapsed_hook)
}

/// The icon colour hook under its C name.
pub fn icon_hook_code() -> Code {
    Code::of::<IconColour>(c_functions::pcol_map_hook)
}

x4::c_api! {
    module "players/player_colours" prefix x4pcol;
    state {
        pcol_armed: c_int = STATE.armed;
        pcol_rel4_installed: c_int = STATE.relation_installed;
        pcol_elapsed_installed: c_int = STATE.elapsed_installed;
        pcol_map_installed: c_int = STATE.icon_installed;
        pcol_hud_refused: c_int = STATE.hud_refused;
        pcol_count: Volatile<c_long> = STATE.count;
        pcol_rgb: [u32; 25] = STATE.rgb;
        pcol_chunk_size: usize = STATE.chunk_size;
        pcol_hud_ok: Volatile<c_long> = STATE.hud_ok;
        pcol_sets: Volatile<i64> = STATE.sets;
        pcol_checks: Volatile<i64> = STATE.checks;
        pcol_injected: Volatile<i64> = STATE.injected;
        pcol_inject_failed: Volatile<i64> = STATE.inject_failed;
        pcol_rel_hits: Volatile<i64> = STATE.relation_hits;
        pcol_rel_held: Volatile<i64> = STATE.relation_held;
        pcol_map_hits: Volatile<i64> = STATE.icon_hits;
        pcol_map_kept: Volatile<i64> = STATE.icon_kept;
        pcol_why: CText = STATE.why;
        pcol_error: [c_char; 96] = STATE.error;
        pcol_no_faction: [c_char; 1] = STATE.no_faction;
        pcol_rel4_original: Option<extern "C" fn(*mut Relation, u64, *const c_char) -> *mut Relation> =
            STATE.relation_original;
        pcol_elapsed_original: Option<extern "C" fn(*mut lua_State) -> c_int> = STATE.elapsed_original;
        pcol_map_original: Option<extern "C" fn(*mut c_void, *mut u64, *mut u8, *const u8) -> u64> =
            STATE.icon_original;
    }
    functions {
        fn pcol_code_of(id: u64) -> c_uint = codes_find::code_of(id);
        fn pcol_set_text(text: *const c_char) -> c_int = {
            match cstr_bounded(text, usize::MAX) {
                Some(text) => flag(set_decode::set_text(text)),
                None => 0,
            }
        };
        fn pcol_configure(chunk: *const c_char, size: usize, colours: *const c_char) -> c_int = {
            let chunk = if chunk.is_null() || size == 0 || size >= CHUNK_BYTES {
                None
            } else {
                Some(refer_slice(chunk.cast::<u8>(), size))
            };
            flag(set_decode::configure(chunk, cstr_bounded(colours, usize::MAX)))
        };
        #[hook] fn pcol_rel4_hook(out: *mut Relation, component: u64, connection: *const c_char) -> *mut Relation = {
            let answer = relation_original()(out, component, connection);
            relations_resolve::relation_rewrite(refer(out), component);
            answer
        };
        #[hook] fn pcol_elapsed_hook(state: *mut lua_State) -> c_int = {
            environment_verify::elapsed_note(Opaque::of_value(state as usize));
            elapsed_original()(state)
        };
        #[hook] fn pcol_map_hook(behavior: *mut c_void, out: *mut u64, object: *mut u8, palette: *const u8) -> u64 = {
            let answer = icon_original()(behavior, out, object, palette);
            icons_resolve::icon_recolour(
                Address::new(out as usize),
                Address::new(object as usize),
                Address::new(palette as usize),
            );
            answer
        };
        fn pcol_pins() -> c_int = flag(pins_verify::pins());
        fn pcol_arm() -> c_int = flag(hooks_install::arm());
        fn pcol_restore() = hooks_restore::restore();
        fn pcol_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(patched_filter::overlaps(Address::new(source as usize), bytes));
        fn pcol_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) = {
            if !image_base().is_null() {
                patched_filter::unpatched_write(Address::new(source as usize), slice_mut(copy.cast::<u8>(), bytes));
            }
        };
        fn pcol_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_player_colours = lua_export::player_colours;
        lua_player_colours_set = lua_export::player_colours_set;
        lua_player_colours_status = lua_export::player_colours_status;
        lua_ui_function_env = lua_export::ui_function_env;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn alloc_page() -> Address = "pslot_alloc_page()";
        fn page_c() -> Address = "pcol_page";
        fn page_c_set(page: Address) = "(void)(pcol_page = page)";
        fn relation_head_byte(i: c_uint) -> u8 = "pcol_rel4_head[i]";
        fn elapsed_head_byte(i: c_uint) -> u8 = "pcol_elapsed_head[i]";
        fn icon_head_byte(i: c_uint) -> u8 = "pcol_map_head[i]";
        fn marker_text() -> CText = "PCOL_MARKER";
        fn decimal_parse(text: CText, end: &mut CText) -> u64 = "strtoull(text, (char **)end, 10)";
        fn hex_parse(text: CText, end: &mut CText) -> c_ulong = "strtoul(text, (char **)end, 16)";
        fn srow_done(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> u32 = "ui_thread";
        fn hud_boxes_note(state: Opaque) = "hbox_note(state)";
        fn hud_boxes_restore() = "hbox_restore()";
        fn lua_api_resolve() -> c_int = "pcol_lua_api()";
        fn lua_api_ready() -> c_int = "pcol_lua.gettop != NULL";
        fn lua_tolstring_ready() -> c_int = "pcol_lua.tolstring != NULL";
        fn lua_gettop(state: Opaque) -> c_int = "pcol_lua.gettop(state)";
        fn lua_settop(state: Opaque, index: c_int) = "pcol_lua.settop(state, index)";
        fn lua_getstack(state: Opaque, level: c_int, record: &mut LuaDebug) -> c_int =
            "pcol_lua.getstack(state, level, record)";
        fn lua_getinfo(state: Opaque, what: CText, record: &mut LuaDebug) -> c_int =
            "pcol_lua.getinfo(state, what, record)";
        fn lua_getfenv(state: Opaque, index: c_int) = "pcol_lua.getfenv(state, index)";
        fn push_function_env(state: LuaState) -> c_int =
            "({ const int function_ = pcol_lua_api() && pcol_lua.type(state, 1) == PCOL_LUA_TFUNCTION; if (function_) { pcol_lua.getfenv(state, 1); } function_; })";
        fn lua_setfenv(state: Opaque, index: c_int) -> c_int = "pcol_lua.setfenv(state, index)";
        fn lua_getfield(state: Opaque, index: c_int, key: CText) = "pcol_lua.getfield(state, index, key)";
        fn lua_type(state: Opaque, index: c_int) -> c_int = "pcol_lua.type(state, index)";
        fn lua_pushvalue(state: Opaque, index: c_int) = "pcol_lua.pushvalue(state, index)";
        fn lua_rawgeti(state: Opaque, index: c_int, n: c_int) = "pcol_lua.rawgeti(state, index, n)";
        fn lua_loadbuffer(state: Opaque, chunk: *const c_char, size: usize, name: CText) -> c_int =
            "pcol_lua.loadbuffer(state, chunk, size, name)";
        fn lua_pcall(state: Opaque, arguments: c_int, results: c_int, handler: c_int) -> c_int =
            "pcol_lua.pcall(state, arguments, results, handler)";
        fn lua_tolstring(state: Opaque, index: c_int, length: &mut usize) -> CText =
            "pcol_lua.tolstring(state, index, length)";
    }
    constants {
        PCOL_REL4 = pins_verify::RELATION_ENTRY;
        PCOL_REL4_SIZE = ffi::proposed::pin::GET_RELATION_STATUS4_START.size;
        PCOL_REL4_HEAD = RELATION_HEAD;
        PCOL_ELAPSED = pins_verify::ELAPSED_ENTRY;
        PCOL_ELAPSED_SIZE = anark::proposed::pin::GET_ELAPSED_TIME_START.size;
        PCOL_ELAPSED_HEAD = ELAPSED_HEAD;
        PCOL_ELAPSED_REG = anark::proposed::GET_ELAPSED_TIME_REGISTRATION;
        PCOL_ELAPSED_NAME_REG = anark::proposed::GET_ELAPSED_TIME_NAME_REGISTRATION;
        PCOL_MAP = pins_verify::ICON_ENTRY;
        PCOL_MAP_HEAD = ICON_HEAD;
        PCOL_MAP_RELATIONS = map::proposed::pin::ICON_COLOUR_RELATION_COLOURS.rva;
        PCOL_MAP_RELATIONS_SIZE = map::proposed::pin::ICON_COLOUR_RELATION_COLOURS.size;
        PCOL_PALETTE_FIRST = map_palette::proposed::RELATION_FIRST;
        PCOL_PALETTE_LAST = map_palette::proposed::RELATION_LAST;
        PCOL_REL4_STUB = RELATION_STUB;
        PCOL_REL4_TRAMPOLINE = RELATION_TRAMPOLINE;
        PCOL_ELAPSED_STUB = ELAPSED_STUB;
        PCOL_ELAPSED_TRAMPOLINE = ELAPSED_TRAMPOLINE;
        PCOL_MAP_STUB = ICON_STUB;
        PCOL_MAP_TRAMPOLINE = ICON_TRAMPOLINE;
        PCOL_PAGE_USED = PAGE_USED;
        PCOL_MAX = MAX_OBJECTS;
        PCOL_CODES = CODES;
        PCOL_STATUS_BASE = STATUS_BASE;
        PCOL_CHUNK_MAX = CHUNK_BYTES;
        PCOL_LUA_TNUMBER = LUA_TNUMBER;
        PCOL_LUA_TTABLE = LUA_TTABLE;
        PVIEW_PAGE = PAGE_BYTES;
    }
    layouts {
        type pcol_relation = Relation { status: status, value: value, led: led, boosted: boosted, faction: faction };
        type pcol_debug = LuaDebug { event: event, name: name, namewhat: namewhat, what: what, source: source,
            currentline: currentline, nups: nups, linedefined: linedefined, lastlinedefined: lastlinedefined,
            short_src: short_src, i_ci: i_ci, spare: spare };
    }
    c_includes {
        // Kept C part: the Lua API's resolution by name (GetProcAddress; CORE-REQUESTS.md "player_colours").
        "players/player_colours/c_kept.h";
    }
}
