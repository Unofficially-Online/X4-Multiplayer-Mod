//! What the bank writer reads and calls of X4 (9.00 RVAs, relocated per build by `image::address`; read from
//! BuildCache 0x3d4a80..0x3d517f and PropagateCacheFlags 0x3d46b0 with the atlas, 15 Dec).
use x4::data::component;

/// U::Component::PropagateCacheFlags(component, bank, &flags): the one writer of a bank entry.
pub(super) const PROPAGATE_CACHE_FLAGS: u32 = component::function::PROPAGATE_CACHE_FLAGS.rva;
/// ChildBlockIterBegin(container, out) -> out: first element of a bucketed container {bucket, last bucket, index}.
pub(super) const CHILD_BLOCK_ITER_BEGIN: u32 = 0x314fa0;
/// g_BuildCacheTruncStackDepth (u64): truncation marks set on the current path.
pub(super) const TRUNC_STACK_DEPTH: u32 = 0x6cf1d30;
/// g_BuildCacheSpecEntryTotal (u64): entries of every list on the specification stack.
pub(super) const SPEC_ENTRY_TOTAL: u32 = 0x6cf1d38;
/// g_BuildCacheSpecStackDepth (u64): lists on the stack.
pub(super) const SPEC_STACK_DEPTH: u32 = 0x6cf1d40;
/// g_BuildCacheSpecStack: 99 list pointers.
pub(super) const SPEC_STACK: u32 = 0x6cf1d50;
/// g_BuildCacheTruncStack: 99 entry pointers.
pub(super) const TRUNC_STACK: u32 = 0x6cf1a10;
/// g_CacheFlagsNone (u32): the start of a body's due flags.
pub(super) const CACHE_FLAGS_NONE: u32 = 0x3d72b8c;
/// g_CacheFlagsAll: the flags word an attachment is propagated with.
pub(super) const CACHE_FLAGS_ALL: u32 = 0x31bea3c;
/// SMem's sized free (memory, bytes, alignment): BuildCache frees an emptied list's grown entry storage with it
/// (bytes = capacity * 0x20 rounded up to 0x40, alignment 0x40).
pub(super) const SMEM_FREE: u32 = 0x174f74c;
/// The native free BuildCache frees an emptied list itself with.
pub(super) const NATIVE_FREE: u32 = 0x14dbee0;
/// X4's per-thread block: the allocator's set-up byte (+0x310) BuildCache checks before that free.
pub(super) const TLS_ALLOCATOR_READY: usize = 0x310;
/// IsClass(component, class) -> bool: vtable slot 573 (+0x11e8).
pub(super) const IS_CLASS_SLOT: usize = 573;

/// Component: parent (+0x70), as SubCacheSpecCountUp walks it.
pub(super) const PARENT: usize = 0x70;
/// Component: attachments container (+0xa0).
pub(super) const ATTACHMENTS: usize = 0xa0;
/// Component: own specification list (+0xd8).
pub(super) const SPEC_LIST: usize = 0xd8;
/// Component: view cache of bank 0 (its cached parent first); bank b at + b * 0x80.
pub(super) const VIEW_CACHE: usize = 0xe0;
/// View cache: its dirty flags (u32), the parts PropagateCacheFlags may write.
pub(super) const VIEW_DIRTY: usize = 0x3c;
/// Dirty: the cached parent.
pub(super) const DIRTY_PARENT: u32 = 1;
/// Dirty: the cached children.
pub(super) const DIRTY_CHILDREN: u32 = 2;
/// The flag that asks slot 622 for the attached parts.
pub(super) const DIRTY_ATTACHED: u32 = 0x20;
/// Dirty: either bit on which slot 622 is called.
pub(super) const DIRTY_ANIMATED: u32 = 0x40_0020;
/// Component: view cache children vector of bank 0 (+0xf0 begin, +0xf8 end); bank b at + b * 0x80.
pub(super) const VIEW_CHILDREN: usize = 0xf0;
/// Bytes between the two banks' view caches.
pub(super) const VIEW_BANK_STRIDE: usize = 0x80;
/// Component: pending cache flags (+0x1e0).
pub(super) const PENDING_FLAGS: usize = component::PENDING_CACHE_FLAGS;
/// Component: specifications below (+0x1e8, i32).
pub(super) const SPECS_BELOW: usize = 0x1e8;

