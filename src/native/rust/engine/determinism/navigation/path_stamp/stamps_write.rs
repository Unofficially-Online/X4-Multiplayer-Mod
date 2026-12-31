//! Step two: the plain stamps, right after the pathing join (C: pstamp_plain, pstamp_joined): a controller whose refresh
//! would only store its time and bank gets both here; the others are queued for X4's refresh.
use x4::c::Opaque;
use x4::data::{navigation_controller, pathing_manager, thread_state};
use x4::guard::finally;
use x4::{Address, Ordering};

use super::super::path_determinism as walk;
use super::c_api;
use super::kind_resolve::{bank_entry, bank_state, kind_of_with_limit, kind_of_with_ptrs};
use super::list_compute::{drop_list, identities_same, make_list, us_since};
use super::state::{STATE, TABLES};
use super::types::{ENTRY_BYTES, FNV_BASIS, Kind, MODE_CHECK, MODE_ON, PREFETCH_BANK, PREFETCH_CONTROLLER};
use crate::perf::pipe_far::lists;
use crate::perf::pipe_path::early;

/// A controller refresh as X4's RefreshFromPathingState(controller) (or the hold's direct entry to it).
pub type Refresh = Option<extern "C" fn(Opaque)>;
/// X4's timer sync_thread_game_time(): the calling thread's game time becomes the step's.
pub type Sync = Option<extern "C" fn()>;

/// What one pass over the list counted and hashed (path_det_refresh_frame's two hashes).
struct Pass {
    /// The order hash.
    order: u64,
    /// The stamp hash.
    stamp: u64,
    /// Controllers stamped here or left to X4's refresh.
    stamped: u64,
    /// Controllers already current.
    current: u64,
    /// Controllers whose time is not past their refresh time.
    stale: u64,
    /// Current controllers given the step's stamp.
    restamped: u64,
    /// Controllers stamped here.
    plain: u64,
}

/// X4's sync of the thread's game time, as path_determinism calls it (X4MP_PATH_EARLY: the early pass's time after it).
pub fn sync_fn() -> Sync {
    Some(early::sync_fn())
}

/// The pathing manager's read bank word in the running image.
pub fn read_bank_word() -> Address {
    x4::image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva)
}

/// The step's time (its bits), the read bank and the waypoint limit for plain stamps made before the walk's place
/// (perf/pipe_far: in the pathing pass, released next); None: this step they are not. The thread's time words stay.
pub(crate) fn clock() -> Option<(u64, u32, f64)> {
    if STATE.switches.mode.load(Ordering::Relaxed) != MODE_ON
        || STATE.direct.get() == 2
        || c_api::path_det_mask() & c_api::PATH_DET_REFRESH_MASK == 0
        || c_api::path_det_early_every() != 0
        || c_api::path_det_restamp() == 0
        || c_api::stats_active() == 0
        || !c_api::shared_table()
        || c_api::nrw_walk_refresh().is_none()
    {
        return None;
    }
    let slots = x4::tls::slot_array();
    let tls = if slots.is_null() { slots } else { slots.load_plain::<Address>() };
    if tls.is_null() {
        return None;
    }
    let time_word = tls.offset(thread_state::GAME_TIME);
    let previous_word = tls.offset(thread_state::PREVIOUS_TIME);
    let saved = (time_word.load_plain::<u64>(), previous_word.load_plain::<u64>());
    let now = finally(
        || {
            sync_fn().expect("sync")();
            time_word.load_plain::<f64>()
        },
        || {
            time_word.store_plain::<u64>(saved.0);
            previous_word.store_plain::<u64>(saved.1);
        },
    );
    let bank = read_bank_word().load_plain::<u32>();
    (x4::math::isfinite(now) && now > f64::from_bits(saved.0) && bank <= 1)
        .then(|| (now.to_bits(), bank, STATE.switches.limit.get()))
}

/// Plain pass over a list frozen until handover. Only read it directly if C names this very Rust table.
struct Access {
    /// 1 direct, 2 shadow.
    mode: u32,
    /// The two modules share the Rust list.
    shared: bool,
    /// Candidate boundary calls in this pass.
    calls: u64,
}

impl Access {
    /// An original answer in verify mode, a direct answer in fast mode.
    #[inline]
    fn choose<T: Eq>(&mut self, fast: T, original: impl FnOnce() -> T) -> T {
        self.calls += 1;
        if self.mode == 1 {
            return fast;
        }
        let old = crate::determinism::cut_rows::OWN6.reference(self.calls & 255 == 1, original);
        if fast != old {
            STATE.mismatches.bump();
        }
        old
    }

