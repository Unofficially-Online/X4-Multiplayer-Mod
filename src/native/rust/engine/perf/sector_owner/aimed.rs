//! WHETHER A PLAYER MEANT THE HIT IS SAID BY THE PC THAT WORKED IT OUT, with the hit (row 526).
//! When a player's ship hits somebody, a mission script lowers what that one, whoever leads it and its wing think of the
//! player (`PlayerAttacks` in X4's notifications, by `change_relation_on_attack`). X4 takes the hit at full weight when the
//! player's own hand fired the shot, or when a gun of their ship aims at the one that was hit, or at its leader; else it was a
//! stray shot, and counts a hundredth or nothing (READING: 0x44ce30, 0x5203f0, 0x4f1a10). The script hears of the hit on every PC
//! in one step. But what the guns of a ship in an owned sector aim at, and whose hand is on them, is right on its owner's PC alone.
//! MEASURED (engines515-0595w1-red and -green, 0595w1, both logs of each): player 1, alone in a sector of PC 1, hit an Argon ship
//! with their turrets on. In 1,328 and in 1,326 both PCs asked what it thinks of the player: alike before the hit was counted, and
//! lower behind it on PC 1 alone. There the ship was an enemy from then on, X4 told the scripts so, one of them took a shared
//! number, and the game was apart in the next step. Nothing in it was a test's own doing: a player with turrets, somebody neutral.
//!
//! So the owner asks X4 both things as the hit is raised and the answers go with the event (`events`), as hull and shield do.
//! While a script hears it every PC takes them, the owner's, too: what it told, not what it would find by now. X4's own work
//! for the hits of its own pilots asks outside of that, on the owner's PC alone, and what comes of it is told (`standing`).
//! In a sector without an owner no event is told, and X4 answers for itself everywhere.
//! A SCRIPT THAT IS PUT OFF TAKES THEM WITH IT (`looks::Later`). `PlayerAttacks` looks at who was hit in its conditions, so it is
//! checked again some steps later, with the same event, when the hit is long handed over. MEASURED (weighed526-0595w5a, both PCs):
//! none of the hits X4 weighed was being handed over then. From 1,241 on each took 0.125 of what the ship still bore on PC 1 and
//! 0.00125 on PC 2, full weight and a hundredth, and in 1,333 it was an enemy on PC 1 alone; the told answers were alike, and nobody
//! had asked for them. Now it has them then, too.
//! READING: X4 asks at most about two, the one that was hit and its leader: the wing is asked with the one that was hit. It asks
//! first whose hand fired, and only of a weapon it finds. So a hand that fired is an answer to the other question, too: a PC
//! that does not have the weapon counts the hit as the others do.
//!
//! The same on every PC: `sown_ah_told`, hits that brought the answers, above 0 says that this stands; `sown_ah_sum`, made of them
//! with their step; `sown_ah_taken`, answers that were taken. Each PC's own: `sown_ah_else`, answers that X4 would have given
//! otherwise here, above 0 on any PC: THIS WAS NEEDED; `sown_ah_last`, the last four of these, `step:who was hit:answers told`;
//! `sown_ah_unsaid`, hits whose victim or whose player's ship was not found, whose event says nothing: the goal is 0. It found the
//! first form of this at fault (aimed526-0595w3, 1 January 2027): that took the event's first value, which is empty, for the victim,
//! told of no hit, and parted in 1,324 as without it.
//! `X4MP_AIM_TOLD=0`, for the red game: each PC takes its own answer, and all is told and counted as before.
//! Not covered: a hit in everybody's sector beside a border, where the guns are the same on every PC anyway.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::value;
use x4::{Address, Cell, Component, Row, gate, guard, lockstep, net, registry};

use super::attention::runtime_of;
use super::events::{FIRST, component_in, count};
use super::lasts::Lasts;
use super::trade::sites::{Site, original};
use super::values::{self, Reader, VALUE, Writer};
use super::{leaders, leave};
use crate::determinism::attention::view_points;
use crate::players::slots::pilot_attack;
use crate::players::slots::pilot_death::in_name::Name;

