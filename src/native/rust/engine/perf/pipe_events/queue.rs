//! One queue per scope: a participant of the open section or a lane helper. An entry is written by its scope only
//! and read by the main thread after the scope has ended.
use core::ops::Range;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::tls::ThreadLocal;
use x4::{Address, Row};

use crate::determinism::creation::runtime_ids::usage;

/// Threads that may take work of one section.
pub(super) const PARTICIPANTS: usize = 13;
/// Participants, then the lanes.
pub(super) const SLOTS: usize = PARTICIPANTS + 3;
/// Entries per participant between two applies (game e2: one walk of the 186-ship battle made more than 4,096).
const PER: usize = 16384;
/// Entries per lane: the UI asks for its listeners in one go (game c2n-1-01: 27,304 in one move). `ORDER` has 16 bits
/// for a position.
const PER_LANE: usize = 65536;

/// What was asked. The numbers are part of the digest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(super) enum Kind {
    /// PostEvent (source, event, time, immediate).
    Post = 1,
    /// CancelPendingEvents (source, type, minimum time).
    Cancel = 2,
    /// PostEventDeferred (source, event, time).
    Defer = 3,
    /// The deferred cancel (source, type).
    DeferCancel = 4,
    /// A listener appended to a type's list (source, listener, type).
    Add = 5,
    /// A listener off one type's list.
    Remove = 6,
    /// A listener off all lists of a source.
    Drop = 7,
    /// A script listener (source, listener, type).
    ScriptAdd = 8,
    /// A listener off every source.
    Unregister = 9,
    /// A component leaves the schedule.
    Unlink = 10,
    /// A component's last reference is gone (the interface pointer X4 passes).
    Release = 11,
}

impl Kind {
    /// The kind of a stored number.
    pub(super) fn of(value: u32) -> Option<Self> {
        Some(match value {
            1 => Self::Post,
            2 => Self::Cancel,
            3 => Self::Defer,
            4 => Self::DeferCancel,
            5 => Self::Add,
            6 => Self::Remove,
            7 => Self::Drop,
            8 => Self::ScriptAdd,
            9 => Self::Unregister,
            10 => Self::Unlink,
            11 => Self::Release,
            _ => return None,
        })
    }
}

/// One call by value.
#[derive(Clone, Copy, Debug)]
pub(super) struct Call {
    /// What.
    pub kind: Kind,
    /// The event type (a post's own type; a cancellation's or a listener's).
    pub event_type: u32,
    /// A post's immediate flag.
    pub immediate: bool,
    /// The source (Unregister: the listener; Release: the component's interface pointer).
    pub source: usize,
    /// Its runtime ID when recorded.
    pub id: u64,
    /// The event, or the listener.
    pub other: usize,
    /// The listener's runtime ID (0 for an event).
    pub other_id: u64,
    /// The time, or a cancellation's minimum time.
    pub time: f64,
}

/// A component's runtime ID behind its last-release interface (0x38 into the component, the ID at 8).
const RELEASE_TO_ID: usize = 0x30;
/// The runtime ID word of a source or listener.
const ID: usize = 8;

/// The runtime ID of a source or listener X4 has just handed us (live: a plain read).
fn id_of(object: usize) -> u64 {
    if object == 0 { 0 } else { Address::new(object).offset(ID).load_plain::<u64>() }
}

impl Call {
    /// A call on `source`, its ID read now.
    pub(super) fn new(kind: Kind, source: usize, event_type: u32) -> Self {
        let id = match kind {
            Kind::Release => released_id(source),
            _ => id_of(source),
        };
        Self { kind, event_type, immediate: false, source, id, other: 0, other_id: 0, time: 0.0 }
    }

    /// With an event and its time.
    pub(super) fn event(self, event: usize, time: f64, immediate: bool) -> Self {
        Self { other: event, time, immediate, ..self }
    }

    /// With a listener, its ID read now.
    pub(super) fn listener(self, listener: usize) -> Self {
        Self { other: listener, other_id: id_of(listener), ..self }
    }
}

