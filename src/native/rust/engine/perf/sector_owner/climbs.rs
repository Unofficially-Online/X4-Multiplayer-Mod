//! The links above a ship of an owned sector, for a script from outside. X4 works out where a ship is by climbing from
//! it to the space it is asked for, and each link adds its own place. The ship's own link says what was told (`told`),
//! from what the ship was told to hang on. But X4 climbed on by what it hangs on HERE: a ship that has flown into the
//! next zone since got the place in the old one and the offset of the new one, as far off as the two zones are from
//! each other. That is so on the owner's PC for some seconds after each change of zone, on the others at other times
//! (MEASURED, s58-fly, steps 1,369 to 1,561: the distances of a faction's ships unequal ten times, and one ship had
//! 'arrived' on one PC only; s58-long: 15 times).
//!
//! X4 works a distance out in six functions that call each other. They ask two others, and these calls lead here:
//! - `from`, the place of an object in a space: it begins at a stand-in for the ship that hangs on what was told.
//! - `common`, the first space two objects are both in, where X4 measures. Two ships in one zone here may have been
//!   told to be in two. If one of them was told, it is the sector, on every PC.
//!
//! A script asks for that space by name, too (`commoncontext`). There it must be the first one, not just the same one on
//! every PC: the story that sends people on their way takes somebody across space in a pod where that is a zone or a
//! sector, and lets them walk where it is a ship. So a script's word goes its own way (`word`): up from both, each ship on
//! what was told, to the first thing that is above both. It got the old zone on one PC and the new one on the other for
//! somebody on board of a ship that had flown from one into the next, when asked about them and that ship itself (MEASURED,
//! near96-first, step 1,474; near97-first, step 1,512; nothing parted by it there). `sown_cl_words` and `_words_sum` are
//! the same on every PC, `_words_else` counts where the answer here would have been another one.
//!
//! A script's own places ask `from` too: `<position object=..>` of more than fifty actions, `<orientation>`, the safe
//! position and one property. An escort takes its leader's place so (`create_position`), and flew to another one on each
//! PC, 51 to 55 km apart (MEASURED, m69q-host, steps 1,305 to 1,865: five moves of three ships, all of them escorts).
//!
//! A highway stands where its frame lies, which is elsewhere on each PC, and by it X4 works out where those are who ride
//! there: on the way up from it the climb goes by a stand-in with one frame for all (`roads::as_told`).
//!
//! Somebody on board of a ship, or a ship in another one, is where that ship was told to be: the climb is cut at each ship it
//! comes by (`ship_on_way`), first to that ship, then on from there as from the ship itself. X4 takes one link after the
//! other and keeps nothing else, so that two climbs give what one does, to the last bit (READING). Without it X4 climbed
//! on from the ship by what it hangs on HERE. `sown_cl_aboard`, each PC's own, counts the cuts. MEASURED in hl01-near,
//! step 1,145: the place of a player's person on board of a ship on a highway was 2.3 cm apart on two PCs.
//!
//! Somebody near a player, and a player on foot, is where they were told to be (`persons`, `afoot`), when a script's own place asks
//! for them: a mission that looks for what is near `player.entity` got it as they stood here. MEASURED (docks11-walk, 0511): 18 cm
//! apart in 1,484, as player 1 walked on a dock; and 12.1 m from 3,041 on, as they sat. `sown_cl_people` counts these and is the same on
//! every PC.
//!
//! A rock that was mined lies where it was told to lie, in the frame of its sector (`mined`).
//!
//! THE SPACE CAN BE SUCH A SHIP ITSELF: where something is as a ship sees it (`relativeposition`, `relativerotation`, the four
//! questions how a ship lies to its bay, how far something is from its hull). X4 comes down to the ship by the same links, so
//! there it is the stand-in too (`seen_by`), but for what is on board of it. MEASURED (docks19-again, second round, 2,331): the
//! marshal of a bay asked how a ship lies to it to wave it in; on one PC alone it hung on something else than told, by then
//! (six looks, `sown_tv_moved`), and he waved another way there; from 2,383 on the shared numbers were apart. That X4 turned it
//! by the frame of what it hung on is READING. `sown_cl_seen`, each PC's own, counts these stand-ins.
//! How a ship lies to its bay goes by the bay's platform as it stands, too, and that moves only where the picture shows it
//! (READING; `region_camera` found the same for a trade's traffic). A script gets it with the platform at rest, on every
//! PC. `sown_cl_docks` and `_docks_sum` are the same on every PC, or this does not do what it says.
//!
//! The two functions themselves stay X4's: others look at their bytes while the game runs.
//! `sown_cl_from` and `sown_cl_common` count the turns taken; they need not be equal, each PC takes them where its
//! ships flew on. `sown_cl_aside` counts climbs to a space that is only on the way from here: they go X4's way.
//! Not covered: a script that asks for a distance in the frame of a zone; two ships on one highway that see each other from
//! different links; the actions that ask for a place in their own way (some 30: a gate's approach, where to park for a trade, a
//! line of sight); and somebody near a player whom a script asks another one's common space with: they are where they are
//! here.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, docking_bay, thread_state};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, image, tls};

