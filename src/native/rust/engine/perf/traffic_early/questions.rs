//! What X4's traffic pass asks the factions, beside a player's own company. The pass has five such questions, all of the
//! kind "how does this one stand to that one": two where a zone's lanes are built (0x8ae7b0, 0x8b9520), three where a
//! ship is chosen for a lane (the job quota's 0x89d840).
//! A client whose player has a company of their own exchanges it with the player faction while its menus and its picture
//! are made (faction_present). X4 keeps the relations by the factions' addresses, which that leaves alone; what changes
//! for the pass is X4's word of who the player's faction is, and it only says whose of the two lists is read when the
//! first of the pair belongs to the player. So a question about any other object goes to X4 as ever. One about an object
//! of the player faction or of any player's company is answered here, as X4's code does it (0x3e9500, 0x3e9650) but with the simulation's own player
//! faction. Nobody waits: a lane net is built under its own lock, which the drawing takes too.
//! The answer given here counts on every PC. While X4's word is the simulation's, X4 is asked as well: te_wrong= the two
//! were unlike, has to be 0. Mode 1, with nothing beside the pass, compares every question that way.
//! X4's look-up (0x474330) takes an entry whose time is over out of a faction's list, without a lock, and then reads the
//! lasting one behind it. The menus ask the same lists on the frame thread, so while a pass is out nobody takes one out:
//! the entry stays for the next look behind the join, and every answer is the same.
use core::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{faction, faction_table};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::Site;
use x4::{Address, Cell, Row, image};

use super::posts;
use crate::players::factions::faction_present::{self, COMPANIES as SLOTS};

/// Does this object stand so to that one? The third argument is not read.
type Pair = extern "C" fn(usize, usize, usize, f64) -> u8;
/// The same with a range of relations given.
type Ranged = extern "C" fn(usize, usize, i32, i32, f64) -> u8;
/// This faction's entry out of this list.
type TakeOut = extern "C" fn(usize, usize);

/// Object to object.
const TO_OBJECT: u32 = 0x005b_e2d0;
/// Object to faction.
const TO_FACTION: u32 = 0x0015_3580;
/// Object to object, in a given range.
const IN_RANGE: u32 = 0x0034_f1e0;
/// The range the first two ask for, and its side.
const RANGE: (i32, i32) = (3, -1);
/// The range an object without an owner is in.
const NO_OWNER: i32 = 9;

/// A component's relation to an object (slot 739), as every object has it; people have another.
const RELATION_TO_OBJECT: u32 = 0x003e_9500;
/// A component's relation to a faction (slot 738), likewise.
const RELATION_TO_FACTION: u32 = 0x003e_9650;
/// A faction's relation to another in its own list.
const LISTED: u32 = 0x0047_4330;
/// An entry whose time is over, taken out of a faction's list.
const TAKE_OUT: u32 = 0x0046_67b0;
/// A relation in a range of the table's.
const WITHIN: u32 = 0x0015_1350;
/// Where a faction keeps its relations.
const RELATIONS: usize = 0x280;
/// The list in them.
const LIST: usize = 0x10;

/// Slot of an object: its owner (708).
const SLOT_OWNER: usize = 0x1620;
/// The owner it shows (706).
const SLOT_SHOWN: usize = 0x1610;
/// What it belongs to (716).
const SLOT_HOLDER: usize = 0x1660;
/// Its relation to a faction (738).
const SLOT_TO_FACTION: usize = 0x1710;
/// Its relation to an object (739).
const SLOT_TO_OBJECT: usize = 0x1718;
/// More steps from an object to the last one it belongs to than X4 has.
const STEPS: usize = 8;

