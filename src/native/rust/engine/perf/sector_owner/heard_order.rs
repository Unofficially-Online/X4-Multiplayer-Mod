//! In which order a pilot hears of the enemies its radar has just found.
//!
//! X4 tells the pilot of each of them one after the other, in the order of their runtime IDs (READING: 0x6d0440, whose list 0x10af980
//! copies from the radar). Its script of an attack takes each that suits it better for its goal, and begins anew with the last it
//! took: so of several the LAST one wins. What is made while its sector has an owner has its ID from each PC's own list, and
//! keeps it for good. MEASURED (shipped95u, 0595u, both logs and both saves, row 495): in 6,161, behind the opening of 9e573, 435
//! radars looked and found the same on both PCs (`sown_rw_news_sum`). A fighting drone launched under the sector's owner was 3e2b051
//! on PC 1, above all ships near, and 1e727ec on PC 2, below them. Four Xenon fighters got that drone for their goal on PC 1, and
//! on PC 2 three Terran ships; of 531 such orders all others were alike. In 6,165 they set off, and the game parted.
//!
//! Now they stand by the keys all PCs know, the highest first, as the lists do that scripts ask for (`in_order`), before X4 delivers
//! the word of the look to the radar's ship. What was made last has the highest key and as a rule the lowest runtime ID, so this is
//! about the order X4 has them in anyway. What has no such key stands behind the others as X4 had it. The crates a radar finds
//! are in the same list, and X4 tells of all of them at once, in its order.
//! Not covered: other events X4 raises for several things in one step; each has an order of its own.
//!
//! In `PERF_NEXT`, of radars in sectors every PC works out that found two or more: `sown_hn_lists`, and `sown_hn_sum`, made of whom
//! they found in this order: the same on every PC. Each PC's own: `sown_hn_turned`, those X4 had in another order (above 0: this has
//! done something), and `sown_hn_was`, made of X4's order: unlike on two PCs, THE CASE HAS COME. `sown_hn_nameless`: things without a
//! key; `sown_hn_us`: the longest time it took in one step; `sown_hn_over`: lists longer than `MOST`, left as they were, to be 0.
//! Signs beside a highway stand behind all and are in none of these numbers (`in_order`); `sown_hn_signs` counts them in both lists.
//! `X4MP_HEARD_ORDER=0`: as before, for the red twin of a test; the same on every PC.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{gravidar, gravidar_has_scanned_event};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, net, os};

use super::events::count;
use super::in_order::{self, Contact, line_up, number_of, signs_last, so_far};
use super::seen_lists::{self, Sums};
use super::{Decides, attention, decides, leave, local, radars};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::perf::step_breakdown::{qpc_freq, qpc_to_us};

/// 0: X4's own order.
const SWITCH: &CStr = c"X4MP_HEARD_ORDER";
/// Things of one list, at most.
pub(super) const MOST: usize = 1 << 12;
/// Where X4 keeps its radars in groups, each with a lock in front: the first group, and the bytes of one.
const GROUPS: [usize; 2] = [0x88, 0x28];
/// The groups: a radar is in the one its ship's runtime ID says.
const GROUP_OF: u64 = 0xff;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// What a radar found, while it is put in order.
static ROOM: Cell<[Contact; MOST]> = Cell::new([Contact { key: 0, at: 0, thing: 0 }; MOST]);
/// Lists of two or more, of radars in sectors every PC works out,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// one number made of whom they name, in the order the pilots hear of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// one made of the same as X4 had them,
static WAS: AtomicU64 = AtomicU64::new(0);
/// how many X4 had in another order,
static TURNED: AtomicU64 = AtomicU64::new(0);
/// and things without a key in them.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Lists there was no room for.
static OVER: AtomicU64 = AtomicU64::new(0);
/// The step it was last done in, and how long it took in that one so far, by the computer's counter;
static TAKES: Cell<(u64, i64)> = Cell::new((0, 0));
/// the longest one step took, in microseconds.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// What came of a list that was put in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lined {
    /// One number made of it as X4 had it,
    pub(super) was: u64,
    /// one as it stands now,
    pub(super) is: u64,
    /// how many have no key,
    pub(super) nameless: u64,
    /// and how many it names but for the signs.
    pub(super) others: usize,
}