use super::events::count;
use super::hangs::{parent_of, runtime_of, told_over};
use super::{
    Decides, answers, asks, decides, laid_out, leave, local, looks, mined, moves, on_ropes, persons, roads,
    told,
};

/// X4's function that works out an object's place in a space: the object, the place before and after, the time, the
/// space, a yes or no.
pub(super) type FromFn = extern "C" fn(usize, usize, f64, usize, usize);
/// X4's function that finds the first space two objects are in: the object, the answer, the other object, whether a
/// space to stop at counts, and three more.
type CommonFn = extern "C" fn(usize, usize, usize, usize, usize, usize, usize) -> usize;
/// Where the first stands,
pub(super) const FROM: Function = component::function::TRANSFORM_RELATIVE_TO;
/// and the second.
const COMMON: Function = Function::new(0x3d_8cd0, 0, c"", c"component.common_space");
/// X4's function for where a ship is to be in a bay: the bay, the place, the ship, the space, whether the platform counts as
/// it stands, whether the ship is turned round, the time.
type DockFn = extern "C" fn(usize, usize, usize, usize, u8, u8, f64);
/// Where that stands.
const DOCK: Function = docking_bay::proposed::pin::SHIP_PLACE;

/// A call of X4's at `at` to `target`.
const fn call(at: u32, target: &Function) -> facts::Site {
    facts::Site::new(at, &[], None, target.rva, SiteKind::Call, 0)
}

/// Calls of `FROM` for a distance,
const FROMS: usize = 9;
/// for a place,
const PLACES: usize = 7;
/// of `COMMON` for a distance,
const COMMONS: usize = 4;
/// for a script's word,
const WORDS_OF: usize = 1;
/// and of `DOCK`.
const DOCKS_OF: usize = 1;
/// Those five,
const KINDS: [usize; 5] = [FROMS, PLACES, COMMONS, WORDS_OF, DOCKS_OF];
/// and all of them.
const ALL: usize = FROMS + PLACES + COMMONS + WORDS_OF + DOCKS_OF;
/// The calls themselves, in that order.
static CALLS: [facts::Site; ALL] = [
    // the ship itself: the distance, its square
    call(0x3e_034d, &FROM),
    call(0x3e_05d6, &FROM),
    // a point in another space: the distance, its square
    call(0x3e_0888, &FROM),
    call(0x3e_0d72, &FROM),
    // the other object: the distance, its square
    call(0x3e_14b1, &FROM),
    call(0x3e_1c81, &FROM),
    // from its hull: of anything, and two of a ship
    call(0x3e_2762, &FROM),
    call(0x74_717b, &FROM),
    call(0x74_74b7, &FROM),
    // a script's place of an object: `<position>` and `<orientation>`,
    call(0xc6_fb48, &FROM),
    call(0xc7_0a83, &FROM),
    // where it is safe: around an object, and the way there and back,
    call(0xc7_28a9, &FROM),
    call(0xc7_2a7a, &FROM),
    call(0xc7_2b76, &FROM),
    // of one object as another sees it, in an action and by a property,
    call(0xc6_a05d, &FROM),
    call(0xcf_3444, &FROM),
    // the common space: the distance of a point, its square; of an object, its square;
    call(0x3e_07bf, &COMMON),
    call(0x3e_0cac, &COMMON),
    call(0x3e_138c, &COMMON),
    call(0x3e_1b5c, &COMMON),
    // a script's word for it,
    call(0xcf_6e9f, &COMMON),
    // and how a ship lies to its bay
    call(0xd0_2aca, &DOCK),
];

