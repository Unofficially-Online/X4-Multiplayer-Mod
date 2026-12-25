//! The ring's rows: a row of a call, a dock row and a dock gate row, at most ROWS_PER_TICK a tick. A row is
//! published last: `ready` 0 first, the fields, then its index + 1 (any thread may write one).
use x4::data::{flight_control_model, navigation_agent, pathing_manager, steering_flight_control_model};
use x4::{Address, Ordering, gate};

use super::c_api;
use super::chains_read::{ref_read, stepping_ship};
use super::state::STATE;
use super::types::{
    INPUT_BYTES, MATRIX, Matrix, Outcome, PortableRef, RING, ROWS_PER_TICK, RowCells, SITE_DOCK, SITE_WALK,
    row_kind,
};

/// What a row of a call holds besides its references.
pub struct CallRow<'a> {
    /// The site.
    pub site: u32,
    /// The component asked.
    pub a: Address,
    /// The frame.
    pub b: Address,
    /// The chain's object, NULL none.
    pub object: Address,
    /// Its controller's vtable RVA, or the thread class (window rows).
    pub ctrl_vt: u32,
    /// The pass time.
    pub time: f64,
    /// The composed result (window rows: the call's result).
    pub sim: &'a Matrix,
    /// X4's result (window rows: the return chain's bits), None: zeros.
    pub native: Option<&'a Matrix>,
    /// The results differed.
    pub differs: bool,
    /// A window row's outcome + 1, 0 none.
    pub win: u32,
}

/// The tick's limit allows one more row; else dropped= counts it.
fn row_allowed() -> bool {
    if STATE.counts.tick_rows.fetch_add(1, Ordering::SeqCst) + 1 > ROWS_PER_TICK {
        STATE.counts.dropped.fetch_add(1, Ordering::SeqCst);
        return false;
    }
    true
}

/// The next row of the ring, its index taken and its `ready` cleared.
fn row_begin(ring: &x4::OwnCells<RowCells, RING>) -> (i64, &RowCells) {
    let index = STATE.counts.rows.fetch_add(1, Ordering::SeqCst);
    let row = &ring.rows()[(index as u64 % RING as u64) as usize];
    row.ready.swap(0, Ordering::SeqCst);
    (index, row)
}

/// One row of a call (C's ptf_row).
pub fn call_row_write(call: &CallRow<'_>) {
    let Some(ring) = STATE.ring.get() else {
        return;
    };
    // The window's walk rows are few, and one missing would look like one call fewer: no limit for them.
    if (call.win == 0 || call.site != SITE_WALK) && !row_allowed() {
        return;
    }
    let (index, row) = row_begin(&ring);
    row.tick.set(gate::tick());
    row.site.set(call.site);
    row.mode.set(STATE.mode.get().value() as u32);
    row.differs.set(u32::from(call.differs));
    row.object.set(u32::from(!call.object.is_null()));
    row.a.set(ref_read(call.a));
    row.b.set(ref_read(call.b));
    row.obj.set(ref_read(call.object));
    row.ctrl_vt.set(call.ctrl_vt);
    row.time.set(call.time);
    row.win.set(call.win);
    row.dock.set(row_kind::CALL);
    row.ship.set(PortableRef::default());
    if STATE.rows.dock_rows.is_set() {
        row.dock.set(row_kind::WITH_SHIP);
        row.ship.set(ref_read(stepping_ship()));
    }
    row.sim.set(*call.sim);
    row.native.set(call.native.copied().unwrap_or([0.0; MATRIX]));
    row.ready.swap(index + 1, Ordering::SeqCst);
}

/// The read bank of the pathing state (a test's, else X4's; 0xff unreadable).
pub fn read_bank() -> u32 {
    match c_api::test_read_bank() {
        Some(bank) => bank,
        None => {
            x4::image::read_global::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ).unwrap_or(0xff)
        }
    }
}

