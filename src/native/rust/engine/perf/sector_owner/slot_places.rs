//! HOW FAR IT IS TO A SEAT IS THE SAME ON EVERY PC (row 502). A script asks how far somebody is from a slot: a chair, a place to
//! stand, the pilot's seat. X4 works the slot's place out as its thing stands just then, whatever has turned or moved there
//! counted (0xcf26dd, READING). A chair turns only where somebody is near (`script_chairs`), so a PC without a player there has the
//! seat elsewhere, and hears in another step that somebody has come near enough.
//! MEASURED (row 502, a game on the public server, both logs and both records of the questions): X4's people listen in every step
//! whether a walker is within 3 m of their chair. Both PCs had the person in the same place to the last digit, and heard it in
//! 36,964 and in 36,973. What the script made then took its shared number nine steps apart: the worlds split, and were the same
//! again behind it. MEASURED before (row 303, docks406-0582): the same script, 7,135 and 7,136, and there they parted. INFERENCE:
//! that the chair stood otherwise; no row says how it stood.
//!
//! So a script that every PC runs hears the distance to where X4's files have the slot, turned nowhere, on all of them, the one
//! with the player too. In every sector: in one that is everybody's the same chair may still stand otherwise behind an opening.
//! Nobody is moved by it. What it costs: such a listener may hear some steps sooner or later than in the plain game.
//! WHAT REALLY MOVES STAYS AS IT IS: a lift is on another floor, and a script that waits for it would wait for ever. Where X4 has
//! the slot further from there than `NEAR`, more than any chair turns a seat, its own place counts, as before.
//!
//! In `PERF_NEXT`. The same on every PC: `sown_yk_asked`, such questions, above 0 says that this stands, and `sown_yk_sum`, made of
//! when, of which thing and of the place that was heard. Each PC's own: `sown_yk_turned`, questions in which X4 had the slot
//! elsewhere here, unlike says that this was needed; `sown_yk_last` names them, `step:thing`; `sown_yk_away`, those in which X4's
//! own place counted. That one unlike, and `_sum` with it: a lift that only one PC has on its way.
//! `X4MP_SLOT_PLACES=0` takes each PC's own place again and counts all the same.
//! Not covered: a thing that itself moves in its room, and what a script measures without X4's property `distanceto`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component::proposed::function::CONNECTION_TRANSFORM;
use x4::{Address, Row, gate, lockstep, net};

use super::attention::{self, runtime_of};
use super::events::count;
use super::lasts::Lasts;
use super::{answers, leave, looks, told};

/// `0`: each PC takes its own.
const SWITCH: &CStr = c"X4MP_SLOT_PLACES";
/// Where a slot of a thing is: the thing, where that goes, the slot, the time, whether the thing's joints count, whether what has
/// moved does, the bones of somebody or null. It gives back where that went.
pub(super) type PlaceFn = extern "C" fn(Address, Address, Address, f64, u8, u8, Address) -> Address;
/// That (9.00).
pub(super) const PLACE: u32 = CONNECTION_TRANSFORM.rva;

/// A place as X4 writes it: the point, then three rows of a turn, four numbers each.
#[repr(C, align(16))]
struct Pose([f32; 16]);

/// A slot that is no further than this from where X4's files have it, in metres, has only been turned with its chair.
const NEAR: f32 = 2.0;
/// This much is no difference: the last digits of adding up.
const SAME: f32 = 0.001;

/// See the head.
static ASKED: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static TURNED: AtomicU64 = AtomicU64::new(0);
static AWAY: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<2, 6> = Lasts::new();
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &SUM, &TURNED, &AWAY].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_yk_asked", ASKED.load(Relaxed)).hex_u64("sown_yk_sum", SUM.load(Relaxed));
    row.u64("sown_yk_turned", TURNED.load(Relaxed)).u64("sown_yk_away", AWAY.load(Relaxed));
    LAST.field(row, "sown_yk_last");
}

/// How X4 has a slot `here`, held against where its files have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stands {
    /// There,
    There,
    /// turned with its chair,
    Turned,
    /// or really elsewhere, or the files' place is none.
    Away,
}

/// See `Stands`: the points alone, for a distance goes by no more.
pub(super) fn stands(here: &[f32; 16], built: &[f32; 16]) -> Stands {
    let way = (0..3).map(|at| here[at] - built[at]).map(|way| way * way).sum::<f32>();
    if way <= SAME * SAME {
        Stands::There
    } else if way <= NEAR * NEAR {
        Stands::Turned
    } else {
        Stands::Away // no number, too
    }
}

/// One number of the step `tick` for a slot of the thing with the key `key` that was heard to be at `place`. Added up they are in
/// no order.
pub(super) fn mark(tick: u64, key: u64, place: &[f32; 16]) -> u64 {
    let point = place[..3].iter().fold(0, |all, own| lockstep::mix(all ^ u64::from(own.to_bits())));
    lockstep::seed(0, tick, key, point, 0, 0)
}

/// Every PC runs the script that asks now, and none asks for itself alone.
fn is_for_all() -> bool {
    attention::is_on()
        && (looks::is_checking() || told::is_outside() && told::is_common())
        && !answers::asking()
}

/// A script asks how far something is from the slot `at` of the live `thing`: X4 writes to `to` where that is, and measures then.
pub(super) extern "C" fn on_place(
    thing: Address,
    to: Address,
    at: Address,
    time: f64,
    joints: u8,
    moved: u8,
    bones: Address,
) -> Address {
    let place = CONNECTION_TRANSFORM.as_c_fn::<PlaceFn>();
    let given = place(thing, to, at, time, joints, moved, bones);
    if given.is_null() || !is_for_all() {
        return given;
    }
    let mut built = Pose([0.0; 16]);
    let _ = place(thing, Address::new((&raw mut built).expose_provenance()), at, time, 0, 0, bones);
    let here = given.load_plain::<[f32; 16]>();
    let (tick, key) = (gate::tick(), leave::key_by_all(runtime_of(thing)).unwrap_or(0));
    count(&ASKED);
    let stands = stands(&here, &built.0);
    let takes_files = stands != Stands::Away && IS_ON.load(Relaxed);
    SUM.fetch_add(mark(tick, key, if takes_files { &built.0 } else { &here }), Relaxed);
    match stands {
        Stands::There => {}
        Stands::Turned => {
            count(&TURNED);
            LAST.add([tick, key]);
        }
        Stands::Away => count(&AWAY),
    }
    if takes_files {
        given.store_plain(built.0);
    }
    given
}
