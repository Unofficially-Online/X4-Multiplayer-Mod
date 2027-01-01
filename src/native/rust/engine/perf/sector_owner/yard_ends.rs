//! WHEN THE STAGES OF WHAT IS BUILT END, TOLD WITH THE HAND-OVER OF A SECTOR.
//! A slot of a yard or a station builds in stages, and how long one takes hangs on the drones at work there. X4 deals a
//! station's drones out to its slots as they come home and works the end of the stage out anew (READING: 0x4d9b50, 0x3a2fd0,
//! 0x39cfe0). In a sector with an owner each PC's X4 does that by itself, with drones that only its own world has. While the
//! owner decides nothing comes of it: it tells which stage is over (`built`). But a sector that opens goes on by each PC's own
//! times, and nobody had told them the owner's.
//! MEASURED, s3-0553h-25-ring (0553h): the yard 1bb63 was built in under an owner from 6,079 on and was everybody's from 8,028
//! to 8,097. From 7,880 on the stages of the two PCs ended at other times. At the end of the game every stage that went on
//! there ended at another time on each PC, by up to 32 seconds, and its slots had other numbers of drones. In 9,629 its next
//! owner told that a frigate was finished; on the other PC that slot was a stage behind, so the frigate was finished on one PC
//! alone, its crew took nine shared numbers there, and the game parted. That the slot went on in the open steps on one PC only
//! is INFERENCE: nothing counts what X4 does there.
//! So the owner tells with the last record of a hand-over (`travel`) what each slot does that every PC knows, since when, until
//! when, whether it stands still, and how many drones of which kind work there; of whom the drones are, how many of them are
//! out; and when X4 looks at the station's slots next. Every PC, the owner too, sets that in the record's step.
//! THE DRONES IN FLIGHT. X4 has a traffic for those of a slot, and gives each drone back to its station as the last flight of
//! it ends, by an event. Where one PC has nine in flight and another ten they would be apart again by one, for good. So all
//! traffic of these slots ends in that step, at once, and its drones are given back to nobody (`traffic::keeps_drones`); what
//! is told is what there is. The same goes for the drones of a deal or of a repair that this PC alone had in flight and that
//! ended in the hand-over: each that came home went to a slot there, on the owner's PC alone (READING). Then X4 begins the traffic
//! of each slot anew. NOT SEEN BY A PLAYER BUT FOR THIS: the building drones at a yard fly out anew as its sector is handed
//! over.
//! A slot that went on between the owner's word and the step of it did so on every PC, by a record of its own. It has the
//! drones that were told, and its new stage lasts as long as X4 says for these (`sown_ye_moved`).
//! NOT COVERED: a sector whose owner has left the game (nobody tells), a ship that builds and flies over a border, and what
//! comes home in the steps between the hand-over and the opening. The last shows in `sown_ye_open_sum`.
//!
//! `sown_ye_set`: slots set, and `sown_ye_sum`: to what. `sown_ye_moved`: see above. `sown_ye_open_sum`: what the slots of a
//! sector do, until when and with which drones, as it opens: all four the same on every PC. `sown_ye_else`: slots that ended
//! otherwise or had other drones here: each PC's own number, and above 0 this stands. `sown_ye_gone`: told ones that are not
//! here, and `sown_ye_broken`: what could not be told or read. Both have to be 0.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, image, lockstep, mem, registry};

use super::events::count;
use super::stores::{self, Thing, Things};
use super::values::Reader;
use super::{books, built, leave, local, pending, pieces, trade, traffic};

/// X4 ends the traffic of a slot: the slot, whether at once.
type ShutFn = extern "C" fn(Address, u8);
/// X4 begins it: the slot, the list of the wares it takes, what is built, since when.
type StartFn = extern "C" fn(Address, Address, Address, f64);
/// What is built in a slot: the slot, where to write it.
type BuiltFn = extern "C" fn(Address, Address) -> Address;
/// Whose drones build in a module: the module, where to write it, whether only one that is there already.
type GiverFn = extern "C" fn(Address, Address, u8) -> Address;
/// How long the stage of a slot takes with its drones, in seconds.
type LengthFn = extern "C" fn(Address) -> f64;
/// X4 is to look at the slots of a station: the station, when (below 0: in a minute or so, unless it does before), whether in any
/// case.
type LookFn = extern "C" fn(Address, f64, u8);
/// Which kind of event it is (`books::KIND`).
type KindFn = extern "C" fn(Address) -> i32;

