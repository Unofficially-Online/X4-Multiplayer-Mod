//! WHAT STEERS EVERY SHIP OF A SECTOR IN THE FIRST STEPS BEHIND ITS OPENING, for the log of a test (check=true). Nothing is done
//! about it.
//! MEASURED (shipped67-watch, kit 0567, both logs) why: a sector opened in 5,932. In 5,962 one fighter of it braked on one PC and
//! not on the other, and all the step check has of it was alike before. `steered` has a byte for each of 64 near ships and
//! `gives_way` had the lists of 256, those with the lowest keys; 581 to 607 were near, and that fighter was in neither.
//! `opened` reads every ship, but in three steps only: the last of them, two steps later, was the first line to be otherwise.
//! So for `STEPS` steps each ship with an autopilot in such a sector, near or far, has a word a step: four letters each for how
//! it flies, what is around it, what it is to do and its flight model (`steered::numbers`), the first in front. Of a far ship the
//! last is made of its leg and of what its speed is made of as well (`legs`, `pursuits`).
//! `T` and its key: one number of the line, the step of the first word, and the words of eight steps; 0: it was not there. Each
//! line comes in the last of its steps, and that is another one from ship to ship, so the log gets as many in every step.
//! `t` and the key of the sector, twice a step, 0 for the autopilots and 1 for X4's steering models: the step, and a byte for
//! each eight words of the one and each two of the other, of all its ships together. A ship that is otherwise in a single word
//! has one byte in one of these, which says where. And a third one, 2 to 9 by the step: a byte for each of 64 words of the
//! autopilot, so that all of them have had their turn in eight steps (`steered::each`): it says which word.
//! READING: a ship's lines are the same on every PC as long as all of them work it out alike.
//! `sown_ft_lines`, the lines `T`, and `sown_ft_sum`, one number of them all in no order: the same on every PC, or a ship is not.
//! `sown_ft_over`: ships that had no room, must be 0: who gets none hangs on X4's own order, so above 0 no line `T` can be compared.
//! And a line that only one PC has says something only where `lost=` of `asks` is 0 on both.
//! `sown_ft_us`: the longest step of this PC here.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, navigation_agent};
use x4::{Address, Cell, Row, lockstep, os};

use super::asks::{self, NAMED};
use super::events::count;
use super::onward::Pilot;
use super::pieces::us_since;
use super::{guided, leave, legs, local, pursuits, steered, stepped, wings};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// The letter of a ship's lines,
const SHIP: u8 = b'T';
/// and of a sector's.
const ALL: u8 = b't';
/// So many steps behind an opening. MEASURED (shipped67, row 208): a far ship parted 37 to 51 steps behind it; the last eight are
/// for the ships whose line is not full yet.
const STEPS: u64 = 72 + EACH;
/// Steps in one line.
const EACH: u64 = NAMED as u64;
/// Sectors that are followed at a time. Behind a save all open at once: the others are not.
const SECTORS: usize = 16;
/// Ships there is room for.
const ROOM: usize = 4096;

/// The last steps of a ship.
#[derive(Clone, Copy)]
struct Block {
    /// Its key; 0: nobody's.
    key: u64,
    /// The first of these steps,
    first: u64,
    /// and a word for each, 0 where it was not there.
    words: [u64; NAMED],
}

/// The last steps of each ship.
pub(super) struct Blocks<const N: usize>([Cell<Block>; N]);

impl<const N: usize> Blocks<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(Block { key: 0, first: 0, words: [0; NAMED] }) }; N])
    }

    /// The ship with `key` has `word` in step `tick`, the eighth or a later one. Its line, when this was the last step of it: the first
    /// step and the words. None: there is no room for one more ship.
    pub(super) fn add(&self, key: u64, tick: u64, word: u64) -> Option<Option<(u64, [u64; NAMED])>> {
        let at = tick.wrapping_add(key) % EACH;
        let first = tick - at;
        let from = lockstep::mix(key) as usize % N;
        let mut places = (0..N).map(|i| &self.0[(from + i) % N]);
        let own = places.find(|own| [0, key].contains(&own.get().key))?;
        let mut block = own.get();
        if [block.key, block.first] != [key, first] {
            block = Block { key, first, words: [0; NAMED] };
        }
        block.words[at as usize] = word;
        own.set(block);
        Some((at + 1 == EACH).then_some((first, block.words)))
    }

    /// Nobody is followed any longer.
    pub(super) fn forget(&self) {
        self.0.iter().for_each(|own| own.set(Block { key: 0, first: 0, words: [0; NAMED] }));
    }
}

/// This session's.
static BLOCKS: Blocks<ROOM> = Blocks::new();
/// The sectors that are followed, and the step each opened in; 0: none.
static OPENED: [Cell<[u64; 2]>; SECTORS] = [const { Cell::new([0; 2]) }; SECTORS];
/// See `sown_ft_lines`,
static LINES: AtomicU64 = AtomicU64::new(0);
/// `sown_ft_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_ft_over`
static OVER: AtomicU64 = AtomicU64::new(0);
/// and `sown_ft_us`.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    BLOCKS.forget();
    OPENED.iter().for_each(|own| own.set([0; 2]));
    [&LINES, &SUM, &OVER, &MAX_US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// See the head.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ft_lines", LINES.load(Relaxed));
    row.hex_u64("sown_ft_sum", SUM.load(Relaxed));
    row.u64("sown_ft_over", OVER.load(Relaxed)).u64("sown_ft_us", MAX_US.load(Relaxed));
}

