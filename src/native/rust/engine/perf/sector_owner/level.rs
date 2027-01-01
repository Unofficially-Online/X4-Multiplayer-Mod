//! What a ship's piece says besides when a player flies it (`borders::is_flown`), so that it is the same on every PC, on that
//! player's own too, when their sector becomes everybody's. The state of the piece (`own_snap`) has its place and its solver, set
//! straight into X4's memory (the solver since `solvers`); what it has not:
//! - THE STEPS SINCE. `onward` has X4's autopilot fly a ship on from what was told; one flown by hand has none, and set as it
//!   was some fifty steps ago it would jump back before its player's eyes. So it is flown on as it flew: along the curve of its
//!   speed and its spin (`pilot_places::carry`). And not from where the piece has it when the player's PC has told since how it
//!   flies (`flown`, every other step): from the newest of those, some ten steps old. The rest is a jump of some metres on that
//!   player's screen, which the prediction smooths up to 20 m; `sown_he` names the longest.
//! - BRAKING. Flown on as fast as it was told, a ship that brakes comes too far. MEASURED (find42-0582): player 3 came out of
//!   travel from 4,800 m/s and was put six and ten steps behind the telling. CALCULATED from the places every 60 steps, by which
//!   it lost some 35 m/s in each step: 37 and 95 m ahead of where that player's own PC had it. Now it goes on braking, or
//!   speeding up, as in the last three tellings (`flown::gain_of`). `sown_he_gain`: ships put so, the same on every PC, and the
//!   longest jump of this PC's own player's ship had it flown on steadily: `sown_he` without this, each PC's own.
//! - X4's OWN WAY OF SETTING IT: through its calls, so that the controller, the physics' body and the zone follow. On autopilot
//!   its way is planned anew from there on every PC.
//! - THE WORDS OF THE CONTROLLER X4 has for a player's hands: times, factors, the turn it has integrated, 114 of them, those a
//!   late join carries (`join_pctl`). The stick, the throttle and the keys are none of them: every PC has them from the
//!   common input, and they stay (but for the throttle of who took the helm from the autopilot: `throttles`). The time of its last update stays, too: it ran on every PC in the step before. And one is a
//!   number of each PC's own: X4 has what its pathing found twice, one to read and one to write, and a controller keeps which
//!   one it took last (`BANK`). On autopilot it takes what is there to read when that is another one than it took, and says then
//!   which waypoint the ship has come to (READING, 0xea2a20). Which of the two is read depends on how many passes that X4 has
//!   made. MEASURED (docks17-foot, 601): 0 on one PC and 1 on the other, for both players' ships; alike in near17-meet. Put as
//!   it was, such a ship took nothing for one step on the PCs that read the other one (READING). So what is told, put and
//!   compared is whether it took the one that is read (`by_bank`). `sown_hc_bank`: controllers put while this PC read bank 1,
//!   each PC's own. The numbers of a ship that is flown against another thing are told as its zone sees them (`against`).
//! - AND NO ANSWER OF BEFORE. Asked where a ship flown by hand is, or how fast, X4's controller works it out from those words and
//!   keeps the answer with its time: whoever asks for the same time again gets the kept one (0xd8a680, 0xd8b3e0). X4 throws both
//!   lists away whenever it sets those words (0xd8a5d0, 0xd98e50). Put straight into its memory they left the lists as they
//!   were, and what X4 worked out in the crossing by the ship's speed was made of a speed of before the words, each PC's own.
//!   MEASURED (gate33-ep and gate33-ap, 0533): in every crossing of player 2's ship by hand, at 2,963, 3,102 and 10,332, all told
//!   words were alike behind it and how far the ship takes to stop was not (5.56 m and 68.9 m), and so in 0527 and 0530; on its
//!   autopilot, where nothing is kept, they were alike. So behind the words both lists are emptied, by X4's own calls, on every PC.
//!   That a kept speed was the reason is READ and an inference. `sown_hc_kept`: controllers whose lists were emptied, the same on
//!   every PC; of those the ones that kept a speed for that very moment here, and a place: each PC's own.
//! - WHAT PUSHES IT ASIDE. At the end of each update of a ship flown by hand X4's collision assist sends rays around it (0xd96dc0) and
//!   leaves four numbers behind the controller's other words; the next update adds them to the stick (READING, 0xd8e5b0). The join has
//!   them forgotten on every PC (`session/join/join/avoidance.h`); a crossing told nothing of them, and each PC kept those of the place
//!   where the ship had been for it. MEASURED (hl45f-loop, 0545f): player 2's ship crossed in 1,536 beside a gate; the copy on PC 1 had
//!   lain at the far end of a highway for 700 steps, by our own fault or X4's. All told words were alike behind it, the solver too. In
//!   the next step the ship rose at 17.24 m/s on its player's PC and at 0.13 on the other one, a step later on both: 0.86 m for good,
//!   and the worlds parted. That it was these numbers is READ, no log had them. Now they go with the words, and so does the time the
//!   ship touched something last, by which X4 lets a player have SETA (0x72ced0). `sown_hc_push`: ships put that were pushed, the
//!   same on every PC, and those pushed otherwise here before: each PC's own. In the log of a test a line `0` and the ship's key has
//!   both words of the four and that time behind each crossing, first as they were here, then as told; behind them the word of
//!   the wait below, in the same order.
//! - WHEN IT LOOKS FOR ITS NEXT ZONE. At the end of each update X4 looks in which zone a ship flown by hand is now, has one made when there
//!   is none, and sends the ship there (0xd85700); behind that it does not look for 0.2 s, some four steps. The PC whose ship flew
//!   over the border waited so, the copies did not, so behind a crossing one PC could send the ship on some steps earlier than the
//!   other (READING, share-docks and I; no game has shown it). Now the time of the last look and the wait go with the words.
//!   `sown_hc_zone`: ships put that still wait, the same on every PC, and those for which the others looked in another step: each
//!   PC's own. Not told, for a crossing in those very steps alone would meet it: a zone that is still being made for the ship.
//! - ITS GUNS: how well each has its target and how long it has charged, and its heat. X4 tells a gun when it is cool: it is
//!   asked to do that anew behind the heat (0x816800), on every PC in the order of the piece. What a gun shot last and what
//!   is left in it is in the state already.
//! X4 gives a gun its heat only near a player, so behind a crossing the others' copies of such a ship have none yet: what was told
//! waits until they have (`Later`), and then the gun is as hot as on its player's PC, for a heat counts from a time. Else its next
//! shots would find it cold there (READING, share-audit). `sown_hc_heat`: guns that waited, those that got it, and those that did
//! not within `LASTS` steps, as in a sector where that player is alone: each PC's own.
//! - WHETHER PLAYER 2 TO 8 TRAVELS. X4 has that twice: the drive, which goes with the state of the piece, and the mode of the
//!   player, which nothing told. Player 1's mode is set by X4's own script, on every PC in one step. The others' is set by our
//!   code when the key is pressed, and only where their ship can travel at that moment, which a mere copy of it often cannot.
//!   MEASURED (sr12-ride, 0512): player 2 began to travel in 1,153 on their own PC alone; in 1,815 the ship came onto a super
//!   highway, where no PC is the owner, travelling ended, and only there was a mode to end: the script that says so ran on
//!   that PC alone and took a shared number. Now the mode comes with the ship, on every PC in one step. `sown_hc_modes`:
//!   players whose mode was another one here, and those left as they were because they scan or wait here: each PC's own, the
//!   second to be 0.
//! - AND WHICH SHIP PLAYER 2 TO 8 HAD THE CONTROLS OF LAST. X4 stops the drive of that one when the mode ends (0x710ed0). Our code
//!   notes it in the step in which the travel begins, so on the same one PC as the mode; the mode alone was told, and there was no
//!   ship to stop on the others. MEASURED (docks26c2-pilot2, 0526): player 2 began in 958 on their own PC; the mode came to the
//!   other in one of its steps up to 1,580; in 5,091 both saw the ship hit a station and the mode end, and in 5,092 the collision
//!   took 1,163 of its shield there and 1,992 here. That is X4's own sum with the top speed of the travel, 2,534 m/s, and with
//!   the ship's own, 233: on the other PC the drive ran on for one step, until the damage stopped it. With no sectors shared the
//!   same hits left both alike (docks26d2-pilot2). It is told by the ship's key, with the mode or without. X4 also leaves the
//!   ship a player flew last at its pad, so who docks where hangs on it, too (READING). `sown_hc_last`: players for whom it was
//!   another ship here, each PC's own, and those whose ship is not here, to be 0.
//! - WHETHER THE AUTOPILOT IS ON: before the state of the piece goes in (`leads`), for X4 asks it for the flight model and for
//!   the way it sets a place (`comes_out`).
//! What that player's PC told of the ship before the step says nothing any more: `ship_put`.
//! A SHIP THAT GOES INTO ANOTHER SECTOR (`crosses`) has its words and its guns told as well, and not how it flies: X4's own
//! crossing says where it comes out. MEASURED (hl06-near, 0506): the state of the piece was the same in all six crossings of a
//! player's ship, and the solver among these words in none. At 2,186 that ship came onto the next highway: its own PC flew it
//! along from the beginning, the other had it at the far end, for X4 lays a highway's frame where these words have the rider,
//! and 46 steps later the worlds parted.
//! THE PARTS are read on the player's own PC between two steps, and done on every PC in the record's step, right behind the
//! state. Nothing here draws from X4's random words or makes a runtime ID.
//! `sown_hc_sum` is made of the words as they stand behind each such crossing, `sown_hc` counts those and the ones that could not
//! be put (goal 0): all three the same on every PC. In the log of a test a line `*` and the ship's key names each.
//! `sown_he_sum`, made of every such ship, is the same on every PC; `sown_he_failed` must stay 0, and so must the guns whose
//! heat one PC knows and another does not: at a meeting the ship is near a player everywhere.
//! Not covered: a ship flown without flight assist drifts on straight while it turns, and is flown round a curve here; what the
//! keys of those steps did is in it only as far as `flown` has told.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    basic_shoot_controller, bomb_launcher, component, gun_controller, heat_source,
    large_target_shoot_controller, mindless_shoot_controller, missile_launcher, missile_turret,
    multiple_shoot_controller, navigation_controller, pathing_manager, player, player_controller,
    player_shoot_controller, positional, turret, weapon,
};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{against, asks, comes_out, computers, flown, leave, onward, pieces, throttles};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::determinism::navigation::path_transforms;
use crate::determinism::physics::hit_native::access_read;
use crate::players::slots::pilot_places::carry::{self, Flies};
use crate::players::slots::{pilot_fire, pilot_slots, ship_put};
pub(super) use crate::session::join::join_pctl::WORDS;
use crate::session::join::join_pctl::pctl_offset;

