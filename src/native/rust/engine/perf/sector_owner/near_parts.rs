//! THE SECOND BODY OF A SHIP SOMEBODY IS NEAR HAS ALL ITS PARTS ON EVERY PC, TOO (rows 531, 421; `far_parts` has the far ones).
//! The second body is the one a bullet meets, and a bullet pushes: where it meets, and it meets a part in another place than
//! the hull behind it. X4 puts the parts of what hangs on a ship into that body when it makes one for a near ship, and later as
//! the level of each such thing goes over 9 (READING, 0x51b730, 0x753480, 0x747760). Its level is not the ship's: X4 hands the
//! ship's new one on, and a thing that works out its own gets what it works out (0x3d5880). So at the edge of near a ship can
//! come back to 9 and its guns, engines and shields stay at 8, and then their parts are not put in again.
//! MEASURED (bodies497-0595w1, both logs and rings): a corvette flew in b8469 behind its hand-over. In 12,820 it went from 9 to
//! 8 on PC 2 alone, its things with it, and its second body from 29 parts to the hull; in 12,845 it went back to 9 and not one
//! of its things followed (of another ship of that size all did). The sector opened so. In 12,991 the same bullet hit it on
//! both PCs, and in that step its turning alone was otherwise, by two last digits: of all ships it was the first and only one,
//! and the PCs parted.
//! Row 421 has seen one ship's turning alone go otherwise by last digits before; that those were this is INFERENCE.
//!
//! So where every PC has the parts of a body posed in the same step, in a place that is everybody's (`poses`), X4 first hands
//! the level of each near ship on once more, by the rule it has, so that what hangs on it has the same one everywhere, now and
//! when the ship gets far. Then the parts of each thing that is still below 9 go out of the second body and in again: with its
//! ship at 9 X4 puts in all of them. Nothing of it is drawn. What has a body of its own, a room or a docked ship, is let be:
//! scripts listen to how near somebody is to those.
//! A THING AT 9 OR MORE MAY HAVE NO PART IN IT EITHER (row 554). X4 puts them in only as a level goes over 9 while the thing is in
//! the world (`far_parts` has the reading), and a ship that changes its zone, or is put by what an owner told, is out of it for
//! a moment: so its things come to 9 and more, and the second body keeps the hull alone. MEASURED (fightin2-0595wt2-rope-red,
//! both logs): a battle's corvette, near on both PCs as its sector opened in 2,173, had the hull alone in its second body on PC 2
//! in every posing to 2,345 and more parts on PC 1, as had two more of 33 ships; `sown_np_sum` was unlike in the first row behind
//! the opening, with nothing missing by the levels (`sown_np_parts` 0). In 2,508 two bullets hit that corvette on PC 1 and one on
//! PC 2, and it was the first thing of the world to move otherwise. So what has no part at all in the second body gets its parts from X4
//! as well, whatever its level; X4 puts none in for a thing that has none. `sown_np_bare`: things at 9 or more that had none and got
//! some, each PC's own, above 0 this was needed; their parts are in `sown_np_parts`. `X4MP_NEAR_BARE=0`: by the level alone,
//! as before, for a counter-proof. The same on every PC.
//! `sown_np_ships`: near ships, but for those somebody walks in or whose doors still move (`poses` leaves these out of its
//! numbers, too: one PC poses them more often), and `sown_np_sum`, one number of which, when, the levels of their things, those
//! above 9 as 9, and how many parts their second bodies have behind it: the same on every PC. MEASURED (arms533-0595w7): with
//! the levels as they are it was unlike from 5,224 on, with all parts alike; above 9 X4 puts in all parts, whatever the level. Each PC's own: `sown_np_levels`, things that got another
//! level by this; `sown_np_parts`, parts that were missing: above 0 on one PC alone says that it was needed; `sown_np_us`, the
//! longest for one ship.
//! `sown_np_full` must stay 0: there was no room, or a part was of nothing, and the ship was left as it was.
//! `X4MP_NEAR_PARTS=0`: all is counted and nothing done, for a counter-proof. The same on every PC.
//! Not covered: a sector that only flies, for a ship can be near on one PC alone there; and other things with a second body.
//! `X4MP_TEST_NEAR_BARE=n`, tests only and for one player's PC: the second body of the next n such ships loses the parts of all
//! that hangs on them on this PC, before all that. MEASURED (the three hours on 0595w13 and the pair bare531-0595w14, 975 near ships) why: no game met it by
//! itself. `sown_np_test`: ships it was done to. With the cure the sum stays alike, with `X4MP_NEAR_BARE=0` it does not.
//! MEASURED (bare531t-0595w16-on, both logs): with the cure eleven of these twelve were as on the other PC again, and one small fighter
//! was not. So the test says what did not come back as it was: `sown_np_back`, things that have another number of parts in the
//! body behind it than before it, and of the last one `sown_np_back_key` and `sown_np_back_how`: from the left where its class's
//! table lies in X4, eight hex digits, its level, two, its parts before and its parts behind, three each.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::x_phys_child_shape::proposed::function::TAKE_OUT;
use x4::data::{class_id, component, physics_record, positional};
use x4::{Address, Cell, Row, gate, lockstep, net, os, registry};

