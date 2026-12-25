//! Putting the stubs in X4's way, once, on the UI thread before the snapshot load:
//! - every export in X4's export table (what LuaJIT's FFI binds) points at its stub;
//! - X4's imports of `lua_pushcclosure`, `luaL_register` and `lua_setfield` point at ours, so each Lua C function X4
//!   registers is handed to Lua as its stub, under the name X4 gives it;
//! - X4's import of `EnterCriticalSection` (modes 1 and 3: `controller`).
//!
//! Nothing of X4's code is changed. The userdata view's export stays its own.
use core::ffi::{CStr, c_int};
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::hook::Code;
use x4::lua::{self, LuaState};
use x4::patch::{CodeRegion, swap_entry};
use x4::state::CText;
use x4::wall::{self, Decide};
use x4::{Address, Global, image};

use super::asks::{ASKS, LATER, LOCAL, LUA_ASKS, LUA_LOCAL};
use super::controller::{self, Enter};
use super::lua_answers;
use super::table::{self, ALL, FUNCTIONS};

/// `lua_pushcclosure`.
type PushClosure = extern "C" fn(LuaState, Address, c_int);
/// `lua_setfield`.
type SetField = extern "C" fn(LuaState, c_int, Address);
/// `lua_close`.
type Close = extern "C" fn(LuaState);
/// `luaL_register`: the library's name, then its list of (name, function) ended by a NULL name.
type Register = extern "C" fn(LuaState, Address, Address);

/// The stage the last `install` reached.
static STAGE: Global<&str> = Global::new("off");
/// The region of the stubs, made once and never freed (Lua holds addresses in it).
static REGION: Global<Option<CodeRegion>> = Global::new(None);
/// X4's export table (AddressOfFunctions).
static EXPORT_TABLE: AtomicUsize = AtomicUsize::new(0);
/// Per export number: its place in that table.
static EXPORT_SLOT: [AtomicU32; table::EXPORTS] = [const { AtomicU32::new(0) }; table::EXPORTS];
/// The imports: X4's slot and the function X4 had there.
static IMPORTS: [(AtomicUsize, AtomicUsize); 5] = [const { (AtomicUsize::new(0), AtomicUsize::new(0)) }; 5];
/// The Lua C function pushed last without a name yet (its number + 1), 0 none.
static UNNAMED: AtomicU32 = AtomicU32::new(0);

/// `lua_pushcclosure`'s place in `IMPORTS`.
const PUSH: usize = 0;
/// `lua_setfield`'s.
const FIELD: usize = 1;
/// `luaL_register`'s.
const REGISTER: usize = 2;
/// `lua_close`'s.
const CLOSE: usize = 3;
/// `EnterCriticalSection`'s.
const ENTER: usize = 4;
/// X4's Lua runtime in the import table, lower case.
const RUNTIME: &[u8] = b"lua51_64.dll";
/// Windows' library with the locks.
const KERNEL: &[u8] = b"kernel32.dll";
/// Verify: `controller` keeps the callers.
static WATCHED: AtomicBool = AtomicBool::new(false);
/// The userdata view's own export (session/userdata).
const USER_DATA: &CStr = c"SetUserData";

/// The stage reached (`armed` = everything in place).
pub(super) fn stage() -> &'static str {
    STAGE.get()
}

/// Stop at `stage`.
fn refuse(stage: &'static str) -> bool {
    STAGE.set(stage);
    false
}

// ---- X4's headers in memory ----

/// Offset of the PE header's offset.
const E_LFANEW: usize = 0x3c;
/// The optional header after the PE header's start.
const OPTIONAL: usize = 24;
/// SizeOfImage in the optional header.
const IMAGE_SIZE: usize = OPTIONAL + 56;
/// The export directory's RVA.
const EXPORT_DIRECTORY: usize = OPTIONAL + 112;
/// The import directory's RVA.
const IMPORT_DIRECTORY: usize = OPTIONAL + 120;
/// Bytes of one import descriptor.
const DESCRIPTOR: usize = 20;
/// Room for a Lua function's name while comparing.
const NAME: usize = 24;

