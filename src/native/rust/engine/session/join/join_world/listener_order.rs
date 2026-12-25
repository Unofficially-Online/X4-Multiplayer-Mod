//! The join's saver of the order of a source's script listeners (session/join/join_world/capture/listeners_1.h,
//! LSTN). DeliverEvent hands an event to a source's listeners of its type in registration order; the session
//! built that order over time, the joiner's load registers every script's listeners anew in its own order. The
//! capture records every listener vector of a keyed source with at least two keyed script listeners (AI scripts
//! and story cues), each listener by kind, owner and script; the admission keys the joiner's vector the same way
//! and writes the listeners both sides key alike into the session's relative order, in the slots they hold. A
//! cue's own list of the cues waiting for its events ({cue, event ID} pairs, walked in order by
//! MD::Cue_RaiseCueEvent) goes over in the same records: the source by its runtime ID, type LSTN_WAITING, the
//! event ID as script. Every X4 read goes through the join's reader. Kept C, reached by import: the switch and every counter (the JOIN status row and
//! the tests read them by name), the scratch arrays (static as C's: worker stacks are small), the engine
//! (join_lstn_engine, session/join), join_poke, join_object.
use x4::Address;
use x4::c::*;

use super::c_api::{self, JoinEngine, LstnScratch, Tables};
use super::listener_key::{LSTN_CUE, LSTN_CUE_VT, listener_key};
use super::object_find;
use super::records::LstnRecord;
use super::x4_needs::{LSTN_ENTRY, LSTN_TABLE, LSTN_WAIT_AT, LSTN_WAIT_PAIR};

/// The most entries of a listener table read (a bound of the join's, not X4's).
const TABLE_ENTRIES: usize = 1024;
/// The most listeners of one vector read (C's JOIN_LSTN_MAX; the join's bound).
pub const LSTN_MAX: u32 = 1024;
/// A record whose listener has no kind or no owner (C's JOIN_LSTN_UNMAPPED).
pub const LSTN_UNMAPPED: u32 = 1;

/// The type of a cue's list of waiting cues; no event type of X4's (C's JOIN_LSTN_WAITING).
pub const LSTN_WAITING: u32 = u32::MAX;

