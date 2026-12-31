//! The X4 facts of session/join/join_world's Rust that the generated x4 data does not hold yet (class RVAs,
//! field offsets), in this one file: RESHAPE's rule against scattered module-local X4 addresses in new parts.

/// Vtable of the steering model's DockPathBehaviour.
pub const DOCKP_VTABLE: u32 = 0x2c4d850;
/// A new node for X4's map from a shooter to a time (map) -> node ...
pub const NOTICED_NODE: u32 = 0xb31e0;
/// ... a shooter's place in it (map, out {node, new}, root, unused, &shooter) ...
pub const NOTICED_PLACE: u32 = 0x34_5640;
/// ... and the balance after a new one (node).
pub const NOTICED_LEVEL: u32 = 0xb32e0;
/// DockPathBehaviour ends after the shared path fields, before the undock extension.
pub const DOCKP_BYTES: usize = 0xc0;

// admit/ (cx-scripts)
/// Hull bits in a destructible component.
pub const HULL: usize = x4::data::destructible::HULL;
/// Most recent update of a build parent's children.
pub const BUPD_FIELD: usize = x4::data::container::BUILDS_UPDATED_TIME;
/// Time of the last job pass.
pub const JOB_LAST: usize = x4::data::job_engine::LAST_TIME;
/// Cursor string assigned by the job engine.
pub const JOB_CURSOR: usize = x4::data::job_engine::CURSOR;
/// Job engine's running byte.
pub const JOB_RUNNING: usize = x4::data::job_engine::RUNNING;
/// Enabled byte immediately before the job engine's running flag.
pub const JOB_ENABLED: usize = JOB_RUNNING - 1;

/// Start of the four pose vectors for the controller's getter form.
pub fn pose_vectors(form: u32) -> usize {
    if form == 1 {
        x4::data::static_movement_controller::TRANSFORM
    } else {
        x4::data::movement_controller::POSE
    }
}

// admit/ (cx-join3)
/// Source pointer in the global event schedule.
pub const EVQ_SOURCE: usize = x4::data::event_tree_node::proposed::PAYLOAD;
/// Runtime ID of a scheduled source.
pub const EVQ_RUNTIME: usize = x4::data::event_source::proposed::ID;
/// Source's own queue of pending events.
pub const EVQ_QUEUE: usize = x4::data::event_source::QUEUE;
/// First node of a source's queue.
pub const EVQ_FIRST: usize = x4::data::event_queue::FIRST;
/// Event count in the source's queue.
pub const EVQ_LENGTH: usize = x4::data::event_queue::COUNT;
/// The queued event itself.
pub const EVQ_EVENT: usize = x4::data::event_queue_node::EVENT;
/// Scheduled time of the event.
pub const EVQ_TIME: usize = x4::data::event_queue_node::TIME;
/// Current state of an animation unit.
pub const ANIT_CURRENT: usize = 0x28;
/// State key copied to the new animation event.
pub const ANIT_KEY: usize = 0x18;

/// Parent followed by the view publication walk.
pub const WATCH_PARENT: usize = x4::data::component::PARENT.offset;
/// Component ID in an ancestor or a captured bullet.
pub const COMPONENT_ID: usize = x4::data::component::RUNTIME_ID.offset;
/// A specification with no class restriction reaches every descendant.
pub const KS_ANY: u32 = x4::data::component::proposed::CLASS_NONE;
/// First flight word in the bullet's comparison order.
pub const BULLET_FLIGHT: usize = 0x260;
/// Last collision test time, as captured.
pub const BULLET_LAST: usize = x4::data::bullet::LAST_TEST_TIME;
/// Next collision test time, as captured.
pub const BULLET_NEXT: usize = x4::data::bullet::NEXT_TEST_TIME;
/// Flight start time used to pair bullets.
pub const BULLET_START: usize = x4::data::bullet::START_TIME;
/// A burning shot's last damage tick; -1 before the first.
pub const BULLET_CLOCK: usize = x4::data::bullet::LAST_DAMAGE_TIME;
/// Raw view word included in the bullet diagnostic.
pub const BULLET_VIEW: usize = x4::data::component::VIEW_ATTENTION;
/// The bullet's three position words.
pub const BULLET_POSITION: usize = x4::data::bullet::proposed::POSITION;

