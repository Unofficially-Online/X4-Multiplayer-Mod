//! A SHIP THAT IS TOLD ONCE MORE IN FLIGHT IS SET WHERE IT WOULD BE BY NOW. Its owner wrote it down some steps ago
//! (`again`, `mend`), and it has flown on since: set as it was told, it would jump back before everybody's eyes, by 93 m
//! at half of the ships of a fight when the record took ten steps. So in the record's step every PC lets X4 itself fly it
//! on from what was told: X4's own update of this one autopilot, once for each step the record took, with that step's
//! length and time; behind each the two banks change places, as they do at the head of a step, and what the bank says of
//! an arrival is told, as it is then. All PCs begin with the same, so it stays the same (`sown_cy_sum`).
//! WHY NOT ITS SPEED TIMES THE STEPS. MEASURED (s84-board2, 146 near ships of a fight): that is 14 m wrong at one ship in
//! ten after ten steps, and some 100 m at one that turns; and what flies by a curve takes its place from the curve
//! anyway.
//! WHICH SHIPS: in a sector that goes on, or that flies while all look at it (`flies`); nothing in one that stands. Only
//! those X4 flies in every step: a far one has its turn every twelfth step, for all of them, and stays as it was told; so
//! does one with a player at the helm, or without an autopilot.
//! SHIPS THAT FLY BY EACH OTHER, one behind another or out of another's way, are set in one step and flown on side by side
//! (`carry_all`): X4 works a ship out from where the others are. Set one by one, some steps apart, each would have flown
//! meanwhile by one that is not the same everywhere, and no number of rounds would make them equal.
//! WHAT IS AROUND IT BEGINS ANEW FIRST (`radars::crosses`, `anew`): what it gives way to, what its probe hit, a way around that
//! is ready. Each PC has its own of these, and flown on by them the ship came out otherwise in the step of the put itself.
//! MEASURED in test-meets-0512: 8de3f was put in five rounds and was otherwise in each of the five steps, only in what X4
//! works out of its way (nav, steer, solver), so the sector opened loud after 621 steps for that ship alone. So it flies the
//! steps without giving way to anybody, and looks around as after a crossing (`sown_cy_anew`, `sown_cy_gave`).
//! IT ENDS EARLY, on every PC alike, when the ship asks for another space: X4 does that at the head of the next step. And
//! after `MOST` steps. Such a ship is behind (`sown_cy_short`).
//! GOAL: on the PC that told it the ship is where it was before the record, on the others where the owner has it. How far
//! each ship was moved on this PC's screen: `sown_cy_moved` counts those by more than 5 m, `sown_cy_furthest` is in
//! centimetres.
//! THE PICTURE goes on from where it had the ship and comes to where it is now in about a second, on this PC alone: it asks
//! here, once a step, which ships were set (`shown`; presentation/render/render_display/glide.h).
//! Not covered: what the ship did between (shots, hits: they are told by themselves), the flight parameters and the rays
//! that X4 worked out on the way.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    component, linear_flight_control_model, navigation_agent, navigation_controller, pathing_manager,
    pathing_state, positional, steering_flight_control_model as steering,
};
use x4::{Address, Cell, Row, gate, image, lockstep, os};

use super::events::count as count_one;
use super::pieces::us_since;
use super::{anew, flies, kept, local, missed, owner_now, radars};
use crate::determinism::navigation::path_parallel::alone::{self, Pass};

