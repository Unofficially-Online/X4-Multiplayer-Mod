//! An octree of X4's (AI::NavOctreeBuilder makes it): read, copied, and worked out from a shape with X4's own code.
use x4::Address;
use x4::crt::CBlock;
use x4::data::object_nav_octree_builder as builder;
use x4::data::{allocator, memory, nav_octree_builder, std_string};
use x4::{image, mem};

use super::shapes::{BOUNDS_AT, ENTRY, ENTRY_PLACE, GEOMETRY_MESH, GEOMETRY_NAME, Key, PART, PARTS_AT};

/// Bytes of X4's octree: a count of its users, the origin at +0x10, the size at +0x20, the cells' vector at +0x28,
/// the depth at +0x40. READING of the end of NavOctreeBuilder (0x1094220 to 0x109431e), as is the rest below.
const OCTREE: usize = 0x50;
/// The word the origin begins at.
const ORIGIN: usize = 2;
/// The word with the size, in its lower half.
const SIZE: usize = 4;
/// The word with the begin of the cells; the end and the room's end follow.
const CELLS: usize = 5;
/// The word with the depth, in its lowest byte.
const DEPTH: usize = 8;
/// Bytes of a cell.
const CELL: usize = 12;
/// Bytes of cells at most, as the octrees' digest takes them.
const CELLS_MAX: usize = 64 << 20;
/// X4's vectors: memory of this size and more begins with the address it was given at.
const LARGE: usize = 0x1000;

/// In X4's builder: the smallest cell, 6.25 m.
const SMALLEST: usize = 0x18;
/// Its bit field of the finest level.
const FIELD: usize = 0x80;
/// Its lists of cells, a vector a level.
const LEVELS: usize = 0x90;
/// How many.
const LEVEL_COUNT: usize = 10;
/// The functions in the builder's table. X4 calls slots 1 to 4; one missing here is read from behind the table.
const SLOTS: usize = 5;
/// Bytes of a geometry X4's part loop looks at: up to the end of the name.
const GEOMETRY: usize = GEOMETRY_NAME + 0x20;
/// The same in words.
const GEOMETRY_WORDS: usize = GEOMETRY / 8;

/// X4's NavOctreeBuilder: the builder; the new octree.
type MakeFn = extern "C" fn(usize) -> usize;
/// X4's SMem::Allocate: the size, three it does not use, the alignment.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> usize;
/// X4's memory for a vector: the size.
type RoomFn = extern "C" fn(usize) -> usize;
/// X4's free.
type FreeFn = extern "C" fn(usize);
/// A function in a table X4 calls through.
type Slot = extern "C" fn(usize, usize) -> usize;

/// The parts of X4 used here.
#[derive(Clone, Copy)]
pub(super) struct X4Side {
    /// NavOctreeBuilder.
    pub(super) make: MakeFn,
    /// The builder's slot 2: the parts' meshes into the bit field.
    pub(super) fill: usize,
    /// Memory for an octree.
    pub(super) allocate: AllocateFn,
    /// Memory for its cells.
    pub(super) room: RoomFn,
    /// Gives either back.
    pub(super) free: FreeFn,
}

impl X4Side {
    /// X4's own.
    pub(super) fn of_x4() -> Self {
        Self {
            make: nav_octree_builder::proposed::function::MAKE.as_c_fn(),
            fill: builder::proposed::function::BUILD.entry().value(),
            allocate: memory::function::ALLOCATE.as_c_fn(),
            room: allocator::proposed::function::ALLOCATE.as_c_fn(),
            free: image::address(memory::proposed::rva::FREE).as_c_fn().expect("octree_store: X4's free"),
        }
    }

    /// Give back the memory of X4's vector at `vector`.
    fn drop_vector(&self, vector: Address) {
        let [begin, _, end] = vector.load_plain::<[usize; 3]>();
        if begin != 0 {
            let large = end.wrapping_sub(begin) >= LARGE;
            (self.free)(if large { Address::new(begin - 8).load_plain::<usize>() } else { begin });
        }
    }
}

/// An octree of our own. A copy is the same block; `free` it once.
#[derive(Clone, Copy)]
pub(super) struct Tree {
    /// The octree without its cells: no users, nothing X4 leaves unset.
    head: [u64; OCTREE / 8],
    /// The cells' bytes, in words.
    cells: Option<CBlock<u32>>,
    /// How many words.
    count: usize,
}

impl Tree {
    /// A copy of X4's `octree`; None: there is none, or it does not look like one.
    pub(super) fn of_x4(octree: usize) -> Option<Self> {
        if octree == 0 {
            return None;
        }
        let own = Address::new(octree).load_plain::<[u64; OCTREE / 8]>();
        let [begin, end] = [own[CELLS] as usize, own[CELLS + 1] as usize];
        let bytes = end.checked_sub(begin).filter(|&bytes| bytes <= CELLS_MAX && bytes % CELL == 0)?;
        let mut head = [0; OCTREE / 8];
        head[ORIGIN..SIZE].copy_from_slice(&own[ORIGIN..SIZE]);
        head[SIZE] = own[SIZE] & 0xffff_ffff;
        head[DEPTH] = own[DEPTH] & 0xff;
        let cells = if bytes == 0 {
            None
        } else {
            let cells = CBlock::<u32>::allocate(bytes / 4)?;
            mem::own_copy(cells.as_ptr().cast(), mem::own_slice(begin as *const u8, bytes));
            Some(cells)
        };
        Some(Self { head, cells, count: bytes / 4 })
    }