    /// The controller for this stamp or prefetch.
    #[inline]
    fn controller(&mut self, i: u32) -> Address {
        let original = || c_api::path_det_item_controller(i);
        if self.shared {
            self.choose(walk::TABLES.items.at(i as usize).controller, original)
        } else {
            original()
        }
    }

    /// Only portable keys contribute to the two hashes.
    #[inline]
    fn key(&mut self, i: u32) -> Option<u64> {
        let original = || {
            (c_api::path_det_item_klass(i) != c_api::PATH_DET_LOCAL_CLASS).then(|| c_api::path_det_item_id(i))
        };
        if !self.shared {
            return original();
        }
        let item = walk::TABLES.items.at(i as usize);
        let key = (item.klass.value() != c_api::PATH_DET_LOCAL_CLASS).then_some(item.id);
        self.calls += u64::from(key.is_some());
        self.choose(key, original)
    }

    /// One unchanged word of the walk's hash, without a round trip through the C unit.
    #[inline]
    fn mix(&mut self, hash: u64, word: u64) -> u64 {
        let original = || c_api::path_det_mix(hash, word);
        if self.mode != 0 { self.choose(walk::mix(hash, word), original) } else { original() }
    }
}

/// Prefetch the controller 16 ahead, and the bank state and transition entry of the one 8 ahead.
fn prefetch_ahead(i: u32, count: u32, bank: u32, access: &mut Access) {
    if i + (PREFETCH_CONTROLLER as u32) < count {
        let ahead = access.controller(i + PREFETCH_CONTROLLER as u32);
        x4::mem::prefetch(ahead);
        x4::mem::prefetch(ahead.offset(navigation_controller::proposed::REFRESH_TIME));
    }
    if i + (PREFETCH_BANK as u32) < count {
        let ahead = access.controller(i + PREFETCH_BANK as u32);
        let state = bank_state(ahead, bank);
        let entry = bank_entry(ahead, bank);
        if !state.is_null() {
            x4::mem::prefetch(state.offset(x4::data::pathing_state::APPROACHING_WAYPOINT_TIME));
        }
        if !entry.is_null() {
            x4::mem::prefetch(entry);
        }
    }
}

/// Ring-buffer length caching `(state, entry)` bank pointers from the `PREFETCH_BANK` lookahead wave.
const BANK_RING_LEN: usize = 16;
/// Mask for indexing `BANK_RING_LEN`.
const BANK_RING_MASK: usize = BANK_RING_LEN - 1;

/// Prefetch controller `c`'s hot cache lines (`STATE_SLOTS` +0x30, `TRANSITIONS` +0x50, `REFRESH_TIME` +0xc0).
#[inline(always)]
fn prefetch_controller_lines(c: Address) {
    x4::mem::prefetch(c.offset(navigation_controller::STATE_SLOTS));
    x4::mem::prefetch(c.offset(navigation_controller::TRANSITIONS));
    x4::mem::prefetch(c.offset(navigation_controller::proposed::REFRESH_TIME));
}

/// Resolve and prefetch the bank state and transition entry for `c`, caching them in the ring at `idx`.
#[inline(always)]
fn stage_bank_ptrs(
    c: Address,
    idx: usize,
    state_bank_off: usize,
    entry_bank_off: usize,
    state_ring: &mut [Address; BANK_RING_LEN],
    entry_ring: &mut [Address; BANK_RING_LEN],
) {
    let raw_state = c.offset(navigation_controller::STATE_SLOTS).load_plain::<Address>();
    let state = if raw_state.is_null() { raw_state } else { raw_state.offset(state_bank_off) };
    let raw_entry = c.offset(navigation_controller::TRANSITIONS).load_plain::<Address>();
    let entry = if raw_entry.is_null() { raw_entry } else { raw_entry.offset(entry_bank_off) };
    let slot = idx & BANK_RING_MASK;
    state_ring[slot] = state;
    entry_ring[slot] = entry;
    if !state.is_null() {
        x4::mem::prefetch(state.offset(x4::data::pathing_state::APPROACHING_WAYPOINT_TIME));
    }
    if !entry.is_null() {
        x4::mem::prefetch(entry);
    }
}

