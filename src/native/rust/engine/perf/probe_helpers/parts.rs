//! What a scan takes of X4, read out of its own body (0x76ae40), which determinism/threads/area_jobs has
//! pinned whole: so there is no address here that X4's own code does not name.
use x4::Address;

/// Bytes of the body.
const BODY: usize = 0x10d;

/// In a scan's object: the region's ID.
pub(super) const REGION: usize = 0;
/// The region's boundary, a copy of its own.
pub(super) const BOUNDARY: usize = 8;
/// What the probe reaches, copies too.
pub(super) const REACH: usize = 0x10;
/// The probe, which gets the answer.
pub(super) const PROBE: usize = 0xc0;

/// Bytes of the event that takes the answer to the probe.
const EVENT: usize = 0x28;
/// In it: its count of users.
const EVENT_USERS: usize = 8;
/// The one it is for, which the post fills in.
const EVENT_OWNER: usize = 0x10;
/// The region's ID.
const EVENT_REGION: usize = 0x18;
/// How much of the region the probe reaches, 0 to 1.
pub(super) const EVENT_PART: usize = 0x20;
/// The alignment X4 asks its memory for.
const ALIGNMENT: u32 = 0x10;

/// A boundary's table: how large it is.
const VOLUME: usize = 0xa8;

/// How large a boundary is.
type VolumeFn = extern "C" fn(usize) -> f32;
/// How much of a boundary the reach covers: the reach, the boundary, the place both are looked at from.
type OverlapFn = extern "C" fn(usize, usize, usize) -> f32;
/// X4's SMem::Allocate: the size, three it does not use, the alignment.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> usize;
/// X4's PostEventDeferred: for whom, the event, when.
type PostFn = extern "C" fn(usize, usize, f64);

/// The parts of X4 used here.
#[derive(Clone, Copy)]
pub(super) struct Parts {
    /// The work: tries a grid of places, 8 ms and more.
    overlap: OverlapFn,
    /// The place it is told.
    place: usize,
    /// A region smaller than this is not looked at.
    least: f32,
    /// Memory for an event.
    allocate: AllocateFn,
    /// The event's table.
    pub(super) table: Address,
    /// Puts it into X4's queue.
    post: PostFn,
}

impl Parts {
    /// X4's own, from the body at `body`; None: other code.
    pub(super) fn of_body(body: Address) -> Option<Self> {
        let code = body.read::<[u8; BODY]>()?;
        let named = |at: usize, instruction: &[u8]| -> Option<Address> {
            let far = at + instruction.len();
            if code.get(at..far)? != instruction {
                return None;
            }
            let far_bytes = code.get(far..far + 4)?.try_into().ok()?;
            let from = body.value().wrapping_add(far + 4);
            Some(Address::new(from.wrapping_add_signed(i32::from_le_bytes(far_bytes) as isize)))
        };
        Some(Self {
            least: named(0x28, &[0x0f, 0x2f, 0x0d])?.read::<f32>()?,
            place: named(0x42, &[0x4c, 0x8d, 0x05])?.value(),
            overlap: named(0x5c, &[0xe8])?.as_c_fn()?,
            allocate: named(0x9f, &[0xe8])?.as_c_fn()?,
            table: named(0xc8, &[0x48, 0x8d, 0x05])?,
            post: named(0xed, &[0xe8])?.as_c_fn()?,
        })
    }

    /// How large the region of `scan` is; None: X4 gives no answer for it.
    pub(super) fn volume(&self, scan: Address) -> Option<f32> {
        let boundary = scan.offset(BOUNDARY).load_plain::<Address>();
        let table = boundary.load_plain::<Address>();
        let volume = table.offset(VOLUME).load_plain::<Address>().as_c_fn::<VolumeFn>()?(boundary.value());
        (volume.abs() >= self.least).then_some(volume)
    }

    /// The scan itself: how much of its region, which is `volume` large, the probe reaches.
    pub(super) fn part(&self, scan: Address, volume: f32) -> f32 {
        let boundary = scan.offset(BOUNDARY).load_plain::<usize>();
        (self.overlap)(scan.offset(REACH).value(), boundary, self.place) / volume
    }

    /// The event of `scan`, as X4 makes it but for the answer: 0 so far. NULL: X4 has no memory.
    pub(super) fn event(&self, scan: Address) -> Address {
        let event = Address::new((self.allocate)(EVENT, 0, 0, 0, ALIGNMENT));
        if !event.is_null() {
            event.store_plain(self.table);
            event.offset(EVENT_USERS).store_plain(0u32);
            event.offset(EVENT_OWNER).store_plain(0u64);
            event.offset(EVENT_REGION).store_plain(scan.offset(REGION).load_plain::<u64>());
            event.offset(EVENT_PART).store_plain(0u32);
        }
        event
    }

    /// Post `event` for the probe of `scan`, at a job thread's time: due at once.
    pub(super) fn post(&self, scan: Address, event: Address) {
        (self.post)(scan.offset(PROBE).load_plain::<usize>(), event.value(), 0.0);
    }
}
