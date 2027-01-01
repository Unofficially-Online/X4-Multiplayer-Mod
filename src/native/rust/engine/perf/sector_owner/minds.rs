//! WHAT A PILOT COMES TO THINK OF A FACTION WHERE EVERY PC WORKS THE SECTOR OUT, for the log of a test (row 558). Nothing is done
//! about it. `standing` tells what the work of an owner's sector changes of it; in all other sectors X4 does it at once on every PC.
//! MEASURED (flare549-0595w10-red, 5,439, and flare549-0595w10, 2,707, both logs and rings): in a sector that had been everybody's for
//! 3,700 and 960 steps one PC alone asked every attacker of a ship anew whether its fight still holds, and one of them, a fighting
//! drone, ended it there; its next order took a number more, and the games parted. No event with a date and no script that one PC
//! alone ran stood behind it. READING: X4 does that at once when it changes what the pilot of the ship or of an attacker thinks and
//! that comes into another range. INFERENCE: both PCs did the same, and only one of them had something to change.
//!
//! So each time X4 sets or ends such a standing there, both are read, before and behind it. `sown_mm_calls` and `sown_mm_sum`: how
//! often X4 was asked to, and one number of who, what faction and what was asked. `sown_mm_changed` and `sown_mm_changes`: how often
//! it was another one behind that, and one number of both. ALL FOUR THE SAME ON EVERY PC: when the first two are and the last two
//! are not, the PCs had other standings before. Each change has a line `7` in a log with check=true: the key of the ship or station
//! the person leads, how many the same step had before it, the faction, then what it was, how fast that faded and after how many
//! seconds, and the same three behind it: 0 where there was none, each bit by bit; last how often the faction had hit that person
//! before it, as X4 counts until a friend is minded, and behind it.
//! WHAT A SECTOR BRINGS ALONG WHEN IT OPENS: `sown_mm_held`, standings its people have in that step, and `sown_mm_holds`, one number
//! of them all: the same on every PC, too. Who has any has a line `6`: the key, and for each faction a number of the three.
//! `sown_mm_aside`, each PC's own: those X4 changed on another thread, which are not read.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep, net};

use super::ahead::{self, STORE};
use super::asks;
use super::events::count;
use super::standing::HITS;
use super::{craft, leave, pilot, travel, values};

/// The letters of the lines.
const CHANGED: u8 = b'7';
const HELD: u8 = b'6';
/// The domain of the numbers, "X4LMINDS".
const DOMAIN: u64 = 0x5834_4c4d_494e_4453;
/// The numbers of a line `7`: both standings, and the two counts of hits.
const BOTH: usize = 8;
/// So many lines one opening has at most.
const LINES: usize = 64;

/// A standing of now: how high, how fast it fades, after how many seconds. None: there is none.
pub(super) type Standing = Option<(f32, f32, f64)>;

/// See the head.
static CALLS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static MANY: AtomicU64 = AtomicU64::new(0);
static CHANGES: AtomicU64 = AtomicU64::new(0);
static HOLDS: AtomicU64 = AtomicU64::new(0);
static HOLDS_SUM: AtomicU64 = AtomicU64::new(0);
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// The switch of what `standing` says of work in nobody's name: on, if it does not say 0;
const SWITCH: &CStr = c"X4MP_MINDS_TOLD";
static IS_ON: AtomicBool = AtomicBool::new(true);
/// and how often it came, where this PC is the owner, and elsewhere.
static BEHIND: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The step of the last line `7`, and how many it has.
static LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    let all = [&CALLS, &SUM, &MANY, &CHANGES, &HOLDS, &HOLDS_SUM, &ASIDE, &LAST[0], &LAST[1]];
    all.into_iter().chain(&BEHIND).for_each(|own| own.store(0, Relaxed));
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
}

/// X4 changes by itself, outside every sector's Move, what somebody thinks who is in a sector with an owner: this PC (`is_own`) or
/// another one. Whether the owner tells it.
pub(super) fn are_told(is_own: bool) -> bool {
    count(&BEHIND[usize::from(!is_own)]);
    IS_ON.load(Relaxed)
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mm_calls", CALLS.load(Relaxed)).hex64("sown_mm_sum", SUM.load(Relaxed));
    row.u64("sown_mm_changed", MANY.load(Relaxed)).hex64("sown_mm_changes", CHANGES.load(Relaxed));
    row.u64("sown_mm_held", HOLDS.load(Relaxed)).hex64("sown_mm_holds", HOLDS_SUM.load(Relaxed));
    row.u64("sown_mm_aside", ASIDE.load(Relaxed));
    row.u64("sown_mm_told", BEHIND[0].load(Relaxed)).u64("sown_mm_left", BEHIND[1].load(Relaxed));
}