/// The most steps a ship is flown on. MEASURED, how long records took in two games: 7 to 18 steps, and up to 23 in near19-shot; and
/// the first of the ships that are put together waits until the last one is told, 8 steps when nothing holds them up
/// (`again::EACH_STEP`).
const MOST: u64 = 36;
/// Nothing moves in a step that is shorter, in seconds: the game stands still.
const LEAST_STEP: f32 = 0.0001;
/// What X4 keeps twice of an autopilot, to be read and to be written, and exchanges at the head of a step: how the ship
/// flies, its place in a formation, and the space it is on its way into. Where the two are, and the bytes of one.
const TWICE: [(usize, usize); 3] = [
    (navigation_agent::STATE_BANKS, pathing_state::BANK_SIZE as usize),
    (navigation_agent::FORMATION_BANKS, 0x60),
    (navigation_agent::TRANSITIONS, 0x10),
];
/// Of a bank, what X4 writes in a ship's full update alone, and a turn tells of both: the rows behind its speeds. In the steps
/// between, each bank keeps its own, and one number of them goes on from what the same bank had.
pub(super) const BY_TURNS: Range<usize> = 0x60..0x90;
/// The same of the space it is on its way into, behind that one's key: how many spaces its way still leads through. A cheap
/// visit leaves it where it is, and it is not told once as the key is.
/// MEASURED in test-meets-0519: of 14 ships that were put at two meetings 9 were otherwise right before it, each in this number
/// alone, which was 0 on the PC that had held them. READING: one function of X4 reads it (0x6e1d40), and no
/// caller of that is known; so it is a look that minds.
pub(super) const SPACES: usize = 8;
/// Of an autopilot: a player is at the helm,
const PLAYERS: usize = 0xf79;
/// and it asks for another space, and waits for that.
pub(super) const ASKS: usize = 0xf7a;
/// What a bank says when it is on its way to no point: the seconds till it is there.
const NO_POINT: f64 = -0.9999;
/// Moved so far, in metres, a ship is seen to jump.
const JUMP: f32 = 5.0;
/// Moved less than this, in metres, it was where it is now: on the PC that told it, when all went well.
const SEEN: f32 = 0.01;
/// Ships the picture is told of in one step, at most: as many as it has room for.
const SHOWN: usize = 256;
/// What it is told of one: the object, its number in X4, and the step.
pub(super) type Shown = [u64; 3];
/// Ships that are flown on side by side, at most.
pub(super) const SHIPS_MAX: usize = 64;

/// Ships flown on, and the steps they were: the same on every PC.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// See `SHIPS`.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Ships that are behind all the same: the same on every PC.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// So often one of them came to a point or arrived somewhere on the way: the same on every PC.
static ARRIVED: AtomicU64 = AtomicU64::new(0);
/// One number made of where they all were then and how fast: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships that were more than `JUMP` from there on this PC,
static MOVED: AtomicU64 = AtomicU64::new(0);
/// and the furthest, in centimetres.
static FURTHEST: AtomicU64 = AtomicU64::new(0);
/// Ships whose surroundings began anew before they were flown on: the same on every PC.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Those of them that gave way to something here till then: this PC's own number.
static GAVE: AtomicU64 = AtomicU64::new(0);
/// The longest it took at once on this PC.
static US: AtomicU64 = AtomicU64::new(0);
/// Ships that were set since the picture asked, on the frame thread, which draws it, too,
static SHOWS: [Cell<Shown>; SHOWN] = [const { Cell::new([0; 3]) }; SHOWN];
/// and how many.
static SHOWS_COUNT: Cell<usize> = Cell::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SHIPS, &STEPS, &SHORT, &ARRIVED, &SUM, &MOVED, &FURTHEST, &ANEW, &GAVE, &US]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    SHOWS_COUNT.set(0);
}

/// Where a ship is: the space and the thing its place is counted from, and the place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    /// See there.
    from: [u64; 2],
    /// See there.
    at: [f32; 3],
}

impl Place {
    /// What `bank` says.
    pub(super) fn of(bank: Address) -> Self {
        let from = [0, 8].map(|at| bank.offset(pathing_state::REFERENCES + at).load_plain::<u64>());
        let at = [0, 4, 8].map(|at| bank.offset(pathing_state::TRANSFORM + at).load_plain::<f32>());
        Self { from, at }
    }

    /// The metres between the two; None: they are counted from other things.
    pub(super) fn to(self, other: Self) -> Option<f32> {
        let square = |(a, b): (f32, f32)| (a - b) * (a - b);
        let far = || self.at.into_iter().zip(other.at).map(square).sum::<f32>();
        (self.from == other.from).then(|| x4::math::sqrtf(far()))
    }
}

/// A ship that was set as its owner wrote it down, and is flown on.
#[derive(Clone, Copy)]
pub(super) struct Carried {
    /// The live ship,
    pub(super) ship: Address,
    /// its key,
    pub(super) key: u64,
    /// the step after which it was written,
    pub(super) told: u64,
    /// and where this PC had it.
    pub(super) was: Option<Place>,
}

