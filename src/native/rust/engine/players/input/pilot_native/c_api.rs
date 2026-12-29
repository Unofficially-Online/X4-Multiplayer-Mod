//! What the C unit sees of pilot native (the hooks X4 calls, the refusals, the predicates, the arming, the install,
//! the pass schedule, the restore chain, the status row), and what it reads of the C: the module state, the
//! refused ids' table and the entry patches' table with the routers (kept C: c_shared.h, c_kept.h), the 16-byte
//! entry swap (c_kept_sites.h), the first failing pin, stock's pin state and the arming's refusal (c_kept_pins.h),
//! pilot_stock's state, the slot modules the pass schedule and the restore chain call, and pilot_inputs' record.
use crate::win_ffi::c_long;
use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;

use super::{
    authority_resolve, callbacks_find, changed_write, entries_write, fire_latch, handlers_apply, ids_filter,
    image_use, inputs_filter, lua_export, modes_arm, modules_restore, nodes_find, pass_apply, pieces_install,
    pieces_verify, pins_verify, player_read, refusals_log, requests_find, requests_write, space_apply,
    status_write, time_read,
};

/// The session's player slots (PILOT_SLOTS, pilot_inputs').
pub const PILOT_SLOTS: u32 = 8;

/// C's pnat_node: a node of X4's InputMapping multimap (a red-black tree).
#[repr(C)]
pub struct Node {
    /// The parent (the header's: the root).
    parent: *mut Node,
    /// The left child (the header's: the root).
    left: *mut Node,
    /// The right child.
    right: *mut Node,
    /// The tree colour (unused here).
    _color: c_int,
    /// Unused here.
    _spare: c_int,
    /// The input id.
    key: c_int,
    /// Unused here.
    _spare2: c_int,
    /// The handler X4 calls for the id.
    handler: *mut void,
}

/// pilot_inputs' pilot_record, by size only (its fields are written through imports).
#[repr(C, align(8))]
pub struct PilotRecord([u8; 32]);

/// pnat_request for C: X4's `original` called where C calls it (unchecked: NULL panics there).
fn request_c(
    original: Option<extern "C" fn(*mut void, f64, c_int, f64) -> usize>,
    object: *mut void,
    value: f64,
    axis: c_int,
    epsilon: f64,
    controller: *mut u8,
) -> usize {
    requests_write::request(at(object), value, axis, at(controller), |value| {
        original.expect("request original")(object, value, axis, epsilon)
    })
}

/// pnat_request_record for C: the caller's eight limits (`const float limits[8]`).
fn record_c(tick: u64, limits: *const f32, r: *mut PilotRecord) -> c_int {
    flag(requests_write::write_record(tick, refer_slice(limits, 8), at(r)))
}

/// pnat_time_tls for C: `*now` written only when the thread has an initialised block, then its finiteness.
fn time_c(now: *mut f64) -> c_int {
    let Some(time) = time_read::game_time() else { return 0 };
    put(now, time);
    flag(time.is_finite())
}

/// The node at `n` (C dereferences it without a check: NULL faults there).
fn node(n: Address) -> &'static Node {
    refer(n.as_c().cast::<Node>().cast_const()).expect("pnat_node")
}

/// n->left.
pub fn node_left(n: Address) -> Address {
    at(node(n).left)
}

/// n->right.
pub fn node_right(n: Address) -> Address {
    at(node(n).right)
}

/// n->parent.
pub fn node_parent(n: Address) -> Address {
    at(node(n).parent)
}

/// n->key.
pub fn node_key(n: Address) -> i32 {
    node(n).key
}

/// n->handler.
pub fn node_handler(n: Address) -> Address {
    at(node(n).handler)
}

/// pnat_first(header, key, &upper) for C: the upper end written only when the key was found.
fn first_c(header: *mut Node, key: c_int, upper: *mut *mut Node) -> *mut Node {
    match nodes_find::first(at(header), key) {
        Some((low, up)) => {
            put(upper, up.as_c().cast::<Node>());
            low.as_c().cast()
        }
        None => core::ptr::null_mut(),
    }
}

/// X4's InputMapping action handler (`void (*)(int)`).
type ActionFn = extern "C" fn(c_int);
/// X4's InputMapping state handler (`void (*)(int, unsigned char)`).
type StateFn = extern "C" fn(c_int, u8);
/// X4's InputMapping range handler (`void (*)(int, float)`).
type RangeFn = extern "C" fn(c_int, f32);

/// `((void (*)(int))h)(id)`: a handler of the map called.
pub fn call_action(h: Address, id: i32) {
    h.as_c_fn::<ActionFn>().expect("action handler")(id);
}

/// `((void (*)(int, unsigned char))h)(id, active)`.
pub fn call_state(h: Address, id: i32, active: u8) {
    h.as_c_fn::<StateFn>().expect("state handler")(id, active);
}

/// `((void (*)(int, float))h)(id, value)`.
pub fn call_range(h: Address, id: i32, value: f32) {
    h.as_c_fn::<RangeFn>().expect("range handler")(id, value);
}

/// pslot_authority(controller, &answer): a slot 2..N controller answered from its snapshot.
pub fn slots_authority(controller: Address, answer: &mut u8) -> bool {
    is(slots_authority_c(controller, answer))
}

/// pnat_fn.refresh != NULL.
pub fn has_refresh() -> bool {
    is(has_refresh_c())
}

/// pstk_fn.handoff != NULL.
pub fn has_handoff() -> bool {
    is(has_handoff_c())
}

/// pilot_source == PILOT_SOURCE_WIRE.
pub fn source_is_wire() -> bool {
    is(source_is_wire_c())
}

