//! A script can signal somebody some time from now. X4 then puts the event into its queue, and when it is due no script
//! runs and the galaxy, a player or a station is its source: nobody can tell any more that a sector one PC works out for
//! all has said it. So the sector is noted when the script signals, and `events` takes the event for that sector's when
//! X4 delivers it. Without this a mission script hears the owner's ship call for help on the owner's PC alone.
//! WHAT IS DUE FOR PLAYERS 2 TO 8 IS HANDED ON. X4 and its scripts know one player, so most scripts listen at player 1. When X4 has
//! delivered an event of another player's out of its queue, our code hands it to those scripts in that player's name
//! (players/slots/pilot_death/deliver.rs). By then the delivery was over and the event had no source any more: it was taken
//! for something every PC hears, wherever that player was. What only the owner of their place had in its queue was heard on
//! that PC alone. MEASURED (near98-land, step 1,825): player 2's ship, on its way to a station, began to charge its travel
//! drive in 1,674, on the owner's PC; 151 steps later the drive started, and X4's script that says so (Notifications) ran there
//! alone and took a shared number. The same of player 1 goes to the owner, who tells it. Now it is handed on as it was
//! delivered: with its source, and the sector that sent it (`handed_on`).
//! WHAT IS RAISED FOR THEM AT ONCE IS HANDED ON WITH ITS SOURCE, TOO (`at_once`). X4 tells of a travel drive, a seat, a scan
//! or a target in the moment it happens, and our code hands a copy to the scripts that listen at player 1. That copy had no
//! source. MEASURED (docks12-own2, 0512): player 2 took the controls behind a start in 1,598 on the PC that works that place
//! out and in 1,603 on the other, and the script that hears of a seat ran in another step on each and took a shared number.
//! Now that player is its source: the PC that works the place out tells it, all hear it in one step, and what another PC
//! raises for its own copy of the player is heard by nobody. `sown_lt_at_once` counts those, each PC's own.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::event_source::function::POST_EVENT;
use x4::data::signal_objects_action::proposed::site::{POST_EACH_CALL, POST_ONE_CALL};
use x4::data::thread_state;
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, guard, image, tls};

use super::events::{count, of_script};
use super::{Decides, builders, hangs, heard_order, leave, lent, local, stock, trade};
use crate::determinism::scripts::md::script_rng::{self, Running};
use crate::perf::v3_events::touches;

/// Signals under way at most: X4's scripts wait a second at the longest, and few signal in the same second.
const MOST: usize = 256;
/// Seconds after which X4 has delivered a signal that was due, or never will: whom it was for is gone.
const OVERDUE: f64 = 1.0;

/// X4's `EventSource::PostEvent(source, event, due, deliver it at once when it is due)`.
type PostFn = extern "C" fn(Address, Address, f64, u8);

/// A signal under way.
#[derive(Clone, Copy)]
struct Sent {
    /// The address of X4's event.
    event: usize,
    /// When it is due, in game time.
    due: f64,
    /// The sector whose script signals; 0: no signal.
    sector: u64,
}

/// The signals under way.
pub(super) struct Notes {
    /// In no order.
    all: [Cell<Sent>; MOST],
    /// The latest time one of them is due.
    last: Cell<f64>,
}

impl Notes {
    /// None.
    pub(super) const fn new() -> Self {
        const NONE: Sent = Sent { event: 0, due: 0.0, sector: 0 };
        Self { all: [const { Cell::new(NONE) }; MOST], last: Cell::new(f64::NEG_INFINITY) }
    }

    /// `event` of the sector `sector` is due at `due`; now it is `now`. False: no room.
    pub(super) fn add(&self, event: usize, due: f64, sector: u64, now: f64) -> bool {
        let free = |own: Sent| own.sector == 0 || own.due + OVERDUE < now;
        let Some(room) = self.all.iter().find(|own| free(own.get())) else {
            return false;
        };
        room.set(Sent { event, due, sector });
        self.last.set(self.last.get().max(due));
        true
    }