/// Specification list: capacity (4 = entries inline at the list).
pub(super) const LIST_CAPACITY: usize = 0x80;
/// Specification list: entry count.
pub(super) const LIST_COUNT: usize = 0x88;
/// Entry size.
pub(super) const ENTRY_SIZE: usize = 0x20;
/// Entry: flags (u32).
pub(super) const ENTRY_FLAGS: usize = 0x4;
/// Entry: class (u32; 0x79 never truncates).
pub(super) const ENTRY_CLASS: usize = 0x8;
/// Entry: truncated (u8).
pub(super) const ENTRY_TRUNC: usize = 0xc;
/// Entry: interval (f64; >= 0 repeating, [-0.5, 0) one-shot, < -0.5 counting up by 0.5).
pub(super) const ENTRY_INTERVAL: usize = 0x10;
/// Entry: last time (f64).
pub(super) const ENTRY_LAST: usize = 0x18;
/// Class value that never truncates.
pub(super) const CLASS_NEVER_TRUNCATES: u32 = 0x79;
/// Entry kind (+0) whose removal resets the component's pending flags.
pub(super) const KIND_CLEARS_PENDING: i32 = 7;
/// A component's local transform (vtable slot 648, +0x1440): PropagateCacheFlags asks it of the component it is given.
pub(super) const LOCAL_TRANSFORM_SLOT: usize = 648;
/// Component::GetLocalTransform: the base (identity and the parent connection; no controller).
pub(super) const COMPONENT_LOCAL_TRANSFORM: u32 = 0x3db640;
/// Positional::GetLocalTransform: asks the movement controller (+0x200) for its transform (controller slot 6).
pub(super) const POSITIONAL_LOCAL_TRANSFORM: u32 = 0x7461c0;
/// Positional: movement controller (+0x200).
pub(super) const MOVEMENT_CONTROLLER: usize = 0x200;
/// Movement controller: its transform (vtable slot 6, +0x30).
pub(super) const CONTROLLER_TRANSFORM_SLOT: usize = 6;
/// Controller transforms known to read only their own controller's state: NavigationController's and
/// StaticMovementController's slot 6. Any other one (the player's controller, whose pose at a time inserts into its own
/// map without a lock; a controller that looks at the player and so asks the player's pose; a routed copy) may reach
/// the player's pose map and is called by one job thread at a time (own-9, u3bwv44s crash).
pub(super) const POSE_SAFE_CONTROLLERS: [u32; 2] = [0xea5a70, 0x10ba20];
/// Movement controller: vtable slot 34 (+0x110), a pose reader of PlayerController that also clears its pose map.
pub(super) const CONTROLLER_SLOT34: usize = 34;
/// PlayerController::vfunc34 (pinned 9.00). PlayerController's routed slots are 6, 7 and 10 only, so slot k's private
/// vtable copies keep this one: it names a player's controller.
pub(super) const PLAYER_CONTROLLER_SLOT34: u32 = 0xd98e50;

/// Positional: macro (+0x60), whose defaults (+0x18) name the part a component turns by its ship's flight (tag
/// 'enginealign': +0x268, null for a model without one).
pub(super) const MACRO: usize = 0x60;
/// Macro: its class's defaults.
pub(super) const MACRO_DEFAULTS: usize = 0x18;
/// Positional defaults: the part of the tag 'enginealign'.
pub(super) const DEFAULTS_ALIGNED_PART: usize = 0x268;
/// Positional: animations (+0x208); X4 turns no part of a component without them.
pub(super) const ANIMATIONS: usize = 0x208;

/// BuildCache's two PropagateCacheFlags call sites must hold X4's direct call for mode 1 (else a join or the store
/// routes them): children, attachments.
pub(super) const PCF_SITES: [u32; 2] = [0x3d4d0a, 0x3d4ea6];

/// Every 9.00 RVA above: one the running build's table does not map and the writer never arms (mod.rs).
pub(super) const RVAS: [(&str, u32); 18] = [
    ("PROPAGATE_CACHE_FLAGS", PROPAGATE_CACHE_FLAGS),
    ("CHILD_BLOCK_ITER_BEGIN", CHILD_BLOCK_ITER_BEGIN),
    ("TRUNC_STACK_DEPTH", TRUNC_STACK_DEPTH),
    ("SPEC_ENTRY_TOTAL", SPEC_ENTRY_TOTAL),
    ("SPEC_STACK_DEPTH", SPEC_STACK_DEPTH),
    ("SPEC_STACK", SPEC_STACK),
    ("TRUNC_STACK", TRUNC_STACK),
    ("CACHE_FLAGS_NONE", CACHE_FLAGS_NONE),
    ("CACHE_FLAGS_ALL", CACHE_FLAGS_ALL),
    ("SMEM_FREE", SMEM_FREE),
    ("NATIVE_FREE", NATIVE_FREE),
    ("COMPONENT_LOCAL_TRANSFORM", COMPONENT_LOCAL_TRANSFORM),
    ("POSITIONAL_LOCAL_TRANSFORM", POSITIONAL_LOCAL_TRANSFORM),
    ("POSE_SAFE_CONTROLLERS[0]", POSE_SAFE_CONTROLLERS[0]),
    ("POSE_SAFE_CONTROLLERS[1]", POSE_SAFE_CONTROLLERS[1]),
    ("PLAYER_CONTROLLER_SLOT34", PLAYER_CONTROLLER_SLOT34),
    ("PCF_SITES[0]", PCF_SITES[0]),
    ("PCF_SITES[1]", PCF_SITES[1]),
];
