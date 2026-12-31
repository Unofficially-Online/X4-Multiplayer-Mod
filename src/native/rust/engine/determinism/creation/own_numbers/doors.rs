//! The four places in X4 where numbers are taken and given back, and where a page's exchange offers are made: a jump at
//! each entry leads here, and X4's own code goes on behind it.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{account_table, event_source::function::POST_EVENT, memory, order_registry};
use x4::facts::Global;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, mem};

use super::bank::{self, Bank};
use super::{exchange, watch};
use crate::determinism::creation::id_maps::x4_needs::BANK_BYTES;
use crate::determinism::navigation::nav_local_hold;
use crate::perf::{fight_move::batch, sector_owner::numbers};
use crate::players::factions::faction_present;

/// X4's lists: orders and what shares their numbers, accounts.
pub(crate) static LISTS: [&Global; 2] = [&order_registry::global::INSTANCE, &account_table::global::INSTANCE];
/// The place of the first in what is kept for each.
pub(crate) const ORDERS: usize = 0;
/// That of the second.
pub(super) const ACCOUNTS: usize = 1;
/// A list's critical section.
pub(crate) const LOCK: usize = 0x10;

/// How often a page asked for the offers of an exchange.
static PAGES: AtomicU64 = AtomicU64::new(0);
/// How often an apply did: the same on every PC.
static APPLIES: AtomicU64 = AtomicU64::new(0);

/// The session ends: no look puts the own banks in again.
static LEFT: AtomicBool = AtomicBool::new(false);
/// Own numbers of each list somebody still had when the session ended.
static OWN_LEFT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// X4's functions the doors stand in front of.
const SITES: usize = 4;
/// `AutoIDMap::EnsureFreeSlots(map)`, before each insert, under the list's lock.
const GROW: usize = 0;
/// `AutoIDMap::Insert(map, object, number, place)`, under the list's lock.
const TAKE: usize = 1;
/// `AutoIDMap::Remove(map, handle)`, which takes the lock itself.
const REMOVE: usize = 2;
/// The offers of an exchange between two ships, from the player's object, into a list of the caller's.
const EXCHANGE: usize = 3;

/// See `GROW`.
type GrowFn = extern "C" fn(Address) -> u8;
/// See `TAKE`.
type TakeFn = extern "C" fn(Address, usize, u32, usize) -> u64;
/// See `REMOVE`.
type RemoveFn = extern "C" fn(Address, u64) -> u8;
/// See `EXCHANGE`.
type ExchangeFn = extern "C" fn(Address, usize, usize, usize) -> usize;
/// X4's allocator: bytes, three words nobody reads, the alignment.
type AllocateFn = extern "C" fn(usize, u64, u64, u64, u32) -> usize;