/// How many calls: the pass's five, and the look-up's own that takes an entry out.
const CALLS: usize = 6;
/// One of them.
const fn call(at: u32, target: u32) -> facts::Site {
    facts::Site::new(at, &[], None, target, SiteKind::Call, 0)
}
/// Where they are (9.00 RVA).
static FACTS: [facts::Site; CALLS] = [
    call(0x008b_984f, TO_OBJECT),
    call(0x0089_dad4, TO_OBJECT),
    call(0x0089_db5f, TO_FACTION),
    call(0x0089_db83, TO_FACTION),
    call(0x008a_f3e2, IN_RANGE),
    call(0x0047_43c8, TAKE_OUT),
];
/// Their patches.
static SITES: [Site; CALLS] = [const { Site::new() }; CALLS];
/// The jump each of them calls (`STUBS`).
const JUMPS: [usize; CALLS] = [0, 0, 1, 1, 2, 3];
/// The jumps (kept across sessions).
static STUBS: [Cell<Option<posts::Jump>>; 4] = [const { Cell::new(None) }; 4];

/// The simulation's player faction, then every other player's own company or 0.
static COMPANIES: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];
/// Questions of the passes begun by the step; answered here; compared with X4's; unlike; not to be answered here;
/// entries left in a list.
static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// Nothing counted (the arm).
pub(super) fn reset() {
    for word in COMPANIES.iter().chain(&COUNTS) {
        word.store(0, Relaxed);
    }
}

/// The calls are ours. False: one of them is not X4's; nothing stays changed.
pub(super) fn arm() -> bool {
    let codes = [
        Code::of(to_object as Pair),
        Code::of(to_faction as Pair),
        Code::of(in_range as Ranged),
        Code::of(take_out as TakeOut),
    ];
    let calls = SITES.iter().zip(&FACTS).enumerate();
    let done = calls.fold(true, |done, (n, (site, fact))| {
        done && posts::take(site, fact, &STUBS[JUMPS[n]], codes[JUMPS[n]])
    });
    if !done {
        let _ = restore();
    }
    done
}

/// X4's calls back. False: someone else changed one.
pub(super) fn restore() -> bool {
    posts::give_back(&SITES)
}

/// All of them are ours.
pub(super) fn owned() -> bool {
    SITES.iter().all(Site::owned)
}

/// As `posts::original_view`: the region camera asks for the lanes' 0x8b9520 again in every running game.
pub(super) fn original_view(rva: u32, copy: &mut [u8]) {
    posts::view(&SITES, &FACTS, rva, copy);
}

/// A pass is about to begin (frame thread, no scope open): whose the players' factions are.
pub(super) fn begin() {
    for (word, faction) in COMPANIES.iter().zip(faction_present::companies()) {
        word.store(faction.value() as u64, Release);
    }
}

/// What a question asks of X4's world.
trait World {
    /// The object's owner; 0: none.
    fn owner(&self, object: usize) -> usize;
    /// The owner it shows (a cover's, when it has one).
    fn shown(&self, object: usize) -> usize;
    /// What it belongs to, itself when it stands alone; 0: nothing.
    fn holder(&self, object: usize) -> usize;
    /// Its relations are a component's.
    fn plain(&self, object: usize) -> bool;
    /// `of`'s relation to `other`, in its own list.
    fn listed(&self, of: usize, other: usize, time: f64) -> f32;
    /// The relation lies in the range.
    fn within(&self, relation: f32, range: (i32, i32)) -> u8;
}

/// The running X4.
struct Game;

/// One of an object's answers without arguments.
fn ask(object: usize, slot: usize) -> usize {
    entry(object, slot).as_c_fn::<extern "C" fn(usize) -> usize>().map_or(0, |own| own(object))
}

/// The object's function in this slot.
fn entry(object: usize, slot: usize) -> Address {
    Address::new(object).load_plain::<Address>().offset(slot).load_plain::<Address>()
}

