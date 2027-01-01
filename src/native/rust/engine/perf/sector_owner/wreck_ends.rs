//! A WRECK IN A SECTOR WITH AN OWNER GOES WHEN ITS OWNER SAYS SO. X4 sets the moment a wreck or a cube of scrap goes when it is made,
//! and brings the end by an event of the thing's own (0xeb): nobody asks X4 for it any more, so `leave::hold_death` did not hear of
//! it and each PC carried it out for itself. A tug that takes the thing on its rope makes X4 forget that moment, on the owner's PC at
//! once and on the others with the record (`takers`), some steps later. A moment that came in between was over on the others alone:
//! the thing went there, and its owner's tug flew on with it.
//! MEASURED (b1-0557b-seta, at six-fold time, where a record is up to 81 steps on its way): in 3,320 to 3,380 PC 1's tug had something on
//! its rope that PC 2 had no more when the record came (`sown_tk_gone` 0 | 1). It was sold and melted down on PC 1 alone in 5,001
//! to 5,060 (`sown_me_void` 0 | 1), and the station that got its wares renewed its offers once more there. No ship's wreck: X4's
//! listener of ships carried out as many kills on both PCs in every row. That it was a cube, and that its own moment came in
//! between, is INFERENCE: its number is not in the log.
//!
//! So before X4 delivers such an event (`waits`): an end that no record asked for is left out on every PC, for all who listen, and the
//! owner tells it as a death of now instead (`leave::hold_death`). All PCs end the thing in that record's step. If a tug has it by
//! then, or another end was set, the owner's X4 has forgotten the moment and tells nothing, and the thing stays everywhere. What a
//! record has X4 kill (`asked`) goes through on every PC. What has no key all PCs know ends as in X4: no record could name it.
//! A wreck goes some 10 steps later by that than in X4, at its owner, too.
//! SO DOES A PIECE THAT WAS BROKEN OFF A ROCK (`broken_ore::goes_by_word`, where it is counted, too).
//!
//! Rows in `PERF_FRESH`: `sown_wl_told`, ends this PC told as the owner, and `sown_wl_held`, ends another PC decides that were left
//! out here, with the last one's key and step (`sown_wl_last`): each PC's own. `sown_wl_done`, wrecks and cubes a record ended, and
//! `sown_wl_sum`, made of them and their steps: the same on every PC. `sown_wl_lost`: the owner could not tell one, and it went there
//! alone; must be 0. `sown_wl_nameless`: those without a key.
//! Not covered: a game that is saved while such an end is on its way has the thing without one: it stays there when that save is
//! loaded, the same on every PC, and no hand-over brings it back (`tows`).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, recyclable};
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::events::count;
use super::{Decides, books, broken_ore, decides, leave, local, undone};

/// What becomes of the end of a thing that comes now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// X4 carries it out.
    Comes,
    /// It is left out: its owner tells it, or has forgotten it.
    IsHeld,
    /// It is left out, and this PC tells it to all.
    IsTold,
}

/// See `End`. `is_asked`: a record had X4 post it.
pub(super) const fn becomes(is_asked: bool, who: Decides) -> End {
    match who {
        _ if is_asked => End::Comes,
        Decides::Everyone => End::Comes,
        Decides::Here => End::IsTold,
        Decides::Elsewhere => End::IsHeld,
    }
}

/// Wrecks records had X4 kill last, by their runtime IDs, with the step.
pub(super) struct Asked<const N: usize> {
    /// The newest is behind the others, and then at the front again.
    all: [Cell<(u64, u64)>; N],
    /// How many there were.
    count: AtomicUsize,
}

impl<const N: usize> Asked<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0)) }; N], count: AtomicUsize::new(0) }
    }

    /// In step `tick` X4 was asked to kill `runtime` now.
    pub(super) fn add(&self, runtime: u64, tick: u64) {
        self.all[self.count.fetch_add(1, Relaxed) % N].set((runtime, tick));
    }

    /// Its end in step `tick` is that one: X4 posts it in one step, and it comes in the next (`undone::STEPS`).
    pub(super) fn has(&self, runtime: u64, tick: u64) -> bool {
        let mut all = self.all.iter().map(Cell::get);
        runtime != 0
            && all.any(|(own, since)| own == runtime && (since..=since + undone::STEPS).contains(&tick))
    }

    /// Another session begins.
    pub(super) fn clear(&self) {
        self.all.iter().for_each(|own| own.set((0, 0)));
        self.count.store(0, Relaxed);
    }
}

/// More wrecks than records kill in a few steps.
const KEPT: usize = 256;
/// The random word's domain of `SUM`, "X4LWRECK".
const DOMAIN: u64 = 0x5834_4c57_5245_434b;

