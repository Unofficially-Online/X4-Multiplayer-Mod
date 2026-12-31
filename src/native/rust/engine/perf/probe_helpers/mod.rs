//! A resource probe's scans on X4's job threads. A probe works out what share it reaches of each mining
//! region of its sector: 8 ms of geometry a region, and at a load every probe of the save does so again. X4
//! queues them on its job threads, whose end no two PCs see at the same step, so area_jobs runs them at once
//! on the asking thread: in a busy save 1,169 scans, 9.7 s of the 40 s before the first step.
//! What a scan leaves is one number in one event. So the asking thread puts that event into X4's queue
//! itself, at the place where it always was, and a job thread works out the number meanwhile. Nobody can see
//! an event without its number: the two functions that read it, and the one that ends it, are in the table of
//! its class, and ours stand in front of them there; and behind every step what is still under way is
//! finished. The world is the same to the bit, on a PC with this beside one without it, however many job
//! threads there are.
//! `X4MP_PROBE_HELPERS`: 0 at once on the asking thread, 1 both and compare (the asking thread's answer
//! counts), 2 or unset: job threads. A probe laid out in play goes the way of `area_jobs::probe_scans` instead when
//! that one is on (`X4MP_PROBE_SCANS`, the answer ten steps later).
mod parts;
mod scans;
#[cfg(test)]
mod tests;

use core::ffi::{CStr, c_void};
use core::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::hook::Code;
use x4::{Address, Cell, Row, patch, tls};

use crate::determinism::threads::area_jobs::in_job_context;
use crate::perf::switches;
use parts::Parts;
use scans::{Asked, Scans};

/// The module's switch.
const SWITCH: &CStr = c"X4MP_PROBE_HELPERS";
/// At once on the asking thread.
const OFF: u32 = 0;
/// Both, compared; the asking thread's answer counts.
const COMPARE: u32 = 1;
/// Job threads.
const ON: u32 = 2;
/// The switch has not been read.
const UNREAD: u32 = u32::MAX;
/// OFF, COMPARE, ON or UNREAD.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);

/// Scans under way at most (the largest save so far asks for 1,385 at its load).
const ROOM: usize = 2048;
/// The scans.
static SCANS: Scans<ROOM> = Scans::new();
/// X4's side while ours is in.
static PARTS: Cell<Option<Parts>> = Cell::new(None);

/// A payload's word that says X4's thunk is to free the scan behind it. X4 says so for no probe.
const FREE_BEHIND: usize = 0x20;
/// Words of a payload that X4's queue copies.
const PAYLOAD_WORDS: usize = 20;

/// Entries of the event's table that ours stand in front of: its end, the call that takes it to the probe,
/// the save.
const ENTRIES: [usize; 3] = [0, 2, 5];
/// The place of the event's end among them.
const END: usize = 0;
/// The place of the call that takes it to the probe.
const TELL: usize = 1;
/// The place of the save.
const SAVE: usize = 2;
/// X4's own entries.
static X4: Cell<[Address; 3]> = Cell::new([Address::NULL; 3]);

/// The end of an event: the event, how.
type EndFn = extern "C" fn(usize, u32) -> usize;
/// An event is taken to its listener: the event, the listener, for whom it was, when.
type TellFn = extern "C" fn(usize, usize, usize, f64);
/// An event is written into a save: the event, the save.
type SaveFn = extern "C" fn(usize, usize) -> usize;
/// A job: its payload, and what it does not use.
type JobFn = extern "C" fn(*mut c_void, *mut c_void);

/// Read the switch once.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 16];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let read = match text.get(..length) {
        Some([]) | Some(b"2") => ON,
        Some(b"1") => COMPARE,
        _ => OFF,
    };
    MODE.store(read, Release);
    read
}

/// Whether the module does anything in this session.
pub(crate) fn requested() -> bool {
    mode() != OFF
}

/// The end of an event: its scan is given up.
extern "C" fn end(event: usize, how: u32) -> usize {
    SCANS.end(Address::new(event));
    let x4 = X4.at(END).as_c_fn::<EndFn>().expect("probe_helpers: X4's end of an event");
    x4(event, how)
}

/// An event is taken to its probe: with its number.
extern "C" fn tell(event: usize, listener: usize, source: usize, time: f64) {
    read(event);
    let x4 = X4.at(TELL).as_c_fn::<TellFn>().expect("probe_helpers: X4's way to the listener");
    x4(event, listener, source, time);
}

