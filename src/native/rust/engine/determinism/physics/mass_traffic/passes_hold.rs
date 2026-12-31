//! Ready bytes belong to the tasks. Match X4's lock and event order when suppressing or returning a kick.
use x4::data::region_manager;
use x4::sync::X4Lock;
use x4::{Address, image};

use super::c_api::{self, PassRef};
use super::types::SYNC;
use super::{join_apply, x4_needs};
use crate::perf::sector_owner::region_rests;

impl PassRef {
    /// Load the task pointer each time the C code asks for it, even within the same frame.
    pub fn task(self) -> Address {
        image::address(self.fields().global.get()).load_plain()
    }

    /// Access the wake lock within a live task.
    fn lock(self, task: Address) -> X4Lock {
        X4Lock::at(task.offset(self.fields().lock.get() as usize))
    }

    /// The join loop also polls this byte without taking the lock between confirmed reads.
    pub fn ready_byte(self, task: Address) -> Address {
        task.offset(self.fields().ready.get() as usize)
    }

    /// The locked read is conclusive even if an unlocked peek saw a different value.
    pub fn ready(self, task: Address) -> bool {
        let lock = self.lock(task);
        lock.enter();
        let byte = self.ready_byte(task).load_plain::<u8>();
        lock.leave();
        byte != 0
    }

    /// A region pass held solely for the join-controlled start is already idle.
    pub fn idle(self, task: Address) -> bool {
        (self.is_region() && c_api::OWN_ONLY.get() != 0) || self.ready(task)
    }

    /// An unheld task with a clear ready byte is still running.
    pub fn running(self) -> bool {
        let task = self.task();
        !task.is_null() && self.fields().held.get() == 0 && !self.ready(task)
    }

    /// Re-read the task before clearing ready, leaving a missing task alone.
    fn suppress_kick(self) {
        let task = self.task();
        if !task.is_null() {
            let lock = self.lock(task);
            lock.enter();
            self.ready_byte(task).store_plain(0_u8);
            lock.leave();
        }
    }

    /// Mark a suppressed synchronous pass for return at the next join.
    pub fn hold(self) {
        if self.fields().mode.get() == SYNC && !self.task().is_null() {
            self.suppress_kick();
            self.fields().held.set(1);
        }
    }

    /// Forget a hold before waking any waiter or handing a pass to the region thread.
    fn clear_hold(self) {
        self.fields().held.set(0);
        if self.is_region() {
            c_api::OWN_ONLY.set(0);
        }
    }

    /// Give back the byte and signal a waiting teardown, all under the task lock.
    pub fn unhold(self) -> bool {
        if self.fields().held.get() == 0 {
            return false;
        }
        self.clear_hold();
        let task = self.task();
        if task.is_null() {
            return true;
        }
        let lock = self.lock(task);
        lock.enter();
        let ready = self.ready_byte(task);
        ready.store_plain(1_u8);
        if x4_needs::waiter(ready) != 0 {
            c_api::signal(x4_needs::done(ready));
        }
        lock.leave();
        true
    }
}

/// Both tasks must be released even when traffic alone would make the result true.
pub fn give_back() -> bool {
    let traffic = c_api::traffic().unhold();
    let region = c_api::region().unhold();
    traffic || region
}

/// A missing image at crash-report time does not imply that the world is shutting down.
pub fn world_going() -> bool {
    !image::base().is_null() && x4_needs::tearing_down()
}

/// The main thread can release a held pass while the gate tick is waiting for that frame to finish.
pub fn teardown_watch() {
    if c_api::traffic().fields().held.get() == 0 && c_api::region().fields().held.get() == 0 {
        return;
    }
    if x4_needs::tearing_down() && give_back() {
        c_api::count_teardown();
    }
}

/// Account for a pass that started despite a hold, or signal the due pass with X4's own conditions.
fn start_locked(region: PassRef, task: Address, tick: u64) -> bool {
    let parked = task.offset(region_manager::PARKED).load_plain::<i32>();
    if region.ready_byte(task).load_plain::<u8>() != 0 || parked == 0 {
        region.clear_hold();
        c_api::count_outside();
        c_api::OUTSIDE_TICK.set(tick);
        return false;
    }
    let suspended = task.offset(region_manager::SUSPENDED).load_plain::<i32>();
    let wake = task.offset(region_manager::WAKE_EVENT).load_plain::<Address>();
    let stride = u64::from(join_apply::stride_now());
    if (stride > 1 && !tick.is_multiple_of(stride)) || suspended != 0 {
        return false;
    }
    // Where sectors have owners a region that is new on one PC alone does not put the pass off there.
    region_rests::pass_due(task);
    let work = task.offset(region_manager::STORE_PASS_ARMED).load_plain::<i32>();
    let removals = task.offset(region_manager::DELETIONS_PENDING).load_plain::<i32>();
    if work == 0 && removals == 0 {
        return false;
    }
    region.clear_hold();
    c_api::count_starts();
    c_api::signal(wake);
    true
}

/// Kick a held region pass, running the optional test stand-in only after releasing the lock.
pub fn start_region(tick: u64) {
    let region = c_api::region();
    let task = region.task();
    if task.is_null() || region.fields().held.get() == 0 {
        return;
    }
    let lock = region.lock(task);
    lock.enter();
    let started = start_locked(region, task, tick);
    lock.leave();
    if started && let Some(callback) = c_api::start_test() {
        callback(task);
    }
}
