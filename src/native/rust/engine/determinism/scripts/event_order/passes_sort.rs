//! Collect complete source runs, identify and order them, then rewrite the batch suffix and publish the pass.
use x4::data::ui_element;
use x4::{Address, CText, crt, gate};

use super::runs_order::{compare, fnv_word, is_local, time_key};
use super::types::{CAPACITY, CREATED, Entry, Mark, Run};
use super::{batch_read, c_api as state, rows_record, runs_identify};

/// Split on a change of source or time: an event only this PC has must not carry the source's others along with it.
fn collect(batch: Address, begin: u64, count: u32) -> usize {
    let runs = state::runs();
    let mut n = 0;
    for i in 0..count {
        let entry = batch_read::read(batch, begin + u64::from(i));
        state::entries().set_at(i as usize, entry);
        let time = time_key(entry.time);
        if n != 0 && runs.at(n - 1).source == entry.source {
            if state::by_source.get() != 0 || runs.at(n - 1).time == time {
                runs.with_mut(|runs| runs[n - 1].length += 1);
                continue;
            }
            state::add(&state::split, 1);
        }
        runs.with_mut(|runs| {
            let run = &mut runs[n];
            run.source = entry.source;
            run.first = i;
            run.length = 1;
            run.time = time;
        });
        n += 1;
    }
    n
}

/// Differences counted in this pass before the partition check.
#[derive(Default)]
struct Counts {
    /// Output entries including the local view.
    at: u32,
    /// Runs starting at a different position.
    moved: u64,
    /// View-local source runs.
    view_runs: u64,
    /// Entries in view-local runs.
    view_entries: u64,
    /// Runtime and cleared sources.
    local: u64,
    /// Created sources with a portable key.
    created: u64,
    /// Adjacent non-view runs at the same time.
    ties: u64,
    /// Ties involving at least one local source.
    local_ties: u64,
    /// Ties with a common class and ID but different source pointers.
    collisions: u64,
    /// Order hash continued from the previous pass.
    hash: u64,
}

impl Counts {
    /// Compare to the previous non-view run only.
    fn tie(&mut self, previous: Run, run: Run) {
        self.ties += 1;
        if is_local(previous.klass) || is_local(run.klass) {
            self.local_ties += 1;
        }
        if previous.klass == run.klass && previous.id == run.id && previous.source != run.source {
            self.collisions += 1;
        }
    }

    /// Count moves before skipping view-local runs. Use the original time bits in the hash.
    fn measure(n: usize) -> Self {
        let mut counts = Self { hash: state::hash.get(), ..Self::default() };
        let mut previous: Option<Run> = None;
        for index in 0..n {
            let run = state::runs().at(index);
            counts.moved += u64::from(run.first != counts.at);
            counts.at += run.length;
            if run.kind == ui_element::global::VTABLE.rva {
                counts.view_runs += 1;
                counts.view_entries += u64::from(run.length);
                continue;
            }
            let local = is_local(run.klass);
            counts.local += u64::from(local);
            counts.created += u64::from(run.klass == CREATED);
            if let Some(prior) = previous.filter(|p| p.time == run.time) {
                counts.tie(prior, run);
            }
            let id = if local { 0 } else { run.id };
            let time = state::entries().at(run.first as usize).time;
            for word in [u64::from(run.klass), id, time, u64::from(run.length)] {
                counts.hash = fnv_word(counts.hash, word);
            }
            previous = Some(run);
        }
        counts
    }

    /// Commit counts in the order observed by the status reader, after the batch and marks.
    fn publish(self, boot: bool, n: usize, end: u64) {
        state::add(&state::passes, 1);
        state::add(&state::boot_passes, u64::from(boot));
        state::add(&state::total, u64::from(self.at));
        state::add(&state::run_total, n as u64);
        state::add(&state::local, self.local);
        state::add(&state::created, self.created);
        state::add(&state::ties, self.ties);
        state::add(&state::local_ties, self.local_ties);
        state::add(&state::collisions, self.collisions);
        state::add(&state::moved, self.moved);
        state::add(&state::saturated, u64::from(end == CAPACITY as u64));
        state::add_view_runs(self.view_runs);
        state::add_view_entries(self.view_entries);
        state::hash.set(self.hash);
        state::last_count.set(self.at);
        state::last_runs.set(n as u32);
        state::set_stage(CText::of(c"done"));
    }
}

/// Visit the original entries in the new run order, preserving each run's internal order.
pub fn ordered(n: usize, mut visit: impl FnMut(u32, Run, Entry)) {
    let mut at = 0;
    for k in 0..n {
        let run = state::runs().at(k);
        for i in 0..run.length {
            let entry = state::entries().at((run.first + i) as usize);
            visit(at, run, entry);
            at += 1;
        }
    }
}

/// Mark each rewritten entry with this batch's end. Invalidate only the event pointer of old marks.
fn write(batch: Address, begin: u64, end: u64, n: usize) {
    ordered(n, |at, _, entry| {
        let index = begin + u64::from(at);
        batch_read::write(batch, index, entry);
        state::marks().set_at(index as usize, Mark { event: entry.event, time: entry.time, end });
    });
    for i in end..state::marked.get() {
        state::clear_mark(i as usize);
    }
    state::marked.set(end);
}

/// Reorder one nonempty suffix. The failure stage identifies the first check that refused it.
pub fn sort(batch: Address, begin: u64, end: u64, boot: bool) -> bool {
    if begin >= end || end > CAPACITY as u64 {
        state::set_stage(CText::of(c"range"));
        return false;
    }
    let count = (end - begin) as u32;
    state::set_stage(CText::of(c"collect"));
    let n = collect(batch, begin, count);
    state::set_stage(CText::of(c"identity"));
    if !runs_identify::identify(n) {
        return false;
    }
    state::runs().with_mut(|runs| crt::sort(&mut runs[..n], |a, b| compare(a, b) as i32));
    let counts = Counts::measure(n);
    if counts.at != count {
        state::set_stage(CText::of(c"partition"));
        return false;
    }
    state::set_stage(CText::of(c"write"));
    write(batch, begin, end, n);
    counts.publish(boot, n, end);
    if state::rows_armed() != 0
        && (boot
            || (gate::tick() >= state::rows_from.get()
                && gate::tick().wrapping_sub(state::rows_from.get()) <= u64::from(state::rows_ticks.get())))
    {
        rows_record::record(begin, n);
    }
    true
}
