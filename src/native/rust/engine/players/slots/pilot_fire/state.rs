//! What pilot fire keeps. Armed on the UI thread; the step (path_release) and its counters on the MoveWorker; the
//! receipt (slot 6), the guns' text, the status and the stop on the UI thread. Neighbours' C and the tests read
//! and write the fields under their C names (c_api.rs); the kept C pins write `pins_checked`.
use x4::{AtomicI64, CText, Cell};

use super::c_api::{FindFn, PILOT_SLOTS, ShootAtFn};
use super::types::{FireSlot, MissileSlot, SecondCounts, WhyEntry, mode};

/// The step's counters (MoveWorker); `cleared` at the stop, the receipt's fields on the UI thread (slot 6).
#[repr(C)]
pub struct Counts {
    /// Steps run.
    pub frames: Cell<u64>,
    /// The last tick stepped.
    pub tick: Cell<u64>,
    /// Slot steps with the trigger held.
    pub triggered: Cell<u64>,
    /// Leases that waited for a firing gun.
    pub lease_waits: Cell<u64>,
    /// Mindless controllers X4 installed for us.
    pub installs: Cell<u64>,
    /// Foreign controllers deleted at a lease.
    pub replaced_at_lease: Cell<u64>,
    /// Triggers cleared at the stop.
    pub cleared: Cell<u64>,
    /// The tick of the last receipt.
    pub receipt_tick: Cell<u64>,
    /// The last receipt's fold.
    pub receipt: Cell<u64>,
    /// Leased guns the simulation gave another controller.
    pub replaced_by_sim: Cell<u64>,
    /// Guns taken back.
    pub retaken: Cell<u64>,
    /// Take-backs that waited for a firing gun.
    pub retake_waits: Cell<u64>,
    /// Triggers found changed on our controller (<shoot>/<stop_shooting>).
    pub trigger_restored: Cell<u64>,
    /// Leased guns gone.
    pub guns_lost: Cell<u64>,
    /// Guns let go at the window's end.
    pub let_go: Cell<u64>,
    /// Leases made again after the active group changed.
    pub relets: Cell<u64>,
    /// Guns taken as they joined the active group.
    pub follow_taken: Cell<u64>,
    /// Guns let go as they left the active group.
    pub follow_left: Cell<u64>,
    /// Leases let go because another player sits at the controls of the slot's last ship.
    pub yielded: Cell<u64>,
    /// Missile launchers given a target.
    pub missile_starts: Cell<u64>,
    /// Missile launchers stopped.
    pub missile_stops: Cell<u64>,
    /// Missile starts with no launcher in the secondary group.
    pub missile_empty: Cell<u64>,
    /// Secondary triggers held without a soft target.
    pub missile_no_target: Cell<u64>,
    /// Receipts that could not read the frame's game time (no reload).
    pub reload_skips: Cell<u64>,
    /// Clips the receipt filled (the same count on every PC).
    pub filled: Cell<u64>,
    /// The step of the last one.
    pub filled_tick: Cell<u64>,
}

/// The last replacement seen (tick, 1-based slot, gun index, class, local).
#[repr(C)]
pub struct Last {
    /// Its tick.
    pub tick: Cell<u64>,
    /// Its slot, 1-based.
    pub slot: Cell<u32>,
    /// Its gun index.
    pub gun: Cell<u32>,
    /// It may exist on this client only.
    pub local: Cell<i32>,
    /// The new controller's class ("none" at the start).
    pub class: Cell<CText>,
}

/// The tests' stand-ins.
#[repr(C)]
pub struct Tests {
    /// In place of X4's runtime-ID lookup.
    pub find: Cell<Option<FindFn>>,
    /// In place of X4's <shoot_at> controller installer.
    pub shoot_at: Cell<Option<ShootAtFn>>,
}

/// Pilot fire's state.
#[repr(C, align(16))]
pub struct State {
    /// Each slot's gun lease (MoveWorker; the receipt and the stop read it; pilot_join_modules writes it whole).
    pub slots: [FireSlot; PILOT_SLOTS],
    /// Each slot's missile launchers (MoveWorker).
    pub missiles: [MissileSlot; PILOT_SLOTS],
    /// Why each slot's last lease found no gun (MoveWorker).
    pub why: [WhyEntry; PILOT_SLOTS],
    /// What each player's secondary trigger did (MoveWorker; the status reads it).
    pub second: [SecondCounts; PILOT_SLOTS],
    /// Both triggers fire as in X4 (gate.pilot_fire's third argument).
    pub both_on: Cell<i32>,
    /// mode::OFF, RECORD or SCRIPT (arm).
    pub mode: Cell<i32>,

    /// The pins: 0 not checked, 1 hold, -1 failed (the kept C part writes it).
    pub pins_checked: Cell<i32>,
    /// The stop cleared the triggers.
    pub released: Cell<i32>,
    /// Script mode: bit s-1 = slot s fires; 0 = every slot.
    pub script_mask: Cell<u32>,
    /// Test only: bit s-1 = slot s is never leased (its guns keep X4's own controllers).
    pub stock_mask: Cell<u32>,
    /// The counters.
    pub counts: Counts,
    /// The last replacement seen.
    pub last: Last,
    /// Guns firing at the last receipt.
    pub frame_firing: Cell<u32>,
    /// Receipts that failed (each stops the session).
    pub failures: AtomicI64,
    /// Where the module stands, for the status row ("off" at the start).
    pub stage: Cell<CText>,
    /// The tests' stand-ins.
    pub tests: Tests,
}

/// The one state.
pub static STATE: State = State {
    slots: [const { FireSlot::zero() }; PILOT_SLOTS],
    missiles: [const { MissileSlot::zero() }; PILOT_SLOTS],
    why: [const { WhyEntry::zero() }; PILOT_SLOTS],
    second: [const { SecondCounts::zero() }; PILOT_SLOTS],
    both_on: Cell::new(0),
    mode: Cell::new(mode::OFF),
    pins_checked: Cell::new(0),
    released: Cell::new(0),
    script_mask: Cell::new(0),
    stock_mask: Cell::new(0),
    counts: Counts {
        frames: Cell::new(0),
        tick: Cell::new(0),
        triggered: Cell::new(0),
        lease_waits: Cell::new(0),
        installs: Cell::new(0),
        replaced_at_lease: Cell::new(0),
        cleared: Cell::new(0),
        receipt_tick: Cell::new(0),
        receipt: Cell::new(0),
        replaced_by_sim: Cell::new(0),
        retaken: Cell::new(0),
        retake_waits: Cell::new(0),
        trigger_restored: Cell::new(0),
        guns_lost: Cell::new(0),
        let_go: Cell::new(0),
        relets: Cell::new(0),
        follow_taken: Cell::new(0),
        follow_left: Cell::new(0),
        yielded: Cell::new(0),
        missile_starts: Cell::new(0),
        missile_stops: Cell::new(0),
        missile_empty: Cell::new(0),
        missile_no_target: Cell::new(0),
        reload_skips: Cell::new(0),
        filled: Cell::new(0),
        filled_tick: Cell::new(0),
    },
    last: Last {
        tick: Cell::new(0),
        slot: Cell::new(0),
        gun: Cell::new(0),
        local: Cell::new(0),
        class: Cell::new(CText::of(c"none")),
    },
    frame_firing: Cell::new(0),
    failures: AtomicI64::new(0),
    stage: Cell::new(CText::of(c"off")),
    tests: Tests { find: Cell::new(None), shoot_at: Cell::new(None) },
};
