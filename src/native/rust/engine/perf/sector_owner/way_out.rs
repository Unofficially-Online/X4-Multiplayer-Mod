//! WHAT LIES BEFORE A SHIP THAT COMES OFF A HIGHWAY, for the log of a test (rows 219 and 122). Nothing is done about it.
//! MEASURED why (lays68-near and lays66-near, 0568 and 0566, both PCs' logs): four small ships came off the same highway of a sector
//! that was everybody's, with nobody in it any more. On the highway they were alike bit for bit; 33 steps behind it each was a
//! millimetre or so aside on two PCs. Of two of them the height alone was otherwise, and that in 33, 97 and 161 steps always by the
//! same part of itself, 1.6 and 2.4 of ten thousand. INFERENCE: each flew to a place whose height is another one there by some
//! millimetres. Where a ship flies to stood in no row, and in the games whose log asks X4 in each step where such ships are
//! (`comes_off`, with check=true) none of them has parted so far. So this one asks X4 nothing: it reads what lies there.
//!
//! THE ROWS: `SECTOR_OWNER_PEOPLE` with `ways` in place of `age`, in a full log. `sector` is the sector's key, `ways` how many were lost
//! for want of room, to be 0. Then of each ship on a highway of a sector that has opened, and for `AFTER` steps behind it, one piece
//! for each step in which something of it is otherwise than in its last piece, the place left aside; on the highway only in every
//! `SELDOM`th step:
//! ` step:ship:space:highway/lies:model:aim:points~first~second~third:place`. `space` is what the ship hangs on, `lies` where on its
//! way the frame of the highway is that the ship was on last. `model` is the table of what flies it, as in 9.00, `aim` where that
//! flies to in the ship's space. `points` says how many points the ship's way has; the first three have the key of what they hang
//! on and where on that they are. `place` is the ship's own, as its autopilot had it in the last pass.
//! A place is `x,y,z,turn`: the bits of three numbers, and one number made of how it is turned.
//!
//! A SHIP THAT HAS CROSSED A BORDER by a record is followed the same way for `BEHIND` steps when the sector it is in then is
//! everybody's (row 408); its `highway` is 0. MEASURED why (lays73-near-c, 0581sr, both PCs' logs): a small ship crossed in 3,820
//! into an opened sector, alike in all that the row of its crossing has but the place its flight model had asked the last route
//! to; in 3,821 the second of its two routes was asked with other numbers on each PC, and from 3,870 on it flew elsewhere. READING:
//! X4 takes that place from the way's points, or from the ship that is followed, by the numbers in `REFERENCES`.
//! Each piece ends with these: `:asked:in~follows~by~leads:to`: where the last route was asked to, for a ship that flies a
//! spline; the keys of what `REFERENCES` name and of the leader of its formation; and X4's own mark that it needs another place.
//!
//! `PERF_SINCE` has `sown_wo_made`, the pieces of this game, the same on every PC whose log is full, and `sown_wo_lost`, to be 0.
//!
//! It is read where X4 is about to carry out the autopilots' orders: no pass over them is at work then (READING). The same on every
//! PC, all of it, while the sector is everybody's.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{
    flight_control_model, flight_point, highway, nav_point, navigation_agent, navigation_controller,
    pathing_manager, pathing_state, positional, spline_flight_control_model,
};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{Decides, attention, built, decides, leave, local, people_list, pilot, wings};

/// So many steps behind a highway a ship is looked at,
const AFTER: u64 = 200;
/// so many behind a crossing,
const BEHIND: u64 = 60;
/// and while it is on one, only in steps that this divides.
const SELDOM: u64 = 16;
/// Highways at most,
const ROADS: usize = 128;
/// ships,
const SHIPS: usize = 256;
/// and pieces that wait for the log.
const PIECES: usize = 512;
/// Points of a way that are in a piece.
const POINTS: usize = 3;
/// Letters of a row at most, see `people_list`,
const ROW: usize = 7900;
/// and of a piece.
pub(super) const PIECE: usize = 580;
/// An Agent: the numbers of the space it counts in, of what it follows, and of what its first point hangs on when that is not
/// the space (READING of 0xe8c380).
const REFERENCES: [usize; 3] = [0xef8, 0xf08, 0xf48];
/// An Agent: X4 is to look for its place anew.
pub(super) const TO_ANEW: usize = 0xf33;
/// The model that flies a spline: where it has asked the last route to (READING of 0xeb55a0).
const ROUTE_TO: usize = 0x450;

