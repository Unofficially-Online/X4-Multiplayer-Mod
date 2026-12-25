//! The write-set probe (X4MP_OWN_PROBE=1 beside X4MP_PIPE_PATH; default off; rows only, never a
//! simulation decision): what the deferred pass writes and who reads it before its join. On the pass's
//! workers, every agent update: a hash of each pathing-state bank before and after it (front = the bank the
//! controller refresh reads now, back = the other). On the frame thread between the release and the join:
//! X4's controller refreshes, with the pass still running or done. At every join, before the late command
//! lists are published: X4's live command queue walked under its lock; the nodes an update posted straight
//! into it (the time 0 of the pass's thread block) that no flush took yet; at a deferred join a ring of the
//! attack pair's sources (the event pair a new fight behaviour posts) with their tick.
use core::mem::offset_of;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{event_system, navigation_controller, pathing_agent, pathing_state};
use x4::sync::X4Lock;
use x4::{Address, Row, gate, image};

use super::state::STATE;
use super::types::{List, Node, Task};

/// The probe asked for by the process setting (read at arm, with the late command hand-over).
static ENABLED: AtomicBool = AtomicBool::new(false);
/// The tick whose pass last finished (the window's refreshes against it: running or done).
static DONE_TICK: AtomicU64 = AtomicU64::new(u64::MAX);
/// Agent updates hashed on the workers.
static UPDATES: AtomicU64 = AtomicU64::new(0);
/// Updates that changed the front bank (the one the refresh reads).
static FRONT: AtomicU64 = AtomicU64::new(0);
/// The front bank's changed 8-byte words, one bit each.
static FRONT_WORDS: AtomicU64 = AtomicU64::new(0);
/// Updates that changed the back bank.
static BACK: AtomicU64 = AtomicU64::new(0);
/// Updates whose banks could not be read (not hashed).
static UNREADABLE: AtomicU64 = AtomicU64::new(0);
/// Frame-thread refreshes in the deferral's window: [pass running, pass done].
static REFRESH: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Of those, the ones whose controller last refreshed from another bank (the original copies state).
static REFRESH_COPY: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Joins walked: [ordinary, deferred].
static JOINS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Live queue nodes at the joins: [ordinary, deferred].
static NODES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Nodes posted by the pass (event kind, time 0) still in the queue at the joins: [ordinary, deferred].
static POSTED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Of those, the attack pair's nodes: [ordinary, deferred].
static PAIRS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Joins that found at least one pass-posted node: [ordinary, deferred].
static STEPS_LEFT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Walks cut at WALK_MAX nodes or by a broken link.
static CUT: AtomicU64 = AtomicU64::new(0);
/// The ring's ticks, the pair member in bit 0 (0 weapon range, 1 turret range): frame thread only.
static RING_TICK: [AtomicU64; RING] = [const { AtomicU64::new(0) }; RING];
/// The ring's source runtime IDs.
static RING_ID: [AtomicU64; RING] = [const { AtomicU64::new(0) }; RING];
/// Ring entries written so far.
static RING_AT: AtomicU64 = AtomicU64::new(0);
/// Ring entries already printed in a status row.
static RING_SHOWN: AtomicU64 = AtomicU64::new(0);

/// Ring entries kept between two status rows.
const RING: usize = 32;
/// At most this many queue nodes walked under X4's lock per join.
const WALK_MAX: u32 = 8192;
/// A queue node's command kind (u32; payload +0x00).
const NODE_KIND: usize = offset_of!(Node, value);
/// A queue node's source runtime ID (payload +0x08).
const NODE_SOURCE: usize = offset_of!(Node, value) + 0x08;
/// A queue node's event object (payload +0x10).
const NODE_EVENT: usize = offset_of!(Node, value) + 0x10;
/// A queue node's due time (double; payload +0x18).
const NODE_TIME: usize = offset_of!(Node, value) + 0x18;
/// The command kind of a deferred event post.
const KIND_EVENT: u32 = 3;
/// The attack pair's first event class vtable (the weapon fire range request; 9.00 RVA).
const PAIR_WEAPON: usize = 0x2ba_7050;
/// The attack pair's second event class vtable (the turret range request; 9.00 RVA).
const PAIR_TURRET: usize = 0x2ba_70f8;
/// Bytes of one pathing-state bank.
const BANK: usize = pathing_state::BANK_SIZE as usize;
/// FNV-1a's offset basis.
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// Read the process setting (beside the late command hand-over's arm; before any pass).
pub(crate) fn arm() {
    let mut value = [0; 4];
    let on = crate::perf::switches::setting(c"X4MP_OWN_PROBE", &mut value) == 1 && value[0] == b'1';
    ENABLED.store(on, Relaxed);
}