/// What follows is there: how the ship flies, for it is in no dock,
pub(super) const FLIES: u8 = 1;
/// and the words of its controller.
pub(super) const HAS_WORDS: u8 = 2;
/// Its player, one of 2 to 8, is in the travel mode.
const TRAVELS: u8 = 4;
/// It was flown against another thing (`against`).
const HELD: u8 = 8;
/// Its player has it on its autopilot.
const ON_AUTOPILOT: u8 = 16;
/// The mode of a player who is in none,
const NO_MODE: i32 = 0;
/// and who is in the travel mode, as X4 counts them.
const TRAVEL_MODE: i32 = 1;
/// Of a gun: what its controller has,
const AIMS: u8 = 1;
/// and its heat.
const WARM: u8 = 2;
/// The controller's word that stays as it is: the time of its last update.
pub(super) const LAST_UPDATE: u16 = 0xf0;
/// The controller's word that says which of the two banks of X4's pathing it took last: 0, 1, or 2, none yet.
pub(super) const BANK: u16 = navigation_controller::REFRESHED_BANK as u16;
/// Nothing moves in a step that is shorter, in seconds: the game stands still.
const LEAST_STEP: f32 = 0.0001;
/// Where a controller has what the collision assist found around the ship in its last update: four numbers, two in a word,
const PUSHES: usize = 0x194d0;
/// and when the ship touched something last, in seconds.
const TOUCHED: usize = 0x19320;
/// The words that are told besides those a join has.
const BEYOND: [usize; 5] = [PUSHES, PUSHES + size_of::<u64>(), TOUCHED, LOOKED, LOOKED + size_of::<u64>()];
/// When a controller looked for the ship's zone last, in seconds. In the word behind it stands how long it waits then, a small
/// number, and in the upper half how long the update was, which X4 reads nowhere else.
const LOOKED: usize = 0x19310;
/// All words of a controller that are told.
pub(super) const ALL: usize = WORDS + BEYOND.len();
/// Words of a controller that make one byte of the line `*`.
const GROUP: usize = ALL.div_ceil(size_of::<u64>());
/// The random word's domain of `SUM`, "X4LLEVEL".
const DOMAIN: u64 = 0x5834_4c4c_4556_454c;
/// Guns that wait for their heat at one time, at most: more than two of the largest ships have.
const HOT: usize = 256;
/// So many steps one waits.
const LASTS: u64 = 200;
/// Objects of a ship, those of the ships in its docks too, at most.
const OBJECTS: usize = 1 << 14;
/// In a list of answers kept by their time: where its first one is,
const FIRST: usize = 0x8;
/// in one of them the next with a lesser time,
const LESS: usize = 0x8;
/// the next with a greater one,
const MORE: usize = 0x10;
/// and its time.
const TIME: usize = 0x20;
/// So many answers one behind the other are looked at, at most.
const DEEP: usize = 64;
/// Centimetres in a metre.
const CENTIMETRES: f32 = 100.0;