/// One of those that are flown on side by side.
#[derive(Clone, Copy)]
pub(super) struct Flyer {
    /// Its autopilot,
    pub(super) agent: Address,
    /// the bank of that that is read,
    pub(super) bank: Address,
    /// the steps it has to go,
    pub(super) steps: u64,
    /// and those it did.
    pub(super) done: u64,
    /// It flew in the step at work.
    pub(super) flew: bool,
    /// It flies no further once it asks for another space.
    pub(super) waits: bool,
}

impl Flyer {
    /// One that has `steps` to go.
    pub(super) const fn new([agent, bank]: [Address; 2], steps: u64) -> Self {
        Self { agent, bank, steps, done: 0, flew: false, waits: true }
    }

    /// The same, but it flies through all its steps, as in X4's passes.
    pub(super) const fn through(self) -> Self {
        Self { waits: false, ..self }
    }
}

/// Room for them, and for what else is known of each.
static FLYERS: [Cell<Flyer>; SHIPS_MAX] = [const { Cell::new(Flyer::new([Address::NULL; 2], 0)) }; SHIPS_MAX];
/// See `FLYERS`.
static CARRIED: [Cell<Option<(Carried, Pilot)>>; SHIPS_MAX] = [const { Cell::new(None) }; SHIPS_MAX];

/// An autopilot.
#[derive(Clone, Copy)]
pub(super) struct Pilot {
    /// The Agent,
    pub(super) agent: Address,
    /// what shows the ship where it has it,
    controller: Address,
    /// and which of its two banks is read.
    read: usize,
}

impl Pilot {
    /// The live `ship`'s; None: it has none, or a far one, or a player is at the helm.
    pub(super) fn of(ship: Address) -> Option<Self> {
        Self::any(ship).filter(|&(_, is_far)| !is_far).map(|(own, _)| own)
    }

    /// The live `ship`'s, and whether it is a far one's, which X4 works out in one step of twelve. X4 goes by the flight model
    /// there, too, when it deals the ships into its lists. None: it has none, or a player is at the helm.
    pub(super) fn any(ship: Address) -> Option<(Self, bool)> {
        let index = pathing_manager::global::STATE_BUFFER_INDEX_READ.rva;
        let [own, far] =
            [navigation_controller::global::VTABLE.rva, linear_flight_control_model::global::VTABLE.rva];
        if ![index, own, far].into_iter().all(image::mapped) {
            return None;
        }
        let [own, far] = [own, far].map(image::address);
        let read = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
        let controller =
            read(ship.offset(positional::MOVEMENT_CONTROLLER)).filter(|&at| read(at) == Some(own))?;
        let agent = read(controller.offset(navigation_controller::AGENT))
            .filter(|at| read(at.offset(navigation_agent::COMPONENT)) == Some(ship))?;
        let is_far = read(agent.offset(navigation_agent::FLIGHT_MODEL)).and_then(read)? == far;
        let is_players = agent.offset(PLAYERS).load_plain::<u8>() != 0;
        let read = (image::address(index).load_plain::<u32>() & 1) as usize;
        (!is_players).then_some((Self { agent, controller, read }, is_far))
    }

    /// The bank that is read: how the ship flies now.
    pub(super) fn bank(&self) -> Address {
        bank(self.agent, self.read)
    }

    /// Both banks say what the ship's last full update said, `ago` steps ago; whether one said otherwise. The pass of the last
    /// step wrote the bank that is read, the one before it the other, and so on.
    pub(super) fn evens(&self, ago: u64) -> bool {
        evens(self.agent, if ago.is_multiple_of(2) { self.read } else { 1 - self.read })
    }

    /// X4 can be asked where the ship is, and its controller hears nothing new of the bank by that; for `hears`, what it had
    /// heard last. X4 asks for that itself whether this is the bank it heard.
    pub(super) fn hushed(&self) -> u32 {
        let heard = self.controller.offset(navigation_controller::REFRESHED_BANK);
        let last = heard.load_plain::<u32>();
        heard.store_plain::<u32>(self.read as u32);
        last
    }

    /// The controller hears again, as it did before `hushed` gave this for it.
    pub(super) fn hears(&self, last: u32) {
        self.controller.offset(navigation_controller::REFRESHED_BANK).store_plain::<u32>(last);
    }

