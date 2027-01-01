//! WHERE A GUN, ITS TARGET AND A SHOT ARE in the first steps behind a put. When a ship comes out of a sector with an owner, and
//! when such a sector is handed over, every PC puts what comes to the same place, between two steps. Beside the live place X4
//! keeps two copies, each written at the end of every second step. The guns read them: where their target is and how fast,
//! where they are themselves, and, for a gun no player is near to (its level under 9), where a shot begins (READING, 0x8185b0
//! and 0x3e2120). In the first step behind the put the copy is still each PC's own from before (`banks`).
//! MEASURED in aim39-ep (0539), a player's ship at seven crossings: the copy lay 14 to 384 m from the live place, elsewhere on
//! each PC at six of them; the live place was the same. `PFIRE_1` had parted by it (gate33-ep, 4,417), and `pilot_aim` has the
//! cure for the aim of a player's own guns. A shot in that step, X4's lock with its lead, a missile's way and what a hit pushes
//! read the copy all the same. No game is known that parted by one of these: READING.
//! X4 has a twin of each of the three questions that asks the simulation. It takes that one itself where a player is near the
//! gun. So in the `STEPS` behind a put the twin answers, for all that hangs on what was put, on every PC in the same steps. In
//! all others X4's own answer stays, for it is alike everywhere. The guns work behind the walk of the ships
//! (perf/fight_guns), so that every place of the step is final when they ask.
//! `sown_jt_puts`: ships and sectors put; `sown_jt_shots` and `_sum`: shots begun in those steps in a place that is everybody's, and
//! one number of their guns, steps and places: these three are the same on every PC. `sown_jt_early`: shots in a sector that was
//! handed over and flies until it opens (`flies`), each PC its own: the owner's guns go on in its first steps, the others'
//! stand. MEASURED (tales63-first): by 2,240 one PC had begun 16 shots behind a put and the other none, in a game in step, and the
//! sum was unlike to its end. That they were such shots is INFERENCE; now a log says it. `sown_jt_asked`: questions in those steps, `sown_jt_apart`: those whose copy
//! lay more than a centimetre (or a centimetre a second) elsewhere, each PC its own; above 0 says that this was needed.
//! `sown_jt_full` must stay 0. In a test's log each such shot has a part in the row SECTOR_OWNER_SHOT: the gun, its level, 1 if X4
//! would have asked the copy, where it begins, and where it would have by the copy.
//! A WRECK IS ASKED SO IN EVERY STEP, whoever aims at it. MEASURED (row 561, fightin1-0595w10-1, both whole logs): player 2's
//! guns were locked on a fighter they had just shot; from 2,229 on the point they aimed at was another one on each PC, in every
//! step, while the wreck itself stood at one place on both, to the last bit, in 2,241. MEASURED in wreckaim561-0595wt1, with this
//! cure and the row SECTOR_OWNER_AIM: the copies of such a wreck stayed elsewhere than the wreck, in 938 steps of 1,175 on one PC
//! and in 81 of 1,264 on the other, and were unlike on the two in 936; the simulation had it at one place in all of them, and
//! from the opening on the point X4 gave the first gun was alike in all, too. That game parted all the same, in 2,506: there
//! player 2 took the aim into their own hands, and the test whether they point near enough to the wreck for the assist
//! (`pilot_aim`, `cone_compute`) asks X4 by itself. It hears the same from here now (`of_a_wreck`), in every session. A wreck
//! moves by a formula from a moment all PCs have (`adrift`), so what the simulation says of it is the same everywhere.
//! `sown_jt_wrecks`: questions about one, and `sown_jt_wrecks_apart`, those whose copy was not that to the last bit: each PC its
//! own, above 0 says that this was needed. Not covered: a gun or an engine that hangs on a wreck as the target, for only the
//! thing itself is asked whether it is a wreck.
//! `X4MP_WRECK_PLACE=0`, for the red game: X4's own answers for wrecks, counted all the same. The same on every PC.
//! `X4MP_SHOT_PLACE=0`: X4's own answers, counted all the same, for a counter-proof. The same on every PC.
//! Not covered: a bomb a player throws in those steps (`pilot_bomb` checks the bytes of its throw anew for each session); a ship
//! put right by a look (`equal`); whether the gun may shoot at all, which goes by its level: the row says it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, lockstep, net, tls};

