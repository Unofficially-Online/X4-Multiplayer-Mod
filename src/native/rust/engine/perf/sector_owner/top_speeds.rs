//! HOW FAST A SHIP CAN GO AND TURN, for the scripts that run on every PC: `maxspeed`, `maxyawspeed`, `maxpitchspeed` and
//! `maxrollspeed`. X4 answers them from what the ship's autopilot flies by (0x6dd090), and there a ship that boosts or travels has
//! the speed of its boost or its travel drive (0x7d5cf0, READING). In a sector one PC works out only that PC knows when it
//! does. MEASURED: words-0506-near asked every ship of both PCs, and of 3,792 times these four were unlike 96, 21, 22 and 22
//! times; in line-late-0533, step 11,311, the patrol service of a faction heard two top speeds of the ship it sent out.
//! WHAT CAME OF IT THERE: nothing. The order it gave (ProtectShip) keeps a distance worked out of the speed, each PC another one,
//! and at the ship's next crossing all got the owner's (`orders`; MEASURED at 12,641, one sum on both). But a story may go by
//! the answer: story_research_welfare_1 asks whether a ship is fast enough for a race, on every PC, and writes yes or no
//! into the mission all share (READING).
//! So a script at work that other PCs run too gets what the ship can do WITHOUT BOOST AND TRAVEL, on the owner's PC as well: X4's
//! own function works it out of the engines that still run, what is built into them, and what the ship tows. All that is told.
//! It says how fast the ship turns in the best of hands; X4 then lets a pilot who knows less turn it slower (0x45d380), and so
//! does `Hands`: who has the post and what they can do is told, too. Without that these three were otherwise than X4's for 85
//! of 100 ships, on every PC alike (MEASURED, words36-near), and a race seemed easier than it is.
//! The ship itself keeps what it flies by. A script's condition waits for the owner's word as any other does (`looks`), the
//! ship's own scripts hear X4, and in a sector of everybody's X4 answers.
//! WHAT IS OTHERWISE THAN IN X4: while a ship boosts or travels such a script would hear that speed there, and hears the usual one.
//! `sown_vm_asked` (so many times) and `sown_vm_sum` (made of every answer) are the same on every PC; `sown_vm_own` is each PC's
//! own: so many times its X4 would have said something else, `sown_vm_turns` of these for how fast a ship turns. Both have to
//! stay far below `sown_vm_asked`: near it, what is worked out here is not what X4 says.
//! WHICH ENGINES WORK GOES BY THE HULL THAT WAS TOLD OF THEM (`hurt`), on the owner's PC as well, and an event brings that of the
//! engine it names. An engine breaks on its owner's PC, and until a turn tells it the others' copy of the ship has all of them.
//! MEASURED (volley438b-0595v-touch0, row 515): in step 1,404 both PCs heard that an engine of player 1's ship had gone below the hull
//! it needs, in a sector of PC 1. X4's script then asks whether the ship can still move (`sown_vm_sum` unlike at its second
//! question): on PC 1 it said that the engines fail and took no more hits for two seconds, on PC 2 it went on with each
//! hit, which takes a shared number every time, and the worlds parted in 1,410.
//! X4 goes by the hull an engine has, so while it is asked those on the other side of that limit here have the told one
//! (`as_told`). `sown_vm_engines`: how many that were, each PC's own, those of a sector that opens with them (`kept`). `X4MP_ENGINES_TOLD=0`, the same on every PC, for the red
//! game: X4 goes by what each PC has, as before.
//! Not covered: an engine that is switched off, or is gone; `travel.maxspeed` and `boost.maxspeed`, which X4 works out of the
//! usual speed and the engine alone (READING). Nor what a ship's speed at the moment
//! takes from its turning (0x6dba40), which only the owner's PC knows: such a script hears how fast it turns at rest. And a
//! pilot who has the post but is out of the ship counts here, and not in X4.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, destructible, engine_parameters, game_parameters, npc};
use x4::{Address, Row, guard, image, lockstep};

use super::events::count;
use super::{Decides, answers, attention, built, decides, hurt, leave, local, on_ropes, pilot, told, turns};

/// Where X4's configuration has the rows of what a pilot's skill does to a ship, the first and the end of them,
const PILOTING: usize = 0x168;
/// bytes of a row,
const ROW: usize = 0x50;
/// and in it, how the ship turns: `Hands`.
const TURNING: usize = 0x1c;
/// So many points of a skill are one row.
const POINTS: u8 = 3;

/// X4's type of a value that is a length or a speed, 32 bits,
const LENGTH: u32 = 5;
/// and of an angle or how fast one turns.
const ANGLE: u32 = 6;

