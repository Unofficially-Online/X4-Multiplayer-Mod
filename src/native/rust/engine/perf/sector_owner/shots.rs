//! SHOTS, HITS AND DAMAGE WHERE A PLACE HAS AN OWNER. (The guns themselves: `banks`. Missiles: `missiles`.)
//! A hit on a player's ship is taken from X4 on every PC. It counts when that player's PC has told it, some steps later, and
//! every PC has found the shot by its name: its step, its gun and a count (determinism/physics/hit_claims). Where one PC
//! works a place out no other has the shot. So in the Move of such a sector X4's own hit counts at once, on the owner's PC
//! and, while the sector flies, on every PC (`flies`); a claim for a shot that lies in one is answered as if nobody had the
//! shot, for that is what the others answer. Why: a claim takes 5 to 9 steps, and the shot may be gone by then. MEASURED
//! with each PC working out its own player's surroundings (dynamic loading): 891 of 959 hits told on player 1's ship counted
//! on that player's PC, 44 on the other. What it loses: hits that were under way when the place got its owner.
//!
//! WHAT IS IN THE AIR WHEN A SECTOR IS HANDED OVER is on its owner's PC alone, for no turn tells it. It would fly on when
//! the sector goes on, and hit on that PC only: at the first look along the whole way of the steps the sector stood, for X4
//! looks along the way since its last look (READING, 0xd4f240). So in the step of the hand-over, on every PC, such a shot
//! has met what it will meet: X4 looks no more, and it ends by its own clock. It is seen until then. X4 has a shot in no
//! list of its sector, so the step only notes the sector and the moment, and a shot asks when it moves next (`moves`).
//! MEASURED in 15 games of kits 0514 to 0557b: looked for among the sector's objects not one was ever found
//! (`sown_sh_over` 0), and in oneway-owned-0557b 28 shots of a station's guns were on one PC alone, 50 on the other, in the
//! first step behind an opening. What the guns shoot
//! while the sector flies is on every PC and counts, if its ship was the same everywhere when it shot. One that is found
//! otherwise and put right has shots in the air that are otherwise still. So the shots in the air are over in every step in
//! which a look at a flying sector begins, too (`equal`): what they hit before stands in hull and shields, which the look
//! reads, and behind it all shots are those of ships it found equal. Missiles: `missiles::ended`.
//! THE SHOTS OF A SHIP A PLAYER IS IN FLY ON THROUGH THE LATER LOOKS (`Guns`). At the hand-over they are over like all others,
//! and at the first look: until then they were on one PC alone. From there on every PC works that ship out, and each look reads
//! it with its guns; so its shots are the same everywhere unless it was found otherwise, and then they are over in the step it
//! is put. Else nothing a player shoots while somebody comes to them would hit: a shot takes 30 to 47 steps to its hit in
//! the middle (MEASURED, five games of 0.30's tests), and the looks are 25 to 40 apart. `sown_sh_guns`: guns noted for that,
//! `sown_sh_spared`: moves of their shots that would have been over. NOT PLAYED. Not covered: a turret that was
//! otherwise and is not any more when the look comes; and the few shots in the air at the hand-over itself.
//! `sown_sh_players`: shots of such guns that were over all the same, each PC's own number.
//! A shot knows its gun by the address, and X4 gives a dead one's address away. So each look first forgets the guns that
//! are not there any more; a shot asks only behind a look, so no other gun is ever taken for one of a player. X4 finds a
//! dead gun as long as anybody holds it, and who does is each PC's own: one that is dead and off the world is gone (`stands`).
//! THE GUNS OF A PLAYER WHOSE PLACE HAS AN OWNER (rule `near`) aim, load and shoot on that PC alone. The PCs compare the players'
//! guns in every step (players/slots/pilot_fire, `PFIRE_1`); those are left out there, on every PC in the same steps
//! (`guns_compared`). MEASURED in near90-first: the first thing of that game that was unlike, in the very step in which player
//! 2's place went to their own PC, and nothing of the world was. What such guns do is in what the owner tells.
//! `X4MP_SECTOR_SHOTS=0`: a shot flies on as before, for a counter-proof. The same on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component_lifecycle::proposed::DEAD;
use x4::data::{bullet, component};
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::ahead::now;
use super::events::count;
use super::{attention, equal, forts, leave, list_missiles, local, missiles, plan};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_SHOTS";
/// Seconds until a shot that is over looks along its way: longer than any flies.
const NEVER: f64 = 1e6;
/// Sectors whose shots are over, at most. One more takes the place of the one that was longest ago.
const PLACES: usize = 64;
/// Guns of the players' ships, at most. A ship whose guns find no room has none of them noted, on every PC alike.
const GUNS: usize = 512;
/// So many steps behind its crossing a ship has just got away: a shot takes 30 to 47 to its hit.
const AWAY: u64 = 60;
/// A time before every shot, as bits.
const LONG_AGO: u64 = f64::NEG_INFINITY.to_bits();

