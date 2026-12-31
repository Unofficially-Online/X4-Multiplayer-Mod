//! Pilot death exposes its entry points, status and shared state to the C tests and neighbouring modules.
//! The generated header also checks constants and layouts against the Rust definitions.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;

use x4::c::{Opaque, Volatile, c_uchar, flag, uintptr_t};
use x4::data::player::proposed::site::MOVE_HAZARD_CLICK_SOUND_CALL;
use x4::{Address, CText};

use super::callbacks::CALLBACKS;
use super::menu_site::simulation as simulation_menu;
use super::notice_sites::DidSite;
use super::status_write::status_c;
use super::suit_state::{self, ExitState, KitFunctions, LaunchFunctions, STATE, SuitFunctions, WatchRow};
use super::suit_wares::{SuitList, SuitMap, SuitWare};
use super::types::{self, CauseRecord, DeathSlot, PLAYER_SLOTS, SCAN_POSTS, SUIT_ID, SUIT_WARES, TICK_MAX};
use super::{
    airlock, airlock_pass, airlock_seat, arm, autopilot_bar, cause_note, computer_forward, computer_pins,
    computer_sites, deliver, dock_poll, dying, entry_hooks, entry_sites, forward_calls, guard_install, kinds,
    lua_export, md_events, notice_sites, notices, numbers, pass, pins_verify, place, place_sites, respawn,
    scan, seat_events, shared_listeners, state, suit_entry, suit_kit, suit_launch, suit_wares, vehicle1,
    x4_needs, zone,
};

/// The scan's post sites under the C name (a state array's length).
pub const PVEHK_SCAN_POSTS: usize = SCAN_POSTS as usize;
/// The place sites under the C name (a state array's length).
pub const PVEHK_PLACE_SITES: usize = place_sites::SITES as usize;

/// The notice sites under the C name (a state array's length).
pub const PVEHK_DID_SITES: usize = notices::SITES as usize;

/// pilot_inputs' PILOT_SLOTS under its C name (the state's array length).
pub const PILOT_SLOTS: usize = PLAYER_SLOTS as usize;

/// X4's fade routine (pvehk_fade_fn).
pub type FadeFn = extern "C" fn(f64, f64, f64, f64, u64, u64, u64, u64, u64) -> *mut c_void;
/// The conversation cancel (conv_cancel_fn): manager, force; X4's answer byte.
pub type CancelFn = extern "C" fn(*mut c_void, u8) -> u8;
/// X4's menu routine (pvehk_menu_fn): the menu's name.
pub type MenuFn = extern "C" fn(*mut c_void);
/// X4's environment zone routine (pvehk_zone_fn): the controller.
pub type ZoneFn = extern "C" fn(*mut c_void);
/// X4's suit entry (pvehk_enter_fn): player, suit, room, two more of X4's arguments.
pub type EnterFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, u8);
/// X4's connection search (pvehk_find_fn): out, connections, slot, flags, filter.
pub type FindFn = extern "C" fn(*mut u64, *mut c_void, c_uint, u8, *mut c_void) -> *mut c_void;
/// X4's sound start (pvehk_sound_fn), its fourteen arguments.
pub type SoundFn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    c_int,
    f32,
    f32,
    i16,
    f64,
    c_int,
    *mut c_void,
    *mut c_void,
) -> usize;
/// X4's ship computer lookup: player, out.
pub type ComputerFn = extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut c_void;
/// X4's event post: source, event, time, immediate.
pub type PostFn = extern "C" fn(*mut c_void, *mut c_void, f64, u8) -> usize;
/// X4's immediate queue call (pvehk_now_fn).
pub type NowFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, f64, u8);
/// X4's object condition check (pvehk_objcond_fn).
pub type ObjectConditionFn = extern "C" fn(*mut c_void, *mut u8, *mut c_void, *mut c_void) -> u8;
/// X4's listener lookup: source, event type.
pub type LookupFn = extern "C" fn(*mut c_void, c_uint) -> *mut u8;
/// A cue's owning slot (0 nobody).
pub type CueOwnerFn = extern "C" fn(*const u8) -> c_uint;
/// Whether the slot's faction owns a ship (1 yes).
pub type OwnedFn = extern "C" fn(*mut u8) -> c_int;
/// The tests' event post in place of X4's (player, event vtable RVA, two values).
pub type EventPostFn = extern "C" fn(*mut c_void, c_uint, u64, u64);
/// Slot k's boarding target in a room.
pub type AboardFn = extern "C" fn(c_uint, *mut u8) -> *mut u8;
/// X4's flight release of a controller.
pub type HoldReleaseFn = extern "C" fn(*mut c_void) -> u64;
/// X4's flight take of a controller: controller, flight.
pub type HoldTakeFn = extern "C" fn(*mut c_void, u8) -> u64;
/// X4's flight authority of a controller.
pub type HoldAuthorityFn = extern "C" fn(*mut c_void) -> u8;
/// A yes/no check of a component or player (1 yes).
pub type PlaceCheckFn = extern "C" fn(*const u8) -> c_int;
/// An event delivered to a player: player, event.
pub type TellFn = extern "C" fn(*mut u8, *const u8);
/// X4's scan call: player, flag.
pub type ScanFn = extern "C" fn(*mut c_void, u8);
/// The ship around a player.
pub type AroundFn = extern "C" fn(*const u8) -> *mut u8;
/// X4's emergency eject (0x70efd0): player, emergency, fade, instant, force.
pub type EjectFn = extern "C" fn(*mut c_void, u8, u8, u8, u8);

