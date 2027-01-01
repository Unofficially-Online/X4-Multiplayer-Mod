//! The real ships X4 makes of its mass traffic. Where a player is near a lane X4 makes a ship of what is only a picture
//! elsewhere, and ends it when it is far from the player again, or at the end of its lane. In a sector with an owner only
//! its owner has a player near, so X4 makes and ends these ships on the owner's PC alone.
//! X4 ends such a ship in one of two ways (READING). It kills it, and the owner tells that as any death (`leave`). Or it takes
//! it off its place and keeps it: the next ship of that kind anywhere is this one again, and one is built only when there is
//! none. Of the second way no PC but the one it happened on heard. A ship all PCs had was gone on one of them; and as each
//! PC keeps its own, the next one near two players together was an old one here and a new one there.
//! So what is kept is the same on every PC now: only what came from a sector that is everybody's is in it.
//! - In an owner's sector the ship is killed instead, so the others hear of it (`stays`). On the others X4 wants the same as
//!   soon as no player is near any longer: there it does nothing, the ship is there until its owner says so.
//! - A ship X4 makes in such a sector is always a new one (`hides`).
//! When another player comes near, or its owner has left the game, the sector is everybody's (`travel`), and from then on
//! every PC makes these ships itself.
//! But the owner's had some already, and its pictures were somewhere on their lanes. A late join has the same to do
//! (session/join/join/spare_ships.h, determinism/physics/mass_traffic.h), and here it is done alike, for one sector
//! (`opens`): in that step every PC kills all such ships in it, for the next steps its traffic is switched off
//! (`is_quiet`), and then X4 begins it anew, on every PC in the same step.
//! BETWEEN THE HAND-OVER AND THE OPENING there is no such ship on any PC (`handed`, `gives_none`). The sector has its owner
//! still, but where it flies (`flies`) each PC with a player in it made its own there. MEASURED (near03-meet): 12 small police
//! ships on player 2's PC alone and six on the owner's, among 133 ships that were otherwise in the first look (`equal`). Such
//! a ship can not be put, for the others have none, so the looks would find it until they give up, and other ships fly around
//! it on one PC only. X4 asks for the ship again in each step and does without one meanwhile (0x8be450); its pictures fly on.
//! What X4 makes the new pictures of is made the same on every PC in those steps (`quotas`). The tunnel of a highway there gets
//! no ships either (`is_unfilled`, highway_players/tunnel_fills).
//! A SHIP THAT ENDS HERE IS NOT LOST (`lets_go`). X4's traffic asks after each ship it made, in every step. One that is dead was
//! shot down: X4 takes it off what the traffic has of its kind, and the drone from the station that sent it (READING, 0x8be450
//! and 0x89f9f0). Where X4 takes a ship away itself it has the traffic forget it first, and so do we now. MEASURED
//! (near13-meet, 1,693 to 1,857): 13 police ships ended on both PCs at a hand-over; the traffic was on at the owner's PC
//! alone, which then had none left to send, the other one still 13; two steps behind the opening it made 13 ships alone. And
//! (READING) where two players met the stations had lost all their police that was out, for good. The same goes for a ship that
//! was gone before, on a PC whose traffic slept there: its owner has told of that loss, and X4 would take it off once more.
//! `sown_cf_let_go`: ships a traffic asked after until then, each PC's own number.
//! THE SHIPS MADE FOR THE TUNNEL OF A HIGHWAY (`is_tunnels`) end as the sector opens, too, but not at the hand-over, and the tunnel
//! begins anew (`tunnels_begin`; why is told in highway_players/tunnel_fills). WHAT A RIDER SEES: until the opening the small ships
//! beside them fly on, as fewer and fewer, for none is made meanwhile; in the step of the opening those that are left go, and in
//! the next one the tunnel is full again.
//! ONLY THOSE THAT ARE STILL IN A HIGHWAY AND NO PLAYER'S (`goes_with_tunnel`). READING (share-audit): at the tunnel's end X4 lets
//! such a ship out into a zone, where it flies on as any other, and what it came from stays with it for good, whoever owns it
//! later. One outside is told to everybody like any ship, so it stays, and so does one a player has claimed.
//! `sown_cf_tube_fills`: ships X4 made for tunnels with numbers all PCs share, and `sown_cf_tube_sum`, made of where, when, of which
//! job and by which call. THE SAME ON EVERY PC, or the worlds part. `sown_cf_tubes`: tunnels X4 shows in sectors that opened, the same
//! everywhere, too; where it is not one PC shows a tunnel later than the others. `sown_cf_tube_places`: the places they had, each
//! PC's own; unlike on two PCs it says that this was needed. `sown_cf_tube_ships`: those of them with a ship, each PC's own, and
//! `sown_cf_tube_ended`: tunnel ships that ended then; they are in `sown_cf_ended` or `_alone`, too. `sown_cf_tube_left`: those that
//! stayed, for they were outside or a player's.
//! Not covered: a ship a player has claimed and that is still in the tunnel is on X4's list no longer, so X4 does not take it out at
//! the tunnel's end; it goes by its orders.
//! A SHIP OF THE TRAFFIC THAT IS A PLAYER'S BY NOW IS NONE OF THESE ANY LONGER (row 468). What a ship comes from stays with it when
//! somebody else gets it (READING, share-audit: 0x6d2c20 and 0x44d150 ask its source, and this one says that it stays), so until
//! then a player's ship ended with the traffic at a hand-over and at an opening. Now it is told and compared like any ship, and X4
//! does not take it off its place either (`is_claimed`). `sown_cf_claimed`: how often one stayed at a hand-over or an opening, the
//! same on every PC. Not covered: one that only its owner's PC has, for X4 made it while the sector had an owner. It ends as before:
//! the others never had it, and one PC's ship alone would part the worlds. `sown_cf_claimed_lost`, each PC's own, counts these.
//! WHAT IS SEEN: a player who stands at a station when another one comes near sees its small ships go at once, and all of its
//! traffic come back anew when the sector opens, as when somebody joins. Traffic that brings goods or builds goes on: only
//! its ships are made anew.
//! `sown_cf_opened`, `sown_cf_ended` and `sown_cf_sum` are the same on every PC, all others each PC's own. `sown_cf_rested`:
//! ships that ended at a hand-over, `sown_cf_refused`: how often X4 got none until the opening. `sown_cf_seen_go`: those of them
//! that were within 10 km of a player's ship, `sown_cf_seen_end`: the same of the ships that end when a sector opens.
//! What its owner alone has made meanwhile ends there alone (`sown_cf_alone`): the others never had it.
//! WHAT IS LEFT OF ONE THAT DIED (row 532). A ship that dies beside a player leaves a wreck (`wrecks`), and X4 says of a
//! wreck that it is no ship (`pilot::is_or_was_ship`), so nobody asked for it here: it stayed on the PC that had had the ship, and
//! the others never had either. MEASURED (yardwork522-0595w2-yard2): two repair drones, made in 1,279 and 1,389 beside player 2,
//! had died by 1,460 and lay there as wrecks (that the fight beside them did it is INFERENCE).
//! At the hand-over in 4,185 twelve ships of the traffic ended on that PC and twelve numbers were given back, not those two; the
//! looks found them alone there from 4,211 on (`equal`), and the sector opened out of step in 5,035.
//! So such a wreck ends with the ships of the traffic, in the step of a hand-over and in that of an opening. A wreck all PCs have
//! stays, and so does one of a ship that came from no traffic.
//! WHAT IS SEEN: the wreck of a small ship that died beside a player goes as another player comes near, with the small ships
//! around it. `X4MP_WRECKS_GO=0` lets it lie, for a game that is to show the fault.
//! In `PERF_NEXT`, each PC's own: `sown_cf_wrecks`, such wrecks found at a hand-over or an opening, and `sown_cf_wrecks_go`, those
//! that ended then: above 0 this stands. `sown_cf_wrecks_else`: wrecks of ships with a number of this PC's own that came from no
//! traffic, such as a drone its ship sent out; all PCs may have these. `sown_cf_wrecks_taken`: those of `_go` that a ship had on
//! its rope, had claimed or was cutting up: each goes from under it, as a wreck does whose time is over, and the order for it ends
//! (READING, X4's order.salvage.collect). One that was let go of earlier in the same step is not in it.
//! Not covered: X4 begins a zone's traffic only
//! when it has the octrees of all large objects there. Where a PC has to build them first (seconds) it begins there later
//! than on the others: determinism/navigation/nav_octree agrees on them only while all PCs ask for the same.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::mass_traffic::global::SHIP_CACHE;
use x4::data::remove_temp_component_event::proposed::site::{DISPATCH, DISPATCH_SLOT};
use x4::data::{
    component, highway_traffic_spawn_source, mass_traffic_network, mass_traffic_object,
    mass_traffic_spawn_source,
};
use x4::hook::Code;
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, net, patch, registry};

