//! What each call costs that this PC makes in every step, whether anything happens or not. The clocks of the owners' own work
//! (`clock`) say how much goes into the turns, into telling and into holding, and `Lap::Travels` how much into the sectors that
//! change hands; each of them is a row of some twenty calls, and which of these the time goes into nobody could say. (MEASURED,
//! ceiling-even-0549f, busy save: 0.21 ms a step for `Travels`, 0.3 for telling, 0.2 to 0.3 for holding, and X4's own sampler
//! names only the 64 dearest functions of all.) Time only: nothing goes by it.
//!
//! AND WHAT A HAND-OVER COSTS IN THE STEP IT IS DONE IN (`HANDED`, `CAME`, `TAKEN`), on every PC. MEASURED: 28 and 30 ms for each
//! in hl50f-loop (0550f, in step to 11,045), 23 to 32 in one2one-loop3b-d, up to 63 in one step, which then took 84 to 94 ms
//! instead of 20 to 36. That is the dearest part of a hand-over, and some thirty calls stand in it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

/// The nanoseconds of `N` calls that stand one behind the other.
pub(super) struct Calls<const N: usize>([AtomicU64; N]);

/// `travel::go`, in this order: who plays; `just_open`; who begins; `knew`; `salvage`; `level`; `offered`; `octrees`; `props`;
/// what was looked at; `crossed`; `bodied`; `poses`; `chairs`; `persons`; `back`; `settled`; who joins and `built`; whose place
/// it is and who boards; the look round the players; who gets a sector; handing over; `afoot`; what is told of looks and people;
/// of things and of what happened; the rest that is told.
pub(super) static TRAVELS: Calls<26> = Calls::new();
/// `records::message`, in this order: the pulse; `launched`; `region_things`; what lies aside; finds; `takers`; the ships;
/// `again`; `mend`; `quick`; `truths`; `promised`; `landed`; `nearby`; and the message itself.
pub(super) static TELLS: Calls<15> = Calls::new();
/// `hold::before_scripts`, in this order: `computers`; the asked wakes; the timed ones; `throttles`, which run behind `computers`.
/// MEASURED (cost53s-fly-b, 0553s): both together 0.02 ms a step on player 1's PC and 0.16 on player 2's, and nobody knows why.
pub(super) static HOLDS: Calls<4> = Calls::new();

/// `travel::everybodys`, twice for a sector that is looked at before it opens. For both, in this order: how it is handed over; its
/// turns, zones and whoever is on the way; `CAME`; shots and postures. Then for one that is looked at: small traffic and the
/// steps missed; the look begins; it flies. And for one that opens: `traffic`; touches, postures and fights; `attention`;
/// `craft`; what was strewn and the octrees; `roads`; the looks are over and it no longer flies; the rest.
pub(super) static HANDED: Calls<15> = Calls::new();
/// The first of `HANDED` for a sector that opens.
pub(super) const OPENS: usize = 7;
/// `travel::came`, in this order: what is in the sector and whose; what settles; who is at a post; whose scripts end; books and
/// what is granted; flights and orders; `zones`; `exhaust`; looks begin anew; `bodied`; drones and `traffic`; `radars`; `knew`;
/// `banks`; missiles and spaces; who waits.
pub(super) static CAME: Calls<16> = Calls::new();
/// `travel::taken`, in this order: the deals under way; it has an owner; what is told of it begins; the wings.
pub(super) static TAKEN: Calls<4> = Calls::new();
/// The last of `TAKEN`.
pub(super) const WINGS: usize = 3;
/// `Lap::Reads` of `sown_tu_laps`, by what is worked at (`turns::part_of`). Of a sector that stands still for its turn: it is
/// chosen, with the first portion of its list; the rest of the list; what is read of it; what of it is put together, sent and
/// ended. Then all of sectors that go on meanwhile, and the look for one while there is none. MEASURED (cost53s-fly-b, 0553s,
/// busy save): 0.80 and 0.87 ms a step in all, the dearest thing an owner does. How much of it is the list and the reading of a
/// sector that stands still says what could be done while the frame waits for the relay's word.
pub(super) static READS: Calls<6> = Calls::new();

impl<const N: usize> Calls<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; N])
    }

    /// The first call begins.
    pub(super) fn begin(&self) -> Step<'_, N> {
        self.begin_at(os::now_ns())
    }

    /// The first call begins at `now`.
    pub(super) const fn begin_at(&self, now: u64) -> Step<'_, N> {
        Step { calls: self, at: 0, since: now }
    }

    /// The microseconds of each since the session began.
    pub(super) fn us(&self) -> [u64; N] {
        self.0.each_ref().map(|own| own.load(Relaxed) / 1_000)
    }

    /// None any longer.
    fn clear(&self) {
        self.0.iter().for_each(|own| own.store(0, Relaxed));
    }

    /// The part `key` of a row: the microseconds of each, with a colon between two.
    fn show(&self, row: &mut Row<'_>, key: &str) {
        row.key(key);
        for (place, us) in self.us().into_iter().enumerate() {
            if place != 0 {
                row.append_char(b':');
            }
            row.append_u64(us);
        }
    }
}

/// One step's way through `Calls`.
pub(super) struct Step<'a, const N: usize> {
    /// Where the time goes.
    calls: &'a Calls<N>,
    /// The call that runs now,
    at: usize,
    /// since then.
    since: u64,
}

impl<const N: usize> Step<'_, N> {
    /// This call is over, the next one begins.
    pub(super) fn next(&mut self) {
        self.next_at(os::now_ns());
    }

    /// This call is over, and the one at `place` begins: those between are not made.
    pub(super) fn go_to(&mut self, place: usize) {
        self.next();
        self.at = place;
    }

    /// What was done since then belongs to the call at `place`, whatever was before it.
    pub(super) fn was(&mut self, place: usize) {
        self.at = place;
        self.next();
    }

    /// The same as `next` at `now`. One behind the last is counted nowhere.
    pub(super) fn next_at(&mut self, now: u64) {
        if let Some(own) = self.calls.0.get(self.at) {
            own.fetch_add(now.saturating_sub(self.since), Relaxed);
        }
        self.at += 1;
        self.since = now;
    }
}

/// Another session begins.
pub(super) fn forget() {
    TRAVELS.clear();
    TELLS.clear();
    HOLDS.clear();
    HANDED.clear();
    CAME.clear();
    TAKEN.clear();
    READS.clear();
}

/// The part of the `PERF_NEWEST` row, each PC's own: `sown_es_travels` (with `trade::air`, `purges`, `builders` and `quotas` in
/// front of them they are `Lap::Travels` of `sown_tu_laps`), `sown_es_tells` (`sown_cl_tell_us`), `sown_es_holds`
/// (`sown_cl_hold_us`). `sown_es_handed` with `sown_es_came` in it: the records 73 of `sown_rk`, which have what the sector's scripts
/// said to missions besides. `sown_es_taken`: the records 74. `sown_es_reads`: `Lap::Reads`.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    TRAVELS.show(row, "sown_es_travels");
    TELLS.show(row, "sown_es_tells");
    HOLDS.show(row, "sown_es_holds");
    HANDED.show(row, "sown_es_handed");
    CAME.show(row, "sown_es_came");
    TAKEN.show(row, "sown_es_taken");
    READS.show(row, "sown_es_reads");
}
