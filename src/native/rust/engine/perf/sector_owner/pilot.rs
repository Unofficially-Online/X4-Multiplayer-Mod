//! The pilot of a ship that leaves an owned sector. Its scripts ran on the owner alone and stand elsewhere on the other
//! PCs. X4 has one way to start a pilot anew, which it takes whenever a ship gets another one: end the pilot's scripts,
//! then start the script that runs the first order of the ship's queue. Every PC does that in the step of the crossing,
//! for the ship that crosses and for every ship docked in it.
//! Other posts of a ship or a station have a script each, which X4 starts by its name when somebody gets the post: when a
//! sector is handed over (`travel`), every PC does the same.
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use x4::call::{IsClassByte, vtable_entry};
use x4::data::component::slot::IS_REAL_CLASS;
use x4::data::{
    ai_director, ai_order, ai_script_context, build_storage, class_id, component, controllable, entity,
    pilot_role, ship, std_string,
};
use x4::{Address, image, lockstep, require};

use super::orders::Called;
use super::{borders, built, sent_out};

/// Orders looked at in one queue, at most.
const ORDERS: usize = 64;
/// Parameters looked at in one order, at most.
const PARAMETERS: usize = 64;
/// Bytes of one parameter: its type, then what it holds.
const PARAMETER: usize = 16;
/// Bytes of an order's name looked at.
const NAME: usize = 32;
/// A text up to this long stands in the string itself.
const INLINE: usize = std_string::proposed::INLINE_CAPACITY as usize;
/// The four bytes of an order's marks (temporary, priority, override).
const ORDER_MARKS: usize = 0x28;
/// X4 looks for a post by the role's index, at most this many.
const ROLES: u64 = 64;
/// The posts of a ship or a station: X4's GetControlEntity reads them at the same place in both,
const POSTS: usize = ship::CONTROL_POSTS;
/// and the bytes of each: the person is in the second half.
const POST: usize = 16;

/// X4's AbortScriptsOnEntity: the director, the person, not killed, no reason, and four that stay 0.
type StopFn = extern "C" fn(Address, Address, u64, u64, u64, u64, u64, u64) -> u8;
/// X4's start of a pilot's first script, unless it runs already.
type StartFn = extern "C" fn(Address) -> u8;

/// (the director, a name): the script, 0 for none.
type FindFn = extern "C" fn(Address, *const Called) -> Address;
/// (the director, a name, the person).
type StartScriptFn = extern "C" fn(Address, *const Called, Address) -> u8;
/// (the director, a name, the person, the parameters, who calls).
type StartWithFn = extern "C" fn(Address, *const Called, Address, Address, Address) -> u8;

/// Who calls a script when no script does: the value X4 gives itself for that (0x31be558). It names the caller in what X4 logs.
static NOBODY: [u64; 2] = [0x1b, 0x113];

/// See `NOBODY`.
pub(super) fn nobody() -> Address {
    Address::new(NOBODY.as_ptr() as usize)
}

/// Pilots started anew with one ship, at most.
const PILOTS: usize = 128;
/// Parts looked into below each other, at most: ship, dock, bay, ship, and the same again.
const DEPTH: usize = 12;

/// The pilots of a ship and of the ships docked in it, by the keys of their ships.
/// WHERE A PLAYER SITS AT THE CONTROLS the pilot of the crew has his post still, but no script (`borders::is_flown`). He does
/// not begin (`each`), but his ship has its orders, and he keeps things in mind: these are told and made anew with all others
/// (`all`), as at the hand-over of a sector (`travel`), and the looks before an opening compare them. They were left out here.
/// MEASURED (row160-0562-suit-home): player 2 was out in his suit from 1,404 to 2,058, in a sector of his own PC, and came
/// into one with player 1 in it before 5,060. In eight looks his ship was otherwise in what is ordered and done there alone,
/// each put told nothing of it, and the sector opened so. He left the ship once more in 5,888, and in 6,019 a script about
/// orders took a number on one PC alone, and another such script on the other. READING, no log has it: the pilot of his crew
/// had worked on that one PC while he was out.
pub(super) struct Pilots {
    /// The key of the ship, its pilot, and whether a player flies it.
    list: [(u64, Address, bool); PILOTS],
    /// How many.
    count: usize,
    /// There were more.
    pub(super) more: bool,
}