/// The ID of a component whose last release X4 announces with `interface`; 0 once X4 has taken it back.
pub(super) fn released_id(interface: usize) -> u64 {
    interface.checked_sub(RELEASE_TO_ID).and_then(|at| Address::new(at).read::<u64>()).unwrap_or(0)
}

/// A stored call.
struct Entry {
    /// (item + 1) << 32 | sequence: the merge key.
    key: AtomicU64,
    /// kind | immediate << 8 | event type << 32.
    meta: AtomicU64,
    /// `Call::source`.
    source: AtomicUsize,
    /// `Call::id`.
    id: AtomicU64,
    /// `Call::other`.
    other: AtomicUsize,
    /// `Call::other_id`.
    other_id: AtomicU64,
    /// `Call::time`, its bits.
    time: AtomicU64,
}

impl Entry {
    /// An empty entry.
    const fn new() -> Self {
        Self {
            key: AtomicU64::new(0),
            meta: AtomicU64::new(0),
            source: AtomicUsize::new(0),
            id: AtomicU64::new(0),
            other: AtomicUsize::new(0),
            other_id: AtomicU64::new(0),
            time: AtomicU64::new(0),
        }
    }
}

/// The meta word of a call.
fn meta_of(call: &Call) -> u64 {
    call.kind as u64 | (u64::from(call.immediate) << 8) | (u64::from(call.event_type) << 32)
}

/// The participants' queues.
static QUEUES: [[Entry; PER]; PARTICIPANTS] = [const { [const { Entry::new() }; PER] }; PARTICIPANTS];
/// The lanes' queues.
static LANE_QUEUES: [[Entry; PER_LANE]; SLOTS - PARTICIPANTS] =
    [const { [const { Entry::new() }; PER_LANE] }; SLOTS - PARTICIPANTS];
/// Entries in each.
static LEN: [AtomicUsize; SLOTS] = [const { AtomicUsize::new(0) }; SLOTS];
/// Each scope's item + 1 (0: before its first item).
static ITEM: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
/// The next sequence number inside that item.
static SEQUENCE: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
/// The merged order: slot << 16 | position.
static ORDER: [AtomicU32; ENTRIES] = [const { AtomicU32::new(0) }; ENTRIES];
/// The entries of all queues.
const ENTRIES: usize = PARTICIPANTS * PER + (SLOTS - PARTICIPANTS) * PER_LANE;
/// The thread that holds each participant slot.
static HELD: [AtomicU32; PARTICIPANTS] = [const { AtomicU32::new(0) }; PARTICIPANTS];
/// This thread's slot + 1; 0 outside every scope.
static MINE: ThreadLocal<u32> = ThreadLocal::new(0);

/// Calls recorded, by kind.
static CALLS: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];
/// Of them on lanes.
static LANES: AtomicU64 = AtomicU64::new(0);
/// Of them in items off the main thread's slot (participants other than the first claimed).
static WORKERS: AtomicU64 = AtomicU64::new(0);
/// Calls that found their queue full: they ran at once, under the lock (must stay 0).
static FULL: AtomicU64 = AtomicU64::new(0);
/// Threads that found no free participant slot (must stay 0).
static NO_SLOT: AtomicU64 = AtomicU64::new(0);
/// A thread took a smaller item after a larger one (must stay 0: the merge needs rising items).
static FALLING: AtomicU64 = AtomicU64::new(0);
/// One of the three happened to a participant: from there on the threads' order decided something.
static STRAYED: AtomicBool = AtomicBool::new(false);
/// Sections merged.
static SECTIONS: AtomicU64 = AtomicU64::new(0);
/// Most entries in one merge.
static MOST: AtomicU64 = AtomicU64::new(0);

