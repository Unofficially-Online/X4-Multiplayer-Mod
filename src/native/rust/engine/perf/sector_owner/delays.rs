//! How much later than in X4 itself a mission script hears of what happens in a sector one PC works out for all, and gets an
//! answer to what it asked there. The players' word covers one step; all above is to stay under a second, and the number for
//! that comes from a game, not from a reading. Three things are counted, each from its own beginning to its end, whatever way
//! it went:
//! an EVENT, from the step it happened in to the step every PC hands it over, be it as news (`happened`), with the sector's
//! turn or at its hand-over. (`sown_hp_steps_max` begins at the telling: what waited for room before that is not in it.)
//! A LOOK, from the step a check was put off in (`looks`) to the step its script goes on by it, or is over: at the sector's
//! turn, or when an owner says how it stood for an event. What a script asks by its own clock may have come true in between,
//! so this is the most it can be late, not what it was; one that does not hold yet is late for nothing, and not counted.
//! (MEASURED, q89-first, with those counted: 1,720 looks, 262 of more than a second, 2,377 steps at most; that one was of a
//! script that waits for a station to be closed to others.)
//! AN OWNER'S WORD about such a look, from the step it found it so in to the step every PC goes by it (`truths`).
//! Not in it: what is never told, for its script was gone, had no room or waited in vain; those have counters of their own.
//! Two more are each PC's own:
//! a RECORD of this PC, what one of its scripts did to somebody outside or the like, from the step it was told in to the step
//! every PC does it. Its wait for room in the line is in it. Those with a piece are not: they are the sectors' own business.
//! A ship of its own sectors at a BORDER, from the step X4 asked for its crossing in to that of the record: so long it stands
//! there. A ship that no longer waits, or whose sector is everybody's before, is not counted. Nor is it on the other PCs:
//! there it flies on along its last way, and may come to a border its owner's ship reaches minutes later (MEASURED,
//! q89-first: 1,877 steps, on the PC that did not work the sector out).
//! `sown_dl_ev`, `sown_dl_lk`, `sown_dl_yn`, `sown_dl_rc` and `sown_dl_bo`: how many; `_over`, of these how many later than a
//! second; `_steps`, of all together; `_max`, the most; and whose that was. The first three are equal on every PC. Nothing in
//! the game reads them.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate};

use super::asks::NAME;
use super::events::count;
use super::{looks, pieces};

/// Steps of a second, at least: X4 makes 20 to 30 of them in one.
const SECOND: u32 = 20;

/// The delays of one kind, on the frame thread; `W` says whose the longest was.
pub(super) struct Delays<W> {
    /// How many there were.
    many: AtomicU64,
    /// Those of more than a second.
    over: AtomicU64,
    /// The steps of all together,
    steps: AtomicU64,
    /// the most of one,
    most: AtomicU64,
    /// and whose that was.
    who: Cell<W>,
}

/// Events: the keyword of the latest.
pub(super) static EVENTS: Delays<u32> = Delays::new(0);
/// Looks: the name of the script that waited longest.
pub(super) static LOOKS: Delays<[u8; NAME]> = Delays::new([0; NAME]);
/// Owners' words about looks, by the pieces of news they came in; nobody's name.
pub(super) static ANSWERS: Delays<()> = Delays::new(());
/// This PC's records: the kind of the latest.
static RECORDS: Delays<u32> = Delays::new(0);
/// Ships at a border: the key of the one that waited longest.
pub(super) static BORDERS: Delays<u64> = Delays::new(0);

impl<W: Copy> Delays<W> {
    /// None yet.
    pub(super) const fn new(who: W) -> Self {
        let [many, over, steps, most] = [const { AtomicU64::new(0) }; 4];
        Self { many, over, steps, most, who: Cell::new(who) }
    }

    /// What began in the step `since` is over now, on every PC in the same step; `who` says whose it is.
    pub(super) fn end(&self, since: u32, who: impl FnOnce() -> W) {
        self.add((gate::tick() as u32).wrapping_sub(since), who);
    }

    /// See `end`: it took `steps`.
    pub(super) fn add(&self, steps: u32, who: impl FnOnce() -> W) {
        count(&self.many);
        if steps > SECOND {
            count(&self.over);
        }
        self.steps.fetch_add(steps.into(), Relaxed);
        if self.most.fetch_max(steps.into(), Relaxed) < steps.into() {
            self.who.set(who());
        }
    }

    /// How many, those of more than a second, the steps of all and the most; and whose that was.
    pub(super) fn all(&self) -> ([u64; 4], W) {
        let counters = [&self.many, &self.over, &self.steps, &self.most];
        (counters.map(|counter| counter.load(Relaxed)), self.who.get())
    }
}

/// A record of this PC of the kind `kind`, told in the step `told`, is done now, on every PC.
pub(super) fn of_record(kind: u8, told: u64) {
    if !pieces::has_one(kind) {
        RECORDS.end(told as u32, || kind.into());
    }
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    let ([many, over, steps, most], kind) = EVENTS.all();
    row.u64("sown_dl_ev", many);
    row.u64("sown_dl_ev_over", over);
    row.u64("sown_dl_ev_steps", steps);
    row.u64("sown_dl_ev_max", most);
    row.hex("sown_dl_ev_kind", kind);
    let ([many, over, steps, most], name) = LOOKS.all();
    row.u64("sown_dl_lk", many);
    row.u64("sown_dl_lk_over", over);
    row.u64("sown_dl_lk_steps", steps);
    row.u64("sown_dl_lk_max", most);
    if most > 0 {
        looks::named(row, "sown_dl_lk_who", &name);
    }
    let ([many, over, steps, most], _) = ANSWERS.all();
    row.u64("sown_dl_yn", many);
    row.u64("sown_dl_yn_over", over);
    row.u64("sown_dl_yn_steps", steps);
    row.u64("sown_dl_yn_max", most);
    let ([many, over, steps, most], kind) = RECORDS.all();
    row.u64("sown_dl_rc", many);
    row.u64("sown_dl_rc_over", over);
    row.u64("sown_dl_rc_steps", steps);
    row.u64("sown_dl_rc_max", most);
    row.uint("sown_dl_rc_kind", kind);
    let ([many, over, steps, most], ship) = BORDERS.all();
    row.u64("sown_dl_bo", many);
    row.u64("sown_dl_bo_over", over);
    row.u64("sown_dl_bo_steps", steps);
    row.u64("sown_dl_bo_max", most);
    row.hex_u64("sown_dl_bo_ship", ship);
}