/// Every PC in the step `tick`, in which `sector` opens: its ships are followed from here on, if there is room. Only in a test.
pub(super) fn opens(sector: u64, tick: u64) {
    if !asks::wanted() {
        return;
    }
    let place = |own: &&Cell<[u64; 2]>| own.get()[0] == sector;
    let free = |own: &&Cell<[u64; 2]>| own.get()[0] == 0;
    if let Some(own) = OPENED.iter().find(place).or_else(|| OPENED.iter().find(free)) {
        own.set([sector, tick]);
    }
}

/// The sectors of `opened`, each with the step it opened in, that are followed in step `tick`; 0 in the place of the others.
pub(super) fn followed(opened: [[u64; 2]; SECTORS], tick: u64) -> [u64; SECTORS] {
    opened.map(|[sector, from]| if tick <= from + STEPS { sector } else { 0 })
}

/// Whether `sector` is followed now.
pub(super) fn is_followed(sector: u64) -> bool {
    sector != 0 && OPENED.iter().any(|own| own.get()[0] == sector)
}

/// Every PC after step `tick`. Only in a test, for all Agents are gone through.
pub(super) fn go(tick: u64) {
    let opened = OPENED.each_ref().map(Cell::get);
    if opened == [[0; 2]; SECTORS] {
        return;
    }
    let sectors = followed(opened, tick);
    for (own, _) in OPENED.iter().zip(sectors).filter(|&(_, sector)| sector == 0) {
        own.set([0; 2]);
    }
    if sectors == [0; SECTORS] {
        BLOCKS.forget();
        return;
    }
    let manager = if tick >= EACH { wings::manager() } else { Address::NULL };
    if manager.is_null() {
        return;
    }
    let from = os::performance_counter();
    // One that has an owner again is worked out by that PC alone, and each has its own there.
    let sectors = sectors.map(|own| if own != 0 && stepped::is_everybodys(own) { own } else { 0 });
    pipe_path::before_lock(); // a pass at work writes what is read here
    let mut parts = [[[0; steered::SHIPS]; 3]; SECTORS];
    wake::each_agent(manager, |agent| {
        if let Some((at, key, ship)) = whose(agent, &sectors) {
            tell(tick, key, ship, &mut parts[at]);
        }
    });
    for (sector, both) in sectors.into_iter().zip(parts).filter(|&(sector, _)| sector != 0) {
        for (which, own) in [0, 1, 2 + turn_of(tick) as u32].into_iter().zip(both) {
            asks::of_words(ALL, sector, which, tick, steered::bytes(&own), NAMED);
        }
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// The ship of `agent`, if it is in one of `sectors`: the place of that, the ship's key, its pilot, and whether it is a far one. None
/// for one a player flies.
fn whose(agent: Address, sectors: &[u64; SECTORS]) -> Option<(usize, u64, (Pilot, bool))> {
    let ship = Some(agent).filter(|own| !own.is_null())?;
    let ship = ship.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    let ship = Some(ship).filter(|own| !own.is_null())?;
    let sector = local::sector_key(ship.value());
    let at = sectors.iter().position(|&own| own != 0 && own == sector)?;
    let own = Pilot::any(ship).filter(|(pilot, _)| pilot.agent == agent)?;
    let key = leave::key_of(ship.offset(component::RUNTIME_ID.offset).load_plain())?;
    Some((at, key, own))
}

/// Which of the autopilots' words have their turn in step `tick`.
fn turn_of(tick: u64) -> usize {
    tick as usize % steered::TURNS
}

/// Behind step `tick`: the ship with `key` has one more word, and its line when that is full. `parts` are its sector's.
fn tell(tick: u64, key: u64, (pilot, is_far): (Pilot, bool), parts: &mut [[u64; steered::SHIPS]; 3]) {
    let (mut own, mut each) = ([[0; steered::SHIPS]; 2], [0; steered::SHIPS]);
    let [flies, sees, does, mut model] = steered::numbers(&pilot, &mut own);
    steered::each(&pilot, turn_of(tick), &mut each);
    if is_far {
        let far = pilot.agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
        let more = legs::words(pilot.bank(), far).into_iter().chain(pursuits::pace(pilot.agent));
        model = more.fold(model, |sum, own| lockstep::mix(sum ^ own));
    }
    let own = own.into_iter().flatten().chain(each);
    for (all, own) in parts.iter_mut().flatten().zip(own).filter(|(_, own)| *own != 0) {
        *all = all.wrapping_add(lockstep::mix(key ^ own)); // the Agents come in each PC's own order
    }
    match BLOCKS.add(key, tick, guided::packed([flies, sees, does, model])) {
        Some(Some((first, words))) => {
            let one = words.into_iter().fold(lockstep::mix(key ^ first), |sum, own| lockstep::mix(sum ^ own));
            asks::of_words(SHIP, key, one as u32, first, words, NAMED);
            count(&LINES);
            SUM.fetch_add(one, Relaxed);
        }
        Some(None) => {}
        None => count(&OVER),
    }
}