/// `counter` one higher.
fn add(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// Two pointer-sized words at `at` in one read of 16 bytes; None on a read failure.
fn pair(at: Address) -> Option<[usize; 2]> {
    let mut bytes = [0u8; 16];
    if !c_api::reader().read_into(at, &mut bytes) {
        return None;
    }
    let word = |k: usize| usize::from_le_bytes(bytes[8 * k..8 * k + 8].try_into().unwrap_or([0; 8]));
    Some([word(0), word(1)])
}

/// An object's listener table bounds; None without one or on a broken table (C's join_lstn_table).
pub fn lstn_table(object: Address) -> Option<[usize; 2]> {
    let table = c_api::reader().read::<usize>(object.offset(LSTN_TABLE)).filter(|t| *t != 0)?;
    let v = pair(Address::new(table))?;
    let span = v[1].checked_sub(v[0])?;
    (span % LSTN_ENTRY == 0 && span / LSTN_ENTRY <= TABLE_ENTRIES).then_some(v)
}

/// A table entry's event type and its listener vector bounds; None when unread (C's join_lstn_entry).
pub fn lstn_entry(entry: usize) -> Option<(u32, [usize; 2])> {
    let kind = c_api::reader().read::<u32>(Address::new(entry))?;
    let lv = pair(Address::new(entry).offset(8))?;
    let span = lv[1].checked_sub(lv[0]).filter(|s| s & 7 == 0)?;
    if span / 8 > LSTN_MAX as usize {
        add(&c_api::lstn_over);
        return None;
    }
    Some((kind, lv))
}

/// The bounds of the list of the cues waiting for the events of cue `runtime`; None for no such cue, a broken list
/// or fewer than two (C's join_lstn_waiting).
fn waiting(runtime: u64) -> Option<[usize; 2]> {
    let cue = object_find::find_any(runtime)?;
    let vtable = c_api::reader().read::<usize>(cue);
    if vtable != Some(x4::image::p(LSTN_CUE_VT) as usize) {
        return None;
    }
    let lv = pair(cue.offset(LSTN_WAIT_AT))?;
    let n = lv[1].checked_sub(lv[0]).filter(|s| s % LSTN_WAIT_PAIR == 0)? / LSTN_WAIT_PAIR;
    if n > LSTN_MAX as usize {
        add(&c_api::lstn_over);
        return None;
    }
    (n >= 2).then_some(lv)
}

/// A listener's kind, owner and script under `engine`.
fn key(engine: *const JoinEngine, listener: Address) -> (c_uint, u64, u64) {
    let (mut owner, mut script) = (0u64, 0u64);
    let kind = listener_key(engine, listener, &mut owner, &mut script);
    (kind, owner, script)
}

/// LSTN records' order: by source, type, then index (C's join_lstn_cmp).
pub fn lstn_order(a: &LstnRecord, b: &LstnRecord) -> i32 {
    (a.source, a.event, a.index).cmp(&(b.source, b.event, b.index)) as i32
}

/// The records of one listener vector with at least two keyed script listeners (in C's scratch); None when it
/// has fewer.
fn vector_records(
    engine: *const JoinEngine,
    source: u64,
    event: u32,
    lv: [usize; 2],
) -> Option<&'static [LstnRecord]> {
    let n = (lv[1] - lv[0]) / 8;
    if n < 2 {
        return None;
    }
    let found = c_api::lstn_listeners(lv[0], n)?;
    let records = &mut c_api::lstn_records()[..n];
    let mut script_listeners = 0u32;
    for (index, (listener, r)) in found.iter().zip(records.iter_mut()).enumerate() {
        let (kind, owner, script) = key(engine, *listener);
        let flags = if kind == 0 || owner == 0 { LSTN_UNMAPPED } else { 0 };
        if kind != 0 && kind != 3 && owner != 0 {
            script_listeners += 1;
        }
        *r = LstnRecord { source, owner, script, event, index: index as u32, kind, flags };
    }
    let records: &'static [LstnRecord] = records;
    (script_listeners >= 2).then_some(records)
}

/// The lists of the cues waiting for the events of t's cues (CUEI's), pushed; false when the table is full.
fn capture_waiting(t: Tables, engine: *const JoinEngine, cap: &mut u32) -> bool {
    for source in t.cue_runtimes() {
        let Some(lv) = waiting(source) else {
            continue;
        };
        let Some((cues, pairs)) = c_api::lstn_waiting(lv[0], (lv[1] - lv[0]) / LSTN_WAIT_PAIR) else {
            continue;
        };
        for (index, (cue, pair)) in cues.iter().zip(pairs.chunks_exact(2)).enumerate() {
            let (kind, owner, _) = key(engine, *cue);
            let flags = if kind == 0 || owner == 0 { LSTN_UNMAPPED } else { 0 };
            let script = u64::from(pair[1] as u32);
            let r =
                LstnRecord { source, owner, script, event: LSTN_WAITING, index: index as u32, kind, flags };
            if !t.push_lstn(cap, &r) {
                return false;
            }
        }
    }
    true
}

/// LSTN: every listener vector of t's keyed objects with at least two keyed script listeners and every cue's
/// list of waiting cues, sorted by C's qsort; a full table ends the capture unsorted (C's join_capture_lstn).
pub fn capture_lstn(t: Tables) {
    let engine = c_api::lstn_engine();
    let mut cap = 0u32;
    c_api::lstn_over.set(0);
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let o = if portable != 0 { c_api::object(runtime) } else { Address::NULL };
        let Some(v) = (if o.is_null() { None } else { lstn_table(o) }) else {
            continue;
        };
        for p in (v[0]..v[1]).step_by(LSTN_ENTRY) {
            let Some((event, lv)) = lstn_entry(p) else {
                continue;
            };
            let Some(records) = vector_records(engine, portable, event, lv) else {
                continue;
            };
            for r in records {
                if !t.push_lstn(&mut cap, r) {
                    return;
                }
            }
        }
    }
    if !capture_waiting(t, engine, &mut cap) {
        return;
    }
    if t.lstn_count() > 1 {
        t.sort_lstn();
    }
}