/// pstk_arm_why written as one snprintf writes it (C's `snprintf(pstk_arm_why, sizeof(pstk_arm_why), ...)`).
pub fn write_arm_why(write: impl FnOnce(&mut x4::Row<'_>)) {
    let mut row = x4::Row::begin_c(arm_why_at(), arm_why_bytes());
    write(&mut row);
}

/// pnat_patch_used(i) as C's int.
pub fn patch_used(i: c_uint) -> c_int {
    flag(pieces_install::uses_patch(i))
}

/// pnat_routers_used() as C's int.
pub fn routers_used() -> c_int {
    flag(pieces_install::uses_routers())
}

/// pnat_swap8(entry, pnat_vf_orig[i], router i, 1): router i in its vtable slot; C's int.
pub fn swap_router_in(i: c_uint) -> c_int {
    flag(entries_write::swap(router_entry(i), vf_orig(i), router_code(i), true))
}

/// pnat_swap8(entry, router i, pnat_vf_orig[i], 1): X4's function back in the vtable slot; C's int.
pub fn swap_router_out(i: c_uint) -> c_int {
    flag(entries_write::swap(router_entry(i), router_code(i), vf_orig(i), true))
}

/// pnat_is_live() as C's int.
pub fn is_live() -> c_int {
    flag(player_read::is_live())
}

/// pnat_player().
pub fn player() -> Address {
    player_read::player()
}

/// pnat_player_quiet() as C's int.
pub fn player_quiet() -> c_int {
    flag(player_read::player_quiet())
}

/// pnat_authority_stock(controller).
pub fn authority_stock(controller: Address) -> u8 {
    authority_resolve::stock(controller)
}

/// pnat_assist_of(controller).
pub fn assist_of(controller: Address) -> u8 {
    authority_resolve::assist_of(controller)
}

/// pstk_aim_install() as C's int.
pub fn aim_install() -> c_int {
    flag(entries_write::aim_install())
}

/// pstk_aim_uninstall() as C's int.
pub fn aim_uninstall() -> c_int {
    flag(entries_write::aim_uninstall())
}

/// pstk_aim_intact() as C's int.
pub fn aim_intact() -> c_int {
    flag(entries_write::aim_intact())
}

/// pnat_arm(requests) as C's int.
pub fn arm(requests: c_int) -> c_int {
    flag(modes_arm::arm(requests))
}

/// pnat_vector_find(input, value, &where) for C: `*where` written only when value was found.
fn vector_find_c(input: *mut u8, value: *mut void, found_at: *mut *mut *mut void) -> c_uint {
    let (count, last) = callbacks_find::find(at(input), at(value));
    if let Some(last) = last {
        put(found_at, last.as_c().cast::<*mut void>());
    }
    count
}

/// C's pilot_refresh_fn: X4's input context refresh (flight control on or off).
pub type RefreshFn = extern "C" fn(c_char);
/// C's pilot_authority_fn: X4's pathing authority predicate for a controller.
pub type AuthorityFn = extern "C" fn(*mut void) -> u8;

/// What pilot_inputs hands the pass for X4's controls: the refresh, the deactivation counter, the requested
/// contexts byte, the flight-control byte and the authority predicate, as C's pointers.
#[derive(Clone, Copy)]
pub struct Controls {
    /// X4's input context refresh.
    refresh: Option<RefreshFn>,
    /// X4's control deactivation count.
    counter: *mut u32,
    /// X4's "input contexts requested" byte.
    contexts: *const u8,
    /// X4's flight-control byte.
    flight: *const u8,
    /// X4's authority predicate.
    authority: Option<AuthorityFn>,
}

impl Controls {
    /// pilot_controls_take(refresh, counter, contexts, present): controls parked by our share; true taken.
    pub fn take(&self, present: bool) -> bool {
        is(controls_take(self.refresh, self.counter, self.contexts, flag(present)))
    }

    /// pilot_controls_check(..., controller, present): the parked controls still hold; true held.
    pub fn check(&self, controller: Address, present: bool) -> bool {
        let controller = controller.as_c();
        is(controls_check(
            self.refresh,
            self.counter,
            self.contexts,
            self.flight,
            self.authority,
            controller,
            flag(present),
        ))
    }

    /// Withdraw any requests left by the other seats, unless the check must first retake the share.
    pub fn withdraw_at_take(&self, present: bool) -> bool {
        let Some(count) = Address::new(self.counter as usize).read::<u32>() else { return false };
        if count != 0 {
            controls_withdraw(self.refresh, self.contexts, flag(present));
        }
        true
    }

    /// pilot_controls_release(refresh, counter, present): controls back to X4.
    pub fn release(&self, present: bool) {
        controls_release(self.refresh, self.counter, flag(present));
    }

    /// C's `counter && contexts && read_local(counter, 4) && read_local(contexts, 1) && (count || !requested)`.
    pub fn held_by_ui(&self) -> bool {
        if self.counter.is_null() || self.contexts.is_null() {
            return false;
        }
        let count = Address::new(self.counter as usize).read::<u32>();
        let requested = count.and_then(|_| Address::new(self.contexts as usize).read::<u8>());
        matches!((count, requested), (Some(count), Some(requested)) if count != 0 || requested == 0)
    }
}

/// An address C hands over, as ours.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// pnat_vector_entry as an address (C's `void **`).
pub fn vector_entry() -> Address {
    at(vector_entry_c())
}

/// pnat_vector_entry = entry (the SPACE entry found, or none).
pub fn set_vector_entry(entry: Address) {
    set_vector_entry_c(entry.as_c().cast());
}

/// pnat_vector_find(input, X4's SPACE callback, &pnat_vector_entry): how often it stands in the vector; the entry
/// written where C writes it (only when found).
pub fn find_x4_space_entry(input: Address) -> u32 {
    let (count, last) = callbacks_find::find(input, x4_space());
    if let Some(last) = last {
        set_vector_entry(last);
    }
    count
}

/// pnat_vector_find(input, pnat_space, NULL): how often our callback stands in the vector.
pub fn count_own_space(input: Address) -> u32 {
    callbacks_find::find(input, own_space()).0
}

/// pnat_vector_find(input, X4's SPACE callback, NULL): how often X4's callback stands in the vector.
pub fn count_x4_space(input: Address) -> u32 {
    callbacks_find::find(input, x4_space()).0
}

/// pnat_vector_find(input, pnat_space, &where): how often our callback stands in the vector, and where its last.
pub fn find_own_space(input: Address) -> (u32, Address) {
    let (count, last) = callbacks_find::find(input, own_space());
    (count, last.unwrap_or(Address::NULL))
}

/// pnat_swap8(at, pnat_space, X4's SPACE callback, 0): X4's callback back in the vector entry; true swapped.
pub fn swap_space_out(entry: Address) -> bool {
    entries_write::swap(entry, own_space(), x4_space(), false)
}

/// pnat_swap8(at, X4's SPACE callback, pnat_space, 0): our callback in the vector entry; true swapped.
pub fn swap_space_in(entry: Address) -> bool {
    entries_write::swap(entry, x4_space(), own_space(), false)
}

/// The stage text C names (`pnat_stage = s`).
pub fn set_stage(stage: CText) {
    set_stage_c(stage);
}

/// pilot_stage = stage (the pilot's own stop stage).
pub fn set_pilot_stage(stage: CText) {
    set_pilot_stage_c(stage);
}

/// pearly_stage(tick, &why): false with why set when the early replay refuses.
pub fn early_stage(tick: u64, why: &mut CText) -> bool {
    is(early_stage_c(tick, why))
}

/// pstk_frame(tick, &why): false with why set when slot 1's replay refuses.
pub fn stock_frame(tick: u64, why: &mut CText) -> bool {
    is(stock_frame_c(tick, why))
}

/// uirep_frame(tick, &why): false with why set when the UI replay refuses.
pub fn replay_frame(tick: u64, why: &mut CText) -> bool {
    is(replay_frame_c(tick, why))
}

/// pnat_fn.time(&now): this thread's game time; None when the thread has none.
pub fn thread_time() -> Option<f64> {
    let mut now = 0.0f64;
    is(thread_time_c(&mut now)).then_some(now)
}

/// pnat_status(out, capacity): the row (one snprintf's count), then pilot_stock's part at `out + n` in stock mode;
/// the length, 0 when it does not fit.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = x4::Row::begin_c(out, capacity);
    status_write::status(&mut row);
    status_write::finish(row.length(), capacity, |n| stock_status(out.wrapping_add(n), capacity - n))
}

/// pnat_refusals_text(out, sizeof out): the refusal log drained into `out`; its length.
pub fn refusals_text(out: &mut [u8]) -> i32 {
    refusals_log::text(out)
}

/// The controls of a pass, from C's arguments.
fn controls(
    refresh: Option<RefreshFn>,
    counter: *mut u32,
    contexts: *const u8,
    flight: *const u8,
    authority: Option<AuthorityFn>,
) -> Controls {
    Controls { refresh, counter, contexts, flight, authority }
}

