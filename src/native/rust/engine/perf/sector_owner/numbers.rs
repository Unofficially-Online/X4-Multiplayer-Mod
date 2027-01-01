//! Numbers an owned sector's work takes from what all PCs share: those of orders, trades, build tasks and construction
//! plans, those of accounts, and the code in the name of a new ship or person. The owner takes many of them where the
//! other PCs take none. So while such work runs (`local::here`) they come from this PC's own part of the same lists.
//! A shared number given back is laid aside, whoever gives it back: an order of a ship that dies in such a sector ended
//! long ago on the owner and ends with the ship on the others. Every PC tells which numbers it has laid aside
//! (`records`), and one that all PCs have told goes back to the shared list, in the same step and order everywhere: the
//! shared lists stay the same on every PC. While somebody joins nobody owns a sector, and what is given back goes back at
//! once (`part`), in the same steps everywhere; whoever joins gets the same lists (`joiners`), or stays apart: then it
//! stays so.
//! AN ORDER THAT IS MADE ANEW GOES ON, whoever has ended it since. Its owner writes a ship's orders down, and 8 to 12 steps
//! later every PC makes them anew. Its own pilot goes on meanwhile: an order done by then had its number laid aside on that PC
//! alone, which gave the new one a number of its own, and the others kept the old one. No round of a meeting could make
//! such a ship alike (`equal`). MEASURED: hl12-loop (0512) opened loud at 6,680 and 9,140 with three and two such ships;
//! docks12-land1 parted in 2,593, the step 4f709 crossed in with one. So whatever an owner's list names is in use again on
//! every PC in its step (`Own::goes_on`), and what a PC told of it before does not count.
//! X4's doors to the lists and this PC's own bank in each are `creation::own_numbers`: a page or the picture takes from
//! that bank, too. The door to the name codes is here.
//! WHOSE CODE A THING HAS follows its runtime ID, which X4 gives it first (`runtime_ids`): what one PC alone makes has both
//! from its own part. It went by the owned sector's work on the frame thread alone. What X4's region thread makes beside it, a
//! wreck or a rock on the owner's PC, had a runtime ID of its own, but moved X4's one counter on that PC alone. From then on
//! every new ship and station had another code on each, and another `seed`: X4 makes that out of the code. MEASURED in
//! words-0503-near: ships made up to step 960 have one code on both PCs, all made from 1,130 on have two; by 1,100 one PC alone
//! had given one such number (`sown_ids_beside`). That this moved the counter is INFERENCE, for no log had the counter.
//! `sown_no_shared` is that counter: the same on every PC. `sown_no_looks`: codes a thing got from this PC's part by its number
//! alone. `sown_no_lost`: codes for which nobody knew what is being made; X4's counter gave them. MUST STAY 0.
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::ai_order;
use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, mem, stack};

use super::local;
use super::records::Numbers;
use crate::determinism::attention::view_points;
use crate::determinism::creation::id_maps::x4_needs::{
    BANK_ARRAY, BANK_SLOTS, GROUP_FLAGS, GROUP_GENERATIONS, HEAD, INSERTS, SLOT_BITS,
};
use crate::determinism::creation::own_numbers::bank::{self, Bank, empty, line_up, with};
pub(super) use crate::determinism::creation::own_numbers::bank::{
    FIRST, GENERATIONS, LAST, OWN_BANK, OWN_FIRST, OWN_LAST, Place, UNUSED, USED, Words, bank_of, entry,
    generation, group, in_use, is_own,
};
use crate::determinism::creation::own_numbers::doors::{LISTS, ORDERS, grow, list_of, remove, take as give};
pub(super) use crate::determinism::creation::own_numbers::doors::{LOCK, new_bank};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::determinism::scripts::md::script_rng;
use crate::perf::fight_move::owned;

/// X4's list of the numbers of its mass traffic (`of_traffic`).
const TRAFFIC: u32 = 0x6cf_1930;
/// X4's counter of name codes.
const CODE_COUNTER: u32 = 0x38f0ae8;
/// This PC's own codes begin here, a part for each slot: half of X4's 2^24 is far beyond what a game hands out.
const CODES_FROM: u32 = 0x80_0000;
/// The codes of one slot's part.
const CODES_EACH: u32 = 0x4_0000;
/// So many are left for each step of the game before somebody joined.
const CODES_A_STEP: u64 = 4;
/// Of the sums of the lists, "X4LNUMBR".
const DOMAIN: u64 = 0x5834_4c4e_554d_4252;

/// The numbers of the banks all PCs share, and 0.
const SHARED: usize = OWN_FIRST as usize;
/// In a number's mark: it is laid aside here.
const LAID: u8 = 0x80;

/// What this PC keeps beside one of X4's lists.
pub(crate) struct Own {
    /// Its own numbers.
    pub(crate) bank: Bank,
    /// The words of the shared numbers laid aside.
    aside: Cell<Words>,
    /// The first of these that this PC has not told the others yet; 0: none. They stand in the order they came.
    untold: AtomicU32,
    /// Which slots have told that they laid a number aside, a bit each.
    told: Cell<[u8; SHARED]>,
    /// `LAID`, and below it how often an owner's list has named the number (`goes_on`), counted round: the same on every PC.
    marks: Cell<[u8; SHARED]>,
    /// What is given back goes to the shared list at once: nobody owns a sector, or the lists are not the same everywhere.
    parted: AtomicBool,
}

