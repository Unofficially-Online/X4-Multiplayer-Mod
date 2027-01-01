//! A LAUNCH OUT OF A DOCK IS OVER WHERE A SHIP CROSSES. When X4 launches a ship it hangs three influences on it: for some seconds
//! it speeds up by nothing, ahead, back or sideways, and so it cannot brake either. Where a turn lets a ship out of a dock on the
//! other PCs, X4 launches it there too, later than on its owner's PC. MEASURED (near38-cont, all 3,655 crossings): 99c78 in 2,895
//! and ba234 in 10,060 crossed in travel at 300 m/s, alike in everything but what they can do: on one PC these accelerations
//! were nothing, and the way they take to stop 150 m, not 1,603 and 1,915. Top speeds and turning were alike, and nothing else
//! in X4 takes these alone (READING). That it was a launch is INFERENCE: the counters say it from now on.
//!
//! So every PC ends what a launch has left on a ship, in the step of its crossing, before X4 works out once more what it can fly
//! (`powers`), and where a sector opens, behind a hand-over that flew (`fought`) or that stood (`hit_here`). There the ship of a
//! player keeps it, for that player sees it. X4 looks at the list the next time when it would have.
//! Where one stood it was left as it was at first, for a launch is over some seconds later. But its owner's ships fly until the
//! last turn, and until such a launch is over the ship cannot brake on one PC and can on the others (READING, row 488; no game has
//! shown it). `X4MP_SECTOR_STOOD_LAUNCH=0` leaves it so.
//! What it costs: a ship that crosses within those seconds has its thrust back a little sooner.
//!
//! `sown_lc_crossed`: ships that had something of a launch left where they crossed, `sown_lc_opened`: where their sector opened
//! behind a hand-over that flew, `sown_lc_stood`: behind one that stood, `sown_lc_ended`: how many influences that were. Each PC has
//! its own numbers; `sown_lc_crossed` unlike on two PCs and `sown_pw_sum` alike: this was needed. In the log of a test (check=true,
//! `asks`) `=4013` names the ship and how many.
//! Not covered: a launch that begins behind the opening on one PC alone.
use core::ffi::CStr;
use core::ops::RangeInclusive;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::envelope_profile::proposed::{self as profile, global::VTABLE};
use x4::data::influence_list::{self, proposed::function::SWEEP};
use x4::data::object;
use x4::{Address, Row, image, mem, net};

use super::asks;
use super::events::count;
use super::spaces::each;

/// X4 takes out of the list at this address what is over, if it is time to look.
type SweepFn = extern "C" fn(Address);
/// The SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const SWEEPS: &CStr = c"29d235206498b353fc5db3d4c552dce8b09bffffd1dd93a61e6dd75f5e4764b7";

/// What the three influences say they are: of the acceleration ahead, back and sideways.
pub(super) const KINDS: RangeInclusive<u32> = 0xc..=0xe;
/// In an influence: how long it lasts.
pub(super) const LASTS: usize = 8;
/// The times that make up when it is over: when it began, and its four parts.
const TIMES: [usize; 5] = [profile::START, profile::WAITS, profile::RISES, profile::STAYS, profile::FALLS];
/// The number the log has for this: see the head.
const LAUNCHED: u32 = 0x4013;

/// `0`: a launch goes on where a sector opens that stood still.
const SWITCH: &CStr = c"X4MP_SECTOR_STOOD_LAUNCH";

/// See the head.
static CROSSED: AtomicU64 = AtomicU64::new(0);
static OPENED: AtomicU64 = AtomicU64::new(0);
static STOOD: AtomicU64 = AtomicU64::new(0);
static ENDED: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static ENDS_STOOD: AtomicBool = AtomicBool::new(true);

/// X4's function is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    image::mapped(VTABLE.rva)
        && image::mapped(SWEEP.rva)
        && mem::hash_ok_at(image::address(SWEEP.rva).as_c().cast_const(), 16, SWEEPS)
}

/// Another session begins.
pub(super) fn forget() {
    [&CROSSED, &OPENED, &STOOD, &ENDED].into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ENDS_STOOD.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// Every influence in `list` that a launch has hung there is over; `is_launch`: what X4 calls how long one lasts. How many.
pub(super) fn over(list: Address, is_launch: Address) -> u64 {
    let mut all = 0;
    each(list, |kind, influence| {
        if !KINDS.contains(&(kind as u32)) || influence == 0 {
            return;
        }
        let lasts = Address::new(influence as usize).offset(LASTS).load_plain::<Address>();
        if !lasts.is_null() && lasts.load_plain::<Address>() == is_launch {
            TIMES.into_iter().for_each(|at| lasts.offset(at).store_plain::<f64>(0.0));
            lasts.offset(profile::IS_HELD).store_plain::<u8>(0);
            all += 1;
        }
    });
    all
}

/// `sweeps` looks at `list` now, and the next time when it would have.
pub(super) fn swept(list: Address, sweeps: impl FnOnce(Address)) {
    let next = list.offset(influence_list::NEXT_SWEEP);
    let kept = next.load_plain::<f64>();
    next.store_plain::<f64>(0.0);
    sweeps(list);
    next.store_plain::<f64>(kept);
}

/// Nothing of a launch is left on `ship`; `all` counts the ships that had something.
fn ends(ship: Address, all: &AtomicU64) {
    let list = ship.offset(object::INFLUENCES).load_plain::<Address>();
    if list.is_null() {
        return;
    }
    let ended = over(list, image::address(VTABLE.rva));
    if ended != 0 {
        swept(list, |list| SWEEP.as_c_fn::<SweepFn>()(list));
        count(all);
        ENDED.fetch_add(ended, Relaxed);
        if asks::wanted() {
            asks::answered(0, ship.value(), LAUNCHED, ended);
        }
    }
}

/// The live `ship` has crossed, and nothing waits for it any longer.
pub(super) fn crossed(ship: Address) {
    ends(ship, &CROSSED);
}

/// The sector of the live `ship`, which no player is in, opens.
pub(super) fn opens(ship: Address) {
    ends(ship, &OPENED);
}

/// The same of one that stood still while it was handed over.
pub(super) fn stood(ship: Address) {
    if ENDS_STOOD.load(Relaxed) {
        ends(ship, &STOOD);
    }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lc_crossed", CROSSED.load(Relaxed));
    row.u64("sown_lc_opened", OPENED.load(Relaxed));
    row.u64("sown_lc_stood", STOOD.load(Relaxed));
    row.u64("sown_lc_ended", ENDED.load(Relaxed));
}
