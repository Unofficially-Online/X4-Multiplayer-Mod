//! A safe place that a script asks X4 for, on the other side of the border of a sector with an owner. X4 looks what
//! stands around the place, and what others have reserved there. In a sector it takes the zone that lies there; when
//! the script keeps the place for its ship and there is no zone, X4 makes one.
//! - A place in an owned sector, for a script every PC runs: each PC found other ships there, other zones and other
//!   places kept, so the ship flew elsewhere on each. Now X4 looks only at what stands still there on every PC,
//!   stations and gates, and at zones of the map. Nothing is made, and nothing is kept (`commands`).
//! - A place outside, for the script of an owned sector: X4 made a zone there on the owner's PC alone, or let one
//!   there live a minute longer. Now it takes no zone at all, and only the highways of the sector are in the way.
//!
//! Either ship asks again when it has crossed the border: its pilot begins anew there, on the side the place is on. A
//! script every PC runs also gets no zone made for ships when it asks which zone lies at a place in an owned sector.
//! X4's move across a border gets a zone of the map (`moves`). Its other actions that need a zone at a place in an owned
//! sector still make one where there is none, and that differs from PC to PC: such a zone takes its numbers from this PC's
//! own part (`own_zone`). And X4 keeps a zone alive
//! by finding it; what an owned sector's work finds outside is not kept by that (`does_not_keep`). A patrol of an owned
//! sector that would hide in another one had a zone made there, on its owner's PC alone (READING; MEASURED, s58-new: one
//! zone too many there, for less than a hundred steps). Now it is told there is none (`makes_none`), for which X4 and the
//! script have an answer, and it asks again when it has come there, on every PC.
//! A miner or a ship that collects wrecks asks X4 for a rock or a wreck at a place. X4 makes them there out of what the
//! region has, and a zone for them, on the owner's PC alone (MEASURED, s73-new, step 1,037: a zone too many in the sector
//! of another world, for less than 64 steps). So a miner's script in an owned sector finds no rock in another one
//! (`rocks_in`): X4's looks for the nearest place to mine then. One that collects wrecks would give its order up instead,
//! and a player would read that there are none where some are: `salvage` has every PC make the wreck. That such a one asks
//! is counted.
//! A script every PC runs that asks for some in an owned sector found others on each PC: those X4 had made there, by which
//! player looks on and for whom, are its owner's alone. So nobody's own ones count (`sown_sf_rocks_in`). A miner's script
//! finds none on any PC, as X4's own answer is where a player looks on and nothing lies there, and asks as ever when its ship
//! has come there. One that wants a list of wrecks gets one its owner has found or made for it: see `offered`.
//! In which zone something new stands says `put_down`. Not covered: a script that puts something new at a safe place finds only
//! stations and gates in its way.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{
    class_id, component, find_region_object_action, get_zone_at_position_action, get_zone_exit_pos_action,
    mining, region, safe_position, script_ask, script_node, sector, thread_state, zone,
};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, facts, gate, guard, image, stack, tls};

use super::commands::{Runs, runs};
use super::events::count;
use super::{Decides, decides, leave, local, offered, put_down, salvage};

/// What X4 does for such a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// What it always does.
    X4s,
    /// It looks only at what every PC has there.
    Common,
    /// It takes no zone of the sector, so it makes none and keeps none alive.
    Looks,
}

/// The way for a script that `runs` there and a place that `lies` there.
pub(super) fn way(runs: Runs, lies: Decides) -> Way {
    match (runs, lies) {
        (Runs::Everyone, Decides::Everyone)
        | (Runs::Here, Decides::Here)
        | (Runs::Elsewhere, Decides::Elsewhere) => Way::X4s,
        (Runs::Everyone, _) => Way::Common,
        _ => Way::Looks,
    }
}

