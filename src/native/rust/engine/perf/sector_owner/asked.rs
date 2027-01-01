//! What the scripts that run on every PC ask of things in owned sectors. Each PC answers with what it has here, and
//! between two turns that is not the same: so the row of a test names every property that is asked for and that nobody
//! tells, how often, in which step first, and which script asked then (`firsts`). As every PC runs these scripts, the
//! rows are equal on all PCs.
//! The order a ship is at is such a property: here its captain has long begun the next one. Who asks it from outside
//! wants to do something together with the ship, at the same dock or against the same enemy, and it is in another
//! sector. So the scripts of `TOGETHER` are told that it has none, on every PC, on the owner's too: X4's own answer for
//! what takes no orders. No other script is: some of X4's start or end something of the ship when it has none.
//! The script of an attack is among them. A wing man that attacks with its leader hears that the leader has begun an order, on
//! every PC in the same step, and looks whom that order is against: the same enemy, another, or nobody. The owner's PC has
//! that order and the others an older one (MEASURED, far180-0567, step 882 behind its Resync: the wing man was outside,
//! its leader inside; on the owner's PC it went for the leader's new enemy, on the other it stood down, and two steps
//! later the games parted). Told that the leader has none it goes on with its own enemy, on every PC (READING: X4's script
//! asks nobody else for an order, and does nothing when the one that was begun is not the one the leader has).
//! `sown_ao_leader` counts these looks. The scripts that still get an order as their PC has it stand in `sown_ao` by their
//! names, how often and since when: any of them can part two PCs like that, and each is to be read to its end.
//! X4's mission scripts ask for a ship's orders too, and a turn, which brings what else they look at, brings none: the
//! owner has the true ones, the other PCs those from before the sector had an owner. The script that keeps what people do
//! lets a pilot leave the post when the ship's order allows that. A ship in a yard has an order that does not, on its
//! owner's PC alone (MEASURED, s68-new, step 1,230: the pilot waited there and went on at the other PC, and the games
//! parted). So in a condition no mission script gets the orders of a ship in an owned sector, on any PC, but for one that
//! looks at more there: how that stands the sector's owner tells to all, who sees the orders (`truths`). And that script
//! does not at work either. It means that a person begins with something else while the ship is still busy, where no
//! player is to see it. Those of X4's scripts whose conditions ask so, read to their ends, go on well without one: they
//! give an order once more, or wait until a player is near. Nor does the script that takes a faction's station down: every
//! two minutes it looks whether a ship that is docked there still has the order it gave it to leave. That order is done at
//! the owner first, so the others would not give it again. Now every PC does (READING), but for a ship a player flies: nobody
//! does what its orders say, so they are the same on every PC, and it would get one more every time. One script of a mod gets
//! what the owner has told (`errands`), the one that looks for a free freighter how many trades each has, and those that bring a ship to a player
//! whether it can be taken from what it does (`hauls`). Not covered: other mission scripts at work, which get what this PC
//! has; `sown_os` names them.
//! What a pilot attacks now is another: its script keeps it as a note, and those that fly with it look there for one
//! (MEASURED, s61-busy, step 1,142: the owner's pilot was done with it, the other PC's copy had it still, and a fighter
//! outside chose otherwise). It is a thing of the pilot's sector, so nobody outside gets it, whatever script asks. The
//! distance a leader's wing flies at is the same kind of note, and so are its groups, which a ship in an owned sector does
//! not get from a leader in another world either (`wing_notes`). And so is whose wing docks first at a ship.
//! Whether a wing man has been called to attack is one more, `$goattack`: its own script writes it as 'no' when it begins,
//! as 'yes' when it attacks, and takes it away behind that, on its owner's PC alone, while whoever calls for help outside
//! asks for it and calls those who have none (MEASURED, hl19-loop, step 8,657: seven pilots with 'no' on one PC and without
//! the note on the other; a 'yes' there would have called one ship less). So nobody outside gets it: whoever is called twice
//! does not listen the second time (READING: its script hears a call while it has no 'yes').
//! And so is how long the volleys of a large ship's officer wait for what is in the way, `$combat_obstructiondelay`: the officer
//! of the highest leader works it out and takes it away on its owner's PC alone, and a ship outside whose leader that is takes it
//! from there (MEASURED, hl20-loop, step 8,408: a number on one PC, nothing on the other, for the wait of the next volley). Who
//! finds none works out its own, as X4 does more than 10 km from that leader: so everybody outside does, on every PC.
//! The traders of one station look for trades one after the other: `trade.find.commander` writes the ship whose turn it
//! is at the station's defence officer, reads it there and takes it away. A ship in one PC's sector would write it at a
//! station outside on that PC alone, and those outside at a station inside where it is not the same everywhere. So that
//! script finds no officers at a station that is in another world than its ship (`Decides`), and neither waits nor
//! writes. Traders in different worlds may then look at the same time and find the same trade; X4's reservations settle
//! that, as they do between stations. A hand-over tells what the officers keep in mind, but not whose turn it is (`boards::TURNS`),
//! and a station whose people it has begun to tell is in another world, too: what is written there now no other PC would hear of.
//! How many attack a ship is counted on its owner's PC alone; who asks from outside finds none (`standing`).
//! Whether a ship is just changing its zone or its sector: on its owner's PC it is, from its ask until its crossing is
//! done on all, and on the others it never is. `move.gate` asks it of the wing men a leader has left behind at a gate, and
//! waits for those who are (MEASURED, m73q-host, step 1,091: it waited on one PC, went on to the next gate on the other,
//! and the games parted). So who asks from outside hears that it is not, on every PC: the leader flies on, as it does when
//! its wing men have not asked yet. The other scripts that ask do so of their own ship and get the true answer.
//! The formation a ship in an owned sector flies in is its owner's own, and none goes across a border (`wings`). An escort
//! outside that began its order took the leader's shape, distance and roll on one PC and X4's defaults on the other
//! (MEASURED, q77-first, step 3,626; six such answers in 5,180 steps). So for who asks from outside it flies in none, on
//! every PC: X4 answers from a stand-in without a movement controller, as for a ship that is alone. All of X4's ship
//! scripts that ask, read to their ends, then take the defaults or leave the ship out of what they do together.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{component, std_string, value, value_text};
use x4::{Address, Row, gate, lockstep};

