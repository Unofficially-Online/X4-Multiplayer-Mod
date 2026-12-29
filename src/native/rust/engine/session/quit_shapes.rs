//! X4MP_QUIT_SHAPES (default `1`): an X4 that shuts down takes no more collision files.
//!
//! X4's shutdown gives back what its physics share, a lock and the cache of the collision files among it, and only
//! behind that ends the thread that loads files. A collision file that thread was still at took the lock that was gone:
//! an access violation after the last game, with the window closed already.
//!
//! X4 clears the MoveWorker's pointer first of all when it shuts down, and at no other time; the physics go long after.
//! From then on a collision file is "not loaded" here, as a broken one is, and X4 throws it away. The two functions stand
//! in the tables of X4's two kinds of collision files from the first session on, at the start menu too, until the process
//! ends: this copy of the library is kept for them.
//!
//! In the crash note: `EXIT_NOTE what=quit_shapes stands=`, 1: ours, 2: an earlier session's copy's, 0: X4's own, with
//! `why=`; `what=quit_shape n=`: a file not loaded any more. 0: X4's own way. A PC's own business.
//! X4MP_QUIT_SHAPES_TEST=1, a test: the loading thread gets collision files to load just when X4 shuts down, and waits
//! with them until the physics are gone (`what=quit_shapes_test asked=`).
//! History: docs/native/history/quit_shapes.md
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::asset_manager;
use x4::data::move_worker::global::INSTANCE as MOVE_WORKER;
use x4::facts::Global;
use x4::hook::Code;
use x4::sync::X4Lock;
use x4::{Address, Row, gate, image, os, patch, thread};

use crate::diagnostics::crash_note::{note_aside, note_write};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_QUIT_SHAPES";
/// The test's.
const TEST: &CStr = c"X4MP_QUIT_SHAPES_TEST";

/// X4 takes a file it has read: the file, its bytes, how many, flags. Whether it is loaded.
type Take = extern "C" fn(usize, usize, usize, u32) -> u8;
/// The answer for a broken file.
const NOT_LOADED: u8 = 0;

/// X4's pointer to what the physics share.
const PHYSICS: Global = Global { rva: 0x06cf_1510 };

/// One of X4's kinds of collision files.
struct Kind {
    /// The entry for `Take` in its table.
    entry: u32,
    /// X4's own function there.
    take: u32,
    /// Where that one reads `PHYSICS`: `mov rbx, [rip + ...]`.
    reads: u32,
}
/// Shapes, then meshes.
const KINDS: [Kind; 2] = [
    Kind { entry: 0x02a2_a990, take: 0x000c_85f0, reads: 0x000c_87e2 },
    Kind { entry: 0x02a2_a908, take: 0x000c_8a30, reads: 0x000c_95ba },
];
/// The instruction at `reads`, without its distance.
const READ: [u8; 3] = [0x48, 0x8b, 0x1d];

/// What `stand` came to: X4's own functions stand, or ours, or those of an earlier session's copy of this library.
const X4S: u32 = 0;
/// See `X4S`.
const OURS: u32 = 1;
/// See `X4S`.
const EARLIER: u32 = 2;

/// So many lines about files at most.
const LINES: u64 = 4;
/// A line's buffer.
const LINE: usize = 192;

/// Files not loaded any more.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Whether X4 shuts down.
fn is_quitting() -> bool {
    image::load_global(&MOVE_WORKER).is_null()
}

/// The switch `name`'s first letter.
fn letter(name: &CStr) -> Option<u8> {
    let mut text = [0; 2];
    (switches::setting(name, &mut text) == 1).then_some(text[0])
}

/// A line of `what` with one number. An X4 that shuts down writes it at once, a session puts it aside.
fn note(what: &str, name: &str, number: u64, why: &str) {
    let mut line = [0; LINE];
    let mut row = Row::begin(&mut line);
    row.append_text("[X4LAN] NATIVE_GATE EXIT_NOTE what=").append_text(what);
    row.append_text(" tick=").append_u64(gate::tick());
    row.append_text(" ").append_text(name).append_text("=").append_u64(number);
    row.append_text(" why=").append_text(why).append_text("\r\n");
    if row.fits() {
        let length = row.len();
        let write = if is_quitting() { note_write::write } else { note_aside::write };
        write(&line[..length]);
    }
}