impl Own {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self {
            bank: Bank::new(),
            aside: Cell::new([0; 8]),
            untold: AtomicU32::new(0),
            told: Cell::new([0; SHARED]),
            marks: Cell::new([0; SHARED]),
            parted: AtomicBool::new(false),
        }
    }

    /// X4 has made its list anew: nothing is laid aside.
    fn forget(&self) {
        self.parted.store(false, Relaxed);
        self.aside.set([0; 8]);
        self.untold.store(0, Relaxed);
        self.told.with_mut(|told| told.fill(0));
        self.marks.with_mut(|marks| marks.fill(0));
    }

    /// See `Bank::put_in`.
    pub(super) fn put_in(&self, map: Address, memory: impl FnOnce() -> usize) -> bool {
        self.bank.put_in(map, memory)
    }

    /// See `Bank::anew`.
    pub(super) fn own_anew(&self, map: Address) {
        self.bank.anew(map);
    }

    /// Something is laid aside here.
    pub(super) fn has_aside(&self) -> bool {
        self.aside.get()[FIRST] != 0
    }

    /// Put the free shared numbers of `map` into rising order and give them all one count of reuse, later than any that was
    /// given: from then on the list depends on nothing but which numbers are in use. `to`: how many banks the list has and
    /// that count, from the PC that saved; None: this PC's own. What it was; None: that cannot be, and nothing is changed but
    /// for banks more.
    pub(super) fn even_out(
        &self,
        map: Address,
        to: Option<[u32; 2]>,
        memory: impl Fn() -> usize,
    ) -> Option<[u32; 2]> {
        let words = map.offset(INSERTS);
        let mut shared = words.load_plain::<Words>();
        let there = banks(map);
        let [wanted, count] = to.unwrap_or([there, shared[GENERATIONS] + 1]);
        let numbers = |bank: u32| bank * BANK_SLOTS + 1..=(bank + 1) * BANK_SLOTS;
        let is_empty = |bank: u32| numbers(bank).all(|number| !in_use(map, number));
        let fits = (1..=OWN_BANK as u32).contains(&wanted) && (wanted..there).all(is_empty);
        let generation = u16::try_from(count).ok().filter(|_| fits && !self.has_aside())?;
        for bank in there..wanted {
            let new = Some(memory()).filter(|&new| new != 0)?;
            empty(new);
            bank_at(map, bank).store_plain::<usize>(new);
        }
        (wanted..there).for_each(|bank| bank_at(map, bank).store_plain::<usize>(0));
        let [first, last, unused, used] = line_up(map, 1..=wanted * BANK_SLOTS, Some(generation));
        shared[FIRST] = first;
        shared[LAST] = last;
        shared[UNUSED] = unused;
        shared[USED] = used;
        shared[GENERATIONS] = count;
        words.store_plain::<Words>(shared);
        Some([wanted, count])
    }

    /// One number for what all PCs have alike of `map`: the shared numbers in use, each with its count of reuse and what X4
    /// says of it (a trade has a bit more), and the free ones as they come.
    pub(super) fn sum(&self, map: Address) -> u64 {
        let there = banks(map);
        let with = |sum: u64, number: u32, free: u64| {
            let (group, which) = group(map, number);
            let bits = u64::from(group.offset(GROUP_FLAGS).load_plain::<u32>() >> (0x10 + which * 4) & 0xf);
            let bits = if free == 0 { bits } else { 0 };
            let count = u64::from(generation(map, number));
            lockstep::mix(sum ^ (free << 63 | bits << 48 | count << 32 | u64::from(number)))
        };
        let used = (1..=there * BANK_SLOTS).filter(|&number| in_use(map, number));
        let sum = used.fold(lockstep::mix(DOMAIN ^ u64::from(there)), |sum, number| with(sum, number, 0));
        let shared = map.offset(INSERTS).load_plain::<Words>();
        let mut next = shared[FIRST];
        let free = core::iter::from_fn(|| {
            let own = next;
            (own != 0).then(|| {
                [_, next] = entry(map, own).load_plain::<[u32; 2]>();
                own
            })
        });
        free.take(shared[UNUSED] as usize).fold(sum, |sum, number| with(sum, number, 1))
    }

    /// See `Bank::take`.
    pub(super) fn take(&self, map: Address, insert: impl FnOnce(u32, &Place) -> u64) -> Option<u64> {
        self.bank.take(map, insert)
    }

    /// Give `handle` back with X4's `remove`: an own number to the own list; a shared one is laid aside from the plan's
    /// first step on (`aside`), and goes to the shared list before.
    pub(crate) fn give_back(&self, map: Address, handle: u64, aside: bool, remove: impl Fn() -> u8) -> u8 {
        if let Some(removed) = self.bank.give_back(map, handle, &remove) {
            GIVEN.fetch_add(1, Relaxed);
            return removed;
        }
        if !aside {
            return remove();
        }
        let removed = with(map, &self.aside, remove);
        if removed != 0 {
            ASIDE.fetch_add(1, Relaxed);
            self.marks.with_mut(|marks| marks[bank::number(handle) as usize] |= LAID);
            let _ = self.untold.compare_exchange(0, bank::number(handle), Relaxed, Relaxed);
        }
        removed
    }

    /// The oldest numbers laid aside that this PC has not told yet, 0 after the last one; above each how often it was named.
    pub(super) fn untold(&self, map: Address) -> Numbers {
        let mut next = self.untold.load(Relaxed);
        core::array::from_fn(|_| {
            let own = next;
            if own != 0 {
                [_, next] = entry(map, own).load_plain::<[u32; 2]>();
            }
            u64::from(self.named(own as usize)) << SLOT_BITS | u64::from(own)
        })
    }

    /// These, from `untold`, are told now.
    pub(super) fn tell(&self, map: Address, numbers: &Numbers) {
        if let Some(&last) = numbers.iter().rfind(|&&number| number != 0) {
            let [_, next] = entry(map, bank::number(last)).load_plain::<[u32; 2]>();
            self.untold.store(next, Relaxed);
        }
    }

    /// How often an owner's list has named the number `at`.
    fn named(&self, at: usize) -> u8 {
        self.marks.with_mut(|marks| marks[at] & !LAID)
    }

    /// Every PC in the same step, before the orders in an owner's list are made anew: the one with the number `handle` goes on.
    /// Where it has ended since, its number is in use again, and nobody's yet. What was told of it until now is void, and so is
    /// what is on its way still (`heard`). True: it had been laid aside here.
    pub(super) fn goes_on(&self, map: Address, handle: u64) -> bool {
        let number = bank::number(handle);
        let at = number as usize;
        if at == 0 || at >= SHARED || bank_of(map, number) == 0 {
            return false;
        }
        let is_laid = self.is_laid(map, handle);
        if !is_laid && holder(map, handle).is_none() {
            return false; // it had come back on every PC
        }
        self.told.with_mut(|told| told[at] = 0);
        self.marks.with_mut(|marks| marks[at] = marks[at] & LAID | marks[at].wrapping_add(1) & !LAID);
        if is_laid {
            self.take_up(map, number);
        }
        is_laid
    }

    /// Behind `goes_on`, in the same step: the number `handle` is in use here and nobody's. The order that had it may have
    /// ended in between, with its pilot's scripts: then it is taken up again. Nobody has been told of that.
    pub(super) fn waits(&self, map: Address, handle: u64) -> bool {
        if let Some(at) = holder(map, handle) {
            return at.load_plain::<usize>() == 0;
        }
        let number = bank::number(handle);
        let is_there = number != 0 && (number as usize) < SHARED && bank_of(map, number) != 0;
        let is_untold = || {
            let mut next = self.untold.load(Relaxed);
            core::iter::from_fn(|| {
                let own = next;
                (own != 0).then(|| {
                    [_, next] = entry(map, own).load_plain::<[u32; 2]>();
                    own
                })
            })
            .any(|own| own == number)
        };
        let ends = is_there && self.is_laid(map, handle) && is_untold();
        if ends {
            self.take_up(map, number);
        }
        ends
    }

    /// The number of `handle`, of a bank that is there, is laid aside here since the order with that `handle` ended.
    fn is_laid(&self, map: Address, handle: u64) -> bool {
        let number = bank::number(handle);
        let is_laid = self.marks.with_mut(|marks| marks[number as usize] & LAID != 0);
        // X4 counts when a number is given back.
        let ended = generation(map, number).wrapping_sub(1) & 0xffff;
        is_laid && !in_use(map, number) && u64::from(ended) == handle >> SLOT_BITS & 0xffff
    }

    /// `number`, which is laid aside, is in use as before X4's Remove, and nobody's.
    fn take_up(&self, map: Address, number: u32) {
        let [_, after] = entry(map, number).load_plain::<[u32; 2]>();
        let _ = self.untold.compare_exchange(number, after, Relaxed, Relaxed);
        self.unlink(map, number);
        let (group, which) = group(map, number);
        let count = generation(map, number).wrapping_sub(1) as u16;
        group.offset(GROUP_GENERATIONS + which * 2).store_plain::<u16>(count);
        let flags = group.offset(GROUP_FLAGS);
        flags.store_plain::<u32>(flags.load_plain::<u32>() | 1 << (0x10 + which * 4));
        entry(map, number).store_plain::<usize>(0);
        AGAIN.fetch_add(1, Relaxed);
    }

    /// Slot `slot` has laid `number` aside: when it is the last one of the slots `there` (bit slot - 1), the number goes to
    /// the end of the shared list. Not when an owner's list has named it since: its order goes on. False: that cannot be, the
    /// lists are not what they should be.
    pub(super) fn heard(&self, map: Address, number: u64, slot: u32, there: u8) -> bool {
        let (at, named) = (bank::number(number) as usize, number >> SLOT_BITS);
        if at == 0 || at >= SHARED || !(1..=u8::BITS).contains(&slot) {
            return false;
        }
        if u64::from(self.named(at)) != named {
            VOID.fetch_add(1, Relaxed);
            return true;
        }
        self.told.with_mut(|told| told[at] |= 1 << (slot - 1));
        !self.have_all(at, there) || self.come_back(map, at as u32)
    }

    /// Every slot of `there` has told `number`: then it is told anew the next time.
    fn have_all(&self, number: usize, there: u8) -> bool {
        self.told.with_mut(|told| {
            let all = told[number] != 0 && told[number] & there == there;
            if all {
                told[number] = 0;
            }
            all
        })
    }

    /// Only the slots `there` tell from now on: the numbers that waited for another one go to the end of the shared list,
    /// in their order. False: as `heard`.
    pub(super) fn others_tell(&self, map: Address, there: u8) -> bool {
        (1..SHARED).filter(|&at| self.have_all(at, there)).all(|at| self.come_back(map, at as u32))
    }

    /// All numbers laid aside go to the end of the shared list, whoever has told them. False: as `heard`.
    pub(super) fn all_back(&self, map: Address) -> bool {
        self.untold.store(0, Relaxed);
        self.told.with_mut(|told| told.fill(0));
        let next = || Some(self.aside.get()[FIRST]).filter(|&number| number != 0);
        let all = core::iter::from_fn(next).all(|number| self.come_back(map, number));
        self.marks.with_mut(|marks| marks.fill(0));
        all
    }

    /// `number` is laid aside no longer. The link it stood in is as it was.
    fn unlink(&self, map: Address, number: u32) {
        let [before, after] = entry(map, number).load_plain::<[u32; 2]>();
        let mut aside = self.aside.get();
        match before {
            0 => aside[FIRST] = after,
            _ => entry(map, before).offset(4).store_plain::<u32>(after),
        }
        match after {
            0 => aside[LAST] = before,
            _ => entry(map, after).store_plain::<u32>(before),
        }
        aside[USED] = aside[USED].wrapping_add(1);
        aside[UNUSED] = aside[UNUSED].wrapping_sub(1);
        self.aside.set(aside);
        self.marks.with_mut(|marks| marks[number as usize] &= !LAID);
    }

    /// Take `number` out of those laid aside and put it to the end of the shared list, as X4's Remove would have. False:
    /// it is in use.
    fn come_back(&self, map: Address, number: u32) -> bool {
        if bank_of(map, number) == 0 || in_use(map, number) {
            return false;
        }
        let link = entry(map, number);
        self.unlink(map, number);
        CAME_BACK.fetch_add(1, Relaxed);

        let words = map.offset(INSERTS);
        let mut shared = words.load_plain::<Words>();
        link.store_plain::<[u32; 2]>([shared[LAST], 0]);
        match shared[LAST] {
            0 => shared[FIRST] = number,
            last => entry(map, last).offset(4).store_plain::<u32>(number),
        }
        shared[LAST] = number;
        shared[USED] = shared[USED].wrapping_sub(1);
        shared[UNUSED] = shared[UNUSED].wrapping_add(1);
        shared[GENERATIONS] = shared[GENERATIONS].max(generation(map, number));
        words.store_plain::<Words>(shared);
        true
    }
}

