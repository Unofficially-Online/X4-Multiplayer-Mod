//! A condition that comes true in a far sector is heard of within a second. A mission's condition that looks into a sector one
//! PC works out for all is put off to that sector's next turn (`looks`): seconds far away, and for ever in a place a player is
//! in, which does not stand still for one. So the owner of what it looks at says how it stands.
//! ONE BIT, NO VALUES. X4 tries each `check_value` of a script by one function, which says yes or no and writes nothing. When
//! such a condition looks into an owned sector, all PCs take it for not true and note it. The owner tries that one condition
//! once more, by itself, with the true answers, and tells every PC what came of it, but only when that is not what all of them
//! take it for, or when only that keeps the script from going on, or from being over. In the step of that record every PC, the
//! owner too, checks the script again, and the condition is what was told. The next condition that looks there is then the one
//! that is noted; one behind the other, 7 to 18 steps each.
//! WHAT IS TOLD LATER. While a script waits it goes on looking by its own clock, and its owner goes on trying: what has
//! changed since it was told is told again. What nobody tells stays as it is until the sector's turn, when all is the same
//! everywhere. What a script went on with is used up: one that waits again after it does not go on with it twice. An event is
//! one moment: its conditions are told once, true or not, and then it is over.
//! WHOSE WORD. The owner of the first owned sector the condition looks into. Of a second one it knows hull and shield as they
//! were told last (`hurt`), and all else as its own copy has it, from that sector's last turn.
//! WHAT A STATION HAS is of the last time every PC brought it up to date (`stock`), up to a minute ago; X4 does so at each
//! look. An owner whose try finds it old does not say how the condition stands: it has the station brought up to date, and
//! every PC look again behind that (`Truths::again`). An event's one moment is then some steps later, not a minute earlier.
//! THE SAME ON EVERY PC: which conditions were noted, in which order, what is known of them, and so what a check comes to. A
//! check put off has a number made of its step, and a condition its place in it. What the owner's own try sees is on one PC
//! alone, and is told or forgotten: nothing is drawn by it, and no script's look counted.
//! Not here: conditions that count never wait (`tallies`); one that sets a value waits for the turn, and `sown_yn_oldest_who`
//! names the script that has waited longest. In a place somebody plays in there is none: after 10 to 20 s an event's check is
//! given up there on every PC (`sown_yn_in_vain`, and `_who`). What a script does BEHIND its conditions reads what its own PC
//! has, as with an event told at once (`happened`).
//! By the rule `near`; with `X4MP_SECTOR_QUICK`, the host's, for a test, by the rule `far` too (`alike`); and by every rule
//! while a save is due for which no sector goes home (`saves`): what a script heard and could not answer yet is in none.
//! Equal on every PC: `sown_yn_heard`, `_late`, `_yes`, `_on_word`, `_sum`, `_steps_max`, `_many`. The last one above 0: a check
//! with more than eight such conditions, whose last ones wait for the turn.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::check_value_condition::proposed::{function::CHECK, site::CHECK_SLOT};
use x4::hook::Code;
use x4::{Address, Cell, Row, gate, image, lockstep, patch};

use super::events::count;
use super::values::{Reader, Writer};
use super::{Decides, alike, answers, decides, looks, news, records, saves, stock};

/// The word news of this kind begins with (`news`).
pub(super) const CODE: u32 = 12;
/// Conditions of one check that can be told of.
pub(super) const NODES: usize = 8;
/// So often a condition is tried again for stations that were old, before it is told as it stands.
pub(super) const ROUNDS: u32 = 3;
/// Bits for that number of one condition.
const ROUND_BITS: usize = 4;
/// Checks told of in one step, at most: they have room in one piece of news.
const EACH_STEP: usize = 120;
/// Those that wait to be told, at most. With 512 a battle had 836 more in one second (MEASURED, shipped57, steps 3,441 to
/// 3,500): each of those stayed untold until its script looked again, and an event does not look again.
const ROOM: usize = 4096;
/// Checks put off in one step that have a number of their own.
const IN_STEP: u32 = 1 << 12;

/// X4's try of one condition: the condition, the event, the frame, the script as a value.
type HoldsFn = extern "C" fn(Address, Address, Address, Address) -> u32;

