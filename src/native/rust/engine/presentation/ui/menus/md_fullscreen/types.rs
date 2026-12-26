//! The scene table's entry, the table sizes, our key's numbers and the ids of X4's cutscene key handler.
use x4::data::input_action;
use x4::{Address, Cell};

/// Scenes the table holds (C: MFS_MAX).
pub const SCENES: usize = 16;
/// Cameras one scene's entry remembers (C: MFS_CAMERAS).
pub const CAMERAS: usize = 16;
/// Nodes walked in one of the manager's lists at most (C: MFS_LIST_MAX).
pub const LIST_STEPS: u32 = 256;
/// Nodes visited in a scene's shots tree at most (C: MFS_TREE_MAX).
pub const TREE_STEPS: u32 = 256;
/// Nodes the shots-tree walk keeps waiting (C's stack[64]).
pub const TREE_STACK: usize = 64;
/// Our hide entry's priority, above every shot's 100 (C: MFS_HIDE_PRIORITY).
pub const HIDE_PRIORITY: u32 = 0x7fff_ffff;
/// The ID our key object carries at its +8, which the activity tree orders by (C: MFS_KEY_ID).
pub const KEY_ID: u32 = 0xffff_fff0;

/// The ids X4's cutscene and cinematic-camera handlers take: the map key, Escape, target lock, letterbox,
/// the cinematic camera's four channels, switch channel and channel lock (C: mfs_key_ids).
pub const KEY_IDS: [u32; 10] = [
    input_action::proposed::MAP,
    input_action::proposed::STOP_CUTSCENE,
    input_action::proposed::CINEMATIC_CAMERA_LOCK_TARGET,
    input_action::proposed::LETTERBOX,
    input_action::proposed::CINEMATIC_CAMERA_FIRST,
    input_action::proposed::CINEMATIC_CAMERA_FIRST + 1,
    input_action::proposed::CINEMATIC_CAMERA_FIRST + 2,
    input_action::proposed::CINEMATIC_CAMERA_FIRST + 3,
    input_action::proposed::CINEMATIC_CAMERA_SWITCH_CHANNEL,
    input_action::proposed::CINEMATIC_CAMERA_LOCK,
];

/// True for the cinematic-camera ids registered permanently on GameClient::OnInputAction (0x122c070) rather
/// than by MFS_ENTER on MFS_KEY (0x10f2180) (C: mfs_key_is_client).
pub fn is_client_key(id: i32) -> bool {
    i64::from(id) == i64::from(input_action::proposed::CINEMATIC_CAMERA_LOCK_TARGET)
        || i64::from(id) == i64::from(input_action::proposed::CINEMATIC_CAMERA_SWITCH_CHANNEL)
}

/// One scene: a full-screen cutscene, its owner and the cameras hidden on this client (C's mfs_t). The frame
/// thread writes it; the listener reads it from any thread without a lock.
#[repr(C)]
pub struct Scene {
    /// X4's cutscene.
    pub cutscene: Cell<Address>,
    /// The cutscene's ID when it was noted (a freed cutscene's address may come back with another ID).
    pub id: Cell<i32>,
    /// The slot whose cue made it; 0 everybody's.
    pub owner: Cell<u32>,
    /// Cameras hidden so far.
    pub cameras: Cell<u32>,
    /// The entry is taken.
    pub used: Cell<u8>,
    /// Counted once as hidden or shown.
    pub counted: Cell<u8>,
    /// The cameras hidden so far.
    pub camera: Cell<[Address; CAMERAS]>,
}
x4::cell_struct!(Scene { cutscene, id, owner, cameras, used, counted, camera });

impl Scene {
    /// A free entry.
    pub const fn new() -> Self {
        Self {
            cutscene: Cell::new(Address::NULL),
            id: Cell::new(0),
            owner: Cell::new(0),
            cameras: Cell::new(0),
            used: Cell::new(0),
            counted: Cell::new(0),
            camera: Cell::new([Address::NULL; CAMERAS]),
        }
    }

    /// Every field back to zero (C's memset of the entry), in the fields' order.
    pub fn clear(&self) {
        self.cutscene.set(Address::NULL);
        self.id.set(0);
        self.owner.set(0);
        self.cameras.set(0);
        self.used.set(0);
        self.counted.set(0);
        self.camera.set([Address::NULL; CAMERAS]);
    }
}
