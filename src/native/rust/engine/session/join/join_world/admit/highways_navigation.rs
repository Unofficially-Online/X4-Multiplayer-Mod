//! Restore highway junctions before the ID skip, then repair navigation relative to each local bank.
//! The junction table, the shared byte writer and the counters belong to C.
use x4::c::c_int;
use x4::data::{junction, pathing_state};
use x4::{Address, CText, Row, image};

use super::super::agent_state::CONTROLLER;
use super::super::c_api::{self, Tables};
use super::super::nav_capture::{NAV_PROBE_DUE, NAV_PROBE_ON, NAVT_FROM};
use super::super::records::*;
use super::super::status_write::NAVF_COUNT;
use super::super::x4_needs::*;
use super::{add, nav_runtime, runtime_of, world_row};

/// Order highway points by portable ID and then by their list index.
pub fn hwcf_order(a: &HwcfRecord, b: &HwcfRecord) -> i32 {
    (a.portable, a.index).cmp(&(b.portable, b.index)) as i32
}

/// Check the object's class through the join's reader.
fn is_highway(object: Address) -> bool {
    !object.is_null() && c_api::reader().read::<usize>(object) == Some(image::address(HIGHWAY_VTABLE).value())
}

/// Read the vector header once and each complete junction once. Only the low fraction word is defined.
pub fn fractions(highway: Address, mut save: impl FnMut(usize, u32)) -> Option<usize> {
    let reader = c_api::reader();
    let [begin, end, cap] = reader.read::<[usize; 3]>(highway.offset(HWCF_LIST))?;
    if (begin == 0) != (cap == 0) || end < begin || cap < end {
        return None;
    }
    let bytes = end - begin;
    let count = bytes / HWCF_STRIDE;
    if bytes % HWCF_STRIDE != 0 || count > usize::from(HWCF_MAX) {
        return None;
    }
    for i in 0..count {
        let at = Address::new(begin).offset(i * HWCF_STRIDE);
        let entry = reader.read::<[usize; 4]>(at)?;
        if entry[0] != image::address(HWCF_JUNCTION_VT).value()
            || entry[junction::HIGHWAY / size_of::<usize>()] != highway.value()
        {
            return None;
        }
        save(i, entry[junction::FRACTION / size_of::<usize>()] as u32);
    }
    Some(count)
}

/// Save points in list order, with one zero record for a highway without points.
pub fn capture_hwcf(t: Tables) {
    let mut cap = 0;
    let mut frac = [0u32; HWCF_MAX as usize];
    c_api::hwcf_unread.set(0);
    for i in 0..t.id_count() {
        if t.portable(i) == 0 {
            continue;
        }
        let object = c_api::object(t.runtime(i));
        if !is_highway(object) {
            continue;
        }
        let Some(count) = fractions(object, |k, f| frac[k] = f) else {
            c_api::hwcf_unread.set(c_api::hwcf_unread.get().wrapping_add(1));
            continue;
        };
        for (k, &bits) in frac.iter().take(count.max(1)).enumerate() {
            let point = HwcfRecord {
                portable: t.portable(i),
                index: k as u16,
                count: count as u16,
                frac: if count == 0 { 0 } else { bits },
            };
            if !t.push_hwcf(&mut cap, &point) {
                return;
            }
        }
    }
    if t.hwcf_count() > 1 {
        t.sort_hwcf();
    }
}

/// Locate a junction from the current vector, including after calls which may move the list.
fn point(vector: Address, k: u32) -> Address {
    Address::new(vector.load_plain::<usize>()).offset(k as usize * HWCF_STRIDE)
}

/// Replace fractions in place, then destroy the surplus or append missing junctions in order.
fn rewrite(s: Tables, start: u32, highway: Address, count: u32, n: u32) {
    let vector = highway.offset(HWCF_LIST);
    let end = vector.offset(size_of::<usize>());
    let cap = end.offset(size_of::<usize>());
    for k in 0..n.min(count) {
        point(vector, k).offset(junction::FRACTION).store_plain(s.hwcf(start + k).frac);
    }
    for k in count..n {
        c_api::hwcf_destroy(point(vector, k));
        add(&c_api::hwcf_destroyed);
    }
    if n > count {
        end.store_plain(point(vector, count).value());
    }
    for k in n..count {
        let fraction = f32::from_bits(s.hwcf(start + k).frac);
        let at = Address::new(end.load_plain::<usize>());
        if at.value() == cap.load_plain::<usize>() {
            c_api::hwcf_insert(vector, at, fraction, highway);
        } else {
            c_api::hwcf_construct(at, fraction, highway);
            end.store_plain(end.load_plain::<usize>().wrapping_add(HWCF_STRIDE));
        }
        add(&c_api::hwcf_built);
    }
}