/// A condition that looked into an owned sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Node {
    /// X4's, on this PC; 0: none.
    at: usize,
    /// The first such sector it looked into.
    sector: u64,
}

/// Those of one check, in the order they were tried first, and what is known of them: a bit for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Nodes {
    /// They.
    all: [Node; NODES],
    /// Tried in the last check: only what is known of these holds on.
    met: u32,
    /// Every PC knows how it stands,
    known: u32,
    /// and it is true.
    yes: u32,
    /// This PC's own: it told how it stands,
    said: u32,
    /// and that was true.
    said_yes: u32,
    /// How often it has asked all to look again, `ROUND_BITS` for each.
    rounds: u32,
}

impl Nodes {
    /// None.
    pub(super) const NONE: Self = Self {
        all: [Node { at: 0, sector: 0 }; NODES],
        met: 0,
        known: 0,
        yes: 0,
        said: 0,
        said_yes: 0,
        rounds: 0,
    };

    /// There is one, known or not.
    pub(super) fn is_some(&self) -> bool {
        self.all[0].at != 0
    }

    /// Something is known of one.
    pub(super) const fn is_any_known(&self) -> bool {
        self.known != 0
    }

    /// A check begins.
    pub(super) const fn begun(self) -> Self {
        Self { met: 0, ..self }
    }

    /// It has ended: what was not tried in it may have changed since. What is on its way to the others stays told.
    pub(super) const fn ended(self) -> Self {
        Self { known: self.known & self.met, said: self.said & (self.met | !self.known), ..self }
    }

    /// The script went on with what is known: it does so once.
    pub(super) const fn used(self) -> Self {
        Self { known: 0, said: 0, rounds: 0, ..self }
    }

    /// The condition `at` was tried, and looked into `sector` first: its place. None: there is no room.
    pub(super) fn meet(&mut self, at: usize, sector: u64) -> Option<usize> {
        let place = self.all.iter().position(|own| own.at == at || own.at == 0)?;
        let own = Node { at, sector };
        if self.all[place] != own {
            // A thing it asks for lies in another sector now, which has another owner.
            self.all[place] = own;
            self.known &= !(1 << place);
            self.said &= !(1 << place);
            *self = self.tried(place);
        }
        self.met |= 1 << place;
        Some(place)
    }

    /// What every PC knows of the one at `place`.
    pub(super) const fn known(&self, place: usize) -> Option<bool> {
        if self.known & 1 << place == 0 { None } else { Some(self.yes & 1 << place != 0) }
    }

    /// How often this PC has had all look again for the one at `place`.
    pub(super) const fn rounds(&self, place: usize) -> u32 {
        self.rounds >> (place * ROUND_BITS) & ((1 << ROUND_BITS) - 1)
    }

    /// Once more.
    pub(super) const fn again(self, place: usize) -> Self {
        Self { rounds: self.rounds + (1 << (place * ROUND_BITS)), ..self }
    }

    /// This PC has seen how the one at `place` stands.
    pub(super) const fn tried(self, place: usize) -> Self {
        Self { rounds: self.rounds & !(((1 << ROUND_BITS) - 1) << (place * ROUND_BITS)), ..self }
    }

    /// Nobody has told how the one at `place` stands.
    pub(super) const fn is_open(&self, place: usize) -> bool {
        (self.known | self.said) & 1 << place == 0
    }

    /// The one at `place` is to be told when it `is_so` for its owner: all take it for `taken` unless they know better. Of an
    /// event's all are told once.
    pub(super) const fn is_news(&self, place: usize, is_event: bool, taken: bool, is_so: bool) -> bool {
        let bit = 1 << place;
        if is_event {
            return self.is_open(place);
        }
        let all_have = match self.known(place) {
            _ if self.said & bit != 0 => self.said_yes & bit != 0,
            Some(yes) => yes,
            None => taken,
        };
        all_have != is_so
    }

    /// This PC has told these.
    pub(super) const fn told(self, own: Truths) -> Self {
        let Truths { of, yes } = own;
        Self { said: self.said | of, said_yes: self.said_yes & !of | yes & of, ..self }
    }

    /// These are known from now on. True: not all of it was known before.
    pub(super) fn hear(&mut self, own: Truths) -> bool {
        let places = self.all.iter().take_while(|node| node.at != 0).count();
        let of = own.of & ((1 << places) - 1);
        let before = (self.known, self.known & self.yes);
        self.known |= of;
        self.yes = self.yes & !of | own.yes & of;
        before != (self.known, self.known & self.yes)
    }
}