use super::attention::{chain, runtime_of};
use super::events::count;
use super::wanted::x4s;
use super::{Decides, asks, decides, leave, local, undone, wrote};

/// X4's question for the place of a thing in a space, by the copies: the thing, the pose that goes along and is the answer, the
/// space, whether other ways up are looked at.
pub(super) type PlaceFn = extern "C" fn(Address, Address, Address, u8) -> usize;
/// The same for how fast it is: the thing, the answer, the space, that, and whether its own turning is left out.
pub(super) type SpeedFn = extern "C" fn(Address, Address, Address, u8, u8) -> usize;
/// Where it is at some time: the thing, the answer, the space, the time, its speed or none, whether the copies are asked.
pub(super) type ShotFn = extern "C" fn(Address, Address, Address, f64, Address, u8) -> usize;
/// The twin of the first, with the time,
type LivePlaceFn = extern "C" fn(Address, Address, f64, Address, u8) -> usize;
/// and that of the second.
type LiveSpeedFn = extern "C" fn(Address, Address, f64, Address, u8, u8, Address) -> usize;
/// These (9.00).
pub(super) const PLACE: u32 = 0x3d_de10;
/// See `PLACE`.
pub(super) const SPEED: u32 = 0x3d_ee20;
/// See `PLACE`.
pub(super) const SHOT: u32 = 0x3e_2120;

/// The switch.
const SWITCH: &CStr = c"X4MP_SHOT_PLACE";
/// The switch for wrecks.
const WRECK_SWITCH: &CStr = c"X4MP_WRECK_PLACE";
/// So many steps behind a put, as for the aim of a player's guns (`ship_place_resolve`).
const STEPS: u64 = 4;
/// Ships and sectors put in so many steps, at most.
const MOST: usize = 1 << 10;
/// Shots of a step in the row, at most.
const SHOWN: usize = 12;
/// Elsewhere from here on, squared.
const APART: f32 = 1.0e-4;
/// The random word's domain of `SUM`, "X4LJSTPT".
const DOMAIN: u64 = 0x5834_4c4a_5354_5054;

/// What was put lately: its runtime ID and the step.
pub(super) struct Puts<const N: usize> {
    /// They,
    all: [Cell<(u64, u64)>; N],
    /// how many,
    used: AtomicUsize,
    /// and the last step.
    last: AtomicU64,
}

impl<const N: usize> Puts<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0)) }; N], used: AtomicUsize::new(0), last: AtomicU64::new(0) }
    }

    /// Between two steps: the thing `runtime` is put behind step `tick`. False: there was no room.
    pub(super) fn add(&self, runtime: u64, tick: u64) -> bool {
        let mut used = 0;
        for i in 0..self.used.load(Relaxed) {
            let own = self.all[i].get();
            if own.0 != runtime && is_behind(own.1, tick) {
                self.all[used].set(own);
                used += 1;
            }
        }
        let place = self.all.get(used);
        if let Some(place) = place {
            place.set((runtime, tick));
            used += 1;
        }
        self.used.store(used, Relaxed);
        self.last.store(tick, Relaxed);
        place.is_some()
    }

    /// In step `tick`: one of the things `up`, runtime IDs from something up to what holds it all, was put lately.
    pub(super) fn has(&self, mut up: impl Iterator<Item = u64>, tick: u64) -> bool {
        let all = &self.all[..self.used.load(Relaxed)];
        is_behind(self.last.load(Relaxed), tick)
            && up.any(|own| all.iter().any(|put| put.get().0 == own && is_behind(put.get().1, tick)))
    }

    /// None any longer.
    fn clear(&self) {
        self.used.store(0, Relaxed);
        self.last.store(0, Relaxed);
    }
}

/// Step `tick` is one of those behind a put behind step `put`; 0: there was none.
const fn is_behind(put: u64, tick: u64) -> bool {
    put != 0 && tick >= put && tick - put <= STEPS
}

/// A place and three turned rows, or a speed, with X4's aligned stores.
#[repr(C, align(16))]
pub(super) struct Aligned([f32; 16]);

impl Aligned {
    /// Where it is, for X4.
    fn at(&mut self) -> Address {
        Address::new(self.0.as_mut_ptr() as usize)
    }