impl World for Game {
    fn owner(&self, object: usize) -> usize {
        ask(object, SLOT_OWNER)
    }
    fn shown(&self, object: usize) -> usize {
        ask(object, SLOT_SHOWN)
    }
    fn holder(&self, object: usize) -> usize {
        let mut out = 0usize;
        if let Some(own) = entry(object, SLOT_HOLDER).as_c_fn::<extern "C" fn(usize, *mut usize) -> usize>() {
            own(object, &raw mut out);
        }
        out
    }
    fn plain(&self, object: usize) -> bool {
        entry(object, SLOT_TO_OBJECT) == image::address(RELATION_TO_OBJECT)
            && entry(object, SLOT_TO_FACTION) == image::address(RELATION_TO_FACTION)
    }
    fn listed(&self, of: usize, other: usize, time: f64) -> f32 {
        let list = Address::new(of).offset(RELATIONS).load_plain::<Address>().offset(LIST).value();
        let own = image::address(LISTED).as_c_fn::<extern "C" fn(usize, usize, f64) -> f32>();
        own.map_or(0.0, |own| own(list, other, time))
    }
    fn within(&self, relation: f32, (range, side): (i32, i32)) -> u8 {
        let table = image::address(faction_table::global::INSTANCE.rva).load_plain::<usize>();
        let own = image::address(WITHIN).as_c_fn::<extern "C" fn(usize, f32, i32, i32) -> u8>();
        own.map_or(0, |own| own(table, relation, range, side))
    }
}

/// Whom an object is compared with.
#[derive(Clone, Copy)]
enum To {
    /// With an object.
    Object(usize),
    /// With a faction.
    Faction(usize),
}

/// One question.
#[derive(Clone, Copy)]
struct Question {
    /// The object asked about.
    this: usize,
    /// Whom it is compared with.
    to: To,
    /// The range of relations asked for, and its side.
    range: (i32, i32),
    /// The time of the question.
    time: f64,
}

/// The last one an object belongs to (0: none): the one whose owner X4 asks. None: not found in a few steps, or one on
/// the way has other relations than a component.
fn settled(world: &impl World, object: usize) -> Option<usize> {
    let mut at = object;
    for _ in 0..STEPS {
        if at == 0 {
            return Some(0);
        }
        if !world.plain(at) {
            return None;
        }
        let next = world.holder(at);
        if next == at {
            return Some(at);
        }
        at = next;
    }
    None
}

/// X4's relation of an object to a faction (0x3e9650), `player` being the player's faction.
fn relation_to_faction(
    world: &impl World,
    this: usize,
    other: usize,
    time: f64,
    player: usize,
) -> Option<f32> {
    if other == 0 {
        return Some(0.0);
    }
    let this = settled(world, this)?;
    let owner = if this == 0 { 0 } else { world.owner(this) };
    if owner == 0 {
        return Some(0.0);
    }
    if owner == other {
        return Some(1.0);
    }
    let shown = world.shown(this);
    Some(match shown {
        0 => 0.0,
        _ if shown == other => 1.0,
        _ if owner == player => world.listed(other, shown, time),
        _ => world.listed(shown, other, time),
    })
}

/// X4's relation of an object to an object (0x3e9500), `player` being the player's faction.
fn relation_to_object(
    world: &impl World,
    this: usize,
    other: usize,
    time: f64,
    player: usize,
) -> Option<f32> {
    if other == 0 {
        return Some(0.0);
    }
    let this = settled(world, this)?;
    let owner = if this == 0 { 0 } else { world.owner(this) };
    let other = if owner == 0 { 0 } else { world.holder(other) };
    let others = if other == 0 { 0 } else { world.owner(other) };
    if others == 0 {
        return Some(0.0);
    }
    if owner == others {
        return Some(1.0);
    }
    let shown = world.shown(this);
    if shown == 0 {
        return Some(0.0);
    }
    if owner == player {
        return relation_to_faction(world, other, shown, time, player);
    }
    Some(match world.shown(other) {
        0 => 0.0,
        same if same == shown => 1.0,
        theirs => world.listed(shown, theirs, time),
    })
}