/// Where the memory of the bank `bank` stands in `map`.
fn bank_at(map: Address, bank: u32) -> Address {
    map.offset(BANK_ARRAY + bank as usize * 8)
}

/// How many banks all PCs share in `map`: X4 takes one after the other.
fn banks(map: Address) -> u32 {
    let is_there = |&bank: &u32| bank_at(map, bank).load_plain::<usize>() != 0;
    (0..OWN_BANK as u32).take_while(is_there).count() as u32
}

/// Where the list says who has the number `handle`. None: nobody has it.
fn holder(map: Address, handle: u64) -> Option<Address> {
    let number = handle as u32 & ((1 << SLOT_BITS) - 1);
    let is_there = number != 0 && bank_of(map, number) != 0 && in_use(map, number);
    let same = is_there && u64::from(generation(map, number)) == handle >> SLOT_BITS & 0xffff;
    same.then(|| entry(map, number))
}

/// `object` has the number `handle` from now on; 0: nobody, though the number is not free. False: it was nobody's.
pub(super) fn hand_on(map: Address, handle: u64, object: usize) -> bool {
    holder(map, handle).map(|at| at.store_plain::<usize>(object)).is_some()
}

/// One for each of `LISTS`.
static OWN: [Own; 2] = [const { Own::new() }; 2];
/// This PC's next name code; 0: none taken yet.
static CODE: AtomicU32 = AtomicU32::new(0);

