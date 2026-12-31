//! A player's own notices and the shared groups: an event frame of an unowned cue in a notice script, whose event
//! names a player's ship or that player, is that player's frame (Modes frames are player 1's); with shared groups
//! the rule holds in every script but the denied ones, for slots 2..N, by the event's object only.
use x4::Address;
use x4::data::{cue, md_cue, md_event, script_value};

use super::c_api::{self, FRAME_SOURCE_CUE, NAME_BYTES, sample_u32, sample_u64};
use super::name;
use super::owners_find::{self, script_of};
use super::place_resolve;
use super::state::{STATE, count};
use super::types::{
    CAMERA_START, LIST_VALUES, NOTICE_CAMERA, NOTICE_NAMES, NOTICE_SCRIPTS, NOTICE_SEEN, SLOTS_U32,
    VALUE_GROUP, VALUE_LIST,
};

/// Which notice script this cue is of, counted from 1 in NOTICE_NAMES' order, 0 none (the script object is
/// remembered either way) (mpp_notice_script).
pub fn notice_script(cue_at: Address) -> u32 {
    let script = match script_of(cue_at) {
        Some(script) if script != 0 => script as usize,
        _ => return 0,
    };
    if let Some(i) = (0..NOTICE_SCRIPTS).find(|&i| STATE.notice_scripts.at(i) == script) {
        return i as u32 + 1;
    }
    let seen = (script >> 4) % NOTICE_SEEN;
    if STATE.notice_not.at(seen) == script {
        return 0;
    }
    let mut name = [0u8; NAME_BYTES];
    let n = owners_find::script_name(script as u64, &mut name);
    if n > 0 {
        let read = &name[..n as usize];
        if let Some(i) = NOTICE_NAMES.iter().position(|&known| read == known) {
            STATE.notice_scripts.set_at(i, script);
            return i as u32 + 1;
        }
    }
    STATE.notice_not.set_at(seen, script);
    0
}

/// A component's ID, 0 when unreadable (mpp_id_at).
fn id_at(object: Address) -> u64 {
    if object.is_null() {
        0
    } else {
        sample_u64(object.offset(x4::data::component::RUNTIME_ID.offset)).unwrap_or(0)
    }
}

/// The slot whose ship (its pilot slot's, or the one it sits in), player or player's ship computer has this
/// component ID; 0 none (mpp_slot_by_id).
pub fn slot_by_id(id: u64) -> u32 {
    if id == 0 {
        return 0;
    }
    for k in 1..=SLOTS_U32 {
        if c_api::pilot_resolved(k - 1) != 0 && c_api::pilot_runtime(k - 1) == id {
            return k;
        }
        if k >= 2 {
            let ship = c_api::slot_ship(k);
            let player = c_api::slot_player(k);
            if (!ship.is_null() && id_at(ship) == id) || (!player.is_null() && id_at(player) == id) {
                return k;
            }
        }
    }
    let p1 = c_api::slot_p1();
    if !p1.is_null() && id_at(p1) == id {
        return 1;
    }
    c_api::computer_slot_by_id(id)
}

/// A frame of another script than the notices': slot k >= 2 whose ship or player its event's object is, 0 none
/// (mpp_group_slot).
fn group_slot(cue_at: Address, id: u64) -> u32 {
    let k = slot_by_id(id);
    if !(2..=SLOTS_U32).contains(&k) || place_resolve::script_denied(cue_at) {
        return 0;
    }
    count(&STATE.counts.group_frames);
    k
}

/// The event's typed value at (kind, value): its component ID when the kind is a component (C's sample_read
/// chain: kind, then the value only when the kind matched).
pub(crate) fn component_value(cue_at: Address, kind_at: usize, value_at: usize) -> Option<u64> {
    if sample_u32(cue_at.offset(kind_at))? != script_value::proposed::KIND_COMPONENT {
        return None;
    }
    sample_u64(cue_at.offset(value_at)).filter(|&id| id != 0)
}

/// Where a value keeps what it holds, after its type.
pub(super) const VALUE_HELD: usize = 8;

/// The component ID of a group's member: a group keeps bare pointers to its objects, no typed values.
pub(super) fn member_id(at: Address) -> Option<u64> {
    Some(id_at(Address::new(sample_u64(at)? as usize))).filter(|&id| id != 0)
}