/// The objects of the ship that is looked at.
static UNDER: [Cell<u64>; OBJECTS] = [const { Cell::new(0) }; OBJECTS];
/// The guns behind a crossing that have no heat here yet.
static LATER: Later<HOT> = Later::new();

/// Ships this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and those nobody was at the helm of any more.
static NOBODY: AtomicU64 = AtomicU64::new(0);
/// Ships put,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and one number made of them: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those that could not be put so.
static FAILED: AtomicU64 = AtomicU64::new(0);
/// Those that flew on from a newer place than the piece's,
static FRESH: AtomicU64 = AtomicU64::new(0);
/// and those in a dock.
static DOCKED: AtomicU64 = AtomicU64::new(0);
/// The most steps one was flown on.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Guns set,
static GUNS: AtomicU64 = AtomicU64::new(0);
/// those with a controller on one of the two PCs only, or not here at all,
static AIM_NONE: AtomicU64 = AtomicU64::new(0);
/// and those that have a heat on one of the two PCs only.
static HEAT_NONE: AtomicU64 = AtomicU64::new(0);
/// The farthest this PC's own player's ship jumped, in centimetres.
static JUMP: AtomicU64 = AtomicU64::new(0);
/// Ships put that flew faster or slower from step to step, the same on every PC,
static GAINED: AtomicU64 = AtomicU64::new(0);
/// and `JUMP`, had all flown on as fast as they were told.
static JUMP_STEADY: AtomicU64 = AtomicU64::new(0);
/// Ships that crossed with what their player's hands have,
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// those of them it could not be put into,
static CROSSED_FAILED: AtomicU64 = AtomicU64::new(0);
/// and one number of the words behind each crossing.
static CROSSED_SUM: AtomicU64 = AtomicU64::new(0);
/// Ships put that the collision assist pushed aside, the same on every PC, and those it had pushed otherwise here: each PC's own.
static PUSHED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Ships put that do not look for their next zone yet, the same on every PC, and those that would have looked in another step
/// here: each PC's own.
static WAIT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// What the controller put last had here of `BEYOND`.
static HAD: Cell<[u64; BEYOND.len()]> = Cell::new([0; BEYOND.len()]);
/// Controllers whose words were put while this PC read bank 1: each PC's own.
static BANKS: AtomicU64 = AtomicU64::new(0);
/// Guns behind a crossing whose heat waited, those of them it was set for, those whose time was up, and those there was no room
/// for.
static HEAT_WAITED: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Players whose mode was another one here than told, and those it was left to: this PC's own number.
static MODES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Players who had the controls of another ship last here than told, and those whose ship is not here.
static LAST_SHIPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Controllers whose kept answers were thrown away, those of them that kept a speed for that very moment, and a place.
static KEPT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Another session begins.
pub(super) fn forget() {
    let all =
        [&TOLD, &NOBODY, &DONE, &SUM, &FAILED, &FRESH, &DOCKED, &STEPS, &GUNS, &AIM_NONE, &HEAT_NONE, &JUMP];
    let crossed = [&CROSSED, &CROSSED_FAILED, &CROSSED_SUM, &BANKS, &GAINED, &JUMP_STEADY];
    all.into_iter()
        .chain(crossed)
        .chain(&HEAT_WAITED)
        .chain(&MODES)
        .chain(&LAST_SHIPS)
        .chain(&KEPT)
        .chain(&PUSHED)
        .chain(&WAIT)
        .for_each(|own| own.store(0, Relaxed));
    HAD.set([0; BEYOND.len()]);
    LATER.clear();
}

/// Bytes into a room, one part behind the other.
pub(super) struct To<'a> {
    /// All of it,
    room: &'a mut [u8],
    /// and how much is used.
    pub(super) used: usize,
}

impl<'a> To<'a> {
    /// An empty one.
    pub(super) fn new(room: &'a mut [u8]) -> Self {
        Self { room, used: 0 }
    }