/// Links between an object and its sector, at most.
const LINKS: usize = 32;
/// Words of an object up to what it hangs on, and that.
const WORDS: usize = component::PARENT.offset / 8 + 1;
/// The numbers the log of a test has for the place of an object a script asked for (`asks`),
const PLACE: u32 = 0x4007;
/// for the space it asked in, with the object,
const IN_SPACE: u32 = 0x4008;
/// for the place it had there before, which the object's own is put on,
const BEFORE: u32 = 0x4009;
/// for the one it got,
const AFTER: u32 = 0x400a;
/// and for how a ship lies to its bay: the answer itself.
const AT_DOCK: u32 = 0x400c;
/// Stand-ins of `common` in use at one time, at most: X4 reads one before it asks again.
const NESTED: usize = 8;

/// Climbs that began at what was told,
static CLIMBED: AtomicU64 = AtomicU64::new(0);
/// and that did not, because their space is only on the way from here.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Climbs cut at a ship that somebody or something is on board of.
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// Climbs down to a ship that began at what it was told to hang on.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// Scripts every PC runs asked how a ship lies to its bay, one of them in an owned sector,
static DOCKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of all the answers: both the same on every PC.
static DOCKS_SUM: AtomicU64 = AtomicU64::new(0);
/// Common spaces that became the sector.
static SECTORS: AtomicU64 = AtomicU64::new(0);
/// Places of objects in owned sectors that scripts every PC runs have asked for,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and one number made of all the answers: both the same on every PC, or such a script goes another way.
static ANSWERS: AtomicU64 = AtomicU64::new(0);
/// Those of a person or a player on foot, who were told to be there: the same on every PC.
static PEOPLE: AtomicU64 = AtomicU64::new(0);
/// The words for a common space scripts every PC runs have got in owned sectors,
static WORDS_ASKED: AtomicU64 = AtomicU64::new(0);
/// and one number made of them: both the same on every PC.
static WORDS_SUM: AtomicU64 = AtomicU64::new(0);
/// Words that are not what X4 would have said here.
static WORDS_ELSE: AtomicU64 = AtomicU64::new(0);
/// The stand-ins for `common`, one after the other: they hang on a sector and are nothing else.
static STAND_INS: [Cell<[usize; WORDS]>; NESTED] = [const { Cell::new([0; WORDS]) }; NESTED];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Which way a climb goes that begins at a ship hung on `told` for everybody and on `here` on this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Climb {
    /// Both are the same: X4's own.
    Same,
    /// From what was told.
    Told,
    /// X4's own, though the ship was told to hang elsewhere: the space is above `here` alone.
    Here,
}

/// See `Climb`; `is_above` says whether the space is on the way up from there.
pub(super) fn climb<T: Copy + PartialEq>(told: T, here: T, is_above: impl Fn(T) -> bool) -> Climb {
    if told == here {
        Climb::Same
    } else if is_above(here) && !is_above(told) {
        Climb::Here
    } else {
        Climb::Told
    }
}

/// `space` is `own` or on the way up from it.
fn is_over(own: Address, space: Address) -> bool {
    let up = |at: &Address| Some(parent_of(*at)).filter(|up| !up.is_null());
    let all = core::iter::successors(Some(own).filter(|own| !own.is_null()), up);
    all.take(LINKS).any(|at| at == space)
}

/// The first ship behind `own` on the way up to `space`; `over` says what each hangs on. None: there is none, or that way
/// does not lead there.
pub(super) fn ship_on_way<T: Copy + PartialEq>(
    own: T,
    space: T,
    over: impl Fn(T) -> Option<T>,
    is_ship: impl Fn(T) -> bool,
) -> Option<T> {
    let way = || core::iter::successors(over(own), |&at| over(at)).take(LINKS);
    way().find(|&at| at == space)?;
    way().take_while(|&at| at != space).find(|&at| is_ship(at))
}