/// FNV-1a of `bytes`.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_BASIS, |h, &b| (h ^ u64::from(b)).wrapping_mul(FNV_PRIME))
}

/// The two banks' hashes at `slots` (front first for selector `sel`); None when unreadable.
fn banks_at(slots: Address, sel: u32) -> Option<[u64; 2]> {
    let mut bytes = [0u8; 2 * BANK];
    if !slots.read_slice(&mut bytes) {
        return None;
    }
    Some(banks_of(&bytes, sel))
}

/// The two banks' hashes of `bytes` (both banks read; front first for selector `sel`).
fn banks_of(bytes: &[u8; 2 * BANK], sel: u32) -> [u64; 2] {
    let (zero, one) = bytes.split_at(BANK);
    let (zero, one) = (fnv(zero), fnv(one));
    if sel & 1 == 0 { [zero, one] } else { [one, zero] }
}

/// X4's bank selector now (the bank the controller refresh reads).
fn selector() -> u32 {
    image::address(navigation_controller::proposed::global::BANK_READ.rva).load_plain::<u32>()
}

/// The front bank's words of `agent`.
fn front_words(agent: usize) -> Option<[u64; BANK / 8]> {
    let front = (selector() & 1) as usize * BANK;
    Address::new(agent).offset(pathing_agent::proposed::STATE_SLOTS + front).read::<[u64; BANK / 8]>()
}

/// The words that differ, one bit each.
fn changed_words(was: &[u64; BANK / 8], now: &[u64; BANK / 8]) -> u64 {
    was.iter().zip(now).enumerate().fold(0, |bits, (n, (a, b))| bits | (u64::from(a != b) << n))
}

/// An agent before its update: its banks' hashes and the front bank's words.
pub(super) struct Before {
    /// Front, back.
    hashes: [u64; 2],
    /// The front bank.
    front: [u64; BANK / 8],
}

/// Every agent of the last pass's task table (the frame thread, the pass over; probes only).
pub(crate) fn each_agent(mut see: impl FnMut(Address)) {
    let tasks = STATE.tables.tasks.get();
    for i in 0..if tasks.is_null() { 0 } else { STATE.ntasks.get() as usize } {
        let agent = Address::new(tasks as usize).offset(i * size_of::<Task>() + offset_of!(Task, agent));
        see(Address::new(agent.load_plain::<usize>()));
    }
}

/// Before an agent update on a worker: its banks (None: probe off or unreadable).
#[inline]
pub(super) fn before(agent: usize) -> Option<Before> {
    if !ENABLED.load(Relaxed) {
        return None;
    }
    let hashes = banks_at(Address::new(agent).offset(pathing_agent::proposed::STATE_SLOTS), selector());
    let front = front_words(agent);
    let (Some(hashes), Some(front)) = (hashes, front) else {
        UNREADABLE.fetch_add(1, Relaxed);
        return None;
    };
    Some(Before { hashes, front })
}

/// After the update: which banks it changed, counted.
pub(super) fn after(agent: usize, before: Option<Before>) {
    let Some(was) = before else {
        return;
    };
    let slots = Address::new(agent).offset(pathing_agent::proposed::STATE_SLOTS);
    let Some(now) = banks_at(slots, selector()) else {
        UNREADABLE.fetch_add(1, Relaxed);
        return;
    };
    if was.hashes[0] != now[0]
        && let Some(front) = front_words(agent)
    {
        FRONT_WORDS.fetch_or(changed_words(&was.front, &front), Relaxed);
    }
    count_banks(was.hashes, now);
}