/// Bytes of what X4 writes down of a ship's flight (9.00),
const ABLE: usize = 0x1a0;
/// and what of the ship itself it writes anew on the way, four numbers.
const OF_SHIP: usize = 0x3ac;

/// A word of scripts.
pub(super) struct Word {
    /// X4's number of the property,
    number: u32,
    /// where its answer stands in `Able`,
    at: usize,
    /// and the type of that.
    kind: u32,
}

/// All of them.
pub(super) const WORDS: [Word; 4] = [
    Word { number: 0x37c, at: 0x24, kind: LENGTH }, // maxspeed
    Word { number: 0x37f, at: 0x38, kind: ANGLE },  // maxyawspeed
    Word { number: 0x375, at: 0x3c, kind: ANGLE },  // maxpitchspeed
    Word { number: 0x379, at: 0x40, kind: ANGLE },  // maxrollspeed
];

/// What a ship can do, as X4 lays it out.
#[repr(C, align(16))]
pub(super) struct Able(pub(super) [u32; ABLE / size_of::<u32>()]);

/// (ship, where to, 1: without boost and travel, the time, 1: also with engines that are broken, 0: those the ship has). With the
/// third 1 X4 does not read the time.
type PrepareFn = extern "C" fn(Address, Address, u8, f64, u8, usize);

/// X4's number of the class of engines.
const ENGINE: i32 = 0x2b;
/// Engines of one ship at most.
const ENGINES: usize = 64;
/// See the head.
const SWITCH: &CStr = c"X4MP_ENGINES_TOLD";
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// See the head: `sown_vm_engines`.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);

/// Asked by scripts every PC runs: the same on every PC.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Made of every such answer: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those this PC's X4 says otherwise,
static OWN: AtomicU64 = AtomicU64::new(0);
/// and of these, how fast a ship turns.
static TURNS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM, &OWN, &TURNS, &OTHERWISE].iter().for_each(|own| own.store(0, Relaxed));
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
}

/// The property with X4's number `number` is one of `WORDS`.
pub(super) fn covers(number: u32) -> bool {
    WORDS.iter().any(|own| own.number == number)
}

/// X4's value for the word `number` of a ship that can do `able`; None: it is none of `WORDS`.
pub(super) fn value_in(able: &Able, number: u32) -> Option<[u64; 2]> {
    let word = WORDS.iter().find(|own| own.number == number)?;
    Some([word.kind.into(), able.0[word.at / size_of::<u32>()].into()])
}

/// What a pilot does to how fast a ship turns: `share` of it is left above the speed `most`; between `least` and that, less and
/// less; and nothing changes up to `least`.
#[derive(Clone, Copy)]
pub(super) struct Hands {
    pub(super) share: f32,
    pub(super) least: f32,
    pub(super) most: f32,
}

impl Hands {
    /// Those of whoever has the pilot's post of the live `ship`; None: nobody has, or X4 has no row for them.
    fn of(ship: Address) -> Option<Self> {
        let person = pilot::of(ship)?;
        person.component()?.is_class(class_id::proposed::ENTITY as i32).filter(|&is| is)?;
        let skill = person.offset(npc::SKILL_PACKED).load_plain::<u8>() >> 4;
        let configuration = image::address(game_parameters::global::INSTANCE.rva).read::<Address>()?;
        let [first, end] = configuration.offset(PILOTING).read::<[usize; 2]>()?;
        let row = first + usize::from(skill / POINTS) * ROW;
        let [share, least, most] = (first != 0 && row + ROW <= end)
            .then_some(row + TURNING)
            .and_then(|at| Address::new(at).read::<[f32; 3]>())?;
        Some(Self { share, least, most })
    }

    /// What is left of `speed`, to the bit what X4 works out (0x60d8c0).
    pub(super) fn turn(self, speed: f32) -> f32 {
        let Self { share, least, most } = self;
        if speed <= least {
            speed
        } else if most <= least || speed >= most {
            speed * share
        } else if (least - most).abs() < 0.0001 {
            speed * ((share + 1.0) * 0.5)
        } else {
            speed * ((speed - least) * (share - 1.0) / (most - least) + 1.0)
        }
    }
}

/// `ask` with the hull that was told for each of `engines` (where its hull stands, the told one, the one from which on it works)
/// that works by the one and not by the other. Behind it each has its own again. How many these were.
pub(super) fn as_told(engines: impl Iterator<Item = (Address, f64, f64)>, ask: impl FnOnce()) -> u64 {
    let mut own = [(Address::NULL, 0.0); ENGINES];
    let otherwise = engines.filter_map(|(hull, told, from)| {
        let here = hull.load_plain::<f64>();
        ((here >= from) != (told >= from)).then(|| {
            hull.store_plain::<f64>(told);
            (hull, here)
        })
    });
    let many = own.iter_mut().zip(otherwise).map(|(to, one)| *to = one).count();
    guard::finally(ask, || own[..many].iter().for_each(|&(hull, here)| hull.store_plain::<f64>(here)));
    many as u64
}

