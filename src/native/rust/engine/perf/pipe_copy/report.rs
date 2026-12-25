//! The count table as files (`X4MP_PIPE_COPY_FILE=<path>`: <path>.00, .01, ..., tab separated, each the counts so far).
//! Diagnostic.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::os::File;
use x4::state::CText;
use x4::{Row, image};

use super::table::{EXPORTS, FUNCTIONS, used};
use super::{MOVES, controller, switches};

/// Steps between two writes.
const EVERY: u64 = 500;
/// Room for the path.
const PATH: usize = 260;
/// Room for one line.
const LINE: usize = 256;
/// The step of the last write.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Files written.
static FILES: AtomicU64 = AtomicU64::new(0);

/// After a UI move: write when it is time.
pub(super) fn step(tick: u64) {
    if tick >= LAST.load(Relaxed) + EVERY {
        LAST.store(tick, Relaxed);
        now();
    }
}

/// The next file's path, None when the key is unset.
fn path() -> Option<[u16; PATH]> {
    let mut text = [0u8; PATH - 4];
    let length = switches::setting(c"X4MP_PIPE_COPY_FILE", &mut text) as usize;
    let mut wide = [0u16; PATH];
    for (unit, byte) in wide.iter_mut().zip(text.get(..length).filter(|t| !t.is_empty())?) {
        *unit = u16::from(*byte);
    }
    let n = FILES.fetch_add(1, Relaxed) % 100;
    wide[length] = u16::from(b'.');
    wide[length + 1] = u16::from(b'0') + (n / 10) as u16;
    wide[length + 2] = u16::from(b'0') + (n % 10) as u16;
    Some(wide)
}

/// Write the table: one line per function called at all.
pub(super) fn now() {
    let Some(mut file) = path().and_then(|path| File::create(&path)) else { return };
    let mut head = [0u8; LINE];
    let mut row = Row::begin(&mut head);
    row.u64("moves", MOVES.load(Relaxed))
        .append_text("\nkind\trva900\tcalls\tsteps\tprobe\toutside\tready\tdiffer\twaits\tclass\tdiffer_first\tdiffer_last\tname\n");
    let length = row.finish().min(LINE);
    let _ = file.write(&head[..length]);
    for n in used() {
        let f = &FUNCTIONS[n];
        let (calls, probe, outside) = (f.calls.load(Relaxed), f.probe.load(Relaxed), f.outside.load(Relaxed));
        if calls + probe + outside == 0 {
            continue;
        }
        let mut line = [0u8; LINE];
        let mut row = Row::begin(&mut line);
        row.append_text(if n < EXPORTS { "ffi\t" } else { "lua\t" });
        row.append_hex_u64(image::rva900_of(x4::Address::new(f.target.load(Relaxed))) as u64);
        let (ready, differ, waits) = (f.ready.load(Relaxed), f.differ.load(Relaxed), f.waits.load(Relaxed));
        let class = u64::from(f.class.load(Relaxed));
        let [first, last] = f.differ_steps.each_ref().map(|step| u64::from(step.load(Relaxed)));
        for value in [calls, f.steps.load(Relaxed), probe, outside, ready, differ, waits, class, first, last]
        {
            row.append_text("\t").append_u64(value);
        }
        row.append_text("\t").append_ctext(CText::from_c(f.name.load(Relaxed) as *const _)).append_text("\n");
        let length = row.finish().min(LINE);
        let _ = file.write(&line[..length]);
    }
    for caller in controller::callers() {
        let mut line = [0u8; LINE];
        let mut row = Row::begin(&mut line);
        row.append_text("ctl\t").append_hex_u64(u64::from(caller.frames[0]));
        for value in [0, caller.steps, 0, caller.calls, 0, 0, 0, 0, 0, 0] {
            row.append_text("\t").append_u64(value);
        }
        row.append_text("\t");
        for frame in &caller.frames[1..] {
            row.append_hex_u64(u64::from(*frame)).append_text("<");
        }
        row.append_text("\n");
        let length = row.finish().min(LINE);
        let _ = file.write(&line[..length]);
    }
}