use super::events::count;
use super::far_parts::{NEAR, PutFn, TakeFn, parts_in, says};
use super::pieces::us_since;
use super::{built, hangs, inert, known, leave, local, pilot, poses, turns};

/// X4's own: whether a thing is so.
type IsFn = extern "C" fn(Address) -> u8;

/// The switch.
const SWITCH: &CStr = c"X4MP_NEAR_PARTS";
/// The one for what has no part in, whatever its level.
const BARE_SWITCH: &CStr = c"X4MP_NEAR_BARE";
/// The one for a test.
const TEST: &CStr = c"X4MP_TEST_NEAR_BARE";
/// In the table of a thing's functions: whether it works out its own level (0x3d5880 asks),
const HAS_OWN_LEVEL: usize = 702 * 8;
/// in that of whatever has a place: whether it can be solid (0x796050),
const CAN_BE_SOLID: usize = 872 * 8;
/// and whether it has a body of its own (0x795e90).
const HAS_OWN_BODY: usize = 874 * 8;
/// `SetAttention` with this one: what has a level of its own works it out.
const ANEW: u32 = 1;
/// The things on one ship, at most, how deep they hang on each other,
const MOST: usize = 1 << 10;
const DEEP: usize = 8;
/// and the parts of one thing,
const PARTS: usize = 1 << 10;
/// and of all.
const ALL_PARTS: usize = 1 << 12;
/// What the number is made of, "X4LNEARP".
const DOMAIN: u64 = 0x5834_4c4e_4541_5250;

/// The things on the ship at work, by runtime ID, each behind what it hangs on,
static THINGS: [Cell<u64>; MOST] = [const { Cell::new(0) }; MOST];
/// and where the parts of one of them stand in the body.
static PLACES: [Cell<usize>; PARTS] = [const { Cell::new(0) }; PARTS];
/// What each part of that body is of.
static HELD: [Cell<u64>; ALL_PARTS] = [const { Cell::new(0) }; ALL_PARTS];

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `BARE_SWITCH`.
static BARE_TOO: AtomicBool = AtomicBool::new(true);
/// Ships `TEST` still means.
static TO_BARE: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SHIPS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static LEVELS: AtomicU64 = AtomicU64::new(0);
static MISSING: AtomicU64 = AtomicU64::new(0);
static BARE: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
static US: AtomicU64 = AtomicU64::new(0);
static TESTED: AtomicU64 = AtomicU64::new(0);
/// What did not come back as it was behind a test: see the head.
static BACK: AtomicU64 = AtomicU64::new(0);
static BACK_KEY: AtomicU64 = AtomicU64::new(0);
static BACK_HOW: AtomicU64 = AtomicU64::new(0);
/// What each part of the body was of before a test.
static WERE: [Cell<u64>; ALL_PARTS] = [const { Cell::new(0) }; ALL_PARTS];