/// A script from outside asks for the place of the object at `object`, on any thread, and its sector has an owner.
fn is_as_told(object: usize) -> bool {
    object != 0
        && told::is_outside()
        && super::may_decide()
        && decides(local::sector_key(object)) != Decides::Everyone
}

/// Where the climb from `own`, in a sector with an owner, to the space `space` begins for a script from outside, and the
/// space it is to come to.
fn begins(own: Address, space: Address) -> [usize; 2] {
    let as_is = [own.value(), space.value()];
    if laid_out::is_highway(own) {
        let is_up = space != own && is_over(own, space);
        return if is_up { [roads::as_told(own).value(), space.value()] } else { as_is };
    }
    // A rock whose end all PCs hear of now: it lay where its owner had it.
    if let Some((sector, at)) = mined::lies(own).filter(|(sector, _)| is_over(*sector, space)) {
        return [told::lies(own, sector, at), space.value()];
    }
    let is_ship = told::is_or_was_ship(own);
    let told = if is_ship { told::parent_told(own, local::sector_key(own.value())) } else { None };
    let Some(Some(up)) = told else {
        return as_is;
    };
    // A space within the ship is as far from it wherever the ship is.
    if is_over(space, own) {
        return as_is;
    }
    let way = climb(up, parent_of(own), |at| is_over(at, space));
    match way {
        Climb::Same => {}
        Climb::Here => {
            count(&ASIDE);
            return as_is;
        }
        Climb::Told => count(&CLIMBED),
    }
    if laid_out::is_highway(up) && is_over(up, space) {
        let road = roads::as_told(up);
        let to = if space == up { road } else { space };
        return [told::hang(own, road), to.value()];
    }
    if way == Climb::Told { [told::hang(own, up), space.value()] } else { as_is }
}

/// What the ship a place is seen from hangs on instead of what it hangs on here: `told`, or if that is a highway its `road`;
/// None: X4 comes to the ship itself. What is `on_board` is where it is there, wherever the ship is.
pub(super) fn seen_on<T: PartialEq>(told: T, here: &T, road: Option<T>, on_board: bool) -> Option<T> {
    if on_board { None } else { road.or_else(|| Some(told).filter(|told| told != here)) }
}

/// The space X4 is to work out the place of the object at `object` in, for a script from outside: for a ship in a sector with
/// an owner one that hangs on what it was told.
fn seen_by(object: usize, space: usize) -> usize {
    let own = Address::new(space);
    if object == 0 || !is_as_told(space) || !told::is_or_was_ship(own) {
        return space;
    }
    let Some(Some(up)) = told::parent_told(own, local::sector_key(space)) else {
        return space;
    };
    let way = || core::iter::successors(Some(Address::new(object)), |&at| hangs_on(at)).take(LINKS);
    let is_under = |over: Address| way().any(|at| at == over);
    let road = (laid_out::is_highway(up) && !is_under(up)).then(|| roads::as_told(up));
    seen_on(up, &parent_of(own), road, is_under(own)).map_or(space, |up| {
        count(&SEEN);
        told::hang(own, up)
    })
}

/// X4's distances ask for the place of an object in a space.
extern "C" fn from(object: usize, place: usize, time: f64, space: usize, more: usize) {
    let go = |own: usize, to: usize| FROM.as_c_fn::<FromFn>()(own, place, time, to, more);
    if !told::is_outside() {
        return go(object, space);
    }
    let space = seen_by(object, space);
    if !is_as_told(object) {
        return go(object, space);
    }
    let (mut own, space) = (Address::new(object), Address::new(space));
    while let Some(ship) = ship_on_way(own, space, hangs_on, told::is_or_was_ship) {
        count(&ABOARD);
        // As told to that ship, not to the space: here the space can be above `own` and not above that ship.
        go(begins(own, ship)[0], ship.value());
        own = ship;
    }
    let [own, to] = begins(own, space);
    go(own, to);
}

