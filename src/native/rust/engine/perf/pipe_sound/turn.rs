//! `X4MP_PIPE_SOUND=3`: X4's sound update on the MoveWorker, behind the walk of the player's camera, while X4's UI move
//! is still out on its helper. X4 keeps its voices in trees without a lock, and the UI starts, stops and looks up
//! voices: so one of the two has them at a time.
//!
//! - The UI's helper takes the turn with its first look at a voice and keeps it to the end of its move: a pointer it
//!   looked up stays good, and no lock has to stand around X4's calls.
//! - The MoveWorker asks for the turn once, behind the walk, and never waits for it: the UI has it, the update runs after
//!   the join, as without this value. While the update runs, a UI that wants a voice waits for its end.
//! - The MoveWorker may have to wait for the helper out of the update (`pipe_hud::join_now`, a player's scope): the
//!   helper goes on without the turn then (`forced`, must stay 0). Nobody waits for one who waits for him.
//!
//! The places the UI comes to a voice by (READING, 9.00: X4's direct calls, and every user of the voices' three
//! globals outside the sound module): the look-up of a voice by its number (the callers' stops begin with it), the
//! look-up a sound's start begins with before it walks the trees, an object that lets its voices go, the pause and its
//! end, the change of the sound device. The start menu's music and the credits are not asked: no session runs then.
//! Every one is asked by `register_thunk!`: X4's compiler knows that 0x34e430 leaves r11 alone, ten of its callers keep
//! the emitter there, and a plain hook would lose it.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::event_source::function::POST_EVENT;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::thunk::Registers;
use x4::{Address, Cell, Row, guard, image, mem, os, thread};

use crate::perf::fight_move;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// Nobody has the voices.
const FREE: u32 = 0;
/// X4's UI move has them, to its end.
const UI: u32 = 1;
/// The sound update has them.
const UPDATE: u32 = 2;
/// Looks at the turn before the waiting thread gives its processor away.
const SPINS: u32 = 256;

/// Who has X4's voices in this step.
struct Turn {
    /// `FREE`, `UI` or `UPDATE`.
    who: AtomicU32,
    /// The MoveWorker waits for the helper from inside the update.
    asked: AtomicBool,
}

/// What a UI that wanted a voice met.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Met {
    /// The turn was free: the UI's from here on.
    Taken,
    /// It has it already.
    Had,
    /// It waited for the update's end.
    Waited,
    /// The MoveWorker waits for it: on without the turn.
    Forced,
}

impl Turn {
    /// Nobody's.
    const fn new() -> Self {
        Self { who: AtomicU32::new(FREE), asked: AtomicBool::new(false) }
    }

    /// MoveWorker, before the hand-over.
    fn open(&self) {
        self.who.store(FREE, Relaxed);
        self.asked.store(false, Relaxed);
    }

    /// MoveWorker: `update` with the turn; false when the UI has it (nothing ran).
    fn update(&self, update: impl FnOnce()) -> bool {
        if self.who.compare_exchange(FREE, UPDATE, AcqRel, Acquire).is_err() {
            return false;
        }
        guard::finally(update, || self.who.store(FREE, Release));
        true
    }

    /// The update has the turn.
    fn updating(&self) -> bool {
        self.who.load(Acquire) == UPDATE
    }

    /// The UI's helper, before it looks at a voice; `pause` between two looks at the turn.
    fn take(&self, mut pause: impl FnMut(u32)) -> Met {
        let mut looks = 0;
        loop {
            match self.who.compare_exchange(FREE, UI, AcqRel, Acquire) {
                Ok(_) => return if looks == 0 { Met::Taken } else { Met::Waited },
                Err(UI) => return Met::Had,
                Err(_) => {}
            }
            if self.asked.load(Acquire) {
                return Met::Forced;
            }
            looks += 1;
            pause(looks);
        }
    }
}

/// A UI move is out in a step whose update stays with the MoveWorker (read by the thunk before it asks).
static ARMED: AtomicBool = AtomicBool::new(false);
/// The one turn.
static TURN: Turn = Turn::new();
/// UI moves that took the turn.
static TOOK: AtomicU64 = AtomicU64::new(0);
/// Updates that found the UI had it: they ran after the join.
static UI_FIRST: AtomicU64 = AtomicU64::new(0);
/// UI moves that waited for the update's end.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static WAITED_NS: AtomicU64 = AtomicU64::new(0);
/// The MoveWorker waited for the helper out of the update (must stay 0).
static ASKED: AtomicU64 = AtomicU64::new(0);
/// UI looks at a voice without the turn for that reason (must stay 0).
static FORCED: AtomicU64 = AtomicU64::new(0);

