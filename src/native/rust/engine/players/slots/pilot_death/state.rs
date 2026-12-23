//! The umbrella's own state (C's c_shared.h and the parts' statics): the slots' death records, the arming's
//! values, the pins' and the guard's answers, the events' text, the counts of game overs and ended seats, the
//! held keys, the causes, the sites' patches and the status counts. Neighbours and C tests read and write them
//! by the C names (c_api.rs state); the Rust parts still reach most of them through c_api's imports.
//! pilot_native and pilot_inputs declare pdeath_why and pveh_why ahead of this module, as the shell does.
use core::ffi::{c_char, c_int, c_uint};

use x4::{Address, AtomicI32, AtomicI64, CText, Cell};

use super::notice_sites::{DID_SITES, DidSite};
use super::notices::SITES as NOTICE_SITES;
use super::place_sites::SITES;
use super::types::{CauseRecord, DeathSlot, PLAYER_SLOTS, SCAN_POSTS};

/// The events' text buffer (C's pdeath_events).
pub const EVENTS_BYTES: usize = 1024;
/// X4's key ids a held-key table covers (C's pdeath_held rows).
pub const HELD_KEYS: usize = 512;

/// The due lookup returns this entry to the caller with the same alignment as the C array.
#[repr(C, align(16))]
pub struct DueEntry {
    /// One listener entry, also visible to C as pvehk_due_fake.
    pub bytes: Cell<[u8; 48]>,
}

impl DueEntry {
    /// The same aligned buffer is returned to the listener lookup and exposed to C.
    pub fn address(&self) -> Address {
        Address::new(self.bytes.as_ptr() as usize)
    }
}

