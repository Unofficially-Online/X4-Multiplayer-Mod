//! What the C unit sees of the UI trade family while C code still reads it (tools/dev/rust_shell.py), and what
//! the module asks of C: the exports' specs, the pins and the hooks' guard table entries (ui_trade/c_shared.h,
//! C-owned: the tests read and set them), the guard table walk and X4's g_PlayerFaction cell (ui_trade/c_kept.h),
//! the UI replay's wire and page, the neighbours' scopes, and X4's account functions (C tests fill fakes).
use core::ffi::{CStr, c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::ffi::slice;
use x4::guard;
use x4::patch::CodePage;
use x4::{Address, CText, Row, data, image};

use super::state::STATE;
use super::types::*;
use super::{
    account_write, events_apply, events_decode, events_encode, factions_read, hooks_install, hooks_restore,
    hooks_verify, lua_export, pins_verify, scope_write, stage_set, status_write,
};

/// C's uitrade_owner_fn: tests stand in for X4's owner of an object.
pub type OwnerOf = Option<extern "C" fn(*mut c_void) -> *mut c_void>;
/// C's uitrade_account_fn: tests stand in for X4's account a handle resolves to.
pub type AccountOf = Option<extern "C" fn(*mut c_void) -> *mut c_void>;
/// C's uitrade_new_account_fn: tests stand in for a constructed account (+8 = its handle).
pub type NewAccount = Option<extern "C" fn() -> *mut c_void>;

/// X4's own function through a trampoline: up to five integer or pointer arguments.
type Trampoline = extern "C" fn(u64, u64, u64, u64, u64) -> u64;
/// X4's own function through a trampoline: the subject and a float (in xmm1).
type TrampolineFloat = extern "C" fn(u64, f32);
/// U::Object::GetTrueOwner through an object's vtable.
type GetOwner = extern "C" fn(*mut c_void) -> *mut c_void;
/// The account a handle resolves to.
type AccountFromHandle = extern "C" fn(*mut c_void) -> *mut c_void;
/// An account's balance getter: the balance in cents.
type GetBalance = extern "C" fn(*mut c_void) -> i64;
/// SMem::Allocate(size, 0, 0, 0, alignment).
type Allocate = extern "C" fn(usize, *mut c_void, *mut c_void, *mut c_void, u32) -> *mut u8;
/// The AccountClass constructor (account, 0, 0, 0).
type ConstructAccount = extern "C" fn(*mut c_void, i64, i64, i64) -> *mut c_void;

/// The code of an access violation (Windows' EXCEPTION_ACCESS_VIOLATION): C's call through a NULL trampoline.
const EXCEPTION_ACCESS_VIOLATION: u32 = 0xc000_0005;
/// The violation's kind of an instruction fetch.
const EXECUTE_FAULT: usize = 8;

/// An object's owner faction: GetTrueOwner through its vtable, or the tests' stand-in (uitrade_owner).
pub fn owner(object: Address) -> Address {
    Address::new(owner_c(object.as_c().cast()) as usize)
}

/// uitrade_owner's C shape: guarded loads of the vtable and its owner slot; null when gone or zeroed.
fn owner_c(object: *mut c_void) -> *mut c_void {
    if let Some(owner_of) = STATE.owner_of.get() {
        return owner_of(object);
    }
    let Some(component) = Address::new(object as usize).component() else {
        return core::ptr::null_mut();
    };
    let Some(get_owner) = x4::call::vtable_entry::<GetOwner>(component, data::component::slot::OWNER) else {
        return core::ptr::null_mut();
    };
    get_owner(object)
}

/// The account `handle` resolves to: the tests' stand-in or X4's resolver at the image base the tests redirect.
pub fn account_of(handle: Address) -> Address {
    let handle: *mut c_void = handle.as_c().cast();
    let account = match STATE.account_of.get() {
        Some(account_of) => account_of(handle),
        None => {
            let resolver = image::address_in(image_base(), data::account::proposed::rva::FROM_HANDLE_3178A0);
            resolver.as_c_fn::<AccountFromHandle>().expect("UITRADE_ACCOUNT_OF")(handle)
        }
    };
    Address::new(account as usize)
}

/// The balance `getter` answers for `account`, in cents.
pub fn call_balance(getter: Address, account: Address) -> i64 {
    getter.as_c_fn::<GetBalance>().expect("the balance getter")(account.as_c().cast())
}

/// A new account: the tests' stand-in, or SMem::Allocate then the AccountClass constructor; null when the
/// allocation failed.
pub fn new_account() -> Address {
    if let Some(new_account) = STATE.new_account.get() {
        return Address::new(new_account() as usize);
    }
    let base = image_base();
    let allocate = image::address_in(base, data::memory::function::ALLOCATE.rva);
    let allocate = allocate.as_c_fn::<Allocate>().expect("UITRADE_ALLOCATE");
    let null = core::ptr::null_mut();
    let alignment = data::memory::proposed::ALLOCATE_ALIGNMENT;
    let account = allocate(data::account::proposed::SIZE as usize, null, null, null, alignment);
    if !account.is_null() {
        let construct = image::address_in(base, data::account::proposed::function::CONSTRUCT.rva);
        construct.as_c_fn::<ConstructAccount>().expect("UITRADE_ACCOUNT_NEW")(account.cast(), 0, 0, 0);
    }
    Address::new(account as usize)
}

/// The longest company id asked for, with its NUL: X4 keeps ids this short in the faction itself.
const COMPANY_ID: usize = 16;

/// The player's company with this id in X4's faction tree (faction_present); null when there is none.
pub fn company_by_id(id: &[u8]) -> Address {
    if id.len() >= COMPANY_ID || id.contains(&0) {
        return Address::NULL;
    }
    let mut text = [0u8; COMPANY_ID];
    text[..id.len()].copy_from_slice(id);
    company_by_id_c(text.as_ptr().cast())
}

/// Export `hook`'s trampoline as a typed function; C's call through NULL raises its access violation.
fn trampoline<F: x4::facts::CFn>(hook: u32) -> F {
    let at = STATE.trampolines.get()[hook as usize];
    match Address::new(at.value()).as_c_fn::<F>() {
        Some(function) => function,
        None => {
            guard::raise_with(EXCEPTION_ACCESS_VIOLATION, 0, &[EXECUTE_FAULT, 0]);
            unreachable!("uitrade_tramp is NULL")
        }
    }
}

/// X4's own export `hook` with five integer or pointer arguments.
pub fn call_trampoline(hook: u32, arguments: &[u64; ARGS]) -> u64 {
    let [a, b, c, d, e] = *arguments;
    trampoline::<Trampoline>(hook)(a, b, c, d, e)
}

/// X4's own export `hook` with its subject and a float.
pub fn call_trampoline_float(hook: u32, subject: u64, float: f32) {
    trampoline::<TrampolineFloat>(hook)(subject, float);
}

/// Export `hook`'s argument spec (the C table uitrade_defs).
pub fn spec(hook: u32) -> &'static [u8] {
    spec_text(hook).bytes().expect("uitrade_defs spec")
}

