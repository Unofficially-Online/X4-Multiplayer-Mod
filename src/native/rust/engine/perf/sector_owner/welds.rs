//! Where somebody stands who welds a docked ship. The story that moves the people (`persons`) names the ship and a place in
//! its dock, and X4 looks for one at the hull: it throws dice for points of the ship and sends rays to them, nineteen at
//! most. It can where the ship is in the physics, near a player, and finds none elsewhere. So one PC had thrown dice and
//! sent the welder to the hull, and on the others the story went on without a place (READING: no game has shown it).
//!
//! So the owner of the sector answers for all (`ways`). Only its X4 looks, and its dice are as before afterwards. Every PC,
//! the owner's too, hears what was told last of this ship and this place in the dock. Until something was, the welder goes to
//! the place in the dock itself, a few metres beside the hull, and to the hull from the next time on: who has welded looks for
//! a place again. Where nobody is near for all PCs there is none, as X4 has it there.
//!
//! X4 names the place in the frame of the one in the dock, level with it, and the way they look: of that what lies along the
//! floor goes with the place into one number (`pack`), to a millimetre.
//! `sown_ps_welds` and `sown_ps_at_hull` are the same on every PC: how often a story every PC runs looked for such a place, and
//! how often it heard of one that was told.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, value};
use x4::math::{fabsf, sqrtf};
use x4::{Address, Cell, gate, lockstep, registry};

use super::events::count;
pub(super) use super::gives::ANSWER;
use super::gives::{self, AnswerFn};
use super::known::AskFn;
use super::values::{self, Fresh};
use super::wanted::x4s;
use super::{Decides, answers, attention, decides, leave, local, spots, told, ways};

/// X4 makes a value of a place or a turn: where it goes, the numbers.
pub(super) type MakeFn = extern "C" fn(Address, Address);

/// Where the action asks which ship (9.00): X4 names none that is no object. It is not `script_ask`'s own question, which
/// it asks in there,
pub(super) const SHIP: u32 = 0xd1_bf30;
/// where it makes a value of the place
pub(super) const PLACE: u32 = value::proposed::function::SET_POSITION.rva;
/// and of the turn. What it does with both is `ANSWER`.
pub(super) const TURN: u32 = 0xcd_3e30;
/// In the action: the ship,
const SHIP_AT: usize = 0x38;
/// and the place in the dock.
const SLOT_AT: usize = 0x48;
/// X4's number of that kind of value.
const IS_SLOT: u32 = 0x59;
/// In what it holds: the runtime ID of the thing, and behind it where the place stands.
const SLOT_OF: usize = 0x18;

/// Bits of one part of `pack`'s number.
const BITS: u32 = 21;
/// The middle of such a part: 0.
const MIDDLE: i64 = 1 << (BITS - 1);
/// Parts of a metre in it.
const FINE: f32 = 1_000.0;
/// There is no place. `pack` never gives that.
const NOWHERE: u64 = 0;

/// The numbers X4 makes a value of, laid out as it wants them.
#[repr(align(16))]
struct Laid<const N: usize>([f32; N]);

/// What the action at work looks for.
#[derive(Clone, Copy)]
struct Look {
    /// The question for `ways`; 0: nobody is near.
    question: u64,
    /// The sector it is asked in.
    sector: u64,
    /// Every PC runs this script.
    is_common: bool,
    /// This PC's X4 looks,
    looks: bool,
    /// what the dice were before that,
    luck: Option<local::Before>,
    /// the place it has found,
    place: Option<[f32; 2]>,
    /// and the way they look there.
    front: Option<[f32; 2]>,
    /// What everybody hears.
    told: u64,
    /// The place is named already: the turn comes.
    is_named: bool,
}
/// The action at work, on X4's frame thread; None: X4 does as it always did.
static LOOK: Cell<Option<Look>> = Cell::new(None);

/// See the head of this file.
pub(super) static ASKED: AtomicU64 = AtomicU64::new(0);
/// See the head of this file.
pub(super) static AT_HULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LOOK.set(None);
    [&ASKED, &AT_HULL].iter().for_each(|own| own.store(0, Relaxed));
}

/// One number made of a place, across and along, and of the way somebody there looks, the same two.
pub(super) fn pack(place: [f32; 2], front: [f32; 2]) -> u64 {
    let part = |own: f32, fine: f32| {
        let own = own * fine;
        let near = (own + if own < 0.0 { -0.5 } else { 0.5 }) as i64;
        (near.clamp(1 - MIDDLE, MIDDLE - 1) + MIDDLE) as u64
    };
    let all = fabsf(front[0]) + fabsf(front[1]);
    let across = if all > 0.0 { front[0] / all } else { 0.0 };
    part(place[0], FINE)
        | part(place[1], FINE) << BITS
        | part(across, (MIDDLE - 1) as f32) << (2 * BITS)
        | u64::from(front[1] < 0.0) << (3 * BITS)
}

/// The place and the way again, that with the length 1. None: `NOWHERE`.
pub(super) fn unpack(number: u64) -> Option<([f32; 2], [f32; 2])> {
    if number == NOWHERE {
        return None;
    }
    let part = |at: u32| ((number >> (at * BITS)) as i64 & (2 * MIDDLE - 1)) - MIDDLE;
    let across = part(2) as f32 / (MIDDLE - 1) as f32;
    let along = (1.0 - fabsf(across)) * if number >> (3 * BITS) == 0 { 1.0 } else { -1.0 };
    let long = sqrtf(across * across + along * along);
    Some(([part(0) as f32 / FINE, part(1) as f32 / FINE], [across / long, along / long]))
}