    /// X4's controller hears what the bank says of a new space, a point ahead and an arrival, and tells the ship, as it
    /// does once in each step. Only inside `alone::as_steps`, or our hold of what menus ask for keeps it back.
    pub(super) fn tells(&self) {
        let bank = navigation_controller::proposed::REFRESHED_BANK_NONE;
        self.controller.offset(navigation_controller::REFRESHED_BANK).store_plain::<u32>(bank);
        self.controller.offset(navigation_controller::proposed::REFRESHED_TIME).store_plain::<f64>(0.0);
        navigation_controller::function::REFRESH_FROM_PATHING_STATE.as_c_fn::<extern "C" fn(Address)>()(
            self.controller,
        );
    }
}

/// Bank `which` of how the ship of `agent` flies.
fn bank(agent: Address, which: usize) -> Address {
    agent.offset(navigation_agent::STATE_BANKS + which * pathing_state::BANK_SIZE as usize)
}

/// On this PC, before what was told of the live `ship` is written: where it is. None: it is none that is flown on.
pub(super) fn stands(ship: Address) -> Option<Place> {
    goes_on(ship).then(|| Pilot::of(ship))?.map(|pilot| Place::of(pilot.bank()))
}

/// The live `ship` lies in a sector whose ships fly on every PC.
fn goes_on(ship: Address) -> bool {
    let sector = local::sector_key(ship.value());
    owner_now(sector) == 0 || flies::is_so(sector)
}

/// Every PC in the record's step: this ship is what its owner wrote down some steps ago, and is flown on to this step.
pub(super) fn carry(own: Carried) {
    carry_all([own].into_iter());
}

/// The same for `all` of them, which were set in this step: side by side.
pub(super) fn carry_all(all: impl Iterator<Item = Carried>) {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if manager.is_null() {
        return;
    }
    let from = os::performance_counter();
    let step = manager.offset(pathing_manager::PASS_DT).load_plain::<f32>();
    let now = manager.offset(pathing_manager::PASS_TIME).load_plain::<f64>();
    let late = |own: &Carried| gate::tick().saturating_sub(own.told);
    let mut count = 0;
    let flown = all.filter_map(|own| Some((own, goes_on(own.ship).then(|| Pilot::of(own.ship))??)));
    for (own, pilot) in flown.take(SHIPS_MAX) {
        let steps = if step.abs() < LEAST_STEP { 0 } else { late(&own).min(MOST) };
        FLYERS[count].set(Flyer::new([pilot.agent, pilot.bank()], steps));
        CARRIED[count].set(Some((own, pilot)));
        count += 1;
    }
    let (flyers, carried) = (&FLYERS[..count], &CARRIED[..count]);
    let each = || {
        carried.iter().zip(flyers).filter(|(_, one)| one.get().steps != 0).filter_map(|(own, _)| own.get())
    };
    for (own, pilot) in each() {
        count_one(&ANEW);
        GAVE.fetch_add(gives_way(pilot.agent).into(), Relaxed);
        radars::crosses(own.ship);
        anew::is_blind(pilot.agent);
    }
    // What that step had, as long as it is known.
    let pass = |left: u64| {
        let tick = gate::tick();
        let time = left as f64 * -f64::from(step) + now;
        let guess = || Pass { number: tick, turn: tick, every: 0, dt: step, time };
        missed::pass_of(tick.saturating_sub(left)).unwrap_or_else(guess)
    };
    let update = |at: usize, left| alone::update(manager, flyers[at].get().agent, pass(left), true).is_some();
    let tells = |at: usize| {
        count_one(&ARRIVED);
        if let Some((_, pilot)) = carried[at].get() {
            pilot.tells();
        }
    };
    alone::as_steps(|| flown_together(flyers, update, tells));
    each().for_each(|(_, pilot)| anew::sees_again(pilot.agent));
    for (own, pilot, done) in carried
        .iter()
        .zip(flyers)
        .filter_map(|(own, one)| own.get().map(|(own, pilot)| (own, pilot, one.get().done)))
    {
        count_one(&SHIPS);
        STEPS.fetch_add(done, Relaxed);
        SHORT.fetch_add((done < late(&own)).into(), Relaxed);
        SUM.store(sum(SUM.load(Relaxed), gate::tick(), kept::sum_of(own.key, pilot.bank())), Relaxed);
        if let Some(far) = own.was.and_then(|was| was.to(Place::of(pilot.bank()))) {
            if far > SEEN {
                shows(own.ship);
            }
            MOVED.fetch_add((far > JUMP).into(), Relaxed);
            FURTHEST.fetch_max((far * 100.0) as u64, Relaxed);
        }
    }
    US.fetch_max(us_since(from), Relaxed);
}

