//! X4's own look-ups that are asked through us: calls of its find (0xced70), aimed at a jump to ours.
//!
//! Each of them has its own way for 'nobody': a script can ask for any number at any time, and an entry that is kept for
//! a ship is dropped when the ship is found no more. Read one by one for that. NOT here, because they have to find whoever
//! is still there: the pairs that count who uses a zone (0xcc9bcf and 0xcc9c0f, and the AI's orders), X4's messages and
//! events, imports, and whoever hears of the death itself (guns, mines, the radar). A missile hears of the death of the ship
//! it was shot at, but not of the decoy that drew it away: it asks for that one's number 20 times a second. A gun hears of
//! the death of a ship, but not of a flare that burnt out: it asks for its target's number in every step.
//! A flight whose point leads to somebody dead (0xe8d8c1) is told the same whether X4 finds that one or not.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, image};

use super::cost;

/// X4 finds an object by its number: its register, the number, the marks it has to have.
type Find = extern "C" fn(Address, u64, u32) -> Address;
/// The same for a container alone.
type FindContainer = extern "C" fn(u64) -> Address;

/// `Find`.
const FIND: u32 = 0x000c_ed70;
/// `FindContainer`.
const FIND_CONTAINER: u32 = 0x0017_3b80;
/// The mark of an object, in a wish.
const OBJECT: u32 = 4;

/// Whose a door is: the scripts' questions and actions.
const SCRIPTS: usize = 0;
/// Wares a container keeps aside for somebody.
const GOODS: usize = 1;
/// Places a zone keeps free for somebody.
const PLACES: usize = 2;
/// What drew a missile away from the ship it was shot at.
const DECOYS: usize = 3;
/// The missiles that follow an object, asked one by one when it dies or throws a flare: each draws a random number.
const MISSILES: usize = 4;
/// What a gun aims at.
const GUNS: usize = 5;
/// How many kinds there are.
const KINDS: usize = 6;

