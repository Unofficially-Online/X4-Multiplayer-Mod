//! NO SHIP TAKES A DRONE IN AT ITS ARRIVAL ANY LONGER BY A WORD OF A SCRIPT THAT HAS ENDED (row 609).
//! X4's collecting script sends a drone home with an action (READING, 0x10a3c10) that does two things: it lets the drone pass through
//! its home ship (`dock_pairs`), and it has that ship listen for the drone's arrival at the end of its way. A ship or station that hears
//! of one takes the drone away at once (READING, 0x4cf780). Nothing takes the listener out when the action is broken off, and while a
//! sector has an owner the action runs on that PC alone.
//! Behind an opening the pilot of each drone begins anew on every PC and flies home by X4's script for docking. Where the home ship
//! still listened the drone was gone as it came into its dock; elsewhere it lay there until X4 collected it.
//! MEASURED (crates572-0595w24, both logs): 98fcb opened in 2,743 with eight such drones, and four of them had their pair at the owner
//! alone. Four ended in one step on both PCs, and four some 85 steps sooner on the PC of the owner: 8005e15b81be70ac came into the dock
//! 800002986f49a4ad in 2,904 on both and was gone in 2,906 on the one and in 2,991 on the other. So its dock was free sooner there, the
//! next drone had it in 2,909, and the game parted in 2,910. X4 writes who listens into its saves: in a pair of saves of another game
//! (r60on-dayC1-0595w21, 13,027) the home ship listened for the arrival of one drone on one PC alone, and every other ear of a ship for
//! a drone was alike. That it was these four and no others is INFERENCE: no row names them.
//!
//! So in the step of a hand-over and in that of an opening, behind the end of the scripts, every PC, the owner too, takes out each ship
//! or station that listens for the arrival of a ship of that sector. X4 has no other use for one (READING: 0x10a3c10 alone puts it in),
//! and a script that sends the drone home later puts it in again.
//! WHAT IS OTHERWISE THAN IN X4: such a drone lies in its dock for some three seconds, as one does that was sent home by the script for
//! docking.
//!
//! In `PERF_NEXT`, each PC's own: `sown_hj_off`, listeners taken out, above 0 this stands; `sown_hj_last`, the key of the last drone;
//! `sown_hj_full`, drones with more of them than one looks for, goal 0. `X4MP_HOME_HEARS=0`, the same on every PC: none is taken out,
//! and `sown_hj_off` counts what would be.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::event_source;
use x4::facts::Slot;
use x4::{Address, Cell, Row, image, mem, net, registry};

use super::events::count;
use super::wanted::x4s;
use super::{crossed, leave, pilot};

/// X4 takes a listener out: the source, who listens, the event's number.
type RemoveFn = extern "C" fn(Address, Address, i32);

/// See the head of this file.
const SWITCH: &CStr = c"X4MP_HOME_HEARS";
/// X4's number of the event of a ship that is at the end of its way (its GetType, 0x14f6f0).
const ARRIVES: i32 = 0x18;
/// Where a listener is told of it, in its table of functions,
const HEARS: Slot = Slot(185);
/// and what stands there for a ship or a station: it takes the one that arrives away.
const TAKES_IN: u32 = 0x4c_f780;
/// See `RemoveFn`.
const REMOVE: u32 = 0x99_9fb0;
/// They with the SHA-256 of their first 16 bytes.
const KNOWN: [(u32, &CStr); 2] = [
    (TAKES_IN, c"e91fe28201628673a0578557a991267105bc3cb66fc0c19f9edf92b0295a40c7"),
    (REMOVE, c"7c0359ff8e244015b3473d2c54c062b65558aea636550799e82f29ff13146b26"),
];
/// Ships and stations that listen for one drone, at most. Its home ship alone is expected.
const MOST: u64 = 16;

/// It is not `0`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `sown_hj_off`,
static OFF: AtomicU64 = AtomicU64::new(0);
/// `sown_hj_last`
static LAST: AtomicU64 = AtomicU64::new(0);
/// `sown_hj_full`
static FULL: AtomicU64 = AtomicU64::new(0);

/// X4's functions are those we know.
pub(super) fn prepared() -> bool {
    KNOWN.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    [&OFF, &LAST, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_hj_off", OFF.load(Relaxed)).hex_u64("sown_hj_last", LAST.load(Relaxed));
    row.u64("sown_hj_full", FULL.load(Relaxed));
}

/// Every PC in the same step, behind the end of the scripts in the sector with the objects `list` (their runtime IDs), which is
/// handed over or opens: see the head.
pub(super) fn go(list: &[Cell<u64>]) {
    let takes_in = image::address(TAKES_IN);
    for runtime in list.iter().map(Cell::get) {
        let ship = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own));
        let Some(ship) = ship.filter(|own| own.offset(event_source::LISTENERS).load_plain::<usize>() != 0)
        else {
            continue;
        };
        let home = || crossed::listeners(ship, ARRIVES).find(|&own| own != ship && is_home(own, takes_in));
        let off = if IS_ON.load(Relaxed) {
            let Some(off) = all_off(home, |home| x4s::<RemoveFn>(REMOVE)(ship, home, ARRIVES)) else {
                count(&FULL);
                continue;
            };
            off
        } else {
            home().is_some().into()
        };
        if off != 0 {
            OFF.fetch_add(off, Relaxed);
            LAST.store(leave::key_by_all(runtime).unwrap_or(0), Relaxed);
        }
    }
}

/// `listener` answers to an arrival with the function at `takes_in`.
pub(super) fn is_home(listener: Address, takes_in: Address) -> bool {
    !listener.is_null()
        && listener.load_plain::<Address>().offset(HEARS.offset()).load_plain::<Address>() == takes_in
}

/// Whoever `next` finds is taken `off`, one after the other, until there is none. How many; None: they do not get fewer.
pub(super) fn all_off(next: impl Fn() -> Option<Address>, off: impl Fn(Address)) -> Option<u64> {
    for many in 0..MOST {
        let Some(own) = next() else { return Some(many) };
        off(own);
    }
    None
}
