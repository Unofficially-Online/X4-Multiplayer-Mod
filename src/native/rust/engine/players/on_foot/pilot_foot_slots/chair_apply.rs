//! The pilot chair of slots 2..N: X4's two trigger events of a sit-down (the chair config, then activate_chair),
//! posted to the seat's target in slot k's scope on every PC at the same tick; the session's first seat instant.
use core::ffi::CStr;

use x4::data::{
    animation, chair_config, character, class_id, component, connection_record, std_string, tags,
    trigger_animation_event,
};
use x4::guard::{self, Filter};
use x4::{Address, CText};

use super::c_api;
use super::seats_find::{is_of, seat_lookup};
use super::state::{STATE, bump, chair};
use super::types::{CHAIR_EVENTS, EVENT_ALIGNMENT, TextView, fold};
use super::{at, moves};

/// The chair's stop (its own reason through pilot_inputs' pchair_failed); always false (pchair_fail).
fn fail(why: &'static CStr) -> bool {
    STATE.chair_stage.set(CText::of(c"failed"));
    if STATE.chair_why.get().bytes().expect("pchair_why") == b"-" {
        STATE.chair_why.set(CText::of(why));
    }
    c_api::set_chair_failed(1);
    c_api::async_fail(CText::of(why));
    false
}

/// X4's chair config of a player's character: the character's own trigger by its config's name, else
/// chairconfig_default (pchair_config).
fn config_of(player_object: Address) -> i32 {
    let macro_object = player_object.offset(component::MACRO).load_plain::<Address>();
    let properties = c_api::character_properties(macro_object);
    let mut config = Address::NULL;
    if !properties.is_null() {
        config = properties.offset(character::proposed::CHAIR_CONFIG).load_plain::<Address>();
    }
    trigger_of(config)
}

/// X4's trigger for the chair `config` of a character (may be null): its own by its name, else chairconfig_default.
fn trigger_of(config: Address) -> i32 {
    let mut id = animation::proposed::TRIGGER_CHAIRCONFIG_DEFAULT as i32;
    if !config.is_null() {
        let name = config.offset(chair_config::proposed::NAME);
        let length = name.offset(std_string::SIZE).load_plain::<u64>();
        let capacity = name.offset(std_string::CAPACITY).load_plain::<u64>();
        let mut text = name;
        if capacity >= std_string::proposed::INLINE_CAPACITY_10 as u64 {
            text = name.load_plain::<Address>();
        }
        let view = TextView { text, length };
        let got = c_api::trigger_id(length as usize, &view);
        if got != 0 {
            id = got;
        }
    }
    id
}

/// What the guarded part of a chair post found.
struct Found {
    /// A tagged record with a name and a target: the events went out.
    tagged: bool,
    /// The chair config posted first.
    config: i32,
    /// The target's runtime ID (0 unreadable).
    target: u64,
    /// 2: X4's allocator answered null (the posts stopped there).
    allocate_failed: bool,
}

/// The guarded part: the seat, X4's sit-down questions (target, connection, tagged record, target class, name),
/// then the two events (pfslot_chair's __try block). `at_once`: X4 delivers them before this returns, not in its next step.
fn post_events(player_object: Address, instant: u8, now: f64, at_once: u8, found: &mut Found) {
    let mut out = [Address::NULL; 2];
    let record = seat_lookup(player_object, &mut out);
    let [target, connection] = out;
    let tag = at(tags::global::TAG_GET_UP.rva).load_plain::<i32>();
    if target.is_null()
        || connection.is_null()
        || record.is_null()
        || c_api::tag_has(record.offset(connection_record::proposed::TAGS), &tag) == 0
        || !is_of(target, class_id::proposed::POSITIONAL as i32, component::slot::IS_CLASS.offset())
    {
        return;
    }
    let name = record.offset(connection_record::proposed::NAME).load_plain::<Address>();
    if name.is_null() {
        return;
    }
    found.tagged = true;
    found.config = config_of(player_object);
    if let Some(id) = target.offset(component::RUNTIME_ID.offset).read::<u64>() {
        found.target = id;
    }
    let triggers = [found.config, animation::proposed::TRIGGER_ACTIVATE_CHAIR as i32];
    found.allocate_failed = !tell(target, name, triggers, (instant, now, at_once));
}

/// X4's events with these `triggers` go to the part `name` of `target`, one behind the other: `how` is instant, the time and at
/// once, see `post_events`. False: X4's allocator answered null (they stopped there).
fn tell(target: Address, name: Address, triggers: [i32; CHAIR_EVENTS as usize], how: (u8, f64, u8)) -> bool {
    let (instant, now, at_once) = how;
    for trigger in triggers {
        let event = c_api::allocate(trigger_animation_event::proposed::SIZE as usize, EVENT_ALIGNMENT);
        if event.is_null() {
            return false;
        }
        c_api::event_construct(event, trigger, name, instant, instant);
        c_api::post_event(target, event, now, at_once);
    }
    true
}

/// `post_events` with X4's faults caught; None: the chairs stopped.
fn posted(player_object: Address, instant: u8, now: f64, at_once: u8) -> Option<Found> {
    let mut found = Found {
        tagged: false,
        config: animation::proposed::TRIGGER_CHAIRCONFIG_DEFAULT as i32,
        target: 0,
        allocate_failed: false,
    };
    let faulted = guard::catch(Filter::AccessViolation, || {
        post_events(player_object, instant, now, at_once, &mut found);
    })
    .is_err();
    if faulted || found.allocate_failed {
        fail(if faulted { c"chair_fault" } else { c"chair_allocate" });
        return None;
    }
    Some(found)
}

