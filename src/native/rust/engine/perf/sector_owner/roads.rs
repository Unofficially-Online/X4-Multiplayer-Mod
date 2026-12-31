//! WHERE THE FRAME OF A HIGHWAY INSIDE A SECTOR LIES, by which X4 keeps the ships on it, begins anew when the sector is
//! everybody's again.
//! X4 lays it next to whoever looks on there, in every step, but only when that is a ten-thousandth of the way or more from
//! where it lies. So where it comes to lie depends on where it lay before, and that is another place on each PC as long
//! as the sector has an owner. With a player who stands or flies slowly the two stay some metres apart for good, and
//! every ship that comes onto the highway then is a rounding apart on two PCs. That is a millimetre, and the worlds part.
//! Now every PC lays it at the beginning of the way in the step the sector opens, by X4's own function. In the next one
//! X4 lays it next to that player, at the same place everywhere. Nobody hears of it: X4 tells of a new section of the way
//! only when the frame goes ahead over the border of one, and here it goes back. One that a player rides, too. X4 lays
//! that where the rider is, whatever was before. But when it goes ahead over the border of a section, X4 tells so and
//! looks anew how near somebody is to all that is on the highway: from two places one PC alone would do that, from the
//! beginning all do or none.
//! READING (X4's 0x5f4a40, 0x5f7a50 and 0x9fe3fd). The super highways, in no sector: `highways`.
//!
//! SO IT DOES WHEN THE SECTOR IS HANDED OVER AND FLIES (`flies`): from that step on every PC works out all that is in there, and
//! a player may come in. Until the opening the frame lay where each PC had it last. MEASURED in loop3-0552f: a player came
//! onto such a highway in 2,516, and in that same step one zone beside it was at level 7 on one PC and at 5 on the two others.
//! That PC alone woke the zone's eight ships, for 98 steps, and the worlds parted by them in 2,658, behind the opening. From
//! a highway X4 sees only the zones in whose section of the way its frame lies, and it looks again only when the frame goes
//! ahead over the border of one (READING, X4's 0x600680 and 0x5f7a50).
//! In `PERF_YOUNG`: `sown_rd_flew` highways in sectors that were handed over in flight, and `sown_rd_flew_sum`, made of where the
//! frames of those that nobody rides lie at each look while their sectors fly, and `sown_rd_flew_ride`, of the ridden ones.
//! `sown_rd_flew_sum` MAY BE UNLIKE: MEASURED in games that stayed in step it was so in lays72-gap and lays73-near (0581sr) and
//! alike in lays71-near (0570yu). In lays73-near the two PCs had one frame at 0.378695 and 0.378616 of its way in 3,798, while its
//! sector flew, and every one that the log has behind the opening is alike. `sown_rd_flew_set`, the frames this PC laid anew
//! then, is its own: above 0 the rule had something to do.
//!
//! `sown_rd_lies` in `PERF_SINCE` names, in the log of a test (check=true) and as of the last look, the highways in opened sectors
//! whose frame does not lie at the beginning, `highway:place+..`, the place as the bits of its number, `LIES` of them at most: the
//! same on every PC. MEASURED why (row 122, lays66-near, 0566): two ships came off a highway some millimetres apart on two PCs,
//! 1,580 steps behind the opening of its sector, and no row said where its frame had lain since. Who comes on and off: `comes_off`.
//!
//! WHILE THE SECTOR HAS AN OWNER the frame lies elsewhere on each PC, and a script every PC runs asks where somebody is who
//! rides there. X4 works that out from the frame, and adds where the frame is, both in numbers of some seven digits
//! (READING): what comes out depends on where the frame lies. MEASURED in hl01-near, the first game that shows this
//! fault: in each of seven steps from 937 on the place of one player's ship was 0.8 to 2.3 cm apart on two PCs, though
//! what was told of the ship was the same to the last bit; a distance that is compared with a limit can go the other way
//! by that. And where the highway itself is said to be is where its frame lies. So such a question gets a stand-in of the
//! highway (`as_told`), whose frame X4 lays where the first player was told to ride on it lately (`flown`), and else at
//! the beginning of the way: the same on every PC. The highway itself keeps what this PC's picture and physics need.
//! `sown_rd_asked`, each PC's own, counts them. That it works shows in `sown_cl_places_sum` (`climbs`), the same
//! everywhere.
//! NOT COVERED THERE: the place of one ship as another one on the highway sees it, and that of something off
//! the highway asked for in the highway's own space: both come down by the frame that lies here.
//! Where a way comes off a highway is worked out from a stand-in, too: `exits`, `beyond`, `facing`. And so are the boxes X4
//! cuts a highway into, in which no ship may be put: `determinism/flight/place_boxes`, where it is MEASURED (`unpublished`).
//!
//! AND WHEN ITS LAST PLAYER LEAVES a sector that is everybody's, every PC lays its frames at the beginning again, in that step and for
//! `LEFT_FOR` behind it (`left`). X4 lays them no more then, so each stays where that player's last steps had it, for good, and
//! whatever comes off the highway later is rounded by that. MEASURED (rows 219 and 122, lays68-near and lays66-near): ships that
//! came off while a player was still there were alike on both PCs, all that came off after the last one had left were not.
//! In `PERF_SINCE`: `sown_rd_left`, highways in sectors that were left so, the same on every PC, and `sown_rd_left_sum`, made of where
//! their frames lay in that step: unlike on two PCs, it says that they had come apart and this rule put it right. Each PC's own is
//! `sown_rd_left_set`, the frames it laid back.
//! `X4MP_LAY_LEFT=0`: they stay where they lie, as before; the same on every PC, for a counter-proof. `X4MP_TEST_ROAD_GAP=1` (test
//! only, on one PC): `GAP_AFTER` steps behind that step this PC lays each of them `GAP` of its way aside, before the rule looks, as
//! if X4 had laid it beside the player once less. `sown_rd_left_gap`: how many frames that were.
//! NOT COVERED: a PC that
//! joins later begins with every frame at the beginning, while the others have theirs; and the step or two until X4 has
//! looked on every PC how near somebody is to the highway, for it lays no frame far away from all.
//! In `PERF_NEWER`, all
//! the same on every PC but two: `sown_rd_opened` highways in sectors that opened, `sown_rd_ridden` of them,
//! `sown_rd_read` looked at again some steps later, `sown_rd_sum` made of where each lay then. Each PC's own are
//! `sown_rd_set`, the frames it laid anew, and `sown_rd_full`, sectors there was no room for: must be 0.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::component::proposed::VIEW_CACHE_BANKS;
use x4::data::component::proposed::function::GET_WORLD_TRANSFORM;
use x4::data::component_view_cache::proposed::POSE_BLOCK;
use x4::data::{component, highway};
use x4::{Address, Cell, Row, gate, net};

