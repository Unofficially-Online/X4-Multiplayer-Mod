//! The join's saver of the sources a script listener is registered on (session/join/join_world/capture/
//! listeners_2.h, SRCS). A script that listens on its ship's sector keeps the sector of its start: the
//! session's pilot heard its old sector's signal after a jump, where the joiner's load had registered it on
//! the new one. The capture records each keyed script context's keyed sources in its own order; the admission
//! moves a joiner's context whose sources differ by exactly one: registered on the session's source for every
//! type of its own source's entry, as the engine's registrations do, and dropped from its own. A context that
//! shares its key, or differs otherwise too, is left. Every X4 read goes through the join's reader. Kept C,
//! reached by import: the switch, the kinds and every counter (the JOIN status row, the Lua switch and the
//! tests read them by name), the registration and drop (function pointers the tests replace),
//! the scratch arrays (static as C's: worker stacks are small), the engine
//! (join_lstn_engine, session/join), join_object, join_key.
use core::cmp::Ordering;

use x4::Address;
use x4::c::*;
use x4::crt::CBlock;

use super::c_api::{self, JoinEngine, SrcsScratch, Tables};
use super::listener_key::listener_key;
use super::records::{SrcsRecord, SrcsSet};
use super::x4_needs::{
    LSTN_ENTRY, LSTN_TABLE, SRCS_BASE, SRCS_BOOK, SRCS_COMPONENT, SRCS_ENTRY, SRCS_HANDLERS, SRCS_SCRIPT,
    SRCS_STACK, SRCS_TOP, SRCS_TYPES, SRCS_VALUE, SRCS_VALUES,
};

/// The most keyed sources of one listener read (C's JOIN_SRCS_MAX; the join's bound).
pub const SRCS_MAX: u32 = 256;
/// A record whose source the saver could not key (C's JOIN_SRCS_UNMAPPED).
pub const SRCS_UNMAPPED: u32 = 1;
/// The most entries of a source list or a listener table read (the join's bound).
const ENTRIES: usize = 4096;
/// The most listeners of one listener vector read (the join's bound).
const VECTOR_LISTENERS: usize = 65_536;
/// The most values a script stack may hold (a sane bound; a larger one is broken).
const VALUES: usize = 65_536;
/// The most records a join list grows to (C's JOIN_MAX_RECORDS: join_grow refuses a room past it).
const MAX_RECORDS: usize = 4_000_000;
/// The first room of a join list (join_grow's first room).
const FIRST_ROOM: usize = 256;

/// A keyed listener: its kind, owner and script, whether another listener has its key, the listener (C's
/// join_srcs_ctx).
#[repr(C)]
#[derive(Clone, Copy)]
struct Listener {
    /// The listener's owner (a portable key).
    owner: u64,
    /// The listener's script hash.
    script: u64,
    /// The listener's kind (join_lstn_key's).
    kind: u32,
    /// 1 when another listener has the same key.
    dup: u32,
    /// The listener.
    ctx: Address,
}
x4::plain_struct!(Listener { owner, script, kind, dup, ctx });

/// The keyed listeners on the C heap as C's JOIN_PUSH grows a list (join_grow's rooms and bound).
struct List {
    /// The block (None before the first push: C's NULL).
    block: Option<CBlock<Listener>>,
    /// The listeners held.
    n: usize,
    /// The room as join_grow counts it.
    cap: usize,
}

impl List {
    /// `x` appended; false when the list cannot grow (past MAX_RECORDS or the heap refuses).
    fn push(&mut self, x: Listener) -> bool {
        if self.n >= self.cap {
            let next = if self.cap == 0 { FIRST_ROOM } else { self.cap * 2 };
            if next > MAX_RECORDS {
                return false;
            }
            let grown = match self.block {
                None => CBlock::allocate(next),
                Some(block) => block.resize(next),
            };
            let Some(grown) = grown else {
                return false;
            };
            self.block = Some(grown);
            self.cap = next;
        }
        if let Some(block) = self.block {
            block.set_at(self.n, x);
        }
        self.n += 1;
        true
    }

    /// The block freed (C's free(c)).
    fn free(self) {
        if let Some(block) = self.block {
            block.free();
        }
    }
}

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

/// The bounds at `at` of a vector of `size`-byte entries holding at most `most`; None when unread or broken.
fn bounds(at: Address, size: usize, most: usize) -> Option<[usize; 2]> {
    let v = pair(at)?;
    let span = v[1].checked_sub(v[0])?;
    (span % size == 0 && span / size <= most).then_some(v)
}