/// Compare a complete validated highway list before writing any of its points.
fn apply_list(s: Tables, start: u32, highway: Address, count: u32) {
    let mut have = [0u32; HWCF_MAX as usize];
    let Some(n) = is_highway(highway).then(|| fractions(highway, |i, f| have[i] = f)).flatten() else {
        add(&c_api::hwcf_missing);
        return;
    };
    if n as u32 == count && (0..count).all(|k| have[k as usize] == s.hwcf(start + k).frac) {
        add(&c_api::hwcf_equal);
        return;
    }
    rewrite(s, start, highway, count, n as u32);
    add(&c_api::hwcf_rewritten);
}

/// Capture and sort local IDs once, then visit each highway in package order.
pub fn apply_highways(s: Tables, mine: Tables) {
    if !mine.world_ids() {
        mine.free();
        c_api::hwcf_why(c"ids");
        return;
    }
    if mine.id_count() > 1 {
        mine.sort_ids();
    }
    let mut i = 0;
    while i < s.hwcf_count() {
        let r = s.hwcf(i);
        let count = u32::from(r.count);
        let highway = c_api::object(runtime_of(mine, r.portable));
        add(&c_api::hwcf_highways);
        let start = i;
        i = i.wrapping_add(count.max(1));
        apply_list(s, start, highway, count);
    }
    mine.free();
}

/// Admit a version 13 or later highway package before the runtime ID skip.
pub fn admit_hwcf(s: Tables) {
    c_api::hwcf_missing.set(0);
    c_api::hwcf_destroyed.set(0);
    c_api::hwcf_built.set(0);
    c_api::hwcf_rewritten.set(0);
    c_api::hwcf_equal.set(0);
    c_api::hwcf_highways.set(0);
    c_api::hwcf_why(c"-");
    if c_api::hwcf_on.get() == 0 || s.version() < 13 {
        c_api::hwcf_why(c"off");
    } else if s.hwcf_count() == 0 {
        c_api::hwcf_why(c"none");
    } else if !highway_pins() {
        c_api::hwcf_why(c"pins");
    } else {
        s.apply_highways();
    }
}

/// A pending reference with a portable ID.
pub const NAV_SAVED: u8 = 1;
/// Cursor relative to the read bank.
pub const CURSOR: u32 = 0;
/// Last refresh time.
pub const REFRESH: u32 = 1;
/// Parameter block.
pub const PARAMS: u32 = 2;
/// Probe schedule.
pub const PROBE: u32 = 3;
/// The first six bank vectors.
pub const VECTORS: u32 = 4;
/// Bank references.
pub const REFS: u32 = 5;
/// Flight behaviour.
pub const MODE: u32 = 6;
/// Arrival time and flags.
pub const ETA: u32 = 7;
/// Traffic layer.
pub const LAYER: u32 = 8;
/// Pending entry.
pub const PENDING: u32 = 9;

/// A rejected controller, or the reason its current shape cannot be read.
enum Rejection {
    /// The portable key did not resolve to a live object.
    Missing,
    /// The controller, census or probe read failed.
    Shape(CText),
}

/// The local links after the controller and both probe fields have passed the census reads.
fn links(mine: Tables, key: u64) -> Result<NavLinks, Rejection> {
    let runtime = runtime_of(mine, key);
    let object = c_api::object(runtime);
    if object.is_null() {
        return Err(Rejection::Missing);
    }
    let reader = c_api::reader();
    let controller = reader
        .read::<usize>(object.offset(CONTROLLER))
        .filter(|&p| p != 0)
        .ok_or(Rejection::Shape(CText::of(c"controller")))?;
    let links = c_api::nav_snapshot(object, Address::new(controller), runtime).map_err(Rejection::Shape)?;
    let commands = Address::new(links.commands);
    if reader.read::<u64>(commands.offset(NAV_PROBE_DUE)).is_none()
        || reader.read::<u8>(commands.offset(NAV_PROBE_ON)).is_none()
    {
        return Err(Rejection::Shape(CText::of(c"probe")));
    }
    Ok(links)
}