    /// A new octree of X4's with the same content; 0: X4 has no memory.
    pub(super) fn for_x4(&self, x4: &X4Side) -> usize {
        let octree = (x4.allocate)(OCTREE, 0, 0, 0, 0x10);
        if octree == 0 {
            return 0;
        }
        let mut head = self.head;
        if let Some(cells) = self.cells {
            let begin = (x4.room)(self.count * 4);
            if begin == 0 {
                (x4.free)(octree);
                return 0;
            }
            mem::own_copy(begin as *mut u8, mem::own_slice(cells.as_ptr().cast(), self.count * 4));
            let end = (begin + self.count * 4) as u64;
            head[CELLS..DEPTH].copy_from_slice(&[begin as u64, end, end]);
        }
        Address::new(octree).store_plain(head);
        octree
    }

    /// The same content.
    pub(super) fn is(&self, other: &Self) -> bool {
        let cells = |own: &Self| own.cells.map(|cells| mem::own_slice(cells.as_ptr().cast(), own.count * 4));
        self.head == other.head && cells(self) == cells(other)
    }

    /// Its bytes.
    pub(super) const fn bytes(&self) -> u64 {
        self.count as u64 * 4
    }

    /// Give the memory back.
    pub(super) fn free(self) {
        if let Some(cells) = self.cells {
            cells.free();
        }
    }
}

/// Work the octree of `key` out with X4's code, on whatever thread this is: with a builder of our own, and stand-ins for
/// the object and its geometries, so that nothing of X4's world is read. X4's code loads the mesh files.
pub(super) fn work_out(x4: &X4Side, key: &Key) -> Option<Tree> {
    let count = key.with(|words| (words.len() - PARTS_AT) / PART);
    let own = [builder::proposed::SIZE as usize / 8, count * ENTRY, count * GEOMETRY_WORDS];
    let block = CBlock::<u64>::allocate(own.iter().sum())?;
    let [at, entries, geometries] =
        [0, own[0], own[0] + own[1]].map(|word| block.as_ptr() as usize + word * 8);
    let [no, yes] = [nothing as Slot as usize, yes as Slot as usize];
    let table: [usize; SLOTS] = [no, no, x4.fill, yes, yes];
    block.with_mut(|all| {
        all.fill(0);
        let (head, rest) = all.split_at_mut(own[0]);
        let (to_entries, to_geometries) = rest.split_at_mut(own[1]);
        head[0] = table.as_ptr() as u64;
        head[builder::proposed::OBJECT / 8] = (&raw const STAND_IN) as u64;
        head[SMALLEST / 8] = u64::from(6.25f32.to_bits());
        head[builder::PARTS / 8] = entries as u64;
        head[builder::PARTS_END / 8] = geometries as u64;
        head[builder::PARTS_CAPACITY / 8] = geometries as u64;
        key.with(|words| {
            head[builder::WITH_TRIGGER_PARTS / 8] = words[0];
            let bounds = &words[BOUNDS_AT..PARTS_AT];
            head[builder::BOUNDS / 8..][..bounds.len()].copy_from_slice(bounds);
            for (i, part) in words[PARTS_AT..].chunks_exact(PART).enumerate() {
                let entry = &mut to_entries[i * ENTRY..][..ENTRY];
                entry[0] = (geometries + i * GEOMETRY) as u64;
                entry[ENTRY_PLACE..].copy_from_slice(&part[2..]);
                let geometry = &mut to_geometries[i * GEOMETRY_WORDS..][..GEOMETRY_WORDS];
                geometry[GEOMETRY_MESH / 8] = part[0];
                geometry[GEOMETRY_NAME / 8..].copy_from_slice(&STAND_IN_NAME);
            }
        });
    });
    let octree = (x4.make)(at);
    let made = Tree::of_x4(octree);
    let field = Address::new(at + FIELD).load_plain::<usize>();
    if field != 0 {
        (x4.free)(field);
    }
    for level in 0..LEVEL_COUNT {
        x4.drop_vector(Address::new(at + LEVELS + level * 24));
    }
    if octree != 0 {
        x4.drop_vector(Address::new(octree + CELLS * 8));
        (x4.free)(octree);
    }
    block.free();
    made
}

/// Slots 0 and 1 of the builder's table: nothing to destroy, the parts are there already.
extern "C" fn nothing(_: usize, _: usize) -> usize {
    0
}

/// Slots 3 and 4, asked for eight cells that are done: whether eight full ones become one, and whether empty ones go.
/// X4's own builder has one function there that says yes.
extern "C" fn yes(_: usize, _: usize) -> usize {
    1
}

/// X4's text "octree", in the text itself.
const STAND_IN_NAME: [u64; 4] =
    [u64::from_le_bytes(*b"octree\0\0"), 0, 6, std_string::proposed::INLINE_CAPACITY as u64];
/// The same for X4 to point at.
static NAME: [u64; 4] = STAND_IN_NAME;

/// X4 names the object in one warning ("Invalid voxel index"): it asks the object itself, by slot 0x12f0 / 8, and its
/// part at +0x30, by slot 4. The stand-in answers both with NAME, and has ID 0.
#[repr(C)]
struct StandIn {
    /// The object's table.
    table: &'static [Slot; 0x12f0 / 8 + 1],
    /// Its runtime ID.
    id: u64,
    /// Not looked at.
    gap: [u64; 4],
    /// At +0x30: a part with a table of its own.
    named: &'static [Slot; 5],
}

/// See `StandIn`.
static STAND_IN: StandIn =
    StandIn { table: &[copy_name; 0x12f0 / 8 + 1], id: 0, gap: [0; 4], named: &[give_name; 5] };

/// Slot 0x12f0 / 8: write the name to `out`.
extern "C" fn copy_name(_: usize, out: usize) -> usize {
    Address::new(out).store_plain(NAME);
    out
}

/// Slot 4: where the name is.
extern "C" fn give_name(_: usize, _: usize) -> usize {
    NAME.as_ptr() as usize
}
