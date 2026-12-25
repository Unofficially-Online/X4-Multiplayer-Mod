//! What a company learns: its blueprints and its licences. They only grow, so nobody has to decide: whatever one PC sees
//! learned, every PC gets (a talk or a mission near player 2 may be known to player 2's PC alone).
use x4::data::player;
use x4::{Address, Cell, image};

use super::book::PLAYERS;
use super::items::{Item, Sort};
use super::{tree, wares, world};
use crate::players::factions::research_owner;

/// (player, ware, three qualities): X4's learning of a blueprint, with its event.
type Learn = extern "C" fn(usize, usize, f64, f64, f64);
/// (company, type, the faction it is of): X4's gift of a licence, with its event.
type License = extern "C" fn(usize, u32, usize);
/// X4's learning of a blueprint.
const LEARN: u32 = 0x15_47c0;
/// X4's gift of a licence.
const LICENSE: u32 = 0x9d_cf30;
/// The best quality: what a bought blueprint has.
const WHOLE: f64 = 1.0;

/// A company's own data.
const OWN: usize = 0x280;
/// The map of its licences there, by type.
const LICENCES: usize = 0x2a0;
/// The type in a node of it.
const NODE_TYPE: usize = 0x20;
/// The factions in a node of it: two inline, else a buffer.
const NODE_FACTIONS: usize = 0x28;
/// Bytes from there to the capacity.
const CAPACITY: usize = 0x10;
/// Factions without a buffer.
const INLINE: usize = 2;

/// Blueprints of a company, at most.
const BLUEPRINTS: usize = 2048;
/// Licences of a company, at most.
const LICENCES_MAX: usize = 512;
/// Steps between two looks.
const LOOK_STEPS: u64 = 20;
/// What is told after one look, at most; the rest after the next.
const AT_ONCE: usize = 16;

/// What a company is known to have.
#[derive(Clone, Copy)]
struct Known<const N: usize> {
    /// The company; null: not looked at yet.
    company: Address,
    /// X4's own count when all of it was known.
    all: usize,
    /// What, by any number that is one thing's on this PC.
    has: [u64; N],
    /// How many.
    count: usize,
}

impl<const N: usize> Known<N> {
    /// Nothing.
    const NEW: Self = Self { company: Address::NULL, all: 0, has: [0; N], count: 0 };

    /// Another company, or none: nothing is known of it.
    fn begin(&mut self, company: Address) {
        (self.company, self.all, self.count) = (company, usize::MAX, 0);
    }

    /// `thing` is known from now on; whether it is new.
    fn add(&mut self, thing: u64) -> bool {
        if self.has[..self.count].contains(&thing) {
            return false;
        }
        let Some(free) = self.has.get_mut(self.count) else { return false };
        *free = thing;
        self.count += 1;
        true
    }
}

/// The blueprints known of each player's library, player k's at k - 1. (The frame thread's.)
static LEARNED: Cell<[Known<BLUEPRINTS>; PLAYERS]> = Cell::new([const { Known::NEW }; PLAYERS]);
/// The licences known of each company, at its first player's place.
static LICENSED: Cell<[Known<LICENCES_MAX>; PLAYERS]> = Cell::new([const { Known::NEW }; PLAYERS]);

/// The blueprints of the player at `at`: the first entry and how many.
fn blueprints(at: Address) -> Option<(Address, usize)> {
    let [first, end] = at.offset(player::BLUEPRINTS).read::<[usize; 2]>()?;
    let size = player::proposed::BLUEPRINT_ENTRY_SIZE as usize;
    Some((Address::new(first), end.checked_sub(first)? / size))
}

/// The ware of entry `i`.
fn blueprint(first: Address, i: usize) -> Option<Address> {
    first.offset(i * player::proposed::BLUEPRINT_ENTRY_SIZE as usize).read::<Address>()
}

/// Every licence of `company`: its type (never 0, which X4 does not give) and the faction it is of, until `ask` answers.
fn find_licence<T>(company: Address, mut ask: impl FnMut(u32, Address) -> Option<T>) -> Option<T> {
    let own = company.offset(OWN).read::<Address>().filter(|own| !own.is_null())?;
    tree::find(own.offset(LICENCES), |node| {
        let kind = node.offset(NODE_TYPE).read::<u32>().filter(|&kind| kind != 0)?;
        let list = node.offset(NODE_FACTIONS);
        let [capacity, count] = list.offset(CAPACITY).read::<[usize; 2]>()?;
        let first = if capacity == INLINE { list } else { list.read::<Address>()? };
        (0..count.min(LICENCES_MAX)).find_map(|i| {
            let faction = first.offset(i * 8).read::<Address>().filter(|at| !at.is_null())?;
            ask(kind, faction)
        })
    })
}