/// The PE header of the image at `base`, None when there is none (Linux).
fn header(base: Address) -> Option<Address> {
    if base.is_null() || base.read::<u16>()? != u16::from_le_bytes(*b"MZ") {
        return None;
    }
    let pe = base.offset(base.offset(E_LFANEW).read::<u32>()? as usize);
    (pe.read::<u32>()? == u32::from_le_bytes(*b"PE\0\0")).then_some(pe)
}

/// The text at `at` is `want` (case ignored) and ends there.
fn text_is(at: Address, want: &[u8]) -> bool {
    let mut bytes = [0u8; NAME];
    let Some(here) = bytes.get_mut(..=want.len()) else { return false };
    at.read_into(here) && here[..want.len()].eq_ignore_ascii_case(want) && here[want.len()] == 0
}

/// X4's import slot of `name` from `runtime` (lower case).
fn import_slot(base: Address, pe: Address, runtime: &[u8], name: &CStr) -> Option<Address> {
    let mut descriptor = base.offset(pe.offset(IMPORT_DIRECTORY).read::<u32>()? as usize);
    loop {
        let [names, _, _, library, slots] = descriptor.read::<[u32; 5]>()?;
        if library == 0 {
            return None;
        }
        if names != 0 && text_is(base.offset(library as usize), runtime) {
            let mut i = 0;
            loop {
                let entry = base.offset(names as usize + 8 * i).read::<u64>()?;
                if entry == 0 {
                    break;
                }
                // by name (no ordinal bit): a 2-byte hint, then the name
                if entry >> 63 == 0 && text_is(base.offset(entry as usize + 2), name.to_bytes()) {
                    return Some(base.offset(slots as usize + 8 * i));
                }
                i += 1;
            }
        }
        descriptor = descriptor.offset(DESCRIPTOR);
    }
}

// ---- The Lua imports ----

/// Lua's own function behind import `which`.
fn original(which: usize) -> Address {
    Address::new(IMPORTS[which].1.load(Relaxed))
}

/// The stub of number `number`.
fn stub(number: u32) -> Option<Address> {
    REGION.get()?.address_at(wall::stub_at(number))
}

/// The stub of a Lua C function X4 registers, X4's own when the table is full.
fn through(function: Address) -> (Address, u32) {
    table::lua_number(function.value())
        .and_then(|number| Some((stub(number)?, number + 1)))
        .unwrap_or((function, 0))
}

/// X4 pushes a C function: its stub instead. One with upvalues is X4's wrapper around a function pushed just before,
/// which gets the name.
extern "C" fn push_closure(state: LuaState, function: Address, upvalues: c_int) {
    let mut push = function;
    if upvalues == 0 && !function.is_null() {
        let (stub, named) = through(function);
        push = stub;
        UNNAMED.store(named, Relaxed);
    }
    if let Some(lua) = original(PUSH).as_c_fn::<PushClosure>() {
        lua(state, push, upvalues);
    }
}

/// Lua C function `number` is called `name`: that says what the wall does with it.
fn name_it(number: u32, name: usize) {
    let text = CText::from_c(name as *const _);
    let is = |known: &&CStr| text.is(known);
    let class = if LUA_ASKS.iter().any(is) {
        table::ASK
    } else if LUA_LOCAL.iter().any(is) {
        table::LOCAL
    } else {
        table::WAIT
    };
    table::set_name(number, name, class);
}

/// X4 sets a field: the name of the function pushed before it.
extern "C" fn set_field(state: LuaState, index: c_int, key: Address) {
    let unnamed = UNNAMED.load(Relaxed);
    if unnamed != 0 {
        UNNAMED.store(0, Relaxed);
        if image::contains(key.as_c()) {
            name_it(unnamed - 1, key.value());
            lua_answers::opened(state);
        }
    }
    if let Some(lua) = original(FIELD).as_c_fn::<SetField>() {
        lua(state, index, key);
    }
}

/// Functions of one `luaL_register` list at most.
const LIST: usize = 96;

/// X4 registers a list of functions: the same list with their stubs.
extern "C" fn register(state: LuaState, library: Address, list: Address) {
    let Some(lua) = original(REGISTER).as_c_fn::<Register>() else { return };
    let mut ours = [[0u64; 2]; LIST + 1];
    let mut i = 0;
    while !list.is_null() {
        let [name, function] = list.offset(16 * i).load_plain::<[u64; 2]>();
        if name == 0 {
            // Lua copies names and functions during the call only
            return lua(state, library, Address::new(ours.as_ptr() as usize));
        }
        if i == LIST {
            break;
        }
        let (stub, named) = through(Address::new(function as usize));
        if named != 0 {
            name_it(named - 1, name as usize);
            lua_answers::opened(state);
        }
        ours[i] = [name, stub.value() as u64];
        i += 1;
    }
    lua(state, library, list);
}

