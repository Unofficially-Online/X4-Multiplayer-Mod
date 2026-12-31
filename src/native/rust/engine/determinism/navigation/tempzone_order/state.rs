//! What tempzone order keeps, in C's statics' types: the kept C parts, the gate, the Lua methods and the
//! tests read and set them by their C names. Interlocked counters are any thread's; the slot's the
//! MoveWorker's.
use x4::{AtomicI32, AtomicI64, CText, Cell, Flag};

use super::types::{
    CANDIDATES, Candidate, FindFn, PENDING, Pending, RECORD_CAP, RING, Record, ReleaseFn, SyncedFn,
    UNSYNCED_FRAMES, ZoneFn, ZoneRow,
};

/// The module's state (C's tz_* statics).
#[repr(C, align(16))]
pub struct State {
    /// Arming, the entry word and the parked slot.
    pub arm: Arm,
    /// The interlocked request counters.
    pub asks: Asks,
    /// The slot's counters (MoveWorker).
    pub slot: Slot,
    /// The pass's noted requests and the rows.
    pub tables: Tables,
    /// The pending table (record off).
    pub pending: PendingTable,
    /// native_gate_tempzone_live's switch and counters.
    pub live: Live,
    /// native_gate_tempzone_near's switch and counter.
    pub near: Near,
    /// The region record.
    pub record: RecordTable,
    /// The tests' stand-ins and the latest return address.
    pub tests: Tests,
}

/// Arming (UI thread at arm and restore), the entry word and the parked slot (MoveWorker, release to join).
#[repr(C)]
pub struct Arm {
    /// TZ_OFF, TZ_ORDER or TZ_OBSERVE.
    pub mode: Cell<i32>,
    /// 1 while FUN_140785db0's entry jumps to the thunk.
    pub installed: Flag,
    /// 1 once the entry's word is back.
    pub restored: Flag,
    /// 1 while the slot is parked (before the pass to the join).
    pub blocked: Flag,
    /// 1: the slot was free when it was parked.
    pub open: Flag,
    /// 1 while the hook answers (interlocked).
    pub active: AtomicI32,
    /// The entry's first 8 bytes before the patch.
    pub original_word: Cell<u64>,
    /// The entry's first 8 bytes with our jump.
    pub patched_word: Cell<u64>,
    /// The parked slot's zone.
    pub saved_zone: Cell<u64>,
    /// The parked slot's flag.
    pub saved_flag: Cell<i32>,
    /// The last arm step, or why the gate stops.
    pub stage: Cell<CText>,
}

/// The interlocked counters of the requests, on any thread.
#[repr(C)]
pub struct Asks {
    /// Noted misses of this pass.
    pub noted: AtomicI64,
    /// Rows appended.
    pub rows: AtomicI64,
    /// Failures (any stops the gate).
    pub failures: AtomicI64,
    /// create=0 requests of the pass.
    pub finds: AtomicI64,
    /// create=0 requests of the pass without a zone.
    pub misses: AtomicI64,
    /// create=1 requests of the pass.
    pub creates: AtomicI64,
    /// create=1 requests in a parked pass (a job saw the flag clear).
    pub unblocked: AtomicI64,
    /// create=1 requests of other code.
    pub other_creates: AtomicI64,
    /// New zones other code made.
    pub other_made: AtomicI64,
    /// New zones other code made on the pass's threads.
    pub other_in_pass: AtomicI64,
    /// Request sites asked off the pass's threads.
    pub outside: AtomicI64,
}

