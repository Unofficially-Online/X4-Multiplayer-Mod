//! Behind a join the sectors get owners again. While somebody joins none has one (`travel`), and it stayed so until every PC
//! loaded again: owners name orders and trades by number, and on the PC that loaded later the numbers were others. So who
//! began alone and had friends join a minute later shared nothing.
//! Now whoever joins has the numbers of the PC that saved:
//! - The save waits until all that was told is done (`settled`): then the same shared numbers are in use on every PC, for
//!   what one has laid aside (`numbers`) nobody has any more.
//! - Right before the save every PC takes back what it laid aside, puts its free numbers into rising order and gives them one
//!   new count of reuse: from then on the lists depend on nothing but which numbers are in use, and what is given back goes
//!   back at once, in the same steps everywhere, for nobody owns anything. X4 writes the numbers in use into the save, and
//!   what the joining PC loads gets them (`filed`).
//! - The joining PC does the same with its lists when it is admitted, before its first step: that count and how many banks the
//!   lists have come in the save's package (`packed`). Behind that step would be too late: what the step gives back is the
//!   last free number everywhere else, and would stand in its place by size here. Then a number drawn hundreds of steps
//!   later is another one.
//! - What else it needs comes with the join, as words (`word`): the trades with two numbers (`trade::pairs`), how many
//!   objects each sector had when the plan was made, for the clusters are dealt out by that, since when no sector has an
//!   owner, into which sector each player's next ship comes (`arrivals`), what the rocks have left that players mine by hand
//!   (`rock_ore`), and what became of their crystals (`crystals`).
//!
//! The proof: when nobody joins any more, every PC puts its lists in order once more, works out one number for each, in the
//! same step, and tells them. The same everywhere: the sectors get owners again, from the step on in which the last PC's
//! come. Not the same: all stays as it was, nobody owns a sector until every PC loads again, and `sown_jo_unlike` says which
//! list it was. The same proof when somebody leaves, or does not join after all.
//! What a joining PC could not give its number from the save makes the proof fail, too.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, gate};

use super::plan::NAMED_MAX;
use super::records::{self, Numbers};
use super::{
    PLAN, arrivals, claims, crystals, explored, filed, known, lent, numbers, put_down, rock_ore, rolls,
    settled, trade, travel, unattended,
};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// What a record of `records::SETTLED` says when it is no word of `settled`: that PC's numbers for the proof.
const PROOF: u64 = 1;
/// The lists that have a number in the proof: orders, accounts, the names of the trades with two numbers.
const SUMS: usize = 3;
/// The accounts among them: nobody names one by its number, so sectors have owners without them, too.
const ACCOUNTS: usize = 1;
/// Saves asked for at one time, at most.
const SAVES: usize = 4;

/// One number for each of them.
type Sums = [u64; SUMS];

/// What every PC has said about one step.
pub(super) struct Said {
    /// The step it is about; 0: none.
    since: AtomicU64,
    /// This PC has said it.
    told: AtomicBool,
    /// By slot.
    all: [Cell<Option<Sums>>; PLAYERS_MAX],
}

impl Said {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self {
            since: AtomicU64::new(0),
            told: AtomicBool::new(false),
            all: [const { Cell::new(None) }; PLAYERS_MAX],
        }
    }

    /// From now on it is about `since`. True: it was about another step.
    pub(super) fn is_about(&self, since: u64) -> bool {
        let is_new = self.since.swap(since, Relaxed) != since;
        if is_new {
            self.told.store(false, Relaxed);
            self.all.iter().for_each(|said| said.set(None));
        }
        is_new
    }

    /// `slot` has said `what` about `since`.
    pub(super) fn hear(&self, slot: u32, since: u64, what: Sums) {
        let said = (slot as usize).checked_sub(1).and_then(|at| self.all.get(at));
        if let Some(said) = said.filter(|_| since != 0 && self.since.load(Relaxed) == since) {
            said.set(Some(what));
        }
    }

    /// This PC says it now, if it has not yet and `tell` finds room.
    pub(super) fn say(&self, tell: impl FnOnce(u64) -> bool) {
        let since = self.since.load(Relaxed);
        if since != 0 && !self.told.load(Relaxed) && tell(since) {
            self.told.store(true, Relaxed);
        }
    }

    /// Everybody `there` (bit slot - 1) has said it: what, in the order of the slots.
    pub(super) fn all(&self, there: u32) -> Option<impl Iterator<Item = Sums>> {
        let plays = move |&(at, _): &(usize, &Cell<Option<Sums>>)| there >> at & 1 == 1;
        let of = move || self.all.iter().enumerate().filter(plays).map(|(_, said)| said.get());
        let is_whole = there != 0 && self.since.load(Relaxed) != 0 && of().all(|said| said.is_some());
        is_whole.then(|| of().flatten())
    }
}