/// How some conditions of a check stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Truths {
    /// Which, a bit for each.
    pub(super) of: u32,
    /// Those that are true. One that stands only here: nobody says how it is, but all are to look again (`again`).
    pub(super) yes: u32,
}

impl Truths {
    /// These, and the one at `place`, which `is_so`.
    pub(super) const fn and(self, place: usize, is_so: bool) -> Self {
        let bit = 1 << place;
        Self { of: self.of | bit, yes: self.yes & !bit | (is_so as u32) << place }
    }

    /// These, and all are to look again for the one at `place`.
    pub(super) const fn again(self, place: usize) -> Self {
        Self { yes: self.yes | 1 << place, ..self }
    }

    /// See `again`: for one of them.
    pub(super) const fn asks_again(self) -> bool {
        self.yes & !self.of != 0
    }

    /// In one word.
    pub(super) const fn word(self) -> u32 {
        self.of | self.yes << 16
    }

    /// See `word`.
    pub(super) const fn from_word(word: u32) -> Self {
        Self { of: word & 0xffff, yes: word >> 16 }
    }
}

/// The conditions of the check that is made now,
static NOW: Cell<Nodes> = Cell::new(Nodes::NONE);
/// for an event;
static IS_EVENT: AtomicBool = AtomicBool::new(false);
/// what this PC has to tell of them,
static TO_TELL: Cell<Truths> = Cell::new(Truths { of: 0, yes: 0 });
/// what it found all PCs right about, though nobody has told them,
static IS_RIGHT: Cell<Truths> = Cell::new(Truths { of: 0, yes: 0 });
/// and the first owned sector the condition tried now looked into, 0: none.
static LOOKED_INTO: AtomicU64 = AtomicU64::new(0);
/// The step of the last check put off, and how many before it in that step.
static LAST: Cell<(u64, u32)> = Cell::new((0, 0));
/// What waits to be told: a check's number and `Truths`,
static OUT: [Cell<[u32; 2]>; ROOM] = [const { Cell::new([0; 2]) }; ROOM];
/// so many;
static OUT_COUNT: Cell<usize> = Cell::new(0);
/// and since which step the first of them has waited, 0: all went.
static OUT_SINCE: Cell<u32> = Cell::new(0);

/// What this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// what found no room,
static FULL: AtomicU64 = AtomicU64::new(0);
/// steps the line had none,
static WAITED: AtomicU64 = AtomicU64::new(0);
/// conditions that had none in their check (`NODES`),
static MANY: AtomicU64 = AtomicU64::new(0);
/// and tries of this PC's own,
static TRIES: AtomicU64 = AtomicU64::new(0);
/// those after which all looked again.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Told and heard, on every PC in the same step:
static HEARD: AtomicU64 = AtomicU64::new(0);
/// for a check that was over by then,
static LATE: AtomicU64 = AtomicU64::new(0);
/// scripts that went on by it,
static YES: AtomicU64 = AtomicU64::new(0);
/// those of them that look on their own clock and did, or were over, in the step the word came in (`looks::go_on`),
pub(super) static ON_WORD: AtomicU64 = AtomicU64::new(0);
/// one number made of all,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and the most steps from a check that was put off to the first word about it.
static STEPS_MAX: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    NOW.set(Nodes::NONE);
    TO_TELL.set(Truths::default());
    IS_RIGHT.set(Truths::default());
    OUT_COUNT.set(0);
    OUT_SINCE.set(0);
    LAST.set((0, 0));
    SUM.store(0, Relaxed);
}

/// Conditions are told of.
pub(super) fn is_on() -> bool {
    alike::is_on() || saves::is_on()
}

/// A check begins, for an event (`is_event`) or by the script's own clock; so much is known of its conditions.
pub(super) fn begin(nodes: Nodes, is_event: bool) {
    NOW.set(nodes.begun());
    IS_EVENT.store(is_event, Relaxed);
    TO_TELL.set(Truths::default());
    IS_RIGHT.set(Truths::default());
}

