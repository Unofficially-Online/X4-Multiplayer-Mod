//! What a script does to somebody else. A leader who flies through a gate orders its wing men to wait behind it, a
//! station's manager gives a trader its next order, a carrier calls its fighters home. The scripts of an owned sector
//! run on one PC alone, so when the one who is told lies outside, it got its order on that PC only and flew on there
//! differently (MEASURED: thirteen ships of one wing, one of them beside a player).
//! So a command never reaches across the border of a sector with an owner, as a formation does not (`wings`): X4's
//! action looks for the ship, or for the order it is to change, and finds none. X4 has that answer itself, for a ship
//! that is gone: the action does nothing, and the script goes on. A wing man follows its leader by its own order then,
//! and a manager asks again when the ship is inside.
//! The same holds for a place a ship reserves in the zone of another sector, at the gate it will come out of: X4 sends
//! the next ship around it, so ships every PC works out fly elsewhere on the owner's PC. (MEASURED at step 1,375:
//! eight such places, of six ships.) It is reserved when the ship is there and its script begins anew, on every PC. A
//! place from before the sector had an owner is not given back from there, it runs out. Nor does a ship every PC works
//! out keep a place in an owned sector: each PC has other places kept there, so it had another number on each, and only
//! the owner's zone told the ship when its time was over (`safe`).
//! The other way, a script every PC runs commands a ship in an owned sector on all of them: that is only counted. What
//! only this PC has can be told anything, for nobody else misses it. A ship that was made while its sector had an owner is no
//! such thing once it is told (`leave::key_told`): it has no number all PCs share, so such commands were done on one PC alone
//! (`sown_co_strangers`: three on each PC of hl12-loop, 0512, at other steps on each); `sown_co_by_name` counts those that
//! are not any longer. That a ship inside gets another leader, or lets
//! go one outside, is not a command to somebody else: `leaders` does it. A yard's task to equip a ship is told
//! (`gives`), and so is one to take a ship apart.
//! And a pilot counts itself on a ship it attacks, and off it when it is done: others look there and choose a ship with
//! fewer attackers. One that has flown out of the sector of its attacker counted him on one PC alone (READING). Now a
//! pilot is not counted across a border, as if he had not begun yet; `standing` forgets the count of a ship that crosses.
//! A sector its owner hands over is outside for the scripts of his other sectors, too, from the step in which he tells its
//! people for the last time until it opens (`lies`): an order somebody there got after that stood on his PC alone when the
//! sector was everybody's again. MEASURED in s88-save-hand: a leader elsewhere took three fighters in a sector that stood for
//! 600 steps, they had the orders of their jobs with him on one PC, and the game parted at the third step behind the opening.
//! SO IS IT FOR THE ENDS OF HIS SCRIPTS ON THE OTHER PCs. The people of such a sector come in some records, one behind the other. In
//! the step of each their scripts end on every PC, and their orders are made anew. When a leader comes behind his wing men, the end
//! of his script calls off what he had ordered them. His owner's PC left that, for he had told them by then, and the others did
//! it, to the orders just made anew. MEASURED (test-meets-0523 and -0524, world 2): two raiders' escorts were to wait for
//! 300 s, they were made anew in 3,284 and 3,285 and their leader in 3,323; behind that both had the order on the owner's PC
//! alone, and the look before the sector opened took a round more. Now the others leave it, too, as soon as somebody there is
//! made anew (`travel::are_anew`). `sown_co_anew` counts these: each PC's own, above 0 on one that does not own the sector.
//! Not covered: what a script ends with in a crossing between its owner's last word about the wing man and that word's step is
//! left by the owner and done by the others; the wing man's orders are made anew behind it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::ai_order::proposed as ai_order;
use x4::data::script_ask::proposed::function::{CAST, ENTITY, OBJECT, ZONE};
use x4::data::zone_places::proposed::function::RESERVE;
use x4::data::{
    add_build_to_expand_station_action, add_build_to_modify_object_action, add_build_to_recycle_ship_action,
    cancel_all_orders_action, cancel_order_action, cancel_space_reservation_action, component,
    create_order_action, edit_order_param_action, reserve_space_action, safe_position, script,
    set_object_commander_action, set_order_state_action, start_script_action,
};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, image, registry};

use super::events::{Kinds, count};
use super::{
    Decides, asks, boarding_pods, decides, expands, gives, known, leaders, leave, local, pilot, player_news,
    trade, travel, wrote,
};