/// The number the next order X4 makes is to have. 0: the next free one, `OWN_NEXT`: one of this PC's own, else this one,
/// which stands (`stand`).
static NEXT: AtomicU64 = AtomicU64::new(0);
/// See `NEXT`.
pub(super) const OWN_NEXT: u64 = u64::MAX;

/// The step in which X4 gave each of the shared numbers of orders last; 0: none in this session.
static GIVEN_IN: [AtomicU32; SHARED] = [const { AtomicU32::new(0) }; SHARED];
/// Numbers taken from the own lists.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Own numbers given back.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Shared numbers laid aside.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// Those that went back to the shared lists: the same on every PC.
static CAME_BACK: AtomicU64 = AtomicU64::new(0);
/// Numbers of orders that had ended here and were in an owner's list: in use again. Each PC's own.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Numbers a PC had told before such a list named them: the same on every PC.
static VOID: AtomicU64 = AtomicU64::new(0);
/// Own name codes.
static CODES: AtomicU64 = AtomicU64::new(0);
/// Those of things that are this PC's own by their runtime IDs, outside of an owned sector's work.
static BY_NUMBER: AtomicU64 = AtomicU64::new(0);
/// X4's four functions that ask for a code (9.00): for a person, an object, a space (a zone), and a sun or planet.
const MAKERS: [core::ops::Range<u32>; 4] =
    [0x55_1fc0..0x55_22ab, 0x6c_a950..0x6c_ab35, 0x7e_bf30..0x7e_c0a8, 0xd5_4cc0..0xd5_4de6];