/// Which of the numbers are not the same in `all`, a bit each.
pub(super) fn unlike(mut all: impl Iterator<Item = Sums>) -> u32 {
    let Some(first) = all.next() else { return 0 };
    all.fold(0, |bits, sums| (0..SUMS).filter(|&i| sums[i] != first[i]).fold(bits, |bits, i| bits | 1 << i))
}

/// The proof's numbers.
static SAME: Said = Said::new();
/// This PC's.
static OWN: Cell<Sums> = Cell::new([0; SUMS]);
/// The slots somebody played in when the last proof was over; 0: none was, or it is not over.
static OVER: AtomicU32 = AtomicU32::new(0);
/// The steps right behind which a save for somebody who joins is made; 0: none.
static AT: [AtomicU64; SAVES] = [const { AtomicU64::new(0) }; SAVES];
/// The next place in it.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// The step of the last save the lists were put in order for, and how (`packed`); 0: they could not be.
static EVEN: Cell<(u64, u32)> = Cell::new((0, 0));
/// On a PC that joined: its lists were put in order when it was admitted, as they were for its save.
static ADMITTED: AtomicBool = AtomicBool::new(false);

/// On a PC that joined: its lists are not the saving one's (`taken`), whatever their numbers are.
static ODD: AtomicBool = AtomicBool::new(false);

/// Times the lists were put in order.
static EVENED: AtomicU64 = AtomicU64::new(0);
/// Proofs begun,
static PROOFS: AtomicU64 = AtomicU64::new(0);
/// and those after which the sectors have owners again.
static CAME_BACK: AtomicU64 = AtomicU64::new(0);
/// The step of the last one's end.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Which lists were not the same at the last proof, as `unlike`.
static UNLIKE: AtomicU32 = AtomicU32::new(0);
/// Words that came with this PC's join.
static CAME: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SAME.is_about(0);
    OVER.store(0, Relaxed);
    AT.iter().for_each(|at| at.store(0, Relaxed));
    EVEN.set((0, 0));
    ADMITTED.store(false, Relaxed);
    HEAD.iter().for_each(|word| word.store(0, Relaxed));
    TAKEN.store(0, Relaxed);
    UNLIKE.store(0, Relaxed);
    ODD.store(false, Relaxed);
}

/// Every PC that plays, in the same step: a save for somebody who joins is made right behind step `tick`.
fn save_at(tick: u64) {
    AT[NEXT.fetch_add(1, Relaxed) % SAVES].store(tick, Relaxed);
}

/// The save for somebody who joins is made right behind step `tick`.
fn is_saved(tick: u64) -> bool {
    let is_due = || tick != 0 && AT.iter().any(|at| at.load(Relaxed) == tick);
    super::requested() && is_due() && travel::is_saved_for_a_join(tick)
}

/// Every PC that plays, after every step, also before the plan's first one: before a save for somebody who joins.
pub(super) fn step(tick: u64) {
    if is_saved(tick) {
        // Whoever joins hears nothing of what was said before.
        settled::anew();
        known::everybody();
        claims::keeps_none();
        explored::forget_maps();
        unattended::look();
        numbers::part();
    }
}

/// Every PC in the same step: nothing is laid aside, and the free numbers come in rising order. How the lists are now, as
/// `packed`.
fn even_out() -> u32 {
    numbers::part();
    EVENED.fetch_add(1, Relaxed);
    packed([0, 1].map(|list| numbers::even_out(list, None)))
}

