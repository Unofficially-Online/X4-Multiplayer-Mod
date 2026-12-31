//! What a script gets when it asks for a property of something in an owned sector, for the log of a test (check=true).
//! Every PC runs the scripts of missions and of ships outside, and each answers from its own copy of that sector. A kind of
//! property that gives something else on one PC is a way for the worlds to part. One game shows all of them: for each step
//! the log has a line per kind, `=KIND:r:LOOKS:NUMBER`, the number made of who asked, about what, and every answer
//! (`asks`). Two PCs must have the same lines; a script's own line beside it says whether they asked the same.
//! X4 works the answer out twice then, for us just before the script gets its own; nothing is drawn or moved by the first
//! that the second would not. Only a test does this.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::property_path::proposed as property_path;
use x4::data::{script, thread_state, value};
use x4::{Address, Cell, Row, guard, tls};

use super::events::count;
use super::values::{self, Fresh, Writer};
use super::{asks, groups, leave, local, told};

/// X4's read of a property: the object, the property and the path it stands in, which says where the answer goes.
type ReadFn = extern "C" fn(usize, Address, Address) -> u8;
/// X4's release of a value.
type ReleaseFn = extern "C" fn(Address);

/// The words of a path.
const PATH: usize = property_path::BYTES as usize / size_of::<u64>();
/// Words of an answer that are looked at, at most.
const WORDS: usize = 512;
/// The number of an answer that had no room.
pub(super) const LONG: u64 = 1;
/// The number of "there is none".
pub(super) const NONE: u64 = 0;

/// X4 works out an answer for us.
static ASKING: AtomicBool = AtomicBool::new(false);
/// It is what this PC's own X4 says (`plain`).
static PLAIN: AtomicBool = AtomicBool::new(false);
/// The words of an answer.
static ANSWER: [Cell<u32>; WORDS] = [const { Cell::new(0) }; WORDS];
/// Answers looked at.
static ANSWERS: AtomicU64 = AtomicU64::new(0);
/// Values in them of a type no other PC can read.
static UNREAD: AtomicU64 = AtomicU64::new(0);

/// What X4 reads now is for us: it is no look of a script's.
pub(super) fn asking() -> bool {
    ASKING.load(Relaxed)
}

/// The script with the key `path` is about to read the property `number`, `property`, of `object`, on its way along `way`:
/// a line for what it gets. `read` is the object X4 reads for that (`hangs`).
pub(super) fn note(path: u64, [object, read]: [usize; 2], number: u32, property: Address, way: Address) {
    count(&ANSWERS);
    asks::answered(path, object, number, of(read, property, way));
}

/// The answer as a number that is the same on every PC with the same answer.
pub(super) fn of(object: usize, property: Address, way: Address) -> u64 {
    let block = tls::x4_block();
    if block.is_null() || way.is_null() {
        return NONE;
    }
    let (mut own, mut got) = (way.load_plain::<[u64; PATH]>(), Fresh::new());
    let to = got.at();
    own[property_path::ANSWER / size_of::<u64>()] = to.value() as u64;
    let own = Address::new(own.as_mut_ptr() as usize);
    let there_is = unseen(block, || {
        script::proposed::function::COMPONENT_EVALUATOR.as_c_fn::<ReadFn>()(object, property, own) != 0
    });
    let mut writer = Writer::new(&ANSWER, leave::key_by_all, |_| count(&UNREAD));
    let kind = to.load_plain::<u32>();
    let held = to.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<Address>();
    if kind == groups::GROUP && groups::is_told(held) {
        writer.word(kind);
        groups::write(held, &mut writer);
    } else {
        writer.value(to);
        if !values::is_sent(kind) {
            // That there is one can be seen all the same.
            writer.word(kind);
        }
    }
    let number = writer.end().map_or(LONG, |words| values::sum(&ANSWER[..words]));
    if values::is_counted(kind) {
        value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(to);
    }
    if there_is { number } else { NONE }
}

/// What X4 says to the property at `property` of `object` alone, whatever a script reads behind it, when that is a list of objects:
/// the key of each to `to`, in X4's order, 0 for one only this PC has. False: that is no list, or one without room.
pub(super) fn listed(object: usize, property: Address, to: impl FnMut(u64)) -> bool {
    let mut alone = [0u64; PATH];
    let answer = of(object, property, Address::new(alone.as_mut_ptr() as usize));
    ![NONE, LONG].contains(&answer) && each_in(&ANSWER, to)
}

