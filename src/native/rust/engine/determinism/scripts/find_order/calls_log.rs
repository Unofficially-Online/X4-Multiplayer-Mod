//! The census of one measured call: the status counters, the call's ordinal in its (tick, script scope) and its
//! row in the ring. UI thread only (after the call's write, if any).
use x4::{Cell, Ordering, gate};

use super::c_api;
use super::state::{STATE, add_plain};
use super::types::{FindRow, IDS, Measure, NAME_BYTES, SCOPE_PROBES, SCOPES, ScopeEntry, mode, site};

/// Monotonic epoch written into `ScopeEntry.used` (`0` = empty) so new ticks avoid wiping 32 KB.
static SCOPES_EPOCH: Cell<u32> = Cell::new(0);

/// The call's ordinal in its (tick, scope), 1 for the first; 0 when the bounded table is exhausted (C's
/// find_order_ordinal). A new tick advances `SCOPES_EPOCH` instead of zeroing all 1024 entries.
fn compute_ordinal(tick: u64, scope: u64) -> u64 {
    let mut epoch = SCOPES_EPOCH.get();
    if STATE.scopes_tick.get() != tick || epoch == 0 {
        epoch = epoch.wrapping_add(1);
        if epoch == 0 {
            STATE.scopes.with_mut(|scopes| scopes.iter_mut().for_each(|s| *s = ScopeEntry::ZERO));
            epoch = 1;
        }
        SCOPES_EPOCH.set(epoch);
        STATE.scopes_tick.set(tick);
    }
    let mask = SCOPES as u64 - 1;
    let first = (c_api::lockstep_mix(scope ^ c_api::lockstep_mix(tick)) & mask) as u32;
    for n in 0..SCOPE_PROBES {
        let i = (u64::from(first.wrapping_add(n)) & mask) as usize;
        let mut s = STATE.scopes.at(i);
        if s.used != epoch {
            s.used = epoch;
            s.tick = tick;
            s.scope = scope;
            s.count = 1;
            STATE.scopes.set_at(i, s);
            return 1;
        }
        if s.scope == scope {
            s.count = s.count.wrapping_add(1);
            STATE.scopes.set_at(i, s);
            return u64::from(s.count);
        }
    }
    0
}

/// One row into the ring at the next cursor (C's find_order_record; UI thread writer).
fn log_row(mut row: FindRow, name: Option<&[u8]>) {
    let index = STATE.counters.cursor.load(Ordering::Relaxed);
    STATE.counters.cursor.store(index.wrapping_add(1), Ordering::Release);
    row.shown = if row.count < IDS as u32 { row.count } else { IDS as u32 };
    for i in 0..row.shown as usize {
        row.ids[i] = STATE.work.entries.at(i).saved;
    }
    if let Some(name) = name {
        let n = name.len().min(NAME_BYTES - 1);
        row.name[..n].copy_from_slice(&name[..n]);
    }
    STATE.ring.set_at(((index as u64) % super::types::RING as u64) as usize, row);
}

/// The counters and the row of one measured call of `raw` candidates at `call_site` (C's find_order_finish).
pub fn log_call(raw: u32, m: &Measure, call_site: u32) {
    let counters = &STATE.counters;
    if raw == 0 {
        add_plain(&counters.empty, 1);
    }
    add_plain(&counters.candidates, i64::from(raw));
    add_plain(&counters.duplicates, i64::from(m.duplicates));
    add_plain(&counters.unmapped, i64::from(m.unmapped));
    add_plain(&counters.created, i64::from(m.created));
    if m.moved != 0 || m.duplicates != 0 {
        add_plain(&counters.reordered, 1);
    }
    if call_site == site::SPACE {
        add_plain(&counters.space_candidates, i64::from(raw));
        if m.moved != 0 {
            add_plain(&counters.space_reordered, 1);
        }
    }
    let armed_mode = STATE.install.mode.get();
    if armed_mode == mode::SORT {
        add_plain(&counters.applied, 1);
    } else {
        add_plain(&counters.observed, 1);
    }
    let scope = c_api::script_scope();
    let tick = gate::tick();
    let ordinal = compute_ordinal(tick, scope);
    let row = FindRow {
        tick,
        scope,
        ordinal,
        set: m.set,
        native: m.native,
        raw,
        duplicates: m.duplicates,
        unmapped: m.unmapped,
        count: m.count,
        moved: m.moved,
        mode: armed_mode as u8,
        site: call_site as u8,
        ..FindRow::ZERO
    };
    log_row(row, c_api::script_name());
}