/// The state, C's statics in their types.
#[repr(C, align(16))]
pub struct State {
    /// C's pdeath_slots: slot k's record at k - 1.
    pub slots: Cell<[DeathSlot; PLAYER_SLOTS as usize]>,
    /// C's pdeath_delay: the respawn's delay in ticks; 0 none.
    pub delay: Cell<c_uint>,
    /// C's pdeath_suit: native_gate_pilot_death_suit.
    pub suit: Cell<c_int>,
    /// C's pdeath_pins_checked: 1 held, -1 failed.
    pub pins_checked: Cell<c_int>,
    /// C's pdeath_guard_installed.
    pub guard_installed: Cell<c_int>,
    /// C's pdeath_guard_patched: the game over call's bytes as patched.
    pub guard_patched: Cell<[u8; 5]>,
    /// C's pdeath_stage.
    pub stage: Cell<CText>,
    /// C's pdeath_why: "-", or why the death pass (or a slot start or boarding) failed.
    pub why: Cell<CText>,
    /// C's pveh_why: "-", or why slot 1's vehicle change was refused.
    pub vehicle_why: Cell<CText>,
    /// C's pdeath_events: the events since the last gate.pilot_death_frame.
    pub events: Cell<[c_char; EVENTS_BYTES]>,
    /// C's pdeath_event_length.
    pub event_length: Cell<usize>,
    /// C's pdeath_game_overs (Interlocked).
    pub game_overs: AtomicI64,
    /// C's pdeath_player_killed_mask (Interlocked): slots whose U::Player was killed or evacuated.
    pub player_killed_mask: AtomicI32,
    /// C's pdeath_player_killed_no_stay (Interlocked): player-killed slots that skip spacesuit stay.
    pub player_killed_no_stay: AtomicI32,
    /// C's pdeath_evacuating (Interlocked): re-entrancy guard while X4's emergency eject runs.
    pub evacuating: AtomicI32,
    /// C's pdeath_player_evacs (Interlocked): slot 1 evacuations before KillRecursive.
    pub player_evacs: AtomicI64,
    /// C's pdeath_released: seats ended with the ship whole.
    pub released: Cell<c_uint>,
    /// C's pdeath_retired: seats ended with the kill already through.
    pub retired: Cell<c_uint>,
    /// C's pdeath_held: slot 1's held keys, [kind][id] (kind 1: a range).
    pub held: Cell<[[u8; HELD_KEYS]; 2]>,
    /// C's pdeath_causes: per slot, the last kill of its ship.
    pub causes: Cell<[CauseRecord; PLAYER_SLOTS as usize]>,
    /// C's pdeath_cause_ships: per slot, the ship whose kill counts.
    pub cause_ships: Cell<[u64; PLAYER_SLOTS as usize]>,
    /// C's pdeath_causes_noted (Interlocked).
    pub causes_noted: AtomicI64,
    /// C's pdeath_causes_elsewhere: deliveries off the UI thread (Interlocked).
    pub causes_elsewhere: AtomicI64,
    /// C's pvehk_outs: a status count.
    pub outs: Cell<u64>,
    /// C's pvehk_homes: a status count.
    pub homes: Cell<u64>,
    /// C's pvehk_far: a status count.
    pub far: Cell<u64>,
    /// C's pvehk_taken_in: a status count.
    pub taken_in: Cell<u64>,
    /// C's pveh_allow_until: a tick (the status row's).
    pub allow_until: Cell<u64>,
    /// C's pveh_adopts: a status count.
    pub adopts: Cell<u64>,
    /// C's pveh_lefts: a status count.
    pub lefts: Cell<u64>,
    /// Optional player supplied by a vehicle test.
    pub vehicle_player_test: Cell<Address>,
    /// C's pveh_aboards: a status count.
    pub aboards: Cell<u64>,
    /// C's pveh_aboard_until: a tick (the status row's).
    pub aboard_until: Cell<u64>,
    /// C's pvehk_delivered_scoped: a status count (Interlocked).
    pub delivered_scoped: AtomicI64,
    /// C's pvehk_delivered_plain: a status count (Interlocked).
    pub delivered_plain: AtomicI64,
    /// C's pvehk_delivered_inside: a status count (Interlocked).
    pub delivered_inside: AtomicI64,
    /// C's pvehk_delivered_unseated: a status count (Interlocked).
    pub delivered_unseated: AtomicI64,
    /// Shared entry for an event with no listeners and a nonempty tail.
    pub due_fake: DueEntry,
    /// C's pvehk_due_patched: the due lookup's call as patched.
    pub due_patched: Cell<[u8; 5]>,
    /// C's pvehk_due_installed: the due lookup's site installed.
    pub due_installed: Cell<c_int>,
    /// C's pvehk_due_why: why the due site is not installed.
    pub due_why: Cell<CText>,
    /// C's pvehk_due_batched: a status count (Interlocked).
    pub due_batched: AtomicI64,
    /// C's pvehk_event_test_flag: tests: the flag of the last post.
    pub event_test_flag: Cell<u8>,
    /// C's pvehk_scan_installed: the scan's site installed.
    pub scan_installed: Cell<c_int>,
    /// C's pvehk_scan_patched: the scan's entry as patched.
    pub scan_patched: Cell<[u8; 5]>,
    /// C's pvehk_scans_scoped: a status count (Interlocked).
    pub scans_scoped: AtomicI64,
    /// C's pvehk_scans_plain: a status count (Interlocked).
    pub scans_plain: AtomicI64,
    /// C's pvehk_scan_post_patched: the scan's post sites as patched.
    pub scan_post_patched: Cell<[[u8; 5]; SCAN_POSTS as usize]>,
    /// C's pvehk_scan_posts_installed: the scan's post sites installed.
    pub scan_posts_installed: Cell<c_int>,
    /// C's pvehk_scan_posts_forwarded: a status count (Interlocked).
    pub scan_posts_forwarded: AtomicI64,
    /// C's pvehk_place_patched: the place sites as patched.
    pub place_patched: Cell<[[u8; 5]; SITES as usize]>,
    /// C's pvehk_place_installed: the place sites installed.
    pub place_installed: Cell<c_int>,
    /// C's pvehk_place_seen: a status count (Interlocked).
    pub place_seen: AtomicI64,
    /// C's pvehk_place_own: a status count (Interlocked).
    pub place_own: AtomicI64,
    /// C's pvehk_place_body: a status count (Interlocked).
    pub place_body: AtomicI64,
    /// C's pvehk_place_forwarded: a status count (Interlocked).
    pub place_forwarded: AtomicI64,
    /// C's pvehk_place_unscoped: a status count (Interlocked).
    pub place_unscoped: AtomicI64,
    /// C's pvehk_place1_posts: a status count (Interlocked).
    pub place1_posts: AtomicI64,
    /// C's pvehk_now_patched: the immediate post's site as patched.
    pub now_patched: Cell<[u8; 5]>,
    /// C's pvehk_now_installed: the immediate post's site installed.
    pub now_installed: Cell<c_int>,
    /// C's pvehk_now_forwarded: a status count (Interlocked).
    pub now_forwarded: AtomicI64,
    /// C's pvehk_now_unscoped: a status count (Interlocked).
    pub now_unscoped: AtomicI64,
    /// C's pvehk_object_rewritten: a status count (Interlocked).
    pub object_rewritten: AtomicI64,
    /// C's pvehk_kinds_why: why the kinds are off.
    pub kinds_why: Cell<CText>,
    /// C's ptele_fade_site: a flag.
    pub fade_site: Cell<c_int>,
    /// C's pvehk_fade_installed: a flag.
    pub fade_installed: Cell<c_int>,
    /// C's pvehk_fade_site_test: tests: the site answer (-1 none).
    pub fade_site_test: Cell<c_int>,
    /// C's pvehk_fade_patched: a site's bytes as patched.
    pub fade_patched: Cell<[u8; 5]>,
    /// C's pvehk_fades_shown: a status count (Interlocked).
    pub fades_shown: AtomicI64,
    /// C's pvehk_fades_kept: a status count (Interlocked).
    pub fades_kept: AtomicI64,
    /// C's pvehk_menu_installed: a flag.
    pub menu_installed: Cell<c_int>,
    /// C's pvehk_menu_site_test: tests: the site answer (-1 none).
    pub menu_site_test: Cell<c_int>,
    /// C's pvehk_menu_conv: a flag.
    pub menu_conv: Cell<c_int>,
    /// C's pvehk_menu_patched: a site's bytes as patched.
    pub menu_patched: Cell<[u8; 5]>,
    /// C's pvehk_menus_shown: a status count (Interlocked).
    pub menus_shown: AtomicI64,
    /// C's pvehk_menus_kept: a status count (Interlocked).
    pub menus_kept: AtomicI64,
    /// C's pvehk_menu_conv_kept: a status count (Interlocked).
    pub menu_conv_kept: AtomicI64,
    /// C's pvehk_menu_conv_cancelled: a status count (Interlocked).
    pub menu_conv_cancelled: AtomicI64,
    /// C's pvehk_zone_installed: a flag.
    pub zone_installed: Cell<c_int>,
    /// C's pvehk_zone_patched: a site's bytes as patched.
    pub zone_patched: Cell<[u8; 5]>,
    /// C's pvehk_zone_own: a status count (Interlocked).
    pub zone_own: AtomicI64,
    /// C's pvehk_zone_none: a status count (Interlocked).
    pub zone_none: AtomicI64,
    /// C's pvehk_events_more: a flag.
    pub events_more: Cell<c_int>,
    /// C's pvehk_events_unscoped: a status count (Interlocked).
    pub events_unscoped: AtomicI64,
    /// C's pvehk_events_on: a flag.
    pub events_on: Cell<c_int>,
    /// C's pvehk_events_posted: a status count (Interlocked).
    pub events_posted: AtomicI64,
    /// C's pvehk_computer_player_pins_ok: a flag.
    pub computer_player_pins_ok: Cell<c_int>,
    /// C's pvehk_computer_hazard_installed: a flag.
    pub computer_hazard_installed: Cell<c_int>,
    /// C's pvehk_computer_atmosphere_installed: a flag.
    pub computer_atmosphere_installed: Cell<c_int>,
    /// C's pvehk_hazard_click_installed: a flag.
    pub hazard_click_installed: Cell<c_int>,
    /// C's pvehk_computer_hazard_patched: a site's bytes as patched.
    pub computer_hazard_patched: Cell<[u8; 6]>,
    /// C's pvehk_computer_atmosphere_patched: a site's bytes as patched.
    pub computer_atmosphere_patched: Cell<[u8; 5]>,
    /// C's pvehk_hazard_click_patched: a site's bytes as patched.
    pub hazard_click_patched: Cell<[u8; 5]>,
    /// C's pvehk_clicks_moved: a status count (Interlocked).
    pub clicks_moved: AtomicI64,
    /// C's pvehk_clicks_kept: a status count (Interlocked).
    pub clicks_kept: AtomicI64,
    /// Warnings heard for a player on this client.
    pub clicks_played: AtomicI64,
    /// Warnings withheld on a different client.
    pub clicks_dropped: AtomicI64,
    /// C's pvehk_computer_on: a flag.
    pub computer_on: Cell<c_int>,
    /// C's pvehk_computer_installed: a flag.
    pub computer_installed: Cell<c_int>,
    /// C's pvehk_computer_engaged_patched: a site's bytes as patched.
    pub computer_engaged_patched: Cell<[u8; 6]>,
    /// C's pvehk_computer_disengaged_patched: a site's bytes as patched.
    pub computer_disengaged_patched: Cell<[u8; 5]>,
    /// C's pvehk_computer_seen: a status count (Interlocked).
    pub computer_seen: AtomicI64,
    /// C's pvehk_computer_forwarded: a status count (Interlocked).
    pub computer_forwarded: AtomicI64,
    /// C's pvehk_computer_unscoped: a status count (Interlocked).
    pub computer_unscoped: AtomicI64,
    /// C's pvehk_bar_pins_ok: a flag.
    pub bar_pins_ok: Cell<c_int>,
    /// C's pvehk_bar_installed: a flag.
    pub bar_installed: Cell<c_int>,
    /// C's pvehk_bar_show_patched: a site's bytes as patched.
    pub bar_show_patched: Cell<[u8; 8]>,
    /// C's pvehk_bar_hide_patched: a site's bytes as patched.
    pub bar_hide_patched: Cell<[u8; 8]>,
    /// C's pvehk_bar_show_disp: an offset read at the install.
    pub bar_show_disp: Cell<i32>,
    /// C's pvehk_bar_hide_disp: an offset read at the install.
    pub bar_hide_disp: Cell<i32>,
    /// C's pvehk_bar_shown: a status count (Interlocked).
    pub bar_shown: AtomicI64,
    /// C's pvehk_bar_hidden: a status count (Interlocked).
    pub bar_hidden: AtomicI64,
    /// C's pvehk_bar_kept: a status count (Interlocked).
    pub bar_kept: AtomicI64,
    /// C's pvehk_hold_installed: a flag.
    pub hold_installed: Cell<c_int>,
    /// C's pvehk_hold_release_patched: a site's bytes as patched.
    pub hold_release_patched: Cell<[u8; 5]>,
    /// C's pvehk_hold_stop_original: a site's bytes as patched.
    pub hold_stop_original: Cell<[u8; 7]>,
    /// C's pvehk_hold_stop_patched: a site's bytes as patched.
    pub hold_stop_patched: Cell<[u8; 7]>,
    /// C's pvehk_hold_own: a status count (Interlocked).
    pub hold_own: AtomicI64,
    /// C's pvehk_hold_kept: a status count (Interlocked).
    pub hold_kept: AtomicI64,
    /// C's pvehk_hold_steer: a status count (Interlocked).
    pub hold_steer: AtomicI64,
    /// C's pvehk_handover_on: a flag.
    pub handover_on: Cell<c_int>,
    /// C's pvehk_handovers: a status count (Interlocked).
    pub handovers: AtomicI64,
    /// Optional highway byte supplied by a handover test.
    pub handover_highway_test: Cell<Address>,
    /// Optional co-op predicate for trade-completed delivery tests (`pvehk_trade_coop_test`).
    pub trade_coop_test: Cell<Option<extern "C" fn(c_uint) -> c_int>>,
    /// C's pvehk_forward_on: a flag.
    pub forward_on: Cell<c_int>,
    /// C's pvehk_chains_on: a flag.
    pub chains_on: Cell<c_int>,
    /// C's pvehk_forward_events: a status count (Interlocked).
    pub forward_events: AtomicI64,
    /// C's pvehk_forward_calls: a status count (Interlocked).
    pub forward_calls: AtomicI64,
    /// C's pvehk_forward_owned: a status count (Interlocked).
    pub forward_owned: AtomicI64,
    /// Answers sent to a listener of the acting slot.
    pub forward_answers: AtomicI64,
    /// C's pvehk_forward_over: a status count (Interlocked).
    pub forward_over: AtomicI64,
    /// C's pvehk_chain_calls: a status count (Interlocked).
    pub chain_calls: AtomicI64,
    /// C's pvehk_forward_slot: a slot number.
    pub forward_slot: Cell<c_uint>,
    /// C's pvehk_place1_open: a slot number.
    pub place1_open: Cell<c_uint>,
    /// C's pvehk_place_mode: a flag.
    pub place_mode: Cell<c_int>,
    /// C's pvehk_objcond_installed: a flag.
    pub objcond_installed: Cell<c_int>,
    /// C's pvehk_object_from: a value of the last rewrite.
    pub object_from: Cell<u64>,
    /// C's pvehk_object_to: a value of the last rewrite.
    pub object_to: Cell<u64>,
    /// C's pvehk_place_denied: a status count (Interlocked).
    pub place_denied: AtomicI64,
    /// C's pvehk_enter_installed: a flag.
    pub enter_installed: Cell<c_int>,
    /// C's pvehk_enter_patched: a site's bytes as patched.
    pub enter_patched: Cell<[[u8; 5]; 2]>,
    /// C's pvehk_enters: a status count (Interlocked).
    pub enters: AtomicI64,
    /// C's pvehk_enters_else: a status count (Interlocked).
    pub enters_else: AtomicI64,
    /// C's pvehk_enters_x4: a status count (Interlocked).
    pub enters_x4: AtomicI64,
    /// C's pvehk_board_no_home: a status count (Interlocked).
    pub board_no_home: AtomicI64,
    /// C's pvehk_enters_unscoped: a status count (Interlocked).
    pub enters_unscoped: AtomicI64,
    /// C's pvehk_aboards: a status count (Interlocked).
    pub suit_aboards: AtomicI64,
    /// C's pvehk_board_others: a status count (Interlocked).
    pub board_others: AtomicI64,
    /// C's pvehk_poll_on: a flag.
    pub poll_on: Cell<c_int>,
    /// C's pvehk_polls: a status count (Interlocked).
    pub polls: AtomicI64,
    /// C's pvehk_poll_entered: a status count (Interlocked).
    pub poll_entered: AtomicI64,
    /// C's pvehk_fade_head: X4's bytes or numbers the part checks or writes (C's const table).
    pub fade_head: Cell<[u8; 9]>,
    /// C's pvehk_menu_head: X4's bytes or numbers the part checks or writes (C's const table).
    pub menu_head: Cell<[u8; 5]>,
    /// C's pvehk_zone_head: X4's bytes or numbers the part checks or writes (C's const table).
    pub zone_head: Cell<[u8; 5]>,
    /// C's pvehk_computer_hazard_movs: X4's bytes or numbers the part checks or writes (C's const table).
    pub computer_hazard_movs: Cell<[u8; 6]>,
    /// C's pvehk_computer_movs: X4's bytes or numbers the part checks or writes (C's const table).
    pub computer_movs: Cell<[u8; 6]>,
    /// C's pvehk_bar_original: X4's bytes or numbers the part checks or writes (C's const table).
    pub bar_original: Cell<[u8; 8]>,
    /// C's pvehk_hold_steer_at: X4's bytes or numbers the part checks or writes (C's const table).
    pub hold_steer_at: Cell<[u16; 5]>,
    /// C's pvehk_hold_stop_middle: X4's bytes or numbers the part checks or writes (C's const table).
    pub hold_stop_middle: Cell<[u8; 6]>,
    /// C's pvehk_fwd_once_events: X4's bytes or numbers the part checks or writes (C's const table).
    pub fwd_once_events: Cell<[c_uint; 4]>,
    /// C's pvehk_did_sites: the notice sites, their install state and counts.
    pub notice_sites: Cell<[DidSite; NOTICE_SITES as usize]>,
    /// C's psnd_why: why the hazard sound last stayed X4's ("-": never).
    pub sound_why: Cell<CText>,
    /// C's pvehk_object_event: the shared cue's event a forwarded object change is being delivered for.
    pub object_event: Cell<Address>,
    /// C's pvehk_place_sites: X4's post calls of a player's place changes (C's const table).
    pub place_sites: Cell<[c_uint; SITES as usize]>,
    /// C's pvehk_scan_head: the scan routine's first bytes, mov rax,rsp; mov [rax+0x10],dl (C's const table).
    pub scan_head: Cell<[u8; 6]>,
    /// C's pvehk_scan_post_sites: X4's post calls inside the scan routine (C's const table).
    pub scan_post_sites: Cell<[c_uint; SCAN_POSTS as usize]>,
}

