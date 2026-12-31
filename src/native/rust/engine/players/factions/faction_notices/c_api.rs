//! What the C unit sees of faction notices while C code still reads it (tools/dev/rust_shell.py), its calls into
//! X4 (PostEvent) and its C neighbours: the sites' tables, the per-thread records and the stub targets (C data,
//! c_shared.h / c_kept.h), pilot_inputs' pilot ships, pilot_slots' players and scopes, ui_trade's owners and
//! player faction cell, mission_owners' faction scope, the shared listeners' forward, view_points' block swap.
use x4::c::*;
use x4::data::{component, event_source};
use x4::hook::Code;
use x4::patch::CodePage;
use x4::{Address, CText, Row, image};

use super::state::STATE;
use super::status_write;
use super::types::*;
use super::{
    lua_export, notices_arm, originals_read, posts_apply, questions_resolve, sites_encode, sites_verify,
};

/// A C test's owner of an object (fnot_owner_test's type).
pub type OwnerTestFn = extern "C" fn(*mut void) -> *mut void;
/// A C test's PostEvent: (target, event, time, immediate) (fnot_post_test's type).
pub type PostTestFn = extern "C" fn(*mut u8, *mut u8, f64, u8);
/// A C test's scope-and-forward step: (slot, event, time) (fnot_told_test's type).
pub type ToldTestFn = extern "C" fn(c_uint, *mut u8, f64);
/// X4's PostEvent as C casts it: (source, event, time, immediate), its answer unused.
type PostEventFn = extern "C" fn(*mut void, *mut void, f64, u8);

/// An object's owner by a C test's stand-in.
pub fn owner_by_test(test: OwnerTestFn, object: Address) -> Address {
    at(test(object.as_c().cast()))
}

/// A post by a C test's stand-in.
pub fn post_by_test(test: PostTestFn, target: Address, event: Address, time: f64, immediate: u8) {
    test(target.as_c(), event.as_c(), time, immediate);
}

/// X4's PostEvent on `target` (fnot_x4_post's own call, X4P(FNOT_POST_EVENT)).
pub fn post_event(target: Address, event: Address, time: f64, immediate: u8) {
    let post =
        image::address(event_source::function::POST_EVENT.rva).as_c_fn::<PostEventFn>().expect("PostEvent");
    post(target.as_c().cast(), event.as_c().cast(), time, immediate);
}

/// The scope-and-forward step by a C test's stand-in.
pub fn told_by_test(test: ToldTestFn, k: u32, event: Address, time: f64) {
    test(k, event.as_c(), time);
}

/// Our page (fnot_page), None before one was allocated.
pub fn code_page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(STATE.page.get().as_c())
}

/// A page's start as an address (C's `unsigned char *`).
pub fn page_address(page: CodePage<PAGE_BYTES>) -> Address {
    at(page.as_c())
}

/// C's `(intptr_t)a - (intptr_t)b`.
pub fn distance(a: Address, b: Address) -> i64 {
    (a.value() as isize as i64).wrapping_sub(b.value() as isize as i64)
}

/// The image base (C's `image`), null before the gate verified X4.
pub fn image_base() -> Address {
    at(image::base())
}

/// Stub i's function as the stub holds it (fnot_targets[i], C data in c_kept.h naming the exports).
pub fn target_value(i: u32) -> u64 {
    Code::from_c(target_c(i).value() as *const core::ffi::c_void).expect("fnot_targets").address().value()
        as u64
}

/// An inline question's bytes as X4 has them (fnot_inline_original).
pub fn inline_original() -> [u8; INLINE_BYTES] {
    core::array::from_fn(|i| inline_byte(i as c_uint))
}

/// view_points' 16-byte block compare-and-swap of a site's bytes; true swapped.
pub fn view_cas(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    is(view_cas_c(rva, expected.as_ptr(), value.as_ptr(), expected.len() as c_uint))
}

