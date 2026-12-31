//! What a script is told when it asks whether it can see its target: a witness, it changes no answer.
//!
//! In three games of players ships ended their fight on one PC only, 10 to 43 steps after a large ship had been
//! shot. A ship that attacks a big one stops when its target is a ship (`isclass.ship`, 'no' for a wreck) that
//! it can not see (`cansee`), and no row of a player's log said which of the two answers was another one.
//!
//! So each answer to `cansee` in a step is kept in memory (`ring`), and so is each large ship's death with its mark
//! as a wreck. Nothing goes to the log while the game is in step: a desync writes one line with the counts and
//! the answers around its first unlike step. `isclass` needs no hook: its answer is that mark.
//! Who had a ship's place written that a radar goes by is `orders`; up to which step both PCs were alike, `marks`. What the
//! radars were told is summed where they ask for it (`navigation/copy_counts/radar`).
//! What scripts asked about people is kept beside it, for the same use: `people`.
//! History: docs/native/history/target_asks.md
mod callers;
pub(crate) mod died;
mod marks;
pub(crate) mod orders;
pub(crate) mod people;
mod ring;
mod rows;
mod told;

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::float::to_u64_c;
use x4::hook::Code;
use x4::lua::Lua;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, gate, image};

/// The object a value names by its number, into a place; 0 there: nobody.
const FIND: u32 = 0x00cc_5e80;
/// The sector an object is in, into a place; 0 there: none.
const SECTOR_OF: u32 = 0x0032_8340;
/// Whether an object hangs somewhere below another one.
const IS_BELOW: u32 = 0x003d_8af0;
/// Whether a radar unit has a contact with an object.
const SEES: u32 = 0x010b_3400;

/// How many calls there are.
const COUNT: usize = 4;
/// Of whom `cansee` is asked.
const TARGET: usize = 0;
/// The asker's sector.
const ASKER_SECTOR: usize = 1;
/// Whether the target is in it.
const SAME_SECTOR: usize = 2;
/// Whether the asker's radar has it.
const RADAR: usize = 3;

/// The calls inside the scripts' word `cansee` (0xcedeb0), in their order.
static CALLS: [facts::Site; COUNT] = [
    facts::Site::new(0x00cf_ac57, &[], None, FIND, SiteKind::Call, 0),
    facts::Site::new(0x00cf_ac8a, &[], None, SECTOR_OF, SiteKind::Call, 0),
    facts::Site::new(0x00cf_acf0, &[], None, IS_BELOW, SiteKind::Call, 0),
    facts::Site::new(0x00cf_ad15, &[], None, SEES, SiteKind::Call, 0),
];

/// `FIND`: the value, where the object goes, whether X4 keeps quiet about nobody.
type Find = extern "C" fn(Address, Address, u8) -> usize;
/// `SECTOR_OF`: the object, where the sector goes, whether the object itself may be it.
type SectorOf = extern "C" fn(Address, Address, u8) -> usize;
/// `IS_BELOW`: the object, the other one, whether it counts itself, where to end, whether the end counts.
type IsBelow = extern "C" fn(Address, Address, u8, Address, u8) -> usize;
/// `SEES`: the radar, the asker, the target, whether what the target hangs on counts.
type Sees = extern "C" fn(Address, Address, Address, u8) -> u8;
/// Our jumps' bytes.
const PAGE: usize = 4096;
/// Room for the row.
const STATUS_BYTES: usize = 1024;

/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; COUNT] = [const { Site::new() }; COUNT];
/// Their jumps (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; COUNT] = [const { Cell::new(None) }; COUNT];
/// X4's functions behind them.
static BEHIND: [Cell<Address>; COUNT] = [const { Cell::new(Address::NULL) }; COUNT];
/// Who asks what it sees (frame thread).
static WHO: Cell<Address> = Cell::new(Address::NULL);

/// The session's step runs, on its thread.
fn in_step() -> bool {
    gate::on_frame_thread() && gate::active() && gate::boot_phase() == 3 && gate::tick() != 0
}

/// X4's function behind call `n`.
fn behind<F: facts::CFn>(n: usize) -> F {
    BEHIND[n].get().as_c_fn::<F>().expect("target_asks: armed")
}

/// The target's number looked up.
extern "C" fn target(value: Address, place: Address, quiet: u8) -> usize {
    let answer = behind::<Find>(TARGET)(value, place, quiet);
    if in_step() && place.load_plain::<Address>().is_null() {
        told::nobody(value.offset(size_of::<u64>()).load_plain::<u64>());
    }
    answer
}

/// The asker, and its sector.
extern "C" fn asker_sector(asker: Address, place: Address, itself: u8) -> usize {
    let answer = behind::<SectorOf>(ASKER_SECTOR)(asker, place, itself);
    if in_step() {
        WHO.set(asker);
        if place.load_plain::<Address>().is_null() {
            told::no_sector(asker);
        }
    }
    answer
}

/// The target is in the asker's sector.
extern "C" fn same_sector(target: Address, sector: Address, itself: u8, end: Address, ends: u8) -> usize {
    let answer = behind::<IsBelow>(SAME_SECTOR)(target, sector, itself, end, ends);
    if answer as u8 == 0 && in_step() {
        told::elsewhere(WHO.get(), target);
    }
    answer
}

/// The asker's radar.
extern "C" fn sees(radar: Address, asker: Address, target: Address, parents: u8) -> u8 {
    let answer = behind::<Sees>(RADAR)(radar, asker, target, parents);
    if in_step() {
        told::seen(asker, target, answer != 0);
    }
    answer
}

/// What each call becomes.
fn codes() -> [Code; COUNT] {
    [
        Code::of(target as Find),
        Code::of(asker_sector as SectorOf),
        Code::of(same_sector as IsBelow),
        Code::of(sees as Sees),
    ]
}

/// A step begins (frame thread): the calls are ours before its first script runs, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 => {
            told::forget();
            orders::forget();
            marks::forget();
            people::forget();
            let is_taken = codes().into_iter().enumerate().all(|(n, code)| take(n, code));
            if !is_taken {
                put_back();
            }
            ARMED.store(if is_taken { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
    orders::step_begin();
    marks::step_begin(); // behind it: the orders of the steps before are in their sum
}

/// X4's call number `n` goes to `code` through a jump of ours.
fn take(n: usize, code: Code) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    BEHIND[n].set(image::address(fact.target));
    site.aim_call(fact, c"target_asks", None);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"target_asks", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    SITES.iter().fold(true, |all, site| (!site.installed() || site.restore()) && all)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.swap(0, Relaxed) == 0 || put_back()
}

/// `gate.created_identities_status(3)`, asked at a desync and at the stop: `ta_armed` 1 ours, 2 refused; then the counts
/// of `told`, `orders` and `people`. With a second number from 1 on a row, nil when there is none or it is no longer kept.
pub(crate) fn lua_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let wanted = lua.number(2);
    if wanted >= 1.0 {
        let list = lua.number(3);
        let write = if list == 1.0 {
            orders::write
        } else if list == 2.0 {
            marks::write
        } else if list == 3.0 {
            people::write
        } else {
            ring::write
        };
        lua.push_status_row(c"target_asks_row", &mut out, |row| {
            if write(to_u64_c(wanted), row) { row.end() } else { 0 }
        });
        return 1;
    }
    lua.push_status_text(c"target_asks_status", &mut out, |row| {
        row.uint("ta_armed", ARMED.load(Relaxed));
        told::fields(row);
        orders::fields(row);
        people::fields(row);
        row.end()
    });
    1
}
