//! What the C unit sees of foot figure while C code still reads it (tools/dev/rust_shell.py), and its C neighbours:
//! pilot_native's image base, pilot_slots' near pages, pilot_present's site install, the script hooks' slot swap,
//! pilot_stock_view's jump bytes and compare-and-swap, the sampler's guarded read, the render shots' registry.
use x4::c::*;
use x4::data::{body_class, npc, positional};
use x4::facts::Function;
use x4::patch::{self, CodePage};
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{PAGE_BYTES, PICK_SITES, PICK_STUB, STORE_BYTES};
use super::{body_filter, figure_arm, figure_find, lua_export, picks_install, picks_restore, pins_verify};
use super::{status_write, stub_write};

/// X4's NPC draw: (self, view, a, b in xmm3, c, d) (ffig_draw_fn).
pub type DrawFn = extern "C" fn(*mut void, *mut void, u8, f32, u32, *mut void);
/// X4's body queueing: (body, view, a, b in xmm3, c, d, e, f) (ffig_body_fn).
pub type BodyFn = extern "C" fn(*mut void, *mut void, u8, f32, u64, u64, u64, u64);
/// A C test's compare-and-swap of X4's code: (rva, expected, value, n) -> 1 swapped (ffig_cas).
pub type CasFn = extern "C" fn(c_uint, *const u8, *const u8, c_uint) -> c_int;
/// A C test's lookup of a runtime ID: the object or null (ffig_lookup).
pub type LookupFn = extern "C" fn(u64) -> Address;

/// The bytes of pview_abs_jump's `jmp [rip+0]; dq target`.
const JUMP_BYTES: usize = 14;

/// C's hash_ok(X4P(rva), size, sha) on a pinned function or span.
pub fn pin_holds(pin: &Function) -> bool {
    x4::mem::hash_ok_at(image::p(pin.rva), pin.size, pin.sha())
}

/// The figure's near page (ffig_page), None before one was allocated.
pub fn figure_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(STATE.page.get().as_c())
}

/// sample_read of eight bytes at `at`: the value, None when unreadable.
pub fn sample_u64(at: Address) -> Option<u64> {
    let mut value = 0u64;
    (sample(at, &mut value) != 0).then_some(value)
}

/// Where the cell lives (`&ffig_pick_cell`): the stubs load it from there.
pub fn pick_cell_address() -> Address {
    Address::new(field_pointer::<Address, _>(&STATE.pick_cell) as usize)
}

/// Where the named counter lives (`&ffig_pick_named`): the stubs bump it there.
pub fn pick_named_address() -> Address {
    Address::new(field_pointer::<i64, _>(&STATE.pick_named) as usize)
}

/// Where the kept counter lives (`&ffig_pick_kept`): the stubs bump it there.
pub fn pick_kept_address() -> Address {
    Address::new(field_pointer::<i64, _>(&STATE.pick_kept) as usize)
}

/// pview_abs_jump's 14 bytes to `target`.
pub fn absolute_jump(target: Address) -> [u8; JUMP_BYTES] {
    let mut bytes = [0u8; JUMP_BYTES];
    abs_jump(&mut bytes, target);
    bytes
}

/// One five-byte swap of X4's code: a C test's compare-and-swap, else pview_cas's (ffig_patch).
pub fn patch(rva: u32, expected: &[u8; STORE_BYTES], value: &[u8; STORE_BYTES]) -> bool {
    match STATE.cas.get() {
        Some(cas) => cas(rva, expected.as_ptr(), value.as_ptr(), STORE_BYTES as c_uint) != 0,
        None => patch::swap_block(pnat_base(), rva, expected, value),
    }
}

/// The status method's text: the row's length, 0 when none.
pub fn status_into(out: &mut [u8; lua_export::STATUS_BYTES]) -> usize {
    let n = row(out.as_mut_ptr().cast::<c_char>(), lua_export::STATUS_BYTES, status_write::status);
    usize::try_from(n).unwrap_or(0)
}

/// The hooked draw slot: X4's draw (or a test's) with the thread marked for the own figure.
fn draw_hook(object: *mut void, view: *mut void, a: u8, b: f32, c: u32, d: *mut void) {
    body_filter::draw(Address::new(object as usize), || {
        STATE.native.get().expect("ffig_native")(object, view, a, b, c, d);
    });
}

/// The hooked body call: X4's queueing (or a test's) unless the thread draws the own figure.
#[allow(clippy::too_many_arguments)]
fn body_hook(body: *mut void, view: *mut void, a: u8, b: f32, c: u64, d: u64, e: u64, f: u64) {
    body_filter::body(|| STATE.body_native.get().expect("ffig_body_native")(body, view, a, b, c, d, e, f));
}

/// ffig_stub_write: the stub's bytes into the caller's buffer; their count.
fn stub_into(p: *mut u8, store: *const u8, back: *const u8) -> c_uint {
    let store = refer(store.cast::<[u8; STORE_BYTES]>()).expect("ffig_stub_write store");
    let (bytes, n) = stub_write::stub_bytes(store, Address::new(back as usize));
    slice_mut(p, n).copy_from_slice(&bytes[..n]);
    n as c_uint
}