/// The switch is on.
static ENDS: AtomicBool = AtomicBool::new(true);
/// Hand-overs in whose step this looked for shots,
static HANDED: AtomicU64 = AtomicU64::new(0);
/// and one number of which and when: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Looks at flying sectors in whose first step it did; in `SUM` as well, the same on every PC.
static LOOKED: AtomicU64 = AtomicU64::new(0);
/// Shots that were in the air then and moved since: each PC's own number.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Those of them that a gun noted for a player's ship shot: each PC's own number.
static PLAYERS_OVER: AtomicU64 = AtomicU64::new(0);
/// Where, and since when.
static MARKS: Marks = Marks::new();
/// Guns noted of the players' ships,
static NOTED: AtomicU64 = AtomicU64::new(0);
/// and moves of their shots that would have been over: both the same on every PC, or a shot is on one alone.
static SPARED: AtomicU64 = AtomicU64::new(0);
/// Steps in which a player's guns were not compared, one for each such player: the same on every PC.
static UNCOMPARED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ENDS.store(text.get(..length).and_then(plan::number) != Some(0), Relaxed);
    [&HANDED, &LOOKED, &SUM, &OVER, &PLAYERS_OVER, &NOTED, &SPARED, &UNCOMPARED]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    MARKS.forget();
}

/// The sectors whose shots are over, each with the game time up to which that is so. Written between the steps by the frame
/// thread alone, read by all that move shots.
pub(super) struct Marks {
    /// X4's address of a sector, 0: none; and the time, as bits.
    all: [(AtomicUsize, AtomicU64); PLACES],
    /// The latest of the times: a shot that began behind it has nothing to ask.
    latest: AtomicU64,
    /// The guns with a time of their own.
    guns: Guns,
}

/// A gun of a ship with a player in it: X4's addresses of it, 0: none, and of its sector, the time up to which its shots are
/// over there, as bits, and its runtime ID.
type Gun = [AtomicU64; 4];

/// The guns of the players' ships in sectors that fly.
struct Guns([Gun; GUNS]);

impl Guns {
    /// Of those in `sector` only the ones that `is_there` finds, by address and runtime ID, are known from now on.
    fn keep(&self, sector: usize, is_there: impl Fn(usize, u64) -> bool) {
        let is_gone = |own: &&Gun| {
            let [gun, place, _, runtime] = own.each_ref().map(|own| own.load(Relaxed));
            gun != 0 && place == sector as u64 && !is_there(gun as usize, runtime)
        };
        self.0.iter().filter(is_gone).for_each(|own| own[0].store(0, Relaxed));
    }

    /// The shots of these `guns` of one ship in `sector`, addresses and runtime IDs, are over up to `now`. False: there is no
    /// room for all of them.
    fn note(&self, sector: usize, guns: impl Iterator<Item = (usize, u64)> + Clone, now: f64) -> bool {
        let known = |gun: usize| self.0.iter().find(|own| own[0].load(Relaxed) == gun as u64);
        let free = || self.0.iter().filter(|own| own[0].load(Relaxed) == 0);
        if guns.clone().filter(|&(gun, _)| known(gun).is_none()).count() > free().count() {
            guns.filter_map(|(gun, _)| known(gun)).for_each(|own| own[0].store(0, Relaxed));
            return false;
        }
        for (gun, runtime) in guns {
            if let Some(own) = known(gun).or_else(|| free().next()) {
                own.iter()
                    .zip([gun as u64, sector as u64, now.to_bits(), runtime])
                    .for_each(|(to, own)| to.store(own, Relaxed));
            }
        }
        true
    }