/// Level written by SetAttention.
pub const ATTENTION: usize = x4::data::component::ATTENTION.offset;
/// Object's next attention refresh, as raw timer bits.
pub const ATTENTION_DUE: usize = x4::data::object::ATTENTION_DUE;
/// Whether SetAttention computes its own level for a request of one.
pub const ATTN_OWN: usize = x4::data::component::IN_UNIVERSE.offset;
/// The level in the first published view.
pub const ATTN_VIEW: usize = x4::data::component::VIEW_ATTENTION;
/// The parent in the first published view.
pub const ATTN_VIEW_PARENT: usize = x4::data::component::VIEW_CACHE;
/// Distance between corresponding words in the two view banks.
pub const ATTN_VIEW_STRIDE: usize = x4::data::component::VIEW_CACHE_STRIDE;
// admit/ (cx-join2)
/// Distance between the critical sections for two consecutive radar buckets.
pub const RADAR_LOCK_STRIDE: usize = x4::data::gravidar::proposed::BUCKET_LOCK_STRIDE as usize;
/// The group's vector of neighbouring group indices.
pub const RADAR_NEIGHBOURS: usize = x4::data::gravidar_zone_group::proposed::NEIGHBOURS;
/// The last word copied with the active unit's three scan times ends at the unit boundary.
pub const RADAR_TIMES_END: usize = super::records::GRAV_BYTES;
/// Bytes of one published pose in each view.
pub const POSE_BYTES: usize = 0x40;
/// The private command list's scan event consists of the vtable and two empty words.
pub const SCAN_EVENT_BYTES: usize = 0x18;
/// One private command node, including both links.
pub const SCAN_POST_BYTES: usize = x4::data::event_system::proposed::COMMAND_NODE_BYTES as usize;
/// Event command kind for a scan.
pub const SCAN_POST_KIND: u64 = 3;
/// The previous node pointer in a ring, also the end pointer in a vector.
pub const RADAR_SECOND_WORD: usize = size_of::<u64>();
/// The capacity pointer of a vector of contacts.
pub const RADAR_CAPACITY: usize = 2 * size_of::<u64>();

// admit/ (cx-join)
/// First route deque in a spline control model.
pub const SPLM_DEQUE: usize = x4::data::spline_flight_control_model::DEQUES;
/// The two deques each occupy five machine words.
pub const DEQUE_SPAN: usize = size_of::<[u64; 5]>();
/// First embedded composite spline.
pub const SPLM_EMBEDDED: usize = x4::data::spline_flight_control_model::proposed::SPLINES;
/// Bytes in each deque block.
pub const SPLM_BLOCK: usize = x4::data::spline_flight_control_model::proposed::DEQUE_ENTRY_SIZE as usize;
/// Size of a CompositeSpline including its two vectors.
pub const COMPOSITE_BYTES: usize = x4::data::composite_spline::proposed::SIZE as usize;
/// Size of a rebuilt event with no payload.
pub const EVQT_BYTES: usize = size_of::<[u64; 3]>();
/// Size of a rebuilt TurretDeactivatedEvent: the turret's runtime ID behind it.
pub const EVQT_TURRET_BYTES: usize = size_of::<[u64; 4]>();

/// The spline in a linear model, after the model's own state.
pub const MODEL_SPLINE: usize = x4::data::flight_control_model::proposed::SPLINE;
/// The model's owning Agent.
pub const MODEL_OWNER: usize = x4::data::flight_control_model::proposed::AGENT;
/// The mapped ID in each FlightPoint or NavPoint.
pub const POINT_REFERENCE: usize = 0x10;
/// Beginning of a point's carried state.
pub const POINT_STATE: usize = x4::data::flight_point::proposed::DATA as usize;
/// The second state range follows the sub-point pointer.
pub const POINT_TAIL: usize = x4::data::flight_point::SUB_POINT + size_of::<usize>();
/// Own-slot turn rates, three adjacent floats.
pub const PARAM_TURN: usize = x4::data::flight_parameters::proposed::TURN_RATES;

