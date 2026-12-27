//! The row ring: a differing call, a call off the MoveWorker and a greeting site's near call each get a row, at
//! most ROWS_PER_TICK a tick (C's bpose_row and bpose_ctrl_vt).
use x4::data::{image, positional};
use x4::{Address, Ordering, gate};

use super::c_api;
use super::state::STATE;
use super::types::{MATRIX, Matrix, RING, ROWS_PER_TICK};

/// A controller vtable outside the image.
const NO_RVA: u32 = 0xffff_ffff;

/// a's controller's canonical vtable RVA: 0 when a, its controller or a read is missing, NO_RVA outside the
/// image (C's bpose_ctrl_vt).
fn controller_vtable_rva(component: Address) -> u32 {
    if component.is_null() {
        return 0;
    }
    let Some(controller) = component.offset(positional::MOVEMENT_CONTROLLER).read::<Address>() else {
        return 0;
    };
    if controller.is_null() {
        return 0;
    }
    let Some(vtable) = controller.read::<usize>() else {
        return 0;
    };
    let canonical = c_api::canonical_vtable(vtable);
    let start = x4::image::address(0).value();
    let end = x4::image::address(image::rva::END).value();
    if canonical >= start && canonical < end {
        x4::image::rva900_of(Address::new(canonical)) as u32
    } else {
        NO_RVA
    }
}

/// One row of a call: site, kind, the two components, the composed time, ours (None: zeros) and X4's pose.
pub fn row_write(
    site: u32,
    kind: u32,
    a: Address,
    b: Address,
    time: f64,
    sim: Option<&Matrix>,
    native: &Matrix,
) {
    row_fill(gate::tick(), site, kind, a, b, time, sim, native);
}

/// One row without poses, of step `tick`: site, kind, the two components (dodge.rs).
pub fn row_put(tick: u64, site: u32, kind: u32, a: Address, b: Address) {
    row_fill(tick, site, kind, a, b, 0.0, None, &[0.0; MATRIX]);
}

/// The next row of the ring, when this tick still has room.
#[allow(clippy::too_many_arguments)]
fn row_fill(
    tick: u64,
    site: u32,
    kind: u32,
    a: Address,
    b: Address,
    time: f64,
    sim: Option<&Matrix>,
    native: &Matrix,
) {
    let Some(ring) = STATE.ring.get() else {
        return;
    };
    if STATE.counts.tick_rows.fetch_add(1, Ordering::SeqCst) + 1 > ROWS_PER_TICK {
        STATE.counts.dropped.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let index = STATE.counts.rows.fetch_add(1, Ordering::SeqCst);
    let row = &ring.rows()[(index as u64 % RING as u64) as usize];
    row.ready.swap(0, Ordering::SeqCst);
    row.tick.set(tick);
    row.kind.set(kind);
    row.site.set(site);
    row.a.set(c_api::ref_read(a));
    row.b.set(c_api::ref_read(b));
    row.ctrl_vt.set(controller_vtable_rva(a));
    row.time.set(time);
    row.sim.set(sim.copied().unwrap_or([0.0; MATRIX]));
    row.native.set(*native);
    row.ready.swap(index + 1, Ordering::SeqCst);
}