    /// These next; None: no room.
    pub(super) fn put<const N: usize>(&mut self, bytes: [u8; N]) -> Option<()> {
        *self.room.get_mut(self.used..)?.first_chunk_mut::<N>()? = bytes;
        self.used += N;
        Some(())
    }
}

/// The next `N` of `bytes`; None: there are fewer.
pub(super) fn next<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (own, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*own)
}

/// How a ship flies into `to`.
pub(super) fn write_flies(to: &mut To<'_>, flies: &Flies) -> Option<()> {
    flies.iter().flatten().try_for_each(|own| to.put(own.to_bits().to_le_bytes()))
}

/// See `write_flies`.
pub(super) fn read_flies(from: &mut &[u8]) -> Option<Flies> {
    let mut flies = Flies::default();
    for own in flies.iter_mut().flatten() {
        *own = f32::from_bits(u32::from_le_bytes(next(from)?));
    }
    Some(flies)
}

/// What the controller of a gun has: how well it has its target, since when, since when it charges, whether it is charged.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Aim(pub(super) u32, pub(super) u64, pub(super) u64, pub(super) u8);

/// A gun's heat, since when that counts, and until when it is too hot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Heat(pub(super) i32, pub(super) u64, pub(super) u64);

/// Guns whose heat was told before they had one here: each with its key, its heat and the step that was in; key 0: a free place.
pub(super) struct Later<const N: usize>([Cell<(u64, Heat, u64)>; N]);

impl<const N: usize> Later<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, Heat(0, 0, 0), 0)) }; N])
    }

    /// The gun `key` waits for `heat` from step `tick` on; what it waited for before is over. False: there is no room.
    pub(super) fn put(&self, key: u64, heat: Heat, tick: u64) -> bool {
        let of = |asked: u64| self.0.iter().find(|at| at.get().0 == asked);
        let at = of(key).or_else(|| of(0));
        at.inspect(|at| at.set((key, heat, tick))).is_some()
    }

    /// The gun `key` got a newer one.
    pub(super) fn ends(&self, key: u64) {
        let own = self.0.iter().filter(|at| key != 0 && at.get().0 == key);
        own.for_each(|at| at.set((0, Heat::default(), 0)));
    }

    /// In step `tick`: `sets` is asked for each and says whether it has its heat now, None: it is gone. `ends`: one that has it
    /// (true), or has waited long enough.
    pub(super) fn step(
        &self,
        tick: u64,
        mut sets: impl FnMut(u64, Heat) -> Option<bool>,
        mut ends: impl FnMut(bool),
    ) {
        for at in self.0.iter().filter(|at| at.get().0 != 0) {
            let (key, heat, since) = at.get();
            let has = sets(key, heat);
            if has == Some(false) && tick < since + LASTS {
                continue;
            }
            at.set((0, Heat::default(), 0));
            has.into_iter().for_each(&mut ends);
        }
    }

    /// Another world.
    fn clear(&self) {
        self.0.iter().for_each(|at| at.set((0, Heat::default(), 0)));
    }
}

/// What is told of a gun. Times as their bits: they are the session's, the same on every PC.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Gun {
    /// Its key.
    pub(super) key: u64,
    /// See `Aim`; None: it has no controller, or another kind.
    pub(super) aim: Option<Aim>,
    /// See `Heat`; None: it knows none.
    pub(super) heat: Option<Heat>,
}

impl Gun {
    /// It into `to`; None: no room.
    pub(super) fn write(&self, to: &mut To<'_>) -> Option<()> {
        to.put(self.key.to_le_bytes())?;
        let aims = if self.aim.is_some() { AIMS } else { 0 };
        to.put([aims | if self.heat.is_some() { WARM } else { 0 }])?;
        if let Some(Aim(aimed, since, charging, is_charged)) = self.aim {
            to.put(aimed.to_le_bytes())?;
            to.put(since.to_le_bytes())?;
            to.put(charging.to_le_bytes())?;
            to.put([is_charged])?;
        }
        if let Some(Heat(value, since, until)) = self.heat {
            to.put(value.to_le_bytes())?;
            to.put(since.to_le_bytes())?;
            to.put(until.to_le_bytes())?;
        }
        Some(())
    }

    /// The next one in `from`; None: that is none.
    pub(super) fn read(from: &mut &[u8]) -> Option<Self> {
        let key = u64::from_le_bytes(next(from)?);
        let [has] = next(from)?;
        if has & !(AIMS | WARM) != 0 {
            return None;
        }
        let mut own = Self { key, aim: None, heat: None };
        if has & AIMS != 0 {
            let aimed = u32::from_le_bytes(next(from)?);
            let [since, charging] = [next(from)?, next(from)?].map(u64::from_le_bytes);
            own.aim = Some(Aim(aimed, since, charging, u8::from_le_bytes(next(from)?)));
        }
        if has & WARM != 0 {
            let value = i32::from_le_bytes(next(from)?);
            let [since, until] = [next(from)?, next(from)?].map(u64::from_le_bytes);
            own.heat = Some(Heat(value, since, until));
        }
        Some(own)
    }

    /// The live `gun` with the key `key`.
    pub(super) fn of(key: u64, gun: Address) -> Self {
        let aim = controller_of(gun).map(|own| {
            Aim(
                own.offset(gun_controller::proposed::AIMED.offset).load_plain::<u32>(),
                own.offset(gun_controller::proposed::AIMED_SINCE.offset).load_plain::<u64>(),
                own.offset(gun_controller::proposed::CHARGING_SINCE.offset).load_plain::<u64>(),
                own.offset(gun_controller::proposed::IS_CHARGED.offset).load_plain::<u8>(),
            )
        });
        let heat = heat_of(gun).map(|own| {
            Heat(
                own.offset(heat_source::proposed::VALUE.offset).load_plain::<i32>(),
                own.offset(heat_source::proposed::SINCE.offset).load_plain::<u64>(),
                own.offset(heat_source::proposed::TOO_HOT_UNTIL.offset).load_plain::<u64>(),
            )
        });
        Self { key, aim, heat }
    }