/// `r` keys as (kind, owner, script) (C's join_lstn_same).
fn same(r: &LstnRecord, kind: c_uint, owner: u64, script: u64) -> bool {
    r.kind == kind && r.owner == owner && r.script == script
}

/// Some session key of a script held twice in the group (C's first duplicate test; a cue listed twice is one
/// and the same listener).
fn session_twice(g: &[LstnRecord]) -> bool {
    g.iter().enumerate().any(|(a, ra)| {
        let twice = |rb: &LstnRecord| rb.flags == 0 && same(ra, rb.kind, rb.owner, rb.script);
        ra.flags == 0 && ra.kind != LSTN_CUE && g[a + 1..].iter().any(twice)
    })
}

/// The joiner's vector of the group's event type in `o`'s table; None when absent.
fn joiner_vector(o: Address, event: u32) -> Option<[usize; 2]> {
    let v = if o.is_null() { None } else { lstn_table(o) }?;
    let of_event = |p: usize| lstn_entry(p).filter(|(e, _)| *e == event).map(|(_, lv)| lv);
    (v[0]..v[1]).step_by(LSTN_ENTRY).find_map(of_event)
}

/// A group's listeners at the joiner: the vector's start, an entry's bytes, the listeners, and for a cue's list
/// of waiting cues the pairs as words.
struct Joiners {
    /// The vector's start.
    at: usize,
    /// The bytes of one entry.
    stride: usize,
    /// The listeners, in the joiner's order.
    found: &'static [Address],
    /// The waiting cues' pairs (cue, event ID).
    pairs: Option<&'static [u64]>,
}

/// The joiner's listeners of the group of `first`, in component `o` or in the cue `first` names; None when missing.
fn joiners(o: Address, first: &LstnRecord) -> Option<Joiners> {
    if first.event == LSTN_WAITING {
        let lv = waiting(first.source)?;
        let (found, pairs) = c_api::lstn_waiting(lv[0], (lv[1] - lv[0]) / LSTN_WAIT_PAIR)?;
        return Some(Joiners { at: lv[0], stride: LSTN_WAIT_PAIR, found, pairs: Some(pairs) });
    }
    let lv = joiner_vector(o, first.event).filter(|lv| lv[1] > lv[0])?;
    let found = c_api::lstn_listeners(lv[0], (lv[1] - lv[0]) / 8)?;
    Some(Joiners { at: lv[0], stride: 8, found, pairs: None })
}

impl Joiners {
    /// The event ID of waiting cue `k`; 0 for a listener vector.
    fn event(&self, k: usize) -> u32 {
        self.pairs.map_or(0, |p| p[2 * k + 1] as u32)
    }

    /// Listener `from` written into slot `to`; whether anything changed.
    fn put(&self, from: usize, to: usize) -> bool {
        let at = Address::new(self.at + self.stride * to);
        let mut moved = self.found[from] != self.found[to]
            && c_api::poke(at, &self.found[from].value().to_le_bytes()) != 0;
        if self.event(from) != self.event(to) {
            moved |= c_api::poke(at.offset(8), &self.event(from).to_le_bytes()) != 0;
        }
        moved
    }
}