/// The same of the words `words`, as `Writer::value` writes a list.
pub(super) fn each_in(words: &[Cell<u32>], mut to: impl FnMut(u64)) -> bool {
    let mut words = words.iter().map(Cell::get);
    if words.next() != Some(value::proposed::TYPE_LIST) {
        return false;
    }
    let count = words.next().unwrap_or(0);
    for _ in 0..count {
        let is_named = words.next().is_some_and(|kind| kind != values::NOTHING);
        let mut half = || if is_named { words.next().map_or(0, u64::from) } else { 0 };
        let [low, high] = [half(), half()];
        to(high << 32 | low);
    }
    true
}

/// What X4 reads now is what this PC has, whatever others were told.
pub(super) fn is_plain() -> bool {
    PLAIN.load(Relaxed)
}

/// What this PC's own X4 says to the property `number` of the live object at `object`, as X4 lays a value out. None: nothing, or
/// something X4 counts the holders of.
pub(super) fn plain(object: Address, number: u32) -> Option<[u64; 2]> {
    let (mut asked, mut got, mut way) = (Fresh::property(number), Fresh::new(), [0u64; PATH]);
    let to = got.at();
    way[property_path::ANSWER / size_of::<u64>()] = to.value() as u64;
    let way = Address::new(way.as_mut_ptr() as usize);
    let read = script::proposed::function::COMPONENT_EVALUATOR.as_c_fn::<ReadFn>();
    let was = PLAIN.swap(true, Relaxed);
    let look = || for_us(|| read(object.value(), asked.at(), way) != 0);
    let there_is = guard::finally(look, || PLAIN.store(was, Relaxed));
    let kind = to.load_plain::<u32>();
    if values::is_counted(kind) {
        value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn::<ReleaseFn>()(to);
        return None;
    }
    there_is.then(|| to.load_plain::<[u64; 2]>())
}

/// For a test (`word_census`): the property `number` of the live object at `object`, as a script every PC runs gets it and as
/// this PC's own X4 says it, each as one number (`of`). `another`: the runtime ID of the thing a word is asked about, as in
/// `distanceto`. Nothing comes of it, see `for_us`.
pub(super) fn both(object: Address, number: u32, another: Option<u64>) -> [u64; 2] {
    let (mut asked, mut way) = (Fresh::property(number), [0u64; PATH]); // no word stands behind it
    let behind = [u64::from(value::TYPE_COMPONENT), another.unwrap_or(0)];
    if another.is_some() {
        way[0] = behind.as_ptr().expose_provenance() as u64;
        way[property_path::MANY / size_of::<u64>()] = 1;
    }
    let (asked, way) = (asked.at(), Address::new(way.as_ptr().expose_provenance()));
    let look = || local::for_us(false, || of(object.value(), asked, way));
    let given = told::as_given(look);
    let was = PLAIN.swap(true, Relaxed);
    let own = guard::finally(|| told::for_us(look), || PLAIN.store(was, Relaxed));
    [given, own]
}

/// `body` has X4 work out a condition for this PC alone (`truths`): with the world as this PC has it, counted nowhere, and
/// nothing is moved by it: a station it looks at makes nothing and offers nothing for that (`local::for_us`).
pub(super) fn for_us<R: Default>(body: impl FnOnce() -> R) -> R {
    let block = tls::x4_block();
    if block.is_null() { R::default() } else { told::for_us(|| local::for_us(true, || unseen(block, body))) }
}

/// `body` has X4 work out something no script asked for; `block` is X4's own of this thread. The next draw is what it was.
fn unseen<R: Default>(block: Address, body: impl FnOnce() -> R) -> R {
    let word = block.offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    guard::finally(|| while_asking(body), || word.store_plain::<u64>(before))
}

/// While `body` runs X4 reads for us (`asking`), also behind another such read in it: the owner's own try of a condition
/// (`truths`) goes on after a line of the log. MEASURED in q88-quick: behind that its six looks at a hull counted as everybody's.
pub(super) fn while_asking<R: Default>(body: impl FnOnce() -> R) -> R {
    let was = ASKING.swap(true, Relaxed);
    guard::finally(body, || ASKING.store(was, Relaxed))
}

/// Another session begins.
pub(super) fn forget() {
    ASKING.store(false, Relaxed);
    PLAIN.store(false, Relaxed);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_an_looked", ANSWERS.load(Relaxed));
    row.u64("sown_an_unread", UNREAD.load(Relaxed));
}