/// Another session begins.
pub(super) fn forget() {
    for (name, is_on) in [(SWITCH, &IS_ON), (BARE_SWITCH, &BARE_TOO)] {
        let mut text = [0; 4];
        let length = net::environment_variable(name, &mut text);
        is_on.store(!(length == 1 && text[0] == b'0'), Relaxed);
    }
    TO_BARE.store(turns::number(TEST).unwrap_or(0), Relaxed);
    let back = [&BACK, &BACK_KEY, &BACK_HOW];
    let all = [&SHIPS, &SUM, &LEVELS, &MISSING, &BARE, &FULL, &US, &TESTED].into_iter().chain(back);
    all.for_each(|own| own.store(0, Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_np_ships", SHIPS.load(Relaxed)).hex64("sown_np_sum", SUM.load(Relaxed));
    row.u64("sown_np_levels", LEVELS.load(Relaxed)).u64("sown_np_parts", MISSING.load(Relaxed));
    row.u64("sown_np_full", FULL.load(Relaxed)).u64("sown_np_us", US.load(Relaxed));
    row.u64("sown_np_bare", BARE.load(Relaxed)).u64("sown_np_test", TESTED.load(Relaxed));
    row.u64("sown_np_back", BACK.load(Relaxed)).hex_u64("sown_np_back_key", BACK_KEY.load(Relaxed));
    row.hex64("sown_np_back_how", BACK_HOW.load(Relaxed));
}

/// How near somebody is to the live `thing`.
pub(super) fn level_of(thing: Address) -> u32 {
    thing.offset(component::ATTENTION.offset).load_plain::<u32>()
}

/// What the live `thing` says to one of X4's questions, by its place in the table of its functions.
fn says_yes(thing: Address, at: usize) -> bool {
    let ask = thing.load_plain::<Address>().offset(at).load_plain::<Address>().as_c_fn::<IsFn>();
    ask.is_some_and(|ask| ask(thing) != 0)
}

/// The live `thing` has a place and is in the world. X4 takes the parts of what leaves it out by itself.
fn stands_there(thing: Address) -> bool {
    thing.component().is_some_and(|own| {
        own.is_class(class_id::proposed::POSITIONAL as i32) == Some(true)
            && own.in_universe().is_some_and(|is_in| is_in != 0)
    })
}

/// `each` thing below `of` that X4 puts into the body of what it hangs on, what it hangs on first.
fn things_below(of: Address, deep: usize, each: &mut dyn FnMut(Address)) {
    for own in built::children(of) {
        if stands_there(own) && !says_yes(own, HAS_OWN_BODY) {
            if says_yes(own, CAN_BE_SOLID) {
                each(own);
            }
            if deep != 0 {
                things_below(own, deep - 1, each);
            }
        }
    }
}

/// Every PC between two steps, before the shape in `holder` is refreshed: that of the body with this `record`, which is of the
/// thing with this `key`, in a sector that is everybody's.
pub(super) fn settle(record: Address, holder: Address, key: u64) {
    let owner = record.offset(physics_record::proposed::OWNER).read::<Address>().filter(|own| !own.is_null());
    let Some(ship) = owner.filter(|&own| inert::is_second(record) && pilot::is_ship(own)) else { return };
    let level = level_of(ship);
    let Some(compound) = poses::shape_in(holder).filter(|_| level >= NEAR) else { return };
    let from = os::performance_counter();
    let mut many = 0;
    things_below(ship, DEEP, &mut |own| {
        if let Some(room) = THINGS.get(many) {
            room.set(hangs::runtime_of(own));
        }
        many += 1;
    });
    let is_whole = many <= MOST && has_all_named(compound);
    if !is_whole {
        count(&FULL);
    }
    let hangs_on_it = |id| THINGS[..many.min(MOST)].iter().any(|own| own.get() == id);
    let is_tested = is_whole && TO_BARE.load(Relaxed) != 0;
    let were = if is_tested { held(compound, &WERE) } else { None };
    let is_tested = is_tested && is_bared(compound, hangs_on_it);
    if is_tested {
        TAKE_OUT.as_c_fn::<TakeFn>()(holder, Address::NULL);
        TO_BARE.fetch_sub(1, Relaxed);
        count(&TESTED);
    }
    let things = || {
        let all = THINGS[..many.min(MOST)].iter().map(Cell::get);
        all.filter_map(|own| Some((own, Address::of(registry::find(own)?))))
    };
    if is_whole && IS_ON.load(Relaxed) {
        things().for_each(|(_, own)| hands_on(own));
        let had = parts_in(compound);
        let held = if BARE_TOO.load(Relaxed) { held(compound, &HELD) } else { None };
        let is_bare = |id: u64| held.is_some_and(|all| !all.iter().any(|own| own.get() == id));
        let wanting = things().filter(|&(id, own)| level_of(own) < NEAR || is_bare(id));
        // All of it before the old ones go: at no time is the shape of a body that lives empty.
        let came = wanting.filter(|&(id, own)| is_anew(compound, id, || put(own, ship, holder)));
        let (many, bare) = came
            .fold((0_u64, 0), |(many, bare), (_, own)| (many + 1, bare + u64::from(level_of(own) >= NEAR)));
        if many != 0 {
            TAKE_OUT.as_c_fn::<TakeFn>()(holder, Address::NULL);
        }
        BARE.fetch_add(bare, Relaxed);
        MISSING.fetch_add(parts_in(compound).saturating_sub(had), Relaxed);
    }
    if is_tested && let Some(were) = were.zip(held(compound, &HELD)) {
        things().for_each(|(id, own)| is_back(own, id, were));
    }
    US.fetch_max(us_since(from), Relaxed);
    if key != poses::NAMELESS {
        count(&SHIPS);
        let levels = things().map(|(_, own)| u64::from(level_of(own).min(NEAR))).fold(0, u64::wrapping_add);
        let number = lockstep::seed(DOMAIN, gate::tick(), key, NEAR.into(), parts_in(compound), levels);
        SUM.fetch_add(number, Relaxed);
    }
}

/// Behind a test: the live `thing` with this runtime `id` has as many parts in the body as before, or it is told. `all`: what each part
/// was of before the test, and what each is of now.
fn is_back(thing: Address, id: u64, (before, now): (&[Cell<u64>], &[Cell<u64>])) {
    let [before, now] = [before, now].map(|all| all.iter().filter(|own| own.get() == id).count() as u64);
    if before != now {
        count(&BACK);
        BACK_KEY.store(leave::key_told(id).unwrap_or(0), Relaxed);
        let level = u64::from(level_of(thing)) & 0xff;
        BACK_HOW.store(
            known::class_of(thing) << 32 | level << 24 | (before & 0xfff) << 12 | now & 0xfff,
            Relaxed,
        );
    }
}

/// X4 hands the level of what the live `thing` hangs on down to it, as it does when that one's has changed. Only some PCs have
/// another one for it: see `local::by_some`.
fn hands_on(thing: Address) {
    let (was, over) = (level_of(thing), hangs::parent_of(thing));
    let to = if says_yes(thing, HAS_OWN_LEVEL) { ANEW } else { level_of(over) };
    if let Some(own) = thing.component() {
        local::by_some(|| own.set_attention(to as i32));
    }
    if level_of(thing) != was {
        count(&LEVELS);
    }
}

/// X4 puts the parts the live `thing` has at its level and that of its `ship` into the second body, whose shape is in `holder`.
fn put(thing: Address, ship: Address, holder: Address) {
    let put = thing.load_plain::<Address>().offset(positional::proposed::slot::PUT_IN_SHAPE.offset());
    if let Some(put) = put.load_plain::<Address>().as_c_fn::<PutFn>() {
        put(thing, ship, holder, 0, 1);
    }
}

/// What each part of `compound` is of, written to `room`; None: it has not as much.
pub(super) fn held(compound: Address, room: &[Cell<u64>]) -> Option<&[Cell<u64>]> {
    let all = room.get(..parts_in(compound) as usize)?;
    for (at, own) in all.iter().enumerate() {
        own.set(says(compound, at).and_then(|own| own.read::<u64>()).unwrap_or(0));
    }
    Some(all)
}

/// For a test: the parts in `compound` of the things `goes` names are of none from now on. False: there are none, or nothing else, and
/// all is as it was.
pub(super) fn is_bared(compound: Address, goes: impl Fn(u64) -> bool) -> bool {
    let all = || (0..parts_in(compound) as usize).filter_map(|at| says(compound, at));
    let has_gone = |own: &Address| own.read::<u64>().is_some_and(&goes);
    let is_so = all().any(|own| has_gone(&own)) && all().any(|own| !has_gone(&own));
    if is_so {
        all().filter(has_gone).for_each(|own| own.store_plain(0_u64));
    }
    is_so
}

/// Each part of `compound` says what thing it is of.
pub(super) fn has_all_named(compound: Address) -> bool {
    let named = |at: usize| says(compound, at).and_then(|own| own.read::<u64>()).is_some_and(|own| own != 0);
    (0..parts_in(compound) as usize).all(named)
}

/// The parts that the thing with this runtime `id` has in `compound` are of none from now on, and `puts` puts those in that it has
/// now. False: it put nothing in, and all is as it was. X4 puts new ones behind all others.
pub(super) fn is_anew(compound: Address, id: u64, puts: impl FnOnce()) -> bool {
    let had = parts_in(compound) as usize;
    let its = |&at: &usize| says(compound, at).and_then(|own| own.read::<u64>()) == Some(id);
    let mut old = 0;
    for at in (0..had).filter(its) {
        let Some(room) = PLACES.get(old) else { return false };
        room.set(at);
        old += 1;
    }
    let are_of = |id: u64| {
        let places = PLACES[..old].iter().filter_map(|own| says(compound, own.get()));
        places.for_each(|own| own.store_plain(id));
    };
    are_of(0);
    puts();
    let is_any = parts_in(compound) as usize > had;
    if !is_any {
        are_of(id);
    }
    is_any
}