impl Pilots {
    /// Those of `ship`; `key` names an object by its runtime ID, and what it does not name is left out.
    pub(super) fn of(ship: Address, key: impl Fn(u64) -> Option<u64>) -> Self {
        let mut own = Self::new();
        below(ship, DEPTH, &mut |object| own.add(object, &key));
        own.list[..own.count].sort_unstable_by_key(|&(ship, ..)| ship);
        own
    }

    /// None.
    pub(super) const fn new() -> Self {
        Self { list: [(0, Address::NULL, false); PILOTS], count: 0, more: false }
    }

    /// Add the pilot of `object` if it is a ship.
    fn add(&mut self, object: Address, key: &impl Fn(u64) -> Option<u64>) {
        if is_ship(object)
            && let Some(name) = object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(key)
            && let Some(pilot) = of(object)
        {
            self.put(name, pilot, borders::is_flown(object));
        }
    }

    /// `pilot` has the post in the ship with the key `ship`, which a player flies or not.
    pub(super) fn put(&mut self, ship: u64, pilot: Address, is_flown: bool) {
        match self.list.get_mut(self.count) {
            Some(own) => {
                *own = (ship, pilot, is_flown);
                self.count += 1;
            }
            None => self.more = true,
        }
    }

    /// The keys of all these ships.
    pub(super) fn ships(self) -> impl Iterator<Item = u64> {
        self.list.into_iter().take(self.count).map(|(ship, ..)| ship)
    }

    /// Each pilot who flies his ship, with its key, in the same order on every PC.
    pub(super) fn each(&self) -> impl Iterator<Item = (u64, Address)> + '_ {
        self.list[..self.count].iter().filter(|own| !own.2).map(|&(ship, pilot, _)| (ship, pilot))
    }

    /// The same with those in whose place a player sits.
    pub(super) fn all(&self) -> impl Iterator<Item = (u64, Address)> + '_ {
        self.list[..self.count].iter().map(|&(ship, pilot, _)| (ship, pilot))
    }

    /// A player flies the ship with the key `ship`, and it has a pilot.
    pub(super) fn is_flown(&self, ship: u64) -> bool {
        self.list[..self.count].iter().any(|own| own.0 == ship && own.2)
    }
}

/// `each` of `object` and of all that hangs on it now, `depth` below each other at most. X4 has a second list of all that,
/// for the picture, which follows a step behind: who had been let out of a dock in a crossing's step was in it still
/// (MEASURED in s68-fly, step 2,445, on the PC where it lay aboard: its pilot began anew there alone).
pub(super) fn below(object: Address, depth: usize, each: &mut impl FnMut(Address)) {
    each(object);
    if depth > 0 {
        built::children(object).for_each(|part| below(part, depth - 1, each));
    }
}

/// The number of the pilot's post.
pub(super) fn post() -> Option<u32> {
    let role = image::address(pilot_role::global::INSTANCE.rva).read::<Address>()?;
    let index = role.offset(pilot_role::proposed::INDEX).read::<u64>().filter(|&index| index < ROLES)?;
    Some(index as u32)
}

/// The person at the pilot's post of `ship`.
pub(super) fn of(ship: Address) -> Option<Address> {
    at_post(ship, post()?)
}

/// The person at the post `post` of a ship or a station.
pub(super) fn at_post(object: Address, post: u32) -> Option<Address> {
    let [first, end] = object.offset(POSTS).read::<[usize; 2]>()?;
    let at = first + post as usize * POST;
    (first != 0 && at < end)
        .then(|| Address::new(at + POST / 2).read::<Address>())
        .flatten()
        .filter(|person| !person.is_null())
}