/// FNV-1a 64 offset basis.
const SEED: u64 = 0xcbf2_9ce4_8422_2325;
/// The running digest of all merged sections.
static DIGEST: AtomicU64 = AtomicU64::new(SEED);
/// The same without calls on a client's own objects: what two clients in one world must share.
static SHARED: AtomicU64 = AtomicU64::new(SEED);
/// Event types counted for `tell_types`.
const TYPES: usize = 1024;
/// Merged calls by kind (Post to DeferCancel) and event type, with `X4MP_PIPE_EVENTS_ASSERT=1`.
static BY_TYPE: [[AtomicU32; TYPES]; 4] = [const { [const { AtomicU32::new(0) }; TYPES] }; 4];
/// The sections after which the digest is kept.
const KEPT_AT: [u64; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048, 3072, 4096, 6144, 8192];
/// The shared digest at each of them.
static KEPT: [AtomicU64; KEPT_AT.len()] = [const { AtomicU64::new(0) }; KEPT_AT.len()];

/// This thread's slot.
pub(super) fn mine() -> Option<usize> {
    (MINE.get() as usize).checked_sub(1)
}

/// The entries in this thread's queue; 0 outside every scope.
pub(super) fn waiting() -> usize {
    mine().map_or(0, |slot| LEN[slot].load(Relaxed))
}

/// This thread writes into `slot` from now on.
pub(super) fn enter(slot: usize) {
    MINE.set(slot as u32 + 1);
}

/// This thread leaves its scope.
pub(super) fn leave() {
    MINE.set(0);
}

/// A participant slot for `thread`.
pub(super) fn claim(thread: u32) -> Option<usize> {
    let slot = HELD.iter().position(|held| held.compare_exchange(0, thread, Acquire, Relaxed).is_ok());
    if slot.is_none() {
        NO_SLOT.fetch_add(1, Relaxed);
        STRAYED.store(true, Relaxed);
    }
    slot
}

/// A call of a section ran at once, or out of the walk's order: how the ships fell on the threads decided its place,
/// and that differs between PCs.
pub(super) fn strayed() -> bool {
    STRAYED.load(Relaxed)
}

/// A new session.
pub(super) fn forget_strayed() {
    STRAYED.store(false, Relaxed);
}

/// The slot is free again; its queue stays until the merge (a later claim goes on behind it).
pub(super) fn release(slot: usize) {
    if let Some(held) = HELD.get(slot) {
        held.store(0, Release);
    }
}

/// Main thread: the participants' queues are empty and before their first item.
pub(super) fn open_section() {
    clear(0..PARTICIPANTS);
}

/// The caller starts item `index`.
pub(super) fn item(index: usize) {
    if let Some(slot) = mine() {
        let next = (index as u32).wrapping_add(1);
        if ITEM[slot].swap(next, Relaxed) > next {
            FALLING.fetch_add(1, Relaxed);
            STRAYED.store(true, Relaxed);
        }
        SEQUENCE[slot].store(0, Relaxed);
    }
}

/// The entries of `slot`, used or not.
fn entries(slot: usize) -> &'static [Entry] {
    slot.checked_sub(PARTICIPANTS).map_or_else(|| &QUEUES[slot][..], |lane| &LANE_QUEUES[lane][..])
}

/// Write `call` into `slot`; false when it is full.
pub(super) fn record(slot: usize, call: &Call) -> bool {
    let at = LEN[slot].load(Relaxed);
    let Some(entry) = entries(slot).get(at) else {
        FULL.fetch_add(1, Relaxed);
        STRAYED.fetch_or(slot < PARTICIPANTS, Relaxed); // a lane's calls are the UI's own
        return false;
    };
    let sequence = SEQUENCE[slot].fetch_add(1, Relaxed);
    entry.key.store((u64::from(ITEM[slot].load(Relaxed)) << 32) | u64::from(sequence), Relaxed);
    entry.meta.store(meta_of(call), Relaxed);
    entry.source.store(call.source, Relaxed);
    entry.id.store(call.id, Relaxed);
    entry.other.store(call.other, Relaxed);
    entry.other_id.store(call.other_id, Relaxed);
    entry.time.store(call.time.to_bits(), Relaxed);
    LEN[slot].store(at + 1, Release);
    CALLS[call.kind as usize].fetch_add(1, Relaxed);
    if slot >= PARTICIPANTS {
        LANES.fetch_add(1, Relaxed);
    } else if slot != 0 {
        WORKERS.fetch_add(1, Relaxed);
    }
    true
}

