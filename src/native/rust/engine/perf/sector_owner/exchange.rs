//! Two ships that trade in open space: one throws the wares out, tells the other which crates they are, and that one picks
//! them up. X4's action puts the crates into a group of the script's as soon as they are out. In an owned sector they come
//! out in the step of a record, on every PC (`drops`), so the action finds none: the group stayed empty, the other ship
//! picked up nothing, the trade counted as done, and the wares floated away (READING of X4's `move.wareexchange`).
//!
//! The ship first backs away for some seconds and then tells the other. So the group is kept from the action on, and the
//! crates of its records join it on the PC whose script asked, in the step they come out in. The others have no such
//! group: it is a thing of the sector's scripts, and goes with them when the sector is handed over (`groups`).
//! The action also says what came out, each ware and how much of it, and X4 reads that off the crates: there were none.
//! A trader whom the police makes throw out what is forbidden asks for it: is it what the ship came to sell, the deal is
//! off (X4's `order.trade.perform`). With an empty answer the ship went on to sell what was about to fall out of its
//! hold, and the player's news of it named no goods. So the script hears what it asked for.
//! Not covered: a ship that has backed away before its record is done, for it still tells of an empty group; and that
//! less came out than was asked for, which no script of X4's asks: a miner that throws out more than it has.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::value::proposed::function::SCRIPT_VALUE_RELEASE;
use x4::data::{value, value_list, value_vector};
use x4::{Address, Cell, Row, gate};

use super::events::count;
pub(super) use super::gives::ANSWER;
use super::gives::AnswerFn;
use super::groups::{GROUP, HOLDERS, JOIN, JoinFn};
use super::local;
use super::values::{ResizeFn, VALUE};
use super::wanted::x4s;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// X4 finds or makes the group a script's action names: the name, the script. The group; 0: the name can have none.
pub(super) type GroupFn = extern "C" fn(Address, Address) -> Address;
/// See `GroupFn`. X4's action that throws something out calls it at one place, where `trade::sites` stands.
pub(super) const FIND: u32 = 0xd0_e4f0;
/// X4 lets go what a script's value holds.
type ReleaseFn = extern "C" fn(Address);

/// In X4's action: which of its kind it is,
const KIND: usize = 8;
/// those that throw out what a faction forbids, cargo and what is in the pockets,
const FORBIDDEN: [u32; 2] = [0x732, 0x733];
/// and the place that says where to the wares go; that for the amounts lies behind it.
const WARES_TO: usize = 0xa8;

/// Wares a script hears of, at most: more kinds than any ship of X4's carries.
pub(super) const WARES: usize = 64;

/// Groups that wait for their crates, at most.
pub(super) const ROOM: usize = 16;

/// A group and the asks of this PC, first to last, whose crates belong in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Waiting {
    /// X4's group,
    group: Address,
    /// and its asks.
    asks: (u64, u64),
}

/// The groups that wait.
pub(super) struct Groups([Cell<Option<Waiting>>; ROOM]);

impl Groups {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new(None) }; ROOM])
    }

    /// `group` waits for what the asks from the first to the last of `asks` bring. False: no room.
    pub(super) fn add(&self, group: Address, asks: (u64, u64)) -> bool {
        let free = self.0.iter().find(|own| own.get().is_none());
        free.inspect(|own| own.set(Some(Waiting { group, asks }))).is_some()
    }

    /// The group that waits for what the ask `serial` brings.
    pub(super) fn of(&self, serial: u64) -> Option<Address> {
        let mut all = self.0.iter().filter_map(Cell::get);
        all.find(|own| (own.asks.0..=own.asks.1).contains(&serial)).map(|own| own.group)
    }

    /// The ask `serial` is done. This PC's are done in the order it told them: groups with no later one wait no longer.
    pub(super) fn done(&self, serial: u64, mut let_go: impl FnMut(Address)) {
        for own in &self.0 {
            if let Some(waiting) = own.get().filter(|waiting| waiting.asks.1 <= serial) {
                own.set(None);
                let_go(waiting.group);
            }
        }
    }

    /// Another world: X4 has let go of all.
    fn clear(&self) {
        self.0.iter().for_each(|own| own.set(None));
    }
}

/// What an action threw out: the wares by address, and how much of each.
pub(super) struct Out {
    /// In the order they were asked for.
    wares: [Cell<(Address, u32)>; WARES],
    /// How many.
    count: Cell<usize>,
}