use super::events::count;
use super::firsts::{Firsts, NAME};
use super::wing_notes::DISTANCE;
use super::{
    Decides, attention, borders, budgets, climbs, decides, errands, flow, hangs, hauls, hurt, jams, leave,
    local, looks, might, persons, pilot, promised, standing, struck, takers, told, travel, values,
    wing_notes,
};
use crate::determinism::scripts::md::script_rng;

/// X4's scripts that ask a ship for its order, read to their ends: without one each goes on alone, for now.
pub(super) const TOGETHER: [&str; 10] = [
    "build.shiptrader",
    "fight.attack.object.bigtarget",
    "move.attack.object.capital",
    "move.gate",
    "move.generic",
    "move.seekenemies",
    "order.dock.wait",
    ATTACKS,
    "order.fight.escort",
    "order.supply",
];

/// X4's script of a ship that attacks something. Of all orders but its own it asks only for its leader's.
const ATTACKS: &str = "order.fight.attack.object";

/// X4's script that keeps whose turn it is at its station's officers,
const TURNS: &str = "trade.find.commander";
/// and X4's numbers for the two it asks for: `defencenpc`, who has the note, and `tradenpc`, without whom it is not
/// written. It asks for them for nothing else.
const OFFICERS: [u32; 2] = [0x11b, 0x516];

/// X4's number for `madscore`, how many attack a ship; its scripts ask whether these are enough.
pub(super) const COUNTED: u32 = 0x364;

/// X4's number for `iszonechangepending`, whether a ship waits for a change of its zone or its sector.
pub(super) const CHANGES: u32 = 0x321;

/// X4's numbers for what a ship's formation is, its leader and its members: `isformationwingman`, `isformationleader`,
/// `formationleader`, `currentformationwingmen`, `formationshape`, `formationradius`, `isformationrolling`,
/// `isformationrollmembers`, `formationmaxshipsperline`. X4 reads all of them from the ship's movement controller.
pub(super) const WING: [u32; 9] = [0x26b, 0x268, 0x187, 0x104, 0x18a, 0x189, 0x269, 0x26a, 0x188];