use super::events::count;
use super::exits::{POINT, PointFn};
use super::{
    asks, attention, built, comes_off, flies, flown, laid_out, leave, local, owner_now, scans, way_out,
};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::determinism::navigation::path_transforms::{IDENTITY, Matrix};
use crate::perf::pipe_path;

/// X4 lays the frame of a highway at a place of its way.
type LayFn = extern "C" fn(highway: Address, at: f32);
/// How something lies in the space of the first thing becomes how it lies in that of the second, by the places X4 published last.
type SeenFn = extern "C" fn(from: Address, place: usize, space: Address, more: u64) -> usize;

/// The beginning of the way; its end is 1.
pub(super) const BEGINNING: f32 = 0.0;
/// So many steps after its sector opened a frame is read, or at the first look behind them.
const READ_AFTER: u64 = 8;
/// Sectors that wait for that at most.
const WAITING: usize = 32;
/// Stand-ins in use at one time, at most: X4 reads one before it asks again.
const NESTED: usize = 8;
/// Words of a highway up to its spline, the last one X4 reads for a place on it.
const WORDS: usize = highway::SPLINE / 8 + 1;
/// X4's level of a thing far from everybody: it tells nobody then that a frame has gone on.
const FAR: i32 = 0;

/// A highway as X4 knows it that is asked for a place, or lays its frame.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Road([usize; WORDS]);