impl Out {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self { wares: [const { Cell::new((Address::NULL, 0)) }; WARES], count: Cell::new(0) }
    }

    /// `amount` of the ware at `ware`, too.
    pub(super) fn add(&self, ware: Address, amount: u32) {
        let count = self.count.get();
        if let Some(own) = self.wares.get(count) {
            own.set((ware, amount));
            self.count.set(count + 1);
        }
    }

    /// The value at `own`, a list X4 has just made and left empty, names the wares, or the `amounts`, as X4 itself would
    /// have it. False: it is no such list, or there is nothing to say.
    pub(super) fn tell(&self, own: Address, amounts: bool, resize: ResizeFn) -> bool {
        let count = self.count.get();
        if count == 0 || own.load_plain::<u32>() != value::proposed::TYPE_LIST {
            return false;
        }
        let list = own.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<Address>();
        let values = list.offset(value_list::proposed::VALUES);
        let [first, end] = values.load_plain::<[usize; 2]>();
        if first != end {
            return false;
        }
        resize(values, count);
        let first = values.load_plain::<Address>();
        for (i, ware) in self.wares[..count].iter().enumerate() {
            let (ware, amount) = ware.get();
            let says = if amounts {
                [u64::from(value::proposed::TYPE_INTEGER), u64::from(amount)]
            } else {
                [u64::from(value::SCRIPT_VALUE_TYPE_WARE), ware.value() as u64]
            };
            first.offset(i * VALUE).store_plain::<[u64; 2]>(says);
        }
        true
    }
}

/// Those of this PC's scripts.
static GROUPS: Groups = Groups::new();
/// What the action that runs now asked for: whose it is (`whose`), and its asks.
static ASKED: Cell<Option<((u64, usize), (u64, u64))>> = Cell::new(None);
/// The same as wares, and whose action it is.
static OUT: Out = Out::new();
/// See `OUT`.
static WHOSE: Cell<Option<(u64, usize)>> = Cell::new(None);
/// Groups that waited,
static WAITED: AtomicU64 = AtomicU64::new(0);
/// crates that joined one,
static JOINED: AtomicU64 = AtomicU64::new(0);
/// and groups there was no room for: they stay without. All three are this PC's own.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Lists of wares or amounts a script heard,
static HEARD: AtomicU64 = AtomicU64::new(0);
/// and of these, those of what the police forbids. Both are this PC's own.
static POLICE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    GROUPS.clear();
    clear();
}

/// Nothing is asked for.
fn clear() {
    ASKED.set(None);
    WHOSE.set(None);
    OUT.count.set(0);
}

/// Whose action runs now: the step, and the ship's script. None: no ship's.
fn whose() -> Option<(u64, usize)> {
    match script_rng::running() {
        Some(Running::Ship(script)) => Some((gate::tick(), script)),
        _ => None,
    }
}

/// An action that throws something out begins: nothing of an earlier one counts.
pub(super) fn begin() {
    if gate::on_frame_thread() {
        clear();
    }
}

/// It asked for `amount` of the ware at `ware`, and everybody is told.
pub(super) fn told(ware: Address, amount: u32) {
    OUT.add(ware, amount);
}

/// It asked for what the asks after `before` up to `last` bring.
pub(super) fn asked(before: u64, last: u64) {
    if let Some(whose) = whose().filter(|_| last > before) {
        ASKED.set(Some((whose, (before + 1, last))));
        WHOSE.set(Some(whose));
    }
}

/// See `gives::AnswerFn`: the same action says which wares came out, or the `AMOUNTS`.
pub(super) extern "C" fn on_out<const AMOUNTS: bool>(
    place: Address,
    frame: usize,
    name: Address,
    own: Address,
) {
    let resize = value_vector::proposed::function::RESIZE.as_c_fn::<ResizeFn>();
    let is_its = gate::on_frame_thread() && WHOSE.get().is_some_and(|by| whose() == Some(by));
    if is_its && OUT.tell(own, AMOUNTS, resize) {
        count(&HEARD);
        let to = WARES_TO + if AMOUNTS { 2 * VALUE } else { 0 };
        let kind = Address::new(place.value() - to).offset(KIND).load_plain::<u32>();
        if FORBIDDEN.contains(&kind) {
            count(&POLICE);
        }
    }
    x4s::<AnswerFn>(ANSWER)(place, frame, name, own);
}

/// The same action asks for the group that is to have the crates.
pub(super) extern "C" fn on_group(name: Address, script: Address) -> Address {
    let group = x4s::<GroupFn>(FIND)(name, script);
    if group.is_null() || !gate::on_frame_thread() {
        return group;
    }
    let asked = ASKED.get().filter(|&(by, _)| whose() == Some(by));
    ASKED.set(None);
    if let Some((_, asks)) = asked {
        if GROUPS.add(group, asks) {
            let holders = group.offset(HOLDERS);
            holders.store_plain::<u32>(holders.load_plain::<u32>() + 1);
            count(&WAITED);
        } else {
            count(&FULL);
        }
    }
    group
}

/// The thing at `thing` came out in the step of this PC's ask `serial`.
pub(super) fn came(serial: u64, thing: Address) {
    if let Some(group) = GROUPS.of(serial) {
        if x4s::<JoinFn>(JOIN)(group, thing, 0, 0) != 0 {
            count(&JOINED);
        }
    }
}

/// This PC's ask `serial` is done, whether something came out or not.
pub(super) fn done(serial: u64) {
    GROUPS.done(serial, |group| {
        let mut held = [u64::from(GROUP), group.offset(HOLDERS).value() as u64];
        let held = Address::new(held.as_mut_ptr().expose_provenance());
        local::by_some(|| SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(held));
    });
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ex_waited", &WAITED),
        ("sown_ex_joined", &JOINED),
        ("sown_ex_full", &FULL),
        ("sown_ex_heard", &HEARD),
        ("sown_ex_police", &POLICE),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