/// One update's bank change counted (front, back).
fn count_banks(was: [u64; 2], now: [u64; 2]) {
    UPDATES.fetch_add(1, Relaxed);
    FRONT.fetch_add(u64::from(was[0] != now[0]), Relaxed);
    BACK.fetch_add(u64::from(was[1] != now[1]), Relaxed);
}

/// The pass of this tick has finished (pathing thread, after its groups and tail).
pub(crate) fn pass_done() {
    if ENABLED.load(Relaxed) {
        DONE_TICK.store(gate::tick(), Relaxed);
    }
}

/// A frame-thread controller refresh at `nav` (the hook's entry): counted while the deferral's window is open.
pub(crate) fn refresh(nav: Address) {
    if !ENABLED.load(Relaxed) || !crate::perf::pipe_path::due() || nav.is_null() {
        return;
    }
    let done = usize::from(DONE_TICK.load(Relaxed) == gate::tick());
    REFRESH[done].fetch_add(1, Relaxed);
    let last = nav.offset(navigation_controller::REFRESHED_BANK).load_plain::<u32>();
    if last != selector() {
        REFRESH_COPY[done].fetch_add(1, Relaxed);
    }
}

/// What one walk of a queue found.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Walk {
    /// Nodes walked.
    nodes: u64,
    /// Event posts with time 0 (the pass's).
    posted: u64,
    /// Of those, the attack pair's.
    pairs: u64,
    /// The walk was cut (WALK_MAX or a null link).
    cut: bool,
}

/// The pair member of an event whose vtable is `vtable_rva` (0 weapon, 1 turret), or None.
fn pair_of(vtable_rva: usize) -> Option<u64> {
    match vtable_rva {
        PAIR_WEAPON => Some(0),
        PAIR_TURRET => Some(1),
        _ => None,
    }
}

/// The list at `queue` walked; `vtable_rva` maps an event object to its vtable's 9.00 RVA; `pair` sees each
/// attack pair node (source, member).
fn walk(queue: Address, vtable_rva: impl Fn(Address) -> usize, mut pair: impl FnMut(u64, u64)) -> Walk {
    let mut found = Walk::default();
    let head = Address::new(queue.offset(offset_of!(List, head)).load_plain::<usize>());
    if head.is_null() {
        found.cut = true;
        return found;
    }
    let mut node = Address::new(head.offset(offset_of!(Node, next)).load_plain::<usize>());
    while node != head {
        if node.is_null() || found.nodes == u64::from(WALK_MAX) {
            found.cut = true;
            break;
        }
        found.nodes += 1;
        let kind = node.offset(NODE_KIND).load_plain::<u32>();
        let time = node.offset(NODE_TIME).load_plain::<u64>();
        if kind == KIND_EVENT && time == 0 {
            found.posted += 1;
            let event = Address::new(node.offset(NODE_EVENT).load_plain::<usize>());
            let member = if event.is_null() {
                None
            } else {
                pair_of(vtable_rva(Address::new(event.load_plain::<usize>())))
            };
            if let Some(member) = member {
                found.pairs += 1;
                pair(node.offset(NODE_SOURCE).load_plain::<u64>(), member);
            }
        }
        node = Address::new(node.offset(offset_of!(Node, next)).load_plain::<usize>());
    }
    found
}

/// One ring entry (frame thread).
fn ring_put(tick: u64, source: u64, member: u64) {
    let at = RING_AT.fetch_add(1, Relaxed);
    let slot = (at % RING as u64) as usize;
    RING_TICK[slot].store((tick << 1) | member, Relaxed);
    RING_ID[slot].store(source, Relaxed);
}

/// The step's totals added: `deferred` picks the column.
fn count_walk(found: Walk, deferred: bool) {
    let i = usize::from(deferred);
    JOINS[i].fetch_add(1, Relaxed);
    NODES[i].fetch_add(found.nodes, Relaxed);
    POSTED[i].fetch_add(found.posted, Relaxed);
    PAIRS[i].fetch_add(found.pairs, Relaxed);
    STEPS_LEFT[i].fetch_add(u64::from(found.posted != 0), Relaxed);
    CUT.fetch_add(u64::from(found.cut), Relaxed);
}