/// They, each with the step from which on it is to be read; 0: none.
static LATER: [Cell<(u64, u64)>; WAITING] = [const { Cell::new((0, 0)) }; WAITING];
/// The stand-ins, one after the other,
static AS_TOLD: [Cell<Road>; NESTED] = [const { Cell::new(Road([0; WORDS])) }; NESTED];
/// and the next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Highways in sectors that opened,
static OPENED: AtomicU64 = AtomicU64::new(0);
/// those of them that a player rode,
static RIDDEN: AtomicU64 = AtomicU64::new(0);
/// those whose frame this PC laid anew.
static SET: AtomicU64 = AtomicU64::new(0);
/// Frames read later,
static READ: AtomicU64 = AtomicU64::new(0);
/// and one number of where they lay.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Sectors there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Questions that got a stand-in.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Highways in sectors that were handed over in flight,
static FLEW: AtomicU64 = AtomicU64::new(0);
/// those of them whose frame this PC laid anew,
static FLEW_SET: AtomicU64 = AtomicU64::new(0);
/// and one number of where the frames lie at each look while the sectors fly: of highways nobody rides, and of ridden ones.
static FLEW_SUMS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Frames `sown_rd_lies` names at most.
const LIES: usize = 12;
/// Sectors that have opened, the last ones,
static HAVE_OPENED: [Cell<u64>; WAITING] = [const { Cell::new(0) }; WAITING];
/// and how many there were.
static HAVE: AtomicUsize = AtomicUsize::new(0);
/// The highways in them whose frame lay elsewhere than at the beginning at the last look, and where; 0: none.
static LAY: [Cell<(u64, u32)>; LIES] = [const { Cell::new((0, 0)) }; LIES];

/// So many steps behind the one in which its last player left are the frames of a sector looked after.
const LEFT_FOR: u64 = 20;
/// The sector each player was in behind the step before; 0: in none.
static WAS_IN: [Cell<u64>; PLAYERS_MAX] = [const { Cell::new(0) }; PLAYERS_MAX];
/// Sectors a player has left, each with the step in which they did; 0: none.
static LEFT: [Cell<(u64, u64)>; WAITING] = [const { Cell::new((0, 0)) }; WAITING];
/// Highways in sectors their last player left,
static LEFT_ROADS: AtomicU64 = AtomicU64::new(0);
/// those of them whose frame this PC laid back,
static LEFT_SET: AtomicU64 = AtomicU64::new(0);
/// and one number of where the frames lay.
static LEFT_SUM: AtomicU64 = AtomicU64::new(0);

/// `0`: nobody lays them when the last player has left. The same on every PC.
const SWITCH: &CStr = c"X4MP_LAY_LEFT";
/// See `SWITCH`.
static LAYS: AtomicBool = AtomicBool::new(true);
/// See the head.
const TEST: &CStr = c"X4MP_TEST_ROAD_GAP";
/// See `TEST`,
static TESTS: AtomicBool = AtomicBool::new(false);
/// and `sown_rd_left_gap`.
static LEFT_GAP: AtomicU64 = AtomicU64::new(0);
/// See the head: X4 lays none any more by then.
const GAP_AFTER: u64 = LEFT_FOR / 2;
/// Twice what X4 leaves a frame lying for.
const GAP: f32 = 0.000_2;

/// Another session begins.
pub(super) fn forget() {
    let is = |switch, says| {
        let mut text = [0; 4];
        net::environment_variable(switch, &mut text) == 1 && text[0] == says
    };
    LAYS.store(!is(SWITCH, b'0'), Relaxed);
    TESTS.store(is(TEST, b'1'), Relaxed);
    LEFT_GAP.store(0, Relaxed);
    WAS_IN.iter().for_each(|own| own.set(0));
    LEFT.iter().for_each(|own| own.set((0, 0)));
    [&LEFT_ROADS, &LEFT_SET, &LEFT_SUM].into_iter().for_each(|own| own.store(0, Relaxed));
    LATER.iter().for_each(|own| own.set((0, 0)));
    HAVE_OPENED.iter().for_each(|own| own.set(0));
    LAY.iter().for_each(|own| own.set((0, 0)));
    HAVE.store(0, Relaxed);
    let own = [&OPENED, &RIDDEN, &SET, &READ, &SUM, &FULL, &ASKED, &FLEW, &FLEW_SET];
    own.into_iter().chain(&FLEW_SUMS).for_each(|own| own.store(0, Relaxed));
}

