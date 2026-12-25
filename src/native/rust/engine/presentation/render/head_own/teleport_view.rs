//! U::Player's teleport handler resets the cockpit view for the player it moves, whoever that is; the pilot teleport
//! module runs that handler for every player on every client, so another player's teleport took this client's camera
//! to that player. The native stub (C's hown_tele_write) runs the reset only for the judge cell's player (r13).
//! The stand-up the handler calls next resets the view again in an external view: judged the same way.
//! U::Player slot 114 (a parent change) moves the camera in an external view for the player it runs for: its
//! two camera loads hand a foreign player (rbp) no camera, so X4's own null checks skip the camera's blocks.
//! The live stream's UI call, replayed on every client for the streamer (rdx), runs this client's UI
//! controller and camera zoom: its controller load sends a foreign streamer past the zoom's call (its zoom
//! set to 1). The cinematic camera key's UI call is its twin up to the zoom's call: a second copy of the
//! same stub, with its own counts.
//! Every site is installed at the first tick: pilot death and pilot helm pin the functions at their arming.
//! Three sites cross a 16-byte block (one compare-and-swap cannot hold them): all sites switch in one thread
//! freeze, none while a frozen thread stands inside one.
use core::ffi::{CStr, c_uint};

use x4::patch::{self, CodeWriter};
use x4::thread::{CONTROL, sleep};
use x4::{Address, CText, Ordering, image};

use super::c_api;
use super::camera_owner::{reachable, site};
use super::state::STATE;
use super::types::PAGE_BYTES;

/// `mov dl,1; call` of the handler's reset, replaced by the call of the stub and a two-byte nop.
pub const SITE: u32 = super::x4_needs::teleport_reset_site();
/// The same two instructions in the stand-up the handler calls next (its reset in an external view).
pub const STAND_SITE: u32 = super::x4_needs::stand_reset_site();
/// Slot 114's camera load before the moved player's own block (the resets and the camera's offset).
pub const EXT_SITE: u32 = super::x4_needs::ext_load_site();
/// Slot 114's camera load before the watched object's reset.
pub const WATCH_SITE: u32 = super::x4_needs::watch_load_site();
/// The live stream's UI controller load (C's hown_stream_write judges it).
pub const STREAM_SITE: u32 = super::x4_needs::stream_load_site();
/// The cinematic camera key's UI controller load (the same C writer, its own counts).
pub const ACTIVATE_SITE: u32 = super::x4_needs::activate_load_site();
/// The judged sites, in the order of the C side's hown_tele_sites: the first CALLS are reset calls.
pub const SITES: usize = 6;
/// The reset calls among them (the handler's, the stand-up's), judged by the stub at STUB.
pub const CALLS: usize = 2;
/// Slot 114's camera loads after them, one stub each.
pub const EXT_LOADS: usize = 2;
/// Each judged site's address, in that order.
const AT: [u32; SITES] = [SITE, STAND_SITE, EXT_SITE, WATCH_SITE, STREAM_SITE, ACTIVATE_SITE];
/// Size of those two instructions.
pub const SITE_BYTES: usize = 7;
/// Location on the head module's near page (after the blur's stub).
pub const STUB: u32 = 0x100;
/// Bytes emitted by the shared native writer.
pub const STUB_BYTES: usize = 57;
/// Slot 114's stubs, one per load, EXT_STUB_STEP apart.
pub const EXT_STUB: u32 = 0x140;
/// Distance between slot 114's stubs.
pub const EXT_STUB_STEP: u32 = 0x40;
/// Bytes of each of slot 114's stubs (C's hown_ext_write).
pub const EXT_STUB_BYTES: usize = 62;
/// The live stream's stub, after slot 114's.
pub const STREAM_STUB: u32 = 0x1c0;
/// Bytes of the live stream's stub (C's hown_stream_write).
pub const STREAM_STUB_BYTES: usize = 77;
/// The cinematic camera key's copy of it (STREAM_STUB_BYTES), the page's last stub.
pub const ACTIVATE_STUB: u32 = 0x210;

