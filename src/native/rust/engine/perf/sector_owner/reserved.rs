//! A ship that is about to pick something up (a crate, a rock) gives it to its own faction first, so that nobody else flies
//! there, and lets it go again when it does not come to that. Its script runs on one PC alone in an owned sector, and X4 did
//! this there alone, so whom such a thing belongs to was another on each PC for good. When the sector was everybody's again
//! a ship took a crate on one PC that was somebody's on the other. MEASURED in t88-fly, step 2,491: a crate of a ship that
//! was killed in step 2,048 was a faction's on its owner's PC alone, and so that faction knew it there and not on the other.
//!
//! The script asks in its next lines whose the thing is, so X4 does it at once there. It is told with it (`doings`), and in
//! the step of the record the other PCs do the same, and no script hears of it there. The owner does it again then, for a
//! script that every PC runs can have given the thing away in between; but not when it has told something newer of the
//! thing, for its script goes by that. The record tells the thing by its key, whether or not a turn has told the thing
//! itself: what falls out of a ship that is killed or throws it out every PC has made in one step, long before the turn.
//!
//! `sown_rv_done` and `sown_rv_sum`: records done, equal on every PC. `sown_rv_gone`: the thing is not here (any longer);
//! what only its owner has (a rock that was shot off out there) is there with no name or counts here on the others.
//!
//! WHAT ENDS IS NOT GIVEN AWAY ANY MORE (`ends`). A death goes by a record, some steps ahead, and the thing lives on until then. A
//! ship's script could still reserve a rock in those steps: at once on the owner's PC, and on the others by a record behind the
//! death. X4 forgets the region of a rock that gets an owner, and lets scripts hear of the end of a mined rock only while it knows
//! it (READING, 0x6d2c20 and 0x36f250). MEASURED (near34-wheelred-b, 0534): a rock's end was told with its region, X4 ended it in
//! step 2,710 on both PCs, and scripts heard of it on the PC that did not work its sector out alone (`sown_ev_rocks` 1 more
//! there to the game's end). A new owner of that very rock was told in 2,714, when only the other PC still had it. That it was
//! reserved in those steps is INFERENCE from the two. One rock of 151 in 14 games; what waits for the event can bring Kha'ak.
//! In X4's own game a thing ends in the step it is killed in, or the next one, so there is hardly time for this. Now nobody
//! gets it, on any PC, and the pilot flies there until it ends, as he would have. `sown_rv_ends` counts these: each PC's own,
//! above 0 somewhere says that this was needed. `X4MP_ENDS_FREE=0`: as before, and counted, for a counter-proof.
//! FROM THE SCRIPT'S LINE TO THE RECORD'S STEP THE THING IS SOMEBODY'S HERE ALONE, and to X4 whose a thing is knows it. So a record of
//! that very time that says the player knows the thing found it known here already, and X4 can not take that back: here nobody
//! heard of the discovery, on the others all scripts did. MEASURED (shipped81, kit 0581): PC 1 told that the player knows the
//! crate 8004f9f995c19572; before that record's step, 6,631, a ship of the player's reserved it; that was told, too, and done in
//! 6,638. `sown_kn_known` was 1 on PC 1 and 0 on PC 2, and the sum another one to the end. So whoever does a record in between
//! does it with the thing as the others have it (`as_others`): X4's owner of it is put back for that long. `sown_rv_ahead`
//! counts these, each PC's own; above 0 says that this was needed.
//! Not covered: who had reserved something when its sector is handed over does not know it as its own when its order begins
//! anew. It is left lying then, on every PC, until its time is over. And a rock that was reserved while it waited to be told
//! (`region_things::brings`) and is killed before that: the others never hear whose it was.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, object};
use x4::{Address, Cell, Row, gate, guard, lockstep, net, registry};

use super::events::count;
use super::records::{self, Numbers};
use super::{hands, known, launched, leave, pilot, region_things};
use crate::determinism::attention::view_points;

/// In the second number of a record (`doings::numbers`), over all it has of an action: this is one of these.
const MARK: u64 = 1 << 63;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// Things whose records are on their way, at most. For one more the owner does it again though something newer comes.
const THINGS: usize = 1 << 8;
/// See the head: what ends is not given away; read as a session begins.
const SWITCH: &CStr = c"X4MP_ENDS_FREE";
/// The random word's domain of `SUM`, "X4LRESRV".
const DOMAIN: u64 = 0x5834_4c52_4553_5256;

/// Records on their way: the key of what they are about, how many, and whose that is on all other PCs until the next one is
/// done, by the name's hash (0: nobody's).
pub(super) struct OnTheWay<const N: usize>([Cell<(u64, u32, u64)>; N]);

impl<const N: usize> OnTheWay<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0, 0)) }; N])
    }

    /// One more about the thing `key`, which was `whose` here until now.
    pub(super) fn goes(&self, key: u64, whose: u64) {
        let place = |wanted: u64| self.0.iter().find(|own| own.get().0 == wanted);
        if let Some(own) = place(key).or_else(|| place(0)) {
            let (_, left, theirs) = own.get();
            own.set((key, left + 1, if left == 0 { whose } else { theirs }));
        }
    }

    /// One about the thing `key` is there: it is `whose` on all other PCs from now on. True: it is the newest.
    pub(super) fn comes(&self, key: u64, whose: u64) -> bool {
        let Some(own) = self.0.iter().find(|own| own.get().0 == key) else { return true };
        let left = own.get().1 - 1;
        own.set(if left == 0 { (0, 0, 0) } else { (key, left, whose) });
        left == 0
    }

    /// Whose the thing `key` is on all other PCs while this PC is ahead of them; None: it is not.
    pub(super) fn theirs(&self, key: u64) -> Option<u64> {
        self.0.iter().map(Cell::get).find(|own| key != 0 && own.0 == key).map(|own| own.2)
    }

    /// None any longer.
    fn clear(&self) {
        self.0.iter().for_each(|own| own.set((0, 0, 0)));
    }
}