/// A script asks how the ship at `ship` lies to its bay: the place it is to have there, as `space` sees it.
extern "C" fn at_dock(bay: usize, place: usize, ship: usize, space: usize, moves: u8, back: u8, time: f64) {
    let is_told = is_as_told(bay) || is_as_told(space);
    let ask = |space: usize, moves: u8| DOCK.as_c_fn::<DockFn>()(bay, place, ship, space, moves, back, time);
    if is_told {
        // As the bay sees it, then by our way from there: a bay on a carrier is where the carrier was told to be.
        ask(bay, 0);
        from(bay, place, time, space, 0);
    } else {
        ask(space, moves);
    }
    if is_told && told::is_common() && !answers::asking() {
        let at = Address::new(place).load_plain::<[u32; 16]>();
        // where it is, then how it is turned; the fourth of each row says nothing
        let at = at.as_chunks::<4>().0.iter().fold(back.into(), |sum, &[x, y, z, _]| with(sum, [x, y, z]));
        count(&DOCKS);
        DOCKS_SUM.store(moves::more(DOCKS_SUM.load(Relaxed), at), Relaxed);
        if asks::wanted() {
            asks::answered(0, ship, AT_DOCK, at);
        }
    }
}

/// Who a script asks for, at `object`, as they were told to be: a stand-in for a person or a player in a sector with an owner. As they
/// are here, when the space is only on the way up from here, as the room they have left.
fn as_told(object: usize, space: usize) -> usize {
    if !is_as_told(object) {
        return object;
    }
    let own = Address::new(object);
    let told = persons::asked_for(own);
    if told == own || !goes_as_told(|from| is_over(from, Address::new(space)), own, told) {
        return object;
    }
    PEOPLE.fetch_add(u64::from(told::is_common()), Relaxed);
    told.value()
}

/// A climb from somebody begins at where they were `told` to be, and not `here`; `leads` says whether the way up from there comes to
/// the space.
pub(super) fn goes_as_told<T>(leads: impl Fn(T) -> bool, here: T, told: T) -> bool {
    leads(told) || !leads(here)
}

/// A script asks for the place of an object in a space.
extern "C" fn place_of(object: usize, place: usize, time: f64, space: usize, more: usize) {
    let read = || Address::new(place).load_plain::<[u32; 3]>();
    let before = asks::wanted().then(read);
    from(as_told(object, space), place, time, space, more);
    if object != 0
        && told::is_outside()
        && told::is_common()
        && !answers::asking()
        && decides(local::sector_key(object)) != Decides::Everyone
    {
        count(&ASKED);
        let at = read();
        ANSWERS.store(with(ANSWERS.load(Relaxed), at), Relaxed);
        if let Some(before) = before {
            note_place([object, space], before, at);
        }
    }
}

/// Where `pose`, as the object sees it, is in `space` by `way`, and how it is turned. None: that is no place.
fn posed(mut pose: [f32; 16], way: impl FnOnce(usize, f64)) -> Option<[f32; 16]> {
    let now = tls::block_load::<f64>(thread_state::GAME_TIME)?;
    way(pose.as_mut_ptr().expose_provenance(), now);
    pose[..3].iter().all(|own| own.is_finite()).then_some(pose)
}

/// Where the live `object`, or what lies at `pose` as it sees it, was told to be in `space`, for something every PC does.
pub(super) fn as_everybody(object: Address, pose: [f32; 16], space: Address) -> Option<[f32; 3]> {
    let told = |place, now| told::for_every_pc(|| from(object.value(), place, now, space.value(), 0));
    posed(pose, told).map(|[x, y, z, ..]| [x, y, z])
}

/// The same as this PC has it, and how it is turned.
pub(super) fn as_here(object: Address, pose: [f32; 16], space: Address) -> Option<[f32; 16]> {
    let go = FROM.as_c_fn::<FromFn>();
    posed(pose, |place, now| told::for_us(|| go(object.value(), place, now, space.value(), 0)))
}

/// The place `at` in the sum of all.
fn with(sum: u64, at: [u32; 3]) -> u64 {
    at.into_iter().fold(sum, |sum, own| moves::more(sum, own.into()))
}

