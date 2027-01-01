//! WHOSE WORK A TOUCH IS (row 491). X4's physics tells of each touch past its queue (0xba600 to 0x99a3f0), and both things hear of it at
//! once (0x9d4910, their slot 539): a missile bursts there, a ship that is hit notes who did it, and scripts hear of both. That is
//! no due event, no Move and no script, and only these three say whose work something is (`local::here`). So what comes of a touch
//! was everybody's, in a sector with an owner too, and that one's PC is not alone with it: the others' copies touch as well.
//! MEASURED (volley438-0594, row 473): 45 hits on a player's ship were heard on the other PC at once, besides the owner's word of
//! the same 45, and took shared numbers there alone. `theirs` has that one kind now. BY READING ALONE the rest: 'has hit another
//! one' (0x4c4) goes by where the shooter is, and how a pilot stands to who hit them is set on each PC by itself (`standing`).
//!
//! THE CURE IS OFF IN EVERY RELEASE: by it scripts answer a touch in another PC's sector some steps later, which players are not to
//! have. `X4MP_TOUCH_WORK=1`, the same on every PC, is for test games; the numbers below count on without it (`sown_to_on`).
//! With it, in a sector with an owner X4 delivers a touch as if it came there by an event of the thing it is about (`local::of_thing`):
//! what it takes is from this PC's own part, what it says goes with the owner's turn, and what another PC's copy says is heard by
//! nobody. X4's random word is as before behind it. In a sector of everybody's all PCs touch alike, and nothing is changed.
//!
//! THE WITNESS. X4's delivery of a touch goes through here. In a sector with an owner, each PC's own numbers:
//! `sown_to_touches`: deliveries. `sown_to_heard`: events of one that went to a script at once, as everybody's. `sown_to_ids`:
//! numbers all PCs share that were taken in one. The last two are the fault wherever they are above 0.
//! `sown_to_in`: 1: X4's delivery goes through here. `sown_to_on`: 1: with the cure.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Address, Row, gate, guard, image, mem, net, patch};

use super::events::count;
use super::wanted::x4s;
use super::{Decides, decides, local};

/// X4 delivers the touch at the first address to the listener at the second: who it is about, and the game time.
pub(super) type TouchFn = extern "C" fn(Address, Address, Address, f64);
/// `TouchFn`, and the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const TOUCH: (u32, &CStr) = (0x9d_4910, c"34cb47ad58f1641f10a96d8604aad9be4d71f0273ccd943ec1879b064b35e38e");
/// Where X4 finds it: the third entry of the event's table.
const ENTRY: u32 = 0x2ba_5ea8;

/// The switch.
const SWITCH: &CStr = c"X4MP_TOUCH_WORK";

/// A touch is the work of the sector it is in.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// X4's entry leads to us.
static IN_PLACE: AtomicBool = AtomicBool::new(false);
/// A touch in a sector with an owner is delivered now, on the frame thread.
static IS_AT: AtomicBool = AtomicBool::new(false);
/// See the head.
static TOUCHES: AtomicU64 = AtomicU64::new(0);
static HEARD: AtomicU64 = AtomicU64::new(0);
static IDS: AtomicU64 = AtomicU64::new(0);

/// X4's function and its place in the table are the known ones.
pub(super) fn prepared() -> bool {
    let held = || image::address(ENTRY).read::<Address>();
    image::mapped(TOUCH.0)
        && image::mapped(ENTRY)
        && mem::hash_ok_at(image::address(TOUCH.0).as_c().cast_const(), 16, TOUCH.1)
        && (IN_PLACE.load(Relaxed) || held() == Some(image::address(TOUCH.0)))
}

/// At the start of a step, on the frame thread: X4's entry leads to us. It stays so: without an owner all goes on to X4.
pub(super) fn install() -> bool {
    if IN_PLACE.load(Relaxed) {
        return true;
    }
    let ours = Code::of::<TouchFn>(on_touch).address();
    let is_in = prepared() && patch::swap_entry(image::address(ENTRY), image::address(TOUCH.0), ours);
    IN_PLACE.store(is_in, Relaxed);
    is_in
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(length == 1 && text[0] == b'1', Relaxed);
    [&TOUCHES, &HEARD, &IDS].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_to_in", IN_PLACE.load(Relaxed).into()).u64("sown_to_touches", TOUCHES.load(Relaxed));
    row.u64("sown_to_on", IS_ON.load(Relaxed).into());
    row.u64("sown_to_heard", HEARD.load(Relaxed)).u64("sown_to_ids", IDS.load(Relaxed));
}

/// X4 delivers a touch.
extern "C" fn on_touch(event: Address, hears: Address, about: Address, time: f64) {
    let x4 = || x4s::<TouchFn>(TOUCH.0)(event, hears, about, time);
    let is_owned = super::requested()
        && gate::on_frame_thread()
        && gate::boot_phase() == 3
        && !local::in_sector()
        && decides(local::sector_key(about.value())) != Decides::Everyone;
    if is_owned { at(about.value(), IS_ON.load(Relaxed), x4) } else { x4() }
}

/// `run` delivers a touch the thing at `about` has in a sector with an owner, as that sector's work if `is_work`.
pub(super) fn at(about: usize, is_work: bool, run: impl FnOnce()) {
    count(&TOUCHES);
    let before = IS_AT.swap(true, Relaxed);
    let run = || if is_work { local::of_thing(about, run) } else { run() };
    guard::finally(run, || IS_AT.store(before, Relaxed));
}

/// A script hears of an event at once, as of everybody's.
pub(super) fn heard() {
    HEARD.fetch_add(IS_AT.load(Relaxed).into(), Relaxed);
}

/// A number all PCs share is taken.
pub(super) fn takes_shared() {
    IDS.fetch_add(IS_AT.load(Relaxed).into(), Relaxed);
}

/// See `HEARD` and `IDS`.
#[cfg(test)]
pub(super) fn counted() -> [u64; 2] {
    [&HEARD, &IDS].map(|own| own.load(Relaxed))
}
