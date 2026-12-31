//! The view scenes' numbers and records (C's view_scenes/types.h): the table entry, the scene name X4's
//! constructor takes, the diagnostic ask rows.
use x4::c::Opaque;
use x4::data::{cluster, physics_scene, sector, zone};
use x4::{Address, CText, Cell};

use super::c_api::{TABLE_SCENES, VIEW_POINTS_MAX};

/// Table entries: B and the new scenes, one per sector other than view point 1's and as many again that rest
/// (C's VSC_ENTRIES).
pub const ENTRIES: usize = TABLE_SCENES + 1;
/// Ticks a released scene waits before another sector may take it, unless it is empty (C's VSC_GRACE).
pub const GRACE_TICKS: u64 = 600;
/// The three sizes X4 passes when it makes a scene, used for the new ones (C's VSC_BODIES).
pub const BODY_CAPACITY: u32 = physics_scene::proposed::BODY_CAPACITY;
/// Bytes of a scene object, as X4 allocates one (rid_allocate(0x50) in C).
pub const SCENE_BYTES: usize = physics_scene::proposed::SIZE as usize;
/// Ask rows kept (C's VSC_ASK_ROWS).
pub const ASK_ROWS: usize = 24;
/// X4 frames kept per ask row (C's VSC_ASK_FRAMES).
pub const ASK_FRAMES: usize = 12;
/// Bytes of a row's cue text, terminator included.
pub const CUE_BYTES: usize = 56;
/// Bytes of the walking character's frame stub (vsc_fpc_frame_stub_bytes' answer).
pub const FRAME_STUB_BYTES: usize = 48;

/// The sector class X4's ancestor search takes (sector of an object).
pub const SECTOR: i32 = sector::CLASS_ID;
/// The zone class (zone of an object).
pub const ZONE: i32 = zone::CLASS_ID;
/// The cluster class (an anchor move inside one cluster is a rebase).
pub const CLUSTER: i32 = cluster::proposed::CLASS_CLUSTER as i32;

/// A scene X4 answers for a zone, by slot 943 (Zone's and Highway's get_physics_scene).
pub type ZoneAnswer = extern "C" fn(Opaque) -> Opaque;
/// X4's step of one scene (UniverseFrameUpdate's Scene::Step).
pub type SceneStep = extern "C" fn(Opaque, f64);

/// One scene of the table, or A's pin (C's vsc_entry_t). The frame thread writes it at the latch; X4's threads
/// read `sector` (and then `scene`) in slot 943's answer, so `sector` is stored last, after a barrier.
#[repr(C)]
pub struct Entry {
    /// The physics scene.
    pub scene: Cell<Address>,
    /// The sector it serves (NULL: free); published last.
    pub sector: Cell<Address>,
    /// The view point holding it at the last latch (NULL: nobody).
    pub point: Cell<Address>,
    /// The tick it was given back (0: held or never used).
    pub released: Cell<u64>,
    /// The sector it served last, from its release on.
    pub left: Cell<Address>,
    /// The holder's view point index.
    pub view: Cell<u32>,
}
x4::cell_struct!(Entry { scene, sector, point, released, left, view });

impl Entry {
    /// A zeroed entry (C's memset).
    pub const fn empty() -> Self {
        Self {
            scene: Cell::new(Address::NULL),
            sector: Cell::new(Address::NULL),
            point: Cell::new(Address::NULL),
            released: Cell::new(0),
            left: Cell::new(Address::NULL),
            view: Cell::new(0),
        }
    }

    /// Zero every field, in C's field order (C's memset of the record).
    pub fn clear(&self) {
        self.scene.set(Address::NULL);
        self.sector.set(Address::NULL);
        self.point.set(Address::NULL);
        self.released.set(0);
        self.left.set(Address::NULL);
        self.view.set(0);
    }
}

/// The scene's name as X4's constructor takes it: an inline std::string (C's vsc_name_t).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SceneName {
    /// The characters, inline.
    pub text: [u8; 16],
    /// Characters used.
    pub size: u64,
    /// Inline capacity.
    pub capacity: u64,
}

impl SceneName {
    /// "Cutscene", as X4 names its B.
    pub const CUTSCENE: Self = Self { text: *b"Cutscene\0\0\0\0\0\0\0\0", size: 8, capacity: 15 };
}

/// One diagnostic row: X4 answered a slot's scope with the wrong scene (C's vsc_ask).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Ask {
    /// The tick it was asked at.
    pub tick: u64,
    /// The zone's runtime ID.
    pub zone: u64,
    /// The sector's runtime ID.
    pub sector: u64,
    /// The runtime ID of the scope's player's own sector.
    pub own: u64,
    /// The slot scope it was asked in.
    pub scope: u32,
    /// 1: view point 1's sector (home), 0: another.
    pub home: u32,
    /// X4 frames kept in `rva`.
    pub frames: u32,
    /// X4's own answer: "none", "A", "B" or "other".
    pub native: CText,
    /// The running script's cue name, terminated.
    pub cue: [u8; CUE_BYTES],
    /// The X4 frames' RVAs.
    pub rva: [u32; ASK_FRAMES],
}

impl Ask {
    /// A zeroed row (C's memset).
    pub const EMPTY: Self = Self {
        tick: 0,
        zone: 0,
        sector: 0,
        own: 0,
        scope: 0,
        home: 0,
        frames: 0,
        native: CText::NULL,
        cue: [0; CUE_BYTES],
        rva: [0; ASK_FRAMES],
    };
}

/// The table size as C's arrays declare it: B and the table's new scenes C, D, E...
const _: () = assert!(TABLE_SCENES == ENTRIES - 1);
/// A scene for every other view point and one more for each that moves away.
const _: () = assert!(ENTRIES >= 2 * (VIEW_POINTS_MAX - 1));