/// X4's `Zone::GetSafePos` and `Sector::GetSafePos` take the same: the space, where the answer goes, in a zone a list
/// of boxes and in a sector the place to keep, the place asked for, and then on the stack
pub(super) type SafeFn = extern "C" fn(
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize, // whether places kept there count,
    usize, // all but this one,
    usize, // what stands in the way, a filter; 0: whatever has a body of its own,
    usize,
    usize,
    usize,
) -> usize;
/// See `SafeFn`: the one in a zone, which the job engine asks for a new ship. `trade::sites` stands there.
pub(super) const ROOM: u32 = zone::proposed::function::GET_SAFE_POS.rva;
/// X4's `Sector::FindZoneAt(sector, where the zone goes, the place)`.
pub(super) type FindFn = extern "C" fn(usize, Address, usize) -> usize;

/// X4's question which sector an expression names: the expression, where the answer goes, the frame.
type SectorFn = extern "C" fn(usize, Address, usize) -> usize;

/// Safe places that every PC works out alike,
static COMMON: AtomicU64 = AtomicU64::new(0);
/// and those an owned sector's script only looked for.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// Zones made for ships that lay at such a place and were not taken.
static PASSED: AtomicU64 = AtomicU64::new(0);
/// Zones that a script every PC runs made in an owned sector, with numbers of this PC's own,
static OWN_ZONES: AtomicU64 = AtomicU64::new(0);
/// and those X4 made there while a record was done.
static RECORDS_ZONES: AtomicU64 = AtomicU64::new(0);
/// and those that an owned sector's work made outside.
static ABROAD: AtomicU64 = AtomicU64::new(0);
/// The last of these and of `NONE`: the step, the sector, and where in X4 (9.00) it was asked for, the innermost first.
static ASKED: [Cell<(u64, u64, [u32; ASKERS])>; NAMED] = [const { Cell::new((0, 0, [0; ASKERS])) }; NAMED];
/// How many of them have a name,
const NAMED: usize = 4;
/// and how many places in X4 each.
const ASKERS: usize = 8;
/// Zones that a script of an owned sector would have had made outside.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Rocks that a script of an owned sector would have had made outside,
static NO_ROCKS: AtomicU64 = AtomicU64::new(0);
/// wrecks it asked X4 for there, which are on this PC alone if X4 made them,
static WRECKS_OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// and searches for some in an owned sector by scripts every PC runs.
static ROCKS_INWARD: AtomicU64 = AtomicU64::new(0);
/// Zones outside that an owned sector's work found and did not keep alive.
static UNKEPT: AtomicU64 = AtomicU64::new(0);
/// In X4's action: a script wants all there are.
const ALL: usize = 0x198;
/// How X4 looks for a zone now.
static NOW: Cell<Way> = Cell::new(Way::X4s);

/// A filter of X4's: its table, and the marks it can have.
#[repr(C)]
struct Filter {
    /// Where its table is.
    table: Cell<usize>,
    /// The marks X4's own filters can have. This one has none.
    marks: [usize; 7],
}
/// The places in its table; X4 asks one of them, whether an object is in the way.
const QUESTIONS: usize = 5;
/// That one.
const IS_IN_THE_WAY: usize = 3;
/// See `Filter`.
static TABLE: [Cell<usize>; QUESTIONS] = [const { Cell::new(0) }; QUESTIONS];
/// What stands still on every PC.
static STANDS: Filter = Filter { table: Cell::new(0), marks: [0; 7] };

/// Whether the object at `object` stands in the way on every PC.
extern "C" fn stands(_: usize, object: Address) -> u8 {
    let is = |class: u32| object.component().and_then(|own| own.is_class(class as i32)) == Some(true);
    let is_still = is(class_id::proposed::STATION) || is(class_id::proposed::GATE);
    u8::from(is_still && !leave::only_here(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()))
}

/// See `stands`.
pub(super) fn stands_for_all(object: Address) -> bool {
    stands(0, object) != 0
}

/// Any other question to it: X4 asks none.
extern "C" fn itself(own: usize, _: usize) -> usize {
    own
}