    /// The time of its own the `gun` has in `sector`.
    fn since(&self, sector: usize, gun: usize) -> Option<f64> {
        let is_it = |own: &&Gun| own[0].load(Relaxed) == gun as u64 && own[1].load(Relaxed) == sector as u64;
        self.0.iter().find(is_it).filter(|_| gun != 0).map(|own| f64::from_bits(own[2].load(Relaxed)))
    }
}

/// What a shot hears that asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Says {
    /// It is new, or was told before, or nothing is over where it is.
    Nothing,
    /// It is over since then.
    Over(f64),
    /// The same, and a gun noted for a player's ship shot it.
    PlayersOver(f64),
    /// It would be, but a player shot it, and every PC has it.
    FliesOn,
}

impl Marks {
    /// None yet.
    pub(super) const fn new() -> Self {
        Self {
            all: [const { (AtomicUsize::new(0), AtomicU64::new(LONG_AGO)) }; PLACES],
            latest: AtomicU64::new(LONG_AGO),
            guns: Guns([const { [const { AtomicU64::new(0) }; 4] }; GUNS]),
        }
    }

    /// Another session begins.
    fn forget(&self) {
        for (sector, until) in &self.all {
            sector.store(0, Relaxed);
            until.store(LONG_AGO, Relaxed);
        }
        self.latest.store(LONG_AGO, Relaxed);
        self.guns.0.iter().for_each(|own| own[0].store(0, Relaxed));
    }

    /// The shots of no gun in `sector` have a time of their own any more.
    pub(super) fn begins(&self, sector: usize) {
        self.keep_guns(sector, |_, _| false);
    }

    /// Of the guns in `sector` only those that `is_there` finds, by address and runtime ID, keep a time of their own.
    pub(super) fn keep_guns(&self, sector: usize, is_there: impl Fn(usize, u64) -> bool) {
        self.guns.keep(sector, is_there);
    }

    /// What these `guns` of one ship in `sector`, addresses and runtime IDs, shot up to `now` is over. What they shoot from
    /// then on is over when this says so again, not when all else there is. False: there is no room, and theirs is over like
    /// all else.
    pub(super) fn note_guns(
        &self,
        sector: usize,
        guns: impl Iterator<Item = (usize, u64)> + Clone,
        now: f64,
    ) -> bool {
        self.up_to(now);
        self.guns.note(sector, guns, now)
    }

    /// The latest time of all notes only rises: a shot that began behind it asks for no sector (`asked`).
    fn up_to(&self, now: f64) {
        let latest = f64::from_bits(self.latest.load(Relaxed));
        self.latest.store(latest.max(now).to_bits(), Relaxed);
    }

    /// What was shot in `sector` up to `now` is over.
    pub(super) fn note(&self, sector: usize, now: f64) {
        let since = |own: &&(AtomicUsize, AtomicU64)| f64::from_bits(own.1.load(Relaxed));
        let known = self.all.iter().find(|own| own.0.load(Relaxed) == sector);
        let oldest = || self.all.iter().min_by(|a, b| since(a).total_cmp(&since(b)));
        if let Some(own) = known.or_else(oldest) {
            own.0.store(sector, Relaxed);
            own.1.store(now.to_bits(), Relaxed);
        }
        self.up_to(now);
    }

    /// What the shot at `own`, in the sector `sector_of` finds, hears.
    pub(super) fn says(&self, own: Address, sector_of: impl FnOnce() -> Option<usize>) -> Says {
        self.asked(own, sector_of).unwrap_or(Says::Nothing)
    }

