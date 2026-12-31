//! Action classes, animation entries and connection layout for ship parts and crates.

/// TriggerPartAction, including a ship's lift or locker.
pub const TRIGGER: u32 = 0x2b458c8;
/// OpenDoorAction uses the same toggle.
pub const DOOR: u32 = 0x2b45980;
/// State, queued request and number of running animations in one player's entry.
pub const ENTRY: usize = 16;
/// The two animation times.
pub const TIMES: usize = 88;
/// The template pointer of a component.
pub const TEMPLATE: usize = 88;
/// The template's connection records, sorted by hash.
pub const RECORDS: usize = 368;
/// Width of a connection record.
pub const SIZE: usize = 352;
/// Hash of the connection name inside each record.
pub const HASH: usize = 8;

/// OpenCrateAction.
pub const CRATE: u32 = 0x2b5b9d8;
/// OpenLockboxAction.
pub const LOCKBOX: u32 = 0x2ab9b30;
/// ToggleLaserTowerAction. The five devices share one execute.
pub const LASER_TOWER: u32 = 0x2ab9908;
/// ToggleNavBeaconAction.
pub const NAV_BEACON: u32 = 0x2ab9ca0;
/// ToggleResourceProbeAction.
pub const RESOURCE_PROBE: u32 = 0x2ab9a48;
/// ToggleSatelliteAction.
pub const SATELLITE: u32 = 0x2ab9c00;
/// ToggleSwitchableAction.
pub const SWITCHABLE: u32 = 0x2ab99a8;
/// ToggleMatchSpeedAction.
pub const MATCH_SPEED: u32 = 0x2b848f8;
/// Crate opening method in the supported image.
pub const OPEN: usize = 0x84b190;
/// Vtable index of that method.
pub const SLOT: usize = 905;
/// Wares held by the crate.
pub const WARES: usize = 0x288;
/// Remaining money.
pub const MONEY: usize = 0x290;
/// Bounds of collectible data.
pub const DATA: usize = 0x298;

/// A connection's group identifier.
pub const GROUP: usize = 0x120;
/// Lock byte immediately following the animation count.
pub const LOCKED: usize = ENTRY + 12;
/// List of the player's nearby interactables.
pub const MEMORY: usize = x4::data::player::INTERACTABLES;
/// Two trigger vectors in each node.
pub const LISTS: usize = 24;
/// Distance between consecutive trigger entries.
pub const STRIDE: usize = 104;
