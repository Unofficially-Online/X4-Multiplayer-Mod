//! What mission owners keeps: the claims table, the named scripts, the frames on the MD stack, notices, place
//! trees, the hooks' sites, the active missions per slot and the rows. Everything runs on the frame thread (X4's
//! MD and AI frames, the replayed calls, the probe's Lua); the counters are interlocked as the C's LONG64s.
//! mpp_armed stays C's (c_shared.h) and mpp_faction_cell a kept C part (c_kept.h): reached through c_api.rs.
use x4::{Address, AtomicI64, CText, Cell, c::Opaque};

use super::actor_apply::Changes;
use super::types::{
    CREATE_SITES, FACTION_EXPR_BYTES, FIRST, FIRST_SEEN, MOD_SEEN, MODS, NOTICE_ROWS, NOTICE_SCRIPTS,
    NOTICE_SEEN, NoticeRow, ORDER_MAX, OWNERS, OwnerRec, PLACE_DENIED_SCRIPTS, PLACE_SEEN, ROWS_TEXT_BYTES,
    SCHED_SITES, SHOWN, SITE_BYTES, SLOTS, STATE_TEXT_BYTES, SWITCH_ROWS, ShownRec, SwitchRow, TREE_WATCH,
    TreeWatch,
};

/// The interlocked counters of the status row (C's volatile LONG64s; only counted and read).
#[repr(C)]
pub struct Counters {
    /// Claims made or taken over.
    pub claims: AtomicI64,
    /// Claims refused because the cue is gone here.
    pub claim_gone: AtomicI64,
    /// Claims refused because the table is full.
    pub full: AtomicI64,
    /// Frames of a cue slots 2..N own.
    pub frames: AtomicI64,
    /// ...that opened their owner's scope.
    pub entered: AtomicI64,
    /// ...that ran inside their owner's open scope.
    pub inside: AtomicI64,
    /// ...heard inside another slot's scope that could not switch.
    pub conflicts: AtomicI64,
    /// ...whose owner's scope was refused.
    pub refused: AtomicI64,
    /// Scopes that did not close as opened.
    pub leave_failed: AtomicI64,
    /// Replayed calls in a slot's scope.
    pub calls: AtomicI64,
    /// ...refused.
    pub call_refused: AtomicI64,
    /// Local presentations paused before a frame or replayed call.
    pub pres_paused: AtomicI64,
    /// Local presentations reopened.
    pub pres_resumed: AtomicI64,
    /// Attempts to reopen a presentation that failed.
    pub pres_resume_failed: AtomicI64,
    /// gate.mpp_generate(k) generations begun.
    pub generations: AtomicI64,
    /// Root instances claimed for the slot whose work made them.
    pub generated: AtomicI64,
    /// Claims of gone cues pruned from a full table.
    pub pruned: AtomicI64,
    /// Root instances made in a slot's own work.
    pub created: AtomicI64,
    /// Frames of the generic missions manager's own generation (player 1's offers).
    pub gen1_frames: AtomicI64,
    /// ...and the root instances claimed in them.
    pub gen1_claims: AtomicI64,
    /// Boarding operations awaiting their mission root, including completed calls.
    pub expect_pushed: AtomicI64,
    /// Boarding mission roots claimed by their callers.
    pub expect_claimed: AtomicI64,
    /// Cancelled requests and full-queue refusals.
    pub expect_dropped: AtomicI64,
    /// Story asks.
    pub story_asked: AtomicI64,
    /// ...answered by a claim.
    pub story_claimed: AtomicI64,
    /// Stories somebody held that passed to another slot (STORY_PASS).
    pub story_passed: AtomicI64,
    /// The most claims at once.
    pub most: AtomicI64,
    /// Frames that found a named script through the cache.
    pub first_kept: AtomicI64,
    /// Frames of an unowned script given to a slot by the event's object (shared groups).
    pub group_frames: AtomicI64,
    /// Notice frames.
    pub notice_frames: AtomicI64,
    /// Root instances claimed in a notice frame.
    pub notice_claims: AtomicI64,
    /// Notices of slot 1 handed to the forwarding slot.
    pub notice_forwarded: AtomicI64,
    /// Notices given to the open scope's slot.
    pub notice_scoped: AtomicI64,
    /// Notices found by the event's parameter.
    pub notice_param: AtomicI64,
    /// Notices whose parameter was another player's ship on the other side of the event.
    pub notice_other: AtomicI64,
    /// Unscoped collections shown on the first player's ticker.
    pub notice_deeds1: AtomicI64,
    /// Nobody's frames of the live stream's script shown for the streamer.
    pub camera_frames: AtomicI64,
    /// Forwarded place frames.
    pub place_frames: AtomicI64,
    /// Static cues claimed "once" by a place event.
    pub place_claims: AtomicI64,
    /// "Once" claims released when the cue waits again.
    pub place_released: AtomicI64,
    /// Place events not handed to a denied cue.
    pub place_denials: AtomicI64,
    /// Scripts shown to a slot: their frames.
    pub shown_frames: AtomicI64,
    /// Root instances made in a frame that showed for one player (shown_latch).
    pub talks_made: AtomicI64,
    /// Frames shown to a player by an ancestor's script or instance, not by their own script.
    pub talk_frames: AtomicI64,
    /// Player 1's own place frames.
    pub place1_frames: AtomicI64,
    /// Static cues watched in a tree.
    pub tree_watched: AtomicI64,
    /// ...claimed for the tree's slot.
    pub tree_claims: AtomicI64,
    /// ...not watched: the watch list was full.
    pub tree_full: AtomicI64,
    /// Frames of a slot's tree script.
    pub first_tree_frames: AtomicI64,
    /// g_PlayerFaction swaps.
    pub faction_swaps: AtomicI64,
    /// ...not needed (the slot's faction already).
    pub faction_same: AtomicI64,
    /// ...changed inside the scope (not kept).
    pub faction_changed: AtomicI64,
    /// Payments in a slot's name whose payer or receiver was the constant company (`mpp_pays`).
    pub pays: AtomicI64,
    /// ...cents the slots' companies got (`mpp_pay_in`).
    pub pay_in: AtomicI64,
    /// ...cents they gave (`mpp_pay_out`).
    pub pay_out: AtomicI64,
    /// Due entries put back because their player did not sit yet (`mpp_held`).
    pub held: AtomicI64,
    /// ...in the first step behind a load (`mpp_held_first`).
    pub held_first: AtomicI64,
    /// Waiting cues tied anew in their player's frame (`mpp_ties`).
    pub ties: AtomicI64,
    /// ...the passes (`mpp_tie_passes`).
    pub tie_passes: AtomicI64,
    /// ...cues whose player was not here or whose frame was refused (`mpp_tie_left`).
    pub tie_left: AtomicI64,
    /// ...a bound was met, must stay 0 (`mpp_tie_over`).
    pub tie_over: AtomicI64,
    /// Leaks opened that a mission's offer stands behind (`mpp_leaks`).
    pub leaks: AtomicI64,
    /// ...whose offer went to the player who opened it (`mpp_leak_claims`).
    pub leak_claims: AtomicI64,
    /// ...nobody's and left so, must stay 0 (`mpp_leak_none`).
    pub leak_none: AtomicI64,
    /// Frames of a mod's script given to whose company the event's object is (`mpp_mod_object`).
    pub mod_object: AtomicI64,
    /// ...its parameter is (`mpp_mod_param`).
    pub mod_param: AtomicI64,
    /// ...to the slot whose scope was open, or to player 1 behind their own word (`mpp_mod_scoped`).
    pub mod_scoped: AtomicI64,
    /// ...by the ships among what its parameters hold (`mpp_mod_held`).
    pub mod_held: AtomicI64,
    /// Owned frames switched to their owner's scope.
    pub switched: AtomicI64,
    /// ...refused.
    pub switch_refused: AtomicI64,
    /// Scopes not entered again after a switch.
    pub switch_back_fails: AtomicI64,
    /// AI frames of slots 2..N's own entities.
    pub ai_frames: AtomicI64,
    /// ...that opened the slot's scope.
    pub ai_entered: AtomicI64,
    /// ...inside it already.
    pub ai_inside: AtomicI64,
    /// ...inside another slot's scope.
    pub ai_conflicts: AtomicI64,
    /// ...whose scope could not open.
    pub ai_refused: AtomicI64,
    /// ...found aboard the slot's seated ship.
    pub ai_aboard: AtomicI64,
    /// Frames of the order that has a ship taken apart, for a slot on foot in it.
    pub ai_scrapped: AtomicI64,
    /// AI frames that show for slots 2..N.
    pub ai_show_frames: AtomicI64,
    /// Calls applied to a ship that has a live component.
    pub cmd_notes: AtomicI64,
    /// AI frames shown to the slot commanding a fleet ship.
    pub cmd_frames: AtomicI64,
    /// ...for slot 1.
    pub ai_show1_frames: AtomicI64,
    /// Scopes that swapped the manager's active mission.
    pub active_swaps: AtomicI64,
    /// Active missions put that were not in the vector.
    pub active_gone: AtomicI64,
    /// Presentation scopes that kept nothing.
    pub active_shown: AtomicI64,
    /// ...in which X4 changed the shown mission.
    pub active_shown_changed: AtomicI64,
    /// Guidance courses kept for a client.
    pub active_guidance: AtomicI64,
    /// ...refused.
    pub active_guidance_refused: AtomicI64,
    /// Another slot's mission refused as the active one.
    pub active_refused: AtomicI64,
    /// Active missions repaired at a continue.
    pub active_repaired: AtomicI64,
    /// Local courses rejected as simulation active missions.
    pub active_courses: AtomicI64,
    /// Outermost frames on slot 1's simulation active mission.
    pub a1_frames: AtomicI64,
    /// ...that swapped the manager's value.
    pub a1_swaps: AtomicI64,
    /// Changes between those frames (replayed calls).
    pub a1_outside: AtomicI64,
    /// Changes made inside them.
    pub a1_moved: AtomicI64,
    /// Messages of the active place withheld from the missions' scripts while a course changed it.
    pub course_unheard: AtomicI64,
    /// Courses ended by their player's click on a mission.
    pub course_ended: AtomicI64,
    /// Courses that went on when the mission under them went.
    pub course_kept: AtomicI64,
    /// Numbers of the missions' order that a Guidance frame put back.
    pub order_back: AtomicI64,
    /// Guidance frames whose numbers could not be read.
    pub order_left: AtomicI64,
    /// The scheduler's calls of each kind through the hooks.
    pub sched_calls: [AtomicI64; SCHED_SITES],
    /// Foreign mission completion/failure/aborted HUD banners suppressed (`mpp_remove_notify_held`).
    pub remove_notify_held: AtomicI64,
    /// AI frames found by their company: a player 2+ company owns the entity and the controllable it serves.
    pub ai_company: AtomicI64,
    /// AI frames on another thread than the frame thread: not asked for their company (wanted 0).
    pub ai_company_thread: AtomicI64,
}

