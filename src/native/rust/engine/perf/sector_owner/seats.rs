//! The place somebody keeps for itself in a room, and the chair somebody sits in, when a walk is over. X4 gives a walker the
//! place it goes to as the walk begins, with a body and without (`vacant`). Without a body that is all. With one X4 ends the
//! walk where the walker is then, puts it into the room there, and takes the place and the chair away again, unless the end
//! of the way was a chair or a way point. A script of X4's asks for the place next: whoever has one works there, whoever has
//! none looks for another and sets out for it. Only a PC with somebody near has the body. So a worker who had arrived had a
//! place on one PC and none on the other: MEASURED in test-rounds-0503, world 3: in step 1,076 `ENTER_worker` heard of a
//! place for the person 1302c6 on PC 1 and of none on PC 2, which had shown the walk to its end at 1,017. Here he stayed and
//! worked, there he set out again, and what the scripts heard of him was unlike up to 1,407. That the place goes in this way
//! is READING: of X4's thirteen calls that take it away this is the only one that hangs on a body. So the end of a walk takes
//! nothing away while sectors have owners, on any PC and in any sector: as X4 has it where nobody is near. In a sector with
//! an owner alone it would not do: a walk outlasts the owner. What a script takes away goes as before, and so does all of
//! somebody who leaves the room or is no more. What a player may see: a worker who came to his place stays there more often,
//! and does not set out for the next one at once. X4's call that takes the place has one step more (0x55ac80): it ends the
//! scripts of somebody it finds no post for, whether or not there was a place. READING: that happened on the PC with the body
//! alone, too, and does not at the end of a walk now.
//!
//! `sown_se_walks`: walks that ended here so. `sown_se_kept` and `sown_se_chairs`: so many places and chairs X4 would have
//! taken away. They are each PC's own, for only a PC with the body comes here; the second above 0 says that this stands.
//! `sown_se_full`: no room, must be 0.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Row, image};

use super::events::count;
use super::persons::{self, PutFn};
use super::{attention, vacant};

/// X4 takes from somebody what it is tied to.
pub(super) type LeaveFn = extern "C" fn(Address);
/// Where that stands (9.00) for the place somebody keeps,
pub(super) const PLACE: u32 = 0x55_b5d0;
/// and for the chair somebody sits in.
pub(super) const CHAIR: u32 = 0x6b_eb00;
/// Where somebody goes and which way they look there, as X4 reads it.
#[repr(C, align(16))]
pub(super) struct Pose(pub(super) [f32; 16]);
/// The kinds of these ties at the person's end.
const KINDS: [u32; 2] = [2, 5];
/// Walks that end at the same time at most: one on each thread.
const AT_ONCE: usize = 64;

/// Whose walks end just now, as long as X4 puts them into the room; 0: the place is free.
static ENDING: [AtomicUsize; AT_ONCE] = [const { AtomicUsize::new(0) }; AT_ONCE];
/// See the top of the file.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// See `WALKS`.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// See `WALKS`.
static CHAIRS: AtomicU64 = AtomicU64::new(0);
/// See `WALKS`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// The walk of `who` ends: its place in `list`; None: there is no room.
pub(super) fn begins(list: &[AtomicUsize], who: usize) -> Option<&AtomicUsize> {
    list.iter().find(|own| own.compare_exchange(0, who, Relaxed, Relaxed).is_ok())
}

/// The walk of `who` ends just now.
pub(super) fn is_ending(list: &[AtomicUsize], who: usize) -> bool {
    who != 0 && list.iter().any(|own| own.load(Relaxed) == who)
}

/// X4 ends a walk of the live person at `who` and puts it into the room it is in, see `persons::ROOM`.
pub(super) extern "C" fn on_end(
    who: usize,
    room: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
) -> usize {
    let own = image::address(persons::ROOM).as_c_fn::<PutFn>().expect("seats: X4's put into a room");
    if !attention::is_on() {
        return own(who, room, c, d, e, f, g);
    }
    count(&WALKS);
    let place = begins(&ENDING, who);
    if place.is_none() {
        count(&FULL);
    }
    let is_put = own(who, room, c, d, e, f, g);
    if let Some(place) = place {
        place.store(0, Relaxed);
    }
    is_put
}

/// The live `person` goes into the room at `room`, to the place `pose` in it: without an animation, with the place X4 keeps for them,
/// and without the chair they sit in here. Who `walked` here till now walks no longer, for X4 begins each such put with the end of a
/// walk and says nothing of it (READING, 0x6c2970), and keeps the chair at its end, as they do on the PC that showed them walk
/// there. Whether X4 did it.
pub(super) fn moves(person: Address, room: Address, pose: &Pose, walked: bool) -> bool {
    let Some(place) = begins(&ENDING, person.value()) else {
        count(&FULL);
        return false;
    };
    let pose = core::ptr::from_ref(pose).expose_provenance();
    let put = image::address(persons::ROOM).as_c_fn::<PutFn>().expect("seats: X4's put into a room");
    let is_put = put(person.value(), room.value(), 0, 0, 0, pose, 0) as u8 != 0;
    place.store(0, Relaxed);
    if is_put && !walked {
        image::address(CHAIR).as_c_fn::<LeaveFn>().expect("seats: X4's end of a tie")(person);
    }
    is_put
}

/// X4 has put `who` into a room and takes away what stands at `AT`, `PLACE` or `CHAIR`. Not at the end of a walk.
pub(super) extern "C" fn on_leave<const AT: u32>(who: Address) {
    if !is_ending(&ENDING, who.value()) {
        return image::address(AT).as_c_fn::<LeaveFn>().expect("seats: X4's end of a tie")(who);
    }
    let [place, chair] = KINDS;
    let (kind, kept) = if AT == PLACE { (place, &KEPT) } else { (chair, &CHAIRS) };
    kept.fetch_add(vacant::is_tied(who, kind).into(), Relaxed);
}

/// Its part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_se_walks", WALKS.load(Relaxed));
    row.u64("sown_se_kept", KEPT.load(Relaxed));
    row.u64("sown_se_chairs", CHAIRS.load(Relaxed));
    row.u64("sown_se_full", FULL.load(Relaxed));
}