/// `BY_NUMBER` by whose code it is: one for each of `MAKERS`.
static BY_MAKER: [AtomicU64; MAKERS.len()] = [const { AtomicU64::new(0) }; MAKERS.len()];
/// Those of things a script makes. It may keep the thing and ask for its code, and most scripts run on every PC.
static BY_SCRIPT: AtomicU64 = AtomicU64::new(0);
/// Codes for which nobody knew what is being made. MUST STAY 0.
static LOST: AtomicU64 = AtomicU64::new(0);
/// The shared lists are not the same on every PC any longer (`part`).
/// The own lists could not be used: X4's code is not as known, a bank is taken, or no number is left. The session ends.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// What this PC keeps beside the list `list`.
pub(crate) fn own(list: usize) -> &'static Own {
    &OWN[list]
}

/// This PC's own bank is in `map`, all free when it was not. False: X4 uses that bank itself, or there is no memory.
pub(super) fn own_bank(map: Address) -> bool {
    list_of(map).is_some_and(|list| OWN[list].put_in(map, new_bank))
}

/// X4's maker of name codes.
type NameFn = extern "C" fn(u32) -> u64;

/// Its 9.00 RVA.
const NAME: u32 = 0x6ea780;
/// Whole instructions moved to our page, without a relative operand.
const LENGTH: usize = 5;
/// SHA-256 of its first 16 bytes, 9.00 and 634655.
const DIGESTS: [&CStr; 2] = [
    c"82b0a2dc4247b9ee9b66f876722c52db07b82e1304480314a5ca702bb8d49780",
    c"1ad664d3fa7a7412e2f13330e3d6d54b280e0b3fe1617b8f3997e027a3cabbe3",
];

/// The hook's jump and X4's first instructions.
type Page = CodePage<4096>;
/// From the jump to X4's moved instructions.
const BACK: u32 = 16;

/// Prepared once: the page, which is never written again after a call can reach it, X4's bytes and our jump.
static HOOK: Cell<Option<(Page, [[u8; LENGTH]; 2])>> = Cell::new(None);
/// The entry holds our jump.
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// The jump to `page`, when it is near enough.
fn jump(page: Page) -> Option<[u8; LENGTH]> {
    let rel = patch::rel32(image::address(NAME), page.address_at(0)?);
    i32::try_from(rel).ok().map(|_| patch::jump_bytes(rel))
}

/// X4's bytes at the entry, the page and the jump.
fn prepare() -> Option<(Page, [[u8; LENGTH]; 2])> {
    let bytes = Some(NAME).filter(|&rva| image::mapped(rva)).map(image::address)?.read::<[u8; 16]>()?;
    if !DIGESTS.iter().any(|digest| mem::hash_ok(&bytes, digest)) {
        return None;
    }
    let mut original = [0; LENGTH];
    original.copy_from_slice(&bytes[..LENGTH]);
    let page = Page::near(&POST_EVENT, |page| jump(page).is_some())?;
    let ours = jump(page)?;
    let written = page.write(|w| {
        w.jump(0, Code::of::<NameFn>(name))
            && w.trampoline(BACK, &original, image::address(NAME).offset(LENGTH))
    });
    written.then_some((page, [original, ours]))
}

/// X4's code is as known and the page is there: asked at the session's arm.
pub(crate) fn prepared() -> bool {
    if HOOK.get().is_none() {
        HOOK.set(prepare());
    }
    HOOK.get().is_some()
}

/// Our jump into the entry (`install`), or X4's bytes back.
fn exchange(install: bool) -> bool {
    if INSTALLED.load(Acquire) == install {
        return true;
    }
    let Some((_, [original, ours])) = HOOK.get() else {
        return false;
    };
    let Some(frozen) = patch::freeze() else {
        return false;
    };
    let (old, new) = if install { (&original, &ours) } else { (&ours, &original) };
    let done = patch::swap_block(Address::new(image::base() as usize), NAME, old, new);
    if done {
        INSTALLED.store(install, Release);
    }
    frozen.thaw();
    done
}

/// At the start of a step, on the frame thread: the hook is in when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && !(prepared() && exchange(true)) {
        REFUSED.store(true, Relaxed);
    }
}

/// The own numbers were asked for and could not be used: this PC would part from the others without a word.
pub(crate) fn refused() -> bool {
    REFUSED.load(Relaxed)
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    exchange(false)
}

/// Another session begins: X4's lists are made anew at its load.
pub(super) fn forget() {
    CODE.store(0, Relaxed);
    REFUSED.store(false, Relaxed);
    GIVEN_IN.iter().for_each(|given| given.store(0, Relaxed));
    OWN.iter().for_each(Own::forget);
}

