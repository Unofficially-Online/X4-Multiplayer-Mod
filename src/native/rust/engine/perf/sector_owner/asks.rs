//! What mission scripts at work ask of the sectors that have an owner, and the scripts of ships and stations outside
//! them, for the log of a test (check=true). Every PC runs these scripts, and each must get the same answers, or they
//! decide otherwise on one of them: another order, a ship more.
//! The step check shows that some hundred lines later, as a number that is not the same. Here each search that finds
//! something in such a sector is a line of its own, with what it found, and the looks of one script in one step are one.
//! Each renewal of a station's offers there is a line too (`stock`), what the looks got (`answers`), and each search for
//! offers (`trade::searches`).
//! A reader compares the lines of two PCs step by step: the first that is not on both, or not the same, is the cause.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep};

use super::leave;
use super::pending::Kind;

/// Lines that wait for the log at most. A step's row takes some forty of `steered` and `gives_way`, which tell four steps in one, and
/// the log takes eight rows a step. In a battle one step alone had 600 (`gives_way`, MEASURED), and `first_steps` has sixty in each.
pub(super) const WAITING: usize = 4096;
/// Letters of a script's name.
pub(super) const NAME: usize = 48;
/// Objects of an owned sector a line names: a search the first it found, a line of answers the first that were asked.
pub(super) const NAMED: usize = 8;
/// Things a line of answers names at most. MEASURED: in three of five causes of 26 Dec (hl01-loop 7,982, hl03-loop 3,431,
/// test-goon-0503 9,248) the one thing that answered otherwise stood behind the eighth, among 24 to 49, and no log had its name.
/// All of hl03-loop's lines of up to 64 are 2.3 MB more in 15. A line with fewer things than looks was cut.
pub(super) const LONG: usize = 64;
/// Things behind the eighth that wait for the log at most. MEASURED (order311-0592-loop3, 3,723): the parts of one sector that opened
/// (`kid_lines`) were more than 7,168, and 56 of its things had no line for them.
pub(super) const MORE: usize = 1 << 14;
/// The path of a line of answers, above the property's number: no script has it.
const ANSWERED: u64 = 0x3d << 56;
/// The path of a line of `flight_seen` is its script's, but for this.
const FLIGHT: u64 = 0x3e << 56;
/// The same for a line of `hears_later`.
const HEARS: u64 = 0x3c << 56;
/// Bytes a line can need: its name, its numbers and its first objects.
const LINE: usize = NAME + 64 + NAMED * 22;
/// Bytes of a row at most: the log cuts one behind 8,192 (MEASURED: 40 rows of hl03-loop had lost their end). What is left comes
/// in the step's next row.
const ROW: usize = 8000;
/// Bytes one thing and its answer can need.
const THING: usize = 22;

/// One line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ask {
    /// The step.
    pub(super) tick: u64,
    /// The key of the script's path.
    pub(super) path: u64,
    /// Its name.
    pub(super) name: [u8; NAME],
    /// It searched; else it looked at objects.
    pub(super) is_search: bool,
    /// The objects found, or the looks.
    pub(super) times: u32,
    /// All the keys found, one laid over the other: when one more is found on one PC, the two sums differ by its key. For
    /// looks a number made of the objects and what was asked of them.
    pub(super) sum: u64,
    /// How many of the found ones lie in an owned sector,
    pub(super) owned: u32,
    /// and how many only this PC has.
    pub(super) only_here: u32,
    /// The first of those in an owned sector, by key.
    pub(super) first: [u64; NAMED],
    /// What these answered, for a line of answers: the last bits of a number made of it.
    pub(super) answers: [u16; NAMED],
}

impl Ask {
    /// Nothing asked.
    pub(super) const NONE: Self = Self {
        tick: 0,
        path: 0,
        name: [0; NAME],
        is_search: false,
        times: 0,
        sum: 0,
        owned: 0,
        only_here: 0,
        first: [0; NAMED],
        answers: [0; NAMED],
    };