/// The ship of `agent` is steered by X4's model for that and gives way to something: that list has an entry.
fn gives_way(agent: Address) -> bool {
    let read = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let steers = Some(image::address(steering::global::VTABLE.rva));
    read(agent.offset(navigation_agent::FLIGHT_MODEL)).filter(|&model| read(model) == steers).is_some_and(
        |model| {
            let [from, to] =
                [steering::OBSTACLES, steering::OBSTACLES_END].map(|at| model.offset(at).read::<usize>());
            from != to
        },
    )
}

/// The live `ship` was set in this step, and the picture hears of it. What there is no room for jumps in it.
pub(super) fn shows(ship: Address) {
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let count = SHOWS_COUNT.get();
    if let Some(to) = SHOWS.get(count) {
        to.set([ship.value() as u64, runtime, gate::tick()]);
        SHOWS_COUNT.set(count + 1);
    }
}

/// The picture asks, once a step: the ships that were set since it did into `out`, one behind the other. How many.
fn shown(out: &mut [u64]) -> usize {
    let count = SHOWS_COUNT.get();
    SHOWS_COUNT.set(0);
    put(&SHOWS[..count], out)
}

/// See `shown`: `ships` into `out`, as many as it has room for.
pub(super) fn put(ships: &[Cell<Shown>], out: &mut [u64]) -> usize {
    let mut put = 0;
    for (ship, to) in ships.iter().zip(out.chunks_exact_mut(size_of::<Shown>() / size_of::<u64>())) {
        to.copy_from_slice(&ship.get());
        put += 1;
    }
    put
}

/// These autopilots are flown on, each by its steps; the last one is the same for all. In each step first all of them
/// fly, by `update`, which gets the place among them and how many steps come behind this one, and says whether it
/// could; then the banks of all are turned over; then `tells` hears of each whose bank has something to say. So nothing
/// depends on their order: X4 works a ship out from the banks that are read. One that could not, or asks for another
/// space and `waits`, stays behind.
pub(super) fn flown_together(
    flyers: &[Cell<Flyer>],
    mut update: impl FnMut(usize, u64) -> bool,
    mut tells: impl FnMut(usize),
) {
    let most = flyers.iter().map(|one| one.get().steps).max().unwrap_or(0);
    for left in (0..most).rev() {
        for (at, own) in flyers.iter().enumerate() {
            let mut one = own.get();
            let is_due = one.done + left + 1 == one.steps;
            let is_held = one.waits && one.agent.offset(ASKS).load_plain::<u8>() != 0;
            one.flew = is_due && !is_held && update(at, left);
            one.done += u64::from(one.flew);
            own.set(one);
        }
        let flew = || flyers.iter().map(Cell::get).enumerate().filter(|(_, one)| one.flew);
        flew().for_each(|(_, one)| turn_over(one.agent));
        flew().filter(|(_, one)| has_to_say(one.agent, one.bank)).for_each(|(at, _)| tells(at));
    }
}

/// A pass leaves the ship of `agent` where it is: what is read stands in both banks behind it, whichever is read then.
/// But that it came into another space was told, and is told once; and what its last full update alone wrote (`of_full`) changes
/// places as the banks do, for the one that is not read has other ones, and the ship goes on from both.
pub(super) fn stays(agent: Address) {
    let read = (image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva).load_plain::<u32>() & 1)
        as usize;
    stays_in(agent, read);
}