/// Merge the queues of `slots` by key into ORDER; the number of entries. Each queue is in key order already. `is_common`: it
/// goes into the digest.
pub(super) fn merge(slots: Range<usize>, is_common: bool) -> usize {
    let mut at = [0usize; SLOTS];
    let lens: [usize; SLOTS] = core::array::from_fn(|slot| LEN[slot].load(Acquire).min(entries(slot).len()));
    let mut count = 0;
    loop {
        let mut best: Option<(u64, usize)> = None;
        for slot in slots.clone() {
            if at[slot] < lens[slot] {
                let key = entries(slot)[at[slot]].key.load(Relaxed);
                if best.is_none_or(|(least, _)| key < least) {
                    best = Some((key, slot));
                }
            }
        }
        let Some((_, slot)) = best else { break };
        ORDER[count].store(((slot as u32) << 16) | at[slot] as u32, Relaxed);
        at[slot] += 1;
        count += 1;
    }
    MOST.fetch_max(count as u64, Relaxed);
    if is_common {
        keep_digest(SECTIONS.fetch_add(1, Relaxed) + 1, count);
    }
    count
}

/// The stored entry at merged place `i`.
fn entry(i: usize) -> &'static Entry {
    let place = ORDER[i].load(Relaxed);
    &entries((place >> 16) as usize)[(place & 0xffff) as usize]
}

/// The call at merged place `i`.
pub(super) fn call(i: usize) -> Option<Call> {
    let entry = entry(i);
    let meta = entry.meta.load(Relaxed);
    Some(Call {
        kind: Kind::of((meta & 0xff) as u32)?,
        event_type: (meta >> 32) as u32,
        immediate: (meta >> 8) & 1 != 0,
        source: entry.source.load(Relaxed),
        id: entry.id.load(Relaxed),
        other: entry.other.load(Relaxed),
        other_id: entry.other_id.load(Relaxed),
        time: f64::from_bits(entry.time.load(Relaxed)),
    })
}

/// The queues of `slots` are empty.
pub(super) fn clear(slots: Range<usize>) {
    for slot in slots {
        LEN[slot].store(0, Relaxed);
        ITEM[slot].store(0, Relaxed);
        SEQUENCE[slot].store(0, Relaxed);
    }
}

