//! What the C unit sees of local audio while C code still reads it (tools/dev/rust_shell.py): the state under its
//! C names (the kept arm writes the page and the sites), the two collect hooks X4 calls, the kept C parts (the
//! call pin, the music entry with its return address, the arm), X4's functions through C's table laud_fn, and the
//! neighbours: pilot_slots (the slots), pilot_stock_view (the scope, the CAS), pilot_present (its scope).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row};
use x4::data::{
    collectable, component, component_checker, r#macro, macro_data, music_system, player, sound,
    sound_manager,
};
use x4::{Address, CText, image};

use super::alerts;
use super::state::STATE;
use super::types::{MODE_SPACE, MUSIC_EMPTY, WALK_DEPTH};
use super::{
    collect_sound_apply, collect_sound_filter, hook_restore, hook_verify, lua_export, music_filter,
    pins_verify, space_music_apply, space_music_find, status_write,
};

/// X4's music call (state, mode, &FNV id) (C: laud_music_fn).
pub type MusicFn = extern "C" fn(*mut c_void, u32, *const u64);
/// X4's sound start, fifteen arguments (C: laud_sound_fn).
pub type SoundFn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    *mut c_void,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
    u64,
) -> u64;
/// A drop's take (drop, collector) (C: laud_take_fn).
pub type TakeFn = extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
/// X4's player's controlled ship (unused, &out) (C: laud_out_fn).
pub type OutFn = extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut *mut c_void;
/// IsClass (object, class id) (C: laud_class_fn).
pub type ClassFn = extern "C" fn(*const c_void, u32) -> u8;
/// The has-music checker's test (checker, object) (C: laud_filter_fn).
pub type FilterFn = extern "C" fn(*const c_void, *const c_void) -> u8;
/// A macro's data (macro) (C: laud_data_fn).
pub type DataFn = extern "C" fn(*const c_void) -> *const u8;
/// A test's frame-thread answer (C: laud_thread_test).
pub type ThreadTestFn = extern "C" fn() -> c_uint;

/// The player slots (pilot_slots' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;
/// IsClass's byte offset in a component's vtable (C: LAUD_IS_CLASS).
pub const IS_CLASS_OFFSET: usize = component::slot::IS_CLASS.offset();
/// The take's byte offset in a drop's vtable (C: LAUD_TAKE_SLOT).
pub const TAKE_OFFSET: usize = collectable::slot::TAKE.offset();
/// The music call's Player sites (their return addresses), C's order (laud_player_sites): the call is about the
/// player X4 moves there.
pub const PLAYER_SITES: [u32; 11] = [
    player::proposed::HANDLE_EVENT_SPACE_MUSIC_RETURN_SITE,
    player::proposed::FIGHT_MUSIC_START_RETURN_SITE,
    player::proposed::COMBAT_MUSIC_STEP_RETURN_SITE,
    player::proposed::FIGHT_MUSIC_END_RETURN_SITE,
    player::proposed::CHECK_COMBAT_MUSIC_RETURN_SITE,
    player::proposed::CHECK_COMBAT_MUSIC_SECOND_RETURN_SITE,
    player::proposed::MOVE_AMBIENCE_RETURN_SITE,
    player::proposed::MOVE_AMBIENCE_SECOND_RETURN_SITE,
    player::proposed::MOVE_COMBAT_EDGE_RETURN_SITE,
    player::proposed::MOVE_INTERIOR_EDGE_RETURN_SITE,
    player::proposed::INTERIOR_RESET_MUSIC_RETURN_SITE,
];

/// C's laud_fns: X4's functions and objects this module uses (the pins fill them; C tests fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// The music call (replaced by the trampoline once armed: laud_music_original).
    pub music: Option<MusicFn>,
    /// The sound start.
    pub sound: Option<SoundFn>,
    /// X4's player's controlled ship.
    pub player_ship: Option<OutFn>,
    /// IsClass; None: read from each object's vtable.
    pub is_class: Option<ClassFn>,
    /// The has-music test; None: read from the checker's vtable.
    pub has_music: Option<FilterFn>,
    /// A macro's data.
    pub space_data: Option<DataFn>,
    /// The has-music checker object.
    pub filter: Address,
    /// Where the music state's pointer is.
    pub music_state: Address,
    /// Where the sound manager's pointer is.
    pub sound_manager: Address,
    /// The collect sound's stock third argument (no emitter).
    pub sound_none: Address,
}

impl Functions {
    /// No functions (before the pins).
    pub const NONE: Self = Self {
        music: None,
        sound: None,
        player_ship: None,
        is_class: None,
        has_music: None,
        space_data: None,
        filter: Address::new(0),
        music_state: Address::new(0),
        sound_manager: Address::new(0),
        sound_none: Address::new(0),
    };