/// X4's answer to the question, `player` being the player's faction. None: not one that can be given here.
fn answer(world: &impl World, question: Question, player: usize) -> Option<u8> {
    let Question { this, to, range, time } = question;
    if world.owner(this) == 0 {
        return Some(u8::from(range.0 == NO_OWNER));
    }
    let relation = match to {
        To::Object(other) => relation_to_object(world, this, other, time, player)?,
        To::Faction(other) => relation_to_faction(world, this, other, time, player)?,
    };
    Some(world.within(relation, range))
}

/// X4's word of who the player's faction is changes the answer: the object belongs to one of these, or that is not
/// found out.
fn concerned(world: &impl World, this: usize, companies: &[usize]) -> bool {
    match settled(world, this) {
        Some(0) => false,
        Some(this) => companies.contains(&world.owner(this)),
        None => true,
    }
}

/// The question answered, `x4` X4's own way.
fn put(question: Question, x4: impl FnOnce() -> u8) -> u8 {
    if !super::works_for() {
        return x4();
    }
    let count = |n: usize| COUNTS[n].fetch_add(1, Relaxed);
    count(0);
    let companies: [usize; SLOTS] = core::array::from_fn(|n| COMPANIES[n].load(Acquire) as usize);
    let player = companies[0];
    let ours = companies[1..].iter().any(|own| *own != 0) && concerned(&Game, question.this, &companies);
    if player == 0 || !(ours || super::nothing_beside()) {
        return x4();
    }
    let Some(here) = answer(&Game, question, player) else {
        count(4);
        return x4();
    };
    if ours {
        count(1);
    }
    let word = || image::address(faction::global::PLAYER_FACTION.rva).load_plain::<usize>() == player;
    if ours && !word() {
        return here;
    }
    let theirs = x4();
    if word() {
        count(2);
        if theirs != here {
            count(3);
        }
    }
    // The same rule on every PC, whatever the comparison said.
    if ours { here } else { theirs }
}

/// In X4's place, any thread: a faction's entry whose time is over stays in the list while a pass is out.
extern "C" fn take_out(list: usize, faction: usize) {
    if super::out() {
        COUNTS[5].fetch_add(1, Relaxed);
    } else if let Some(own) = image::address(TAKE_OUT).as_c_fn::<TakeOut>() {
        own(list, faction);
    }
}

/// In X4's place, any thread: object to object.
extern "C" fn to_object(this: usize, other: usize, spare: usize, time: f64) -> u8 {
    put(Question { this, to: To::Object(other), range: RANGE, time }, || {
        image::address(TO_OBJECT).as_c_fn::<Pair>().map_or(0, |own| own(this, other, spare, time))
    })
}

/// In X4's place, any thread: object to faction.
extern "C" fn to_faction(this: usize, other: usize, spare: usize, time: f64) -> u8 {
    put(Question { this, to: To::Faction(other), range: RANGE, time }, || {
        image::address(TO_FACTION).as_c_fn::<Pair>().map_or(0, |own| own(this, other, spare, time))
    })
}

/// In X4's place, any thread: object to object, in a range of relations.
extern "C" fn in_range(this: usize, other: usize, range: i32, side: i32, time: f64) -> u8 {
    put(Question { this, to: To::Object(other), range: (range, side), time }, || {
        image::address(IN_RANGE).as_c_fn::<Ranged>().map_or(0, |own| own(this, other, range, side, time))
    })
}