/// The numbers of list `list` this PC tells now, up to eight; None: none, or fewer than eight and not `few`.
pub(super) fn to_tell(list: usize, few: bool) -> Option<Numbers> {
    let own = &OWN[list];
    if own.untold.load(Relaxed) == 0 {
        return None;
    }
    let map = image::load_global(LISTS[list]);
    let numbers = X4Lock::at(map.offset(LOCK)).plain(|| own.untold(map));
    (few || numbers.iter().all(|&number| number != 0)).then_some(numbers)
}

/// These are in this PC's message.
pub(super) fn told(list: usize, numbers: &Numbers) {
    let map = image::load_global(LISTS[list]);
    X4Lock::at(map.offset(LOCK)).plain(|| OWN[list].tell(map, numbers));
}

/// Every PC, between two steps: slot `slot` has laid these numbers of list `list` aside; the slots `there` tell theirs.
pub(super) fn heard(list: usize, slot: u32, there: u8, numbers: &Numbers) {
    if OWN[list].parted.load(Relaxed) {
        return;
    }
    with_list(list, |own, map| {
        let mut numbers = numbers.iter().filter(|&&number| number != 0);
        numbers.all(|&number| own.heard(map, number, slot, there))
    });
}

/// Every PC, between two steps: only the slots `there` (bit slot - 1) tell from now on.
pub(super) fn others_tell(there: u32) {
    for list in (0..LISTS.len()).filter(|&list| !OWN[list].parted.load(Relaxed)) {
        with_list(list, |own, map| own.others_tell(map, there as u8));
    }
}

/// Between two steps: a PC plays that has loaded another save, or will, and nobody owns a sector. What is given back goes
/// to the shared lists at once from now on.
pub(super) fn part() {
    for list in (0..LISTS.len()).filter(|&list| !OWN[list].parted.swap(true, Relaxed)) {
        with_list(list, Own::all_back);
    }
}

/// Every PC in the same step: list `list` is the same on all of them, so what is given back is laid aside again until all
/// have given it back. What was told about it before `part` has been done.
pub(super) fn together(list: usize) {
    OWN[list].parted.store(false, Relaxed);
}

/// What is given back goes to the shared lists at once.
pub(super) fn is_parted() -> bool {
    OWN.iter().any(|own| own.parted.load(Relaxed))
}

/// See `Own::even_out`, for list `list`.
pub(super) fn even_out(list: usize, to: Option<[u32; 2]>) -> Option<[u32; 2]> {
    let map = image::load_global(LISTS[list]);
    X4Lock::at(map.offset(LOCK)).plain(|| OWN[list].even_out(map, to, new_bank))
}

/// See `Own::sum`, for list `list`.
pub(super) fn sum(list: usize) -> u64 {
    let map = image::load_global(LISTS[list]);
    X4Lock::at(map.offset(LOCK)).plain(|| OWN[list].sum(map))
}

/// On the PC that joins, behind its first step `tick`: the own numbers the saving PC had given are in
/// use here too, the others are this PC's own now; and its name codes begin where nobody's who had the slot before were:
/// far fewer than that are made in a step.
pub(super) fn own_anew(tick: u64) {
    for list in 0..LISTS.len() {
        with_list(list, |own, map| {
            own.own_anew(map);
            true
        });
    }
    let from = CODES_FROM + view_points::local_slot_now() * CODES_EACH;
    CODE.store(from + (tick * CODES_A_STEP % u64::from(CODES_EACH / 2)) as u32, Relaxed);
}

/// `run` with list `list` and what is kept beside it, under X4's lock; false: the session ends.
fn with_list(list: usize, run: impl FnOnce(&Own, Address) -> bool) {
    let map = image::load_global(LISTS[list]);
    if !X4Lock::at(map.offset(LOCK)).plain(|| run(&OWN[list], map)) {
        REFUSED.store(true, Relaxed);
    }
}

/// The order with the number `handle` goes, and one made in its place is to have the number: until then it stands, in use
/// and nobody's. False: no order has it here.
pub(super) fn stand(handle: u64) -> bool {
    let map = image::load_global(LISTS[0]);
    X4Lock::at(map.offset(LOCK)).plain(|| hand_on(map, handle, 0))
}

/// See `Own::goes_on`, for the orders with the numbers `all`: every PC, in the step of the list that names them. Nothing while
/// what is given back goes to the shared list at once.
pub(super) fn go_on(all: impl Iterator<Item = u64>) {
    let own = &OWN[ORDERS];
    if own.parted.load(Relaxed) {
        return;
    }
    let map = image::load_global(LISTS[ORDERS]);
    X4Lock::at(map.offset(LOCK)).plain(|| {
        all.for_each(|handle| {
            own.goes_on(map, handle);
        });
    });
}

/// See `Own::waits`: the next order that is made can have the number `handle`.
pub(super) fn waits(handle: u64) -> bool {
    let map = image::load_global(LISTS[ORDERS]);
    X4Lock::at(map.offset(LOCK)).plain(|| OWN[ORDERS].waits(map, handle))
}

/// Behind `go_on`, when the orders are made: a number none of them took here is given back, for the ship is not here.
pub(super) fn give_waiting(all: impl Iterator<Item = u64>) {
    let map = image::load_global(LISTS[ORDERS]);
    all.filter(|&handle| handle != 0 && waits(handle)).for_each(|handle| {
        remove(map, handle);
    });
}

