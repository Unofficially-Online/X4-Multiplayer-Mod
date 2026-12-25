//! Where the key stage's time goes, ship by ship: `X4MP_PIPE_FAR_PARTS` with a 't' (`7t`) times one chunk in eight,
//! four reads of the clock a ship. Off by default: no clock is read.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

/// The laps of a ship: the lines asked for early, its key and sync, the quiet question, its links and stamp.
const LAPS: usize = 4;
/// Of this many ships' chunks the first is timed (eight chunks).
const EVERY: u32 = 2048;

/// The laps' sums (ns) and the ships timed: in the passes without the station (an off half), with it.
static SUMS: [[AtomicU64; LAPS + 1]; 2] = [const { [const { AtomicU64::new(0) }; LAPS + 1] }; 2];

/// One chunk's clock.
pub(crate) struct Timer {
    /// This chunk is timed.
    on: bool,
    /// Whose sums: 1 with the station.
    side: usize,
    /// The last reading.
    last: u64,
    /// The chunk's laps.
    laps: [u64; LAPS],
}

impl Timer {
    /// For the chunk that begins at task `lo`, `asks`: the station is in this pass.
    pub(crate) fn begin(lo: u32, asks: bool) -> Self {
        let on = super::timed() && lo.is_multiple_of(EVERY);
        Self { on, side: usize::from(asks), last: if on { os::now_ns() } else { 0 }, laps: [0; LAPS] }
    }

    /// The time since the last lap is `which`'s.
    #[inline(always)]
    pub(crate) fn lap(&mut self, which: usize) {
        if self.on {
            let now = os::now_ns();
            self.laps[which] += now.saturating_sub(self.last);
            self.last = now;
        }
    }

    /// The chunk's `ships` are done.
    pub(crate) fn done(&self, ships: u32) {
        if self.on {
            let sums = &SUMS[self.side];
            for (sum, &lap) in sums.iter().zip(&self.laps) {
                sum.fetch_add(lap, Relaxed);
            }
            sums[LAPS].fetch_add(u64::from(ships), Relaxed);
        }
    }
}

/// `far_laps=lines:key:ask:link` in ns a ship with the station, `far_laps_off` without, once a ship was timed.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, sums) in ["far_laps_off", "far_laps"].into_iter().zip(&SUMS) {
        let ships = sums[LAPS].load(Relaxed);
        if ships == 0 {
            continue;
        }
        row.key(name);
        for (i, sum) in sums[..LAPS].iter().enumerate() {
            if i != 0 {
                row.append_text(":");
            }
            row.append_u64(sum.load(Relaxed) / ships);
        }
    }
}