/// One controller of the plain pass: stamped, queued, or counted; its stamp time and relation for the hash.
#[inline(always)]
fn controller_stamp(
    c: Address,
    kind: Kind,
    now_word: u64,
    bank: u32,
    restamp: bool,
    pass: &mut Pass,
) -> (u64, u32) {
    let time = c.offset(navigation_controller::proposed::REFRESH_TIME);
    let refreshed = c.offset(navigation_controller::REFRESHED_BANK);
    match kind {
        Kind::Plain => {
            time.store_plain::<u64>(now_word);
            refreshed.store_plain::<u32>(bank);
            pass.stamped += 1;
            pass.plain += 1;
            (now_word, 0)
        }
        Kind::Event => {
            // X4's refresh stores these two.
            let late = STATE.step.late_count.get();
            TABLES.late.set_at(late as usize, c);
            STATE.step.late_count.set(late + 1);
            pass.stamped += 1;
            (now_word, 0)
        }
        Kind::Current => {
            let mut when = time.load_plain::<u64>();
            if restamp && when != now_word {
                time.store_plain::<u64>(now_word);
                when = now_word;
                pass.restamped += 1;
            }
            pass.current += 1;
            (when, 0)
        }
        Kind::Stale => {
            let when = time.load_plain::<u64>();
            let cursor = refreshed.load_plain::<u32>();
            let none = navigation_controller::proposed::REFRESHED_BANK_NONE;
            pass.stale += 1;
            (when, if cursor == none { none } else { 1 })
        }
    }
}

/// The pass over the list at `now` and `bank`; 'check' records each controller's kind instead.
fn controllers_stamp(now: f64, bank: u32, check: bool) -> Pass {
    let now_word = now.to_bits();
    if !check && let Some(made) = lists::stamped(now_word, bank, STATE.step.count.get()) {
        STATE.step.late_count.set(made.late);
        let stamped = made.plain + u64::from(made.late);
        let (order, stamp, plain) = (made.order, made.stamp, made.plain);
        return Pass { order, stamp, stamped, current: 0, stale: 0, restamped: 0, plain };
    }
    let mut pass =
        Pass { order: FNV_BASIS, stamp: FNV_BASIS, stamped: 0, current: 0, stale: 0, restamped: 0, plain: 0 };
    let count = STATE.step.count.get();
    let mode = STATE.direct.get();
    let shared = c_api::shared_table();
    let restamp = c_api::path_det_restamp() != 0;
    let limit = STATE.switches.limit.get();
    if shared && mode != 2 {
        let _timer = (mode != 0).then(|| crate::determinism::cut_rows::OWN6.time());
        let state_bank_off = bank as usize * x4::data::pathing_state::BANK_SIZE as usize;
        let entry_bank_off = bank as usize * ENTRY_BYTES;
        let n = count as usize;
        let mut calls = 0u64;
        walk::TABLES.items.with_mut(|items| {
            let mut state_ring = [Address::NULL; BANK_RING_LEN];
            let mut entry_ring = [Address::NULL; BANK_RING_LEN];
            // Prime controller and bank prefetch rings so even the first iterations avoid cold misses.
            for item in &items[..PREFETCH_CONTROLLER.min(n)] {
                prefetch_controller_lines(item.controller);
            }
            for (k, item) in items[..PREFETCH_BANK.min(n)].iter().enumerate() {
                stage_bank_ptrs(
                    item.controller,
                    k,
                    state_bank_off,
                    entry_bank_off,
                    &mut state_ring,
                    &mut entry_ring,
                );
            }
            for i in 0..n {
                if i + PREFETCH_CONTROLLER < n {
                    prefetch_controller_lines(items[i + PREFETCH_CONTROLLER].controller);
                }
                if i + PREFETCH_BANK < n {
                    let ahead = i + PREFETCH_BANK;
                    stage_bank_ptrs(
                        items[ahead].controller,
                        ahead,
                        state_bank_off,
                        entry_bank_off,
                        &mut state_ring,
                        &mut entry_ring,
                    );
                }
                let item = &items[i];
                let c = item.controller;
                let slot = i & BANK_RING_MASK;
                let kind = kind_of_with_ptrs(c, now, bank, state_ring[slot], entry_ring[slot], limit);
                if check {
                    TABLES.kinds.set_at(i, kind.byte());
                    TABLES.seen.set_at(i, c);
                    continue;
                }
                let (when, relation) = controller_stamp(c, kind, now_word, bank, restamp, &mut pass);
                if item.klass.value() != c_api::PATH_DET_LOCAL_CLASS {
                    pass.order = walk::mix(pass.order, item.id);
                    let stamp = walk::mix(pass.stamp, item.id);
                    let stamp = walk::mix(stamp, when);
                    pass.stamp = walk::mix(stamp, u64::from(relation));
                    calls += 5;
                }
                calls += 4;
            }
        });
        if mode != 0 {
            STATE.candidates.set(STATE.candidates.get().wrapping_add(calls));
        }
        return pass;
    }
    let _timer = (mode != 0).then(|| crate::determinism::cut_rows::OWN6.time());
    let mut access = Access { mode, shared: mode != 0 && shared, calls: 0 };
    for i in 0..count {
        prefetch_ahead(i, count, bank, &mut access);
        let c = access.controller(i);
        let kind = kind_of_with_limit(c, now, bank, limit);
        if check {
            TABLES.kinds.set_at(i as usize, kind.byte());
            TABLES.seen.set_at(i as usize, c);
            continue;
        }
        let (when, relation) = controller_stamp(c, kind, now_word, bank, restamp, &mut pass);
        if let Some(id) = access.key(i) {
            pass.order = access.mix(pass.order, id);
            let stamp = access.mix(pass.stamp, id);
            let stamp = access.mix(stamp, when);
            pass.stamp = access.mix(stamp, u64::from(relation));
        }
    }
    if mode != 0 {
        STATE.candidates.set(STATE.candidates.get().wrapping_add(access.calls));
    }
    pass
}