/// Each order X4 has goes to `each`, which neither makes nor ends one: under the lock of X4's list.
pub(super) fn each_order(each: impl FnMut(Address)) {
    let map = image::load_global(LISTS[ORDERS]);
    if !map.is_null() {
        let kind = image::address(ai_order::global::VTABLE.rva);
        X4Lock::at(map.offset(LOCK)).plain(|| each_in(map, kind, each));
    }
}

/// Each object in X4's list `map` that is of the kind whose functions stand at `kind`, and says itself that it has the number it
/// stands under, goes to `each`. The list is not one of orders alone: trades, build tasks, fleets, boardings and what
/// diplomats do have their numbers from it, too, and what an order keeps its state in is something else in those.
pub(super) fn each_in(map: Address, kind: Address, mut each: impl FnMut(Address)) {
    for number in (1..=OWN_LAST).filter(|&number| bank_of(map, number) != 0 && in_use(map, number)) {
        let object = entry(map, number).load_plain::<Address>();
        let is_it =
            |own: [u64; 2]| own[0] == kind.value() as u64 && own[1] as u32 & ((1 << SLOT_BITS) - 1) == number;
        if !object.is_null() && object.read::<[u64; 2]>().is_some_and(is_it) {
            each(object);
        }
    }
}

/// See `NEXT`: for the one order X4 is about to make.
pub(super) fn name_next(next: u64) {
    NEXT.store(next, Relaxed);
}

/// X4 has made that order, or none: then a number that stands is given back.
pub(super) fn named() {
    let left = NEXT.swap(0, Relaxed);
    if left != 0 && left != OWN_NEXT {
        remove(image::load_global(LISTS[0]), left);
    }
}

/// The other PCs make an order in this step that can not be made here: the number it gets there is taken here, too, by
/// nobody, and given back at once. So the next order has the same number on every PC.
pub(super) fn skip() {
    let map = image::load_global(LISTS[0]);
    let taken = X4Lock::at(map.offset(LOCK)).plain(|| {
        grow(map);
        let number = map.offset(HEAD).load_plain::<u32>();
        (number != 0).then(|| {
            let (group, entry) = group(map, number);
            let place = Place { group: group.value(), entry };
            give(map, 0, number, core::ptr::from_ref(&place) as usize)
        })
    });
    if let Some(handle) = taken {
        remove(map, handle);
    }
}

/// See `NEXT`, for the list `list`: the frame thread makes the order, and what another thread takes a number for in the
/// meantime is nothing of it. (The plain question: the list's lock is held, so nobody waits for a turn here.)
fn next_in(list: usize) -> u64 {
    if list == ORDERS && gate::is_frame_thread() { NEXT.load(Relaxed) } else { 0 }
}

/// `local::here` inside a list's lock, which X4 has entered: a ship on a helper must not wait there for an earlier one.
fn is_owned_work() -> bool {
    owned::under_lock(local::here)
}

/// Under the lock of the list `list` at `map`, before an insert: owned work makes sure of the own numbers, and an order that
/// gets a number that stands needs none. False: the shared list has to have one.
pub(crate) fn has_one(list: usize, map: Address) -> bool {
    let next = next_in(list);
    if next != 0 && next != OWN_NEXT {
        return true;
    }
    let is_ready = (is_owned_work() || next == OWN_NEXT).then(|| OWN[list].put_in(map, new_bank));
    if is_ready == Some(false) {
        REFUSED.store(true, Relaxed);
    }
    is_ready == Some(true)
}

/// Under the same lock: owned work gets an own number for `object` with X4's `insert`, and an order made anew the one it
/// had. None: the first free one of the shared list is to be taken.
pub(crate) fn take(
    list: usize,
    map: Address,
    object: usize,
    insert: impl FnOnce(u32, &Place) -> u64,
) -> Option<u64> {
    let next = next_in(list);
    if next != 0 {
        NEXT.store(0, Relaxed);
        if next != OWN_NEXT && hand_on(map, next, object) {
            return Some(next);
        }
    }
    if !is_owned_work() && next == 0 {
        return None;
    }
    let taken = OWN[list].take(map, insert);
    if taken.is_some() {
        TAKEN.fetch_add(1, Relaxed);
    } else {
        REFUSED.store(true, Relaxed);
    }
    taken
}

/// The shared number `handle` of the list `list` was given.
pub(crate) fn given(list: usize, handle: u64) {
    if list == ORDERS
        && let Some(given) = GIVEN_IN.get(at_of(handle))
    {
        given.store(gate::tick() as u32, Relaxed);
    }
}

/// A shared number of the list `list` that is given back now is laid aside: some sector has an owner, or will.
pub(crate) fn lays_aside(list: usize) -> bool {
    super::requested()
        && gate::boot_phase() == 3
        && gate::tick() >= super::from()
        && !OWN[list].parted.load(Relaxed)
}

/// The place in its list the number `handle` stands for.
const fn at_of(handle: u64) -> usize {
    handle as usize & ((1 << SLOT_BITS) - 1)
}

/// The step in which X4 gave the shared number `handle` of an order; 0: not in this session, or it is no shared one.
pub(super) fn given_in(handle: u64) -> u64 {
    let given = GIVEN_IN.get(at_of(handle)).filter(|_| handle != 0);
    given.map_or(0, |given| given.load(Relaxed).into())
}