/// N floats from their bytes (C's float arrays read by read_local).
fn floats<const N: usize>(bytes: &[u8]) -> [f32; N] {
    let mut values = [0.0f32; N];
    for (value, chunk) in values.iter_mut().zip(bytes.chunks_exact(4)) {
        *value = f32::from_bits(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    values
}

/// The bytes of a dock row's inputs as floats (C's memcpy of the 64 bytes into `native`).
fn bytes_as_matrix(bytes: &[u8; INPUT_BYTES]) -> Matrix {
    floats::<MATRIX>(bytes)
}

/// A row per call of a dock site inside a Steering update: the ship, the outcome, the thread class, the result
/// and the raw inputs of the step's range test between the two dock calls (C's ptf_dock_row).
pub fn dock_row_write(site: u32, a: Address, b: Address, out: &Matrix, class: u32, outcome: Outcome) {
    let model = c_api::flight_current_model();
    let slot = c_api::flight_current_slot();
    let Some(ring) = STATE.ring.get() else {
        return;
    };
    if model.is_null() || slot.is_null() {
        return;
    }
    let Some(agent) = model.offset(flight_control_model::proposed::AGENT).read::<Address>() else {
        return;
    };
    if agent.is_null() {
        return;
    }
    let Some(ship) = agent.offset(navigation_agent::COMPONENT).read::<Address>() else {
        return;
    };
    if !row_allowed() {
        return;
    }
    let mut inputs = [0u8; INPUT_BYTES];
    let bank = read_bank();
    let mut point_bytes = [0u8; 16];
    let mut local_bytes = [0u8; 16];
    let mut range_bytes = [0u8; 12];
    let _ = slot.read_into(&mut point_bytes);
    if bank <= 1 {
        let _ = agent.offset(navigation_agent::APPROACH + 0x10 * bank as usize).read_into(&mut local_bytes);
    }
    let _ = model.offset(steering_flight_control_model::TARGET_OFFSET).read_into(&mut range_bytes);
    inputs[..16].copy_from_slice(&point_bytes);
    inputs[16..32].copy_from_slice(&local_bytes);
    inputs[32..44].copy_from_slice(&range_bytes);
    let _ = agent.offset(navigation_agent::proposed::AVOID_FLAGS).read_into(&mut inputs[44..45]);
    let _ = agent.offset(navigation_agent::proposed::PROBE_ENABLED).read_into(&mut inputs[45..46]);
    let path = model.offset(steering_flight_control_model::PATH).read::<[u64; 2]>();
    inputs[46] = u8::from(path.is_some_and(|list| list[0] == list[1]));
    inputs[47] = bank as u8;
    let _ = model.offset(steering_flight_control_model::DOCK_NEXT_CHECK).read_into(&mut inputs[48..56]);
    // The step's range test: the approach point is dock_point's result applied to the local vector.
    if site == SITE_DOCK {
        let point = floats::<4>(&point_bytes);
        let local = floats::<4>(&local_bytes);
        let range = floats::<3>(&range_bytes);
        let mut q = [0.0f32; 3];
        for (i, value) in q.iter_mut().enumerate() {
            *value = local[2] * out[12 + i] + local[0] * out[4 + i] + local[1] * out[8 + i] + out[i];
        }
        let d = (q[0] - point[0]) * (q[0] - point[0])
            + (q[1] - point[1]) * (q[1] - point[1])
            + (q[2] - point[2]) * (q[2] - point[2]);
        inputs[56] = u8::from(d < range[0] * range[0] + range[1] * range[1] + range[2] * range[2]);
    }
    let pending = model.offset(steering_flight_control_model::PATH_JOB).read::<u64>();
    inputs[57] = u8::from(pending.is_some_and(|job| job != 0));
    let (index, row) = row_begin(&ring);
    row.tick.set(gate::tick());
    row.site.set(site);
    row.mode.set(STATE.mode.get().value() as u32);
    row.differs.set(0);
    row.object.set(0);
    row.a.set(ref_read(a));
    row.b.set(ref_read(b));
    row.obj.set(PortableRef::default());
    row.ctrl_vt.set(class);
    row.time.set(STATE.last_time.get());
    row.win.set(outcome.value() + 1);
    row.dock.set(row_kind::DOCK);
    row.ship.set(ref_read(ship));
    row.sim.set(*out);
    row.native.set(bytes_as_matrix(&inputs));
    row.ready.swap(index + 1, Ordering::SeqCst);
}

/// A dock gate row of a ship (C's ptf_gate_note's row): its time and the entry tuple and counts in `native`.
pub fn gate_row_write(ship: Address, time: f64, inputs: &[u8; INPUT_BYTES]) {
    let Some(ring) = STATE.ring.get() else {
        return;
    };
    if !row_allowed() {
        return;
    }
    let (index, row) = row_begin(&ring);
    row.tick.set(gate::tick());
    row.site.set(SITE_DOCK);
    row.mode.set(STATE.mode.get().value() as u32);
    row.differs.set(0);
    row.object.set(0);
    row.a.set(PortableRef::default());
    row.b.set(PortableRef::default());
    row.obj.set(PortableRef::default());
    row.ctrl_vt.set(0);
    row.time.set(time);
    row.win.set(0);
    row.dock.set(row_kind::DOCK_GATE);
    row.ship.set(ref_read(ship));
    row.sim.set([0.0; MATRIX]);
    row.native.set(bytes_as_matrix(inputs));
    row.ready.swap(index + 1, Ordering::SeqCst);
}