use super::events::count;
use super::plan::NAMED_MAX;
use super::{
    Decides, PLAN, built, decides, equal, gives, laid_out, leave, local, pilot, quotas, share, takers,
    traffic, undone, wreck_ends,
};
use crate::determinism::navigation::highway_players::tunnel_fills;
use crate::perf::pipe_path;
use crate::players::factions::faction_present;

/// X4 delivers the event that takes a ship off its place: the event, the ship, who sent it, when.
type DeliverFn = extern "C" fn(Address, Address, Address, f64);

/// What a ship comes from.
const SOURCE: usize = 0x3e0;
/// In a traffic: X4's lock on what is to have a real ship there,
const LOCK: usize = 0x18;
/// and in each of these the runtime ID of the ship it has, 0: it has none yet (0x8be450),
const HAS: usize = 0x48;
/// and that X4 has taken the ship for one that was lost: it wants no other one.
const IS_LOST: usize = 0x38;
/// In X4's tree of what it keeps: the first word of a search (0x8bfb40). 0: there is nothing.
const ROOT: usize = 8;
/// X4's reason when it takes something away: no wreck, no killer.
const REMOVED: u32 = 0xd;
/// So many steps the traffic of a sector is off when it is everybody's again, as before a late join.
const QUIET: u64 = 6;
/// So many ships of one sector at most.
const MOST: usize = 512;
/// So near to a player a ship of the traffic can be seen, in metres.
const SIGHT: f64 = 10_000.0;
/// The domain of `SUM`, "X4CRAFTS".
const DOMAIN: u64 = 0x5834_4352_4146_5453;
/// The domain of `TUBE_SUM`, "X4TUNNEL".
const TUNNEL: u64 = 0x5834_5455_4e4e_454c;

