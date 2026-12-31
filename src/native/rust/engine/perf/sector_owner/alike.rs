//! What a condition can ask of a thing in an owned sector and need not wait for. A condition that looks into such a sector
//! waits for the sector's next turn (`looks`), some hundred steps far away, and for ever in a player's own place, which does
//! not stand still for one. That is right for what goes on at the owner's alone, how much hull is left or where somebody is.
//! But most conditions ask whether the thing EXISTS (MEASURED in five games: 47 of 52 to 57 of 63 of the looks that waited),
//! and that, as what kind of thing it is, whose job it has or which station it belongs to, never changes or changes by a record
//! alone. Scripts at work were always told such things at once, from each PC's own copy, and a survey of all answers in 15
//! games had 0 that were otherwise on one PC (`answers`; `exists` alone was asked 61,110 times). So a condition is told them at
//! once, too, on every PC in the same step.
//! Not among them, though the survey had them all the same: whose a thing is, for a boarded ship changes hands on its owner's
//! PC first, and the room somebody is in. Those wait as before.
//! By the rule `near`; with `X4MP_SECTOR_QUICK=1`, the host's, for a test, by the rule `far` too.
//! `sown_al_answered` and `sown_al_sum`, made of every such look: equal on all PCs, or this does not do what it says.
//! But for the looks of two scripts (`BESIDE`), which X4 can start on one PC alone, when a thing goes from where people stand
//! around that PC's own player: they only take such people away. MEASURED (find49f-ap, 0549f, both logs to 9,330, in step): in 1,365,
//! 1,586 and 1,607 they ran on PC 1 alone, one look each, and from there on both numbers were unlike and said nothing any
//! more. Those looks are answered as before and go to `sown_al_beside`, on every PC, a number of its own.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::{Address, Row, gate, lockstep, net};

use super::asks::NAME;
use super::events::count;
use super::near::Rule;
use super::{PLAN, hangs, leave, looks, pilot};

/// See the head.
const SWITCH: &CStr = c"X4MP_SECTOR_QUICK";

/// X4's numbers for what never changes while a thing is there, or by a record alone, in their order. Beside each its word.
pub(super) const ALIKE: [u32; 59] = [
    0x27, // allsubordinates
    0x3b, // assignment
    0x54, // bestyieldrating
    0x6c, // buildingmodule
    0x6d, // buildingprocessor
    0x6f, // buildmodule
    0x70, // buildmodules
    0x7a, // builds
    0x7d, // buildstorage
    0x91, // canbetowed
    0x92, // canbuildclass
    0x93, // canbuildequipment
    0x95, // canbuildships
    0xa7, // cansupplyclass
    property::CLUSTER,
    0xc8,  // commander
    0xda,  // constructionvessel
    0xe0,  // contestingfactions
    0xf0,  // coreposition
    0xf1,  // coresize
    0x123, // destination
    0x160, // exists
    0x161, // exit
    0x16f, // factionlogic
    0x1c8, // hashazardousregion
    0x1fd, // idcode
    0x221, // isblacklisted
    0x224, // isbuilding
    0x22b, // iscapitalship
    0x230, // isclass
    0x238, // iscommandeered
    0x23d, // iscontested
    0x284, // isindestructible
    0x294, // isjobship
    0x296, // isknown
    0x2b0, // isoperational
    0x2cf, // isrealclass
    0x2eb, // isshipyard
    0x2ff, // istradestation
    0x308, // isunit
    0x320, // iswreck
    0x322, // job
    0x326, // jobmainsector
    0x32a, // jobsubordinates
    0x336, // knownname
    0x362, // macro
    0x36c, // maxbudget
    0x38e, // minbudget
    0x404, // plannedconstruction
    0x416, // primarypurpose
    0x43c, // realclass
    0x45e, // research
    0x47e, // salvageclaimants
    property::SECTOR,
    0x4e3, // subordinates
    0x4fe, // threatscore
    0x529, // type
    0x558, // waretransport
    0x56b, // yieldrating
];

/// The mission scripts whose looks are each PC's own, as `looks::name_of` names them: people around this PC's own player.
const BESIDE: [&[u8]; 2] =
    [b"NPC_Instantiation.OnRemoveLargeObject", b"NPC_Instantiation.OnRemoveSmallObject"];

/// By the rule `far`, too.
static ALWAYS: AtomicBool = AtomicBool::new(false);
/// Looks of conditions that did not have to wait: the same on every PC,
static ANSWERED: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Looks of `BESIDE`: each PC's own.
static ASIDE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ALWAYS.store(matches!(text.get(..length), Some([b'1'..=b'9'])), Relaxed);
    SUM.store(0, Relaxed);
}

/// Conditions are told such things at once.
pub(super) fn is_on() -> bool {
    ALWAYS.load(Relaxed) || PLAN.rule() == Some(Rule::Near)
}

/// `number` is one of these words.
pub(super) fn covers(number: u32) -> bool {
    ALIKE.binary_search(&number).is_ok()
}

/// The mission script `name` is one of `BESIDE`.
pub(super) fn is_beside(name: &[u8; NAME]) -> bool {
    BESIDE
        .iter()
        .any(|own| name.strip_prefix(*own).is_some_and(|rest| rest.iter().all(|&letter| letter == 0)))
}

/// A condition of the mission script `script` asks for the property `number` of the thing at `object`, in a sector one PC works out
/// for all: it is told now what this PC has. A ship hangs where it was told to, for all (`hangs`).
pub(super) fn answers(object: Address, number: u32, script: Address) -> bool {
    let is_told = || covers(number) || hangs::covers(number) && pilot::is_ship(object);
    if !is_on() || !is_told() {
        return false;
    }
    if is_beside(&looks::name_of(script)) {
        count(&ASIDE);
        return true;
    }
    count(&ANSWERED);
    let key = leave::key_by_all(hangs::runtime_of(object)).unwrap_or(0);
    let sum = SUM.load(Relaxed);
    SUM.store(lockstep::seed(sum, gate::tick(), key, u64::from(number), 0, 0), Relaxed);
    true
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    if !is_on() {
        return;
    }
    row.u64("sown_al_answered", ANSWERED.load(Relaxed));
    row.hex_u64("sown_al_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    if is_on() {
        row.u64("sown_al_beside", ASIDE.load(Relaxed));
    }
}