/// The scripts': each property of an object (0xce09a0, 0xcec1a0), a faction's (0xce53c0), the conditions when they sign
/// up to listen, the actions.
static SCRIPT_CALLS: [u32; 99] = [
    0x00b7_f49c,
    0x00b7_fffa,
    0x00b9_2d1e,
    0x00b9_3174,
    0x00b9_86c3,
    0x00b9_9ed4,
    0x00b9_b1ae,
    0x00ba_6008,
    0x00ba_a552,
    0x00ba_b608,
    0x00ba_d101,
    0x00bb_6e78,
    0x00bb_7c75,
    0x00bb_82cc,
    0x00bb_8ed9,
    0x00bc_7878,
    0x00bc_fa7d,
    0x00bd_1066,
    0x00bd_6d8c,
    0x00be_6f47,
    0x00be_7cb0,
    0x00be_961f,
    0x00be_a25f,
    0x00be_b6e0,
    0x00be_b78f,
    0x00be_d92d,
    0x00bf_85b3,
    0x00bf_e1fe,
    0x00bf_e751,
    0x00bf_ef7b,
    0x00bf_f10e,
    0x00bf_fb02,
    0x00c0_0435,
    0x00c0_0773,
    0x00c0_0885,
    0x00c0_0a3b,
    0x00c0_0c34,
    0x00c0_263c,
    0x00c0_2680,
    0x00c0_8274,
    0x00c0_8409,
    0x00c1_7126,
    0x00c1_ba66,
    0x00c2_5b1b,
    0x00c5_3793,
    0x00c5_4777,
    0x00c5_4ce6,
    0x00c5_5167,
    0x00c5_528f,
    0x00c5_573b,
    0x00c5_5c69,
    0x00c5_60ff,
    0x00c5_89c0,
    0x00c5_c5cb,
    0x00c5_c67b,
    0x00c5_c748,
    0x00c5_c767,
    0x00c7_14bd,
    0x00c7_3d58,
    0x00c7_3e99,
    0x00c7_4932,
    0x00c9_cd85,
    0x00ca_80fb,
    0x00ca_86b0,
    0x00ca_87a9,
    0x00ca_87ff,
    0x00ca_8907,
    0x00ca_8b30,
    0x00ca_8c9d,
    0x00ca_8fa2,
    0x00ca_9008,
    0x00ca_915c,
    0x00ca_919b,
    0x00ca_9219,
    0x00ca_925d,
    0x00ca_92d9,
    0x00ca_9331,
    0x00cb_eb73,
    0x00cc_5eb4,
    0x00cc_85b5,
    0x00cc_9ca0,
    0x00cc_9db0,
    0x00cc_b447,
    0x00ce_09c0,
    0x00ce_1a8b,
    0x00ce_20bb,
    0x00ce_5842,
    0x00ce_5ecd,
    0x00ce_6332,
    0x00ce_6459,
    0x00ce_bc7e,
    0x00ce_c7ab,
    0x00d1_015b,
    0x010a_87cc,
    0x010a_8868,
    0x0112_6291,
    0x0112_6352,
    0x0112_aeae,
    0x0112_b0f1,
];
/// The amount kept aside (0x412490), and an entry taken away with all that are over (0x413060).
static GOODS_CALLS: [u32; 3] = [0x0041_25e2, 0x0041_2638, 0x0041_3189];
/// A zone's places, every step (0x841720, 0x87b0d0, 0x87b790).
static PLACE_CALLS: [u32; 5] = [0x0084_17eb, 0x0087_b123, 0x0087_b2c7, 0x0087_b66d, 0x0087_b814];
/// A missile's or a bomb's flight, every 0.05 s (0x566d20): with nobody there it turns to somebody else or flies straight on.
/// And the end of a missile's time (0x606450): with nobody there it explodes.
static DECOY_CALLS: [u32; 2] = [0x0056_6dc5, 0x0060_6496];
/// The missiles behind an object that dies (0x608650) or that others are drawn away from (0x608e50): with nobody there X4
/// goes to the next one.
static MISSILE_CALLS: [u32; 2] = [0x0060_8bb0, 0x0060_8f20];
/// A gun's target, asked for where to aim (0x7e5d40) and whether it is still there (0x8132d0), in every step: with nobody
/// there the gun drops it and looks for the next one.
static GUN_CALLS: [u32; 2] = [0x007e_5d77, 0x0081_46ce];
/// Whether an entry of a container's is over (0x4133e0).
static CONTAINER_CALLS: [u32; 1] = [0x0041_345d];
/// All of them.
const COUNT: usize = SCRIPT_CALLS.len()
    + GOODS_CALLS.len()
    + PLACE_CALLS.len()
    + GUN_CALLS.len()
    + MISSILE_CALLS.len()
    + DECOY_CALLS.len()
    + CONTAINER_CALLS.len();

/// The call instruction's length: X4 returns behind it.
const CALL: usize = 5;
/// Our jump's bytes.
const PAGE: usize = 4096;
/// Our jumps: one for `Find`, one for a missile's `Find`, one for `FindContainer`.
const JUMPS: usize = 3;

/// X4's calls.
static CALLS: [facts::Site; COUNT] = {
    let mut calls = [const { call_at(0) }; COUNT];
    let mut n = 0;
    while n < COUNT {
        calls[n] = call_at(n);
        n += 1;
    }
    calls
};
/// Our patches of them.
static SITES: [Site; COUNT] = [const { Site::new() }; COUNT];
/// Our jumps (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; JUMPS] = [const { Cell::new(None) }; JUMPS];
/// X4's two functions, known before the first call is ours.
static FOUND: Cell<Option<(Find, FindContainer)>> = Cell::new(None);
/// How often each door's look-up found somebody who is nobody, and at the end one that no door is known for: each PC's
/// own.
static HIDDEN: [AtomicU64; COUNT + 1] = [const { AtomicU64::new(0) }; COUNT + 1];
/// How often a missile asked for what drew it away, whoever X4 found: 0, and no missile was drawn away.
static DECOY_ASKS: AtomicU64 = AtomicU64::new(0);

/// The fact of X4's call `n`.
const fn call_at(n: usize) -> facts::Site {
    let target = if jump_of(n) == 2 { FIND_CONTAINER } else { FIND };
    facts::Site::new(place(n).0, &[], None, target, SiteKind::Call, 0)
}