/// X4's entry is ours: 'I stand'.
static IS_OURS: AtomicBool = AtomicBool::new(false);
/// Until which step the traffic of the sector at each place is off,
static UNTIL: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// and the last of them.
static LAST: AtomicU64 = AtomicU64::new(0);
/// The sector at each place was handed over and is not open yet: it has none of these ships. The same on every PC.
static RESTS: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// What X4 keeps, while a ship is made that may not be one of them.
static HIDDEN: AtomicUsize = AtomicUsize::new(0);
/// Sectors that were opened,
static OPENED: AtomicU64 = AtomicU64::new(0);
/// the ships of the traffic that ended in that step,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// and made of their keys: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those this PC alone had: all it has made since the sector had an owner.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Those that ended here as their sector was handed over,
static RESTED: AtomicU64 = AtomicU64::new(0);
/// and times X4 wanted one there before it was open.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// The same for a highway's tunnel.
static UNFILLED: AtomicU64 = AtomicU64::new(0);
/// Tunnels X4 shows in sectors that opened, the places they had, and those of them with a ship.
static TUBES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Ships made for tunnels that ended then,
static TUBE_ENDED: AtomicU64 = AtomicU64::new(0);
/// and that stayed, outside of the highways or a player's.
static TUBE_LEFT: AtomicU64 = AtomicU64::new(0);
/// Ships X4 made for tunnels with numbers all PCs share,
static TUBE_FILLS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order.
static TUBE_SUM: AtomicU64 = AtomicU64::new(0);
/// Ships of the traffic that stayed at a hand-over or an opening, for they are players' by now,
static CLAIMED: AtomicU64 = AtomicU64::new(0);
/// and players' that ended there, for only this PC had them.
static CLAIMED_LOST: AtomicU64 = AtomicU64::new(0);
/// Those that ended in a player's sight as their sector was handed over,
static SEEN_GO: AtomicU64 = AtomicU64::new(0);
/// and as it opened.
static SEEN_END: AtomicU64 = AtomicU64::new(0);
/// See the head of this file.
const SWITCH: &CStr = c"X4MP_WRECKS_GO";
/// It is not `0`.
static WRECKS_GO: AtomicBool = AtomicBool::new(true);
/// See `sown_cf_wrecks`,
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// `sown_cf_wrecks_go`
static WRECKS_ENDED: AtomicU64 = AtomicU64::new(0);
/// `sown_cf_wrecks_taken`
static WRECKS_TAKEN: AtomicU64 = AtomicU64::new(0);
/// and `sown_cf_wrecks_else`.
static WRECKS_ELSE: AtomicU64 = AtomicU64::new(0);
/// Ships X4's traffic asked after that ended so, or were gone.
static LET_GO: AtomicU64 = AtomicU64::new(0);
/// There was no room for so many. Must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Times X4 wanted to take a ship off its place: in this PC's own sector, so it is killed;
static TOLD: AtomicU64 = AtomicU64::new(0);
/// in another PC's, so it stays;
static KEPT: AtomicU64 = AtomicU64::new(0);
/// or it was dead already, or as good as that.
static DEAD: AtomicU64 = AtomicU64::new(0);
/// Times one was to be made while another one was. Must be none: X4 has one thread for it.
static TWICE: AtomicU64 = AtomicU64::new(0);
/// Ships made anew though X4 kept some.
static FRESH: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let tubes = TUBES.iter().chain([&TUBE_ENDED, &TUBE_LEFT, &TUBE_FILLS, &TUBE_SUM]);
    UNTIL.iter().chain([&LAST, &SUM]).chain(tubes).for_each(|own| own.store(0, Relaxed));
    RESTS.iter().for_each(|own| own.store(false, Relaxed));
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    WRECKS_GO.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// X4's entry is ours from the first step on in which sectors may have owners.
pub(crate) fn step_begin() {
    if super::requested() && !IS_OURS.load(Relaxed) && image::mapped(DISPATCH_SLOT.rva) {
        IS_OURS.store(patch::swap_entry(entry(), x4s(), code()), Relaxed);
    }
}