/// Before step `now`: what the companies have learned since the last look goes to `note`. What a company has at the start
/// is taken in at once: what one PC alone learns right after a resync is told, too.
pub(super) fn changes(now: u64, note: impl Fn(Item)) {
    let is_time = now.is_multiple_of(LOOK_STEPS);
    for player in world::libraries() {
        LEARNED.with_mut(|known| learned(&mut known[usize::from(player) - 1], player, is_time, &note));
    }
    for company in world::firsts() {
        LICENSED.with_mut(|known| licensed(&mut known[usize::from(company) - 1], company, is_time, &note));
    }
}

/// The object with the library of player `player` in it.
fn library(player: u8) -> Address {
    research_owner::holder(u32::from(player))
}

/// The new blueprints of player `player`, looked for when it `is_time` or nothing is known yet.
fn learned(known: &mut Known<BLUEPRINTS>, player: u8, is_time: bool, note: &impl Fn(Item)) {
    let holder = library(player);
    if known.company == holder && !is_time {
        return;
    }
    let Some((first, count)) = Some(holder).filter(|at| !at.is_null()).and_then(blueprints) else { return };
    let is_first = known.company != holder;
    if is_first {
        known.begin(holder);
    }
    if known.all == count {
        return;
    }
    let mut told = 0;
    for ware in (0..count).filter_map(|i| blueprint(first, i)) {
        if told == AT_ONCE {
            return; // the rest at the next look
        }
        if known.add(ware.value() as u64)
            && !is_first
            && let Some(key) = wares::key_of(ware)
        {
            note(Item::blueprint(player, key));
            told += 1;
        }
    }
    known.all = count;
}

/// The new licences of `company`, looked for as the blueprints. One that was lost and is given again is new, too.
fn licensed(known: &mut Known<LICENCES_MAX>, company: u8, is_time: bool, note: &impl Fn(Item)) {
    let faction = world::company(company);
    let is_first = known.company != faction;
    if !is_first && !is_time {
        return;
    }
    let before = *known;
    known.begin(faction);
    let mut told = 0;
    let _: Option<()> = find_licence(faction, |kind, of| {
        let key = world::key_of(of);
        let thing = licence(kind, key);
        if !is_first && !before.has[..before.count].contains(&thing) {
            if told == AT_ONCE {
                return None; // at the next look
            }
            note(Item::licence(company, key, kind));
            told += 1;
        }
        known.add(thing);
        None
    });
}

/// The number of a licence in `Known`.
fn licence(kind: u32, key: u32) -> u64 {
    u64::from(kind) << 32 | u64::from(key)
}

/// `item`, a blueprint or a licence, belongs to its player or company from now on, through X4's own function. A message
/// is applied in its sender's scope, where a shared library is in the sender's object. False: X4 does not know it.
pub(super) fn gain(item: Item) -> bool {
    let at = usize::from(item.owner) - 1;
    if item.sort == Sort::Blueprint {
        let holder = library(item.owner);
        let Some(ware) = wares::with_key(item.key).filter(|_| !holder.is_null()) else { return false };
        LEARNED.with_mut(|known| known[at].add(ware.value() as u64));
        let has = || {
            let (first, count) = blueprints(holder)?;
            (0..count).find(|&i| blueprint(first, i) == Some(ware))
        };
        if has().is_none()
            && let Some(learn) = image::address(LEARN).as_c_fn::<Learn>()
        {
            learn(holder.value(), ware.value(), WHOLE, WHOLE, WHOLE);
        }
        return has().is_some();
    }
    let company = world::company(item.owner);
    let Some(of) = world::faction_with(item.key).filter(|_| !company.is_null()) else { return false };
    LICENSED.with_mut(|known| known[at].add(licence(item.kind, item.key)));
    let has = || find_licence(company, |kind, faction| (kind == item.kind && faction == of).then_some(()));
    if has().is_none()
        && let Some(license) = image::address(LICENSE).as_c_fn::<License>()
    {
        license(company.value(), item.kind, of.value());
    }
    has().is_some()
}

/// A new world: nothing is known.
pub(super) fn forget() {
    LEARNED.with_mut(|known| known.iter_mut().for_each(|known| known.begin(Address::NULL)));
    LICENSED.with_mut(|known| known.iter_mut().for_each(|known| known.begin(Address::NULL)));
}