/// Bits of a number of banks in `packed`,
const BANKS_BITS: u32 = 3;
/// and of a count of reuse: it grows by one when a list's 32,768 or more numbers have all been given, and at a join.
const COUNT_BITS: u32 = 13;

/// How the orders' and the accounts' lists were put in order, in one number: the banks of each and its count of reuse. 0:
/// one could not be, or its count is too high.
pub(super) fn packed(lists: [Option<[u32; 2]>; 2]) -> u32 {
    let one = |list: Option<[u32; 2]>| {
        let fits =
            |&[banks, count]: &[u32; 2]| (1..1 << BANKS_BITS).contains(&banks) && count >> COUNT_BITS == 0;
        list.filter(fits).map(|[banks, count]| count << BANKS_BITS | banks)
    };
    let [orders, accounts] = lists.map(one);
    orders.zip(accounts).map_or(0, |(orders, accounts)| accounts << (BANKS_BITS + COUNT_BITS) | orders)
}

/// For each list the banks and the count of `packed`.
pub(super) fn unpacked(word: u32) -> [[u32; 2]; 2] {
    [word & 0xffff, word >> (BANKS_BITS + COUNT_BITS)]
        .map(|list| [list & ((1 << BANKS_BITS) - 1), list >> BANKS_BITS])
}

/// Every PC that plays, right before a save for somebody who joins, behind all that may still end an order.
fn even_for_a_save(tick: u64) {
    if is_saved(tick) {
        put_down::evens_out();
        EVEN.set((tick, even_out()));
    }
}

/// How that was done for the save right behind step `tick`; 0: it was not.
fn even_word(tick: u64) -> u32 {
    let (since, word) = EVEN.get();
    if since == tick { word } else { 0 }
}

/// On the PC that joins, right before its first step: `even_word` of the PC that saved.
fn admitted(word: u32) {
    if super::requested() && word != 0 {
        numbers::part();
        let lists = unpacked(word).into_iter().enumerate();
        let done = lists.filter(|&(list, to)| numbers::even_out(list, Some(to)).is_some()).count();
        ADMITTED.store(done == 2, Relaxed);
        EVENED.fetch_add(1, Relaxed);
    }
}

/// Every PC after step `tick`, from the plan's first step on: somebody plays in the slots `there`, somebody is `joining` who
/// does not play yet, or `has_joined` since the sectors had owners. True: they may have some again.
pub(super) fn go(tick: u64, there: u32, joining: bool, has_joined: bool) -> bool {
    if joining || !has_joined {
        SAME.is_about(0);
        OVER.store(0, Relaxed);
        return false;
    }
    if OVER.load(Relaxed) == there {
        return false;
    }
    if SAME.since.load(Relaxed) == 0 {
        SAME.is_about(tick);
        even_out();
        let orders = if ODD.load(Relaxed) { 0 } else { numbers::sum(0) };
        OWN.set([orders, numbers::sum(1), trade::names_sum()]);
        PROOFS.fetch_add(1, Relaxed);
    }
    let [orders, accounts, names] = OWN.get();
    SAME.say(|since| {
        records::free() > 0
            && records::tell(records::SETTLED, &[since, PROOF, orders, accounts, names, 0, 0, 0])
    });
    let Some(bits) = SAME.all(there).map(unlike) else {
        return false;
    };
    SAME.is_about(0);
    ENDED.store(tick, Relaxed);
    UNLIKE.store(bits, Relaxed);
    let is_same = bits & !(1 << ACCOUNTS) == 0;
    if is_same {
        // All that was told of numbers laid aside before the save is done: the proof was told after it.
        [0, ACCOUNTS].into_iter().filter(|list| bits >> list & 1 == 0).for_each(numbers::together);
        trade::name_anew(tick);
        travel::between_steps(lent::look_anew);
        rolls::forget(); // whoever joined has none, and nothing that says one is on its way
        CAME_BACK.fetch_add(1, Relaxed);
    } else {
        OVER.store(there, Relaxed);
    }
    is_same
}

/// A PC's word (`settled::hears`).
pub(super) fn hears(slot: u32, numbers: &Numbers) {
    let [since, what, orders, accounts, names, ..] = *numbers;
    if what == PROOF {
        SAME.hear(slot, since, [orders, accounts, names]);
    }
}

