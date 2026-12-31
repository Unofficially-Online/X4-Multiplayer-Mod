//! Return sites and route display bounds used while loading.

/// Junction constructor after assigning its runtime ID.
pub const JUNCTION: u32 = 0x5c0017;
/// Component allocator which also creates display instances.
pub const LOAD_STACK: u32 = x4::data::component::proposed::rva::CONSTRUCTOR_ASSIGN_RETURN;
/// First byte of the map route display.
pub const ROUTE_LO: u32 = 0xde4310;
/// Last byte of the map route display.
pub const ROUTE_HI: u32 = 0xde49f9;
/// A search for a way across sectors joins one of its ends to a highway: from its Junction's constructor.
pub const SEARCH_JUNCTION: u32 = 0x5c7a99;
/// What joins two things (a ship and a dock's bay), after assigning its runtime ID.
pub const CONNECTION: u32 = x4::data::connection::proposed::rva::MAKE_ASSIGN_RETURN;
/// Every place where X4 gives a number to one half of what ties two things together. The last one is in the action that begins
/// a walk: the half of the place somebody sets out for.
pub const TIES: [u32; 5] = [0x99_7168, CONNECTION, 0xaa_f8bf, 0xaa_fcec, 0xbf_f82f];
/// And to what waits for an animation to be over: of a ship's state, of something that opens, starts or stops, of a cockpit, of
/// a bay's fence, of a dock's door.
pub const WAITERS: [u32; 12] = [
    0x41_7e55, 0x41_81ab, 0x41_87c5, 0x73_ab96, 0x73_abfc, 0xbd_0385, 0xbd_03e0, 0x116_d9f0, 0x116_e158,
    0x116_e538, 0x116_e608, 0x116_ea00,
];
/// And to every shape physics works with: of a thing's body, of a search's ball or box, of who walks. All four of X4's makers of
/// one call the same constructor (0xc0010).
pub const SHAPES: [u32; 1] = [0xc_0039];
/// And to every sensor, which feels who comes into a ball around something: a mine, a machine that takes wrecks apart, a zone,
/// what an explosion hurts. All four of X4's makers of one call the same constructor (0x879c70).
pub const SENSORS: [u32; 1] = [0x87_9c88];
/// And to every controller that moves something along its way: from the three constructors of X4's NavigationController. X4
/// makes one when somebody asks for it first (0x6e0160).
pub const MOVERS: [u32; 3] = [0xea_4a77, 0xea_4c7b, 0xea_4f1a];
/// And to every listener of a zone's mass traffic, which hears of its units and is no source of events itself.
pub const LISTENERS: [u32; 2] = [0x82_ff74, 0x83_08bf];
/// And to every unit that moves a part of a thing as its animation says. X4 has one maker of them (0x115e370).
pub const UNITS: [u32; 1] = [ATTENTION_PART];
/// And to every group of a script, whichever action makes it: X4 has one maker of them (0xc9b080), but for those of a save.
pub const GROUPS: [u32; 1] = [0xc9_b0d9];
/// The camera of a scene makes the double of somebody who calls (0x10d5f90, the event createCharacter): behind the call of the maker.
pub const DOUBLE_OF_A_SCENE: u32 = 0x10d_6e18;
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