/// Site i's stub on the page.
const fn stub(i: usize) -> u32 {
    if i < CALLS {
        STUB
    } else if i < CALLS + EXT_LOADS {
        EXT_STUB + (i - CALLS) as u32 * EXT_STUB_STEP
    } else if AT[i] == STREAM_SITE {
        STREAM_STUB
    } else {
        ACTIVATE_STUB
    }
}

/// Write into a bounded buffer before copying to the protected page.
pub fn write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    let mut bytes = [0; STUB_BYTES];
    let mut ext = [0; EXT_STUB_BYTES];
    let mut stream = [0; STREAM_STUB_BYTES];
    c_api::tele_bytes(bytes.as_mut_ptr()) as usize == bytes.len()
        && code.copy(STUB, &bytes)
        && c_api::stream_bytes(stream.as_mut_ptr()) as usize == stream.len()
        && code.copy(STREAM_STUB, &stream)
        && c_api::activate_bytes(stream.as_mut_ptr()) as usize == stream.len()
        && code.copy(ACTIVATE_STUB, &stream)
        && (CALLS..CALLS + EXT_LOADS).all(|i| {
            c_api::ext_bytes((i - CALLS) as c_uint, ext.as_mut_ptr()) as usize == ext.len()
                && code.copy(stub(i), &ext)
        })
}

/// Seven bytes at each site.
type Sites = [[u8; SITE_BYTES]; SITES];

/// Why both sites stay X4's, or X4's bytes at them and their patches.
fn prepare(base: Address) -> Result<(Sites, Sites), &'static CStr> {
    if STATE.tele_off.is_set() {
        return Err(c"off");
    }
    let Some(page) = STATE.page.get() else {
        return Err(c"page");
    };
    if c_api::tele_pins() == 0 {
        return Err(c"pins");
    }
    if c_api::tele_target() == 0 {
        return Err(c"call");
    }
    let mut original = [[0u8; SITE_BYTES]; SITES];
    let mut patched = [[0u8; SITE_BYTES]; SITES];
    for (i, rva) in AT.iter().enumerate() {
        let rel = patch::rel32(image::address_in(base, *rva), page.address_at(stub(i)).expect("hown_page"));
        if !reachable(rel) {
            return Err(c"reach");
        }
        c_api::tele_original(i as c_uint, original[i].as_mut_ptr());
        patched[i] = site(rel);
    }
    Ok((original, patched))
}

/// Once per arming, at the first tick: every site or none; a refusal (tele_why) leaves X4's resets.
pub fn arm() {
    if STATE.tele_installed.is_set() || STATE.tele_tried.is_set() || c_api::stats_issued() == 0 {
        return;
    }
    STATE.tele_tried.set(true);
    let base = c_api::image_base();
    let reason = match prepare(base) {
        Err(why) => why,
        Ok((original, patched)) => {
            STATE.tele_saved.set(original);
            STATE.tele_patched.set(patched);
            c_api::tele_clear();
            match switch(base, &original, &patched) {
                Err(why) => why,
                Ok(()) => {
                    STATE.tele_installed.set(true);
                    c"-"
                }
            }
        }
    };
    STATE.tele_why.set(CText::of(reason));
}

/// Tries of a switch while a frozen thread stands inside a site.
const SWITCH_TRIES: usize = 8;

/// Every site from `from` to `to`, all or none, every other thread frozen and none inside a site.
fn switch(base: Address, from: &Sites, to: &Sites) -> Result<(), &'static CStr> {
    let at = AT.map(|rva| image::address_in(base, rva));
    let inside =
        |rip: u64| at.iter().any(|a| rip > a.value() as u64 && rip < (a.value() + SITE_BYTES) as u64);
    for _ in 0..SWITCH_TRIES {
        let Some(frozen) = patch::freeze() else {
            return Err(c"freeze");
        };
        if !frozen.threads().all(|(t, _)| t.context(CONTROL).is_some_and(|c| !inside(c.rip()))) {
            frozen.thaw();
            sleep(1);
            continue;
        }
        let held = (0..SITES).find(|&i| at[i].load_plain::<[u8; SITE_BYTES]>() != from[i]);
        let result = match held {
            Some(i) => Err([c"site", c"stand", c"ext", c"watch", c"stream", c"activate"][i]),
            None => match (0..SITES).find(|&i| !patch::write_code_checked(at[i], &to[i])) {
                Some(i) => {
                    (0..i).for_each(|k| {
                        patch::write_code(at[k], &from[k]);
                    });
                    Err(c"write")
                }
                None => Ok(()),
            },
        };
        frozen.thaw();
        return result;
    }
    Err(c"busy")
}