/// X4's question which ship an expression names: the expression, where the answer goes, the frame and two more.
type AskFn = extern "C" fn(usize, Address, usize, usize, usize) -> usize;
/// X4's cast of an order's number to the order: the object, and what it is asked for as. The order, or 0.
type CastFn = extern "C" fn(usize, usize, usize, usize, usize) -> Address;
/// A zone keeps a place for a ship: the zone, the place, its transform and something more.
type ReserveFn = extern "C" fn(Address, usize, usize, usize);

/// Who runs a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Runs {
    /// Every PC.
    Everyone,
    /// This one alone.
    Here,
    /// Another one does; here it only ends, and does nothing.
    Elsewhere,
}

/// What becomes of a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    /// X4 does it: both are on the same side.
    X4s,
    /// X4 does it on every PC, in a sector one of them works out.
    Inward,
    /// Nobody does it: it is for somebody every PC works out,
    Nobodys,
    /// or for somebody in the sectors of another PC.
    Others,
}

/// The fate of a command of a script that `runs` there, for an object that `lies` there.
pub(super) fn fate(runs: Runs, lies: Decides) -> Fate {
    match (runs, lies) {
        (Runs::Everyone, Decides::Everyone)
        | (Runs::Here, Decides::Here)
        | (Runs::Elsewhere, Decides::Elsewhere) => Fate::X4s,
        (Runs::Everyone, _) => Fate::Inward,
        (_, Decides::Everyone) => Fate::Nobodys,
        _ => Fate::Others,
    }
}

/// X4's actions, by the call that finds whom they are for, and its two answers that `leaders` gives.
const CALLS: usize = 18;
/// `create_order`, `cancel_all_orders`, `start_script`, `set_object_commander` (and `remove_object_commander`),
/// `cancel_order`, `edit_order_param`, `set_order_state`, `cancel_space_reservation`: they count as 1 to 8. Then the
/// three calls that reserve a place, which count as 9, `.commander` and `.assignment`, three `gives` counts:
/// `add_build_to_recycle_ship`, `add_build_to_modify_ship`, and the end of an order about such a task, and one that
/// `expands` counts: `add_build_to_expand_station`. The last are `add_mad_score` and `reduce_mad_score`, which count
/// as 18.
static FACTS: [&facts::Site; CALLS] = [
    &create_order_action::proposed::site::OBJECT_CALL,
    &cancel_all_orders_action::proposed::site::OBJECT_CALL,
    &start_script_action::proposed::site::OBJECT_CALL,
    &set_object_commander_action::proposed::site::OBJECT_CALL,
    &cancel_order_action::proposed::site::ORDER_CALL,
    &edit_order_param_action::proposed::site::ORDER_CALL,
    &set_order_state_action::proposed::site::ORDER_CALL,
    &cancel_space_reservation_action::proposed::site::ZONE_CALL,
    &reserve_space_action::proposed::site::FOUND_ZONE_CALL,
    &reserve_space_action::proposed::site::OWN_ZONE_CALL,
    &safe_position::proposed::site::RESERVE_CALL,
    &script::proposed::site::COMMANDER_CALL,
    &script::proposed::site::ASSIGNMENT_CALL,
    &add_build_to_recycle_ship_action::proposed::site::STATION_CALL,
    &add_build_to_modify_object_action::proposed::site::STATION_CALL,
    &ai_order::site::BUILD_TASK_CALL,
    &add_build_to_expand_station_action::proposed::site::STATION_CALL,
    &ATTACKED_CALL,
];
/// X4's question for an object that may be a part of a ship; the answer goes where `OBJECT`'s goes.
const PART: Function = Function::new(0xd2_1830, 0, c"", c"script_ask.part");
/// Where the two actions about attackers ask whom one more or one less attacks; without an answer they do nothing.
const ATTACKED_CALL: facts::Site = facts::Site::new(0xc3_ed37, &[], None, PART.rva, SiteKind::Call, 0);
/// `create_order`,
const MAKES: usize = 0;
/// `start_script` asks for whatever can run a script,
const START: usize = 2;
/// the ones from here on for an order,
const ORDERS: usize = 4;
/// `cancel_space_reservation` for a zone.
const GIVE_BACK: usize = 7;
/// The first of the calls that reserve.
const KEEP: usize = 8;
/// See `leaders`: this one is done in the step of a record, when it is not for somebody outside.
const LEADS: usize = 3;
/// See `ATTACKED_CALL`.
const ATTACKED: usize = 17;