/// The row's part: te_asked= questions / answered here / compared with X4's; te_wrong= of those unlike / not to be
/// answered here (both have to be 0); te_kept= entries left in a list whose time was over.
pub(super) fn fields(row: &mut Row<'_>) {
    let [asked, here, compared, wrong, left, kept] = [0, 1, 2, 3, 4, 5].map(|n| COUNTS[n].load(Relaxed));
    row.u64("te_asked", asked).append_text("/").append_u64(here).append_text("/").append_u64(compared);
    row.u64("te_wrong", wrong).append_text("/").append_u64(left);
    row.u64("te_kept", kept);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: usize = 11;
    const OWN: usize = 12;
    const OTHER: usize = 13;
    const COVER: usize = 14;

    /// Objects 1..=5 of the player, the own company, another, the player under a cover, nobody; 6 belongs to 1, 7 is a
    /// person, 8 and 9 belong to each other. A listed relation tells whose list was read for whom.
    struct Small;
    impl World for Small {
        fn owner(&self, object: usize) -> usize {
            [0, PLAYER, OWN, OTHER, PLAYER, 0, PLAYER, OTHER, OTHER, OTHER][object]
        }
        fn shown(&self, object: usize) -> usize {
            if object == 4 { COVER } else { self.owner(object) }
        }
        fn holder(&self, object: usize) -> usize {
            [0, 1, 2, 3, 4, 5, 1, 7, 9, 8][object]
        }
        fn plain(&self, object: usize) -> bool {
            object != 7
        }
        fn listed(&self, of: usize, other: usize, _: f64) -> f32 {
            (of * 100 + other) as f32
        }
        fn within(&self, relation: f32, _: (i32, i32)) -> u8 {
            u8::from(relation > 0.0)
        }
    }

    /// Whose list is read: the other's when the first belongs to the player, its own otherwise; the faction asked for is
    /// the owner shown.
    #[test]
    fn the_list_x4_reads() {
        let to = |this, other| relation_to_object(&Small, this, other, 0.0, PLAYER);
        assert_eq!(to(1, 3), Some(1311.0)); // the player's: the other's list
        assert_eq!(to(6, 3), Some(1311.0)); // a part of it
        assert_eq!(to(3, 1), Some(1311.0)); // the other's own list
        assert_eq!(to(2, 3), Some(1213.0)); // the own company's own list
        assert_eq!(to(2, 1), Some(1211.0));
        assert_eq!(to(1, 2), Some(1211.0));
        assert_eq!(to(4, 3), Some(1314.0)); // under a cover
        assert_eq!((to(1, 6), to(1, 4)), (Some(1.0), Some(1.0))); // one owner
        assert_eq!((to(5, 1), to(1, 5), to(1, 0)), (Some(0.0), Some(0.0), Some(0.0)));
        // X4's word exchanged: the player's object reads its own list, the own company's the other's.
        let exchanged = |this, other| relation_to_object(&Small, this, other, 0.0, OWN);
        assert_eq!((exchanged(1, 3), exchanged(2, 3)), (Some(1113.0), Some(1312.0)));
        assert_eq!(exchanged(3, 1), to(3, 1)); // any other's is the same
    }

    /// To a faction: the same rule, one step shorter.
    #[test]
    fn to_a_faction() {
        let to = |this, other| relation_to_faction(&Small, this, other, 0.0, PLAYER);
        assert_eq!((to(1, OTHER), to(3, PLAYER)), (Some(1311.0), Some(1311.0)));
        assert_eq!((to(4, COVER), to(4, OTHER), to(3, OTHER)), (Some(1.0), Some(1314.0), Some(1.0)));
        assert_eq!((to(1, 0), to(5, OTHER)), (Some(0.0), Some(0.0)));
    }

    /// Only an object of one of the two is concerned; a person or a ring is, and has no answer here.
    #[test]
    fn who_is_concerned() {
        let is = |this| concerned(&Small, this, &[PLAYER, OWN]);
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8].map(is), [true, true, false, true, false, true, true, true]);
        let ask = |this, range| {
            answer(&Small, Question { this, to: To::Object(3), range: (range, -1), time: 0.0 }, PLAYER)
        };
        assert_eq!([ask(7, 3), ask(8, 3), ask(1, 3)], [None, None, Some(1)]);
        assert_eq!([ask(5, 3), ask(5, NO_OWNER)], [Some(0), Some(1)]);
    }

    /// On another thread than the pass's the question goes straight to X4 and counts nothing.
    #[test]
    fn others_ask_as_ever() {
        let before = COUNTS[0].load(Relaxed);
        assert_eq!(put(Question { this: 0, to: To::Object(0), range: RANGE, time: 0.0 }, || 7), 7);
        assert_eq!(COUNTS[0].load(Relaxed), before);
    }
}