    /// See `says`; None: nothing.
    fn asked(&self, own: Address, sector_of: impl FnOnce() -> Option<usize>) -> Option<Says> {
        let time = |at: usize| own.offset(at).load_plain::<f64>();
        let began = time(bullet::START_TIME);
        let asks = began <= f64::from_bits(self.latest.load(Relaxed));
        if !asks || time(bullet::NEXT_TEST_TIME) - began > NEVER / 2.0 {
            return None;
        }
        let sector = sector_of().filter(|&sector| sector != 0)?;
        let mark = self.all.iter().find(|own| own.0.load(Relaxed) == sector)?;
        let is_over = |until: &f64| began <= *until;
        let until = Some(f64::from_bits(mark.1.load(Relaxed))).filter(is_over)?;
        let gun = own.offset(bullet::SOURCE_WEAPON).load_plain::<usize>();
        let Some(since) = self.guns.since(sector, gun) else { return Some(Says::Over(until)) };
        Some(Some(since).filter(is_over).map_or(Says::FliesOn, Says::PlayersOver))
    }
}

/// Any thread: the shot at `own` is about to move. Its times are the same on every PC that has it.
pub(crate) fn moves(own: Address) {
    match MARKS.says(own, || local::sector_of(own.value()).map(Address::value)) {
        Says::Nothing => {}
        Says::FliesOn => count(&SPARED),
        Says::Over(since) => {
            end(own, since);
            count(&OVER);
        }
        Says::PlayersOver(since) => {
            end(own, since);
            count(&OVER);
            count(&PLAYERS_OVER);
        }
    }
}

/// The shot at `own` looks along its way no more, and hurts nothing around it.
pub(super) fn end(own: Address, now: f64) {
    own.offset(bullet::NEXT_TEST_TIME).store_plain::<f64>(now + NEVER);
    own.offset(bullet::LAST_DAMAGE_TIME).store_plain::<f64>(now + NEVER);
}

/// Every PC, in the step `tick` in which the sector `key` is handed over and did not fly before.
pub(super) fn handed(key: u64, tick: u64) {
    over(&HANDED, key, tick);
    players_begin(key);
}

/// Every PC, in the step the sector `key` is handed over and in that of its first look: what the players there shoot from now
/// on is over when their ship is put (`put`), not with each look.
fn players_begin(key: u64) {
    let Some((sector, now)) = leave::here(key).zip(now()).filter(|_| ENDS.load(Relaxed)) else { return };
    MARKS.begins(sector.value());
    let is_there = |ship: &Address| local::sector_of(ship.value()) == Some(sector);
    equal::with_players().filter(is_there).for_each(|ship| notes(sector, ship, now));
}

/// Every PC, in the step the ship with the key `ship` is put in a sector that flies (`again`): what it shot before is over.
pub(super) fn put(ship: u64) {
    let is_one = ENDS.load(Relaxed) && equal::is_a_players(ship);
    let Some((own, now)) = leave::here(ship).zip(now()).filter(|_| is_one) else { return };
    if let Some(sector) = local::sector_of(own.value()) {
        notes(sector, own, now);
    }
}

/// Where X4 has the object with this runtime ID.
fn found(runtime: u64) -> Option<Address> {
    registry::find_kept_too(runtime).map(Address::of)
}

/// The `gun` is still the one X4 has `found` under its runtime ID, and not dead without a parent. X4 makes a killed object
/// that in one go, in the same step on every PC; whether it still finds it then depends on who holds it, which is not the same.
pub(super) fn stands(gun: usize, found: Option<Address>) -> bool {
    let is_gone = |own: &Address| {
        let is_dead = own.offset(component::LIFECYCLE).load_plain::<u8>() == DEAD as u8;
        is_dead && own.offset(component::PARENT.offset).load_plain::<usize>() == 0
    };
    found.filter(|own| own.value() == gun).is_some_and(|own| !is_gone(&own))
}

/// The guns of `ship` in `sector` are noted.
fn notes(sector: Address, ship: Address, now: f64) {
    let guns = forts::guns_of(ship).unwrap_or(&[]).iter().skip(1); // the first one is the ship
    let guns = guns.filter_map(|&own| Some((found(own)?.value(), own)));
    if MARKS.note_guns(sector.value(), guns.clone(), now) {
        NOTED.fetch_add(guns.count() as u64, Relaxed);
    }
}

