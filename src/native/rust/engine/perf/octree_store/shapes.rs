//! The shapes of the session: what X4 collected of an object, and the octree that gives.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::crt::CBlock;
use x4::data::object_nav_octree_builder::proposed::{BOUNDS_SIZE, PART_SIZE};
use x4::data::std_string;
use x4::sync::SrwLock;
use x4::{Address, Cell, lockstep, mem};

use super::tree::Tree;

/// Shapes kept at most: the busiest save asks for 114 octrees at once.
pub(super) const ROOM: usize = 512;
/// Bytes of octrees kept at most; the busiest save's are 94 MB.
pub(super) const BYTES_MAX: u64 = 256 << 20;
/// Parts of one object, at most.
const PARTS_MAX: u32 = 1 << 16;

/// Words of a key before its parts: the flag, then the bounds.
pub(super) const BOUNDS_AT: usize = 1;
/// Words of the bounds.
pub(super) const BOUNDS: usize = BOUNDS_SIZE as usize / 8;
/// Where the parts begin.
pub(super) const PARTS_AT: usize = BOUNDS_AT + BOUNDS;
/// Words of a part: the handle of its mesh file, a number made of its name, its place.
pub(super) const PART: usize = 2 + PLACE;
/// Words of a place.
pub(super) const PLACE: usize = 8;
/// In X4's entry of a part, the word the place begins at (the first is the geometry, the second unused).
pub(super) const ENTRY_PLACE: usize = 2;
/// Words of X4's entry of a part.
pub(super) const ENTRY: usize = PART_SIZE as usize / 8;
/// In a geometry: the handle of its mesh file. READING of X4's part loop (0x1096260).
pub(super) const GEOMETRY_MESH: usize = 0x30;
/// In a geometry: its name. READING as above.
pub(super) const GEOMETRY_NAME: usize = 0x78;
/// Bytes of a name looked at.
const NAME: usize = 64;

/// What X4 collected of an object: all an octree depends on. A copy is the same block; `free` it once.
#[derive(Clone, Copy)]
pub(super) struct Key {
    /// The flag, the bounds, the parts.
    words: CBlock<u64>,
    /// How many words.
    count: usize,
    /// A number made of them: different numbers, different keys.
    mark: u64,
}

impl Key {
    /// The key of `count` parts at `parts` (our copy of X4's entries) in the bounds at `bounds`; None: no parts, or one
    /// of their geometries cannot be read.
    pub(super) fn read(parts: usize, count: u32, bounds: usize, flag: u32) -> Option<Self> {
        if count == 0 || count > PARTS_MAX || parts == 0 || bounds == 0 {
            return None;
        }
        let entries = mem::own_slice(parts as *const u8, count as usize * PART_SIZE as usize);
        let bounds = mem::own_slice(bounds as *const u8, BOUNDS * 8);
        let words = CBlock::<u64>::allocate(PARTS_AT + count as usize * PART)?;
        let read = words.with_mut(|to| {
            to[0] = u64::from(flag & 1);
            copy_words(&mut to[BOUNDS_AT..PARTS_AT], bounds);
            entries.chunks_exact(PART_SIZE as usize).zip(to[PARTS_AT..].chunks_exact_mut(PART)).all(
                |(entry, part)| {
                    let mut own = [0u64; ENTRY];
                    copy_words(&mut own, entry);
                    let geometry = Address::new(own[0] as usize);
                    let (Some(mesh), Some(name)) =
                        (geometry.offset(GEOMETRY_MESH).read::<u64>(), name(geometry.offset(GEOMETRY_NAME)))
                    else {
                        return false;
                    };
                    part[0] = mesh;
                    part[1] = name;
                    part[2..].copy_from_slice(&own[ENTRY_PLACE..]);
                    true
                },
            )
        });
        if !read {
            words.free();
            return None;
        }
        Some(Self::of(words, PARTS_AT + count as usize * PART))
    }

    /// The key whose words are the first `count` of `words`.
    pub(super) fn of(words: CBlock<u64>, count: usize) -> Self {
        let mark = words.with(|all| all[..count].iter().fold(0, |mark, word| lockstep::mix(mark ^ word)));
        Self { words, count, mark }
    }

