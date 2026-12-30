//! What a player's long-range scan finds is that player's.
//!
//! A scan sends a ping to everything in reach; each arrives when its way is done. X4 has one player and puts what a ping
//! meets into the memory of that one: in a session player 1, whoever scanned, on every PC alike. X4's map asks the memory
//! of that one as well, on every PC.
//!
//! Here a ping carries who sent it, in the bytes of the event that X4 leaves as they were, and what it meets goes into
//! that player's memory, and his scripts hear of it as X4's one player's do: X4's scripts take that event from the
//! universe's player alone, so he is that one meanwhile (his slot's scope). The players of one company share what they
//! know of the world: each of them remembers it too, without the word to his scripts. All of it is in the step, on every
//! PC alike.
//!
//! The map of each PC asks its own player's memory (`asked`): X4's one player lends a player from 2 on the picture's place,
//! ship and seat, not what he remembers. Only the map's marks; nothing of it is in the step.
//!
//! A save keeps no such bytes. The pings that are under way in one are player 1's, as before, on every PC: a load begins
//! with another mark, and in the first step behind the save of a player who comes in the others change theirs as well.
//!
//! Always on in a session. A PC that cannot take X4's four calls, or loses one, ends the session (perf/stations.rs).
//! In the SCAN_LONG row, on every PC the same: `pings` posted; `finds` for each player k:new/known, things his memory got
//! from his own scans and things it holds; `finds_mates` new in the memory of a player's company; `finds_unsigned` things
//! met by a ping of a save; `finds_unheard` things his scripts were not told of, his scope did not open. Each PC's own:
//! `map` the map's questions that went to a player from 2 on / the things in its last answer.
//! History: docs/native/history/scan_long.md
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{component, event_source, long_range_scan_ping_event, player};
use x4::facts::{Function, Site as Place};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image, pin_ok};

use super::c_api;
use super::types::PLAYER_SLOTS;
use crate::players::factions::faction_present;

/// X4 posts an event on something: (what it is for, event, when, at once if that is now).
type Post = extern "C" fn(Address, Address, f64, u8);
/// X4's player remembers what a ping met: (player, object, seconds, below 0 for good).
type Remember = extern "C" fn(Address, Address, f64);
/// A memory takes an object's ID: (memory, ID, seconds), 1 when it was new.
type Add = extern "C" fn(Address, u64, f64) -> u8;

/// The map asks what a player's scans found: (player, list, place, filter).
type Ask = extern "C" fn(Address, Address, Address, Address);

/// X4's code as it was read: the scan's three ways to a ping, what a ping meets, and the functions of the memory.
const READ: [&Function; 8] = [
    &player::pin::LRS_FOUND_WITHIN,
    &player::pin::LRS_PING_POST_1_BLOCK,
    &player::pin::LRS_PING_POST_2_BLOCK,
    &player::function::LRS_PING_ZONE,
    &player::pin::LRS_PING_MET,
    &player::pin::LRS_REMEMBER,
    &player::function::LRS_MEMORY_ADD,
    &long_range_scan_ping_event::pin::GET_TYPE,
];
/// The scan's posts of a ping.
const POSTS: [&Place; 3] =
    [&player::site::LRS_PING_POST_1, &player::site::LRS_PING_POST_2, &player::site::LRS_PING_POST_3];
/// What a ping met goes into the memory.
const MET: &Place = &player::site::LRS_PING_MET_CALL;
/// The map asks the memory.
const ASKS: &Place = &player::site::LRS_MAP_ASKS_CALL;

/// In a ping: who sent it, a byte. X4 writes the 0x19 bytes before it.
const SENDER_AT: usize = 0x19;
/// In a ping: `MARK`.
const MARK_AT: usize = 0x1a;
/// In a ping: `WORLD` when it was sent.
const WORLD_AT: usize = 0x1c;
/// Beside a sender of ours.
const MARK: u16 = 0x5ca9;
/// How many things a memory holds, in it.
const MEMORY_COUNT: usize = 0x38;
/// Bytes of our jump's page.
const PAGE: usize = 4096;

/// `ARMED`: not tried in this session.
const UNTRIED: u32 = 0;
/// `ARMED`: X4's calls are ours.
const OURS: u32 = 1;
/// `ARMED`: refused, or something was changed since.
const REFUSED: u32 = 2;

