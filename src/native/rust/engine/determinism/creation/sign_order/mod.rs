//! X4MP_SIGN_ORDER (default `1`, `stations`): the advertising signs beside a highway are the same on every PC.
//!
//! When somebody comes near a highway, X4 puts signs up beside it (0x5fcdd0). It lists the sector's stations by their
//! place on the highway, and in each stretch of 25 km an owner's signs show what the LAST of their stations makes. The
//! place comes from a search in steps of up to a kilometre, so two stations close together often have the very same
//! one. X4 then sorts them by where they lie in this PC's memory: two PCs take the wares of another station, put up
//! another number of signs, and from there on every new object has another number on one of them.
//!
//! Here X4 sorts as it does, and stations of one place then go by the key all PCs share.
//!
//! 0: X4's own order, only counted; 1: ours. The same value on every client. A client that cannot put it in ends the
//! session (`stations::refused`).
//! X4MP_TEST_SIGN_MEMORY=1 (test only, one client): X4's sort answers as if this PC's memory had the stations of one
//! place the other way round. Two X4 on one machine often have them alike.
//! History: docs/native/history/sign_order.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Component, Row, gate, image, lockstep};

use crate::determinism::creation::world_identity;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_SIGN_ORDER";
/// The test's help; nobody's default, no host sends it.
const TEST: &CStr = c"X4MP_TEST_SIGN_MEMORY";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch not set (no build of ours: the native Linux X4): nothing of this is put in.
const UNSET: u32 = 2;

/// X4's sort of the stations beside a highway: the first, behind the last, how many, X4's comparison (an empty value).
type Sort = extern "C" fn(usize, usize, usize, u8);

/// Where that sort stands.
const SORT: u32 = 0x0069_1d90;
/// Its call in the sign maker; every other call is the sort's own.
static CALL: facts::Site = facts::Site::new(0x005f_d25d, &[], None, SORT, SiteKind::Call, 0);
/// Our jump's bytes.
const PAGE: usize = 4096;

/// A station beside a highway, as X4 lists it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Beside {
    /// Its place on the highway: 0 the beginning, 1 the end.
    place: f32,
    /// Nothing.
    pad: u32,
    /// The station.
    station: usize,
}

x4::plain_struct!(Beside { place, pad, station });

/// What parts two stations of one place: the key all PCs share, and behind it the number, for one without a key.
type Rank = [u64; 2];

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The test's help, read with it.
static TESTED: AtomicU32 = AtomicU32::new(0);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The call, patched.
static SITE: Site = Site::new();
/// The jump it goes through (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// What the sorts in a step showed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Seen {
    /// Highways that got signs and have a station beside them.
    roads: u64,
    /// Those stations.
    stations: u64,
    /// Stations at the very place of the one before.
    ties: u64,
    /// Places with several stations that this PC's memory had in another order than ours.
    turned: u64,
    /// Stations without a shared key: their number parted them.
    nameless: u64,
    /// Every list as the sign maker got it, in one number.
    sum: u64,
    /// The same lists as this PC's memory would have had them.
    x4: u64,
    /// The last tie: the step, the first two stations as the sign maker got them.
    last: [u64; 3],
}

/// Those of this session.
static SEEN: Cell<Seen> =
    Cell::new(Seen { roads: 0, stations: 0, ties: 0, turned: 0, nameless: 0, sum: 0, x4: 0, last: [0; 3] });

/// The switch: 0, 1 or `UNSET`.
fn requested() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = match text.get(..length) {
        Some(b"0") => 0,
        Some(b"1") => 1,
        _ => UNSET,
    };
    let length = switches::setting(TEST, &mut text) as usize;
    TESTED.store(u32::from(text.get(..length) == Some(b"1")), Relaxed);
    SWITCHED.store(value, Relaxed);
    value
}

/// A step begins (frame thread): the call is ours before the first highway wakes, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if requested() != UNSET => {
            let is_taken = arm();
            if !is_taken {
                let _ = put_back();
            }
            ARMED.store(if is_taken { 1 } else { 2 }, Relaxed);
        }
        1 if !SITE.owned() => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the call, or lost it: the others go on with our order.
pub(crate) fn refused() -> bool {
    requested() == 1 && ARMED.load(Relaxed) == 2
}