    /// Its words.
    pub(super) fn with<R>(&self, body: impl FnOnce(&[u64]) -> R) -> R {
        self.words.with(|all| body(&all[..self.count]))
    }

    /// A key of its own with the same words.
    fn again(&self) -> Option<Self> {
        let words = CBlock::<u64>::allocate(self.count)?;
        words.with_mut(|to| self.with(|from| to[..from.len()].copy_from_slice(from)));
        Some(Self { words, ..*self })
    }

    /// The same words.
    fn is(&self, other: &Self) -> bool {
        self.mark == other.mark && self.count == other.count && self.with(|own| other.with(|its| own == its))
    }

    /// Give the memory back.
    pub(super) fn free(self) {
        self.words.free();
    }
}

/// Copy `from` into `to`, eight bytes a word.
fn copy_words(to: &mut [u64], from: &[u8]) {
    for (word, bytes) in to.iter_mut().zip(from.chunks_exact(8)) {
        let mut own = [0u8; 8];
        own.copy_from_slice(bytes);
        *word = u64::from_le_bytes(own);
    }
}

/// A number made of X4's text at `text`.
fn name(text: Address) -> Option<u64> {
    let [length, room] = text.offset(std_string::SIZE).read::<[usize; 2]>()?;
    let text =
        if room > std_string::proposed::INLINE_CAPACITY as usize { text.read::<Address>()? } else { text };
    let mut bytes = [0u8; NAME];
    let length = length.min(NAME);
    if !text.read_into(&mut bytes[..length]) {
        return None;
    }
    let mut words = [0u64; NAME / 8];
    copy_words(&mut words, &bytes);
    Some(words.iter().fold(length as u64, |mark, word| lockstep::mix(mark ^ word)))
}

/// Names a shape for the session. 0: none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ticket(pub(crate) u64);

/// How far a shape is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// No shape.
    Free,
    /// Nobody has begun.
    Wanted,
    /// A helper works it out.
    Helper,
    /// X4's own call works it out.
    Here,
    /// The octree is there.
    Ready,
}

/// One shape.
#[derive(Clone, Copy)]
struct Shape {
    /// How far it is.
    state: State,
    /// Its ticket: counts up, so the smallest is the oldest.
    ticket: Ticket,
    /// When it was last asked for.
    used: u64,
    /// What X4 collected.
    key: Option<Key>,
    /// The octree.
    tree: Option<Tree>,
}

impl Shape {
    /// No shape.
    const FREE: Self = Self { state: State::Free, ticket: Ticket(0), used: 0, key: None, tree: None };

    /// Empty the slot; the bytes of its octree.
    fn clear(&mut self) -> u64 {
        let own = core::mem::replace(self, Self::FREE);
        if let Some(key) = own.key {
            key.free();
        }
        own.tree.map_or(0, |tree| {
            let bytes = tree.bytes();
            tree.free();
            bytes
        })
    }
}

/// What became of a wish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// The shape is new.
    New,
    /// It was there.
    Known,
    /// There is no room.
    Full,
}

/// What X4's call gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Taken {
    /// An octree of its own.
    Copy(usize),
    /// It works the shape out itself.
    Yours,
    /// A helper is at it.
    Wait,
}

/// All shapes, behind one lock.
pub(super) struct Shapes {
    /// Holds for `all`.
    lock: SrwLock,
    /// The slots.
    all: Cell<[Shape; ROOM]>,
    /// Counts tickets and uses.
    clock: AtomicU64,
    /// Bytes of the octrees kept.
    bytes: AtomicU64,
}