/// Everybody at a post of a ship or a station, with the post's number.
pub(super) fn posts(object: Address) -> impl Iterator<Item = (u32, Address)> {
    let [first, end] = object.offset(POSTS).read::<[usize; 2]>().unwrap_or([0; 2]);
    let count = (end.wrapping_sub(first) / POST).min(ROLES as usize) as u32;
    (0..count).filter_map(move |post| at_post(object, post).map(|person| (post, person)))
}

/// `object` is a ship, a station or its build storage: these have posts.
pub(super) fn has_posts(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::CONTAINER as i32)) == Some(true)
}

/// `object` is a ship.
pub(super) fn is_ship(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::SHIP as i32)) == Some(true)
}

/// `object` is a ship or what is left of one: X4 says of a wreck that it is no ship, and keeps apart what it was made as.
pub(super) fn is_or_was_ship(object: Address) -> bool {
    let made = object.component().and_then(|own| vtable_entry::<IsClassByte>(own, IS_REAL_CLASS));
    made.is_some_and(|made| made(object.as_c().cast(), class_id::proposed::SHIP as i32) != 0)
}

/// The scripts X4 starts for somebody at a post who is no pilot, each without a parameter.
const SCRIPTS: [&[u8]; 7] = [
    b"engineer.ai",
    b"trade.station",
    b"fight.attack.object.station",
    b"build.buildstorage",
    b"build.shiptrader",
    b"fight.attack.object.medium",
    b"fight.attack.object.capital",
];

/// What has posts, as X4 tells them apart when it starts somebody there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// The build storage of a station,
    Storage,
    /// a station,
    Station,
    /// a ship,
    Small,
    /// and a ship of the two largest classes.
    Large,
}

/// From a person to the post they hold; 0 when they hold none.
const PERSON_POST: usize = entity::CONTROL_POST + size_of::<usize>();
/// From a post back to its name in X4's table of posts, as `post_name` makes it (READING, 0xe3a240: a node of the table is the
/// name and right behind it the post).
const POST_NAME: usize = size_of::<u64>();
/// Two marks of a post, and one of a ship or a station: with the latter X4 starts somebody only where the post has one of the former
/// (READING, 0x44d640).
const POST_MARKS: usize = 0x110;
/// See `POST_MARKS`.
const ONLY_MARKED: usize = 0x430;
/// The two largest classes of ships (READING, 0x7cefb0).
const LARGE: [i32; 2] = [0x5d, 0x5e];

/// The name of a post as X4's table has it.
pub(super) const fn post_name(text: &[u8]) -> u64 {
    let (mut name, mut at) = (0x811c_9dc5u64, 0);
    while at < text.len() {
        name = name.wrapping_mul(0x0100_0193) ^ text[at] as u64;
        at += 1;
    }
    name
}

/// The number of the script in `SCRIPTS` that X4 starts for whoever gets the post with this `name`. None: none, or none of these.
/// READING: 0x385820 a build storage, 0x7fc4e0 a station, 0x7cefb0 a ship.
pub(super) fn script_of(kind: Kind, name: u64) -> Option<u32> {
    const MANAGER: u64 = post_name(b"manager");
    const DEFENCE: u64 = post_name(b"defence");
    const ENGINEER: u64 = post_name(b"engineer");
    const TRADER: u64 = post_name(b"shiptrader");
    let script: &[u8] = match (kind, name) {
        (Kind::Storage, MANAGER) => b"build.buildstorage",
        (Kind::Storage, _) => return None,
        (Kind::Station, MANAGER) => b"trade.station",
        (Kind::Station, DEFENCE) => b"fight.attack.object.station",
        (Kind::Small, DEFENCE) => b"fight.attack.object.medium",
        (Kind::Large, DEFENCE) => b"fight.attack.object.capital",
        (_, ENGINEER) => b"engineer.ai",
        (_, TRADER) => b"build.shiptrader",
        _ => return None,
    };
    SCRIPTS.iter().position(|own| *own == script).map(|at| at as u32)
}