    /// A search found the object with this `key`; None: only this PC has it.
    pub(super) fn found(&mut self, key: Option<u64>, is_owned: bool) {
        self.times += 1;
        self.sum ^= key.unwrap_or(0);
        self.only_here += u32::from(key.is_none());
        if is_owned {
            if let Some(place) = self.first.get_mut(self.owned as usize) {
                *place = key.unwrap_or(0);
            }
            self.owned += 1;
        }
    }

    /// The script looked at the property `number` of the object with this key.
    pub(super) fn looked(&mut self, key: u64, number: u32) {
        self.times += 1;
        self.sum = lockstep::seed(self.sum, key, u64::from(number), 0, 0, 0);
    }

    /// The object with this key gave `answer`. True: it is behind the eighth, and the line itself has no place for it.
    fn gave(&mut self, key: u64, answer: u64) -> bool {
        let at = self.owned as usize;
        let has_place = at < NAMED;
        if has_place {
            (self.first[at], self.answers[at]) = (key, answer as u16);
            self.owned += 1;
        }
        !has_place
    }

    /// The line.
    fn write(&self, row: &mut Row<'_>) {
        let letters = self.name.iter().position(|&letter| letter == 0).unwrap_or(NAME);
        row.append_text(" ").append_chars(&self.name[..letters]);
        row.append_text(if self.is_search { ":s:" } else { ":r:" });
        row.append_uint(self.times).append_text(":").append_hex_u64(self.sum);
        if self.is_search {
            row.append_text(":").append_uint(self.owned).append_text(":").append_uint(self.only_here);
        }
        for (i, &key) in self.first.iter().take(self.owned as usize).enumerate() {
            row.append_text(":").append_hex_u64(key);
            if let Some(&answer) = self.answers.get(i).filter(|_| !self.is_search) {
                row.append_text("/").append_hex(u32::from(answer));
            }
        }
    }
}

/// A thing behind the eighth of a line of answers. Beside the lines, for each look copies its line.
#[derive(Clone, Copy)]
struct Another {
    /// The number of its line,
    line: usize,
    /// its key,
    key: u64,
    /// and what it answered.
    answer: u16,
}

/// The lines that wait, the oldest first.
pub(super) struct Asks {
    /// Their places, one after the other in a circle.
    lines: [Cell<Ask>; WAITING],
    /// Lines written,
    written: AtomicUsize,
    /// and of those in the log.
    read: AtomicUsize,
    /// Lines without a place.
    lost: AtomicU64,
    /// What stands behind the eighth thing of a line, in a circle, too: in the order it was asked.
    more: [Cell<Another>; MORE],
    /// How many of these there were,
    more_written: AtomicUsize,
    /// and how many of them are in the log or have gone with their lines.
    more_read: AtomicUsize,
}