/// Which of our jumps call `n` goes to.
const fn jump_of(n: usize) -> usize {
    (n >= COUNT - CONTAINER_CALLS.len()) as usize
        + (n >= COUNT - CONTAINER_CALLS.len() - DECOY_CALLS.len()) as usize
}

/// Where call `n` stands, and whose it is.
const fn place(n: usize) -> (u32, usize) {
    let goods = SCRIPT_CALLS.len();
    let places = goods + GOODS_CALLS.len();
    let guns = places + PLACE_CALLS.len();
    let missiles = guns + GUN_CALLS.len();
    let decoys = missiles + MISSILE_CALLS.len();
    let containers = decoys + DECOY_CALLS.len();
    if n < goods {
        (SCRIPT_CALLS[n], SCRIPTS)
    } else if n < places {
        (GOODS_CALLS[n - goods], GOODS)
    } else if n < guns {
        (PLACE_CALLS[n - places], PLACES)
    } else if n < missiles {
        (GUN_CALLS[n - guns], GUNS)
    } else if n < decoys {
        (MISSILE_CALLS[n - missiles], MISSILES)
    } else if n < containers {
        (DECOY_CALLS[n - decoys], DECOYS)
    } else {
        (CONTAINER_CALLS[n - containers], GOODS)
    }
}

/// The call that returns to `back`; `COUNT`: none of ours.
fn call_before(back: Address) -> usize {
    let at = image::rva900_of(Address::new(back.value().wrapping_sub(CALL)));
    CALLS.iter().position(|call| call.rva as usize == at).unwrap_or(COUNT)
}

/// What the door whose call returns to `back` answers where X4 found `object`.
fn answer(object: Address, back: Address) -> Address {
    let from = cost::begins();
    let is_gone = !object.is_null() && super::is_gone(object);
    if is_gone {
        HIDDEN[call_before(back)].fetch_add(1, Relaxed);
    }
    cost::ends(cost::AT_A_DOOR, from);
    if is_gone && super::is_on() { Address::NULL } else { object }
}

/// X4's `Find` at a door.
extern "C" fn find(map: Address, id: u64, wish: u32, back: Address) -> Address {
    let Some((find, _)) = FOUND.get() else { return Address::NULL };
    let object = find(map, id, wish);
    if wish & OBJECT == 0 { object } else { answer(object, back) }
}

/// X4's `Find` where a missile asks for what drew it away.
extern "C" fn find_decoy(map: Address, id: u64, wish: u32, back: Address) -> Address {
    DECOY_ASKS.fetch_add(u64::from(id != 0), Relaxed);
    find(map, id, wish, back)
}

/// X4's `FindContainer` at a door.
extern "C" fn find_container(id: u64, back: Address) -> Address {
    FOUND.get().map_or(Address::NULL, |(_, find)| answer(find(id), back))
}

x4::return_address_hook!(x4dead_find, find, 3);
x4::return_address_hook!(x4dead_find_decoy, find_decoy, 3);
x4::return_address_hook!(x4dead_find_container, find_container, 1);

/// The number `id` as a script's value finds it: null for nobody, and for who is gone.
pub(super) fn named(map: Address, id: u64) -> Address {
    FOUND.get().map_or(Address::NULL, |(find, _)| find(map, id, OBJECT))
}

/// Our function behind jump `jump`.
fn ours(jump: usize) -> Code {
    let entries = [x4dead_find, x4dead_find_decoy, x4dead_find_container];
    Code::of::<unsafe extern "C" fn()>(entries[jump])
}

/// Jump `jump`, in reach of each call that goes there.
fn stub(jump: usize) -> Option<Stub<PAGE>> {
    let calls = || (0..COUNT).filter(|n| jump_of(*n) == jump);
    let first = calls().next()?;
    calls().for_each(|n| SITES[n].aim_call(&CALLS[n], c"dead_objects", None));
    let is_near = |start| calls().all(|n| SITES[n].reaches(start));
    let made = STUBS[jump].get().or_else(|| Stub::near(&CALLS[first], ours(jump), is_near));
    STUBS[jump].set(made);
    made
}