/// A test's log gets whose place that was, in which space, what went in and came out, and the script: the sum of all says
/// only that one was another one (hl99-near, step 855: a mine field; its questions were alike on both PCs).
fn note_place([object, space]: [usize; 2], before: [u32; 3], at: [u32; 3]) {
    asks::answered(0, object, PLACE, with(0, at));
    asks::placed(BEFORE, before);
    asks::placed(AFTER, at);
    if space != 0 {
        let key = leave::key_by_all(runtime_of(Address::new(object))).unwrap_or(0);
        asks::answered(0, space, IN_SPACE, key);
    }
    looks::flight_seen(object, PLACE);
}

/// From where X4 looks for the first space that the objects at `object` and `other` are both in, on any thread:
/// `object`, or something that hangs on their sector.
fn looks_from(object: usize, other: usize) -> usize {
    if object == 0 || other == 0 || !told::is_outside() || !super::may_decide() {
        return object;
    }
    let sector = local::sector_key(object);
    if decides(sector) == Decides::Everyone || local::sector_key(other) != sector {
        return object;
    }
    // Nothing was told of what this PC alone has on a rope: for the others it is no ship.
    let is_told_of = |own: &Address| !on_ropes::is_waiting(runtime_of(*own));
    let ships = [object, other].map(|at| told_over(Address::new(at)).filter(is_told_of));
    let is_told = |ship: Address| matches!(told::parent_told(ship, sector), Some(Some(_)));
    let Some(space) = local::sector_of(object).filter(|own| ![object, other].contains(&own.value())) else {
        return object;
    };
    // Two things of one ship are as far from each other wherever it is.
    if ships[0] == ships[1] || !ships.into_iter().flatten().any(is_told) {
        return object;
    }
    count(&SECTORS);
    hung_on(space)
}

/// X4's distances ask for the first space two objects are both in.
extern "C" fn common(
    object: usize,
    answer: usize,
    other: usize,
    stops: usize,
    a: usize,
    b: usize,
    c: usize,
) -> usize {
    let own = if stops & 0xff == 0 { looks_from(object, other) } else { object };
    let [own, other] = if told::is_outside() { [own, other].map(on_ropes::as_others) } else { [own, other] };
    COMMON.as_c_fn::<CommonFn>()(own, answer, other, stops, a, b, c)
}

/// The first thing above both `one` and `other`; `over` says what each hangs on. X4's own function finds the same by what
/// they hang on here.
pub(super) fn first_above<T: Copy + PartialEq>(one: T, other: T, over: impl Fn(T) -> Option<T>) -> Option<T> {
    let up = |own: T| core::iter::successors(over(own), |&at| over(at)).take(LINKS);
    let mut others = [None; LINKS];
    others.iter_mut().zip(up(other)).for_each(|(to, at)| *to = Some(at));
    up(one).find(|&at| others.contains(&Some(at)))
}

/// What the object at `own` hangs on for everybody: a ship of an owned sector on what was told.
fn hangs_on(own: Address) -> Option<Address> {
    let sector = if told::is_or_was_ship(own) { local::sector_key(own.value()) } else { 0 };
    let is_owned = sector != 0 && decides(sector) != Decides::Everyone;
    let told = if is_owned { told::hung_on(own, sector) } else { None };
    Some(told.unwrap_or_else(|| parent_of(own))).filter(|up| !up.is_null())
}

/// A script asks for the first space two objects are both in.
extern "C" fn word(
    object: usize,
    answer: usize,
    other: usize,
    stops: usize,
    a: usize,
    end: usize,
    b: usize,
) -> usize {
    let is_plain = [stops, a, b].into_iter().all(|own| own & 0xff == 0) && end == 0;
    let is_owned = |own: usize| own != 0 && decides(local::sector_key(own)) != Decides::Everyone;
    let is_told = is_plain && ![object, other].contains(&0) && told::is_outside() && super::may_decide();
    if !is_told || ![object, other].into_iter().any(is_owned) {
        return COMMON.as_c_fn::<CommonFn>()(object, answer, other, stops, a, end, b);
    }
    let [one, two] = [object, other].map(Address::new);
    let space = first_above(one, two, hangs_on);
    if told::is_common() && !answers::asking() {
        let key = |own: Address| leave::key_by_all(runtime_of(own)).unwrap_or(0);
        count(&WORDS_ASKED);
        let sum =
            [key(one), key(two), space.map_or(0, key)].into_iter().fold(WORDS_SUM.load(Relaxed), moves::more);
        WORDS_SUM.store(sum, Relaxed);
        let here = first_above(one, two, |own| Some(parent_of(own)).filter(|up| !up.is_null()));
        WORDS_ELSE.fetch_add(u64::from(here != space), Relaxed);
    }
    Address::new(answer).store_plain::<Address>(space.unwrap_or(Address::NULL));
    answer
}