/// X4's mission script that keeps what people do: how the names of all its parts begin.
const PEOPLE: &[u8] = b"NPC_State_Machines.";
/// X4's mission scripts that take a faction's station down: how their names begin, as much of them as `NAME` holds.
pub(super) const TAKES_DOWN: &[u8] = b"FactionLogic_Economy.Remove_Fact";
/// The random word's domain of `UNORDERED_SUM`, "X4LORDAS".
const DOMAIN: u64 = 0x5834_4c4f_5244_4153;

/// The note of what a pilot attacks now.
pub(super) const ATTACKED: &[u8] = b"$attacktarget";

/// The note that a wing man has been called to attack.
pub(super) const CALLED: &[u8] = b"$goattack";

/// The note of how long the volleys of a leader's officer wait for what is in the way.
pub(super) const VOLLEYS: &[u8] = b"$combat_obstructiondelay";

/// Asked for by ships and stations,
static BY_SHIPS: Firsts<48> = Firsts::new();
/// and by missions at work.
static BY_MISSIONS: Firsts<48> = Firsts::new();
/// Orders, targets and distances nobody was told of,
static NONE: AtomicU64 = AtomicU64::new(0);
/// and orders a script got as its PC has them.
static AS_IT_IS: AtomicU64 = AtomicU64::new(0);
/// The ships' scripts that got them so, by their names.
static STILL: Firsts<16> = Firsts::new();
/// Times a wing man at an attack outside asked for the order of its leader in an owned sector: the same on every PC.
static LEADERS: AtomicU64 = AtomicU64::new(0);
/// Times the attackers of a ship were asked for,
static COUNTS: AtomicU64 = AtomicU64::new(0);
/// and of these, those where this PC had counted some.
static UNCOUNTED: AtomicU64 = AtomicU64::new(0);
/// Ships asked whether they are changing their zone: the same on every PC.
static CHANGES_ASKED: AtomicU64 = AtomicU64::new(0);
/// Ships asked for their formation: the same on every PC.
static WINGS_ASKED: AtomicU64 = AtomicU64::new(0);
/// Times a ship outside asked whether one in an owned sector had been called to attack: the same on every PC.
static CALLS: AtomicU64 = AtomicU64::new(0);
/// Times one asked how long a leader's volleys wait: the same on every PC.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Officers of a station in another world: those a ship outside asked for,
static OFFICERS_OUT: AtomicU64 = AtomicU64::new(0);
/// and those a ship in this PC's sectors did.
static OFFICERS_IN: AtomicU64 = AtomicU64::new(0);

/// Orders of ships in owned sectors a mission script asked for and got none: the same on every PC,
static UNORDERED: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static UNORDERED_SUM: AtomicU64 = AtomicU64::new(0);
/// Mission scripts at work that got them as this PC has them, by their names.
static WITH_ORDERS: Firsts<16> = Firsts::new();

/// Another session begins.
pub(super) fn forget() {
    BY_SHIPS.forget();
    BY_MISSIONS.forget();
    WITH_ORDERS.forget();
    STILL.forget();
    LEADERS.store(0, Relaxed);
    UNORDERED.store(0, Relaxed);
    UNORDERED_SUM.store(0, Relaxed);
}

/// What is asked for with X4's number `number` is an order of a ship.
fn is_order(number: u32) -> bool {
    [property::ORDER, property::NEXT_ORDER].contains(&number)
}

/// What is asked for with X4's number `number` is what a ship is to do: an order, or all of them.
pub(super) fn is_of_orders(number: u32) -> bool {
    is_order(number) || number == property::ORDERS
}

/// The mission script `name` is a part of the one that keeps what people do.
pub(super) fn is_of_people(name: &[u8]) -> bool {
    name.starts_with(PEOPLE)
}

/// The mission script `name` gets no orders of a ship in an owned sector at work either, on any PC.
pub(super) fn goes_without(name: &[u8]) -> bool {
    is_of_people(name) || name.starts_with(TAKES_DOWN)
}

/// `name` without the zeros behind it.
pub(super) fn letters(name: &[u8; NAME]) -> &[u8] {
    &name[..name.iter().position(|&letter| letter == 0).unwrap_or(NAME)]
}