/// At a join (frame thread, the pass's token returned, before the late lists are published): X4's live queue
/// walked under its own lock (not marked dirty); `deferred`: the join at the swap boundary.
pub(crate) fn at_join(deferred: bool) {
    if !ENABLED.load(Relaxed) {
        return;
    }
    let tick = gate::tick();
    let queue = image::address(event_system::global::COMMAND_QUEUE.rva);
    let found = X4Lock::at(image::address(event_system::global::COMMAND_QUEUE_LOCK.rva)).plain(|| {
        walk(queue, image::rva900_of, |source, member| {
            if deferred {
                ring_put(tick, source, member);
            }
        })
    });
    count_walk(found, deferred);
}

/// The probe's fields (only when it is on), then the ring entries since the last row.
pub(crate) fn status(row: &mut Row<'_>) {
    if !ENABLED.load(Relaxed) {
        return;
    }
    row.u64("opr_updates", UPDATES.load(Relaxed));
    row.u64("opr_front", FRONT.load(Relaxed));
    row.key("opr_front_at").append_hex_u64_digits(FRONT_WORDS.load(Relaxed), 13);
    row.u64("opr_back", BACK.load(Relaxed));
    row.u64("opr_unread", UNREADABLE.load(Relaxed));
    for (name, cells) in [("opr_refresh", &REFRESH), ("opr_refresh_copy", &REFRESH_COPY)] {
        row.key(name).append_u64(cells[0].load(Relaxed)).append_text("/").append_u64(cells[1].load(Relaxed));
    }
    for (name, cells) in [
        ("opr_joins", &JOINS),
        ("opr_nodes", &NODES),
        ("opr_posted", &POSTED),
        ("opr_pairs", &PAIRS),
        ("opr_steps_left", &STEPS_LEFT),
    ] {
        row.key(name).append_u64(cells[0].load(Relaxed)).append_text("/").append_u64(cells[1].load(Relaxed));
    }
    row.u64("opr_cut", CUT.load(Relaxed));
    let at = RING_AT.load(Relaxed);
    let shown = RING_SHOWN.swap(at, Relaxed);
    let first = shown.max(at.saturating_sub(RING as u64));
    row.u64("opr_ring_lost", first - shown);
    row.key("opr_ring");
    for n in first..at {
        let slot = (n % RING as u64) as usize;
        let tick = RING_TICK[slot].load(Relaxed);
        if n != first {
            row.append_text(",");
        }
        row.append_u64(tick >> 1).append_text(if tick & 1 == 0 { ":w:" } else { ":t:" });
        row.append_hex_u64_digits(RING_ID[slot].load(Relaxed), 16);
    }
    if first == at {
        row.append_text("-");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A circular test queue of `n` nodes (kind, time, event) on the stack: its list header's address.
    fn queue_of(nodes: &mut [Node], head: &mut Node, list: &mut List) -> Address {
        let sentinel = head as *mut Node as usize;
        let addresses: [usize; 4] =
            core::array::from_fn(|i| nodes.get(i).map_or(0, |n| n as *const Node as usize));
        let n = nodes.len();
        for i in 0..n {
            nodes[i].next = if i + 1 < n { addresses[i + 1] } else { sentinel };
            nodes[i].prev = if i == 0 { sentinel } else { addresses[i - 1] };
        }
        head.next = if n == 0 { sentinel } else { addresses[0] };
        head.prev = if n == 0 { sentinel } else { addresses[n - 1] };
        list.head = sentinel;
        list.size = n as u64;
        Address::new(list as *mut List as usize)
    }

    /// A node of `kind` from `source` posting `event` at time bits `time`.
    fn node(kind: u32, source: u64, event: usize, time: u64) -> Node {
        let mut value = [0u8; 0x30];
        value[..4].copy_from_slice(&kind.to_le_bytes());
        value[8..16].copy_from_slice(&source.to_le_bytes());
        value[16..24].copy_from_slice(&event.to_le_bytes());
        value[24..32].copy_from_slice(&time.to_le_bytes());
        Node { next: 0, prev: 0, value }
    }

    /// The walk counts the pass's posts (event kind, time 0), picks the attack pair out by vtable, and passes
    /// over the frame's own posts (a real time) and other kinds.
    #[test]
    fn walk_counts_the_passs_posts_and_the_pair() {
        // Two fake event objects: their first word is the "vtable" the mapper turns into an RVA.
        let weapon = [PAIR_WEAPON];
        let other = [0x1234usize];
        let (w, o) = (weapon.as_ptr() as usize, other.as_ptr() as usize);
        let mut nodes = [
            node(KIND_EVENT, 7, w, 0),
            node(KIND_EVENT, 8, o, 0),
            node(KIND_EVENT, 9, w, 1.5f64.to_bits()),
            node(1, 10, w, 0),
        ];
        let mut head = Node { next: 0, prev: 0, value: [0; 0x30] };
        let mut list = List { head: 0, size: 0 };
        let queue = queue_of(&mut nodes, &mut head, &mut list);
        let mut seen = [(0u64, 0u64); 4];
        let mut k = 0;
        let found = walk(
            queue,
            |vtable| vtable.value(),
            |source, member| {
                seen[k] = (source, member);
                k += 1;
            },
        );
        assert_eq!(found, Walk { nodes: 4, posted: 2, pairs: 1, cut: false });
        assert_eq!((k, seen[0]), (1, (7, 0)));
    }

    /// An empty queue walks nothing; the turret member is 1.
    #[test]
    fn empty_queue_and_members() {
        let mut head = Node { next: 0, prev: 0, value: [0; 0x30] };
        let mut list = List { head: 0, size: 0 };
        let queue = queue_of(&mut [], &mut head, &mut list);
        assert_eq!(walk(queue, |v| v.value(), |_, _| {}), Walk::default());
        assert_eq!((pair_of(PAIR_WEAPON), pair_of(PAIR_TURRET), pair_of(0)), (Some(0), Some(1), None));
    }

    /// The bank hashes come front first for the selector, and an update that writes only bank 1 under
    /// selector 0 counts as a back write.
    #[test]
    fn banks_by_selector_and_counts() {
        // The pure hash (banks_at's guarded read is C's: not callable in a unit test).
        let mut slots = [0u8; 2 * BANK];
        let was = banks_of(&slots, 0);
        assert_eq!(banks_of(&slots, 1), [was[1], was[0]]);
        slots[BANK + 3] = 1;
        let now = banks_of(&slots, 0);
        assert_eq!(now[0], was[0]);
        assert_ne!(now[1], was[1]);
        let (updates, front, back) = (UPDATES.load(Relaxed), FRONT.load(Relaxed), BACK.load(Relaxed));
        count_banks(was, now);
        assert_eq!(UPDATES.load(Relaxed) - updates, 1);
        assert_eq!(FRONT.load(Relaxed) - front, 0);
        assert_eq!(BACK.load(Relaxed) - back, 1);
    }

    /// A changed word sets its own bit.
    #[test]
    fn changed_words_name_their_place() {
        let was = [7u64; BANK / 8];
        let mut now = was;
        assert_eq!(changed_words(&was, &now), 0);
        now[8] = 1;
        now[BANK / 8 - 1] = 2;
        assert_eq!(changed_words(&was, &now), (1 << 8) | (1 << (BANK / 8 - 1)));
    }

    /// The ring keeps tick and member, and the counters split ordinary and deferred joins.
    #[test]
    fn ring_and_join_columns() {
        let at = RING_AT.load(Relaxed);
        ring_put(4057, 0x8007_5ed9_d93f_535b, 1);
        let slot = (at % RING as u64) as usize;
        assert_eq!(RING_TICK[slot].load(Relaxed), (4057 << 1) | 1);
        assert_eq!(RING_ID[slot].load(Relaxed), 0x8007_5ed9_d93f_535b);
        let (ordinary, deferred) = (STEPS_LEFT[0].load(Relaxed), STEPS_LEFT[1].load(Relaxed));
        count_walk(Walk { nodes: 3, posted: 2, pairs: 1, cut: false }, true);
        count_walk(Walk::default(), false);
        assert_eq!(STEPS_LEFT[1].load(Relaxed) - deferred, 1);
        assert_eq!(STEPS_LEFT[0].load(Relaxed) - ordinary, 0);
    }
}