/// X4 has read a file of `kind` (its loading thread).
fn take(kind: &Kind, file: usize, bytes: usize, size: usize, flags: u32) -> u8 {
    if is_quitting() && letter(SWITCH) != Some(b'0') {
        let n = LEFT.fetch_add(1, Relaxed) + 1;
        if n <= LINES {
            note("quit_shape", "n", n, "x4_shuts_down");
        }
        return NOT_LOADED;
    }
    let Some(x4s) = image::address(kind.take).as_c_fn::<Take>() else { return NOT_LOADED };
    let loaded = x4s(file, bytes, size, flags);
    rehearsal::seen(file);
    loaded
}

/// A collision shape.
extern "C" fn shape(file: usize, bytes: usize, size: usize, flags: u32) -> u8 {
    take(&KINDS[0], file, bytes, size, flags)
}

/// A collision mesh.
extern "C" fn mesh(file: usize, bytes: usize, size: usize, flags: u32) -> u8 {
    take(&KINDS[1], file, bytes, size, flags)
}

/// Whether this X4 has `kind` where we know it, and its function reads the physics' pointer there.
fn is_known(kind: &Kind) -> bool {
    let at = image::address(kind.reads);
    [kind.entry, kind.take, kind.reads, PHYSICS.rva].iter().all(|&rva| image::mapped(rva))
        && image::bytes_are(kind.reads, &READ)
        && target(at, at.offset(READ.len()).load_plain::<i32>()) == image::address(PHYSICS.rva)
}

/// The address the instruction at `at` reads, `distance` behind its end.
fn target(at: Address, distance: i32) -> Address {
    Address::new(at.offset(READ.len() + size_of::<i32>()).value().wrapping_add_signed(distance as isize))
}

/// Who stands in a table that holds `held`, which lies in X4's program or not (`is_in_x4`): `None`, X4's own does.
fn standing(held: Address, own: Address, x4s: Address, is_in_x4: bool) -> Result<Option<u32>, &'static str> {
    if held == own {
        Ok(Some(OURS))
    } else if !is_in_x4 {
        Ok(Some(EARLIER))
    } else if held == x4s {
        Ok(None)
    } else {
        Err("table")
    }
}

/// Our two functions into the tables, where X4's own stand.
fn install() -> Result<u32, &'static str> {
    if letter(SWITCH) == Some(b'0') && !rehearsal::is_on() {
        return Err("switch");
    }
    if image::base().is_null() || !KINDS.iter().all(is_known) {
        return Err("x4");
    }
    let own = [Code::of(shape as Take).address(), Code::of(mesh as Take).address()];
    let mut who = OURS;
    for (kind, own) in KINDS.iter().zip(own) {
        let entry = image::address(kind.entry);
        let x4s = image::address(kind.take);
        let held = entry.load_plain::<Address>();
        match standing(held, own, x4s, image::contains(held.as_c()))? {
            Some(stands) => who = who.max(stands),
            None if patch::swap_entry(entry, x4s, own) => {}
            None => return Err("swap"),
        }
    }
    Ok(who)
}

/// At a session's start, and at the start menu when X4's own bytes were put back there. The caller has seen to it that
/// this copy of the library stays loaded.
pub fn stand() {
    let (stands, why) = match install() {
        Ok(who) => (who, "-"),
        Err(why) => (X4S, why),
    };
    note("quit_shapes", "stands", stands.into(), why);
    if rehearsal::is_on() {
        rehearsal::start();
    }
}

/// The test's part.
mod rehearsal {
    use super::*;

    /// The loading thread holds this lock of the asset manager's while it is at a file.
    const LOADING: usize = 0x50;
    /// The files' lists, one a type.
    const FILES: usize = asset_manager::proposed::TABLES * LIST;
    /// Bytes from one list to the next.
    const LIST: usize = 0x18;
    /// An entry's bytes.
    const ENTRY: usize = asset_manager::proposed::ENTRY_SIZE as usize;
    /// The flags in it.
    const FLAGS: usize = x4::data::asset_entry::proposed::FLAGS;
    /// Asked for already, or not to be had for now.
    const BUSY: u32 = 0x44;
    /// A file's own key, in the file.
    const KEY: usize = 0x60;
    /// The number in a key; the type stands in the upper half's first byte.
    const NUMBER: u64 = 0x00ff_ffff;
    /// More entries are no list of X4's.
    const MOST: usize = 1 << 20;
    /// So many files are asked for.
    const ASKED: u64 = 64;
    /// The loading thread waits so long at most.
    const LONGEST_MS: u32 = 30_000;