/// The slot's counters (MoveWorker).
#[repr(C)]
pub struct Slot {
    /// Passes seen.
    pub passes: Cell<u64>,
    /// Passes parked.
    pub blocks: Cell<u64>,
    /// Parked passes with the slot free.
    pub opens: Cell<u64>,
    /// RunPass's clears done here.
    pub cleared: Cell<u64>,
    /// Grants made.
    pub granted: Cell<u64>,
    /// Granted zones stored in the slot.
    pub stored: Cell<u64>,
    /// Granted requests that found a zone.
    pub found: Cell<u64>,
    /// Passes that waited.
    pub waits: Cell<u64>,
    /// Passes with more requests than CANDIDATES.
    pub overflow: Cell<u64>,
    /// Requests noted in all passes.
    pub requests: Cell<u64>,
    /// The most requests of one pass.
    pub max: Cell<u64>,
    /// Grants that drew random numbers.
    pub drew: Cell<u64>,
    /// Candidates without a world key.
    pub unmapped: Cell<u64>,
    /// Passes whose noted sector went away.
    pub gone: Cell<u64>,
}

/// The pass's noted requests (a slot each by noted) and the rows (interlocked append).
#[repr(C)]
pub struct Tables {
    /// The noted requests.
    pub candidates: Cell<[Candidate; CANDIDATES]>,
    /// The rows' ring.
    pub ring: Cell<[ZoneRow; RING]>,
}

/// The pending table, under its spin lock.
#[repr(C)]
pub struct PendingTable {
    /// The zones not active yet.
    pub entries: Cell<[Pending; PENDING]>,
    /// The spin lock (0 free, 1 held).
    pub lock: AtomicI32,
    /// create=1 requests answered with a zone made before.
    pub other_same: AtomicI64,
    /// Entries evicted from a full table.
    pub evicted: AtomicI64,
}

/// native_gate_tempzone_live: set at its arm; the counters are the MoveWorker's.
#[repr(C)]
pub struct Live {
    /// 1: grants and the slot read the simulation's zones.
    pub on: Cell<i32>,
    /// FindZoneAt calls of the choice.
    pub checks: Cell<u64>,
    /// Requests inside a live zone.
    pub covered: Cell<u64>,
    /// Live zones of a kind the stock lookup skips.
    pub kinds: Cell<u64>,
    /// Slot clears before the published view showed the zone.
    pub early: Cell<u64>,
}

/// native_gate_tempzone_near: set at its arm.
#[repr(C)]
pub struct Near {
    /// 1: a ship thrown out of its sector asks for the zone over the middle.
    pub on: Cell<i32>,
    /// The requests from out there.
    pub asks: AtomicI64,
}

/// The region record, under its spin lock (the rec_ counters interlocked); on: set at arm and stop.
#[repr(C)]
pub struct RecordTable {
    /// The record's slots.
    pub entries: Cell<[Record; RECORD_CAP]>,
    /// The spin lock (0 free, 1 held).
    pub lock: AtomicI32,
    /// 1: the region's cell zones come from the record.
    pub on: Cell<i32>,
    /// Zones held now.
    pub held: Cell<u32>,
    /// The most zones held.
    pub max: Cell<u32>,
    /// Requests answered by the live zone.
    pub live: AtomicI64,
    /// Live zones of a kind the stock lookup skips.
    pub kinds: AtomicI64,
    /// Zones that left the record.
    pub dropped: AtomicI64,
    /// Requests outside the synced pass.
    pub unsynced: AtomicI64,
    /// Sweeps done.
    pub sweeps: AtomicI64,
    /// Requests whose park was not seen in time.
    pub timeout: AtomicI64,
    /// Zones that joined their sector and were given a created identity.
    pub named: AtomicI64,
    /// Zones that joined their sector without one.
    pub nameless: AtomicI64,
    /// Zones left without one, their sector had an owner.
    pub owned: AtomicI64,
    /// The zones of one sweep that joined their sector (the MoveWorker's own).
    pub joined: Cell<[Record; RECORD_CAP]>,
    /// The last such request's tick.
    pub timeout_tick: Cell<u64>,
    /// The first unsynced request's image return addresses.
    pub unsynced_stack: Cell<[u32; UNSYNCED_FRAMES]>,
    /// How many of them.
    pub unsynced_depth: Cell<u32>,
    /// Its tick.
    pub unsynced_tick: Cell<u64>,
}