/// Commands to somebody in nobody's sector that were not carried out,
static NOBODYS: AtomicU64 = AtomicU64::new(0);
/// and to somebody in another owner's.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Of both, how many of which action.
static LEFT: Kinds = Kinds::new();
/// Commands of scripts all PCs run to a ship in an owned sector: the same on every PC.
static INWARD: AtomicU64 = AtomicU64::new(0);
/// Such commands about an order or a place there, which the PCs may have different ones of.
static INWARD_THINGS: AtomicU64 = AtomicU64::new(0);
/// Commands to somebody in a sector this PC hands over (`lies`) that were not carried out: each PC's own.
static HANDED: AtomicU64 = AtomicU64::new(0);
/// The same in a sector another PC hands over, of a script that only ends here.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Commands to somebody outside whom only this PC knows, carried out.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Commands to somebody outside who was made while his sector had an owner, not carried out.
static BY_NAME: AtomicU64 = AtomicU64::new(0);

/// Who runs the script that commands now.
pub(super) fn runs() -> Runs {
    if trade::muted() {
        Runs::Elsewhere
    } else if trade::script().is_some() {
        Runs::Here
    } else {
        Runs::Everyone
    }
}

/// Who does what the script that runs now does to all PCs: as `runs`, but what this PC does after an owner is that one's
/// (`leave::as_owner`).
pub(super) fn tells() -> Runs {
    if leave::is_again() { Runs::Elsewhere } else { runs() }
}

/// Who works out what lies in the sector `key`, for somebody whose script `runs` there and who does something to it: as
/// `decides`, but everybody where its owner has told its people for the last time (`travel::has_told_people`), and on the other
/// PCs where they are made anew (`travel::are_anew`).
pub(super) fn lies(runs: Runs, key: u64) -> Decides {
    side(runs, decides(key), || travel::has_told_people(key), || travel::are_anew(key))
}

/// See `lies`: the thing `lies` there, and its owner `has_told` its people, or they `are_anew` here. For a script every PC runs
/// nothing changes, for only the owner knows that he has.
pub(super) fn side(
    runs: Runs,
    lies: Decides,
    has_told: impl FnOnce() -> bool,
    are_anew: impl FnOnce() -> bool,
) -> Decides {
    let is_over = match (runs, lies) {
        (Runs::Here, Decides::Here) => has_told(),
        (Runs::Elsewhere, Decides::Elsewhere) => are_anew(),
        _ => false,
    };
    if is_over { Decides::Everyone } else { lies }
}

/// What the script that runs now does to the object at `object` goes on where people are told for the last time. A new leader is
/// a record's in any case. What a script gives back at its end, with the people of its sector, goes with the last turn, which is
/// read behind that: only the orders are told by then. And who is not told yet orders himself with his own last word, which is
/// read in a step of its own; after it his orders are made anew on every PC (`orders::rebuild`). Without them some of X4's
/// scripts would try again in every step (v3-scripts, READING). One that `runs` elsewhere only ends here.
fn as_ever(action: usize, runs: Runs, object: Address) -> bool {
    let ends = || runs == Runs::Elsewhere || trade::is_ending();
    let is_itself = || trade::script().is_some_and(|own| own == object || pilot::of(object) == Some(own));
    action == LEADS || action >= GIVE_BACK && ends() || is_itself()
}

/// The action `action` of the script that runs now is for the object at `object`: X4 must not find it.
fn leaves(action: usize, object: Address) -> bool {
    if !super::requested() || object.is_null() || leaders::is_doing() {
        return false;
    }
    let (runs, key) = (runs(), local::sector_key(object.value()));
    let (there, now) = (decides(key), lies(runs, key));
    let lies = if now != there && as_ever(action, runs, object) { there } else { now };
    let counter = match fate(runs, lies) {
        Fate::X4s => return false,
        Fate::Inward => {
            count(if action < ORDERS { &INWARD } else { &INWARD_THINGS });
            return action == KEEP;
        }
        Fate::Nobodys if there == Decides::Here => &HANDED,
        Fate::Nobodys if there == Decides::Elsewhere => &ANEW,
        Fate::Nobodys => &NOBODYS,
        Fate::Others => &OTHERS,
    };
    let runtime = object.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    if leave::key_told(runtime).is_none() {
        count(&STRANGERS);
        return false;
    }
    BY_NAME.fetch_add(leave::key_of(runtime).is_none().into(), Relaxed);
    count(counter);
    LEFT.add(action as u32 + 1);
    true
}

/// The script that runs now is every PC's and gives the ship at `object` an order: a test's log names the ship, and the script by
/// the lower half of its name's number (`wrote::who`), all of a step in one line. An order takes a number of the list all PCs
/// share, so one more on one PC parts them, and no log said whose it was. MEASURED in hl12-loop (0512): PC 2 took one more at
/// 12,197, where one script wrote one value more (`move.generic`, whom to attack: READING, by its place in the row). The step
/// check called the worlds alike to the end.
fn named(object: Address) {
    if !asks::wanted() || object.is_null() || !super::requested() || runs() != Runs::Everyone {
        return;
    }
    let runtime = object.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    asks::listed(b'@', leave::key_told(runtime).unwrap_or(0), wrote::who().unwrap_or(0) as u16);
}