/// MoveWorker, before the hand-over of a step whose update it keeps.
pub(super) fn open() {
    TURN.open();
    ARMED.store(true, Release);
}

/// MoveWorker, after the join.
pub(super) fn close() {
    ARMED.store(false, Release);
}

/// MoveWorker, behind the walk: `update`, unless the UI has the voices.
pub(super) fn update(update: impl FnOnce()) -> bool {
    let ran = TURN.update(update);
    UI_FIRST.fetch_add(u64::from(!ran), Relaxed);
    ran
}

/// The update runs beside the UI move.
pub(super) fn updating() -> bool {
    TURN.updating()
}

/// MoveWorker, about to wait for the UI's helper: one that waits for the update goes on.
pub(crate) fn joining() {
    if TURN.updating() {
        ASKED.fetch_add(1, Relaxed);
        TURN.asked.store(true, Release);
    }
}

/// Any thread, before X4 looks at a voice: the UI's helper takes the turn.
pub(crate) fn touch() {
    if !ARMED.load(Acquire) || !ui_thread::on_helper() {
        return;
    }
    let mut start = 0;
    let met = TURN.take(|looks| {
        if looks == 1 {
            start = os::now_ns();
        }
        if looks < SPINS {
            thread::yield_processor();
        } else {
            thread::switch_to_thread();
        }
    });
    match met {
        Met::Had => {}
        Met::Taken => {
            TOOK.fetch_add(1, Relaxed);
        }
        Met::Waited => {
            TOOK.fetch_add(1, Relaxed);
            WAITED.fetch_add(1, Relaxed);
            WAITED_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        }
        Met::Forced => {
            FORCED.fetch_add(1, Relaxed);
        }
    }
}

/// The thunk's call, X4's first instructions and the jump back.
type Page = CodePage<4096>;
/// Between two sites on the page.
const STRIDE: u32 = 64;

/// The hook of every entry.
extern "C" fn first(_: &mut Registers) {
    touch();
}
x4::register_thunk!(x4psnd_voice_first, first, when = ARMED);

/// One entry.
struct Spec {
    /// Its 9.00 RVA.
    rva: u32,
    /// Whole instructions moved to the page, without a relative operand.
    len: usize,
    /// SHA-256 of its first 16 bytes (the same in 9.00 and 634655).
    digest: &'static core::ffi::CStr,
}

/// The entries.
const SITES: usize = 6;
/// A sound's definition, asked for by its start before it walks the trees. `fight_move` holds it when it is on.
const START: usize = 1;
/// All voices of an object that goes away. `fight_move` holds it when it is on.
const GONE: usize = 2;