/// A pointer-sized word at `at`; None on a read failure.
fn word(at: usize) -> Option<usize> {
    c_api::reader().read::<usize>(Address::new(at))
}

/// SRCS listeners' order: by kind, owner, then script (C's join_srcs_key_cmp).
fn key_order(a: &Listener, b: &Listener) -> Ordering {
    (a.kind, a.owner, a.script).cmp(&(b.kind, b.owner, b.script))
}

/// A source's portable ID; 0 when it is not a keyed component (C's join_srcs_portable).
pub fn portable(x: Address) -> u64 {
    if x.is_null() {
        return 0;
    }
    let runtime = c_api::reader().read::<u64>(x.offset(8)).unwrap_or(0);
    if runtime != 0 && c_api::object(runtime) == x { c_api::portable_key(runtime) } else { 0 }
}

/// A listener's keyed sources into `out`, their entries' addresses into `at` when given, at most SRCS_MAX:
/// their count; None when unreadable (C's join_srcs_of, -1).
fn sources_of(ctx: Address, out: &mut [Address], mut at: Option<&mut [usize]>) -> Option<usize> {
    let book = c_api::reader().read::<usize>(ctx.offset(SRCS_BOOK))?;
    if book == 0 {
        return Some(0);
    }
    let v = bounds(Address::new(book), SRCS_ENTRY, ENTRIES)?;
    let mut n = 0usize;
    for p in (v[0]..v[1]).step_by(SRCS_ENTRY) {
        let x = Address::new(word(p)?);
        if x == ctx || portable(x) == 0 {
            continue; // itself, or not a keyed component
        }
        if n >= SRCS_MAX as usize {
            return None;
        }
        if let Some(at) = at.as_deref_mut() {
            at[n] = p;
        }
        out[n] = x;
        n += 1;
    }
    Some(n)
}

/// An object's listener table bounds (the join's bound of ENTRIES); None without one or on a broken table.
fn table_bounds(o: Address) -> Option<[usize; 2]> {
    let table = c_api::reader().read::<usize>(o.offset(LSTN_TABLE)).filter(|t| *t != 0)?;
    bounds(Address::new(table), LSTN_ENTRY, ENTRIES)
}

/// Every new keyed listener of the recorded kinds on t's keyed objects pushed on `list`, `seen` holding every
/// listener met; false when the set or the list cannot grow.
fn collect(t: Tables, engine: *const JoinEngine, seen: &mut SrcsSet, list: &mut List) -> bool {
    let kinds = c_api::srcs_kinds.get();
    for i in 0..t.id_count() {
        let (runtime, portable) = t.id(i);
        let o = if portable != 0 { c_api::object(runtime) } else { Address::NULL };
        let Some(v) = (if o.is_null() { None } else { table_bounds(o) }) else {
            continue;
        };
        for p in (v[0]..v[1]).step_by(LSTN_ENTRY) {
            let Some(lv) = bounds(Address::new(p).offset(8), 8, VECTOR_LISTENERS) else {
                continue;
            };
            for q in (lv[0]..lv[1]).step_by(8) {
                let Some(l) = word(q).filter(|l| *l != 0) else {
                    continue;
                };
                match set_add(seen, l) {
                    None => return false,
                    Some(false) => continue,
                    Some(true) => {}
                }
                let ctx = Address::new(l);
                let (mut owner, mut script) = (0u64, 0u64);
                let kind = listener_key(engine, ctx, &mut owner, &mut script);
                if kind > 3 || (kinds >> kind) & 1 == 0 || owner == 0 {
                    continue;
                }
                if !list.push(Listener { owner, script, kind, dup: 0, ctx }) {
                    return false;
                }
            }
        }
    }
    true
}

/// Every keyed listener on a keyed source of `t`, once, sorted by key, a key twice marked dup on both; None
/// when there is none or a list cannot grow (C's join_srcs_listeners, NULL). The caller frees the list.
fn listeners(t: Tables) -> Option<List> {
    let engine = c_api::lstn_engine();
    let mut seen = SrcsSet { slot: 0, cap: 0, n: 0 };
    let mut list = List { block: None, n: 0, cap: 0 };
    let whole = collect(t, engine, &mut seen, &mut list);
    c_api::srcs_set_free(&mut seen);
    if !whole {
        list.free();
        return None;
    }
    let block = list.block?;
    let n = list.n;
    block.with_mut(|all| {
        let c = &mut all[..n];
        c.sort_unstable_by(key_order);
        for i in 1..n {
            if key_order(&c[i - 1], &c[i]).is_eq() {
                c[i - 1].dup = 1;
                c[i].dup = 1;
            }
        }
    });
    Some(list)
}