/// The hooks' near page, None before it is found.
pub fn page() -> Option<CodePage<PAGE>> {
    CodePage::from_c(STATE.page.get().as_c())
}

/// Up to 16 bytes a guard table entry holds (its prefix).
#[derive(Clone, Copy)]
pub struct Prefix {
    /// The bytes.
    bytes: [u8; 16],
    /// How many.
    length: usize,
}

impl Prefix {
    /// `length` bytes from C's `at` (a guard table entry's bytes, prefix <= 16 by uitrade_entry_ok).
    fn read(at: *const u8, length: usize) -> Self {
        assert!(length <= 16, "a guard table prefix longer than 16 bytes");
        let mut bytes = [0u8; 16];
        memory_copy(bytes.as_mut_ptr(), at, length);
        Self { bytes, length }
    }

    /// The bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// Hook `hook`'s entry bytes as X4 has them on this build (UIGUARD_BYTES), its prefix long.
pub fn hook_entry_expected(hook: u32) -> Prefix {
    Prefix::read(hook_entry_expected_at(hook), hook_entry_prefix(hook) as usize)
}

/// Hook `hook`'s entry bytes as the guard table pins them (the entry's bytes), its prefix long.
pub fn hook_entry_original(hook: u32) -> Prefix {
    Prefix::read(hook_entry_bytes_at(hook), hook_entry_prefix(hook) as usize)
}

/// C's memcpy of `out.len()` bytes of code at `at`.
pub fn read_code(at: Address, out: &mut [u8]) {
    memory_copy(out.as_mut_ptr(), at.as_c(), out.len());
}

/// A caller's text at `at` read at most `max` bytes far (C's strnlen); None for NULL.
pub fn caller_text(at: Opaque, max: usize) -> Option<&'static [u8]> {
    cstr_bounded(at.value() as *const c_char, max)
}