/// X4's action `ACTION` asks for the ship, the pilot or the zone it is for.
extern "C" fn object<const ACTION: usize>(
    expression: usize,
    to: Address,
    frame: usize,
    more: usize,
    last: usize,
) -> usize {
    let ask = match ACTION {
        START => &ENTITY,
        GIVE_BACK => &ZONE,
        ATTACKED => &PART,
        _ => &OBJECT,
    };
    let answer = ask.as_c_fn::<AskFn>()(expression, to, frame, more, last);
    let own = to.load_plain::<Address>();
    if ACTION == MAKES {
        named(own);
    }
    if ACTION == START {
        boarding_pods::started(own);
    }
    if leaves(ACTION, own) || ACTION == LEADS && leaders::is_late(expression, frame, own) {
        to.store_plain::<Address>(Address::NULL);
    }
    answer
}

/// X4's action `ACTION` asks for the order it is about, by its number.
extern "C" fn order<const ACTION: usize>(
    own: usize,
    zero: usize,
    from: usize,
    to: usize,
    last: usize,
) -> Address {
    let order = CAST.as_c_fn::<CastFn>()(own, zero, from, to, last);
    if order.is_null() {
        return order;
    }
    let ship = registry::find(order.offset(ai_order::SHIP).load_plain::<u64>());
    let ship = ship.map_or(Address::NULL, Address::of);
    if leaves(ACTION, ship) { Address::NULL } else { order }
}

/// X4 lets the zone at `zone` keep a place for a ship.
extern "C" fn keep(zone: Address, place: usize, transform: usize, more: usize) {
    if !leaves(KEEP, zone) {
        RESERVE.as_c_fn::<ReserveFn>()(zone, place, transform, more);
    }
}

/// Our function at each.
fn hooks() -> [Code; CALLS] {
    [
        Code::of(object::<0> as AskFn),
        Code::of(object::<1> as AskFn),
        Code::of(object::<START> as AskFn),
        Code::of(object::<LEADS> as AskFn),
        Code::of(order::<4> as CastFn),
        Code::of(order::<5> as CastFn),
        Code::of(order::<6> as CastFn),
        Code::of(object::<GIVE_BACK> as AskFn),
        Code::of(keep as ReserveFn),
        Code::of(keep as ReserveFn),
        Code::of(keep as ReserveFn),
        Code::of(leaders::on_leader as leaders::LeaderFn),
        Code::of(leaders::on_role as leaders::RoleFn),
        Code::of(gives::on_station::<true> as AskFn),
        Code::of(gives::on_station::<false> as AskFn),
        Code::of(gives::on_over as gives::TaskFn),
        Code::of(expands::on_station as AskFn),
        Code::of(object::<ATTACKED> as AskFn),
    ]
}

/// The calls in X4's actions.
static SITES: [Site; CALLS] = [const { Site::new() }; CALLS];
/// Each calls one of these, which leads to our function.
static STUBS: [Cell<Option<Stub<4096>>>; CALLS] = [const { Cell::new(None) }; CALLS];
/// The owner of the calls.
const NAME: &CStr = c"sector_owner_commands";
/// Not tried yet.
const X4S: u32 = 0;
/// The calls are ours.
const OURS: u32 = 1;
/// They could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// All calls are ours, or none. What each of them called is looked at with it.
fn install() -> bool {
    if ![&OBJECT, &ENTITY, &ZONE, &CAST, &RESERVE, &PART].into_iter().all(|own| image::mapped(own.rva))
        || !leaders::known()
        || !gives::known()
        || !expands::known()
        || !known::known()
        || !player_news::known()
    {
        return false;
    }
    let aimed = SITES.iter().zip(FACTS).zip(&STUBS).zip(hooks()).all(|(((site, fact), kept), hook)| {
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

/// The part of the PERF_HANDS row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_co_by_name", BY_NAME.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_co_state", STATE.load(Relaxed));
    row.u64("sown_co_nobodys", NOBODYS.load(Relaxed));
    row.u64("sown_co_others", OTHERS.load(Relaxed));
    row.u64("sown_co_inward", INWARD.load(Relaxed));
    row.u64("sown_co_in_things", INWARD_THINGS.load(Relaxed));
    row.u64("sown_co_strangers", STRANGERS.load(Relaxed));
    LEFT.show(row, "sown_co_kinds");
}

/// The part of the `PERF_UNLIKE` row: each PC's own.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_co_handed", HANDED.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_co_anew", ANEW.load(Relaxed));
}