/// This PC's.
static ON_THE_WAY: OnTheWay<THINGS> = OnTheWay::new();
/// Things this PC's scripts gave away and told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// that had no key,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and that could not be told. More than 0: whom something belongs to is another on each PC.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Records done: the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Records about something, or for somebody, that is not here.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Things this PC's scripts would have given away though their end was told.
static ENDS: AtomicU64 = AtomicU64::new(0);
/// Records about something else, done with a thing as the others have it.
static AHEAD: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    ON_THE_WAY.clear();
    [&TOLD, &NAMELESS, &UNSENT, &DONE, &SUM, &GONE, &ENDS, &AHEAD]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The live object with the runtime ID `runtime` is no ship.
pub(super) fn is_thing(runtime: u64) -> bool {
    registry::find(runtime).is_some_and(|own| !pilot::is_ship(Address::of(own)))
}

/// A script of a sector of this PC's would give the thing with the runtime ID `runtime` away. True: its end is told, and it
/// stays as it is (see the head).
pub(super) fn stays(runtime: u64) -> bool {
    let is_ending = leave::key_by_all(runtime).is_some_and(|key| ends(key, gate::tick()));
    ENDS.fetch_add(is_ending.into(), Relaxed);
    is_ending && IS_ON.load(Relaxed)
}

/// The end of the thing with the key `key` is told and not done yet in step `tick`, or X4 is about to do it.
pub(super) fn ends(key: u64, tick: u64) -> bool {
    leave::is_dying(key) || leave::stays_dead(key, tick)
}

/// A script of a sector of this PC's gives the thing with the runtime ID `runtime` away, and X4 does it now. `told`: the
/// record of that action for the thing with a key, None: something in it can not be told.
pub(super) fn tell(runtime: u64, told: impl FnOnce(u64) -> Option<Numbers>) {
    let Some(key) = leave::key_by_all(runtime) else { return count(&NAMELESS) };
    let Some(numbers) = told(key) else { return count(&UNSENT) };
    if !region_things::brings(runtime, &numbers) {
        let whose = registry::find(runtime).map(Address::of).filter(|&own| is_object(own));
        tells(key, numbers, whose.map_or(0, hands::owner_of));
    }
}

/// `thing` is an object of X4's: such a one belongs to somebody.
fn is_object(thing: Address) -> bool {
    thing.component().and_then(|own| own.is_class(class_id::proposed::OBJECT as i32)) == Some(true)
}

/// Tell the record `numbers` of the thing with the key `key`, which all others have or are told first, and have as `whose`.
pub(super) fn tells(key: u64, numbers: Numbers, whose: u64) {
    let is_told = records::free() > SPARE && records::tell(records::DOING, &marked(numbers));
    if is_told {
        ON_THE_WAY.goes(key, whose);
    }
    count(if is_told { &TOLD } else { &UNSENT });
}

/// `numbers`, as the record of a thing that was given away already.
pub(super) fn marked(mut numbers: Numbers) -> Numbers {
    numbers[1] |= MARK;
    numbers
}

/// See `marked`.
pub(super) fn is_marked(numbers: &Numbers) -> bool {
    numbers[1] & MARK != 0
}

/// Every PC: do such a record of slot `slot`. `run`: X4's action on this PC, and the thing it is about; None: something of it
/// is not here.
pub(super) fn go(slot: u32, numbers: &Numbers, run: Option<(impl FnOnce(), Address)>) {
    let [key, what, to, looks, ..] = *numbers;
    count(&DONE);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, what, to, looks), Relaxed);
    let is_newest = slot != view_points::local_slot_now() || ON_THE_WAY.comes(key, to);
    match run {
        Some((run, thing)) if is_newest => launched::quietly(thing, run),
        Some(_) => {}
        None => count(&GONE),
    }
}

/// Every PC: `run`, a record's work with the thing `key`, with that thing as the others have it (see the head).
pub(super) fn as_others<R: Default>(key: u64, run: impl FnOnce() -> R) -> R {
    let ahead = ON_THE_WAY.theirs(key).zip(leave::here(key).filter(|&own| is_object(own)));
    let theirs = ahead.and_then(|(whose, thing)| {
        let whose = if whose == 0 { Address::NULL } else { known::named(whose)? };
        Some((thing, whose))
    });
    let Some((thing, whose)) = theirs else { return run() };
    if thing.offset(object::TRUE_OWNER).load_plain::<Address>() != whose {
        count(&AHEAD);
    }
    belonging_to(thing, whose, run)
}

/// `run` while `thing` belongs to `whose`. Whoever gets it meanwhile keeps it.
pub(super) fn belonging_to<R: Default>(thing: Address, whose: Address, run: impl FnOnce() -> R) -> R {
    let place = thing.offset(object::TRUE_OWNER);
    let own = place.load_plain::<Address>();
    place.store_plain::<Address>(whose);
    guard::finally(run, || {
        if place.load_plain::<Address>() == whose {
            place.store_plain::<Address>(own);
        }
    })
}

/// Its part of the `PERF_SINCE` row: each PC's own.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_rv_ahead", AHEAD.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row. The first two are the same on every PC, and `sown_rv_unsent` is 0.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rv_done", DONE.load(Relaxed));
    row.hex64("sown_rv_sum", SUM.load(Relaxed));
    for (name, value) in [
        ("sown_rv_told", &TOLD),
        ("sown_rv_gone", &GONE),
        ("sown_rv_nameless", &NAMELESS),
        ("sown_rv_unsent", &UNSENT),
        ("sown_rv_ends", &ENDS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}