/// The module's state (C's statics of players/missions/mission_owners and its Lua file).
#[repr(C, align(16))]
pub struct State {
    /// Attribution of new unowned missions and the last two removals.
    pub changes: Changes,
    /// The claims in order (mpp_owners); written by replayed calls and the frame rule.
    pub owners: Cell<[OwnerRec; OWNERS]>,
    /// Claims in the table (mpp_count).
    pub count: Cell<u32>,
    /// Issuing slots and their cancellation tokens, in simulation replay order.
    pub expect_slots: Cell<[u32; 8]>,
    /// Cancellation token for each reserved slot.
    pub expect_tokens: Cell<[u64; 8]>,
    /// Pending calls at the start of the arrays.
    pub expect_count: Cell<u32>,
    /// Last token issued during this session.
    pub expect_seq: Cell<u64>,
    /// Frames of the open scope's slot's own cues on the MD stack now (mpp_depth).
    pub depth: Cell<u32>,
    /// Frames of cues slot 1 owns on the MD stack now, outside every scope (mpp_depth1).
    pub depth1: Cell<u32>,
    /// The slot whose generic offers are generated now, inside its scope; 0 none (mpp_generating).
    pub generating: Cell<u32>,
    /// Frames of the generic missions manager's own generation on the MD stack (mpp_gen1_depth).
    pub gen1_depth: Cell<u32>,
    /// The slot whose start story is being begun now, 0 none (mpp_story_slot).
    pub story_slot: Cell<u32>,
    /// ...and the path key of the static cue that begins it (mpp_story_key).
    pub story_key: Cell<u64>,
    /// The last ask claimed nothing (yet) (mpp_story_missed).
    pub story_missed: Cell<i32>,
    /// Named scripts' path keys (mpp_first); set at arming by the probe.
    pub first: Cell<[u64; FIRST]>,
    /// Each name's slot (mpp_first_slot).
    pub first_slot: Cell<[u8; FIRST]>,
    /// Each name's tree flag (mpp_first_tree).
    pub first_tree: Cell<[u8; FIRST]>,
    /// Script objects found named (mpp_first_scripts), their slot and tree flag.
    pub first_scripts: Cell<[usize; FIRST]>,
    /// The slot of each found script (mpp_first_script_slot).
    pub first_script_slot: Cell<[u8; FIRST]>,
    /// The tree flag of each found script (mpp_first_script_tree).
    pub first_script_tree: Cell<[u8; FIRST]>,
    /// Scripts found not named, by address (mpp_first_not).
    pub first_not: Cell<[usize; FIRST_SEEN]>,
    /// Names given with the tree flag (mpp_first_trees).
    pub first_trees: Cell<u32>,
    /// Names given (mpp_first_count).
    pub first_count: Cell<u32>,
    /// Path keys of the scripts of the session's mods (mpp_mod_names); set at arming by the probe.
    pub mod_names: Cell<[u64; MODS]>,
    /// ...how many (mpp_mod_count).
    pub mod_count: Cell<u32>,
    /// Script objects once asked for, the lowest bit: a mod's (mpp_mod_seen).
    pub mod_seen: Cell<[usize; MOD_SEEN]>,
    /// MPP_NOTICE rows written for their frames (mpp_mod_rows).
    pub mod_rows: Cell<u32>,
    /// Player 1's own word to the scripts runs now (mpp_mod_said).
    pub mod_said: Cell<u32>,
    /// Claims with SLOT_ONCE in the table (mpp_once_count).
    pub once_count: Cell<u32>,
    /// native_gate_notices_per_player (mpp_notices_on); set before step 1.
    pub notices_on: Cell<i32>,
    /// native_gate_shared_groups (mpp_groups_on); set before step 1.
    pub groups_on: Cell<i32>,
    /// The slot of the notice frames on the MD stack now (mpp_notice_open).
    pub notice_open: Cell<u32>,
    /// ...and how many (mpp_notice_depth).
    pub notice_depth: Cell<u32>,
    /// The notice scripts' objects once found (mpp_notice_scripts).
    pub notice_scripts: Cell<[usize; NOTICE_SCRIPTS]>,
    /// Scripts found not a notice script (mpp_notice_not).
    pub notice_not: Cell<[usize; NOTICE_SEEN]>,
    /// Who started the live stream last, 0 nobody yet (mpp_camera_by).
    pub camera_by: Cell<u32>,
    /// The MPP_NOTICE ring (mpp_notice_rows).
    pub notice_rows: Cell<[NoticeRow; NOTICE_ROWS]>,
    /// Rows written (mpp_notice_rows_written).
    pub notice_rows_written: Cell<u32>,
    /// Rows read (mpp_notice_rows_read).
    pub notice_rows_read: Cell<u32>,
    /// The slot whose place event the forward hands to `place_cue` now, else 0 (mpp_place_slot).
    pub place_slot: Cell<u32>,
    /// ...and that cue (mpp_place_cue).
    pub place_cue: Cell<Address>,
    /// The denied scripts' objects once found (mpp_place_scripts_denied).
    pub place_scripts_denied: Cell<[usize; PLACE_DENIED_SCRIPTS]>,
    /// Scripts found allowed (mpp_place_scripts_allowed).
    pub place_scripts_allowed: Cell<[usize; PLACE_SEEN]>,
    /// The open place tree's slot (mpp_tree_slot).
    pub tree_slot: Cell<u32>,
    /// ...and its root frames on the stack (mpp_tree_roots).
    pub tree_roots: Cell<u32>,
    /// The tree's watched static cues (mpp_tree_watch).
    pub tree_watch: Cell<[TreeWatch; TREE_WATCH]>,
    /// Watched cues on the stack (mpp_tree_top).
    pub tree_top: Cell<u32>,
    /// Scripts shown to a slot (mpp_shown).
    pub shown: Cell<[ShownRec; SHOWN]>,
    /// Records in `shown` (mpp_shown_count).
    pub shown_count: Cell<u32>,
    /// The open tree is an approach tree (mpp_tree_first).
    pub tree_first: Cell<u32>,
    /// The slot the nobody's frames on the stack show for (mpp_shown_slot).
    pub shown_slot: Cell<u32>,
    /// ...and how many (mpp_shown_depth).
    pub shown_depth: Cell<u32>,
    /// The hooks' page near the image (mpp_page; a C test may set its own).
    pub page: Cell<Address>,
    /// X4's bytes at each constructor call (mpp_site_original).
    pub site_original: Cell<[[u8; SITE_BYTES]; CREATE_SITES]>,
    /// Our bytes there (mpp_site_patched).
    pub site_patched: Cell<[[u8; SITE_BYTES]; CREATE_SITES]>,
    /// 1 while our bytes are in (mpp_site_installed).
    pub site_installed: Cell<[i32; CREATE_SITES]>,
    /// The last uninstall found every call ours (mpp_hook_restored).
    pub hook_restored: Cell<i32>,
    /// Why the hook is not in, "-" (mpp_hook_why).
    pub hook_why: Cell<CText>,
    /// X4's bytes at each scheduler site (mpp_sched_original).
    pub sched_original: Cell<[[u8; SITE_BYTES]; SCHED_SITES]>,
    /// Our bytes there (mpp_sched_patched).
    pub sched_patched: Cell<[[u8; SITE_BYTES]; SCHED_SITES]>,
    /// 1 while our bytes are in (mpp_sched_installed).
    pub sched_installed: Cell<[i32; SCHED_SITES]>,
    /// X4's bytes at `REMOVE_NOTIFY_SITE` (`mpp_remove_notify_original`).
    pub remove_notify_original: Cell<[u8; SITE_BYTES]>,
    /// Our bytes at `REMOVE_NOTIFY_SITE` (`mpp_remove_notify_patched`).
    pub remove_notify_patched: Cell<[u8; SITE_BYTES]>,
    /// 1 while our bytes are in (`mpp_remove_notify_installed`).
    pub remove_notify_installed: Cell<i32>,
    /// X4's bytes at `FACTION_EXPR_SITE` (`mpp_faction_expr_original`).
    pub faction_expr_original: Cell<[u8; FACTION_EXPR_BYTES]>,
    /// Our bytes at `FACTION_EXPR_SITE` (`mpp_faction_expr_patched`).
    pub faction_expr_patched: Cell<[u8; FACTION_EXPR_BYTES]>,
    /// 1 while our bytes are in (`mpp_faction_expr_installed`).
    pub faction_expr_installed: Cell<i32>,
    /// X4's bytes at `FACTION_CONST_SITE` (`mpp_faction_const_original`).
    pub faction_const_original: Cell<[u8; SITE_BYTES]>,
    /// Our bytes at `FACTION_CONST_SITE` (`mpp_faction_const_patched`).
    pub faction_const_patched: Cell<[u8; SITE_BYTES]>,
    /// 1 while our bytes are in (`mpp_faction_const_installed`).
    pub faction_const_installed: Cell<i32>,
    /// The last step of the hold behind a load, 0 none (`mpp_hold_until`).
    pub hold_until: Cell<u32>,
    /// 1 while the pay action's Execute is ours (`mpp_pay_installed`).
    pub pay_installed: Cell<i32>,
    /// The mission faction's lookup (mpp_faction_of; tests replace it).
    pub faction_of: Cell<Option<extern "C" fn(u32) -> Opaque>>,
    /// X4's player faction the open scope replaced (mpp_faction_saved).
    pub faction_saved: Cell<Opaque>,
    /// ...and the slot's faction it put there (mpp_faction_put).
    pub faction_put: Cell<Opaque>,
    /// The slot whose faction scope is open, 0 none (mpp_faction_open).
    pub faction_open: Cell<u32>,
    /// 0: an owned frame runs in the scope it found (mpp_switch_on; initialised 1).
    pub switch_on: Cell<i32>,
    /// The current replayed call owes this client a presentation resume.
    pub call_lent: Cell<bool>,
    /// AI frames of a player's own entities on the stack now, per slot (mpp_ai_show_depth).
    pub ai_show_depth: Cell<[u32; SLOTS + 1]>,
    /// Ships that were given orders on this client.
    pub commands: super::commands::Commands,
    /// Root instances that show for one player.
    pub talks: super::shown_latch::Talks,
    /// Unscoped AI frames on the stack for each commanding player.
    pub cmd_show_depth: Cell<[u32; SLOTS + 1]>,
    /// The MPP_SWITCH ring (mpp_switch_rows).
    pub switch_rows: Cell<[SwitchRow; SWITCH_ROWS]>,
    /// Rows written (mpp_switch_rows_written).
    pub switch_rows_written: Cell<u32>,
    /// Rows read (mpp_switch_rows_read).
    pub switch_rows_read: Cell<u32>,
    /// native_gate_missions_per_player_ai_frames (mpp_ai_on); set before step 1.
    pub ai_on: Cell<i32>,
    /// native_gate_company_ai_frames (mpp_ai_company_on); set before step 1.
    pub company_on: Cell<i32>,
    /// Slot k's own company (a pool faction) as read at `companies_step`, NULL none (mpp_ai_companies).
    pub companies: Cell<[Opaque; SLOTS + 1]>,
    /// Some slot 2..N has one (mpp_ai_companies_any).
    pub companies_any: Cell<bool>,
    /// The step they were read at + 1, 0 not read (mpp_ai_companies_step).
    pub companies_step: Cell<u64>,
    /// Slot k's active mission ID while the manager holds another's (mpp_active).
    pub active: Cell<[u64; SLOTS + 1]>,
    /// The canonical ID while a scope is open (mpp_active_saved).
    pub active_saved: Cell<u64>,
    /// The slot whose active mission the manager holds now, 0 canonical (mpp_active_open).
    pub active_open: Cell<u32>,
    /// What this client's last presentation scope showed (mpp_active_shown_id).
    pub active_shown_id: Cell<u64>,
    /// Client k's own course as slot k's active mission (mpp_course).
    pub course: Cell<[u64; SLOTS + 1]>,
    /// Slot k's simulation active mission when that course was kept (mpp_course_base).
    pub course_base: Cell<[u64; SLOTS + 1]>,
    /// The missions as slot k's frame or scope began; 0: no course (mpp_course_missions).
    pub course_missions: Cell<[u64; SLOTS + 1]>,
    /// The missions' IDs and numbers as the open Guidance frame found them (mpp_order).
    pub order: Cell<[(u64, u32); ORDER_MAX]>,
    /// How many of them (mpp_order_count).
    pub order_count: Cell<usize>,
    /// The manager's next number then (mpp_order_next).
    pub order_next: Cell<u32>,
    /// A Guidance frame owes order_apply::leave (mpp_order_open).
    pub order_open: Cell<u32>,
    /// What the open presentation scope put in the manager (mpp_active_presented).
    pub active_presented: Cell<u64>,
    /// The open scope is client k's presentation (mpp_active_pres).
    pub active_pres: Cell<i32>,
    /// The Guidance script's frames counted when the open scope began (mpp_active_guidance_at; plain).
    pub active_guidance_at: Cell<i64>,
    /// Tests answer for X4's cues (mpp_active_own_test).
    pub active_own_test: Cell<Option<extern "C" fn(u32, u64) -> i32>>,
    /// Tests answer a mission's owner (mpp_mission_owner_test).
    pub mission_owner_test: Cell<Option<extern "C" fn(u64) -> u32>>,
    /// Test substitute for the Guidance cue lookup.
    pub course_test: Cell<Option<extern "C" fn(u64) -> i32>>,
    /// Tests answer this client's slot (mpp_local_slot_test).
    pub local_slot_test: Cell<Option<extern "C" fn() -> u32>>,
    /// Tests observe local HUD refreshes after Guidance clears or rejects a foreign active pick.
    pub hud_refresh_test: Cell<Option<extern "C" fn()>>,
    /// Tests answer the cue of an ID for a claim (mpp_claim_cue).
    pub claim_cue: Cell<Option<extern "C" fn(u64) -> Address>>,
    /// An outermost frame holds what the slot-1 enter put (mpp_a1_open).
    pub a1_open: Cell<i32>,
    /// mpp_active[1] was learnt (mpp_a1_known).
    pub a1_known: Cell<i32>,
    /// ...and that frame is the Guidance script's (mpp_a1_guidance).
    pub a1_guidance: Cell<i32>,
    /// What that frame was given (mpp_a1_put).
    pub a1_put: Cell<u64>,
    /// X4's value when the last such frame left (mpp_a1_left).
    pub a1_left: Cell<u64>,
    /// The hash of the text the joiner's admission restored (mpp_admitted_hash; admit.h writes it).
    pub admitted_hash: Cell<u64>,
    /// The restore's parsed claims (mpp_restore_table's static rows).
    pub restore_rows: Cell<[OwnerRec; OWNERS]>,
    /// gate.mpp_state's text (lua_mpp_state's static out).
    pub state_text: Cell<[u8; STATE_TEXT_BYTES]>,
    /// gate.mpp_notice_rows's text (lua_mpp_notice_rows' static out).
    pub rows_text: Cell<[u8; ROWS_TEXT_BYTES]>,
    /// The status row's counters.
    pub counts: Counters,
}