/// Every PC, in the step `tick` in which a look at the sector `key` with the `objects` begins, which flies. `is_anew`: a ship
/// there was put right just before, or it is the first one (`is_first`).
pub(super) fn looked(key: u64, tick: u64, objects: &[Cell<u64>], is_anew: bool, is_first: bool) {
    over(&LOOKED, key, tick);
    if is_first {
        players_begin(key);
    }
    if is_anew && ENDS.load(Relaxed) {
        missiles::ended(objects);
    }
    list_missiles::go(objects);
}

/// Every PC, in the step `tick` in which the sector `key` opens though its looks left a station out whose guns are set there
/// (`forts`): what these shot since the last look is on one PC alone. Counted as a look.
pub(super) fn opened(key: u64, tick: u64) {
    over(&LOOKED, key, tick);
}

/// The shots in the air in the sector `key` are over from step `tick` on; `why` counts it.
fn over(why: &AtomicU64, key: u64, tick: u64) {
    let Some(now) = now().filter(|_| ENDS.load(Relaxed)) else { return };
    count(why);
    SUM.store(sum(SUM.load(Relaxed), key, tick), Relaxed);
    if let Some(sector) = leave::here(key) {
        MARKS.keep_guns(sector.value(), |gun, runtime| stands(gun, found(runtime)));
        MARKS.note(sector.value(), now);
    }
}

/// `before` with one hand-over more: of the sector `key`, in step `tick`.
pub(super) const fn sum(before: u64, key: u64, tick: u64) -> u64 {
    before.wrapping_add(lockstep::mix(lockstep::mix(key) ^ tick))
}

/// Every PC works out the guns of a player's ship at `ship`, so they must be alike in this step. The same on every PC.
pub(crate) fn guns_compared(ship: Address) -> bool {
    !super::has_owner(ship)
}

/// In the step's receipt a player's guns are left out.
pub(crate) fn guns_left_out() {
    count(&UNCOMPARED);
}

/// The part of the `PERF_FRESH` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_sh_uncompared", UNCOMPARED.load(Relaxed));
    row.u64("sown_sh_guns", NOTED.load(Relaxed)).u64("sown_sh_spared", SPARED.load(Relaxed));
}

/// The part of the `PERF_LAST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_sh_handed", HANDED.load(Relaxed));
    row.u64("sown_sh_looked", LOOKED.load(Relaxed));
    row.hex64("sown_sh_sum", SUM.load(Relaxed));
    row.u64("sown_sh_over", OVER.load(Relaxed)).u64("sown_sh_players", PLAYERS_OVER.load(Relaxed));
}

/// The thing at `object`, which a shot out of a sector with an owner met where every PC works things out, has just got away: it is
/// on a super highway, or it is a ship that crossed a border in the last steps, or a part of one.
fn has_fled(object: usize) -> bool {
    let since = gate::tick().saturating_sub(AWAY);
    let has_crossed = |own: Address| {
        let runtime = own.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        leave::key_by_all(runtime).is_some_and(|key| leave::crossed_since(key, since))
    };
    local::sector_of(object).is_none() || attention::chain(Address::new(object)).any(has_crossed)
}

/// What the hits on players ask (determinism/physics/hit_native/own_place.h).
mod to_c {
    use super::{Address, local, registry};

    x4::c_api_function! { [] x4sown moves_now() -> i32 = i32::from(local::moving() != 0) }
    x4::c_api_function! { [] x4sown object_owned(object: usize) -> i32 = i32::from(local::owned(object)) }
    x4::c_api_function! { [] x4sown object_fled(object: usize) -> i32 = i32::from(super::has_fled(object)) }
    x4::c_api_function! {
        [] x4sown runtime_owned(runtime: u64) -> i32 =
            i32::from(registry::find(runtime).is_some_and(|ship| local::owned(Address::of(ship).value())))
    }
}