/// The filter of what stands still.
pub(super) fn filter() -> usize {
    for (i, place) in TABLE.iter().enumerate() {
        let code = match i {
            IS_IN_THE_WAY => Code::of(stands as extern "C" fn(usize, Address) -> u8),
            _ => Code::of(itself as extern "C" fn(usize, usize) -> usize),
        };
        place.set(code.address().value());
    }
    STANDS.table.set(core::ptr::from_ref(&TABLE).expose_provenance());
    core::ptr::from_ref(&STANDS).expose_provenance()
}

/// Sectors can have an owner, and what runs is the simulation, on the frame thread.
pub(super) fn is_ours() -> bool {
    super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3
}

/// Whether a script that `runs` there asks about its own side, in the sector `sector`; 0: no sector, or one X4 makes at
/// every load.
pub(super) fn is_one_side(sector: u64, runs: Runs, lies: Decides) -> bool {
    sector != 0 && way(runs, lies) == Way::X4s
}

/// Whether the script that runs now asks about its own side of the border, in the sector that `space` is or lies in: for
/// the parts of ours that answer such a question in X4's place (`safe_place`, `trade_search`). What they keep of an
/// answer, or leave out, is the same then on every PC that runs the script, and no other script comes upon it. A space
/// around several sectors is on no side: some of them can have an owner. Without owners there is only one side.
pub(crate) fn on_one_side(space: usize) -> bool {
    if !super::requested() {
        return true;
    }
    let sector = local::sector_key(space);
    is_ours() && is_one_side(sector, runs(), decides(sector))
}

/// The way for the script that runs now and a place in the zone or sector at `space`.
fn way_to(space: usize) -> Way {
    if !is_ours() {
        return Way::X4s;
    }
    let way = way(runs(), decides(local::sector_key(space)));
    match way {
        Way::X4s => {}
        Way::Common => count(&COMMON),
        Way::Looks => count(&LOOKED),
    }
    way
}

/// Which places kept there count, all but which, and what stands in the way, as the script asked and as `way` has it.
pub(super) fn around(way: Way, asked: [usize; 3], stands: impl Fn() -> usize) -> [usize; 3] {
    if way == Way::Common { [0, 0, stands()] } else { asked }
}

/// A script asks for a safe place in the zone at `space`, or the job engine for a new ship (`job_places`), or X4 for a station
/// of the galaxy's first ones that a faction has lost and builds again: every PC does that, and X4 throws one place after the
/// other from a word it keeps for that station until one is free. Where the ships of an owned sector were in the way, the
/// station would have stood elsewhere on each PC, and the word would have gone on another way for good (READING).
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn in_zone(
    space: usize,
    to: usize,
    boxes: usize,
    at: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
    kept: usize,
    but: usize,
    what: usize,
    l: usize,
    m: usize,
    n: usize,
) -> usize {
    let [kept, but, what] = around(way_to(space), [kept, but, what], filter);
    let ask = zone::proposed::function::GET_SAFE_POS.as_c_fn::<SafeFn>();
    ask(space, to, boxes, at, a, b, c, d, e, f, g, h, i, j, k, kept, but, what, l, m, n)
}

/// A script asks for a safe place in the sector at `space`, `keep` of 0 without keeping it.
#[allow(clippy::too_many_arguments)]
extern "C" fn in_sector(
    space: usize,
    to: usize,
    keep: usize,
    at: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
    kept: usize,
    but: usize,
    what: usize,
    l: usize,
    m: usize,
    n: usize,
) -> usize {
    let way = way_to(space);
    let [kept, but, what] = around(way, [kept, but, what], filter);
    let keep = if way == Way::X4s { keep } else { 0 };
    let ask = sector::proposed::function::GET_SAFE_POS.as_c_fn::<SafeFn>();
    let before = NOW.get();
    NOW.set(way);
    let answer = ask(space, to, keep, at, a, b, c, d, e, f, g, h, i, j, k, kept, but, what, l, m, n);
    NOW.set(before);
    answer
}