/// SRCS: each keyed script context's keyed sources in its order, a context that shares its key left out (C's
/// join_capture_srcs).
pub fn capture_srcs(t: Tables) {
    let found = listeners(t);
    c_api::srcs_capn.set(0);
    let Some(list) = found else {
        return;
    };
    let src = c_api::srcs_scratch().src;
    let Some(block) = list.block else {
        return;
    };
    for i in 0..list.n {
        let c = block.at(i);
        let ns = if c.dup != 0 { 0 } else { sources_of(c.ctx, src, None).unwrap_or(0) };
        for (k, &x) in src[..ns].iter().enumerate() {
            let r = SrcsRecord {
                owner: c.owner,
                script: c.script,
                source: portable(x),
                kind: c.kind,
                index: k as u32,
                flags: 0,
                reserved: 0,
            };
            if !t.push_srcs(&r) {
                list.free();
                return;
            }
        }
    }
    list.free();
}

/// The values a moved listener's conditions compare an event's source with: those that name `from` name `to`.
/// An AIScriptContext (kind 1) listens for its blocking action, whose values follow its handlers' and end the
/// stack, and only the running one blocks; a stack context (kind 2) listens for the handlers of all its
/// scripts. The number changed (C's join_srcs_revalue).
pub fn revalue(kind: u32, l: Address, from: Address, to: Address) -> u32 {
    let changed = || -> Option<u32> {
        let at = |p: Address| c_api::reader().read::<usize>(p).filter(|p| *p != 0).map(Address::new);
        let number = |p: Address| c_api::reader().read::<u64>(p);
        let stack = match kind {
            1 => at(l.offset(SRCS_STACK))?,
            2 => l,
            _ => return None,
        };
        let top = at(stack.offset(SRCS_TOP))?;
        if kind == 1 && top != l {
            return None;
        }
        let handlers = number(at(top.offset(SRCS_SCRIPT))?.offset(SRCS_HANDLERS))?;
        let base = number(top.offset(SRCS_BASE))?;
        let v = bounds(stack.offset(SRCS_VALUES), SRCS_VALUE, VALUES)?;
        let (old, now) =
            (number(from.offset(8)).filter(|x| *x != 0)?, number(to.offset(8)).filter(|x| *x != 0)?);
        let n = ((v[1] - v[0]) / SRCS_VALUE) as u64;
        let own = base.checked_add(handlers).filter(|x| *x <= n)?;
        let (first, end) = if kind == 1 { (own, n) } else { (0, own) };
        let mut changed = 0u32;
        for i in first..end {
            let value = Address::new(v[0] + i as usize * SRCS_VALUE);
            if c_api::reader().read::<u32>(value) == Some(SRCS_COMPONENT)
                && number(value.offset(8)) == Some(old)
            {
                changed += u32::from(c_api::poke(value.offset(8), &now.to_le_bytes()) != 0);
            }
        }
        Some(changed)
    };
    changed().unwrap_or(0)
}

/// The session's records of one context against the joiner's listener `ctx` (C's join_admit_srcs loop body).
fn admit_context(g: &[SrcsRecord], mine: Tables, ctx: Address) {
    let SrcsScratch { want, have, have_at, .. } = c_api::srcs_scratch();
    let (mut nw, mut lost) = (0usize, false);
    for r in g {
        if nw >= SRCS_MAX as usize {
            break;
        }
        let x = if r.flags & SRCS_UNMAPPED != 0 {
            Address::NULL
        } else {
            c_api::object(c_api::runtime_of(mine, r.source))
        };
        if x.is_null() {
            lost = true;
        } else {
            want[nw] = x;
            nw += 1;
        }
    }
    let Some(nh) = sources_of(ctx, have, Some(&mut have_at[..])) else {
        add(&c_api::srcs_unmapped);
        return;
    };
    if lost {
        add(&c_api::srcs_unmapped);
        return;
    }
    let (want, have) = (&want[..nw], &have[..nh]);
    let only_s: Option<usize> = want.iter().rposition(|x| !have.contains(x));
    let only_j: Option<usize> = have.iter().rposition(|x| !want.contains(x));
    let ns = want.iter().filter(|x| !have.contains(x)).count();
    let nj = have.iter().filter(|x| !want.contains(x)).count();
    if ns == 0 && nj == 0 {
        add(&c_api::srcs_equal);
        return;
    }
    let (1, 1, Some(only_s), Some(only_j)) = (ns, nj, only_s, only_j) else {
        add(&c_api::srcs_unmapped);
        return;
    };
    // the types of its entry for its own source, read before the registrations move the list
    let mut bits = [0u8; 72];
    if !c_api::reader().read_into(Address::new(have_at[only_j] + 8), &mut bits) {
        add(&c_api::srcs_unmapped);
        return;
    }
    let (to, from) = (want[only_s], have[only_j]);
    for kind in 0..SRCS_TYPES {
        if (bits[(kind >> 3) as usize] >> (kind & 7)) & 1 != 0 {
            let added = c_api::srcs_register(to, kind, ctx) as i64 as u64;
            c_api::srcs_added.set(c_api::srcs_added.get().wrapping_add(added));
        }
    }
    c_api::srcs_drop(from, ctx);
    add(&c_api::srcs_removed);
    let values = revalue(g[0].kind, ctx, from, to);
    c_api::srcs_values.set(c_api::srcs_values.get().wrapping_add(u64::from(values)));
    if values == 0 {
        add(&c_api::srcs_valueless);
    }
}