/// The first words a join has: since when no sector has an owner, the sectors of the plan, the trades with two numbers, and
/// how many words there are of rocks.
const HEAD_WORDS: usize = 5;
/// These and one for each player's slot.
pub(super) const FIRST_WORDS: usize = HEAD_WORDS + PLAYERS_MAX;
/// On the PC that joins: they.
static HEAD: [AtomicU64; HEAD_WORDS] = [const { AtomicU64::new(0) }; HEAD_WORDS];

/// What a word of a join is about, by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum About {
    /// One of the first.
    Head(usize),
    /// Where the next ship of the player in this slot comes.
    Home(usize),
    /// All else, by its place among that.
    Rest(usize),
}

/// What the word at `at` is about: behind the first ones each player has one.
pub(super) const fn about(at: usize) -> About {
    if at < HEAD_WORDS {
        About::Head(at)
    } else if at < FIRST_WORDS {
        About::Home(at - HEAD_WORDS + 1)
    } else {
        About::Rest(at - FIRST_WORDS)
    }
}

/// The words of `HEAD`.
fn head() -> [u64; HEAD_WORDS] {
    core::array::from_fn(|i| HEAD[i].load(Relaxed))
}

/// How many words have been taken.
static TAKEN: AtomicUsize = AtomicUsize::new(0);
/// The objects of each sector as they came, until the plan is made.
static OBJECTS: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];

/// The words that go along with a join, by their place; None behind the last. Behind the first ones each player's (`About`), then
/// each sector's objects, then each trade's name and its number on this PC, then each rock's name and what it has left, then what
/// became of crystals.
fn word(at: usize) -> Option<u64> {
    let (sectors, pairs) = (PLAN.count(), trade::pair_count());
    let at = match about(at) {
        About::Head(at) => {
            let (rocks, crystals) = (rock_ore::LEFT.words(), crystals::KEPT.words());
            return Some(
                [travel::whole_since(), sectors as u64, pairs as u64, rocks as u64, crystals as u64][at],
            );
        }
        About::Home(slot) => return Some(arrivals::home_of(slot)),
        About::Rest(at) => at,
    };
    if at < sectors {
        return Some(PLAN.objects(at));
    }
    let at = at - sectors;
    if at < pairs * 2 {
        return trade::pair_at(at / 2).map(|pair| pair[at % 2]);
    }
    let at = at - pairs * 2;
    let rocks = rock_ore::LEFT.words();
    if at < rocks { rock_ore::LEFT.word(at) } else { crystals::KEPT.word(at - rocks) }
}

/// Words `all` from the place `from` on, hexadecimal, a dot behind each, as many as `out` has room for. The bytes.
pub(super) fn write_words(from: usize, all: impl Fn(usize) -> Option<u64>, out: &mut [u8]) -> usize {
    let mut length = 0;
    for word in (from..).map_while(all) {
        let digits = (u64::BITS - word.leading_zeros()).div_ceil(4).max(1) as usize;
        let Some(room) = out.get_mut(length..length + digits + 1) else {
            break;
        };
        for (i, to) in room[..digits].iter_mut().enumerate() {
            *to = b"0123456789abcdef"[(word >> (4 * (digits - 1 - i)) & 15) as usize];
        }
        room[digits] = b'.';
        length += digits + 1;
    }
    length
}

/// What `write_words` wrote, each to `take`. None: it is no such text, or `take` would not have one.
pub(super) fn read_words(text: &[u8], mut take: impl FnMut(u64) -> Option<()>) -> Option<()> {
    let words = text.strip_suffix(b".")?.split(|&letter| letter == b'.');
    for word in words {
        let word = core::str::from_utf8(word).ok().filter(|word| !word.starts_with('+'))?;
        take(u64::from_str_radix(word, 16).ok()?)?;
    }
    Some(())
}