/// X4 looks for the zone at that place of the sector. To look for one that X4 made for ships keeps it for a minute
/// more: so a script of an owned sector takes none at all.
extern "C" fn find(space: usize, to: Address, at: usize) -> usize {
    let way = if is_ours() { NOW.get() } else { Way::X4s };
    if way == Way::Looks {
        to.store_plain::<Address>(Address::NULL);
        return to.value();
    }
    find_for(way, space, to, at)
}

/// The same for the script that asks for nothing but that zone, or has one made there (`put_down`). The script of an owned
/// sector gets what X4 has.
extern "C" fn find_alone(space: usize, to: Address, at: usize) -> usize {
    match way_to(space) {
        Way::Common => put_down::find(space, to, at),
        way => find_for(way, space, to, at),
    }
}

/// A script looks for rocks or wrecks in a sector, and X4 makes some where there are none: see the head.
extern "C" fn rocks_in(expression: usize, to: Address, frame: usize) -> usize {
    let answer = script_ask::proposed::function::SECTOR.as_c_fn::<SectorFn>()(expression, to, frame);
    let sector = to.load_plain::<Address>();
    offered::begins(None);
    if sector.is_null() || !is_ours() {
        return answer;
    }
    match way(runs(), decides(local::sector_key(sector.value()))) {
        Way::X4s => {}
        Way::Common => {
            count(&ROCKS_INWARD);
            if asks_for_all(expression) {
                offered::begins(Some(sector));
            } else {
                to.store_plain::<Address>(Address::NULL);
            }
        }
        Way::Looks if is_for_wrecks(expression) => count(&WRECKS_OUTSIDE),
        Way::Looks => {
            count(&NO_ROCKS);
            to.store_plain::<Address>(Address::NULL);
        }
    }
    answer
}

/// The action whose words for a sector these are.
fn action_of(expression: usize) -> Address {
    Address::new(expression - find_region_object_action::proposed::SECTOR_EXPRESSION)
}

/// It looks for wrecks, not for rocks.
fn is_for_wrecks(expression: usize) -> bool {
    let number = action_of(expression).offset(script_node::proposed::TYPE).load_plain::<u32>();
    number == find_region_object_action::proposed::FOR_WRECKS
}

/// It wants a list of all there are, not the nearest one.
fn asks_for_all(expression: usize) -> bool {
    action_of(expression).offset(ALL).load_plain::<u8>() != 0
}

/// X4's zone at that place, for `Common` none that X4 made for ships. A zone of the map comes before such a one (X4's
/// rank of its kind, -1 for those made), so none is hidden by it. But one of those made in which a station stands is as good
/// as one of the map, and X4 ranks it like the others: a ship's that is nearer hides it on the PC that has that
/// (`put_down::standing`).
pub(super) fn find_for(way: Way, space: usize, to: Address, at: usize) -> usize {
    let answer = sector::function::FIND_ZONE_AT.as_c_fn::<FindFn>()(space, to, at);
    let found = to.load_plain::<Address>();
    let is_temporary = || found.offset(zone::proposed::IS_TEMPORARY).load_plain::<u8>() != 0;
    if way == Way::Common && !found.is_null() && is_temporary() {
        count(&PASSED);
        to.store_plain::<Address>(put_down::standing(space, at).unwrap_or(Address::NULL));
    }
    answer
}

/// X4 keeps a zone that it made for ships a minute more when it finds it. An owned sector's work runs on one PC alone:
/// a zone outside that it found would live longer there than on the others. So such a look does not count.
pub(crate) fn does_not_keep(zone: usize) -> bool {
    let is_abroad = is_ours()
        && !leave::is_as_is()
        && local::here()
        && decides(local::sector_key(zone)) == Decides::Everyone;
    if is_abroad {
        count(&UNKEPT);
    }
    is_abroad
}

/// The calls of a script's own actions that have a zone made (9.00): `reserve_space` and `get_zone_at_position`. Both do
/// without one when they get none.
const SCRIPTS: [u32; 2] = [0xbe_2a3d, 0xbe_3d06];
/// Bytes of a call.
const CALL: usize = 5;