/// The object the event of this cue is about, by its ID: the event's object, else its parameter, else the first value of
/// a parameter that is a list; None when that is no object.
pub(crate) fn event_place(cue_at: Address) -> Option<u64> {
    if !owners_find::is_cue_at(cue_at) {
        return None;
    }
    let own = component_value(cue_at, cue::EVENT_OBJECT_KIND, cue::EVENT_OBJECT)
        .or_else(|| component_value(cue_at, cue::EVENT_PARAM_KIND, cue::proposed::EVENT_PARAM));
    if own.is_some() {
        return own;
    }
    let kind = sample_u32(cue_at.offset(cue::EVENT_PARAM_KIND))
        .filter(|&kind| kind == VALUE_LIST || kind == VALUE_GROUP)?;
    let list = Address::new(sample_u64(cue_at.offset(cue::proposed::EVENT_PARAM))? as usize);
    let values = list.offset(LIST_VALUES);
    let (first, end) = (sample_u64(values)?, sample_u64(values.offset(VALUE_HELD))?);
    if first == 0 || first >= end {
        return None;
    }
    let first = Address::new(first as usize);
    if kind == VALUE_GROUP { member_id(first) } else { component_value(first, 0, VALUE_HELD) }
}

/// The slot whose live stream this event frame starts or steers, 0 none (mpp_camera_slot).
fn camera_slot(object: Option<u64>) -> u32 {
    // X4 tells the script what a player asks of its camera by signals on that player's own entity; a conversation's
    // outcome starts a stream too. Every other event names what the camera watches, maybe a player's ship: that
    // player did nothing, the frame is nobody's and shows for the streamer (camera_shown). The answer opens scopes,
    // so it never reads who streams: a client that joined during a stream does not know.
    let scope = c_api::scope_slot();
    let scoped = (2..=SLOTS_U32).contains(&scope);
    let start = c_api::frame_name().bytes() == Some(CAMERA_START);
    let mut k = object.map_or(0, |id| camera_signal(id, scope, scoped));
    if k == 0 && start {
        // a conversation: slot k's runs in its scope
        if scoped {
            k = scope;
        } else if scope == 0 && c_api::event_slot() == 1 {
            k = 1;
        }
    }
    if k != 0 && start {
        STATE.camera_by.set(k);
    }
    k
}

/// The slot whose own entity has this component ID, 0 none; player 1's stands for slot k in the forward of slot
/// k's event.
fn camera_signal(id: u64, scope: u32, scoped: bool) -> u32 {
    let p1 = c_api::slot_p1();
    if !p1.is_null() && id_at(p1) == id {
        return if scoped && c_api::forward_slot() == scope { scope } else { 1 };
    }
    (2..=SLOTS_U32)
        .find(|&k| {
            let player = c_api::slot_player(k);
            !player.is_null() && id_at(player) == id
        })
        .unwrap_or(0)
}

/// The slot a nobody's frame of the live stream's script shows for, 0 none: whoever started the stream
/// (mpp_camera_shown).
pub fn camera_shown(cue_at: Address) -> u32 {
    // the next shots, fades and banners come by timers and by what the camera watches, not by the streamer
    let by = STATE.camera_by.get();
    let script = STATE.notice_scripts.at(NOTICE_CAMERA as usize - 1);
    if by == 0 || script == 0 || cue_at.is_null() || script_of(cue_at) != Some(script as u64) {
        return 0;
    }
    count(&STATE.counts.camera_frames);
    by
}

/// The number of the event a cue holds, 0 none (mpp_event_of).
pub(crate) fn event_of(cue_at: Address) -> u32 {
    sample_u32(cue_at.offset(md_cue::proposed::EVENT)).unwrap_or(0)
}

/// A player's own event whose parameter is the other side: who attacked, whom the player attacked or killed, what the
/// player's target or the autopilot's is. Another player's ship named there does not make the event theirs
/// (mpp_other_side).
pub(crate) fn names_other_side(event: u32) -> bool {
    use md_event::proposed::{
        AUTOPILOT_TARGET_SET, PLAYER_ATTACKED_OBJECT, PLAYER_CHANGED_TARGET, PLAYER_KILLED_OBJECT,
        PLAYER_OWNED_ATTACKED,
    };
    matches!(
        event,
        PLAYER_KILLED_OBJECT
            | PLAYER_OWNED_ATTACKED
            | PLAYER_ATTACKED_OBJECT
            | PLAYER_CHANGED_TARGET
            | AUTOPILOT_TARGET_SET
    )
}