/// In the order of the constants above: the voice of a number, the two, the pause, its end, the sound device.
#[rustfmt::skip]
const SPECS: [Spec; SITES] = [
    Spec { rva: 0x34e430, len: 5, digest: c"70f4c49b31d254766e0c4780ce818ce342a524848781f4290312749b71c3cdc3" },
    Spec { rva: 0x14ee980, len: 5, digest: c"46f1e3ed0f8794d2b9f2468ff6428b7b97974c96bb117f0794077f8c59726442" },
    Spec { rva: 0x14f6c50, len: 5, digest: c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657" },
    Spec { rva: 0x14f69c0, len: 5, digest: c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657" },
    Spec { rva: 0x14e97c0, len: 6, digest: c"3aea4639117d86a816c23334e2095f5c2ed69fd65680c89110111ac829d932d7" },
    Spec { rva: 0x14ed780, len: 5, digest: c"fc65c25030149c1c535a802db8e2c93c9ce78afad90deb7f67f55c762476023e" },
];

/// One prepared entry.
#[derive(Clone, Copy)]
struct Site {
    /// Where it is in the running image.
    at: Address,
    /// X4's bytes (the first `len` of the spec).
    original: [u8; 8],
    /// Our jump, filled up to `len`.
    jump: [u8; 8],
}

/// Prepared once in X4's life; the page is never written again after a call can reach it.
static HOOKS: Cell<Option<(Page, [Option<Site>; SITES])>> = Cell::new(None);
/// The entries that hold our jump.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// 0 not tried in this session, 1 every entry is covered, 2 refused: value 3 is value 2 then, to X4's end.
static STATE: AtomicU32 = AtomicU32::new(0);
/// The entry (1-based) that was not X4's; 0 none.
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// The entries `fight_move` holds while it is on; its hook asks `touch` then.
const fn shared(i: usize) -> bool {
    i == START || i == GONE
}

/// The jump of entry `i`, when the page is near enough.
fn jump(at: Address, page: Page, i: usize, len: usize) -> Option<[u8; 8]> {
    let rel = patch::rel32(at, page.address_at(i as u32 * STRIDE)?);
    i32::try_from(rel).ok()?;
    let mut out = [0xcc; 8];
    out[..5].copy_from_slice(&patch::jump_bytes(rel));
    out[len..].fill(0);
    Some(out)
}

/// X4's bytes at every entry that is to be ours, the page and the jumps.
fn prepare(others: bool) -> Option<(Page, [Option<Site>; SITES])> {
    let mut found = [None; SITES];
    for (i, spec) in SPECS.iter().enumerate() {
        if others && shared(i) {
            continue;
        }
        let at = image::address(spec.rva);
        let bytes = at.read::<[u8; 16]>().filter(|b| image::mapped(spec.rva) && mem::hash_ok(b, spec.digest));
        let Some(bytes) = bytes else {
            REFUSED.store(i as u32 + 1, Relaxed);
            return None;
        };
        let mut original = [0; 8];
        original[..spec.len].copy_from_slice(&bytes[..spec.len]);
        found[i] = Some((at, original));
    }
    let page = Page::near(&POST_EVENT, |page| {
        found
            .iter()
            .enumerate()
            .all(|(i, f)| f.is_none_or(|(at, _)| jump(at, page, i, SPECS[i].len).is_some()))
    })?;
    let mut sites = [None; SITES];
    for (i, f) in found.iter().enumerate() {
        let Some((at, original)) = *f else { continue };
        sites[i] = Some(Site { at, original, jump: jump(at, page, i, SPECS[i].len)? });
    }
    let written = page.write(|w| {
        sites.iter().enumerate().all(|(i, site)| {
            let (offset, len) = (i as u32 * STRIDE, SPECS[i].len);
            site.is_none_or(|s: Site| {
                let thunk = Code::of::<unsafe extern "C" fn()>(x4psnd_voice_first);
                w.call_first(offset, thunk, &s.original[..len], s.at.offset(len))
            })
        })
    });
    written.then_some((page, sites))
}

/// Value 3 cannot be: an entry was not X4's.
pub(super) fn refused() -> bool {
    STATE.load(Relaxed) == 2
}

/// Put our jump in (or X4's bytes back) at entry `i`.
fn exchange(site: Site, i: usize, install: bool) -> bool {
    let (bit, len) = (1 << i, SPECS[i].len);
    let mask = INSTALLED.load(Acquire);
    if (mask & bit != 0) == install {
        return true;
    }
    let (old, new) = if install { (site.original, site.jump) } else { (site.jump, site.original) };
    let base = Address::new(image::base() as usize);
    if !patch::swap_block(base, SPECS[i].rva, &old[..len], &new[..len]) {
        return false;
    }
    INSTALLED.store(mask ^ bit, Release);
    true
}

/// All entries between two instructions of X4's other threads; whether every one went.
fn exchange_all(install: bool) -> bool {
    let Some(hooks) = HOOKS.get() else { return !install };
    let Some(frozen) = patch::freeze() else { return false };
    let mut ok = true;
    for (i, site) in hooks.1.iter().enumerate() {
        ok = site.is_none_or(|s| exchange(s, i, install)) && ok;
    }
    frozen.thaw();
    ok
}

/// MoveWorker, slot 10 before the hand-over, no UI move out: every way to a voice asks for the turn from here on.
/// Tried once in a session.
pub(super) fn ready() -> bool {
    let others = fight_move::requested();
    if others && !fight_move::asks_for_voices() {
        return false; // its hooks come with its first batch
    }
    match STATE.load(Relaxed) {
        1 => return true,
        2 => return false,
        _ => {}
    }
    if HOOKS.get().is_none() {
        HOOKS.set(prepare(others));
    }
    let ours = HOOKS.get().is_some() && exchange_all(true);
    if !ours {
        exchange_all(false);
    }
    STATE.store(if ours { 1 } else { 2 }, Relaxed);
    ours
}

/// X4's bytes back (the gate's stop); false when an entry is not ours any more. The next session (a Resync) puts the
/// jumps in again, from the same page.
pub(super) fn restore() -> bool {
    close();
    let back = INSTALLED.load(Acquire) == 0 || exchange_all(false);
    if !back {
        STATE.store(2, Relaxed);
    } else if !refused() {
        STATE.store(0, Relaxed);
    }
    back
}

/// The turn's fields of the `PERF_ENGINE` row (cumulative).
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("psnd_turn", STATE.load(Relaxed));
    row.uint("psnd_turn_bad", REFUSED.load(Relaxed));
    for (name, value) in [
        ("psnd_ui_took", &TOOK),
        ("psnd_ui_first", &UI_FIRST),
        ("psnd_ui_waited", &WAITED),
        ("psnd_ui_waited_ns", &WAITED_NS),
        ("psnd_asked", &ASKED),
        ("psnd_forced", &FORCED),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// Without a UI move out in such a step nobody is held up or counted (the one turn is every test's: another one's
    /// stop may have refused it before).
    #[test]
    fn a_step_without_a_turn_holds_nobody() {
        let seen = || (refused(), TOOK.load(Relaxed), ASKED.load(Relaxed), FORCED.load(Relaxed));
        let before = seen();
        touch();
        joining();
        assert!(!updating());
        assert_eq!(seen(), before);
    }

    /// The gate's stop takes nothing from the next session.
    #[test]
    fn a_stop_refuses_nothing() {
        let before = refused();
        assert!(restore());
        assert_eq!(refused(), before);
    }

    /// The UI's first look takes the turn to its move's end: no update beside it, and the next step begins free.
    #[test]
    fn the_ui_keeps_the_turn() {
        let turn = Turn::new();
        turn.open();
        assert_eq!(turn.take(|_| panic!("waited")), Met::Taken);
        assert_eq!(turn.take(|_| panic!("waited")), Met::Had);
        assert!(!turn.update(|| panic!("the UI has the voices")));
        turn.open();
        let mut ran = false;
        assert!(turn.update(|| ran = true) && ran && !turn.updating());
        assert_eq!(turn.take(|_| panic!("waited")), Met::Taken);
    }

    /// A look during the update waits for its end, then the turn is the UI's.
    #[test]
    fn a_look_waits_for_the_update() {
        let turn = Turn::new();
        turn.open();
        turn.who.store(UPDATE, Relaxed);
        assert!(turn.updating());
        let met = turn.take(|looks| {
            if looks == 3 {
                turn.who.store(FREE, Release);
            }
        });
        assert_eq!(met, Met::Waited);
        assert!(!turn.update(|| panic!("the UI has the voices")));
    }

    /// The MoveWorker waits for the helper from inside the update: the helper does not wait for the update.
    #[test]
    fn nobody_waits_for_one_who_waits_for_him() {
        let turn = Turn::new();
        turn.open();
        let ran = turn.update(|| {
            turn.asked.store(true, Release);
            assert_eq!(turn.take(|_| panic!("a standstill")), Met::Forced);
        });
        assert!(ran && !turn.updating());
    }

    /// The two threads of a step, many times over: never both at once in what the turn guards.
    #[test]
    fn one_at_a_time() {
        let turn = Turn::new();
        let inside = AtomicU32::new(0);
        let go = AtomicU32::new(0);
        let done = AtomicU32::new(0);
        const STEPS: u32 = 2_000;
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for step in 1..=STEPS {
                    while go.load(Acquire) != step {
                        std::hint::spin_loop();
                    }
                    for _ in 0..step % 64 {
                        std::hint::spin_loop();
                    }
                    turn.take(|_| std::thread::yield_now());
                    assert_eq!(inside.fetch_add(1, AcqRel), 0);
                    inside.fetch_sub(1, AcqRel);
                    done.store(step, Release);
                }
            });
            for step in 1..=STEPS {
                turn.open();
                go.store(step, Release);
                let _ = turn.update(|| {
                    assert_eq!(inside.fetch_add(1, AcqRel), 0);
                    std::hint::spin_loop();
                    inside.fetch_sub(1, AcqRel);
                });
                while done.load(Acquire) != step {
                    std::hint::spin_loop();
                }
            }
        });
    }
}
