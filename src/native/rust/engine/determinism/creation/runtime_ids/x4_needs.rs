//! Return sites and route display bounds used while loading.

/// Junction constructor after assigning its runtime ID.
pub const JUNCTION: u32 = 0x5c0017;
/// Component allocator which also creates display instances.
pub const LOAD_STACK: u32 = x4::data::component::proposed::rva::CONSTRUCTOR_ASSIGN_RETURN;
/// First byte of the map route display.
pub const ROUTE_LO: u32 = 0xde4310;
/// Last byte of the map route display.
pub const ROUTE_HI: u32 = 0xde49f9;
/// The course route's return from the galaxy search.
pub const COURSE_RETURN: u32 = 0xa32fe3;
/// An object's action container after assigning one action's runtime ID (made at the first ask; a client's own
/// message listener or UI asks it during a load too).
pub const ACTION_ID: u32 = 0x350ecb;
/// The allocator of the parts an object's attention change makes (under SetAttention's handler, among other askers):
/// a load walks its stack so that a view object's parts take that object's list there too.
pub const ATTENTION_PART: u32 = 0x116922d;
/// UI element constructor and display instance factory before the first frame.
pub const DISPLAY_PATH: [u32; 6] = [LOAD_STACK, 0x7429dc, 0x80d42e, 0x8e26ca, 0x86936c, 0xaf0fc0];