    /// The live gun of this key is as told from now on, behind a crossing (`crosses`) or at a meeting.
    fn set(&self, crosses: bool) {
        let Some(gun) = leave::here(self.key).filter(|&own| is_gun(own)) else { return count(&AIM_NONE) };
        count(&GUNS);
        LATER.ends(self.key);
        match (self.aim, controller_of(gun)) {
            (Some(Aim(aimed, since, charging, is_charged)), Some(own)) => {
                own.offset(gun_controller::proposed::AIMED.offset).store_plain(aimed);
                own.offset(gun_controller::proposed::AIMED_SINCE.offset).store_plain(since);
                own.offset(gun_controller::proposed::CHARGING_SINCE.offset).store_plain(charging);
                own.offset(gun_controller::proposed::IS_CHARGED.offset).store_plain(is_charged);
            }
            (None, None) => (),
            _ if crosses => (), // X4 makes the controller here when a player is near, and it aims anew
            _ => count(&AIM_NONE),
        }
        match (self.heat, heat_of(gun)) {
            (Some(heat), Some(own)) => heat.put(gun, own),
            (Some(heat), None) if crosses => {
                let has_room = LATER.put(self.key, heat, gate::tick());
                count(&HEAT_WAITED[if has_room { 0 } else { 3 }]);
            }
            (None, None) => (),
            _ if crosses => (),
            _ => count(&HEAT_NONE),
        }
    }
}

impl Heat {
    /// The live `gun`, whose heat is at `own`, is as hot as that.
    fn put(self, gun: Address, own: Address) {
        let Self(value, since, until) = self;
        own.offset(heat_source::proposed::VALUE.offset).store_plain(value);
        own.offset(heat_source::proposed::SINCE.offset).store_plain(since);
        weapon::proposed::function::HEAT_SET.as_c_fn::<extern "C" fn(Address)>()(gun);
        // Behind the call: it works that out anew for a gun that is too hot.
        own.offset(heat_source::proposed::TOO_HOT_UNTIL.offset).store_plain(until);
    }
}

/// Every PC after step `tick`: the guns that have a heat by now get the one that was told.
pub(super) fn step(tick: u64) {
    let sets = |key, heat: Heat| {
        let gun = leave::here(key).filter(|&own| is_gun(own))?;
        Some(heat_of(gun).inspect(|&own| heat.put(gun, own)).is_some())
    };
    LATER.step(tick, sets, |has| count(&HEAT_WAITED[if has { 1 } else { 2 }]));
}

/// The object at `at` is one of X4's classes with their tables at `tables`.
fn is_one_of(at: Address, tables: &[u32]) -> bool {
    let table = at.load_plain::<usize>();
    tables.iter().any(|&rva| image::mapped(rva) && image::address(rva).value() == table)
}

/// The live object at `at` is a gun, a turret or a launcher.
pub(super) fn is_gun(at: Address) -> bool {
    let tables = [
        weapon::global::VTABLE.rva,
        turret::global::VTABLE.rva,
        missile_turret::global::VTABLE.rva,
        missile_launcher::global::VTABLE.rva,
        bomb_launcher::global::VTABLE.rva,
    ];
    is_one_of(at, &tables)
}

/// The live object at `at` is a gun that can be out or folded in.
pub(super) fn is_turret(at: Address) -> bool {
    is_one_of(at, &[turret::global::VTABLE.rva, missile_turret::global::VTABLE.rva])
}

/// What the gun at `gun` holds at `offset`.
fn held(gun: Address, offset: usize) -> Option<Address> {
    Some(gun.offset(offset).load_plain::<Address>()).filter(|own| !own.is_null())
}

/// The controller of the gun at `gun`, of the kinds that aim; None: it has none, or another kind.
fn controller_of(gun: Address) -> Option<Address> {
    let tables = [
        basic_shoot_controller::global::VTABLE.rva,
        large_target_shoot_controller::global::VTABLE.rva,
        mindless_shoot_controller::global::VTABLE.rva,
        multiple_shoot_controller::global::VTABLE.rva,
        player_shoot_controller::global::VTABLE.rva,
    ];
    held(gun, weapon::SHOOT_CONTROLLER).filter(|&own| is_one_of(own, &tables))
}

/// The heat of the gun at `gun`; None: it knows none, or is far from every player.
fn heat_of(gun: Address) -> Option<Address> {
    held(gun, weapon::proposed::HEAT.offset)
}

/// The player who flies `ship`, 0: nobody.
pub(super) fn pilot_of(ship: Address) -> u32 {
    let at_helm = (2..=PLAYERS_MAX as u32).find(|&slot| pilot_fire::at_helm(slot, ship));
    at_helm.unwrap_or_else(|| access_read::slot_of(ship))
}

/// The controller of `ship` when it is one for a player's hands.
pub(super) fn hands_of(ship: Address) -> Option<Address> {
    let own = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    path_transforms::has_player_controller(ship).then_some(own).filter(|own| !own.is_null())
}

/// Player `player`, one of 2 to 8 who sits at the controls; None: they do not sit there, or X4's own scripts know what they do
/// (player 1).
fn person_of(player: u32) -> Option<Address> {
    pilot_slots::at_controls(player)
        .filter(|_| player >= 2)
        .map(|(person, _)| person)
        .filter(|own| !own.is_null())
}

/// Where the mode of that player stands.
fn mode_of(player: u32) -> Option<Address> {
    Some(person_of(player)?.offset(player::ACTIVITY))
}

/// The key of the ship that player had the controls of last, as X4 has it; 0: of none, or it has no key.
fn last_of(player: u32) -> u64 {
    let last = person_of(player).map(|own| own.offset(player::LAST_CONTROLLED_SHIP_ID).load_plain::<u64>());
    last.filter(|&own| own != 0).and_then(leave::key_by_all).unwrap_or(0)
}