/// X4 closes a Lua state.
extern "C" fn close(state: LuaState) {
    lua_answers::closed(state);
    if let Some(lua) = original(CLOSE).as_c_fn::<Close>() {
        lua(state);
    }
}

/// Point import `which` at `hook`; false when X4's slot is not found or does not hold Lua's function.
fn take_import(base: Address, pe: Address, which: usize, name: &CStr, hook: Code) -> bool {
    let (Some(slot), Some(function)) = (import_slot(base, pe, RUNTIME, name), lua::export(name)) else {
        return false;
    };
    IMPORTS[which].0.store(slot.value(), Relaxed);
    IMPORTS[which].1.store(function.value(), Release);
    swap_entry(slot, function, hook.address())
}

/// X4 takes a lock.
extern "C" fn enter(lock: Address) {
    controller::before(lock, WATCHED.load(Relaxed));
    if let Some(windows) = original(ENTER).as_c_fn::<Enter>() {
        windows(lock);
    }
}

/// Point X4's import of `EnterCriticalSection` at ours.
fn take_enter(base: Address, pe: Address) -> bool {
    let Some(slot) = import_slot(base, pe, KERNEL, c"EnterCriticalSection") else { return false };
    let Some(windows) = slot.read::<usize>().filter(|at| *at != 0) else { return false };
    IMPORTS[ENTER].0.store(slot.value(), Relaxed);
    IMPORTS[ENTER].1.store(windows, Release);
    swap_entry(slot, Address::new(windows), Code::of::<Enter>(enter).address())
}

// ---- The exports ----

/// What the wall does with the export called `name`.
fn class_of(name: CText) -> u16 {
    if let Some(at) = ASKS.iter().position(|ask| name.is(ask.name)) {
        return table::ASK + at as u16;
    }
    if LATER.iter().any(|later| name.is(later)) {
        return table::LATER;
    }
    if LOCAL.iter().any(|local| name.is(local)) { table::LOCAL } else { table::WAIT }
}

/// Every export that lies in X4's code gets a number; false when the table is malformed or full.
fn find_exports(base: Address, pe: Address, size: u32) -> Option<()> {
    let directory = base.offset(pe.offset(EXPORT_DIRECTORY).read::<u32>()? as usize);
    // NumberOfFunctions, NumberOfNames, AddressOfFunctions, AddressOfNames, AddressOfNameOrdinals
    let [functions_n, names_n, functions, names, ordinals] = directory.offset(20).read::<[u32; 5]>()?;
    EXPORT_TABLE.store(base.offset(functions as usize).value(), Relaxed);
    for i in 0..names_n as usize {
        let name = base.offset(base.offset(names as usize + 4 * i).read::<u32>()? as usize);
        let ordinal = u32::from(base.offset(ordinals as usize + 2 * i).read::<u16>()?);
        if ordinal >= functions_n {
            return None;
        }
        let rva = base.offset(functions as usize + 4 * ordinal as usize).read::<u32>()?;
        let ours = CText::from_c(name.value() as *const _);
        if rva == 0 || rva >= size || ours.is(USER_DATA) || !is_code(pe, rva) {
            continue;
        }
        let number = table::add_export(base.offset(rva as usize).value(), name.value())?;
        EXPORT_SLOT[number as usize].store(ordinal, Relaxed);
        FUNCTIONS[number as usize].class.store(class_of(ours), Relaxed);
    }
    Some(())
}

/// Bytes of one section header.
const SECTION: usize = 40;
/// IMAGE_SCN_MEM_EXECUTE.
const EXECUTE: u32 = 0x2000_0000;

