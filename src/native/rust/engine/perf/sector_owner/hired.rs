//! WHO GETS A NEW POST: a player makes somebody a captain, a manager or one of the service crew, hires them, or moves people from
//! ship to ship (row 507 of sharing). X4 looks whether that one is aboard, then posts an event on the player
//! (event_player_assigned_hired_actor), and a mission's script does all of it: lets the one who was there go, makes the person
//! out of the crew's list, puts them at the post. The event belongs to the sector of the ship or station that gets them (`theirs`):
//! where that has an owner, its owner keeps the event and tells it with the sector's turn, and every PC, the owner too, hears that.
//!
//! IT HAD LOST THE PERSON AND THE POST. The event names somebody without a body by a list of two, the ship they are aboard and
//! their seed (type 0x14, 0xcd3f10), and the post (0x4d) or the role (0x4c) by its address in X4's tables (READING, 0xcbc100).
//! `values` knew none of the three and told "nothing". MEASURED (a game of players, 0.29.9.2, two PCs): a player tried seven times
//! to give a new ship a captain. X4 took each click, and some steps later the script failed each time on that player's PC, for it
//! was given no post; on the PC that works the sector out it failed with the same line in the two tries whose rows were looked at
//! (clicks in 16,019 and 17,353, the script in 16,027 and 17,359). So no player could assign anybody in a sector with an owner,
//! whoever that was, their own PC too (READING). Now the three go with the event (`values`), and the script gets on every PC in
//! the same step what X4 had given it. NOT SHOWN: that the script goes on to its end then.
//!
//! IT IS TOLD AND NOT HEARD AT ONCE, though every PC does the click in one step: X4 posts it only where the person is aboard, so a
//! PC whose list was another one would hear it alone, or not at all. With the told event the owner says it for all.
//! Then each PC's script looks for the seed in its own list. Nothing else compares these lists, and a script that runs on the
//! owner's PC alone may have taken somebody from one (`people`, not covered): so a PC without the person would do nothing where the
//! others make a captain. Every PC looks before its script does, and says so; it changes nothing.
//!
//! `sown_ev_hired`: such events that came by a turn and that a script heard here; of them `sown_ev_hired_lacks`, goal 0: the person
//! was not aboard, `sown_ev_hired_void`, goal 0: they name nobody or no post. All three are the same on every PC: `_lacks` above 0
//! on all of them alike is somebody who went elsewhere in the steps between, on one alone is a crew that is another one there.
//! `sown_ev_hired_last`: the last ones who were not aboard, `step:key of the ship or station:seed`, each PC's own.
//! Not covered: what X4 tells in a sector that is everybody's (each PC hears that by itself, and it is not counted); somebody who
//! has a body that not every PC has.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::controllable::proposed::{CLASS_CONTROLLABLE, PEOPLE};
use x4::data::{value, value_list};
use x4::{Address, Row, gate, registry};

use super::events::count;
use super::lasts::Lasts;
use super::values::{PERSON, POST, ROLE, VALUE};
use super::{leave, people};

/// The event: nothing, the person, the ship or station that gets them, the post or the role.
pub(super) const HIRED: u32 = 0x5ff;
/// Which of its values is the person,
const WHO: usize = 1;
/// and which the post or the role.
const AS_WHAT: usize = 3;

/// Told events that a script heard: the same on every PC;
static HEARD: AtomicU64 = AtomicU64::new(0);
/// of them those about somebody who was not aboard,
static LACKS: AtomicU64 = AtomicU64::new(0);
/// and those without a person or a post.
static VOID: AtomicU64 = AtomicU64::new(0);
/// The last of `LACKS`: the step, the key of the ship or station, the seed.
static LAST: Lasts<3, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&HEARD, &LACKS, &VOID].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_ev_hired", HEARD.load(Relaxed)).u64("sown_ev_hired_lacks", LACKS.load(Relaxed));
    row.u64("sown_ev_hired_void", VOID.load(Relaxed));
    LAST.field(row, "sown_ev_hired_last");
}

/// What such an event says here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hired {
    /// Who it is and as what, and that one is there.
    Whole,
    /// The ship or station with this runtime ID, 0: there is none, has nobody aboard with this seed.
    Lacks(u64, u64),
    /// It names nobody or no post.
    Void,
}

/// A script is about to hear a told event of this kind, whose values stand from `first` on.
pub(super) fn heard(first: Address) {
    count(&HEARD);
    match of(first, has) {
        Hired::Whole => {}
        Hired::Lacks(object, seed) => {
            count(&LACKS);
            LAST.add([gate::tick(), leave::key_by_all(object).unwrap_or(0), seed]);
        }
        Hired::Void => count(&VOID),
    }
}

/// What the event says whose values stand from `first` on; `has`: the object with this runtime ID has somebody aboard with this seed.
pub(super) fn of(first: Address, has: impl Fn(u64, u64) -> bool) -> Hired {
    let own = |n: usize| first.offset(n * VALUE).load_plain::<[u64; 2]>();
    let [kind, held] = own(WHO);
    if !matches!(own(AS_WHAT)[0] as u32, POST | ROLE) {
        return Hired::Void;
    }
    match kind as u32 {
        value::TYPE_COMPONENT => Hired::Whole,
        value::proposed::TYPE_LIST => match named(Address::new(held as usize)) {
            None => Hired::Void,
            Some((object, seed)) if has(object, seed) => Hired::Whole,
            Some((object, seed)) => Hired::Lacks(object, seed),
        },
        _ => Hired::Void,
    }
}

/// Whom the list at `list` names: the runtime ID of what they are aboard, 0: this PC does not have it, and their seed. None: it
/// names nobody.
fn named(list: Address) -> Option<(u64, u64)> {
    let [first, last] = list.offset(value_list::proposed::VALUES).load_plain::<[usize; 2]>();
    if last.wrapping_sub(first) != 2 * VALUE {
        return None;
    }
    let [what, object, who, seed] = Address::new(first).load_plain::<[u64; 4]>();
    let object = if what as u32 == value::TYPE_COMPONENT { object } else { 0 };
    (who as u32 == PERSON).then_some((object, seed))
}

/// See `of`.
fn has(object: u64, seed: u64) -> bool {
    Some(object)
        .filter(|&own| own != 0)
        .and_then(registry::find)
        .filter(|own| own.is_class(CLASS_CONTROLLABLE as i32) == Some(true))
        .is_some_and(|own| is_aboard(Address::of(own).offset(PEOPLE), seed))
}

/// Somebody with this seed is in X4's list of people at `list`.
pub(super) fn is_aboard(list: Address, seed: u64) -> bool {
    people::aboard(list).any(|(own, _)| own == seed)
}