/// Class of a region that owns damage fields.
pub const REGION_VTABLE: u32 = x4::data::region::global::VTABLE.rva;
/// The link after a path ring node's previous pointer.
pub const PATH_LINK: usize = x4::data::pathing_batch_node::proposed::NEXT.offset;

/// The highway access point list and the size of one junction.
pub const HWCF_LIST: usize = x4::data::highway::JUNCTIONS;
/// Bytes between successive entries of the highway's vector.
pub const HWCF_STRIDE: usize = x4::data::junction::proposed::SIZE as usize;
/// Class of a highway object.
pub const HIGHWAY_VTABLE: u32 = x4::data::highway::global::VTABLE.rva;
/// Class of each point in a highway's vector.
pub const HWCF_JUNCTION_VT: u32 = x4::data::junction::global::VTABLE.rva;
/// Controller's most recent bank and refresh time.
pub const NAV_CURSOR: usize = x4::data::navigation_controller::REFRESHED_BANK;
/// Controller's last refresh time.
pub const NAV_REFRESH: usize = x4::data::navigation_controller::proposed::REFRESHED_TIME;
/// Due time of the controller's parameter update.
pub const NAV_PARAMS_DUE: usize = x4::data::navigation_controller::PARAMS_DUE;
/// Whether the parameter update is enabled.
pub const NAV_PARAMS_ON: usize = x4::data::navigation_controller::PARAMS_ENABLED;
/// Byte stride of a bank vector, including its fourth lane.
pub const NAV_VECTOR: usize = 16;
/// Byte stride of the pending pair (reference, count).
pub const NAV_PENDING: usize = 16;

/// The connection's class (U::Connection).
pub const CONN_VTABLE: u32 = 0x2ba_b2e0;
/// The NPC's class (U::NPC).
pub const CONN_NPC_VTABLE: u32 = 0x2b3_8a48;
/// The component's connection container.
pub const CONN_CONTAINER: usize = 0xc0;
/// A bucket of the container: list head, size, one more word.
pub const CONN_BUCKET: usize = 0x18;
/// The most buckets a container holds.
pub const CONN_BUCKETS: usize = 64;
/// The longest bucket list walked.
pub const CONN_LIST_MAX: u64 = 4096;
/// A list node's embedded connection.
pub const CONN_NODE: usize = 0x10;
/// The connection's ID.
pub const CONN_ID: usize = 0x08;
/// The connection's partner.
pub const CONN_PEER: usize = 0x10;
/// The connection's owner.
pub const CONN_OWNER: usize = 0x18;
/// What X4 made the connection of: the record with its name (0x997210 sets it).
pub const CONN_TEMPLATE: usize = 0x20;
/// The warp event's class.
pub const WARP_VTABLE: u32 = 0x2ba_a8c0;
/// The warp event's destination transform.
pub const WARP_XFORM: usize = 0x20;
/// The object's listener table.
pub const LSTN_TABLE: usize = 0x28;
/// The bytes of a listener table entry (event type, listener vector begin and end).
pub const LSTN_ENTRY: usize = 0x28;
/// A cue's list of the cues waiting for its events.
pub const LSTN_WAIT_AT: usize = x4::data::cue::WAITING_CUES;
/// The bytes of an entry of that list (the cue, the event ID).
pub const LSTN_WAIT_PAIR: usize = 0x10;
/// A script context's list of the sources it is registered on.
pub const SRCS_BOOK: usize = 0x10;
/// The bytes of a source list entry (the source, then its event type bits).
pub const SRCS_ENTRY: usize = 0x50;
/// The event types a source list entry's bits cover.
pub const SRCS_TYPES: u32 = 0x232;
/// A script context's stack context.
pub const SRCS_STACK: usize = 0x138;
/// A script context's script.
pub const SRCS_SCRIPT: usize = 0xd8;
/// A script context's first value in its stack context's values.
pub const SRCS_BASE: usize = 0x140;
/// A script's number of values its interrupt handlers keep.
pub const SRCS_HANDLERS: usize = 0x250;
/// A stack context's vector of values.
pub const SRCS_VALUES: usize = 0xa0;
/// A stack context's running script context.
pub const SRCS_TOP: usize = 0xc8;
/// The bytes of a value (its type, then the value at +8).
pub const SRCS_VALUE: usize = 0x10;
/// A value's type: a component by its runtime ID.
pub const SRCS_COMPONENT: u32 = 10;