/// The highways inside the live `sector`.
fn roads(sector: Address) -> impl Iterator<Item = Address> {
    built::children(sector).filter(|&own| laid_out::is_highway(own))
}

/// Where the frame of the live highway `road` lies.
fn lies_at(road: Address) -> f32 {
    road.offset(highway::SPLINE_PARAMETER).load_plain::<f32>()
}

/// A player is in something that flies on the live highway `road`.
fn is_ridden(road: Address) -> bool {
    let mut players = (1..=PLAYERS_MAX as u32).map(scans::player_in);
    players.any(|own| attention::chain(own).any(|at| at == road))
}

/// On the frame thread, for a script from outside: the next stand-in is the live highway `road` in a sector with an
/// owner, but its frame lies where every PC has it.
pub(super) fn as_told(road: Address) -> Address {
    if !has_way(road) {
        return road;
    }
    count(&ASKED);
    let key = leave::key_by_all(attention::runtime_of(road)).unwrap_or(0);
    stand_in(road, flown::rider_on(key).unwrap_or(BEGINNING))
}

/// On the frame thread, for a search of a way: the live highway `road`, but its frame lies at the beginning of the way, on every
/// PC and whoever rides there (`exits`).
pub(super) fn for_ways(road: Address) -> Address {
    if has_way(road) { stand_in(road, BEGINNING) } else { road }
}

/// The frame of the live highway `road` does not lie there on this PC.
pub(super) fn lies_elsewhere(road: Address) -> bool {
    goes_back(lies_at(road))
}

/// X4 has made a way of the live highway `road`; without one nobody rides there.
fn has_way(road: Address) -> bool {
    road.offset(highway::SPLINE).load_plain::<usize>() != 0
}

/// The next stand-in: the live highway `road`, which has a way, with its frame at `at`.
fn stand_in(road: Address, at: f32) -> Address {
    let place = &AS_TOLD[NEXT.fetch_add(1, Relaxed) % NESTED];
    place.set(Road(road.load_plain::<[usize; WORDS]>()));
    laid(core::ptr::from_ref(place), at)
}

/// The stand-in at `place` with its frame at `at`: X4 writes there and tells nobody.
fn laid(place: *const Cell<Road>, at: f32) -> Address {
    let own = Address::new(place.expose_provenance());
    own.offset(component::ATTENTION.offset).store_plain::<i32>(FAR);
    let lay = highway::proposed::pin::SET_SPLINE_PARAMETER.as_c_fn::<LayFn>();
    lay(own, at);
    own
}

/// On any thread: `ask` gets a stand-in of its own, gone behind it, of the live highway `road` with its frame at the beginning of
/// the way (`facing`). None, and nothing is asked: X4 has made no way there.
pub(super) fn from_beginning<T>(road: Address, ask: impl FnOnce(Address) -> T) -> Option<T> {
    if !has_way(road) {
        return None;
    }
    let place = Cell::new(Road(road.load_plain::<[usize; WORDS]>()));
    Some(ask(laid(&raw const place, BEGINNING)))
}

/// Where the live thing at `own` has the address of its published place, in each bank.
fn published(own: Address) -> impl Iterator<Item = Address> {
    const FIRST: usize = component::VIEW_CACHE + POSE_BLOCK;
    (0..=VIEW_CACHE_BANKS as usize).map(move |bank| own.offset(FIRST + bank * component::VIEW_CACHE_STRIDE))
}

/// As `from_beginning`, for what goes by the places X4 published last: the stand-in has none, so X4 works its place out anew, from
/// the frame at the beginning. None, too, if the live `road` is another zone: X4 has less memory for those.
pub(super) fn unpublished<T>(road: Address, ask: impl FnOnce(Address) -> T) -> Option<T> {
    let is_road = laid_out::is_highway(road);
    is_road.then(|| {
        from_beginning(road, |own| {
            published(own).for_each(|place| place.store_plain::<usize>(0));
            ask(own)
        })
    })?
}

/// A place as X4 works with it: where, then how it is turned.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Place(Matrix);

