//! Radar layout checked at arm by the scan and unit maker pins in the kept site code.
//! The checker and both constant implementations have independent byte pins.

/// Component virtual method used by the containment checker.
pub const CONTAIN_SLOT: usize = 616;
/// Component virtual method testing membership in a class enum.
pub const IS_CLASS_SLOT: usize = 573;
/// Byte offset of the 32-bit word holding class 0x49 in a component class table.
pub const RADAR_CLASS_WORD: usize = 16;
/// Bit shift of the two-bit entry for class 0x49 within that word.
pub const RADAR_CLASS_SHIFT: u32 = 18;
/// Object flags read by the scan before the unit call.
pub const FLAGS: usize = 0x1e4;
/// Objects skipped by the scan.
pub const SKIP: u32 = 0x20000;
/// First critical section and distance to the next.
pub const LOCKS: usize = 0x88;
/// Size of one bucket lock.
pub const LOCK_STRIDE: usize = 0x28;
/// First tree in the worker.
pub const TREES: usize = 0x2890;
/// Distance between bucket trees.
pub const TREE_STRIDE: usize = 0x40;
/// Object identifier and tree root offsets.
pub const ID: usize = 8;
/// Root pointer within a tree.
pub const ROOT: usize = 8;
/// Child pointers, key and value in a node.
pub const LEFT: usize = 8;
/// Right subtree.
pub const RIGHT: usize = 16;
/// Lookup key.
pub const KEY: usize = 32;
/// Unit returned by the lookup.
pub const UNIT: usize = 40;
/// Retired flag checked on an existing unit by the pinned unit maker.
pub const RETIRED: usize = 0x5c;