/// In X4's event that ends something: why,
const WHY: usize = 0x18;
/// and the runtime ID of who did it, 0: nobody.
const BY: usize = 0x20;

/// Those of this session. On the frame thread alone.
static ASKED: Asked<KEPT> = Asked::new();
/// See the top of the file.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static HELD: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static DONE: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static LOST: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// See `TOLD`: the key and the step.
static LAST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    ASKED.clear();
    let all = [&TOLD, &HELD, &DONE, &SUM, &LOST, &NAMELESS];
    all.into_iter().chain(&LAST).for_each(|own| own.store(0, Relaxed));
}

/// The runtime ID of the live `thing`, 0: none.
fn runtime_of(thing: Address) -> u64 {
    thing.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// The live `thing` is a wreck, or a cube of scrap and what else X4 has to melt down.
fn is_scrap(thing: Address) -> bool {
    undone::is_wreck(thing)
        || thing.read::<usize>() == Some(image::address(recyclable::global::VTABLE.rva).value())
}

/// In a record's step X4 is about to post the end of the live `victim` for now.
pub(super) fn asked(victim: Address) {
    let is_noted = || {
        is_scrap(victim) || broken_ore::goes_by_word(victim) || broken_ore::is_tested(victim)
    };
    if gate::on_frame_thread() && is_noted() {
        ASKED.add(runtime_of(victim), gate::tick());
    }
}

/// X4 is about to deliver `event`, due at the game time `due`, to its live `source` and to all who listen there. True: it must not,
/// for it is the end of a wreck or of a rock's piece, which does not come here now (`End`).
pub(crate) fn waits(source: Address, event: Address, due: f64) -> bool {
    if !super::requested()
        || gate::boot_phase() != 3
        || !gate::on_frame_thread()
        || leave::is_as_is()
        || source.is_null()
        || books::kind_of(event) != leave::ENDS
        || !leave::is_kept(source)
    {
        return false;
    }
    let is_piece = broken_ore::goes_by_word(source);
    let is_tested = broken_ore::is_tested(source);
    let is_held = is_piece || is_scrap(source);
    if !is_held && !is_tested {
        return false;
    }
    let runtime = runtime_of(source);
    let is_asked = ASKED.has(runtime, gate::tick());
    let end = becomes(is_asked, decides(local::sector_key(source.value())));
    if is_tested && end == End::IsTold {
        broken_ore::has_forgotten();
        return true;
    }
    if !is_held {
        return false;
    }
    if end == End::Comes {
        if is_piece && !is_asked {
            broken_ore::ends_for_all();
        }
        return false;
    }
    let Some(key) = leave::key_by_all(runtime) else {
        count(&NAMELESS);
        return false;
    };
    if end == End::IsTold {
        let why = event.offset(WHY).load_plain::<u32>();
        let by = Some(event.offset(BY).load_plain::<u64>()).filter(|&by| by != 0);
        let by = by.and_then(registry::find).map_or(Address::NULL, Address::of);
        if !leave::hold_death(source, why, by, due) {
            count(&LOST);
            return false;
        }
        if !is_piece {
            count(&TOLD);
        }
    } else if !is_piece {
        count(&HELD);
        LAST.iter().zip([key, gate::tick()]).for_each(|(own, word)| own.store(word, Relaxed));
    }
    if is_piece {
        broken_ore::is_up(end == End::IsTold);
    }
    undone::stays(key); // nobody is to look for this end: the record tells another one
    true
}

/// In a record's step X4 is asked to kill the live `victim`, whose key is `key`, now.
pub(super) fn done(key: u64, victim: Address) {
    if is_scrap(victim) {
        count(&DONE);
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, 0, 0, 0), Relaxed);
    }
}

/// What C asks (determinism/random/event_rng.h).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown wreck_waits(source: Address, event: Address, due: f64) -> i32 =
    i32::from(super::waits(source, event, due)) }
}

/// See the top of the file.
pub(super) fn young_fields(row: &mut Row<'_>) {
    let all = [
        ("sown_wl_told", &TOLD),
        ("sown_wl_held", &HELD),
        ("sown_wl_done", &DONE),
        ("sown_wl_lost", &LOST),
        ("sown_wl_nameless", &NAMELESS),
        ("sown_wl_last_step", &LAST[1]),
    ];
    for (name, own) in all {
        row.u64(name, own.load(Relaxed));
    }
    row.hex_u64("sown_wl_last", LAST[0].load(Relaxed)).hex_u64("sown_wl_sum", SUM.load(Relaxed));
}