/// The script `name` goes on without the order of a ship in another sector.
pub(super) fn goes_alone(name: &[u8; NAME]) -> bool {
    TOGETHER.iter().any(|own| own.as_bytes() == letters(name))
}

/// The script `name()` asks with the number `number` for who has its station's note of whose turn it is.
pub(super) fn is_turn(number: u32, name: impl FnOnce() -> [u8; NAME]) -> bool {
    OFFICERS.contains(&number) && letters(&name()) == TURNS.as_bytes()
}

/// A script of a ship in this PC's sectors asks the thing at `object` for the property `number`, `asked`. What X4 reads it
/// from: nothing (0) for the officers of a station that is not in them, for the groups of such a leader, and for a turn to dock of
/// somebody in another world than the ship.
pub(super) fn from_inside(object: usize, number: u32, asked: Address) -> usize {
    let is_elsewhere = |sector: u64| decides(sector) != Decides::Here || travel::has_told_people(sector);
    let is_apart = is_turn(number, script_rng::running_name) && is_elsewhere(local::sector_key(object));
    if is_apart {
        count(&OFFICERS_IN);
    }
    let is_left = is_apart
        || wing_notes::is_group_across(object, asked)
        || wing_notes::is_turn_void(object, asked);
    if is_left { 0 } else { object }
}

/// X4's text of the note that is meant at `asked`, X4's own words for it; None: it is no note, but one of X4's properties.
fn text(asked: Address) -> Option<Address> {
    let is_text = asked.load_plain::<u32>() == value::proposed::TYPE_TEXT;
    let own = is_text.then(|| asked.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<Address>());
    own.filter(|own| !own.is_null())
}

/// The name of that note.
pub(super) fn note(asked: Address) -> Option<values::Letters> {
    text(asked).and_then(|own| values::letters(own, value_text::proposed::TEXT))
}

/// It is the note `name`. How long the name is says that it is another one, most times.
pub(super) fn is_note(asked: Address, name: &[u8]) -> bool {
    let length =
        |own: Address| own.offset(value_text::proposed::TEXT + std_string::SIZE).load_plain::<usize>();
    text(asked).is_some_and(|own| length(own) == name.len())
        && note(asked).is_some_and(|own| own.bytes() == name)
}

/// It is a note that nobody gets from a pilot or an officer in an owned sector: what that one attacks, whether it has been called
/// to, how long its volleys wait, how far its wing flies from it, who is in its groups, or whose turn it is to dock at its ship.
pub(super) fn is_kept_there(asked: Address) -> bool {
    let (is_call, is_wait) = (is_note(asked, CALLED), is_note(asked, VOLLEYS));
    if is_call {
        count(&CALLS);
    }
    if is_wait {
        count(&WAITS);
    }
    let is_wings = is_note(asked, DISTANCE) || wing_notes::is_turn(asked) || wing_notes::is_group(asked);
    is_call || is_wait || is_note(asked, ATTACKED) || is_wings
}

/// A script of a ship outside asks a thing in an owned sector for the property `number`, `asked`; X4 reads it from
/// `object`, or, for no answer on any PC, from nothing (0).
pub(super) fn seen(object: usize, number: u32, asked: Address) -> usize {
    let is_officer = is_turn(number, script_rng::running_name);
    if is_officer {
        count(&OFFICERS_OUT);
    }
    if number == COUNTED {
        count(&COUNTS);
        if standing::uncount(Address::new(object)) {
            count(&UNCOUNTED);
        }
    }
    let is_change = number == CHANGES;
    if is_change {
        count(&CHANGES_ASKED);
    }
    if WING.contains(&number) && object != 0 && pilot::is_ship(Address::new(object)) {
        count(&WINGS_ASKED);
        return told::single(Address::new(object));
    }
    let is_alone = is_officer
        || is_change
        || is_kept_there(asked)
        || is_order(number) && goes_alone(&script_rng::running_name());
    if is_alone { 0 } else { object }
}

/// Such a question, which X4 answers from `read`.
pub(super) fn by_ship(read: usize, number: u32) {
    if read == 0 {
        count(&NONE);
        if is_order(number) && letters(&script_rng::running_name()) == ATTACKS.as_bytes() {
            count(&LEADERS);
        }
    } else if is_order(number) {
        count(&AS_IT_IS);
        let script = script_rng::open_ai_action().map_or(0, |[script, ..]| script);
        STILL.add(script as u32, gate::tick(), script_rng::running_name);
    }
    if !is_told(number) && ![COUNTED, CHANGES].contains(&number) && !WING.contains(&number) {
        BY_SHIPS.add(number, gate::tick(), script_rng::running_name);
    }
}