/// The script X4 would start for `person`, who holds a post of `object` and is no pilot, by its number. None: none. Aboard a ship only
/// while a player flies it or its pilot has one: in a world where nobody had lost any (MEASURED, 1 January 2027, 10:09 PM) 625 of 4,313 ships had a pilot
/// without, and a crew without; all other ships, stations and build storages had none such.
pub(super) fn due(object: Address, person: Address, works: &Works) -> Option<u32> {
    let is_steered =
        || borders::is_flown(object) || of(object).is_some_and(|pilot| works.of(pilot) != Work::None);
    let post = person.offset(PERSON_POST).read::<Address>().filter(|post| !post.is_null())?;
    let is = |class: i32| object.component().and_then(|own| own.is_class(class)) == Some(true);
    let kind = if object.read::<usize>() == Some(image::address(build_storage::global::VTABLE.rva).value()) {
        Kind::Storage
    } else if is(class_id::proposed::STATION as i32) {
        Kind::Station
    } else if !is_ship(object) || !is_steered() {
        return None;
    } else if LARGE.into_iter().any(is) {
        Kind::Large
    } else {
        Kind::Small
    };
    let is_marked = post.offset(POST_MARKS).read::<[u8; 2]>()? != [0; 2];
    if object.offset(ONLY_MARKED).read::<u8>()? != 0 && !is_marked {
        return None;
    }
    script_of(kind, Address::new(post.value().wrapping_sub(POST_NAME)).read::<u64>()?)
}

/// `object` is one of the smallest ships, which a station or another ship sends out.
pub(super) fn is_smallest(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(class_id::proposed::SHIP_XS as i32)) == Some(true)
}

/// What a person at a post does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Work {
    /// Nothing.
    None,
    /// The script with this number.
    Script(u32),
    /// Another script, which began otherwise.
    Other,
}

/// X4's own scripts for posts, as this session has them.
pub(super) struct Works([Address; SCRIPTS.len()]);

impl Works {
    /// Look them up; NULL for one X4 does not have.
    pub(super) fn find() -> Self {
        let director = image::load_global(&ai_director::global::INSTANCE);
        let find = ai_director::proposed::function::FIND_SCRIPT.as_c_fn::<FindFn>();
        Self(core::array::from_fn(|at| {
            if director.is_null() { Address::NULL } else { find(director, Called::of(SCRIPTS[at]).at()) }
        }))
    }

    /// What `person` does: the script that began first, whatever that one calls.
    pub(super) fn of(&self, person: Address) -> Work {
        let stack = person.offset(ai_director::proposed::PERSON_STACK as usize).read::<Address>();
        let first = stack
            .filter(|stack| !stack.is_null())
            .and_then(|stack| stack.offset(ai_director::proposed::STACK_FIRST as usize).read::<Address>())
            .filter(|first| !first.is_null());
        let Some(script) = first.and_then(|own| own.offset(ai_script_context::SCRIPT).read::<Address>())
        else {
            return Work::None;
        };
        if script.is_null() {
            return Work::None;
        }
        self.0.iter().position(|own| *own == script).map_or(Work::Other, |at| Work::Script(at as u32))
    }
}

/// Start the script `script` of `SCRIPTS` for `person`. False: there is none with this number, or X4 did not.
pub(super) fn start_script(person: Address, script: u32) -> bool {
    SCRIPTS.get(script as usize).is_some_and(|script| start_named(person, script))
}

/// Start the script `name` for `person`, without a parameter. False: X4 did not.
pub(super) fn start_named(person: Address, name: &[u8]) -> bool {
    let director = image::load_global(&ai_director::global::INSTANCE);
    let start = ai_director::proposed::function::START_SCRIPT.as_c_fn::<StartScriptFn>();
    !director.is_null() && start(director, Called::of(name).at(), person) != 0
}

