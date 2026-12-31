//! A single picture job after the engine releases pathing, before it takes the completion
//! token (core/gate/paths_release). It borrows the shared pool synchronously. No path or radar job is issued here.
use super::{Batch, Job, gate, picture, pool};

/// The regular picture source in the stable array of jobs.
const FRAME: usize = 4;

/// Return the CPU charge only after all workers have finished this exact generation.
fn dispatch(run: fn(usize, usize)) -> Option<(u64, u64)> {
    let mut batch = Batch::EMPTY;
    batch.tick = gate::tick();
    batch.jobs[FRAME] = Some(Job { width: 1, run, items: 1 });
    if !pool::submit(batch) || !pool::join() {
        return None;
    }
    let costs = pool::costs();
    if !batch.complete(gate::tick(), &costs) {
        return None;
    }
    Some((costs[FRAME].cpu, costs[FRAME].missed))
}

/// The presentation window's job (window.rs): launched at the bank swap, not joined here.
pub(super) fn window_submit(run: fn(usize, usize)) -> bool {
    let mut batch = Batch::EMPTY;
    batch.tick = gate::tick();
    batch.jobs[FRAME] = Some(Job { width: 1, run, items: 1 });
    pool::submit(batch)
}

/// The window's fence: the job's generation joined and checked against the tick it was launched in.
pub(super) fn window_join(tick: u64, run: fn(usize, usize)) -> Option<(u64, u64)> {
    if !pool::join() {
        return None;
    }
    let mut batch = Batch::EMPTY;
    batch.tick = tick;
    batch.jobs[FRAME] = Some(Job { width: 1, run, items: 1 });
    let costs = pool::costs();
    if !batch.complete(tick, &costs) {
        return None;
    }
    Some((costs[FRAME].cpu, costs[FRAME].missed))
}

/// Only the ordinary joined path may borrow, with no generation in flight.
pub(crate) fn before_wait() {
    crate::perf::particles_early::in_the_wait();
    if picture::wait::enabled()
        && super::active()
        && super::healthy()
        && gate::on_frame_thread()
        && super::PENDING.get().is_none()
        && !picture::wait::prepare(dispatch)
    {
        super::fail();
    }
}
