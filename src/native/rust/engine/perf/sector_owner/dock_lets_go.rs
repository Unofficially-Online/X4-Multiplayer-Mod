//! WHEN A DOCK LETS GO OF THE SHIP THAT FLEW OUT OF IT, in a sector every PC works out (row 423).
//! A dock whose ship has left stays that ship's until it is far enough away, and is not free for so long. READING (0x5343b0,
//! 0x534690): X4 lets go at once where the dock is not active, which it is by its own nearness to somebody, and where that
//! ceases; an active one waits until the ship is farther than its size asks from where it stood, on the platform as that is
//! now. How near somebody is to a dock, and how far its platform has gone, are what X4 has kept on each PC, and in a sector
//! that had an owner that is the owner's own. Where a sector opens the levels of rooms are made alike, but of what somebody
//! is near to alone, and never those of a dock (`rooms_anew`).
//! MEASURED (ring12-tow1-0584 and ring25-0584, all logs): two sectors opened in 7,414 and 6,108. In 7,606 and 6,287 a fighter
//! flew out of its dock there, on all PCs in the same step. The script that looks for docks that are not free found that dock
//! 25 and 15 steps later on one PC alone, sent somebody there, and the worlds parted in 7,632 and 6,303. That it was this, and
//! which of the two, is INFERENCE; the numbers below tell it.
//!
//! So where every PC works the sector out the distance alone says it, active or not, from where the ship stood on the platform
//! at rest. That goes by the places of the dock and the ship, which are the same everywhere. X4 asks a dock in every step.
//! WHAT A PLAYER MAY SEE: far from everybody a dock is taken for a second or some more than in X4 alone; near them a platform
//! that rides lets go by that ride sooner or later.
//!
//! In `PERF_NOW`. The same on every PC: `sown_lw_gave`, docks that let go so, above 0 says that this stands; `sown_lw_sum`, made
//! of them; `sown_lw_last` names them, `step:dock`. Each PC's own, and unlike they say that this was needed: `sown_lw_early`,
//! steps in which X4 would have let go here ahead of that, and `sown_lw_early_last`, `step:dock:level`; `sown_lw_ceased`, those
//! of them in which the dock ceased to be active; `sown_lw_level`, made of how near somebody was to each that let go, and of
//! whether it was active; `sown_lw_rode`, measurings for which the platform was more than a centimetre from its rest;
//! `sown_lw_held`, the most steps one dock was held beyond X4's own word here: one that only grows is a dock that stays taken.
//! It asks a dock that knows its ship, and up to kit 0586 a PC that had not owned the sector often had none tied to it: `ties`.
//! Not covered: a ship that dies just behind its start. An active dock is ready again at once then, one that is not stays as it
//! is until somebody else has it: by the same nearness (READING, 0x53451c). `sown_lw_alone`, each PC's own, counts the first
//! kind; unlike says that the case came up.
//! Nor: a script takes back what it asked a station for. There X4 goes by whether the SHIP is active (0xbb1330), and in
//! such a sector the level of a ship is the same on every PC.
//! `sown_lw_kept_on`, each PC's own: docks somebody keeps for a time, a player's word for a ship of the store, that are kept on
//! behind a ship its owner had docked and this PC put in (`own_snap/docks_of.h`, row 442); above 0 this was needed and stands.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::component;
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::attention::{here, runtime_of};
use super::berths::{self, DEFAULTS, DefaultsFn, SIZE};
use super::events::count;
use super::lasts::Lasts;
use super::{Decides, decides, landed, leave, local, told};