/// The engines of the live `ship` in a sector with an owner, for `as_told`.
fn engines(ship: Address) -> impl Iterator<Item = (Address, f64, f64)> {
    let is_engine = |own: &Address| own.component().and_then(|own| own.is_class(ENGINE)) == Some(true);
    let all = built::children(ship).filter(is_engine).take_while(|_| !IS_OFF.load(Relaxed));
    all.filter_map(|own| {
        let told = hurt::hull_for_all(own)?;
        Some((own.offset(destructible::HULL), told, hurt::works_from(own)))
    })
}

/// What the live `ship` in a sector with an owner can do without boost and travel. Nothing of the ship is another for it.
fn usual(ship: Address) -> Able {
    worked_out(ship).0
}

/// The same, and the four numbers X4 writes into the ship on the way, which has its own again.
fn worked_out(ship: Address) -> (Able, [u32; 4]) {
    let mut able = Able([0; ABLE / size_of::<u32>()]);
    let kept = ship.offset(OF_SHIP).load_plain::<[u32; 4]>();
    let prepare = engine_parameters::proposed::function::PREPARE.as_c_fn::<PrepareFn>();
    let to = Address::new(able.0.as_mut_ptr().expose_provenance());
    OTHERWISE.fetch_add(as_told(engines(ship), || prepare(ship, to, 1, 0.0, 0, 0)), Relaxed);
    let written = ship.offset(OF_SHIP).load_plain::<[u32; 4]>();
    ship.offset(OF_SHIP).store_plain::<[u32; 4]>(kept);
    (able, written)
}

/// What the live `ship` can do without boost and travel, as X4 writes it to `ship + 0x3b0` and `+0x3b8` (`kept::PLAIN`).
/// Nothing of the ship is another for it.
pub(super) fn plain(ship: Address) -> [u32; 2] {
    let [_, plain, _, gain] = worked_out(ship).1;
    [plain, gain]
}

/// What X4 wrote into the live `ship` last: how fast it can be, the same without boost and travel, then how fast it gets there and that
/// without them.
pub(super) fn kept_by(ship: Address) -> [u32; 4] {
    ship.offset(OF_SHIP).load_plain()
}

/// What X4 would write there now if the ship neither boosts nor travels. Nothing of the ship is another for it.
pub(super) fn usual_of(ship: Address) -> [u32; 4] {
    worked_out(ship).1
}

/// The live `ship` keeps `those` from now on.
pub(super) fn keeps(ship: Address, those: [u32; 4]) {
    ship.offset(OF_SHIP).store_plain(those);
}

/// A script at work that other PCs run too asks for the word `number` of the live thing at `object`; `is_common`: every PC runs
/// it. X4's value it gets for that; None: X4 answers, for it is no ship, or everybody works the place out.
pub(super) fn answer(object: Address, number: u32, is_common: bool) -> Option<[u64; 2]> {
    if decides(local::sector_key(object.value())) == Decides::Everyone || !told::is_or_was_ship(object) {
        return None;
    }
    // A cube of scrap on a rope is told and has no engines; of what this PC alone has on a rope nothing is told (`on_ropes`).
    if !pilot::is_or_was_ship(object) || on_ropes::is_waiting(attention::runtime_of(object)) {
        return None;
    }
    let mut given = value_in(&usual(object), number)?;
    let is_turn = given[0] == u64::from(ANGLE);
    if let Some(hands) = is_turn.then(|| Hands::of(object)).flatten() {
        given[1] = hands.turn(f32::from_bits(given[1] as u32)).to_bits().into();
    }
    if is_common {
        count(&ASKED);
        let key = leave::key_by_all(attention::runtime_of(object)).unwrap_or(0);
        let one = lockstep::mix(key ^ lockstep::mix(given[1] ^ u64::from(number) << 32));
        SUM.fetch_add(one, Relaxed);
        let is_otherwise = answers::plain(object, number).is_some_and(|own| own[1] as u32 != given[1] as u32);
        OWN.fetch_add(is_otherwise.into(), Relaxed);
        TURNS.fetch_add((is_otherwise && is_turn).into(), Relaxed);
    }
    Some(given)
}

/// Its part of the `PERF_NEWEST` row: `_asked` and `_sum` are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vm_asked", ASKED.load(Relaxed));
    row.u64("sown_vm_own", OWN.load(Relaxed));
    row.hex64("sown_vm_sum", SUM.load(Relaxed));
    row.u64("sown_vm_turns", TURNS.load(Relaxed));
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_vm_engines", OTHERWISE.load(Relaxed));
}