/// Whether the bytes `call`, which stand before `next`, call what is at `target`.
pub(super) fn is_call(call: [u8; CALL], next: usize, target: usize) -> bool {
    let [code, far @ ..] = call;
    code == 0xe8 && next.wrapping_add_signed(i32::from_le_bytes(far) as isize) == target
}

/// One of `calls` has a zone made, and goes on at `next`.
pub(super) fn makes(calls: &[u32], next: usize) -> bool {
    let target = image::address(sector::site::CREATE_TEMP_ZONE_POST_NOW.rva).value();
    calls.iter().any(|&call| {
        let call = image::address(call);
        let bytes = || call.read::<[u8; CALL]>().is_some_and(|bytes| is_call(bytes, next, target));
        call.value() + CALL == next && bytes()
    })
}

/// Work of a sector of this PC's own asks for a zone in the sector at `sector`, which nobody owns: one more in `counter`.
fn asked_outside(sector: usize, counter: &AtomicU64) {
    let mut askers = [0; ASKERS];
    stack::capture_rvas(0, &mut askers);
    let before = ABROAD.load(Relaxed) + NONE.load(Relaxed);
    ASKED[before as usize % NAMED].set((gate::tick(), local::sector_key(sector), askers));
    count(counter);
}

/// X4 would make a zone in the sector at `sector`, for the call that goes on at `next`. True: it makes none, for a script
/// of an owned sector asks, and nobody owns that sector.
pub(crate) fn makes_none(next: usize, sector: usize) -> bool {
    let is_none = makes(&SCRIPTS, next)
        && is_ours()
        && !leave::is_as_is()
        && local::here()
        && decides(local::sector_key(sector)) == Decides::Everyone;
    if is_none {
        asked_outside(sector, &NONE);
    }
    is_none
}

/// A zone X4 makes in a sector that `lies` decides for is to have numbers from this PC's own list, and would not by itself:
/// what makes it is no work of an owner (`is_own`), so another PC may do without it.
pub(super) const fn takes_own(is_own: bool, lies: Decides) -> bool {
    !is_own && !matches!(lies, Decides::Everyone)
}

/// X4 makes a zone in the sector at `sector`, by `make`. In an owned one a script every PC runs may find a zone on one
/// PC and make it on another: the shared numbers and X4's shared random word stay as they are. So too when a record is
/// done: every PC puts the same thing in the same place there, but whether X4 needs a zone for it goes by what this PC
/// has around it. X4's thread for regions makes zones too, on the owner's PC alone (`local::beside`).
pub(crate) fn own_zone<R: Default>(sector: usize, make: impl FnOnce() -> R) -> R {
    if !is_ours() {
        return local::beside(sector, make);
    }
    let lies = decides(local::sector_key(sector));
    let (is_own, is_as_is) = (local::here(), leave::is_as_is());
    if is_own && lies == Decides::Everyone && !is_as_is {
        asked_outside(sector, &ABROAD);
    }
    if !takes_own(is_own, lies) {
        return make();
    }
    count(if is_as_is { &RECORDS_ZONES } else { &OWN_ZONES });
    let word = tls::x4_block().offset(thread_state::RNG_STATE);
    let before = word.read::<u64>();
    super::carry(true);
    guard::finally(make, || {
        super::carry(false);
        leave::as_is(is_as_is); // the rest of a record's step runs as before
        if let Some(before) = before {
            word.store_plain::<u64>(before);
        }
    })
}