impl Asks {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            lines: [const { Cell::new(Ask::NONE) }; WAITING],
            written: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            lost: AtomicU64::new(0),
            more: [const { Cell::new(Another { line: 0, key: 0, answer: 0 }) }; MORE],
            more_written: AtomicUsize::new(0),
            more_read: AtomicUsize::new(0),
        }
    }

    /// One more thing behind the eighth. Without a place it is left out: the line names fewer things than looks then.
    fn add_more(&self, another: Another) {
        let end = self.more_written.load(Relaxed);
        if end - self.more_read.load(Relaxed) < MORE {
            self.more[end % MORE].set(another);
            self.more_written.store(end + 1, Relaxed);
        }
    }

    /// What stands behind the eighth thing of the line with this number.
    fn more_of(&self, line: usize) -> impl Iterator<Item = Another> {
        let waiting = self.more_read.load(Relaxed)..self.more_written.load(Relaxed);
        waiting.map(|i| self.more[i % MORE].get()).filter(move |own| own.line == line)
    }

    /// The numbers of the lines that wait.
    fn waiting(&self) -> core::ops::Range<usize> {
        self.read.load(Relaxed)..self.written.load(Relaxed)
    }

    /// One more line.
    pub(super) fn add(&self, ask: Ask) {
        let waiting = self.waiting();
        if waiting.len() == WAITING {
            self.lost.fetch_add(1, Relaxed);
            return;
        }
        self.lines[waiting.end % WAITING].set(ask);
        self.written.store(waiting.end + 1, Relaxed);
    }

    /// The script of `new` looked at the property `number` of the object `key` in that step: its line there goes on. For
    /// a line of answers `key` is made of all that, and `answer` is the object with what it gave.
    pub(super) fn look(&self, new: Ask, key: u64, number: u32, answer: Option<(u64, u64)>) {
        let same = |own: &Ask| !own.is_search && own.path == new.path;
        let mut of_step = self
            .waiting()
            .rev()
            .map(|i| (i, &self.lines[i % WAITING]))
            .take_while(|(_, own)| own.get().tick == new.tick);
        let found = of_step.find(|(_, own)| same(&own.get()));
        let place = found.map(|(_, own)| own);
        let mut own = place.map_or(new, Cell::get);
        own.looked(key, number);
        if let Some((object, answer)) = answer
            && own.gave(object, answer)
            && own.times as usize <= LONG
            && let Some((line, _)) = found
        {
            self.add_more(Another { line, key: object, answer: answer as u16 });
        }
        match place {
            Some(place) => place.set(own),
            None => self.add(own),
        }
    }

    /// The line `own` with the things `all` gives, each a name and a number: the last 16 bits of that stand behind the name.
    pub(super) fn things(&self, own: Ask, all: impl FnOnce(&mut dyn FnMut(u64, u64))) {
        all(&mut |thing, number| self.look(own, thing, number as u32, Some((thing, number))));
    }

    /// The lines of the oldest step into `out`, as many as have room there; the bytes. The others stay.
    pub(super) fn take(&self, out: &mut [u8]) -> usize {
        let room = out.len().min(ROW);
        let waiting = self.waiting();
        if waiting.is_empty() || room < 2 * LINE {
            return 0;
        }
        let tick = self.lines[waiting.start % WAITING].get().tick;
        let mut row = Row::begin(out);
        row.append_text("tick=").append_u64(tick);
        row.append_text(" lost=").append_u64(self.lost.load(Relaxed));
        let mut read = waiting.start;
        while read < waiting.end && row.len() + LINE < room {
            let own = self.lines[read % WAITING].get();
            let is_long = !own.is_search && own.times as usize > NAMED;
            let things = if is_long { self.more_of(read).count() } else { 0 };
            // A long line that does not fit behind others begins the next row; one that fits into no row is cut.
            if own.tick != tick || read > waiting.start && row.len() + LINE + things * THING >= room {
                break;
            }
            own.write(&mut row);
            if is_long {
                for another in self.more_of(read) {
                    if row.len() + THING < room {
                        row.append_text(":").append_hex_u64(another.key);
                        row.append_text("/").append_hex(u32::from(another.answer));
                    }
                }
            }
            read += 1;
        }
        self.read.store(read, Relaxed);
        self.let_go(read);
        row.len()
    }

    /// What belongs to the lines before `line` has gone with them.
    fn let_go(&self, line: usize) {
        let [mut read, end] = [&self.more_read, &self.more_written].map(|own| own.load(Relaxed));
        while read < end && self.more[read % MORE].get().line < line {
            read += 1;
        }
        self.more_read.store(read, Relaxed);
    }

    /// Nothing waits any longer.
    pub(super) fn forget(&self) {
        self.more_read.store(self.more_written.load(Relaxed), Relaxed);
        self.read.store(self.written.load(Relaxed), Relaxed);
        self.lost.store(0, Relaxed);
    }
}

/// This session's.
static ASKS: Asks = Asks::new();
/// The log wants them: it has asked for a row.
static WANTED: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    WANTED.store(false, Relaxed);
    ASKS.forget();
}

