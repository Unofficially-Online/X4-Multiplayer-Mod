//! Offer discovery's numbers (C: offer_discovery/types.h): X4's routine, its layouts and our page.

/// Player slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const PILOT_SLOTS: u32 = 8;
/// X4's offer routine: (offer entry) -> listed; changes the player's offer memory (OFD_FN).
pub const ROUTINE: u32 = 0x114_f180;
/// The universe record (OFD_UNIVERSE) and its player (OFD_PLAYER).
pub const UNIVERSE: u32 = 0x3d1_98f8;
/// The universe's player (OFD_PLAYER).
pub const PLAYER: usize = 0x230;
/// The player's offer memory (OFD_MEMORY).
pub const MEMORY: usize = 0x8_90a0;
/// The memory's vtable slot: has(memory, offer ID) (OFD_MEMORY_HAS).
pub const MEMORY_HAS: usize = 0x30;
/// A component's vtable slot: IsClass(component, class) (OFD_IS_CLASS).
pub const IS_CLASS: usize = 0x11e8;
/// The class a place is tested for (OFD_PLACE_CLASS).
pub const PLACE_CLASS: u32 = 0x5f;
/// The place's flag (the routine) and the entry's (the exports skip such entries) (OFD_FLAG).
pub const FLAG: usize = 0x2e0;
/// The entry's valid word (OFD_ENTRY_VALID).
pub const ENTRY_VALID: usize = 0x08;
/// The entry's place (OFD_ENTRY_PLACE).
pub const ENTRY_PLACE: usize = 0x10;
/// The entry's first two instructions, moved to the trampoline (OFD_HEAD).
pub const HEAD: usize = 6;
/// Their bytes: `mov [rsp+8], rbx; push rdi` (ofd_head).
pub const HEAD_BYTES: [u8; HEAD] = [0x48, 0x89, 0x5c, 0x24, 0x08, 0x57];
/// On the page: the jump to ofd_entry (OFD_STUB).
pub const STUB: usize = 0x00;
/// On the page: the entry's first instructions, then the jump back into X4 (OFD_TRAMPOLINE).
pub const TRAMPOLINE: usize = 0x20;
/// UniverseMapBehavior's accepted-mission loop site (9.00 RVA): `lea r15,[rdi+r8]; test r15,r15` (OFD_MAP_SITE).
pub const MAP_SITE: u32 = 0x0dd_9eb4;
/// Bytes overwritten at `MAP_SITE` (`call rel32; nop2`, OFD_MAP_PATCH).
pub const MAP_PATCH: usize = 7;
/// Original bytes at `MAP_SITE` (`lea r15,[rdi+r8]; test r15,r15`, ofd_map_head).
pub const MAP_HEAD_BYTES: [u8; MAP_PATCH] = [0x4e, 0x8d, 0x3c, 0x07, 0x4d, 0x85, 0xff];
/// On the page: the called stub for `MAP_SITE` -> `ofd_map_mission` (OFD_MAP_STUB).
pub const MAP_STUB: usize = 0x60;
/// Length of the `MAP_STUB` machine code in bytes (OFD_MAP_STUB_SIZE).
pub const MAP_STUB_SIZE: usize = 31;
/// Offers in the manager's list at most (OFD_OFFERS_MAX).
pub const OFFERS_MAX: usize = 4096;
/// Ticks between two passes: one second (OFD_PERIOD).
pub const PERIOD: u64 = 30;
/// The pass's tick within the period (OFD_PHASE).
pub const PHASE: u64 = 13;
/// Our page's size.
pub const PAGE: usize = 0x1000;
/// The bytes written at X4's entry: `jmp rel32`.
pub const PATCH: usize = 5;