/// So many seconds ago the chair of `stands` was told, by X4's clock: longer than it takes.
const AGO: f64 = 1.0;

/// Between two steps, on every PC alike, for a player in any slot, 1 too: where the player at `player_object` sits, the chair
/// stands as X4 has it under somebody who sits, at once and without a movement. Nothing happens to one that stands so already.
/// The runtime ID of the ship or room with the chair; None: that player sits nowhere, or X4 has the chairs to itself. Why this
/// is needed: perf/sector_owner/poses.rs.
/// "At once" ends what the chair did and begins the state of one who sits, but that state has a way of its own from its first
/// place to its last: MEASURED (docks33-gun2, near40-shots), the chair stood a degree beside its place in the step it was told in
/// and in the next one, and was there in the third. X4 begins a state by the thread's game time (0x116a1f0, READING), so that
/// stands `AGO` back while the events go out, theirs too, and by now the way is behind it (INFERENCE).
pub fn stands(player_object: Address) -> Option<u64> {
    let found = a_while_ago(|then| posted(player_object, 1, then, 1)).flatten();
    found.filter(|found| found.tagged).map(|found| found.target)
}

/// `run` with X4's clock of this thread `AGO` back, and that time; None: X4 has the chairs to itself.
fn a_while_ago<R: Default>(run: impl FnOnce(f64) -> R) -> Option<R> {
    let clock = c_api::chair_clock();
    if !STATE.chair_armed.is_set() || c_api::chair_failed() != 0 || clock.is_null() {
        return None;
    }
    let now = clock.load_plain::<f64>();
    let then = now - AGO;
    clock.store_plain(then);
    Some(guard::finally(|| run(then), || clock.store_plain(now)))
}

/// X4's trigger for the kind of chair somebody with this `config` has (may be null: the plain one); None: X4 has the chairs to
/// itself.
pub fn kind(config: Address) -> Option<i32> {
    (STATE.chair_armed.is_set() && c_api::chair_failed() == 0).then(|| trigger_of(config))
}

/// Between two steps, on every PC alike: the chair whose part X4 names `name` in the live thing `on` stands at once as one of this
/// `kind` that faces its desk (`is_active`) or is turned away from it. X4 gives a chair a kind only while it is turned away, so
/// that event comes first or last. Nothing happens to one that stands so already. False: X4 has the chairs to itself. Why this is
/// needed: perf/sector_owner/script_chairs.rs.
pub fn turns(on: Address, name: Address, kind: i32, is_active: bool) -> bool {
    use animation::proposed::{TRIGGER_ACTIVATE_CHAIR, TRIGGER_DEACTIVATE_CHAIR};
    let triggers = if is_active {
        [kind, TRIGGER_ACTIVATE_CHAIR as i32]
    } else {
        [TRIGGER_DEACTIVATE_CHAIR as i32, kind]
    };
    let why = a_while_ago(|then| {
        match guard::catch(Filter::AccessViolation, || tell(on, name, triggers, (1, then, 1))) {
            Ok(true) => None,
            Ok(false) => Some(c"chair_allocate"),
            Err(_) => Some(c"chair_fault"),
        }
    });
    match why {
        Some(Some(why)) => fail(why),
        why => why.is_some(),
    }
}

/// In slot k's scope, at the replay of a sit-down or a seat: X4's chair events for P_k's control position; no
/// tagged record, name or target: nothing, as stock. False only on a failure (pfslot_chair).
pub fn post(k: u32, instant: u8) -> bool {
    if !STATE.chair_armed.is_set() {
        return true;
    }
    if c_api::chair_failed() != 0 {
        return false;
    }
    let player_object = if moves(k) { c_api::slot_player(k) } else { Address::NULL };
    if !moves(k) || player_object.is_null() || c_api::scope_slot() != k {
        return fail(c"chair_scope");
    }
    let mut now = 0.0;
    if c_api::time_now(&mut now) == 0 {
        return fail(c"chair_time");
    }
    let Some(found) = posted(player_object, instant, now, 0) else { return false };
    let seat = chair(k);
    if !found.tagged {
        bump(&seat.untagged);
        return true;
    }
    bump(&seat.posted);
    if instant != 0 {
        bump(&seat.instant);
    }
    seat.config.set(found.config);
    let words =
        [c_api::issued(), u64::from(k), found.target, u64::from(found.config as u32), u64::from(instant)];
    let mut digest = STATE.chair_digest.get();
    for word in words {
        for byte in word.to_le_bytes() {
            digest = fold(digest, byte);
        }
    }
    STATE.chair_digest.set(digest);
    true
}

/// pslot_seat_ship, in slot k's scope after the take: the slot's first seat of the session instant (the game's
/// start), every later one played; a joiner's rebuilt seat posts nothing (pfslot_chair_seat).
pub fn seat(k: u32) {
    if !STATE.chair_armed.is_set() || !moves(k) {
        return;
    }
    let seat = chair(k);
    let instant = u8::from(seat.seats.get() == 0);
    seat.seats.set(seat.seats.get().wrapping_add(1));
    if STATE.chair_hold.is_set() {
        bump(&seat.skipped);
        return;
    }
    post(k, instant);
}