/// ffig_store_form on the five bytes at `store`.
fn store_form_at(at: c_uint, store: *const u8) -> bool {
    stub_write::store_form(at, refer(store.cast::<[u8; STORE_BYTES]>()).expect("ffig_store_form store"))
}

x4::c_api! {
    module "players/on_foot/foot_figure" prefix x4ffig;
    state {
        ffig_native: Option<extern "C" fn(*mut void, *mut void, u8, f32, u32, *mut void)> = STATE.native;
        ffig_body_native: Option<extern "C" fn(*mut void, *mut void, u8, f32, u64, u64, u64, u64)> = STATE.body_native;
        ffig_own_id: Volatile<i64> = STATE.own_id;
        ffig_skips: Volatile<i64> = STATE.skips;
        ffig_installed: c_int = STATE.installed;
        ffig_site_patched: [u8; 5] = STATE.site_patched;
        ffig_page: Address = STATE.page;
        ffig_picks_installed: c_int = STATE.picks_installed;
        ffig_pick_cell: Address = STATE.pick_cell;
        ffig_why: CText = STATE.why;
        ffig_why_rva: c_uint = STATE.why_rva;
        ffig_cas: Option<extern "C" fn(c_uint, *const u8, *const u8, c_uint) -> c_int> = STATE.cas;
        ffig_pick_named: Volatile<i64> = STATE.pick_named;
        ffig_pick_kept: Volatile<i64> = STATE.pick_kept;
        ffig_pick_refreshes: Volatile<i64> = STATE.pick_refreshes;
        ffig_lookup: Option<extern "C" fn(u64) -> Address> = STATE.lookup;
    }
    functions {
        #[hook] fn ffig_draw(object: *mut void, view: *mut void, a: u8, b: f32, c: u32, d: *mut void) =
            draw_hook(object, view, a, b, c, d);
        #[hook] fn ffig_body(body: *mut void, view: *mut void, a: u8, b: f32, c: u64, d: u64, e: u64, f: u64) =
            body_hook(body, view, a, b, c, d, e, f);
        fn ffig_own(id: u64) -> c_int = flag(figure_arm::own(id));
        fn ffig_own_component() -> Address = figure_find::own_component();
        fn ffig_pick_pinned() -> c_int = flag(pins_verify::picks_pinned());
        fn ffig_pick_refresh() = figure_find::pick_refresh();
        fn ffig_picks_install() -> c_int = flag(picks_install::picks_install());
        fn ffig_picks_uninstall() -> c_int = flag(picks_restore::picks_restore());
        fn ffig_restore() = figure_arm::restore();
        fn ffig_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn ffig_store_form(at: c_uint, store: *const u8) -> c_int = flag(store_form_at(at, store));
        fn ffig_stub_write(p: *mut u8, store: *const u8, back: *const u8) -> c_uint = stub_into(p, store, back);
    }
    lua {
        lua_foot_figure_own = lua_export::foot_figure_own;
        lua_foot_figure_status = lua_export::foot_figure_status;
    }
    imports {
        fn pnat_base() -> Address = "pnat_base";
        fn alloc_page() -> Address = "pslot_alloc_page()";
        fn slots_page() -> Address = "pslot_page";
        fn slots_page_alloc() -> Address = "(pslot_page = pslot_alloc_page())";
        fn hiding() -> c_int = "ffig_hiding";
        fn set_hiding(on: c_int) = "(void)(ffig_hiding = on)";
        fn sample(at: Address, out: &mut u64) -> c_int = "sample_read(at, out, 8)";
        fn registry_live(id: u64) -> Address = "rshot_live(id)";
        fn body_site_install() -> c_int =
            "pres_site_install(FFIG_BODY_SITE, FFIG_BODY, FFIG_BODY_STUB, (void *)ffig_body, ffig_site_patched)";
        fn body_site_uninstall() -> c_int = "pres_site_uninstall(FFIG_BODY_SITE, FFIG_BODY, ffig_site_patched)";
        fn draw_slot_take() -> c_int =
            "script_rng_slot_swap(FFIG_NPC_VTABLE + FFIG_DRAW_SLOT * 8u, X4P(FFIG_DRAW), (void *)ffig_draw)";
        fn draw_slot_give() -> c_int =
            "script_rng_slot_swap(FFIG_NPC_VTABLE + FFIG_DRAW_SLOT * 8u, (void *)ffig_draw, X4P(FFIG_DRAW))";
        fn abs_jump(out: &mut [u8; 14], target: Address) -> c_uint = "pview_abs_jump(*out, target)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        FFIG_NPC_VTABLE = npc::global::VTABLE.rva;
        FFIG_DRAW_SLOT = positional::slot::DRAW.0;
        FFIG_DRAW = npc::proposed::function::DRAW.rva;
        FFIG_BODY = body_class::function::QUEUE_RENDER_OBJECTS.rva;
        FFIG_BODY_SITE = npc::site::DRAW_QUEUE_BODY_CALL.rva;
        FFIG_PICK_SITES = PICK_SITES;
        FFIG_PICK_STUB = PICK_STUB;
        PVIEW_PAGE = PAGE_BYTES;
    }
}