/// The one state.
pub static STATE: State = State {
    slots: Cell::new([DeathSlot::ZERO; PLAYER_SLOTS as usize]),
    delay: Cell::new(0),
    suit: Cell::new(0),
    pins_checked: Cell::new(0),
    guard_installed: Cell::new(0),
    guard_patched: Cell::new([0; 5]),
    stage: Cell::new(CText::of(c"off")),
    why: Cell::new(CText::of(c"-")),
    vehicle_why: Cell::new(CText::of(c"-")),
    events: Cell::new([0; EVENTS_BYTES]),
    event_length: Cell::new(0),
    game_overs: AtomicI64::new(0),
    player_killed_mask: AtomicI32::new(0),
    player_killed_no_stay: AtomicI32::new(0),
    evacuating: AtomicI32::new(0),
    player_evacs: AtomicI64::new(0),
    released: Cell::new(0),
    retired: Cell::new(0),
    held: Cell::new([[0; HELD_KEYS]; 2]),
    causes: Cell::new([CauseRecord::ZERO; PLAYER_SLOTS as usize]),
    cause_ships: Cell::new([0; PLAYER_SLOTS as usize]),
    causes_noted: AtomicI64::new(0),
    causes_elsewhere: AtomicI64::new(0),
    outs: Cell::new(0),
    homes: Cell::new(0),
    far: Cell::new(0),
    taken_in: Cell::new(0),
    allow_until: Cell::new(0),
    adopts: Cell::new(0),
    lefts: Cell::new(0),
    vehicle_player_test: Cell::new(Address::NULL),
    aboards: Cell::new(0),
    aboard_until: Cell::new(0),
    delivered_scoped: AtomicI64::new(0),
    delivered_plain: AtomicI64::new(0),
    delivered_inside: AtomicI64::new(0),
    delivered_unseated: AtomicI64::new(0),
    due_fake: DueEntry { bytes: Cell::new([0; 48]) },
    due_patched: Cell::new([0; 5]),
    due_installed: Cell::new(0),
    due_why: Cell::new(CText::of(c"-")),
    due_batched: AtomicI64::new(0),
    event_test_flag: Cell::new(0),
    scan_installed: Cell::new(0),
    scan_patched: Cell::new([0; 5]),
    scans_scoped: AtomicI64::new(0),
    scans_plain: AtomicI64::new(0),
    scan_post_patched: Cell::new([[0; 5]; SCAN_POSTS as usize]),
    scan_posts_installed: Cell::new(0),
    scan_posts_forwarded: AtomicI64::new(0),
    place_patched: Cell::new([[0; 5]; SITES as usize]),
    place_installed: Cell::new(0),
    place_seen: AtomicI64::new(0),
    place_own: AtomicI64::new(0),
    place_body: AtomicI64::new(0),
    place_forwarded: AtomicI64::new(0),
    place_unscoped: AtomicI64::new(0),
    place1_posts: AtomicI64::new(0),
    now_patched: Cell::new([0; 5]),
    now_installed: Cell::new(0),
    now_forwarded: AtomicI64::new(0),
    now_unscoped: AtomicI64::new(0),
    object_rewritten: AtomicI64::new(0),
    kinds_why: Cell::new(CText::of(c"off")),
    fade_site: Cell::new(0),
    fade_installed: Cell::new(0),
    fade_site_test: Cell::new(-1),
    fade_patched: Cell::new([0; 5]),
    fades_shown: AtomicI64::new(0),
    fades_kept: AtomicI64::new(0),
    menu_installed: Cell::new(0),
    menu_site_test: Cell::new(-1),
    menu_conv: Cell::new(0),
    menu_patched: Cell::new([0; 5]),
    menus_shown: AtomicI64::new(0),
    menus_kept: AtomicI64::new(0),
    menu_conv_kept: AtomicI64::new(0),
    menu_conv_cancelled: AtomicI64::new(0),
    zone_installed: Cell::new(0),
    zone_patched: Cell::new([0; 5]),
    zone_own: AtomicI64::new(0),
    zone_none: AtomicI64::new(0),
    events_more: Cell::new(0),
    events_unscoped: AtomicI64::new(0),
    events_on: Cell::new(0),
    events_posted: AtomicI64::new(0),
    computer_player_pins_ok: Cell::new(0),
    computer_hazard_installed: Cell::new(0),
    computer_atmosphere_installed: Cell::new(0),
    hazard_click_installed: Cell::new(0),
    computer_hazard_patched: Cell::new([0; 6]),
    computer_atmosphere_patched: Cell::new([0; 5]),
    hazard_click_patched: Cell::new([0; 5]),
    clicks_moved: AtomicI64::new(0),
    clicks_kept: AtomicI64::new(0),
    clicks_played: AtomicI64::new(0),
    clicks_dropped: AtomicI64::new(0),
    computer_on: Cell::new(0),
    computer_installed: Cell::new(0),
    computer_engaged_patched: Cell::new([0; 6]),
    computer_disengaged_patched: Cell::new([0; 5]),
    computer_seen: AtomicI64::new(0),
    computer_forwarded: AtomicI64::new(0),
    computer_unscoped: AtomicI64::new(0),
    bar_pins_ok: Cell::new(0),
    bar_installed: Cell::new(0),
    bar_show_patched: Cell::new([0; 8]),
    bar_hide_patched: Cell::new([0; 8]),
    bar_show_disp: Cell::new(0),
    bar_hide_disp: Cell::new(0),
    bar_shown: AtomicI64::new(0),
    bar_hidden: AtomicI64::new(0),
    bar_kept: AtomicI64::new(0),
    hold_installed: Cell::new(0),
    hold_release_patched: Cell::new([0; 5]),
    hold_stop_original: Cell::new([0; 7]),
    hold_stop_patched: Cell::new([0; 7]),
    hold_own: AtomicI64::new(0),
    hold_kept: AtomicI64::new(0),
    hold_steer: AtomicI64::new(0),
    handover_on: Cell::new(0),
    handovers: AtomicI64::new(0),
    handover_highway_test: Cell::new(Address::NULL),
    trade_coop_test: Cell::new(None),
    forward_on: Cell::new(0),
    chains_on: Cell::new(0),
    forward_events: AtomicI64::new(0),
    forward_calls: AtomicI64::new(0),
    forward_owned: AtomicI64::new(0),
    forward_answers: AtomicI64::new(0),
    forward_over: AtomicI64::new(0),
    chain_calls: AtomicI64::new(0),
    forward_slot: Cell::new(0),
    place1_open: Cell::new(0),
    place_mode: Cell::new(0),
    objcond_installed: Cell::new(0),
    object_from: Cell::new(0),
    object_to: Cell::new(0),
    place_denied: AtomicI64::new(0),
    enter_installed: Cell::new(0),
    enter_patched: Cell::new([[0; 5]; 2]),
    enters: AtomicI64::new(0),
    enters_else: AtomicI64::new(0),
    enters_x4: AtomicI64::new(0),
    board_no_home: AtomicI64::new(0),
    enters_unscoped: AtomicI64::new(0),
    suit_aboards: AtomicI64::new(0),
    board_others: AtomicI64::new(0),
    poll_on: Cell::new(0),
    polls: AtomicI64::new(0),
    poll_entered: AtomicI64::new(0),
    fade_head: Cell::new([0x48, 0x83, 0xec, 0x48, 0x48, 0x8b, 0x44, 0x24, 0x70]),
    menu_head: Cell::new([0x48, 0x89, 0x5c, 0x24, 0x08]),
    zone_head: Cell::new([0x48, 0x89, 0x74, 0x24, 0x20]),
    computer_hazard_movs: Cell::new([0x48, 0x8b, 0xd6, 0x48, 0x8b, 0xcf]),
    computer_movs: Cell::new([0x49, 0x8b, 0xd6, 0x48, 0x8b, 0xce]),
    bar_original: Cell::new([0x48, 0x8b, 0x09, 0x48, 0x85, 0xc9, 0x74, 0x09]),
    hold_steer_at: Cell::new([0x9053, 0x9056, 0x9057, 0x9058, 0x9059]),
    hold_stop_middle: Cell::new([0x0f, 0xb6, 0xd0, 0x48, 0x8b, 0xcb]),
    fwd_once_events: Cell::new([0x2baaf50, 0x2b48e40, 0x2b48dd0, 0x2b48e08]),
    notice_sites: Cell::new(DID_SITES),
    sound_why: Cell::new(CText::of(c"-")),
    object_event: Cell::new(Address::NULL),
    place_sites: Cell::new([0x6cf155, 0x6cf200, 0x6cf29a, 0x6cef55, 0x6cf000, 0x6cf09a, 0x6cedf6, 0x6ceea7]),
    scan_head: Cell::new([0x48, 0x8b, 0xc4, 0x88, 0x50, 0x10]),
    scan_post_sites: Cell::new([0x71d9d2, 0x71d9e8, 0x71db78, 0x71ed2a, 0x71efd7]),
};
