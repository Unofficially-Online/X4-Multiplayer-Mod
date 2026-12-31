//! A person of a ship's crew handed over for a mission: the hire map and the crew transfer to somebody else's ship
//! (menu_map.lua). X4 signals the mission's object with the mission's cue, the ship and the person's number aboard. The
//! person is no object, so Lua's SignalObject cannot carry them; the call travels as its own event and runs on every PC.
use core::ffi::CStr;

use x4::data::{controllable, ui_export};
use x4::{Address, CText, Row, registry};

use super::c_api::{self, OP_MISSION};
use super::references_encode::encode_reference;
use super::rows_write::write_row;
use super::sends_push::send;
use super::state::{STATE, bump};
use super::types::{OBJECTS, PERSON, REF};

/// X4's export.
pub const NAME: &CStr = c"SignalObjectWithNPCSeedAndMissionID";
/// The one signal X4's menus send with it (menu_map.lua, md/rml_deliver_crew.xml).
const SIGNAL: &CStr = c"npctemplate_mission_delivery";
/// The event's length: its number, three references, the person's number.
pub const BYTES: usize = 1 + 3 * REF + 8;
/// What the question who has them names behind the mission: the object, the ship, the person's number.
pub const NAMED: usize = 2 * REF + 8;
/// People looked at aboard one ship, at most.
const PEOPLE: usize = 4096;

/// X4's export as the apply calls it: the signalled object, the signal, the mission, the person, the ship.
pub type SignalFn = extern "C" fn(u64, CText, u64, u64, u64);

/// One such call on the wire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Handover {
    /// The mission's cue.
    pub mission: [u8; REF],
    /// The object the person goes to.
    pub object: [u8; REF],
    /// The ship the person is on.
    pub ship: [u8; REF],
    /// The person's number aboard.
    pub person: u64,
}

impl Handover {
    /// The event.
    pub fn encode(&self) -> [u8; BYTES] {
        let mut data = [0; BYTES];
        data[0] = PERSON;
        for (place, reference) in data[1..].chunks_mut(REF).zip([&self.mission, &self.object, &self.ship]) {
            place.copy_from_slice(reference);
        }
        data[BYTES - 8..].copy_from_slice(&self.person.to_le_bytes());
        data
    }

    /// The call of an event, None when it is none.
    pub fn decode(data: &[u8]) -> Option<Self> {
        let data: &[u8; BYTES] = data.try_into().ok().filter(|data: &&[u8; BYTES]| data[0] == PERSON)?;
        let reference = |i: usize| {
            let mut out = [0; REF];
            out.copy_from_slice(&data[1 + i * REF..][..REF]);
            out
        };
        let mut person = [0; 8];
        person.copy_from_slice(&data[BYTES - 8..]);
        Some(Self {
            mission: reference(0),
            object: reference(1),
            ship: reference(2),
            person: u64::from_le_bytes(person),
        })
    }
}

/// What the question who has them (asks_run) names of such an event behind its mission, and its length: the two objects
/// and the person's number; 0 for another event.
pub fn named(data: &[u8]) -> ([u8; OBJECTS * REF], usize) {
    let mut named = [0; OBJECTS * REF];
    let Some(call) = Handover::decode(data) else { return (named, 0) };
    named[..REF].copy_from_slice(&call.object);
    named[REF..2 * REF].copy_from_slice(&call.ship);
    named[2 * REF..NAMED].copy_from_slice(&call.person.to_le_bytes());
    (named, NAMED)
}

/// Whether everything a handover's question names is here: each object, and the person aboard the second one when a
/// number stands behind two of them. X4 does nothing for a person who is not aboard, so on a PC where they are not the
/// mission would stay open while it ends on the others.
pub fn all_here(named: &[u8]) -> bool {
    let (objects, person) = named.split_at(named.len() / REF * REF);
    if objects.chunks(REF).any(|object| c_api::component_here(object) == 0) {
        return false;
    }
    let Ok(person) = <[u8; 8]>::try_from(person) else { return person.is_empty() };
    let ship = objects.chunks(REF).nth(1).map_or(0, c_api::component_here);
    aboard(ship, u64::from_le_bytes(person))
}

/// Whether the person with this number is aboard the ship or station with runtime ID `ship`: X4's IsPerson.
fn aboard(ship: u64, person: u64) -> bool {
    registry::find(ship)
        .filter(|ship| ship.is_class(controllable::proposed::CLASS_CONTROLLABLE as i32) == Some(true))
        .is_some_and(|ship| listed(Address::of(ship).offset(controllable::proposed::PEOPLE), person))
}

/// Whether X4's list of people at `list` (its first and its end) holds the number `person`.
fn listed(list: Address, person: u64) -> bool {
    let Some([first, end]) = list.read::<[usize; 2]>() else { return false };
    (first..end)
        .step_by(controllable::proposed::PERSON_BYTES as usize)
        .take(PEOPLE)
        .any(|at| Address::new(at).read::<[u64; 4]>().is_some_and(|[_, seed, ..]| seed == person))
}