// capture/ (cx-join2)
/// The container's account handle.
pub const ACCT_HANDLE: usize = x4::data::container::ACCOUNT;
/// Whether the container owns its account.
pub const ACCT_OWNED: usize = x4::data::container::OWNS_ACCOUNT;
/// Pointer to X4's account table.
pub const ACCT_TABLE: u32 = x4::data::account_table::global::INSTANCE.rva;
/// The account table's block pointers.
pub const ACCT_BLOCKS: usize = 0x58;
/// Low bits carrying a one-based account index.
pub const ACCT_INDEX: u32 = 0x3ffff;
/// A group of three accounts.
pub const ACCT_GROUP: usize = 0x20;
/// The group's occupancy word.
pub const ACCT_USED: usize = 0x1c;
/// The group's generation numbers.
pub const ACCT_GENS: usize = 0x18;
/// The component's child buckets by class.
pub const KIDS_TABLE: usize = x4::data::component::CHILDREN;
/// The first view's child vector.
pub const KIDS_LIST_A: usize = x4::data::component::proposed::VIEW_CHILDREN;
/// The second view's child vector.
pub const KIDS_LIST_B: usize = KIDS_LIST_A + x4::data::component::VIEW_CACHE_STRIDE;
/// Maximum children recorded per class bucket.
pub const KIDS_MAX: usize = 64;
/// Maximum number of class buckets.
pub const KIDS_BUCKETS: usize = 128;
/// Maximum children in an all-children list.
pub const KIDS_LIST_MAX: usize = 2048;
/// Bytes per class bucket.
pub const KIDS_BUCKET: usize = 0x20;
/// The first class bucket pointer in the table.
pub const KIDS_BEGIN: usize = 8;
/// End pointer of a vector following its begin pointer.
pub const VECTOR_END: usize = 8;
/// Dock door setup byte.
pub const DOOR_READY: usize = x4::data::container::DOCK_DOORS_READY;
/// Dock door map.
pub const DOOR_MAP: usize = x4::data::container::DOCK_DOORS;
/// X4's deallocator for door blocks and vectors.
pub const DOOR_FREE: u32 = x4::data::s_mem::proposed::rva::SMEM_FREE;
/// Bytes per map entry.
pub const DOOR_ENTRY: usize = 0x70;
/// Maximum accepted block size and vector capacity.
pub const DOOR_MAX: u64 = 4096;
/// Allocation alignment in bytes.
pub const DOOR_ALIGNMENT: usize = 0x40;
/// Next block in the chain.
pub const DOOR_NEXT: usize = 8;
/// The first entry after a block header.
pub const DOOR_ENTRIES: usize = 0x10;
/// Pointer to a grown vector in a door entry.
pub const DOOR_DATA: usize = 0x28;
/// Door vector capacity, four when inline.
pub const DOOR_CAPACITY: usize = 0x48;
/// Second word cleared in a free entry.
pub const DOOR_SECOND: usize = 8;
/// Free entry link.
pub const DOOR_LINK: usize = 0x10;
/// Map entry count.
pub const DOOR_COUNT: usize = 8;
/// Free list head.
pub const DOOR_HEAD: usize = 0x10;
/// Root link reset to the map itself.
pub const DOOR_ROOT: usize = 0x20;
/// Last link cleared on reset.
pub const DOOR_TAIL: usize = 0x28;
/// Capacity retained after clearing.
pub const DOOR_SPACE: usize = 0x30;
/// First block of the map.
pub const DOOR_FIRST: usize = 0x38;