/// See `stays`: bank `read` is the one that is read.
pub(super) fn stays_in(agent: Address, read: usize) {
    for [from, to] in of_full(agent, read) {
        let [own, other] = [from, to].map(|at| at.load_plain::<u64>());
        from.store_plain::<u64>(other);
        to.store_plain::<u64>(own);
    }
    for (at, bytes) in TWICE {
        let [from, to] = [read, 1 - read].map(|which| agent.offset(at + which * bytes));
        for word in (0..bytes).step_by(8).filter(|&word| !is_of_full(at, word)) {
            let is_said = at == navigation_agent::TRANSITIONS;
            let own = if is_said { 0 } else { from.offset(word).load_plain::<u64>() };
            to.offset(word).store_plain::<u64>(own);
        }
    }
}

/// X4 writes this word of what it keeps twice `at` in a ship's full update alone.
fn is_of_full(at: usize, word: usize) -> bool {
    at == navigation_agent::STATE_BANKS && BY_TURNS.contains(&word)
        || at == navigation_agent::TRANSITIONS && word == SPACES
}

/// Where `agent` has each word that X4 writes in a full update alone: in bank `which`, and in the other one.
fn of_full(agent: Address, which: usize) -> impl Iterator<Item = [Address; 2]> {
    TWICE.into_iter().flat_map(move |(at, bytes)| {
        let words = (0..bytes).step_by(size_of::<u64>()).filter(move |&word| is_of_full(at, word));
        words.map(move |word| [which, 1 - which].map(|which| agent.offset(at + which * bytes + word)))
    })
}

/// The other bank of `agent` says of the ship's last full update what bank `which` does; whether it said otherwise.
pub(super) fn evens(agent: Address, which: usize) -> bool {
    let mut other = false;
    for [from, to] in of_full(agent, which) {
        let own = from.load_plain::<u64>();
        other |= to.load_plain::<u64>() != own;
        to.store_plain::<u64>(own);
    }
    other
}

/// What was written last is read from now on, as behind a pass.
fn turn_over(agent: Address) {
    for (at, bytes) in TWICE {
        for word in (0..bytes).step_by(8) {
            let both = [at + word, at + bytes + word].map(|at| agent.offset(at));
            let [a, b] = both.map(|at| at.load_plain::<u64>());
            both[0].store_plain::<u64>(b);
            both[1].store_plain::<u64>(a);
        }
    }
}

/// `bank`, the one of `agent` that is read, says something the ship has not heard: the space it changed into, a point it
/// comes to, or that it arrived.
fn has_to_say(agent: Address, bank: Address) -> bool {
    let which = usize::from(bank != agent.offset(navigation_agent::STATE_BANKS));
    let changed = agent.offset(navigation_agent::TRANSITIONS + which * 0x10).load_plain::<u64>() != 0;
    let comes = bank.offset(pathing_state::APPROACHING_WAYPOINT_TIME).load_plain::<f64>() > NO_POINT;
    let [arrived, heard] = [pathing_state::ARRIVED, pathing_state::NOTIFIED.offset]
        .map(|at| bank.offset(at).load_plain::<u8>() != 0);
    changed || comes || arrived && !heard
}

/// `before` with one ship more that was flown on in step `tick` and is `mark` then.
pub(super) const fn sum(before: u64, tick: u64, mark: u64) -> u64 {
    lockstep::mix(lockstep::mix(before ^ tick) ^ mark)
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cy_ships", SHIPS.load(Relaxed));
    row.u64("sown_cy_steps", STEPS.load(Relaxed));
    row.u64("sown_cy_short", SHORT.load(Relaxed));
    row.u64("sown_cy_arrived", ARRIVED.load(Relaxed));
    row.hex64("sown_cy_sum", SUM.load(Relaxed));
    row.u64("sown_cy_moved", MOVED.load(Relaxed));
    row.u64("sown_cy_furthest", FURTHEST.load(Relaxed));
    row.u64("sown_cy_us", US.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn anew_fields(row: &mut Row<'_>) {
    row.u64("sown_cy_anew", ANEW.load(Relaxed));
    row.u64("sown_cy_gave", GAVE.load(Relaxed));
}

/// What the picture asks (presentation/render/render_display/glide.h): `room` ships of three numbers each.
mod to_c {
    use x4::c::slice_mut;

    x4::c_api_function! {
        [] x4sown set_anew(out: *mut u64, room: u32) -> u32 =
            super::shown(slice_mut(out, room as usize * 3)) as u32
    }
}
