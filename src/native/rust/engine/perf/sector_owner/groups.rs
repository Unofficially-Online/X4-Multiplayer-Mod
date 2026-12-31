//! A group of objects X4's scripts keep under a name of a pilot's (`boards`): a leader's escorts (`$escortgroup`), a whole
//! fleet (`$fleet`). How many are in it, and who stands first, says who goes against an attacker. In an owned sector ships
//! join and leave it on the owner's PC alone. So it goes with its pilot, its objects in their order, and every PC, the
//! owner's too, brings its own group to that. Where there is one it stays the same group, for scripts that wait for what
//! happens to its ships hold it. A PC without one makes it, with a number of its own, as the owner's script did.
//! Not covered: a script outside that joins or leaves such a group while its pilot is in an owned sector does so in the
//! group its own PC has.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, image, mem};

use super::events::count;
use super::values::{ALIGNMENT, Maker, Reader, Writer};
use super::wanted::x4s;
use super::{leave, local};

/// A value's type: a group, by the place where those who hold it are counted.
pub(super) const GROUP: u32 = 0x57;
/// In a group: how many hold it,
pub(super) const HOLDERS: usize = 0x20;
/// and its objects, in the order they joined.
const OBJECTS: usize = 0x38;
/// Bytes X4 allocates for one.
const SIZE: usize = 0x90;
/// Objects of a group that is told, at most.
const MOST: usize = 128;

/// (memory): a new group of nobody.
type ConstructFn = extern "C" fn(Address) -> Address;
/// (group, object, room for so many, also when it is in it already): the object is its last one.
pub(super) type JoinFn = extern "C" fn(Address, Address, usize, u8) -> u8;
/// (group, object): it is in it no longer.
pub(super) type PartFn = extern "C" fn(Address, Address);

/// See `ConstructFn`,
const CONSTRUCT: u32 = 0xc9_b080;
/// `JoinFn`
pub(super) const JOIN: u32 = 0xc9_ce30;
/// and `PartFn`.
const PART: u32 = 0xc9_d070;
/// The first 16 bytes of these.
const CALLED: [(u32, &CStr); 3] = [
    (CONSTRUCT, c"654e0ba1917fc1c9abed4afde1d709c3899fbca1e46b95120dae62ef39699124"),
    (JOIN, c"632dbe1b74c7869661d9d3845a5217d681139a31627cffcaf5b3ab23fc783d80"),
    (PART, c"00feedaec99c0cb8b0f8f8946b6df54fb584de6951c5b9dcf0af98fb093bc26e"),
];

/// Groups brought to what the owner told, on every PC the same.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Those a PC had none of.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Objects that left one here,
static PARTED: AtomicU64 = AtomicU64::new(0);
/// and that joined one.
static JOINED: AtomicU64 = AtomicU64::new(0);
/// Objects told that are not here. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);

/// X4's functions this needs are those we know.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// The group a value holds.
fn group_of(held: Address) -> Address {
    Address::new(held.value() - HOLDERS)
}

/// The objects of `group`.
fn objects(group: Address) -> impl ExactSizeIterator<Item = Address> + Clone {
    let [first, end] = group.offset(OBJECTS).load_plain::<[usize; 2]>();
    let count = end.wrapping_sub(first) / size_of::<Address>();
    (0..count).map(move |i| Address::new(first).offset(i * size_of::<Address>()).load_plain::<Address>())
}

/// The group a value holds can be told.
pub(super) fn is_told(held: Address) -> bool {
    !held.is_null() && objects(group_of(held)).len() <= MOST
}

/// Write the objects of the group a value holds; those only this PC has are left out, on every PC.
pub(super) fn write(held: Address, to: &mut Writer<'_>) {
    let mut keys = [0; MOST];
    let mut told = 0;
    for object in objects(group_of(held)) {
        let key = to.key(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
        if let Some((place, key)) = keys.get_mut(told).zip(key) {
            *place = key;
            told += 1;
        }
    }
    to.word(told as u32);
    keys[..told].iter().for_each(|&key| to.long(key));
}

/// The objects of `group` stand as in `all`. X4 takes none that is about to go: the others stand there without it.
fn in_order(group: Address, all: &[Address]) {
    let (mut ordered, mut length) = ([Address::NULL; MOST], 0);
    for &object in all.iter().filter(|&&object| objects(group).any(|own| own == object)) {
        ordered[length] = object;
        length += 1;
    }
    if objects(group).len() == length {
        let first = group.offset(OBJECTS).load_plain::<Address>();
        for (i, &object) in ordered[..length].iter().enumerate() {
            first.offset(i * size_of::<Address>()).store_plain::<Address>(object);
        }
    }
}

/// What changes X4's groups.
#[derive(Clone, Copy)]
pub(super) struct Groups {
    /// A new group in this memory.
    pub(super) construct: fn(Address) -> Address,
    /// See `JoinFn`.
    pub(super) join: JoinFn,
    /// See `PartFn`.
    pub(super) part: PartFn,
    /// The object with this key.
    pub(super) find: fn(u64) -> Option<Address>,
}

impl Groups {
    /// X4's own.
    pub(super) fn ours() -> Self {
        Self {
            construct: |memory| {
                Address::new(local::by_some(|| x4s::<ConstructFn>(CONSTRUCT)(memory).value()))
            },
            join: x4s(JOIN),
            part: x4s(PART),
            find: leave::here,
        }
    }

    /// The group a name holds here (`held`, null: none) has the objects told in `from` from now on. What the name is to
    /// hold: the same, or a new one, held once. None: the words are no group.
    pub(super) fn make(&self, held: Address, maker: &Maker, from: &mut Reader<'_>) -> Option<Address> {
        let told = from.word().map(|told| told as usize).filter(|&told| told <= MOST)?;
        let (mut all, mut here) = ([Address::NULL; MOST], 0);
        for _ in 0..told {
            match (self.find)(from.long()?) {
                Some(object) => {
                    all[here] = object;
                    here += 1;
                }
                None => count(&MISSING),
            }
        }
        let all = &all[..here];
        count(&TOLD);
        let group = if held.is_null() { self.new_one(maker) } else { group_of(held) };
        while let Some(other) = objects(group).find(|object| !all.contains(object)) {
            let before = objects(group).len();
            (self.part)(group, other);
            count(&PARTED);
            if objects(group).len() == before {
                break; // X4 knows better
            }
        }
        for &object in all {
            if !objects(group).any(|own| own == object) {
                (self.join)(group, object, 0, 0);
                count(&JOINED);
            }
        }
        in_order(group, all);
        Some(group.offset(HOLDERS))
    }

    /// A new group, held once.
    fn new_one(&self, maker: &Maker) -> Address {
        let group = (self.construct)((maker.allocate)(SIZE, 0, 0, 0, ALIGNMENT));
        group.offset(HOLDERS).store_plain::<u32>(1);
        count(&MADE);
        group
    }
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_gr_told", &TOLD),
        ("sown_gr_made", &MADE),
        ("sown_gr_parted", &PARTED),
        ("sown_gr_joined", &JOINED),
        ("sown_gr_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