/// The conditions of the check that ends; `all_true` came of it, or not and the script `is_over` with that. `is_open`: one of
/// them looked into an owned sector, and nobody has told how it stands. When only that keeps the script waiting, to go on or to
/// be over, it is told whatever it is.
/// FOUND BY READING (v3-scripts): some 1,470 of X4's scripts look once, and are over when it is not so. Nobody told them no,
/// for all took it for no; they would have looked on for ever, and gone on the day it became true.
pub(super) fn ended(all_true: bool, is_over: bool, is_open: bool) -> Nodes {
    let nodes = NOW.get().ended();
    if is_open {
        if all_true || is_over {
            let [Truths { of, yes }, right] = [TO_TELL.get(), IS_RIGHT.get()];
            TO_TELL.set(Truths { of: of | right.of, yes: yes | right.yes });
        }
        return nodes;
    }
    if !all_true {
        return nodes;
    }
    TO_TELL.set(Truths::default());
    if nodes.is_any_known() {
        count(&YES);
    }
    nodes.used()
}

/// The condition tried now looks into the sector `sector`, which another moment is right for.
pub(super) fn looked_into(sector: u64) {
    if LOOKED_INTO.load(Relaxed) == 0 {
        LOOKED_INTO.store(sector, Relaxed);
    }
}

/// X4 tries a condition: `x4s` does it.
extern "C" fn holds(condition: Address, event: Address, frame: Address, script: Address) -> u32 {
    let x4s = || CHECK.as_c_fn::<HoldsFn>()(condition, event, frame, script);
    if !is_on() || !looks::is_checking() {
        return x4s();
    }
    try_one(condition.value(), x4s)
}

/// See `holds`. What every PC takes it for; its owner sees how it really stands, and notes what is to be told.
fn try_one(condition: usize, x4s: impl Fn() -> u32) -> u32 {
    let before = looks::touched();
    LOOKED_INTO.store(0, Relaxed);
    let taken = x4s();
    let sector = LOOKED_INTO.load(Relaxed);
    if sector == 0 {
        return taken;
    }
    let mut nodes = NOW.get();
    let Some(place) = nodes.meet(condition, sector) else {
        count(&MANY);
        return taken;
    };
    NOW.set(nodes);
    let known = nodes.known(place);
    let is_event = IS_EVENT.load(Relaxed);
    if decides(sector) == Decides::Here && !(is_event && known.is_some()) {
        count(&TRIES);
        let rounds = nodes.rounds(place);
        stock::begin_try(rounds > 0);
        let is_so = answers::for_us(|| x4s() != 0);
        let is_again = stock::found_old() && rounds < ROUNDS;
        nodes = if is_again { nodes.again(place) } else { nodes.tried(place) };
        NOW.set(nodes);
        if is_again {
            count(&AGAIN);
            TO_TELL.set(TO_TELL.get().again(place));
        } else if nodes.is_news(place, is_event, taken != 0, is_so) {
            TO_TELL.set(TO_TELL.get().and(place, is_so));
        } else if nodes.is_open(place) {
            found(place, is_so);
        }
    }
    let Some(known) = known else {
        return taken;
    };
    looks::touch(before); // it is told, so the check need not wait for it
    known.into()
}

/// All PCs take the condition at `place` rightly for what it is, and nobody has told them.
pub(super) fn found(place: usize, is_so: bool) {
    IS_RIGHT.set(IS_RIGHT.get().and(place, is_so));
}

/// One more check is put off: its number, the same on every PC. The step stands above how many there were in it before. None:
/// too many in this step, and two with one number would hear each other's word. It waits for the turn.
pub(super) fn number() -> Option<u32> {
    let tick = gate::tick();
    let (last, many) = LAST.get();
    let many = if last == tick { many + 1 } else { 0 };
    LAST.set((tick, many));
    numbered(tick, many)
}

/// See `number`: in the step `tick` there were `many` before.
pub(super) fn numbered(tick: u64, many: u32) -> Option<u32> {
    (many < IN_STEP).then(|| (tick as u32).wrapping_mul(IN_STEP) | many)
}

/// How many steps ago the check with this number was put off first.
pub(super) fn steps_since(number: u32) -> u32 {
    (gate::tick() as u32).wrapping_sub(number / IN_STEP) % (u32::MAX / IN_STEP + 1)
}

