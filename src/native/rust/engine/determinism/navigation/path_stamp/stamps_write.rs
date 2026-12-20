//! Step two: the plain stamps, right after the pathing join (C: pstamp_plain, pstamp_joined): a controller whose refresh
//! would only store its time and bank gets both here; the others are queued for X4's refresh.
use x4::c::Opaque;
use x4::data::{navigation_controller, pathing_manager, thread_state, timer};
use x4::guard::finally;
use x4::{Address, Ordering};

use super::super::path_determinism as walk;
use super::c_api;
use super::kind_resolve::{bank_entry, bank_state, kind_of_with_limit};
use super::list_compute::{drop_list, identities_same, make_list, us_since};
use super::state::{STATE, TABLES};
use super::types::{FNV_BASIS, Kind, MODE_CHECK, PREFETCH_BANK, PREFETCH_CONTROLLER};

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

/// X4's sync of the thread's game time, as path_determinism calls it.
pub fn sync_fn() -> Sync {
    Some(timer::function::SYNC_THREAD_GAME_TIME.as_c_fn::<extern "C" fn()>())
}

/// The pathing manager's read bank word in the running image.
pub fn read_bank_word() -> Address {
    x4::image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva)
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

/// Prefetch the controller 16 ahead, and the bank state and transition entry of the one 8 ahead, directly
/// from Rust's shared `path_determinism` table without FFI calls.
#[inline(always)]
fn prefetch_ahead_direct(i: u32, count: u32, bank: u32) {
    if i + (PREFETCH_CONTROLLER as u32) < count {
        let ahead = walk::TABLES.items.at((i + PREFETCH_CONTROLLER as u32) as usize).controller;
        x4::mem::prefetch(ahead);
        x4::mem::prefetch(ahead.offset(navigation_controller::proposed::REFRESH_TIME));
    }
    if i + (PREFETCH_BANK as u32) < count {
        let ahead = walk::TABLES.items.at((i + PREFETCH_BANK as u32) as usize).controller;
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
    let mut pass =
        Pass { order: FNV_BASIS, stamp: FNV_BASIS, stamped: 0, current: 0, stale: 0, restamped: 0, plain: 0 };
    let count = STATE.step.count.get();
    let mode = STATE.direct.get();
    let shared = c_api::shared_table();
    let restamp = c_api::path_det_restamp() != 0;
    let limit = STATE.switches.limit.get();
    if shared && mode != 2 {
        let _timer = (mode != 0).then(|| crate::determinism::cut_rows::OWN6.time());
        let mut calls = 0u64;
        for i in 0..count {
            prefetch_ahead_direct(i, count, bank);
            let item = walk::TABLES.items.at(i as usize);
            let c = item.controller;
            let kind = kind_of_with_limit(c, now, bank, limit);
            if check {
                TABLES.kinds.set_at(i as usize, kind.byte());
                TABLES.seen.set_at(i as usize, c);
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
