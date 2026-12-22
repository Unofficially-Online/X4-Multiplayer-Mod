//! The function pointers C sets and calls by name: X4's originals behind the hooks, the pinned entries the
//! module calls, and the C tests' stand-ins for X4's answers. Empty (NULL) until set; the C side reads and calls
//! them by the C names through the generated shell (c_api.rs state).
use x4::Cell;

use super::c_api::{
    AboardFn, AroundFn, CancelFn, ComputerFn, CueOwnerFn, EjectFn, EnterFn, EventPostFn, FadeFn, FindFn,
    HoldAuthorityFn, HoldReleaseFn, HoldTakeFn, LookupFn, MenuFn, NowFn, ObjectConditionFn, OwnedFn,
    PlaceCheckFn, PostFn, ScanFn, SoundFn, TellFn, ZoneFn,
};

/// The callbacks, one field per C name; written by the C tests and the pin path, read by C.
#[repr(C, align(16))]
pub struct Callbacks {
    /// C's pvehk_fade_original: the fade routine's trampoline (tests: their own).
    pub fade_original: Cell<Option<FadeFn>>,
    /// C's conv_cancel_override: the tests' conversation cancel.
    pub cancel_override: Cell<Option<CancelFn>>,
    /// C's pvehk_menu_original: the menu routine's trampoline (tests: their own).
    pub menu_original: Cell<Option<MenuFn>>,
    /// C's pvehk_zone_original: the zone routine's trampoline (tests: their own).
    pub zone_original: Cell<Option<ZoneFn>>,
    /// C's pvehk_enter_original: the tests' suit entry in place of X4's.
    pub enter_original: Cell<Option<EnterFn>>,
    /// C's pvehk_find: X4's connection search once pinned (tests: their own).
    pub find: Cell<Option<FindFn>>,
    /// C's pvehk_sound_test: the tests' sound start in place of X4's.
    pub sound_test: Cell<Option<SoundFn>>,
    /// C's pvehk_computer_fn: the tests' ship computer lookup in place of X4's.
    pub computer: Cell<Option<ComputerFn>>,
    /// C's pvehk_computer_post_test: the tests' event post in place of X4's.
    pub computer_post_test: Cell<Option<PostFn>>,
    /// C's pvehk_now_queue_test: the tests' immediate queue call in place of X4's.
    pub now_queue_test: Cell<Option<NowFn>>,
    /// C's pvehk_objcond_check_test: the tests' object condition check in place of X4's.
    pub object_condition_test: Cell<Option<ObjectConditionFn>>,
    /// C's pvehk_forward_lookup_test: the tests' listener lookup in place of X4's.
    pub forward_lookup_test: Cell<Option<LookupFn>>,
    /// C's pvehk_forward_owner_test: the tests' owner of a cue.
    pub forward_owner_test: Cell<Option<CueOwnerFn>>,
    /// C's pvehk_owner_test: the tests' answer whether the slot's faction owns a ship.
    pub owner_test: Cell<Option<OwnedFn>>,
    /// C's pvehk_aboard_test: the tests' boarding target of a slot in a room.
    pub aboard_test: Cell<Option<AboardFn>>,
    /// C's pvehk_hold_release_fn: X4's flight release once pinned (tests: their own).
    pub hold_release: Cell<Option<HoldReleaseFn>>,
    /// C's pvehk_hold_take_fn: X4's flight take once pinned (tests: their own).
    pub hold_take: Cell<Option<HoldTakeFn>>,
    /// C's pvehk_hold_authority_fn: X4's flight authority once pinned (tests: their own).
    pub hold_authority: Cell<Option<HoldAuthorityFn>>,
    /// C's pvehk_place_object_test: the tests' class test of a component.
    pub place_object_test: Cell<Option<PlaceCheckFn>>,
    /// C's pvehk_place_listed_test: the tests' answer whether a player is listed.
    pub place_listed_test: Cell<Option<PlaceCheckFn>>,
    /// C's pvehk_place_post_test: the tests' event post in place of X4's.
    pub place_post_test: Cell<Option<PostFn>>,
    /// C's pvehk_place_tell_test: the tests' event delivery to a player.
    pub place_tell_test: Cell<Option<TellFn>>,
    /// C's pvehk_scan_test: the tests' scan call in place of X4's.
    pub scan_test: Cell<Option<ScanFn>>,
    /// C's pveh_around_test: the tests' ship around a player in place of the walk up the parents.
    pub around_test: Cell<Option<AroundFn>>,
    /// C's pvehk_event_test: the tests' event post in place of X4's (pilot_teleport's C reads it too).
    pub event_test: Cell<Option<EventPostFn>>,
    /// C's pdeath_eject_test: optional test stand-in for X4's emergency eject (0x70efd0).
    pub eject_test: Cell<Option<EjectFn>>,
}

/// The one set of callbacks, all empty at the start.
pub static CALLBACKS: Callbacks = Callbacks {
    fade_original: Cell::new(None),
    cancel_override: Cell::new(None),
    menu_original: Cell::new(None),
    zone_original: Cell::new(None),
    enter_original: Cell::new(None),
    find: Cell::new(None),
    sound_test: Cell::new(None),
    computer: Cell::new(None),
    computer_post_test: Cell::new(None),
    now_queue_test: Cell::new(None),
    object_condition_test: Cell::new(None),
    forward_lookup_test: Cell::new(None),
    forward_owner_test: Cell::new(None),
    owner_test: Cell::new(None),
    aboard_test: Cell::new(None),
    hold_release: Cell::new(None),
    hold_take: Cell::new(None),
    hold_authority: Cell::new(None),
    place_object_test: Cell::new(None),
    place_listed_test: Cell::new(None),
    place_post_test: Cell::new(None),
    place_tell_test: Cell::new(None),
    scan_test: Cell::new(None),
    around_test: Cell::new(None),
    event_test: Cell::new(None),
    eject_test: Cell::new(None),
};
