//! For a test: since when NAMED stations lack what they lack, step by step, and who looked at them.
//! A station notes the second in which a ware began to lack, and prices hang on it. MEASURED (recorded game C, kit 0539, step
//! 1,570): one station of 727 renewals had other seconds on each PC. On PC 2 they were from before the game was loaded, on PC 1 the
//! latest was that of the renewal itself; so a ware had been forgotten there and was noted anew. The renewals come once in 60
//! seconds and say no more: whether that was in loading, before the sectors had owners, or in one PC's own work.
//!
//! `X4MP_STATION_SINCE=KEY,KEY`: up to `STATIONS` stations by their keys, in hex, on every PC that has the switch. Unset: nothing.
//! A key goes for ONE world: in a new one it may be any thing. MEASURED (starts42-st, step 1): such a thing was read as a station,
//! and X4 fell on both PCs. One that is no station stands in one row, `KEY=none`, and is not read.
//! As each step begins, a station whose seconds are others than a step ago, and each one once at the start, stands in a row
//! `SECTOR_OWNER_SINCE`: its key, `=` and the word of its renewals (`insides`), then ` (list.ware.second,..)` with all that is noted
//! there, and ` looks=` with those X4 let through since the step before: `marks` in hex, `:` and the script of a ship or station.
//! When its offers are made anew it stands in a row `SECTOR_OWNER_OFFERED`: its key, ` (` with a word for each offer, `b` (it buys)
//! or `s` (it sells), the end of the ware's key, `.` and how much, `/` and how much it wanted, `.` and the price; then ` has=` with
//! each thing it has for its weapons and its drones, `:` all of them, `/` those that are out, as X4 counts them, and ` kept=` with
//! what every PC was told of them. MEASURED (recorded game H, kits 0534 and 0539): a station offered other amounts on each PC for
//! one renewal or some, with its holds, bookings, prices and supplies alike; which ware it was, no row said.
//!
//! `X4MP_STATION_SINCE=all`: every station, for a world whose keys nobody knows yet. A row stands only when what the first of a
//! station's two sets says is otherwise behind a look, or was already before it (`apart=`, what the last look had left): X4
//! changes that nearly never. Behind the look stand ` was=` and ` now=`: the short number of that set, that of its list of
//! targets, and whether X4 had its mark that this list is right; then that of its list of supplies, and whether X4 had its mark
//! to work that one out anew. READING (0x43ed20): the look asks both lists, and a ware that is not in both is forgotten.
//! MEASURED (lone54f-zones, 0554f): two stations forgot all five wares on one PC, with the same targets on both.
//!
//! The step in the row is the one that begins; what changed did so in the one before it, or between the two.
//! Nothing of X4's is changed by it, and it is no part of a game people play.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, container};
use x4::{Address, Cell, Row, gate, lockstep, net, registry};

use super::asks::NAME;
use super::stores::{self, Things};
use super::trade::{self, follows};
use super::{attention, insides, leave, local, stock, supplied, told, wrote};
use crate::determinism::navigation::tempzone_local;
use crate::determinism::scripts::md::script_rng;

/// What the station's own supplies are made of: a list like that of its targets, null without any,
const SUPPLIES: usize = 0xa90;
/// and X4's mark that it is to be worked out anew.
const SUPPLIES_OLD: usize = 0xa78;
/// The switch.
const SWITCH: &core::ffi::CStr = c"X4MP_STATION_SINCE";
/// Its word for every station,
const EVERY: &[u8] = b"all";
/// so many of them looked at in one step at most,
const SEEN: usize = 256;
/// and so many remembered.
const KEPT: usize = 1 << 13;
/// Stations at most,
pub(super) const STATIONS: usize = 4;
/// looks at one in a step that are shown,
const LOOKS: usize = 6;
/// and seconds of one.
const SECONDS: usize = 40;

/// X4 looked at a station.
#[derive(Clone, Copy)]
struct Look {
    /// How: see `marks`,
    marks: u32,
    /// and in which script.
    script: [u8; NAME],
}

/// A station that is watched.
struct Station {
    /// Its key.
    key: AtomicU64,
    /// The word it had last; `NEVER`: none yet.
    word: AtomicU64,
    /// Looks since the step before, all of them,
    many: AtomicUsize,
    /// and the first.
    looks: [Cell<Look>; LOOKS],
}

/// No word yet. A station has it only if four short numbers were all full.
const NEVER: u64 = u64::MAX;
/// The thing with this key is no station. A station has it as rarely.
pub(super) const NONE: u64 = u64::MAX - 1;

/// See `Station`; the first `COUNT` are in use.
static ALL: [Station; STATIONS] = [const {
    Station {
        key: AtomicU64::new(0),
        word: AtomicU64::new(NEVER),
        many: AtomicUsize::new(0),
        looks: [const { Cell::new(Look { marks: 0, script: [0; NAME] }) }; LOOKS],
    }
}; STATIONS];
/// How many are watched.
static COUNT: AtomicU32 = AtomicU32::new(0);
/// The switch was read.
static IS_READ: AtomicBool = AtomicBool::new(false);