/// The block, group and slot of a nonzero, one-based account index.
pub fn account_slot(handle: u64) -> Option<(usize, usize, usize)> {
    let index = (handle as u32 & ACCT_INDEX).checked_sub(1)? as usize;
    let local = index & 0x7fff;
    Some((index >> 15, local / 3, local % 3))
}

/// A live slot with the handle's generation. The third generation shares the occupancy word.
pub fn account_matches(handle: u64, slot: usize, used: u32, gens: u32) -> bool {
    let generation = (gens >> (16 * (slot & 1))) as u16;
    used & (1 << (16 + 4 * slot)) != 0 && generation == ((handle >> 18) & 0x1fff) as u16
}
/// The deferred event list's header (head node, count).
pub const DEFR_LIST: u32 = 0x399_43a8;
/// The object registry pointer.
pub const DEFR_REGISTRY: u32 = 0x6cf_1750;
/// The trade's class.
pub const DEFR_TRADE_VTABLE: u32 = 0x2b9_7240;
/// The drone arrival event's class (C's JOIN_DEFR_ARRIVED, session/join records).
pub const DEFR_ARRIVED_VTABLE: u32 = 0x2ba_ab60;
/// The drone return event's class (C's JOIN_DEFR_RETURN, session/join records).
pub const DEFR_RETURN_VTABLE: u32 = 0x2ba_7788;
/// The deferred list header's count.
pub const LIST_COUNT: usize = 0x08;
/// A list node's type.
pub const NODE_TYPE: usize = 0x10;
/// A list node's listener ID.
pub const NODE_ID: usize = 0x18;
/// A list node's event.
pub const NODE_EVENT: usize = 0x20;
/// A list node's due time.
pub const NODE_TIME: usize = 0x28;
/// The node type of a posted event.
pub const NODE_EVENT_KIND: u32 = 3;
/// The registry's bank pointers.
pub const REGISTRY_BANKS: usize = 0x58;
/// The registry's banks.
pub const REGISTRY_BANK_COUNT: usize = 8;
/// The slots of a bank.
pub const BANK_SLOTS: u32 = 0x8000;
/// The bytes of a bank's group of three slots.
pub const BANK_GROUP: usize = 32;
/// A group's occupancy flags (bit 16 + 4 * part).
pub const BANK_GROUP_FLAGS: usize = 0x1c;
/// An object ID's registry index bits.
pub const TRADE_ID_LOW: u64 = 0x3_ffff;
/// The shift from a registry index to its bank.
pub const TRADE_BANK_SHIFT: u32 = 15;
/// A registry index's slot in its bank.
pub const TRADE_SLOT_MASK: u64 = 0x7fff;
/// The trade's ID.
pub const TRADE_ID: usize = 0x08;
/// The trade's seller, buyer and partner.
pub const TRADE_PARTIES: usize = 0x10;
/// The arrival event's trade ID.
pub const EVENT_TRADE: usize = 0x18;
/// The arrival event's amount.
pub const EVENT_AMOUNT: usize = 0x20;
/// The arrival event's stamp.
pub const EVENT_STAMP: usize = 0x28;
/// The return event's unit word.
pub const EVENT_WORD: usize = 0x18;
/// The bytes of an arrival event.
pub const EVENT_TRADE_SIZE: usize = 0x38;
/// The bytes of a return event.
pub const EVENT_UNIT_SIZE: usize = 0x20;
/// X4's dock door removal.
pub const DKEY_REMOVE: u32 = x4::data::container::proposed::function::DOCK_DOOR_MAP_REMOVE.rva;
/// Maximum number of dock door keys.
pub const DKEY_MAX: usize = 64;
/// Left child of a door node.
pub const DKEY_LEFT: usize = 8;
/// Right child of a door node.
pub const DKEY_RIGHT: usize = 0x10;
/// Runtime ID stored in a door node.
pub const DKEY_KEY: usize = 0x20;
/// Three current modes, three pending and one user mode.
pub const DRON_MODES: usize = x4::data::defensible::DRONE_MODES;
/// Pending modes after the three current modes.
pub const DRON_PENDING: usize = DRON_MODES + 12;
/// First rejected drone mode.
pub const DRON_LIMIT: u32 = 0x40;
/// Container's override price list.
pub const REFP_OVERRIDE: usize = x4::data::container::OVERRIDE_PRICES;
/// Container's reference price list.
pub const REFP_REFERENCE: usize = x4::data::container::REFERENCE_PRICES;
/// Largest accepted price list.
pub const REFP_MAX: usize = 1024;
/// Capacity after the four inline entries.
pub const REFP_CAP: usize = 0x60;
/// Number of prices in use.
pub const REFP_LEN: usize = 0x68;
/// The ware pointer and two signed prices.
pub const REFP_SIZE: usize = 24;
/// Buy price in hundredths.
pub const REFP_BUY: usize = 8;
/// Sell price in hundredths.
pub const REFP_SELL: usize = 16;
/// Pointer to the object's spawn origin.
pub const SPWN_ORIGIN: usize = x4::data::object::SPAWN_SOURCE;
/// Region spawn source class.
pub const SPWN_VTABLE: u32 = x4::data::region_spawn_source::global::VTABLE.rva;
/// Resource area class.
pub const SPWN_AREA_VTABLE: u32 = x4::data::resource_area::global::VTABLE.rva;
/// The sector that owns a resource area.
pub const SPWN_AREA_SECTOR: usize = 0x38;
/// The sector's vector of resource areas.
pub const SPWN_SECTOR_AREAS: usize = x4::data::sector::RESOURCE_AREAS;
/// Flag for a saved field index.
pub const SPWN_FIELD: u32 = 1;
/// Flag for a saved area index.
pub const SPWN_AREA: u32 = 2;
/// Maximum spawn records in one capture.
pub const SPWN_MAX: u32 = 4096;
/// Start of the source's four data words.
pub const SPWN_REGION: usize = x4::data::region_spawn_source::REGION;
/// The field pointer and area runtime ID.
pub const SPWN_PAIR: usize = SPWN_REGION + 8;
/// Station bounds and obstacle box.
pub const BNDS_STRUCTS: usize = 5;
/// Floats after the bounding structs.
pub const BNDS_TAIL_WORDS: usize = 6;
/// The station's bounds getter.
pub const BNDS_GETTER: u32 = x4::data::station::proposed::rva::GET_BOUNDS;
/// Raw bytes in one bounding struct.
pub const BNDS_BYTES: usize = 0x24;
/// Six trailing station floats.
pub const BNDS_TAIL: usize = x4::data::station::BOUNDS_TAIL;
/// Bounds getter in the component vtable.
pub const BNDS_SLOT: usize = x4::data::component::slot::GET_BOUNDS.offset();
/// Region class.
pub const RGN_VTABLE: u32 = x4::data::region::global::VTABLE.rva;
/// Vector of region fields.
pub const FOBJ_FIELDS: usize = x4::data::region::FIELDS;
/// Spawned object list sentinel.
pub const FOBJ_LIST: usize = x4::data::region_field::proposed::SPAWNED;
/// Spawned object count.
pub const FOBJ_SIZE: usize = x4::data::region_field::proposed::OBJECT_COUNT;
/// X4's allocation function.
pub const FOBJ_ALLOC: u32 = x4::data::memory::function::ALLOCATE.rva;
/// Maximum objects walked per field.
pub const FOBJ_MAX: u32 = 4096;
/// Entry without a portable object key.
pub const FOBJ_UNMAPPED: u32 = 1;
/// The field number of a region's own list of objects that left their field.
pub const FOBJ_WAITING: u32 = u32::MAX;
/// Vector of the runtime IDs in that list.
pub const FOBJ_WAITING_IDS: usize = x4::data::region::OBJECTS;
/// Previous link of a list node.
pub const FOBJ_PREV: usize = 8;
/// Object reference inside a list node.
pub const FOBJ_OBJECT: usize = 0x10;
/// Bytes in a new list node.
pub const FOBJ_NODE: usize = 0x18;
/// Alignment requested for a field allocation.
pub const FOBJ_ALIGN: u32 = 0x10;
/// Processing module class.
pub const PMOD_VTABLE: u32 = x4::data::processing_module::global::VTABLE.rva;
/// Next processing update.
pub const PMOD_NEXT: usize = x4::data::processing_module::NEXT_UPDATE;
/// Time the current state began.
pub const PMOD_SINCE: usize = x4::data::processing_module::STATE_TIME;
/// Populate the two maps.
pub const NEED_FILL: u32 = x4::data::container::proposed::function::FILL_RESOURCE_NEEDS.rva;
/// Whether the resource needs are current.
pub const NEED_VALID: usize = x4::data::container::NEEDS_CURRENT;
/// First resource map.
pub const NEED_MAP: usize = x4::data::container::NEEDS;
/// Second resource map.
pub const NEED_MAP2: usize = x4::data::container::NEEDS_SECOND;
/// Container time setter slot.
pub const NEED_SLOT: u32 = x4::data::container::slot::RAISE_OWN_ENTRY_TIME_TO_AT_LEAST.0;
/// Time setter.
pub const NEED_SLOT_FN: u32 = x4::data::container::proposed::rva::RAISE_OWN_ENTRY_TIME_TO_AT_LEAST;
/// Maximum entries per map.
pub const NEED_MAX: usize = 4096;
/// Ware map capacity.
pub const NEED_CAP: usize = x4::data::ware_map::proposed::CAPACITY;
/// Ware map length.
pub const NEED_COUNT: usize = x4::data::ware_map::proposed::COUNT;
/// One encoded ware and amount.
pub const NEED_ENTRY: usize = x4::data::ware_map::proposed::ENTRY_SIZE as usize;
/// Encoded amount after the ware pointer.
pub const NEED_AMOUNT: usize = 8;
/// Bits of the encoded pointer mixed into the amount.
pub const NEED_MASK: u32 = 0x7fff_ffff;
/// Vector of shield recharge groups on the container.
pub const SHGR_LIST: usize = x4::data::container::proposed::SHIELD_GROUPS;
/// Vtable of the source embedded in a recharge group.
pub const SHGR_SOURCE_VT: u32 = x4::data::shield_recharge_source::global::VTABLE.rva;
/// Number of unit trees, each guarded by its own critical section.
pub const GRAV_BUCKETS: u32 = x4::data::gravidar::UNIT_BUCKETS;
/// First of the model's route deques.
pub const SPLM_DEQUE0: usize = x4::data::spline_flight_control_model::DEQUES;
/// First embedded composite spline.
pub const SPLM_EMB0: usize = x4::data::spline_flight_control_model::proposed::SPLINES;
/// Outstanding spline requests.
pub const SPLM_REQ_COUNT: usize = x4::data::spline_flight_control_model::REQUEST_COUNT;
/// Bytes of each embedded composite spline.
pub const SPLM_CS: usize = x4::data::composite_spline::proposed::SIZE as usize;
/// Linear model's SetState argument.
pub const FLIGHT_WORD_AT: usize = x4::data::linear_flight_control_model::proposed::STATE_WORD;
/// Embedded leg spline of a linear model.
pub const FLIGHT_SPLINE: usize = x4::data::flight_control_model::proposed::SPLINE;
/// Composite spline vtable.
pub const FLIGHT_SPLINE_VT: u32 = x4::data::composite_spline::global::VTABLE.rva;
/// Linear spline's segment vector.
pub const FLIGHT_SEGMENTS_AT: usize = x4::data::linear_flight_control_model::SPLINE_SEGMENTS;
/// Linear spline's pair vector.
pub const FLIGHT_PAIRS_AT: usize = x4::data::linear_flight_control_model::SPLINE_PAIRS;
/// Bezier vtable within each segment.
pub const FLIGHT_BEZIER_VT: u32 = x4::data::bezier_spline::global::VTABLE.rva;
/// Component class bit for a build parent.
pub const BUPD_CLASS: u32 = x4::data::build_parent::proposed::CLASS_BUILD_PARENT;
/// Linear deceleration controller vtable.
pub const LDC_VTABLE: u32 = x4::data::linear_deceleration_controller::global::VTABLE.rva;
/// Towing controller vtable: a drift controller with a tug, its state in the same fields.
pub const TOW_VTABLE: u32 = x4::data::towing_movement_controller::global::VTABLE.rva;
/// Linear acceleration controller vtable: a steady one with an acceleration.
pub const ACCEL_VTABLE: u32 = x4::data::linear_acceleration_controller::global::VTABLE.rva;
/// Start pose of the controllers that fly by a formula: rotation and position, four vectors.
pub const DRIFT_POSE: usize = 0x20;
/// The formula's start time.
pub const DRIFT_START: usize = x4::data::linear_velocity_controller::START_TIME;
/// Its velocity, the spin one vector on.
pub const DRIFT_VELOCITY: usize = x4::data::linear_velocity_controller::VELOCITY;
/// Its acceleration, the spin's one vector on.
pub const DRIFT_ACCELERATION: usize = x4::data::linear_acceleration_controller::ACCELERATION;
/// Address of the pinned drift controller velocity calculation.
pub const LDC_LAYOUT: u32 = x4::data::linear_deceleration_controller::proposed::pin::GET_VELOCITY.rva;
/// Length of that calculation.
pub const LDC_LAYOUT_SIZE: u32 = x4::data::linear_deceleration_controller::proposed::pin::GET_VELOCITY.size;
/// Client deque header, in bytes.
pub const SPLM_DEQUE_BYTES: usize = 5 * 8;
/// Leading pointer and uninitialised word in a route entry.
pub const SPLM_UNSET: usize = 16;
/// Aligned spacing of the three-coordinate vectors in a pathing bank.
pub const BANK_VECTOR_BYTES: usize = 16;
/// Reference and count of a pending transition.
pub const BANK_PENDING_BYTES: usize = 16;