/// `rva` lies in an executable section (a data export is a variable the FFI reads).
fn is_code(pe: Address, rva: u32) -> bool {
    let (Some(count), Some(optional)) = (pe.offset(6).read::<u16>(), pe.offset(20).read::<u16>()) else {
        return false;
    };
    (0..usize::from(count)).any(|i| {
        let section = pe.offset(OPTIONAL + usize::from(optional) + SECTION * i);
        // VirtualSize, VirtualAddress at 8; Characteristics at 36
        section.offset(8).read::<[u32; 2]>().is_some_and(|[bytes, start]| {
            rva >= start
                && rva - start < bytes
                && section.offset(36).read::<u32>().is_some_and(|flags| flags & EXECUTE != 0)
        })
    })
}

/// Export `number`'s table entry.
fn export_entry(number: usize) -> Address {
    Address::new(EXPORT_TABLE.load(Relaxed)).offset(4 * EXPORT_SLOT[number].load(Relaxed) as usize)
}

/// Export `number`'s stub and X4's function as RVAs.
fn export_values(base: Address, number: usize) -> Option<(u32, u32)> {
    let ours = stub(number as u32)?.value().wrapping_sub(base.value());
    Some((ours as u32, FUNCTIONS[number].target.load(Relaxed).wrapping_sub(base.value()) as u32))
}

// ---- All of it ----

/// The region with the head and every stub.
fn write_stubs(base: Address, size: usize) -> bool {
    let Some(common) = wall::common() else { return false };
    let bytes = wall::stub_at(ALL as u32);
    let Some(region) = CodeRegion::above(base, size, bytes) else { return false };
    REGION.set(Some(region));
    region.write(0xcc, |writer| {
        let mut head = [0u8; 14];
        head[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
        head[6..].copy_from_slice(&(common.address().value() as u64).to_le_bytes());
        writer.copy(0, &head) && (0..ALL as u32).all(|n| writer.copy(wall::stub_at(n), &wall::stub(n)))
    })
}

/// Everything in place, or nothing.
pub(super) fn install(decide: Decide, mode: u32) -> bool {
    let base = Address::new(image::base() as usize);
    let Some(pe) = header(base) else { return refuse("header") };
    let Some(size) = pe.offset(IMAGE_SIZE).read::<u32>() else { return refuse("header") };
    if find_exports(base, pe, size).is_none() {
        return refuse("exports");
    }
    wall::decide_with(decide);
    if !write_stubs(base, size as usize) {
        return refuse("stubs");
    }
    let imports = take_import(base, pe, PUSH, c"lua_pushcclosure", Code::of::<PushClosure>(push_closure))
        && take_import(base, pe, FIELD, c"lua_setfield", Code::of::<SetField>(set_field))
        && take_import(base, pe, REGISTER, c"luaL_register", Code::of::<Register>(register))
        && take_import(base, pe, CLOSE, c"lua_close", Code::of::<Close>(close))
        && (mode == 2 || take_enter(base, pe));
    WATCHED.store(mode == 1, Relaxed);
    if !imports {
        restore();
        return refuse("imports");
    }
    for number in 0..table::exports() as usize {
        let swapped = export_values(base, number)
            .is_some_and(|(ours, x4)| wall::swap_export(export_entry(number), x4, ours));
        if !swapped {
            restore();
            return refuse("export entry");
        }
    }
    STAGE.set("armed");
    true
}

/// X4's tables as they were; false when an entry does not hold ours any more.
pub(super) fn restore() -> bool {
    let base = Address::new(image::base() as usize);
    let mut ok = true;
    for number in 0..table::exports() as usize {
        let entry = export_entry(number);
        if let Some((ours, x4)) = export_values(base, number)
            && entry.read::<u32>() != Some(x4)
        {
            ok &= wall::swap_export(entry, ours, x4);
        }
    }
    let hooks = [
        Code::of::<PushClosure>(push_closure),
        Code::of::<SetField>(set_field),
        Code::of::<Register>(register),
        Code::of::<Close>(close),
        Code::of::<Enter>(enter),
    ];
    for ((slot, function), hook) in IMPORTS.iter().zip(hooks) {
        let (slot, function) = (Address::new(slot.load(Relaxed)), Address::new(function.load(Acquire)));
        if !slot.is_null() && slot.read::<usize>() == Some(hook.address().value()) {
            ok &= swap_entry(slot, hook.address(), function);
        }
    }
    STAGE.set(if ok { "restored" } else { "restore" });
    ok
}
