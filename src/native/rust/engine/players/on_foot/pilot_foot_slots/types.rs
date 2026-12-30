//! Foot slots' own constants and records (C: the PFSLOT_* and PCHAIR_* values of ours, pfslot_slot, pchair_slot).
use x4::data::walking_bank;
use x4::facts::Global;
use x4::{Address, AtomicI64, Cell};

/// The last slot (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30); players 2..N are the module's.
pub const LAST_SLOT: u32 = 8;
/// The first slot the module moves (slot 1 is X4's own player: pilot_foot).
pub const FIRST_SLOT: u32 = 2;
/// The walking bank's size in bytes (C: PFOOT_BANK_SIZE).
pub const BANK_BYTES: usize = walking_bank::proposed::SIZE as usize;
/// The receipt's start, "PFOOTSL" (PFSLOT_DOMAIN).
pub const RECEIPT_DOMAIN: u64 = 0x0050_464f_4f54_534c;
/// The pose half's mark, "pose", folded into the receipt's start (pfslot_frame).
pub const POSE_MARK: u64 = 0x706f_7365;
/// The chair digest's start, "PCHAIRU" (PCHAIR_DOMAIN).
pub const CHAIR_DOMAIN: u64 = 0x0050_4348_4149_5255;
/// FNV-1a's 64-bit start (the live bank's hash).
pub const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's 64-bit prime.
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// How far up the parents a seat's ship or room is looked for (pfslot_ancestor, pfslot_ship_of).
pub const ANCESTOR_DEPTH: u32 = 32;
/// How many controllers of a player's movement controller chain are asked (pfslot_fpc_of).
pub const CHAIN_STEPS: u32 = 16;
/// How far up the parents a container or docking bay is looked for (the dock questions).
pub const DOCK_DEPTH: u32 = 16;
/// The pose X4's FPC answers: four rows of four floats.
pub const POSE_FLOATS: usize = 16;
/// The events a sit-down's chair posts: its config, then activate_chair.
pub const CHAIR_EVENTS: u32 = 2;
/// The alignment X4's allocator gets for a chair event (16 bytes, as X4's own sit-down asks).
pub const EVENT_ALIGNMENT: u32 = 0x10;
/// The low byte of a GET_UP value that marks a seat click (pilot_foot's PFOOT_SEAT_CLICK).
pub const SEAT_CLICK: u32 = 1;
/// The bits of a GET_UP value above the seat click's byte: the seat's control position plus one.
pub const CLICK_POSITION_SHIFT: u32 = 8;
/// Above the low byte, this plus 1..3: the pilot's seat as the clicking player's PC had it (PFOOT_SEAT_TOLD).
pub const SEAT_TOLD: u32 = 0xff_fff0;
/// Or this plus the position plus one: a seat of the ship around the player that carries the ship they flew last
/// (PFOOT_SEAT_ABOARD).
pub const SEAT_ABOARD: u32 = 0x40_0000;
/// sit_down_at's `told` for such a seat (PFOOT_TOLD_ABOARD).
pub const TOLD_ABOARD: i32 = 4;