    /// Its first three numbers.
    pub(super) const fn spot(&self) -> [f32; 3] {
        [self.0[0], self.0[1], self.0[2]]
    }
}

/// A shot begun behind a put.
#[derive(Clone, Copy)]
struct Shot {
    /// The gun's key,
    gun: u64,
    /// its level,
    level: i32,
    /// 1: X4 would have asked the copy,
    by_copy: u8,
    /// where it is,
    live: [f32; 3],
    /// and where the copy has it.
    copy: [f32; 3],
}

impl Shot {
    /// None.
    const NONE: Self = Self { gun: 0, level: 0, by_copy: 0, live: [0.0; 3], copy: [0.0; 3] };
}

/// The switch is on.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `WRECK_SWITCH`.
static WRECKS_ON: AtomicBool = AtomicBool::new(true);
/// See the head: `sown_jt_wrecks`
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// and `_apart`.
static WRECKS_APART: AtomicU64 = AtomicU64::new(0);
/// What was put.
static PUT: Puts<MOST> = Puts::new();
/// The shots of this step,
static SHOTS: [Cell<Shot>; SHOWN] = [const { Cell::new(Shot::NONE) }; SHOWN];
/// how many,
static NOW: AtomicUsize = AtomicUsize::new(0);
/// and the step.
static STEP: AtomicU64 = AtomicU64::new(0);

/// See the head: `sown_jt_puts`,
static PUTS: AtomicU64 = AtomicU64::new(0);
/// `_asked`,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// `_apart`,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// `_shots`,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// `_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `_early`
static EARLY: AtomicU64 = AtomicU64::new(0);
/// and `_full`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    let length = net::environment_variable(WRECK_SWITCH, &mut text);
    WRECKS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    PUT.clear();
    NOW.store(0, Relaxed);
    for own in [&PUTS, &ASKED, &ELSEWHERE, &BEGUN, &SUM, &EARLY, &FULL, &STEP, &WRECKS, &WRECKS_APART] {
        own.store(0, Relaxed);
    }
}

/// Every PC in the same step, between two: the ship or the sector with the runtime ID `runtime`, and all that hangs on it, was put.
pub(super) fn puts(runtime: u64) {
    count(&PUTS);
    if !PUT.add(runtime, gate::tick()) {
        count(&FULL);
    }
}

/// Why the simulation is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// One of the two was put lately,
    Put,
    /// or one of them is a wreck.
    Wreck,
}

/// Whether the simulation is asked, and why, where one of the two is a wreck or not, and was put lately or not. None: X4 goes on
/// by itself.
pub(super) fn why(is_wreck: bool, is_put: bool) -> Option<Why> {
    if is_put { Some(Why::Put) } else { is_wreck.then_some(Why::Wreck) }
}

/// The game time and why, when the simulation is asked where the first of `ends` is in the second, and the step asks; what a
/// picture
/// asks is about the picture.
fn time_and_why(ends: [Address; 2]) -> Option<(f64, Why)> {
    let is_wreck = |own: &Address| !own.is_null() && undone::is_wreck(*own);
    let is_wreck = super::requested() && !gate::on_hud_thread() && ends.iter().any(is_wreck);
    let why = why(is_wreck, time_behind(ends).is_some())?;
    Some((tls::block_load::<f64>(thread_state::GAME_TIME)?, why))
}

/// The game time, when one of the two at `ends` was put lately and the step asks; what a picture asks is about the picture.
fn time_behind(ends: [Address; 2]) -> Option<f64> {
    let tick = gate::tick();
    let is_put = |own: Address| PUT.has(chain(own).map(runtime_of), tick);
    if !is_behind(PUT.last.load(Relaxed), tick) || gate::on_hud_thread() || !ends.into_iter().any(is_put) {
        return None;
    }
    tls::block_load::<f64>(thread_state::GAME_TIME)
}

/// `a` and `b` are more than a centimetre apart; what is no number is apart, too.
pub(super) fn are_apart(a: [f32; 3], b: [f32; 3]) -> bool {
    let apart: f32 = a.into_iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
    apart.is_nan() || apart > APART
}