/// A changed installed site stops the gate.
pub fn intact(base: Address) -> bool {
    let patched = STATE.tele_patched.get();
    !STATE.tele_installed.is_set()
        || AT.iter().zip(patched.iter()).all(|(rva, bytes)| image::bytes_are_in(base, *rva, bytes))
}

/// X4's bytes back (all sites in one freeze); the next arming tries again.
pub fn restore(base: Address) {
    let (patched, saved) = (STATE.tele_patched.get(), STATE.tele_saved.get());
    if STATE.tele_installed.is_set() && switch(base, &patched, &saved).is_ok() {
        STATE.tele_installed.set(false);
    }
    STATE.tele_tried.set(false);
}

/// The presentation action X4's cockpit-view key runs (F1), this client's own (pstk_local_press).
pub const OWN_VIEW_KEY: c_uint = 0xb4;

/// Due: own slot 2..N, a reset kept since the last frame (on client k, X4's reset for its player leaves the view
/// detached until the slot's cockpit-view action; slot 1's, X4's own player's, is right).
pub const fn own_view_due(own: u32, kept: i64, seen: i64) -> bool {
    own >= 2 && kept > seen
}

/// Every frame (UI thread, before the scopes): after this client's own player's kept reset, slot 2..N's
/// cockpit-view action once, queued for the next pass as its own key would be.
pub fn own_view() {
    let (kept, seen) = (c_api::tele_kept(), STATE.tele_seen.get());
    if kept == seen {
        return;
    }
    STATE.tele_seen.set(kept);
    if own_view_due(super::owners_resolve::own(), kept, seen) && c_api::own_view_press(OWN_VIEW_KEY) != 0 {
        STATE.own_views.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
/// The site's patch is the judge's shape: the call, then a two-byte nop before the next instruction.
mod tests {
    use super::*;

    /// Only this client's own slot 2..N presses, once per kept reset; a cleared counter presses nothing.
    #[test]
    fn own_view_after_own_reset() {
        assert!(own_view_due(2, 1, 0) && own_view_due(8, 3, 2));
        assert!(!own_view_due(1, 1, 0) && !own_view_due(0, 1, 0));
        assert!(!own_view_due(2, 1, 1) && !own_view_due(2, 0, 4));
    }

    /// The stub fits between the blur's stub and the page's end; the skip returns onto the nop.
    #[test]
    fn site_and_stub_bounds() {
        assert!(STUB as usize >= 0xa0 + 64);
        assert!(STUB as usize + STUB_BYTES <= PAGE_BYTES);
        let patched = site(-0x100);
        assert_eq!(&patched[5..], &[0x66, 0x90]);
        assert_eq!(SITE_BYTES, patched.len());
        assert_eq!(AT, [0x70544a, 0x716f1f, 0x703faa, 0x704303, 0x9fb8f3, 0x9fb737]);
        let stubs: [u32; SITES] = core::array::from_fn(stub);
        assert_eq!(stubs, [0x100, 0x100, 0x140, 0x180, 0x1c0, 0x210]);
        assert!(STUB as usize + STUB_BYTES <= EXT_STUB as usize && EXT_STUB_BYTES <= EXT_STUB_STEP as usize);
        assert!(stub(CALLS + EXT_LOADS - 1) + EXT_STUB_STEP <= STREAM_STUB);
        assert!(STREAM_STUB as usize + STREAM_STUB_BYTES <= ACTIVATE_STUB as usize);
        assert!(ACTIVATE_STUB as usize + STREAM_STUB_BYTES <= PAGE_BYTES);
    }
}