x4::c_api! {
    module "players/slots/pilot_death" prefix x4pdeath;
    state {
        pvehk_lf: LaunchFunctions = STATE.launch;
        pvehk_fn: KitFunctions = STATE.kit;
        pvehk_weapons: u64 = STATE.weapons;
        pvehk_equip_faults: c_uint = STATE.equip_faults;
        psuit_fn: SuitFunctions = STATE.suit;
        psuit_lists: u64 = STATE.lists;
        psuit_launchers: u64 = STATE.launchers;
        psuit_faults: c_uint = STATE.suit_faults;
        pvehk_launches: u64 = STATE.launches;
        pvehk_launch_skips: u64 = STATE.launch_skips;
        pvehk_launch_velocity: [f32; 3] = STATE.launch_velocity;
        pvehk_launch_why: CText = STATE.launch_why;
        pvehk_watch: [WatchRow; PILOT_SLOTS] = STATE.watch;
        pvehk_x: ExitState = STATE.exit;
        pdeath_slots: [DeathSlot; PILOT_SLOTS] = state::STATE.slots;
        pvehk_did_sites: [DidSite; PVEHK_DID_SITES] = state::STATE.notice_sites;
        psnd_why: CText = state::STATE.sound_why;
        pdeath_delay: c_uint = state::STATE.delay;
        pdeath_suit: c_int = state::STATE.suit;
        pdeath_pins_checked: c_int = state::STATE.pins_checked;
        pdeath_guard_installed: c_int = state::STATE.guard_installed;
        pdeath_guard_patched: [u8; 5] = state::STATE.guard_patched;
        pdeath_stage: CText = state::STATE.stage;
        pdeath_why: CText = state::STATE.why;
        pveh_why: CText = state::STATE.vehicle_why;
        pdeath_events: [c_char; 1024] = state::STATE.events;
        pdeath_event_length: usize = state::STATE.event_length;
        pdeath_game_overs: Volatile<i64> = state::STATE.game_overs;
        pdeath_player_killed_mask: Volatile<c_long> = state::STATE.player_killed_mask;
        pdeath_player_killed_no_stay: Volatile<c_long> = state::STATE.player_killed_no_stay;
        pdeath_evacuating: Volatile<c_long> = state::STATE.evacuating;
        pdeath_player_evacs: Volatile<i64> = state::STATE.player_evacs;
        pdeath_released: c_uint = state::STATE.released;
        pdeath_retired: c_uint = state::STATE.retired;
        pdeath_held: [[u8; 512]; 2] = state::STATE.held;
        pdeath_causes: [CauseRecord; PILOT_SLOTS] = state::STATE.causes;
        pdeath_cause_ships: [u64; PILOT_SLOTS] = state::STATE.cause_ships;
        pdeath_causes_noted: Volatile<i64> = state::STATE.causes_noted;
        pdeath_causes_elsewhere: Volatile<i64> = state::STATE.causes_elsewhere;
        pvehk_outs: u64 = state::STATE.outs;
        pvehk_homes: u64 = state::STATE.homes;
        pvehk_far: u64 = state::STATE.far;
        pvehk_taken_in: u64 = state::STATE.taken_in;
        pveh_allow_until: u64 = state::STATE.allow_until;
        pveh_adopts: u64 = state::STATE.adopts;
        pveh_lefts: u64 = state::STATE.lefts;
        pveh_player_test: *const u8 = state::STATE.vehicle_player_test;
        pveh_aboards: u64 = state::STATE.aboards;
        pveh_aboard_until: u64 = state::STATE.aboard_until;
        pvehk_delivered_scoped: Volatile<i64> = state::STATE.delivered_scoped;
        pvehk_delivered_plain: Volatile<i64> = state::STATE.delivered_plain;
        pvehk_delivered_inside: Volatile<i64> = state::STATE.delivered_inside;
        pvehk_delivered_unseated: Volatile<i64> = state::STATE.delivered_unseated;
        pvehk_trade_coop_test: Option<extern "C" fn(c_uint) -> c_int> = state::STATE.trade_coop_test;
        pvehk_due_fake: [u8; 48] = state::STATE.due_fake.bytes;
        pvehk_due_patched: [u8; 5] = state::STATE.due_patched;
        pvehk_now_kinds: [c_uint; 5] = kinds::NOW_KINDS;
        pvehk_due_installed: c_int = state::STATE.due_installed;
        pvehk_due_why: CText = state::STATE.due_why;
        pvehk_due_batched: Volatile<i64> = state::STATE.due_batched;
        pvehk_event_test_flag: u8 = state::STATE.event_test_flag;
        pvehk_scan_installed: c_int = state::STATE.scan_installed;
        pvehk_scan_patched: [u8; 5] = state::STATE.scan_patched;
        pvehk_scans_scoped: Volatile<i64> = state::STATE.scans_scoped;
        pvehk_scans_plain: Volatile<i64> = state::STATE.scans_plain;
        pvehk_scan_post_patched: [[u8; 5]; PVEHK_SCAN_POSTS] = state::STATE.scan_post_patched;
        pvehk_scan_posts_installed: c_int = state::STATE.scan_posts_installed;
        pvehk_scan_posts_forwarded: Volatile<i64> = state::STATE.scan_posts_forwarded;
        pvehk_place_patched: [[u8; 5]; PVEHK_PLACE_SITES] = state::STATE.place_patched;
        pvehk_place_installed: c_int = state::STATE.place_installed;
        pvehk_place_seen: Volatile<i64> = state::STATE.place_seen;
        pvehk_place_own: Volatile<i64> = state::STATE.place_own;
        pvehk_place_body: Volatile<i64> = state::STATE.place_body;
        pvehk_place_forwarded: Volatile<i64> = state::STATE.place_forwarded;
        pvehk_place_unscoped: Volatile<i64> = state::STATE.place_unscoped;
        pvehk_place1_posts: Volatile<i64> = state::STATE.place1_posts;
        pvehk_now_patched: [u8; 5] = state::STATE.now_patched;
        pvehk_now_installed: c_int = state::STATE.now_installed;
        pvehk_now_forwarded: Volatile<i64> = state::STATE.now_forwarded;
        pvehk_now_unscoped: Volatile<i64> = state::STATE.now_unscoped;
        pvehk_object_rewritten: Volatile<i64> = state::STATE.object_rewritten;
        pvehk_kinds_why: CText = state::STATE.kinds_why;
        ptele_fade_site: c_int = state::STATE.fade_site;
        pvehk_fade_installed: c_int = state::STATE.fade_installed;
        pvehk_fade_site_test: c_int = state::STATE.fade_site_test;
        pvehk_fade_patched: [u8; 5] = state::STATE.fade_patched;
        pvehk_fades_shown: Volatile<i64> = state::STATE.fades_shown;
        pvehk_fades_kept: Volatile<i64> = state::STATE.fades_kept;
        pvehk_menu_installed: c_int = state::STATE.menu_installed;
        pvehk_menu_site_test: c_int = state::STATE.menu_site_test;
        pvehk_menu_conv: c_int = state::STATE.menu_conv;
        pvehk_menu_patched: [u8; 5] = state::STATE.menu_patched;
        pvehk_menus_shown: Volatile<i64> = state::STATE.menus_shown;
        pvehk_menus_kept: Volatile<i64> = state::STATE.menus_kept;
        pvehk_menu_conv_kept: Volatile<i64> = state::STATE.menu_conv_kept;
        pvehk_menu_conv_cancelled: Volatile<i64> = state::STATE.menu_conv_cancelled;
        pvehk_zone_installed: c_int = state::STATE.zone_installed;
        pvehk_zone_patched: [u8; 5] = state::STATE.zone_patched;
        pvehk_zone_own: Volatile<i64> = state::STATE.zone_own;
        pvehk_zone_none: Volatile<i64> = state::STATE.zone_none;
        pvehk_events_more: c_int = state::STATE.events_more;
        pvehk_events_unscoped: Volatile<i64> = state::STATE.events_unscoped;
        pvehk_events_on: c_int = state::STATE.events_on;
        pvehk_events_posted: Volatile<i64> = state::STATE.events_posted;
        pvehk_computer_player_pins_ok: c_int = state::STATE.computer_player_pins_ok;
        pvehk_computer_hazard_installed: c_int = state::STATE.computer_hazard_installed;
        pvehk_computer_atmosphere_installed: c_int = state::STATE.computer_atmosphere_installed;
        pvehk_hazard_click_installed: c_int = state::STATE.hazard_click_installed;
        pvehk_computer_hazard_patched: [u8; 6] = state::STATE.computer_hazard_patched;
        pvehk_computer_atmosphere_patched: [u8; 5] = state::STATE.computer_atmosphere_patched;
        pvehk_hazard_click_patched: [u8; 5] = state::STATE.hazard_click_patched;
        pvehk_clicks_moved: Volatile<i64> = state::STATE.clicks_moved;
        pvehk_clicks_kept: Volatile<i64> = state::STATE.clicks_kept;
        pvehk_clicks_played: Volatile<i64> = state::STATE.clicks_played;
        pvehk_clicks_dropped: Volatile<i64> = state::STATE.clicks_dropped;
        pvehk_computer_on: c_int = state::STATE.computer_on;
        pvehk_computer_installed: c_int = state::STATE.computer_installed;
        pvehk_computer_engaged_patched: [u8; 6] = state::STATE.computer_engaged_patched;
        pvehk_computer_disengaged_patched: [u8; 5] = state::STATE.computer_disengaged_patched;
        pvehk_computer_seen: Volatile<i64> = state::STATE.computer_seen;
        pvehk_computer_forwarded: Volatile<i64> = state::STATE.computer_forwarded;
        pvehk_computer_unscoped: Volatile<i64> = state::STATE.computer_unscoped;
        pvehk_bar_pins_ok: c_int = state::STATE.bar_pins_ok;
        pvehk_bar_installed: c_int = state::STATE.bar_installed;
        pvehk_bar_show_patched: [u8; 8] = state::STATE.bar_show_patched;
        pvehk_bar_hide_patched: [u8; 8] = state::STATE.bar_hide_patched;
        pvehk_bar_show_disp: i32 = state::STATE.bar_show_disp;
        pvehk_bar_hide_disp: i32 = state::STATE.bar_hide_disp;
        pvehk_bar_shown: Volatile<i64> = state::STATE.bar_shown;
        pvehk_bar_hidden: Volatile<i64> = state::STATE.bar_hidden;
        pvehk_bar_kept: Volatile<i64> = state::STATE.bar_kept;
        pvehk_hold_installed: c_int = state::STATE.hold_installed;
        pvehk_hold_release_patched: [u8; 5] = state::STATE.hold_release_patched;
        pvehk_hold_stop_original: [u8; 7] = state::STATE.hold_stop_original;
        pvehk_hold_stop_patched: [u8; 7] = state::STATE.hold_stop_patched;
        pvehk_hold_own: Volatile<i64> = state::STATE.hold_own;
        pvehk_hold_kept: Volatile<i64> = state::STATE.hold_kept;
        pvehk_hold_steer: Volatile<i64> = state::STATE.hold_steer;
        pvehk_handover_on: c_int = state::STATE.handover_on;
        pvehk_handovers: Volatile<i64> = state::STATE.handovers;
        pvehk_handover_highway_test: *const u8 = state::STATE.handover_highway_test;
        pvehk_forward_on: c_int = state::STATE.forward_on;
        pvehk_chains_on: c_int = state::STATE.chains_on;
        pvehk_forward_events: Volatile<i64> = state::STATE.forward_events;
        pvehk_forward_calls: Volatile<i64> = state::STATE.forward_calls;
        pvehk_forward_owned: Volatile<i64> = state::STATE.forward_owned;
        pvehk_forward_answers: Volatile<i64> = state::STATE.forward_answers;
        pvehk_forward_over: Volatile<i64> = state::STATE.forward_over;
        pvehk_chain_calls: Volatile<i64> = state::STATE.chain_calls;
        pvehk_forward_slot: c_uint = state::STATE.forward_slot;
        pvehk_place1_open: c_uint = state::STATE.place1_open;
        pvehk_place_mode: c_int = state::STATE.place_mode;
        pvehk_objcond_installed: c_int = state::STATE.objcond_installed;
        pvehk_object_event: Address = state::STATE.object_event;
        pvehk_object_from: u64 = state::STATE.object_from;
        pvehk_object_to: u64 = state::STATE.object_to;
        pvehk_place_denied: Volatile<i64> = state::STATE.place_denied;
        pvehk_enter_installed: c_int = state::STATE.enter_installed;
        pvehk_enter_patched: [[u8; 5]; 2] = state::STATE.enter_patched;
        pvehk_enters: Volatile<i64> = state::STATE.enters;
        pvehk_enters_else: Volatile<i64> = state::STATE.enters_else;
        pvehk_enters_x4: Volatile<i64> = state::STATE.enters_x4;
        pvehk_board_no_home: Volatile<i64> = state::STATE.board_no_home;
        pvehk_enters_unscoped: Volatile<i64> = state::STATE.enters_unscoped;
        pvehk_aboards: Volatile<i64> = state::STATE.suit_aboards;
        pvehk_board_others: Volatile<i64> = state::STATE.board_others;
        pvehk_poll_on: c_int = state::STATE.poll_on;
        pvehk_polls: Volatile<i64> = state::STATE.polls;
        pvehk_poll_entered: Volatile<i64> = state::STATE.poll_entered;
        pvehk_fade_head: [u8; 9] = state::STATE.fade_head;
        pvehk_menu_head: [u8; 5] = state::STATE.menu_head;
        pvehk_zone_head: [u8; 5] = state::STATE.zone_head;
        pvehk_computer_hazard_movs: [u8; 6] = state::STATE.computer_hazard_movs;
        pvehk_computer_movs: [u8; 6] = state::STATE.computer_movs;
        pvehk_bar_original: [u8; 8] = state::STATE.bar_original;
        pvehk_hold_steer_at: [u16; 5] = state::STATE.hold_steer_at;
        pvehk_hold_stop_middle: [u8; 6] = state::STATE.hold_stop_middle;
        pvehk_fwd_once_events: [c_uint; 4] = state::STATE.fwd_once_events;
        pvehk_place_sites: [c_uint; PVEHK_PLACE_SITES] = state::STATE.place_sites;
        pvehk_scan_head: [u8; 6] = state::STATE.scan_head;
        pvehk_scan_post_sites: [c_uint; PVEHK_SCAN_POSTS] = state::STATE.scan_post_sites;
        #[c_typedef = "pvehk_fade_fn"] pvehk_fade_original: Option<FadeFn> = CALLBACKS.fade_original;
        #[c_typedef = "conv_cancel_fn"] conv_cancel_override: Option<CancelFn> = CALLBACKS.cancel_override;
        #[c_typedef = "pvehk_menu_fn"] pvehk_menu_original: Option<MenuFn> = CALLBACKS.menu_original;
        #[c_typedef = "pvehk_zone_fn"] pvehk_zone_original: Option<ZoneFn> = CALLBACKS.zone_original;
        #[c_typedef = "pvehk_enter_fn"] pvehk_enter_original: Option<EnterFn> = CALLBACKS.enter_original;
        #[c_typedef = "pvehk_find_fn"] pvehk_find: Option<FindFn> = CALLBACKS.find;
        #[c_typedef = "pvehk_sound_fn"] pvehk_sound_test: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void,
            *mut c_void, *mut c_void, *mut c_void, c_int, f32, f32, i16, f64, c_int, *mut c_void, *mut c_void)
            -> usize> =
            CALLBACKS.sound_test;
        pvehk_computer_fn: Option<extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut c_void> =
            CALLBACKS.computer;
        pvehk_computer_post_test: Option<extern "C" fn(*mut c_void, *mut c_void, f64, u8) -> usize> =
            CALLBACKS.computer_post_test;
        #[c_typedef = "pvehk_now_fn"] pvehk_now_queue_test: Option<NowFn> = CALLBACKS.now_queue_test;
        #[c_typedef = "pvehk_objcond_fn"] pvehk_objcond_check_test: Option<ObjectConditionFn> =
            CALLBACKS.object_condition_test;
        pvehk_forward_lookup_test: Option<extern "C" fn(*mut c_void, c_uint) -> *mut u8> =
            CALLBACKS.forward_lookup_test;
        pvehk_forward_owner_test: Option<extern "C" fn(*const u8) -> c_uint> = CALLBACKS.forward_owner_test;
        pvehk_owner_test: Option<extern "C" fn(*mut u8) -> c_int> = CALLBACKS.owner_test;
        pvehk_event_test: Option<extern "C" fn(*mut c_void, c_uint, u64, u64)> = CALLBACKS.event_test;
        pvehk_aboard_test: Option<extern "C" fn(c_uint, *mut u8) -> *mut u8> = CALLBACKS.aboard_test;
        pvehk_hold_release_fn: Option<extern "C" fn(*mut c_void) -> u64> = CALLBACKS.hold_release;
        pvehk_hold_take_fn: Option<extern "C" fn(*mut c_void, u8) -> u64> = CALLBACKS.hold_take;
        pvehk_hold_authority_fn: Option<extern "C" fn(*mut c_void) -> u8> = CALLBACKS.hold_authority;
        pvehk_place_object_test: Option<extern "C" fn(*const u8) -> c_int> = CALLBACKS.place_object_test;
        pvehk_place_listed_test: Option<extern "C" fn(*const u8) -> c_int> = CALLBACKS.place_listed_test;
        pvehk_place_post_test: Option<extern "C" fn(*mut c_void, *mut c_void, f64, u8) -> usize> =
            CALLBACKS.place_post_test;
        pvehk_place_tell_test: Option<extern "C" fn(*mut u8, *const u8)> = CALLBACKS.place_tell_test;
        pvehk_scan_test: Option<extern "C" fn(*mut c_void, u8)> = CALLBACKS.scan_test;
        pveh_around_test: Option<extern "C" fn(*const u8) -> *mut u8> = CALLBACKS.around_test;
        #[c_typedef = "pdeath_eject_fn"] pdeath_eject_test: Option<EjectFn> = CALLBACKS.eject_test;
    }
    functions {
        fn pdeath_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
        fn pdeath_pins() -> c_int = flag(pins_verify::pins());
        fn pdeath_fail(why: CText) -> c_int = flag(pins_verify::fail(why));
        fn pdeath_event(kind: CText, k: c_uint) = pins_verify::event(kind, k);
        fn pdeath_cause_note(own: *mut c_void, source: *mut c_void, method: c_uint, killer: *mut c_void) =
            cause_note::note(own, source, method, killer);
        fn pdeath_cause_of(k: c_uint, out: *mut CauseRecord, dead_ship: *mut u64) -> c_int =
            flag(cause_note::copy_to(k, out, dead_ship));
        fn pdeath_game_over() = guard_install::game_over();
        fn pdeath_kill_guard(component: Address) -> c_int = flag(guard_install::kill_guard(component));
        fn pdeath_guard_install() -> c_int = flag(guard_install::install());
        fn pdeath_restore() = guard_install::restore();
        fn psuit_entries(map: *const SuitMap) -> *const u8 = suit_wares::entries(map);
        fn psuit_take(list: *mut SuitList, map: *const SuitMap) = suit_wares::take(list, map);
        fn psuit_wares(k: c_uint, list: *mut SuitList) -> c_int = flag(suit_wares::collect(k, list));
        fn psuit_text(list: *const SuitList, out: *mut c_char, capacity: usize) -> usize =
            suit_wares::text(list, out, capacity);
        fn psuit_use_image() = suit_state::suit_use_image();
        fn psuit_ammo(k: c_uint, suit: Address) -> c_uint = suit_kit::ammo(k, suit);
        fn pvehk_equip(k: c_uint, suit: Address) = suit_kit::equip(k, suit);
        fn pvehk_launch(k: c_uint, suit: Address, ship: Address) -> c_int =
            flag(suit_launch::launch(k, suit, ship));
        fn pvehk_watch_start(k: c_uint, suit: Address, tick: u64) = suit_launch::start(k, suit, tick);
        fn pvehk_watch_row(k: c_uint, tick: u64) = suit_launch::watch(k, tick);
        #[hook]
        fn pvehk_hazard_click(
            manager: Opaque, sound: Opaque, emitter: Opaque, r9: Opaque, a5: Opaque, a6: Opaque,
            a7: c_int, a8: f32, a9: f32, a10: i16, a11: f64, a12: c_int, a13: Opaque, a14: Opaque,
        ) -> usize = {
            let Some(emitter) = computer_forward::emitter(emitter) else { return 0 };
            let play = computer_forward::sound();
            play(manager, sound, emitter, r9, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14)
        };
        fn pvehk_computer_of(player: Address) -> Address = computer_forward::computer(player);
        fn pvehk_computer_slot(computer: *const u8) -> c_uint =
            computer_forward::slot(Address::new(computer as usize));
        fn pvehk_computer_slot_by_id(id: u64) -> c_uint = computer_forward::slot_by_id(id);
        #[hook]
        fn pvehk_computer_note(source: Address, event: Address, now: f64) =
            computer_forward::note(source, event, now);
        #[hook]
        fn pvehk_computer_post(source: Address, event: Address, time: f64, immediate: u8) -> usize =
            computer_forward::post(source, event, time, immediate);
        fn pvehk_computer_arm() -> c_int = flag(computer_sites::arm());
        fn pvehk_computer_player_install() = computer_sites::install_player();
        fn pvehk_computer_install() = computer_sites::install();
        fn pvehk_computer_intact() -> c_int = flag(computer_sites::intact());
        fn pvehk_computer_restore() = computer_sites::restore();
        fn pvehk_computer_status(out: *mut c_char, capacity: usize) -> c_int =
            computer_forward::status(out, capacity);
        fn psnd_installed() -> c_int = flag(computer_forward::installed());
        fn psnd_check() -> c_int = flag(computer_forward::check());
        fn pvehk_bar_own() -> c_int = flag(autopilot_bar::own());
        #[hook]
        fn pvehk_bar_show(holder: *mut *mut c_void) =
            autopilot_bar::bar(Address::new(holder as usize), bar_show_disp(), true);
        #[hook]
        fn pvehk_bar_hide(holder: *mut *mut c_void) =
            autopilot_bar::bar(Address::new(holder as usize), bar_hide_disp(), false);
        #[hook]
        fn pvehk_hold_release(controller: Opaque) -> u64 = autopilot_bar::hold(controller, None);
        fn pvehk_hold_take(controller: Opaque, flight: u8) -> u64 =
            autopilot_bar::hold(controller, Some(flight));
        #[hook]
        fn pvehk_hold_stop(controller: Opaque) -> u64 = autopilot_bar::stop(controller);
        fn pvehk_handover_arm() -> c_int = flag(autopilot_bar::arm());
        fn pvehk_hold_install() = autopilot_bar::install_hold();
        fn pvehk_hold_intact() -> c_int = flag(autopilot_bar::hold_intact());
        fn pvehk_hold_restore() -> c_int = flag(autopilot_bar::restore_hold());
        fn pvehk_input_text(out: *mut c_char, capacity: usize) -> c_int =
            autopilot_bar::input_text(out, capacity);
        fn pvehk_bar_install() = autopilot_bar::install();
        fn pvehk_bar_intact() -> c_int = flag(autopilot_bar::intact());
        fn pvehk_bar_restore() -> c_int = flag(autopilot_bar::restore());
        fn conv_running(base: *const u8) -> Address =
            entry_hooks::running(Address::new(base as usize)).unwrap_or(Address::NULL);
        fn conv_cancel(base: *const u8, manager: Opaque) -> u8 =
            entry_hooks::cancel(Address::new(base as usize), manager);
        fn pvehk_menu_site(ret: usize) -> c_int = flag(simulation_menu(ret));
        #[return_address] fn pvehk_menu(name: Opaque, ret: Address) = entry_hooks::menu(name, ret);
        #[return_address] fn pvehk_fade(out: f64, incoming: f64, hold: f64, now: f64, a5: u64, a6: u64,
            a7: u64, a8: u64, a9: u64, ret: Address) -> Opaque =
            entry_hooks::fade(out, incoming, hold, now, a5, a6, a7, a8, a9, ret);
        fn pvehk_zone_stored(k: c_uint, out: *mut *mut c_void) -> c_int = flag(zone::stored_into(k, out));
        #[hook] fn pvehk_zone(controller: Opaque) = zone::refresh(controller);
        fn pvehk_scan_slot(player: *const u8) -> c_uint = scan::slot(Address::new(player as usize));
        #[hook] fn pvehk_scan(player: Address, flag: u8) = scan::run(player, flag);
        #[hook] fn pvehk_scan_post(source: Address, event: Address, time: f64, immediate: u8) -> usize =
            scan::post(source, event, time, immediate);
        fn pvehk_scan_posts_install() = scan::install_posts();
        fn pvehk_scan_posts_restore() = scan::restore_posts();
        fn pvehk_fade_install() = entry_sites::FADE.install();
        fn pvehk_fade_restore() = entry_sites::FADE.restore();
        fn pvehk_menu_install() = entry_sites::MENU.install();
        fn pvehk_menu_restore() = entry_sites::MENU.restore();
        fn pvehk_zone_install() = entry_sites::ZONE.install();
        fn pvehk_zone_restore() = entry_sites::ZONE.restore();
        fn pvehk_scan_install() = entry_sites::SCAN.install();
        fn pvehk_scan_restore() = entry_sites::SCAN.restore();
        fn pvehk_now_kind(event: *const u8) -> c_int = flag(kinds::kind(Address::new(event as usize)));
        #[hook] fn pvehk_now_queue(source: Address, event: Address, entry: Opaque, time: f64, flag: u8) =
            kinds::queue(source, event, entry, time, flag);
        #[hook] fn pvehk_objcond_check(
            condition: Opaque, event: Address, values: Opaque, context: Opaque,
        ) -> u8 =
            kinds::check(condition, event, values, context);
        fn pvehk_objcond_swap(expected: Opaque, value: Opaque) -> c_int =
            flag(kinds::swap(Address::new(expected.value()), Address::new(value.value())));
        fn pvehk_now_install() = kinds::install_now();
        fn pvehk_now_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(kinds::overlaps(source as usize, bytes));
        fn pvehk_now_unpatch_copy(source: *const c_void, copy: Opaque, bytes: usize) =
            kinds::unpatch(source as usize, copy, bytes);
        fn pvehk_now_restore() = kinds::restore_now();
        fn pvehk_objcond_install() = kinds::install_condition();
        fn pvehk_objcond_restore() = kinds::restore_condition();
        fn pvehk_kinds_arm() -> c_int = flag(kinds::arm());
        fn pvehk_kinds_status(out: *mut c_char, capacity: usize) -> c_int = kinds::status(out, capacity);
        fn pvehk_events_pins() = md_events::pins();
        fn pvehk_event_raw(player: Address, table: c_uint, size: c_uint, first: u64, second: u64, now: f64) =
            md_events::Event { table, size, first, second }.deferred(player, now);
        #[hook] fn pvehk_deliver_enter(source: Opaque) -> c_int = deliver::enter(source);
        #[hook] fn pvehk_deliver_leave(scope: c_int) = deliver::leave(scope);
        #[hook] fn pvehk_deliver_forward(scope: c_int, event: Opaque, time: f64) =
            deliver::forward(scope, event, time);
        #[hook] fn pvehk_deliver_after(source: Opaque, event: Opaque, time: f64) =
            deliver::after(source, event, time);
        fn pvehk_due_none(entry: Address) -> c_int = flag(deliver::empty(entry));
        #[hook] fn pvehk_due_lookup(source: Address, kind: c_uint, create: u8) -> Address =
            deliver::lookup(source, kind, create);
        fn pvehk_due_install() = deliver::install();
        fn pvehk_due_restore() = deliver::restore();
        fn pvehk_event_now_flag(
            k: c_uint, table: c_uint, size: c_uint, first: u64, second: u64, flag: u8, now: f64,
        ) = md_events::Event { table, size, first, second }.immediate(k, flag, now);
        fn pvehk_event_now(k: c_uint, table: c_uint, size: c_uint, first: u64, second: u64, now: f64) =
            md_events::Event { table, size, first, second }.immediate(k, 0, now);
        fn pvehk_event_post(player: Address, table: c_uint, old: u64, new: u64, now: f64) =
            seat_events::post(player, table, old, new, now);
        fn pvehk_control_of(object: Address, id: &mut u64, class: &mut c_uint) =
            seat_events::control_of(object, id, class);
        fn pvehk_control_id(k: c_uint, started: c_int, id: u64, class: c_uint) =
            seat_events::control_id(k, started, id, class);
        fn pvehk_control(k: c_uint, started: c_int) = seat_events::control(k, started);
        fn pvehk_where(k: c_uint, ship: &mut u64, room: &mut u64) = seat_events::location(k, ship, room);
        fn pvehk_changed(k: c_uint, old_object: u64, old_room: u64) =
            seat_events::changed(k, old_object, old_room);
        fn pvehk_home_ship(k: c_uint) -> Address = suit_entry::home(k);
        fn pvehk_entry_target(suit: Address) -> Address = suit_entry::target(suit).unwrap_or(Address::NULL);
        #[hook] fn pvehk_enter(player: Opaque, suit: Opaque, room: Opaque, fourth: Opaque, fifth: u8) =
            suit_entry::enter(player, suit, room, fourth, fifth);
        fn pvehk_poll_pins() = dock_poll::pins();
        fn pvehk_dock_poll(k: c_uint) = dock_poll::poll(k);
        fn pvehk_enter_install() = dock_poll::install();
        fn pvehk_enter_restore() = dock_poll::restore();
        fn pvehk_place_kind(event: *const u8) -> c_uint = place::kind(Address::new(event as usize));
        fn pvehk_place_is_object(component: *const u8) -> c_int =
            place::object(Address::new(component as usize));
        fn pvehk_place_carrier(player: *const u8) -> Address =
            place::carrier(Address::new(player as usize)).unwrap_or(Address::NULL);
        fn pvehk_place_enter(k: c_uint) -> c_int = place::enter(k);
        fn pvehk_place_forward(k: c_uint, event: Address, now: f64) = place::forward(k, event, now);
        fn pvehk_place_own_note(k: c_uint, event: Address, now: f64) = place::own(k, event, now);
        fn pvehk_place_tell(k: c_uint, model: *const u8, now: f64) =
            place::tell(k, Address::new(model as usize), now);
        fn pvehk_place_note(source: Address, event: Address, now: f64, copy: Address) -> c_uint =
            place::note(source, event, now, copy);
        fn pvehk_place1(source: *const u8, event: *const u8) -> c_int =
            flag(place::first(Address::new(source as usize), Address::new(event as usize)));
        #[hook] fn pvehk_place_post(source: Address, event: Address, time: f64, immediate: u8) -> usize =
            place::post(source, event, time, immediate);
        fn pvehk_place_install() = place_sites::install();
        fn pvehk_place_restore() = place_sites::restore();
        fn pvehk_place_status(out: *mut c_char, capacity: usize) -> c_int =
            place_sites::status(out, capacity);
        fn pvehk_fwd_once(vtable: *mut *mut c_void) -> c_int =
            flag(shared_listeners::once(Address::new(vtable as usize)));
        fn pvehk_object_aim(k: c_uint, cue: Address, first: Address, own: Address) =
            shared_listeners::aim(k, cue, first, own);
        fn pvehk_forward_arm() -> c_int = shared_listeners::arm();
        fn pvehk_chains_arm() -> c_int = flag(shared_listeners::chains());
        fn pvehk_forward_from(k: c_uint, first: Address, own: Address, event: Address, now: f64) =
            forward_calls::from(k, first, own, event, now);
        fn pvehk_forward(k: c_uint, event: Address, now: f64) = forward_calls::forward(k, event, now);
        fn pvehk_did(which: c_uint, actor: Address, first: u64, second: u64) -> c_uint =
            notices::tell(which, actor, first, second);
        fn pvehk_killed(killer: Address, killed_id: u64, method: c_uint) -> c_uint =
            notices::killed(killer, killed_id, method);
        fn pvehk_leak_repaired(repairer: Address, leak_id: u64, parent_id: u64) -> c_uint =
            notices::leak(repairer, leak_id, parent_id);
        fn pvehk_did_read(event: *const u8, first: &mut u64, second: &mut u64) -> c_uint =
            notices::read(Address::new(event as usize), first, second);
        #[hook] fn pvehk_did_post(actor: Address, event: Address, time: f64, immediate: u8) -> usize =
            notices::post(actor, event, time, immediate);
        #[hook] fn pvehk_did_ctor(event: Address, repaired: Opaque, other: Opaque, actor: Address) -> Opaque =
            notices::construct(event, repaired, other, actor);
        fn pvehk_did_install() = notice_sites::install();
        fn pvehk_did_restore() = notice_sites::restore();
        fn pvehk_did_installed() -> c_int = notices::installed();
        fn pvehk_did_told() -> i64 = notices::told();
        fn pvehk_did_seen(out: *mut c_char, capacity: usize) -> c_int = notices::seen(out, capacity);
        fn pdeath_note(x: *const StockEvent) = respawn::note(x);
        fn pdeath_release_held() -> c_int = flag(respawn::release_held());
        fn pdeath_dying(s: *const PilotSlot) -> c_int = flag(dying::dying(s));
        fn pdeath_die(k: c_uint, tick: u64) -> c_int = flag(dying::die(k, tick));
        fn pdeath_off_seat(k: c_uint, controller: *const u8) -> c_int = flag(dying::off_seat(k, controller));
        fn pdeath_lose(k: c_uint, tick: u64) -> c_int = flag(dying::lose(k, tick));
        fn pdeath_suit_pass(k: c_uint, tick: u64) -> c_int = flag(respawn::suit_pass(k, tick));
        fn pdeath_seat(k: c_uint, controller: Address) -> c_int = flag(respawn::seat(k, controller));
        fn pdeath_arrive_first(tick: u64, controller: Address) -> c_int = flag(respawn::arrive_first(tick, controller));
        fn pveh_allow(tick: u64) = vehicle1::allow(tick);
        fn pveh_adopt_ok(tick: u64, ship_now: *const u8) -> c_int = flag(vehicle1::allowed(tick, ship_now));
        fn pveh_thrown(ship: *const u8) -> c_int = flag(vehicle1::thrown(Address::new(ship as usize)));
        fn pveh_adopt(tick: u64, controller: Address) -> c_int = flag(vehicle1::adopt(tick, controller));
        fn pveh_ship_inside(ship: *const u8) -> c_int = flag(vehicle1::ship_inside(Address::new(ship as usize)));
        fn pveh_adopt_docked(ship: Address) -> c_int = flag(vehicle1::adopt_docked(ship));
        fn pveh_ship_around(player: *const u8) -> Address = vehicle1::around(Address::new(player as usize));
        fn pveh_ship_from(c: Address) -> Address = vehicle1::ship_from(c).unwrap_or(Address::NULL);
        fn pveh_aboard(s: *mut PilotSlot, d: *mut DeathSlot) -> c_int = flag(vehicle1::aboard(s, d));
        fn pveh_left(s: *mut PilotSlot, d: *mut DeathSlot, tick: u64, controller: *const u8) -> c_int =
            flag(vehicle1::left(s, d, tick, controller));
        fn pvehk_suited(k: c_uint) -> c_int = flag(airlock::suited(k));
        fn pvehk_home_key(k: c_uint, id: c_uint) -> c_int = airlock::home_key(k, id);
        fn pvehk_home(k: c_uint) -> u64 = airlock::home(k);
        fn pvehk_range(k: c_uint, meters: f64) -> c_int = flag(airlock::range(k, meters));
        fn pvehk_may(k: c_uint) -> c_int = flag(airlock::may(k));
        fn pvehk_ask(k: c_uint, tick: u64) -> c_int = flag(airlock::ask(k, tick));
        fn pvehk_thrown_out(k: c_uint, killed: Address) = airlock::thrown_out(k, killed);
        fn pvehk_seat_as(k: c_uint, runtime: u64, event: CText, standing: c_int) -> c_int =
            flag(airlock_seat::seat(k, runtime, event, standing != 0));
        fn pvehk_seat(k: c_uint, runtime: u64, event: CText) -> c_int =
            flag(airlock_seat::seat(k, runtime, event, false));
        fn pvehk_seat_room(k: c_uint, room: Address, event: CText) -> c_int =
            flag(airlock_seat::seat_room(k, room, event));
        fn pvehk_others_ship(k: c_uint, ship: Address) -> c_int = flag(airlock::others_ship(k, ship));
        fn pvehk_aboard_of(k: c_uint, ship: Address, home: *const u8) -> Address =
            airlock::aboard_of(k, ship, Address::new(home as usize)).unwrap_or(Address::NULL);
        fn pvehk_aboard(k: c_uint, room: Address, home: *const u8) -> Address =
            airlock::aboard(k, room, Address::new(home as usize));
        fn pvehk_pass(k: c_uint, tick: u64) -> c_int = airlock_pass::pass(k, tick);
        fn pvehk_taken(k: c_uint, tick: u64) -> c_int = airlock_pass::taken(k, tick);
        fn pdeath_pass(tick: u64, controller: Address) -> c_int = flag(pass::pass(tick, controller));
        fn pvehk_computer_pins() -> c_int = flag(computer_pins::pins());
        fn pvehk_computer_player_pins() -> c_int = flag(computer_pins::player_pins());
        fn pdeath_arm_using(delay: c_uint, suit: c_int) -> c_int = flag(arm::arm_using(delay, suit));
        fn pdeath_arm(delay: c_uint, suit: c_int) -> c_int = flag(arm::arm(delay, suit));
        fn pdeath_take_events() -> CText = arm::take_events();
        fn pdeath_suit_ship(k: c_uint, runtime: u64) -> c_int = flag(arm::suit_ship(k, runtime));
        fn pdeath_ship(k: c_uint, runtime: u64) -> c_int = flag(arm::ship(k, runtime));
        fn pdeath_in_suit(k: c_uint) -> c_int = flag(dying::in_active_suit(k));
        fn pdeath_suit_die(k: c_uint, due: u64, method: c_uint, fast: c_int) -> c_int =
            flag(arm::suit_die(k, due, method, fast != 0));
    }
    lua {
        lua_shared_listeners = lua_export::shared_listeners;
        lua_autopilot_handover = lua_export::autopilot_handover;
        lua_shared_chains = lua_export::shared_chains;
        lua_shared_kinds = lua_export::shared_kinds;
        lua_computer_forward = lua_export::computer_forward;
        lua_pilot_death = lua_export::pilot_death;
        lua_pilot_death_frame = lua_export::pilot_death_frame;
        lua_pilot_death_cause = lua_export::pilot_death_cause;
        lua_pilot_death_ship = lua_export::pilot_death_ship;
        lua_pilot_slot_made = lua_export::pilot_slot_made;
        lua_pilot_death_suit = lua_export::pilot_death_suit;
        lua_pilot_death_home = lua_export::pilot_death_home;
        lua_pilot_death_leaves = lua_export::pilot_death_leaves;
        lua_pilot_death_range = lua_export::pilot_death_range;
        lua_pilot_death_out = lua_export::pilot_death_out;
        lua_pilot_death_in_suit = lua_export::pilot_death_in_suit;
        lua_pilot_slot_dead = lua_export::pilot_slot_dead;
        lua_pilot_death_suit_die = lua_export::pilot_death_suit_die;
        lua_pilot_death_respawn = lua_export::pilot_death_respawn;
        lua_pilot_suit_wares = lua_export::pilot_suit_wares;
        lua_pilot_death_status = lua_export::pilot_death_status;
    }
    imports {
        // The life (pilot inputs holds the armed flag and the dead slots' mask).
        fn stage() -> CText = "pdeath_stage";
        fn why() -> CText = "pdeath_why";
        fn armed() -> c_int = "pdeath_armed";
        fn dead() -> c_uint = "pdeath_dead";
        fn delay() -> c_uint = "pdeath_delay";
        fn suit() -> c_int = "pdeath_suit";
        fn guard_installed() -> c_int = "pdeath_guard_installed";
        fn game_overs() -> i64 = "(long long)pdeath_game_overs";
        fn released() -> c_uint = "pdeath_released";
        fn retired() -> c_uint = "pdeath_retired";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn slot_dead(k: c_uint) -> c_int = "pilot_slots[k - 1].dead != 0";
        // Slot k's death record (pdeath_slots[k - 1]).
        fn slot_state(k: c_uint) -> c_uint = "pdeath_slots[k - 1].state";
        fn slot_deaths(k: c_uint) -> c_uint = "pdeath_slots[k - 1].deaths";
        fn slot_respawns(k: c_uint) -> c_uint = "pdeath_slots[k - 1].respawns";
        fn slot_dead_tick(k: c_uint) -> u64 = "pdeath_slots[k - 1].dead_tick";
        fn slot_in_suit(k: c_uint) -> c_int = "pdeath_slots[k - 1].in_suit";
        fn slot_lost(k: c_uint) -> c_int = "pdeath_slots[k - 1].lost";
        fn slot_lost_clear(k: c_uint) = "(void)(pdeath_slots[k - 1].lost = 0)";
        fn slot_out(k: c_uint) -> c_uint = "pdeath_slots[k - 1].out";
        fn slot_stays(k: c_uint) -> c_uint = "pdeath_slots[k - 1].stays";
        fn slot_homes_gone(k: c_uint) -> c_uint = "pdeath_slots[k - 1].gone";
        fn slot_no_stay(k: c_uint) -> c_uint = "pdeath_slots[k - 1].no_stay";
        fn no_stay_set(k: c_uint, on: c_uint) = "(void)(pdeath_slots[k - 1].no_stay = on)";
        fn slot_suit_die_tick(k: c_uint) -> u64 = "pdeath_slots[k - 1].suit_die_tick";
        fn slot_suit_die_method(k: c_uint) -> c_uint = "pdeath_slots[k - 1].suit_die_method";
        fn slot_suit_die_fast(k: c_uint) -> c_uint = "pdeath_slots[k - 1].suit_die_fast";
        fn suit_die_set(k: c_uint, due: u64, method: c_uint, fast: c_uint) =
            "(void)(pdeath_slots[k - 1].suit_die_tick = due, pdeath_slots[k - 1].suit_die_method = method, pdeath_slots[k - 1].suit_die_fast = fast)";
        fn suit_die_clear(k: c_uint) =
            "(void)(pdeath_slots[k - 1].suit_die_tick = 0, pdeath_slots[k - 1].suit_die_method = 0, pdeath_slots[k - 1].suit_die_fast = 0)";
        // The stay: a dead slot k alive in its death suit, out of a ship with no home (as after its airlock).
        fn stay_live(k: c_uint) = "(void)(pdeath_slots[k - 1].state = PDEATH_ALIVE)";
        fn stay_out(k: c_uint) = "(void)(pdeath_slots[k - 1].lost = pdeath_slots[k - 1].in_suit = 0)";
        fn stay_home(k: c_uint) = "(void)(pdeath_slots[k - 1].home = 0, pdeath_slots[k - 1].out = 2)";
        fn stays_add(k: c_uint) = "(void)++pdeath_slots[k - 1].stays";
        fn home_gone(k: c_uint) = "(void)(pdeath_slots[k - 1].home = 0, ++pdeath_slots[k - 1].gone)";
        fn slot_losses(k: c_uint) -> c_uint = "pdeath_slots[k - 1].losses";
        // The suited entry, the fade, the seat's menu.
        fn taken_in() -> u64 = "pvehk_taken_in";
        fn enter_installed() -> c_int = "pvehk_enter_installed";
        fn enters() -> i64 = "(long long)pvehk_enters";
        fn enters_else() -> i64 = "(long long)pvehk_enters_else";
        fn aboards() -> i64 = "(long long)pvehk_aboards";
        fn enters_x4() -> i64 = "(long long)pvehk_enters_x4";
        fn board_no_home() -> i64 = "(long long)pvehk_board_no_home";
        fn enters_unscoped() -> i64 = "(long long)pvehk_enters_unscoped";
        fn board_others() -> i64 = "(long long)pvehk_board_others";
        fn fade_installed() -> c_int = "pvehk_fade_installed";
        fn fades_shown() -> i64 = "(long long)pvehk_fades_shown";
        fn fades_kept() -> i64 = "(long long)pvehk_fades_kept";
        fn menu_installed() -> c_int = "pvehk_menu_installed";
        fn menus_shown() -> i64 = "(long long)pvehk_menus_shown";
        fn menus_kept() -> i64 = "(long long)pvehk_menus_kept";
        fn menu_conv() -> c_int = "pvehk_menu_conv";
        fn menu_conv_kept() -> i64 = "(long long)pvehk_menu_conv_kept";
        fn menu_conv_cancelled() -> i64 = "(long long)pvehk_menu_conv_cancelled";
        // MD's events, their deliveries, X4's notices.
        fn events_on() -> c_int = "pvehk_events_on";
        fn events_posted() -> i64 = "(long long)pvehk_events_posted";
        fn events_more() -> c_int = "pvehk_events_more";
        fn events_unscoped() -> i64 = "(long long)pvehk_events_unscoped";
        fn delivered_scoped() -> i64 = "(long long)pvehk_delivered_scoped";
        fn delivered_plain() -> i64 = "(long long)pvehk_delivered_plain";
        fn delivered_inside() -> i64 = "(long long)pvehk_delivered_inside";
        fn delivered_unseated() -> i64 = "(long long)pvehk_delivered_unseated";
        fn kill_installed() -> c_int = "pvehk_did_sites[PVEHK_DID_KILL].installed";
        fn kill_told() -> i64 = "(long long)pvehk_did_sites[PVEHK_DID_KILL].told";
        fn leak_installed() -> c_int = "pvehk_did_sites[PVEHK_DID_LEAK].installed";
        fn leak_told() -> i64 = "(long long)pvehk_did_sites[PVEHK_DID_LEAK].told";
        fn did_installed() -> c_int = "pvehk_did_installed()";
        fn did_sites() -> c_int = "(int)PVEHK_DID_SITES";
        fn did_told() -> i64 = "pvehk_did_told()";
        fn did_seen(out: *mut c_char, capacity: usize) -> c_int = "pvehk_did_seen(out, capacity)";
        // Pilot collect's part, the due events, the shared listeners, the computer's and the places' parts.
        fn collect_status(out: *mut c_char, capacity: usize) -> c_int = "pkup_status(out, capacity)";
        fn due_installed() -> c_int = "pvehk_due_installed";
        fn due_batched() -> i64 = "(long long)pvehk_due_batched";
        fn due_why() -> CText = "pvehk_due_why";
        fn forward_on() -> c_int = "pvehk_forward_on";
        fn forward_events() -> i64 = "(long long)pvehk_forward_events";
        fn forward_calls() -> i64 = "(long long)pvehk_forward_calls";
        fn forward_owned() -> i64 = "(long long)pvehk_forward_owned";
        fn forward_over() -> i64 = "(long long)pvehk_forward_over";
        fn computer_status(out: *mut c_char, capacity: usize) -> c_int =
            "pvehk_computer_status(out, capacity)";
        fn place_status(out: *mut c_char, capacity: usize) -> c_int = "pvehk_place_status(out, capacity)";
        // The scan, the dock poll, the zone.
        fn scan_installed() -> c_int = "pvehk_scan_installed";
        fn scans_scoped() -> i64 = "(long long)pvehk_scans_scoped";
        fn scans_plain() -> i64 = "(long long)pvehk_scans_plain";
        fn scan_posts_installed() -> c_int = "pvehk_scan_posts_installed";
        fn scan_posts_forwarded() -> i64 = "(long long)pvehk_scan_posts_forwarded";
        fn poll_on() -> c_int = "pvehk_poll_on";
        fn polls() -> i64 = "(long long)pvehk_polls";
        fn poll_entered() -> i64 = "(long long)pvehk_poll_entered";
        fn zone_installed() -> c_int = "pvehk_zone_installed";
        fn zone_own() -> i64 = "(long long)pvehk_zone_own";
        fn zone_none() -> i64 = "(long long)pvehk_zone_none";
        // Slot 1's vehicle, the airlock, the suit kit, the suit's launch.
        fn adopts() -> u64 = "pveh_adopts";
        fn lefts() -> u64 = "pveh_lefts";
        fn in_suit() -> c_int = "pveh_in_suit";
        fn vehicle_aboards() -> u64 = "pveh_aboards";
        fn outs() -> u64 = "pvehk_outs";
        fn homes() -> u64 = "pvehk_homes";
        fn far() -> u64 = "pvehk_far";
        // The arming of the listeners, chains, kinds, hand-over and computer.
        fn forward_arm() -> c_int = "pvehk_forward_arm()";
        fn handover_arm() -> c_int = "pvehk_handover_arm()";
        fn chains_arm() -> c_int = "pvehk_chains_arm()";
        fn kinds_arm() -> c_int = "pvehk_kinds_arm()";
        fn kinds_why() -> CText = "pvehk_kinds_why";
        fn computer_arm() -> c_int = "pvehk_computer_arm()";
        // The death's arming (pilot stock's refusal text), its events, causes and MD's answers.
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn arm_why() -> CText = "pstk_arm_why";
        fn causes_noted() -> i64 = "(long long)pdeath_causes_noted";
        fn causes_elsewhere() -> i64 = "(long long)pdeath_causes_elsewhere";
        // The pass (pilot inputs' window and slots, pilot start's own pass, slot 1's vehicle).
        fn window_take() -> u64 = "pilot_start - PILOT_SUPPRESS_LEAD";
        fn window_stop() -> u64 = "pilot_stop";
        fn failed() -> c_int = "pdeath_failed";
        fn guard_intact() -> c_int = "!memcmp(X4B(pnat_base, PDEATH_GAME_OVER_CALL), pdeath_guard_patched, 5)";
        fn slot_mask() -> c_uint = "pstk_slot_mask";
        fn slot_enrolled(k: c_uint, tick: u64) -> c_int = "pilot_slot_enrolled(k, tick)";
        fn slot_absent(k: c_uint) -> c_int = "pilot_slot_absent(k)";
        fn start_kind(k: c_uint) -> c_int = "pstart[k].kind ? 1 : 0";
        fn start_pass(k: c_uint, tick: u64) -> c_int = "pstart_pass(k, tick)";
        fn first_travel(tick: u64) = "ptrv_first(tick)";
        fn native_ship() -> Address = "pnat_ship";
        fn aboard_until() -> u64 = "pveh_aboard_until";
        fn create_tick(k: c_uint) -> u64 = "pdeath_slots[k - 1].create_tick";
        fn seat_tick(k: c_uint) -> u64 = "pdeath_slots[k - 1].seat_tick";
        fn slot_state_set(k: c_uint, state: c_uint) = "(void)(pdeath_slots[k - 1].state = state)";
        // The arming: pilot stock armed, X4's emergency eject on, every record and count from zero.
        fn arm_refuse_pin(table: CText) -> c_int = "pstk_arm_refuse_pin(table)";
        fn stock_armed() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK";
        fn options_global() -> Address = "X4B(pnat_base, PNAT_OPTIONS)";
        fn eject_allowed(table: Address, name: CText) -> c_int = "pnat_fn.option(table, name, 1)";
        fn records_clear() =
            "(void)(memset(pdeath_slots, 0, sizeof(pdeath_slots)), memset(pdeath_held, 0, sizeof(pdeath_held)), memset(pdeath_causes, 0, sizeof(pdeath_causes)), memset(pdeath_cause_ships, 0, sizeof(pdeath_cause_ships)))";
        fn causes_counts_clear() = "(void)(pdeath_causes_noted = pdeath_causes_elsewhere = 0)";
        fn delay_set(delay: c_uint) = "(void)(pdeath_delay = delay)";
        fn suit_set(on: c_int) = "(void)(pdeath_suit = on)";
        fn events_clear() = "(void)(pdeath_event_length = 0, pdeath_events[0] = 0)";
        fn game_overs_clear() = "(void)(pdeath_game_overs = 0)";
        fn seats_ended_clear() = "(void)(pdeath_released = pdeath_retired = 0)";
        fn airlock_counts_clear() =
            "(void)(pvehk_outs = pvehk_homes = pvehk_far = 0, pvehk_taken_in = 0)";
        fn armed_set(on: c_int) = "(void)(pdeath_armed = on)";
        // The probe's calls: the events' text, MD's answers.
        fn event_length_clear() = "(void)(pdeath_event_length = 0)";
        fn events_text() -> CText = "pdeath_events";
        fn suit_id_set(k: c_uint, id: u64) = "(void)(pdeath_slots[k - 1].suit = id)";
        fn respawn_id_set(k: c_uint, id: u64) = "(void)(pdeath_slots[k - 1].ship = id)";
        // The suit: home, range, the airlock's ask, the wares X4's eject would give it.
        fn home(k: c_uint) -> u64 = "pvehk_home(k)";
        fn range(k: c_uint, meters: f64) -> c_int = "pvehk_range(k, meters)";
        fn ask(k: c_uint, tick: u64) -> c_int = "pvehk_ask(k, tick)";
        fn suit_wares(
            k: c_uint,
            why: *mut CText,
            suit_macro: *mut c_char,
            text: *mut c_char,
            capacity: usize,
            length: *mut usize,
            wares: *mut c_uint,
        ) -> c_int =
            "({ psuit_list l; int r = psuit_wares(k, &l); if (!r) *why = l.why; else (void)memcpy(suit_macro, l.macro, sizeof(l.macro)), *wares = l.n, *length = psuit_text(&l, text, capacity); r; })";
        // The pins: C's table, the answer kept, the eject's ware filter (the suit kit's own check).
        fn pins_checked() -> c_int = "pdeath_pins_checked";
        fn pins_checked_set(answer: c_int) = "(void)(pdeath_pins_checked = answer)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        // The failure and the events' text.
        fn stage_set(stage: CText) = "(void)(pdeath_stage = stage)";
        fn why_set(why: CText) = "(void)(pdeath_why = why)";
        fn failed_set(on: c_int) = "(void)(pdeath_failed = on)";
        fn events_end() -> *mut c_char = "pdeath_events + pdeath_event_length";
        fn events_room() -> usize = "sizeof(pdeath_events) - pdeath_event_length";
        fn event_length() -> usize = "pdeath_event_length";
        fn event_length_add(n: usize) = "(void)(pdeath_event_length += n)";
        // The causes' records.
        fn slot_made(k: c_uint, runtime: u64) -> c_int = "pilot_slot_made(k, runtime)";
        fn slot_runtime(k: c_uint) -> u64 = "pilot_slots[k - 1].runtime";
        fn cause_dead_ship(k: c_uint) -> u64 = "pdeath_cause_ships[k - 1]";
        fn cause_tick(k: c_uint) -> u64 = "pdeath_causes[k - 1].tick";
        fn cause_ship(k: c_uint) -> u64 = "pdeath_causes[k - 1].ship";
        fn cause_killer(k: c_uint) -> u64 = "pdeath_causes[k - 1].killer";
        fn cause_method(k: c_uint) -> c_uint = "pdeath_causes[k - 1].method";
        fn cause_count(k: c_uint) -> c_uint = "pdeath_causes[k - 1].count";
        fn cause_set(k: c_uint, tick: u64, ship: u64, killer: u64, method: c_uint) =
            "(void)(pdeath_causes[k - 1].tick = tick, pdeath_causes[k - 1].ship = ship, pdeath_causes[k - 1].killer = killer, pdeath_causes[k - 1].method = method, ++pdeath_causes[k - 1].count)";
        fn cause_copy(k: c_uint, out: *mut CauseRecord, dead_ship: *mut u64) =
            "(void)(*out = pdeath_causes[k - 1], *dead_ship = pdeath_cause_ships[k - 1])";
        fn causes_noted_add() = "(void)InterlockedIncrement64(&pdeath_causes_noted)";
        fn causes_elsewhere_add() = "(void)InterlockedIncrement64(&pdeath_causes_elsewhere)";
        // The guard: X4's game over call through a stub on the slots' near page; the session's stop.
        fn game_overs_add() = "(void)InterlockedIncrement64(&pdeath_game_overs)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn guard_installed_set(on: c_int) = "(void)(pdeath_guard_installed = on)";
        fn body_armed() -> c_int = "pfbody_armed";
        fn body_kill_installed() -> c_int = "pfbody_kill_installed";
        fn body_kill_install() -> c_int = "pfbody_kill_install()";
        fn body_kill_uninstall() -> c_int = "pfbody_kill_uninstall()";
        fn on_ui_thread() -> c_int = "!ui_thread || GetCurrentThreadId() == ui_thread";
        fn page() -> Address = "pslot_page";
        fn page_alloc() -> Address = "(pslot_page = pslot_alloc_page())";
        fn guard_site_install() -> c_int =
            "pres_site_install(PDEATH_GAME_OVER_CALL, PDEATH_GAME_OVER, PDEATH_STUB, (void *)pdeath_game_over, pdeath_guard_patched)";
        fn guard_site_uninstall() -> c_int =
            "pres_site_uninstall(PDEATH_GAME_OVER_CALL, PDEATH_GAME_OVER, pdeath_guard_patched)";
        // Every site's install and restore (the kept parts'; pilot collect's); event order's scope calls.
        fn poll_pins() = "(void)pvehk_poll_pins()";
        fn events_pins() = "(void)pvehk_events_pins()";
        fn deliver_scope_set(on: c_int) =
            "(void)(event_order_scope_enter = on ? pvehk_deliver_enter : NULL, event_order_scope_leave = on ? pvehk_deliver_leave : NULL, event_order_scope_forward = on ? pvehk_deliver_forward : NULL, event_order_scope_after = on ? pvehk_deliver_after : NULL)";
        fn enter_install() = "(void)pvehk_enter_install()";
        fn fade_install() = "(void)pvehk_fade_install()";
        fn menu_install() = "(void)pvehk_menu_install()";
        fn zone_install() = "(void)pvehk_zone_install()";
        fn did_install() = "(void)pvehk_did_install()";
        fn collect_install() = "(void)pkup_install()";
        fn scan_install() = "(void)pvehk_scan_install()";
        fn scan_posts_install() = "(void)pvehk_scan_posts_install()";
        fn computer_install() = "(void)pvehk_computer_install()";
        fn due_restore() = "(void)pvehk_due_restore()";
        fn place_restore() = "(void)pvehk_place_restore()";
        fn now_restore() = "(void)pvehk_now_restore()";
        fn objcond_restore() = "(void)pvehk_objcond_restore()";
        fn computer_restore() = "(void)pvehk_computer_restore()";
        fn scan_posts_restore() = "(void)pvehk_scan_posts_restore()";
        fn scan_restore() = "(void)pvehk_scan_restore()";
        fn did_restore() = "(void)pvehk_did_restore()";
        fn collect_restore() = "(void)pkup_restore()";
        fn zone_restore() = "(void)pvehk_zone_restore()";
        fn menu_restore() = "(void)pvehk_menu_restore()";
        fn fade_restore() = "(void)pvehk_fade_restore()";
        fn enter_restore() = "(void)pvehk_enter_restore()";
        // The UI thread, the stats.
        fn accept_ui() -> c_int = "accept_ui()";
        fn issued() -> u64 = "stats.issued";
        // suit_kit_launch: the slot's equipment, the eject's calls and the first second in the suit.
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn first_player() -> Address = "pslot_p1";
        fn native_base() -> Address = "pnat_base";
        fn suit_time(out: &mut f64) -> c_int = "pnat_fn.time && pnat_fn.time(out)";
        // computer: scoped signals, the sound emitter, the five sites and the player sound tick check.
        fn moving_player() -> Address = "(unsigned char *)hzc_moving";
        fn session_slot() -> c_uint = "stats.slot";
        fn click_moved() = "(void)InterlockedIncrement64(&pvehk_clicks_moved)";
        fn click_kept() = "(void)InterlockedIncrement64(&pvehk_clicks_kept)";
        fn clicks_played_add() = "(void)InterlockedIncrement64(&pvehk_clicks_played)";
        fn clicks_dropped_add() = "(void)InterlockedIncrement64(&pvehk_clicks_dropped)";
        fn sound_test() -> Address = "(unsigned char *)pvehk_sound_test";
        fn speaker_test() -> Address = "(unsigned char *)pvehk_computer_fn";
        fn post_test() -> Address = "(unsigned char *)pvehk_computer_post_test";
        fn computer_on() -> c_int = "pvehk_computer_on";
        fn computer_installed() -> c_int = "pvehk_computer_installed";
        fn seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn computer_seen_add() = "(void)InterlockedIncrement64(&pvehk_computer_seen)";
        fn computer_forwarded_add() = "(void)InterlockedIncrement64(&pvehk_computer_forwarded)";
        fn computer_unscoped_add() = "(void)InterlockedIncrement64(&pvehk_computer_unscoped)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn scope_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn scope_leave(k: c_uint) = "(void)pslot_leave(k)";
        fn forward_computer(k: c_uint, first: Address, event: Address, now: f64) =
            "pvehk_forward_from(k, first, NULL, event, now)";
        fn engaged_original() -> c_int =
            "!memcmp(X4P(PVEHK_COMPUTER_ENGAGED), pvehk_computer_movs, 6)";
        // The computer's pins: X4's numbers (C's).
        fn engaged_pin() -> c_uint = "PVEHK_COMPUTER_ENGAGED_PIN";
        fn engaged_pin_size() -> c_uint = "PVEHK_COMPUTER_ENGAGED_PIN_SIZE";
        fn engaged_sha() -> CText = "PVEHK_COMPUTER_ENGAGED_SHA";
        fn disengaged_pin() -> c_uint = "PVEHK_COMPUTER_DISENGAGED_PIN";
        fn disengaged_pin_size() -> c_uint = "PVEHK_COMPUTER_DISENGAGED_PIN_SIZE";
        fn disengaged_sha() -> CText = "PVEHK_COMPUTER_DISENGAGED_SHA";
        fn speaker_pin() -> c_uint = "SPL_SPEAKER";
        fn speaker_pin_size() -> c_uint = "SPL_SPEAKER_SIZE";
        fn speaker_sha() -> CText = "SPL_SPEAKER_SHA";
        fn hazard_block_ok() -> c_int = "hzc_block_ok()";
        fn hazard_resume() -> c_uint = "PVEHK_COMPUTER_HAZARD_RESUME";
        fn post_now() -> c_uint = "PVEHK_EVENT_POST_NOW";
        fn hazard_name() -> c_uint = "PVEHK_COMPUTER_HAZARD_NAME";
        fn hazard_click_site() -> c_uint = "PVEHK_HAZARD_CLICK";
        fn hazard_sound() -> c_uint = "PVEHK_HAZARD_SOUND";
        fn hazard_sound_size() -> c_uint = "PVEHK_HAZARD_SOUND_SIZE";
        fn hazard_sound_sha() -> CText = "PVEHK_HAZARD_SOUND_SHA";
        fn atmosphere_pin() -> c_uint = "PVEHK_COMPUTER_ATMOSPHERE_PIN";
        fn atmosphere_pin_size() -> c_uint = "PVEHK_COMPUTER_ATMOSPHERE_PIN_SIZE";
        fn atmosphere_sha() -> CText = "PVEHK_COMPUTER_ATMOSPHERE_SHA";
        fn atmosphere_site() -> c_uint = "PVEHK_COMPUTER_ATMOSPHERE";
        fn atmosphere_name() -> c_uint = "PVEHK_COMPUTER_ATMOSPHERE_NAME";
        fn hazard_original() -> c_int =
            "!memcmp(X4P(PVEHK_COMPUTER_HAZARD), pvehk_computer_hazard_movs, 6)";
        fn player_pins_set(ok: c_int) = "(void)(pvehk_computer_player_pins_ok = ok)";
        fn show_original() -> c_int = "!memcmp(X4P(PVEHK_BAR_SHOW), pvehk_bar_original, 8)";
        fn hide_original() -> c_int = "!memcmp(X4P(PVEHK_BAR_HIDE), pvehk_bar_original, 8)";
        fn bar_pins_set(ok: c_int) = "(void)(pvehk_bar_pins_ok = ok)";
        fn bar_reset() = "(void)(pvehk_bar_shown = pvehk_bar_hidden = pvehk_bar_kept = 0)";
        fn computer_reset() =
            "(void)(pvehk_computer_seen = pvehk_computer_forwarded = pvehk_computer_unscoped = 0)";
        fn computer_enable() = "(void)(pvehk_computer_on = 1)";
        fn computer_installed_set(on: c_int) = "(void)(pvehk_computer_installed = on)";
        fn player_pins_ok() -> c_int = "pvehk_computer_player_pins_ok";
        fn hazard_installed() -> c_int = "pvehk_computer_hazard_installed";
        fn hazard_installed_set(on: c_int) = "(void)(pvehk_computer_hazard_installed = on)";
        fn atmosphere_installed() -> c_int = "pvehk_computer_atmosphere_installed";
        fn atmosphere_installed_set(on: c_int) = "(void)(pvehk_computer_atmosphere_installed = on)";
        fn click_installed() -> c_int = "pvehk_hazard_click_installed";
        fn click_installed_set(on: c_int) = "(void)(pvehk_hazard_click_installed = on)";
        fn atmosphere_install() -> c_int =
            "pres_site_install(PVEHK_COMPUTER_ATMOSPHERE, PVEHK_EVENT_POST_NOW,
                PVEHK_COMPUTER_ATMOSPHERE_STUB, (void *)pvehk_computer_post,
                pvehk_computer_atmosphere_patched)";
        fn hazard_install() -> c_int =
            "({ static const unsigned char load[] = {0x48, 0x89, 0xf9, 0x48, 0x89, 0xf2};
                psnd_site_install(PVEHK_COMPUTER_HAZARD, pvehk_computer_hazard_movs, 6,
                    PVEHK_COMPUTER_HAZARD_STUB, load, sizeof(load), (const void *)pvehk_computer_note,
                    PSND_OUT_NONE, 0, pvehk_computer_hazard_movs, 6, PVEHK_COMPUTER_HAZARD_RESUME,
                    pvehk_computer_hazard_patched); })";
        fn hazard_copy() = "(void)memcpy(hzc_post_patched, pvehk_computer_hazard_patched, 6)";
        fn hazard_ours(on: c_int) = "(void)(hzc_post_ours = on)";
        fn click_original() =
            "({ const int32_t rel = X4D(PVEHK_HAZARD_SOUND, PVEHK_HAZARD_CLICK + 5u);
                hzc_click_original[0] = 0xe8; (void)memcpy(hzc_click_original + 1, &rel, 4); })";
        fn click_install() -> c_int =
            "pres_site_install(PVEHK_HAZARD_CLICK, PVEHK_HAZARD_SOUND, PVEHK_HAZARD_CLICK_STUB,
                (void *)pvehk_hazard_click, pvehk_hazard_click_patched)";
        fn click_copy() = "(void)memcpy(hzc_click_patched, pvehk_hazard_click_patched, 5)";
        fn click_ours(on: c_int) = "(void)(hzc_click_ours = on)";
        fn disengaged_install() -> c_int =
            "pres_site_install(PVEHK_COMPUTER_DISENGAGED, PVEHK_EVENT_POST_NOW,
                PVEHK_COMPUTER_DISENGAGED_STUB, (void *)pvehk_computer_post,
                pvehk_computer_disengaged_patched)";
        fn engaged_install() -> c_int =
            "({ static const unsigned char load[] = {0x48, 0x89, 0xf1, 0x4c, 0x89, 0xf2};
                psnd_site_install(PVEHK_COMPUTER_ENGAGED, pvehk_computer_movs, 6,
                    PVEHK_COMPUTER_ENGAGED_STUB, load, sizeof(load), (const void *)pvehk_computer_note,
                    PSND_OUT_NONE, 0, pvehk_computer_movs, 6, PVEHK_COMPUTER_ENGAGED_RESUME,
                    pvehk_computer_engaged_patched); })";
        fn bar_install() = "(void)pvehk_bar_install()";
        fn engaged_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_COMPUTER_ENGAGED), pvehk_computer_engaged_patched, 6)";
        fn disengaged_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_COMPUTER_DISENGAGED), pvehk_computer_disengaged_patched, 5)";
        fn hazard_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_COMPUTER_HAZARD), pvehk_computer_hazard_patched, 6)";
        fn atmosphere_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_COMPUTER_ATMOSPHERE), pvehk_computer_atmosphere_patched, 5)";
        fn click_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_HAZARD_CLICK), pvehk_hazard_click_patched, 5)";
        fn bar_intact() -> c_int = "pvehk_bar_intact()";
        fn engaged_restore() -> c_int =
            "pview_cas(PVEHK_COMPUTER_ENGAGED, pvehk_computer_engaged_patched, pvehk_computer_movs, 6)";
        fn disengaged_restore() -> c_int =
            "pres_site_uninstall(PVEHK_COMPUTER_DISENGAGED, PVEHK_EVENT_POST_NOW,
                pvehk_computer_disengaged_patched)";
        fn hazard_restore() -> c_int =
            "pview_cas(PVEHK_COMPUTER_HAZARD, pvehk_computer_hazard_patched, pvehk_computer_hazard_movs, 6)";
        fn atmosphere_restore() -> c_int =
            "pres_site_uninstall(PVEHK_COMPUTER_ATMOSPHERE, PVEHK_EVENT_POST_NOW,
                pvehk_computer_atmosphere_patched)";
        fn click_restore() -> c_int =
            "pres_site_uninstall(PVEHK_HAZARD_CLICK, PVEHK_HAZARD_SOUND, pvehk_hazard_click_patched)";
        fn bar_restore() -> c_int = "pvehk_bar_restore()";
        fn computer_seen() -> i64 = "(long long)pvehk_computer_seen";
        fn computer_forwarded() -> i64 = "(long long)pvehk_computer_forwarded";
        fn computer_unscoped() -> i64 = "(long long)pvehk_computer_unscoped";
        fn clicks_moved() -> i64 = "(long long)pvehk_clicks_moved";
        fn clicks_kept() -> i64 = "(long long)pvehk_clicks_kept";
        fn clicks_played() -> i64 = "(long long)pvehk_clicks_played";
        fn clicks_dropped() -> i64 = "(long long)pvehk_clicks_dropped";
        fn bar_installed() -> c_int = "pvehk_bar_installed";
        fn bar_shown() -> i64 = "(long long)pvehk_bar_shown";
        fn bar_hidden() -> i64 = "(long long)pvehk_bar_hidden";
        fn bar_kept() -> i64 = "(long long)pvehk_bar_kept";
        fn input_text(out: *mut c_char, capacity: usize) -> c_int = "pvehk_input_text(out, capacity)";
        fn hold_installed() -> c_int = "pvehk_hold_installed";
        fn hold_own() -> i64 = "(long long)pvehk_hold_own";
        fn hold_kept() -> i64 = "(long long)pvehk_hold_kept";
        fn hold_steer() -> i64 = "(long long)pvehk_hold_steer";
        fn handover_on() -> c_int = "pvehk_handover_on";
        fn handovers() -> i64 = "(long long)pvehk_handovers";
        fn sound_installed() -> c_int = "pres_sound_installed";
        fn source_installed() -> c_int = "pres_source_installed";
        fn open_installed() -> c_int = "sopen_installed";
        fn sound_intact() -> c_int = "pres_sound_intact()";
        fn source_intact() -> c_int = "pres_source_intact()";
        fn open_intact() -> c_int = "sopen_intact()";
        fn sound_why() -> CText = "psnd_why";
        fn sound_why_set(why: CText) = "(void)(psnd_why = why)";
        // autopilot_bar: the local HUD and flight input, the stop's handover and the four sites.
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn presentation_open() -> c_int = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn bar_show_disp() -> i32 = "pvehk_bar_show_disp";
        fn bar_hide_disp() -> i32 = "pvehk_bar_hide_disp";
        fn bar_shown_add() = "(void)InterlockedIncrement64(&pvehk_bar_shown)";
        fn bar_hidden_add() = "(void)InterlockedIncrement64(&pvehk_bar_hidden)";
        fn bar_kept_add() = "(void)InterlockedIncrement64(&pvehk_bar_kept)";
        fn flight_input() -> Address = "pnat_input";
        fn input_byte(input: Address, at: usize) -> u8 = "((volatile unsigned char *)input)[at]";
        fn input_set(input: Address, at: usize, value: u8) =
            "(void)(((volatile unsigned char *)input)[at] = value)";
        fn steer_byte(input: Address, i: usize) -> u8 =
            "((volatile unsigned char *)input)[pvehk_hold_steer_at[i]]";
        fn take_flight(controller: Opaque, flight: u8) -> u64 = "pvehk_hold_take_fn(controller, flight)";
        fn release_flight(controller: Opaque) -> u64 = "pvehk_hold_release_fn(controller)";
        fn flight_authority(controller: Opaque) -> u8 = "pvehk_hold_authority_fn(controller)";
        fn hold_own_add() = "(void)InterlockedIncrement64(&pvehk_hold_own)";
        fn hold_kept_add() = "(void)InterlockedIncrement64(&pvehk_hold_kept)";
        fn hold_steer_add() = "(void)InterlockedIncrement64(&pvehk_hold_steer)";
        fn handover_add() = "(void)InterlockedIncrement64(&pvehk_handovers)";
        fn handover_enable() = "(void)(pvehk_handover_on = 1)";
        fn release_bind(entry: Address) = "(void)(pvehk_hold_release_fn = (uint64_t (*)(void *))entry)";
        fn take_bind(entry: Address) =
            "(void)(pvehk_hold_take_fn = (uint64_t (*)(void *, unsigned char))entry)";
        fn authority_bind(entry: Address) =
            "(void)(pvehk_hold_authority_fn = (unsigned char (*)(void *))entry)";
        fn release_install() -> c_int =
            "pres_site_install(PVEHK_HOLD_RELEASE, PVEHK_HOLD_RELEASE_FN, PVEHK_HOLD_RELEASE_STUB,
                (void *)pvehk_hold_release, pvehk_hold_release_patched)";
        fn hold_installed_set(on: c_int) = "(void)(pvehk_hold_installed = on)";
        fn release_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_HOLD_RELEASE), pvehk_hold_release_patched, 5)";
        fn stop_intact() -> c_int =
            "!memcmp(X4B(pnat_base, PVEHK_HOLD_STOP), pvehk_hold_stop_patched, 7)";
        fn release_restore() -> c_int =
            "pres_site_uninstall(PVEHK_HOLD_RELEASE, PVEHK_HOLD_RELEASE_FN, pvehk_hold_release_patched)";
        fn stop_restore() -> c_int =
            "pview_cas(PVEHK_HOLD_STOP, pvehk_hold_stop_patched, pvehk_hold_stop_original, 7)";
        fn bar_pins_ok() -> c_int = "pvehk_bar_pins_ok";
        // The bar's and the hold's sites: X4's numbers (C's), the hooks, the bytes kept for the restores.
        fn bar_show_fn() -> c_uint = "PVEHK_BAR_SHOW_FN";
        fn bar_show_fn_size() -> c_uint = "PVEHK_BAR_SHOW_FN_SIZE";
        fn bar_show_fn_sha() -> CText = "PVEHK_BAR_SHOW_FN_SHA";
        fn bar_hide_fn() -> c_uint = "PVEHK_BAR_HIDE_FN";
        fn bar_hide_fn_size() -> c_uint = "PVEHK_BAR_HIDE_FN_SIZE";
        fn bar_hide_fn_sha() -> CText = "PVEHK_BAR_HIDE_FN_SHA";
        fn bar_original() -> Address = "(unsigned char *)pvehk_bar_original";
        fn bar_call() -> c_uint = "PVEHK_BAR_CALL";
        fn bar_past() -> c_uint = "PVEHK_BAR_PAST";
        fn show_site() -> c_uint = "PVEHK_BAR_SHOW";
        fn show_stub() -> c_uint = "PVEHK_BAR_SHOW_STUB";
        fn show_hook() -> *mut c_void = "(void *)pvehk_bar_show";
        fn show_disp() -> Address = "(unsigned char *)&pvehk_bar_show_disp";
        fn show_patched() -> Address = "pvehk_bar_show_patched";
        fn hide_site() -> c_uint = "PVEHK_BAR_HIDE";
        fn hide_stub() -> c_uint = "PVEHK_BAR_HIDE_STUB";
        fn hide_hook() -> *mut c_void = "(void *)pvehk_bar_hide";
        fn hide_disp() -> Address = "(unsigned char *)&pvehk_bar_hide_disp";
        fn hide_patched() -> Address = "pvehk_bar_hide_patched";
        fn hold_stop_site() -> c_uint = "PVEHK_HOLD_STOP";
        fn hold_take_call() -> c_uint = "PVEHK_HOLD_TAKE_CALL";
        fn hold_take_stub() -> c_uint = "PVEHK_HOLD_TAKE_STUB";
        fn hold_stop_past() -> c_uint = "PVEHK_HOLD_STOP_PAST";
        fn hold_stop_middle() -> Address = "(unsigned char *)pvehk_hold_stop_middle";
        fn hold_stop_hook() -> *mut c_void = "(void *)pvehk_hold_stop";
        fn hold_stop_original() -> Address = "pvehk_hold_stop_original";
        fn hold_stop_patched() -> Address = "pvehk_hold_stop_patched";
        fn bar_installed_set(on: c_int) = "(void)(pvehk_bar_installed = on)";
        fn show_intact() -> c_int = "!memcmp(X4B(pnat_base, PVEHK_BAR_SHOW), pvehk_bar_show_patched, 8)";
        fn hide_intact() -> c_int = "!memcmp(X4B(pnat_base, PVEHK_BAR_HIDE), pvehk_bar_hide_patched, 8)";
        fn show_restore() -> c_int =
            "pview_cas(PVEHK_BAR_SHOW, pvehk_bar_show_patched, pvehk_bar_original, 8)";
        fn hide_restore() -> c_int =
            "pview_cas(PVEHK_BAR_HIDE, pvehk_bar_hide_patched, pvehk_bar_original, 8)";
        // entry_hooks and scan: the slots' page, entry pins and overrides in the C tests.
        fn fade_site_test() -> c_int = "pvehk_fade_site_test";
        fn tele_fade_site() -> c_int = "ptele_fade_site";
        fn fade_original() -> Address = "(unsigned char *)pvehk_fade_original";
        fn menu_site_test() -> c_int = "pvehk_menu_site_test";
        fn menu_original() -> Address = "(unsigned char *)pvehk_menu_original";
        fn conv_owner() -> c_uint = "cvo_owner_now()";
        fn cancel_override() -> Address = "(unsigned char *)conv_cancel_override";
        fn cancel_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, CONV_CANCEL), CONV_CANCEL_SIZE, CONV_CANCEL_SHA)";
        fn menu_conv_set(on: c_int) = "(void)(pvehk_menu_conv = on)";
        fn zone_original() -> Address = "(unsigned char *)pvehk_zone_original";
        fn zone_slot(controller: Opaque) -> c_uint = "pslot_of(controller)";
        fn zone_frame() -> c_int = "pslot_frame_thread()";
        fn zone_regions() -> c_uint = "(unsigned)VPL_REGION_COUNT";
        fn zone_saved(i: c_uint) -> c_int =
            "vpl_regions[i].base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> vpl_regions[i].cls & 1u)";
        fn zone_offset(i: c_uint) -> c_uint = "vpl_regions[i].offset";
        fn zone_size(i: c_uint) -> c_uint = "vpl_regions[i].size";
        fn zone_length(k: c_uint) -> c_uint = "pslots[k].length";
        fn zone_store(k: c_uint) -> Address = "pslots[k].store";
        fn zone_live(live: Address) -> Address = "*(void *volatile *)live";
        fn zone_live_set(live: Address, value: Address) = "(void)(*(void *volatile *)live = value)";
        fn scan_test() -> Address = "(unsigned char *)pvehk_scan_test";
        fn scanner_set(k: c_uint) = "(void)(pvehk_scanner = k)";
        fn scan_forward(k: c_uint, event: Address, time: f64) = "pvehk_forward(k, event, time)";
        // The scanlog build's rows (scan_log.rs): the tick and the debug log (with the crash note's file).
        fn scanlog_tick() -> u64 = "stats.issued";
        fn scanlog_note(text: *const c_char, length: c_int) = "crash_note_write(text, length)";
        fn scan_body_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_SCAN_BODY), PVEHK_SCAN_BODY_SIZE, PVEHK_SCAN_BODY_SHA)";
        fn scan_install_site(i: c_uint) -> c_int =
            "pres_site_install(pvehk_scan_post_sites[i], PVEHK_EVENT_POST_NOW, PVEHK_SCAN_POST_STUB,
                               (void *)pvehk_scan_post, pvehk_scan_post_patched[i])";
        fn scan_remove(i: c_uint) -> c_int =
            "pres_site_uninstall(pvehk_scan_post_sites[i], PVEHK_EVENT_POST_NOW, pvehk_scan_post_patched[i])";
        fn scan_count_up() = "(void)pvehk_scan_posts_installed++";
        fn scan_count_down() = "(void)pvehk_scan_posts_installed--";
        fn fades_shown_add() = "(void)InterlockedIncrement64(&pvehk_fades_shown)";
        fn fades_kept_add() = "(void)InterlockedIncrement64(&pvehk_fades_kept)";
        fn menus_shown_add() = "(void)InterlockedIncrement64(&pvehk_menus_shown)";
        fn menus_kept_add() = "(void)InterlockedIncrement64(&pvehk_menus_kept)";
        fn menu_conv_kept_add() = "(void)InterlockedIncrement64(&pvehk_menu_conv_kept)";
        fn menu_conv_cancelled_add() = "(void)InterlockedIncrement64(&pvehk_menu_conv_cancelled)";
        fn zone_none_add() = "(void)InterlockedIncrement64(&pvehk_zone_none)";
        fn zone_own_add() = "(void)InterlockedIncrement64(&pvehk_zone_own)";
        fn scans_plain_add() = "(void)InterlockedIncrement64(&pvehk_scans_plain)";
        fn scans_scoped_add() = "(void)InterlockedIncrement64(&pvehk_scans_scoped)";
        fn scan_posts_forwarded_add() = "(void)InterlockedIncrement64(&pvehk_scan_posts_forwarded)";
        fn fade_mark(on: c_int) = "(void)(pvehk_fade_installed = on)";
        fn fade_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_FADE), PVEHK_FADE_SIZE, PVEHK_FADE_SHA)";
        fn fade_head() -> *const u8 = "pvehk_fade_head";
        fn fade_patched() -> Address = "pvehk_fade_patched";
        fn fade_wrapper() -> *mut c_void = "(void *)pvehk_fade";
        fn menu_mark(on: c_int) = "(void)(pvehk_menu_installed = on)";
        fn menu_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_MENU), PVEHK_MENU_SIZE, PVEHK_MENU_SHA)";
        fn menu_head() -> *const u8 = "pvehk_menu_head";
        fn menu_patched() -> Address = "pvehk_menu_patched";
        fn menu_wrapper() -> *mut c_void = "(void *)pvehk_menu";
        fn zone_mark(on: c_int) = "(void)(pvehk_zone_installed = on)";
        fn zone_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_ZONE), PVEHK_ZONE_SIZE, PVEHK_ZONE_SHA)";
        fn zone_head() -> *const u8 = "pvehk_zone_head";
        fn zone_patched() -> Address = "pvehk_zone_patched";
        fn zone_wrapper() -> *mut c_void = "(void *)pvehk_zone";
        fn scan_mark(on: c_int) = "(void)(pvehk_scan_installed = on)";
        fn scan_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_SCAN), PVEHK_SCAN_SIZE, PVEHK_SCAN_SHA)";
        fn scan_head() -> *const u8 = "pvehk_scan_head";
        fn scan_patched() -> Address = "pvehk_scan_patched";
        fn scan_wrapper() -> *mut c_void = "(void *)pvehk_scan";
        // kinds: immediate posts and the forwarded object condition.
        fn now_installed() -> c_int = "pvehk_now_installed";
        fn now_set(on: c_int) = "(void)(pvehk_now_installed = on)";
        fn now_enter(k: c_uint) -> c_int = "pvehk_place_enter(k)";
        fn now_forward(k: c_uint, event: Address, time: f64) = "pvehk_forward(k, event, time)";
        fn now_test() -> Address = "(unsigned char *)pvehk_now_queue_test";
        fn condition_test() -> Address = "(unsigned char *)pvehk_objcond_check_test";
        fn object_event() -> Address = "pvehk_object_event";
        fn object_from() -> u64 = "pvehk_object_from";
        fn object_to() -> u64 = "pvehk_object_to";
        fn clear_object_event() = "(void)(pvehk_object_event = NULL)";
        fn condition_installed() -> c_int = "pvehk_objcond_installed";
        fn condition_set(on: c_int) = "(void)(pvehk_objcond_installed = on)";
        fn condition_hook() -> Address = "(unsigned char *)pvehk_objcond_check";
        fn kinds_reason(why: CText) = "(void)(pvehk_kinds_why = why)";
        fn now_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_NOW_PIN), PVEHK_NOW_PIN_SIZE, PVEHK_NOW_PIN_SHA)";
        fn now_patch() -> c_int =
            "pres_site_install(PVEHK_NOW_SITE, PVEHK_NOW_QUEUE, PVEHK_NOW_STUB, (void *)pvehk_now_queue,
                               pvehk_now_patched)";
        fn now_unpatch() -> c_int =
            "pres_site_uninstall(PVEHK_NOW_SITE, PVEHK_NOW_QUEUE, pvehk_now_patched)";
        fn condition_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_OBJCOND_CHECK), PVEHK_OBJCOND_CHECK_SIZE, PVEHK_OBJCOND_CHECK_SHA)";
        fn now_forwarded() -> i64 = "(long long)pvehk_now_forwarded";
        fn now_unscoped() -> i64 = "(long long)pvehk_now_unscoped";
        fn object_rewritten() -> i64 = "(long long)pvehk_object_rewritten";
        fn now_forwarded_add() = "(void)InterlockedIncrement64(&pvehk_now_forwarded)";
        fn now_unscoped_add() = "(void)InterlockedIncrement64(&pvehk_now_unscoped)";
        fn object_rewritten_add() = "(void)InterlockedIncrement64(&pvehk_object_rewritten)";
        // md_events and deliver_seat: builder pins, delivery scope, lookup and seat event callbacks.
        fn build_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_EVENT_BUILD), PVEHK_EVENT_BUILD_SIZE, PVEHK_EVENT_BUILD_SHA)";
        fn deferred_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_EVENT_POST), PVEHK_EVENT_POST_SIZE, PVEHK_EVENT_POST_SHA)";
        fn immediate_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_EVENT_POST_NOW), PVEHK_EVENT_POST_NOW_SIZE,
                     PVEHK_EVENT_POST_NOW_SHA)";
        fn events_on_set(on: c_int) = "(void)(pvehk_events_on = on)";
        fn events_more_set(on: c_int) = "(void)(pvehk_events_more = on)";
        fn event_test() -> c_int = "pvehk_event_test != NULL";
        fn event_record(player: Address, table: c_uint, first: u64, second: u64) =
            "pvehk_event_test(player, table, first, second)";
        fn event_zero(event: Address, size: usize) = "(void)memset(event, 0, size)";
        fn event_forward(k: c_uint, event: Address, time: f64) = "pvehk_forward(k, event, time)";
        fn trade_slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn trade_player_faction() -> Address =
            "(unsigned char *)(uitrade_player_faction() ? *uitrade_player_faction() : NULL)";
        fn trade_faction_enter(k: c_uint) -> c_int = "mpp_faction_enter(k)";
        fn trade_faction_leave(k: c_uint) = "mpp_faction_leave(k)";
        fn event_flag(flag: u8) = "(void)(pvehk_event_test_flag = flag)";
        fn seat_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn seat_room(k: c_uint) -> Address = "pslots[k].room";
        fn due_test() -> c_int = "pvehk_forward_lookup_test != NULL";
        fn due_test_lookup(source: Address, kind: c_uint) -> Address =
            "pvehk_forward_lookup_test(source, kind)";
        fn due_order() -> c_int = "InterlockedCompareExchange(&event_order_armed, 0, 0)";
        fn due_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_DUE_PIN), PVEHK_DUE_PIN_SIZE, PVEHK_DUE_PIN_SHA)";
        fn due_patch() -> c_int =
            "pres_site_install(PVEHK_DUE_SITE, PVEHK_FWD_LOOKUP, PVEHK_DUE_STUB, (void *)pvehk_due_lookup,
                               pvehk_due_patched)";
        fn due_unpatch() -> c_int =
            "pres_site_uninstall(PVEHK_DUE_SITE, PVEHK_FWD_LOOKUP, pvehk_due_patched)";
        fn due_set(on: c_int) = "(void)(pvehk_due_installed = on)";
        fn due_reason(why: CText) = "(void)(pvehk_due_why = why)";
        fn events_posted_add() = "(void)InterlockedIncrement64(&pvehk_events_posted)";
        fn events_unscoped_add() = "(void)InterlockedIncrement64(&pvehk_events_unscoped)";
        fn delivered_unseated_add() = "(void)InterlockedIncrement64(&pvehk_delivered_unseated)";
        fn delivered_inside_add() = "(void)InterlockedIncrement64(&pvehk_delivered_inside)";
        fn delivered_scoped_add() = "(void)InterlockedIncrement64(&pvehk_delivered_scoped)";
        fn delivered_plain_add() = "(void)InterlockedIncrement64(&pvehk_delivered_plain)";
        fn due_batched_add() = "(void)InterlockedIncrement64(&pvehk_due_batched)";
        // suit_entry and place: the two entry sites, docking, carrier changes and shared listeners.
        fn entry_home(k: c_uint) -> u64 = "pdeath_slots[k - 1].home";
        fn entry_map_ready() -> c_int = "pdeath_find != NULL";
        fn entry_lookup(id: u64) -> Address = "pdeath_find(pdeath_map, id, 4)";
        fn entry_find_ready() -> c_int = "pvehk_find != NULL";
        fn entry_find(out: *mut u64, list: Address, slot: c_uint, flags: u8, filter: Address) =
            "(void)pvehk_find(out, list, slot, flags, filter)";
        fn entry_original() -> Address = "(unsigned char *)pvehk_enter_original";
        fn entry_dead(k: c_uint) -> c_int = "pilot_slots[k - 1].dead";
        fn entry_resolved(k: c_uint) -> c_int = "pilot_slots[k - 1].resolved";
        fn slot_ship_dying(k: c_uint) -> c_int = "pslot_ship_dying(&pslots[k])";
        fn entry_board() -> c_int = "ptele_board_on()";
        fn entry_ship(room: Address) -> Address = "pveh_ship_from(room)";
        fn entry_others(k: c_uint, ship: Address) -> c_int = "pvehk_others_ship(k, ship)";
        fn entry_leave(k: c_uint) -> c_int = "pslot_leave(k)";
        fn entry_leave_reason(why: CText) -> CText = "pslot_leave_named(why)";
        fn entry_arrive(k: c_uint, room: Address) =
            "(void)(pdeath_slots[k - 1].arrive_room = room, pdeath_slots[k - 1].arrive = 1)";
        fn dock_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn dock_flight() -> u8 = "*PNAT_U8(PNAT_FLIGHT)";
        fn poll_set(on: c_int) = "(void)(pvehk_poll_on = on)";
        fn enter_set(on: c_int) = "(void)(pvehk_enter_installed = on)";
        fn entry_find_set(at: Address) = "(void)(pvehk_find = (pvehk_find_fn)(void *)at)";
        fn enters_add() = "(void)InterlockedIncrement64(&pvehk_enters)";
        fn enters_x4_add() = "(void)InterlockedIncrement64(&pvehk_enters_x4)";
        fn enters_unscoped_add() = "(void)InterlockedIncrement64(&pvehk_enters_unscoped)";
        fn board_no_home_add() = "(void)InterlockedIncrement64(&pvehk_board_no_home)";
        fn board_others_add() = "(void)InterlockedIncrement64(&pvehk_board_others)";
        fn polls_add() = "(void)InterlockedIncrement64(&pvehk_polls)";
        fn poll_entered_add() = "(void)InterlockedIncrement64(&pvehk_poll_entered)";
        fn docked_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_DOCKED), PVEHK_DOCKED_SIZE, PVEHK_DOCKED_SHA)";
        fn arrived_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_ARRIVED), PVEHK_ARRIVED_SIZE, PVEHK_ARRIVED_SHA)";
        fn dock_step_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_DOCK_STEP), PVEHK_DOCK_STEP_HEAD, PVEHK_DOCK_STEP_SHA)";
        fn dock_gate_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_DOCK_GATE), PVEHK_DOCK_GATE_SIZE, PVEHK_DOCK_GATE_SHA)";
        fn enter_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_ENTER), PVEHK_ENTER_SIZE, PVEHK_ENTER_SHA)";
        fn connection_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_CONNECTION_FIND), PVEHK_CONNECTION_FIND_SIZE,
                     PVEHK_CONNECTION_FIND_SHA)";
        fn place_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_PLACE_PIN), PVEHK_PLACE_PIN_SIZE, PVEHK_PLACE_PIN_SHA)";
        fn entry_frame_patch() -> c_int =
            "pres_site_install(PVEHK_ENTER_SITE_FRAME, PVEHK_ENTER, PVEHK_ENTER_STUB, (void *)pvehk_enter,
                               pvehk_enter_patched[0])";
        fn entry_frame_restore() -> c_int =
            "pres_site_uninstall(PVEHK_ENTER_SITE_FRAME, PVEHK_ENTER, pvehk_enter_patched[0])";
        fn entry_key_patch() -> c_int =
            "pres_site_install(PVEHK_ENTER_SITE_KEY, PVEHK_ENTER, PVEHK_ENTER_STUB, (void *)pvehk_enter,
                               pvehk_enter_patched[1])";
        fn entry_key_restore() -> c_int =
            "pres_site_uninstall(PVEHK_ENTER_SITE_KEY, PVEHK_ENTER, pvehk_enter_patched[1])";
        fn place_object_test() -> c_int = "pvehk_place_object_test != NULL";
        fn place_object(component: Address) -> c_int = "pvehk_place_object_test(component)";
        fn place_at(k: c_uint) -> Address = "pslot_at(&pslots[k])";
        fn place_mode(mode: c_int) = "(void)(pvehk_place_mode = mode)";
        fn place_forward(k: c_uint, event: Address, now: f64) =
            "pvehk_forward_from(k, pslot_p1, NULL, event, now)";
        fn place_tell_test() -> c_int = "pvehk_place_tell_test != NULL";
        fn place_calloc() -> Address = "(unsigned char *)calloc(1, PVEHK_EVENT_SIZE)";
        fn place_tell(player: Address, event: Address) = "pvehk_place_tell_test(player, event)";
        fn place_free(event: Address) = "free(event)";
        fn place_fault() = "(void)(pvehk_events_more = 0)";
        fn place_installed() -> c_int = "pvehk_place_installed";
        fn place_set(on: c_int) = "(void)(pvehk_place_installed = on)";
        fn place_copy(event: Address, copy: Address) -> c_int = "read_local(event, copy, PVEHK_EVENT_SIZE)";
        fn place_listed(player: Address) -> c_int =
            "pvehk_place_listed_test ? pvehk_place_listed_test(player) : pslot_listed(player)";
        fn place_open_add() = "(void)++pvehk_place1_open";
        fn place_open_sub() = "(void)--pvehk_place1_open";
        fn place_open() -> c_uint = "pvehk_place1_open";
        fn place_post_test() -> Address = "(unsigned char *)pvehk_place_post_test";
        fn place_patch(i: c_uint) -> c_int =
            "pres_site_install(pvehk_place_sites[i], PVEHK_EVENT_POST_NOW, PVEHK_PLACE_STUB,
                               (void *)pvehk_place_post, pvehk_place_patched[i])";
        fn place_unpatch(i: c_uint) -> c_int =
            "pres_site_uninstall(pvehk_place_sites[i], PVEHK_EVENT_POST_NOW, pvehk_place_patched[i])";
        fn place_denied() -> i64 = "(long long)pvehk_place_denied";
        fn place_seen_add() = "(void)InterlockedIncrement64(&pvehk_place_seen)";
        fn place_own_add() = "(void)InterlockedIncrement64(&pvehk_place_own)";
        fn place_body_add() = "(void)InterlockedIncrement64(&pvehk_place_body)";
        fn place_forwarded_add() = "(void)InterlockedIncrement64(&pvehk_place_forwarded)";
        fn place_unscoped_add() = "(void)InterlockedIncrement64(&pvehk_place_unscoped)";
        fn place1_posts_add() = "(void)InterlockedIncrement64(&pvehk_place1_posts)";
        fn place_seen() -> i64 = "(long long)pvehk_place_seen";
        fn place_own() -> i64 = "(long long)pvehk_place_own";
        fn place_body() -> i64 = "(long long)pvehk_place_body";
        fn place_forwarded() -> i64 = "(long long)pvehk_place_forwarded";
        fn place_unscoped() -> i64 = "(long long)pvehk_place_unscoped";
        fn place1_posts() -> i64 = "(long long)pvehk_place1_posts";
        // shared_listeners: one-call kinds, active cue mapping and mission ownership.
        fn once_count() -> c_uint =
            "(unsigned)(sizeof(pvehk_fwd_once_events) / sizeof(*pvehk_fwd_once_events))";
        fn once_kind(i: c_uint) -> c_uint = "pvehk_fwd_once_events[i]";
        fn aim_installed() -> c_int = "pvehk_objcond_installed";
        fn aim_clear() = "(void)(pvehk_object_event = NULL, pvehk_object_from = pvehk_object_to = 0)";
        fn aim_set(event: Address, from: u64, to: u64) =
            "(void)(pvehk_object_event = event, pvehk_object_from = from, pvehk_object_to = to)";
        fn aim_event() -> Address = "pvehk_object_event";
        fn aim_from() -> u64 = "pvehk_object_from";
        fn aim_to() -> u64 = "pvehk_object_to";
        fn aim_drop_event() = "(void)(pvehk_object_event = NULL)";
        fn forward_set(on: c_int) = "(void)(pvehk_forward_on = on)";
        fn install_due() = "pvehk_due_install()";
        fn install_place() = "pvehk_place_install()";
        fn chains_start() = "(void)(pvehk_chain_calls = 0, pvehk_chains_on = 1)";
        fn lookup_test() -> c_int = "pvehk_forward_lookup_test != NULL";
        fn lookup_call(source: Address, kind: c_uint) -> Address = "pvehk_forward_lookup_test(source, kind)";
        fn owner_test() -> c_int = "pvehk_forward_owner_test != NULL";
        fn once_check(cue: Address) = "mpp_once_check(cue)";
        fn cue_owner(cue: Address) -> c_uint =
            "pvehk_forward_owner_test ? pvehk_forward_owner_test(cue) : mpp_slot_of(cue)";
        fn first_script(cue: Address) -> c_int = "mpp_script_is_first(cue)";
        fn in_place() -> c_int = "pvehk_place_mode";
        fn cue_denied(cue: Address) -> c_int = "mpp_place_denied(cue)";
        fn chains_on() -> c_int = "pvehk_chains_on";
        fn script_denied(cue: Address) -> c_int = "mpp_script_denied(cue)";
        fn cue_state(cue: Address) -> u32 = "mpp_cue_state(cue)";
        fn place_call(k: c_uint, cue: Address) = "mpp_place_call(k, cue)";
        fn place_fired(k: c_uint, cue: Address, before: u32) = "mpp_place_fired(k, cue, before)";
        fn forward_slot() -> c_uint = "pvehk_forward_slot";
        fn forward_slot_set(k: c_uint) = "(void)(pvehk_forward_slot = k)";
        fn private_event(k: c_uint, kind: c_uint) -> c_int = "rsch_event_private(k, kind)";
        fn lookup_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_FWD_LOOKUP), PVEHK_FWD_LOOKUP_SIZE, PVEHK_FWD_LOOKUP_SHA)";
        fn listens_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_FWD_LISTENS), PVEHK_FWD_LISTENS_SIZE, PVEHK_FWD_LISTENS_SHA)";
        fn forward_over_add() = "(void)InterlockedIncrement64(&pvehk_forward_over)";
        fn forward_events_add() = "(void)InterlockedIncrement64(&pvehk_forward_events)";
        fn forward_owned_add() = "(void)InterlockedIncrement64(&pvehk_forward_owned)";
        fn forward_answers_add() = "(void)InterlockedIncrement64(&pvehk_forward_answers)";
        fn place_denied_add() = "(void)InterlockedIncrement64(&pvehk_place_denied)";
        fn forward_calls_add() = "(void)InterlockedIncrement64(&pvehk_forward_calls)";
        fn chain_calls_add() = "(void)InterlockedIncrement64(&pvehk_chain_calls)";
        // notices: each site keeps its original pin, patch storage and counters in C.
        fn notice_test() -> c_int = "pvehk_event_test != NULL";
        fn notice_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn notice_now(k: c_uint, table: c_uint, size: c_uint, first: u64, second: u64, now: f64) =
            "pvehk_event_now(k, table, size, first, second, now)";
        fn notice_table(i: c_uint) -> c_uint = "pvehk_did_sites[i].vtable";
        fn notice_size(i: c_uint) -> c_uint = "pvehk_did_sites[i].size";
        fn notice_installed(i: c_uint) -> c_int = "pvehk_did_sites[i].installed";
        fn notice_set(i: c_uint, on: c_int) = "(void)(pvehk_did_sites[i].installed = on)";
        fn notice_seen(i: c_uint) -> i64 = "(long long)pvehk_did_sites[i].seen";
        fn notice_told(i: c_uint) -> i64 = "(long long)pvehk_did_sites[i].told";
        fn notice_seen_add(i: c_uint) = "(void)InterlockedIncrement64(&pvehk_did_sites[i].seen)";
        fn notice_told_add(i: c_uint) = "(void)InterlockedIncrement64(&pvehk_did_sites[i].told)";
        fn notice_site(i: c_uint) -> c_uint = "pvehk_did_sites[i].site";
        fn notice_target(i: c_uint) -> c_uint = "pvehk_did_sites[i].target";
        fn notice_stub(i: c_uint) -> c_uint = "pvehk_did_sites[i].stub";
        fn notice_patch_bytes(i: c_uint) -> Address = "pvehk_did_sites[i].patched";
        fn notice_pin(i: c_uint) -> c_int =
            "hash_ok(X4B(pnat_base, pvehk_did_sites[i].block), 256u, pvehk_did_sites[i].sha)";
        fn notice_patch(i: c_uint) -> c_int =
            "pres_site_install(pvehk_did_sites[i].site, pvehk_did_sites[i].target, pvehk_did_sites[i].stub,
                               (void *)pvehk_did_post, pvehk_did_sites[i].patched)";
        fn notice_unpatch(i: c_uint) -> c_int =
            "pres_site_uninstall(pvehk_did_sites[i].site, pvehk_did_sites[i].target,
                         pvehk_did_sites[i].patched)";
        fn repair_hook() -> *mut c_void = "(void *)pvehk_did_ctor";
        fn kill_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_KILL_ASK), PVEHK_KILL_ASK_SIZE, PVEHK_KILL_ASK_SHA)";
        fn repair_pin() -> c_int =
            "hash_ok(X4B(pnat_base, PVEHK_REPAIRED_CTOR), PVEHK_REPAIRED_CTOR_SIZE,
             PVEHK_REPAIRED_CTOR_SHA)";
        // dying and vehicle1: the slot records, held inputs, counters and overrides remain shared with C.
        fn pilot(k: c_uint) -> *mut PilotSlot = "&pilot_slots[k - 1]";
        fn death_record(k: c_uint) -> *mut DeathSlot = "&pdeath_slots[k - 1]";
        fn pilot_seen(s: *const PilotSlot) -> c_int = "s->seen";
        fn pilot_resolved(s: *const PilotSlot) -> c_int = "s->resolved";
        fn pilot_found(s: *const PilotSlot) -> Address = "s->found";
        fn pilot_object(s: *const PilotSlot) -> Address = "s->object";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn release_body(k: c_uint) -> c_int = "pfbody_release_slot(k)";
        fn body_why() -> CText = "pfbody_why";
        fn release_seat(k: c_uint) -> c_int = "pslot_release(k)";
        fn seat_why() -> CText = "pslot_why";
        fn fire_armed() -> c_int = "pfire_armed";
        fn fire_end(s: *mut PilotSlot, k: c_uint) = "(void)pfire_end(s, &pfire_slots[k - 1], k)";
        fn fire_clear(k: c_uint) = "(void)memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1]))";
        fn occupied_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn occupied_id(k: c_uint) -> u64 = "pslots[k].runtime";
        fn controller_present(k: c_uint) -> c_int =
            "pslot_controller_has(pslots[k].ship, 0, pslots[k].controller)";
        fn released_add() = "(void)++pdeath_released";
        fn retired_add() = "(void)++pdeath_retired";
        fn retire(k: c_uint) = "pslot_retire(k)";
        fn frame_off(k: c_uint) =
            "(void)(pstk_slot_frames[k - 1].flight = 0, pstk_slot_frames[k - 1].flight_known = 1)";
        fn view_slot() -> c_uint = "pres_slot";
        fn anchor_home() = "pres_anchor_home()";
        fn clear_target() = "(void)(pres_target_set = 0, pres_local_target = 0, pview_slot_target = 0)";
        fn pilot_clear(k: c_uint) =
            "(void)(pilot_slots[k - 1].dead = 1, pilot_slots[k - 1].resolved = 0,
                    pilot_slots[k - 1].object = pilot_slots[k - 1].agent = pilot_slots[k - 1].solver = NULL,
                    pilot_slots[k - 1].player = 0)";
        fn dead_set(mask: c_uint) = "(void)(pdeath_dead = mask)";
        fn mark_dead(k: c_uint, tick: u64) =
            "(void)(pdeath_slots[k - 1].state = PDEATH_DEAD, pdeath_slots[k - 1].dead_tick = tick)";
        fn respawn_ticks(k: c_uint, create_at: u64, seat_at: u64) =
            "(void)(pdeath_slots[k - 1].create_tick = create_at, pdeath_slots[k - 1].seat_tick = seat_at)";
        fn flying() -> c_int = "pstk_flight";
        fn death_time(out: &mut f64) -> c_int = "pnat_fn.time(out)";
        fn replay_off(now: f64) = "pstk_space_replay(0, now)";
        fn first_off() =
            "(void)(pstk_flight = 0, pstk_flight_known = 1, pnat_controller = NULL, pnat_ship = NULL)";
        fn void_leave(tick: u64) = "pfoot_void_leave(tick)";
        fn cause_ship_set(k: c_uint, id: u64) = "(void)(pdeath_cause_ships[k - 1] = id)";
        fn death_count(k: c_uint) = "(void)(++pdeath_slots[k - 1].deaths, pdeath_slots[k - 1].ship = 0)";
        fn request_suit(k: c_uint, tick: u64) =
            "(void)(pdeath_slots[k - 1].suit_tick = tick, pdeath_slots[k - 1].suit = 0,
                    pdeath_slots[k - 1].in_suit = 0)";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn away_from_seat() -> c_int =
            "pfoot_state != PFOOT_SEATED && pfoot_state != PFOOT_DOCKED && pfoot_state != PFOOT_POST";
        fn walking(k: c_uint) -> c_int = "pslots[k].walking";
        fn loss_count(k: c_uint) =
            "(void)(pdeath_slots[k - 1].lost = 1, ++pdeath_slots[k - 1].losses,
                    pdeath_slots[k - 1].ship = 0)";
        fn native_ship_set(ship: Address) = "(void)(pnat_ship = ship)";
        fn foot_lose(k: c_uint) = "pfslot_lose(k)";
        fn held_kind(x: *const StockEvent) -> c_uint = "x->kind";
        fn held_id(x: *const StockEvent) -> c_uint = "x->id";
        fn held_value(x: *const StockEvent) -> c_uint = "x->value";
        fn held_set(row: c_uint, id: c_uint, value: u8) = "(void)(pdeath_held[row][id] = value)";
        fn held(row: c_uint, id: c_uint) -> u8 = "pdeath_held[row][id]";
        fn held_handlers_ok(map: Address, kind: c_uint, id: c_uint) -> c_int =
            "pstk_replay_handlers_ok((unsigned char *)map, &(const pstk_event){(unsigned char)kind, (uint16_t)id, 0})";
        fn held_release(header: Address, kind: c_uint, id: c_int) = "pstk_replay_walk(header, kind, id, 0)";
        fn find_ship(id: u64) -> Address = "pdeath_find(pdeath_map, id, 4)";
        fn suited_set(k: c_uint, on: c_int) = "(void)(pdeath_slots[k - 1].in_suit = on)";
        fn suit_tick(k: c_uint) -> u64 = "pdeath_slots[k - 1].suit_tick";
        fn suit_id(k: c_uint) -> u64 = "pdeath_slots[k - 1].suit";
        fn respawn_id(k: c_uint) -> u64 = "pdeath_slots[k - 1].ship";
        fn suit_due_clear(k: c_uint) = "(void)(pdeath_slots[k - 1].suit_tick = 0)";
        fn seat_suit(k: c_uint, suit: Address) -> c_int = "pslot_seat_ship(k, suit)";
        fn first_control_lost() =
            "(void)(pilot_slots[0].dead = 1, pilot_slots[0].resolved = 0, pilot_slots[0].object = NULL)";
        fn first_control(controller: Address) =
            "(void)(pnat_controller = controller, pnat_ship = pilot_slots[0].object,
                    pstk_flight = *PNAT_U8(PNAT_FLIGHT), pstk_flight_known = 1)";
        fn flight_latch() = "(void)(pstk_flight = *PNAT_U8(PNAT_FLIGHT), pstk_flight_known = 1)";
        fn renew(s: *mut PilotSlot, id: u64) =
            "(void)(s->runtime = id, s->reversed = 1, s->renewed = 1, s->dead = 0, s->seen = 0)";
        fn resolve(s: *mut PilotSlot) -> c_int = "pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player)";
        fn resolve_failed(s: *mut PilotSlot) = "(void)(s->dead = 1)";
        fn seat(k: c_uint) -> c_int = "pslot_seat(k)";
        fn capturing() -> c_int = "pstk_capturing";
        fn local_active() -> c_int = "pstk_local_active";
        fn record_space() = "(void)pstk_record_event(PSTK_SPACE, 8, 1u)";
        // the walking context as this client's own X4 player has it (-1: not known) and as it was replayed; its edge, recorded
        // as X4's callback does
        fn walk_local() -> c_int = "pfoot_local_fp";
        fn walk_replayed() -> c_int = "pfoot_on";
        fn record_walk(on: c_uint) =
            "(void)(pstk_record_event(PSTK_SPACE, PFOOT_CONTEXT, on) && InterlockedIncrement64(&pfoot_edges_recorded))";
        fn mark_live(k: c_uint) =
            "(void)(pdeath_slots[k - 1].state = PDEATH_ALIVE, ++pdeath_slots[k - 1].respawns,
                    pdeath_slots[k - 1].lost = 0)";
        fn allow_set(until: u64) = "(void)(pveh_allow_until = until)";
        fn allow_until() -> u64 = "pveh_allow_until";
        fn vehicle_why(why: CText) = "(void)(pveh_why = why)";
        fn native_pair(controller: Address, ship: Address) =
            "(void)(pnat_controller = controller, pnat_ship = ship)";
        fn vehicle_live(d: *mut DeathSlot) = "(void)(d->lost = 0, d->state = PDEATH_ALIVE)";
        fn vehicle_suit(on: c_int) = "(void)(pveh_in_suit = on)";
        fn adopts_add() = "(void)++pveh_adopts";
        fn around_test() -> c_int = "pveh_around_test != NULL";
        fn around_ship(player: Address) -> Address = "pveh_around_test(player)";
        fn native_player() -> Address = "pnat_player()";
        fn is_lost(d: *const DeathSlot) -> c_int = "d->lost";
        fn is_dead(s: *const PilotSlot) -> c_int = "s->dead";
        fn vehicle_id(s: *const PilotSlot) -> u64 = "s->runtime";
        fn vehicle_renew(s: *mut PilotSlot, id: u64) =
            "(void)(s->runtime = id, s->reversed = 1, s->renewed = 1, s->seen = 0)";
        fn vehicle_revert(s: *mut PilotSlot, previous: u64) = "(void)(s->runtime = previous, s->seen = 0)";
        fn uncontrolled(ship: Address) = "(void)(pnat_ship = ship, pnat_controller = NULL)";
        fn aboards_add() = "(void)++pveh_aboards";
        fn aboard_set(until: u64) = "(void)(pveh_aboard_until = until)";
        fn lefts_add() = "(void)++pveh_lefts";
        fn vehicle_lost(d: *mut DeathSlot) = "(void)(d->lost = 1, d->ship = 0)";
        fn walk_from(tick: u64) = "(void)(pfoot_state = PFOOT_WALKING, pfoot_transition_tick = tick)";
        // airlock: shared pilot, seat and arrival state, counters and the ownership and room overrides.
        fn air_dead(k: c_uint) -> c_int = "pilot_slots[k - 1].dead";
        fn air_attempt(k: c_uint, tick: u64) = "(void)(pdeath_slots[k - 1].dock_tick = tick, ++pvehk_far)";
        fn air_undock(k: c_uint) -> c_int = "ptele_undock_key(k)";
        fn air_home(k: c_uint) -> u64 = "pdeath_slots[k - 1].home";
        fn air_range(k: c_uint, ranged: c_int, meters: f64) =
            "(void)(pdeath_slots[k - 1].ranged = (unsigned)ranged, pdeath_slots[k - 1].range = meters)";
        fn air_walking(k: c_uint) -> c_int = "pslots[k].walking";
        fn air_lag() -> u64 = "PDEATH_SUIT_LAG";
        fn air_request(k: c_uint, due: u64) =
            "(void)(pdeath_slots[k - 1].out = 1, pdeath_slots[k - 1].suit = 0,
                    pdeath_slots[k - 1].suit_tick = due)";
        fn air_asked(k: c_uint) -> c_uint = "pdeath_slots[k - 1].ask";
        fn air_throw(k: c_uint, ship: u64) =
            "(void)(pdeath_slots[k - 1].out = pdeath_slots[k - 1].ask = 1, pdeath_slots[k - 1].suit = 0,
                    pdeath_slots[k - 1].suit_tick = UINT64_MAX, pdeath_slots[k - 1].home = ship)";
        fn air_throw_due(k: c_uint, due: u64) =
            "(void)(pdeath_slots[k - 1].ask = 2, pdeath_slots[k - 1].suit_tick = due)";
        fn air_firing() -> c_int = "pfire_armed";
        fn air_end_fire(k: c_uint) =
            "(void)((void)pfire_end(&pilot_slots[k - 1], &pfire_slots[k - 1], k),
                    memset(&pfire_slots[k - 1], 0, sizeof(pfire_slots[k - 1])))";
        fn air_renew(k: c_uint, runtime: u64) =
            "(void)(pilot_slots[k - 1].runtime = runtime, pilot_slots[k - 1].reversed = 1,
                    pilot_slots[k - 1].renewed = 1, pilot_slots[k - 1].dead = 0,
                    pilot_slots[k - 1].seen = 0)";
        fn air_resolve(k: c_uint) -> c_int =
            "pilot_resolve(&pilot_slots[k - 1], pdeath_find, pdeath_map, pdeath_player)";
        fn air_frame_off(k: c_uint) =
            "(void)(pstk_slot_frames[k - 1].flight = 0, pstk_slot_frames[k - 1].flight_known = 1)";
        fn air_clear_slot(k: c_uint) =
            "(void)(pilot_slots[k - 1].runtime = 0, pilot_slots[k - 1].object = NULL,
                    pilot_slots[k - 1].found = NULL, pilot_slots[k - 1].agent = NULL,
                    pilot_slots[k - 1].solver = NULL, pilot_slots[k - 1].resolved = 0,
                    pilot_slots[k - 1].player = 0, pilot_slots[k - 1].dead = 0,
                    pilot_slots[k - 1].seen = 0)";
        fn air_seat(k: c_uint) -> c_int = "pslot_seat(k)";
        fn air_seat_room(k: c_uint, room: Address) -> c_int = "pslot_seat_room(k, room)";
        fn given_ship(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn given_let_go(k: c_uint) -> c_int = "pslot_let_go(k)";
        fn aboard_ship(k: c_uint) -> Address = "pslots[k].aboard";
        fn lost_rise(k: c_uint) -> c_int = "pfslot_lost_rise(k)";
        fn foot_why() -> CText = "pfoot_why";
        fn air_seat_why() -> CText = "pslot_why";
        fn air_place(k: c_uint) = "pfbody_place_seat(k)";
        fn air_capturing() -> c_int = "pstk_capturing";
        fn air_active() -> c_int = "pstk_local_active";
        fn air_space() = "(void)pstk_record_event(PSTK_SPACE, 8, 1u)";
        fn air_at_controls(k: c_uint, ship: Address) -> c_int = "pfslot_at_controls(k, ship)";
        fn air_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn air_leaves(k: c_uint) -> Address = "pvehk_leaves(k)";
        fn air_under(component: Address, ship: Address) -> c_int = "uics_under(component, ship)";
        fn air_owner_override() -> c_int = "pvehk_owner_test != NULL";
        fn air_same_owner(ship: Address, suit: Address) -> c_int =
            "uitrade_owner(ship) == uitrade_owner(suit)";
        fn air_owned(ship: Address) -> c_int = "pvehk_owner_test(ship)";
        fn air_aboard_override() -> c_int = "pvehk_aboard_test != NULL";
        fn air_board_target(k: c_uint, room: Address) -> Address = "pvehk_aboard_test(k, room)";
        fn air_ship_from(room: Address) -> Address = "pveh_ship_from(room)";
        fn air_find(id: u64) -> Address = "pdeath_find(pdeath_map, id, 4)";
        fn air_where(k: c_uint, object: &mut u64, room: &mut u64) = "pvehk_where(k, object, room)";
        fn air_control_of(suit: Address, id: &mut u64, cls: &mut c_uint) = "pvehk_control_of(suit, id, cls)";
        fn air_release_body(k: c_uint) -> c_int = "pfbody_release_slot(k)";
        fn air_body_why() -> CText = "pfbody_why";
        fn air_release_seat(k: c_uint) -> c_int = "pslot_release(k)";
        fn air_ship_left(ship: Address) = "hwp_player_left(ship)";
        fn air_due(k: c_uint) -> u64 = "pdeath_slots[k - 1].suit_tick";
        fn air_suit(k: c_uint) -> u64 = "pdeath_slots[k - 1].suit";
        fn air_due_clear(k: c_uint) = "(void)(pdeath_slots[k - 1].suit_tick = 0)";
        fn air_cancel(k: c_uint) = "(void)(pdeath_slots[k - 1].out = 0, pdeath_slots[k - 1].suit = 0)";
        fn air_runtime(k: c_uint) -> u64 = "pslots[k].runtime";
        fn air_lose(k: c_uint) = "pfslot_lose(k)";
        fn air_changed(k: c_uint, object: u64, room: u64) = "pvehk_changed(k, object, room)";
        fn air_control(k: c_uint) = "pvehk_control(k, 1)";
        fn air_outside(k: c_uint, home: u64) =
            "(void)(pdeath_slots[k - 1].home = home, pdeath_slots[k - 1].out = 2)";
        fn air_reset(k: c_uint) =
            "(void)(pdeath_slots[k - 1].ask = pdeath_slots[k - 1].ranged = 0,
                    pdeath_slots[k - 1].dock_tick = 0)";
        fn air_clear_arrival(k: c_uint) =
            "(void)(pdeath_slots[k - 1].arrive = 0, pdeath_slots[k - 1].arrive_room = NULL)";
        fn air_outs_add() = "(void)++pvehk_outs";
        fn air_arrive(k: c_uint) -> c_uint = "pdeath_slots[k - 1].arrive";
        fn air_room(k: c_uint) -> Address = "pdeath_slots[k - 1].arrive_room";
        fn air_else_add() = "(void)InterlockedIncrement64(&pvehk_enters_else)";
        fn air_time(out: &mut f64) -> c_int = "pnat_fn.time(out)";
        fn air_control_left(k: c_uint, id: u64, cls: c_uint) = "pvehk_control_id(k, 0, id, cls)";
        fn air_returned(k: c_uint) =
            "(void)(pdeath_slots[k - 1].out = 0, pdeath_slots[k - 1].home = 0, pdeath_slots[k - 1].suit = 0)";
        fn air_foot_armed() -> c_int = "pfslot_armed";
        fn air_docked(ship: Address) -> c_int = "pfslot_ship_docked(ship)";
        fn air_untaken(on: c_int) = "(void)(pslot_seat_untaken = on)";
        fn air_aboards_add() = "(void)InterlockedIncrement64(&pvehk_aboards)";
        fn air_homes_add() = "(void)++pvehk_homes";
        fn air_cancel_due(k: c_uint) =
            "(void)(pdeath_slots[k - 1].suit_tick = 0, pdeath_slots[k - 1].suit = 0)";
        fn air_abandon(k: c_uint) = "(void)(pdeath_slots[k - 1].out = 0, pdeath_slots[k - 1].home = 0)";
        fn air_board_on() -> c_int = "ptele_board_on()";
        fn air_board(k: c_uint) -> c_int = "ptele_board(k)";
        fn air_dock_tick(k: c_uint) -> u64 = "pdeath_slots[k - 1].dock_tick";
        fn air_has_controller(k: c_uint, suit: Address) -> c_int =
            "pslot_controller_has(suit, 0, pslots[k].controller)";
        fn air_retire(k: c_uint) = "pslot_retire(k)";
        fn air_taken_add() = "(void)++pvehk_taken_in";
        fn slot_respawn_armed_set(on: c_int) = "(void)(pslot_respawn_armed = on, pslot_absent_lost_mask = 0)";
        fn absent_lost_has(k: c_uint) -> c_int = "((pslot_absent_lost_mask >> (k - 1)) & 1u) ? 1 : 0";
        fn absent_lost_drop(k: c_uint) = "(void)(pslot_absent_lost_mask &= ~(1u << (k - 1)))";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PILOT_TICK_MAX = TICK_MAX;
        #[c_define] PDEATH_ALIVE = types::ALIVE;
        #[c_define] PDEATH_DEAD = types::DEAD;
        #[c_define] PDEATH_CREATING = types::CREATING;
        #[c_define = "5u"] PVEHK_SCAN_POSTS = SCAN_POSTS;
        PSUIT_WARES = SUIT_WARES;
        PSUIT_ID = SUIT_ID;
        #[c_define = "30u"] PVEHK_WATCH_TICKS = suit_launch::WATCH_TICKS;
        #[c_define] PVEHK_PUSH = suit_launch::PUSH;
        #[c_define] PVEHK_ENTRY_DELAY = suit_launch::ENTRY_DELAY;
        #[c_define = "0xb0u"] PVEHK_LINEAR_SIZE = x4_needs::motion_size();
        #[c_define = "0x6d"] PVEHK_ZONE_CLASS = x4::data::zone::CLASS_ZONE;
        #[c_define] PSUIT_LAUNCHER = x4::data::weapon::proposed::CLASS_BOMB_LAUNCHER;
        #[c_define = "0x30u"] PVEHK_PLAYER_SOUND_INTERFACE = x4::data::component::SOUND_EMITTER;
        #[c_define = "HZC_CLICK_CALL"] PVEHK_HAZARD_CLICK = MOVE_HAZARD_CLICK_SOUND_CALL.rva;
        #[c_define] PVEHK_HAZARD_SOUND = x4::data::sound::proposed::function::START_14E94F0.rva;
        SPL_SPEAKER = x4::data::player::proposed::function::FIND_SPEAKER.rva;
        #[c_define] PVEHK_EVENT_POST_NOW = x4::data::event_source::function::POST_EVENT.rva;
        PNAT_HIGHWAY = x4::data::player::global::ON_HIGHWAY.rva;
        #[c_define]
        PVEHK_HOLD_RELEASE_FN = x4::data::player_controller::proposed::function::RELEASE_FLIGHT.rva;
        #[c_define] PVEHK_HOLD_TAKE_FN = x4::data::player_controller::proposed::function::TAKE_FLIGHT.rva;
        #[c_define]
        PVEHK_HOLD_AUTHORITY_FN = x4::data::player_controller::proposed::function::AGENT_HAS_AUTHORITY.rva;
        PVIEW_PAGE = entry_sites::PAGE_BYTES;
        #[c_define] PVEHK_FADE_STATE = x4::data::renderer::global::FADE_STATE.rva;
        #[c_define] PVEHK_FADE_RET_EJECT = x4::data::player::proposed::EJECT_FADE_RETURN;
        #[c_define] PVEHK_FADE_RET_ENTER = x4::data::player::proposed::ENTER_SHIP_FADE_RETURN;
        #[c_define] PVEHK_FADE_RET_TELEPORT = x4::data::player::proposed::UPDATE_FADE_RETURN;
        #[c_define] CONV_SET = x4::data::conversation_manager::global::SYSTEM_UP.rva;
        #[c_define] CONV_MANAGER = x4::data::conversation_manager::global::INSTANCE_38F0A60.rva;
        #[c_define] CONV_CANCEL = x4::data::conversation_manager::proposed::function::CANCEL.rva;
        #[c_define] PVEHK_ZONE_POINTER = x4::data::universe::global::PLAYER_CONTROLLER_ENVIRONMENT_ZONE.rva;
        #[c_define = "0xfa7330u"] PVEHK_FADE = entry_sites::FADE.rva;
        #[c_define = "0x120u"] PVEHK_FADE_STUB = entry_sites::FADE.stub;
        #[c_define = "0x140u"] PVEHK_FADE_TRAMPOLINE = entry_sites::FADE.trampoline;
        #[c_define = "0x8c82f0u"] PVEHK_MENU = entry_sites::MENU.rva;
        #[c_define = "0x940u"] PVEHK_MENU_STUB = entry_sites::MENU.stub;
        #[c_define = "0x960u"] PVEHK_MENU_TRAMPOLINE = entry_sites::MENU.trampoline;
        #[c_define = "0xd9b250u"] PVEHK_ZONE = entry_sites::ZONE.rva;
        #[c_define = "0x1c0u"] PVEHK_ZONE_STUB = entry_sites::ZONE.stub;
        #[c_define = "0x1e0u"] PVEHK_ZONE_TRAMPOLINE = entry_sites::ZONE.trampoline;
        #[c_define = "0x71cf10u"] PVEHK_SCAN = entry_sites::SCAN.rva;
        #[c_define = "0x2c0u"] PVEHK_SCAN_STUB = entry_sites::SCAN.stub;
        #[c_define = "0x2e0u"] PVEHK_SCAN_TRAMPOLINE = entry_sites::SCAN.trampoline;
        #[c_define = "5u"] PVEHK_NOW_KINDS = kinds::KINDS;
        #[c_define = "0x2ba90e8u"] PVEHK_FWD_ANSWER_EVENT = x4_needs::FWD_ANSWER_EVENT;
        #[c_define] PVEHK_NOW_PIN = x4::data::event_source::function::POST_EVENT.rva;
        #[c_define] PVEHK_NOW_SITE = x4::data::event_source::site::POST_EVENT_IMMEDIATE_CALL.rva;
        #[c_define] PVEHK_NOW_QUEUE = x4::data::event_system::function::RECORD_FOR_OBSERVERS.rva;
        #[c_define] PVEHK_OBJCOND_CHECK = x4::data::object_event_condition::function::CHECK.rva;
        #[c_define] PVEHK_OBJCOND_VT = x4::data::object_event_condition::global::VTABLE.rva;
        #[c_define = "3u"] PVEHK_OBJCOND_SLOT = x4::data::object_event_condition::slot::CHECK_VSLOT.0;
        #[c_define] PVEHK_VALUE_COMPONENT = x4::data::value::TYPE_COMPONENT;
        #[c_define] PVEHK_EVENT_OBJECT = x4::data::changed_object_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_ROOM = x4::data::changed_room_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_SIZE = x4::data::changed_object_event::proposed::SIZE;
        #[c_define] PVEHK_EVENT_TELEPORT = x4::data::teleport_successful_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_TELEPORT_SIZE = x4::data::teleport_successful_event::proposed::SIZE;
        #[c_define] PVEHK_EVENT_CONTROL_ON = x4::data::control_started_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_CONTROL_OFF = x4::data::control_stopped_event::global::VTABLE.rva;
        #[c_define = "(0x11d0u / 8u)"] PVEHK_EVENT_CLASS_SLOT = x4::data::component::slot::CLASS_ID_VSLOT.0;
        #[c_define] PVEHK_EVENT_ALLOCATE = x4::data::memory::function::ALLOCATE.rva;
        #[c_define] PVEHK_EVENT_POST = x4::data::event_source::function::POST_EVENT_DEFERRED.rva;
        #[c_define] PVEHK_FWD_LOOKUP = x4::data::event_source::function::GET_LISTENERS_FOR_TYPE.rva;
        #[c_define] PVEHK_DUE_SITE = x4::data::event_system::site::PROCESS_DUE_EVENTS_LOOKUP_CALL.rva;
        #[c_define = "0xd3u"] PDEATH_LIFECYCLE = x4::data::component::LIFECYCLE;
        #[c_define = "0xc0u"] PVEHK_CONNECTIONS = x4::data::component::CONNECTIONS;
        #[c_define] PVEHK_CONNECTION_SLOT = x4::data::space_suit::proposed::SPACESUIT_DOCK_CONNECTION;
        #[c_define] PVEHK_CONNECTION_FIND = x4::data::component::proposed::function::CONNECTIONS_FIND.rva;
        #[c_define] PVEHK_CONNECTION_FLAGS = x4::data::component::global::CONNECTION_FIND_FLAGS.rva;
        #[c_define] PVEHK_CONNECTION_FILTER = x4::data::component::global::CONNECTION_FIND_FILTER.rva;
        #[c_define = "0x6f"] PVEHK_ENTRY_CLASS = x4::data::component::proposed::CLASS_CONTAINER;
        #[c_define] PVEHK_ENTER = x4::data::player::proposed::function::ENTER_SHIP_FROM_SUIT.rva;
        #[c_define] PVEHK_DOCKED = x4::data::ship::proposed::function::DOCK.rva;
        #[c_define] PVEHK_ARRIVED = x4::data::ship::proposed::function::DOCK_ARRIVED.rva;
        #[c_define] PVEHK_DOCK_STEP = x4::data::player::proposed::function::DOCK_STEP.rva;
        #[c_define = "0x368u"] PVEHK_DOCK_STATE = x4::data::docking_bay::STATE;
        PNAT_FLIGHT = x4::data::player_controller::global::INPUT_FLIGHT_CONTROL.rva;
        #[c_define] PVEHK_EVENT_SECTOR = x4::data::changed_sector_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_ZONE = x4::data::changed_zone_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_CLUSTER = x4::data::changed_cluster_event::global::VTABLE.rva;
        #[c_define] PVEHK_PLACE_OBJECT_CLASS = x4::data::class_id::proposed::OBJECT;
        #[c_define = "(0x11e8u / 8u)"] PVEHK_PLACE_IS_CLASS = x4::data::component::slot::IS_CLASS.0;
        #[c_define = "16u"] PVEHK_PLACE_UP = place::UP;
        #[c_define = "8u"] PVEHK_PLACE_SITES = place_sites::SITES;
        #[c_define] PVEHK_FWD_LISTENS = x4::data::event_source::function::IS_LISTENER_REGISTERED.rva;
        #[c_define = "512u"] PVEHK_FWD_MAX = forward_calls::MAX;
        #[c_define] PVEHK_FWD_UI_EVENT = x4::data::ui_triggered_event::global::VTABLE.rva;
        #[c_define] PVEHK_FWD_OWNED_ATTACK_EVENT =
            x4::data::player_owned_object_attacked_object_event::global::VTABLE.rva;
        #[c_define = "0x18u"] PVEHK_CUE_EVENT = x4::data::md_cue::proposed::EVENT;
        SCRIPT_RNG_CUE_VT = x4::data::cue::global::VTABLE.rva;
        #[c_define] PVEHK_DID_KILL = notices::KILL;
        #[c_define] PVEHK_DID_LEAK = notices::LEAK;
        #[c_define] PVEHK_DID_POWERUP = notices::POWERUP;
        #[c_define] PVEHK_DID_AMMO = notices::AMMO;
        #[c_define] PVEHK_DID_DEFUSED = notices::DEFUSED;
        #[c_define] PVEHK_DID_REPAIRED = notices::REPAIRED;
        #[c_define] PVEHK_DID_SITES = notices::SITES;
        #[c_define = "0x9cfc70u"]
        PVEHK_REPAIRED_CTOR = x4::data::destructible_repaired_event::proposed::rva::CONSTRUCT;
        #[c_define] PVEHK_KILL_ASK = x4::data::player::proposed::function::CONTROLLED_OBJECT.rva;
        #[c_define] PVEHK_EVENT_KILLED = x4::data::killed_component_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_LEAK = x4::data::signal_leak_repaired_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_POWERUP = x4::data::collected_power_up_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_AMMO = x4::data::collected_ammo_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_REPAIRED = x4::data::destructible_repaired_event::global::VTABLE.rva;
        #[c_define] PVEHK_EVENT_DEFUSED = x4::data::bomb_defused_event::global::VTABLE.rva;
        PDEATH_HULL_EPSILON = x4_needs::hull_epsilon();
        PDEATH_HULL = x4::data::component::proposed::HULL;
        #[c_define = "(0x1548u / 8u)"] PDEATH_KILL_SLOT = x4::data::component::slot::KILL.0;
        #[c_define] PDEATH_KILL_REMOVED = x4::data::component::proposed::KILL_METHOD_REMOVED;
        #[c_define = "15u"] PDEATH_SEAT_LAG = dying::SEAT_LAG;
        #[c_define = "5u"] PDEATH_SUIT_LAG = dying::SUIT_LAG;
        #[c_define = "1200u"] PDEATH_ARRIVE_WAIT = respawn::ARRIVE_WAIT;
        #[c_define = "4"] PDEATH_SUIT_STAY = dying::SUIT_STAY;
        #[c_define = "1800u"] PVEH_WINDOW = vehicle1::WINDOW;
        #[c_define] PVEH_SUIT_VTABLE = x4::data::space_suit::global::SPACESUIT_VTABLE.rva;
        #[c_define = "0x70"] PVEH_SHIP_CLASS = x4::data::component::proposed::CLASS_SHIP;
        PSTK_STATE = respawn::STATE;
        PSTK_RANGE = respawn::RANGE;
        #[c_define = "900u"] PVEHK_DOCK_WINDOW = airlock_pass::DOCK_WINDOW;
        PFOOT_GET_UP = x4::data::input::proposed::ACTION_GET_UP;
        #[c_define = "163u"] PDEATH_STOP_REASON = numbers::PDEATH_STOP_REASON;
        #[c_define] PDEATH_GAME_OVER = x4::data::game::proposed::function::OVER.rva;
        #[c_define] PDEATH_GAME_OVER_CALL = x4::data::player::proposed::site::KILLED_GAME_OVER_CALL.rva;
        #[c_define] PDEATH_STUB = numbers::PDEATH_STUB;
        #[c_define = "9u"] PDEATH_PLAYER_KILLED_SLOT = numbers::PDEATH_PLAYER_KILLED_SLOT;
        #[c_define] PVEHK_HOME_RANGE = numbers::PVEHK_HOME_RANGE;
        #[c_define] PVEHK_BAR_SHOW_FN = x4::data::hud::proposed::function::AUTOPILOT_ON.rva;
        #[c_define] PVEHK_BAR_SHOW_FN_SIZE = numbers::PVEHK_BAR_SHOW_FN_SIZE;
        #[c_define] PVEHK_BAR_HIDE_FN = x4::data::hud::proposed::function::AUTOPILOT_OFF.rva;
        #[c_define] PVEHK_BAR_HIDE_FN_SIZE = numbers::PVEHK_BAR_HIDE_FN_SIZE;
        #[c_define] PVEHK_BAR_SHOW = x4::data::hud::proposed::site::AUTOPILOT_ON_BAR_SITE.rva;
        #[c_define] PVEHK_BAR_HIDE = x4::data::hud::proposed::site::AUTOPILOT_OFF_BAR_SITE.rva;
        #[c_define] PVEHK_BAR_CALL = numbers::PVEHK_BAR_CALL;
        #[c_define] PVEHK_BAR_PAST = x4::data::hud::proposed::BAR_SITE_PAST_OFFSET;
        #[c_define] PVEHK_BAR_SHOW_STUB = numbers::PVEHK_BAR_SHOW_STUB;
        #[c_define] PVEHK_BAR_HIDE_STUB = numbers::PVEHK_BAR_HIDE_STUB;
        #[c_define] PVEHK_HOLD_RELEASE = x4::data::hud::proposed::site::AUTOPILOT_ON_RELEASE_CALL.rva;
        #[c_define] PVEHK_HOLD_STOP = x4::data::hud::proposed::site::AUTOPILOT_OFF_TAKE_SEQUENCE.rva;
        #[c_define] PVEHK_HOLD_TAKE_CALL = x4::data::hud::proposed::TAKE_CALL_OFFSET;
        #[c_define] PVEHK_HOLD_STOP_PAST = x4::data::hud::proposed::TAKE_PAST_OFFSET;
        #[c_define] PVEHK_HOLD_RELEASE_STUB = numbers::PVEHK_HOLD_RELEASE_STUB;
        #[c_define] PVEHK_HOLD_TAKE_STUB = numbers::PVEHK_HOLD_TAKE_STUB;
        #[c_define]
        PVEHK_COMPUTER_HAZARD = x4::data::player::site::MOVE_POST_ENTERING_ATMOSPHERE_SIGNAL_EVENT_LOAD.rva;
        #[c_define] PVEHK_COMPUTER_HAZARD_RESUME = x4::data::player::proposed::HAZARD_SIGNAL_POST_CALL;
        #[c_define] PVEHK_COMPUTER_HAZARD_NAME = numbers::PVEHK_COMPUTER_HAZARD_NAME;
        #[c_define] PVEHK_COMPUTER_ATMOSPHERE = x4::data::player::site::ATMOSPHERE_SIGNAL_POST_CALL.rva;
        #[c_define]
        PVEHK_COMPUTER_ATMOSPHERE_PIN = x4::data::player::proposed::pin::ATMOSPHERE_SIGNAL_BLOCK.rva;
        #[c_define] PVEHK_COMPUTER_ATMOSPHERE_PIN_SIZE = numbers::PVEHK_COMPUTER_ATMOSPHERE_PIN_SIZE;
        #[c_define] PVEHK_COMPUTER_ATMOSPHERE_NAME = numbers::PVEHK_COMPUTER_ATMOSPHERE_NAME;
        #[c_define] PVEHK_COMPUTER_HAZARD_STUB = numbers::PVEHK_COMPUTER_HAZARD_STUB;
        #[c_define] PVEHK_COMPUTER_ATMOSPHERE_STUB = numbers::PVEHK_COMPUTER_ATMOSPHERE_STUB;
        #[c_define] PVEHK_HAZARD_SOUND_SIZE = numbers::PVEHK_HAZARD_SOUND_SIZE;
        #[c_define] PVEHK_HAZARD_CLICK_STUB = numbers::PVEHK_HAZARD_CLICK_STUB;
        #[c_define]
        PVEHK_COMPUTER_ENGAGED = x4::data::autopilot::proposed::site::START_ENGAGED_SIGNAL_LOAD.rva;
        #[c_define] PVEHK_COMPUTER_ENGAGED_RESUME = x4::data::autopilot::proposed::START_ENGAGED_POST_CALL;
        #[c_define] PVEHK_COMPUTER_ENGAGED_PIN = x4::data::autopilot::proposed::pin::START_BLOCK.rva;
        #[c_define] PVEHK_COMPUTER_ENGAGED_PIN_SIZE = numbers::PVEHK_COMPUTER_ENGAGED_PIN_SIZE;
        #[c_define] PVEHK_COMPUTER_DISENGAGED = x4::data::autopilot::site::STOP_DISENGAGED_POST_CALL.rva;
        #[c_define] PVEHK_COMPUTER_DISENGAGED_PIN = x4::data::autopilot::proposed::pin::STOP_BLOCK.rva;
        #[c_define] PVEHK_COMPUTER_DISENGAGED_PIN_SIZE = numbers::PVEHK_COMPUTER_DISENGAGED_PIN_SIZE;
        #[c_define] PVEHK_COMPUTER_ENGAGED_STUB = numbers::PVEHK_COMPUTER_ENGAGED_STUB;
        #[c_define] PVEHK_COMPUTER_DISENGAGED_STUB = numbers::PVEHK_COMPUTER_DISENGAGED_STUB;
        #[c_define] PVEHK_DUE_PIN = numbers::PVEHK_DUE_PIN;
        #[c_define] PVEHK_DUE_PIN_SIZE = numbers::PVEHK_DUE_PIN_SIZE;
        #[c_define] PVEHK_DUE_STUB = numbers::PVEHK_DUE_STUB;
        #[c_define] PVEHK_FADE_SIZE = numbers::PVEHK_FADE_SIZE;
        #[c_define] CONV_CANCEL_SIZE = numbers::CONV_CANCEL_SIZE;
        #[c_define] PVEHK_MENU_SIZE = numbers::PVEHK_MENU_SIZE;
        #[c_define] PVEHK_ZONE_SIZE = numbers::PVEHK_ZONE_SIZE;
        #[c_define] PVEHK_NOW_STUB = numbers::PVEHK_NOW_STUB;
        #[c_define] PVEHK_NOW_PIN_SIZE = x4::data::event_source::proposed::POST_EVENT_SIZE;
        #[c_define] PVEHK_OBJCOND_CHECK_SIZE = numbers::PVEHK_OBJCOND_CHECK_SIZE;
        #[c_define] PVEHK_EVENT_POST_NOW_SIZE = x4::data::event_source::proposed::POST_EVENT_SIZE;
        #[c_define] PVEHK_EVENT_BUILD = numbers::PVEHK_EVENT_BUILD;
        #[c_define] PVEHK_EVENT_BUILD_SIZE = numbers::PVEHK_EVENT_BUILD_SIZE;
        #[c_define] PVEHK_EVENT_POST_SIZE = x4::data::event_source::proposed::POST_EVENT_DEFERRED_SIZE;
        #[c_define] PVEHK_KILL_ASK_SIZE = numbers::PVEHK_KILL_ASK_SIZE;
        #[c_define] PVEHK_REPAIRED_CTOR_SIZE = numbers::PVEHK_REPAIRED_CTOR_SIZE;
        #[c_define] PSUIT_FILTER_VTABLE = numbers::PSUIT_FILTER_VTABLE;
        #[c_define] PVEHK_PLACE_PIN = x4::data::object::proposed::pin::SET_PARENT_POSTS_BLOCK.rva;
        #[c_define] PVEHK_PLACE_PIN_SIZE = numbers::PVEHK_PLACE_PIN_SIZE;
        #[c_define] PVEHK_PLACE_STUB = numbers::PVEHK_PLACE_STUB;
        #[c_define] PVEHK_SCAN_SIZE = numbers::PVEHK_SCAN_SIZE;
        #[c_define] PVEHK_SCAN_BODY = numbers::PVEHK_SCAN_BODY;
        #[c_define] PVEHK_SCAN_BODY_SIZE = numbers::PVEHK_SCAN_BODY_SIZE;
        #[c_define] PVEHK_SCAN_POST_STUB = numbers::PVEHK_SCAN_POST_STUB;
        #[c_define] PVEHK_SCAN_VIEW_SITE = numbers::PVEHK_SCAN_VIEW_SITE;
        #[c_define] PVEHK_SCAN_VIEW_PROJECT = numbers::PVEHK_SCAN_VIEW_PROJECT;
        #[c_define] PVEHK_SCAN_VIEW_STUB = numbers::PVEHK_SCAN_VIEW_STUB;
        #[c_define] PVEHK_FWD_LOOKUP_SIZE = x4::data::event_source::proposed::GET_LISTENERS_FOR_TYPE_SIZE;
        #[c_define] PVEHK_FWD_LISTENS_SIZE = numbers::PVEHK_FWD_LISTENS_SIZE;
        #[c_define] PVEHK_ENTER_SIZE = numbers::PVEHK_ENTER_SIZE;
        #[c_define] PVEHK_ENTER_SITE_KEY = x4::data::player::proposed::site::DOCK_CORE_SUIT_ENTER_CALL.rva;
        #[c_define] PVEHK_ENTER_SITE_FRAME = x4::data::player::proposed::site::DOCK_STEP_SUIT_ENTER_CALL.rva;
        #[c_define] PVEHK_ENTER_STUB = numbers::PVEHK_ENTER_STUB;
        #[c_define = "295u"] PVEHK_CONNECTION_FIND_SIZE = numbers::PVEHK_CONNECTION_FIND_SIZE;
        #[c_define] PVEHK_DOCKED_SIZE = numbers::PVEHK_DOCKED_SIZE;
        #[c_define] PVEHK_ARRIVED_SIZE = numbers::PVEHK_ARRIVED_SIZE;
        #[c_define] PVEHK_DOCK_STEP_HEAD = numbers::PVEHK_DOCK_STEP_HEAD;
        #[c_define] PVEHK_DOCK_GATE = x4::data::player::proposed::MOVE_FLIGHT_CONTROL_TEST;
        #[c_define] PVEHK_DOCK_GATE_SIZE = numbers::PVEHK_DOCK_GATE_SIZE;
        #[c_define] PVEHK_WEAPONS_PRIMARY = numbers::PVEHK_WEAPONS_PRIMARY;
        #[c_define] PVEHK_WEAPONS_SECONDARY = numbers::PVEHK_WEAPONS_SECONDARY;
        #[c_define] PVEHK_ACTIVE_PRIMARY = numbers::PVEHK_ACTIVE_PRIMARY;
        #[c_define] PVEHK_ACTIVE_SECONDARY = numbers::PVEHK_ACTIVE_SECONDARY;
        #[c_define] PVEHK_DESCRIPTION_VTABLE = numbers::PVEHK_DESCRIPTION_VTABLE;
        #[c_define] PVEHK_PLACE = x4::data::ship::proposed::function::EJECT_PLACE.rva;
        #[c_define] PVEHK_VELOCITY = x4::data::component::proposed::function::VELOCITY.rva;
        #[c_define] PVEHK_LINEAR = x4::data::linear_velocity_controller::proposed::function::CONSTRUCT.rva;
        #[c_define] PVEHK_ALLOCATE = x4::data::memory::function::ALLOCATE.rva;
        #[c_define = "829u"] PVEHK_SET_MOVEMENT = numbers::PVEHK_SET_MOVEMENT;
        #[c_define] PVEHK_MOVEMENT = numbers::PVEHK_MOVEMENT;
        #[c_define] PSUIT_INVENTORY = numbers::PSUIT_INVENTORY;
        #[c_define] PSUIT_CHARACTER = numbers::PSUIT_CHARACTER;
        #[c_define] PSUIT_BOMB_CHOSEN = numbers::PSUIT_BOMB_CHOSEN;
        #[c_define] PSUIT_MACRO_WARE = numbers::PSUIT_MACRO_WARE;
        #[c_define] PSUIT_EMPTY_MACRO = numbers::PSUIT_EMPTY_MACRO;
        #[c_define] PSUIT_COMPONENTS = numbers::PSUIT_COMPONENTS;
        #[c_define] PSUIT_WARE_ID = numbers::PSUIT_WARE_ID;
        #[c_define] PSUIT_MACRO_ID = numbers::PSUIT_MACRO_ID;
        #[c_define = "572u"] PSUIT_IS_CLASS = numbers::PSUIT_IS_CLASS;
        #[c_define] PSUIT_FILTER_TEST = numbers::PSUIT_FILTER_TEST;
    }
    strings {
        #[c_define] PVEHK_BAR_SHOW_FN_SHA = numbers::PVEHK_BAR_SHOW_FN_SHA;
        #[c_define] PVEHK_BAR_HIDE_FN_SHA = numbers::PVEHK_BAR_HIDE_FN_SHA;
        #[c_define] PVEHK_COMPUTER_ATMOSPHERE_SHA = numbers::PVEHK_COMPUTER_ATMOSPHERE_SHA;
        #[c_define] PVEHK_HAZARD_SOUND_SHA = numbers::PVEHK_HAZARD_SOUND_SHA;
        #[c_define] PVEHK_COMPUTER_ENGAGED_SHA = numbers::PVEHK_COMPUTER_ENGAGED_SHA;
        #[c_define] PVEHK_COMPUTER_DISENGAGED_SHA = numbers::PVEHK_COMPUTER_DISENGAGED_SHA;
        #[c_define] PVEHK_DUE_PIN_SHA = numbers::PVEHK_DUE_PIN_SHA;
        #[c_define] PVEHK_FADE_SHA = numbers::PVEHK_FADE_SHA;
        #[c_define] CONV_CANCEL_SHA = numbers::CONV_CANCEL_SHA;
        #[c_define] PVEHK_MENU_SHA = numbers::PVEHK_MENU_SHA;
        #[c_define] PVEHK_ZONE_SHA = numbers::PVEHK_ZONE_SHA;
        #[c_define] PVEHK_NOW_PIN_SHA = numbers::PVEHK_NOW_PIN_SHA;
        #[c_define] PVEHK_OBJCOND_CHECK_SHA = numbers::PVEHK_OBJCOND_CHECK_SHA;
        #[c_define] PVEHK_EVENT_POST_NOW_SHA = numbers::PVEHK_EVENT_POST_NOW_SHA;
        #[c_define] PVEHK_EVENT_BUILD_SHA = numbers::PVEHK_EVENT_BUILD_SHA;
        #[c_define] PVEHK_EVENT_POST_SHA = numbers::PVEHK_EVENT_POST_SHA;
        #[c_define] PVEHK_KILL_ASK_SHA = numbers::PVEHK_KILL_ASK_SHA;
        #[c_define] PVEHK_REPAIRED_CTOR_SHA = numbers::PVEHK_REPAIRED_CTOR_SHA;
        #[c_define] PVEHK_PLACE_PIN_SHA = numbers::PVEHK_PLACE_PIN_SHA;
        #[c_define] PVEHK_SCAN_SHA = numbers::PVEHK_SCAN_SHA;
        #[c_define] PVEHK_SCAN_BODY_SHA = numbers::PVEHK_SCAN_BODY_SHA;
        #[c_define] PVEHK_FWD_LOOKUP_SHA = numbers::PVEHK_FWD_LOOKUP_SHA;
        #[c_define] PVEHK_FWD_LISTENS_SHA = numbers::PVEHK_FWD_LISTENS_SHA;
        #[c_define] PVEHK_ENTER_SHA = numbers::PVEHK_ENTER_SHA;
        #[c_define] PVEHK_CONNECTION_FIND_SHA = numbers::PVEHK_CONNECTION_FIND_SHA;
        #[c_define] PVEHK_DOCKED_SHA = numbers::PVEHK_DOCKED_SHA;
        #[c_define] PVEHK_ARRIVED_SHA = numbers::PVEHK_ARRIVED_SHA;
        #[c_define] PVEHK_DOCK_STEP_SHA = numbers::PVEHK_DOCK_STEP_SHA;
        #[c_define] PVEHK_DOCK_GATE_SHA = numbers::PVEHK_DOCK_GATE_SHA;
    }
    layouts {
        // C sees the pointers as its twin spells them (void * for X4's objects): the tests' fakes fit both builds.
        #[c_typedef] type pvehk_functions = KitFunctions {
            install: install as Option<extern "C" fn(Opaque, *mut Opaque, Opaque)>,
            group: group as Option<extern "C" fn(Opaque, Opaque, c_uint, c_uchar)>,
            activate: activate as Option<extern "C" fn(Opaque, c_uint, c_uchar)>,
            macro_data: macro_data as Option<extern "C" fn(Opaque) -> Address>,
            description_end: description_end as Option<extern "C" fn(Opaque)>
        };
        #[c_typedef] type pvehk_launch_fns = LaunchFunctions {
            place: place as Option<extern "C" fn(Opaque, *mut f32, *mut f32, f32, Opaque, f64)>,
            velocity: velocity as Option<extern "C" fn(Opaque, *mut f32, f64, Opaque, c_uchar, c_uchar, Opaque)>,
            linear: linear as Option<extern "C" fn(Opaque, *const f32, *const f32, f64, c_int) -> Opaque>,
            allocate: allocate as Option<extern "C" fn(usize, uintptr_t, uintptr_t, uintptr_t, c_uint) -> Opaque>
        };
        #[c_typedef] type pvehk_exit_state = ExitState {
            path_of: path_of as Option<extern "C" fn(*mut u8, c_uchar) -> *mut u8>,
            assist: assist as Option<extern "C" fn(*mut u8, c_uchar)>,
            reference: reference as Option<extern "C" fn(*mut u8, u64)>,
            filter: filter as Option<extern "C" fn(*mut u8, *const u32, c_uchar, c_uchar, u64, c_uchar, c_uchar,
                c_uchar, c_uchar, c_uchar, c_uchar, c_uchar, c_uchar, c_uchar, u64) -> *mut u8>,
            first: first as Option<extern "C" fn(*mut u8, *mut *mut u8, *mut u8)>,
            admit: admit as Option<extern "C" fn(*mut u8, *mut u8)>,
            open: open as Option<extern "C" fn(*mut u8)>,
            hatch_class: hatch_class as *const u32, counts: counts
        };
        #[c_typedef] type psuit_functions = SuitFunctions {
            character: character as Option<extern "C" fn(Opaque) -> Opaque>,
            suit_macro: suit_macro as Option<extern "C" fn(Opaque) -> Opaque>,
            built_in: built_in as Option<extern "C" fn(Opaque, c_uchar) -> *mut Opaque>,
            component: component as Option<extern "C" fn(Opaque) -> Address>,
            fill: fill as Option<extern "C" fn(Opaque, *mut SuitMap, Opaque, c_uchar)>,
            tag_filter: tag_filter as Option<extern "C" fn(u32, c_uchar) -> Opaque>,
            ammo: ammo as Option<extern "C" fn(Opaque, *mut SuitMap, Opaque) -> Opaque>,
            first: first as Option<extern "C" fn(Opaque, Opaque, Opaque, *const c_uchar) -> Opaque>,
            next: next as Option<extern "C" fn(Opaque)>,
            release: release as Option<extern "C" fn(Opaque, usize, c_uint)>,
            filter: filter as Opaque, bomb_tag: bomb_tag as *const u32, empty: empty as *mut Address,
            mask: mask as *const c_uchar
        };
        #[c_typedef] type pvehk_watch_slot = WatchRow {
            suit: suit, id: id, until: until, movement: movement
        };
        #[c_typedef] type pdeath_cause_t = CauseRecord {
            tick: tick, ship: ship, killer: killer, method: method, count: count
        };
        #[c_typedef] type pdeath_slot = DeathSlot {
            state: state, deaths: deaths, respawns: respawns, dead_tick: dead_tick, create_tick: create_tick,
            seat_tick: seat_tick, ship: ship, suit_tick: suit_tick, suit: suit, in_suit: in_suit, lost: lost,
            losses: losses, out: out, home: home, ask: ask, ranged: ranged, range: range,
            dock_tick: dock_tick,
            arrive: arrive, arrive_room: arrive_room, stays: stays, gone: gone,
            suit_die_tick: suit_die_tick, no_stay: no_stay, suit_die_method: suit_die_method,
            suit_die_fast: suit_die_fast
        };
        #[c_typedef] type pvehk_did_site = DidSite {
            site: site, target: target, block: block, stub: stub, vtable: vtable, size: size, sha: sha,
            installed: installed, patched: patched, told: told, seen: seen
        };
        #[c_typedef] type psuit_map = SuitMap { storage: storage, capacity: capacity, count: count };
        #[c_typedef] type psuit_ware = SuitWare { ware: ware as *const c_void, count: count, id: id };
        #[c_typedef] type psuit_list = SuitList { n: n, why: why, r#macro: r#macro, w: w };
    }
    c_includes {
        "players/slots/pilot_death/c_kept_pins_cause.h";
        "players/slots/pilot_death/c_kept_suit_entry.h";
        "players/slots/pilot_death/c_kept_entry_hooks.h";
        "players/slots/pilot_death/c_kept_md_events.h";
        "players/slots/pilot_death/c_kept_shared_listeners.h";
        "players/slots/pilot_death/c_kept_deliver_seat.h";
        "players/slots/pilot_death/c_kept_notices.h";
        "players/slots/pilot_death/c_kept_scan.h";
        "players/slots/pilot_death/c_kept_autopilot_bar.h";
        "players/slots/pilot_death/c_kept_computer.h";
        "players/slots/pilot_death/c_kept_place.h";
        "players/slots/pilot_death/c_kept_kinds.h";
        "players/slots/pilot_death/c_kept_guard.h";
        "players/slots/pilot_death/c_kept_dying.h";
        "players/slots/pilot_death/c_kept_vehicle1.h";
        "players/slots/pilot_death/c_kept_suit_kit_launch.h";
        "players/slots/pilot_death/c_kept_airlock.h";
    }
    opaque {
        type pilot_slot = PilotSlot;
        type pstk_event = StockEvent;
    }
}