/// Every PC in the record's step: the ship with the key `key` is the one player `player` had the controls of last. 0: nothing was
/// told, and nothing changes.
fn set_last(player: u32, key: u64) {
    let Some(person) = person_of(player).filter(|_| key != 0) else { return };
    let Some(ship) = leave::here(key) else { return count(&LAST_SHIPS[1]) };
    let own = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let at = person.offset(player::LAST_CONTROLLED_SHIP_ID);
    if at.load_plain::<u64>() != own {
        at.store_plain(own);
        count(&LAST_SHIPS[0]);
    }
}

/// The mode a player in mode `was` here has from now on, who was told to travel or not to. None: it stays, for they are told
/// so, or do something here that is neither.
pub(super) fn mode_from(was: i32, travels: bool) -> Option<i32> {
    match (was, travels) {
        (NO_MODE, true) => Some(TRAVEL_MODE),
        (TRAVEL_MODE, false) => Some(NO_MODE),
        _ => None,
    }
}

/// Every PC in the record's step: player `player` travels or does not. Only the word: the drive comes with the ship's state, and
/// no script hears of it.
fn set_mode(player: u32, travels: bool) {
    let Some(at) = mode_of(player) else { return };
    let was = at.load_plain::<i32>();
    if let Some(now) = mode_from(was, travels) {
        at.store_plain(now);
        count(&MODES[0]);
    } else if was != NO_MODE && was != TRAVEL_MODE {
        count(&MODES[1]);
    }
}

/// The seconds of a step; 0: the game stands still.
fn step_seconds() -> f32 {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if manager.is_null() {
        return 0.0;
    }
    let step = manager.offset(pathing_manager::PASS_DT).load_plain::<f32>();
    if step.abs() < LEAST_STEP { 0.0 } else { step }
}

/// The PC of the player who flies `ship`, between two steps: what its piece says besides into `room`. The bytes, None: no
/// room. Nothing when nobody flies it any more.
pub(super) fn write(ship: Address, room: &mut [u8]) -> Option<usize> {
    write_as(ship, room, carry::is_free(ship))
}

/// The same for one that goes into another sector: nothing of how it flies.
pub(super) fn write_crossing(ship: Address, room: &mut [u8]) -> Option<usize> {
    write_as(ship, room, false)
}

/// See `write`; `has_way`: how it flies, too.
fn write_as(ship: Address, room: &mut [u8], has_way: bool) -> Option<usize> {
    let player = pilot_of(ship);
    if player == 0 {
        count(&NOBODY);
        return Some(0);
    }
    let flies = if has_way { carry::flies(player, ship) } else { None };
    let hands = hands_of(ship);
    let from_zone = hands.and_then(against::from_zone);
    let mut to = To::new(room);
    to.put([player as u8])?;
    let travels = mode_of(player).is_some_and(|at| at.load_plain::<i32>() == TRAVEL_MODE);
    let flag = |is_so: bool, own: u8| if is_so { own } else { 0 };
    let has = flag(flies.is_some(), FLIES) | flag(hands.is_some(), HAS_WORDS);
    let is_led = flag(computers::is_on(player), ON_AUTOPILOT);
    to.put([has | flag(travels, TRAVELS) | flag(from_zone.is_some(), HELD) | is_led])?;
    to.put(last_of(player).to_le_bytes())?;
    for word in throttles::with_ship(player, ship) {
        to.put(word.to_le_bytes())?;
    }
    if let Some(flies) = flies {
        write_flies(&mut to, &flies)?;
    }
    if let Some(hands) = hands {
        for own in 0..WORDS as u32 {
            let offset = pctl_offset(own);
            let turned = from_zone.and_then(|own| own.word(offset.into()));
            to.put(turned.unwrap_or_else(|| word_of(hands, offset, bank_now())).to_le_bytes())?;
        }
        for word in beyond(hands) {
            to.put(word.to_le_bytes())?;
        }
    }
    let objects = pieces::under(ship, &UNDER).unwrap_or(0);
    for runtime in UNDER[..objects].iter().map(Cell::get) {
        let gun = registry::find(runtime).map(Address::of).filter(|&own| is_gun(own));
        if let Some((gun, key)) = gun.and_then(|own| Some((own, leave::key_by_all(runtime)?))) {
            Gun::of(key, gun).write(&mut to)?;
        }
    }
    count(&TOLD);
    Some(to.used)
}

/// Every PC, that player's own too, in the record's step, right behind the state of the piece: `ship`, which was written down
/// `steps` steps ago, is what `part` says. False: it could not be done.
pub(super) fn take(ship: Address, part: &[u8], steps: u64) -> bool {
    let tick = gate::tick();
    let all = pieces::digest(part);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, tick, all, steps, 0, 0), Relaxed);
    count(&DONE);
    let is_done = put(ship, part, steps, tick) == Some(true);
    if !is_done {
        count(&FAILED);
    }
    is_done
}

/// Every PC, that player's own too, before the state of the piece goes in: the ship of `part` is on its autopilot or not, as where
/// it was written in step `written`, or as its player has had it since.
pub(super) fn leads(part: &[u8], written: u64) {
    let &[player, has, ..] = part else { return };
    comes_out::leads(player.into(), has & ON_AUTOPILOT != 0, written);
}

/// Every PC, that player's own too, in the step in which `ship` goes into another sector, behind the state of its piece and before
/// X4's own crossing: its controller has the words that `part` says, and so have its guns.
pub(super) fn crosses(ship: Address, mut part: &[u8]) {
    if part.is_empty() {
        return;
    }
    count(&CROSSED);
    let mut put = || {
        let (player, _, is_done) = begin(ship, &mut part)?;
        put_guns(part, true)?;
        is_done.then_some(player)
    };
    let Some(player) = put() else { return count(&CROSSED_FAILED) };
    ship_put::note(player, gate::tick());
    carry::close(player, 0.0);
}