/// On the PC that joins, behind its first step: the next words of its join are in `text`.
fn take(text: &[u8]) -> Option<()> {
    read_words(text, |word| {
        let at = TAKEN.fetch_add(1, Relaxed);
        CAME.fetch_add(1, Relaxed);
        let at = match about(at) {
            About::Head(at) => {
                HEAD[at].store(word, Relaxed);
                return Some(());
            }
            About::Home(slot) => {
                arrivals::has_home(slot, word);
                return Some(());
            }
            About::Rest(at) => at,
        };
        let [_, sectors, pairs, rocks, crystals] = head().map(|word| word as usize);
        if at < sectors {
            OBJECTS.get(at)?.store(word, Relaxed);
            return Some(());
        }
        let at = at - sectors;
        if at >= pairs * 2 + rocks {
            let at = Some(at - pairs * 2 - rocks).filter(|&at| at < crystals)?;
            return crystals::KEPT.takes(at, word);
        }
        if at % 2 == 0 {
            NAME.store(word, Relaxed);
            return Some(());
        }
        if at >= pairs * 2 {
            rock_ore::LEFT.notes(NAME.load(Relaxed), u32::try_from(word).ok()?);
            return Some(());
        }
        trade::take_pair(NAME.load(Relaxed), word).then_some(())
    })
}

/// The name of the pair, or of the rock, whose number comes next.
static NAME: AtomicU64 = AtomicU64::new(0);

/// All words are here: from now on this PC's lists are the saving one's, if what it loaded has its numbers from the save.
/// False: some are missing, or a list cannot be made so. Then the proof fails, and nobody owns a sector.
fn taken() -> bool {
    let [since, sectors, pairs, rocks, crystals] = head();
    let is_whole = TAKEN.load(Relaxed) as u64 == FIRST_WORDS as u64 + sectors + pairs * 2 + rocks + crystals;
    if !is_whole || !super::requested() {
        return false;
    }
    travel::set_whole_since(since);
    numbers::own_anew(gate::tick());
    rock_ore::all_here();
    crystals::all_here();
    plan_is_there();
    ADMITTED.load(Relaxed) && filed::end()
}

/// The sectors are named, on the PC that joins maybe after its words came: they have as many objects as they had there.
pub(super) fn plan_is_there() {
    let [_, sectors, ..] = head();
    if sectors != 0 && sectors == PLAN.count() as u64 {
        for (at, objects) in OBJECTS.iter().enumerate().take(PLAN.count()) {
            PLAN.set_objects(at, objects.load(Relaxed));
        }
    }
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    let [orders, accounts, names] = OWN.get();
    row.u64("sown_jo_evened", EVENED.load(Relaxed));
    row.u64("sown_jo_words", CAME.load(Relaxed));
    row.u64("sown_jo_proofs", PROOFS.load(Relaxed));
    row.u64("sown_jo_back", CAME_BACK.load(Relaxed));
    row.u64("sown_jo_ended", ENDED.load(Relaxed));
    row.uint("sown_jo_unlike", UNLIKE.load(Relaxed));
    row.hex_u64("sown_jo_orders", orders);
    row.hex_u64("sown_jo_accounts", accounts);
    row.hex_u64("sown_jo_names", names);
}

/// What C asks (session/own_snap/own_snap.h, ops 22 and 23) and says (session/join/join: saver.h, admit.h).
mod to_c {
    x4::c_api_function! { [] x4sown join_even(tick: u64) = super::even_for_a_save(tick) }
    x4::c_api_function! { [] x4sown join_word(tick: u64) -> u32 = super::even_word(tick) }
    x4::c_api_function! { [] x4sown join_admitted(word: u32) = super::admitted(word) }
    x4::c_api_function! { [] x4sown join_save_at(tick: u64) = super::save_at(tick) }
    x4::c_api_function! { [] x4sown join_words(from: u64, out: *mut u8, room: usize) -> usize =
    super::write_words(from as usize, super::word, x4::c::slice_mut(out, room)) }
    x4::c_api_function! { [] x4sown join_take(text: *const u8, length: usize) -> i32 =
    super::take(x4::c::slice(text, length)).is_some().into() }
    x4::c_api_function! { [] x4sown join_taken() -> i32 = {
        let is_taken = super::taken();
        super::ODD.store(!is_taken, core::sync::atomic::Ordering::Relaxed);
        is_taken.into()
    } }
}