/// What a row about any station goes by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct First {
    /// The number of its first set,
    pub(super) set: u16,
    /// that of its first list of targets,
    pub(super) targets: u16,
    /// whether X4 says that this is right,
    pub(super) is_right: bool,
    /// that of its list of supplies,
    pub(super) supplies: u16,
    /// and whether X4 is to work it out anew.
    pub(super) is_old: bool,
}

impl First {
    /// That of the live `station`.
    fn of(station: Address) -> Self {
        Self {
            set: insides::set_sums(station)[0],
            targets: insides::list_sum(0, station.offset(container::NEEDS).load_plain::<Address>()),
            is_right: station.offset(container::NEEDS_CURRENT).load_plain::<u8>() != 0,
            supplies: insides::list_sum(0, station.offset(SUPPLIES).load_plain::<Address>()),
            is_old: station.offset(SUPPLIES_OLD).load_plain::<u8>() != 0,
        }
    }

    /// Nothing known.
    const NONE: Self = Self { set: 0, targets: 0, is_right: false, supplies: 0, is_old: false };
}

/// What a row says of a look that found `was` and left `now`, where the look before had left `kept` (None: there was none, or it is
/// forgotten): None, there is no row; else what stood there apart from `was`.
pub(super) fn tells(kept: Option<First>, was: First, now: First) -> Option<Option<u16>> {
    let apart = kept.map(|own| own.set).filter(|&set| set != was.set);
    (now.set != was.set || apart.is_some()).then_some(apart)
}

/// Every station is watched.
static IS_ALL: AtomicBool = AtomicBool::new(false);
/// The stations looked at since the step before: the runtime ID, the key, what was there before the look, and the look;
static SEEN_NOW: [Cell<(u64, u64, First, Look)>; SEEN] =
    [const { Cell::new((0, 0, First::NONE, Look { marks: 0, script: [0; NAME] })) }; SEEN];
/// how many.
static SEEN_COUNT: AtomicUsize = AtomicUsize::new(0);
/// What the last look left at a station: its key, 0: a free place.
static LEFT: [Cell<(u64, First)>; KEPT] = [const { Cell::new((0, First::NONE)) }; KEPT];

/// Every station is watched, and X4 looks at the live `container`.
fn sees(container: Address) {
    let runtime = container.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let many = SEEN_COUNT.load(Relaxed);
    if many == SEEN
        || SEEN_NOW[..many].iter().any(|own| own.get().0 == runtime)
        || !stock::is_station(container)
    {
        return;
    }
    let Some(key) = leave::key_by_all(runtime) else { return };
    let look = Look { marks: marks(), script: script_rng::running_name() };
    SEEN_NOW[many].set((runtime, key, First::of(container), look));
    SEEN_COUNT.store(many + 1, Relaxed);
}

/// A step begins: the rows of those `sees` has.
fn shows_seen() {
    for own in &SEEN_NOW[..SEEN_COUNT.swap(0, Relaxed)] {
        let (runtime, key, was, look) = own.get();
        let Some(station) = registry::find(runtime).map(Address::of) else { continue };
        let now = First::of(station);
        let left = &LEFT[lockstep::mix(key) as usize % KEPT];
        let (whose, before) = left.get();
        left.set((key, now));
        let Some(apart) = tells((whose == key).then_some(before), was, now) else { continue };
        wrote::write(|row| {
            row.append_text("SECTOR_OWNER_SINCE").u64("tick", gate::tick());
            row.append_text(" ")
                .append_hex_u64(key)
                .append_text("=")
                .append_hex_u64(insides::seconds(station));
            show(row, station);
            row.append_text(" looks=1,").append_hex(look.marks).append_text(":").append_chars(&look.script);
            for (name, own) in [(" was=", was), (" now=", now)] {
                row.append_text(name)
                    .append_hex(own.set.into())
                    .append_text(".")
                    .append_hex(own.targets.into());
                row.append_text(".").append_uint(own.is_right.into());
                row.append_text(".").append_hex(own.supplies.into());
                row.append_text(".").append_uint(own.is_old.into());
            }
            if let Some(set) = apart {
                row.append_text(" apart=").append_hex(set.into());
            }
            true
        });
    }
}

/// Another session begins.
pub(super) fn forget() {
    SEEN_COUNT.store(0, Relaxed);
    LEFT.iter().for_each(|own| own.set((0, First::NONE)));
    ALL.iter().for_each(|own| {
        own.word.store(NEVER, Relaxed);
        own.many.store(0, Relaxed);
    });
}

/// The keys in `text`, in hex with commas between; what is none is left out.
pub(super) fn keys(text: &[u8]) -> impl Iterator<Item = u64> {
    text.split(|&letter| letter == b',')
        .filter_map(|own| u64::from_str_radix(core::str::from_utf8(own).ok()?, 16).ok())
        .filter(|&key| key != 0)
        .take(STATIONS)
}