/// The next stand-in: it hangs on the space at `space`.
pub(super) fn hung_on(space: Address) -> usize {
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % NESTED];
    let mut own = [0; WORDS];
    own[WORDS - 1] = space.value();
    place.set(own);
    core::ptr::from_ref(place).expose_provenance()
}

/// The places of `CALLS`.
static SITES: [Site; ALL] = [const { Site::new() }; ALL];
/// What they call: the ways to `from`, `place_of`, `common`, `word` and `at_dock`.
static STUBS: Cell<Option<[Stub<4096>; 5]>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// All places are ours.
const OURS: u32 = 1;
/// At least one could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Which of `KINDS` the call number `at` is.
pub(super) fn kind_of(at: usize) -> usize {
    let end = |of: usize| KINDS[..=of].iter().sum::<usize>();
    (0..KINDS.len() - 1).filter(|&of| at >= end(of)).count()
}

/// Each calls that of `codes` which is of its kind.
fn aim(codes: Option<[Code; 5]>) {
    for (i, (site, fact)) in SITES.iter().zip(&CALLS).enumerate() {
        site.aim_call(fact, c"sector_owner_climbs", codes.map(|codes| codes[kind_of(i)]));
    }
}

/// All places are ours, or none.
fn install() -> bool {
    if ![FROM.rva, COMMON.rva, DOCK.rva].into_iter().all(image::mapped) {
        return false;
    }
    aim(None);
    let near =
        |code: Code| Stub::near(&CALLS[0], code, |code: Code| SITES.iter().all(|site| site.reaches(code)));
    let ways = || {
        let [from, place_of] = [from as FromFn, place_of as FromFn].map(|own| near(Code::of(own)));
        let [common, word] = [common as CommonFn, word as CommonFn].map(|own| near(Code::of(own)));
        let at_dock = near(Code::of(at_dock as DockFn));
        Some([from?, place_of?, common?, word?, at_dock?])
    };
    let Some(stubs) = STUBS.get().or_else(ways) else {
        return false;
    };
    STUBS.set(Some(stubs));
    aim(Some(stubs.map(|stub| stub.code())));
    Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: all places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITES).restore()
}

/// Distances count along this PC's own ways, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &ANSWERS, &PEOPLE, &WORDS_ASKED, &WORDS_SUM, &WORDS_ELSE, &DOCKS, &DOCKS_SUM]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_cl_people", PEOPLE.load(Relaxed));
    row.u64("sown_cl_seen", SEEN.load(Relaxed));
    row.u64("sown_cl_docks", DOCKS.load(Relaxed)).hex_u64("sown_cl_docks_sum", DOCKS_SUM.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn place_fields(row: &mut Row<'_>) {
    row.u64("sown_cl_places", ASKED.load(Relaxed));
    row.hex_u64("sown_cl_places_sum", ANSWERS.load(Relaxed));
    row.u64("sown_cl_words", WORDS_ASKED.load(Relaxed));
    row.hex_u64("sown_cl_words_sum", WORDS_SUM.load(Relaxed));
    row.u64("sown_cl_words_else", WORDS_ELSE.load(Relaxed));
    row.u64("sown_cl_aboard", ABOARD.load(Relaxed));
}

/// The part of PERF_REST.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_cl_state", STATE.load(Relaxed));
    row.u64("sown_cl_from", CLIMBED.load(Relaxed));
    row.u64("sown_cl_common", SECTORS.load(Relaxed));
    row.u64("sown_cl_aside", ASIDE.load(Relaxed));
}