    /// X4 asks its loading thread for a file: the manager, the key, flags.
    type Ask = extern "C" fn(usize, *const u64, u32) -> usize;

    /// A collision file's key; 0: none came yet.
    static SEEN: AtomicU64 = AtomicU64::new(0);
    /// The test's thread runs.
    static RUNS: AtomicU32 = AtomicU32::new(0);

    /// Whether this X4 plays the test.
    pub fn is_on() -> bool {
        letter(TEST) == Some(b'1')
    }

    /// X4 loaded a collision file.
    pub fn seen(file: usize) {
        if RUNS.load(Relaxed) != 0 {
            SEEN.store(Address::new(file).offset(KEY).load_plain::<u64>(), Relaxed);
        }
    }

    /// The thread, once.
    pub fn start() {
        if RUNS.swap(1, Acquire) == 0
            && let Some(thread) = thread::start(0, hold, Address::NULL, 0)
        {
            thread.close();
        }
    }

    /// Asks for collision files X4 knows and does not have; how many.
    fn ask(manager: Address) -> u64 {
        let key = SEEN.load(Relaxed);
        let Some(queue) = image::address(asset_manager::proposed::function::QUEUE_LOAD.rva).as_c_fn::<Ask>()
        else {
            return 0;
        };
        if key == 0 {
            return 0;
        }
        let list = manager.offset(FILES + (key >> 32) as u8 as usize * LIST);
        let [from, to] = list.read::<[usize; 2]>().unwrap_or([0; 2]);
        let mut asked = 0;
        for number in 0..(to.saturating_sub(from) / ENTRY).min(MOST) {
            let entry = Address::new(from + number * ENTRY);
            let is_free = entry.load_plain::<Address>().is_null()
                && entry.offset(FLAGS).load_plain::<u32>() & BUSY == 0;
            if is_free && asked < ASKED {
                queue(manager.value(), &(key & !NUMBER | number as u64), 0);
                asked += 1;
            }
        }
        asked
    }

    /// Waits for X4's shutdown, then keeps the loading thread off its files until the physics are gone.
    extern "system" fn hold(_: Address) -> u32 {
        while !is_quitting() {
            thread::sleep(1);
        }
        let manager = image::load_global(&asset_manager::global::INSTANCE);
        if manager.is_null() {
            return 0;
        }
        let from = os::tick_count();
        let physics = || image::load_global(&PHYSICS);
        X4Lock::at(manager.offset(LOADING)).plain(|| {
            let was_there = !physics().is_null();
            let asked = ask(manager);
            while !physics().is_null() && os::tick_count().wrapping_sub(from) < LONGEST_MS {
                thread::switch_to_thread();
            }
            note("quit_shapes_test", "asked", asked, if was_there { "-" } else { "late" });
        });
        RUNS.store(0, Release);
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The distance counts from the instruction's end.
    #[test]
    fn a_read_names_the_address_behind_its_end() {
        assert!(target(Address::new(0xc87e2), 0x06c2_8d27).value() == 0x06cf_1510);
        assert!(target(Address::new(0xc95ba), 0x06c2_7f4f).value() == 0x06cf_1510);
        assert!(target(Address::new(0x1000), -0x107).value() == 0xf00);
    }

    /// Ours and an earlier copy's are left where they are.
    #[test]
    fn a_table_is_ours_or_an_earlier_copys_or_x4s() {
        let own = Code::of(shape as Take).address();
        let earlier = Code::of(mesh as Take).address();
        let (x4s, other) = (Address::new(0x1000), Address::new(0x2000));
        assert!(standing(own, own, x4s, false) == Ok(Some(OURS)));
        assert!(standing(earlier, own, x4s, false) == Ok(Some(EARLIER)));
        assert!(standing(x4s, own, x4s, true) == Ok(None));
        assert!(standing(other, own, x4s, true) == Err("table"));
    }
}