x4::c_api! {
    module "players/input/pilot_native" prefix x4pnat;
    state {
        pnat_changed: [c_char; 96] = STATE.changed;
    }
    functions {
        fn pnat_install_on(controller: *mut u8, post_ship: *mut u8) -> c_int =
            flag(pieces_install::install_on(at(controller), at(post_ship)));
        fn pnat_install(controller: *mut u8) -> c_int = flag(pieces_install::install_on(at(controller), Address::NULL));
        fn pnat_uninstall() = pieces_install::uninstall();
        fn pnat_intact() -> c_int = flag(pieces_verify::intact());
        fn pnat_check(controller: *mut u8, counter: *const u32, contexts: *const u8) -> c_int =
            flag(pieces_verify::check(at(controller), controls(None, counter.cast_mut(), contexts,
                core::ptr::null(), None)));
        fn pnat_ui_hold() -> c_int = flag(pieces_verify::ui_hold());
        fn pnat_start_controls(tick: u64, take: u64, present: c_int, refresh: Option<extern "C" fn(c_char)>,
            counter: *mut u32, contexts: *const u8, flight: *const u8) -> c_int =
            flag(pass_apply::start_controls(tick, take, is(present), controls(refresh, counter, contexts, flight, None)));
        fn pnat_pass(tick: u64, controller: *mut u8, refresh: Option<extern "C" fn(c_char)>, counter: *mut u32,
            contexts: *const u8, flight: *const u8, authority: Option<extern "C" fn(*mut void) -> u8>) -> c_int =
            flag(pass_apply::pass(tick, at(controller), controls(refresh, counter, contexts, flight, authority)));
        fn pnat_restore() = modules_restore::restore();
        fn pnat_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
        fn pnat_fail_changed(controller: *const u8, dead: c_int, foot: c_int) -> c_int =
            flag(changed_write::fail_changed(at(controller), dead, foot));
        fn pnat_blocked(kind: c_uint, id: c_int) -> c_int = flag(ids_filter::blocked(kind, id));
        fn pnat_name(kind: c_uint, id: c_uint) -> CText = ids_filter::name(kind, id);
        fn pnat_tables() = ids_filter::write_bits();
        fn pnat_refuse(kind: c_uint, id: c_int, value: c_int) = refusals_log::refuse(kind, id, value);
        fn pnat_refusals_text(out: *mut c_char, capacity: usize) -> c_int =
            refusals_log::text(slice_mut(out.cast::<u8>(), capacity));
        fn pnat_fire_input(kind: c_uint, id: c_int, held: c_int) = fire_latch::latch(kind, id, held);
        fn pnat_fire_buttons() -> u8 = fire_latch::buttons();
        fn pnat_async_fail(why: CText) = refusals_log::async_fail(why);
        fn pnat_is_live() -> c_int = flag(player_read::is_live());
        fn pnat_player() -> *mut u8 = player_read::player().as_c();
        fn pnat_player_quiet() -> c_int = flag(player_read::player_quiet());
        fn pnat_window_ok() -> c_int = flag(player_read::window_ok());
        fn pnat_authority_stock(controller: *mut void) -> u8 = authority_resolve::stock(at(controller));
        #[hook] fn pnat_authority(controller: *mut void) -> u8 = authority_resolve::resolve(at(controller));
        fn pnat_assist_of(controller: *mut void) -> u8 = authority_resolve::assist_of(at(controller));
        #[hook] fn pnat_cursor(controller: *mut void) = handlers_apply::cursor(at(controller));
        fn pnat_handler_ok() -> c_int = flag(handlers_apply::handler_ok());
        fn pnat_state_window(id: c_int, active: u8) = handlers_apply::state_window(id, active);
        fn pnat_range_window(id: c_int, value: f32) = handlers_apply::range_window(id, value);
        fn pnat_state_accel(id: c_int, active: u8) = handlers_apply::state_accel(id, active);
        fn pnat_state_reverse(id: c_int, active: u8) = handlers_apply::state_reverse(id, active);
        fn pnat_range_wheel(id: c_int, value: f32) = handlers_apply::range_wheel(id, value);
        fn pnat_action_stop(id: c_int) = handlers_apply::action_stop(id);
        fn pnat_first(header: *mut Node, key: c_int, upper: *mut *mut Node) -> *mut Node = first_c(header, key, upper);
        fn pnat_next(n: *mut Node) -> *mut Node = nodes_find::next(at(n)).as_c().cast();
        #[hook] fn pnat_dispatch_action(map: *mut u8, id: c_int) = inputs_filter::action(at(map), id);
        #[hook] fn pnat_dispatch_state(map: *mut u8, id: c_int, active: u8) =
            inputs_filter::state(at(map), id, active);
        #[hook] fn pnat_dispatch_range(map: *mut u8, id: c_int, value: f32) =
            inputs_filter::range(at(map), id, value);
        #[hook] fn pnat_space(context: c_int, active: u8) = space_apply::apply(context, active);
        fn pnat_arm_using(requests: c_int) -> c_int = flag(modes_arm::arm_using(requests));
        fn pstk_arm_refuse(why: CText) -> c_int = flag(modes_arm::refuse(why));
        fn pstk_arm_refuse_pin(table: CText) -> c_int = flag(modes_arm::refuse_pin(table));
        fn pnat_arm_stock_using(capture: c_int, slots: c_uint) -> c_int =
            flag(modes_arm::arm_stock_using(capture, slots));
        fn pnat_arm(requests: c_int) -> c_int = flag(modes_arm::arm(requests));
        fn pnat_pins() -> c_int = flag(pins_verify::native_pins());
        fn pstk_pins() -> c_int = flag(pins_verify::stock_pins());
        fn pnat_use_image() = image_use::use_image();
        fn pnat_stock_pins(slots: c_uint) -> c_int = flag(modes_arm::stock_pins(slots));
        fn pnat_arm_stock(capture: c_int, slots: c_uint) -> c_int = flag(modes_arm::arm_stock(capture, slots));
        fn pnat_patch_used(i: c_uint) -> c_int = flag(pieces_install::uses_patch(i));
        fn pnat_routers_used() -> c_int = flag(pieces_install::uses_routers());
        fn pnat_swap8(slot: *mut void, expected: *mut void, value: *mut void, protect: c_int) -> c_int =
            flag(entries_write::swap(at(slot), at(expected), at(value), is(protect)));
        fn pstk_aim_slot() -> *mut *mut void = aim_slot().as_c().cast();
        fn pstk_aim_install() -> c_int = flag(entries_write::aim_install());
        fn pstk_aim_uninstall() -> c_int = flag(entries_write::aim_uninstall());
        fn pstk_aim_intact() -> c_int = flag(entries_write::aim_intact());
        fn pnat_vector_find(input: *mut u8, value: *mut void, found_at: *mut *mut *mut void) -> c_uint =
            vector_find_c(input, value, found_at);
        fn pnat_request(original: Option<extern "C" fn(*mut void, f64, c_int, f64) -> usize>, object: *mut void,
            value: f64, axis: c_int, epsilon: f64, controller: *mut u8) -> usize =
            request_c(original, object, value, axis, epsilon, controller);
        fn pnat_request_owner(object: *mut void) -> *mut u8 = requests_find::owner(at(object)).as_c();
        fn pnat_request_record(tick: u64, limits: *const f32, r: *mut PilotRecord) -> c_int =
            record_c(tick, limits, r);
        fn pnat_time_tls(now: *mut f64) -> c_int = time_c(now);
    }
    lua {
        lua_pilot_native = lua_export::pilot_native;
        lua_pilot_native_refusals = lua_export::pilot_native_refusals;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn base() -> Address = "pnat_base";
        fn image_base() -> Address = "image";
        fn mode() -> c_uint = "pnat_mode";
        fn installed() -> c_int = "pnat_installed";
        fn set_installed(v: c_int) = "(void)(pnat_installed = v)";
        fn restored() -> c_int = "pnat_restored";
        fn set_restored(v: c_int) = "(void)(pnat_restored = v)";
        fn armed() -> c_int = "pnat_armed";
        fn set_failed() = "(void)(pnat_failed = 1)";
        fn failed() -> c_int = "pnat_failed";
        fn stage() -> CText = "pnat_stage";
        fn set_stage_c(s: CText) = "(void)(pnat_stage = s)";
        fn set_pilot_stage_c(s: CText) = "(void)(pilot_stage = s)";
        fn fail_stage() -> CText = "pnat_fail_stage";
        fn controller() -> Address = "pnat_controller";
        fn set_controller(c: Address) = "(void)(pnat_controller = c)";
        fn ship() -> Address = "pnat_ship";
        fn set_ship(s: Address) = "(void)(pnat_ship = s)";
        fn input() -> Address = "pnat_input";
        fn set_input(i: Address) = "(void)(pnat_input = i)";
        fn vector_entry_c() -> *mut *mut void = "pnat_vector_entry";
        fn set_vector_entry_c(e: *mut *mut void) = "(void)(pnat_vector_entry = e)";
        fn set_route_controller(c: Address) = "(void)(pnat_route_controller = c)";
        fn set_cursor_resume() = "(void)(pnat_cursor_resume = X4B(pnat_base, PNAT_CURSOR_RESUME))";
        fn aim_router(i: c_uint) =
            "(void)(pnat_vf_orig[i] = X4B(pnat_base, pnat_vf_originals[i]), pnat_vf_base[i] = X4B(pnat_base, pnat_vf_bases[i]))";
        fn router_moved(i: c_uint) -> c_int =
            "*(void *volatile *)(X4B(pnat_base, PNAT_VTABLE) + 8 * pnat_vf_slots[i]) != (void *)(i == 0 ? pnat_vf6 : i == 1 ? pnat_vf7 : pnat_vf10)";
        fn router_installed(i: c_uint) -> c_int = "pnat_vf_installed[i]";
        fn set_router_installed(i: c_uint, v: c_int) = "(void)(pnat_vf_installed[i] = v)";
        fn patch_installed(i: c_uint) -> c_int = "pnat_patches[i].installed";
        fn set_patch_installed(i: c_uint, v: c_int) = "(void)(pnat_patches[i].installed = v)";
        fn patch_take_original(i: c_uint) = "memcpy(&pnat_patches[i].original, X4B(pnat_base, pnat_patches[i].rva), 16)";
        fn patch_not_expected(i: c_uint) -> c_int =
            "memcmp(&pnat_patches[i].original, X4EXPECT(pnat_patches[i].rva, pnat_patches[i].expected, 16), 16) != 0";
        fn patch_aim(i: c_uint) = "(void)(pnat_patches[i].patched = pnat_jump(pnat_patches[i].target))";
        fn patch_swap_in(i: c_uint) -> c_int =
            "pnat_swap16(pnat_patches[i].rva, pnat_patches[i].original, pnat_patches[i].patched)";
        fn patch_swap_out(i: c_uint) -> c_int =
            "pnat_swap16(pnat_patches[i].rva, pnat_patches[i].patched, pnat_patches[i].original)";
        fn patch_moved(i: c_uint) -> c_int =
            "memcmp(X4B(pnat_base, pnat_patches[i].rva), &pnat_patches[i].patched, 16) != 0";
        fn clear_inputs() =
            "(void)(memset(pnat_range_active, 0, sizeof(pnat_range_active)), memset(pnat_fire.held, 0, sizeof(pnat_fire.held)))";
        fn clear_requests() = "(void)(pnat_req_tick = 0, pnat_req_mask = 0)";
        fn set_live(v: c_int) = "(void)InterlockedExchange(&pnat_live, v)";
        fn set_flight_seen(v: c_uint) = "(void)(pnat_flight_seen = v)";
        fn flight_seen() -> c_uint = "pnat_flight_seen";
        fn set_natural(v: c_uint) = "(void)(pnat_natural = v)";
        fn set_assist(v: c_uint) = "(void)(pnat_assist = v)";
        fn set_stop_in_menu(v: c_uint) = "(void)(pnat_stop_in_menu = v)";
        fn count_pass() = "(void)InterlockedIncrement64(&pnat_passes)";
        fn count_ui_pass() = "(void)InterlockedIncrement64(&pnat_ui_passes)";
        fn issued() -> u64 = "stats.issued";
        fn aim_installed() -> c_int = "pstk_aim_installed";
        fn view_install() -> c_int = "pview_install()";
        fn view_uninstall() -> c_int = "pview_uninstall()";
        fn view_intact() -> c_int = "pview_intact()";
        fn view_installed() -> c_int = "pview_installed";
        fn foot_uninstall() = "pfoot_uninstall()";
        fn foot_restored() -> c_int = "pfoot_restored";
        fn foot_installed() -> c_int = "pfoot_installed";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn foot_failed() -> c_int = "pfoot_failed";
        fn foot_why() -> CText = "pfoot_why";
        fn foot_check(controller: Address) -> c_int =
            "pfoot_check(stats.issued, controller, &pnat_controller, pnat_ship, pnat_flight_seen, pstk_flight)";
        fn foot_flight_grace(tick: u64) -> c_int = "pfoot_flight_grace(tick)";
        fn foot_pass() -> c_int = "pfoot_pass()";
        fn foot_post_start(tick: u64, controller: Address, ship: Address) -> c_int =
            "pfoot_post_start(tick, controller, ship)";
        fn foot_docked_start(tick: u64, controller: Address, ship: Address) -> c_int =
            "pfoot_docked_start(tick, controller, ship)";
        fn foot_walking_start(tick: u64, controller: Address, ship: Address) -> c_int =
            "pfoot_walking_start(tick, controller, ship)";
        fn vehicle_adopt(tick: u64, controller: Address) -> c_int = "pveh_adopt(tick, controller)";
        fn vehicle_why() -> CText = "pveh_why";
        fn in_suit() -> c_int = "pveh_in_suit";
        fn reload_hold_pass(tick: u64) -> c_int = "uirh_pass(tick)";
        fn reload_hold_uninstall() -> c_int = "uirh_uninstall()";
        fn reload_hold_patched() -> c_int = "uirh_patched";
        fn reload_hold_why() -> CText = "uirh_why";
        fn stock_flight() -> c_uint = "pstk_flight";
        fn stock_slot_mask() -> c_uint = "pstk_slot_mask";
        fn stock_slot() -> c_uint = "pstk_slot";
        fn stock_capturing() -> c_int = "pstk_capturing";
        fn stock_first_apply() -> u64 = "pstk_first_apply";
        fn stock_parked(tick: u64) =
            "(void)(pstk_flight = 0, pstk_flight_known = 1, pstk_capture_start = tick, pstk_first_apply = tick + pilot_delay_for(tick))";
        fn stock_flight_clear() = "(void)(pstk_flight = 0, pstk_flight_known = 1)";
        fn stock_reedge_space() =
            "(void)((pstk_capturing && pstk_capture_slot == 1 && (pstk_local_active == 1 || pfoot_k1_held > 0)) ? pstk_record_event(PSTK_SPACE, 8, 1u) : 0)";
        fn set_replay_phase(v: c_int) = "(void)InterlockedExchange(&pstk_replay_phase, v)";
        fn stock_status(out: *mut c_char, capacity: usize) -> c_int = "pkey_stock_status(out, capacity)";
        fn stock_local_drain() = "pstk_local_drain()";
        fn stock_settings_hold() = "pstk_settings_hold(pnat_base)";
        fn stock_fly_step() = "pstk_fly_step()";
        fn stock_fly_stop() = "pstk_fly_stop()";
        fn stock_frame_c(tick: u64, why: *mut CText) -> c_int = "pstk_frame(tick, why)";
        fn early_delay(tick: u64) = "pearly_delay(tick)";
        fn early_stage_c(tick: u64, why: *mut CText) -> c_int = "pearly_stage(tick, why)";
        fn early_note(tick: u64) = "pearly_note(tick)";
        fn pilot_start() -> u64 = "pilot_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn pilot_delay() -> u64 = "pilot_delay";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn slot_dead(k: c_uint) -> c_int = "pilot_slots[k].dead != 0";
        fn slot_player(k: c_uint) -> c_uint = "pilot_slots[k].player";
        fn slot_object(k: c_uint) -> Address = "pilot_slots[k].object";
        // A shipless start (Queen's Herald, Stranded, Boso): slot 1's saved ID is the late-hull placeholder of slot 1
        // (milestone.late_hull(1)), which no save object holds, so it never resolves before the player takes a ship.
        fn slot_shipless(k: c_uint) -> c_int = "k == 0 && pilot_slots[0].saved == 0x7f4c415445000001ull && !pilot_slots[0].object";
        fn first_lost() = "(void)(pdeath_slots[0].lost = 1)";
        fn controls_owned() -> c_int = "pilot_controls_owned";
        fn controls_ui_hold() -> c_int = "pilot_controls_ui_hold()";
        fn controls_withdraw(refresh: Option<extern "C" fn(c_char)>, contexts: *const u8, present: c_int) =
            "pilot_controls_withdraw(refresh, contexts, present)";
        fn controls_take(refresh: Option<extern "C" fn(c_char)>, counter: *mut u32, contexts: *const u8,
            present: c_int) -> c_int = "pilot_controls_take(refresh, counter, contexts, present)";
        fn controls_check(refresh: Option<extern "C" fn(c_char)>, counter: *mut u32, contexts: *const u8,
            flight: *const u8, authority: Option<extern "C" fn(*mut void) -> u8>, controller: *mut u8,
            present: c_int) -> c_int =
            "pilot_controls_check(refresh, counter, contexts, flight, authority, controller, present)";
        fn controls_release(refresh: Option<extern "C" fn(c_char)>, counter: *mut u32, present: c_int) =
            "pilot_controls_release(refresh, counter, present)";
        fn input_times_apply(c: u64) = "itime_apply(c)";
        fn thread_time_c(now: *mut f64) -> c_int = "pnat_fn.time(now)";
        fn head_frame() = "hown_frame()";
        fn death_armed() -> c_int = "pdeath_armed";
        fn death_pass(tick: u64, controller: Address) -> c_int = "pdeath_pass(tick, controller)";
        fn death_why() -> CText = "pdeath_why";
        fn death_restore() = "pdeath_restore()";
        fn replay_armed() -> c_int = "uirep_armed";
        fn replay_pass(tick: u64) -> c_int = "uirep_pass(tick)";
        fn replay_why() -> CText = "uirep_why";
        fn replay_frame_c(tick: u64, why: *mut CText) -> c_int = "uirep_frame(tick, why)";
        fn replay_target_sweep(player: Address) = "uirep_target_sweep(player)";
        fn replay_restore() = "uirep_restore()";
        fn present_armed() -> c_int = "pres_armed";
        fn present_pass(tick: u64) -> c_int = "pres_pass(tick)";
        fn present_why() -> CText = "pres_why";
        fn present_restore() = "pres_restore()";
        fn body_armed() -> c_int = "pfbody_armed";
        fn body_pass(tick: u64, phase: c_int) -> c_int = "pfbody_pass(tick, phase)";
        fn body_guard(tick: u64) -> c_int = "pfbody_guard(tick)";
        fn body_why() -> CText = "pfbody_why";
        fn body_restore() = "pfbody_restore()";
        fn teleport_armed() -> c_int = "ptele_armed";
        fn teleport_pass(tick: u64) -> c_int = "ptele_pass(tick)";
        fn teleport_why() -> CText = "ptele_why";
        fn teleport_restore() = "ptele_restore()";
        fn foot_slots_armed() -> c_int = "pfslot_armed";
        fn foot_slots_pass(tick: u64) -> c_int = "pfslot_pass(tick)";
        fn foot_slots_frame() = "pfslot_frame()";
        fn foot_slots_why() -> CText = "pfslot_why";
        fn foot_slots_restore() = "pfslot_restore()";
        fn slots_pass(tick: u64) -> c_int = "pslot_pass(tick)";
        fn slots_replay(tick: u64) -> c_int = "pslot_replay(tick)";
        fn slots_why() -> CText = "pslot_why";
        fn slots_restore() = "pslot_restore()";
        fn scan_armed() -> c_int = "scl_armed";
        fn scan_frame_slot_one(now: f64) = "(void)scl_frame_slot(1, now)";
        fn deep_scan_on() -> c_int = "scm_scan_on";
        fn deep_scan_step(player: Address, now: f64) = "(void)scm_scan_step(player, now)";
        fn own_hud_restore() = "ophud_restore()";
        fn own_throttle_restore() = "othr_restore()";
        fn aim_restore() = "paim_restore()";
        fn area_jobs_restore() = "areaj_restore()";
        fn swarm_seed_restore() = "swseed_restore()";
        fn zone_pending_restore() = "zpend_restore()";
        fn anim_listeners_restore() = "animl_restore()";
        fn undock_screen_restore() = "udscr_restore()";
        fn faction_present_restore() = "fpres_restore()";
        fn company_accounts_restore() = "cacc_restore()";
        fn price_owner_restore() = "pown_restore()";
        fn escort_present_restore() = "esc_restore()";
        fn order_drag_restore() = "odrag_restore()";
        fn player_colours_restore() = "pcol_restore()";
        fn capture_requests() -> c_int = "pnat_capture_requests";
        fn counter(i: c_uint) -> i64 =
            "(long long)(i == 0 ? pnat_auth_routed : i == 1 ? pnat_auth_natural : i == 2 ? pnat_auth_override : i == 3 ? pnat_vf_hits[0] : i == 4 ? pnat_vf_hits[1] : i == 5 ? pnat_vf_hits[2] : i == 6 ? pnat_space_on : i == 7 ? pnat_space_off : i == 8 ? pnat_cursor_calls : i == 9 ? pnat_windows : i == 10 ? pnat_dispatched[0] : i == 11 ? pnat_dispatched[1] : i == 12 ? pnat_dispatched[2] : i == 13 ? pnat_refused : i == 14 ? pnat_refusal_dropped : i == 15 ? pnat_wrapped : i == 16 ? pnat_req_calls : i == 17 ? pnat_req_records : i == 18 ? pnat_ui_passes : i == 19 ? pnat_passes : pnat_async_failures)";
        fn natural() -> c_uint = "pnat_natural";
        fn assist() -> c_uint = "pnat_assist";
        fn stop_in_menu() -> c_uint = "pnat_stop_in_menu";
        fn x4_space() -> Address = "X4B(pnat_base, PNAT_SPACE_RVA)";
        fn own_space() -> Address = "(unsigned char *)pnat_space";
        fn router_entry(i: c_uint) -> Address = "X4B(pnat_base, PNAT_VTABLE) + 8 * pnat_vf_slots[i]";
        fn vf_orig(i: c_uint) -> Address = "(unsigned char *)pnat_vf_orig[i]";
        fn router_code(i: c_uint) -> Address = "(unsigned char *)(i == 0 ? pnat_vf6 : i == 1 ? pnat_vf7 : pnat_vf10)";
        fn patch_is_authority(i: c_uint) -> c_int = "pnat_patches[i].rva == PNAT_AUTHORITY_RVA";
        fn block_word(kind: c_uint, word: c_uint) -> u32 = "pnat_block_bits[kind][word]";
        fn set_block_word(kind: c_uint, word: c_uint, bits: u32) = "(void)(pnat_block_bits[kind][word] = bits)";
        fn clear_block_bits() = "(void)memset(pnat_block_bits, 0, sizeof(pnat_block_bits))";
        fn blocked_count() -> c_uint = "(unsigned)PNAT_BLOCKED_COUNT";
        fn blocked_kind(i: c_uint) -> c_uint = "pnat_blocked_ids[i].kind";
        fn blocked_id(i: c_uint) -> c_uint = "pnat_blocked_ids[i].id";
        fn blocked_name(i: c_uint) -> CText = "pnat_blocked_ids[i].name";
        fn count_refused() = "(void)InterlockedIncrement64(&pnat_refused)";
        fn range_active(slot: c_uint) -> u8 = "pnat_range_active[slot]";
        fn set_range_active(slot: c_uint, v: u8) = "(void)(pnat_range_active[slot] = v)";
        fn refusal_head() -> c_uint = "pnat_refusal_head";
        fn refusal_tail() -> c_uint = "pnat_refusal_tail";
        fn advance_refusal_head() = "(void)++pnat_refusal_head";
        fn advance_refusal_tail() = "(void)++pnat_refusal_tail";
        fn count_refusal_dropped() = "(void)InterlockedIncrement64(&pnat_refusal_dropped)";
        fn write_refusal(i: c_uint, tick: u64, kind: c_uint, id: c_uint, value: c_int) =
            "(void)(pnat_refusals[i].tick = tick, pnat_refusals[i].kind = kind, pnat_refusals[i].id = id, pnat_refusals[i].value = value)";
        fn refusal_tick(i: c_uint) -> u64 = "pnat_refusals[i].tick";
        fn refusal_kind(i: c_uint) -> c_uint = "pnat_refusals[i].kind";
        fn refusal_id(i: c_uint) -> c_uint = "pnat_refusals[i].id";
        fn refusal_value(i: c_uint) -> c_int = "pnat_refusals[i].value";
        fn fire_held(i: c_uint) -> u8 = "pnat_fire.held[i]";
        fn set_fire_held(i: c_uint, v: u8) = "(void)(pnat_fire.held[i] = v)";
        fn clear_fire_held() = "(void)memset(pnat_fire.held, 0, sizeof(pnat_fire.held))";
        fn fire_cursor() -> u8 = "pnat_fire.cursor";
        fn set_fire_cursor(v: u8) = "(void)(pnat_fire.cursor = v)";
        fn fire_primary() -> u8 = "pnat_fire.primary";
        fn set_fire_primary(v: u8) = "(void)(pnat_fire.primary = v)";
        fn count_fire_straight() = "(void)InterlockedIncrement64(&pnat_fire.straight)";
        fn count_fire_at_cursor() = "(void)InterlockedIncrement64(&pnat_fire.at_cursor)";
        fn set_fail_stage(why: CText) = "(void)(pnat_fail_stage = why)";
        fn count_async_failure() = "(void)InterlockedIncrement64(&pnat_async_failures)";
        fn count_pilot_failure() = "(void)InterlockedIncrement64(&pilot_failures)";
        fn live_now() -> c_long = "InterlockedCompareExchange(&pnat_live, 0, 0)";
        fn universe_global() -> Address = "X4B(pnat_base, PNAT_UNIVERSE)";
        fn universe_none_player() -> Address = "X4B(pnat_base, PNAT_UNIVERSE_NONE)";
        fn universe_player_at(universe: Address) -> Address = "universe + 0x230";
        fn assist_suspended_at(player: Address) -> Address = "player + 0x6aad";
        fn activity_at(player: Address) -> Address = "player + 0x6ab4";
        fn ship_flag_at(ship: Address) -> Address = "ship + 0xd1";
        fn assist_call(controller: Address) -> u8 =
            "((unsigned char (*)(void *, unsigned char))(*(void ***)controller)[49])(controller, 0)";
        fn route_controller() -> Address = "(unsigned char *)pnat_route_controller";
        fn slots_authority_c(controller: Address, answer: *mut u8) -> c_int = "pslot_authority(controller, answer)";
        fn count_auth_routed() = "(void)InterlockedIncrement64(&pnat_auth_routed)";
        fn count_auth_override() = "(void)InterlockedIncrement64(&pnat_auth_override)";
        fn count_auth_natural() = "(void)InterlockedIncrement64(&pnat_auth_natural)";
        fn stock_cursor(controller: Address) = "pstk_cursor(controller)";
        fn cursor_original(controller: Address) = "pnat_fn.cursor_original(controller)";
        fn count_cursor_call() = "(void)InterlockedIncrement64(&pnat_cursor_calls)";
        fn count_window() = "(void)InterlockedIncrement64(&pnat_windows)";
        fn state_handler(id: c_int, active: u8) = "pnat_fn.state_handler(id, active)";
        fn range_handler(id: c_int, value: f32) = "pnat_fn.range_handler(id, value)";
        fn throttle_lock() -> u8 = "*PNAT_U8(PNAT_THROTTLE_LOCK)";
        fn setpoint() -> f32 = "*PNAT_F32(PNAT_SETPOINT)";
        fn set_base_setpoint(v: f32) = "(void)(*PNAT_F32(PNAT_BASE_SETPOINT) = v)";
        fn set_key_accelerate(v: u8) = "(void)(*PNAT_U8(PNAT_KEY_ACCEL) = v)";
        fn set_key_decelerate(v: u8) = "(void)(*PNAT_U8(PNAT_KEY_DECEL) = v)";
        fn axis_last() -> f32 = "*PNAT_F32(PNAT_AXIS_LAST)";
        fn set_hold(v: f64) = "(void)(*(volatile double *)(X4B(pnat_base, PNAT_HOLD)) = v)";
        fn key_reverse() -> u8 = "*PNAT_U8(PNAT_KEY_REVERSE)";
        fn set_key_reverse(v: u8) = "(void)(*PNAT_U8(PNAT_KEY_REVERSE) = v)";
        fn throttle(value: f32, a: c_char, b: c_char, c: c_char) = "pnat_fn.throttle(value, a, b, c)";
        fn config_global() -> Address = "X4B(pnat_base, PNAT_CONFIG)";
        fn wheel_step_at(config: Address) -> Address = "config + 0x6c";
        fn set_full_stop() = "(void)(*PNAT_U8(PNAT_FULL_STOP) = 1)";
        fn match_reset() = "pnat_fn.match_reset()";
        fn count_dispatched(kind: c_uint) = "(void)InterlockedIncrement64(&pnat_dispatched[kind])";
        fn count_wrapped() = "(void)InterlockedIncrement64(&pnat_wrapped)";
        fn stock_dispatch(kind: c_uint, map: Address, id: c_int, value: u32) = "pstk_dispatch(kind, map, id, value)";
        fn action_handler() -> Address = "X4B(pnat_base, PNAT_ACTION_HANDLER)";
        fn state_handler_x4() -> Address = "X4B(pnat_base, PNAT_STATE_HANDLER)";
        fn range_handler_x4() -> Address = "X4B(pnat_base, PNAT_RANGE_HANDLER)";
        fn space_original(context: c_int, active: u8) = "pnat_fn.space_original(context, active)";
        fn stock_space(active: u8) = "pstk_space(active)";
        fn steering_lead() -> f64 = "*(volatile double *)(X4B(pnat_base, PNAT_LEAD))";
        fn set_steering_timer(i: c_uint, v: f64) = "(void)(((volatile double *)(X4B(pnat_base, PNAT_TIMERS)))[i] = v)";
        fn mouse_switch(input: Address) -> u8 = "((volatile unsigned char *)input)[0x9053]";
        fn options_global() -> Address = "X4B(pnat_base, PNAT_OPTIONS)";
        fn persistent_steering(options: Address) -> u8 =
            "pnat_fn.option(options + 0x118, (const char *)(X4B(pnat_base, PNAT_PERSISTENT_NAME)), 0)";
        fn steer_saved() -> u8 = "*PNAT_U8(PNAT_STEER_SAVED)";
        fn set_steer_saved(v: u8) = "(void)(*PNAT_U8(PNAT_STEER_SAVED) = v)";
        fn direct_saved() -> u8 = "*PNAT_U8(PNAT_DIRECT_SAVED)";
        fn set_direct_saved(v: u8) = "(void)(*PNAT_U8(PNAT_DIRECT_SAVED) = v)";
        fn steer_mode(input: Address, v: c_char) = "pnat_fn.steer_mode((void *)input, v)";
        fn steer_direct(input: Address, v: c_char) = "pnat_fn.steer_direct((void *)input, v)";
        fn steer_reset(input: Address) = "pnat_fn.steer_reset((void *)input, 0)";
        fn set_space_flag(input: Address, v: u8) = "(void)(((volatile unsigned char *)input)[0x9064] = v)";
        fn set_flight_input_on(input: Address, v: u8) = "(void)(((volatile unsigned char *)input)[0x9062] = v)";
        fn steering_on(input: Address) -> u8 = "((volatile unsigned char *)input)[0x9056]";
        fn set_steering_on(input: Address, v: u8) = "(void)(((volatile unsigned char *)input)[0x9056] = v)";
        fn direct_on(input: Address) -> u8 = "((volatile unsigned char *)input)[0x9058]";
        fn set_direct_on(input: Address, v: u8) = "(void)(((volatile unsigned char *)input)[0x9058] = v)";
        fn cursor_object(input: Address) -> Address = "*(unsigned char **)(input + 0x8fe0)";
        fn cursor_steering_off(cursor: Address) = "((void (*)(void *, char))(*(void ***)cursor)[1])(cursor, 0)";
        fn cursor_direct_off(cursor: Address) = "((void (*)(void *, char))(*(void ***)cursor)[2])(cursor, 0)";
        fn clear_steering_words() =
            "(void)(*(volatile uint64_t *)(X4B(pnat_base, 0x2f4b750)) = 0, *(volatile uint64_t *)(X4B(pnat_base, 0x2f4b788)) = 0, *(volatile uint64_t *)(X4B(pnat_base, 0x2f4b720)) = 0, *(volatile uint64_t *)(X4B(pnat_base, 0x2f4b794)) = 0, *(volatile uint32_t *)(X4B(pnat_base, 0x2f4b758)) = 0, *(volatile uint32_t *)(X4B(pnat_base, 0x2f4b728)) = 0, *(volatile uint32_t *)(X4B(pnat_base, 0x2f4b790)) = 0)";
        fn controller_for_key() -> Address = "(unsigned char *)pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY))";
        fn refresh(on: c_char) = "pnat_fn.refresh(on)";
        fn count_space_on() = "(void)InterlockedIncrement64(&pnat_space_on)";
        fn count_space_off() = "(void)InterlockedIncrement64(&pnat_space_off)";
        fn pilot_armed() -> c_int = "pilot_armed";
        fn pilot_suppress() -> c_uint = "pilot_suppress";
        fn has_refresh_c() -> c_int = "pnat_fn.refresh != NULL";
        fn has_handoff_c() -> c_int = "pstk_fn.handoff != NULL";
        fn source_is_wire_c() -> c_int = "pilot_source == PILOT_SOURCE_WIRE";
        fn set_mode(v: c_uint) = "(void)(pnat_mode = v)";
        fn set_capture_requests(v: c_int) = "(void)(pnat_capture_requests = v)";
        fn set_armed(v: c_int) = "(void)(pnat_armed = v)";
        fn arm_why_at() -> *mut c_char = "pstk_arm_why";
        fn arm_why_bytes() -> usize = "sizeof(pstk_arm_why)";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn local_slot() -> u32 = "stats.slot";
        fn ui_thread_id() -> u32 = "ui_thread";
        fn slots_arm_using(slots: c_uint) -> c_int = "pslot_arm_using(slots)";
        fn stock_arm_reset(capture: c_int, slots: c_uint) =
            "(void)(pstk_capturing = capture != 0, pstk_slot = 1, pilot_stock_slots = slots, pstk_slot_mask = slots, pstk_capture_slot = capture ? stats.slot : 0, pstk_scope_slot = 0, memset(&pstk_build, 0, sizeof(pstk_build)), memset(pstk_ring, 0, sizeof(pstk_ring)), memset(pstk_locals, 0, sizeof(pstk_locals)), memset(pstk_axis_drives, 0, sizeof(pstk_axis_drives)), pstk_held_set = 0, pstk_held_back = 0, pstk_held_last = \"-\", pstk_fly_start(), memset(pstk_held_states, 0, sizeof(pstk_held_states)), memset(pstk_held_ranges, 0, sizeof(pstk_held_ranges)), pstk_releases = pstk_released_events = 0, memset(pstk_slot_frames, 0, sizeof(pstk_slot_frames)), pstk_capture_start = pstk_first_apply = pstk_cursor_tick = 0, pstk_flight = 0, pstk_flight_known = 0, pstk_local_active = -1, pstk_cursor_live_set = 0)";
        fn pins_checked() -> c_int = "pnat_pins_checked";
        fn set_pins_checked(v: c_int) = "(void)(pnat_pins_checked = v)";
        fn stock_pins_checked() -> c_int = "pstk_pins_checked";
        fn set_stock_pins_checked(v: c_int) = "(void)(pstk_pins_checked = v)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn cursor_prologue_intact() -> c_int =
            "!memcmp((const void *)pnat_cursor_trampoline, X4P(PNAT_CURSOR_RVA), sizeof(pnat_cursor_prologue)) && !memcmp(pnat_cursor_prologue, X4P(PNAT_CURSOR_RVA), sizeof(pnat_cursor_prologue))";
        fn set_base_to_image() = "(void)(pnat_base = image)";
        fn set_native_refresh(a: Address) = "(void)(pnat_fn.refresh = (void (*)(char))a)";
        fn set_native_controller(a: Address) = "(void)(pnat_fn.controller = (void *(*)(void *))a)";
        fn set_native_option(a: Address) =
            "(void)(pnat_fn.option = (unsigned char (*)(void *, const char *, unsigned char))a)";
        fn set_native_steer_mode(a: Address) = "(void)(pnat_fn.steer_mode = (void (*)(void *, char))a)";
        fn set_native_steer_direct(a: Address) = "(void)(pnat_fn.steer_direct = (void (*)(void *, char))a)";
        fn set_native_steer_reset(a: Address) = "(void)(pnat_fn.steer_reset = (void (*)(void *, char))a)";
        fn set_native_throttle(a: Address) = "(void)(pnat_fn.throttle = (void (*)(float, char, char, char))a)";
        fn set_native_match_reset(a: Address) = "(void)(pnat_fn.match_reset = (void (*)(void))a)";
        fn set_native_state_handler(a: Address) = "(void)(pnat_fn.state_handler = (void (*)(int, unsigned char))a)";
        fn set_native_range_handler(a: Address) = "(void)(pnat_fn.range_handler = (void (*)(int, float))a)";
        fn set_native_space_original(a: Address) =
            "(void)(pnat_fn.space_original = (void (*)(int, unsigned char))a)";
        fn set_native_own_functions() =
            "(void)(pnat_fn.cursor_original = (void (*)(void *))pnat_cursor_trampoline, pnat_fn.time = pnat_time_tls)";
        fn set_stock_handoff(a: Address) = "(void)(pstk_fn.handoff = (pstk_handoff_fn)a)";
        fn set_stock_release(a: Address) = "(void)(pstk_fn.release = (pstk_release_fn)a)";
        fn set_stock_started(a: Address) = "(void)(pstk_fn.started = (pstk_event_fn)a)";
        fn set_stock_stopped(a: Address) = "(void)(pstk_fn.stopped = (pstk_event_fn)a)";
        fn set_stock_curve(a: Address) = "(void)(pstk_fn.curve = (pstk_curve_fn)a)";
        fn set_stock_authority(a: Address) = "(void)(pstk_fn.authority = (unsigned char (*)(void *))a)";
        fn set_stock_aim(a: Address) = "(void)(pstk_fn.aim = (pstk_aim_fn)a)";
        fn set_stock_transform(a: Address) = "(void)(pstk_fn.transform = (pstk_transform_fn)a)";
        fn set_stock_ship(a: Address) = "(void)(pstk_fn.ship = (pstk_ship_fn)a)";
        fn set_stock_ray(a: Address) = "(void)(pstk_fn.ray = (pstk_ray_fn)a)";
        fn set_stock_own_zone() = "(void)(pstk_fn.zone = pstk_zone_native)";
        fn set_view_fov(a: Address) = "(void)(pview_fn.fov = (float (*)(void *))a)";
        fn set_view_floating(a: Address) = "(void)(pview_fn.floating = (unsigned char (*)(void))a)";
        fn set_view_own_portable() = "(void)(pview_fn.portable = world_identity_portable)";
        fn set_stock_handler_addresses() =
            "for (unsigned i = 0; i < PSTK_HANDLERS; i++) { pstk_handler_ptrs[i] = X4P(pstk_handlers[i]); } pkey_use_image();";
        fn slots_use_image() = "pslot_use_image()";
        fn item_key_pins() -> c_int = "pkey_pins()";
        fn slots_pins() -> c_int = "pslot_pins()";
        fn construct_pins() -> c_int = "vps_pins()";
        fn players_pins() -> c_int = "vpl_pins()";
        fn aim_slot() -> Address = "X4B(pnat_base, PSTK_SHOOT_VTABLE) + 8 * PSTK_AIM_SLOT";
        fn aim_original() -> Address = "(unsigned char *)pstk_fn.aim";
        fn own_aim() -> Address = "(unsigned char *)pstk_aim";
        fn set_aim_installed(v: c_int) = "(void)(pstk_aim_installed = v)";
        fn set_aim_on(v: c_long) = "(void)InterlockedExchange(&pstk_aim_on, v)";
        fn callbacks_begin_at(input: Address) -> Address = "input + 0x10";
        fn callbacks_end_at(input: Address) -> Address = "input + 0x18";
        fn count_request_call() = "(void)InterlockedIncrement64(&pnat_req_calls)";
        fn count_request_record() = "(void)InterlockedIncrement64(&pnat_req_records)";
        fn request_tick() -> u64 = "pnat_req_tick";
        fn set_request_tick(tick: u64) = "(void)(pnat_req_tick = tick)";
        fn request_mask() -> c_uint = "pnat_req_mask";
        fn set_request_mask(mask: c_uint) = "(void)(pnat_req_mask = mask)";
        fn request_value(i: c_uint) -> f32 = "pnat_req_values[i]";
        fn set_request_value(i: c_uint, value: f32) = "(void)(pnat_req_values[i] = value)";
        fn set_record_q(r: Address, i: c_uint, fraction: f32) =
            "(void)(((pilot_record *)(void *)r)->q[i] = pilot_quantize(fraction))";
        fn mark_record_requests(r: Address) = "(void)(((pilot_record *)(void *)r)->mode |= PILOT_MODE_REQUESTS)";
    }
    constants {
        PNAT_MODE_NATIVE = MODE_NATIVE;
        PNAT_MODE_STOCK = MODE_STOCK;
        PNAT_ACTION = KIND_ACTION;
        PNAT_STATE = KIND_STATE;
        PNAT_RANGE = KIND_RANGE;
        PNAT_KINDS = KINDS;
        PNAT_REFUSAL_RING = REFUSAL_RING;
        PSTK_ACTION = KIND_ACTION;
        PSTK_STATE = KIND_STATE;
        PSTK_RANGE = KIND_RANGE;
        PILOT_SLOTS = PILOT_SLOTS;
        PNAT_SLOTS_ROUTED = ROUTED_SLOTS;
        PNAT_PATCH_COUNT = PATCH_COUNT;
        PILOT_SUPPRESS_LEAD = SUPPRESS_LEAD_TICKS;
        PNAT_FLIGHT = FLIGHT.rva;
        PNAT_AUTOPILOT = AUTOPILOT.rva;
        PNAT_HIGHWAY = HIGHWAY.rva;
        PNAT_STOP_IN_MENU = STOP_IN_MENU.rva;
        PNAT_COUNTER = DEACTIVATIONS.rva;
        PNAT_CONTEXTS = CONTEXTS_REQUESTED.rva;
        PNAT_INPUT = INPUT.rva;
    }
    layouts {
        type pnat_node = Node { parent: parent, left: left, right: right, color: _color, spare: _spare, key: key,
                                spare2: _spare2, handler: handler };
        type pilot_record = PilotRecord {};
    }
    c_includes {

        "players/input/pilot_native/c_kept.h";
        "players/input/pilot_native/c_shared_suit.h";
    }
}