/// A mission at work asks it.
pub(super) fn by_mission(number: u32) {
    if !is_told(number) {
        BY_MISSIONS.add(number, gate::tick(), || [0; NAME]);
    }
}

/// The mission script `script` asks the thing at `object` for the property `number`, in a condition (`checks`) or at work.
/// What X4 reads it from: nothing (0) for the orders of a ship in an owned sector, on every PC.
pub(super) fn by_script(object: usize, number: u32, script: usize, checks: bool) -> usize {
    if object == 0 || script == 0 || !is_of_orders(number) && number != hauls::ASKED {
        return object;
    }
    if decides(local::sector_key(object)) == Decides::Everyone {
        return object;
    }
    let name = looks::name_of(Address::new(script));
    let is_trades = number == hauls::ASKED;
    let gets_told = match number {
        hauls::ASKED => hauls::is_asker(&name),
        property::NEXT_ORDER => false,
        property::ORDERS => errands::is_of_builders(&name),
        _ => true,
    };
    if !checks && gets_told && errands::is_ours() {
        return object; // the list it finds there is what was told
    }
    let is_players = || name.starts_with(TAKES_DOWN) && borders::is_flown(Address::new(object));
    if is_trades || !checks && (!goes_without(&name) || is_players()) {
        let cut = || core::array::from_fn(|i| name[i]);
        WITH_ORDERS.add(looks::path_of(script) as u32, gate::tick(), cut);
        return object;
    }
    let runtime = Address::new(object).offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let key = leave::key_of(runtime).unwrap_or(0);
    let sum = UNORDERED_SUM.load(Relaxed) ^ DOMAIN;
    UNORDERED_SUM.store(lockstep::seed(sum, gate::tick(), key, u64::from(number), 0, 0), Relaxed);
    count(&UNORDERED);
    0
}

/// Everybody gets the same answer, out of what the owner told.
pub(super) fn is_told(number: u32) -> bool {
    flow::covers(number)
        || hangs::covers(number)
        || struck::covers(number)
        || hurt::covers(number)
        || might::covers(number)
        || budgets::covers(number)
        || jams::covers(number)
        || takers::covers(number)
        || number == promised::DOCK
        || attention::covers(number)
        || persons::covers(number)
        || number == hauls::ASKED
}

/// Its part of the `PERF_MORE` row. The first and the third are the same on every PC.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_as_mad", COUNTS.load(Relaxed));
    row.u64("sown_as_mad_here", UNCOUNTED.load(Relaxed));
    row.u64("sown_as_changes", CHANGES_ASKED.load(Relaxed));
    row.u64("sown_as_wings", WINGS_ASKED.load(Relaxed));
    row.u64("sown_as_calls", CALLS.load(Relaxed));
    row.u64("sown_os_none", UNORDERED.load(Relaxed));
    row.hex_u64("sown_os_sum", UNORDERED_SUM.load(Relaxed));
    WITH_ORDERS.show(row, ["sown_os_n", "sown_os"]);
}

/// Its part of the `PERF_LATEST` row, the same on every PC.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_as_waits", WAITS.load(Relaxed));
}

/// Its part of the `PERF_SINCE` row. The first is the same on every PC.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ao_leader", LEADERS.load(Relaxed));
    STILL.show(row, ["sown_ao_n", "sown_ao"]);
}

/// Its part of the row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_as_none", NONE.load(Relaxed));
    row.u64("sown_as_is", AS_IT_IS.load(Relaxed));
    row.u64("sown_as_off_out", OFFICERS_OUT.load(Relaxed));
    row.u64("sown_as_off_in", OFFICERS_IN.load(Relaxed));
    BY_SHIPS.show(row, ["sown_as_n", "sown_as"]);
    BY_MISSIONS.show(row, ["sown_am_n", "sown_am"]);
    row.u64("sown_tv_gone", told::gone());
    climbs::fields(row);
}
