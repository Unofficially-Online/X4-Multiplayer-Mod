//! The join's savers of the gate's body clock notes and of the events posted deferred at T
//! (session/join/join_world/capture/deferred_events.h, BCLK and DEFR). BCLK: the body clock answers questions
//! about a person's running animation from a note made when it was played; the joiner's load plays every
//! animation anew, so the saver records every note with its slot and the admission replaces the joiner's table
//! with them. DEFR: work off the main thread posts its events onto a pending list the next frame's drain moves;
//! the save keeps none of it, so a transport drone's arrival and return were lost on the joiner and a trade the
//! session completed began anew. The saver records the posts of those two classes in list order, a trade by its
//! three parties; the admission finds the joiner's one trade of those parties and posts each event through the
//! same call. Kept C, reached by import: the switches and every counter (the JOIN status row, the Lua switches and
//! the tests read them by name), the body clock's table (determinism/random/move_rng), the test list, registry
//! and vtables, the post and the event allocation (function pointers the tests replace), join_object, join_key.
use x4::Address;
use x4::c::*;
use x4::crt::CBlock;
use x4::image::IMAGE_SPAN;

use super::c_api::{self, Tables};
use super::records::{BclkEntry, BclkRecord, DefrRecord};
use super::x4_needs::*;

/// A note the clock took from X4's answers: its slot word's mark (C's JOIN_BCLK_OBSERVED).
pub const BCLK_OBSERVED: u32 = 0x8000_0000;
/// The most posts recorded (C's JOIN_DEFR_MAX; the join's bound).
pub const DEFR_MAX: u32 = 4096;
/// The most trades of the joiner's registry read (C's JOIN_DEFR_TRADES_MAX; the join's bound).
pub const DEFR_TRADES_MAX: usize = 262_144;
/// A trade arrival record (C's JOIN_DEFR_TRADE).
pub const DEFR_TRADE: u32 = 1;
/// A unit return record (C's JOIN_DEFR_UNIT).
pub const DEFR_UNIT: u32 = 2;
/// The most records a join list grows to (C's JOIN_MAX_RECORDS: join_grow refuses a room past it).
const MAX_RECORDS: usize = 4_000_000;
/// The first room of a join list (join_grow's first room).
const FIRST_ROOM: usize = 256;

/// One trade of the joiner's registry: its ID and its three parties (C's join_defr_trade_rec).
#[repr(C)]
#[derive(Clone, Copy)]
struct Trade {
    /// The trade's ID.
    id: u64,
    /// Seller, buyer and partner (runtime IDs, 0 without one).
    parties: [u64; 3],
}
x4::plain_struct!(Trade { id, parties });

/// The joiner's trades on the C heap as C's JOIN_PUSH grows a list (join_grow's rooms and bound).
struct Trades {
    /// The block (None before the first push: C's NULL).
    block: Option<CBlock<Trade>>,
    /// The trades held.
    n: usize,
    /// The room as join_grow counts it.
    cap: usize,
}

