//! What the C unit sees of mission owners while C code still reads it (tools/dev/rust_shell.py); the neighbours'
//! C it reads and calls (pilot_slots, pilot_inputs, pilot_stock, pilot_death, script_rng, cue_name, ui_missions,
//! ui_replay, ui_trade, speech_local, mission_waypoint, offer_discovery, faction_notices, view_scenes, the gate);
//! and the views of C buffers, out-parameters and function pointers the module needs.
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, Cell, data};

use super::actor_apply;
use super::commands;
use super::state::STATE;
use super::types;
use super::types::{ACTOR_WINDOW, GONE_KEEP, GoneRec};
use super::types::{
    AI_ABOARD_DEPTH, ASK_ROWS, CREATE_SITES, DEPTH, FIRST, FIRST_SEEN, FRAME_A1, FRAME_AI_SHOW,
    FRAME_AI_SHOW_SHIFT, FRAME_FACTION, FRAME_GEN1, FRAME_NOTICE, FRAME_OUTER_SHIFT, FRAME_OWNED,
    FRAME_OWNED1, FRAME_SHOWN, FRAME_SWITCH, FRAME_SWITCH_A1, FRAME_TREE, FRAME_WATCH, MISSIONS_MAX,
    NOTICE_ROWS, NOTICE_SCRIPTS, NoticeRow, OWNERS, OwnerRec, PAGE_BYTES, PLACE_DENIED_SCRIPTS,
    SCHED_BRANCH_STUB_BYTES, SCHED_SITES, SCHED_STUBS, SHOWN, SLOT_MASK, SLOT_ONCE, SLOTS, SWITCH_ROWS,
    ShownRec, TREE_WATCH,
};
use super::{
    active_apply, active_set, ai_frames_resolve, calls_apply, claims_set, course_apply, faction_apply,
    frames_resolve, hold_apply, hooks_install, hooks_restore, leak_latch, lua_export, mod_events_resolve,
    notice_rows_write, notices_resolve, offers_set, owners_find, pay_apply, place_latch, place_resolve,
    roots_latch, scripts_find, slot1_active_apply, status_write, story_latch, switch_rows_write,
    table_decode, table_encode, ties_apply,
};

/// ui_missions' UIMIS_MISSION_SIZE: one entry of the mission manager's missions vector (compared with C).
pub const MISSION_ENTRY_BYTES: usize = 0x5d0;
/// ui_missions' UIMIS_OFFER_SIZE: one entry of the mission manager's list of offers (compared with C).
pub const OFFER_ENTRY_BYTES: usize = 0x350;
/// cue_name's CUE_PATH_NAME_MAX: a name of this many bytes or more is refused (the name buffers' size).
pub const NAME_BYTES: usize = 512;
/// cue_name's CUE_PATH_TEXT: a story path this long or longer is refused.
pub const PATH_TEXT_BYTES: usize = 1024;
/// The buffer npc_string_with fills with a script module's name (mpp_cue_of_module's `name[96]`).
pub const MODULE_NAME_BYTES: usize = 96;
/// script_rng's SR_CUE: a frame whose source is a cue's own event.
pub const FRAME_SOURCE_CUE: u32 = 5;
/// script_rng's SCRIPT_RNG_MD: an MD frame's kind.
pub const FRAME_KIND_MD: u32 = 2;

/// The player faction's cell through the kept C part's mpp_faction_cell (C calls it unchecked); None for NULL.
pub fn faction_cell() -> Option<Word<usize>> {
    Word::from_c(faction_cell_now().cast::<usize>())
}

/// Slot k's faction through mpp_faction_of (C calls it unchecked).
pub fn faction_of(k: u32) -> Opaque {
    STATE.faction_of.get().expect("mpp_faction_of")(k)
}

/// sample_read of 8 bytes; None when unreadable.
pub fn sample_u64(at: Address) -> Option<u64> {
    let mut value = 0u64;
    (sample_read_u64(at, &mut value) != 0).then_some(value)
}

/// sample_read of 4 bytes; None when unreadable.
pub fn sample_u32(at: Address) -> Option<u32> {
    let mut value = 0u32;
    (sample_read_u32(at, &mut value) != 0).then_some(value)
}

/// `(void)sample_read(at, &cell, 8)`: the cell keeps what sample_read leaves there when it fails.
pub fn sample_into(at: Address, cell: &Cell<u64>) {
    sample_read_to(at, cell.as_ptr());
}

/// script_rng_read of 8 bytes; None when unreadable.
pub fn script_u64(at: Address) -> Option<u64> {
    let mut value = 0u64;
    (script_read_u64(at, &mut value) != 0).then_some(value)
}

