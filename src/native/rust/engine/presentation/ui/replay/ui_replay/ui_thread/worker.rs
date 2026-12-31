//! One dedicated thread, one outstanding Move. The caller publishes a job before waking the
//! helper and never reuses either slot before the matching acknowledgement.
use core::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use core::sync::atomic::{AtomicBool, AtomicU32};

use x4::thread::{self, Handle, WAIT_FOREVER, WAIT_SIGNALLED};
use x4::{Address, Global, os, tls};

use crate::perf::pipe_events;

use super::timing::{self, Span};
use super::x4_needs::Context;

/// Events remain live from before thread creation until after its exit.
#[derive(Clone, Copy)]
struct Events {
    /// A single producer issues either a call or a shutdown.
    wake: Handle,
    /// Startup or completion. Each wake consumes exactly one reply.
    reply: Handle,
}

/// The owner initializes these handles before starting the helper.
static EVENTS: Global<Option<Events>> = Global::new(None);
/// Only the MoveWorker and idle shutdown touch the worker handle.
static THREAD: Global<Option<Handle>> = Global::new(None);
/// Published once the helper can enter X4 with a valid TLS block.
static ID: AtomicU32 = AtomicU32::new(0);
/// Prevent another request after shutdown.
static STOP: AtomicBool = AtomicBool::new(false);
/// Input is published by the producer before READY and consumed once.
static INPUT: Global<Option<(Context, Address, bool)>> = Global::new(None);
/// Completed UI timing belongs to the caller after DONE.
static OUTPUT: Global<Option<Span>> = Global::new(None);
/// The event is a wake only. This flag synchronizes access to INPUT.
static READY: AtomicBool = AtomicBool::new(false);
/// OUTPUT is immutable from this publication to the next wake.
static DONE: AtomicBool = AtomicBool::new(false);

/// Process one full controller call per signal, including the actual Lua onUpdate.
extern "system" fn serve(_: Address) -> u32 {
    let block = tls::x4_block();
    if block.is_null() {
        return 1;
    }
    let _ = x4::perf_hooks::init_from_host();
    if crate::perf::pipe_hud::requested() {
        crate::perf::pipe_hud::pin_helper();
    } else {
        let _ = x4::perf_hooks::pin_pres_thread();
    }
    serve_loop(|| {
        let (context, object, hud) = INPUT.get()?;
        let run = || context.run(block, object, hud);
        Some(timing::measure(true, || pipe_events::helper(pipe_events::Lane::Hud, run)))
    })
}

/// The same one-request, one-reply protocol drives the native fixture.
fn serve_loop(run: impl Fn() -> Option<Span>) -> u32 {
    let Some(events) = EVENTS.get() else { return 1 };
    ID.store(os::thread_id(), Release);
    if !events.reply.set() {
        return 1;
    }
    loop {
        if events.wake.wait(WAIT_FOREVER) != WAIT_SIGNALLED {
            return 1;
        }
        if !READY.swap(false, Acquire) {
            if STOP.load(Acquire) {
                return 0;
            }
            continue; // claimed inline by the main thread before this worker woke
        }
        crate::perf::helpers::flight_add(1);
        let span = x4::guard::finally(&run, || crate::perf::helpers::flight_sub(1));
        let Some(span) = span else { return 1 };
        OUTPUT.set(Some(span));
        DONE.store(true, Release);
        if !events.reply.set() {
            return 1;
        }
    }
}

/// The running helper's thread ID, or 0.
pub(super) fn id() -> u32 {
    ID.load(Acquire)
}

/// Release handles only after the thread has exited. Never called on the helper.
pub(super) fn close() {
    STOP.store(true, Release);
    if let Some(events) = EVENTS.get() {
        if let Some(thread) = THREAD.get() {
            events.wake.set();
            if thread.wait(WAIT_FOREVER) != WAIT_SIGNALLED {
                return;
            }
            thread.close();
            THREAD.set(None);
        }
        events.reply.close();
        events.wake.close();
        EVENTS.set(None);
    }
    ID.store(0, Release);
    INPUT.set(None);
    OUTPUT.set(None);
}

/// Reserve a full UI stack and confirm TLS is usable before the first job is accepted.
pub(super) fn start() -> Option<u32> {
    open(serve)
}

/// Publish both events before starting either the UI thread or its synthetic counterpart.
fn open(entry: thread::Entry) -> Option<u32> {
    if let Some(thread) = THREAD.get() {
        return (thread.wait(0) == thread::WAIT_TIMED_OUT).then(|| ID.load(Acquire));
    }
    let wake = thread::event_create(false, false)?;
    let Some(reply) = thread::event_create(false, false) else {
        wake.close();
        return None;
    };
    EVENTS.set(Some(Events { wake, reply }));
    STOP.store(false, Release);
    let Some(worker) = thread::start(8 * 1024 * 1024, entry, Address::NULL, thread::STACK_RESERVATION) else {
        close();
        return None;
    };
    THREAD.set(Some(worker));
    if thread::wait_any(&[reply, worker], WAIT_FOREVER) != WAIT_SIGNALLED {
        close();
        return None;
    }
    Some(ID.load(Acquire))
}

/// On a rejected signal the worker is still asleep and the caller retains the Move.
pub(super) fn send(context: Context, object: Address, hud: bool) -> bool {
    INPUT.set(Some((context, object, hud)));
    signal()
}

/// Hand the input slot to the helper, or cancel it if Windows refused the event.
fn signal() -> bool {
    let Some(events) = EVENTS.get() else { return false };
    DONE.store(false, Relaxed);
    READY.store(true, Release);
    if events.wake.set() {
        return true;
    }
    READY.store(false, Release);
    false
}

/// Claim an unstarted UI move back for inline execution on the main thread (`X4MP_HELPER_POOL` bit 8).
pub(super) fn take() -> Option<(Context, Address, bool)> {
    if READY.compare_exchange(true, false, AcqRel, Relaxed).is_ok() { INPUT.get() } else { None }
}

/// Do not repeat an accepted Move even if the worker died in X4.
pub(super) fn wait() -> Option<Span> {
    let events = EVENTS.get()?;
    let worker = THREAD.get()?;
    thread::wait_any(&[events.reply, worker], WAIT_FOREVER);
    if DONE.load(Acquire) { OUTPUT.get() } else { None }
}

/// Stand in for the UI body without touching an image, a Lua state or the trial counters.
extern "system" fn fixture(_: Address) -> u32 {
    let n = core::cell::Cell::new(0);
    serve_loop(|| {
        n.set(n.get() + 1);
        Some(Span::fixture(n.get(), os::thread_id()))
    })
}

/// Check stale replies, thread identity, restart and idempotent cleanup in the native batch.
pub(super) fn selftest() -> bool {
    if super::enabled() {
        return true;
    }
    if EVENTS.get().is_some() {
        return false;
    }
    for _ in 0..2 {
        let Some(id) = open(fixture) else { return false };
        let ok = id != 0
            && id != os::thread_id()
            && (1..=32).all(|n| signal() && wait() == Some(Span::fixture(n, id)));
        close();
        close();
        if !ok || EVENTS.get().is_some() || THREAD.get().is_some() {
            return false;
        }
    }
    true
}
