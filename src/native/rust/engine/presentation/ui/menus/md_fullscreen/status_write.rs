//! The MD_FULLSCREEN row: armed, the five sites, the live/owned/other scenes, and the counters.
use core::sync::atomic::AtomicI64;
use core::sync::atomic::Ordering::SeqCst;

use x4::Row;

use super::scenes_find::other;
use super::state::STATE;

/// A counter's value as the row prints it.
fn value(counter: &AtomicI64) -> i64 {
    counter.load(SeqCst)
}

/// The fields after owned=: hidden= to why= (C: mfs_status_hidden).
fn status_hidden(row: &mut Row) {
    row.i64("hidden", value(&STATE.hidden));
    row.i64("shown", value(&STATE.shown));
    row.i64("cameras", value(&STATE.cameras));
    row.i64("again", value(&STATE.camera_again));
    row.i64("passes", value(&STATE.passes));
    row.key("ends");
    row.append_i64(value(&STATE.skipped));
    row.append_text("/");
    row.append_i64(value(&STATE.held));
    row.i64("listener", value(&STATE.listener_local));
    row.i64("rng_moved", value(&STATE.rng_moved));
    row.i64("gone", value(&STATE.gone));
    row.key("full");
    row.append_i64(value(&STATE.full));
    row.append_text("/");
    row.append_i64(value(&STATE.camera_full));
    row.key("keys");
    let keys = [
        &STATE.key_recorded,
        &STATE.key_applied,
        &STATE.key_foreign,
        &STATE.key_unpresented,
        &STATE.key_unfocused,
        &STATE.key_dropped,
        &STATE.key_masked,
        &STATE.key_raises,
    ];
    for (i, counter) in keys.into_iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_i64(value(counter));
    }
    row.ctext("why", STATE.why.get());
}

/// The MD_FULLSCREEN row (C: mfs_status).
pub fn status(row: &mut Row) {
    let (mut live, mut owned, mut other_slots) = (0u32, 0u32, 0u32);
    for e in STATE.scenes.iter().filter(|e| e.used.get() != 0) {
        live += 1;
        owned += u32::from(e.owner.get() != 0);
        other_slots += u32::from(other(Some(e)));
    }
    row.int("armed", STATE.armed.get());
    row.key("installed");
    let sites = [
        &STATE.enter_installed,
        &STATE.leave_installed,
        &STATE.done_installed,
        &STATE.listener_installed,
        &STATE.raise_installed,
    ];
    for (i, site) in sites.into_iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_int(site.get());
    }
    row.key("live");
    row.append_uint(live);
    row.append_text("/");
    row.append_uint(owned);
    row.append_text("/");
    row.append_uint(other_slots);
    row.i64("seen", value(&STATE.seen));
    row.i64("owned", value(&STATE.owned));
    status_hidden(row);
}