/// The slot whose notice this frame is, 0 none: by the event's object, else its parameter (not the other side's),
/// else an open scope of slots 2..N (the scope says whose deed an event about nobody is) (mpp_notice_slot).
pub fn notice_slot(cue_at: Address) -> u32 {
    if c_api::frame_present() == 0
        || c_api::frame_source() != FRAME_SOURCE_CUE
        || !owners_find::is_cue_at(cue_at)
    {
        return 0;
    }
    let scope = c_api::scope_slot();
    let object = component_value(cue_at, cue::EVENT_OBJECT_KIND, cue::EVENT_OBJECT);
    let param = component_value(cue_at, cue::EVENT_PARAM_KIND, cue::proposed::EVENT_PARAM);
    let scoped = (2..=SLOTS_U32).contains(&scope);
    let deed1 = scope < 2 && STATE.notices_on.get() != 0 && name::is_pick_up();
    if object.is_none() && param.is_none() && !deed1 && !scoped {
        return 0;
    }
    let script = if STATE.notices_on.get() != 0 { notice_script(cue_at) } else { 0 };
    if script == 0 {
        return match object {
            Some(id) if STATE.groups_on.get() != 0 => group_slot(cue_at, id),
            _ => 0,
        };
    }
    if script == NOTICE_CAMERA {
        return camera_slot(object);
    }
    let mut k = object.map_or(0, slot_by_id);
    let forward = c_api::forward_slot();
    if k == 1 && forward >= 2 && c_api::scope_slot() == forward {
        k = forward;
        count(&STATE.counts.notice_forwarded);
    }
    // An attack by a player's ship (event_player_owned_attacked_object) names it as its parameter.
    if k == 0
        && let Some(id) = param
    {
        k = slot_by_id(id);
        let own = if scoped { scope } else { 1 };
        let event = event_of(cue_at);
        if k != 0 && k != own && (event == md_event::proposed::OBJECT_ATTACKED || names_other_side(event)) {
            k = 0;
            count(&STATE.counts.notice_other);
        } else if k != 0 {
            count(&STATE.counts.notice_param);
        }
    }
    if k == 0 && scoped {
        k = scope;
        count(&STATE.counts.notice_scoped);
    }
    if k == 0 && deed1 {
        k = 1;
        count(&STATE.counts.notice_deeds1);
    }
    k
}

/// A notice frame of slot k begins (mpp_notice_enter).
pub fn notice_enter(k: u32) {
    if STATE.notice_depth.get() == 0 {
        STATE.notice_open.set(k);
    }
    STATE.notice_depth.bump();
    count(&STATE.counts.notice_frames);
}

/// ...and ends (mpp_notice_leave).
pub fn notice_leave() {
    let depth = STATE.notice_depth.get();
    if depth != 0 {
        STATE.notice_depth.set(depth - 1);
        if depth == 1 {
            STATE.notice_open.set(0);
        }
    }
}

/// A forwarded event still belongs to its original player.
fn first_player_source(p1: Address, event: Address, source: Address, forward: u32) -> bool {
    !p1.is_null() && !event.is_null() && source == p1 && forward == 0
}

/// A pickup event sent directly to player one, without an object or an active guest scope.
pub(super) fn first_player_collection() -> bool {
    let event = c_api::current_event();
    first_player_source(c_api::slot_p1(), event, c_api::current_source(), c_api::forward_slot())
        && c_api::collect_event(event) != 0
}

/// Byte offset of `old_money` (cents) inside `U::PlayerMoneyUpdatedEvent` (identical on 9.00 and 634655).
const MONEY_EVENT_OLD_OFFSET: usize = 0x18;
/// Byte offset of `new_money` (cents) inside `U::PlayerMoneyUpdatedEvent` (identical on 9.00 and 634655).
const MONEY_EVENT_NEW_OFFSET: usize = 0x20;

/// Read `(old_money, new_money)` in cents from the currently delivering `U::PlayerMoneyUpdatedEvent`
/// (`event_order_now_event`), or `None` when no event is active or unreadable.
pub(crate) fn current_event_money() -> Option<(i64, i64)> {
    let event = c_api::current_event();
    if event.is_null() {
        return None;
    }
    let old = sample_u64(event.offset(MONEY_EVENT_OLD_OFFSET))? as i64;
    let new = sample_u64(event.offset(MONEY_EVENT_NEW_OFFSET))? as i64;
    Some((old, new))
}

#[cfg(test)]
mod collection_tests {
    use super::{Address, first_player_source, names_other_side};

    /// The other side's ship never makes an event its own; an attacker of a company's own does.
    #[test]
    fn the_other_side_of_an_event_is_not_its_player() {
        for event in [0x4ba, 0x4bb, 0x4c5, 0x4fb, 0x59c] {
            assert!(names_other_side(event), "{event:#x}");
        }
        // event_player_owned_attacked_object, event_player_owned_destroyed, event_player_ship_hit,
        // event_object_attacked (its object says whose, in X4's own two scripts alone), no event
        for event in [0x4bc, 0x4be, 0x4c3, 0x497, 0] {
            assert!(!names_other_side(event), "{event:#x}");
        }
    }

    /// Exclude guest and relayed events from first-player pickup detection.
    #[test]
    fn guest_and_forwarded_events_are_never_first_player_pickups() {
        let player = Address::new(1);
        let event = Address::new(2);
        assert!(first_player_source(player, event, player, 0));
        assert!(!first_player_source(player, event, player, 3));
        assert!(!first_player_source(player, event, Address::new(3), 0));
        assert!(!first_player_source(player, Address::NULL, player, 0));
        assert!(!first_player_source(Address::NULL, event, Address::NULL, 0));
    }
}