    /// The sector that sent `event`, due at `due`, which X4 delivers now; 0: no sector noted.
    pub(super) fn take(&self, event: usize, due: f64) -> u64 {
        if due > self.last.get() {
            return 0;
        }
        let same = |own: Sent| own.sector != 0 && own.event == event && own.due.to_bits() == due.to_bits();
        self.all.iter().find(|own| same(own.get())).map_or(0, |own| {
            let sent = own.get();
            own.set(Sent { sector: 0, ..sent });
            sent.sector
        })
    }

    /// None any longer.
    fn clear(&self) {
        for own in &self.all {
            own.set(Sent { sector: 0, ..own.get() });
        }
        self.last.set(f64::NEG_INFINITY);
    }
}

/// On the frame thread.
static NOTES: Notes = Notes::new();
/// The sector that sent the event X4 delivers now; 0: no sector noted.
static SENDER: AtomicU64 = AtomicU64::new(0);
/// The event X4 delivers now; 0: none.
static EVENT: AtomicUsize = AtomicUsize::new(0);

/// The event X4 delivered last, and the sector that sent it; 0: no sector noted.
static DELIVERED: Cell<(usize, u64)> = Cell::new((0, 0));
/// Events handed on (`handed_on`) of a player whose place has an owner, or that such a sector had sent: this PC's own number.
static HANDED_ON: AtomicU64 = AtomicU64::new(0);
/// Events handed on at once (`at_once`) of a player whose place has an owner: this PC's own number.
static AT_ONCE: AtomicU64 = AtomicU64::new(0);

/// Signals noted.
static NOTED: AtomicU64 = AtomicU64::new(0);
/// Noted signals X4 has delivered.
static CAME: AtomicU64 = AtomicU64::new(0);
/// No room: the signal is heard on this PC alone.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Whose work signals now, when it is not every PC's: the sector of the ship or station whose script runs.
fn signals_now() -> Option<u64> {
    if !super::requested() || !gate::on_frame_thread() || gate::boot_phase() != 3 || leave::is_everybodys() {
        return None;
    }
    let Some(Running::Ship(context)) = script_rng::running() else {
        return None;
    };
    let (who, sector) = of_script(context);
    (who != Decides::Everyone).then_some(sector)
}

/// X4's signal action posts `event`. One that is due now X4 delivers at once, while the script still runs.
extern "C" fn post(source: Address, event: Address, due: f64, at_once: u8) {
    if let Some(sector) = signals_now() {
        let now = tls::x4_block().offset(thread_state::GAME_TIME).load_plain::<f64>();
        if due > now {
            count(if NOTES.add(event.value(), due, sector, now) { &NOTED } else { &LOST });
        }
    }
    lent::posts(source, event);
    builders::posts(source, event, || POST_EVENT.as_c_fn::<PostFn>()(source, event, due, at_once));
}

/// X4 delivers `event`, due at `due`, from now on; the sender and the event before, for `over`.
pub(crate) fn begins(event: usize, due: f64) -> (u64, usize) {
    stock::begins(event, local::source());
    hangs::begins(event, local::source());
    heard_order::begins(event, local::source());
    trade::holds::begins(event, local::source());
    let sector = NOTES.take(event, due);
    if sector != 0 {
        count(&CAME);
    }
    touches::begins(event, local::source());
    enters(event, sector)
}

/// X4 delivers `event`, which `sector` sent (0: no sector noted); what it delivered before, for `leaves`.
pub(super) fn enters(event: usize, sector: u64) -> (u64, usize) {
    (SENDER.swap(sector, Relaxed), EVENT.swap(event, Relaxed))
}

/// The delivery is over.
pub(crate) fn over(before: (u64, usize)) {
    touches::over();
    stock::over();
    hangs::over();
    trade::holds::over(EVENT.load(Relaxed));
    leaves(before);
}

/// The event is delivered; the one before goes on.
pub(super) fn leaves((sender, event): (u64, usize)) {
    DELIVERED.set((EVENT.swap(event, Relaxed), SENDER.swap(sender, Relaxed)));
}