/// The middle of the way of the live highway `road`, or of its stand-in, as the sector or zone `space` sees it by the places X4
/// published last.
pub(super) fn middle(road: Address, space: Address) -> [f32; 3] {
    let place = Cell::new(Place(IDENTITY));
    let at = Address::new((&raw const place).expose_provenance());
    at.offset(2 * size_of::<f32>()).store_plain::<f32>(0.5);
    vtable_entry_of_live::<PointFn>(road.as_c().cast(), POINT)(road, at.value());
    GET_WORLD_TRANSFORM.as_c_fn::<SeenFn>()(road, at.value(), space, 0);
    at.load_plain::<[f32; 3]>()
}

/// `at` is one of these stand-ins.
pub(super) fn is_as_told(at: Address) -> bool {
    AS_TOLD.iter().any(|own| core::ptr::from_ref(own).addr() == at.value())
}

/// The frame that lies at `at` is to be laid at the beginning.
pub(super) fn goes_back(at: f32) -> bool {
    at != BEGINNING
}

/// The frames of the highways in the live `sector` lie at the beginning from now on; `each` hears of every highway, and whether
/// its frame lay elsewhere.
fn lay_back(sector: Address, each: impl Fn(Address, bool)) {
    let lay = highway::proposed::pin::SET_SPLINE_PARAMETER.as_c_fn::<LayFn>();
    pipe_path::before_lock(); // a pass at work goes over what ships hang on
    for road in roads(sector) {
        let is_elsewhere = lies_elsewhere(road);
        each(road, is_elsewhere);
        if is_elsewhere {
            lay(road, BEGINNING);
        }
    }
}

/// Every PC in the same step, the one in which the sector `sector` is handed over: it flies from now on, on all of them.
pub(super) fn flies(sector: u64) {
    let Some(own) = leave::here(sector) else { return };
    lay_back(own, |_, is_elsewhere| {
        count(&FLEW);
        FLEW_SET.fetch_add(is_elsewhere.into(), Relaxed);
    });
}

/// Every PC in the same step, behind all else that is done then: the sector `sector` is everybody's from now on.
pub(super) fn opens(sector: u64) {
    let Some(own) = leave::here(sector) else { return };
    lay_back(own, |road, is_elsewhere| {
        count(&OPENED);
        RIDDEN.fetch_add(is_ridden(road).into(), Relaxed);
        SET.fetch_add(is_elsewhere.into(), Relaxed);
    });
    comes_off::opens(sector, roads(own));
    way_out::opens(sector, roads(own));
    if !HAVE_OPENED.iter().any(|had| had.get() == sector) {
        HAVE_OPENED[HAVE.fetch_add(1, Relaxed) % WAITING].set(sector);
    }
    match LATER.iter().find(|own| [0, sector].contains(&own.get().0)) {
        Some(own) => own.set((sector, gate::tick() + READ_AFTER)),
        None => count(&FULL),
    }
}

/// Of the sector a player left in step `since` the frames are looked after in step `tick`: nobody owns it, and none of `players` is in it.
pub(super) fn is_left(
    sector: u64,
    since: u64,
    tick: u64,
    owner: u32,
    mut players: impl Iterator<Item = u64>,
) -> bool {
    sector != 0 && owner == 0 && tick <= since + LEFT_FOR && players.all(|own| own != sector)
}

/// Every PC, behind each step: the frames of a sector whose last player has left it lie at the beginning from now on.
pub(super) fn left() {
    let tick = gate::tick();
    for (slot, was) in (1..=PLAYERS_MAX as u32).zip(&WAS_IN) {
        let player = scans::player_in(slot);
        let now = if player.is_null() { 0 } else { local::sector_key(player.value()) };
        let before = was.get();
        was.set(now);
        if before == 0 || before == now {
            continue;
        }
        match LEFT.iter().find(|own| [0, before].contains(&own.get().0)) {
            Some(own) => own.set((before, tick)),
            None => count(&FULL),
        }
    }
    for own in LEFT.iter().filter(|own| own.get().0 != 0) {
        let (sector, since) = own.get();
        let live = leave::here(sector);
        let live =
            live.filter(|_| is_left(sector, since, tick, owner_now(sector), WAS_IN.iter().map(Cell::get)));
        let Some(live) = live else {
            own.set((0, 0));
            continue;
        };
        if tick == since {
            for road in roads(live) {
                count(&LEFT_ROADS);
                LEFT_SUM.fetch_add(mark_of(road), Relaxed);
            }
        }
        if tick == since + GAP_AFTER && TESTS.load(Relaxed) {
            lay_aside(live);
        }
        if LAYS.load(Relaxed) && roads(live).any(lies_elsewhere) {
            lay_back(live, |_, is_elsewhere| _ = LEFT_SET.fetch_add(is_elsewhere.into(), Relaxed));
        }
    }
}