/// It is X4's again.
pub(crate) fn restore() -> bool {
    !IS_OURS.swap(false, Relaxed) || patch::swap_entry(entry(), code(), x4s())
}

/// Where it stands.
fn entry() -> Address {
    image::address(DISPATCH_SLOT.rva)
}

/// What X4 has there.
fn x4s() -> Address {
    image::address(DISPATCH.rva)
}

/// What we have.
fn code() -> Address {
    Code::of::<DeliverFn>(deliver).address()
}

/// See `DeliverFn`.
extern "C" fn deliver(event: Address, ship: Address, sender: Address, time: f64) {
    if !stays(ship, sender)
        && let Some(x4s) = x4s().as_c_fn::<DeliverFn>()
    {
        x4s(event, ship, sender, time);
    }
}

/// X4 is about to take the live `ship` off its place, for use again. True: it must not.
fn stays(ship: Address, sender: Address) -> bool {
    if !super::requested()
        || gate::boot_phase() != 3
        || ship.is_null()
        || ship != sender
        || !is_from_traffic(ship)
    {
        return false;
    }
    if is_claimed(ship) {
        return true;
    }
    if ship.offset(component::LIFECYCLE).load_plain::<u8>() != 0 {
        count(&DEAD);
        return true;
    }
    match decides(local::sector_key(ship.value())) {
        // Asked for before the sector was opened: it is about to die (`opens`), and X4 would keep a dead one.
        Decides::Everyone if is_quiet(ship) => count(&DEAD),
        Decides::Everyone => return false,
        Decides::Elsewhere => count(&KEPT),
        Decides::Here => {
            count(&TOLD);
            leave::ends(ship, REMOVED); // should no word get through, it stays on every PC until `opens`
        }
    }
    true
}