/// The menu's call as an event: true when it was sent, else the guard refuses it as before and the row says why.
pub fn capture(name: CText, frame: Address) -> bool {
    let refuse = |why: &'static CStr| {
        bump(&STATE.counts.unmapped);
        c_api::note_refusal(name, CText::of(why));
        false
    };
    let [object, signal, mission, person, ship] = [0, 1, 2, 3, 4].map(|i| c_api::guard_arg(frame, i));
    if c_api::texture_text(signal) != Some(SIGNAL.to_bytes()) || person == 0 {
        return refuse(c"argument");
    }
    let mut cue = [0; REF];
    if !encode_reference(&mut cue, mission) {
        return refuse(c"unmapped");
    }
    if !mission_of(c_api::capture_slot(), mission) {
        // Another player's mission: understood and not theirs, as the other calls refuse it. No call that got lost.
        c_api::note_refusal(name, CText::of(c"owner"));
        return false;
    }
    let (Some(object), Some(ship)) = (c_api::component_reference(object), c_api::component_reference(ship))
    else {
        return refuse(c"object");
    };
    let call = Handover { mission: cue, object, ship, person };
    if !send(OP_MISSION, &call.encode(), Some(&cue)) {
        return false;
    }
    bump(&STATE.counts.persons_sent);
    write_row(OP_MISSION, u32::from(PERSON), mission);
    true
}

/// Whether slot `slot` may hand somebody over for `mission`: its own one, or nobody's.
fn mission_of(slot: u32, mission: u64) -> bool {
    let owner = if c_api::missions_per_player() != 0 { c_api::mission_owner(mission) } else { 0 };
    owner == 0 || owner == slot
}

/// The call for `mission` (this PC's ID of the event's cue) in slot `slot`'s scope, as missions_apply runs the others: 1,
/// 0 with the reason in `what` when nothing ran, -1 stops.
pub fn apply(slot: u32, call: &Handover, mission: u64, what: &mut [u8]) -> i32 {
    let mut row = Row::begin(what);
    let (object, ship) = (c_api::component_here(&call.object), c_api::component_here(&call.ship));
    let nothing = if !mission_of(slot, mission) {
        ":owner"
    } else if object == 0 || ship == 0 || !aboard(ship, call.person) {
        // X4 does nothing for a person who left between the click and this step.
        ":gone"
    } else {
        ""
    };
    if !nothing.is_empty() {
        bump(&STATE.counts.gone);
        row.append_ctext(CText::of(NAME)).append_text(nothing);
        return 0;
    }
    let Some(signal) = STATE.signal_person.get() else {
        row.append_text("no_function");
        return -1;
    };
    if slot != 1 && c_api::call_enter(slot) == 0 {
        row.append_text("mpp_scope");
        return -1;
    }
    signal(object, CText::of(SIGNAL), mission, call.person, ship);
    if slot != 1 && c_api::call_leave(slot) == 0 {
        row.append_text("mpp_leave");
        return -1;
    }
    bump(&STATE.counts.applied);
    bump(&STATE.counts.persons_applied);
    row.append_ctext(CText::of(NAME))
        .append_text("(")
        .append_u64(object)
        .append_text(",")
        .append_u64(mission);
    row.append_text(",").append_u64(ship).append_text(")");
    1
}

/// X4's export in the image (arming).
pub fn use_image() {
    let function = &ui_export::proposed::function::FFI_SIGNAL_OBJECT_WITH_NPC_SEED_AND_MISSION_ID;
    STATE.signal_person.set(Some(function.as_c_fn()));
}

#[cfg(test)]
mod tests {
    use super::super::types::{KINDS, is_question};
    use super::*;

    const CALL: Handover =
        Handover { mission: [1; REF], object: [2; REF], ship: [3; REF], person: 0x1122_3344_5566_7788 };

    /// What the menu's PC sends is what every PC runs, and only the exact shape is read.
    #[test]
    fn a_handover_travels_whole() {
        let data = CALL.encode();
        assert_eq!(Handover::decode(&data), Some(CALL));
        let (asked, length) = named(&data);
        assert_eq!((length, &asked[..REF], &asked[REF..2 * REF]), (NAMED, &[2; REF][..], &[3; REF][..]));
        assert_eq!(asked[2 * REF..NAMED], CALL.person.to_le_bytes());
        assert!(Handover::decode(&data[..BYTES - 1]).is_none());
        let mut other = data;
        other[0] = PERSON - 1;
        assert!(Handover::decode(&other).is_none() && named(&other).1 == 0);
    }

    /// Only who stands in the ship's own list is aboard: X4's list is a first and an end, 32 bytes each, the number second.
    #[test]
    fn a_person_who_left_is_not_aboard() {
        let people: [[u64; 4]; 2] = [[1, 77, 0, 0], [1, 88, 0, 0]];
        let first = people.as_ptr() as usize;
        let list = |count: usize| [first, first + count * size_of::<[u64; 4]>()];
        let at = |list: &[usize; 2]| Address::new(list.as_ptr() as usize);
        assert!(listed(at(&list(2)), 77) && listed(at(&list(2)), 88));
        assert!(!listed(at(&list(1)), 88) && !listed(at(&list(0)), 77) && !listed(at(&list(2)), 1));
    }

    /// Its number is neither an export of the C table nor a question.
    #[test]
    fn a_handover_has_a_number_of_its_own() {
        assert!(usize::from(PERSON) >= KINDS && !is_question(&CALL.encode()));
    }
}
