//! What a station offers depends on how worn its production modules are: X4 counts what each makes with a share of its hull.
//! In a sector one PC works out for all, a shot takes hull on that PC at once and on the others with its next turn. X4
//! renews the station's offers on every PC in the same step, so the first renewal after a fight gave each PC other amounts
//! and prices (MEASURED, s59-fight and s59-fly, the same three stations), and with them other deals.
//!
//! So every PC counts with the share that was told last. It is told like a ship's flight (`told`): when the sector gets an
//! owner, for then the world is the same everywhere, and with each record of the owner's about the sector, which has it of
//! every module whose share is another one than told. The owner goes by its own record too. X4 knows few shares, a table
//! by the hull that is left, so this is told seldom. A module nothing is told of is whole.
//!
//! X4 asks for the share at one place for that (`trade::sites` stands there); what the module's menu shows is asked
//! elsewhere and stays what it is on this PC.
//! With the share goes whether the module is broken: then it is told with a minus (`idles`). A module that builds or melts
//! scrap has no share, and is told when it breaks and when it is whole again.
//! `sown_wo_sum` and `sown_wo_begun` are equal on every PC, or this does not do what it says.
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::idles::Kind;
use super::values::Reader;
use super::wanted::x4s;
use super::{Decides, built, decides, idles, leave, local, stock};

/// The share a module works with for the hull it has.
pub(super) type ShareFn = extern "C" fn(Address) -> f32;

/// See `ShareFn`.
pub(super) const SHARE: u32 = 0xf_08e0;
/// The share of a whole module.
const WHOLE: f32 = 1.0;
/// Worn modules kept at most,
pub(super) const MODULES: usize = 1 << 13;
/// and so many places are looked at for one.
const PROBES: usize = 32;
/// Modules of one sector in one record, at most; the others wait for the next one.
const READ_MAX: usize = 1 << 10;
/// What a record says of a module: its portable key and its share, with a minus when it is broken.
const TOLD_BYTES: usize = size_of::<u64>() + size_of::<u32>();

/// One module: its runtime ID, 0: the place is free; the sector it was told with, 0: nothing is told of it; what is told.
type Module = (u64, u64, f32);

/// The worn modules of the sectors with an owner.
pub(super) struct Shares<const N: usize>([Cell<Module>; N]);

impl<const N: usize> Shares<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0, WHOLE)) }; N])
    }

    /// The places the module `runtime` can have; 0 has none.
    fn places(&self, runtime: u64) -> impl Iterator<Item = &Cell<Module>> {
        let first = lockstep::mix(runtime) as usize;
        (0..PROBES).filter(move |_| runtime != 0).map(move |i| &self.0[first.wrapping_add(i) % N])
    }

    /// From now on it is in the sector `sector` and works with this share for everybody. False: there is no room for it;
    /// `is_gone`: the module with this runtime ID needs none any longer.
    pub(super) fn tell(&self, own: Module, is_gone: impl Fn(u64) -> bool) -> bool {
        let kept = self.places(own.0).find(|at| at.get().0 == own.0);
        let free = || self.places(own.0).find(|at| at.get().1 == 0);
        let left = || self.places(own.0).find(|at| is_gone(at.get().0));
        let place = kept.or_else(free).or_else(left);
        if let Some(place) = place {
            place.set(own);
        }
        place.is_some()
    }

    /// The share the module `runtime`, which is in the sector `sector`, works with for everybody.
    pub(super) fn of(&self, runtime: u64, sector: u64) -> f32 {
        let own = self.places(runtime).map(Cell::get).find(|own| own.0 == runtime);
        own.filter(|own| own.1 == sector && sector != 0).map_or(WHOLE, |own| own.2)
    }

    /// Nothing of the sector `sector` is told any longer.
    pub(super) fn forget(&self, sector: u64) {
        self.0.iter().filter(|own| own.get().1 == sector).for_each(|own| own.set((0, 0, WHOLE)));
    }
}