/// Every PC, right behind that crossing: the words as they stand.
pub(super) fn crossed(ship: Address, key: u64) {
    let Some(hands) = hands_of(ship) else { return };
    let (sum, groups) = number_of(all_words_of(hands));
    CROSSED_SUM.store(lockstep::mix(CROSSED_SUM.load(Relaxed) ^ sum), Relaxed);
    if asks::wanted() {
        asks::of_ship(b'*', key, ALL as u32, groups, sum);
        let ([a, b, c, _, before], [d, e, f, _, wait]) = (HAD.get(), beyond(hands));
        asks::of_words(b'0', key, 0, sum, [a, b, c, d, e, f, before, wait], asks::NAMED);
    }
}

/// The words of the controller at `hands`, as they stand, and as every PC can compare them.
pub(super) fn words_of(hands: Address) -> impl Iterator<Item = u64> {
    let bank = bank_now();
    (0..WORDS as u32).map(move |own| word_of(hands, pctl_offset(own), bank))
}

/// The words of the controller at `hands` that are told besides.
pub(super) fn beyond(hands: Address) -> [u64; BEYOND.len()] {
    BEYOND.map(|at| hands.offset(at).load_plain::<u64>())
}

/// All words that are told of the controller at `hands`, as they stand.
pub(super) fn all_words_of(hands: Address) -> impl Iterator<Item = u64> {
    words_of(hands).chain(beyond(hands))
}

/// The controller at `hands` has the words `told` of `BEYOND` from now on. Whether its ship is pushed aside, and what it had.
pub(super) fn put_beyond(hands: Address, told: [u64; BEYOND.len()]) -> (bool, [u64; BEYOND.len()]) {
    let had = beyond(hands);
    BEYOND.into_iter().zip(told).for_each(|(at, word)| hands.offset(at).store_plain(word));
    (told[0] | told[1] != 0, had)
}

/// A controller with these words of `BEYOND` does not look for the ship's zone at the time `now`, as X4 decides it.
pub(super) fn waits(&[_, _, _, looked, wait]: &[u64; BEYOND.len()], now: f64) -> bool {
    f64::from(f32::from_bits(wait as u32)) + f64::from_bits(looked) >= now
}

/// The word at `offset` of the controller at `hands`, see `by_bank`.
fn word_of(hands: Address, offset: u16, bank: u32) -> u64 {
    by_bank(offset, hands.offset(offset.into()).load_plain::<u64>(), bank)
}

/// Which of the two banks of X4's pathing this PC reads now, 0 or 1.
fn bank_now() -> u32 {
    image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva).load_plain::<u32>() & 1
}

/// The `word` at `offset` of a controller as it is told, from what it is where `bank` is read; and the same way back.
/// Only `BANK` is another one: 0, the controller took the bank that is read, or 1, it took the other one; none yet stays none.
/// The number is the word's lower half. In the upper one another value may stand, and that goes as it is.
pub(super) fn by_bank(offset: u16, word: u64, bank: u32) -> u64 {
    if offset == BANK && (word as u32) < 2 { word ^ u64::from(bank) } else { word }
}

/// One number of `words`, and one byte of each `GROUP` of them: the first words make the lowest.
pub(super) fn number_of(words: impl Iterator<Item = u64>) -> (u64, u64) {
    let (mut all, mut groups) = (DOMAIN, [DOMAIN; size_of::<u64>()]);
    for (own, word) in words.enumerate() {
        all = lockstep::mix(all ^ word);
        if let Some(group) = groups.get_mut(own / GROUP) {
            *group = lockstep::mix(*group ^ word);
        }
    }
    (all, u64::from_le_bytes(groups.map(|own| own as u8)))
}

/// X4's list of answers at `list` has one for the moment `now`. X4 has them in a tree by their time.
pub(super) fn keeps(list: Address, now: f64) -> bool {
    let mut own = list.offset(FIRST).load_plain::<Address>();
    for _ in 0..DEEP {
        if own.is_null() {
            return false;
        }
        let time = own.offset(TIME).load_plain::<f64>();
        if time.to_bits() == now.to_bits() {
            return true;
        }
        own = own.offset(if time < now { MORE } else { LESS }).load_plain::<Address>();
    }
    false
}

/// The controller at `hands` got other words behind X4's back: what it answered before counts no more (see the head).
fn forgets_answers(hands: Address) {
    let now = access_read::now();
    let speeds = hands.offset(player_controller::proposed::VELOCITY_CACHE);
    let places = hands.offset(player_controller::TRANSFORM_CACHE);
    count(&KEPT[0]);
    KEPT[1].fetch_add(keeps(speeds, now).into(), Relaxed);
    KEPT[2].fetch_add(keeps(places, now).into(), Relaxed);
    let functions = [
        player_controller::proposed::function::VELOCITY_CACHE_CLEAR,
        player_controller::proposed::function::TRANSFORM_CACHE_CLEAR,
    ];
    for (function, list) in functions.iter().zip([speeds, places]) {
        function.as_c_fn::<extern "C" fn(Address)>()(list);
    }
}