/// The field groups changed and whether a reference was left unmapped.
#[derive(Default)]
struct Changes {
    /// Bit per group that needed at least one write.
    fields: u32,
    /// A bank or pending entry lacked a usable reference.
    unmapped: bool,
}

impl Changes {
    /// Count each changed group once per controller, across both banks.
    fn write(&mut self, field: u32, at: Address, bytes: &[u8]) {
        if c_api::poke(at, bytes) != 0 {
            self.fields |= 1 << field;
        }
    }

    /// Apply the cursor against the joiner's selectors and leave the due time of a probe alone that is off or was never
    /// asked yet (`nav_capture`).
    fn controller(&mut self, r: &NavRecord, links: &NavLinks) {
        let controller = Address::new(links.controller);
        let commands = Address::new(links.commands);
        let cursor = match r.relation {
            0 => links.read,
            2 => 2,
            _ => links.write,
        };
        self.write(CURSOR, controller.offset(NAV_CURSOR), &cursor.to_le_bytes());
        self.write(REFRESH, controller.offset(NAV_REFRESH), &r.refresh.to_le_bytes());
        self.write(PARAMS, controller.offset(NAV_PARAMS_DUE), &r.params_due.to_le_bytes());
        self.write(PARAMS, controller.offset(NAV_PARAMS_ON), &[r.params_on]);
        if r.probe_on != 0 && r.probe_due != 0 {
            self.write(PROBE, commands.offset(NAV_PROBE_DUE), &r.probe_due.to_le_bytes());
        }
        self.write(PROBE, commands.offset(NAV_PROBE_ON), &[r.probe_on]);
    }

    /// Write one role's two references, behaviour, arrival state, layer and pending pair.
    fn bank(&mut self, mine: Tables, b: &NavBank, flags: u8, bank: Address, pending: Address) {
        for (i, &key) in b.refs.iter().enumerate() {
            let runtime = if flags & (1 << i) == 0 { nav_runtime(mine, key) } else { None };
            if let Some(runtime) = runtime {
                let at = bank.offset(pathing_state::REFERENCES + size_of::<u64>() * i);
                self.write(REFS, at, &runtime.to_le_bytes());
            } else {
                self.unmapped = true;
            }
        }
        self.write(MODE, bank.offset(pathing_state::FLIGHT_BEHAVIOUR), &b.mode.to_le_bytes());
        self.write(ETA, bank.offset(pathing_state::APPROACHING_WAYPOINT_TIME), &b.eta.to_le_bytes());
        self.write(ETA, bank.offset(pathing_state::ARRIVED), &[b.arrived]);
        self.write(ETA, bank.offset(pathing_state::NOTIFIED.offset), &[b.notified]);
        self.write(LAYER, bank.offset(pathing_state::MASS_TRAFFIC), &[b.layer]);
        let runtime = if flags & 4 != 0 {
            None
        } else if b.pending_state == NAV_SAVED {
            nav_runtime(mine, b.pending_ref)
        } else {
            Some(0)
        };
        if let Some(runtime) = runtime {
            self.write(PENDING, pending, &runtime.to_le_bytes());
            self.write(PENDING, pending.offset(size_of::<u64>()), &b.pending_count.to_le_bytes());
        } else {
            self.unmapped = true;
        }
    }
}

/// Write only the three position lanes of each vector, preserving each fourth lane.
fn vectors(bank: Address, xyz: &[u32]) -> bool {
    let mut changed = false;
    for (i, v) in xyz.chunks_exact(3).enumerate() {
        let mut bytes = [0u8; 12];
        for (lane, word) in bytes.chunks_exact_mut(4).zip(v) {
            lane.copy_from_slice(&word.to_le_bytes());
        }
        changed |= c_api::poke(bank.offset(i * NAV_VECTOR), &bytes) != 0;
    }
    changed
}