/// The part of mpp_status's row (fnot_status: status_continue, status_end).
fn status_part(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

/// An address C hands over, as ours.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

x4::c_api! {
    module "players/factions/faction_notices" prefix x4fnot;
    state {
        fnot_aside: Volatile<i64> = STATE.aside;
        fnot_asked: Volatile<i64> = STATE.asked;
        fnot_attacked: Volatile<i64> = STATE.attacked;
        fnot_attacked_on: c_int = STATE.attacked_on;
        fnot_away: Volatile<i64> = STATE.away;
        fnot_company_answers: Volatile<i64> = STATE.company_answers;
        fnot_crossed: Volatile<i64> = STATE.crossed;
        fnot_forwarded: Volatile<i64> = STATE.forwarded;
        fnot_installed: c_int = STATE.installed;
        fnot_moved: Volatile<i64> = STATE.moved;
        fnot_owner_test: Option<extern "C" fn(*mut void) -> *mut void> = STATE.owner_test;
        fnot_page: Address = STATE.page;
        fnot_pins_checked: c_int = STATE.pins_checked;
        fnot_post_test: Option<extern "C" fn(*mut u8, *mut u8, f64, u8)> = STATE.post_test;
        fnot_posted: Volatile<i64> = STATE.posted;
        fnot_stage: CText = STATE.stage;
        fnot_told_test: Option<extern "C" fn(c_uint, *mut u8, f64)> = STATE.told_test;
        fnot_unscoped: Volatile<i64> = STATE.unscoped;
    }
    functions {
        #[hook] fn fnot_q0(object: *mut void) -> u8 = questions_resolve::is_players(0, at(object));
        #[hook] fn fnot_q1(object: *mut void) -> u8 = questions_resolve::is_players(1, at(object));
        #[hook] fn fnot_q2(object: *mut void) -> *mut void = questions_resolve::owner(2, at(object)).as_c().cast();
        #[hook] fn fnot_q3(object: *mut void) -> *mut void = questions_resolve::owner(3, at(object)).as_c().cast();
        #[hook] fn fnot_q4(object: *mut void) -> *mut void = questions_resolve::owner(4, at(object)).as_c().cast();
        #[hook] fn fnot_q5(object: *mut void) -> *mut void = questions_resolve::owner(5, at(object)).as_c().cast();
        #[hook] fn fnot_q6(object: *mut void) -> *mut void = questions_resolve::owner(6, at(object)).as_c().cast();
        #[hook] fn fnot_q7(object: *mut void) -> *mut void = questions_resolve::owner(7, at(object)).as_c().cast();
        #[hook] fn fnot_q8(object: *mut void) -> *mut void = questions_resolve::owner(8, at(object)).as_c().cast();
        #[hook] fn fnot_q9(object: *mut void) -> *mut void = questions_resolve::owner(9, at(object)).as_c().cast();
        #[hook] fn fnot_q10(object: *mut void) -> *mut void = questions_resolve::owner(10, at(object)).as_c().cast();
        #[hook] fn fnot_q11(object: *mut void) -> *mut void = questions_resolve::owner(11, at(object)).as_c().cast();
        #[hook] fn fnot_q12(object: *mut void) -> *mut void = questions_resolve::owner(12, at(object)).as_c().cast();
        #[hook] fn fnot_q13(object: *mut void) -> *mut void = questions_resolve::owner(13, at(object)).as_c().cast();
        #[hook] fn fnot_q14(object: *mut void) -> *mut void = questions_resolve::owner(14, at(object)).as_c().cast();
        #[hook] fn fnot_q15(object: *mut void) -> *mut void = questions_resolve::owner(15, at(object)).as_c().cast();
        #[hook] fn fnot_q16(object: *mut void) -> *mut void = questions_resolve::owner(16, at(object)).as_c().cast();
        #[hook] fn fnot_q17(object: *mut void) -> *mut void = questions_resolve::owner(17, at(object)).as_c().cast();
        #[hook] fn fnot_q18(object: *mut void) -> *mut void = questions_resolve::owner(18, at(object)).as_c().cast();
        #[hook] fn fnot_q19(object: *mut void) -> *mut void = questions_resolve::owner(19, at(object)).as_c().cast();
        #[hook] fn fnot_p0(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(0, at(source), at(event), time, immediate);
        #[hook] fn fnot_p1(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(1, at(source), at(event), time, immediate);
        #[hook] fn fnot_p2(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(2, at(source), at(event), time, immediate);
        #[hook] fn fnot_p3(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(3, at(source), at(event), time, immediate);
        #[hook] fn fnot_p4(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(4, at(source), at(event), time, immediate);
        #[hook] fn fnot_p5(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(5, at(source), at(event), time, immediate);
        #[hook] fn fnot_p6(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(6, at(source), at(event), time, immediate);
        #[hook] fn fnot_p7(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(7, at(source), at(event), time, immediate);
        #[hook] fn fnot_p8(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(8, at(source), at(event), time, immediate);
        #[hook] fn fnot_p9(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(9, at(source), at(event), time, immediate);
        #[hook] fn fnot_p10(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(10, at(source), at(event), time, immediate);
        #[hook] fn fnot_p11(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(11, at(source), at(event), time, immediate);
        #[hook] fn fnot_p12(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(12, at(source), at(event), time, immediate);
        #[hook] fn fnot_p13(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(13, at(source), at(event), time, immediate);
        #[hook] fn fnot_p14(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(14, at(source), at(event), time, immediate);
        #[hook] fn fnot_p15(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(15, at(source), at(event), time, immediate);
        #[hook] fn fnot_p16(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(16, at(source), at(event), time, immediate);
        #[hook] fn fnot_p17(source: *mut u8, event: *mut u8, time: f64, immediate: u8) =
            posts_apply::post(17, at(source), at(event), time, immediate);
        fn fnot_arm(attacked: c_int) -> c_int = flag(notices_arm::arm(is(attacked)));
        fn fnot_restore() = notices_arm::restore();
        fn fnot_overlaps(source: *const void, bytes: usize) -> c_int =
            flag(originals_read::overlaps(at(source), bytes));
        fn fnot_unpatch_copy(source: *const void, copy: *mut void, bytes: usize) =
            originals_read::unpatch_copy(at(source), slice_mut(copy.cast::<u8>(), bytes));
        fn fnot_status(out: *mut c_char, capacity: usize) -> c_int = status_part(out, capacity);
        fn fnot_pins() -> c_int = flag(sites_verify::pins());
        fn fnot_site_rva(i: c_uint) -> c_uint = sites_encode::site_rva(i);
        fn fnot_site_size(i: c_uint) -> c_uint = sites_encode::site_size(i);
        fn fnot_state() -> c_int = sites_verify::state();
        fn fnot_stubs_intact() -> c_int = flag(sites_verify::stubs_intact());
    }
    lua {
        lua_faction_notices = lua_export::faction_notices;
    }
    imports {
        fn question_rva(i: c_uint) -> u32 = "fnot_questions[i].rva";
        fn question_is_call(i: c_uint) -> u8 = "fnot_questions[i].call";
        fn question_answers(i: c_uint) -> u8 = "fnot_questions[i].answer";
        fn post_rva(i: c_uint) -> u32 = "fnot_posts[i].rva";
        fn post_first(i: c_uint) -> c_uint = "(unsigned)fnot_posts[i].first";
        fn post_count(i: c_uint) -> c_uint = "(unsigned)fnot_posts[i].count";
        fn post_pin_holds(i: c_uint) -> c_int =
            "hash_ok(X4P(fnot_posts[i].pin), fnot_posts[i].pin_size, fnot_posts[i].sha)";
        fn inline_byte(i: c_uint) -> u8 = "fnot_inline_original[i]";
        fn target_c(i: c_uint) -> Opaque = "fnot_targets[i]";
        fn cell_test_set() -> c_int = "fnot_cell_test != NULL";
        fn cell_from_test() -> Address = "(unsigned char *)fnot_cell_test()";
        fn player_faction_cell() -> Address = "(unsigned char *)uitrade_player_faction()";
        fn slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn trade_owner(object: Address) -> Address = "(unsigned char *)uitrade_owner(object)";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn pilot_slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn pilot_slot_dead(i: c_uint) -> c_int = "pilot_slots[i].dead";
        fn pilot_slot_runtime(i: c_uint) -> u64 = "pilot_slots[i].runtime";
        fn slot_one_player() -> Address = "pslot_p1";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "(unsigned char *)pslots[k].ship";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_runtime(k: c_uint) -> u64 = "pslots[k].runtime";
        fn component_of(runtime: u64) -> Address = "uirep_component(runtime)";
        fn stock_scope_slot() -> c_uint = "pstk_scope_slot";
        fn slots_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn slots_leave(k: c_uint) = "(void)pslot_leave(k)";
        fn mission_faction_enter(k: c_uint) -> c_int = "mpp_faction_enter(k)";
        fn mission_faction_leave(k: c_uint) = "mpp_faction_leave(k)";
        fn forward_shared(k: c_uint, event: Address, time: f64) = "pvehk_forward(k, event, time)";
        fn forward_on() -> c_int = "pvehk_forward_on";
        fn are_deliveries_ours() -> c_int = "pvehk_events_more";
        fn view_cas_c(rva: u32, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "view_cas_bytes(rva, expected, value, n)";
        fn pnat_base() -> Address = "pnat_base";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    c_vars {
        #[thread_own] records: [Record; 20] = "fnot_records";
        #[thread_own] seq: u32 = "fnot_seq";
    }
    constants {
        PILOT_SLOTS = LAST_SLOT;
        FNOT_POST_EVENT = event_source::function::POST_EVENT.rva;
        FNOT_IS_PLAYERS = component::proposed::function::IS_PLAYER_OWNED.rva;
        FNOT_PAGE = PAGE_BYTES;
        FNOT_STUB = STUB_BYTES;
        FNOT_QUESTIONS = QUESTIONS;
        FNOT_POSTS = POSTS;
        FNOT_ATTACKED = ATTACKED;
        FNOT_ATTACKED_POST = ATTACKED_POST;
        FNOT_SITES = SITES;
    }
    layouts {
        type fnot_record = Record { object: object, company: company, seq: seq, yes: yes };
    }
    c_includes {
        "players/factions/faction_notices/c_shared_cell.h";
        "players/factions/faction_notices/c_kept.h";
    }
}