/// The log wants to know what mission scripts ask.
pub(super) fn wanted() -> bool {
    WANTED.load(Relaxed)
}

/// A line of the script with the path `path` and the name `name`, in this step.
fn begin(path: u64, name: [u8; NAME]) -> Ask {
    Ask { tick: gate::tick(), path, name, ..Ask::NONE }
}

/// The key of the object at `object`; None: only this PC has it.
fn key_of(object: usize) -> Option<u64> {
    leave::key_of(Address::new(object).offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// The name of the script of the ship or station with this key: `#` and the key.
pub(super) fn name_of(key: u64) -> [u8; NAME] {
    let mut name = [0; NAME];
    let digits = (key.max(1).ilog2() / 4 + 1) as usize;
    name[0] = b'#';
    for (i, letter) in name[1..=digits].iter_mut().enumerate() {
        *letter = b"0123456789abcdef"[(key >> (4 * (digits - 1 - i)) & 15) as usize];
    }
    name
}

/// Every PC renewed what the station with this key offers: `$` and the key, how many offers, a number made of them and of
/// what it has, two of what else its prices hang on (`insides`) and one of what is booked there (`trade::booked`).
pub(super) fn renewed(station: u64, offers: u32, sum: u64, inside: [u64; 3]) {
    let mut name = name_of(station);
    name[0] = b'$';
    let mut own = Ask { times: offers, sum, owned: 3, ..begin(!station, name) };
    [own.first[0], own.first[1], own.first[2]] = inside;
    ASKS.add(own);
}

/// What waits in the sector with this key, one kind of event: `!`, the key, `@` and the kind; then how many, whose they are,
/// how many of objects only this PC has, and when they are due.
pub(super) fn waits(sector: u64, kind: &Kind) {
    let mut name = name_of(sector);
    name[0] = b'!';
    let length = name.iter().position(|&letter| letter == 0).unwrap_or(NAME);
    let kind_name = name_of(u64::from(kind.table));
    for (to, letter) in name[length..].iter_mut().zip(kind_name.into_iter().take_while(|&letter| letter != 0))
    {
        *to = letter;
    }
    name[length] = b'@';
    let mut own = begin(!sector, name);
    (own.is_search, own.times, own.sum, own.only_here) = (true, kind.count, kind.who, kind.strangers);
    (own.owned, own.first[0]) = (1, kind.when);
    ASKS.add(own);
}

/// Every PC read the ship with this key in this step: `letter` and the key; then a count, two bits of each part of it, and
/// one more number.
pub(super) fn of_ship(letter: u8, key: u64, times: u32, parts: u64, number: u64) {
    let mut name = name_of(key);
    name[0] = letter;
    let mut own = begin(key ^ u64::from(letter) << 56, name);
    (own.times, own.sum, own.owned, own.first[0]) = (times, parts, 1, number);
    ASKS.add(own);
}

/// Every PC read what the people of the ship with this key did since it crossed: `{` and the key; then how often, one number
/// of it all, and the first `named` words of `first` (`ran`).
pub(super) fn of_runs(key: u64, times: u32, sum: u64, first: [u64; NAMED], named: usize) {
    of_words(b'{', key, times, sum, first, named);
}

/// The same for any `letter`: every PC read the ship with this key in this step.
pub(super) fn of_words(letter: u8, key: u64, times: u32, sum: u64, first: [u64; NAMED], named: usize) {
    let mut name = name_of(key);
    name[0] = letter;
    let mut own = begin(key ^ u64::from(letter) << 56, name);
    (own.is_search, own.times, own.sum) = (true, times, sum);
    (own.owned, own.first) = (named as u32, first);
    ASKS.add(own);
}

/// Every PC read the ship or station with this key in this step: `letter` and the key; then how many things `all` gave, one
/// number for them all, and each with its name (`Asks::things`), so that a reader finds the one that is otherwise.
pub(super) fn of_things(letter: u8, key: u64, all: impl FnOnce(&mut dyn FnMut(u64, u64))) {
    let mut name = name_of(key);
    name[0] = letter;
    ASKS.things(begin(key ^ u64::from(letter) << 56, name), all);
}

/// The same, a line of its own for the `part` of what there is to say of it: behind the key a dot and that digit.
pub(super) fn of_part(letter: u8, key: u64, part: u8, all: impl FnOnce(&mut dyn FnMut(u64, u64))) {
    let path = key ^ u64::from(letter) << 56 ^ u64::from(part) << 48;
    ASKS.things(begin(path, part_name(letter, key, part)), all);
}

/// The name of a line of `in_parts`.
pub(super) fn part_name(letter: u8, key: u64, part: u8) -> [u8; NAME] {
    let mut name = name_of(key);
    name[0] = letter;
    let length = name.iter().position(|&letter| letter == 0).unwrap_or(0);
    name[length] = b'.';
    name[length + 1] = name_of(part.into())[1];
    name
}

/// Every PC read the sector with this key in this step, and `thing` there has `number`: the line `letter`, the key, a dot and one
/// of sixteen, by the thing's key, so that one thing more on one PC changes one line. Each names its first `LONG`.
pub(super) fn in_parts(letter: u8, sector: u64, thing: u64, number: u64) {
    let part = (lockstep::mix(thing) % 16) as u8;
    let path = sector ^ u64::from(letter) << 56 ^ u64::from(part) << 48;
    ASKS.look(begin(path, part_name(letter, sector, part)), thing, number as u32, Some((thing, number)));
}

/// The two lines of a search for offers, both begun as `own`: the stations they are of, so that one offer more names its
/// station, and the whole list in its order. `found`: the station's key, whether it is in an owned sector, and a number
/// made of what is offered.
pub(super) fn of_offers(own: Ask, found: impl Iterator<Item = (Option<u64>, bool, u64)>) -> [Ask; 2] {
    let mut stations = Ask { is_search: true, ..own };
    let mut list = own;
    for (station, is_owned, what) in found {
        stations.found(station, is_owned);
        list.times += 1;
        list.sum = lockstep::seed(list.sum, station.unwrap_or(0), what, 0, 0, 0);
    }
    [stations, list]
}

/// A script every PC runs searched the space with this key for offers and gets `found` (`of_offers`): `%` and the key. Left
/// out when neither the space nor one of the stations is in an owned sector.
pub(super) fn offers(space: u64, is_owned: bool, found: impl Iterator<Item = (Option<u64>, bool, u64)>) {
    let mut name = name_of(space);
    name[0] = b'%';
    let lines = of_offers(begin(!space, name), found);
    if is_owned || lines[0].owned != 0 {
        lines.into_iter().for_each(|line| ASKS.add(line));
    }
}

/// The key of the script of the ship or station `entity`; 0: only this PC has it.
pub(super) fn script_of(entity: usize) -> u64 {
    key_of(entity).unwrap_or(0)
}

/// The ship or station `entity`, outside the owned sectors, looked at the property `number` of `object`, inside.
pub(super) fn ship_looked(entity: usize, object: usize, number: u32) {
    let key = key_of(entity).unwrap_or(0);
    looked(key, name_of(key), object, number);
}

/// The ship or station `entity`, outside, searched and gets `found`.
pub(super) fn ship_searched(entity: usize, found: impl Iterator<Item = (usize, bool)>) {
    let key = key_of(entity).unwrap_or(0);
    searched(key, name_of(key), found);
}

/// The script with this path and name, at work, looked at the property `number` of `object`, in an owned sector.
pub(super) fn looked(path: u64, name: [u8; NAME], object: usize, number: u32) {
    ASKS.look(begin(path, name), key_of(object).unwrap_or(0), number, None);
}

/// The script `path` looks at the property `number` of `object`, in an owned sector, and gets `answer` (`answers`): the
/// line of all such looks of this step, `=` and the property.
pub(super) fn answered(path: u64, object: usize, number: u32, answer: u64) {
    let mut name = name_of(u64::from(number));
    name[0] = b'=';
    let key = key_of(object).unwrap_or(0);
    let look = lockstep::seed(0, path, key, answer, 0, 0);
    ASKS.look(begin(ANSWERED | u64::from(number), name), look, number, Some((key, answer)));
}

/// Of the object with this key every PC says the same in this step, `what`: the line of all such in it, `letter`.
pub(super) fn listed(letter: u8, key: u64, what: u16) {
    let mut name = [0; NAME];
    name[0] = letter;
    let own = begin(ANSWERED | u64::from(letter) << 32, name);
    ASKS.look(own, key, what.into(), Some((key, what.into())));
}

/// A place on its way into X4 or out of it, bit by bit: x and z as they are, for the object, y in the answer. The line of all
/// of this step, `=` and `number`.
pub(super) fn placed(number: u32, [x, y, z]: [u32; 3]) {
    let mut name = name_of(u64::from(number));
    name[0] = b'=';
    let [at, y] = [u64::from(x) << 32 | u64::from(z), u64::from(y)];
    let look = lockstep::seed(0, at, y, 0, 0, 0);
    ASKS.look(begin(ANSWERED | u64::from(number), name), look, number, Some((at, y)));
}

/// The script with this path and name, the ship's or station's with the key `whose` (0: a mission's), saw how `ship`, in an
/// owned sector, flies: a line of its own, `&` and the name, for the looks every PC does. Where only one PC has it, the name
/// says why, and `action`, the number of X4's action the script was at, says where: MEASURED (board57b-ways, step 5,277), X4 looked
/// eight times within order.restock.subordinates on one PC alone, and nothing told by which of its actions.
pub(super) fn flight_seen(
    path: u64,
    mut name: [u8; NAME],
    [whose, action]: [u64; 2],
    ship: usize,
    number: u32,
) {
    name.copy_within(..NAME - 1, 1);
    name[0] = b'&';
    ASKS.look(begin(path ^ FLIGHT, name), key_of(ship).unwrap_or(0), number, Some((whose, action)));
}

/// The script with this path and name is to hear the event `keyword`, and waits for what the owner of `sector` says: a line of
/// its own, `?` and the name, with the event, the sector and the event's `objects`. Every PC puts the same ones off. MEASURED
/// in hl07-loop: one more on PC 1 alone between the steps 3,980 and 4,040 (`sown_lk_heard` 624|623), and no log named it.
pub(super) fn hears_later(
    path: u64,
    mut name: [u8; NAME],
    keyword: u32,
    sector: u64,
    objects: impl Iterator<Item = u64>,
) {
    name.copy_within(..NAME - 1, 1);
    name[0] = b'?';
    let own = begin(path ^ HEARS, name);
    ASKS.look(own, sector, keyword, Some((sector, keyword.into())));
    objects.for_each(|key| ASKS.look(own, key, keyword, Some((key, keyword.into()))));
}

/// The script with this path and name, at work, searched and gets `found`: each object, and whether it is in an owned
/// sector.
pub(super) fn searched(path: u64, name: [u8; NAME], found: impl Iterator<Item = (usize, bool)>) {
    let mut ask = Ask { is_search: true, ..begin(path, name) };
    found.for_each(|(object, is_owned)| ask.found(key_of(object), is_owned));
    ASKS.add(ask);
}

/// What C asks (session/own_snap/own_snap.h, op 25).
mod to_c {
    use super::{ASKS, Relaxed, WANTED};

    x4::c_api_function! { [] x4sown asks_take(out: *mut u8, capacity: usize) -> usize = {
        WANTED.store(true, Relaxed);
        ASKS.take(x4::c::slice_mut(out, capacity))
    } }
}