/// A place: the bits of x, y and z, and one number made of how it is turned.
pub(super) type Place = [u64; 4];

/// What lies before a ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Way {
    /// The key of what it hangs on,
    pub(super) space: u64,
    /// where the frame of its highway is,
    pub(super) lies: u32,
    /// the table of what flies it, and where to,
    pub(super) model: u32,
    pub(super) aim: Place,
    /// how many points its way has, and the first of them: the key of what each hangs on, and where on that.
    pub(super) many: u32,
    pub(super) points: [(u64, Place); POINTS],
    /// Where the last route was asked to, nothing for a ship that flies no spline;
    pub(super) asked: Place,
    /// the keys of `REFERENCES` and of its leader, and `TO_ANEW`.
    pub(super) by: [u64; 4],
    pub(super) anew: u8,
}

impl Way {
    const NONE: Self = Self {
        space: 0,
        lies: 0,
        model: 0,
        aim: [0; 4],
        many: 0,
        points: [(0, [0; 4]); POINTS],
        asked: [0; 4],
        by: [0; 4],
        anew: 0,
    };
}

/// A ship that is looked at.
#[derive(Clone, Copy)]
struct Ship {
    /// This PC's numbers of it and of the highway it is on or was on last,
    runtime: u64,
    road: u64,
    /// the key of the sector that is in,
    sector: u64,
    /// the last step it was on it,
    seen: u64,
    /// and what its last piece says.
    told: Way,
}

/// A piece: the step, the keys of the sector, of the ship and of the highway it was on last, what lies before it and where it is.
#[derive(Clone, Copy)]
pub(super) struct Piece {
    pub(super) tick: u32,
    pub(super) sector: u64,
    pub(super) ship: u64,
    pub(super) road: u64,
    pub(super) way: Way,
    pub(super) place: Place,
}

/// The highways that are looked at: the key of the sector each is in, and this PC's number of it;
static WATCHED: [Cell<(u64, u64)>; ROADS] = [const { Cell::new((0, 0)) }; ROADS];
/// how many.
static MANY: AtomicUsize = AtomicUsize::new(0);
/// The ships,
static THERE: [Cell<Ship>; SHIPS] =
    [const { Cell::new(Ship { runtime: 0, road: 0, sector: 0, seen: 0, told: Way::NONE }) }; SHIPS];
/// how many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// The pieces,
static ALL: [Cell<Piece>; PIECES] =
    [const { Cell::new(Piece { tick: 0, sector: 0, ship: 0, road: 0, way: Way::NONE, place: [0; 4] }) };
        PIECES];