impl Trades {
    /// `x` appended; false when the list cannot grow (past MAX_RECORDS or the heap refuses).
    fn push(&mut self, x: Trade) -> bool {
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

    /// The ID of the one trade of these parties; None when none or several have them.
    fn only(&self, parties: [u64; 3]) -> Option<u64> {
        let block = self.block?;
        let (mut id, mut n) = (0u64, 0u32);
        block.with(|all| {
            for t in all[..self.n].iter().filter(|t| t.parties == parties) {
                id = t.id;
                n += 1;
            }
        });
        (n == 1).then_some(id)
    }

    /// The block freed (C's free(join_defr_trades)).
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

/// `counter` one higher.
fn add32(counter: &CVar<u32>) {
    counter.set(counter.get().wrapping_add(1));
}

/// The slot word's observed mark when `observed`.
fn mark(observed: bool) -> u32 {
    if observed { BCLK_OBSERVED } else { 0 }
}

/// BCLK: every used note of the body clock with an ID, by slot, the observed mark in its slot word (C's
/// join_capture_bclk).
pub fn capture_bclk(t: Tables) {
    let mut cap = 0u32;
    for (i, e) in c_api::bclk_entries().iter().enumerate() {
        if e.used == 0 || e.id == 0 {
            continue;
        }
        let r = BclkRecord {
            id: e.id,
            over_tick: e.over_tick,
            motion: e.motion,
            slot: i as u32 | mark(e.observed != 0),
            start: e.start.to_bits(),
            whole: e.whole.to_bits(),
        };
        if !t.push_bclk(&mut cap, &r) {
            return;
        }
    }
}

/// The BCLK admission: the joiner's notes counted and replaced by the session's, each in its slot (C's
/// join_admit_bclk; the package's shape check keeps every slot below the table's end, each once).
pub fn admit_bclk(s: Tables) {
    c_api::bclk_written.set(0);
    c_api::bclk_own.set(0);
    if c_api::bclk_on.get() == 0 {
        return;
    }
    let entries = c_api::bclk_entries();
    c_api::bclk_own.set(entries.iter().filter(|e| e.used != 0).count() as u64);
    entries.fill(BclkEntry::ZERO);
    for r in s.bclk() {
        let observed = r.slot & BCLK_OBSERVED != 0;
        entries[(r.slot & !BCLK_OBSERVED) as usize] = BclkEntry {
            id: r.id,
            over_tick: r.over_tick,
            motion: r.motion,
            used: 1,
            start: f64::from_bits(r.start),
            whole: f64::from_bits(r.whole),
            observed: u32::from(observed),
            carried: 1,
            seen: if observed { f64::INFINITY } else { 0.0 },
        };
        add(&c_api::bclk_written);
    }
    c_api::bclk_carried_left.set(i32::from(!s.bclk().is_empty()));
}

/// DEFR's vtable `k`: 0 the drone's arrival, 1 its return, 2 the trade; a test's when set (C's join_defr_vt).
fn defr_vt(k: u32) -> usize {
    const RVAS: [u32; 3] = [DEFR_ARRIVED_VTABLE, DEFR_RETURN_VTABLE, DEFR_TRADE_VTABLE];
    match c_api::defr_vt_test(k) {
        0 => c_api::image_at(u64::from(RVAS[k as usize])),
        test => test,
    }
}

/// A pointer-sized word at `at`; None on a read failure.
fn word(at: Address) -> Option<usize> {
    c_api::reader().read::<usize>(at)
}

/// X4's object registry (a test's when set); None when unread (C's join_defr_registry).
fn registry() -> Option<Address> {
    match c_api::defr_registry_test() {
        0 => word(Address::new(c_api::image_at(u64::from(DEFR_REGISTRY))))
            .filter(|m| *m != 0)
            .map(Address::new),
        test => Some(Address::new(test)),
    }
}

/// Bank `b` of the registry; None when unread or empty.
fn bank(reg: Address, b: usize) -> Option<Address> {
    word(reg.offset(REGISTRY_BANKS + 8 * b)).filter(|x| *x != 0).map(Address::new)
}

/// A slot's object in a bank of the registry; None when the slot is not occupied (C's join_defr_slot).
fn slot(bank: Address, slot: u32) -> Option<Address> {
    let g = bank.offset((slot / 3) as usize * BANK_GROUP);
    let part = slot % 3;
    let flags = c_api::reader().read::<u32>(g.offset(BANK_GROUP_FLAGS))?;
    if (flags >> (16 + part * 4)) & 1 == 0 {
        return None;
    }
    word(g.offset(part as usize * 8)).map(Address::new)
}

/// A trade object's ID when `o` is a trade; None otherwise or when unread.
fn trade_id(o: Address) -> Option<u64> {
    if o.is_null() || word(o)? != defr_vt(2) {
        return None;
    }
    c_api::reader().read::<u64>(o.offset(TRADE_ID))
}

/// A trade object's three parties; None when unread.
fn parties_of(o: Address) -> Option<[u64; 3]> {
    let mut bytes = [0u8; 24];
    if !c_api::reader().read_into(o.offset(TRADE_PARTIES), &mut bytes) {
        return None;
    }
    let party = |k: usize| u64::from_le_bytes(bytes[8 * k..8 * k + 8].try_into().unwrap_or([0; 8]));
    Some([party(0), party(1), party(2)])
}

/// A trade object's ID and parties when `o` is a trade; None otherwise or when unread.
fn trade_of(o: Address) -> Option<Trade> {
    let id = trade_id(o)?;
    Some(Trade { id, parties: parties_of(o)? })
}

/// A trade's parties by its ID; None unless the ID's slot holds a trade of that ID (C's join_defr_trade).
fn trade_parties(id: u64) -> Option<[u64; 3]> {
    let low = id & TRADE_ID_LOW;
    let reg = registry()?;
    if low == 0 || ((low - 1) >> TRADE_BANK_SHIFT) >= REGISTRY_BANK_COUNT as u64 {
        return None;
    }
    let bank = bank(reg, ((low - 1) >> TRADE_BANK_SHIFT) as usize)?;
    let o = slot(bank, ((low - 1) & TRADE_SLOT_MASK) as u32)?;
    if trade_id(o)? != id {
        return None;
    }
    parties_of(o)
}

/// The joiner's trades (ID and parties) from every bank of the registry, at most DEFR_TRADES_MAX (C's
/// join_defr_trades_build).
fn trades_build() -> Trades {
    let mut trades = Trades { block: None, n: 0, cap: 0 };
    let Some(reg) = registry() else {
        return trades;
    };
    for b in 0..REGISTRY_BANK_COUNT {
        let Some(bank) = bank(reg, b) else {
            continue;
        };
        for s in 0..BANK_SLOTS {
            let Some(t) = slot(bank, s).and_then(trade_of) else {
                continue;
            };
            if trades.n >= DEFR_TRADES_MAX || !trades.push(t) {
                return trades;
            }
        }
    }
    trades
}

/// One drone arrival's trade fields into `r`: false when unread or its trade or parties are not keyed.
fn arrival(ev: Address, r: &mut DefrRecord) -> bool {
    let read = c_api::reader();
    let Some(trade) = read.read::<u64>(ev.offset(EVENT_TRADE)) else {
        return false;
    };
    let Some(amount) = read.read::<u32>(ev.offset(EVENT_AMOUNT)) else {
        return false;
    };
    let Some(stamp) = read.read::<u64>(ev.offset(EVENT_STAMP)) else {
        return false;
    };
    r.amount = amount;
    r.stamp = stamp;
    let Some(parties) = trade_parties(trade) else {
        return false;
    };
    let mut keyed = true;
    let mut keys = [0u64; 3];
    for (key, &party) in keys.iter_mut().zip(parties.iter()) {
        if party != 0 {
            *key = c_api::portable_key(party);
            keyed &= *key != 0;
        }
    }
    [r.seller, r.buyer, r.partner] = keys;
    keyed && (r.seller != 0 || r.buyer != 0)
}

/// One post of a drone's arrival or return as a record; None when its keys are not all keyed (counted unkeyed).
fn post_record(i: u32, id: u64, time: u64, ev: Address, vt: usize) -> Option<DefrRecord> {
    let portable = if id != 0 { c_api::portable_key(id) } else { 0 };
    let mut r = DefrRecord {
        portable,
        cls: 0,
        index: i,
        time,
        stamp: 0,
        word: 0,
        seller: 0,
        buyer: 0,
        partner: 0,
        amount: 0,
        flags: 0,
    };
    let keyed = if vt == defr_vt(0) {
        r.cls = DEFR_ARRIVED_VTABLE;
        r.flags = DEFR_TRADE;
        arrival(ev, &mut r)
    } else {
        r.cls = DEFR_RETURN_VTABLE;
        r.flags = DEFR_UNIT;
        let unit = c_api::reader().read::<u64>(ev.offset(EVENT_WORD));
        r.word = unit.unwrap_or(0);
        unit.is_some()
    };
    (keyed && portable != 0).then_some(r)
}

/// A list node's type, ID, event and time; None on a read failure.
fn node_fields(node: Address) -> Option<(u32, u64, Address, u64)> {
    let read = c_api::reader();
    let kind = read.read::<u32>(node.offset(NODE_TYPE))?;
    let id = read.read::<u64>(node.offset(NODE_ID))?;
    let ev = Address::new(read.read::<usize>(node.offset(NODE_EVENT))?);
    let time = read.read::<u64>(node.offset(NODE_TIME))?;
    Some((kind, id, ev, time))
}

/// The first class other than the two seen: its RVA when inside the image, else 1.
fn other_class(vt: usize) -> u32 {
    let base = c_api::image_at(0);
    match vt.checked_sub(base) {
        Some(rva) if rva < IMAGE_SPAN as usize => rva as u32,
        _ => 1,
    }
}

/// The deferred list's header (the test's when set).
fn defr_list() -> Address {
    match c_api::defr_list_test() {
        0 => Address::new(c_api::image_at(u64::from(DEFR_LIST))),
        test => Address::new(test),
    }
}

/// DEFR: the deferred list's posts of a drone's arrival or return in list order, the others and the unkeyed
/// counted (C's join_capture_defr).
pub fn capture_defr(t: Tables) {
    let list = defr_list();
    c_api::defr_cap_other.set(0);
    c_api::defr_cap_unkeyed.set(0);
    c_api::defr_cap_class.set(0);
    let Some(head) = word(list).filter(|h| *h != 0).map(Address::new) else {
        return;
    };
    let Some(count) = c_api::reader().read::<u64>(list.offset(LIST_COUNT)).filter(|c| *c != 0) else {
        return;
    };
    let Some(mut node) = word(head).map(Address::new) else {
        return;
    };
    let mut cap = 0u32;
    let mut i = 0u32;
    while u64::from(i) < count && i < DEFR_MAX && !node.is_null() && node != head {
        let Some((kind, id, ev, time)) = node_fields(node) else {
            break;
        };
        let vt = if kind != NODE_EVENT_KIND || ev.is_null() { None } else { word(ev) };
        match vt {
            None => add32(&c_api::defr_cap_other),
            Some(vt) if vt != defr_vt(0) && vt != defr_vt(1) => {
                add32(&c_api::defr_cap_other);
                if c_api::defr_cap_class.get() == 0 {
                    c_api::defr_cap_class.set(other_class(vt));
                }
            }
            Some(vt) => match post_record(i, id, time, ev, vt) {
                None => add32(&c_api::defr_cap_unkeyed),
                Some(r) => {
                    if t.defr_count() >= DEFR_MAX || !t.push_defr(&mut cap, &r) {
                        return;
                    }
                }
            },
        }
        let Some(next) = word(node) else {
            break;
        };
        node = Address::new(next);
        i += 1;
    }
}

/// The session's trade parties as the joiner's runtime IDs; None when one is not on the joiner.
fn joiner_parties(r: &DefrRecord, mine: Tables) -> Option<[u64; 3]> {
    let mut want = [0u64; 3];
    let mut mapped = true;
    for (w, key) in want.iter_mut().zip([r.seller, r.buyer, r.partner]) {
        *w = if key != 0 { c_api::runtime_of(mine, key) } else { 0 };
        mapped &= *w != 0 || key == 0;
    }
    mapped.then_some(want)
}

/// The event's bytes for a record (the trade's ID for an arrival) and their count.
fn event_bytes(r: &DefrRecord, id: u64) -> ([u8; EVENT_TRADE_SIZE], usize) {
    let trade = r.flags & DEFR_TRADE != 0;
    let mut ev = [0u8; EVENT_TRADE_SIZE];
    let vt = defr_vt(if trade { 0 } else { 1 });
    ev[..8].copy_from_slice(&vt.to_le_bytes());
    if trade {
        ev[EVENT_TRADE..EVENT_TRADE + 8].copy_from_slice(&id.to_le_bytes());
        ev[EVENT_AMOUNT..EVENT_AMOUNT + 4].copy_from_slice(&r.amount.to_le_bytes());
        ev[EVENT_STAMP..EVENT_STAMP + 8].copy_from_slice(&r.stamp.to_le_bytes());
        (ev, EVENT_TRADE_SIZE)
    } else {
        ev[EVENT_WORD..EVENT_WORD + 8].copy_from_slice(&r.word.to_le_bytes());
        (ev, EVENT_UNIT_SIZE)
    }
}

/// The DEFR admission: each post made anew on the joiner through X4's call, a trade's by the joiner's one trade
/// of the same parties; counted posted, unmatched, missing or not allocated (C's join_admit_defr).
pub fn admit_defr(s: Tables, mine: Tables) {
    for counter in [&c_api::defr_posted, &c_api::defr_unmatched, &c_api::defr_missing, &c_api::defr_alloc] {
        counter.set(0);
    }
    let records = s.defr();
    if c_api::defr_on.get() == 0 || records.is_empty() {
        return;
    }
    let mut trades: Option<Trades> = None;
    for r in records {
        let o = c_api::object(c_api::runtime_of(mine, r.portable));
        if o.is_null() {
            add(&c_api::defr_missing);
            continue;
        }
        let mut id = 0u64;
        if r.flags & DEFR_TRADE != 0 {
            let Some(want) = joiner_parties(r, mine) else {
                add(&c_api::defr_missing);
                continue;
            };
            let Some(only) = trades.get_or_insert_with(trades_build).only(want) else {
                add(&c_api::defr_unmatched);
                continue;
            };
            id = only;
        }
        let (bytes, size) = event_bytes(r, id);
        let ev = c_api::flight_alloc(size);
        if ev.is_null() {
            add(&c_api::defr_alloc);
            continue;
        }
        ev.write_bytes(&bytes[..size]);
        c_api::defr_post(o, ev, f64::from_bits(r.time));
        add(&c_api::defr_posted);
    }
    if let Some(trades) = trades {
        trades.free();
    }
}