/// Whether X4's calls are ours.
static ARMED: AtomicU32 = AtomicU32::new(UNTRIED);
/// The posts, patched.
static POSTED: [Site; 3] = [const { Site::new() }; 3];
/// The find, patched.
static FOUND: Site = Site::new();
/// The map's question, patched.
static ASKED: Site = Site::new();
/// The posts' jump (kept across sessions).
static POST_STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// The find's jump (kept across sessions).
static MET_STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// The map's jump (kept across sessions).
static ASK_STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// Another number behind every load and every player who came in: what was sent before has no sender any more.
static WORLD: AtomicU32 = AtomicU32::new(0);
/// Whose scan X4 is sending now (0: nobody's of ours).
static SENDS: AtomicU32 = AtomicU32::new(0);
/// Whose ping X4 posts now: it may arrive at once (0: none).
static POSTS_NOW: AtomicU32 = AtomicU32::new(0);

/// Pings posted.
static PINGS: AtomicU64 = AtomicU64::new(0);
/// New things in each player's memory from his own scans.
static NEW: [AtomicU64; PLAYER_SLOTS as usize] = [const { AtomicU64::new(0) }; PLAYER_SLOTS as usize];
/// New things in the memory of those who share a company with a scan's player.
static MATES: AtomicU64 = AtomicU64::new(0);
/// Things met by a ping without a sender.
static UNSIGNED: AtomicU64 = AtomicU64::new(0);
/// Things met while the finder's scope could not be opened.
static UNHEARD: AtomicU64 = AtomicU64::new(0);
/// The map's questions that went to this PC's own player instead of X4's.
static MAP_ASKS: AtomicU64 = AtomicU64::new(0);
/// Things in the map's last answer.
static MAP_FOUND: AtomicU64 = AtomicU64::new(0);

/// Slot `k`'s scan goes out in `send`.
pub fn send_of(k: u32, send: impl FnOnce()) {
    SENDS.store(k, Relaxed);
    send();
    SENDS.store(0, Relaxed);
}

/// Every step (frame thread): the calls are ours before the first scan, and still ours later.
pub(crate) fn step_begin(tick: u64) {
    if is_first_behind_a_save(tick, c_api::quiet_at_a_save) {
        WORLD.fetch_add(1, Relaxed);
    }
    match ARMED.load(Relaxed) {
        UNTRIED if c_api::armed() => {
            let is_taken = READ.iter().all(|function| pin_ok(function)) && take();
            if !is_taken {
                let _ = put_back();
            }
            WORLD.fetch_add(1, Relaxed);
            for counter in NEW.iter().chain([&PINGS, &MATES, &UNSIGNED, &UNHEARD, &MAP_ASKS, &MAP_FOUND]) {
                counter.store(0, Relaxed);
            }
            ARMED.store(if is_taken { OURS } else { REFUSED }, Relaxed);
        }
        OURS if !(FOUND.owned() && ASKED.owned() && POSTED.iter().all(Site::owned)) => ARMED.store(REFUSED, Relaxed),
        _ => {}
    }
}

/// The first step behind the save of a player who comes in, on the PCs of those who play already: the quiet around it
/// ends one step later.
fn is_first_behind_a_save(tick: u64, is_quiet: impl Fn(u64) -> bool) -> bool {
    is_quiet(tick) && is_quiet(tick + 1) && !is_quiet(tick + 2)
}

/// This PC could not take the calls, or lost one: the others put what is found elsewhere.
pub(crate) fn refused() -> bool {
    ARMED.load(Relaxed) == REFUSED
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.swap(UNTRIED, Relaxed) == UNTRIED || put_back()
}

/// All five calls ours, or false.
fn take() -> bool {
    let posts = POSTED.each_ref();
    take_calls(&posts, &POSTS, &POST_STUB, Code::of(posted as Post))
        && take_calls(&[&FOUND], &[MET], &MET_STUB, Code::of(met as Remember))
        && take_calls(&[&ASKED], &[ASKS], &ASK_STUB, Code::of(asked as Ask))
}