/// This session's.
static KEPT: Shares<MODULES> = Shares::new();
/// What the owner has read of a sector for its next record: the runtime IDs of the modules with another share than told,
static READ: [Cell<(u64, f32)>; READ_MAX] = [const { Cell::new((0, WHOLE)) }; READ_MAX];
/// and how many.
pub(super) static READ_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Questions for the share of a module in a sector with an owner,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// of these, those that got the share of a worn one,
static WORN: AtomicU64 = AtomicU64::new(0);
/// and those where this PC had another one: without this it would have counted with that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Shares that records told: the same on every PC.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Modules a record of the owner's could not name.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Modules a record named that are not in its sector here.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Modules there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);
/// What records told, in order: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The worn modules of each sector when it got an owner, in no order: the same on every PC.
static BEGUN: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.0.iter().for_each(|own| own.set((0, 0, WHOLE)));
    READ_COUNT.store(0, Relaxed);
    SUM.store(0, Relaxed);
    BEGUN.store(0, Relaxed);
}

/// The live object at `object` makes wares, builds or melts scrap.
pub(super) fn is_module(object: Address) -> bool {
    Kind::of(object).is_some()
}

/// What is told of a module that works with `share`: that, with a minus when it `is_broken`.
pub(super) const fn told_of(share: f32, is_broken: bool) -> f32 {
    share.copysign(if is_broken { -WHOLE } else { WHOLE })
}

/// The same of the live `module` as this PC has it.
fn now_of(module: Address, kind: Kind) -> f32 {
    let share = if kind == Kind::Maker { x4s::<ShareFn>(SHARE)(module) } else { WHOLE };
    told_of(share, idles::is_broken(module))
}

/// Every PC was told last that the live `module`, which is in the sector `sector`, is broken.
pub(super) fn is_told_broken(module: Address, sector: u64) -> bool {
    KEPT.of(runtime_of(module), sector).is_sign_negative()
}

/// Two things told of a module are the same, the minus too.
const fn is_same(own: f32, other: f32) -> bool {
    own.to_bits() == other.to_bits()
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The module `runtime` is not there any longer.
fn is_gone(runtime: u64) -> bool {
    registry::find(runtime).is_none()
}

/// Every PC: the module `runtime` in the sector `sector` works with `share` for everybody.
fn keep(runtime: u64, sector: u64, share: f32) {
    if !KEPT.tell((runtime, sector, share), is_gone) {
        count(&FULL);
    }
}

/// X4 asks for the share of `module`, to count what it makes.
pub(super) extern "C" fn on_share(module: Address) -> f32 {
    let own = || x4s::<ShareFn>(SHARE)(module);
    let sector = local::sector_key(module.value());
    if decides(sector) == Decides::Everyone {
        return own();
    }
    let told = KEPT.of(runtime_of(module), sector).abs();
    count(&ASKED);
    if told != WHOLE {
        count(&WORN);
    }
    if told != own() {
        count(&OTHERWISE);
    }
    told
}

/// The owner begins to read a sector.
pub(super) fn begin_read() {
    READ_COUNT.store(0, Relaxed);
}

/// The owner of the sector `sector`, right after a step: it has read the live `object` for a record.
pub(super) fn read(sector: u64, object: Address) {
    let Some(kind) = Kind::of(object) else { return };
    let (runtime, share) = (runtime_of(object), now_of(object, kind));
    if is_same(KEPT.of(runtime, sector), share) {
        return;
    }
    let at = READ_COUNT.load(Relaxed);
    let Some(place) = READ.get(at) else {
        return count(&FULL);
    };
    place.set((runtime, share));
    READ_COUNT.store(at + 1, Relaxed);
}

/// The owner: of what is read of a sector the shares in these places, into `room` for its record. Its bytes, None: no room.
pub(super) fn write(read: Range<usize>, room: &mut [u8]) -> Option<usize> {
    let read = READ.get(read)?.iter().map(Cell::get);
    let named = read.filter_map(|(runtime, share)| {
        let key = leave::key_of(runtime);
        if key.is_none() {
            count(&NAMELESS);
        }
        key.map(|key| (key, share))
    });
    pack(room, named)
}

/// Write `modules`, each its key and its share, into `room`, their count first; the bytes, None: no room.
pub(super) fn pack(room: &mut [u8], modules: impl Iterator<Item = (u64, f32)>) -> Option<usize> {
    let (number, rest) = room.split_first_chunk_mut()?;
    let mut places = rest.chunks_exact_mut(TOLD_BYTES);
    let mut told = 0u32;
    for (key, share) in modules {
        let (to_key, to_share) = places.next()?.split_at_mut(size_of_val(&key));
        to_key.copy_from_slice(&key.to_le_bytes());
        to_share.copy_from_slice(&share.to_bits().to_le_bytes());
        told += 1;
    }
    *number = told.to_le_bytes();
    Some(number.len() + told as usize * TOLD_BYTES)
}

/// What `pack` wrote at the beginning of `bytes`, without the count, and what comes behind it; None: it is cut short.
pub(super) fn split(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut from = Reader(bytes);
    let count = from.word()? as usize;
    Some((from.bytes(count.checked_mul(TOLD_BYTES)?)?, from.0))
}

/// The modules in what `split` found: the key and the share of each.
pub(super) fn unpack(told: &[u8]) -> impl Iterator<Item = (u64, f32)> + '_ {
    told.chunks_exact(TOLD_BYTES).filter_map(|own| {
        let mut from = Reader(own);
        Some((from.long()?, f32::from_bits(from.word()?)))
    })
}