/// The identity pose X4's seated update glides its own player's controller to (pfslot_settle).
pub const IDENTITY_POSE: [f32; POSE_FLOATS] =
    [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The walking bank's fields X4's first update of a first-person controller zeroes, with their sizes, in C's order
/// (pfslot_bank_start: each by its own RVA).
pub static BANK_START: [(Global, usize); 12] = [
    (walking_bank::global::INSTANCE, 8),
    (walking_bank::global::LOOK_YAW, 4),
    (walking_bank::proposed::global::PITCH_TRIPLE_HEAD, 8),
    (walking_bank::global::LOOK_PITCH, 4),
    (walking_bank::proposed::global::THIRD_TRIPLE_HEAD, 8),
    (walking_bank::proposed::global::THIRD_TRIPLE_TAIL, 4),
    (walking_bank::proposed::global::WALK_TRIPLE_HEAD, 8),
    (walking_bank::proposed::global::WALK_TRIPLE_TAIL, 4),
    (walking_bank::proposed::global::HELD_STATE_BYTES_LOW, 4),
    (walking_bank::proposed::global::HELD_STATE_BYTES_MIDDLE, 8),
    (walking_bank::proposed::global::HELD_STATE_BYTES_HIGH, 4),
    (walking_bank::proposed::global::HELD_STATE_BYTE_END, 1),
];

/// One slot's walk (C: pfslot_slot). The frame thread writes it in or around slot k's scope; counters Interlocked
/// (the status reads them from any thread).
#[repr(C)]
pub struct FootSlot {
    /// Slot k's walking bank while no scope of it is open (the live bank's bytes swap with it at scope entry/exit).
    pub bank: Cell<[u8; BANK_BYTES]>,
    /// Its first-person controller while it walks.
    pub fpc: Cell<Address>,
    /// 1 while it walks.
    pub walking: Cell<i32>,
    /// The tick of its last stand-up.
    pub stood_tick: Cell<u64>,
    /// The last receipt's hash (0 not walking).
    pub frame_hash: Cell<u64>,
    /// The receipt's bank half (the status' fw=).
    pub frame_bank: Cell<u64>,
    /// The receipt's pose half (the status' fw=).
    pub frame_pose: Cell<u64>,
    /// The receipt's state: 1 walking.
    pub frame_state: Cell<u8>,
    /// Replayed GET_UPs.
    pub getups: AtomicI64,
    /// GET_UPs X4's checks kept seated.
    pub kept: AtomicI64,
    /// Stand-ups.
    pub stood: AtomicI64,
    /// Sit-downs.
    pub sat: AtomicI64,
    /// GET_UPs and sit-downs that did nothing.
    pub ignored: AtomicI64,
    /// Walking updates in its scope.
    pub updates: AtomicI64,
    /// Stand-ups X4's placement placed.
    pub placed: AtomicI64,
    /// Stand-ups with no placement found.
    pub unplaced: AtomicI64,
    /// Walks that ended because the ship went.
    pub lost: AtomicI64,
    /// Placements through a tagged connection.
    pub tagged: AtomicI64,
    /// A sit-down in another ship, due in the pass (pfslot_reseat); null none.
    pub reseat: Cell<Address>,
    /// That ship's runtime ID when the sit-down asked.
    pub reseat_id: Cell<u64>,
}
x4::cell_struct!(FootSlot {
    bank,
    fpc,
    walking,
    stood_tick,
    frame_hash,
    frame_bank,
    frame_pose,
    frame_state,
    getups,
    kept,
    stood,
    sat,
    ignored,
    updates,
    placed,
    unplaced,
    lost,
    tagged,
    reseat,
    reseat_id
});

impl FootSlot {
    /// A zeroed slot (a static's initial value).
    pub const fn new() -> Self {
        Self {
            bank: Cell::new([0; BANK_BYTES]),
            fpc: Cell::new(Address::NULL),
            walking: Cell::new(0),
            stood_tick: Cell::new(0),
            frame_hash: Cell::new(0),
            frame_bank: Cell::new(0),
            frame_pose: Cell::new(0),
            frame_state: Cell::new(0),
            getups: AtomicI64::new(0),
            kept: AtomicI64::new(0),
            stood: AtomicI64::new(0),
            sat: AtomicI64::new(0),
            ignored: AtomicI64::new(0),
            updates: AtomicI64::new(0),
            placed: AtomicI64::new(0),
            unplaced: AtomicI64::new(0),
            lost: AtomicI64::new(0),
            tagged: AtomicI64::new(0),
            reseat: Cell::new(Address::NULL),
            reseat_id: Cell::new(0),
        }
    }

    /// Zero every field (C's memset of pfslots at arming), field by field.
    pub fn clear(&self) {
        self.bank.set([0; BANK_BYTES]);
        self.fpc.set(Address::NULL);
        self.walking.set(0);
        self.stood_tick.set(0);
        self.frame_hash.set(0);
        self.frame_bank.set(0);
        self.frame_pose.set(0);
        self.frame_state.set(0);
        for counter in self.counters() {
            counter.store(0, x4::Ordering::SeqCst);
        }
        self.reseat.set(Address::NULL);
        self.reseat_id.set(0);
    }

    /// The ten counters in C's order.
    pub fn counters(&self) -> [&AtomicI64; 10] {
        [
            &self.getups,
            &self.kept,
            &self.stood,
            &self.sat,
            &self.ignored,
            &self.updates,
            &self.placed,
            &self.unplaced,
            &self.lost,
            &self.tagged,
        ]
    }
}

/// One slot's pilot chair (C: pchair_slot): the frame thread in slot k's scope; counters Interlocked.
#[repr(C)]
pub struct ChairSlot {
    /// Seats and sit-downs that posted the chair's events.
    pub posted: AtomicI64,
    /// Those that found no tagged record (nothing posted, as stock).
    pub untagged: AtomicI64,
    /// Seats a joiner's rebuild held (pchair_hold).
    pub skipped: AtomicI64,
    /// Instant posts (the session's first seat).
    pub instant: AtomicI64,
    /// Seats so far this session.
    pub seats: Cell<u32>,
    /// The last chair config posted.
    pub config: Cell<i32>,
}
x4::cell_struct!(ChairSlot { posted, untagged, skipped, instant, seats, config });

impl ChairSlot {
    /// A zeroed slot (a static's initial value).
    pub const fn new() -> Self {
        Self {
            posted: AtomicI64::new(0),
            untagged: AtomicI64::new(0),
            skipped: AtomicI64::new(0),
            instant: AtomicI64::new(0),
            seats: Cell::new(0),
            config: Cell::new(0),
        }
    }

    /// Zero every field (C's memset of pchairs at arming).
    pub fn clear(&self) {
        for counter in [&self.posted, &self.untagged, &self.skipped, &self.instant] {
            counter.store(0, x4::Ordering::SeqCst);
        }
        self.seats.set(0);
        self.config.set(0);
    }
}

/// FNV-1a's step: one byte into the hash.
pub fn fold(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

/// The walking bank's bytes that are slot k's: all but this client's own first-person request byte and its 4-byte
/// seat counter (pfslot_bank_byte).
pub fn bank_byte_is_slots(i: usize) -> bool {
    let instance = walking_bank::global::INSTANCE.rva as usize;
    let requested = walking_bank::global::CONTEXTS_REQUESTED.rva as usize - instance;
    let counter = walking_bank::global::SEAT_COUNT.rva as usize - instance;
    i != requested && !(i >= counter && i < counter + 4)
}

/// A text as X4's trigger lookup takes it: {text, length}, 16-byte aligned (pchair_config's view).
#[repr(C, align(16))]
pub struct TextView {
    /// The text's first byte (inline in the std::string or its buffer).
    pub text: Address,
    /// Its length.
    pub length: u64,
}

/// A pose as X4's first-person controller writes it: four rows of four floats, 16-byte aligned (C's
/// `__attribute__((aligned(16))) float pose[16]`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// The rows, translation first.
    pub floats: [f32; POSE_FLOATS],
}

impl Pose {
    /// Every float 0 (C's memset 0).
    pub const ZERO: Self = Self { floats: [0.0; POSE_FLOATS] };
}
