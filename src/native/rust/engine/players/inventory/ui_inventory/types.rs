//! The module's own constants: the Lua codec's tags and limits for the drop event, the recorded exports' count.

/// The codec's event kind of the inventory menu's Drop (UIINV_KIND_DROP).
pub const KIND_DROP: u8 = 3;
/// Whole wares staged ahead of the final kind 3 event.
pub const KIND_DROP_PART: u8 = 14;
/// The longest selection and the maximum number of events it needs, including the final event.
pub const DROP_WARES_MAX: usize = 64;
/// Capacity for all parts and the final event.
pub const DROP_EVENTS: usize = 34;
/// The first part starts a new list, later parts append.
pub const TAG_FALSE: u8 = 1;
/// True starts a fresh list of wares for this slot.
pub const TAG_TRUE: u8 = 2;
/// The codec's longest string (its STRING_MAX) (UIINV_WARE_MAX).
pub const WARE_MAX: usize = 64;
/// The most wares one Drop carries: 1 + 2 * wares values stay inside the codec's ITEMS_MAX (UIINV_DROP_WARES).
pub const DROP_WARES: u64 = 15;
/// The codec's tag of nil (UIINV_TAG_NIL).
pub const TAG_NIL: u8 = 0;
/// The codec's tag of a number, a double (UIINV_TAG_NUMBER).
pub const TAG_NUMBER: u8 = 3;
/// The codec's tag of a string (UIINV_TAG_STRING).
pub const TAG_STRING: u8 = 4;
/// The recorded exports (UIINV_CALLS).
pub const CALLS: usize = 11;
/// The open scope's record, its rows and its NUL (UIINV_RECORD_MAX).
pub const RECORD_MAX: usize = 20480;
/// Maximum number of blueprint rows in one purchase.
pub const RECORD_ITEMS: usize = 240;
/// One recorded row's buffer (C's `char row[160]`).
pub const ROW_BYTES: usize = 160;
/// The arming refusal's text buffer (C's `static char text[96]`).
pub const ARM_WHY_BYTES: usize = 96;
/// No guard entry claimed (C's UINT_MAX).
pub const NO_INDEX: u32 = u32::MAX;