impl Shapes {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            lock: SrwLock::new(),
            all: Cell::new([Shape::FREE; ROOM]),
            clock: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
        }
    }

    /// `body` with all slots.
    fn with<R>(&self, body: impl FnOnce(&mut [Shape]) -> R) -> R {
        self.lock.with_exclusive(|| self.all.with_mut(body))
    }

    /// `body` with the shape of `ticket`.
    fn at<R>(&self, ticket: Ticket, body: impl FnOnce(&mut Shape) -> R) -> Option<R> {
        self.with(|all| {
            all.iter_mut().find(|shape| shape.state != State::Free && shape.ticket == ticket).map(body)
        })
    }

    /// The next number.
    fn tick(&self) -> u64 {
        self.clock.fetch_add(1, Relaxed) + 1
    }

    /// Bytes of the octrees kept.
    pub(super) fn bytes(&self) -> u64 {
        self.bytes.load(Relaxed)
    }

    /// Somebody will want the shape `key`, which this takes.
    pub(super) fn ask(&self, key: Key) -> Asked {
        let now = self.tick();
        let asked = self.with(|all| {
            if let Some(shape) = all.iter_mut().find(|shape| shape.key.is_some_and(|own| own.is(&key))) {
                shape.used = now;
                return Asked::Known;
            }
            let Some(at) = all.iter().position(|shape| shape.state == State::Free).or_else(|| oldest(all))
            else {
                return Asked::Full;
            };
            self.bytes.fetch_sub(all[at].clear(), Relaxed);
            all[at] =
                Shape { state: State::Wanted, ticket: Ticket(now), used: now, key: Some(key), tree: None };
            Asked::New
        });
        if asked != Asked::New {
            key.free();
        }
        asked
    }

    /// The ticket of the shape `key`.
    pub(super) fn find(&self, key: &Key) -> Option<Ticket> {
        self.with(|all| {
            all.iter().find(|shape| shape.key.is_some_and(|own| own.is(key))).map(|shape| shape.ticket)
        })
    }

    /// The oldest shape nobody has begun, begun by a helper; the key is the caller's to free.
    pub(super) fn begin_next(&self) -> Option<(Ticket, Key)> {
        self.with(|all| {
            let shape = all
                .iter_mut()
                .filter(|shape| shape.state == State::Wanted)
                .min_by_key(|shape| shape.ticket.0)?;
            let key = shape.key.as_ref().and_then(Key::again)?;
            shape.state = State::Helper;
            Some((shape.ticket, key))
        })
    }

    /// X4's call is at the shape of `ticket`; `copy` makes an octree for it, 0 when it cannot.
    pub(super) fn take(&self, ticket: Ticket, copy: impl FnOnce(&Tree) -> usize) -> Taken {
        let now = self.tick();
        self.at(ticket, |shape| match (shape.state, &shape.tree) {
            (State::Helper, _) => Taken::Wait,
            (State::Ready, Some(tree)) => {
                shape.used = now;
                match copy(tree) {
                    0 => Taken::Yours,
                    octree => Taken::Copy(octree),
                }
            }
            _ => {
                shape.state = State::Here;
                Taken::Yours
            }
        })
        .unwrap_or(Taken::Yours)
    }

    /// The shape of `ticket` is `made`, which this takes; None: it could not be made, and is forgotten.
    pub(super) fn finish(&self, ticket: Ticket, made: Option<Tree>) {
        let mut left = made;
        self.with(|all| {
            let Some(at) = all.iter().position(|shape| shape.state != State::Free && shape.ticket == ticket)
            else {
                return;
            };
            if all[at].state == State::Ready {
                return;
            }
            let Some(tree) = left.take() else {
                all[at].clear();
                return;
            };
            self.bytes.fetch_add(tree.bytes(), Relaxed);
            all[at].tree = Some(tree);
            all[at].state = State::Ready;
            while self.bytes() > BYTES_MAX
                && let Some(old) = oldest(all).filter(|&old| old != at)
            {
                self.bytes.fetch_sub(all[old].clear(), Relaxed);
            }
        });
        if let Some(tree) = left {
            tree.free();
        }
    }

    /// `body` with the octree of `ticket`, when it is there.
    pub(super) fn look<R>(&self, ticket: Ticket, body: impl FnOnce(&Tree) -> R) -> Option<R> {
        self.at(ticket, |shape| shape.tree.as_ref().map(body)).flatten()
    }

    /// Forget all shapes. What a helper is at finds no slot when it is done, and goes.
    pub(super) fn clear(&self) {
        self.with(|all| {
            for shape in all {
                self.bytes.fetch_sub(shape.clear(), Relaxed);
            }
        });
    }
}

/// The finished shape not asked for the longest.
fn oldest(all: &[Shape]) -> Option<usize> {
    all.iter()
        .enumerate()
        .filter(|(_, shape)| shape.state == State::Ready)
        .min_by_key(|(_, shape)| shape.used)
        .map(|(at, _)| at)
}