/// Every PC, the owner too: its record of the sector `sector`, which has an owner, is done here and says `told` (`split`).
pub(super) fn tell(sector: u64, told: &[u8]) {
    for (key, share) in unpack(told) {
        count(&TOLD);
        SUM.store(built::more(SUM.load(Relaxed), key, u64::from(share.to_bits()), gate::tick()), Relaxed);
        match leave::here(key).filter(|own| local::sector_key(own.value()) == sector) {
            Some(own) => {
                let was_broken = is_told_broken(own, sector);
                keep(runtime_of(own), sector, share);
                if was_broken != share.is_sign_negative() {
                    idles::changes(own, key, !was_broken);
                }
                stock::works_out_anew(own);
            }
            None => count(&MISSING),
        }
    }
}

/// Every PC: from now on somebody decides for the sector `sector`; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object`, with the portable key `key`, is in the sector `sector` that begins.
pub(super) fn begin(sector: u64, key: u64, object: Address) {
    let Some(kind) = Kind::of(object) else { return };
    let share = now_of(object, kind);
    if !is_same(share, WHOLE) {
        keep(runtime_of(object), sector, share);
        BEGUN.fetch_add(built::more(0, key, u64::from(share.to_bits()), sector), Relaxed);
    }
}

/// Every PC in the same step: the sector of the live `object` is everybody's, and what its hull says is the same on all. What
/// was not told yet of a module that broke, or that was mended, holds from now on.
pub(super) fn settle(object: Address) {
    let Some(kind) = Kind::of(object) else { return };
    let (sector, share) = (local::sector_key(object.value()), now_of(object, kind));
    let was_broken = is_told_broken(object, sector);
    if was_broken != share.is_sign_negative() {
        let runtime = runtime_of(object);
        keep(runtime, sector, share);
        idles::settles(object, leave::key_of(runtime).unwrap_or(0), !was_broken);
    }
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_wo_asked", &ASKED),
        ("sown_wo_worn", &WORN),
        ("sown_wo_otherwise", &OTHERWISE),
        ("sown_wo_told", &TOLD),
        ("sown_wo_nameless", &NAMELESS),
        ("sown_wo_missing", &MISSING),
        ("sown_wo_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_wo_sum", SUM.load(Relaxed));
    row.hex_u64("sown_wo_begun", BEGUN.load(Relaxed));
}