/// The tests' stand-ins (NULL: X4's) and the latest active call's return address.
#[repr(C)]
pub struct Tests {
    /// The latest active call's return address (ABI tests).
    pub last_ret: Cell<usize>,
    /// In place of FUN_140785db0 through the thunk.
    pub original: Cell<FindFn>,
    /// In place of the release 0x96940.
    pub release: Cell<ReleaseFn>,
    /// In place of FindZoneAt.
    pub zone_at: Cell<ZoneFn>,
    /// In place of the MoveWorker's park.
    pub synced: Cell<SyncedFn>,
    /// In place of the creator 0x7877d0.
    pub create: Cell<ZoneFn>,
}

/// The one instance (C's statics).
pub static STATE: State = State {
    arm: Arm {
        mode: Cell::new(0),
        installed: Flag::new(false),
        restored: Flag::new(false),
        blocked: Flag::new(false),
        open: Flag::new(false),
        active: AtomicI32::new(0),
        original_word: Cell::new(0),
        patched_word: Cell::new(0),
        saved_zone: Cell::new(0),
        saved_flag: Cell::new(0),
        stage: Cell::new(CText::of(c"idle")),
    },
    asks: Asks {
        noted: AtomicI64::new(0),
        rows: AtomicI64::new(0),
        failures: AtomicI64::new(0),
        finds: AtomicI64::new(0),
        misses: AtomicI64::new(0),
        creates: AtomicI64::new(0),
        unblocked: AtomicI64::new(0),
        other_creates: AtomicI64::new(0),
        other_made: AtomicI64::new(0),
        other_in_pass: AtomicI64::new(0),
        outside: AtomicI64::new(0),
    },
    slot: Slot {
        passes: Cell::new(0),
        blocks: Cell::new(0),
        opens: Cell::new(0),
        cleared: Cell::new(0),
        granted: Cell::new(0),
        stored: Cell::new(0),
        found: Cell::new(0),
        waits: Cell::new(0),
        overflow: Cell::new(0),
        requests: Cell::new(0),
        max: Cell::new(0),
        drew: Cell::new(0),
        unmapped: Cell::new(0),
        gone: Cell::new(0),
    },
    tables: Tables {
        candidates: Cell::new([Candidate::EMPTY; CANDIDATES]),
        ring: Cell::new([ZoneRow::EMPTY; RING]),
    },
    pending: PendingTable {
        entries: Cell::new([Pending::EMPTY; PENDING]),
        lock: AtomicI32::new(0),
        other_same: AtomicI64::new(0),
        evicted: AtomicI64::new(0),
    },
    live: Live {
        on: Cell::new(0),
        checks: Cell::new(0),
        covered: Cell::new(0),
        kinds: Cell::new(0),
        early: Cell::new(0),
    },
    near: Near { on: Cell::new(0), asks: AtomicI64::new(0) },
    record: RecordTable {
        entries: Cell::new([Record::EMPTY; RECORD_CAP]),
        lock: AtomicI32::new(0),
        on: Cell::new(0),
        held: Cell::new(0),
        max: Cell::new(0),
        live: AtomicI64::new(0),
        kinds: AtomicI64::new(0),
        dropped: AtomicI64::new(0),
        unsynced: AtomicI64::new(0),
        sweeps: AtomicI64::new(0),
        timeout: AtomicI64::new(0),
        named: AtomicI64::new(0),
        nameless: AtomicI64::new(0),
        owned: AtomicI64::new(0),
        joined: Cell::new([Record::EMPTY; RECORD_CAP]),
        timeout_tick: Cell::new(0),
        unsynced_stack: Cell::new([0; UNSYNCED_FRAMES]),
        unsynced_depth: Cell::new(0),
        unsynced_tick: Cell::new(0),
    },
    tests: Tests {
        last_ret: Cell::new(0),
        original: Cell::new(None),
        release: Cell::new(None),
        zone_at: Cell::new(None),
        synced: Cell::new(None),
        create: Cell::new(None),
    },
};