/// X4 makes a real ship of the traffic at `traffic` now, on the one thread it does that on (its tree has no lock). True: it may not take one it keeps, and `shows` has to follow.
fn hides(traffic: Address) -> bool {
    if !super::requested() || traffic.is_null() {
        return false;
    }
    let zone = traffic.offset(mass_traffic_network::proposed::ZONE).load_plain::<Address>();
    if zone.is_null() || decides(local::sector_key(zone.value())) == Decides::Everyone {
        return false;
    }
    if HIDDEN.load(Relaxed) != 0 {
        count(&TWICE);
    }
    let first = kept().load_plain::<usize>();
    if first != 0 {
        HIDDEN.store(first, Relaxed);
        kept().store_plain(0_usize);
        count(&FRESH);
    }
    first != 0
}

/// It is made.
fn shows() {
    kept().store_plain(HIDDEN.swap(0, Relaxed));
}

/// Where X4 begins to look for one it keeps.
fn kept() -> Address {
    image::address(SHIP_CACHE.rva).offset(ROOT)
}

/// The live `object` is a ship of the mass traffic, and no player has claimed it.
pub(super) fn is_traffics(object: Address) -> bool {
    is_still_from(object, traffics_table(), is_claimed)
}

/// The live `object` comes from a source with the table `its`, and no player has claimed it (`is_claimed`).
pub(super) fn is_still_from(object: Address, its: Address, is_claimed: impl Fn(Address) -> bool) -> bool {
    comes_from(object, its) && !is_claimed(object)
}