/// X4's calls at `places` go to `ours` through one jump, or false.
fn take_calls(
    sites: &[&'static Site],
    places: &[&'static Place],
    kept: &Cell<Option<Stub<PAGE>>>,
    ours: Code,
) -> bool {
    for (site, place) in sites.iter().zip(places).filter(|(site, _)| !site.installed()) {
        site.aim_call(place, c"scan_finds", None);
    }
    let is_near = |start: Code| sites.iter().all(|site| site.reaches(start));
    let Some(stub) = kept.get().or_else(|| Stub::near(places[0], ours, is_near)) else { return false };
    kept.set(Some(stub));
    sites.iter().zip(places).all(|(site, place)| {
        if site.installed() {
            return true;
        }
        site.aim_call(place, c"scan_finds", Some(stub.code()));
        site.reaches(stub.code()) && site.install()
    })
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    POSTED.iter().chain([&FOUND, &ASKED]).fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// In place of the scan's post of a ping: it gets its sender first.
extern "C" fn posted(target: Address, ping: Address, when: f64, at_once: u8) {
    let sender = SENDS.load(Relaxed).max(1); // a scan that X4 sends by itself is its own player's
    if !ping.is_null() {
        sign(ping, sender, WORLD.load(Relaxed));
        PINGS.fetch_add(1, Relaxed);
    }
    let outer = POSTS_NOW.swap(sender, Relaxed);
    event_source::function::POST_EVENT.as_c_fn::<Post>()(target, ping, when, at_once);
    POSTS_NOW.store(outer, Relaxed);
}

/// `sender` into the ping's unused bytes.
fn sign(ping: Address, sender: u32, world: u32) {
    ping.offset(SENDER_AT).store_plain::<u8>(sender as u8);
    ping.offset(MARK_AT).store_plain::<u16>(MARK);
    ping.offset(WORLD_AT).store_plain::<u32>(world);
}

/// Who sent this ping, if it was sent since the last load and the last player who came in.
fn sender_of(ping: Address, world: u32) -> Option<u32> {
    let is_ours = ping.offset(MARK_AT).load_plain::<u16>() == MARK
        && ping.offset(WORLD_AT).load_plain::<u32>() == world;
    let sender = u32::from(ping.offset(SENDER_AT).load_plain::<u8>());
    (is_ours && (1..=PLAYER_SLOTS).contains(&sender)).then_some(sender)
}

/// The event is a ping: no other has this function for its kind.
fn is_ping(event: Address) -> bool {
    let kind = || event.read::<Address>()?.offset(size_of::<Address>()).read::<Address>();
    !event.is_null() && kind() == Some(image::address(long_range_scan_ping_event::pin::GET_TYPE.rva))
}

/// In place of what X4 does with a thing a ping met: `x4s` is the player X4 would give it to.
extern "C" fn met(x4s: Address, object: Address, seconds: f64) {
    let event = c_api::event_now();
    let sender = match POSTS_NOW.load(Relaxed) {
        0 if is_ping(event) => sender_of(event, WORLD.load(Relaxed)),
        0 => None,
        now => Some(now),
    };
    if sender.is_none() {
        UNSIGNED.fetch_add(1, Relaxed);
    }
    let sender = sender.unwrap_or(1);
    let finder = if sender == 1 && POSTS_NOW.load(Relaxed) == 0 { x4s } else { c_api::slot_player(sender) };
    if !finder.is_null() {
        let before = known(finder);
        as_player(sender, || player::pin::LRS_REMEMBER.as_c_fn::<Remember>()(finder, object, seconds));
        NEW[sender as usize - 1].fetch_add(known(finder).saturating_sub(before), Relaxed);
    }
    if object.is_null() {
        return;
    }
    let id = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    for mate in mates(sender, c_api::slot_count(), faction_present::slot_faction) {
        let mate = c_api::slot_player(mate);
        if !mate.is_null() && mate != finder {
            let memory = mate.offset(player::LRS_MEMORY);
            let is_new = player::function::LRS_MEMORY_ADD.as_c_fn::<Add>()(memory, id, seconds);
            MATES.fetch_add(is_new.into(), Relaxed);
        }
    }
}

/// In place of the map's question: `x4s` is X4's one player, player 1's on every PC.
extern "C" fn asked(x4s: Address, list: Address, place: Address, filter: Address) {
    let looker = looker(c_api::own_slot(), x4s, c_api::slot_player);
    if looker != x4s {
        MAP_ASKS.fetch_add(1, Relaxed);
    }
    player::pin::LRS_FOUND_WITHIN.as_c_fn::<Ask>()(looker, list, place, filter);
    let end = |at: usize| list.offset(at * size_of::<Address>()).load_plain::<usize>();
    MAP_FOUND.store((end(1).wrapping_sub(end(0)) / size_of::<Address>()) as u64, Relaxed);
}

/// Who looks at the map of the PC of slot `own`.
fn looker(own: u32, x4s: Address, player_of: impl Fn(u32) -> Address) -> Address {
    let other = if own > 1 { player_of(own) } else { Address::NULL };
    if other.is_null() { x4s } else { other }
}

/// `remember` with slot `k`'s player as the universe's.
fn as_player(k: u32, remember: impl FnOnce()) {
    let is_opened = k != 1 && c_api::scope_slot() != k && c_api::scope_enter(k);
    if k != 1 && c_api::scope_slot() != k {
        UNHEARD.fetch_add(1, Relaxed);
    }
    remember();
    if is_opened {
        c_api::scope_leave(k);
    }
}

/// The other players of slot `k`'s company.
fn mates(k: u32, slots: u32, company: impl Fn(u32) -> Address) -> impl Iterator<Item = u32> {
    let own = company(k);
    (1..=slots.min(PLAYER_SLOTS)).filter(move |&other| other != k && !own.is_null() && company(other) == own)
}

/// How many things this player's scans have found and X4 still remembers.
fn known(player_object: Address) -> u64 {
    player_object.offset(player::LRS_MEMORY + MEMORY_COUNT).load_plain::<u64>()
}

/// The row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.key("finds");
    if ARMED.load(Relaxed) != OURS {
        row.append_text("-");
        return;
    }
    for (k, new) in (1..=c_api::slot_count().min(PLAYER_SLOTS)).zip(&NEW) {
        let player_object = c_api::slot_player(k);
        row.append_text(if k == 1 { "" } else { "," });
        row.append_uint(k);
        row.append_text(":");
        row.append_u64(new.load(Relaxed));
        row.append_text("/");
        row.append_u64(if player_object.is_null() { 0 } else { known(player_object) });
    }
    for (name, counter) in [
        ("pings", &PINGS),
        ("finds_mates", &MATES),
        ("finds_unsigned", &UNSIGNED),
        ("finds_unheard", &UNHEARD),
    ] {
        row.u64(name, counter.load(Relaxed));
    }
    row.key("map");
    row.append_u64(MAP_ASKS.load(Relaxed));
    row.append_text("/");
    row.append_u64(MAP_FOUND.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ping's memory, full of what lay there before.
    fn ping() -> [AtomicU64; 4] {
        [const { AtomicU64::new(0xaaaa_aaaa_aaaa_aaaa) }; 4]
    }

    /// The sender of a ping comes back for every player; X4's own bytes stay; a ping of a save (nothing of ours in it), one
    /// of another world in the same memory and one with a sender that is nobody have none.
    #[test]
    fn a_ping_carries_its_sender() {
        let words = ping();
        let at = Address::new(words.as_ptr() as usize);
        assert_eq!(sender_of(at, 7), None);
        for k in 1..=PLAYER_SLOTS {
            sign(at, k, 7);
            assert_eq!((sender_of(at, 7), sender_of(at, 8)), (Some(k), None));
        }
        assert!(words[..3].iter().all(|word| word.load(Relaxed) == 0xaaaa_aaaa_aaaa_aaaa));
        assert_eq!(words[3].load(Relaxed) & 0xff, 0xaa);
        assert_eq!(WORLD_AT + size_of::<u32>(), long_range_scan_ping_event::SIZE as usize);
        for nobody in [0, PLAYER_SLOTS + 1] {
            sign(at, nobody, 7);
            assert_eq!(sender_of(at, 7), None);
        }
    }

    /// Every PC's map asks its own player; X4's one player where that is him, or where a slot has nobody.
    #[test]
    fn the_map_asks_who_looks_at_it() {
        let x4s = Address::new(0x1000);
        let of = |k: u32| Address::new(0x1000 * k as usize);
        assert_eq!((looker(0, x4s, of), looker(1, x4s, of)), (x4s, x4s));
        assert!((2..=PLAYER_SLOTS).all(|k| looker(k, x4s, of) == of(k) && of(k) != x4s));
        assert_eq!(looker(2, x4s, |_| Address::NULL), x4s);
    }

    /// The traffic is quiet from six steps before a save to two behind it.
    #[test]
    fn the_world_changes_once_behind_a_save() {
        let is_quiet = |tick: u64| (94..=102).contains(&tick);
        assert!((80..120).filter(|&tick| is_first_behind_a_save(tick, is_quiet)).eq([101]));
    }

    /// One company: everybody else gets a player's finds. Companies of their own: nobody. A player without a company has no
    /// mates, though others have none either.
    #[test]
    fn a_company_shares_its_finds() {
        let company = |of: [usize; 4]| move |k: u32| Address::new(of[k as usize - 1]);
        assert!(mates(2, 4, company([8, 8, 8, 8])).eq([1, 3, 4]));
        assert!(mates(1, 4, company([8, 16, 8, 16])).eq([3]));
        assert!(mates(2, 4, company([8, 16, 8, 16])).eq([4]));
        assert_eq!(mates(2, 2, company([8, 16, 16, 16])).count(), 0);
        assert_eq!(mates(2, 4, company([0, 0, 0, 0])).count(), 0);
    }
}