/// `0`: each PC takes its own answers.
const SWITCH: &CStr = c"X4MP_AIM_TOLD";
/// X4's event that a player has hit something, `event_player_attacked_object`: nothing, what was hit, how, and a list of the
/// part that was hit and the weapon (READING: 0xcabe50 lays them).
pub(super) const HIT: u32 = 0x4c5;
/// Where what was hit stands among its four values, and the list,
const VICTIM: usize = 1;
const LIST: usize = 3;
/// and the weapon in the list.
const WEAPON: usize = 1;
/// X4's classes of what can aim at somebody, and of a weapon (it asks for both by number).
const AIMS: i32 = 0x23;
const A_WEAPON: i32 = 0x6b;
/// The random word's domain of `SUM`, "X4LAIMED".
const DOMAIN: u64 = 0x5834_4c41_494d_4544;

/// (who shoots, somebody): a gun of the first aims at the second, or at a part of it. The last byte is the answer.
pub(super) type AimsFn = extern "C" fn(Address, Address) -> u64;

/// What the owner says of a hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Meant {
    /// Who was hit, by key; 0: nothing is said.
    pub(super) victim: u64,
    /// The player's own hand fired the shot.
    pub(super) by_hand: bool,
    /// A gun of their ship aims at the one that was hit,
    pub(super) aims: bool,
    /// or at who leads that one.
    pub(super) at_leader: bool,
}

impl Meant {
    /// Nothing is said.
    pub(super) const NONE: Self = Self { victim: 0, by_hand: false, aims: false, at_leader: false };

    /// The three answers in one number.
    fn bits(&self) -> u32 {
        u32::from(self.by_hand) | u32::from(self.aims) << 1 | u32::from(self.at_leader) << 2
    }

    /// The words of it, as they are told.
    pub(super) fn put(&self, mut word: impl FnMut(u32)) {
        word(self.victim as u32);
        word((self.victim >> 32) as u32);
        word(self.bits());
    }

    /// From its words; None: they are cut short.
    pub(super) fn read(from: &mut Reader<'_>) -> Option<Self> {
        let (victim, bits) = (from.long()?, from.word()?);
        let is = |at: u32| bits >> at & 1 == 1;
        Some(Self { victim, by_hand: is(0), aims: is(1), at_leader: is(2) })
    }
}

/// What was said of the hit that is handed over now, and this PC's runtime ID of who was hit; None: none is.
static NOW: Cell<Option<(Meant, u64)>> = Cell::new(None);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
static TAKEN: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static ELSE: AtomicU64 = AtomicU64::new(0);
static UNSAID: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<3, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    NOW.set(None);
    [&TOLD, &TAKEN, &SUM, &ELSE, &UNSAID].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// The runtime IDs of what was hit and of the weapon, as the hit in the script `script` names them; None: it names none.
pub(super) fn named(script: Address) -> [Option<u64>; 2] {
    let weapon = values::item_of(script.offset(FIRST + LIST * VALUE), WEAPON).and_then(|own| {
        let [kind, runtime] = own.load_plain::<[u64; 2]>();
        (kind as u32 == value::TYPE_COMPONENT).then_some(runtime)
    });
    [component_in(script, VICTIM), weapon]
}

/// X4's answers about the hit in the script `script`, here and now.
fn now(script: Address) -> Option<Meant> {
    let [victim, weapon] = named(script);
    let victim = victim?;
    let hit = registry::find(victim).map(Address::of)?;
    let weapon = weapon.and_then(registry::find).filter(|own| own.is_class(A_WEAPON) == Some(true));
    let ship = view_points::player_ship(Name::now(script).player())?;
    let is_by_hand = |gun: Component| pilot_attack::is_by_hand(Address::of(gun), Address::of(ship));
    let may_aim = ship.is_class(AIMS) == Some(true);
    let aims = |at: Address| {
        may_aim && !at.is_null() && original::<AimsFn>(Site::Aims)(Address::of(ship), at) as u8 != 0
    };
    Some(Meant {
        victim: leave::key_told(victim)?,
        by_hand: weapon.is_some_and(is_by_hand),
        aims: aims(hit),
        at_leader: aims(leaders::leader_of(hit)),
    })
}