/// X4's calls: three for a safe place, one for the zone at a place, one for a place at the end of a zone, one for the
/// sector where rocks or wrecks are to be found, one that makes some, one that looks for them. Another one looks for them in
/// the store: that call is ours already, for the order of what is made (x4/scripts/region_spawn.h), and asks `offered`.
const CALLS: usize = 8;
/// They.
static FACTS: [&facts::Site; CALLS] = [
    &safe_position::proposed::site::IN_ZONE_CALL,
    &safe_position::proposed::site::IN_SECTOR_CALL,
    &sector::proposed::site::SAFE_ZONE_CALL,
    &get_zone_at_position_action::proposed::site::FIND_CALL,
    &get_zone_exit_pos_action::proposed::site::PLACE_CALL,
    &find_region_object_action::proposed::site::SECTOR_CALL,
    &find_region_object_action::proposed::site::MAKER_CALL,
    &find_region_object_action::proposed::site::REGION_SEARCH_CALL,
];
/// Our places in them.
static SITES: [Site; CALLS] = [const { Site::new() }; CALLS];
/// Each calls one of these, which leads to our function.
static STUBS: [Cell<Option<Stub<4096>>>; CALLS] = [const { Cell::new(None) }; CALLS];
/// The owner of the calls.
const NAME: &CStr = c"sector_owner_safe";
/// Not tried yet.
const X4S: u32 = 0;
/// The calls are ours.
const OURS: u32 = 1;
/// They could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// All calls are ours, or none.
fn install() -> bool {
    let called = [
        zone::proposed::function::GET_SAFE_POS.rva,
        sector::proposed::function::GET_SAFE_POS.rva,
        sector::function::FIND_ZONE_AT.rva,
        script_ask::proposed::function::SECTOR.rva,
        mining::proposed::function::FIND_REGION_OBJECT.rva,
        region::proposed::function::THINGS_THERE.rva,
    ];
    if !called.into_iter().all(image::mapped) {
        return false;
    }
    let hooks = [
        Code::of(in_zone as SafeFn),
        Code::of(in_sector as SafeFn),
        Code::of(find as FindFn),
        Code::of(find_alone as FindFn),
        Code::of(in_zone as SafeFn),
        Code::of(rocks_in as SectorFn),
        Code::of(salvage::on_make as salvage::MakeFn),
        Code::of(offered::search as offered::SearchFn),
    ];
    let aimed = SITES.iter().zip(FACTS).zip(&STUBS).zip(hooks).all(|(((site, fact), kept), hook)| {
        site.aim_call(fact, NAME, None);
        let near = || Stub::near(fact, hook, |code| site.reaches(code));
        let Some(stub) = kept.get().or_else(near) else {
            return false;
        };
        kept.set(Some(stub));
        site.aim_call(fact, NAME, Some(stub.code()));
        true
    });
    aimed && Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: the calls are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.store(X4S, Relaxed);
    Set::all_or_none(&SITES).restore()
}

/// The calls are X4's on this PC, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_sf_state", STATE.load(Relaxed));
    row.u64("sown_sf_common", COMMON.load(Relaxed));
    row.u64("sown_sf_looked", LOOKED.load(Relaxed));
    row.u64("sown_sf_passed", PASSED.load(Relaxed));
    row.u64("sown_sf_own", OWN_ZONES.load(Relaxed));
    row.u64("sown_sf_records", RECORDS_ZONES.load(Relaxed));
    row.u64("sown_sf_abroad", ABROAD.load(Relaxed));
    row.u64("sown_sf_unkept", UNKEPT.load(Relaxed));
    row.u64("sown_sf_no_rocks", NO_ROCKS.load(Relaxed));
    row.u64("sown_sf_wrecks", WRECKS_OUTSIDE.load(Relaxed));
    row.u64("sown_sf_rocks_in", ROCKS_INWARD.load(Relaxed));
}

/// The part of the `PERF_MORE` row: the last zones an owned sector's work asked for outside, `step:sector:place/place..`.
pub(super) fn more_fields(row: &mut Row<'_>) {
    let none = NONE.load(Relaxed);
    let all = ABROAD.load(Relaxed) + none;
    row.u64("sown_sf_none", none);
    row.key("sown_sf_abroad_by");
    for (i, at) in (all.saturating_sub(NAMED as u64)..all).enumerate() {
        let (tick, sector, askers) = ASKED[at as usize % NAMED].get();
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_u64(tick).append_char(b':').append_hex_u64(sector).append_char(b':');
        for (j, &asker) in askers.iter().take_while(|&&asker| asker != 0).enumerate() {
            if j > 0 {
                row.append_char(b'/');
            }
            row.append_hex(asker);
        }
    }
}