/// The three numbers of `standing`, bit by bit; 0, if there is none.
pub(super) fn bits(standing: Standing) -> [u64; 3] {
    standing.map_or([0; 3], |(value, fades, rest)| {
        [value.to_bits().into(), fades.to_bits().into(), rest.to_bits()]
    })
}

/// It is another one `after` than `before`.
pub(super) fn is_another(before: Standing, after: Standing) -> bool {
    bits(before) != bits(after)
}

/// X4 does with what `person` thinks of `faction` what `does` does; `asked`: one number of what that is. `name`: how every PC finds the
/// person, if it does.
pub(super) fn around(
    (person, faction): (Address, Address),
    asked: u64,
    name: impl FnOnce() -> Option<(u64, bool)>,
    does: impl FnOnce(),
) {
    let is_read = super::requested() && gate::boot_phase() == 3 && craft::is_everybodys(person);
    if is_read && !gate::on_frame_thread() {
        count(&ASIDE);
    }
    let now = ahead::now().filter(|_| is_read && gate::on_frame_thread());
    let Some(now) = now else { return does() };
    let at = |store: usize| ahead::said(person.offset(store).load_plain::<Address>(), faction, now);
    let (before, hit_before) = (at(STORE), at(HITS));
    does();
    let (after, hit_after) = (at(STORE), at(HITS));
    let Some((who, _)) = name() else { return };
    let (tick, about) = (gate::tick(), values::name_hash(faction).unwrap_or(0));
    count(&CALLS);
    SUM.fetch_add(lockstep::seed(DOMAIN, tick, who, about, asked, 0), Relaxed);
    if !is_another(before, after) {
        return;
    }
    let ([a, b, c], [x, y, z]) = (bits(before), bits(after));
    count(&MANY);
    let [was, is] = [[a, b, c], [x, y, z]].map(|[a, b, c]| lockstep::seed(DOMAIN, a, b, c, 0, 0));
    CHANGES.fetch_add(lockstep::seed(DOMAIN, tick, who, about, was, is), Relaxed);
    if asks::wanted() {
        let one_more = if LAST[0].swap(tick, Relaxed) == tick { LAST[1].load(Relaxed) + 1 } else { 0 };
        LAST[1].store(one_more, Relaxed);
        let hits = [hit_before, hit_after].map(|own| bits(own)[0]);
        asks::of_words(CHANGED, who, one_more as u32, about, [a, b, c, x, y, z, hits[0], hits[1]], BOTH);
    }
}

/// Every PC in the same step: a sector with the objects `list` (their runtime IDs) opens.
pub(super) fn opens(list: &[Cell<u64>]) {
    let Some(now) = ahead::now() else { return };
    let mut lines = 0;
    for runtime in list.iter().map(Cell::get) {
        let known = leave::key_with_drones(runtime).zip(travel::object(runtime));
        let Some((key, own)) = known.filter(|&(_, own)| pilot::has_posts(own)) else { continue };
        for (post, person) in pilot::posts(own) {
            let store = person.offset(STORE).load_plain::<Address>();
            let all = Some(store).filter(|own| !own.is_null()).and_then(ahead::factions);
            let Some((all, many)) = all.filter(|&(_, many)| many != 0) else { continue };
            let one = |faction: Address| {
                let [a, b, c] = bits(Some(ahead::said(store, faction, now)?));
                Some((
                    values::name_hash(faction).unwrap_or(0),
                    lockstep::seed(DOMAIN, a, b, c, post.into(), 0),
                ))
            };
            let each = |to: &mut dyn FnMut(u64, u64)| {
                all[..many].iter().filter_map(|&own| one(own)).for_each(|(about, what)| to(about, what));
            };
            each(&mut |about, what| {
                count(&HOLDS);
                HOLDS_SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), key, about, what, 0), Relaxed);
            });
            if asks::wanted() && lines < LINES {
                lines += 1;
                asks::of_things(HELD, key, each);
            }
        }
    }
}