/// Letters and figures of a code, and what ends it.
pub(super) const SPELLED: usize = 8;

/// The code X4 would spell for the number `number` ("%c%c%c-%03d", 0x6ea820).
pub(super) fn spelled(number: u32) -> [u8; SPELLED] {
    let letter = |every: u32| b'A' + (number / every % 26) as u8;
    let figure = |every: u32| b'0' + (number / every % 10) as u8;
    [letter(676_000), letter(26_000), letter(1_000), b'-', figure(100), figure(10), figure(1), 0]
}

/// The code of a thing one PC has made and all have, by its portable key: the same on every PC.
pub(super) fn by_key(key: u64) -> [u8; SPELLED] {
    spelled(lockstep::mix(key ^ DOMAIN) as u32)
}

/// The number X4 makes a code of when its counter comes to `count` (0x6ea780), in a game with the seed `seed`.
pub(super) fn scattered(count: u32, seed: u32) -> u64 {
    const PRIME: u64 = 0xffff_fffb;
    let one = (u64::from(count) * u64::from(count) % PRIME) as u32;
    let two = u64::from(one.wrapping_add(seed) & 0xff_ffff ^ 0x5bf0_3635);
    two * two % PRIME
}

/// The next count of this PC's own part, on any thread: behind the last one it begins again.
fn next_code() -> u32 {
    let first = CODES_FROM + view_points::local_slot_now() * CODES_EACH;
    _ = CODE.compare_exchange(0, first, Relaxed, Relaxed);
    first + CODE.fetch_add(1, Relaxed).wrapping_sub(first) % CODES_EACH + 1
}

/// Which of `MAKERS` the innermost of X4's return addresses `frames` lies in.
pub(super) fn maker_of(frames: &[u32]) -> Option<usize> {
    MAKERS.iter().position(|maker| frames.first().is_some_and(|frame| maker.contains(frame)))
}

/// See `BY_MAKER` and `BY_SCRIPT`.
fn note_maker() {
    let mut frames = [0; 16];
    let count = stack::capture_rvas(0, &mut frames);
    if let Some(maker) = maker_of(&frames[..count]) {
        BY_MAKER[maker].fetch_add(1, Relaxed);
    }
    let is_by_script = gate::on_frame_thread() && script_rng::running().is_some();
    BY_SCRIPT.fetch_add(is_by_script.into(), Relaxed);
}

/// A new name code: owned work, and what has a runtime ID of this PC's own, counts on in this PC's own part. X4's counter is
/// not touched for that: another thread may be about to take from it.
extern "C" fn name(seed: u32) -> u64 {
    if !local::here() {
        let is_own = super::requested().then(routes_resolve::makes_own);
        if is_own != Some(Some(true)) {
            LOST.fetch_add((is_own == Some(None)).into(), Relaxed);
            let (page, _) = HOOK.get().expect("sector_owner: page");
            return page.address_at(BACK).and_then(Address::as_c_fn::<NameFn>).expect("name")(seed);
        }
        BY_NUMBER.fetch_add(1, Relaxed);
        note_maker();
    }
    CODES.fetch_add(1, Relaxed);
    scattered(next_code(), seed)
}

/// Own numbers taken so far.
pub(super) fn taken() -> u64 {
    TAKEN.load(Relaxed)
}

/// Numbers X4 gave for its mass traffic so far, which every ship takes one of too: no PC has a part of its own there.
/// 0 for a build of X4 whose table does not say where the list is: a global without a row lies elsewhere there.
pub(super) fn of_traffic() -> u64 {
    if !image::mapped(TRAFFIC) {
        return 0;
    }
    let map = image::address(TRAFFIC).load_plain::<Address>();
    if map.is_null() { 0 } else { map.offset(INSERTS).load_plain::<u32>().into() }
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_no_by_person", BY_MAKER[0].load(Relaxed));
    row.u64("sown_no_by_object", BY_MAKER[1].load(Relaxed));
    row.u64("sown_no_by_space", BY_MAKER[2].load(Relaxed));
    row.u64("sown_no_by_planet", BY_MAKER[3].load(Relaxed));
    row.u64("sown_no_by_script", BY_SCRIPT.load(Relaxed));
}

/// The part of `PERF_HANDS`: numbers in use again because an owner's list named them, each PC's own, and those told before
/// that, the same on every PC.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_no_again", AGAIN.load(Relaxed));
    row.u64("sown_no_void", VOID.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_no_taken", TAKEN.load(Relaxed));
    row.u64("sown_no_given", GIVEN.load(Relaxed));
    row.u64("sown_no_aside", ASIDE.load(Relaxed));
    row.u64("sown_no_back", CAME_BACK.load(Relaxed));
    row.u64("sown_no_codes", CODES.load(Relaxed));
    row.u64("sown_no_looks", BY_NUMBER.load(Relaxed));
    row.u64("sown_no_lost", LOST.load(Relaxed));
    let counter = HOOK.get().map(|_| image::address(CODE_COUNTER));
    row.u64("sown_no_shared", counter.map_or(0, |own| own.load_plain::<u32>().into()));
    row.u64("sown_no_refused", u64::from(refused()));
}