/// An event is written into a save: with its number.
extern "C" fn save(event: usize, out: usize) -> usize {
    read(event);
    let x4 = X4.at(SAVE).as_c_fn::<SaveFn>().expect("probe_helpers: X4's way into a save");
    x4(event, out)
}

/// `event` is about to be read.
fn read(event: usize) {
    if let Some(parts) = PARTS.get() {
        SCANS.read(&parts, Address::new(event), tls::x4_block(), mode() == COMPARE);
    }
}

/// On a job thread: the scan at the place the payload names.
extern "C" fn job(payload: *mut c_void, _: *mut c_void) {
    if let Some(parts) = PARTS.get() {
        let place = Address::new(payload as usize).load_plain::<usize>();
        SCANS.ahead(&parts, place, tls::x4_block());
    }
}

/// Ours, in the order of `ENTRIES`.
fn ours() -> [Address; 3] {
    [Code::of::<EndFn>(end).address(), Code::of::<TellFn>(tell).address(), Code::of::<SaveFn>(save).address()]
}

/// Every entry of the event's table from `from` to `to`; false: one was another, and all are as before.
fn swap(table: Address, from: [Address; 3], to: [Address; 3]) -> bool {
    let entry = |i: usize| table.offset(ENTRIES[i] * 8);
    let done = (0..ENTRIES.len()).take_while(|&i| patch::swap_entry(entry(i), from[i], to[i])).count();
    if done < ENTRIES.len() {
        for i in 0..done {
            patch::swap_entry(entry(i), to[i], from[i]);
        }
    }
    done == ENTRIES.len()
}

/// The probe's site is ours (area_jobs has found X4's code as read): `body` is a scan's.
pub(crate) fn install(body: Address) {
    if mode() == OFF || PARTS.get().is_some() {
        return;
    }
    let Some(parts) = Parts::of_body(body) else { return };
    let there = ENTRIES.map(|entry| parts.table.offset(entry * 8).load_plain::<Address>());
    if there != ours() {
        X4.set(there); // before ours are reached
        if !swap(parts.table, there, ours()) {
            return;
        }
    }
    PARTS.set(Some(parts));
}

/// The session ends: every event gets its number, and the table is X4's again.
pub(crate) fn remove() {
    let Some(parts) = PARTS.get() else { return };
    settle();
    PARTS.set(None);
    swap(parts.table, ours(), X4.get());
}

/// The simulation thread, whose X4 block is `block`, asks for the scan in `payload`; `queue` hands a callback
/// and its payload to X4's job threads. False: nothing is done, and it is to run at once.
pub(crate) fn ask(payload: Address, block: Address, key: u64, queue: impl FnOnce(Address, Address)) -> bool {
    let Some(parts) = PARTS.get() else { return false };
    if payload.offset(FREE_BEHIND).load_plain::<usize>() != 0 {
        return false;
    }
    let scan = payload.load_plain::<Address>();
    let mut asked = Asked::Full;
    in_job_context(block, key, || asked = SCANS.ask(&parts, scan, key, mode() == COMPARE));
    if let Asked::Place(place) = asked {
        // Refused, or never begun: the one who needs the answer works it out.
        let mut own = [0usize; PAYLOAD_WORDS];
        own[0] = place;
        queue(Code::of::<JobFn>(job).address(), Address::new(own.as_ptr() as usize));
    }
    asked != Asked::Full
}

/// Behind a step, before a save or anybody else looks at the queues: every event gets its number.
pub(crate) fn settle() {
    if let Some(parts) = PARTS.get() {
        SCANS.finish_all(&parts, tls::x4_block(), mode() == COMPARE);
    }
}

/// The module's part of the PERF_ENGINE row.
pub(crate) fn fields(row: &mut Row<'_>) {
    let counts = &SCANS.counts;
    row.uint("pscan", mode());
    row.uint("pscan_in", u32::from(PARTS.get().is_some()));
    row.uint("pscan_open", SCANS.under_way());
    for (name, counter) in [
        ("pscan_asked", &counts.asked),
        ("pscan_small", &counts.small),
        ("pscan_ahead", &counts.ahead),
        ("pscan_here", &counts.here),
        ("pscan_waited", &counts.waited),
        ("pscan_wait_us", &counts.wait_us),
        ("pscan_lost", &counts.lost),
        ("pscan_work_us", &counts.work_us),
        ("pscan_full", &counts.full),
        ("pscan_failed", &counts.failed),
        ("pscan_dropped", &counts.dropped),
        ("pscan_compared", &counts.compared),
        ("pscan_apart", &counts.apart),
    ] {
        row.u64(name, counter.load(Relaxed));
    }
}