// part 39
/// Time of the last build update on a build parent.
pub const BUILD_TIME: usize = x4::data::container::BUILDS_UPDATED_TIME;
/// Read bank selected by the pathing manager during cache propagation.
pub const KS_SELECTOR: u32 = x4::data::pathing_manager::global::STATE_BUFFER_INDEX_READ.rva;

/// The event listener embedded in a sequence control unit.
pub const UNIT_LISTENER: usize = 0x10;
/// Name getter on a template's named object.
pub const TEMPLATE_NAME: x4::facts::Slot = x4::facts::Slot(2);
/// Deleting destructor of an animation state listener.
pub const DELETE_LISTENER: x4::facts::Slot = x4::facts::Slot(0);
/// The junction entry points in the original check order, including both destructor bodies.
pub fn highway_pins_match() -> bool {
    use x4::data::highway::proposed as highway;
    use x4::data::junction::proposed::function as junction;
    x4::pin_ok(&junction::CONSTRUCT_FINGERPRINT)
        && x4::pin_ok(&junction::VECTOR_EMPLACE_FINGERPRINT)
        && x4::pin_ok(&highway::function::APPEND_JUNCTION_FINGERPRINT)
        && x4::pin_ok(&highway::pin::NEAREST_JUNCTION_FINGERPRINT)
        && x4::pin_ok(&junction::DESTROY_FINGERPRINT)
        && x4::pin_ok(&junction::DESTROY_BODY_FINGERPRINT)
}

/// Static movement checks the allocation prefix, the constructor and the virtual base displacement.
pub fn movement_pins_match() -> bool {
    use x4::data::{memory, static_movement_controller as movement};
    let allocator = memory::function::ALLOCATE.address();
    let prefix = c"c4f2b09fc3f68e4e1d7c8b4e8abe7bfea677b0331eb1a26fb413a91abe45283d";
    x4::mem::hash_ok_at(allocator, 0x40, prefix)
        && x4::pin_ok(&movement::proposed::function::CONSTRUCT_FINGERPRINT)
        && super::c_api::reader().read::<i32>(x4::image::address(movement::global::VBASE_OFFSET.rva))
            == Some(0x48)
}
