//! The picture tripwire (X4MP_PICTURE_TRIPWIRE; on unless '0'): counts what the presentation must never do to the
//! simulation. A pathing job's transform call (path_transforms, inside a joined pass) that finds the display window
//! open, and among those the calls whose parent chain holds one of render_display's private pose blocks: a
//! display-swapped pose read by the simulation. And every display window opened while a pass that reads the
//! published bank runs (the pathing pass, traffic, region). Each must stay 0; with X4MP_PICTURE_WITH_FRAMES=1 and
//! extra frames on, the stage's picture on a helper inside the path wait makes them count. Cost: one read of the
//! window flag per pathing call; the chain walk only while the window is open.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

/// Unread until the first use.
const UNREAD: u32 = u32::MAX;
/// The switch, read once.
static ON: AtomicU32 = AtomicU32::new(UNREAD);
/// Pathing calls of a joined pass that found the display window open.
static IN_WINDOW: AtomicU64 = AtomicU64::new(0);
/// Of those, calls whose chain held a private display block (the simulation read a display pose).
static SWAPPED: AtomicU64 = AtomicU64::new(0);
/// Display windows opened while the pathing pass ran.
static OPEN_IN_PATHS: AtomicU64 = AtomicU64::new(0);
/// Display windows opened while a synced traffic or region pass ran (rf_pass_running).
static OPEN_IN_SYNCED: AtomicU64 = AtomicU64::new(0);

/// Unset or anything but '0' keeps it on.
fn switch(length: u32, first: u8) -> bool {
    !(length == 1 && first == b'0')
}

/// The switch, from the environment on first use.
pub(crate) fn armed() -> bool {
    let value = ON.load(Relaxed);
    if value != UNREAD {
        return value == 1;
    }
    let mut text = [0; 4];
    let n = super::super::switches::setting(c"X4MP_PICTURE_TRIPWIRE", &mut text);
    let on = switch(n, text[0]);
    ON.store(u32::from(on), Relaxed);
    on
}

/// A pathing job's call inside a joined pass: `open` = the display window is open now; `overlaid` walks the
/// call's chains for a private block (asked only with the window open).
pub(crate) fn pass_call(open: bool, overlaid: impl FnOnce() -> bool) {
    if !open {
        return;
    }
    IN_WINDOW.fetch_add(1, Relaxed);
    if overlaid() {
        SWAPPED.fetch_add(1, Relaxed);
    }
}

/// A display window opens (render_display's draw): `paths` = the pathing pass runs now, `synced` = a traffic or
/// region pass runs now (both read the published bank).
pub(crate) fn window_opened(paths: bool, synced: bool) {
    if paths {
        OPEN_IN_PATHS.fetch_add(1, Relaxed);
    }
    if synced {
        OPEN_IN_SYNCED.fetch_add(1, Relaxed);
    }
}

/// The PIC-PREP fields: trip_on always, plus trip_window/trip_swapped/trip_open_paths/trip_open_synced when non-zero.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("trip_on", u64::from(ON.load(Relaxed) == 1));
    for (key, value) in [
        ("trip_window", IN_WINDOW.load(Relaxed)),
        ("trip_swapped", SWAPPED.load(Relaxed)),
        ("trip_open_paths", OPEN_IN_PATHS.load(Relaxed)),
        ("trip_open_synced", OPEN_IN_SYNCED.load(Relaxed)),
    ] {
        if value != 0 {
            row.u64(key, value);
        }
    }
}

/// The native fixture (picture::selftest): the switch, and a closed window neither counts nor walks a chain.
pub(crate) fn selftest() -> bool {
    let window = IN_WINDOW.load(Relaxed);
    let mut walked = false;
    pass_call(false, || {
        walked = true;
        true
    });
    switch(0, 0) && switch(2, b'0') && !switch(1, b'0') && !walked && IN_WINDOW.load(Relaxed) == window
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset and any other value keep it on; exactly '0' turns it off.
    #[test]
    fn on_unless_zero() {
        assert!(switch(0, 0));
        assert!(switch(1, b'1'));
        assert!(switch(2, b'0'));
        assert!(!switch(1, b'0'));
    }

    /// A closed window counts nothing and never walks; an open one counts, a private block counts twice.
    #[test]
    fn counts_reads_of_display_poses() {
        let (window, swapped) = (IN_WINDOW.load(Relaxed), SWAPPED.load(Relaxed));
        let (paths, synced) = (OPEN_IN_PATHS.load(Relaxed), OPEN_IN_SYNCED.load(Relaxed));
        pass_call(false, || panic!("walked a chain with the window closed"));
        assert_eq!(IN_WINDOW.load(Relaxed), window);
        pass_call(true, || false);
        assert_eq!(IN_WINDOW.load(Relaxed), window + 1);
        assert_eq!(SWAPPED.load(Relaxed), swapped);
        pass_call(true, || true);
        assert_eq!(IN_WINDOW.load(Relaxed), window + 2);
        assert_eq!(SWAPPED.load(Relaxed), swapped + 1);
        window_opened(false, false);
        assert_eq!((OPEN_IN_PATHS.load(Relaxed), OPEN_IN_SYNCED.load(Relaxed)), (paths, synced));
        window_opened(true, false);
        window_opened(false, true);
        window_opened(true, true);
        assert_eq!((OPEN_IN_PATHS.load(Relaxed), OPEN_IN_SYNCED.load(Relaxed)), (paths + 2, synced + 2));
    }
}