/// The key of the live thing at `object` that every PC has.
fn key_of(object: Address) -> Option<u64> {
    leave::key_by_all(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The place in the dock that the action at `action` names, as one number every PC has, and the live thing it is in.
fn slot_of(action: Address, frame: usize) -> Option<(u64, Address)> {
    gives::seen(action.offset(SLOT_AT), frame, |kind, held| {
        if kind != IS_SLOT || held == 0 {
            return None;
        }
        let [runtime, tie] = Address::new(held as usize).offset(SLOT_OF).load_plain::<[u64; 2]>();
        let thing = registry::find(runtime).map(Address::of)?;
        let number = spots::Ties::of(thing).number(tie as usize)?;
        Some((lockstep::seed(key_of(thing)?, number.into(), 0, 0, 0, 0), thing))
    })
}

/// The action asks which ship. Where its owner answers for all, the others hear of none, so that their X4 does not look.
pub(super) extern "C" fn on_ship(at: usize, to: Address, frame: usize, a: usize, b: usize) -> usize {
    let answer = x4s::<AskFn>(SHIP)(at, to, frame, a, b);
    if !gate::on_frame_thread() {
        return answer;
    }
    LOOK.set(None);
    let ship = to.load_plain::<Address>();
    if ship.is_null() || !attention::is_on() || !told::is_outside() {
        return answer;
    }
    let sector = local::sector_key(ship.value());
    if decides(sector) == Decides::Everyone {
        return answer;
    }
    let is_common = told::is_common() && !answers::asking();
    let question = slot_of(Address::new(at - SHIP_AT), frame)
        .filter(|&(_, thing)| attention::is_near(thing, sector))
        .and_then(|(slot, _)| Some(lockstep::seed(ways::WELD, slot, key_of(ship)?, 0, 0, 0) | 1))
        .unwrap_or(0);
    let looks = question != 0 && is_common && decides(sector) == Decides::Here;
    let luck = if looks { local::Before::now() } else { None };
    LOOK.set(Some(Look {
        question,
        sector,
        is_common,
        looks,
        luck,
        place: None,
        front: None,
        told: NOWHERE,
        is_named: false,
    }));
    if !looks {
        to.store_plain(Address::NULL);
    }
    answer
}

/// The action makes a value of the place it has found.
pub(super) extern "C" fn on_place(to: Address, numbers: Address) {
    note(|look| look.place = Some([0, 2].map(|at| numbers.load_plain::<[f32; 3]>()[at])));
    x4s::<MakeFn>(PLACE)(to, numbers);
}

/// And of the turn: to the right, up, to the front, four numbers each.
pub(super) extern "C" fn on_turn(to: Address, numbers: Address) {
    note(|look| look.front = Some([8, 10].map(|at| numbers.load_plain::<[f32; 12]>()[at])));
    x4s::<MakeFn>(TURN)(to, numbers);
}

/// `run` sees what this PC's X4 looks for.
fn note(run: impl FnOnce(&mut Look)) {
    if let Some(mut look) = LOOK.get().filter(|look| look.looks && gate::on_frame_thread()) {
        run(&mut look);
        LOOK.set(Some(look));
    }
}

/// The action names what it has found, or nothing: first the place, then the turn. The script hears what was told of them.
pub(super) extern "C" fn on_name(name: Address, frame: usize, what: Address, own: Address) {
    let Some(mut look) = LOOK.get().filter(|_| gate::on_frame_thread()) else {
        return x4s::<AnswerFn>(ANSWER)(name, frame, what, own);
    };
    let name = (name, frame, what);
    if look.is_named {
        LOOK.set(None);
        if look.looks {
            let found = look.place.zip(look.front).map_or(NOWHERE, |(place, front)| pack(place, front));
            ways::says(look.question, look.sector, found);
        }
        let turn = unpack(look.told).map(|(_, [across, along])| {
            [along, 0.0, -across, 0.0, 0.0, 1.0, 0.0, 0.0, across, 0.0, along, 0.0]
        });
        return give(name, TURN, turn);
    }
    if let Some(luck) = look.luck.take() {
        luck.put_back();
    }
    if look.question != 0 {
        let slot = pack([0.0; 2], [0.0, 1.0]);
        look.told = ways::said(look.question, look.sector, look.is_common, slot);
        AT_HULL.fetch_add(u64::from(look.is_common && ![slot, NOWHERE].contains(&look.told)), Relaxed);
    }
    if look.is_common {
        count(&ASKED);
    }
    look.is_named = true;
    LOOK.set(Some(look));
    give(name, PLACE, unpack(look.told).map(|([across, along], _)| [across, 0.0, along, 0.0]));
}

/// The script's name gets what X4's function at `make` makes of `own`, or nothing.
fn give<const N: usize>((name, frame, what): (Address, usize, Address), make: u32, own: Option<[f32; N]>) {
    let mut made = Fresh::new();
    let to = made.at();
    if let Some(own) = own {
        let own = Laid(own);
        x4s::<MakeFn>(make)(to, Address::new(core::ptr::from_ref(&own).expose_provenance()));
    }
    x4s::<AnswerFn>(ANSWER)(name, frame, what, to);
    if values::is_counted(to.load_plain::<u32>()) {
        value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<extern "C" fn(Address)>()(to);
    }
}