/// FNV-1a over the little-endian bytes of `words`, continuing from `hash`.
fn mix(mut hash: u64, words: [u64; 5]) -> u64 {
    for word in words {
        for byte in word.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// The ID is of an object only this client has: effects of its picture, its UI (game e4: all that differed between
/// two clients in one world were effects fading out and ending).
fn own(id: u64) -> bool {
    id as u32 > usage::LIMIT
}

/// Fold a merged section into the running digest (keys, kinds, types, IDs and times; no pointers).
fn keep_digest(section: u64, count: usize) {
    let mut hash = DIGEST.load(Relaxed);
    let mut shared = SHARED.load(Relaxed);
    let counting = super::asserting();
    for i in 0..count {
        let e = entry(i);
        let meta = e.meta.load(Relaxed);
        let (kind, event_type) = ((meta & 0xff) as usize, (meta >> 32) as u32);
        let (id, other_id) = (e.id.load(Relaxed), e.other_id.load(Relaxed));
        // The place in the item shifts with a client's own calls: left out here, the order stays in the chain.
        if !own(id) && !own(other_id) {
            let words = [meta, id, other_id, e.time.load(Relaxed), e.key.load(Relaxed) >> 32];
            shared = mix(shared, words);
        }
        if counting && let Some(types) = BY_TYPE.get(kind.wrapping_sub(1)) {
            types[(event_type as usize).min(TYPES - 1)].fetch_add(1, Relaxed);
        }
        let words = [
            e.key.load(Relaxed),
            e.meta.load(Relaxed),
            e.id.load(Relaxed),
            e.other_id.load(Relaxed),
            e.time.load(Relaxed),
        ];
        hash = mix(hash, words);
    }
    DIGEST.store(hash, Relaxed);
    SHARED.store(shared, Relaxed);
    if let Some(at) = KEPT_AT.iter().position(|&n| n == section) {
        KEPT[at].store(shared, Relaxed);
        if counting && section >= 256 {
            tell_types(section);
        }
    }
    if counting && count != 0 && TOLD.fetch_add(count as u64, Relaxed) < TELL {
        tell(section, count);
    }
}

/// Entries written out with `X4MP_PIPE_EVENTS_ASSERT=1`, from the first section on, to compare two clients: some
/// 80 steps of X4's whole walk, a whole game of a batch of ship moves (game fb1: 5,885 in 6,687 sections).
const TELL: u64 = 12_000;
/// Entries of the sections so far.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Entries in one line.
const IN_LINE: usize = 6;

/// The calls so far by kind and event type (kind:type=count).
fn tell_types(section: u64) {
    let all = BY_TYPE.iter().enumerate().flat_map(|(kind, types)| {
        types.iter().enumerate().map(move |(event_type, n)| (kind + 1, event_type, n.load(Relaxed)))
    });
    let mut present = all.filter(|&(_, _, n)| n != 0).peekable();
    while present.peek().is_some() {
        let mut buffer = [0u8; 768];
        let mut row = Row::begin(&mut buffer);
        row.append_text("[X4LAN] NATIVE_GATE PIPE_EV_TYPES n=").append_u64(section);
        for (kind, event_type, n) in present.by_ref().take(30) {
            row.append_text(" ").append_u64(kind as u64);
            row.append_text(":").append_hex(event_type as u32);
            row.append_text("=").append_uint(n);
        }
        row.append_text("\r\n");
        let length = row.len();
        if length < buffer.len() {
            crate::diagnostics::crash_note::note_aside::write(&buffer[..length]);
        }
    }
}

/// The entries of a merged section: place, item, kind, type, source, listener, time.
fn tell(section: u64, count: usize) {
    for first in (0..count).step_by(IN_LINE) {
        let mut buffer = [0u8; 768];
        let mut row = Row::begin(&mut buffer);
        row.append_text("[X4LAN] NATIVE_GATE PIPE_EV_SECTION n=").append_u64(section);
        for i in first..(first + IN_LINE).min(count) {
            let Some(call) = call(i) else { continue };
            row.append_text(" ").append_u64(i as u64);
            row.append_text(":").append_u64(entry(i).key.load(Relaxed) >> 32);
            row.append_text(":").append_uint(call.kind as u32);
            row.append_text(":").append_hex(call.event_type);
            row.append_text(":").append_hex_u64(call.id);
            row.append_text(":").append_hex_u64(call.other_id);
            row.append_text(":").append_fixed(call.time, 3);
        }
        row.append_text("\r\n");
        let length = row.len();
        if length < buffer.len() {
            crate::diagnostics::crash_note::note_aside::write(&buffer[..length]);
        }
    }
}

/// The running digest two clients in one world share.
pub(super) fn digest() -> u64 {
    SHARED.load(Relaxed)
}

/// Counters.
pub(super) fn fields(row: &mut Row<'_>) {
    const NAMES: [(Kind, &str); 11] = [
        (Kind::Post, "pev_post"),
        (Kind::Cancel, "pev_cancel"),
        (Kind::Defer, "pev_defer"),
        (Kind::DeferCancel, "pev_defer_cancel"),
        (Kind::Add, "pev_add"),
        (Kind::Remove, "pev_remove"),
        (Kind::Drop, "pev_drop"),
        (Kind::ScriptAdd, "pev_script_add"),
        (Kind::Unregister, "pev_unregister"),
        (Kind::Unlink, "pev_unlink"),
        (Kind::Release, "pev_release"),
    ];
    for (kind, name) in NAMES {
        let n = CALLS[kind as usize].load(Relaxed);
        if n != 0 || kind == Kind::Post {
            row.u64(name, n);
        }
    }
    row.u64("pev_on_lanes", LANES.load(Relaxed));
    row.u64("pev_on_workers", WORKERS.load(Relaxed));
    row.u64("pev_sections", SECTIONS.load(Relaxed));
    row.u64("pev_most", MOST.load(Relaxed));
    row.u64("pev_full", FULL.load(Relaxed));
    row.u64("pev_no_slot", NO_SLOT.load(Relaxed));
    row.u64("pev_falling", FALLING.load(Relaxed));
    row.key("pev_dg");
    for (i, kept) in KEPT.iter().enumerate() {
        let hash = kept.load(Relaxed);
        if hash == 0 {
            break;
        }
        row.append_text(if i != 0 { "," } else { "" });
        row.append_hex_digits(((hash >> 32) ^ (hash & 0xffff_ffff)) as u32, 8);
    }
    row.key("pev_dg_now").append_hex_u64(SHARED.load(Relaxed));
    row.key("pev_dg_all").append_hex_u64(DIGEST.load(Relaxed));
}

/// Count a call that skipped the queue form (proof drive 1).
pub(super) fn count(kind: Kind) {
    CALLS[kind as usize].fetch_add(1, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call without any pointer to read.
    fn bare(kind: Kind, n: u64) -> Call {
        Call { kind, event_type: 7, immediate: false, source: 0, id: n, other: 0, other_id: 0, time: 0.5 }
    }

    /// Two scopes interleave by (item, sequence), whatever the order they were written in; values survive.
    #[test]
    fn queues_merge_in_walk_order() {
        let write = |slot: usize, item: usize, ids: &[u64]| {
            enter(slot);
            super::item(item);
            for &id in ids {
                assert!(record(slot, &bare(Kind::Cancel, id)));
            }
            leave();
        };
        open_section();
        write(2, 1, &[20, 21]);
        write(2, 3, &[40]);
        write(5, 0, &[10]);
        write(5, 2, &[30, 31]);
        let count = merge(0..PARTICIPANTS, true);
        let ids: [u64; 6] = core::array::from_fn(|i| call(i).map_or(0, |c| c.id));
        assert_eq!((count, ids), (6, [10, 20, 21, 30, 31, 40]));
        let first = call(0).expect("a stored call");
        assert_eq!(
            (first.kind, first.event_type, first.immediate, first.time),
            (Kind::Cancel, 7, false, 0.5)
        );
        assert_ne!(digest(), SEED);
        clear(0..SLOTS);
        assert_eq!(merge(PARTICIPANTS..PARTICIPANTS + 1, false), 0);

        // A full queue: the call runs at once, so its place depends on the threads. The session must end for it.
        let on_a_full_queue = |slot: usize| {
            forget_strayed();
            LEN[slot].store(entries(slot).len(), Relaxed);
            assert!(!record(slot, &bare(Kind::Cancel, 1)));
            clear(slot..slot + 1);
            strayed()
        };
        assert!(on_a_full_queue(4));
        assert!(!on_a_full_queue(PARTICIPANTS), "a lane's calls are no part of the walk's order");
        forget_strayed();

        // A lane takes what a map that opens on the whole galaxy asks for, and gives it back in call order.
        let lane = SLOTS - 1;
        assert!((0..PER_LANE as u64).all(|n| record(lane, &bare(Kind::Add, n))));
        assert!(!record(lane, &bare(Kind::Add, 0)));
        assert_eq!(merge(lane..SLOTS, false), PER_LANE);
        assert!((0..PER_LANE).all(|i| call(i).is_some_and(|call| call.id == i as u64)));
        clear(lane..SLOTS);
    }

    /// Every kind comes back from its number; the digest depends on the order.
    #[test]
    fn kinds_and_digest() {
        for value in 1..=11 {
            assert_eq!(Kind::of(value).map(|kind| kind as u32), Some(value));
        }
        assert_eq!(Kind::of(0), None);
        assert_eq!(Kind::of(12), None);
        let (a, b) = ([1u64, 2, 3, 4, 5], [6u64, 7, 8, 9, 10]);
        assert_ne!(mix(mix(SEED, a), b), mix(mix(SEED, b), a));
        assert!(KEPT_AT.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