/// The check with this number has these conditions: what this PC has to tell of them goes after this step. They, with that.
pub(super) fn tell(number: Option<u32>, nodes: Nodes) -> Nodes {
    let own = TO_TELL.get();
    TO_TELL.set(Truths::default());
    let Some(number) = number else { return nodes };
    if own.word() == 0 {
        return nodes;
    }
    let many = OUT_COUNT.get();
    let Some(place) = OUT.get(many) else {
        count(&FULL);
        return nodes;
    };
    place.set([number, own.word()]);
    OUT_COUNT.set(many + 1);
    nodes.told(own)
}

/// After a step, before this PC's message for its next input: tell what waits.
pub(super) fn write() {
    let many = OUT_COUNT.get();
    let now = many.min(EACH_STEP);
    if now == 0 {
        return;
    }
    let since = Some(OUT_SINCE.get()).filter(|&since| since != 0).unwrap_or(gate::tick() as u32);
    let words = |out: &mut Writer<'_>| {
        out.word(CODE);
        out.word(since);
        OUT[..now].iter().flat_map(Cell::get).for_each(|word| out.word(word));
    };
    let is_sent = if may_go_first(&OUT[..now], || records::has_news(CODE)) {
        news::send_first(core::iter::empty(), words)
    } else {
        news::send(words)
    };
    OUT_SINCE.set(if is_sent && now == many { 0 } else { since });
    if !is_sent {
        return count(&WAITED);
    }
    TOLD.fetch_add(now as u64, Relaxed);
    for i in now..many {
        OUT[i - now].set(OUT[i].get());
    }
    OUT_COUNT.set(many - now);
}

/// Whether these words may go in front of all that waits to be told. Not when one asks all to look again: what brings the
/// station up to date goes before that. Nor while an older word waits there: the last one about a condition is to come last.
pub(super) fn may_go_first(words: &[Cell<[u32; 2]>], older_waits: impl FnOnce() -> bool) -> bool {
    !words.iter().any(|own| Truths::from_word(own.get()[1]).asks_again()) && !older_waits()
}

/// Every PC in the same step: an owner has told how some conditions stand.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    super::delays::ANSWERS.end(from.word()?, || ());
    while let (Some(number), Some(word)) = (from.word(), from.word()) {
        let own = Truths::from_word(word);
        let sum = SUM.load(Relaxed);
        SUM.store(lockstep::seed(sum, gate::tick(), number.into(), word.into(), 0, 0), Relaxed);
        match looks::hear(number, own) {
            Some(true) => _ = STEPS_MAX.fetch_max(steps_since(number).into(), Relaxed),
            Some(false) => {}
            None => count(&LATE),
        }
    }
    looks::go_on();
    Some(&HEARD)
}

/// X4's entry for the try of a condition is ours. Both addresses are X4's own, or nothing is written.
pub(super) fn install() -> bool {
    [CHECK_SLOT.rva, CHECK.rva].into_iter().all(image::mapped)
        && patch::swap_entry(entry(), x4s_code(), code())
}

/// It is X4's again.
pub(super) fn restore() -> bool {
    patch::swap_entry(entry(), code(), x4s_code())
}

/// Where it stands.
fn entry() -> Address {
    image::address(CHECK_SLOT.rva)
}

/// What X4 has there.
fn x4s_code() -> Address {
    image::address(CHECK.rva)
}

/// What we have.
fn code() -> Address {
    Code::of::<HoldsFn>(holds).address()
}

/// The part of the `PERF_UNLIKE` row. The first is the same on every PC.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_yn_on_word", ON_WORD.load(Relaxed));
    row.u64("sown_yn_again", AGAIN.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_yn_on", is_on().into());
    row.u64("sown_yn_tries", TRIES.load(Relaxed));
    row.u64("sown_yn_told", TOLD.load(Relaxed));
    row.u64("sown_yn_heard", HEARD.load(Relaxed));
    row.u64("sown_yn_late", LATE.load(Relaxed));
    row.u64("sown_yn_yes", YES.load(Relaxed));
    row.hex64("sown_yn_sum", SUM.load(Relaxed));
    row.u64("sown_yn_steps_max", STEPS_MAX.load(Relaxed));
    row.u64("sown_yn_many", MANY.load(Relaxed));
    row.u64("sown_yn_full", FULL.load(Relaxed));
    row.u64("sown_yn_waited", WAITED.load(Relaxed));
}