/// The beginning of `part`: the player, how the ship flies, when that is told, and the words of its controller, which it has from
/// now on. False: there is no such controller here. None: the part is none.
fn begin(ship: Address, part: &mut &[u8]) -> Option<(u32, Option<Flies>, bool)> {
    let [player, has] = next(part)?;
    let player = Some(u32::from(player)).filter(|own| (1..=PLAYERS_MAX as u32).contains(own))?;
    let last = u64::from_le_bytes(next(part)?);
    let throttle = [u64::from_le_bytes(next(part)?), u64::from_le_bytes(next(part)?)];
    let told = if has & FLIES != 0 { Some(read_flies(part)?) } else { None };
    set_mode(player, has & TRAVELS != 0);
    set_last(player, last);
    throttles::behind(player, throttle);
    if has & HELD != 0 {
        against::came();
    }
    if has & HAS_WORDS == 0 {
        return Some((player, told, true));
    }
    let (hands, bank) = (hands_of(ship), bank_now());
    BANKS.fetch_add(u64::from(hands.is_some()) * u64::from(bank), Relaxed);
    for own in 0..WORDS as u32 {
        let word = u64::from_le_bytes(next(part)?);
        let offset = pctl_offset(own);
        if let Some(hands) = hands.filter(|_| offset != LAST_UPDATE) {
            hands.offset(offset.into()).store_plain(by_bank(offset, word, bank));
        }
    }
    let mut rest = [0; BEYOND.len()];
    for word in &mut rest {
        *word = u64::from_le_bytes(next(part)?);
    }
    if let Some(hands) = hands {
        let (is_pushed, had) = put_beyond(hands, rest);
        PUSHED[0].fetch_add(is_pushed.into(), Relaxed);
        PUSHED[1].fetch_add((had[..2] != rest[..2]).into(), Relaxed);
        HAD.set(had);
        let [told, here] = [&rest, &had].map(|own| waits(own, access_read::now()));
        WAIT[0].fetch_add(told.into(), Relaxed);
        WAIT[1].fetch_add((told != here).into(), Relaxed);
        forgets_answers(hands);
    }
    Some((player, told, hands.is_some()))
}

/// The rest of a part: the guns, behind a crossing (`crosses`) or at a meeting.
fn put_guns(mut part: &[u8], crosses: bool) -> Option<()> {
    while !part.is_empty() {
        Gun::read(&mut part)?.set(crosses);
    }
    Some(())
}

/// See `take`; None: the part is none.
fn put(ship: Address, mut part: &[u8], steps: u64, tick: u64) -> Option<bool> {
    let (player, told, mut is_done) = begin(ship, &mut part)?;
    let step = step_seconds();
    let mut steady = None;
    if let Some(told) = told {
        let newer = flown::newest(player, ship, tick.saturating_sub(steps));
        FRESH.fetch_add(newer.is_some().into(), Relaxed);
        let old = (told, steps, 0.0);
        let (flies, steps, gain) =
            newer.map_or(old, |(flies, read)| (flies, tick - read, flown::gain_of(player)));
        STEPS.fetch_max(steps, Relaxed);
        GAINED.fetch_add((gain != 0.0).into(), Relaxed);
        steady = carry::steady(player, ship, flies, steps, step);
        is_done &= carry::put(player, ship, flies, (steps, gain), step);
    } else {
        count(&DOCKED);
    }
    ship_put::note(player, tick);
    let was = carry::close(player, step);
    if player != view_points::local_slot_now() {
        onward::shows(ship);
    } else if let Some(was) = was {
        let jump = |to: [f32; 3]| (way(was, to) * CENTIMETRES) as u64;
        JUMP.fetch_max(carry::flies(player, ship).map_or(0, |now| jump(now[0])), Relaxed);
        JUMP_STEADY.fetch_max(steady.map_or(0, jump), Relaxed);
    }
    put_guns(part, false)?;
    Some(is_done)
}

/// Metres between two places.
fn way(from: [f32; 3], to: [f32; 3]) -> f32 {
    let [x, y, z] = core::array::from_fn(|i| to[i] - from[i]);
    x4::math::sqrtf(x * x + y * y + z * z)
}

/// The part of the `PERF_HANDS` row. `sown_he`: ships this PC told, those nobody flew any more; ships put, of those the ones from
/// a newer place than the piece's, and in a dock; the most steps one was flown on; guns set, those with a
/// controller on one PC only, and those with a heat on one PC only (both must stay 0); the farthest this PC's own player's ship
/// jumped, in centimetres.
pub(super) fn fields(row: &mut Row<'_>) {
    row.key("sown_he").append_u64(TOLD.load(Relaxed));
    let more = [&NOBODY, &DONE, &FRESH, &DOCKED, &STEPS, &GUNS, &AIM_NONE, &HEAT_NONE, &JUMP];
    for own in more {
        row.append_text("/").append_u64(own.load(Relaxed));
    }
    row.u64("sown_he_failed", FAILED.load(Relaxed));
    row.hex64("sown_he_sum", SUM.load(Relaxed));
    row.key("sown_hc").append_u64(CROSSED.load(Relaxed));
    row.append_text("/").append_u64(CROSSED_FAILED.load(Relaxed));
    row.hex64("sown_hc_sum", CROSSED_SUM.load(Relaxed));
    row.u64("sown_hc_bank", BANKS.load(Relaxed));
    row.key("sown_hc_modes").append_u64(MODES[0].load(Relaxed));
    row.append_text("/").append_u64(MODES[1].load(Relaxed));
    let [waited, has, late, full] = HEAT_WAITED.each_ref().map(|own| own.load(Relaxed));
    row.key("sown_hc_heat").append_u64(waited).append_text("/").append_u64(has);
    row.append_text("/").append_u64(late).append_text("/").append_u64(full);
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.key("sown_he_gain").append_u64(GAINED.load(Relaxed));
    row.append_text("/").append_u64(JUMP_STEADY.load(Relaxed));
    row.key("sown_hc_push").append_u64(PUSHED[0].load(Relaxed));
    row.append_text("/").append_u64(PUSHED[1].load(Relaxed));
    row.key("sown_hc_zone").append_u64(WAIT[0].load(Relaxed));
    row.append_text("/").append_u64(WAIT[1].load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.key("sown_hc_last").append_u64(LAST_SHIPS[0].load(Relaxed));
    row.append_text("/").append_u64(LAST_SHIPS[1].load(Relaxed));
    let [emptied, speeds, places] = KEPT.each_ref().map(|own| own.load(Relaxed));
    row.key("sown_hc_kept").append_u64(emptied).append_text("/").append_u64(speeds);
    row.append_text("/").append_u64(places);
}