/// The pass's counts into path_determinism's (its frame's) and path stamp's own.
fn pass_publish(pass: &Pass, now: f64, bank: u32) {
    c_api::path_det_add_counts(
        pass.stamped,
        pass.current,
        pass.stale,
        STATE.step.skipped.get(),
        pass.restamped,
    );
    c_api::path_det_publish(pass.order, pass.stamp, now.to_bits(), STATE.step.count.get(), bank);
    walk::riders_add();
    c_api::path_det_stage_set(c"late");
    STATE.counts.steps.bump();
    STATE.counts.plain_sum.set(STATE.counts.plain_sum.get().wrapping_add(pass.plain));
    let late = STATE.step.late_count.get();
    STATE.counts.late_sum.set(STATE.counts.late_sum.get().wrapping_add(u64::from(late)));
    if late > STATE.counts.late_max.get() {
        STATE.counts.late_max.set(late);
    }
}

/// The plain stamps under the step's time; true: made (the rest is owed; 'check': recorded), false: the whole walk
/// runs where it was. The thread's game time words are restored whatever happens inside (C's __finally).
pub fn plain(sync: Sync, tls: Address, read_bank: Address, check: bool) -> bool {
    if STATE.counts.steps.get() == 0 {
        super::phase(crate::determinism::step_checks::mode(c"X4MP_PLAIN_STAMPS"));
    }
    let time_word = tls.offset(thread_state::GAME_TIME);
    let previous_word = tls.offset(thread_state::PREVIOUS_TIME);
    let saved_time = time_word.load_plain::<u64>();
    let saved_previous = previous_word.load_plain::<u64>();
    let t0 = x4::os::performance_counter();
    let ok = finally(
        || {
            let before = f64::from_bits(saved_time);
            sync.expect("sync")();
            let now = time_word.load_plain::<f64>();
            let bank = read_bank.load_plain::<u32>();
            if !(x4::math::isfinite(now) && now > before && bank <= 1) {
                return false; // the whole walk refuses, as ever
            }
            STATE.step.now.set(now);
            STATE.step.bank.set(bank);
            STATE.step.late_count.set(0);
            let pass = controllers_stamp(now, bank, check);
            if !check {
                lists::compare(
                    now.to_bits(),
                    pass.order,
                    pass.stamp,
                    pass.plain,
                    STATE.step.late_count.get(),
                );
                pass_publish(&pass, now, bank);
            }
            true
        },
        || {
            time_word.store_plain::<u64>(saved_time);
            previous_word.store_plain::<u64>(saved_previous);
        },
    );
    let plain_us = us_since(t0);
    STATE.timings.plain_us.set(plain_us);
    STATE.timings.sum_plain_us.set(STATE.timings.sum_plain_us.get().wrapping_add(plain_us));
    ok
}

/// path_release right after the pathing join, the radar pass perhaps still running.
pub fn joined(manager: Address, nav_vtable: Address) {
    if !STATE.step.listed.is_set() {
        return;
    }
    let slots = x4::tls::slot_array();
    let check = STATE.switches.mode.load(Ordering::Relaxed) == MODE_CHECK;
    if slots.is_null() || slots.load_plain::<Address>().is_null() || c_api::nrw_walk_refresh().is_none() {
        STATE.counts.held.bump();
        drop_list();
        return;
    }
    if !identities_same() {
        STATE.counts.remade.bump();
        drop_list();
        make_list(manager, nav_vtable);
        if !STATE.step.listed.is_set() {
            return;
        }
    }
    c_api::path_det_walk_begin(x4::os::thread_id());
    let made = plain(sync_fn(), slots.load_plain::<Address>(), read_bank_word(), check);
    c_api::path_det_walk_end();
    if made && !check {
        STATE.step.open.set(true);
        return;
    }
    if made {
        STATE.step.recorded.set(true);
        STATE.step.check_walk.set(c_api::path_det_walk_hash());
    }
    drop_list();
}
