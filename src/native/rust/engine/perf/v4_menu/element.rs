//! One element of a panel's tree, and the node its scene draws.
use x4::Address;

/// The node the scene draws; NULL without.
const NODE: usize = 0x8;
/// The element above.
const ABOVE: usize = 0x10;
/// The next one beside it.
const BESIDE: usize = 0x18;
/// The first one below.
const BELOW: usize = 0x20;
/// The time it had last (i32, milliseconds).
const TIME: usize = 0x28;
/// The flags (u16).
const FLAGS: usize = 0x2c;
/// The number of its values (u8).
const VALUES: usize = 0x2f;
/// Where they begin, without and with a component's head.
const FIRST_VALUE: [usize; 2] = [0x30, 0x58];
/// Bytes of one value: its name (27 bits), then at +8 what it is.
const VALUE_BYTES: usize = 0x10;
/// A value's name.
const VALUE_NAME: u32 = 0x07ff_ffff;

/// The flags.
pub(super) mod flag {
    /// A component: slides and a time of its own.
    pub const COMPONENT: u16 = 1;
    /// On in a part of the time only.
    pub const LIMITS: u16 = 2;
    /// A script with calls in every step.
    pub const SCRIPT: u16 = 0x10;
    /// The script's first call is still to come.
    pub const FIRST_CALL: u16 = 0x20;
    /// It has a start.
    pub const START: u16 = 0x200;
    /// Its end is the usual one (`USUAL_END`).
    pub const NO_END: u16 = 0x400;
    /// Its end is over.
    pub const OVER: u16 = 0x800;
    /// On in this step.
    pub const ON: u16 = 0x1000;
    /// Switched on by its slide.
    pub const WANTED: u16 = 0x2000;
    /// It tells when its play is through.
    pub const TELLS: u16 = 0x4000;
    /// In the list of the changed ones.
    pub const CHANGED: u16 = 0x8000;
}
/// The end of an element without one of its own, in milliseconds.
pub(super) const USUAL_END: i32 = 10_000;

/// A node's byte: the scene walks it.
const NODE_ON: usize = 0x10;
/// A node's byte: it has a place in space.
const NODE_PLACED: usize = 0x11;
/// A node's byte: what it is.
const NODE_KIND: usize = 0x12;
/// A node's byte: what is to be worked out anew (1 what is seen through, 4 the place).
const NODE_ANEW: usize = 0x15b;
/// The kinds the scene's walk puts in a list or keeps: whatever is drawn, cameras, layers.
const DRAWN: [u8; 6] = [2, 3, 4, 5, 8, 9];

/// An element of X4's.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Element(pub Address);

impl Element {
    /// No element.
    pub const NONE: Self = Self(Address::NULL);

    /// There is none.
    pub fn is_none(self) -> bool {
        self.0.is_null()
    }

    /// The element whose address stands at `offset`.
    fn at(self, offset: usize) -> Self {
        Self(self.0.offset(offset).load_plain::<Address>())
    }

    /// The one above.
    pub fn above(self) -> Self {
        self.at(ABOVE)
    }

    /// The next one beside.
    pub fn beside(self) -> Self {
        self.at(BESIDE)
    }

    /// The first one below.
    pub fn below(self) -> Self {
        self.at(BELOW)
    }

    /// Its flags.
    pub fn flags(self) -> u16 {
        self.0.offset(FLAGS).load_plain::<u16>()
    }

    /// One of `flags` is set.
    pub fn is(self, flags: u16) -> bool {
        self.flags() & flags != 0
    }

    /// Its flags become `flags`.
    pub fn set_flags(self, flags: u16) {
        self.0.offset(FLAGS).store_plain(flags);
    }

    /// The time it had last.
    pub fn time(self) -> i32 {
        self.0.offset(TIME).load_plain::<i32>()
    }

    /// Its time becomes `time`.
    pub fn set_time(self, time: i32) {
        self.0.offset(TIME).store_plain(time);
    }

    /// Its value of that name (X4's search: they stand in the names' order).
    pub fn value(self, name: u32) -> Option<i32> {
        let first = self.0.offset(FIRST_VALUE[usize::from(self.flags() & flag::COMPONENT)]);
        let (mut from, mut to) = (0, usize::from(self.0.offset(VALUES).load_plain::<u8>()));
        while from < to {
            let middle = from + (to - from) / 2;
            let value = first.offset(VALUE_BYTES * middle);
            match (value.load_plain::<u32>() & VALUE_NAME).cmp(&name) {
                core::cmp::Ordering::Equal => return Some(value.offset(8).load_plain::<i32>()),
                core::cmp::Ordering::Less => from = middle + 1,
                core::cmp::Ordering::Greater => to = middle,
            }
        }
        None
    }

    /// Its node.
    fn node(self) -> Option<Address> {
        Some(self.0.offset(NODE).load_plain::<Address>()).filter(|node| !node.is_null())
    }

    /// The scene's walk does something with its node beyond its place.
    pub fn drawn(self) -> bool {
        self.node().is_some_and(|node| DRAWN.contains(&node.offset(NODE_KIND).load_plain::<u8>()))
    }

    /// The scene leaves its node out, and all below it. False: it has none, or one that X4 would not bring back whole.
    pub fn hide(self) -> bool {
        let node = self.node().filter(|node| node.offset(NODE_PLACED).load_plain::<u8>() != 0);
        if let Some(node) = node {
            node.offset(NODE_ON).store_plain(0_u8);
        }
        node.is_some()
    }

    /// The scene walks its node again, as X4 does with an element that comes on: all places below are worked out anew.
    pub fn show(self) {
        if let Some(node) = self.node().filter(|_| self.is(flag::ON)) {
            node.offset(NODE_ON).store_plain(1_u8);
            node.offset(NODE_ANEW).store_plain(node.offset(NODE_ANEW).load_plain::<u8>() | 5);
        }
    }
}
