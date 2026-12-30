//! The PILOT_FIRE status row (pilot_attack's at its end), written as C's snprintf calls wrote it.
use core::sync::atomic::Ordering;

use x4::Row;

use super::c_api;
use super::state::STATE;
use super::trigger_compute::both;
use super::types::mode;

/// The mode's name.
fn mode_name() -> &'static str {
    match STATE.mode.get() {
        mode::RECORD => "record",
        mode::SCRIPT => "script",
        _ => "off",
    }
}

/// The head of the row, one snprintf in C.
fn head(row: &mut Row) {
    let c = &STATE.counts;
    row.append_text("mode=").append_text(mode_name()).append_text(" armed=").append_int(c_api::armed());
    row.append_text(" frames=").append_u64(c.frames.get()).append_text(" tick=").append_u64(c.tick.get());
    row.append_text(" triggered=").append_u64(c.triggered.get()).append_text(" installs=");
    row.append_u64(c.installs.get()).append_text(" replaced_at_lease=").append_u64(c.replaced_at_lease.get());
    row.append_text(" lease_waits=").append_u64(c.lease_waits.get()).append_text(" replaced_by_sim=");
    row.append_u64(c.replaced_by_sim.get()).append_text(" retaken=").append_u64(c.retaken.get());
    row.append_text(" retake_waits=").append_u64(c.retake_waits.get()).append_text(" trigger_restored=");
    row.append_u64(c.trigger_restored.get()).append_text(" guns_lost=").append_u64(c.guns_lost.get());
    row.append_text(" let_go=").append_u64(c.let_go.get()).append_text(" relets=").append_u64(c.relets.get());
    row.append_text(" follow=")
        .append_u64(c.follow_taken.get())
        .append_text("/")
        .append_u64(c.follow_left.get());
    row.append_text(" both=").append_int(i32::from(both()));
    row.append_text(" missiles=").append_u64(c.missile_starts.get()).append_text("/");
    row.append_u64(c.missile_stops.get()).append_text("/").append_u64(c.missile_empty.get()).append_text("/");
    row.append_u64(c.missile_no_target.get()).append_text(" yielded=").append_u64(c.yielded.other.get());
    row.append_text(" captains=").append_u64(c.yielded.captain.get());
    let last = &STATE.last;
    row.append_text(" last_replaced=t")
        .append_u64(last.tick.get())
        .append_text("/s")
        .append_uint(last.slot.get());
    row.append_text("/g").append_uint(last.gun.get()).append_text("/").append_ctext(last.class.get());
    row.append_text("/").append_text(if last.local.get() != 0 { "local" } else { "sim" });
    row.append_text(" filled=").append_u64(c.filled.get()).append_text("/t").append_u64(c.filled_tick.get());
    row.append_text(" cleared=").append_u64(c.cleared.get()).append_text(" firing=");
    row.append_uint(STATE.frame_firing.get()).append_text(" receipt=").append_hex64(c.receipt.get());
    row.append_text(" stage=").append_ctext(STATE.stage.get()).append_text(" failures=");
    row.append_i64(STATE.failures.load(Ordering::SeqCst));
}

/// The row: the head, per slot its lease (leased/guns/empty leases), per slot without guns why, then pilot
/// attack's row; false when pilot attack's part does not fit (the row is then 0) (pfire_status).
pub fn status(row: &mut Row) -> bool {
    head(row);
    let mut i = 0;
    while !row.is_empty() && row.fits() && i < c_api::slot_count() as usize {
        let f = &STATE.slots[i];
        row.append_text(" s").append_uint(i as u32 + 1).append_text("=").append_uint(f.leased.get());
        row.append_text("/").append_uint(f.count.get()).append_text("/").append_uint(f.empty.get());
        i += 1;
    }
    let mut i = 0;
    while !row.is_empty() && row.fits() && i < c_api::slot_count() as usize {
        let f = &STATE.slots[i];
        if f.empty.get() != 0 && f.count.get() == 0 {
            let why = &STATE.why[i];
            row.append_text(" e").append_uint(i as u32 + 1).append_text("=").append_uint(why.groups.get());
            row.append_text("/").append_uint(why.active.get()).append_text("/").append_uint(why.ids.get());
            row.append_text("/").append_hex(why.vtable.get()).append_text("/");
            row.append_uint(u32::from(why.found.get()))
                .append_text("/")
                .append_uint(u32::from(why.under.get()));
        }
        i += 1;
    }
    // Both triggers, per player whose secondary trigger or launchers did something.
    let mut i = 0;
    while !row.is_empty() && row.fits() && i < c_api::slot_count() as usize {
        let c = &STATE.second[i];
        i += 1;
        if c.held.get() == 0 && c.started.get() == 0 && c.no_target.get() == 0 {
            continue;
        }
        row.append_text(" 2nd").append_uint(i as u32).append_text("=").append_u64(c.held.get());
        for count in [&c.none, &c.guns, &c.fired, &c.started, &c.launching, &c.no_target] {
            row.append_text("/").append_u64(count.get());
        }
    }
    if !row.is_empty() && row.has_room(1) {
        row.append_text(" ");
        let mut fitted = true;
        row.write_part(|rest| {
            let more = c_api::attack_status(rest);
            fitted = more != 0;
            more
        });
        return fitted;
    }
    true
}
