//! What the module takes from X4 9.00 (Anark, X4's UI engine): its functions, and where a panel, a component's record
//! and a list keep their words. Read in the walk (0x1399c40), the panel's update (0x138f2c0) and the scene's
//! (0x13aa510, 0x13ab690, 0xaf8760). An element's words are in `element.rs`.
use x4::facts::{Function, Site, SiteKind};

/// X4's walk over a panel's elements: panel's scene part, first element, time.
pub(super) static WALK: Function = Function::new(
    0x0139_9c40,
    0x20,
    c"f1dab7026e2d9766968166e135e63c22eed0c04179c72b04c4a692f7a2fa9ce7",
    c"v4_menu.walk",
);
/// The end of X4's test before the walk, and its one call.
pub(super) static CALL_BLOCK: Function = Function::new(
    0x0138_f460,
    0x20,
    c"b9589809b617803bc9ecea5f1f7bf73017c0c26e605bf774baf33bdf503a220f",
    c"v4_menu.walk_call",
);
/// That call.
pub(super) static CALL: Site = Site::new(0x0138_f477, &[], None, WALK_RVA, SiteKind::Call, 0);
/// The walk's address in 9.00.
const WALK_RVA: u32 = 0x0139_9c40;
/// X4's end of an element and all below it.
pub(super) static END: Function = Function::new(
    0x0139_9f90,
    0x20,
    c"d9c56623049fe9e11ee77a0c235cc9997ca51f78190747679b5e5ff8fbbc9d39",
    c"v4_menu.end",
);
/// X4's push on a panel's list: the list, the element's place.
pub(super) static PUSH: Function = Function::new(
    0x0139_42c0,
    0x40,
    c"cac22b1e16e74916913ed1b6513c15377ab0b22440390b19e64a1b0f81e4f3f4",
    c"v4_menu.push",
);
/// X4's change of an element's flags (the scene part's slot 20).
pub(super) static SET_FLAG: Function = Function::new(
    0x0139_9920,
    0x40,
    c"c2f6d00e9294e0eb926ea6e9c310957efa6970c4ed2f2581e680d12d4cbf9e39",
    c"v4_menu.set_flag",
);
/// X4's hand-over of a panel's changed elements to the scene's nodes (the scene's slot 13).
pub(super) static TAKE: Function = Function::new(
    0x013a_b690,
    0x40,
    c"2e9074f5fd7a939b5db9abcd6bd8648685bcc1eeba3fdac042e91ac2dc5cfbe2",
    c"v4_menu.take",
);
/// Its place in the scene's table.
pub(super) const TAKE_SLOT: usize = 13 * 8;
/// X4's walk over the scene's nodes (the scene's slot 12), for the clock.
pub(super) const NODES: u32 = 0x00af_8760;
/// Its place in the scene's table.
pub(super) const NODES_SLOT: usize = 12 * 8;

/// In the walk: `mov edx, [start time's name]` and `cmp eax, [end time's name]`, offset and the opcode's two bytes.
pub(super) const NAMES: [(usize, [u8; 2]); 2] = [(0x104, [0x8b, 0x15]), (0x16b, [0x3b, 0x05])];

/// A panel's scene part: the walk's first argument.
pub(super) const PART: usize = 0x298;
/// In it: the panel.
pub(super) const PART_PANEL: usize = 0x8;
/// Its table's place for `SET_FLAG`.
pub(super) const PART_SET_FLAG: usize = 0xa0;
/// A panel's first element.
pub(super) const ROOT: usize = 0x2a8;
/// A panel's table: its lists, its components' manager.
pub(super) const PANEL_LISTS: usize = 0xf0;
/// The manager.
pub(super) const PANEL_COMPONENTS: usize = 0x48;
/// The manager's table: a component's record; back to a slide (component, slide, tell); a component's time for the panel's.
pub(super) const COMPONENT_RECORD: usize = 0x8;
/// Back to a slide.
pub(super) const COMPONENT_SLIDE: usize = 0x10;
/// Its time.
pub(super) const COMPONENT_TIME: usize = 0x50;

/// A record's length of a play, in milliseconds.
pub(super) const RECORD_LENGTH: usize = 0x44;
/// What makes the panel's time the component's.
pub(super) const RECORD_OFFSET: usize = 0x48;
/// How it plays: bits 0 and 1 the number of plays (0 for ever), 4 there and back, 8 begins now, 0x20 stands still.
pub(super) const RECORD_PLAY: usize = 0x50;

/// The panel's lists: every one 0x40 bytes, the array at +0x20, its room, its count.
pub(super) mod list {
    /// The changed elements.
    pub const CHANGED: usize = 0;
    /// The elements that are on.
    pub const ON: usize = 0x40;
    /// Those that came on in this walk.
    pub const CAME: usize = 0x80;
    /// Components that left a slide.
    pub const LEFT_SLIDE: usize = 0x100;
    /// Components that got a slide.
    pub const NEW_SLIDE: usize = 0x140;
    /// In a list: the array.
    pub const FIRST: usize = 0x20;
    /// Its room.
    pub const ROOM: usize = 0x28;
    /// Its count.
    pub const COUNT: usize = 0x30;
}
/// A scene's own changed elements, beside the panel's list: the array.
pub(super) const SCENE_CHANGED: usize = 0x150;
/// Their count.
pub(super) const SCENE_CHANGED_COUNT: usize = 0x160;