/// The SRCS admission: each session context found among the joiner's keyed listeners, moved where its sources
/// differ by one; counted missing, dup, unmapped, equal or moved (C's join_admit_srcs).
pub fn admit_srcs(s: Tables, mine: Tables) {
    let counters = [&c_api::srcs_contexts, &c_api::srcs_added, &c_api::srcs_removed, &c_api::srcs_equal];
    let rest = [&c_api::srcs_missing, &c_api::srcs_dup, &c_api::srcs_unmapped];
    let values = [&c_api::srcs_values, &c_api::srcs_valueless];
    for counter in counters.into_iter().chain(rest).chain(values) {
        counter.set(0);
    }
    let records = s.srcs();
    if c_api::srcs_on.get() == 0 || records.is_empty() {
        return;
    }
    let Some(list) = listeners(mine) else {
        return;
    };
    let Some(block) = list.block else {
        return;
    };
    let n = list.n;
    let mut i = 0usize;
    while i < records.len() {
        let g = &records[i];
        let same = |r: &&SrcsRecord| (r.kind, r.owner, r.script) == (g.kind, g.owner, g.script);
        let j = i + records[i..].iter().take_while(same).count();
        add(&c_api::srcs_contexts);
        let key = Listener { owner: g.owner, script: g.script, kind: g.kind, dup: 0, ctx: Address::NULL };
        let found = block.with(|all| all[..n].binary_search_by(|c| key_order(c, &key)).ok().map(|f| all[f]));
        match found {
            None => add(&c_api::srcs_missing),
            Some(f) if f.dup != 0 => add(&c_api::srcs_dup),
            Some(f) => admit_context(&records[i..j], mine, f.ctx),
        }
        i = j;
    }
    list.free();
}

/// Hash a listener pointer into the power-of-two table, ignoring its low four bits.
pub fn listener_hash(p: usize, capacity: u32) -> u32 {
    let product = ((p >> 4) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (product >> 32) as u32 & capacity.wrapping_sub(1)
}

/// Linear probing wraps at the mask. Only new insertions need to check for duplicates.
fn insert(slots: &mut [usize], p: usize, check_duplicate: bool) -> bool {
    let mut i = listener_hash(p, slots.len() as u32) as usize;
    while slots[i] != 0 {
        if check_duplicate && slots[i] == p {
            return false;
        }
        i = (i + 1) & (slots.len() - 1);
    }
    slots[i] = p;
    true
}

/// Rehash in slot order. Keep the previous table on capacity or allocation failure.
fn grow_set(set: &mut SrcsSet) -> Option<()> {
    let capacity = if set.cap == 0 { 65_536 } else { set.cap.wrapping_mul(2) };
    if capacity > 1 << 26 {
        return None;
    }
    let mut next = c_api::new_srcs_set(capacity, set.n)?;
    let slots = c_api::srcs_slots(&mut next);
    for &p in c_api::srcs_slots(set).iter().filter(|&&p| p != 0) {
        insert(slots, p, false);
    }
    c_api::srcs_set_free(set);
    set.slot = next.slot;
    set.cap = capacity;
    Some(())
}

/// Grow before probing even for a duplicate. None signals an allocation or capacity failure.
pub fn set_add(set: &mut SrcsSet, p: usize) -> Option<bool> {
    if set.n.wrapping_add(1).wrapping_mul(2) > set.cap {
        grow_set(set)?;
    }
    let fresh = insert(c_api::srcs_slots(set), p, true);
    if fresh {
        set.n = set.n.wrapping_add(1);
    }
    Some(fresh)
}