/// All calls become ours; false: not all of them, and none is.
pub(super) fn take() -> bool {
    if SITES.iter().all(Site::installed) {
        return true;
    }
    let find = image::address(FIND).as_c_fn::<Find>();
    let container = image::address(FIND_CONTAINER).as_c_fn::<FindContainer>();
    FOUND.set(find.zip(container));
    let is_taken = FOUND.get().is_some()
        && (0..JUMPS).all(|jump| {
            let Some(stub) = stub(jump) else { return false };
            (0..COUNT).filter(|n| jump_of(*n) == jump).all(|n| {
                SITES[n].aim_call(&CALLS[n], c"dead_objects", Some(stub.code()));
                SITES[n].reaches(stub.code()) && SITES[n].install()
            })
        });
    if !is_taken {
        put_back();
    }
    is_taken
}

/// One of them after the other, a step each, is read again: it is still ours.
pub(super) fn is_ours(tick: u64) -> bool {
    SITES[(tick % COUNT as u64) as usize].owned()
}

/// X4's calls as they were; false: one did not go back.
pub(super) fn put_back() -> bool {
    SITES.iter().fold(true, |is_back, site| (!site.installed() || site.restore()) && is_back)
}

/// A session begins.
pub(super) fn forget() {
    HIDDEN.iter().chain([&DECOY_ASKS]).for_each(|count| count.store(0, Relaxed));
}

/// `dead_asked`, `dead_goods`, `dead_places`, `dead_decoys`, `dead_missiles`, `dead_guns`: how often a script's
/// question, an entry of a container's, a zone's place, a missile's flight, the list of missiles behind an object and a gun
/// found somebody who is nobody; each PC's own. `dead_decoy_asks`: how often a missile asked for what drew it away at all.
pub(super) fn fields(row: &mut Row<'_>) {
    let mut sums = [0; KINDS];
    for (n, count) in HIDDEN.iter().enumerate() {
        sums[if n < COUNT { place(n).1 } else { SCRIPTS }] += count.load(Relaxed);
    }
    let names = ["dead_asked", "dead_goods", "dead_places", "dead_decoys", "dead_missiles", "dead_guns"];
    for (name, sum) in names.into_iter().zip(sums) {
        row.u64(name, sum);
    }
    row.u64("dead_decoy_asks", DECOY_ASKS.load(Relaxed));
}

/// The door at `at` met somebody who is nobody, and a test's question went round it.
pub(super) fn met(at: u32) {
    let nth = CALLS.iter().position(|call| call.rva == at).unwrap_or(COUNT);
    HIDDEN[nth].fetch_add(1, Relaxed);
}

/// `body` with each door that met somebody who is nobody: where it stands (0: not known), and how often.
pub(super) fn each_met(mut body: impl FnMut(u32, u64)) {
    for (n, count) in HIDDEN.iter().enumerate() {
        let count = count.load(Relaxed);
        if count != 0 {
            body(CALLS.get(n).map_or(0, |call| call.rva), count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each call stands in the list once, in a kind's own order, and goes to the function X4 calls there.
    #[test]
    fn every_call_has_its_door() {
        let kinds = [
            &SCRIPT_CALLS[..],
            &GOODS_CALLS,
            &PLACE_CALLS,
            &GUN_CALLS,
            &MISSILE_CALLS,
            &DECOY_CALLS,
            &CONTAINER_CALLS,
        ];
        assert_eq!(kinds.iter().map(|kind| kind.len()).sum::<usize>(), COUNT);
        assert!(kinds.iter().all(|kind| kind.is_sorted_by(|a, b| a < b)));
        for (n, call) in CALLS.iter().enumerate() {
            let target = if CONTAINER_CALLS.contains(&call.rva) { FIND_CONTAINER } else { FIND };
            assert_eq!((call.rva, call.target), (place(n).0, target));
            assert_eq!(CALLS.iter().filter(|other| other.rva == call.rva).count(), 1);
        }
    }

    /// The calls that count a zone's users are X4's own.
    #[test]
    fn whoever_lets_go_finds() {
        let left = [0x00cc_9bcf, 0x00cc_9c0f, 0x0106_6545, 0x010a_7fdc];
        assert!(CALLS.iter().all(|call| !left.contains(&call.rva)));
    }
}