    /// The running image's functions and objects (C: laud_pins' X4P casts); IsClass and the test per object; the
    /// sound start is filled by C (fifteen arguments: functions_fill).
    pub fn from_image() -> Self {
        Self {
            music: Some(music_system::proposed::function::COMMAND.as_c_fn()),
            sound: None,
            player_ship: Some(player::proposed::function::CONTROLLED_OBJECT.as_c_fn()),
            is_class: None,
            has_music: None,
            space_data: Some(r#macro::proposed::function::DATA.as_c_fn()),
            filter: image::address(component_checker::global::HAS_MUSIC.rva),
            music_state: image::address(music_system::global::STATE.rva),
            sound_manager: image::address(sound_manager::global::INSTANCE.rva),
            sound_none: image::address(sound::global::NO_EMITTER.rva),
        }
    }
}

/// The running image's functions in laud_fn, the sound start by C (laud_pins' fill).
pub fn functions_fill() {
    STATE.functions.set(Functions::from_image());
    sound_fill_c();
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// This client's own slot (C: stats.slot).
pub fn own_slot() -> u32 {
    own_slot_c()
}

/// The image base the C tests may redirect (C: pnat_base).
pub fn image_base() -> Address {
    image_base_c()
}

/// The slot whose scope pilot_stock_view has open on this thread, 0 none (C: pstk_scope_slot).
pub fn scope_slot() -> u32 {
    scope_slot_c()
}

/// pilot_present's scope is open (C: InterlockedCompareExchange(&pres_open, 0, 0)).
pub fn present_open() -> bool {
    present_open_c() != 0
}

/// Slot k's player (C: pslots[k].player).
pub fn slot_player(slot: u32) -> Address {
    slot_player_c(slot)
}

/// Slot k is seated (C: pslots[k].seated).
pub fn slot_seated(slot: u32) -> bool {
    slot_seated_c(slot) != 0
}

/// Slot k's ship (C: pslots[k].ship).
pub fn slot_ship(slot: u32) -> Address {
    slot_ship_c(slot)
}

/// The failed pin's RVA for the gate's report (C: pin_failed_rva = rva).
pub fn set_pin_failed_rva(rva: u32) {
    set_pin_failed_rva_c(rva);
}

/// The music call is the pinned one, starts with C's head bytes and is 16-byte aligned.
pub fn music_pinned() -> bool {
    music_pinned_c() != 0
}

/// The call returning to `ret` calls `target` (kept C: laud_call_pin).
pub fn call_pinned(ret: u32, target: u32) -> bool {
    call_pinned_c(ret, target) != 0
}

/// Collectable::vfunc539 is the pinned one, with its sound call and its take call.
pub fn collect_pinned() -> bool {
    collect_pinned_c() != 0
}

/// The macro data function is the pinned one.
pub fn space_data_pinned() -> bool {
    space_data_pinned_c() != 0
}

/// The player's-ship function is the pinned one.
pub fn player_ship_pinned() -> bool {
    player_ship_pinned_c() != 0
}

/// The sound start is the pinned one and X4's "collect_drop" text is where the call reads it.
pub fn sound_pinned() -> bool {
    sound_pinned_c() != 0 && image::text_is(sound::global::TEXT_COLLECT_DROP.rva, c"collect_drop")
}

/// Each collect site lies inside one 16-byte block (one compare-and-swap each).
pub fn sites_in_blocks() -> bool {
    sites_in_blocks_c() != 0
}

/// The IsClass entry at `entry` as a function; None for NULL.
pub fn class_fn_at(entry: Address) -> Option<ClassFn> {
    entry.as_c_fn::<ClassFn>()
}

/// X4's IsClass (or a test's) of `object`.
pub fn is_class(is_class: ClassFn, object: Address, class: u32) -> bool {
    is_class(object.as_c().cast_const().cast(), class) != 0
}

/// The has-music checker's test entry, both reads guarded; None when the checker, its vtable or the entry is
/// unreadable or the vtable NULL (the entry may be NULL).
pub fn filter_test(filter: Address) -> Option<Address> {
    let mut entry = 0usize;
    (filter_test_c(filter, &mut entry) != 0).then_some(Address::new(entry))
}

/// The has-music test at `entry` as a function; None for NULL.
pub fn filter_fn_at(entry: Address) -> Option<FilterFn> {
    entry.as_c_fn::<FilterFn>()
}

/// X4's has-music test (or a test's) of `object` by the checker `filter`.
pub fn has_music(has_music: FilterFn, filter: Address, object: Address) -> bool {
    has_music(filter.as_c().cast_const().cast(), object.as_c().cast_const().cast()) != 0
}

/// The macro's data (laud_fn.space_data, called unchecked as C: a NULL function raises C's access violation).
pub fn space_data(space_data: Option<DataFn>, space_macro: Address) -> Address {
    match space_data {
        Some(space_data) => Address::new(space_data(space_macro.as_c().cast_const().cast()) as usize),
        None => {
            x4::guard::raise_with(EXCEPTION_ACCESS_VIOLATION, 0, &[EXECUTE_FAULT, 0]);
            Address::new(0)
        }
    }
}

/// X4's music call itself (the trampoline once armed) with `mode` and `id` (kept C: laud_music_original).
pub fn music_original(state: Address, mode: u32, id: &u64) {
    music_original_c(state, mode, id);
}

/// X4's player's controlled ship (laud_fn.player_ship(NULL, &out), out NULL first).
pub fn player_ship() -> Address {
    let mut out: *mut c_void = core::ptr::null_mut();
    let player_ship = STATE.functions.get().player_ship.expect("laud_fn.player_ship");
    player_ship(core::ptr::null_mut(), &mut out);
    Address::new(out as usize)
}

/// X4's sound start with the collect sound's arguments: manager, &id, emitter, eight zeros, -1.0's bits, the
/// stock argument, two zeros (laud_fn.sound).
pub fn sound_start(manager: Address, id: &u64, emitter: Address, minus_one: u64, stock: u64) -> u64 {
    let sound = STATE.functions.get().sound.expect("laud_fn.sound");
    let id: *const u64 = id;
    sound(
        manager.as_c().cast(),
        id.cast_mut().cast(),
        emitter.as_c().cast(),
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        minus_one,
        stock,
        0,
        0,
    )
}

/// The drop's take: a test's, else the drop's vtable entry read as X4's call reads it (plain loads).
fn take_of(drop: *mut c_void) -> TakeFn {
    match STATE.take_test.get() {
        Some(take) => take,
        None => x4::call::vtable_entry_of_live::<TakeFn>(drop, collectable::slot::TAKE),
    }
}

/// Every site still holds our call.
pub fn sites_hold() -> bool {
    sites_hold_c() != 0
}

/// The take site holds our call.
pub fn take_site_ours() -> bool {
    take_site_ours_c() != 0
}

/// X4's take call back by the CAS (C's int answer).
pub fn take_site_restore() -> c_int {
    take_site_restore_c()
}

/// The sound site holds our call.
pub fn sound_site_ours() -> bool {
    sound_site_ours_c() != 0
}

/// X4's sound call back by the CAS (C's int answer).
pub fn sound_site_restore() -> c_int {
    sound_site_restore_c()
}

/// The music entry holds our jump.
pub fn music_site_ours() -> bool {
    music_site_ours_c() != 0
}

/// X4's music entry back by the CAS (C's int answer).
pub fn music_site_restore() -> c_int {
    music_site_restore_c()
}

/// The kept C arm (laud_arm: pins, page, stubs, trampoline, the three sites).
pub fn arm() -> bool {
    arm_c() != 0
}

/// The access violation a call through NULL raises (Windows' code).
const EXCEPTION_ACCESS_VIOLATION: u32 = 0xc000_0005;
/// The access violation's kind: an execute fault.
const EXECUTE_FAULT: usize = 8;

x4::c_api! {
    module "presentation/ui/local_audio" prefix x4laud;
    state {
        laud_on: c_int = STATE.on;
        laud_installed: c_int = STATE.installed;
        laud_why: CText = STATE.why;
        laud_page: Address = STATE.page;
        laud_music_patched: [u8; 5] = STATE.music_patched;
        laud_sound_original: [u8; 5] = STATE.sound_original;
        laud_sound_patched: [u8; 5] = STATE.sound_patched;
        laud_take_patched: [u8; 6] = STATE.take_patched;
        laud_last: u64 = STATE.last;
        laud_walk_off: c_int = STATE.walk_off;
        laud_calls: Volatile<i64> = STATE.calls;
        laud_own: Volatile<i64> = STATE.own;
        laud_dropped: Volatile<i64> = STATE.dropped;
        laud_other: Volatile<i64> = STATE.other;
        laud_spaces: Volatile<i64> = STATE.spaces;
        laud_walk_faults: Volatile<i64> = STATE.walk_faults;
        laud_collect_p1: Volatile<i64> = STATE.collect_p1;
        laud_collect_dropped: Volatile<i64> = STATE.collect_dropped;
        laud_collect_own: Volatile<i64> = STATE.collect_own;
        laud_alert_on: c_int = STATE.alert_on;
        laud_alert_own: Volatile<i64> = STATE.alert_own;
        laud_alert_dropped: Volatile<i64> = STATE.alert_dropped;
        laud_alert_other: Volatile<i64> = STATE.alert_other;
        laud_alert_runs: Volatile<i64> = STATE.alert_runs;
        laud_alert_x4: Volatile<i64> = STATE.alert_x4;
        laud_fn: Functions = STATE.functions;
        laud_thread_test: Option<extern "C" fn() -> c_uint> = STATE.thread_test;
        laud_take_test: Option<extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void> = STATE.take_test;
    }
    functions {
        fn laud_pins() -> c_int = flag(pins_verify::pins());
        fn laud_collect_id() -> u64 = collect_sound_apply::collect_id();
        fn laud_music_keep(back: usize) -> c_int = flag(music_filter::keep(back));
        fn laud_space_music(object: *const u8) -> u64 = space_music_find::space_music(Address::new(object as usize));
        fn laud_frame() = space_music_apply::frame();
        #[hook] fn laud_collect_sound(manager: *mut c_void, id: *mut c_void, emitter: *mut c_void, a4: u64, a5: u64, a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u64, a13: u64, a14: u64, a15: u64) -> u64 = {
            if collect_sound_filter::keep() {
                let sound = STATE.functions.get().sound.expect("laud_fn.sound");
                sound(manager, id, emitter, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15)
            } else {
                0
            }
        };
        #[hook] fn laud_collect_take(drop: *mut c_void, collector: *mut c_void) -> *mut c_void = {
            let take = take_of(drop);
            collect_sound_filter::before_take(Address::new(collector as usize));
            take(drop, collector)
        };
        fn laud_alert_keep(player: Address) -> c_int = flag(alerts::keep(player));
        fn laud_alert_enabled() -> c_int = flag(alerts::enabled());
        fn laud_attack_alert(ship: Address, now: f64) = alerts::alert(ship, now);
        fn laud_check() -> c_int = flag(hook_verify::check());
        fn laud_restore() = hook_restore::restore();
        fn laud_reset() = hook_restore::reset();
        fn laud_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_local_audio = lua_export::local_audio;
        lua_local_audio_status = lua_export::local_audio_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn own_slot_c() -> c_uint = "stats.slot";
        fn first_player() -> Address = "pslot_p1";
        fn already_piloted(ship: Address, player: Address) -> c_int = "laud_already_piloted(ship, player)";
        fn call_alert(k: u32, player: Address, now: f64) = "laud_call_alert(k, player, now)";
        fn alert_pins() -> c_int = "laud_alert_pins()";
        fn alert_sites_hold() -> c_int = "laud_alert_sites_hold()";
        fn alert_restore() -> c_int = "laud_alert_restore()";
        fn alert_reset() = "laud_alert_reset()";
        fn image_base_c() -> Address = "(unsigned char *)pnat_base";
        fn scope_slot_c() -> c_uint = "pstk_scope_slot";
        fn present_open_c() -> c_int = "(int)InterlockedCompareExchange(&pres_open, 0, 0)";
        fn slot_player_c(k: c_uint) -> Address = "pslots[k].player";
        fn slot_seated_c(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_ship_c(k: c_uint) -> Address = "pslots[k].ship";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn set_pin_failed_rva_c(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn music_pinned_c() -> c_int = "hash_ok(X4P(LAUD_MUSIC), LAUD_MUSIC_SIZE, LAUD_MUSIC_SHA) && !memcmp(X4P(LAUD_MUSIC), laud_music_head, 5) && !(LAUD_MUSIC & 15u)";
        fn call_pinned_c(ret: c_uint, target: c_uint) -> c_int = "laud_call_pin(ret, target)";
        fn collect_pinned_c() -> c_int = "hash_ok(X4P(LAUD_COLLECT), LAUD_COLLECT_SIZE, LAUD_COLLECT_SHA) && laud_call_pin(LAUD_COLLECT_SOUND + 5u, LAUD_SOUND) && !memcmp(X4P(LAUD_COLLECT_TAKE), laud_take_call, 6)";
        fn space_data_pinned_c() -> c_int = "hash_ok(X4P(LAUD_SPACE_DATA), LAUD_SPACE_DATA_SIZE, LAUD_SPACE_DATA_SHA)";
        fn player_ship_pinned_c() -> c_int = "hash_ok(X4P(LAUD_PLAYER_SHIP), LAUD_PLAYER_SHIP_SIZE, LAUD_PLAYER_SHIP_SHA)";
        fn sound_pinned_c() -> c_int = "hash_ok(X4P(PRES_SOURCE), PRES_SOURCE_SIZE, PRES_SOURCE_SHA)";
        fn sites_in_blocks_c() -> c_int = "((LAUD_COLLECT_SOUND + 4u) & ~15u) == (LAUD_COLLECT_SOUND & ~15u) && ((LAUD_COLLECT_TAKE + 5u) & ~15u) == (LAUD_COLLECT_TAKE & ~15u)";
        fn filter_test_c(filter: Address, entry: *mut usize) -> c_int = "({ uintptr_t fvt = 0; read_local(filter, &fvt, 8) && fvt && read_local((const void *)(fvt + 0x18), entry, 8); })";
        fn music_original_c(state: Address, mode: c_uint, hash: *const u64) = "laud_music_original()(state, mode, hash)";
        fn sites_hold_c() -> c_int = "!memcmp(X4B(pnat_base, LAUD_MUSIC), laud_music_patched, 5) && !memcmp(X4B(pnat_base, LAUD_COLLECT_SOUND), laud_sound_patched, 5) && !memcmp(X4B(pnat_base, LAUD_COLLECT_TAKE), laud_take_patched, 6)";
        fn take_site_ours_c() -> c_int = "!memcmp(X4B(pnat_base, LAUD_COLLECT_TAKE), laud_take_patched, 6)";
        fn take_site_restore_c() -> c_int = "pview_cas(LAUD_COLLECT_TAKE, laud_take_patched, laud_take_call, 6)";
        fn sound_site_ours_c() -> c_int = "!memcmp(X4B(pnat_base, LAUD_COLLECT_SOUND), laud_sound_patched, 5)";
        fn sound_site_restore_c() -> c_int = "pview_cas(LAUD_COLLECT_SOUND, laud_sound_patched, laud_sound_original, 5)";
        fn music_site_ours_c() -> c_int = "!memcmp(X4B(pnat_base, LAUD_MUSIC), laud_music_patched, 5)";
        fn music_site_restore_c() -> c_int = "pview_cas(LAUD_MUSIC, laud_music_patched, laud_music_head, 5)";
        fn arm_c() -> c_int = "laud_arm()";
        fn sound_fill_c() = "(void)(laud_fn.sound = (laud_sound_fn)(void *)(X4P(LAUD_SOUND)))";
    }
    constants {
        LAUD_MUSIC = music_system::proposed::function::COMMAND.rva;
        LAUD_MUSIC_STATE = music_system::global::STATE.rva;
        LAUD_MODE_SPACE = MODE_SPACE;
        LAUD_SPACE_CLASS = component::proposed::CLASS_SPACE;
        LAUD_SPACE_FILTER = component_checker::global::HAS_MUSIC.rva;
        LAUD_SPACE_DATA = r#macro::proposed::function::DATA.rva;
        LAUD_SPACE_MUSIC = macro_data::proposed::MUSIC_ID;
        LAUD_IS_CLASS = IS_CLASS_OFFSET;
        LAUD_EMPTY = MUSIC_EMPTY;
        LAUD_DEPTH = WALK_DEPTH;
        LAUD_COLLECT = collectable::proposed::function::ON_TOUCH.rva;
        LAUD_COLLECT_SOUND = collectable::proposed::site::ON_TOUCH_COLLECT_SOUND_SITE.rva;
        LAUD_COLLECT_TAKE = collectable::proposed::site::ON_TOUCH_TAKE_SITE.rva;
        LAUD_TAKE_SLOT = TAKE_OFFSET;
        LAUD_SOUND = sound::proposed::function::START.rva;
        LAUD_SOUND_MANAGER = sound_manager::global::INSTANCE.rva;
        LAUD_SOUND_NONE = sound::global::NO_EMITTER.rva;
        LAUD_COLLECT_NAME = sound::global::TEXT_COLLECT_DROP.rva;
        LAUD_PLAYER_SHIP = player::proposed::function::CONTROLLED_OBJECT.rva;
        PILOT_SLOTS = PLAYER_SLOTS;
    }
    layouts {
        type laud_fns = Functions { music: music, sound: sound, player_ship: player_ship, is_class: is_class, has_music: has_music, space_data: space_data, filter: filter, music_state: music_state, sound_manager: sound_manager, sound_none: sound_none };
    }
    c_includes {
        "presentation/ui/local_audio/c_kept_pin.h";
        "x4/ui/audio_alert_sites.h";
        "x4/ui/audio_alert_calls.h";
        "presentation/ui/local_audio/c_kept_entry.h";
        "presentation/ui/local_audio/c_kept.h";
    }
}