/// The stations that are watched.
fn watched() -> &'static [Station] {
    if !IS_READ.swap(true, Relaxed) {
        let mut text = [0u8; 80];
        let length = net::environment_variable(SWITCH, &mut text) as usize;
        let text = text.get(..length).unwrap_or(&[]);
        IS_ALL.store(text == EVERY, Relaxed);
        for (own, key) in ALL.iter().zip(keys(text)) {
            own.key.store(key, Relaxed);
            COUNT.fetch_add(1, Relaxed);
        }
    }
    &ALL[..COUNT.load(Relaxed) as usize]
}

/// Whose look X4 is at: 1 this PC's own work in an owned sector, 2 as X4 has it, 4 what another PC's sector did, done
/// again, 8 the end of a script that is muted, 0x10 the renewal of a station's offers, 0x20 a record, 0x40 a screen,
/// 0x80 a script every PC runs.
fn marks() -> u32 {
    let all = [
        local::here(),
        leave::is_as_is(),
        leave::is_again(),
        trade::muted(),
        stock::renews(),
        follows::is_told(),
        tempzone_local::is_interface(),
        told::is_common(),
    ];
    all.into_iter().zip(0..).fold(0, |sum, (is, at)| sum | u32::from(is) << at)
}

/// X4 looks at the live `container` and brings its wares up to date, on the frame thread.
pub(super) fn looks(container: Address) {
    let all = watched();
    if IS_ALL.load(Relaxed) {
        return sees(container);
    }
    if all.is_empty() {
        return;
    }
    let key = leave::key_by_all(attention::runtime_of(container)).unwrap_or(0);
    let Some(own) = all.iter().find(|own| own.key.load(Relaxed) == key) else { return };
    if let Some(place) = own.looks.get(own.many.fetch_add(1, Relaxed)) {
        place.set(Look { marks: marks(), script: script_rng::running_name() });
    }
}

/// The word of the live `object`, of which nothing is read but its class if it is no station: then `NONE`.
pub(super) fn word_of(object: Address) -> u64 {
    if stock::is_station(object) { insides::seconds(object) } else { NONE }
}

/// A step begins: the stations with other seconds than a step ago go into the log.
pub(crate) fn step_begin() {
    if !super::requested() {
        return;
    }
    let all = watched();
    shows_seen();
    for own in all {
        let key = own.key.load(Relaxed);
        let many = own.many.swap(0, Relaxed);
        let Some(station) = leave::here(key) else { continue };
        let word = word_of(station);
        if own.word.swap(word, Relaxed) == word {
            continue;
        }
        wrote::write(|row| {
            row.append_text("SECTOR_OWNER_SINCE").u64("tick", gate::tick());
            row.append_text(" ").append_hex_u64(key).append_text("=");
            if word == NONE {
                row.append_text("none");
                return true;
            }
            row.append_hex_u64(word);
            show(row, station);
            row.append_text(" looks=").append_uint(many as u32);
            for look in own.looks.iter().take(many).map(Cell::get) {
                row.append_text(",").append_hex(look.marks).append_text(":").append_chars(&look.script);
            }
            true
        });
    }
}

/// X4 has made the offers of the live `station`, whose key is `key`, anew, on every PC in this step.
pub(super) fn renewed(key: u64, station: Address) {
    if !watched().iter().any(|own| own.key.load(Relaxed) == key) {
        return;
    }
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_OFFERED").u64("tick", gate::tick());
        row.append_text(" ").append_hex_u64(key).append_text(" (");
        trade::each_offer(station, |buys, ware, [amount, wanted], price| {
            row.append_text(if buys { "b" } else { "s" }).append_hex(ware as u32).append_text(".");
            row.append_uint(amount).append_text("/").append_uint(wanted).append_text(".");
            row.append_hex_u64(price).append_text(",");
        });
        row.append_text(")");
        show_things(row, " has=", stores::counted(station));
        show_things(row, " kept=", supplied::kept_of(station));
        true
    });
}

/// `things` under the name `name`.
fn show_things(row: &mut Row<'_>, name: &str, things: Option<Things>) {
    row.append_text(name);
    let Some(things) = things else {
        row.append_text("none");
        return;
    };
    for own in things.all() {
        row.append_hex(own.name as u32).append_text(":").append_uint(own.all).append_text("/");
        row.append_uint(own.out).append_text(",");
    }
}

/// All that is noted at the live `station`, in the order X4 has it.
fn show(row: &mut Row<'_>, station: Address) {
    row.append_text(" (");
    for (list, ware, second) in insides::noted(station).take(SECONDS) {
        row.append_uint(list).append_text(".").append_hex(ware).append_text(".");
        row.append_uint(second).append_text(",");
    }
    row.append_text(")");
}