/// One (source, type) group of the session's records against the joiner's vector (`o`: the source component; a
/// cue's list finds its cue itself): None when missing, else the slots written (C's join_lstn_apply).
fn apply(g: &[LstnRecord], o: Address) -> Option<u32> {
    let engine = c_api::lstn_engine();
    let list = joiners(o, &g[0])?;
    let n = list.found.len();
    let LstnScratch { keys, at, slots } = c_api::lstn_scratch();
    let (keys, at_session) = (&mut keys[..n], &mut at[..n]);
    for (i, k) in keys.iter_mut().enumerate() {
        let (kind, owner, mut script) = key(engine, list.found[i]);
        if list.pairs.is_some() {
            script = u64::from(list.event(i));
        }
        *k = LstnRecord { source: 0, owner, script, event: 0, index: 0, kind, flags: 0 };
        let mut hit = None;
        if kind != 0 && owner != 0 {
            // A cue listed twice takes each place once.
            let taken = |q: usize| kind == LSTN_CUE && at_session[..i].contains(&(q as c_int));
            let free =
                |(q, r): (usize, &LstnRecord)| r.flags == 0 && same(r, kind, owner, script) && !taken(q);
            hit = g.iter().enumerate().position(free);
        }
        at_session[i] = hit.map_or(-1, |q| q as c_int);
    }
    if session_twice(g) {
        add(&c_api::lstn_dup);
        return Some(0);
    }
    let Some(ns) = common_slots(g, keys, at_session, slots) else {
        return Some(0);
    };
    let at = |q: usize| at_session.iter().position(|&a| a == q as c_int);
    let in_session_order = (0..g.len()).filter_map(at);
    let mut written = 0u32;
    for (&slot, from) in slots[..ns].iter().zip(in_session_order) {
        written += u32::from(list.put(from, slot as usize));
    }
    Some(written)
}

/// The common listeners' slots into `slots` and their count, partial groups counted; None when nothing is
/// written (a key twice on the joiner's side, counted dup, or fewer than two in common).
fn common_slots(
    g: &[LstnRecord],
    keys: &[LstnRecord],
    at_session: &[c_int],
    slots: &mut [u32],
) -> Option<usize> {
    let (mut common, mut mapped) = (0u32, 0u32);
    for (k, &at) in at_session.iter().enumerate() {
        if keys[k].kind != 0 && keys[k].owner != 0 {
            mapped += 1;
        }
        if at < 0 {
            continue;
        }
        if at_session[k + 1..].contains(&at) {
            add(&c_api::lstn_dup);
            return None;
        }
        common += 1;
    }
    let session_mapped = g.iter().filter(|r| r.flags == 0).count() as u32;
    if common != session_mapped || common != mapped {
        add(&c_api::lstn_partial);
    }
    if common < 2 {
        return None;
    }
    let mut ns = 0usize;
    for (k, &at) in at_session.iter().enumerate() {
        if at >= 0 {
            slots[ns] = k as u32;
            ns += 1;
        }
    }
    Some(ns)
}

/// The LSTN admission: each (source, type) group of the session's records written into the joiner's vector;
/// groups counted written, equal or missing (C's join_admit_lstn).
pub fn admit_lstn(s: Tables, mine: Tables) {
    let counters = [&c_api::lstn_groups, &c_api::lstn_written, &c_api::lstn_equal, &c_api::lstn_missing];
    let others = [&c_api::lstn_partial, &c_api::lstn_dup, &c_api::lstn_cues, &c_api::lstn_over];
    for counter in counters.into_iter().chain(others) {
        counter.set(0);
    }
    if c_api::lstn_on.get() == 0 {
        return;
    }
    let records = s.lstn();
    let mut i = 0usize;
    while i < records.len() {
        let (source, event) = (records[i].source, records[i].event);
        let j = i + records[i..].iter().take_while(|r| r.source == source && r.event == event).count();
        add(&c_api::lstn_groups);
        let component = if event == LSTN_WAITING { 0 } else { c_api::runtime_of(mine, source) };
        let o = if component == 0 { Address::NULL } else { c_api::object(component) };
        match apply(&records[i..j], o) {
            None => add(&c_api::lstn_missing),
            Some(0) => add(&c_api::lstn_equal),
            Some(_) => {
                add(&c_api::lstn_written);
                if event == LSTN_WAITING {
                    add(&c_api::lstn_cues);
                }
            }
        }
        i = j;
    }
}
