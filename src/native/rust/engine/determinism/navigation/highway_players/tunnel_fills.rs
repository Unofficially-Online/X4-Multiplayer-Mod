//! X4 fills the tunnel of a highway around its rider with small ships of its own (READING, 0x5ef820): so many as it opens, and up to
//! three more whenever it looks and some are gone. One function makes each (0x5f06b0), called from those two places.
//!
//! With shared sectors only the PCs that show a tunnel make its ships. While its sector stands between its hand-over and its opening
//! that is one thing more for the PCs to find unequal: a ship that one of them lacks costs the sector another turn before it opens.
//! MEASURED (loop3-0562-newborn, kit 0562, three players): 94f was handed over in 4,004 with player 1 on the way into it, PCs 1 and 3
//! made ships for a tunnel from 4,018 on, and in 4,074 the look of PC 2, whose sector it was, found five that it did not have
//! (`sown_eq_alone` 5, which must stay 0). They ended behind one more turn, in 4,187. That the tunnel lay in 94f is an INFERENCE.
//! The small traffic outside of tunnels makes no ship in such a sector (`craft`), and now a tunnel there gets none either. X4 looks
//! again at its next pass, and fills the tunnel as soon as the sector is open. A rider sees none of them meanwhile.
//!
//! Both calls go through one jump of ours. A client that cannot put it in makes the ships as before, and the look finds them.
//! `sown_cf_fills`: 1 ours, 2 refused. `sown_cf_unfilled`: ships a tunnel did not get, each PC's own number, for only some show
//! it; above 0 it says that the case has come and this stands. `sown_eq_alone` is to stay 0 then.
//! Not covered: the ships a tunnel has when its sector is handed over; they are told to the other PCs as any new ship is.
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, image};

use super::ships_read::find_highway;
use super::state::STATE;
use crate::perf::sector_owner::craft;

/// X4 makes one ship for a scene: the scene, which job it is to come from, and whether the tunnel has just opened.
type Fills = extern "C" fn(Address, Address, u8);

/// Where it is.
const FILLS: u32 = 0x005f_06b0;
/// Its calls: as a tunnel opens, and later.
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x005e_fa70, &[], None, FILLS, SiteKind::Call, 0),
    facts::Site::new(0x005f_01ed, &[], None, FILLS, SiteKind::Call, 0),
];
/// Our jump's bytes.
const PAGE: usize = 4096;

/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Their jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// A step begins (frame thread): the calls are ours before the first scene can ask.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if STATE.installed.is_set() => {
            let is_ours = arm();
            if !is_ours {
                give_back();
            }
            ARMED.store(if is_ours { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// See `sown_cf_fills`.
pub(crate) fn armed() -> u64 {
    ARMED.load(Relaxed).into()
}

/// Both of X4's calls go to `fills` through a jump of ours; or false.
fn arm() -> bool {
    if SITES.iter().all(Site::installed) {
        return true;
    }
    let aim = |to: Option<Code>| {
        SITES.iter().zip(&CALLS).for_each(|(site, call)| site.aim_call(call, c"tunnel_fills", to));
    };
    aim(None);
    let reaches = |start| SITES.iter().all(|site| site.reaches(start));
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALLS[0], Code::of::<Fills>(fills), reaches)) else {
        return false;
    };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    reaches(stub.code()) && SITES.iter().all(Site::install)
}

/// What is ours of them is X4's again.
fn give_back() -> bool {
    SITES.iter().fold(true, |ok, site| (!site.installed() || site.restore()) && ok)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    give_back()
}

/// X4 makes a ship for the tunnel of `scene`: not while its sector stands.
extern "C" fn fills(scene: Address, job: Address, is_opening: u8) {
    if STATE.installed.is_set() && find_highway(scene).is_some_and(craft::is_unfilled) {
        return;
    }
    if let Some(x4s) = image::address(FILLS).as_c_fn::<Fills>() {
        x4s(scene, job, is_opening);
    }
}