/// The address of the run's string `i` (uitrade_run's strings[i]).
pub fn run_string_address(i: usize) -> u64 {
    let strings = field_pointer::<[[u8; STRING_MAX + 1]; ARGS], _>(&STATE.run_strings);
    (strings as usize + i * (STRING_MAX + 1)) as u64
}

/// The UI replay's reference of `runtime` into `out` (UIREP_REF bytes).
pub fn put_reference(out: &mut [u8], runtime: u64) {
    assert!(out.len() >= REF);
    put_ref(out.as_mut_ptr(), runtime);
}

/// The UI replay's resolve of a reference: 1 resolved (with the runtime ID), 0 gone, -1 the identities differ.
pub fn resolve(reference: &[u8], runtime: &mut u64) -> i32 {
    assert!(reference.len() >= REF);
    resolve_ref(reference.as_ptr(), runtime)
}

/// The UI replay queues one event of this client: true queued.
pub fn push(op: u32, data: &[u8]) -> bool {
    push_event(op, data.as_ptr(), data.len() as c_uint) != 0
}

/// The UI replay's refusal note for export `hook`.
pub fn note_refusal(hook: u32, why: &'static CStr) {
    note_refusal_c(hook, CText::of(why));
}

/// pilot_stock's hex decode of `text` into `out`: the byte count, None when it does not decode.
pub fn unhex(text: &[u8], out: &mut [u8; EVENT_MAX]) -> Option<usize> {
    let mut n: c_uint = 0;
    let ok = unhex_c(text.as_ptr().cast(), text.len(), out.as_mut_ptr(), EVENT_MAX as c_uint, &raw mut n);
    (ok != 0).then_some(n as usize)
}

/// The UI replay's stop with `why`.
pub fn async_fail(why: &'static CStr) {
    async_fail_c(CText::of(why));
}

/// An event's bytes from C: `n` bytes at `data` (NULL with 0: none).
fn event<'a>(data: *const u8, n: c_uint) -> &'a [u8] {
    slice(data, n as usize)
}