/// One question behind a put: `copies` and `lives` give the two answers, each into what it is given, which begins as `own`. The
/// answer that counts, X4's by its copies with the switch off.
fn asked(
    own: [f32; 16],
    why: Why,
    copies: impl FnOnce(Address),
    lives: impl FnOnce(Address),
) -> [f32; 16] {
    let [mut copy, mut live] = [Aligned(own), Aligned(own)];
    copies(copy.at());
    lives(live.at());
    let is_on = match why {
        Why::Put => {
            count(&ASKED);
            if are_apart(copy.spot(), live.spot()) {
                count(&ELSEWHERE);
            }
            &IS_ON
        }
        Why::Wreck => {
            count(&WRECKS);
            if copy.spot().map(f32::to_bits) != live.spot().map(f32::to_bits) {
                count(&WRECKS_APART);
            }
            &WRECKS_ON
        }
    };
    if is_on.load(Relaxed) { live.0 } else { copy.0 }
}

/// Where `thing` is in `space`, by the copies and at the game time `now`. For a row.
pub(super) fn places(thing: Address, space: Address, now: f64) -> [Aligned; 2] {
    let mut own = [0.0; 16];
    [own[4], own[9], own[14]] = [1.0; 3];
    let [mut copy, mut live] = [Aligned(own), Aligned(own)];
    x4s::<PlaceFn>(PLACE)(thing, copy.at(), space, 0);
    component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<LivePlaceFn>()(thing, live.at(), now, space, 0);
    [copy, live]
}

/// How fast it is there, the same two.
pub(super) fn speeds(thing: Address, space: Address, now: f64) -> [Aligned; 2] {
    let [mut copy, mut live] = [Aligned([0.0; 16]), Aligned([0.0; 16])];
    x4s::<SpeedFn>(SPEED)(thing, copy.at(), space, 0, 0);
    let twin = component::proposed::function::VELOCITY.as_c_fn::<LiveSpeedFn>();
    twin(thing, live.at(), now, space, 0, 0, Address::NULL);
    [copy, live]
}

/// The aim of a player's own guns asks for the place of `thing` by itself (`pilot_aim`), and X4 says `copy`: when that is a
/// wreck, what
/// the simulation says, `live`. None: X4's answer counts.
pub(crate) fn of_a_wreck(
    thing: Address,
    copy: &[f32; 16],
    live: impl FnOnce() -> Option<[f32; 16]>,
) -> Option<[f32; 16]> {
    if !undone::is_wreck(thing) {
        return None;
    }
    told_of_a_wreck(copy, live()?, WRECKS_ON.load(Relaxed))
}

/// `live` in the place of `copy`, when the switch `is_on`, and it is counted.
pub(super) fn told_of_a_wreck(copy: &[f32; 16], live: [f32; 16], is_on: bool) -> Option<[f32; 16]> {
    count(&WRECKS);
    if copy.iter().zip(&live).take(3).any(|(own, other)| own.to_bits() != other.to_bits()) {
        count(&WRECKS_APART);
    }
    is_on.then_some(live)
}

/// A gun, a missile or a hit asks where `thing` is in `space`. In a step any thread of the guns.
pub(super) extern "C" fn on_place(thing: Address, out: Address, space: Address, others: u8) -> usize {
    let x4 = x4s::<PlaceFn>(PLACE);
    let Some((now, why)) = time_and_why([thing, space]) else { return x4(thing, out, space, others) };
    let twin = component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<LivePlaceFn>();
    let answer = asked(
        out.load_plain::<[f32; 16]>(),
        why,
        |to| _ = x4(thing, to, space, others),
        |to| _ = twin(thing, to, now, space, others),
    );
    out.store_plain(answer);
    out.value()
}

/// It asks how fast `thing` is in `space`.
pub(super) extern "C" fn on_speed(
    thing: Address,
    out: Address,
    space: Address,
    others: u8,
    alone: u8,
) -> usize {
    let x4 = x4s::<SpeedFn>(SPEED);
    let Some((now, why)) = time_and_why([thing, space]) else {
        return x4(thing, out, space, others, alone);
    };
    let twin = component::proposed::function::VELOCITY.as_c_fn::<LiveSpeedFn>();
    // Two threes, how fast it goes and how fast it turns, each with a fourth number.
    let mut own = [0.0; 16];
    own[..8].copy_from_slice(&out.load_plain::<[f32; 8]>());
    let answer = asked(
        own,
        why,
        |to| _ = x4(thing, to, space, others, alone),
        |to| _ = twin(thing, to, now, space, others, alone, Address::NULL),
    );
    let mut speed = [0.0f32; 8];
    speed.copy_from_slice(&answer[..8]);
    out.store_plain(speed);
    out.value()
}