/// X4 has just delivered `event` of the player at `source`, and `run` hands it to those who listen at another player for them:
/// they hear it as the ones before did, from the same source and from the same sector.
pub(crate) fn handed_on(source: usize, event: usize, run: impl FnOnce()) {
    let (last, sector) = DELIVERED.get();
    let sector = if last == event { sector } else { 0 };
    if super::requested() && (sector != 0 || local::owned(source)) {
        count(&HANDED_ON);
    }
    let outer = local::event(source);
    let before = (SENDER.swap(sector, Relaxed), EVENT.swap(event, Relaxed));
    guard::finally(run, || {
        SENDER.store(before.0, Relaxed);
        EVENT.store(before.1, Relaxed);
        local::event(outer);
    });
}

/// Something happens to the player at `source` now, which `event` tells, and `run` hands it to those who listen at another player
/// for them: from that player. Where X4's delivery is handed on (`handed_on`) that is said already.
pub(crate) fn at_once(source: usize, event: usize, run: impl FnOnce()) {
    if source == 0 || local::source() == source {
        return run();
    }
    if super::requested() && local::owned(source) {
        count(&AT_ONCE);
    }
    let outer = local::event(source);
    let before = enters(event, 0);
    guard::finally(run, || {
        SENDER.store(before.0, Relaxed);
        EVENT.store(before.1, Relaxed);
        local::event(outer);
    });
}

/// The event X4 delivers now; 0: none.
pub(super) fn event() -> usize {
    EVENT.load(Relaxed)
}

/// The sector that sent the event X4 delivers now, when it was sent some time ago.
pub(super) fn sender() -> Option<u64> {
    Some(SENDER.load(Relaxed)).filter(|&sector| sector != 0)
}

/// The two places in X4's signal action: for the object, and for each of a group.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// Both call this, which leads to `post`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// Both places are ours.
const OURS: u32 = 1;
/// At least one could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Both places call `code`.
fn aim(code: Option<Code>) {
    for (site, fact) in SITES.iter().zip([&POST_ONE_CALL, &POST_EACH_CALL]) {
        site.aim_call(fact, c"sector_owner_late", code);
    }
}

/// Both places are ours, or none. That they call `POST_EVENT` is looked at with them; its own bytes are not: the
/// event queues (`pipe_events/sites.rs`) or the picture's event lock (`picture/events_lock.rs`) jump from them.
fn install() -> bool {
    if !image::mapped(POST_EVENT.rva) {
        return false;
    }
    aim(None);
    let reached = |code: Code| SITES.iter().all(|site| site.reaches(code));
    let near = || Stub::near(&POST_ONE_CALL, Code::of(post as PostFn), reached);
    let Some(stub) = STUB.get().or_else(near) else {
        return false;
    };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: both places are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
    lent::step_begin();
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.store(X4S, Relaxed);
    Set::all_or_none(&SITES).restore()
}

/// Late signals are not noted on this PC, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// No signal is under way any longer: another session begins.
pub(super) fn forget() {
    NOTES.clear();
    SENDER.store(0, Relaxed);
    DELIVERED.set((0, 0));
}

/// What C asks (determinism/random/event_rng.h).
mod to_c {
    x4::c_api_function! { [] x4sown late_begins(event: usize, due: f64, before: &mut usize) -> u64 = {
        let (sender, event) = super::begins(event, due);
        *before = event;
        sender
    } }
    x4::c_api_function! { [] x4sown late_over(sender: u64, before: usize) = super::over((sender, before)) }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_lt_handed_on", HANDED_ON.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_lt_at_once", AT_ONCE.load(Relaxed));
}

/// The part of the PERF_ENGINE row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_lt_state", STATE.load(Relaxed));
    row.u64("sown_lt_noted", NOTED.load(Relaxed));
    row.u64("sown_lt_came", CAME.load(Relaxed));
    row.u64("sown_lt_lost", LOST.load(Relaxed));
}