/// The runtime IDs of `all` stand by the keys `key_of` has for them, the highest first; those without one behind them, as they stood,
/// and each that `is_sign` behind all.
/// None: `room` is too small.
pub(super) fn line(
    all: &mut [u64],
    room: &mut [Contact],
    key_of: impl Fn(u64) -> Option<u64>,
    is_sign: impl Fn(u64) -> bool,
) -> Option<Lined> {
    let room = room.get_mut(..all.len())?;
    for (at, (own, &runtime)) in room.iter_mut().zip(all.iter()).enumerate() {
        *own = Contact { key: key_of(runtime).unwrap_or(0), at, thing: runtime as usize };
    }
    let others = signs_last(room, |own| is_sign(own as u64));
    let was = number_of(&room[..others]);
    line_up(&mut room[..others]);
    for (to, own) in all.iter_mut().zip(room.iter()) {
        *to = own.thing as u64;
    }
    let room = &room[..others];
    let nameless = room.iter().filter(|own| own.key == 0).count() as u64;
    Some(Lined { was, is: number_of(room), nameless, others })
}

/// X4 delivers `event` of the object at `source` from now on. When a radar has looked, whom it found is put in order first.
pub(super) fn begins(event: usize, source: usize) {
    if source == 0 || !super::may_decide() || !IS_ON.load(Relaxed) {
        return;
    }
    let table = image::address(gravidar_has_scanned_event::global::VTABLE.rva).value();
    if Address::new(event).read::<usize>() != Some(table) || !gate::on_frame_thread() {
        return;
    }
    let from = os::performance_counter();
    let own = Address::new(source);
    put(own, attention::runtime_of(own));
    let (tick, took) = (gate::tick(), os::performance_counter() - from);
    let took = so_far(TAKES.get(), tick, took);
    TAKES.set((tick, took));
    LONGEST_US.fetch_max(qpc_to_us(took as u64, qpc_freq()), Relaxed);
}

/// See `begins`: whom the radar of the ship or station at `own` found, with the runtime ID `runtime`.
fn put(own: Address, runtime: u64) {
    let all = image::load_global(&gravidar::global::INSTANCE);
    if all.is_null() {
        return;
    }
    let group = all.offset(GROUPS[0] + (runtime & GROUP_OF) as usize * GROUPS[1]);
    // X4's own way to a radar: its group's lock, then its own.
    let lined = X4Lock::at(group).plain(|| radars::with_news(all, runtime, in_list)).flatten();
    let is_all = || decides(local::sector_key(own.value())) == Decides::Everyone;
    let Some((lined, sums)) = lined.filter(|own| own.0.others > 1 && is_all()) else { return };
    count(&LISTS);
    let whose = leave::key_by_all(runtime).unwrap_or(0);
    let add = |to: &AtomicU64, what: u64| {
        to.fetch_add(lockstep::mix(lockstep::mix(gate::tick() ^ whose) ^ what), Relaxed);
    };
    add(&SUM, lined.is);
    add(&WAS, lined.was);
    TURNED.fetch_add((lined.is != lined.was).into(), Relaxed);
    NAMELESS.fetch_add(lined.nameless, Relaxed);
    seen_lists::tell(seen_lists::HEARD, whose, sums);
}

/// X4's `list` of runtime IDs {begin, end} is put in order; None: there is nothing to do, or no room.
fn in_list(list: Address) -> Option<(Lined, Sums)> {
    let [from, to] = list.load_plain::<[usize; 2]>();
    let many = to.wrapping_sub(from) / size_of::<u64>();
    if many < 2 {
        return None;
    }
    if many > MOST {
        count(&OVER);
        return None;
    }
    let all = slice_mut(from as *mut u64, many);
    ROOM.with_mut(|room| {
        let lined = line(all, room, leave::key_by_all, routes_resolve::was_for_looks)?;
        Some((lined, seen_lists::sums(room[..lined.others].iter().map(|own| own.key))))
    })
}

/// Another session begins.
pub(super) fn forget() {
    let all = [&LISTS, &SUM, &WAS, &TURNED, &NAMELESS, &OVER, &LONGEST_US];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    TAKES.set((0, 0));
    let mut text = [0u8; 4];
    IS_ON.store(net::environment_variable(SWITCH, &mut text) == 0 || text[0] != b'0', Relaxed);
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hn_lists", LISTS.load(Relaxed)).hex_u64("sown_hn_sum", SUM.load(Relaxed));
    row.u64("sown_hn_turned", TURNED.load(Relaxed)).hex_u64("sown_hn_was", WAS.load(Relaxed));
    row.u64("sown_hn_nameless", NAMELESS.load(Relaxed)).u64("sown_hn_over", OVER.load(Relaxed));
    row.u64("sown_hn_us", LONGEST_US.load(Relaxed)).u64("sown_hn_signs", in_order::signs());
}
