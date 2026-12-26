//! A missing instance can require a synchronous character load, followed by one retry.
use x4::c::Opaque;

use super::c_api::{self as c, LookupCall};
use super::state::{bump, live, publish, sync};
use super::types::{ABSENT, INVALID, PlayRow, RESIDENT, SCOPES, UNKNOWN, VIEW_NONE, WAIT_MS};
use super::{activation_track as asker, assets_load};

/// The test override affects only the pass decision. The row samples the real view scope.
fn pass_view() -> bool {
    if c::view_pass.get() == 0 {
        return false;
    }
    let scope = c::scope_override().map_or_else(|| c::scope(), |read| read());
    if scope == VIEW_NONE {
        return false;
    }
    bump(&c::view_passed);
    true
}

/// Publish a lookup row for every attempted load, including the failed and unloaded cases.
fn record(key: u64, level: i32, loaded: bool, us: u32) {
    let mut row = PlayRow {
        tick: c::issued(),
        character: key,
        mode: c::mode.get() as u8,
        load_us: us,
        before: [ABSENT, INVALID],
        loaded: [if loaded { 1 } else { 2 }, 0],
        result: if loaded { 2 } else { 3 },
        ordinal: u32::MAX,
        level: level as i8,
        npc: asker::identity(),
        ..PlayRow::default()
    };
    let mut frames = [0; 16];
    let n = c::stack(&mut frames);
    let scope = c::scope();
    row.scope = scope as u8;
    if scope < SCOPES {
        c::count_scope(scope);
    }
    let kept = row.from.len().min(n as usize);
    row.from[..kept].copy_from_slice(&frames[..kept]);
    publish(&row);
}

/// A measured miss precedes the one-key cache. Consult the loader only after both checks.
fn retry(call: &LookupCall, level: i32, first: Opaque) -> Opaque {
    let key = call.key;
    if c::noload.get() != 0 {
        super::assets_keep::missed(key);
        return first;
    }
    if c::lookup_missed_tick.get() == c::issued() && c::lookup_missed_key.get() == key {
        return first;
    }
    let loader = call.loader();
    let state = assets_load::residency(&loader, key);
    if state == Some(RESIDENT) {
        // X4 answered none and queued the file, and its loader thread was done before this look. Without the
        // second question the body starts a step later here than on a client that loads the file itself.
        bump(&c::lookup_late);
        return call.original();
    }
    if state != Some(ABSENT) || pass_view() {
        return first;
    }
    c::count_lookup_absent();
    c::count_absent(asker::bucket(level));
    let (got, us) = assets_load::load(&loader, key, WAIT_MS, c::near.get() == 0);
    let loaded = got == Some(true);
    record(key, level, loaded, us);
    if loaded {
        c::count_lookup_loaded();
        return call.original();
    }
    c::lookup_missed_key.set(key);
    c::lookup_missed_tick.set(c::issued());
    first
}

/// A far lookup returns the cleared output pointer itself. Recheck live after the original returns.
pub fn lookup(call: LookupCall) -> Opaque {
    let active = call.has_output() && sync() && live();
    let level = if active { asker::level() } else { UNKNOWN };
    if active && asker::far(level) {
        let out = call.clear();
        bump(&c::near_masked_lookups);
        return out;
    }
    let first = call.original();
    if active && call.found() {
        c::count_resident(asker::bucket(level));
    }
    if !call.has_output() || call.found() || !sync() || !live() {
        return first;
    }
    retry(&call, level, first)
}