/// A player has the live `ship` now, and every PC has it: its number is none of this PC's own list.
fn is_claimed(ship: Address) -> bool {
    is_a_players(ship) && !leave::only_here(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// `ship` is one of the players'.
pub(super) fn is_a_players(ship: Address) -> bool {
    faction_present::is_a_players(Opaque::of_value(ship.value()))
}

/// X4 made the live `object` of its mass traffic, whoever has it now.
fn is_from_traffic(object: Address) -> bool {
    comes_from(object, traffics_table())
}

/// The live `object` is what is left of a ship that only this PC had (`is_alone`).
pub(super) fn is_left(object: Address, is_alone: impl FnOnce() -> bool) -> bool {
    undone::is_wreck(object) && pilot::is_or_was_ship(object) && is_alone()
}

/// The table of what the ships of the mass traffic come from.
fn traffics_table() -> Address {
    image::address(mass_traffic_spawn_source::proposed::global::VTABLE.rva)
}

/// The live `object` comes from a source with the table `its`.
fn comes_from(object: Address, its: Address) -> bool {
    let source = object.offset(SOURCE).load_plain::<Address>();
    !source.is_null() && source.load_plain::<Address>() == its
}

/// The live `object` was made for the tunnel of a highway: what it comes from is made anew by a function no other kind has.
pub(super) fn is_tunnels(object: Address) -> bool {
    is_made_anew_by(object, image::address(highway_traffic_spawn_source::proposed::function::CLONE.rva))
}

/// What the live `object` comes from is made anew by X4's function at `clone`.
pub(super) fn is_made_anew_by(object: Address, clone: Address) -> bool {
    let slot = highway_traffic_spawn_source::proposed::slot::CLONE.offset();
    let source = object.offset(SOURCE).load_plain::<Address>();
    !source.is_null() && source.load_plain::<Address>().offset(slot).load_plain::<Address>() == clone
}

/// The live `ship`, which was made for a tunnel, ends as the sector opens: it is still in a highway and is no player's
/// (`is_theirs`).
pub(super) fn goes_with_tunnel(ship: Address, is_theirs: impl Fn(Address) -> bool) -> bool {
    laid_out::is_in_highway(ship) && !is_theirs(ship)
}

/// The live `object` is a ship of the traffic. In the step its sector is handed over or opens it ends, and until then its owner
/// alone may have it: what is counted there and is to be the same on every PC goes without it. MEASURED (near17-meet, 1,564 and
/// test-meets-0517, second world, 1,084): the ships counted there were 132 | 128 and 137 | 135, more by just the owner's own
/// police, in worlds that stayed in step.
pub(super) fn ends_here(object: Address) -> bool {
    pilot::is_ship(object) && is_traffics(object)
}

/// X4 wants a real ship of the traffic at `traffic` for its next step. True: it gets none yet, for the sector there was handed
/// over and is not open.
fn gives_none(traffic: Address) -> bool {
    if !super::requested() || traffic.is_null() {
        return false;
    }
    let zone = traffic.offset(mass_traffic_network::proposed::ZONE).load_plain::<Address>();
    let is_so = !zone.is_null() && stands_at(zone);
    REFUSED.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// The sector of the live `space` was handed over, and is not open.
fn stands_at(space: Address) -> bool {
    let place = PLAN.place_of(local::sector_key(space.value()));
    place.is_some_and(|place| rests(place) && equal::is_standing(place))
}

/// X4 wants a ship for the tunnel of the live `highway` (highway_players/tunnel_fills). True: it gets none, for the sector
/// there was handed over and is not open.
pub(crate) fn is_unfilled(highway: Address) -> bool {
    let is_so = super::requested() && stands_at(highway);
    UNFILLED.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// X4 makes a ship of the job with the name `job` (its hash) for the tunnel of the live `highway` now, by its call for a tunnel
/// without places (`is_whole`) or by the later one.
pub(crate) fn fills_tunnel(highway: Address, job: u64, is_whole: bool) {
    if !super::requested() || local::is_own_now() {
        return; // this PC alone has it
    }
    count(&TUBE_FILLS);
    let runtime = highway.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let key = leave::key_by_all(runtime).unwrap_or(0);
    TUBE_SUM.fetch_add(lockstep::seed(TUNNEL, gate::tick(), key, job, is_whole.into(), 0), Relaxed);
}

/// Every tunnel in the sector at `place` begins anew: X4 fills it whole in its next pass, on every PC.
fn tunnels_begin(place: usize) {
    let Some(sector) = PLAN.named(place).and_then(|(key, _)| leave::here(key)) else { return };
    pipe_path::before_lock(); // a pass at work may still read a ship X4 lets go of here
    for road in built::children(sector).filter(|&own| laid_out::is_highway(own)) {
        if let Some([places, ships]) = tunnel_fills::begins_anew(road) {
            for (own, more) in TUBES.iter().zip([1, places, ships]) {
                own.fetch_add(more, Relaxed);
            }
        }
    }
}

/// Every PC does the same at the live `highway` now: its sector has no owner, and was not handed over without being open yet.
pub(crate) fn is_everybodys(highway: Address) -> bool {
    !super::requested() || !super::has_owner(highway) && !stands_at(highway)
}

/// The sector at `place` was handed over and is not open yet.
pub(super) fn rests(place: usize) -> bool {
    RESTS[place].load(Relaxed)
}

/// The live `ship` is one of the traffic's in a sector that has none for now: it ends, and nobody compares it.
pub(super) fn is_over(ship: Address) -> bool {
    let is_off = |place: usize| rests(place) || gate::tick() <= UNTIL[place].load(Relaxed);
    is_traffics(ship) && PLAN.place_of(local::sector_key(ship.value())).is_some_and(is_off)
}

/// Every PC, in the step the sector at `place` is handed over and does not open yet, while it is everybody's, with the
/// `objects` in it.
pub(super) fn handed(place: usize, objects: &[Cell<u64>]) {
    RESTS[place].store(true, Relaxed);
    // Nobody has looked yet whether all have the same ones.
    end_all(place, objects, &SEEN_GO, ends_now, |_| {
        count(&RESTED);
        true
    });
}

/// Every PC, in the step the sector at `place` is everybody's again, with the `objects` in it.
pub(super) fn opens(place: usize, objects: &[Cell<u64>]) {
    count(&OPENED);
    let ends = |own: Address| {
        if !is_tunnels(own) {
            return ends_now(own);
        }
        let goes = goes_with_tunnel(own, is_a_players);
        count(if goes { &TUBE_ENDED } else { &TUBE_LEFT });
        goes
    };
    end_all(place, objects, &SEEN_END, ends, |key| {
        if key == 0 {
            count(&ALONE);
        } else {
            count(&ENDED);
            SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, 0, 0, 0), Relaxed);
        }
        key == 0
    });
    tunnels_begin(place);
    RESTS[place].store(false, Relaxed);
    let until = gate::tick() + QUIET;
    UNTIL[place].store(until, Relaxed);
    LAST.store(until, Relaxed);
    quotas::opens(objects);
}

/// The live `ship` ends with the traffic now; one that is a player's is counted.
fn ends_now(ship: Address) -> bool {
    let ends = is_traffics(ship);
    if is_from_traffic(ship) && is_a_players(ship) {
        count(if ends { &CLAIMED_LOST } else { &CLAIMED });
    }
    ends
}

/// All ships among the `objects` of a sector that is everybody's end now for which `ends` says so. `is_by_some` gets the key of
/// each, 0: this PC alone has it, and says whether not every PC may do the same. `seen` counts those in a player's sight.
fn end_all(
    place: usize,
    objects: &[Cell<u64>],
    seen: &AtomicU64,
    ends: impl Fn(Address) -> bool,
    is_by_some: impl Fn(u64) -> bool,
) {
    let mut all = [(0_u64, 0_u64); MOST];
    let mut used = 0;
    for runtime in objects.iter().map(Cell::get) {
        let goes = registry::find(runtime)
            .map(Address::of)
            .is_some_and(|own| if pilot::is_ship(own) { ends(own) } else { wreck_goes(own, runtime) });
        if goes {
            match all.get_mut(used) {
                Some(free) => *free = (leave::key_of(runtime).unwrap_or(0), runtime),
                None => count(&FULL),
            }
            used += 1;
        }
    }
    // X4 lists them in another order on every PC.
    let all = &mut all[..used.min(MOST)];
    all.sort_unstable();
    lets_go(place, |runtime| all.iter().any(|&(_, own)| own == runtime));
    for &(key, runtime) in &*all {
        let Some(ship) = registry::find(runtime).map(Address::of) else { continue };
        seen.fetch_add(is_in_sight(ship).into(), Relaxed);
        wreck_ends::asked(ship); // the end of a wreck waits for its owner's word otherwise
        if is_by_some(key) {
            local::by_some(|| leave::ends(ship, REMOVED));
        } else {
            leave::ends(ship, REMOVED);
        }
    }
}

/// The live `own`, no ship by X4's word, with this runtime ID is the wreck of a ship of the traffic that this PC alone had: it ends
/// with the traffic.
fn wreck_goes(own: Address, runtime: u64) -> bool {
    if !is_left(own, || leave::only_here(runtime)) {
        return false;
    }
    if !is_from_traffic(own) {
        count(&WRECKS_ELSE);
        return false;
    }
    count(&WRECKS);
    let goes = WRECKS_GO.load(Relaxed);
    WRECKS_ENDED.fetch_add(goes.into(), Relaxed);
    WRECKS_TAKEN.fetch_add((goes && takers::is_taken(own)).into(), Relaxed);
    goes
}

/// X4's traffic in the sector at `place` asks no longer after the ships that end now (`ends`, by runtime ID), nor after those that
/// are gone: one that is dead was shot down for it.
fn lets_go(place: usize, ends: impl Fn(u64) -> bool) {
    let Some(sector) = PLAN.named(place).and_then(|(key, _)| leave::here(key)) else { return };
    let is_dead = |runtime: u64| registry::find(runtime).map(Address::of).is_none_or(is_lost);
    let is_gone = |runtime: u64| ends(runtime) || is_dead(runtime);
    for own in traffic::all_under(sector) {
        let many = X4Lock::at(own.offset(LOCK)).plain(|| forgets(own, is_gone));
        LET_GO.fetch_add(many, Relaxed);
    }
}

/// X4's own words for a `ship` that is lost, as it stands in 0x8be450.
fn is_lost(ship: Address) -> bool {
    ship.offset(component::PARENT.offset).load_plain::<usize>() == 0 || !built::stands(ship)
}

/// The `traffic` has none of the ships any longer that are gone (`is_gone`, by runtime ID), and wants one in the place of each. So
/// many it had.
pub(super) fn forgets(traffic: Address, is_gone: impl Fn(u64) -> bool) -> u64 {
    let mut many = 0;
    for own in gives::nodes_of(traffic.offset(mass_traffic_object::proposed::PENDING)) {
        let has = own.offset(HAS);
        let runtime = has.load_plain::<u64>();
        if runtime != 0 && own.offset(IS_LOST).load_plain::<u8>() == 0 && is_gone(runtime) {
            has.store_plain(0_u64);
            many += 1;
        }
    }
    many
}

/// A player's ship is so near to the live `ship`.
fn is_in_sight(ship: Address) -> bool {
    let Some(sector) = local::sector_of(ship.value()) else { return false };
    let Some(here) = share::place_in(ship, sector) else { return false };
    let is_near = |there| share::distance(here, there) < SIGHT * SIGHT;
    equal::with_players()
        .filter(|own| local::sector_of(own.value()) == Some(sector))
        .any(|own| share::place_in(own, sector).is_some_and(is_near))
}

/// Any thread of a step: the traffic is off in it where the live `object`, a zone or what is in one, is. The same on every PC.
pub(crate) fn is_quiet(object: Address) -> bool {
    let (last, tick) = (LAST.load(Relaxed), gate::tick());
    if last == 0 || object.is_null() || tick > last {
        return false;
    }
    let place = PLAN.place_of(local::sector_key(object.value()));
    place.is_some_and(|place| tick <= UNTIL[place].load(Relaxed))
}

/// The places of the sectors whose traffic is off in this step and no longer in the next one.
pub(super) fn last_off() -> impl Iterator<Item = usize> {
    let tick = gate::tick();
    let some = if (1..=LAST.load(Relaxed)).contains(&tick) { NAMED_MAX } else { 0 };
    (0..some).filter(move |&place| UNTIL[place].load(Relaxed) == tick)
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cf_ours", IS_OURS.load(Relaxed).into());
    for (name, value) in [
        ("sown_cf_opened", &OPENED),
        ("sown_cf_ended", &ENDED),
        ("sown_cf_alone", &ALONE),
        ("sown_cf_rested", &RESTED),
        ("sown_cf_refused", &REFUSED),
        ("sown_cf_seen_go", &SEEN_GO),
        ("sown_cf_seen_end", &SEEN_END),
        ("sown_cf_full", &FULL),
        ("sown_cf_told", &TOLD),
        ("sown_cf_kept", &KEPT),
        ("sown_cf_dead", &DEAD),
        ("sown_cf_twice", &TWICE),
        ("sown_cf_fresh", &FRESH),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_cf_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    let [tubes, places, ships] = TUBES.each_ref().map(|own| own.load(Relaxed));
    row.u64("sown_cf_tubes", tubes).u64("sown_cf_tube_places", places).u64("sown_cf_tube_ships", ships);
    row.u64("sown_cf_tube_ended", TUBE_ENDED.load(Relaxed)).u64("sown_cf_tube_left", TUBE_LEFT.load(Relaxed));
    row.u64("sown_cf_tube_fills", TUBE_FILLS.load(Relaxed));
    row.hex64("sown_cf_tube_sum", TUBE_SUM.load(Relaxed));
    row.u64("sown_cf_claimed", CLAIMED.load(Relaxed));
    row.u64("sown_cf_claimed_lost", CLAIMED_LOST.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_cf_wrecks", WRECKS.load(Relaxed)).u64("sown_cf_wrecks_go", WRECKS_ENDED.load(Relaxed));
    row.u64("sown_cf_wrecks_taken", WRECKS_TAKEN.load(Relaxed));
    row.u64("sown_cf_wrecks_else", WRECKS_ELSE.load(Relaxed));
}

/// Into the row of the players' hands, for its own is full.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_cf_let_go", LET_GO.load(Relaxed));
    row.u64("sown_cf_fills", tunnel_fills::armed());
    row.u64("sown_cf_unfilled", UNFILLED.load(Relaxed));
}

/// What C asks: the traffic's own checks (determinism/attention/traffic_rows) and where X4 makes a real ship
/// (determinism/random/spawn_rng).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown craft_quiet(zone: Address) -> i32 = i32::from(super::is_quiet(zone)) }
    x4::c_api_function! { [] x4sown craft_gives_none(traffic: Address) -> i32 =
    i32::from(super::gives_none(traffic)) }
    x4::c_api_function! { [] x4sown craft_hides(traffic: Address) -> i32 = i32::from(super::hides(traffic)) }
    x4::c_api_function! { [] x4sown craft_shows() = super::shows() }
}