/// Start the script `name` for `person` with the parameters in X4's map `given`. False: X4 did not.
pub(super) fn start_with(person: Address, name: &[u8], given: Address) -> bool {
    let director = image::load_global(&ai_director::global::INSTANCE);
    let start = ai_director::proposed::function::START_SCRIPT_WITH.as_c_fn::<StartWithFn>();
    let nobody = nobody();
    !director.is_null() && start(director, Called::of(name).at(), person, given, nobody) != 0
}

/// X4's functions this file calls by name are those we know.
pub(super) fn prepared() -> bool {
    [
        &ai_director::proposed::function::FIND_SCRIPT,
        &ai_director::proposed::function::START_SCRIPT,
        &ai_director::proposed::function::START_SCRIPT_WITH,
    ]
    .into_iter()
    .all(require::pin_ok)
}

/// The scripts of a pilot are ended now, on the frame thread.
static STOPS: AtomicBool = AtomicBool::new(false);

/// End the scripts of `pilot`. The order they were at goes on when it starts anew.
pub(super) fn stop(pilot: Address) {
    if let Some(director) = image::address(ai_director::global::INSTANCE.rva).read::<Address>() {
        let stop = ai_director::proposed::function::ABORT_SCRIPTS_ON_ENTITY.as_c_fn::<StopFn>();
        STOPS.store(true, Relaxed);
        stop(director, pilot, 0, 0, 0, 0, 0, 0);
        STOPS.store(false, Relaxed);
    }
}

/// See `STOPS`.
pub(super) fn stops() -> bool {
    STOPS.load(Relaxed)
}

/// Start `pilot`, who has no script, anew: with what he was sent out for, else with the first order of its ship.
pub(super) fn start(pilot: Address) {
    if !sent_out::goes_on(pilot) {
        ai_director::proposed::function::START_PILOT.as_c_fn::<StartFn>()(pilot);
    }
}

/// What the orders of `ship` look like: which one runs, then the name, state, marks and parameters' types of each in the
/// queue and of the order the ship falls back to.
/// Two PCs with the same queue have the same number; what a parameter holds is not in it.
pub(super) fn queue(ship: Address) -> u64 {
    let mut mark = 0;
    let mut add = |word: u64| mark = lockstep::mix(mark ^ word);
    add(ship.offset(controllable::CURRENT_ORDER_INDEX).read::<u64>().unwrap_or(0));
    let last = ship.offset(controllable::DEFAULT_ORDER).read::<Address>().filter(|order| !order.is_null());
    for order in pointers(ship.offset(controllable::ORDERS), ORDERS).chain(last) {
        add(name(order).unwrap_or(0));
        add(u64::from(order.offset(ai_order::STATE).read::<u32>().unwrap_or(0)));
        add(u64::from(order.offset(ORDER_MARKS).read::<u32>().unwrap_or(0)));
        let parameters = order.offset(ai_order::proposed::PARAMETERS).read::<Address>();
        let [first, end] = parameters.and_then(Address::read::<[usize; 2]>).unwrap_or([0; 2]);
        for at in (first..end).step_by(PARAMETER).take(PARAMETERS) {
            add(u64::from(Address::new(at).read::<u32>().unwrap_or(0)));
        }
        add(1);
    }
    mark
}

/// The pointers in X4's vector at `vector`, at most `most`.
fn pointers(vector: Address, most: usize) -> impl Iterator<Item = Address> {
    let [first, end] = vector.read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end)
        .step_by(size_of::<usize>())
        .take(most)
        .filter_map(|at| Address::new(at).read::<Address>())
        .filter(|at| !at.is_null())
}

/// A number made of the name in the definition of `order`.
fn name(order: Address) -> Option<u64> {
    let text = order.offset(ai_order::proposed::DEFINITION).read::<Address>()?;
    let [length, room] = text.offset(std_string::SIZE).read::<[usize; 2]>()?;
    let text = if room > INLINE { text.read::<Address>()? } else { text };
    let mut name = 0;
    for at in 0..length.min(NAME) {
        name = lockstep::mix(name ^ u64::from(text.offset(at).read::<u8>()?));
    }
    Some(name)
}