/// Repair one controller. NAVT is counted per bank, independently of NAV's field mask.
fn repair(r: &NavRecord, tail: Option<NavtRecord>, mine: Tables) -> Result<Changes, Rejection> {
    let links = links(mine, r.portable)?;
    let mut changes = Changes::default();
    changes.controller(r, &links);
    for (role, selector) in [links.read, links.write].into_iter().enumerate() {
        let bank = Address::new(links.slots).offset(selector as usize * NAV_BANK_BYTES);
        let pending = Address::new(links.pending).offset(selector as usize * NAV_PENDING);
        let b = &r.bank[role];
        if vectors(bank, &b.xyz) {
            changes.fields |= 1 << VECTORS;
        }
        if let Some(tail) = &tail {
            if vectors(bank.offset(NAVT_FROM), &tail.xyz[role]) {
                add(&c_api::navt_written);
            } else {
                add(&c_api::navt_equal);
            }
        }
        changes.bank(mine, b, r.flags >> (3 * role), bank, pending);
    }
    Ok(changes)
}

/// Sample only the first fixed controller, independently of the per-kind error limit.
fn sample(r: &NavRecord, fields: u32) {
    let mut names = [0u8; 160];
    let mut text = Row::begin(&mut names);
    for f in 0..NAVF_COUNT {
        if fields & (1 << f) != 0 {
            if !text.is_empty() {
                text.append_text(",");
            }
            text.append_ctext(c_api::nav_name(f));
        }
    }
    if c_api::nrows_c() < super::ROWS {
        let mut row = c_api::admission_row();
        c_api::add_row_c();
        row.append_text("nav side=joiner id=")
            .append_hex64(r.portable)
            .append_text(" fixed=")
            .append_chars(&names)
            .append_text(" relation=")
            .append_uint(r.relation);
    }
}

/// Report a controller that could not be read, preserving the 48-byte reason buffer.
fn rejected(rows: &mut u32, mine: Tables, key: u64, reason: Rejection) {
    match reason {
        Rejection::Missing => {
            c_api::nav_missing_c();
            let runtime = runtime_of(mine, key);
            world_row(rows, |row| {
                row.append_text("nav side=session id=")
                    .append_hex64(key)
                    .append_text(" why=missing runtime=")
                    .append_hex_u64(runtime);
            });
        }
        Rejection::Shape(why) => {
            let mut check = [0u8; 48];
            Row::begin(&mut check).append_ctext(why);
            c_api::nav_shape_c();
            world_row(rows, |row| {
                row.append_text("nav side=joiner id=")
                    .append_hex64(key)
                    .append_text(" why=shape check=")
                    .append_chars(&check);
            });
        }
    }
}

/// Apply NAV and optional NAVT, counting partial repairs as applied even with unresolved references.
pub fn admit_nav(s: Tables, mine: Tables) -> c_int {
    let (mut rows, mut sampled) = (0, false);
    for i in 0..s.nav_count() {
        let r = s.nav(i);
        let tail = if s.version() >= 13 {
            let found = s.nav_tail(r.portable);
            if found.is_none() {
                add(&c_api::navt_missing);
            }
            found
        } else {
            None
        };
        let changes = match repair(&r, tail, mine) {
            Ok(changes) => changes,
            Err(reason) => {
                rejected(&mut rows, mine, r.portable, reason);
                continue;
            }
        };
        if changes.unmapped {
            c_api::nav_unmapped_c();
            world_row(&mut rows, |row| {
                row.append_text("nav side=session id=")
                    .append_hex64(r.portable)
                    .append_text(" why=unmapped flags=")
                    .append_hex(u32::from(r.flags));
            });
        }
        c_api::nav_applied_c();
        if changes.fields == 0 {
            continue;
        }
        c_api::nav_fixed_c();
        for f in 0..NAVF_COUNT {
            if changes.fields & (1 << f) != 0 {
                c_api::count_nav_field(f);
            }
        }
        if !sampled {
            sample(&r, changes.fields);
            sampled = true;
        }
    }
    1
}

/// Check the junction functions once. A replacement table bypasses the cache without changing it.
pub fn highway_pins() -> bool {
    static DONE: x4::Flag = x4::Flag::new(false);
    static OK: x4::Flag = x4::Flag::new(false);
    if c_api::hwcf_pinned_c() != 0 {
        return true;
    }
    if !DONE.is_set() {
        DONE.set(true);
        OK.set(highway_pins_match());
        if OK.is_set() {
            c_api::bind_junction_ctor_c();
            c_api::bind_junction_insert_c();
            c_api::bind_junction_dtor_c();
        }
    }
    OK.is_set()
}