/// See `ShutFn`.
const SHUT: u32 = 0x39_24f0;
/// See `StartFn`.
const START: u32 = 0x39_23a0;
/// See `BuiltFn`.
const BUILT: u32 = 0x38_b570;
/// See `GiverFn`.
const GIVER: u32 = 0x3a_2ef0;
/// See `LengthFn`.
const LENGTH: u32 = 0x38_ce10;
/// See `LookFn`.
const LOOK: u32 = 0x42_8800;
/// They with the SHA-256 of their first bytes, so many, the same on 9.00 and 634655.
const CALLED: [(u32, u32, &CStr); 6] = [
    (SHUT, 16, c"57bc55f0ff6d435673baea8b33c95db421dd346cf666a303f86e15252b67a07a"),
    (START, 16, c"ac2cc25bc28e2c5ec5c83d501c26e39b715893aeca049ffda2d7b6f9027bee7c"),
    (BUILT, 16, c"0e2766cea121da3343097395b93ca39e0292a2f861ac8f621ed1554531e63a27"),
    (GIVER, 16, c"5348c6e5d788eff4c9b3a2f93434ed4b22fef6669e332e25d54c5a1e4b941237"),
    (LENGTH, 16, c"40313b7a51cb55a7b5de28fa87076346f1e6dee572914aea607464ff1bce59dd"),
    (LOOK, 14, c"8a5988b5084ed23684dd1490e7eba0733f5beca384eb52e683c83602b8440a4f"),
];

/// A slot: the number of its traffic, 0: none;
const TRAFFIC: usize = 0x200;
/// X4's list of the drones that work there, by their macro;
const DRONES: usize = 0x210;
/// since when its stage goes on, when that ends, and since when it stands still, below 0: it does not;
const TIMES: usize = 0x250;
/// and the wares it takes.
const TAKES: usize = 0x328;
/// The number of the kind of X4's event of a station that is to look at its slots (0x3f5fb0),
const LOOKS: i32 = 0x20d;
/// and of the one of a drone that has come home (0x89fd10),
pub(super) const RETURNS: i32 = 0x196;
/// in which its macro stands.
pub(super) const RETURNED: usize = 0x18;
/// No time.
const NEVER: f64 = -1.0;
/// So many ships and stations have drones at work in one sector, at most.
const GIVERS: usize = 256;

/// See the head of this file.
static SET: AtomicU64 = AtomicU64::new(0);
/// See there.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See there.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// See there.
static OPEN_SUM: AtomicU64 = AtomicU64::new(0);
/// See there.
static ELSE: AtomicU64 = AtomicU64::new(0);
/// See there.
static GONE: AtomicU64 = AtomicU64::new(0);
/// See there.
static BROKEN: AtomicU64 = AtomicU64::new(0);

/// What the owner tells of a slot, besides its key and its drones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot {
    /// The key of the ship or station whose drones work there; 0: nobody's.
    pub(super) giver: u64,
    /// See `built::progress`.
    pub(super) progress: u64,
    /// See `TIMES`.
    pub(super) times: [u64; 3],
    /// Not 0: X4 has a traffic for the drones.
    pub(super) flies: u64,
}

/// Another session begins.
pub(super) fn forget() {
    [&SET, &SUM, &MOVED, &OPEN_SUM, &ELSE, &GONE, &BROKEN].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// X4's functions are the known ones.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, bytes, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), bytes, digest)
    })
}

/// X4's function at the 9.00 address `rva`.
fn function<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("yard_ends: X4's own function")
}

/// Write `longs` into `out`; the bytes, None: no room.
fn put(longs: &[u64], out: &mut [u8]) -> Option<usize> {
    let room = out.get_mut(..size_of_val(longs))?;
    room.chunks_exact_mut(size_of::<u64>())
        .zip(longs)
        .for_each(|(to, own)| to.copy_from_slice(&own.to_le_bytes()));
    Some(room.len())
}