/// The owner, while the event `keyword` is raised in the script `script`: whether the player meant the hit. Nothing is written for
/// any other event.
pub(super) fn beside(out: &mut Writer<'_>, keyword: u32, script: Address) {
    if keyword != HIT {
        return;
    }
    let meant = now(script).unwrap_or_else(|| {
        count(&UNSAID);
        Meant::NONE
    });
    meant.put(|word| out.word(word));
}

/// What `beside` wrote for the event `keyword` at the beginning of `bytes`, and what comes behind it; None: it is cut short.
pub(super) fn split(keyword: u32, bytes: &[u8]) -> Option<(Meant, &[u8])> {
    if keyword != HIT {
        return Some((Meant::NONE, bytes));
    }
    let mut from = Reader(bytes);
    let own = Meant::read(&mut from)?;
    Some((own, from.0))
}

/// Every PC in the same step: a hit is handed over by `work`, and the owner says `meant` of it.
pub(super) fn as_told(meant: Meant, work: impl FnOnce()) {
    if meant.victim == 0 {
        return work();
    }
    count(&TOLD);
    let all = SUM.load(Relaxed) ^ DOMAIN;
    SUM.store(lockstep::seed(all, gate::tick(), meant.victim, meant.bits().into(), 0, 0), Relaxed);
    again(meant, work);
}

/// The same for a script that was put off when it heard of the hit, and hears of it once more by `work` (`looks`).
pub(super) fn again(meant: Meant, work: impl FnOnce()) {
    if meant.victim == 0 {
        return work();
    }
    hearing((meant, leave::runtime_of(meant.victim)), work);
}

/// While `work` runs this is said of the hit, and who was hit has this runtime ID here.
pub(super) fn hearing(said: (Meant, u64), work: impl FnOnce()) {
    let before = NOW.get();
    NOW.set(Some(said));
    guard::finally(work, || NOW.set(before));
}

/// What is said of the hit that is handed over now.
pub(super) fn told_now() -> Meant {
    NOW.get().map_or(Meant::NONE, |own| own.0)
}

/// What counts here as an answer: what was `told`, while a hit is handed over, else this PC's `own`.
fn answer(own: bool, told: impl FnOnce(&Meant, u64) -> bool) -> bool {
    let Some((meant, victim)) = Some(()).filter(|()| gate::on_frame_thread()).and_then(|()| NOW.get()) else {
        return own;
    };
    let said = told(&meant, victim);
    count(&TAKEN);
    if said != own {
        count(&ELSE);
        LAST.add([gate::tick(), meant.victim, meant.bits().into()]);
    }
    if IS_ON.load(Relaxed) { said } else { own }
}

/// The player's own hand fired the shot (players/slots/pilot_attack); `own`: as this PC has it.
pub(crate) fn by_hand(own: bool) -> bool {
    answer(own, |meant, _| meant.by_hand)
}

/// X4 asks whether a gun of `attacker` aims at `victim`. On any thread.
pub(super) extern "C" fn on_aims(attacker: Address, victim: Address) -> u64 {
    let own = original::<AimsFn>(Site::Aims)(attacker, victim);
    if victim.is_null() {
        return own;
    }
    let said = |meant: &Meant, hit: u64| {
        let aims = if runtime_of(victim) == hit { meant.aims } else { meant.at_leader };
        meant.by_hand || aims
    };
    answer(own as u8 != 0, said).into()
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ah_told", TOLD.load(Relaxed)).u64("sown_ah_taken", TAKEN.load(Relaxed));
    row.hex_u64("sown_ah_sum", SUM.load(Relaxed)).u64("sown_ah_else", ELSE.load(Relaxed));
    row.u64("sown_ah_unsaid", UNSAID.load(Relaxed));
    LAST.field(row, "sown_ah_last");
}