/// Where a frame that lies at `at` is laid for the test: `GAP` nearer to the beginning, or behind it, for back there is nothing.
pub(super) fn aside(at: f32) -> f32 {
    if at >= GAP { at - GAP } else { at + GAP }
}

/// See `TEST`: the frames of the highways in the live `sector`.
fn lay_aside(sector: Address) {
    let lay = highway::proposed::pin::SET_SPLINE_PARAMETER.as_c_fn::<LayFn>();
    pipe_path::before_lock(); // as in `lay_back`
    for road in roads(sector) {
        lay(road, aside(lies_at(road)));
        count(&LEFT_GAP);
    }
}

/// What the frame of the live highway `road` adds to a number made of where they lie.
fn mark_of(road: Address) -> u64 {
    attention::mark(attention::runtime_of(road), lies_at(road).to_bits() as i32)
}

/// These frames lie elsewhere than at the beginning now, and no others.
fn note_lies(lie: impl Iterator<Item = (u64, u32)>) {
    let mut lie = lie.fuse();
    LAY.iter().for_each(|own| own.set(lie.next().unwrap_or((0, 0))));
}

/// Every PC in the same step, at each look at where the players are: the frames that are due are read, and those in sectors that
/// fly.
pub(super) fn look() {
    for road in flies::all().filter_map(leave::here).flat_map(roads) {
        FLEW_SUMS[usize::from(is_ridden(road))].fetch_add(mark_of(road), Relaxed);
    }
    let opened = HAVE_OPENED.iter().map(Cell::get).filter(|_| asks::wanted());
    let opened = opened.filter(|&sector| sector != 0 && owner_now(sector) == 0);
    let lie = opened.filter_map(leave::here).flat_map(roads).filter(|&road| lies_elsewhere(road));
    let name = |road| leave::key_by_all(attention::runtime_of(road)).unwrap_or(u64::MAX);
    note_lies(lie.map(|road| (name(road), lies_at(road).to_bits())));
    for own in &LATER {
        let (sector, from) = own.get();
        if sector == 0 || gate::tick() < from {
            continue;
        }
        own.set((0, 0));
        // With an owner again they lie elsewhere on each PC.
        for road in leave::here(sector).filter(|_| owner_now(sector) == 0).into_iter().flat_map(roads) {
            count(&READ);
            SUM.fetch_add(mark_of(road), Relaxed);
        }
    }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rd_opened", OPENED.load(Relaxed));
    row.u64("sown_rd_ridden", RIDDEN.load(Relaxed));
    row.u64("sown_rd_set", SET.load(Relaxed));
    row.u64("sown_rd_read", READ.load(Relaxed));
    row.hex64("sown_rd_sum", SUM.load(Relaxed));
    row.u64("sown_rd_full", FULL.load(Relaxed));
    row.u64("sown_rd_asked", ASKED.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_rd_flew", FLEW.load(Relaxed));
    row.u64("sown_rd_flew_set", FLEW_SET.load(Relaxed));
    row.hex64("sown_rd_flew_sum", FLEW_SUMS[0].load(Relaxed));
    row.hex64("sown_rd_flew_ride", FLEW_SUMS[1].load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.key("sown_rd_lies");
    for (i, (road, at)) in LAY.iter().map(Cell::get).filter(|own| own.0 != 0).enumerate() {
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_hex_u64(road).append_char(b':').append_hex_u64(at.into());
    }
    row.u64("sown_rd_left", LEFT_ROADS.load(Relaxed));
    row.u64("sown_rd_left_set", LEFT_SET.load(Relaxed));
    row.hex64("sown_rd_left_sum", LEFT_SUM.load(Relaxed));
    row.u64("sown_rd_left_gap", LEFT_GAP.load(Relaxed));
}