/// Write the slot with the key `key` and its `drones` into `out`; the bytes, None: no room.
pub(super) fn write_slot(key: u64, own: &Slot, drones: &[Thing], out: &mut [u8]) -> Option<usize> {
    let used = stores::write_one(key, drones, out)?;
    let [begun, ends, stands] = own.times;
    Some(used + put(&[own.giver, own.progress, begun, ends, stands, own.flies], out.get_mut(used..)?)?)
}

/// The next slot in `from`, its key and its drones, which go into `drones`; None: the bytes are not whole.
pub(super) fn read_slot(from: &mut Reader<'_>, drones: &mut Things) -> Option<(u64, Slot)> {
    let key = stores::read_one(from, drones)?;
    let [giver, progress] = [from.long()?, from.long()?];
    let times = [from.long()?, from.long()?, from.long()?];
    Some((key, Slot { giver, progress, times, flies: from.long()? }))
}

/// So many drones of a kind are out when `out` were, `in_flight` of these in traffic that ends, and `at_work` in slots whose
/// traffic begins anew.
pub(super) fn out_then(out: u32, in_flight: u32, at_work: u32) -> u32 {
    out.saturating_sub(in_flight).saturating_add(at_work)
}

/// When a stage ends that began at `times` and lasts `seconds`; what stands still goes on standing still.
pub(super) fn lasts([begun, _, stands]: [u64; 3], seconds: f64) -> [u64; 3] {
    [begun, (f64::from_bits(begun) + seconds).to_bits(), stands]
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The ships and stations with holds among the objects `list`.
fn holders(list: &[Cell<u64>]) -> impl Iterator<Item = Address> {
    let all = list.iter().map(Cell::get).filter(|&own| trade::holds::is_holder(own));
    all.filter_map(registry::find).map(Address::of)
}

/// The drones at work in the live `slot`, into `drones`; None: it is no list, or one of them has no name.
fn drones_at(slot: Address, drones: &mut Things) -> Option<()> {
    *drones = Things::new();
    let mut add = |own: Address, many: u32| {
        many == 0
            || stores::name_of(own)
                .and_then(|name| drones.thing(name))
                .map(|thing| thing.all = many)
                .is_some()
    };
    stores::walk(slot.offset(DRONES), &mut add).then_some(())
}

/// The ship or station whose drones work in the live `slot`; None: nobody's.
fn giver_of(slot: Address) -> Option<Address> {
    let module = built::module_of(slot);
    if module.is_null() {
        return None;
    }
    let room = [Cell::new(Address::NULL)];
    function::<GiverFn>(GIVER)(module, Address::new(room.as_ptr().expose_provenance()), 0);
    Some(room[0].get()).filter(|own| !own.is_null())
}

/// The live `slot` has a traffic.
fn flies(slot: Address) -> bool {
    slot.offset(TRAFFIC).load_plain::<u64>() != 0
}

/// The owner, with the last record of a hand-over: what the slots do of the objects `list` of its sector, into `out`; the
/// bytes, None: no room.
pub(super) fn write(list: &[Cell<u64>], out: &mut [u8]) -> Option<usize> {
    let mut piece = pieces::Writing::bare(out);
    piece.part(|room| write_slots(list, room))?;
    piece.part(|room| write_looks(list, room))?;
    piece.end(|room| write_givers(list, room))
}

/// See `write`: the slots.
fn write_slots(list: &[Cell<u64>], out: &mut [u8]) -> Option<usize> {
    let mut drones = Things::new();
    let mut used = 0;
    for (slot, key) in holders(list).flat_map(built::common_slots) {
        if drones_at(slot, &mut drones).is_none() {
            count(&BROKEN);
            continue;
        }
        let giver = giver_of(slot).and_then(|own| leave::key_with_drones(runtime_of(own))).unwrap_or(0);
        let own = Slot {
            giver,
            progress: built::progress_of(slot),
            times: slot.offset(TIMES).load_plain::<[u64; 3]>(),
            flies: flies(slot).into(),
        };
        used += write_slot(key, &own, drones.all(), out.get_mut(used..)?)?;
    }
    Some(used)
}

/// See `write`: when X4 looks at the slots of each station that has some.
fn write_looks(list: &[Cell<u64>], out: &mut [u8]) -> Option<usize> {
    let mut used = 0;
    for station in holders(list).filter(|&own| built::common_slots(own).next().is_some()) {
        let Some(key) = leave::key_with_drones(runtime_of(station)) else { continue };
        let due = books::due(station, LOOKS).unwrap_or(NEVER);
        used += put(&[key, due.to_bits()], out.get_mut(used..)?)?;
    }
    Some(used)
}

/// See `write`: what each has whose drones work in these slots, and how many of them are out.
fn write_givers(list: &[Cell<u64>], out: &mut [u8]) -> Option<usize> {
    let slots =
        || holders(list).flat_map(built::common_slots).filter_map(|(slot, _)| Some((slot, giver_of(slot)?)));
    let mut givers = [Address::NULL; GIVERS];
    let mut many = 0;
    for (_, giver) in slots() {
        if givers[..many].contains(&giver) {
            continue;
        }
        let Some(room) = givers.get_mut(many) else {
            count(&BROKEN);
            break;
        };
        *room = giver;
        many += 1;
    }
    let mut used = 0;
    for &giver in &givers[..many] {
        let Some((key, mut things)) =
            leave::key_with_drones(runtime_of(giver)).zip(stores::with_builders(giver))
        else {
            count(&BROKEN);
            continue;
        };
        let mut counts = |own: Address, in_flight: u32, at_work: u32| {
            if let Some(thing) = stores::name_of(own).and_then(|name| things.thing(name)) {
                thing.out = out_then(thing.out, in_flight, at_work);
            }
        };
        traffic::builders_of(giver, |own, many| counts(own, many, 0));
        pending::events(giver, |event, _| {
            if books::of_class::<KindFn>(event, books::KIND)(event) == RETURNS {
                counts(event.offset(RETURNED).load_plain::<Address>(), 1, 0);
            }
        });
        for (slot, _) in slots().filter(|&(slot, own)| own == giver && flies(slot)) {
            stores::walk(slot.offset(DRONES), &mut |own, many| {
                counts(own, 0, many);
                true
            });
        }
        used += stores::write_one(key, things.all(), out.get_mut(used..)?)?;
    }
    Some(used)
}

/// Every PC, the owner too, in the step a sector is handed over and behind all that ends in it: the slots are what `bytes` of
/// `write` say.
pub(super) fn set(bytes: &[u8]) {
    if !bytes.is_empty() && set_all(bytes).is_none() {
        count(&BROKEN);
    }
}

/// See `set`; None: the bytes are not whole.
fn set_all(bytes: &[u8]) -> Option<()> {
    let mut from = Reader(bytes);
    let mut part = || {
        let bytes = from.word()? as usize;
        from.bytes(bytes)
    };
    let (slots, looks) = (part()?, part()?);
    let givers = from.0;
    let now = built::now()?;
    let mut told = Things::new();
    // First all traffic ends: what a PC has there is its own.
    let mut from = Reader(slots);
    while !from.0.is_empty() {
        let (key, _) = read_slot(&mut from, &mut told)?;
        if let Some(slot) = built::slot_of(key) {
            local::by_some(|| function::<ShutFn>(SHUT)(slot, 1));
        }
    }
    let mut from = Reader(givers);
    while !from.0.is_empty() {
        let key = stores::read_one(&mut from, &mut told)?;
        let Some(giver) = leave::here(key) else {
            count(&GONE);
            continue;
        };
        traffic::keeps_drones(giver, now);
        books::cancel(giver, &[RETURNS]);
        if let Some(own) = stores::counted(giver) {
            stores::put_all(giver, own.all(), told.all());
        }
    }
    let mut from = Reader(slots);
    while !from.0.is_empty() {
        let (key, own) = read_slot(&mut from, &mut told)?;
        match built::slot_of(key) {
            Some(slot) => set_slot(slot, key, &own, told.all()),
            None => count(&GONE),
        }
    }
    let mut from = Reader(looks);
    while !from.0.is_empty() {
        let (key, due) = (from.long()?, f64::from_bits(from.long()?));
        if let Some(station) = leave::here(key) {
            looks_at(station, key, due, now);
        }
    }
    Some(())
}

/// Every PC in the same step: the live `slot` with the key `key` is as `told`, with these `drones`.
fn set_slot(slot: Address, key: u64, told: &Slot, drones: &[Thing]) {
    let mut own = Things::new();
    if drones_at(slot, &mut own).is_none() {
        return count(&BROKEN);
    }
    let mut is_else = false;
    stores::each_apart(own.all(), drones, true, |_, wanted| {
        is_else = true;
        match stores::macro_of(wanted.name) {
            Some(thing) => stores::number_at(slot.offset(DRONES), thing).store_plain::<u32>(wanted.all),
            None => count(&BROKEN),
        }
    });
    let progress = built::progress_of(slot);
    let times = slot.offset(TIMES);
    let before = times.load_plain::<[u64; 3]>();
    let then = if progress == told.progress {
        told.times
    } else {
        count(&MOVED);
        if built::builds(progress) { lasts(before, function::<LengthFn>(LENGTH)(slot)) } else { before }
    };
    times.store_plain(then);
    if built::builds(progress) && told.flies != 0 {
        let room = [Cell::new(Address::NULL)];
        function::<BuiltFn>(BUILT)(slot, Address::new(room.as_ptr().expose_provenance()));
        built::with_word(key, progress, || {
            function::<StartFn>(START)(slot, slot.offset(TAKES), room[0].get(), f64::from_bits(then[0]));
            0
        });
    }
    ELSE.fetch_add((is_else || before != then).into(), Relaxed);
    count(&SET);
    let [begun, ends, stands] = then;
    let work = drones.iter().fold(progress, |sum, own| lockstep::mix(sum ^ own.name ^ u64::from(own.all)));
    SUM.fetch_add(lockstep::seed(key, work, begun, ends, stands, 0), Relaxed);
}

/// Every PC in the same step: X4 looks at the slots of the live `station` with the key `key` when its owner's would have, which
/// was `due`, and when a stage there ends. Not before `now`.
fn looks_at(station: Address, key: u64, due: f64, now: f64) {
    let look = function::<LookFn>(LOOK);
    books::cancel(station, &[LOOKS]);
    built::with_word(key, 0, || {
        if due > NEVER {
            look(station, due.max(now), 1);
        } else {
            look(station, NEVER, 0);
        }
        0
    });
    for (slot, _) in built::common_slots(station).filter(|&(slot, _)| built::builds(built::progress_of(slot)))
    {
        let [_, ends, stands] = slot.offset(TIMES).load_plain::<[u64; 3]>().map(f64::from_bits);
        if ends > NEVER && stands <= NEVER {
            look(station, ends.max(now), 1);
        }
    }
}

/// Every PC, in the step a sector with the objects `list` opens: what its slots do from here on.
pub(super) fn opens(list: &[Cell<u64>]) {
    let mut drones = Things::new();
    for station in holders(list) {
        for (slot, key) in built::common_slots(station) {
            let is_list = drones_at(slot, &mut drones).is_some();
            let mark = |sum: u64, own: &Thing| sum.wrapping_add(lockstep::mix(own.name ^ u64::from(own.all)));
            let work = drones.all().iter().fold(u64::from(is_list), mark);
            let [begun, ends, stands] = slot.offset(TIMES).load_plain::<[u64; 3]>();
            let own = lockstep::seed(key, built::progress_of(slot), begun, ends, stands, work);
            OPEN_SUM.fetch_add(own, Relaxed);
        }
    }
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ye_set", SET.load(Relaxed)).hex64("sown_ye_sum", SUM.load(Relaxed));
    row.u64("sown_ye_moved", MOVED.load(Relaxed)).hex64("sown_ye_open_sum", OPEN_SUM.load(Relaxed));
    row.u64("sown_ye_else", ELSE.load(Relaxed));
    row.u64("sown_ye_gone", GONE.load(Relaxed)).u64("sown_ye_broken", BROKEN.load(Relaxed));
}