/// cue_string_with(read_local, at, out, sizeof out, &size): the length, <= 0 none.
pub fn cue_string_at(at: usize, out: &mut [u8]) -> i32 {
    cue_string(at, out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// npc_string_with(uimis_read, at, out, sizeof out): non-zero when read.
pub fn npc_string_at(at: usize, out: &mut [u8]) -> i32 {
    npc_string(at, out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// cue_fnv(CUE_FNV_BASIS, text, n): a path's key.
pub fn key_of(text: &[u8]) -> u64 {
    cue_key(text.as_ptr().cast::<c_char>(), text.len())
}

/// The running image's base (C's `image`, for the unwind entry and plain reads of X4's code).
pub fn image_base() -> Address {
    Address::new(x4::image::base() as usize)
}

/// The hooks' page as a code page (mpp_page); None before one was found.
pub fn page() -> Option<x4::patch::CodePage<PAGE_BYTES>> {
    x4::patch::CodePage::from_c(STATE.page.get().as_c())
}

/// Keep the page found (mpp_page = p).
pub fn set_page(page: x4::patch::CodePage<PAGE_BYTES>) {
    STATE.page.set(Address::new(page.as_c() as usize));
}

/// strtoull(text, &end, 10) with C's `end && !*end`: (fully consumed, the value).
pub fn decimal_of(text: CText) -> (bool, u64) {
    let mut id = 0u64;
    let whole = parse_decimal(text, &mut id) != 0;
    (whole, id)
}

/// A neighbour's status part written at the row's end (C's `status_counted(&row, f(status_at, status_room))`).
pub fn status_part(part: extern "C" fn(*mut c_char, usize) -> c_int) -> impl FnOnce(&mut [u8]) -> c_int {
    move |out: &mut [u8]| part(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// view_scenes' VIEW_SCENE_ASK rows into `out`.
pub fn ask_rows_into(out: &mut [u8]) -> c_int {
    ask_text(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// A C text and its length as bytes; None for NULL.
fn text_of<'a>(text: *const c_char, length: usize) -> Option<&'a [u8]> {
    if text.is_null() { None } else { Some(slice(text.cast::<u8>(), length)) }
}

/// A C pointer argument as an address.
fn at(pointer: *const u8) -> Address {
    Address::new(pointer as usize)
}

x4::c_api! {
    module "players/missions/mission_owners" prefix x4mpp;
    state {
        mpp_owners: [OwnerRec; 2048] = STATE.owners;
        mpp_count: c_uint = STATE.count;
        mpp_expect_slots: [c_uint; 8] = STATE.expect_slots;
        mpp_expect_count: c_uint = STATE.expect_count;
        mpp_expect_seq: u64 = STATE.expect_seq;
        mpp_expect_pushed: Volatile<i64> = STATE.counts.expect_pushed;
        mpp_expect_claimed: Volatile<i64> = STATE.counts.expect_claimed;
        mpp_expect_dropped: Volatile<i64> = STATE.counts.expect_dropped;
        mpp_claims: Volatile<i64> = STATE.counts.claims;
        mpp_claim_gone: Volatile<i64> = STATE.counts.claim_gone;
        mpp_full: Volatile<i64> = STATE.counts.full;
        mpp_frames: Volatile<i64> = STATE.counts.frames;
        mpp_entered: Volatile<i64> = STATE.counts.entered;
        mpp_inside: Volatile<i64> = STATE.counts.inside;
        mpp_conflicts: Volatile<i64> = STATE.counts.conflicts;
        mpp_refused: Volatile<i64> = STATE.counts.refused;
        mpp_leave_failed: Volatile<i64> = STATE.counts.leave_failed;
        mpp_calls: Volatile<i64> = STATE.counts.calls;
        mpp_call_refused: Volatile<i64> = STATE.counts.call_refused;
        mpp_pres_paused: Volatile<i64> = STATE.counts.pres_paused;
        mpp_pres_resumed: Volatile<i64> = STATE.counts.pres_resumed;
        mpp_pres_resume_failed: Volatile<i64> = STATE.counts.pres_resume_failed;
        mpp_generations: Volatile<i64> = STATE.counts.generations;
        mpp_generated: Volatile<i64> = STATE.counts.generated;
        mpp_pruned: Volatile<i64> = STATE.counts.pruned;
        mpp_created: Volatile<i64> = STATE.counts.created;
        mpp_depth: c_uint = STATE.depth;
        mpp_depth1: c_uint = STATE.depth1;
        mpp_generating: c_uint = STATE.generating;
        mpp_gen1_depth: c_uint = STATE.gen1_depth;
        mpp_gen1_frames: Volatile<i64> = STATE.counts.gen1_frames;
        mpp_gen1_claims: Volatile<i64> = STATE.counts.gen1_claims;
        mpp_story_slot: c_uint = STATE.story_slot;
        mpp_story_key: u64 = STATE.story_key;
        mpp_story_missed: c_int = STATE.story_missed;
        mpp_story_asked: Volatile<i64> = STATE.counts.story_asked;
        mpp_story_claimed: Volatile<i64> = STATE.counts.story_claimed;
        mpp_story_passed: Volatile<i64> = STATE.counts.story_passed;
        mpp_most: Volatile<i64> = STATE.counts.most;
        mpp_first_count: c_uint = STATE.first_count;
        mpp_first: [u64; 128] = STATE.first;
        mpp_first_script_slot: [u8; 128] = STATE.first_script_slot;
        mpp_first_script_tree: [u8; 128] = STATE.first_script_tree;
        mpp_first_scripts: [usize; 128] = STATE.first_scripts;
        mpp_first_not: [usize; 1024] = STATE.first_not;
        mpp_first_trees: c_uint = STATE.first_trees;
        mpp_first_kept: Volatile<i64> = STATE.counts.first_kept;
        mpp_once_count: c_uint = STATE.once_count;
        mpp_claim_cue: Option<extern "C" fn(u64) -> Address> = STATE.claim_cue;
        mpp_notices_on: c_int = STATE.notices_on;
        mpp_groups_on: c_int = STATE.groups_on;
        mpp_group_frames: Volatile<i64> = STATE.counts.group_frames;
        mpp_notice_open: c_uint = STATE.notice_open;
        mpp_notice_depth: c_uint = STATE.notice_depth;
        mpp_notice_scripts: [usize; 4] = STATE.notice_scripts;
        mpp_notice_not: [usize; 64] = STATE.notice_not;
        mpp_notice_frames: Volatile<i64> = STATE.counts.notice_frames;
        mpp_notice_claims: Volatile<i64> = STATE.counts.notice_claims;
        mpp_notice_forwarded: Volatile<i64> = STATE.counts.notice_forwarded;
        mpp_notice_scoped: Volatile<i64> = STATE.counts.notice_scoped;
        mpp_notice_param: Volatile<i64> = STATE.counts.notice_param;
        mpp_notice_other: Volatile<i64> = STATE.counts.notice_other;
        mpp_notice_deeds1: Volatile<i64> = STATE.counts.notice_deeds1;
        mpp_camera_by: c_uint = STATE.camera_by;
        mpp_camera_frames: Volatile<i64> = STATE.counts.camera_frames;
        mpp_notice_rows: [NoticeRow; 64] = STATE.notice_rows;
        mpp_notice_rows_written: c_uint = STATE.notice_rows_written;
        mpp_notice_rows_read: c_uint = STATE.notice_rows_read;
        mpp_place_slot: c_uint = STATE.place_slot;
        mpp_place_cue: *const u8 = STATE.place_cue;
        mpp_place_frames: Volatile<i64> = STATE.counts.place_frames;
        mpp_place_claims: Volatile<i64> = STATE.counts.place_claims;
        mpp_place_released: Volatile<i64> = STATE.counts.place_released;
        mpp_place_denials: Volatile<i64> = STATE.counts.place_denials;
        mpp_place_scripts_denied: [usize; 4] = STATE.place_scripts_denied;
        mpp_place_scripts_allowed: [usize; 64] = STATE.place_scripts_allowed;
        mpp_tree_slot: c_uint = STATE.tree_slot;
        mpp_tree_roots: c_uint = STATE.tree_roots;
        mpp_tree_top: c_uint = STATE.tree_top;
        mpp_shown: [ShownRec; 8] = STATE.shown;
        mpp_shown_count: c_uint = STATE.shown_count;
        mpp_tree_first: c_uint = STATE.tree_first;
        mpp_shown_slot: c_uint = STATE.shown_slot;
        mpp_shown_depth: c_uint = STATE.shown_depth;
        mpp_shown_frames: Volatile<i64> = STATE.counts.shown_frames;
        mpp_place1_frames: Volatile<i64> = STATE.counts.place1_frames;
        mpp_tree_watched: Volatile<i64> = STATE.counts.tree_watched;
        mpp_tree_claims: Volatile<i64> = STATE.counts.tree_claims;
        mpp_tree_full: Volatile<i64> = STATE.counts.tree_full;
        mpp_first_tree_frames: Volatile<i64> = STATE.counts.first_tree_frames;
        mpp_page: Address = STATE.page;
        mpp_hook_why: CText = STATE.hook_why;
        mpp_remove_notify_installed: c_int = STATE.remove_notify_installed;
        mpp_remove_notify_held: Volatile<i64> = STATE.counts.remove_notify_held;
        mpp_faction_expr_installed: c_int = STATE.faction_expr_installed;
        mpp_faction_const_installed: c_int = STATE.faction_const_installed;
        mpp_hold_until: c_uint = STATE.hold_until;
        mpp_held: Volatile<i64> = STATE.counts.held;
        mpp_held_first: Volatile<i64> = STATE.counts.held_first;
        mpp_ties: Volatile<i64> = STATE.counts.ties;
        mpp_tie_passes: Volatile<i64> = STATE.counts.tie_passes;
        mpp_tie_left: Volatile<i64> = STATE.counts.tie_left;
        mpp_tie_over: Volatile<i64> = STATE.counts.tie_over;
        mpp_leaks: Volatile<i64> = STATE.counts.leaks;
        mpp_leak_claims: Volatile<i64> = STATE.counts.leak_claims;
        mpp_leak_none: Volatile<i64> = STATE.counts.leak_none;
        mpp_mod_count: c_uint = STATE.mod_count;
        mpp_mod_rows: c_uint = STATE.mod_rows;
        mpp_mod_said: c_uint = STATE.mod_said;
        mpp_mod_object: Volatile<i64> = STATE.counts.mod_object;
        mpp_mod_param: Volatile<i64> = STATE.counts.mod_param;
        mpp_mod_scoped: Volatile<i64> = STATE.counts.mod_scoped;
        mpp_mod_held: Volatile<i64> = STATE.counts.mod_held;
        mpp_pay_installed: c_int = STATE.pay_installed;
        mpp_pays: Volatile<i64> = STATE.counts.pays;
        mpp_pay_in: Volatile<i64> = STATE.counts.pay_in;
        mpp_pay_out: Volatile<i64> = STATE.counts.pay_out;
        mpp_faction_of: Option<extern "C" fn(c_uint) -> Opaque> = STATE.faction_of;
        mpp_faction_saved: Opaque = STATE.faction_saved;
        mpp_faction_put: Opaque = STATE.faction_put;
        mpp_faction_open: c_uint = STATE.faction_open;
        mpp_faction_swaps: Volatile<i64> = STATE.counts.faction_swaps;
        mpp_faction_same: Volatile<i64> = STATE.counts.faction_same;
        mpp_faction_changed: Volatile<i64> = STATE.counts.faction_changed;
        mpp_switch_on: c_int = STATE.switch_on;
        mpp_switched: Volatile<i64> = STATE.counts.switched;
        mpp_switch_refused: Volatile<i64> = STATE.counts.switch_refused;
        mpp_switch_back_fails: Volatile<i64> = STATE.counts.switch_back_fails;
        mpp_switch_rows_written: c_uint = STATE.switch_rows_written;
        mpp_switch_rows_read: c_uint = STATE.switch_rows_read;
        mpp_ai_show_depth: [c_uint; 9] = STATE.ai_show_depth;
        mpp_cmd_show_depth: [c_uint; 9] = STATE.cmd_show_depth;
        mpp_cmd_notes: Volatile<i64> = STATE.counts.cmd_notes;
        mpp_cmd_frames: Volatile<i64> = STATE.counts.cmd_frames;
        mpp_ai_on: c_int = STATE.ai_on;
        mpp_ai_frames: Volatile<i64> = STATE.counts.ai_frames;
        mpp_ai_entered: Volatile<i64> = STATE.counts.ai_entered;
        mpp_ai_inside: Volatile<i64> = STATE.counts.ai_inside;
        mpp_ai_conflicts: Volatile<i64> = STATE.counts.ai_conflicts;
        mpp_ai_refused: Volatile<i64> = STATE.counts.ai_refused;
        mpp_ai_aboard: Volatile<i64> = STATE.counts.ai_aboard;
        mpp_ai_scrapped: Volatile<i64> = STATE.counts.ai_scrapped;
        mpp_ai_company_on: c_int = STATE.company_on;
        mpp_ai_company: Volatile<i64> = STATE.counts.ai_company;
        mpp_ai_company_thread: Volatile<i64> = STATE.counts.ai_company_thread;
        mpp_ai_show_frames: Volatile<i64> = STATE.counts.ai_show_frames;
        mpp_ai_show1_frames: Volatile<i64> = STATE.counts.ai_show1_frames;
        mpp_active: [u64; 9] = STATE.active;
        mpp_active_saved: u64 = STATE.active_saved;
        mpp_active_open: c_uint = STATE.active_open;
        mpp_active_swaps: Volatile<i64> = STATE.counts.active_swaps;
        mpp_active_gone: Volatile<i64> = STATE.counts.active_gone;
        mpp_active_shown: Volatile<i64> = STATE.counts.active_shown;
        mpp_active_shown_changed: Volatile<i64> = STATE.counts.active_shown_changed;
        mpp_active_guidance: Volatile<i64> = STATE.counts.active_guidance;
        mpp_active_guidance_refused: Volatile<i64> = STATE.counts.active_guidance_refused;
        mpp_course: [u64; 9] = STATE.course;
        mpp_course_base: [u64; 9] = STATE.course_base;
        mpp_active_presented: u64 = STATE.active_presented;
        mpp_active_pres: c_int = STATE.active_pres;
        mpp_active_guidance_at: i64 = STATE.active_guidance_at;
        mpp_active_own_test: Option<extern "C" fn(c_uint, u64) -> c_int> = STATE.active_own_test;
        mpp_mission_owner_test: Option<extern "C" fn(u64) -> c_uint> = STATE.mission_owner_test;
        mpp_active_refused: Volatile<i64> = STATE.counts.active_refused;
        mpp_active_repaired: Volatile<i64> = STATE.counts.active_repaired;
        mpp_active_courses: Volatile<i64> = STATE.counts.active_courses;
        mpp_course_test: Option<extern "C" fn(u64) -> c_int> = STATE.course_test;
        mpp_actor_slot: c_uint = STATE.changes.actor;
        mpp_actor_step: u64 = STATE.changes.step;
        mpp_actor_noted: Volatile<i64> = STATE.changes.noted;
        mpp_new_kept: Volatile<i64> = STATE.changes.kept;
        mpp_new_given: Volatile<i64> = STATE.changes.given;
        mpp_new_refused: Volatile<i64> = STATE.changes.refused;
        mpp_gone_seen: Volatile<i64> = STATE.changes.removed;
        mpp_gone_recs: [GoneRec; 2] = STATE.changes.gone;
        mpp_a1_open: c_int = STATE.a1_open;
        mpp_a1_known: c_int = STATE.a1_known;
        mpp_a1_guidance: c_int = STATE.a1_guidance;
        mpp_a1_left: u64 = STATE.a1_left;
        mpp_a1_swaps: Volatile<i64> = STATE.counts.a1_swaps;
        mpp_a1_outside: Volatile<i64> = STATE.counts.a1_outside;
        mpp_a1_moved: Volatile<i64> = STATE.counts.a1_moved;
        mpp_course_unheard: Volatile<i64> = STATE.counts.course_unheard;
        mpp_course_ended: Volatile<i64> = STATE.counts.course_ended;
        mpp_course_kept: Volatile<i64> = STATE.counts.course_kept;
        mpp_order_back: Volatile<i64> = STATE.counts.order_back;
        mpp_order_left: Volatile<i64> = STATE.counts.order_left;
        mpp_local_slot_test: Option<extern "C" fn() -> c_uint> = STATE.local_slot_test;
        mpp_hud_refresh_test: Option<extern "C" fn()> = STATE.hud_refresh_test;
        mpp_admitted_hash: u64 = STATE.admitted_hash;
    }
    functions {
        fn mpp_owner_of(cue_id: u64) -> c_uint = owners_find::owner_of(cue_id);
        fn mpp_slot_of(cue: *const u8) -> c_uint = owners_find::slot_of(at(cue));
        fn mpp_first_add_slot_tree(script: *const c_char, k: c_uint, tree: c_int) -> c_int =
            flag(scripts_find::add_slot_tree(cstr(script), k, tree != 0));
        fn mpp_script_first(cue: *const u8, tree: *mut c_int) -> c_int = {
            let (k, is_tree) = scripts_find::script_first(at(cue));
            if let Some(out) = Word::from_c(tree) {
                out.set(c_int::from(is_tree));
            }
            k
        };
        fn mpp_script_is_first(cue: *const u8) -> c_int = scripts_find::script_first(at(cue)).0;
        fn mpp_claim_id(k: c_uint, cue_id: u64) -> c_int = flag(claims_set::claim_id(k, cue_id));
        fn mpp_room_for_made() -> c_int = flag(claims_set::room_for_made());
        fn mpp_claim(k: c_uint, cue_id: u64) -> c_int = flag(claims_set::claim(k, cue_id));
        fn mpp_claim_up(k: c_uint, cue_id: u64, up: c_uint) -> c_int = flag(claims_set::claim_up(k, cue_id, up));
        fn mpp_notice_script(cue: *const u8) -> c_int = notices_resolve::notice_script(at(cue)) as c_int;
        fn mpp_slot_by_id(id: u64) -> c_uint = notices_resolve::slot_by_id(id);
        fn mpp_notice_rows_text(out: *mut c_char, capacity: usize) -> c_int =
            notice_rows_write::write_rows(slice_mut(out.cast::<u8>(), capacity));
        fn mpp_static_id(cue: *const u8) -> u64 = place_resolve::static_id(at(cue));
        fn mpp_cue_state(cue: *const u8) -> u32 = place_resolve::cue_state(at(cue));
        fn mpp_script_denied(cue: *const u8) -> c_int = flag(place_resolve::script_denied(at(cue)));
        fn mpp_place_denied(cue: *const u8) -> c_int = flag(place_resolve::place_denied(at(cue)));
        fn mpp_place_call(k: c_uint, cue: *const u8) = place_latch::place_call(k, at(cue));
        fn mpp_place_fired(k: c_uint, cue: *const u8, before: u32) = place_latch::place_fired(k, at(cue), before);
        fn mpp_once_check(cue: *const u8) = place_latch::once_check(at(cue));
        fn mpp_expect_push(k: c_uint, call: *const c_char) -> u64 = roots_latch::expect_push(k, cstr(call));
        fn mpp_expect_cancel(token: u64) = roots_latch::expect_cancel(token);
        fn mpp_mod_add(script: *const c_char) -> c_int = flag(mod_events_resolve::add(cstr(script)));
        #[hook] fn mpp_mod_word_begin(source: Opaque, event: Opaque) -> c_int =
            flag(mod_events_resolve::word_begin(source, event));
        #[hook] fn mpp_mod_word_end() = mod_events_resolve::word_end();
        fn mpp_mod_word() -> c_int = flag(mod_events_resolve::word_heard());
        #[hook] fn mpp_mod_load_deaf(cue: *const u8) -> c_int = flag(mod_events_resolve::load_deaf(at(cue)));
        fn mpp_mod_signal_deaf(listener: *const u8) -> c_int = flag(mod_events_resolve::signal_deaf(at(listener)));
        fn mpp_offer_above(step: *const u8) -> u64 = leak_latch::offer_above(at(step));
        fn mpp_created_root(made: *const u8) = roots_latch::created_root(at(made));
        fn mpp_create_pins() -> c_int = flag(hooks_install::create_pins());
        fn mpp_sched_branch_stub(stub: *mut u8) =
            slice_mut(stub, SCHED_BRANCH_STUB_BYTES).copy_from_slice(&hooks_install::branch_stub_bytes());
        fn mpp_sched_unwind() -> c_int = flag(hooks_install::sched_unwind());
        fn mpp_restore_hook() = hooks_restore::session_end();
        fn mpp_generate(k: c_uint) -> c_int = flag(offers_set::generate(k));
        fn mpp_faction_enter(k: c_uint) -> c_int = flag(faction_apply::faction_enter(k));
        fn mpp_faction_leave(k: c_uint) = faction_apply::faction_leave(k);
        fn mpp_faction_literal(value: usize) -> usize = faction_apply::faction_literal(value);
        fn mpp_hold_due(cue: *const u8) -> c_int = flag(hold_apply::due(at(cue)));
        fn mpp_hold_back(kind: c_uint, cue: *const u8) -> c_int = flag(hold_apply::back(kind, at(cue)));
        fn mpp_hold_set(until: c_uint) -> c_int = flag(hold_apply::set(until));
        fn mpp_map_next(node: usize) -> usize = ties_apply::map_next(Address::new(node)).value();
        fn mpp_ties_walk() -> c_int = ties_apply::walk();
        fn mpp_ties_run() -> c_int = ties_apply::run();
        fn mpp_pay_named(action: *const u8, named: *mut u8) -> c_int = flag(
            pay_apply::named(at(action))
                .inspect(|copy| copy.copy_to(slice_mut(named, types::PAY_ACTION_BYTES)))
                .is_some(),
        );
        fn mpp_pay_note(before: i64, after: i64) = pay_apply::note(before, after);
        fn mpp_show_slot() -> c_uint = frames_resolve::show_slot();
        fn mpp_cmd_reset() = commands::reset();
        fn mpp_cmd_note(slot: c_uint, runtime: u64) = commands::note(slot, runtime);
        fn mpp_cmd_slot_of_object(object: usize) -> c_uint = commands::slot_of(Address::new(object));
        fn mpp_present_slot() -> c_uint = commands::present_slot();
        fn mpp_story(k: c_uint, path: *const c_char) -> c_int = flag(story_latch::story(k, cstr(path)));
        fn mpp_frame_enter(cue: *mut c_void) -> c_uint = frames_resolve::frame_enter(Address::new(cue as usize));
        fn mpp_frame_leave(code: c_uint) = frames_resolve::frame_leave(code);
        fn mpp_switch_rows_text(out: *mut c_char, capacity: usize) -> c_int =
            switch_rows_write::write_rows(slice_mut(out.cast::<u8>(), capacity));
        fn mpp_ai_slot_of(context: usize) -> c_uint = ai_frames_resolve::slot_of(Address::new(context));
        fn mpp_ai_frame_enter(context: usize) -> c_uint = ai_frames_resolve::frame_enter(Address::new(context));
        fn mpp_local_slot() -> c_uint = slot1_active_apply::local_slot();
        fn mpp_call_enter(k: c_uint) -> c_int = flag(calls_apply::call_enter(k));
        fn mpp_call_leave(k: c_uint) -> c_int = flag(calls_apply::call_leave(k));
        fn mpp_active_own(k: c_uint, id: u64) -> c_int = flag(active_apply::active_own(k, id));
        fn mpp_mission_owner(id: u64) -> c_uint = active_apply::mission_owner(id);
        fn mpp_active_foreign(k: c_uint, id: u64) -> c_int = flag(active_apply::active_foreign(k, id));
        fn mpp_active_enter(k: c_uint, presentation: c_int) = active_apply::active_enter(k, presentation != 0);
        fn mpp_active_leave(k: c_uint, keep: c_int) = active_apply::active_leave(k, keep != 0);
        fn mpp_is_course(id: u64) -> c_int = flag(active_apply::is_course(id));
        fn mpp_remove_notify_keep(mission: *const c_void) -> c_int =
            flag(active_apply::remove_notify_keep(Address::new(mission as usize)));
        fn mpp_actor_note(k: c_uint, kind: *const c_char) -> c_int = flag(actor_apply::note(k, cstr(kind)));
        fn mpp_a1_enter_cue(md: c_int, cue: *const u8) -> c_uint =
            slot1_active_apply::a1_enter_cue(md != 0, at(cue));
        fn mpp_a1_enter(md: c_int) -> c_uint = slot1_active_apply::a1_enter(md != 0);
        fn mpp_a1_leave() = slot1_active_apply::a1_leave();
        fn mpp_course_silent(listener: *const u8) -> c_int = flag(course_apply::course_silent(at(listener)));
        fn mpp_course_end(slot: c_uint) = course_apply::course_end(slot);
        fn mpp_owners_hash() -> u64 = table_encode::owners_hash();
        fn mpp_state(out: *mut c_char, cap: usize) -> c_int = table_encode::state(slice_mut(out.cast::<u8>(), cap));
        fn mpp_text_hash(text: *const c_char, length: usize) -> u64 =
            table_decode::text_hash(slice(text.cast::<u8>(), length));
        fn mpp_restore(text: *const c_char, length: usize) -> c_int =
            flag(table_decode::restore(text_of(text, length)));
        fn mpp_restore_table(text: *const c_char, length: usize) -> c_int =
            flag(table_decode::restore_table(text_of(text, length)));
        fn mpp_active_set(k: c_uint, id: u64) -> c_int = flag(active_set::active_set(k, id));
        fn mpp_active_of(k: c_uint, id: *mut u64) -> c_int = {
            let out = Word::from_c(id).expect("mpp_active_of: id");
            let mut value = 0u64;
            let read = active_set::active_of(k, &mut value);
            out.set(value);
            flag(read)
        };
        fn mpp_active_repair(out: *mut c_char, cap: usize) -> c_int =
            active_set::active_repair(slice_mut(out.cast::<u8>(), cap));
        fn mpp_status(out: *mut c_char, cap: usize) -> c_int = row_length(out, cap, status_write::status);
    }
    lua {
        lua_missions_per_player = lua_export::missions_per_player;
        lua_mpp_claim_up = lua_export::mpp_claim_up;
        lua_mpp_claim = lua_export::mpp_claim;
        lua_mpp_scope = lua_export::mpp_scope;
        lua_mpp_unscope = lua_export::mpp_unscope;
        lua_mpp_actor = lua_export::mpp_actor;
        lua_mpp_cmd_note = lua_export::mpp_cmd_note;
        lua_mpp_sched = lua_export::mpp_sched;
        lua_mpp_ties = lua_export::mpp_ties;
        lua_mpp_status = lua_export::mpp_status;
        lua_mpp_owner = lua_export::mpp_owner;
        lua_mpp_generate = lua_export::mpp_generate;
        lua_mpp_story = lua_export::mpp_story;
        lua_mpp_first = lua_export::mpp_first;
        lua_mpp_mod_script = lua_export::mpp_mod_script;
        lua_mpp_mod_word = lua_export::mpp_mod_word;
        lua_mpp_ai_frames = lua_export::mpp_ai_frames;
        lua_mpp_company_ai = lua_export::mpp_company_ai;
        lua_mpp_notices = lua_export::mpp_notices;
        lua_shared_groups = lua_export::shared_groups;
        lua_mpp_notice_rows = lua_export::mpp_notice_rows;
        lua_mpp_state = lua_export::mpp_state;
        lua_mpp_restore = lua_export::mpp_restore;
        lua_mpp_active_set = lua_export::mpp_active_set;
        lua_mpp_active_of = lua_export::mpp_active_of;
        lua_mpp_active_repair = lua_export::mpp_active_repair;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn armed() -> c_int = "mpp_armed";
        fn command_component(id: u64) -> Address = "mpp_cmd_component(id)";
        fn command_ship(object: Address) -> c_int = "mpp_cmd_is_ship(object)";
        fn command_station(object: Address) -> c_int = "mpp_cmd_is_station(object)";
        fn ui_word_own(event: Opaque) -> c_int = "mpp_ui_word_own(event)";
        fn word_hooks_set(on: c_int) =
            "(void)(event_order_word.begin = on ? mpp_mod_word_begin : NULL, event_order_word.end = on ? mpp_mod_word_end : NULL)";
        fn load_asked() -> c_int = "script_rng_load.deaf != NULL";
        fn load_signal() = "(void)InterlockedIncrement64(&script_rng_load.signals)";
        fn word_delivery() -> c_int =
            "event_order_armed && !event_order_failures && event_order_word.begin == mpp_mod_word_begin";
        fn set_armed(on: c_int) = "(void)((mpp_armed = on) && hudev_news_install())";
        fn issued() -> u64 = "stats.issued";
        fn stats_slot() -> c_uint = "(unsigned)stats.slot";
        fn sample_read_u64(at: Address, out: &mut u64) -> c_int = "sample_read(at, out, 8)";
        fn sample_read_u32(at: Address, out: &mut u32) -> c_int = "sample_read(at, out, 4)";
        fn sample_read_to(at: Address, out: *mut u64) -> c_int = "sample_read(at, out, 8)";
        fn script_read_u64(at: Address, out: &mut u64) -> c_int = "script_rng_read(at, out, 8)";
        fn cue_string(at: usize, out: *mut c_char, capacity: usize) -> c_int =
            "({ uint64_t size = 0; cue_string_with(read_local, at, out, capacity, &size); })";
        fn npc_string(at: usize, out: *mut c_char, capacity: usize) -> c_int = "npc_string_with(uimis_read, at, out, capacity)";
        fn cue_key(text: *const c_char, n: usize) -> u64 = "cue_fnv(CUE_FNV_BASIS, text, n)";
        fn mission_cue(id: u64) -> Address = "(unsigned char *)uimis_cue(id)";
        fn mission_manager() -> Address = "uimis_manager(UIMIS_MISSION_MANAGER)";
        fn replay_find_set() -> c_int = "uirep_fn.find != NULL";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn slot_player(k: c_uint) -> Address = "(unsigned char *)pslots[k].player";
        fn slot_ship(k: c_uint) -> Address = "(unsigned char *)pslots[k].ship";
        fn slot_length(k: c_uint) -> c_uint = "(unsigned)pslots[k].length";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_walking(k: c_uint) -> c_int = "pslots[k].walking != 0";
        fn slot_place(k: c_uint) -> Address = "pslot_at(&pslots[k])";
        fn ship_from(at: Address) -> Address = "pveh_ship_from(at)";
        fn scrap_order(context: Address) -> c_int =
            "({ char name[96]; ai_script_with(script_rng_read, (void *)context, name) && !strcmp(name, \"order.build.recycle\"); })";
        fn slot_p1() -> Address = "(unsigned char *)pslot_p1";
        fn pilot_resolved(i: c_uint) -> c_int = "pilot_slots[i].resolved != 0";
        fn pilot_runtime(i: c_uint) -> u64 = "pilot_slots[i].runtime";
        fn computer_slot_by_id(id: u64) -> c_uint = "pvehk_computer_slot_by_id(id)";
        fn forward_slot() -> c_uint = "(unsigned)pvehk_forward_slot";
        fn scanner() -> c_uint = "pvehk_scanner";
        fn current_source() -> Address = "event_order_now_source";
        fn current_event() -> Address = "event_order_now_event";
        fn collect_event(event: Address) -> c_int = "mpp_collect_event(event)";
        fn place1_open() -> c_int = "pvehk_place1_open != 0";
        fn chains_on() -> c_int = "pvehk_chains_on";
        fn chain_calls() -> i64 = "pvehk_chain_calls";
        fn kinds_status(out: *mut c_char, capacity: usize) -> c_int = "pvehk_kinds_status(out, capacity)";
        fn frame_present() -> c_int = "script_rng_current != NULL";
        fn frame_source() -> c_uint = "script_rng_current->source";
        fn frame_name() -> CText = "script_rng_current->id.name";
        fn frame_owner() -> u64 = "script_rng_current->id.owner";
        fn frame_kind() -> c_uint = "script_rng_current->id.kind";
        fn guidance_frames() -> i64 = "script_rng_guidance_frames";
        fn signal_take(cue: Address) -> c_uint = "mdp_signal_take(cue)";
        fn event_slot() -> c_uint = "cvo_event_slot_now()";
        fn speech_owner_enter(k: c_uint) = "spl_owner_enter(k)";
        fn speech_owner_leave() = "spl_owner_leave()";
        fn presentation_open() -> c_int = "pres_open != 0";
        fn presentation_pause() -> c_int = "pres_pause()";
        fn presentation_resume() -> c_int = "pres_resume()";
        fn slot_frame_thread() -> c_int = "pslot_frame_thread()";
        fn slot_scope_begin(k: c_uint, why: CText) -> c_int = "pslot_scope_begin(k, &pslots[k], why)";
        fn slot_switch_leave(k: c_uint) -> c_int = "pslot_switch_leave(k)";
        fn slot_switch_enter(k: c_uint) -> c_int = "pslot_switch_enter(k)";
        fn slot_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn reentry_clear() -> c_int = "vpl_reentry_clear(pnat_base)";
        fn slot_faction(k: c_uint) -> Opaque = "uitrade_slot_faction(k)";
        fn pool_faction(faction: Address) -> c_int = "fpres_pool_faction(faction)";
        fn faction_cell_now() -> *mut Volatile<*mut c_void> = "mpp_faction_cell()";
        fn guidance_hud_refresh() = "mpp_guidance_hud_refresh()";
        fn course_raise(cue: Address) = "mpp_course_raise(cue)";
        fn mix(x: u64) -> u64 = "lockstep_mix(x)";
        fn waypoint_restore() = "(amw_restore(), hudev_news_restore())";
        fn discovery_restore() = "ofd_restore()";
        fn waypoint_status(out: *mut c_char, capacity: usize) -> c_int = "hudev_news_status(out, capacity)";
        fn discovery_status(out: *mut c_char, capacity: usize) -> c_int = "ofd_status(out, capacity)";
        fn faction_notices_status(out: *mut c_char, capacity: usize) -> c_int = "fnot_status(out, capacity)";
        fn ask_text(out: *mut c_char, capacity: usize) -> c_int = "vsc_ask_text(out, capacity)";
        fn parse_decimal(text: CText, id: &mut u64) -> c_int =
            "({ char *end = NULL; *id = strtoull(text, &end, 10); end && !*end; })";
    }
    constants {
        PILOT_SLOTS = SLOTS;
        PVIEW_PAGE = PAGE_BYTES;
        VSC_ASK_ROWS = ASK_ROWS;
        CUE_PATH_NAME_MAX = NAME_BYTES;
        CUE_PATH_TEXT = PATH_TEXT_BYTES;
        UIMIS_MISSION_SIZE = MISSION_ENTRY_BYTES;
        UIMIS_OFFER_SIZE = OFFER_ENTRY_BYTES;
        SR_CUE = FRAME_SOURCE_CUE;
        SCRIPT_RNG_MD = FRAME_KIND_MD;
        MPP_OWNERS = OWNERS;
        MPP_OWNERS_SWEEP = types::OWNERS_SWEEP;
        MPP_OWNERS_KEPT = types::OWNERS_KEPT;
        MPP_ACTOR_WINDOW = ACTOR_WINDOW;
        MPP_GONE_KEEP = GONE_KEEP;
        MPP_DEPTH = DEPTH;
        MPP_SLOT_MASK = SLOT_MASK;
        MPP_SLOT_ONCE = SLOT_ONCE;
        MPP_FIRST = FIRST;
        MPP_FIRST_SEEN = FIRST_SEEN;
        MPP_NOTICE_SCRIPTS = NOTICE_SCRIPTS;
        MPP_NOTICE_CAMERA = types::NOTICE_CAMERA;
        MPP_NOTICE_ROWS = NOTICE_ROWS;
        MPP_PLACE_DENIED_SCRIPTS = PLACE_DENIED_SCRIPTS;
        MPP_TREE_WATCH = TREE_WATCH;
        MPP_SHOWN = SHOWN;
        MPP_CREATE_SITES = CREATE_SITES;
        MPP_SCHED_SITES = SCHED_SITES;
        MPP_SCHED_STUBS = SCHED_STUBS;
        MPP_REMOVE_NOTIFY_SITE = types::REMOVE_NOTIFY_SITE;
        MPP_REMOVE_NOTIFY = types::REMOVE_NOTIFY_TARGET;
        MPP_REMOVE_NOTIFY_STUB = types::REMOVE_NOTIFY_STUB;
        MPP_FRAME_OWNED = FRAME_OWNED;
        MPP_FRAME_FACTION = FRAME_FACTION;
        MPP_FRAME_OWNED1 = FRAME_OWNED1;
        MPP_FRAME_NOTICE = FRAME_NOTICE;
        MPP_FRAME_GEN1 = FRAME_GEN1;
        MPP_FRAME_A1 = FRAME_A1;
        MPP_FRAME_TREE = FRAME_TREE;
        MPP_FRAME_WATCH = FRAME_WATCH;
        MPP_FRAME_AI_SHOW = FRAME_AI_SHOW;
        MPP_FRAME_CMD_SHOW = commands::SHOW;
        MPP_CMD_MAX = commands::MAX;
        MPP_FRAME_SWITCH = FRAME_SWITCH;
        MPP_FRAME_SWITCH_A1 = FRAME_SWITCH_A1;
        MPP_FRAME_SHOWN = FRAME_SHOWN;
        MPP_FRAME_ORDER = types::FRAME_ORDER;
        MPP_FRAME_AI_SHOW_SHIFT = FRAME_AI_SHOW_SHIFT;
        MPP_FRAME_OUTER_SHIFT = FRAME_OUTER_SHIFT;
        MPP_FRAME_PRES = types::FRAME_PRES;
        MPP_FRAME_SWITCH_FACTION = types::FRAME_SWITCH_FACTION;
        MPP_SWITCH_ROWS = SWITCH_ROWS;
        MPP_AI_ABOARD_DEPTH = AI_ABOARD_DEPTH;
        MPP_MISSIONS_MAX = MISSIONS_MAX;
        MPP_OFFERS_MAX = types::OFFERS_MAX;
        MPP_MODS = types::MODS;
        MPP_MOD_SEEN = types::MOD_SEEN;
        MPP_MOD_ROWS = types::MOD_ROWS;
        MPP_EVENT_PARAMS = types::EVENT_PARAMS;
        MPP_VALUE_SIZE = types::VALUE_SIZE;
        MPP_VALUE_LIST = types::VALUE_LIST;
        MPP_VALUE_GROUP = types::VALUE_GROUP;
        MPP_VALUE_TABLE = types::VALUE_TABLE;
        MPP_LIST_VALUES = types::LIST_VALUES;
        MPP_TABLE_ROOT = types::TABLE_ROOT;
        MPP_TABLE_BELOW = types::TABLE_BELOW;
        MPP_TABLE_VALUE = types::TABLE_VALUE;
        MPP_HELD_MAX = types::HELD_MAX;
        MPP_ORDER_MAX = types::ORDER_MAX;
        MPP_CUE_ID = data::cue::ID;
        MPP_CUE_PARENT = data::cue::PARENT;
        MPP_CUE_STATE = data::cue::STATE;
        MPP_CUE_WANTED = data::cue::TARGET_STATE;
        MPP_EVENT_OBJECT_KIND = data::cue::EVENT_OBJECT_KIND;
        MPP_EVENT_OBJECT = data::cue::EVENT_OBJECT;
        MPP_EVENT_PARAM_KIND = data::cue::EVENT_PARAM_KIND;
        MPP_EVENT_PARAM = data::cue::proposed::EVENT_PARAM;
        MPP_VALUE_COMPONENT = data::script_value::proposed::KIND_COMPONENT;
        MPP_STATE_DISABLED = types::STATE_DISABLED;
        MPP_STATE_WAITING = data::cue::proposed::STATE_WAITING;
        MPP_STATE_ACTIVE = data::cue::proposed::STATE_ACTIVE;
        MPP_STATE_COMPLETE = data::cue::proposed::STATE_COMPLETE;
        MPP_AI_ENTITY = data::ai_script_context::ENTITY;
        MPP_AI_PARENT = data::component::PARENT.offset;
        MPP_MGR_ACTIVE = data::mission_manager::ACTIVE_ID;
        MPP_MGR_ACTIVE_INDEX = data::mission_manager::ACTIVE_INDEX;
        MPP_MGR_ACTIVE_NEXT = data::mission_manager::ACTIVE_NEXT;
        MPP_MISSION_ACTIVE_NUMBER = data::mission_entry::ACTIVE_NUMBER;
        MPP_CREATE = data::cue::function::CREATE_INSTANCE.rva;
        MPP_SCHED_BLOCK = data::md_scheduler::proposed::pin::UPDATE_DISPATCH.rva;
        MPP_SCHED_BLOCK_SIZE = data::md_scheduler::proposed::pin::UPDATE_DISPATCH.size;
        MPP_SCHED_BRANCH = data::md_scheduler::proposed::site::UPDATE_KIND2_BRANCH.rva;
        MPP_SCHED_BRANCH_BACK = data::md_scheduler::proposed::UPDATE_KIND2_BRANCH_BACK;
        MPP_SCHED_LOOP = data::md_scheduler::proposed::UPDATE_LOOP;
        MPP_SCHED_ACTIONS = data::cue::function::RUN_ACTIONS.rva;
        CUE_PATH_DEF = data::cue::DEFINITION;
        CUE_PATH_SCRIPT = data::cue::MD_SCRIPT;
        CUE_PATH_NAME = data::cue::OWN_NAME;
        CUE_PATH_SCRIPT_NAME = data::script::MD_SCRIPT_NAME;
        UIMIS_MISSIONS = data::mission_manager::MISSIONS;
        UIMIS_CUE_DEFINITION = data::cue::DEFINITION;
        UIMIS_DEFINITION_MODULE = data::cue::MD_SCRIPT;
        UIMIS_MODULE_NAME = data::script::MD_SCRIPT_NAME;
        SCRIPT_RNG_CUE_VT = data::cue::global::VTABLE.rva;
        SCRIPT_RNG_AI_VT = data::ai_script_context::global::VTABLE.rva;
    }
    layouts {
        type mpp_gone_rec = GoneRec { tick: tick, id: id, frame: frame };
        type mpp_owner_rec = OwnerRec { cue: cue, slot: slot };
        type mpp_notice_rec = NoticeRow { tick: tick, slot: slot, scope: scope, keyword: keyword, cue: cue };
        type mpp_shown_rec = ShownRec { script: script, id: id, slot: slot };
    }
    c_includes {
        "players/missions/mission_owners/c_kept.h";
        "x4/ui/collection.h";
    }
}