/// how many, and how many of them stand in the log.
static MADE: AtomicUsize = AtomicUsize::new(0);
/// See `MADE`.
static WRITTEN: AtomicUsize = AtomicUsize::new(0);
/// Highways, ships and pieces there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Pieces of this game.
static COUNT: AtomicU64 = AtomicU64::new(0);
/// The step of the last look.
static LAST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&MANY, &USED, &MADE, &WRITTEN].into_iter().for_each(|own| own.store(0, Relaxed));
    [&FULL, &COUNT, &LAST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Those of the first `used` in `list` that `stay` names, the others go; how many stay.
pub(super) fn keeps<T: Copy>(list: &[Cell<T>], stay: impl Fn(T) -> bool) -> usize {
    let mut left = 0;
    for own in list.iter().map(Cell::get).filter(|&own| stay(own)) {
        list[left].set(own);
        left += 1;
    }
    left
}

/// Every PC in the same step: the sector `sector` is nobody's from now on, and `roads` are the live highways in it.
pub(super) fn opens(sector: u64, roads: impl Iterator<Item = Address>) {
    MANY.store(keeps(&WATCHED[..MANY.load(Relaxed)], |own| own.0 != sector), Relaxed);
    for road in roads {
        let used = MANY.load(Relaxed);
        match WATCHED.get(used) {
            Some(to) => {
                to.set((sector, attention::runtime_of(road)));
                MANY.store(used + 1, Relaxed);
            }
            None => count(&FULL),
        }
    }
}

/// On the frame thread, in each step: X4 is about to carry out the orders to the autopilots.
pub(super) fn go() {
    let tick = gate::tick();
    if MANY.load(Relaxed) == 0 && USED.load(Relaxed) == 0
        || LAST.swap(tick, Relaxed) == tick
        || !people_list::is_full_log()
    {
        return;
    }
    // With an owner again each PC has them elsewhere.
    let is_everybodys = |sector: u64| decides(sector) == Decides::Everyone;
    MANY.store(keeps(&WATCHED[..MANY.load(Relaxed)], |own| is_everybodys(own.0)), Relaxed);
    for (sector, road) in WATCHED[..MANY.load(Relaxed)].iter().map(Cell::get) {
        let Some(live) = registry::find(road).map(Address::of) else { continue };
        let scene = live.offset(highway::SCENE).load_plain::<Address>();
        let on = [live, scene].into_iter().filter(|own| !own.is_null()).flat_map(built::children);
        for ship in on.filter(|&own| pilot::is_ship(own)) {
            is_on(attention::runtime_of(ship), road, sector, tick);
        }
    }
    let stays = |own: Ship| {
        tick <= own.seen + AFTER && is_everybodys(own.sector) && registry::find(own.runtime).is_some()
    };
    USED.store(keeps(&THERE[..USED.load(Relaxed)], stays), Relaxed);
    for to in &THERE[..USED.load(Relaxed)] {
        let mut own = to.get();
        if own.seen == tick && !tick.is_multiple_of(SELDOM) {
            continue;
        }
        let Some(ship) = registry::find(own.runtime).map(Address::of) else { continue };
        let road = registry::find(own.road).map(Address::of);
        let Some((way, place)) = way_of(ship, road) else { continue };
        if way == own.told {
            continue;
        }
        own.told = way;
        to.set(own);
        let key = |runtime: u64| leave::key_by_all(runtime).unwrap_or(0);
        tell(Piece {
            tick: tick as u32,
            sector: own.sector,
            ship: key(own.runtime),
            road: key(own.road),
            way,
            place,
        });
    }
}

/// Every PC in the record's step: `ship` has crossed a border.
pub(super) fn crossed(ship: Address) {
    let sector = local::sector_key(ship.value());
    let runtime = attention::runtime_of(ship);
    let is_known = THERE[..USED.load(Relaxed)].iter().any(|own| own.get().runtime == runtime);
    if !is_known && decides(sector) == Decides::Everyone {
        is_on(runtime, 0, sector, seen_at(gate::tick()));
    }
}

/// When a ship that crosses in the step `tick` was on a highway last, as it were: it is followed for `BEHIND` steps.
pub(super) fn seen_at(tick: u64) -> u64 {
    (tick + BEHIND).saturating_sub(AFTER)
}

/// The ship with the number `runtime` is on the highway `road` in `sector` in the step `tick`.
fn is_on(runtime: u64, road: u64, sector: u64, tick: u64) {
    let used = USED.load(Relaxed);
    if let Some(to) = THERE[..used].iter().find(|own| own.get().runtime == runtime) {
        to.set(Ship { road, sector, seen: tick, ..to.get() });
        return;
    }
    match THERE.get(used) {
        Some(to) => {
            to.set(Ship { runtime, road, sector, seen: tick, told: Way::NONE });
            USED.store(used + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// One piece more for the log.
fn tell(piece: Piece) {
    if WRITTEN.load(Relaxed) == MADE.load(Relaxed) {
        [&MADE, &WRITTEN].into_iter().for_each(|own| own.store(0, Relaxed)); // all of them are in the log
    }
    let made = MADE.load(Relaxed);
    match ALL.get(made) {
        Some(to) => {
            to.set(piece);
            MADE.store(made + 1, Relaxed);
            count(&COUNT);
        }
        None => count(&FULL),
    }
}

/// A place X4 keeps as four rows of four numbers; the fourth of each row says nothing.
pub(super) fn place_of(rows: [u32; 16]) -> Place {
    let [x, y, z, _, turn @ ..] = rows;
    let turned = turn.chunks(4).flat_map(|row| &row[..3]);
    let one = turned.fold(1, |sum, &own| lockstep::mix(sum ^ u64::from(own))) & u64::from(u32::MAX);
    [x.into(), y.into(), z.into(), one]
}

/// What lies before the live `ship`, which was on the live `road` last, and where it is. None: nothing steers it.
fn way_of(ship: Address, road: Option<Address>) -> Option<(Way, Place)> {
    let controller = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let is_steered = !controller.is_null()
        && controller.load_plain::<Address>() == image::address(navigation_controller::global::VTABLE.rva);
    let agent =
        is_steered.then(|| controller.offset(navigation_controller::AGENT).load_plain::<Address>())?;
    if agent.is_null() {
        return None;
    }
    let key = |runtime: u64| leave::key_by_all(runtime).unwrap_or(0);
    let named = |runtime: u64| if runtime == 0 { 0 } else { leave::key_by_all(runtime).unwrap_or(1) };
    let mut way = Way {
        space: attention::parent_of(ship).map_or(0, |up| key(attention::runtime_of(up))),
        lies: road.map_or(0, |road| road.offset(highway::SPLINE_PARAMETER).load_plain()),
        ..Way::NONE
    };
    let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    if !model.is_null() {
        way.model = image::rva900_of(model.load_plain::<Address>()) as u32;
        way.aim = place_of(model.offset(flight_control_model::TARGET).load_plain());
        if model.load_plain::<Address>() == image::address(spline_flight_control_model::global::VTABLE.rva) {
            way.asked = place_of(model.offset(ROUTE_TO).load_plain());
        }
    }
    for (to, at) in way.by.iter_mut().zip(REFERENCES) {
        *to = named(agent.offset(at).load_plain());
    }
    let leader = wings::members(agent.offset(navigation_agent::FORMATION).load_plain()).first().copied();
    way.by[3] = leader.filter(|own| !own.is_null()).map_or(0, |own| {
        let ship = own.offset(navigation_agent::COMPONENT).load_plain::<Address>();
        named(if ship.is_null() { 0 } else { attention::runtime_of(ship) })
    });
    way.anew = agent.offset(TO_ANEW).load_plain();
    let size = flight_point::proposed::SIZE as usize;
    let [first, end] = agent.offset(navigation_agent::PATH_FIRST).load_plain::<[usize; 2]>();
    way.many = (end.saturating_sub(first) / size) as u32;
    for (to, at) in way.points.iter_mut().zip((first..end).step_by(size)) {
        let point = Address::new(at);
        let on = point.offset(nav_point::REFERENCE).load_plain::<u64>();
        let data = flight_point::proposed::DATA as usize;
        *to = (if on == 0 { 0 } else { key(on) }, place_of(point.offset(data).load_plain()));
    }
    let bank = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ) & 1;
    let state = navigation_agent::STATE_BANKS + bank as usize * pathing_state::BANK_SIZE as usize;
    Some((way, place_of(agent.offset(state + pathing_state::TRANSFORM).load_plain())))
}

/// The part of the row about `own`.
pub(super) fn write(row: &mut Row<'_>, own: &Piece) {
    let place = |row: &mut Row<'_>, own: Place| {
        for (i, number) in own.into_iter().enumerate() {
            if i > 0 {
                row.append_char(b',');
            }
            row.append_hex_u64(number);
        }
    };
    row.append_char(b' ').append_uint(own.tick);
    row.append_char(b':').append_hex_u64(own.ship).append_char(b':').append_hex_u64(own.way.space);
    row.append_char(b':').append_hex_u64(own.road).append_char(b'/').append_hex_u64(own.way.lies.into());
    row.append_char(b':').append_hex_u64(own.way.model.into()).append_char(b':');
    place(row, own.way.aim);
    row.append_char(b':').append_uint(own.way.many.into());
    for &(on, at) in own.way.points.iter().take(own.way.many as usize) {
        row.append_char(b'~').append_hex_u64(on).append_char(b',');
        place(row, at);
    }
    row.append_char(b':');
    place(row, own.place);
    row.append_char(b':');
    place(row, own.way.asked);
    for (i, key) in own.way.by.into_iter().enumerate() {
        row.append_char(if i == 0 { b':' } else { b'~' }).append_hex_u64(key);
    }
    row.append_char(b':').append_uint(own.way.anew.into());
}

/// The next row for a full log: pieces of one sector, as many as there is room for. Nothing: there are none.
pub(super) fn next(row: &mut Row<'_>) {
    let (from, made) = (WRITTEN.load(Relaxed), MADE.load(Relaxed));
    let left = || ALL[from..made].iter().map(Cell::get);
    let Some(first) = left().next() else { return };
    row.key("sector").append_hex_u64(first.sector).u64("ways", FULL.load(Relaxed));
    let mut to = from;
    for own in left().take_while(|own| own.sector == first.sector) {
        if row.len() + PIECE >= ROW {
            break;
        }
        write(row, &own);
        to += 1;
    }
    WRITTEN.store(to, Relaxed);
}

/// Its part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wo_made", COUNT.load(Relaxed));
    row.u64("sown_wo_lost", FULL.load(Relaxed));
}