/// X4 takes a dock from the ship it belongs to: the dock, and two marks of who is to hear of it.
pub(super) type GiveFn = extern "C" fn(Address, usize, usize);
/// See `GiveFn`.
pub(super) const GIVE: u32 = 0x53_e000;
/// X4 has a dock ready for the next ship: the dock, not 0: it lets go of the one it has.
pub(super) type ReadyFn = extern "C" fn(Address, u8);
/// See `ReadyFn`.
pub(super) const READY: u32 = 0x53_e0e0;
/// Where a ship stands on a dock: the dock, where the place goes, the ship, what the place counts from, whether by the platform
/// as it is now, whether the ship is turned round, the time.
pub(super) type PlaceFn = extern "C" fn(Address, Address, Address, Address, u8, u8, f64);
/// See `PlaceFn`.
pub(super) const PLACE: u32 = 0x53_f280;
/// How far the ship of a dock is from there, in square metres; less than 0: it has none.
type FarFn = extern "C" fn(Address, usize) -> f32;
/// See `FarFn`: both of its calls of `PLACE` are ours.
const FAR: u32 = 0x54_4230;
/// What X4 passes there.
const NEAREST: usize = 2;
/// What X4 knows of ships of one size: its table of them, the size.
type OfSizeFn = extern "C" fn(Address, u32) -> Address;
/// See `OfSizeFn`.
const OF_SIZE: u32 = 0x62_91b0;
/// X4's settings,
const SETTINGS: u32 = 0x6cf_1538;
/// in them the table of sizes,
const SIZES: usize = 0x55c0;
/// and in what that has of one: how far a ship has to be from its dock, in metres.
const FAR_ENOUGH: usize = 0x50;
/// The functions called here with the SHA-256 of their first 16 bytes, the same on 9.00 and 634655.
pub(super) const CALLED: [(u32, &CStr); 4] = [
    (PLACE, c"698a947360409a84053f3a31e851dafb420bfc1443c8d30add6ec3321aaa362d"),
    (FAR, c"d98b5e0f0467c705d13d417a9d40a9f0284817475d0959ae13fb483e794925ff"),
    (OF_SIZE, c"5157b395049857f0bddd72ed2634e0881054bc46679d877e322f182a0b7b9110"),
    (DEFAULTS, c"0d3b6ebcddbf4e7f253db52bef0537c042cc4bcc9183713a04e02b798b646730"),
];
/// Whether an object is active: it, its level, 0: by the simulation's parents.
type ActiveFn = extern "C" fn(Address, i32, u8) -> u8;

/// See `sown_lw_gave`,
static GAVE: AtomicU64 = AtomicU64::new(0);
/// `sown_lw_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_lw_last`,
static LAST: Lasts<2, 6> = Lasts::new();
/// `sown_lw_early`,
static EARLY: AtomicU64 = AtomicU64::new(0);
/// `sown_lw_early_last`,
static EARLY_LAST: Lasts<3, 6> = Lasts::new();
/// `sown_lw_ceased`,
static CEASED: AtomicU64 = AtomicU64::new(0);
/// `sown_lw_level`,
static LEVEL: AtomicU64 = AtomicU64::new(0);
/// `sown_lw_rode`.
static RODE: AtomicU64 = AtomicU64::new(0);
/// See `sown_lw_held`
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// and `sown_lw_alone`.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// See `sown_lw_kept_on`.
static KEPT_ON: AtomicU64 = AtomicU64::new(0);
/// Docks held now, each where its key says; of two in one place the later one is known.
static HELD: [Cell<Held>; 64] = [const { Cell::new(Held::NONE) }; 64];

/// Another session begins.
pub(super) fn forget() {
    for own in [&GAVE, &SUM, &EARLY, &CEASED, &LEVEL, &RODE, &LONGEST, &ALONE, &KEPT_ON] {
        own.store(0, Relaxed);
    }
    HELD.iter().for_each(|own| own.set(Held::NONE));
    LAST.clear();
    EARLY_LAST.clear();
}

/// A dock is held beyond X4's word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Held {
    /// Its key,
    pub(super) key: u64,
    /// since this step
    pub(super) since: u64,
    /// up to this one.
    pub(super) last: u64,
}

impl Held {
    /// None.
    pub(super) const NONE: Self = Self { key: 0, since: 0, last: 0 };

    /// The dock `key` is held in the step `tick`, too. One that was not a step ago is held anew.
    pub(super) fn and(self, key: u64, tick: u64) -> Self {
        let goes_on = self.key == key && self.last + 1 >= tick;
        Self { key, since: if goes_on { self.since } else { tick }, last: tick }
    }

    /// So many steps.
    pub(super) fn steps(self) -> u64 {
        self.last - self.since + 1
    }
}

/// A ship at the square of a distance `away` is farther than `metres`, by X4's own rule. No distance is not far.
pub(super) fn is_past(away: f32, metres: f32) -> bool {
    away > metres * metres
}

/// Two places lie more than a centimetre apart.
pub(super) fn is_apart(one: [f32; 3], other: [f32; 3]) -> bool {
    let away: f32 = one.iter().zip(other).map(|(a, b)| (a - b) * (a - b)).sum();
    away > 1e-4
}

/// One number of the step `tick`, the dock `key` and `what` was so of it. Added up they are in no order.
pub(super) fn mark(tick: u64, key: u64, what: u64) -> u64 {
    lockstep::seed(0, tick, key, what, 0, 0)
}