/// One function's entry.
struct Spec {
    /// Its 9.00 RVA.
    rva: u32,
    /// Whole instructions moved to our page, without a relative operand.
    len: usize,
    /// SHA-256 of its first 16 bytes, 9.00 and 634655.
    digests: [&'static CStr; 2],
}

/// In the order of the constants above.
#[rustfmt::skip]
const SPECS: [Spec; SITES] = [
    Spec { rva: 0x47d1c0, len: 5, digests: [c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657"; 2] },
    Spec { rva: 0x47d050, len: 8, digests: [c"db9b43e737db330ead4dbaeaaeff7cfec16582122536b82d4f4e19c89c28c39d"; 2] },
    Spec { rva: 0x47ac00, len: 5, digests: [c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780"; 2] },
    Spec { rva: 0x72e920, len: 5, digests: [c"abd86f450e8dc528805d621bd96b489a0a0181a930eac61b19a29878d8823e2b"; 2] },
];

/// The doors' jumps and X4's first instructions.
type Page = CodePage<4096>;
/// Between two entries on the page.
const STRIDE: u32 = 64;
/// From an entry's jump to X4's moved instructions.
const BACK: u32 = 16;

/// One prepared entry.
#[derive(Clone, Copy)]
struct Site {
    /// X4's bytes (the first `len` of the spec).
    original: [u8; 8],
    /// Our jump, filled up to `len`.
    jump: [u8; 8],
}

/// Prepared once; the page is never written again after a call can reach it.
static DOORS: Cell<Option<(Page, [Site; SITES])>> = Cell::new(None);
/// The entries hold our jumps.
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// What stands behind entry `i`.
fn door(i: usize) -> Code {
    match i {
        GROW => Code::of::<GrowFn>(grow),
        TAKE => Code::of::<TakeFn>(take),
        REMOVE => Code::of::<RemoveFn>(remove),
        _ => Code::of::<ExchangeFn>(offers),
    }
}

/// The jump to entry `i` on `page`, when it is near enough.
fn jump(page: Page, i: usize) -> Option<[u8; 8]> {
    let rel = patch::rel32(image::address(SPECS[i].rva), page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut bytes = [0xcc; 8];
    bytes[..5].copy_from_slice(&patch::jump_bytes(rel));
    Some(bytes)
}

/// X4's bytes at every entry, the page and the jumps.
fn prepare() -> Option<(Page, [Site; SITES])> {
    let mut sites = [Site { original: [0; 8], jump: [0; 8] }; SITES];
    for (site, spec) in sites.iter_mut().zip(&SPECS) {
        let bytes =
            Some(spec.rva).filter(|&rva| image::mapped(rva)).map(image::address)?.read::<[u8; 16]>()?;
        if !spec.digests.iter().any(|digest| mem::hash_ok(&bytes, digest)) {
            return None;
        }
        site.original.copy_from_slice(&bytes[..8]);
    }
    let page = Page::near(&POST_EVENT, |page| (0..SITES).all(|i| jump(page, i).is_some()))?;
    for (i, site) in sites.iter_mut().enumerate() {
        site.jump = jump(page, i)?;
    }
    let written = page.write(|w| {
        sites.iter().zip(&SPECS).enumerate().all(|(i, (site, spec))| {
            let offset = i as u32 * STRIDE;
            w.jump(offset, door(i))
                && w.trampoline(
                    offset + BACK,
                    &site.original[..spec.len],
                    image::address(spec.rva).offset(spec.len),
                )
        })
    });
    written.then_some((page, sites))
}

/// X4's code is as known and the page is there.
pub(super) fn prepared() -> bool {
    if DOORS.get().is_none() {
        DOORS.set(prepare());
    }
    DOORS.get().is_some()
}

/// Our jumps into the entries (`install`), or X4's bytes back; all or none.
pub(super) fn put_in(install: bool) -> bool {
    LEFT.store(!install, Relaxed); // also when the doors still stand from the session before
    if INSTALLED.load(Acquire) == install {
        return true;
    }
    let Some((_, sites)) = DOORS.get() else {
        return false;
    };
    let Some(frozen) = patch::freeze() else {
        return false;
    };
    let base = Address::new(image::base() as usize);
    let swap = |i: usize, install: bool| {
        let (site, len) = (&sites[i], SPECS[i].len);
        let (old, new) = if install { (&site.original, &site.jump) } else { (&site.jump, &site.original) };
        patch::swap_block(base, SPECS[i].rva, &old[..len], &new[..len])
    };
    let done = (0..SITES).take_while(|&i| swap(i, install)).count();
    let ok = done == SITES;
    if ok {
        INSTALLED.store(install, Release);
    } else {
        for i in 0..done {
            swap(i, !install);
        }
    }
    frozen.thaw();
    ok
}

/// X4's own code of entry `i`.
fn original(i: usize) -> Address {
    let (page, _) = DOORS.get().expect("own_numbers: page");
    page.address_at(i as u32 * STRIDE + BACK).expect("own_numbers: moved instructions")
}

/// Which of the lists `map` is; None: another one of X4's.
pub(crate) fn list_of(map: Address) -> Option<usize> {
    LISTS.iter().position(|list| image::load_global(list) == map)
}

/// Memory for a bank, from X4; 0: none.
pub(crate) fn new_bank() -> usize {
    memory::function::ALLOCATE.as_c_fn::<AllocateFn>()(BANK_BYTES, 0, 0, 0, 16)
}

/// This thread draws or runs a page: no other PC does the same in this step. What an apply does, and what the gate's
/// own frame asks for, is the simulation's. Asked inside the list's lock, so by the plain name of the thread: nobody
/// waits for a turn there.
fn is_look() -> bool {
    if exchange::is_open() || gate::on_hud_thread() {
        return true;
    }
    nav_local_hold::own_phase() && !(gate::is_frame_thread() && faction_present::step_works())
}

/// A step runs, and this thread neither runs it nor moves ships for it: nobody but a look is known to want a number there,
/// and `is_look` did not know this one. Asked inside the same lock.
fn is_elsewhere() -> bool {
    gate::boot_phase() == 3 && !gate::is_frame_thread() && !batch::participating()
}

/// This PC's own numbers in the list `list`: those of looks and those of owned sectors.
fn bank_in(list: usize) -> &'static Bank {
    &numbers::own(list).bank
}

/// The own bank is in the list `list` at `map`, and has a free number. Under the list's lock.
fn is_ready(list: usize, map: Address) -> bool {
    if LEFT.load(Relaxed) {
        return false;
    }
    let bank = bank_in(list);
    if !bank.is_in(map) && list == ORDERS {
        exchange::forget(); // their numbers were of a bank that is gone
    }
    bank.put_in(map, new_bank) && bank.has_free()
}

/// Before an insert X4 makes sure that the list has free numbers, and adds a bank when it has few. Owned work and a look
/// never make the shared list longer; they make sure of the own one.
pub(crate) extern "C" fn grow(map: Address) -> u8 {
    let list = list_of(map);
    if list.is_some_and(|list| numbers::has_one(list, map)) {
        return 1;
    }
    if super::is_on()
        && let Some(list) = list.filter(|_| is_look())
    {
        if is_ready(list, map) {
            return 1;
        }
        watch::full();
    }
    original(GROW).as_c_fn::<GrowFn>().expect("grow")(map)
}

/// X4 gives `object` the number at `place`, the first free one of the shared list; owned work and a look get an own one.
pub(crate) extern "C" fn take(map: Address, object: usize, number: u32, place: usize) -> u64 {
    let insert = original(TAKE).as_c_fn::<TakeFn>().expect("take");
    let Some(list) = list_of(map) else {
        return insert(map, object, number, place);
    };
    let own =
        |number: u32, place: &bank::Place| insert(map, object, number, core::ptr::from_ref(place) as usize);
    if let Some(handle) = numbers::take(list, map, object, own) {
        return handle;
    }
    let look = is_look();
    if look
        && super::is_on()
        && let Some(handle) = bank_in(list).take(map, own)
    {
        watch::own_taken(handle, exchange::is_open());
        return handle;
    }
    let handle = insert(map, object, number, place);
    numbers::given(list, handle);
    watch::shared(list, watch::TAKEN, handle, look);
    if !look && is_elsewhere() {
        watch::elsewhere(handle);
    }
    handle
}

/// An object gives its number back: to the list it came from, whoever does it. A shared one is laid aside while sectors
/// have owners: it is back in its list when every PC has told it.
pub(crate) extern "C" fn remove(map: Address, handle: u64) -> u8 {
    let remove = original(REMOVE).as_c_fn::<RemoveFn>().expect("remove");
    let Some(list) = list_of(map) else {
        return remove(map, handle);
    };
    let aside = numbers::lays_aside(list);
    X4Lock::at(map.offset(LOCK)).plain(|| {
        let removed = numbers::own(list).give_back(map, handle, aside, || remove(map, handle));
        match (removed != 0, bank::is_own(handle), is_look()) {
            (false, ..) | (_, true, false) => {}
            (_, true, true) => watch::own_given(),
            (_, _, look) if !aside => watch::shared(list, watch::GIVEN, handle, look),
            (.., look) => watch::by_look(watch::GIVEN, handle, look),
        }
        removed
    })
}

/// The offers of an exchange between two ships: an apply finds and leaves the list of the applies, everybody else the
/// pages' one.
extern "C" fn offers(player: Address, out: usize, ship: usize, partner: usize) -> usize {
    let ask = original(EXCHANGE).as_c_fn::<ExchangeFn>().expect("offers");
    if faction_present::is_applying() {
        APPLIES.fetch_add(1, Relaxed);
        return ask(player, out, ship, partner);
    }
    PAGES.fetch_add(1, Relaxed);
    let map = image::load_global(LISTS[ORDERS]);
    if !super::is_on() || !X4Lock::at(map.offset(LOCK)).plain(|| is_ready(ORDERS, map)) {
        return ask(player, out, ship, partner);
    }
    exchange::with_pages(player.offset(exchange::WORDS), || ask(player, out, ship, partner))
}

/// At the gate's stop, while the doors are still ours: the numbers of the pages' offers are free again and the own banks
/// go out of X4's lists, which it lays anew at the next load. The offers themselves, some 100 bytes each, and the
/// banks' memory stay behind: any thread can end a session, and X4's own way to end an offer is the frame thread's.
pub(super) fn leave() {
    LEFT.store(true, Relaxed);
    let orders = image::load_global(LISTS[ORDERS]);
    exchange::offers().for_each(|number| {
        remove(orders, number);
    });
    exchange::forget();
    for (list, at) in LISTS.iter().enumerate() {
        let map = image::load_global(at);
        if !map.is_null() {
            let used = X4Lock::at(map.offset(LOCK)).plain(|| bank_in(list).take_out(map));
            OWN_LEFT[list].store(used.into(), Relaxed);
        }
    }
}

/// `pages`, `applies`: who asked for the offers of an exchange, and how often. `own_left`, at the stop: own numbers of
/// orders:accounts somebody still had besides the pages' offers.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pages", PAGES.load(Relaxed)).u64("applies", APPLIES.load(Relaxed));
    row.key("own_left")
        .append_u64(OWN_LEFT[0].load(Relaxed))
        .append_text(":")
        .append_u64(OWN_LEFT[1].load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each jump is one write of 16 bytes, and so is its way back.
    #[test]
    fn every_door_is_one_write() {
        assert!(SPECS.iter().all(|spec| spec.rva % 16 == 0 && (5..=8).contains(&spec.len)));
    }
}