/// A zero counter (a static's initial value).
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The one state.
pub static STATE: State = State {
    owners: Cell::new([OwnerRec::ZERO; OWNERS]),
    count: Cell::new(0),
    expect_slots: Cell::new([0; 8]),
    expect_tokens: Cell::new([0; 8]),
    expect_count: Cell::new(0),
    expect_seq: Cell::new(0),
    depth: Cell::new(0),
    depth1: Cell::new(0),
    generating: Cell::new(0),
    gen1_depth: Cell::new(0),
    story_slot: Cell::new(0),
    story_key: Cell::new(0),
    story_missed: Cell::new(0),
    first: Cell::new([0; FIRST]),
    first_slot: Cell::new([0; FIRST]),
    first_tree: Cell::new([0; FIRST]),
    first_scripts: Cell::new([0; FIRST]),
    first_script_slot: Cell::new([0; FIRST]),
    first_script_tree: Cell::new([0; FIRST]),
    first_not: Cell::new([0; FIRST_SEEN]),
    first_trees: Cell::new(0),
    first_count: Cell::new(0),
    mod_names: Cell::new([0; MODS]),
    mod_count: Cell::new(0),
    mod_seen: Cell::new([0; MOD_SEEN]),
    mod_rows: Cell::new(0),
    mod_said: Cell::new(0),
    once_count: Cell::new(0),
    notices_on: Cell::new(0),
    groups_on: Cell::new(0),
    notice_open: Cell::new(0),
    notice_depth: Cell::new(0),
    notice_scripts: Cell::new([0; NOTICE_SCRIPTS]),
    notice_not: Cell::new([0; NOTICE_SEEN]),
    camera_by: Cell::new(0),
    notice_rows: Cell::new([NoticeRow::ZERO; NOTICE_ROWS]),
    notice_rows_written: Cell::new(0),
    notice_rows_read: Cell::new(0),
    place_slot: Cell::new(0),
    place_cue: Cell::new(Address::NULL),
    place_scripts_denied: Cell::new([0; PLACE_DENIED_SCRIPTS]),
    place_scripts_allowed: Cell::new([0; PLACE_SEEN]),
    tree_slot: Cell::new(0),
    tree_roots: Cell::new(0),
    tree_watch: Cell::new([TreeWatch::ZERO; TREE_WATCH]),
    tree_top: Cell::new(0),
    shown: Cell::new([ShownRec::ZERO; SHOWN]),
    shown_count: Cell::new(0),
    tree_first: Cell::new(0),
    shown_slot: Cell::new(0),
    shown_depth: Cell::new(0),
    page: Cell::new(Address::NULL),
    site_original: Cell::new([[0; SITE_BYTES]; CREATE_SITES]),
    site_patched: Cell::new([[0; SITE_BYTES]; CREATE_SITES]),
    site_installed: Cell::new([0; CREATE_SITES]),
    hook_restored: Cell::new(0),
    hook_why: Cell::new(CText::of(c"-")),
    sched_original: Cell::new([[0; SITE_BYTES]; SCHED_SITES]),
    sched_patched: Cell::new([[0; SITE_BYTES]; SCHED_SITES]),
    sched_installed: Cell::new([0; SCHED_SITES]),
    remove_notify_original: Cell::new([0; SITE_BYTES]),
    remove_notify_patched: Cell::new([0; SITE_BYTES]),
    remove_notify_installed: Cell::new(0),
    faction_expr_original: Cell::new([0; FACTION_EXPR_BYTES]),
    faction_expr_patched: Cell::new([0; FACTION_EXPR_BYTES]),
    faction_expr_installed: Cell::new(0),
    faction_const_original: Cell::new([0; SITE_BYTES]),
    faction_const_patched: Cell::new([0; SITE_BYTES]),
    faction_const_installed: Cell::new(0),
    hold_until: Cell::new(0),
    pay_installed: Cell::new(0),
    faction_of: Cell::new(Some(super::faction_apply::faction_of_native)),
    faction_saved: Cell::new(Opaque::NULL),
    faction_put: Cell::new(Opaque::NULL),
    faction_open: Cell::new(0),
    switch_on: Cell::new(1),
    call_lent: Cell::new(false),
    ai_show_depth: Cell::new([0; SLOTS + 1]),
    commands: super::commands::Commands::new(),
    talks: super::shown_latch::Talks::new(),
    cmd_show_depth: Cell::new([0; SLOTS + 1]),
    switch_rows: Cell::new([SwitchRow::ZERO; SWITCH_ROWS]),
    switch_rows_written: Cell::new(0),
    switch_rows_read: Cell::new(0),
    ai_on: Cell::new(0),
    company_on: Cell::new(0),
    companies: Cell::new([Opaque::NULL; SLOTS + 1]),
    companies_any: Cell::new(false),
    companies_step: Cell::new(0),
    changes: Changes::new(),
    active: Cell::new([0; SLOTS + 1]),
    active_saved: Cell::new(0),
    active_open: Cell::new(0),
    active_shown_id: Cell::new(0),
    course: Cell::new([0; SLOTS + 1]),
    course_base: Cell::new([0; SLOTS + 1]),
    course_missions: Cell::new([0; SLOTS + 1]),
    order: Cell::new([(0, 0); ORDER_MAX]),
    order_count: Cell::new(0),
    order_next: Cell::new(0),
    order_open: Cell::new(0),
    active_presented: Cell::new(0),
    active_pres: Cell::new(0),
    active_guidance_at: Cell::new(0),
    active_own_test: Cell::new(None),
    mission_owner_test: Cell::new(None),
    course_test: Cell::new(None),
    local_slot_test: Cell::new(None),
    hud_refresh_test: Cell::new(None),
    claim_cue: Cell::new(None),
    a1_open: Cell::new(0),
    a1_known: Cell::new(0),
    a1_guidance: Cell::new(0),
    a1_put: Cell::new(0),
    a1_left: Cell::new(0),
    admitted_hash: Cell::new(0),
    restore_rows: Cell::new([OwnerRec::ZERO; OWNERS]),
    state_text: Cell::new([0; STATE_TEXT_BYTES]),
    rows_text: Cell::new([0; ROWS_TEXT_BYTES]),
    counts: Counters {
        claims: ZERO,
        claim_gone: ZERO,
        full: ZERO,
        frames: ZERO,
        entered: ZERO,
        inside: ZERO,
        conflicts: ZERO,
        refused: ZERO,
        leave_failed: ZERO,
        calls: ZERO,
        call_refused: ZERO,
        pres_paused: ZERO,
        pres_resumed: ZERO,
        pres_resume_failed: ZERO,
        generations: ZERO,
        generated: ZERO,
        pruned: ZERO,
        created: ZERO,
        gen1_frames: ZERO,
        gen1_claims: ZERO,
        expect_pushed: ZERO,
        expect_claimed: ZERO,
        expect_dropped: ZERO,
        story_asked: ZERO,
        story_claimed: ZERO,
        story_passed: ZERO,
        most: ZERO,
        first_kept: ZERO,
        group_frames: ZERO,
        notice_frames: ZERO,
        notice_claims: ZERO,
        notice_forwarded: ZERO,
        notice_scoped: ZERO,
        notice_param: ZERO,
        notice_other: ZERO,
        notice_deeds1: ZERO,
        camera_frames: ZERO,
        place_frames: ZERO,
        place_claims: ZERO,
        place_released: ZERO,
        place_denials: ZERO,
        shown_frames: ZERO,
        talks_made: ZERO,
        talk_frames: ZERO,
        place1_frames: ZERO,
        tree_watched: ZERO,
        tree_claims: ZERO,
        tree_full: ZERO,
        first_tree_frames: ZERO,
        faction_swaps: ZERO,
        faction_same: ZERO,
        faction_changed: ZERO,
        pays: ZERO,
        pay_in: ZERO,
        pay_out: ZERO,
        held: ZERO,
        held_first: ZERO,
        ties: ZERO,
        tie_passes: ZERO,
        tie_left: ZERO,
        tie_over: ZERO,
        leaks: ZERO,
        leak_claims: ZERO,
        leak_none: ZERO,
        mod_object: ZERO,
        mod_param: ZERO,
        mod_scoped: ZERO,
        mod_held: ZERO,
        switched: ZERO,
        switch_refused: ZERO,
        switch_back_fails: ZERO,
        ai_frames: ZERO,
        ai_entered: ZERO,
        ai_inside: ZERO,
        ai_conflicts: ZERO,
        ai_refused: ZERO,
        ai_aboard: ZERO,
        ai_scrapped: ZERO,
        ai_show_frames: ZERO,
        cmd_notes: ZERO,
        cmd_frames: ZERO,
        ai_show1_frames: ZERO,
        active_swaps: ZERO,
        active_gone: ZERO,
        active_shown: ZERO,
        active_shown_changed: ZERO,
        active_guidance: ZERO,
        active_guidance_refused: ZERO,
        active_refused: ZERO,
        active_repaired: ZERO,
        active_courses: ZERO,
        a1_frames: ZERO,
        a1_swaps: ZERO,
        a1_outside: ZERO,
        a1_moved: ZERO,
        course_unheard: ZERO,
        course_ended: ZERO,
        course_kept: ZERO,
        order_back: ZERO,
        order_left: ZERO,
        sched_calls: [ZERO; SCHED_SITES],
        remove_notify_held: ZERO,
        ai_company: ZERO,
        ai_company_thread: ZERO,
    },
};

/// Frame-thread counter increment (preserves C's volatile LONG64 ABI without a locked bus stall).
#[inline]
pub fn count(counter: &AtomicI64) {
    let next = counter.load(x4::Ordering::Relaxed).wrapping_add(1);
    counter.store(next, x4::Ordering::Relaxed);
}