/// The live `dock` is in a sector every PC works out, in a session in which some have an owner.
fn is_everyones(dock: Address) -> bool {
    told::is_on() && decides(local::sector_key(dock.value())) == Decides::Everyone
}

/// The ship of the live `dock` is far enough away, the same on every PC.
fn is_far(dock: Address) -> bool {
    let ship = berths::of(landed::PROMISED, dock);
    let settings = image::address(SETTINGS).load_plain::<Address>();
    if ship.is_null() || settings.is_null() {
        // X4 asks for its ship before it lets go.
        return true;
    }
    let what = ship.offset(component::MACRO).load_plain::<Address>();
    let size = berths::function::<DefaultsFn>(DEFAULTS)(what).offset(SIZE).load_plain::<u32>();
    let of_size = berths::function::<OfSizeFn>(OF_SIZE)(settings.offset(SIZES), size);
    is_past(berths::function::<FarFn>(FAR)(dock, NEAREST), of_size.offset(FAR_ENOUGH).load_plain::<f32>())
}

/// X4 is about to have the live `dock` let go of its ship, because it `ceases` to be active or in its step.
fn lets_go(dock: Address, second: usize, third: usize, ceases: bool) {
    let x4s = berths::function::<GiveFn>(GIVE);
    if !is_everyones(dock) {
        return x4s(dock, second, third);
    }
    let (tick, level) = (gate::tick(), here(dock));
    let key = leave::key_by_all(runtime_of(dock)).unwrap_or(0);
    if !is_far(dock) {
        count(&EARLY);
        CEASED.fetch_add(ceases.into(), Relaxed);
        let own = &HELD[lockstep::mix(key) as usize % HELD.len()];
        own.set(own.get().and(key, tick));
        LONGEST.fetch_max(own.get().steps(), Relaxed);
        return EARLY_LAST.add([tick, key, level as u64]);
    }
    let active =
        vtable_entry_of_live::<ActiveFn>(dock.as_c().cast(), component::slot::ACTIVE_AT)(dock, level, 0);
    count(&GAVE);
    SUM.fetch_add(mark(tick, key, 0), Relaxed);
    LAST.add([tick, key]);
    LEVEL.fetch_add(mark(tick, key, level as u64 | u64::from(active != 0) << 8), Relaxed);
    x4s(dock, second, third);
}

/// A dock lets go in its step.
pub(super) extern "C" fn on_step(dock: Address, second: usize, third: usize) {
    lets_go(dock, second, third, false);
}

/// A dock lets go as it ceases to be active. If it is too early the next step asks again.
pub(super) extern "C" fn on_ceased(dock: Address, second: usize, third: usize) {
    lets_go(dock, second, third, true);
}

/// A dock whose ship is gone has itself ready in its step.
pub(super) extern "C" fn on_alone(dock: Address, lets_go: u8) {
    ALONE.fetch_add(is_everyones(dock).into(), Relaxed);
    berths::function::<ReadyFn>(READY)(dock, lets_go);
}

/// X4 measures how far the ship is from where it stood on the live `dock`.
pub(super) extern "C" fn on_place(
    dock: Address,
    to: Address,
    ship: Address,
    space: Address,
    now: u8,
    turned: u8,
    time: f64,
) {
    let x4s = berths::function::<PlaceFn>(PLACE);
    x4s(dock, to, ship, space, now, turned, time);
    if now != 0 && is_everyones(dock) {
        let moving = to.load_plain::<[f32; 3]>();
        x4s(dock, to, ship, space, 0, turned, time);
        RODE.fetch_add(is_apart(moving, to.load_plain::<[f32; 3]>()).into(), Relaxed);
    }
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lw_gave", GAVE.load(Relaxed)).hex_u64("sown_lw_sum", SUM.load(Relaxed));
    LAST.field(row, "sown_lw_last");
    row.u64("sown_lw_early", EARLY.load(Relaxed));
    EARLY_LAST.field(row, "sown_lw_early_last");
    row.u64("sown_lw_ceased", CEASED.load(Relaxed)).hex_u64("sown_lw_level", LEVEL.load(Relaxed));
    row.u64("sown_lw_rode", RODE.load(Relaxed)).u64("sown_lw_held", LONGEST.load(Relaxed));
    row.u64("sown_lw_alone", ALONE.load(Relaxed)).u64("sown_lw_kept_on", KEPT_ON.load(Relaxed));
}

/// Behind a ship that was put into a dock (session/own_snap/docks_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown dock_kept_on() = super::count(&super::KEPT_ON)
    }
}