/// It asks where `thing` is in `space` at `time`. `by_copy`: X4 asks the copies.
pub(super) extern "C" fn on_ahead(
    thing: Address,
    out: Address,
    space: Address,
    time: f64,
    speed: Address,
    by_copy: u8,
) -> usize {
    let x4 = x4s::<ShotFn>(SHOT);
    let why = time_and_why([thing, space]).filter(|_| by_copy != 0);
    let Some((_, why)) = why else { return x4(thing, out, space, time, speed, by_copy) };
    let answer = asked(
        out.load_plain::<[f32; 16]>(),
        why,
        |to| _ = x4(thing, to, space, time, speed, 1),
        |to| _ = x4(thing, to, space, time, speed, 0),
    );
    out.store_plain(answer);
    out.value()
}

/// `gun` shoots: where is it in `space` at `time`, to begin the shot there? On the frame thread.
pub(super) extern "C" fn on_shot(
    gun: Address,
    out: Address,
    space: Address,
    time: f64,
    speed: Address,
    by_copy: u8,
) -> usize {
    if time_behind([gun, space]).is_none() {
        return x4s::<ShotFn>(SHOT)(gun, out, space, time, speed, by_copy);
    }
    let mut copy = Aligned([0.0; 16]);
    x4s::<ShotFn>(SHOT)(gun, copy.at(), space, time, speed, 1);
    let answer = on_ahead(gun, out, space, time, speed, by_copy);
    let live = out.load_plain::<[f32; 16]>();
    let key = leave::key_by_all(runtime_of(gun)).unwrap_or(0);
    let tick = gate::tick();
    if decides(local::sector_key(gun.value())) == Decides::Everyone {
        count(&BEGUN);
        SUM.fetch_add(sum_of(key, tick, &live), Relaxed);
    } else {
        count(&EARLY);
    }
    if STEP.swap(tick, Relaxed) != tick {
        NOW.store(0, Relaxed);
    }
    if let Some(place) = SHOTS.get(NOW.fetch_add(1, Relaxed)) {
        place.set(Shot {
            gun: key,
            level: gun.offset(component::ATTENTION.offset).load_plain::<i32>(),
            by_copy,
            live: [live[0], live[1], live[2]],
            copy: copy.spot(),
        });
    }
    answer
}

/// One number for a shot of the gun `key` in step `tick` that begins at `pose`.
pub(super) fn sum_of(key: u64, tick: u64, pose: &[f32; 16]) -> u64 {
    let begun = lockstep::seed(DOMAIN, tick, key, 0, 0, 0);
    pose.iter().fold(begun, |sum, part| lockstep::mix(sum ^ u64::from(part.to_bits())))
}

/// The next step is about to begin, and the log wants to know: the shots of the one before that began behind a put.
pub(super) fn show() {
    let many = NOW.swap(0, Relaxed);
    if many == 0 {
        return;
    }
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_SHOT").u64("tick", STEP.load(Relaxed)).uint("n", many as u32).key("s");
        for own in SHOTS.iter().take(many).map(Cell::get) {
            row.append_hex_u64(own.gun).append_text(":").append_int(own.level);
            row.append_text(":").append_uint(own.by_copy.into());
            for spot in [own.live, own.copy] {
                for (i, part) in spot.into_iter().enumerate() {
                    row.append_text(if i == 0 { ":" } else { "," }).append_fixed(f64::from(part), 3);
                }
            }
            row.append_text(";");
        }
        true
    });
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_jt_puts", PUTS.load(Relaxed)).u64("sown_jt_asked", ASKED.load(Relaxed));
    row.u64("sown_jt_apart", ELSEWHERE.load(Relaxed)).u64("sown_jt_shots", BEGUN.load(Relaxed));
    row.hex_u64("sown_jt_sum", SUM.load(Relaxed)).u64("sown_jt_full", FULL.load(Relaxed));
    row.u64("sown_jt_early", EARLY.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_jt_wrecks", WRECKS.load(Relaxed)).u64("sown_jt_wrecks_apart", WRECKS_APART.load(Relaxed));
}