/// uitrade_event_ok's C shape: 1, or 0 with *why = "ui_trade".
fn event_ok_c(op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int {
    if events_decode::event_ok(op, event(data, n)) {
        return 1;
    }
    set_why(why, CText::of(c"ui_trade"));
    0
}

/// uitrade_subject's C shape: the runtime ID through the caller's pointer, as the UI replay's resolve writes it.
fn subject_c(data: *const u8, n: c_uint, runtime: *mut u64) -> c_int {
    let out = Word::from_c(runtime).expect("uitrade_subject runtime");
    let mut value = out.get();
    let resolved = events_decode::subject(event(data, n), n as usize, &mut value);
    out.set(value);
    resolved
}

/// uitrade_run's C shape: `what` written as C's snprintf writes it.
fn run_c(slot: c_uint, data: *const u8, n: c_uint, what: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(what, capacity);
    let result = events_apply::run(slot, event(data, n), n as usize, &mut row);
    row.finish();
    result
}

/// uitrade_balance's C shape: the cents through the caller's pointer when there is a balance.
fn balance_c(faction: *mut c_void, cents: *mut i64) -> c_int {
    let found = factions_read::balance(Address::new(faction as usize));
    if let super::types::Balance::Cents(value) = found {
        Word::from_c(cents).expect("uitrade_balance cents").set(value);
    }
    found.code()
}

/// uitrade_put32's C shape over the caller's four bytes.
fn put32_c(out: *mut u8, value: u32) {
    let mut bytes = [0u8; 4];
    events_encode::put32(&mut bytes, value);
    memory_copy(out, bytes.as_ptr(), 4);
}

/// uitrade_get32's C shape over the caller's four bytes.
fn get32_c(input: *const u8) -> u32 {
    events_encode::get32(slice(input, 4))
}

x4::c_api! {
    module "presentation/ui/menus/ui_trade" prefix x4uitrade;
    state {
        uitrade_pins_checked: c_int = STATE.pins_checked;
        uitrade_installed: c_int = STATE.installed;
        uitrade_restored: c_int = STATE.restored;
        uitrade_stage: CText = STATE.stage;
        uitrade_why_text: CText = STATE.why;
        uitrade_page: Address = STATE.page;
        uitrade_tramp: [Opaque; 17] = STATE.trampolines;
        uitrade_owner_fn: Option<extern "C" fn(*mut c_void) -> *mut c_void> = STATE.owner_of;
        uitrade_account_fn: Option<extern "C" fn(*mut c_void) -> *mut c_void> = STATE.account_of;
        uitrade_new_account_fn: Option<extern "C" fn() -> *mut c_void> = STATE.new_account;
        uitrade_accounts_made: i64 = STATE.accounts_made;
        uitrade_captured: Volatile<i64> = STATE.counters.captured;
        uitrade_passed: Volatile<i64> = STATE.counters.passed;
        uitrade_refused: Volatile<i64> = STATE.counters.refused;
        uitrade_runs: Volatile<i64> = STATE.counters.runs;
        uitrade_skipped: Volatile<i64> = STATE.counters.skipped;
        uitrade_scopes: Volatile<i64> = STATE.counters.scopes;
        uitrade_scope_same: Volatile<i64> = STATE.counters.scope_same;
        uitrade_scope_refused: Volatile<i64> = STATE.counters.scope_refused;
        uitrade_scope_open: c_int = STATE.scope.open;
        uitrade_scope_saved: Opaque = STATE.scope.saved;
    }
    functions {
        fn uitrade_wanted() -> c_int = flag(stage_set::wanted());
        fn uitrade_pins() -> c_int = flag(pins_verify::pins());
        fn uitrade_pass(tick: u64) -> c_int = flag(hooks_install::pass(tick));
        fn uitrade_restore() = hooks_restore::restore();
        fn uitrade_install() -> c_int = flag(hooks_install::install());
        fn uitrade_uninstall() = hooks_restore::uninstall();
        fn uitrade_intact() -> c_int = flag(hooks_verify::intact());
        fn uitrade_stride(i: c_uint) -> *mut u8 = hooks_verify::stride(i).as_c();
        fn uitrade_event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int = { let _ = slot; event_ok_c(op, data, n, why) };
        fn uitrade_length(data: *const u8, n: c_uint) -> c_uint = events_decode::length(event(data, n), n as usize) as c_uint;
        fn uitrade_subject(data: *const u8, n: c_uint, runtime: *mut u64) -> c_int = subject_c(data, n, runtime);
        fn uitrade_run(slot: c_uint, data: *const u8, n: c_uint, what: *mut c_char, capacity: usize) -> c_int = run_c(slot, data, n, what, capacity);
        fn uitrade_scope_enter(slot: c_uint) -> c_int = scope_write::scope_enter(slot);
        fn uitrade_scope_leave() -> c_int = flag(scope_write::scope_leave());
        fn uitrade_owner(object: *mut c_void) -> *mut c_void = owner_c(object);
        fn uitrade_slot_faction(slot: c_uint) -> *mut c_void = factions_read::slot_faction(slot).map_or(core::ptr::null_mut(), |f| f.as_c().cast());
        fn uitrade_balance(faction: *mut c_void, cents: *mut i64) -> c_int = balance_c(faction, cents);
        fn uitrade_company_keep(slot: c_uint, id: *const c_char) -> c_int = flag(factions_read::company_keep(slot, cstr(id).expect("uitrade_company_keep id")));
        fn uitrade_ship_given(slot: c_uint, ship: *const u8) -> c_int = flag(factions_read::ship_given(slot, Address::new(ship as usize)));
        fn uitrade_friends_ship(slot: c_uint, ship: *const u8) -> c_int = flag(factions_read::friends_ship(slot, Address::new(ship as usize)));
        fn uitrade_companies_differ() -> c_int = flag(factions_read::companies_differ());
        fn uitrade_company_number(slot: c_uint) -> c_int = factions_read::company_number(slot).map_or(-1, |n| n as c_int);
        fn uitrade_account_ensure(slot: c_uint) -> c_int = account_write::account_ensure(slot);
        fn uitrade_frame_text(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::frame_text);
        fn uitrade_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn uitrade_put32(out: *mut u8, v: u32) = put32_c(out, v);
        fn uitrade_get32(input: *const u8) -> u32 = get32_c(input);
    }
    lua {
        lua_ui_trade_pins = lua_export::ui_trade_pins;
        lua_ui_trade_run = lua_export::ui_trade_run;
        lua_ui_trade_subject = lua_export::ui_trade_subject;
        lua_ui_trade_scope = lua_export::ui_trade_scope;
        lua_ui_trade_scope_end = lua_export::ui_trade_scope_end;
        lua_ui_trade_money = lua_export::ui_trade_money;
        lua_ui_trade_account = lua_export::ui_trade_account;
        lua_ui_trade_company = lua_export::ui_trade_company;
        lua_ui_trade_given = lua_export::ui_trade_given;
        lua_ui_trade_frame = lua_export::ui_trade_frame;
        lua_ui_trade_status = lua_export::ui_trade_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> c_uint = "ui_thread";
        fn image_base() -> Address = "pnat_base";
        fn pilot_stop() -> u64 = "(uint64_t)pilot_stop";
        fn slot_count() -> c_uint = "(unsigned)pilot_slot_count";
        fn slot_runtime(slot: c_uint) -> u64 = "pilot_slots[slot - 1].runtime";
        fn component_of(runtime: u64) -> Address = "uirep_component(runtime)";
        fn company_named(faction: Address) -> c_int =
            "fpres_named(faction, \"player\") || fpres_pool_faction(faction)";
        fn faction_held(faction: Address) -> c_int = "fpres_holds(faction)";
        fn sits_in(slot: c_uint, ship: Address) -> c_int = "uirep_sits_in(slot, ship)";
        fn company_by_id_c(id: *const c_char) -> Address = "(unsigned char *)fpres_company(id)";
        fn check_of(runtime: u64) -> u32 = "uirep_check_of(runtime)";
        fn put_ref(out: *mut u8, runtime: u64) = "uirep_put_ref(out, runtime)";
        fn resolve_ref(data: *const u8, runtime: *mut u64) -> c_int = "uirep_resolve(data, runtime, &(unsigned char *){NULL})";
        fn push_event(op: c_uint, data: *const u8, n: c_uint) -> c_int = "uirep_push(op, data, n)";
        fn note_refusal_c(hook: c_uint, why: CText) = "uirep_note_refusal(uitrade_defs[hook].name, why)";
        fn async_fail_c(why: CText) = "uirep_async_fail(why)";
        fn capture_now() -> c_int = "uirep_capture_now()";
        fn probe_frame() -> c_long = "InterlockedCompareExchange(&rid_probe_frame, 0, 0)";
        fn replaying() -> c_long = "InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn replay_armed() -> c_int = "uirep_armed";
        fn families() -> c_uint = "uirep_families";
        fn presentation_open() -> c_int = "(int)(pres_open != 0)";
        fn stock_scope_slot() -> c_uint = "(unsigned)pstk_scope_slot";
        fn player_faction() -> Address = "(unsigned char *)*uitrade_player_faction()";
        fn set_player_faction(faction: Address) = "(void)(*uitrade_player_faction() = faction)";
        fn research_view_enter(slot: c_uint) = "rsch_view_enter(slot)";
        fn research_view_leave(slot: c_uint) = "rsch_view_leave(slot)";
        fn spec_text(hook: c_uint) -> CText = "uitrade_defs[hook].spec";
        fn export_name(hook: c_uint) -> CText = "uitrade_defs[hook].name";
        fn export_entry(hook: c_uint) -> Opaque = "(void *)uitrade_lookup(uitrade_defs[hook].name, UIGUARD_FFI)";
        fn lua_entry(i: c_uint) -> Opaque = "(void *)uitrade_lookup(uitrade_lua_names[i], UIGUARD_LUA)";
        fn entry_ok(e: Opaque) -> c_int = "uitrade_entry_ok((const uiguard_entry *)e)";
        fn entry_rva(e: Opaque) -> c_uint = "((const uiguard_entry *)e)->rva";
        fn set_hook_entry(hook: c_uint, e: Opaque) = "(void)(uitrade_entry[hook] = (const uiguard_entry *)e)";
        fn hook_entry_present(hook: c_uint) -> c_int = "(uitrade_entry[hook] != NULL)";
        fn hook_entry_rva(hook: c_uint) -> c_uint = "uitrade_entry[hook]->rva";
        fn hook_entry_prefix(hook: c_uint) -> c_uint = "(unsigned)uitrade_entry[hook]->prefix";
        fn hook_entry_expected_at(hook: c_uint) -> *const u8 = "UIGUARD_BYTES(uitrade_entry[hook])";
        fn hook_entry_bytes_at(hook: c_uint) -> *const u8 = "uitrade_entry[hook]->bytes";
        fn pin_count() -> c_uint = "uitrade_pin_count";
        fn pin_holds(i: c_uint) -> c_int = "hash_ok(X4P(uitrade_pin_tab[i].rva), uitrade_pin_tab[i].size, uitrade_pin_tab[i].sha)";
        fn pin_rva(i: c_uint) -> c_uint = "uitrade_pin_tab[i].rva";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn alloc_page() -> Address = "uirep_alloc_page()";
        fn unhex_c(text: *const c_char, length: usize, out: *mut u8, capacity: c_uint, n: *mut c_uint) -> c_int = "pstk_unhex(text, length, out, capacity, n)";
        fn set_why(why: *mut *const c_char, text: CText) = "(void)(*why = text)";
        fn memory_copy(to: *mut u8, from: *const u8, size: usize) = "(void)memcpy(to, from, size)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        UITRADE_HOOKS = HOOKS;
        UITRADE_ARGS = ARGS;
        UITRADE_STUB = STUB;
        UITRADE_LUA_GLOBALS = LUA_GLOBALS;
        UITRADE_LUA_NAMES = LUA_NAMES;
        UITRADE_H_PRICE_FACTOR = HOOK_PRICE_FACTOR;
        UITRADE_H_BUILD_PRICE_FACTOR = HOOK_BUILD_PRICE_FACTOR;
        UIREP_PAGE = PAGE;
        UIREP_STRIDE = STRIDE;
        UIREP_EVENT_MAX = EVENT_MAX;
        UIREP_STRING_MAX = STRING_MAX;
        UIREP_REF = REF;
        UIREP_FAMILY_TRADE = FAMILY_TRADE;
        UITRADE_OP_LUA = OP_LUA;
        UITRADE_OP_FFI = OP_FFI;
        UITRADE_PLAYER_FACTION = data::faction::global::PLAYER_FACTION.rva;
        UITRADE_NULL_ACCOUNT = data::account::global::NULL_ACCOUNT.rva;
        UITRADE_DUMMY_BALANCE = data::dummy_account::proposed::function::BALANCE.rva;
        UITRADE_OWNER_SLOT = data::component::slot::OWNER.0;
        UITRADE_GET_TRUE_OWNER = data::object::proposed::rva::GET_TRUE_OWNER_352B10;
        UITRADE_GET_TRUE_OWNER_PIN = data::object::proposed::rva::GET_TRUE_OWNER_352B10;
        UITRADE_FACTION_DATA = data::faction::proposed::DATA;
        UITRADE_FACTION_ACCOUNT = data::faction_data::proposed::ACCOUNT_HANDLE;
        UITRADE_ACCOUNT_OF = data::account::proposed::rva::FROM_HANDLE_3178A0;
        UITRADE_BALANCE_SLOT = data::account::proposed::slot::BALANCE.0;
        UITRADE_ALLOCATE = data::memory::function::ALLOCATE.rva;
        UITRADE_ACCOUNT_NEW = data::account::proposed::function::CONSTRUCT.rva;
        UITRADE_ACCOUNT_SIZE = data::account::proposed::SIZE;
        UITRADE_SHIP_VTABLE = data::ship::global::VTABLE.rva;
    }
    c_includes {
        "presentation/ui/menus/ui_trade/c_kept.h";
    }
}

#[cfg(test)]
mod tests {
    use core::ffi::c_void;

    use super::{STATE, owner_c};

    extern "C" fn fake_get_owner(object: *mut c_void) -> *mut c_void {
        object
    }

    /// Regression for a live report (0xC0000005 at x4uitrade_uitrade_owner+0xf reading [rax+0x1620]):
    /// NULL object returns NULL without touching X4's vtable (non-null zeroed/null-slot vtable
    /// guarded reads via x4::call::vtable_entry are exercised in test_ui_trade.h & test_faction_notices.h).
    #[test]
    fn owner_c_guards_null_object() {
        let saved = STATE.owner_of.get();
        STATE.owner_of.set(None);
        assert!(owner_c(core::ptr::null_mut()).is_null());

        STATE.owner_of.set(Some(fake_get_owner));
        let mut dummy: usize = 0;
        let ptr: *mut c_void = (&raw mut dummy).cast();
        assert_eq!(owner_c(ptr), ptr);

        STATE.owner_of.set(saved);
    }
}