/// The call ours, or false.
fn arm() -> bool {
    if SITE.installed() {
        return true;
    }
    SITE.aim_call(&CALL, c"sign_order", None);
    let stub = STUB.get().or_else(|| Stub::near(&CALL, Code::of(sort as Sort), |start| SITE.reaches(start)));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"sign_order", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// X4's call as it was; false: it did not go back.
fn put_back() -> bool {
    !SITE.installed() || SITE.restore()
}

/// At the gate's stop; the counts begin anew with the next session.
pub(crate) fn restore() -> bool {
    let is_back = ARMED.swap(0, Relaxed) == 0 || put_back();
    SEEN.set(Seen::default());
    is_back
}

/// What parts the station at `station` from another one of its place.
fn rank_of(station: usize) -> Rank {
    let number =
        Component::from_ptr(Address::new(station).as_c()).and_then(Component::runtime_id).unwrap_or(0);
    [world_identity::portable_key(number), number]
}

/// The stations of one place in `list` the other way round, as another PC's memory may have them (test only).
fn turn(list: &mut [Beside]) {
    list.chunk_by_mut(|one, next| one.place == next.place).for_each(<[Beside]>::reverse);
}

/// `sum` and behind it `list` as it stands.
fn with(sum: u64, list: &[Beside], rank_of: impl Fn(usize) -> Rank) -> u64 {
    list.iter().fold(sum, |sum, it| {
        lockstep::mix(lockstep::mix(sum ^ u64::from(it.place.to_bits())) ^ rank_of(it.station)[0])
    })
}

/// Puts the stations of one place in `list`, which X4 has sorted, into our order (`ours`; else they are only counted).
/// What was seen up to now goes in and comes out; `step` is written beside a tie.
fn part(list: &mut [Beside], ours: bool, step: u64, mut seen: Seen, rank_of: impl Fn(usize) -> Rank) -> Seen {
    if list.is_empty() {
        return seen;
    }
    seen.roads += 1;
    seen.stations += list.len() as u64;
    seen.nameless += list.iter().filter(|it| rank_of(it.station)[0] == 0).count() as u64;
    seen.x4 = with(seen.x4, list, &rank_of);
    for alike in list.chunk_by_mut(|one, next| one.place == next.place) {
        if alike.len() < 2 {
            continue;
        }
        seen.ties += alike.len() as u64 - 1;
        seen.turned += u64::from(!alike.is_sorted_by_key(|it| rank_of(it.station)));
        if ours {
            alike.sort_unstable_by_key(|it| rank_of(it.station));
        }
        seen.last = [step, rank_of(alike[0].station)[0], rank_of(alike[1].station)[0]];
    }
    seen.sum = with(seen.sum, list, &rank_of);
    seen
}

/// In the place of X4's call: its sort, then stations of one place in our order; in a step they are counted.
extern "C" fn sort(begin: usize, end: usize, count: usize, less: u8) {
    if let Some(x4s) = image::address(SORT).as_c_fn::<Sort>() {
        x4s(begin, end, count, less);
    }
    let length = end.saturating_sub(begin) / size_of::<Beside>();
    if length == 0 {
        return;
    }
    let is_in_step =
        gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread();
    let list = slice_mut(Address::new(begin).as_c().cast::<Beside>(), length);
    let ours = requested() == 1;
    if TESTED.load(Relaxed) == 1 {
        turn(list);
    }
    let seen = part(list, ours, gate::tick(), SEEN.get(), rank_of);
    if is_in_step {
        SEEN.set(seen);
    }
}

/// The status row's fields. `hs_armed` 1 ours, 2 refused; `hs_on` 1 our order, 0 X4's. Alike on every PC (not under
/// sharing, where each PC has the signs of its own player's highways): highways that got signs (`hs_roads`), the
/// stations beside them, those at the very place of another one (`hs_ties`), all lists as the sign maker got them
/// (`hs_sum`), the last tie as step:station:station. A PC's own: `hs_turned`, places where this PC's memory had the
/// stations in another order than ours; `hs_x4`, the same lists as the memory had them: unlike with a like `hs_sum` =
/// here two PCs would have parted without us. `hs_nameless`: stations without a shared key, goal 0. `hs_test` stands
/// there only when a test turned this PC's memory round.
pub(crate) fn fields(row: &mut Row<'_>) {
    if requested() == UNSET {
        return;
    }
    let seen = SEEN.get();
    row.uint("hs_armed", ARMED.load(Relaxed)).uint("hs_on", requested());
    for (name, count) in [
        ("hs_roads", seen.roads),
        ("hs_stations", seen.stations),
        ("hs_ties", seen.ties),
        ("hs_turned", seen.turned),
        ("hs_nameless", seen.nameless),
    ] {
        row.u64(name, count);
    }
    if TESTED.load(Relaxed) == 1 {
        row.uint("hs_test", 1);
    }
    row.hex64("hs_sum", seen.sum);
    row.hex64("hs_x4", seen.x4);
    let [step, one, next] = seen.last;
    row.u64("hs_last", step);
    for station in [one, next] {
        row.append_text(":");
        row.append_hex64(station);
    }
}

#[cfg(test)]
mod tests;
